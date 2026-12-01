"""Tests des Lesers der Modellliste (`drehbuchlib/konfig.py`), der Wahl des Laeufers und der Modell-Hosts des Halters.

Nur Standardbibliothek. Aufruf: python3 -I -B -m unittest discover -s <laeufer> -p test_modellwahl.py

- Alle 100 Faelle des Vertrags `rust/spec/modellwahl` laufen durch den Leser, wie im Rust-Test
  `the_100_cases_of_the_contract_run_through_the_reader` des Crates `modellwahl`. Der Vertrag bleibt die einzige Quelle; weicht der Leser
  ab, wird der Test rot.
- Dateiregeln der Liste von copilot mit Temp-Ordnern (Ordner 0700 der eigenen Kennung, kein Verweis; Datei 0600, regulaer).
- Die Wahl: festes Modell der Route, sonst der erste Eintrag mit `ja`; Effort der erste erlaubte Wert aus `efforts`, sonst `none`;
  Lage 4 tritt nie ein.
- `halter.json` in beiden Formen (mit einem und mit zwei Modell-Hosts) und der Rueckfall auf die feste Liste.
"""

import json
import os
import shutil
import sys
import tempfile
import unittest

HIER = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HIER)  # `python3 -I` nimmt den Ordner des Skripts nicht auf den Suchpfad

from drehbuchlib import konfig as mw  # noqa: E402

SPEC = os.path.normpath(os.path.join(HIER, "..", "..", "modellwahl"))
JETZT = 1_000_000_000
ZIEL = "api.cloud.example"  # Ziel des Halters in den Dateiregeln


def json_datei(p):
    with open(p, "rb") as f:
        return mw.json_lesen(f.read())


def wahl_ist(fall):
    """Das Ergebnis eines Falls der Art `wahl` in den Worten von `erwartet/` (wie `wahl` im Rust-Test)."""
    liste = None if fall["liste"] is None else mw.aus_wert(fall["liste"])
    s = fall["start"]
    lage = mw.lage(liste, s["harness"], s["modell"], s["effort"], fall["jetzt_ms"])
    e = mw.entscheiden(lage, s["worker"] is True, s["modell"], s["route_modell"], s["grenze"] is True)
    # Regel "tragfaehig" (Entscheid des Orchestrators, 01.12.2026, Pruefrunde, Fund 3)
    e = mw.tragfaehig(e, s["modell"], liste, s["harness"], s["route_modell"], fall["jetzt_ms"])
    if e["ergebnis"] == "start":
        return {"ergebnis": "start", "modell": s["modell"], "effort": s["effort"]}
    return e


def werkbankwahl_ist(fall):
    """Das Ergebnis eines Falls der Art `werkbankwahl` (Weg (b)) in den Worten von `erwartet/` (wie `werkbankwahl` im Rust-Test)."""
    liste = None if fall["liste"] is None else mw.aus_wert(fall["liste"])
    m = mw.wahl_der_werkbank(liste, fall["harness"], fall["route_modell"], fall["effort"], fall["jetzt_ms"])
    if m is None:
        return {"ergebnis": "kein_waehlbares_modell", "code": "modellwahl.kein_waehlbares_modell"}
    return {"ergebnis": "modell", "modell": m}


class VertragsFaelle(unittest.TestCase):
    def test_die_100_faelle_des_vertrags_laufen_durch_den_leser(self):
        namen = sorted(os.listdir(os.path.join(SPEC, "faelle")))
        self.assertEqual(sorted(os.listdir(os.path.join(SPEC, "erwartet"))), namen, "Paarung faelle/erwartet")
        zahl = {"liste": 0, "messung": 0, "copilot": 0, "wahl": 0, "werkbankwahl": 0}
        fehler = []
        for name in namen:
            fall = json_datei(os.path.join(SPEC, "faelle", name))
            soll = json_datei(os.path.join(SPEC, "erwartet", name))
            art = fall.get("art")
            if art == "liste":
                zahl["liste"] += 1
                gilt = mw.aus_wert(fall["liste"]) is not None
                if soll["gueltig"] is not True:
                    self.assertEqual(soll.get("code"), mw.CODE_UNGUELTIG, name)
                if gilt != (soll["gueltig"] is True):
                    fehler.append("%s: gueltig %s" % (name, gilt))
            elif art == "messung":
                # Die Messung selbst macht der Halter (copilot) oder der Leser des Crates (lokal); der Laeufer misst nie. Wie im Rust-Test fuer
                # copilot: die erwartete Liste muss fuer diesen Leser gelten und Harness und Anbieter des Falls tragen.
                zahl["messung"] += 1
                if fall["harness"] == "copilot":
                    zahl["copilot"] += 1
                erw = mw.aus_wert(soll["liste"])
                if erw is None:
                    fehler.append("%s: erwartete Liste ungueltig fuer den Leser" % name)
                elif (erw["harness"], erw["anbieter"]) != (fall["harness"], mw.ANBIETER[fall["harness"]]):
                    fehler.append("%s: Anbieter" % name)
            elif art == "wahl":
                zahl["wahl"] += 1
                ist = wahl_ist(fall)
                if ist != soll:
                    fehler.append("%s: %r != %r" % (name, ist, soll))
            elif art == "werkbankwahl":
                zahl["werkbankwahl"] += 1
                ist = werkbankwahl_ist(fall)
                if ist != soll:
                    fehler.append("%s: %r != %r" % (name, ist, soll))
            else:
                fehler.append("%s: Art %r" % (name, art))
        self.assertEqual(fehler, [])
        self.assertEqual((len(namen), zahl["liste"], zahl["messung"], zahl["copilot"], zahl["wahl"], zahl["werkbankwahl"]), (100, 18, 21, 10, 51, 10))

    def test_gegenprobe_ein_abweichender_leser_wird_rot(self):
        """Ein Leser, der die Hoechstdauer um 1 ms verschiebt, faellt im Falltest auf: Der Vertrag haelt die Grenze in einem Fall fest."""
        alt = mw.HOECHSTDAUER_MS
        try:
            mw.HOECHSTDAUER_MS = alt - 1
            with self.assertRaises(AssertionError):
                self.test_die_100_faelle_des_vertrags_laufen_durch_den_leser()
        finally:
            mw.HOECHSTDAUER_MS = alt


def liste_text(modelle, gemessen_ms=JETZT, **mehr):
    d = {"fassung": 1, "harness": "copilot", "anbieter": "copilot", "quelle": "halter-get-models", "stand": "gemessen", "grund": None,
         "gemessen_ms": gemessen_ms, "verworfen": 0, "abgeschnitten": False, "modelle": modelle}
    d.update(mehr)
    return json.dumps(d).encode("utf-8")


def eintrag(modell, verfuegbar="ja", efforts=None, grund=None):
    if verfuegbar != "ja" and grund is None:
        grund = "picker_aus" if verfuegbar == "nein" else "picker_fehlt"
    return {"modell": modell, "verfuegbar": verfuegbar, "grund": grund, "efforts": efforts}


class StrengesJson(unittest.TestCase):
    def test_strenge_regeln(self):
        gut = liste_text([eintrag("m-1", efforts=["none", "low"])])
        self.assertIsNotNone(mw.lesen(gut))
        for schlecht in (b"\xef\xbb\xbf" + gut, gut + b" x", gut.replace(b'"fassung": 1', b'"fassung": 1.0'),
                         gut.replace(b'"fassung": 1', b'"fassung": 1e0'), gut.replace(b'"fassung": 1', b'"fassung": true'),
                         gut.replace(b'"verworfen": 0', b'"verworfen": 0, "verworfen": 0'),
                         gut.replace(b'"gemessen_ms": %d' % JETZT, b'"gemessen_ms": NaN'),
                         gut.replace(b'"gemessen_ms": %d' % JETZT, b'"gemessen_ms": 9007199254740992'),
                         gut.replace(b'"efforts": ["none", "low"]', b'"efforts": ["low", "none"]'), b"\xff"):
            self.assertIsNone(mw.lesen(schlecht), schlecht[:80])

    def test_tiefe(self):
        self.assertTrue(mw._tiefe_gilt(json.loads("[" * 127 + "]" * 127)))
        self.assertFalse(mw._tiefe_gilt(json.loads("[" * 128 + "]" * 128)))


class DateiRegeln(unittest.TestCase):
    """Ort und Rechte der Liste von copilot (`datei.rs`), mit einem Temp-Heim."""

    def setUp(self):
        self.heim = tempfile.mkdtemp(prefix="mw-heim-")
        self.ordner = os.path.join(self.heim, *mw.ORDNER)
        os.makedirs(self.ordner, mode=0o700)
        os.chmod(self.ordner, 0o700)
        self.pfad = mw.copilot_pfad(self.heim, ZIEL)
        self.schreibe(liste_text([eintrag("m-1")]))

    def tearDown(self):
        shutil.rmtree(self.heim)

    def schreibe(self, roh, modus=0o600):
        if os.path.lexists(self.pfad):
            os.unlink(self.pfad)
        with open(self.pfad, "wb") as f:
            f.write(roh)
        os.chmod(self.pfad, modus)

    def test_gueltig(self):
        self.assertEqual(mw.copilot_lesen(self.heim, ZIEL)["modelle"][0]["modell"], "m-1")
        self.assertEqual(mw.copilot_pfad(self.heim, ZIEL), self.pfad)

    def test_andere_kennung(self):
        self.assertIsNone(mw.copilot_lesen(self.heim, ZIEL, os.getuid() + 1))

    def test_ordner_nicht_0700(self):
        for modus in (0o755, 0o750, 0o1700):
            os.chmod(self.ordner, modus)
            self.assertIsNone(mw.copilot_lesen(self.heim, ZIEL), oct(modus))
        os.chmod(self.ordner, 0o700)

    def test_datei_nicht_0600(self):
        for modus in (0o644, 0o640, 0o400):
            os.chmod(self.pfad, modus)
            self.assertIsNone(mw.copilot_lesen(self.heim, ZIEL), oct(modus))

    def test_ordner_als_verweis(self):
        echt = os.path.join(self.heim, "echt")
        os.rename(self.ordner, echt)
        os.symlink(echt, self.ordner)
        self.assertIsNone(mw.copilot_lesen(self.heim, ZIEL))

    def test_datei_als_verweis(self):
        ziel = os.path.join(self.ordner, "andere.json")
        os.rename(self.pfad, ziel)
        os.symlink(ziel, self.pfad)
        self.assertIsNone(mw.copilot_lesen(self.heim, ZIEL))

    def test_fifo_haelt_den_leser_nicht(self):
        os.unlink(self.pfad)
        os.mkfifo(self.pfad, 0o600)
        self.assertIsNone(mw.copilot_lesen(self.heim, ZIEL))

    def test_ordner_statt_datei(self):
        os.unlink(self.pfad)
        os.mkdir(self.pfad, 0o700)
        self.assertIsNone(mw.copilot_lesen(self.heim, ZIEL))

    def test_fehlt(self):
        os.unlink(self.pfad)
        self.assertIsNone(mw.copilot_lesen(self.heim, ZIEL))
        shutil.rmtree(self.ordner)
        self.assertIsNone(mw.copilot_lesen(self.heim, ZIEL))

    def test_groesse(self):
        roh = liste_text([eintrag("m-1")])
        self.schreibe(roh + b" " * (mw.DATEI_MAX - len(roh)))
        self.assertIsNotNone(mw.copilot_lesen(self.heim, ZIEL), "genau an der Grenze")
        self.schreibe(roh + b" " * (mw.DATEI_MAX + 1 - len(roh)))
        self.assertIsNone(mw.copilot_lesen(self.heim, ZIEL))

    def test_ungueltig_oder_fremder_harness(self):
        self.schreibe(b"{}")
        self.assertIsNone(mw.copilot_lesen(self.heim, ZIEL))
        self.schreibe(liste_text([], harness="pi", anbieter="wb-lokal", quelle="lokal-v1-models"))
        self.assertIsNone(mw.copilot_lesen(self.heim, ZIEL))
        self.schreibe(liste_text([eintrag("m-1")], anbieter="anderer"))
        self.assertIsNone(mw.copilot_lesen(self.heim, ZIEL))

    def test_pfad_der_paketform(self):
        self.assertEqual(mw.copilot_pfad("/heim/beispiel", "api.individual.githubcopilot.com"),
                         "/heim/beispiel/.local/state/agent-workbench/halter/modellwahl/copilot-api.individual.githubcopilot.com.json")
        self.assertEqual(mw.datei("copilot"), "copilot-copilot.json")
        self.assertIsNone(mw.copilot_pfad("/heim/beispiel", "../x"))


class ZielName(unittest.TestCase):
    """Die Namensregel eines Ziels im Dateinamen, Fall fuer Fall wie `the_name_of_a_target_in_a_file_name` (Rust)."""

    def test_namen(self):
        lang = "a-" * 31 + "ab"
        self.assertEqual(len(lang), 64)
        for n in ("copilot", "api.individual.githubcopilot.com", "api.business.githubcopilot.com", "ziel-2", "a_b", "0", "a" * 19, lang,
                  "x.zuletzt-a"):
            self.assertTrue(mw.ziel_gilt(n), n)
            self.assertEqual(mw.datei(n), "copilot-%s.json" % n, n)
        for n in ("", "a/b", "../a", "a/../b", "..", "a..b", ".a", "-a", "_a", "A", "api.Example", "a b", "a\0b", "a:b", "a@b", "x.zuletzt",
                  "gho_a", "ghu_a", "github_pat_a", "sk-a", "a.token.b", "secret", "monkey", "a-session", "credential", "a" * 20, lang + "a",
                  "a\n", None, 7):
            self.assertFalse(mw.ziel_gilt(n), repr(n))
            self.assertIsNone(mw.datei(n), repr(n))
        heim = tempfile.mkdtemp(prefix="mw-name-")
        try:
            self.assertIsNone(mw.copilot_lesen(heim, "../x"))
        finally:
            shutil.rmtree(heim)


def ungeprueft(gemessen_ms):
    return liste_text([], gemessen_ms, stand="nicht_geprueft", grund="antwort_ungueltig")


def netzziel(host, schluessel=True, port=443, zugriff="kopf-einsetzen"):
    return {"host": host, "port": port, "zugriff": zugriff, "schluessel": schluessel, "pfade": [{"methode": "GET", "pfad": "/models"}]}


def einst_mit(netzziele, schluessel="cloud-beispiel"):
    return {"fassung": 1, "routen": [{"schluessel": schluessel, "art": "cloud", "klasse": "internal", "netzziele": netzziele}]}


class ZielDerRoute(unittest.TestCase):
    """Die Liste des Ziels der Route (Entscheid des Orchestrators, 29.11.2026), Fall fuer Fall wie `the_list_of_the_target_of_the_route` und
    `the_targets_of_the_route_copilot_of_the_package` (Rust, `modellwahl/src/tests.rs`)."""

    IA, IB = "api.individual.githubcopilot.com", "api.business.githubcopilot.com"
    T, TAG = 1_000_000_000, 86_400_000

    def setUp(self):
        self.heim = tempfile.mkdtemp(prefix="mw-route-")
        self.addCleanup(shutil.rmtree, self.heim)

    def ablegen(self, ziel, roh):
        p = mw.copilot_pfad(self.heim, ziel)
        os.makedirs(os.path.dirname(p), mode=0o700, exist_ok=True)
        os.chmod(os.path.dirname(p), 0o700)
        if os.path.lexists(p):
            os.unlink(p)
        if roh is not None:
            with open(p, "wb") as f:
                f.write(roh)
            os.chmod(p, 0o600)

    def g(self, t):
        return liste_text([eintrag("gpt-6-luna")], t)

    def test_ein_ziel(self):
        e = einst_mit([netzziel("api.cloud.example")])
        self.assertEqual(mw.route_ziele(mw.route_finden(e, "cloud-beispiel")), ["api.cloud.example"])
        self.ablegen("copilot", self.g(self.T))
        self.assertIsNone(mw.copilot_liste(e, "cloud-beispiel", self.heim, self.T), "die alte Datei copilot-copilot.json gilt nicht")
        self.ablegen(self.IA, self.g(self.T))
        self.assertIsNone(mw.copilot_liste(e, "cloud-beispiel", self.heim, self.T), "ein anderes Ziel")
        self.ablegen("api.cloud.example", ungeprueft(self.T))
        l_ = mw.copilot_liste(e, "cloud-beispiel", self.heim, self.T)
        self.assertEqual((l_["stand"], l_["grund"]), ("nicht_geprueft", "antwort_ungueltig"), "ein Ziel: seine Datei, auch nicht geprueft")
        self.assertIsNone(mw.copilot_liste(e, "andere-route", self.heim, self.T), "keine Route")

    def test_zwei_ziele(self):
        e = einst_mit([netzziel(self.IA), netzziel("telemetry.individual.githubcopilot.com", schluessel=False), netzziel(self.IB),
                       netzziel(self.IA, port=8443), netzziel("*.githubcopilot.com"), netzziel("x.example", zugriff="verbinden")])
        self.assertEqual(mw.route_ziele(mw.route_finden(e, "cloud-beispiel")), [self.IA, self.IB])

        def mit(a, b, jetzt=self.T):
            self.ablegen(self.IA, a)
            self.ablegen(self.IB, b)
            l_ = mw.copilot_liste(e, "cloud-beispiel", self.heim, jetzt)
            return None if l_ is None else l_["gemessen_ms"]

        T, TAG = self.T, self.TAG
        self.assertIsNone(mit(None, None), "keine Liste")
        self.assertEqual(mit(self.g(T), None), T, "nur der Host individual")
        self.assertEqual(mit(None, self.g(T - 1)), T - 1, "nur der Host business")
        self.assertEqual(mit(self.g(T), ungeprueft(T)), T, "der Host business antwortete 401")
        self.assertIsNone(mit(self.g(T), self.g(T)), "zwei gemessene Listen: kein eindeutiges Ziel")
        self.assertEqual(mit(self.g(T - TAG - 1), self.g(T)), T, "aelter als 24 h zaehlt nicht")
        self.assertIsNone(mit(self.g(T - TAG), self.g(T)), "genau 24 h zaehlt")
        self.assertEqual(mit(self.g(T + 1), self.g(T)), T, "aus der Zukunft zaehlt nicht")
        self.assertIsNone(mit(ungeprueft(T), ungeprueft(T)), "keine gemessen")
        self.assertEqual(mit(liste_text([eintrag("gpt-6-luna")], T, anbieter="anderer"), self.g(T)), T, "anderer Anbieter zaehlt nicht")

    def test_kein_gebundenes_ziel(self):
        e = einst_mit([netzziel("api.cloud.example", schluessel=False)])
        self.assertEqual(mw.route_ziele(mw.route_finden(e, "cloud-beispiel")), [])
        self.ablegen("api.cloud.example", self.g(self.T))
        self.assertIsNone(mw.copilot_liste(e, "cloud-beispiel", self.heim, self.T))
        for kaputt in ({}, {"routen": "x"}, {"routen": [{"schluessel": "cloud-beispiel", "netzziele": "x"}]},
                       {"routen": [{"schluessel": "cloud-beispiel", "netzziele": [7, {"host": 7, "zugriff": "kopf-einsetzen",
                                                                                         "schluessel": True}]}]}, None):
            self.assertIsNone(mw.copilot_liste(kaputt, "cloud-beispiel", self.heim, self.T), repr(kaputt))

    def test_route_copilot_des_pakets(self):
        with open(os.path.join(HIER, "..", "..", "einstellungen", "erststart.json"), "rb") as f:
            e = mw.json_lesen(f.read())
        self.assertEqual(mw.route_ziele(mw.route_finden(e, "copilot")), ["api.github.com", "api.githubcopilot.com", self.IA, self.IB])
        self.assertIsNone(mw.copilot_liste(e, "copilot", self.heim, self.T), "keine Liste")
        self.ablegen(self.IA, self.g(self.T))
        self.assertEqual(mw.copilot_liste(e, "copilot", self.heim, self.T)["gemessen_ms"], self.T, "individual")
        self.ablegen(self.IB, ungeprueft(self.T))
        self.assertIsNotNone(mw.copilot_liste(e, "copilot", self.heim, self.T), "business 401")
        self.ablegen(self.IB, self.g(self.T))
        self.assertIsNone(mw.copilot_liste(e, "copilot", self.heim, self.T), "beide Modell-Hosts gemessen: kein eindeutiges Ziel")


def L(*modelle, gemessen_ms=JETZT):
    return mw.lesen(liste_text(list(modelle), gemessen_ms))


def einst(route_modell=None, grenzen=None, klasse="internal"):
    r = {"schluessel": "copilot", "art": "cloud", "klasse": klasse}
    if route_modell is not None:
        r["modell"] = route_modell
    d = {"fassung": 2, "routen": [r]}
    if grenzen is not None:
        d["effort"] = {"grenzen": grenzen}
    return d


class Wahl(unittest.TestCase):
    def w(self, liste, e=None, jetzt=JETZT + 1000):
        return mw.waehle(liste, e or einst(), "copilot", jetzt)

    def test_lage_1_ohne_liste_alt_zukunft(self):
        for liste, jetzt in ((None, JETZT), (L(eintrag("a")), JETZT + mw.HOECHSTDAUER_MS + 1), (L(eintrag("a")), JETZT - 1)):
            r = self.w(liste, jetzt=jetzt)
            self.assertEqual((r["code"], r["lage"], r["modell"]), ("modellwahl.nicht_geprueft", 1, None))
        self.assertEqual(self.w(L(eintrag("a")), jetzt=JETZT + mw.HOECHSTDAUER_MS)["lage"], 5, "Grenze einschliesslich")
        leer = mw.lesen(liste_text([], None, stand="nicht_geprueft", grund="keine_messung"))
        self.assertEqual(self.w(leer)["code"], "modellwahl.nicht_geprueft")
        self.assertEqual(self.w(leer, einst("a"))["code"], "modellwahl.nicht_geprueft", "auch mit festem Modell")

    def test_lage_2_keine_waehlbar(self):
        liste = L(eintrag("a", "nein"), eintrag("b", "nicht_geprueft"))
        self.assertEqual((self.w(liste)["code"], self.w(liste)["lage"]), ("modellwahl.keine_waehlbar", 2))
        self.assertEqual(self.w(liste, einst("a"))["code"], "modellwahl.keine_waehlbar", "Lage 2 vor Lage 3 wie in der Regel")

    def test_lage_3_festes_modell_nicht_waehlbar(self):
        liste = L(eintrag("a", "nein"), eintrag("b"))
        for fest in ("a", "c", "B"):
            r = self.w(liste, einst(fest))
            self.assertEqual((r["code"], r["lage"]), ("modellwahl.modell_nicht_waehlbar", 3), fest)

    def test_lage_5_festes_modell_gilt_allein(self):
        liste = L(eintrag("a"), eintrag("b"))
        r = self.w(liste, einst("b"))
        self.assertEqual((r["code"], r["modell"], r["quelle"], r["eintrag"]), (None, "b", "route", 2))

    def test_lage_5_erster_eintrag_mit_ja_in_der_reihenfolge_der_liste(self):
        liste = L(eintrag("z", "nein"), eintrag("y", "nicht_geprueft"), eintrag("x"), eintrag("a"))
        r = self.w(liste)
        self.assertEqual((r["code"], r["lage"], r["modell"], r["quelle"], r["eintrag"]), (None, 5, "x", "liste", 3))

    def test_effort_ohne_grenze_none_und_null_in_der_startdatei(self):
        r = self.w(L(eintrag("a", efforts=["low", "high"])))
        self.assertEqual((r["effort"], r["effort_start"]), ("none", None))

    def test_effort_erster_erlaubter_wert(self):
        liste = L(eintrag("a", efforts=["none", "low", "medium", "high"]))
        g = [{"harness": "copilot", "erlaubt": ["medium", "high", "low"]}]
        self.assertEqual(self.w(liste, einst(grenzen=g))["effort_start"], "low", "Reihenfolge von efforts, nicht der Grenze")
        g = [{"harness": "copilot", "erlaubt": ["high", "medium"]}, {"harness": "copilot", "klasse": "internal", "erlaubt": ["high"]}]
        self.assertEqual(self.w(liste, einst(grenzen=g))["effort_start"], "high", "jeder passende Eintrag verengt")
        g = [{"harness": "copilot", "klasse": "customer", "erlaubt": ["high"]}, {"harness": "pi", "erlaubt": ["low"]}]
        self.assertEqual(self.w(liste, einst(grenzen=g))["effort_start"], None, "kein passender Eintrag: keine Grenze")
        g = [{"harness": "copilot", "modell": "b", "erlaubt": ["high"]}]
        self.assertEqual(self.w(liste, einst(grenzen=g))["effort_start"], None, "Eintrag fuer ein anderes Modell passt nicht")
        g = [{"harness": "copilot", "modell": "a", "erlaubt": ["max"]}]
        r = self.w(liste, einst(grenzen=g))
        self.assertEqual((r["effort"], r["effort_start"]), ("none", "none"), "kein passender Wert: none")

    def test_effort_leer_oder_null(self):
        g = [{"harness": "copilot", "erlaubt": ["none", "low"]}]
        for efforts in ([], None):
            r = self.w(L(eintrag("a", efforts=efforts)), einst(grenzen=g))
            self.assertEqual((r["code"], r["effort"]), (None, "none"), repr(efforts))

    def test_lage_4_tritt_nie_ein(self):
        """Fuer jede Liste, jedes feste Modell und jede Grenze endet die Wahl nie mit Lage 4: der gewaehlte Effort ist `none` (neutral) oder
        steht in `efforts` des Eintrags; die Probe rechnet die Regel "waehlbar" mit diesem Effort nach."""
        werte = list(mw.WERTE["copilot"])
        effortlisten = [None, [], ["none"], ["low"], ["low", "high"], werte]
        grenzen = [None, [], [{"harness": "copilot", "erlaubt": ["low"]}], [{"harness": "copilot", "erlaubt": ["none"]}],
                   [{"harness": "copilot", "erlaubt": werte}], [{"harness": "copilot", "erlaubt": ["max"]}]]
        n = 0
        for ef_a in effortlisten:
            for ef_b in effortlisten:
                liste = L(eintrag("a", efforts=ef_a), eintrag("b", efforts=ef_b))
                for fest in (None, "a", "b"):
                    for g in grenzen:
                        r = self.w(liste, einst(fest, g))
                        n += 1
                        self.assertNotEqual(r["lage"], 4)
                        self.assertEqual(r["lage"], 5)
                        self.assertEqual(mw.lage(liste, "copilot", r["modell"], r["effort"], JETZT + 1000), mw.WAEHLBAR)
        self.assertEqual(n, 6 * 6 * 3 * 6)

    def test_saetze_ohne_namen_und_pfad(self):
        for code in mw.CODES:
            s = mw.SAETZE[code]
            self.assertNotIn("/", s)
            self.assertNotIn("gpt", s.lower())
            self.assertNotIn("token", s.lower())
            self.assertTrue(s.endswith("."))


class Auto(unittest.TestCase):
    """`auto` als eigenes Glied ist nie waehlbar (Entscheid des Orchestrators, 29.11.2026). Die Faelle stehen im Vertrag in
    `rust/spec/modellwahl/glieder.json` (M16): dieselbe Datei liest der Test des Crates `modellwahl`. Dazu die Wahl des Laeufers."""

    def test_glieder_aus_dem_vertrag(self):
        d = json_datei(os.path.join(SPEC, "glieder.json"))
        self.assertEqual(sorted(d), ["frei", "gesperrt"])
        self.assertTrue(d["gesperrt"] and d["frei"], "beide Listen tragen Faelle")
        for n in d["gesperrt"]:
            self.assertTrue(mw.fuehrt_auto(n), n)
        for n in d["frei"]:
            self.assertFalse(mw.fuehrt_auto(n), n)

    def test_gegenprobe_eine_abweichende_regel_wird_rot(self):
        """Eine Regel, die die Schreibweise beachtet, faellt am Vertrag auf (`AUTO` steht unter `gesperrt`)."""
        alt = mw.fuehrt_auto
        try:
            mw.fuehrt_auto = lambda m: any(t == mw.MODELL_AUTO for t in mw.TRENNER_MUSTER.split(m))
            with self.assertRaises(AssertionError):
                self.test_glieder_aus_dem_vertrag()
        finally:
            mw.fuehrt_auto = alt

    def w(self, liste, e=None):
        return mw.waehle(liste, e or einst(), "copilot", JETZT + 1000)

    def test_der_laeufer_ueberspringt_auto(self):
        r = self.w(L(eintrag("auto"), eintrag("gpt-5.6-luna-free-auto"), eintrag("Auto"), eintrag("gpt-6-luna")))
        self.assertEqual((r["code"], r["lage"], r["modell"], r["quelle"], r["eintrag"]), (None, 5, "gpt-6-luna", "liste", 4))

    def test_nur_auto_ist_lage_2(self):
        r = self.w(L(eintrag("auto"), eintrag("x-AUTO"), eintrag("b", "nein")))
        self.assertEqual((r["code"], r["lage"]), ("modellwahl.keine_waehlbar", 2))

    def test_festes_modell_auto_ist_lage_3(self):
        for m in ("auto", "gpt-5.6-luna-free-auto"):
            r = self.w(L(eintrag(m), eintrag("gpt-6-luna")), einst(m))
            self.assertEqual((r["code"], r["lage"], r["modell"]), ("modellwahl.modell_nicht_waehlbar", 3, None), m)

    def test_weg_b(self):
        liste = L(eintrag("auto"), eintrag("a", efforts=["none"]), eintrag("b", efforts=["none", "low"]))
        self.assertEqual(mw.wahl_der_werkbank(liste, "copilot", None, "low", JETZT), "b", "der erste mit dem Effort")
        self.assertEqual(mw.wahl_der_werkbank(liste, "copilot", None, None, JETZT), "a")
        self.assertEqual(mw.wahl_der_werkbank(liste, "copilot", "a", "low", JETZT), None, "festes Modell ohne den Effort")
        self.assertEqual(mw.wahl_der_werkbank(liste, "copilot", "auto", None, JETZT), None, "nie auto")
        self.assertEqual(mw.wahl_der_werkbank(None, "copilot", None, None, JETZT), None)


class Hosts(unittest.TestCase):
    def setUp(self):
        self.d = tempfile.mkdtemp(prefix="mw-hosts-")
        self.pfad = os.path.join(self.d, "halter.json")

    def tearDown(self):
        shutil.rmtree(self.d)

    def schreibe(self, obj):
        with open(self.pfad, "w", encoding="utf-8") as f:
            f.write(obj if isinstance(obj, str) else json.dumps(obj))

    @staticmethod
    def ziel(host, schalter=True):
        z = {"host": host, "port": 443, "tls": True, "praefix": "", "kopf": "authorization", "vorsatz": "Bearer ",
             "schluessel": "anmeldung.copilot", "pfade": ["GET /models", "POST /chat/completions"]}
        if schalter:
            z["erststart_antwortform"] = ["GET /models", "POST /chat/completions"]
        return z

    def halter(self, ziele):
        return {"fassung": 1, "konten": {"1000": {"person": None}}, "rollen": {}, "ziele": ziele, "server": {}, "kids": {}}

    def test_zwei_modell_hosts(self):
        self.schreibe(self.halter({"copilot": self.ziel("api.individual.githubcopilot.com"),
                                   "copilot-b": self.ziel("api.business.githubcopilot.com"),
                                   "github": self.ziel("api.github.com", schalter=False)}))
        self.assertEqual(mw.modell_hosts(self.pfad),
                         (["api.individual.githubcopilot.com", "api.business.githubcopilot.com"], "halter"))

    def test_ein_modell_host(self):
        self.schreibe(self.halter({"copilot": self.ziel("api.business.githubcopilot.com"),
                                   "github": self.ziel("api.github.com", schalter=False)}))
        self.assertEqual(mw.modell_hosts(self.pfad), (["api.business.githubcopilot.com"], "halter"))

    def test_rueckfall_auf_die_feste_liste(self):
        fest = (["api.business.githubcopilot.com", "api.individual.githubcopilot.com"], "fest")
        self.assertEqual(mw.modell_hosts(os.path.join(self.d, "fehlt.json")), fest)
        self.assertEqual(mw.modell_hosts(None), fest)
        for falsch in ("{", "[]", json.dumps({"fassung": 2, "ziele": {}}), json.dumps(self.halter({})),
                       json.dumps(self.halter({"x": self.ziel("api.github.com", schalter=False)})),
                       json.dumps(self.halter({"x": dict(self.ziel("a.b"), host="a b")})),
                       json.dumps(self.halter({"x": dict(self.ziel("a.b"), erststart_antwortform=[])})),
                       '{"fassung": 1, "fassung": 1, "ziele": {}}'):
            self.schreibe(falsch)
            self.assertEqual(mw.modell_hosts(self.pfad), fest, falsch[:60])
        os.unlink(self.pfad)
        os.mkdir(self.pfad)
        self.assertEqual(mw.modell_hosts(self.pfad), fest, "Ordner statt Datei")

    def test_unlesbar(self):
        self.schreibe(self.halter({"copilot": self.ziel("api.individual.githubcopilot.com")}))
        os.chmod(self.pfad, 0)
        try:
            if os.access(self.pfad, os.R_OK):
                self.skipTest("als root lesbar")
            self.assertEqual(mw.modell_hosts(self.pfad)[1], "fest")
        finally:
            os.chmod(self.pfad, 0o644)


class AttrappeListe(unittest.TestCase):
    def test_vorlage_gilt_und_wird_nur_gelegt_wenn_keine_da_ist(self):
        heim = tempfile.mkdtemp(prefix="mw-att-")
        try:
            vorlage = os.path.join(HIER, "attrappen", "modellliste.copilot.json")
            self.assertTrue(mw.attrappe_liste_legen(heim, ZIEL, vorlage, JETZT))
            liste = mw.copilot_lesen(heim, ZIEL)
            self.assertIsNotNone(liste)
            self.assertEqual(liste["gemessen_ms"], JETZT)
            self.assertFalse(mw.attrappe_liste_legen(heim, ZIEL, vorlage, JETZT + 5))
            self.assertEqual(mw.copilot_lesen(heim, ZIEL)["gemessen_ms"], JETZT)
            self.assertFalse(mw.attrappe_liste_legen(heim, "../x", vorlage, JETZT), "Name ausserhalb der Regel")
            self.assertEqual(os.listdir(os.path.join(heim, *mw.ORDNER)), ["copilot-%s.json" % ZIEL])
        finally:
            shutil.rmtree(heim)

    def test_grundstellung_nennt_das_ziel_der_liste(self):
        """Gegen die Attrappe traegt die Cloud-Route das Netzziel der Attrappe gebunden: das eine Ziel der Liste. Im echten Lauf nicht
        (dort gilt die Einstellungsdatei der Installation)."""
        arbeit = tempfile.mkdtemp(prefix="mw-gs-")
        try:
            k = mw.lade(os.path.join(HIER, "konfig.attrappe.json"), HIER, arbeit)
            e = mw.einstellungen_datei(k, "basis")
            self.assertEqual(mw.route_ziele(mw.route_finden(e, k["routen"]["cloud"])), [ZIEL])
            self.assertEqual(mw.route_ziele(mw.route_finden(e, k["routen"]["lokal"])), [])
            self.assertEqual(mw.pruefe_aufbau(k, e), [])
            k["ziel"] = "echt"
            self.assertNotIn("netzziele", mw.route_finden(mw.einstellungen_datei(k, "basis"), k["routen"]["cloud"]))
        finally:
            shutil.rmtree(arbeit)


if __name__ == "__main__":
    unittest.main()
