#!/usr/bin/env python3
"""Erzeugt die sichtbaren Fälle des Vertrags Regelebenen (faelle/, erwartet/).
Dazu die Fälle zu setzen und sicht (faelle-setzen/) und zum Schreibweg der Firmenvorgabe (faelle-schreiben/).

Aufruf: python3 -I rust/spec/regelebenen/bau-faelle.py
Jede Erwartung rechnet eine kleine Referenz der Abschnitte 5 bis 7 des README. Jeder Fall trägt zusätzlich
ausgeschriebene Kernwerte; weicht die Referenz davon ab, bricht das Skript mit Exit 1 ab und schreibt nichts.
Formfehler (Stufen 3 bis 12) rechnet die Referenz nicht; ihr Code steht ausgeschrieben im Fall (`form`).
"""
import copy
import hashlib
import json
import re
import shutil
import sys
from pathlib import Path

HIER = Path(__file__).resolve().parent
KENNUNG = re.compile(r"^[a-z0-9][a-z0-9._-]{0,63}$")
PSEUDONYM = re.compile(r"^ps_[0-9a-f]{32}$")  # Personen nur als Pseudonym (A12, B09)
EBENEN = ("firma", "gruppe", "nutzer")

# --- Referenz ---------------------------------------------------------------------------------------------


class Abgelehnt(Exception):
    def __init__(self, code):
        super().__init__(code)
        self.code = code


def kanonisch_hash(obj):
    # RFC 8785 fällt für diese Daten (ASCII-Schlüssel, Ganzzahlen, Texte ohne Escape) mit sortiertem kompaktem JSON zusammen.
    roh = json.dumps(obj, sort_keys=True, separators=(",", ":"), ensure_ascii=False).encode("utf-8")
    return hashlib.sha256(roh).hexdigest()


class Zustand:
    def __init__(self, firma):
        e = firma["einstellung"]
        self.klassen = list(e["klassen"])
        self.pos = {k: i for i, k in enumerate(self.klassen)}
        self.vorgabestufe = e.get("vorgabestufe", self.klassen[-1])
        self.routen = {r["schluessel"]: {"art": r["art"], "klasse": r["klasse"], "gesperrt": False} for r in e["routen"]}
        self.reihe_routen = [r["schluessel"] for r in e["routen"]]
        self.kunden = {k["schluessel"]: {"erlaubt": set(k.get("erlaubt", [])), "verboten": set(k.get("verboten", []))}
                       for k in e["kunden"]}
        self.reihe_kunden = [k["schluessel"] for k in e["kunden"]]
        self.freigaben = {(f["route"], f["kunde"]) for f in e["kundendaten_an_cloud"]["freigaben"]}
        s = firma.get("senkung", {"aus": True, "bestaetigung": False, "arten": []})
        self.senkung = {"aus": s["aus"], "bestaetigung": s["bestaetigung"], "arten": set(s["arten"])}
        self.protokoll = firma.get("protokoll", {"aufbewahrung_tage": 365})
        self.routen_status = firma.get("routen_status", [])
        self.herkunft = {}
        self.hinweise = []
        for st in self.routen_status:
            if st["status"] in ("gesperrt", "evaluierung"):
                self.sperren(st["route"], "firma")
        self.aufraeumen()

    def sperren(self, r, ebene):
        self.routen[r]["gesperrt"] = True
        self.herkunft[("routen", r, "gesperrt")] = ebene

    def gesperrt(self, r):
        return self.routen[r]["gesperrt"]

    def aufraeumen(self):
        weg = {r for r, v in self.routen.items() if v["gesperrt"]}
        for k in self.kunden.values():
            k["erlaubt"] -= weg
            k["verboten"] -= weg
        self.freigaben = {p for p in self.freigaben if p[0] not in weg}

    def listen(self):
        bild = {("kundendaten_an_cloud", "freigaben"): frozenset(self.freigaben),
                ("senkung", "arten"): frozenset(self.senkung["arten"])}
        for k, v in self.kunden.items():
            bild[("kunden", k, "erlaubt")] = frozenset(v["erlaubt"])
            bild[("kunden", k, "verboten")] = frozenset(v["verboten"])
        return bild

    # Bezüge einer Änderung (Stufen 17 bis 19), über den ganzen Regelsatz
    def bezuege(self, regeln):
        routen_refs, kunden_refs, klassen_refs = [], [], []
        for e in regeln.get("routen", []):
            routen_refs.append(e["route"])
            if "klasse" in e:
                klassen_refs.append(e["klasse"])
        for e in regeln.get("kunden", []):
            kunden_refs.append(e["kunde"])
            routen_refs += e.get("erlaubt", []) + e.get("verboten", [])
        for p in regeln.get("freigaben_entfernt", []):
            routen_refs.append(p["route"])
            kunden_refs.append(p["kunde"])
        if any(r not in self.routen for r in routen_refs):
            raise Abgelehnt("ebenen.route_unbekannt")
        if any(k not in self.kunden for k in kunden_refs):
            raise Abgelehnt("ebenen.kunde_unbekannt")
        if any(k not in self.pos for k in klassen_refs):
            raise Abgelehnt("ebenen.klasse_unbekannt")

    def anwenden(self, regeln, ebene, strikt):
        if strikt:
            self.bezuege(regeln)
        vorher = self.listen()

        def hinweis(code, pfad):
            self.hinweise.append({"code": code, "ebene": ebene, "pfad": list(pfad)})

        def lockerung(pfad):
            if strikt:
                raise Abgelehnt("ebenen.lockerung")
            hinweis("ebenen.lockerung_ignoriert", pfad)

        for e in regeln.get("routen", []):
            r = e["route"]
            if r not in self.routen:
                hinweis("ebenen.route_unbekannt_ignoriert", ["routen", r])
                continue
            if self.gesperrt(r):
                if e.get("gesperrt") is False:
                    lockerung(["routen", r, "gesperrt"])
                continue
            if "klasse" in e:
                k = e["klasse"]
                if k not in self.pos:
                    hinweis("ebenen.klasse_unbekannt_gesperrt", ["routen", r, "klasse"])
                    self.sperren(r, ebene)
                    continue
                alt = self.routen[r]["klasse"]
                if self.pos[k] > self.pos[alt]:
                    lockerung(["routen", r, "klasse"])
                elif self.pos[k] < self.pos[alt]:
                    self.routen[r]["klasse"] = k
                    self.herkunft[("routen", r, "klasse")] = ebene
            if e.get("gesperrt") is True:
                self.sperren(r, ebene)
        for e in regeln.get("kunden", []):
            k = e["kunde"]
            if k not in self.kunden:
                hinweis("ebenen.kunde_unbekannt_ignoriert", ["kunden", k])
                continue
            kd = self.kunden[k]
            if "erlaubt" in e:
                neu = set()
                for x in e["erlaubt"]:
                    if x not in self.routen:
                        hinweis("ebenen.route_unbekannt_ignoriert", ["kunden", k, "erlaubt", x])
                    elif self.gesperrt(x):
                        pass
                    elif x not in kd["erlaubt"]:
                        lockerung(["kunden", k, "erlaubt", x])
                    else:
                        neu.add(x)
                kd["erlaubt"] = neu
            for x in e.get("verboten", []):
                if x not in self.routen:
                    hinweis("ebenen.route_unbekannt_ignoriert", ["kunden", k, "verboten", x])
                elif not self.gesperrt(x):
                    kd["verboten"].add(x)
        for p in regeln.get("freigaben_entfernt", []):
            if p["route"] not in self.routen:
                hinweis("ebenen.route_unbekannt_ignoriert", ["kundendaten_an_cloud", "freigaben", p["route"]])
            elif p["kunde"] not in self.kunden:
                hinweis("ebenen.kunde_unbekannt_ignoriert", ["kundendaten_an_cloud", "freigaben", p["kunde"]])
            else:
                self.freigaben.discard((p["route"], p["kunde"]))
        s = regeln.get("senkung", {})
        if "arten" in s:
            neu = set()
            for a in s["arten"]:
                if a not in self.senkung["arten"]:
                    lockerung(["senkung", "arten", a])
                else:
                    neu.add(a)
            self.senkung["arten"] = neu
        for feld in ("aus", "bestaetigung"):
            if feld in s:
                if s[feld] is True and not self.senkung[feld]:
                    self.senkung[feld] = True
                    self.herkunft[("senkung", feld)] = ebene
                elif s[feld] is False and self.senkung[feld]:
                    lockerung(["senkung", feld])
        self.aufraeumen()
        nachher = self.listen()
        for pfad, wert in nachher.items():
            if vorher[pfad] != wert:
                self.herkunft[pfad] = ebene

    def wirksam(self):
        routen = [{"schluessel": r, "art": self.routen[r]["art"], "klasse": self.routen[r]["klasse"]}
                  for r in self.reihe_routen if not self.gesperrt(r)]
        if not routen:
            raise Abgelehnt("ebenen.keine_route")
        einst = {
            "fassung": 1, "klassen": self.klassen, "vorgabestufe": self.vorgabestufe, "routen": routen,
            "kunden": [{"schluessel": k, "erlaubt": sorted(self.kunden[k]["erlaubt"]),
                        "verboten": sorted(self.kunden[k]["verboten"])} for k in self.reihe_kunden],
            "kundendaten_an_cloud": {"vorgabe": "nie", "freigaben": [
                {"route": r, "kunde": k} for r, k in sorted(self.freigaben)]},
        }
        herkunft = []

        def h(pfad, wert):
            herkunft.append({"pfad": list(pfad), "wert": wert, "ebene": self.herkunft.get(tuple(pfad), "firma")})

        for r in self.reihe_routen:
            if self.gesperrt(r):
                h(("routen", r, "gesperrt"), True)
            else:
                h(("routen", r, "klasse"), self.routen[r]["klasse"])
        for k in self.reihe_kunden:
            h(("kunden", k, "erlaubt"), sorted(self.kunden[k]["erlaubt"]))
            h(("kunden", k, "verboten"), sorted(self.kunden[k]["verboten"]))
        h(("kundendaten_an_cloud", "freigaben"), einst["kundendaten_an_cloud"]["freigaben"])
        h(("senkung", "aus"), self.senkung["aus"])
        h(("senkung", "bestaetigung"), self.senkung["bestaetigung"])
        h(("senkung", "arten"), sorted(self.senkung["arten"]))
        return {
            "einstellung": einst,
            "senkung": {"aus": self.senkung["aus"], "bestaetigung": self.senkung["bestaetigung"],
                        "arten": sorted(self.senkung["arten"])},
            "protokoll": self.protokoll,
            "routen_status": self.routen_status,
            "herkunft": herkunft,
            "hinweise": self.hinweise,
        }


def gruppe_von(firma, nutzer):
    treffer = [g["schluessel"] for g in firma["gruppen"] if nutzer in g["mitglieder"]]
    return treffer


def firma_intern(firma):
    """Stufen 13 und 14 der Firmendatei; die Formstufen davor rechnet die Referenz nicht."""
    bekannt = {r["schluessel"] for r in firma["einstellung"]["routen"]}
    if any(st["route"] not in bekannt for st in firma.get("routen_status", [])):
        raise Abgelehnt("ebenen.route_unbekannt")
    gesehen = set()
    for g in firma["gruppen"]:
        for m in g["mitglieder"]:
            if m in gesehen:
                raise Abgelehnt("ebenen.nutzer_mehrfach")
            gesehen.add(m)
    # Stufen 14a und 14b (Anzeigenamen der Gruppen, README 3.1): erst die Gruppe, dann das Doppel
    namen = firma.get("gruppennamen", {})
    if any(k not in {g["schluessel"] for g in firma["gruppen"]} for k in namen):
        raise Abgelehnt("ebenen.gruppe_unbekannt")
    if len(set(namen.values())) != len(namen):
        raise Abgelehnt("ebenen.name_doppelt")


def oben_fuer(stand, nutzer):
    """Firma, Nutzerregel der Firma und Gruppe im Lademodus; Abgelehnt bei einem Fehler der Ladestufen."""
    firma = stand["firma"]
    firma_intern(firma)
    z = Zustand(firma)
    for nr in firma["nutzerregeln"]:
        if nr["nutzer"] == nutzer:
            z.anwenden(nr["regeln"], "firma", strikt=False)
    gruppen = gruppe_von(firma, nutzer)
    if gruppen and gruppen[0] in stand["gruppen"]:
        gd = stand["gruppen"][gruppen[0]]
        if gd.get("ebene") != "gruppe" or gd.get("gruppe") != gruppen[0]:
            raise Abgelehnt("ebenen.ebene_falsch")
        z.anwenden(gd["regeln"], "gruppe", strikt=False)
    return z


def zeige(stand, nutzer):
    try:
        z = oben_fuer(stand, nutzer)
        if nutzer in stand["nutzer"]:
            nd = stand["nutzer"][nutzer]
            if nd.get("ebene") != "nutzer" or nd.get("nutzer") != nutzer:
                raise Abgelehnt("ebenen.ebene_falsch")
            z.anwenden(nd["regeln"], "nutzer", strikt=False)
        return {"wirksam": z.wirksam()}
    except Abgelehnt as a:
        return {"fehler": a.code}


def aendern(stand, wer, datei, form=None):
    ebene = datei.get("ebene") if datei.get("ebene") in EBENEN else None
    ziel = None
    if ebene in ("gruppe", "nutzer"):
        z = datei.get(ebene)
        muster = PSEUDONYM if ebene == "nutzer" else KENNUNG
        ziel = z if isinstance(z, str) and muster.match(z) else None
    if ebene == "firma":
        alt_datei = stand["firma"]
    elif ebene == "gruppe" and ziel:
        alt_datei = stand["gruppen"].get(ziel)
    elif ebene == "nutzer" and ziel:
        alt_datei = stand["nutzer"].get(ziel)
    else:
        alt_datei = None
    code = form
    try:
        if code is None:
            # Fassung 2 (README 15.2, Entscheid des Orchestrators, 27.11.2026): Trägt der Stand admins, ist das die einzige
            # Quelle. Der Dienst leitet daraus die Rolle admin in rollen ab; eine Datei ändert die Admins nie.
            if "admins" in stand:
                admins = list(stand["admins"])
            else:
                admins = [p for p, rollen in stand["firma"]["rollen"].items() if "admin" in rollen]
            if ebene == "firma":
                firma_intern(datei)
                if wer not in admins:
                    raise Abgelehnt("ebenen.nicht_befugt")
                if "admins" in stand and sorted(p for p, r in datei["rollen"].items() if "admin" in r) != sorted(admins):
                    raise Abgelehnt("ebenen.nicht_befugt")
                for nr in datei["nutzerregeln"]:
                    Zustand(datei).anwenden(nr["regeln"], "firma", strikt=True)
            elif ebene == "gruppe":
                if wer not in admins:
                    raise Abgelehnt("ebenen.nicht_befugt")
                if ziel not in [g["schluessel"] for g in stand["firma"]["gruppen"]]:
                    raise Abgelehnt("ebenen.gruppe_unbekannt")
                Zustand(stand["firma"]).anwenden(datei["regeln"], "gruppe", strikt=True)
            else:
                if wer != ziel and wer not in admins:
                    raise Abgelehnt("ebenen.nicht_befugt")
                oben_fuer(stand, ziel).anwenden(datei["regeln"], "nutzer", strikt=True)
    except Abgelehnt as a:
        code = a.code
    # Form aus Vertrag 5, Abschnitt 6.6 (B13); fassung, vorher und zeit setzt die Bibliothek.
    zeile = {"aktionsname": "regel.abgelehnt" if code else "regel.geaendert",
             "alt": kanonisch_hash(alt_datei) if alt_datei is not None else None, "antrag": None, "code": code,
             "ebene": ebene, "ergebnis": "abgelehnt" if code else "geaendert", "handelnd": wer,
             "neu": kanonisch_hash(datei), "pflicht": None, "ziel": ziel if ebene != "firma" else None, "zweiter": None}
    if code is None:
        if ebene == "firma":
            stand["firma"] = copy.deepcopy(datei)
        elif ebene == "gruppe":
            stand["gruppen"][ziel] = copy.deepcopy(datei)
        else:
            stand["nutzer"][ziel] = copy.deepcopy(datei)
    return {"angenommen": code is None, "code": code, "zeile": zeile}


def ausfuehren(fall):
    stand = copy.deepcopy(fall["stand"])
    stand.setdefault("gruppen", {})
    stand.setdefault("nutzer", {})
    ergebnisse = []
    for i, s in enumerate(fall["schritte"]):
        form = fall.get("_form", {}).get(i)
        if "zeige" in s:
            ergebnisse.append({"fehler": form} if form else zeige(stand, s["zeige"]))
        else:
            ergebnisse.append(aendern(stand, s["aendern"]["wer"], s["aendern"]["datei"], form))
    return {"schritte": ergebnisse}


# --- Daten ------------------------------------------------------------------------------------------------

EINST = {
    "fassung": 1,
    "klassen": ["oeffentlich", "intern", "kundendaten"],
    "vorgabestufe": "kundendaten",
    "routen": [
        {"schluessel": "cloud-r", "art": "cloud", "klasse": "intern"},
        {"schluessel": "cloud-s", "art": "cloud", "klasse": "intern"},
        {"schluessel": "lokal-l", "art": "lokal", "klasse": "kundendaten"},
    ],
    "kunden": [
        {"schluessel": "k-beispiel", "erlaubt": ["cloud-r", "lokal-l"], "verboten": []},
        {"schluessel": "k-zwei", "erlaubt": ["lokal-l"], "verboten": []},
    ],
    "kundendaten_an_cloud": {"vorgabe": "nie", "freigaben": [{"route": "cloud-r", "kunde": "k-beispiel"}]},
}
FIRMA = {
    "fassung": 1, "ebene": "firma", "einstellung": EINST,
    "rollen": {"ps_00000000000000000000000000000b01": ["admin"], "ps_00000000000000000000000000000b02": ["admin"]},
    "gruppen": [{"schluessel": "g-eins", "mitglieder": ["ps_00000000000000000000000000000c01"]},
                {"schluessel": "g-zwei", "mitglieder": ["ps_00000000000000000000000000000c02"]}],
    "nutzerregeln": [],
    "senkung": {"aus": False, "bestaetigung": False, "arten": ["bedienwissen", "quellenauszug", "regeln", "vorlagen"]},
}


def firma(**felder):
    f = copy.deepcopy(FIRMA)
    f.update(copy.deepcopy(felder))
    return f


def gruppe(g, regeln):
    return {"fassung": 1, "ebene": "gruppe", "gruppe": g, "regeln": regeln}


def nutzer(n, regeln):
    return {"fassung": 1, "ebene": "nutzer", "nutzer": n, "regeln": regeln}


def Z(n):
    return {"zeige": n}


def A(wer, datei):
    return {"aendern": {"wer": wer, "datei": datei}}


# Kernwerte: Prüffunktionen auf das Ergebnis eines Schritts
def klasse(r):
    def f(e):
        for x in e["wirksam"]["einstellung"]["routen"]:
            if x["schluessel"] == r:
                return x["klasse"]
        return "gesperrt"
    return f


def herkunft(*pfad):
    def f(e):
        for h in e["wirksam"]["herkunft"]:
            if h["pfad"] == list(pfad):
                return h["ebene"]
        return None
    return f


def kunde(k, feld):
    def f(e):
        for x in e["wirksam"]["einstellung"]["kunden"]:
            if x["schluessel"] == k:
                return x[feld]
        return None
    return f


def code(e):
    return e.get("code", e.get("fehler"))


def angenommen(e):
    return e["angenommen"]


def hinweise(e):
    return sorted(h["code"] for h in e["wirksam"]["hinweise"])


def senkung(feld):
    return lambda e: e["wirksam"]["senkung"][feld]


def freigaben(e):
    return e["wirksam"]["einstellung"]["kundendaten_an_cloud"]["freigaben"]


FAELLE = []


def fall(name, anforderungen, beschreibung, stand, schritte, kern, form=None):
    FAELLE.append({"name": name, "anforderungen": anforderungen, "beschreibung": beschreibung,
                   "stand": stand, "schritte": schritte, "_kern": kern, "_form": form or {}})


ST = {"firma": FIRMA}

# Anforderungen als Ganzes
U_S_GESPERRT = firma(nutzerregeln=[{"nutzer": "ps_00000000000000000000000000000c01", "regeln": {"routen": [{"route": "cloud-s", "gesperrt": True}]}}])
fall("a26-ausgangslage", ["A26"],
     "Firmenregel cloud-r höchstens intern; u und v in verschiedenen Gruppen; Admin sperrt cloud-s nur für u; u verschärft cloud-r auf oeffentlich, dann versucht u kundendaten",
     ST,
     [A("ps_00000000000000000000000000000b01", U_S_GESPERRT),
      A("ps_00000000000000000000000000000c01", nutzer("ps_00000000000000000000000000000c01", {"routen": [{"route": "cloud-r", "klasse": "oeffentlich"}]})),
      A("ps_00000000000000000000000000000c01", nutzer("ps_00000000000000000000000000000c01", {"routen": [{"route": "cloud-r", "klasse": "kundendaten"}]})),
      Z("ps_00000000000000000000000000000c01"), Z("ps_00000000000000000000000000000c02")],
     [(0, angenommen, True), (1, angenommen, True), (2, code, "ebenen.lockerung"),
      (3, klasse("cloud-r"), "oeffentlich"), (3, herkunft("routen", "cloud-r", "klasse"), "nutzer"),
      (3, klasse("cloud-s"), "gesperrt"), (3, herkunft("routen", "cloud-s", "gesperrt"), "firma"),
      (4, klasse("cloud-r"), "intern"), (4, klasse("cloud-s"), "intern")])

fall("a27-admins", ["A27", "A135"],
     "Admin 1 ändert die Gruppe g-eins; ein Mitglied sieht den Stand ohne eigenen Schritt; u versucht dieselbe Änderung; Admin 1 legt einen dritten Admin an, der dann ändert",
     ST,
     [A("ps_00000000000000000000000000000b01", gruppe("g-eins", {"routen": [{"route": "cloud-s", "klasse": "oeffentlich"}]})),
      Z("ps_00000000000000000000000000000c01"),
      A("ps_00000000000000000000000000000c01", gruppe("g-eins", {"routen": [{"route": "cloud-s", "klasse": "oeffentlich"}]})),
      A("ps_00000000000000000000000000000b01", firma(rollen={"ps_00000000000000000000000000000b01": ["admin"], "ps_00000000000000000000000000000b02": ["admin"], "ps_00000000000000000000000000000b03": ["admin"]})),
      A("ps_00000000000000000000000000000b03", gruppe("g-eins", {})),
      Z("ps_00000000000000000000000000000c01")],
     [(0, angenommen, True), (1, klasse("cloud-s"), "oeffentlich"), (2, code, "ebenen.nicht_befugt"),
      (3, angenommen, True), (4, angenommen, True), (5, klasse("cloud-s"), "intern")])

fall("a28-herkunft", ["A28"],
     "cloud-s kommt von der Gruppe, lokal-l vom Nutzer, cloud-r von der Firma; danach sperrt ein Admin cloud-s in der Gruppe",
     {"firma": FIRMA,
      "gruppen": {"g-eins": gruppe("g-eins", {"routen": [{"route": "cloud-s", "klasse": "oeffentlich"}]})},
      "nutzer": {"ps_00000000000000000000000000000c01": nutzer("ps_00000000000000000000000000000c01", {"routen": [{"route": "lokal-l", "klasse": "intern"}]})}},
     [Z("ps_00000000000000000000000000000c01"),
      A("ps_00000000000000000000000000000b02", gruppe("g-eins", {"routen": [{"route": "cloud-s", "gesperrt": True}]})),
      Z("ps_00000000000000000000000000000c01")],
     [(0, herkunft("routen", "cloud-s", "klasse"), "gruppe"), (0, herkunft("routen", "lokal-l", "klasse"), "nutzer"),
      (0, herkunft("routen", "cloud-r", "klasse"), "firma"), (1, angenommen, True),
      (2, klasse("cloud-s"), "gesperrt"), (2, herkunft("routen", "cloud-s", "gesperrt"), "gruppe")])

fall("a41-senkung", ["A41", "A39"],
     "Firmenliste mit vier Arten; g-eins streicht eine, versucht dann eine fünfte; u schaltet ab; v verlangt Bestätigung",
     ST,
     [A("ps_00000000000000000000000000000b01", gruppe("g-eins", {"senkung": {"arten": ["bedienwissen", "regeln", "vorlagen"]}})),
      A("ps_00000000000000000000000000000b01", gruppe("g-eins", {"senkung": {"arten": ["bedienwissen", "regeln", "vorlagen", "vertraege"]}})),
      A("ps_00000000000000000000000000000c01", nutzer("ps_00000000000000000000000000000c01", {"senkung": {"aus": True}})),
      A("ps_00000000000000000000000000000c02", nutzer("ps_00000000000000000000000000000c02", {"senkung": {"bestaetigung": True}})),
      Z("ps_00000000000000000000000000000c01"), Z("ps_00000000000000000000000000000c02")],
     [(0, angenommen, True), (1, code, "ebenen.lockerung"), (2, angenommen, True), (3, angenommen, True),
      (4, senkung("arten"), ["bedienwissen", "regeln", "vorlagen"]), (4, senkung("aus"), True),
      (4, herkunft("senkung", "arten"), "gruppe"), (4, herkunft("senkung", "aus"), "nutzer"),
      (5, senkung("arten"), ["bedienwissen", "quellenauszug", "regeln", "vorlagen"]),
      (5, senkung("bestaetigung"), True), (5, senkung("aus"), False)])

STATUS = [{"route": "cloud-s", "status": "gesperrt", "grund": "Evaluierung laeuft", "seit": "2026-11-06",
           "freigabe_durch": "it-leitung", "zone": "z2"}]
fall("a45-routenstatus", ["A45"],
     "cloud-s ist gesperrt mit Grund, Datum, Freigebendem und Zone; u versucht den Status zu setzen; der Admin gibt frei",
     {"firma": firma(routen_status=STATUS)},
     [Z("ps_00000000000000000000000000000c01"),
      A("ps_00000000000000000000000000000c01", nutzer("ps_00000000000000000000000000000c01", {"routen_status": [dict(STATUS[0], status="frei")]})),
      A("ps_00000000000000000000000000000c01", nutzer("ps_00000000000000000000000000000c01", {"routen": [{"route": "cloud-s", "gesperrt": False}]})),
      A("ps_00000000000000000000000000000b01", firma(routen_status=[dict(STATUS[0], status="frei", grund="Evaluierung abgeschlossen")])),
      Z("ps_00000000000000000000000000000c01")],
     [(0, klasse("cloud-s"), "gesperrt"), (0, lambda e: e["wirksam"]["routen_status"], STATUS),
      (0, kunde("k-beispiel", "erlaubt"), ["cloud-r", "lokal-l"]),
      (1, code, "ebenen.schluessel_unbekannt"), (2, code, "ebenen.lockerung"), (3, angenommen, True),
      (4, klasse("cloud-s"), "intern")],
     form={1: "ebenen.schluessel_unbekannt"})

fall("a45-freigabe-person", ["A45", "A12"],
     "freigabe_durch nennt eine Rolle der Firma, nie eine Person: ein Pseudonym dort ist ein Formfehler",
     ST,
     [A("ps_00000000000000000000000000000b01", firma(routen_status=[dict(STATUS[0], freigabe_durch="ps_00000000000000000000000000000b01")])),
      A("ps_00000000000000000000000000000b01", firma(routen_status=STATUS))],
     [(0, code, "ebenen.kennung_form"), (1, angenommen, True)],
     form={0: "ebenen.kennung_form"})

fall("a103-protokoll", ["A103", "A102"],
     "ohne Angabe gelten Aufbewahrung 365 Tage; der Admin stellt 0 ein (nichts löschen); eine Gruppe kann das Feld nicht setzen; das Feld einsicht gibt es hier nicht mehr (B08, es gehört der Stelle)",
     ST,
     [Z("ps_00000000000000000000000000000c01"),
      A("ps_00000000000000000000000000000b01", firma(protokoll={"aufbewahrung_tage": 0})),
      Z("ps_00000000000000000000000000000c01"),
      A("ps_00000000000000000000000000000b01", gruppe("g-eins", {"protokoll": {"aufbewahrung_tage": 1}})),
      A("ps_00000000000000000000000000000b01", firma(protokoll={"aufbewahrung_tage": 30, "einsicht": "rolle"}))],
     [(0, lambda e: e["wirksam"]["protokoll"], {"aufbewahrung_tage": 365}), (1, angenommen, True),
      (2, lambda e: e["wirksam"]["protokoll"]["aufbewahrung_tage"], 0), (3, code, "ebenen.schluessel_unbekannt"),
      (4, code, "ebenen.schluessel_unbekannt")],
     form={3: "ebenen.schluessel_unbekannt", 4: "ebenen.schluessel_unbekannt"})

EINE = firma(gruppen=[])
del EINE["senkung"]
fall("eine-ebene", ["A26"],
     "nur die Firma, keine Gruppen, keine Nutzerdatei: die wirksame Einstellung ist die eingebettete nach Vertrag 2 Fassung 1",
     {"firma": EINE}, [Z("ps_00000000000000000000000000000c01")],
     [(0, lambda e: e["wirksam"]["einstellung"], EINST), (0, senkung("aus"), True)])

# Verschärfung je Feldart
fall("verschaerfen-klasse", ["A26"], "der Nutzer senkt die Klasse von lokal-l auf intern", ST,
     [A("ps_00000000000000000000000000000c01", nutzer("ps_00000000000000000000000000000c01", {"routen": [{"route": "lokal-l", "klasse": "intern"}]})), Z("ps_00000000000000000000000000000c01")],
     [(0, angenommen, True), (1, klasse("lokal-l"), "intern")])
fall("verschaerfen-route-gesperrt", ["A26"],
     "der Nutzer sperrt lokal-l; sie fällt auch aus erlaubt beider Kunden", ST,
     [A("ps_00000000000000000000000000000c01", nutzer("ps_00000000000000000000000000000c01", {"routen": [{"route": "lokal-l", "gesperrt": True}]})), Z("ps_00000000000000000000000000000c01")],
     [(0, angenommen, True), (1, klasse("lokal-l"), "gesperrt"), (1, kunde("k-beispiel", "erlaubt"), ["cloud-r"]),
      (1, kunde("k-zwei", "erlaubt"), []), (1, herkunft("kunden", "k-zwei", "erlaubt"), "nutzer")])
fall("verschaerfen-erlaubt-kuerzer", ["A26", "A51"], "die Gruppe kürzt erlaubt von k-beispiel auf lokal-l", ST,
     [A("ps_00000000000000000000000000000b01", gruppe("g-eins", {"kunden": [{"kunde": "k-beispiel", "erlaubt": ["lokal-l"]}]})), Z("ps_00000000000000000000000000000c01"), Z("ps_00000000000000000000000000000c02")],
     [(0, angenommen, True), (1, kunde("k-beispiel", "erlaubt"), ["lokal-l"]),
      (1, herkunft("kunden", "k-beispiel", "erlaubt"), "gruppe"), (2, kunde("k-beispiel", "erlaubt"), ["cloud-r", "lokal-l"])])
fall("verschaerfen-verboten-laenger", ["A26", "A51"], "der Nutzer verbietet cloud-s für k-beispiel", ST,
     [A("ps_00000000000000000000000000000c01", nutzer("ps_00000000000000000000000000000c01", {"kunden": [{"kunde": "k-beispiel", "verboten": ["cloud-s"]}]})), Z("ps_00000000000000000000000000000c01")],
     [(0, angenommen, True), (1, kunde("k-beispiel", "verboten"), ["cloud-s"]),
      (1, herkunft("kunden", "k-beispiel", "verboten"), "nutzer")])
fall("verschaerfen-freigabe-entfernt", ["A26", "A50"], "die Gruppe entfernt die Freigabe cloud-r für k-beispiel", ST,
     [A("ps_00000000000000000000000000000b01", gruppe("g-eins", {"freigaben_entfernt": [{"route": "cloud-r", "kunde": "k-beispiel"}]})), Z("ps_00000000000000000000000000000c01")],
     [(0, angenommen, True), (1, freigaben, []), (1, herkunft("kundendaten_an_cloud", "freigaben"), "gruppe")])
fall("verschaerfen-bestaetigung", ["A41"], "der Nutzer verlangt Bestätigung vor jeder Senkung", ST,
     [A("ps_00000000000000000000000000000c01", nutzer("ps_00000000000000000000000000000c01", {"senkung": {"bestaetigung": True}})), Z("ps_00000000000000000000000000000c01")],
     [(0, angenommen, True), (1, senkung("bestaetigung"), True)])
fall("verschaerfen-gleichstand", ["A28"],
     "der Nutzer setzt cloud-r auf intern, also gleich der Firma: angenommen, Herkunft bleibt firma", ST,
     [A("ps_00000000000000000000000000000c01", nutzer("ps_00000000000000000000000000000c01", {"routen": [{"route": "cloud-r", "klasse": "intern"}]})), Z("ps_00000000000000000000000000000c01")],
     [(0, angenommen, True), (1, herkunft("routen", "cloud-r", "klasse"), "firma")])
fall("nutzer-ruecknahme", ["A26"],
     "der Nutzer verschärft cloud-r auf oeffentlich und nimmt das zurück; die Grenze ist die Ebene darüber", ST,
     [A("ps_00000000000000000000000000000c01", nutzer("ps_00000000000000000000000000000c01", {"routen": [{"route": "cloud-r", "klasse": "oeffentlich"}]})),
      A("ps_00000000000000000000000000000c01", nutzer("ps_00000000000000000000000000000c01", {})), Z("ps_00000000000000000000000000000c01")],
     [(0, angenommen, True), (1, angenommen, True), (2, klasse("cloud-r"), "intern")])

# Lockerung je Feldart: abgelehnt, Stand unverändert
fall("lockerung-klasse-hoeher", ["A26"], "der Nutzer hebt cloud-r auf kundendaten: abgelehnt, der Stand bleibt", ST,
     [A("ps_00000000000000000000000000000c01", nutzer("ps_00000000000000000000000000000c01", {"routen": [{"route": "cloud-r", "klasse": "kundendaten"}]})), Z("ps_00000000000000000000000000000c01")],
     [(0, code, "ebenen.lockerung"), (1, klasse("cloud-r"), "intern"), (1, hinweise, [])])
fall("lockerung-gesperrt-false", ["A26", "A45"], "die Firma sperrt cloud-s; der Nutzer setzt gesperrt false",
     {"firma": firma(routen_status=STATUS)},
     [A("ps_00000000000000000000000000000c01", nutzer("ps_00000000000000000000000000000c01", {"routen": [{"route": "cloud-s", "gesperrt": False}]})), Z("ps_00000000000000000000000000000c01")],
     [(0, code, "ebenen.lockerung"), (1, klasse("cloud-s"), "gesperrt")])
fall("lockerung-erlaubt-mehr", ["A26", "A51"], "der Nutzer erlaubt cloud-r für k-zwei", ST,
     [A("ps_00000000000000000000000000000c01", nutzer("ps_00000000000000000000000000000c01", {"kunden": [{"kunde": "k-zwei", "erlaubt": ["cloud-r", "lokal-l"]}]})), Z("ps_00000000000000000000000000000c01")],
     [(0, code, "ebenen.lockerung"), (1, kunde("k-zwei", "erlaubt"), ["lokal-l"])])
fall("lockerung-freigabe-hinzu", ["A50"], "der Nutzer versucht eine Freigabe hinzuzufügen; das Feld gibt es nicht", ST,
     [A("ps_00000000000000000000000000000c01", nutzer("ps_00000000000000000000000000000c01", {"freigaben": [{"route": "cloud-s", "kunde": "k-zwei"}]})), Z("ps_00000000000000000000000000000c01")],
     [(0, code, "ebenen.schluessel_unbekannt"), (1, freigaben, [{"route": "cloud-r", "kunde": "k-beispiel"}])],
     form={0: "ebenen.schluessel_unbekannt"})
fall("lockerung-aus-false", ["A41"], "die Firma schaltet die Senkung aus; die Gruppe setzt aus false",
     {"firma": firma(senkung={"aus": True, "bestaetigung": False, "arten": ["regeln"]})},
     [A("ps_00000000000000000000000000000b01", gruppe("g-eins", {"senkung": {"aus": False}})), Z("ps_00000000000000000000000000000c01")],
     [(0, code, "ebenen.lockerung"), (1, senkung("aus"), True)])
fall("lockerung-gegen-gruppe", ["A26"],
     "die Gruppe senkt cloud-r auf oeffentlich; der Nutzer setzt intern (gleich der Firma, lockerer als die Gruppe)",
     {"firma": FIRMA, "gruppen": {"g-eins": gruppe("g-eins", {"routen": [{"route": "cloud-r", "klasse": "oeffentlich"}]})}},
     [A("ps_00000000000000000000000000000c01", nutzer("ps_00000000000000000000000000000c01", {"routen": [{"route": "cloud-r", "klasse": "intern"}]})), Z("ps_00000000000000000000000000000c01")],
     [(0, code, "ebenen.lockerung"), (1, klasse("cloud-r"), "oeffentlich")])
fall("lockerung-gegen-nutzerregel-der-firma", ["A26", "A128"],
     "die Firma setzt für u cloud-r auf oeffentlich; u setzt intern: abgelehnt, Herkunft bleibt firma",
     {"firma": firma(nutzerregeln=[{"nutzer": "ps_00000000000000000000000000000c01", "regeln": {"routen": [{"route": "cloud-r", "klasse": "oeffentlich"}]}}])},
     [A("ps_00000000000000000000000000000c01", nutzer("ps_00000000000000000000000000000c01", {"routen": [{"route": "cloud-r", "klasse": "intern"}]})), Z("ps_00000000000000000000000000000c01"), Z("ps_00000000000000000000000000000c02")],
     [(0, code, "ebenen.lockerung"), (1, klasse("cloud-r"), "oeffentlich"),
      (1, herkunft("routen", "cloud-r", "klasse"), "firma"), (2, klasse("cloud-r"), "intern")])
fall("lockerung-nutzerregel-in-firmendatei", ["A26"],
     "ein Admin reicht eine Nutzerregel ein, die lockerer ist als die Firmengrundregel", ST,
     [A("ps_00000000000000000000000000000b01", firma(nutzerregeln=[{"nutzer": "ps_00000000000000000000000000000c01", "regeln": {"routen": [{"route": "cloud-r", "klasse": "kundendaten"}]}}])),
      Z("ps_00000000000000000000000000000c01")],
     [(0, code, "ebenen.lockerung"), (1, klasse("cloud-r"), "intern")])

# Laden: veraltete Angaben ergeben den strengeren Wert und einen Hinweis
fall("laden-veraltet-lockerer", ["A26"],
     "die Nutzerdatei nennt cloud-r kundendaten (nach einer Firmenänderung lockerer als oben): es gilt intern, mit Hinweis",
     {"firma": FIRMA, "nutzer": {"ps_00000000000000000000000000000c01": nutzer("ps_00000000000000000000000000000c01", {"routen": [{"route": "cloud-r", "klasse": "kundendaten"}],
                                                                       "kunden": [{"kunde": "k-zwei", "erlaubt": ["cloud-s", "lokal-l"]}]})}},
     [Z("ps_00000000000000000000000000000c01")],
     [(0, klasse("cloud-r"), "intern"), (0, kunde("k-zwei", "erlaubt"), ["lokal-l"]),
      (0, hinweise, ["ebenen.lockerung_ignoriert", "ebenen.lockerung_ignoriert"])])
fall("laden-klasse-unbekannt-sperrt", ["A26", "A42"],
     "die Nutzerdatei nennt für cloud-r eine Klasse, die es nicht mehr gibt: cloud-r ist für u gesperrt",
     {"firma": FIRMA, "nutzer": {"ps_00000000000000000000000000000c01": nutzer("ps_00000000000000000000000000000c01", {"routen": [{"route": "cloud-r", "klasse": "geheim"}]})}},
     [Z("ps_00000000000000000000000000000c01"), Z("ps_00000000000000000000000000000c02")],
     [(0, klasse("cloud-r"), "gesperrt"), (0, hinweise, ["ebenen.klasse_unbekannt_gesperrt"]),
      (0, freigaben, []), (1, klasse("cloud-r"), "intern")])
fall("laden-bezug-unbekannt", ["A26"],
     "die Gruppendatei nennt eine Route und einen Kunden, die es nicht mehr gibt: wirkungslos, mit Hinweis",
     {"firma": FIRMA, "gruppen": {"g-eins": gruppe("g-eins", {"routen": [{"route": "alt-route", "gesperrt": True}],
                                                             "kunden": [{"kunde": "k-alt", "verboten": ["cloud-r"]}]})}},
     [Z("ps_00000000000000000000000000000c01")],
     [(0, klasse("cloud-r"), "intern"),
      (0, hinweise, ["ebenen.kunde_unbekannt_ignoriert", "ebenen.route_unbekannt_ignoriert"])])

# Fail closed beim Laden
fall("laden-nutzerdatei-ungueltig", ["A26", "A139"],
     "die Nutzerdatei von u hat einen unbekannten Schlüssel: u bekommt keine Einstellung, v ist nicht betroffen",
     {"firma": FIRMA, "nutzer": {"ps_00000000000000000000000000000c01": dict(nutzer("ps_00000000000000000000000000000c01", {}), notiz="x")}},
     [Z("ps_00000000000000000000000000000c01"), Z("ps_00000000000000000000000000000c02")],
     [(0, code, "ebenen.schluessel_unbekannt"), (1, klasse("cloud-r"), "intern")],
     form={0: "ebenen.schluessel_unbekannt"})
fall("laden-gruppendatei-falscher-platz", ["A26"],
     "auf dem Platz von g-eins liegt die Datei der Gruppe g-zwei",
     {"firma": FIRMA, "gruppen": {"g-eins": gruppe("g-zwei", {})}},
     [Z("ps_00000000000000000000000000000c01"), Z("ps_00000000000000000000000000000c02")],
     [(0, code, "ebenen.ebene_falsch"), (1, klasse("cloud-r"), "intern")])
fall("laden-einstellung-ungueltig", ["A26"],
     "die eingebettete Einstellung nennt eine unbekannte Klasse: der Code von Vertrag 2 geht unverändert durch",
     {"firma": firma(einstellung=dict(EINST, routen=[{"schluessel": "cloud-r", "art": "cloud", "klasse": "geheim"}],
                                      kunden=[], kundendaten_an_cloud={"vorgabe": "nie", "freigaben": []}))},
     [Z("ps_00000000000000000000000000000c01")],
     [(0, code, "einst.klasse_unbekannt")],
     form={0: "einst.klasse_unbekannt"})
fall("laden-nutzer-mehrfach", ["A26"], "u steht in zwei Gruppen",
     {"firma": firma(gruppen=[{"schluessel": "g-eins", "mitglieder": ["ps_00000000000000000000000000000c01"]},
                              {"schluessel": "g-zwei", "mitglieder": ["ps_00000000000000000000000000000c01", "ps_00000000000000000000000000000c02"]}])},
     [Z("ps_00000000000000000000000000000c02")],
     [(0, code, "ebenen.nutzer_mehrfach")])
C01 = "ps_00000000000000000000000000000c01"
B01 = "ps_00000000000000000000000000000b01"
NAMEN = {"g-eins": "Gruppe Entwicklung", "g-zwei": "Vertrieb"}
fall("laden-gruppennamen", ["A26"],
     "die Firmendatei gibt beiden Gruppen einen Anzeigenamen: sie lädt wie ohne Namen, die wirksame Regel bleibt gleich",
     {"firma": firma(gruppennamen=NAMEN)},
     [Z(C01)],
     [(0, klasse("cloud-r"), "intern")])
fall("laden-gruppenname-ohne-gruppe", ["A26"],
     "ein Anzeigename für eine Gruppe, die nicht in gruppen steht: Ladefehler",
     {"firma": firma(gruppennamen={"g-eins": "Gruppe Entwicklung", "g-drei": "Es gibt sie nicht"})},
     [Z(C01)],
     [(0, code, "ebenen.gruppe_unbekannt")])
fall("laden-gruppenname-doppelt", ["A26"],
     "zwei Gruppen tragen denselben Anzeigenamen: Ladefehler",
     {"firma": firma(gruppennamen={"g-eins": "Vertrieb", "g-zwei": "Vertrieb"})},
     [Z(C01)],
     [(0, code, "ebenen.name_doppelt")])
fall("gruppennamen-form", ["A26"],
     "Anzeigenamen in einer eingereichten Firmendatei: ein Schlüssel ohne Kennungsform, ein leerer, ein zu langer und ein Name mit Steuerzeichen, "
     "ein Name und das Objekt vom falschen Typ sind Formfehler; ein Name mit genau 64 Zeichen wird angenommen; danach ein Name ohne Gruppe und ein Doppel",
     ST,
     [A(B01, firma(gruppennamen={"G Eins": "Entwicklung"})),
      A(B01, firma(gruppennamen={"g-eins": ""})),
      A(B01, firma(gruppennamen={"g-eins": "x" * 65})),
      A(B01, firma(gruppennamen={"g-eins": "Entwick\nlung"})),
      A(B01, firma(gruppennamen={"g-eins": 5})),
      A(B01, firma(gruppennamen=["g-eins"])),
      A(B01, firma(gruppennamen={"g-eins": "\u00e4" * 64})),
      A(B01, firma(gruppennamen={"g-drei": "Es gibt sie nicht"})),
      A(B01, firma(gruppennamen={"g-eins": "Vertrieb", "g-zwei": "Vertrieb"}))],
     [(0, code, "ebenen.kennung_form"), (1, code, "ebenen.wert_ungueltig"), (2, code, "ebenen.wert_ungueltig"),
      (3, code, "ebenen.wert_ungueltig"), (4, code, "ebenen.typ_falsch"), (5, code, "ebenen.typ_falsch"),
      (6, angenommen, True), (7, code, "ebenen.gruppe_unbekannt"), (8, code, "ebenen.name_doppelt")],
     form={0: "ebenen.kennung_form", 1: "ebenen.wert_ungueltig", 2: "ebenen.wert_ungueltig", 3: "ebenen.wert_ungueltig",
           4: "ebenen.typ_falsch", 5: "ebenen.typ_falsch"})
fall("laden-keine-route", ["A26", "A42"],
     "u sperrt alle drei Routen: keine Einstellung, der Aufrufer startet nichts",
     {"firma": FIRMA, "nutzer": {"ps_00000000000000000000000000000c01": nutzer("ps_00000000000000000000000000000c01", {"routen": [
         {"route": "cloud-r", "gesperrt": True}, {"route": "cloud-s", "gesperrt": True}, {"route": "lokal-l", "gesperrt": True}]})}},
     [Z("ps_00000000000000000000000000000c01")],
     [(0, code, "ebenen.keine_route")])

# Befugnis und Bezüge der Änderung
fall("befugnis-selbst-admin", ["A27", "A135"],
     "u reicht eine Firmendatei ein, die u als Admin nennt: abgelehnt, die gespeicherte Datei entscheidet", ST,
     [A("ps_00000000000000000000000000000c01", firma(rollen={"ps_00000000000000000000000000000b01": ["admin"], "ps_00000000000000000000000000000b02": ["admin"], "ps_00000000000000000000000000000c01": ["admin"]})),
      A("ps_00000000000000000000000000000c01", gruppe("g-eins", {}))],
     [(0, code, "ebenen.nicht_befugt"), (1, code, "ebenen.nicht_befugt")])
fall("befugnis-fremde-nutzerdatei", ["A27"], "u schreibt die Nutzerdatei von v", ST,
     [A("ps_00000000000000000000000000000c01", nutzer("ps_00000000000000000000000000000c02", {"routen": [{"route": "cloud-r", "klasse": "oeffentlich"}]})), Z("ps_00000000000000000000000000000c02")],
     [(0, code, "ebenen.nicht_befugt"), (1, klasse("cloud-r"), "intern")])
fall("befugnis-admin-nutzerdatei", ["A27"],
     "ein Admin verschärft die Nutzerdatei von u; eine Lockerung lehnt die Prüfung auch beim Admin ab", ST,
     [A("ps_00000000000000000000000000000b02", nutzer("ps_00000000000000000000000000000c01", {"routen": [{"route": "cloud-r", "klasse": "oeffentlich"}]})),
      A("ps_00000000000000000000000000000b02", nutzer("ps_00000000000000000000000000000c01", {"routen": [{"route": "cloud-r", "klasse": "kundendaten"}]})),
      Z("ps_00000000000000000000000000000c01")],
     [(0, angenommen, True), (1, code, "ebenen.lockerung"), (2, klasse("cloud-r"), "oeffentlich")])
fall("firma-ohne-admin", ["A27"], "ein Admin reicht eine Firmendatei ohne Admin ein", ST,
     [A("ps_00000000000000000000000000000b01", firma(rollen={"ps_00000000000000000000000000000b01": ["einsicht"]})), A("ps_00000000000000000000000000000b02", gruppe("g-eins", {})),
      A("ps_00000000000000000000000000000b01", firma(rollen={}))],
     [(0, code, "ebenen.anzahl"), (1, angenommen, True), (2, code, "ebenen.anzahl")],
     form={0: "ebenen.anzahl", 2: "ebenen.anzahl"})
# Fassung 2: eine Quelle der Admins (README 15.2; Entscheid des Orchestrators, 27.11.2026). Der Stand trägt admins aus der
# Kontenliste der Firmenvorgabe; die Rolle admin in rollen folgt ihr, eine eingereichte Datei ändert sie nie.
_B = ["ps_00000000000000000000000000000b01", "ps_00000000000000000000000000000b02"]
fall("admins-eine-quelle", ["A27", "E1", "B09"],
     "der Stand nennt die Admins aus der Kontenliste; Admin 1 reicht eine Firmendatei mit einem dritten Admin und eine ohne Admin 2 ein: "
     "beide abgelehnt; mit denselben Admins und einer Rolle einsicht angenommen; der dritte ändert danach keine Gruppe",
     {"firma": FIRMA, "admins": _B},
     [A("ps_00000000000000000000000000000b01", firma(rollen={_B[0]: ["admin"], _B[1]: ["admin"], "ps_00000000000000000000000000000b03": ["admin"]})),
      A("ps_00000000000000000000000000000b01", firma(rollen={_B[0]: ["admin"], _B[1]: ["einsicht"]})),
      A("ps_00000000000000000000000000000b01", firma(rollen={_B[0]: ["admin", "einsicht"], _B[1]: ["admin"],
                                                              "ps_00000000000000000000000000000c02": ["einsicht"]})),
      A("ps_00000000000000000000000000000b03", gruppe("g-eins", {})),
      A("ps_00000000000000000000000000000b02", gruppe("g-eins", {}))],
     [(0, code, "ebenen.nicht_befugt"), (1, code, "ebenen.nicht_befugt"), (2, angenommen, True),
      (3, code, "ebenen.nicht_befugt"), (4, angenommen, True)])
fall("rollen-form", ["A27", "A12"],
     "Rollen der Firmendatei: ein Name statt eines Pseudonyms, eine unbekannte Rolle, ein Doppel und das alte Feld admins sind Formfehler",
     ST,
     [A("ps_00000000000000000000000000000b01", firma(rollen={"ps_00000000000000000000000000000b01": ["admin"], "max.beispiel": ["einsicht"]})),
      A("ps_00000000000000000000000000000b01", firma(rollen={"ps_00000000000000000000000000000b01": ["admin", "root"]})),
      A("ps_00000000000000000000000000000b01", firma(rollen={"ps_00000000000000000000000000000b01": ["admin", "admin"]})),
      A("ps_00000000000000000000000000000b01", firma(admins=["ps_00000000000000000000000000000b01"]))],
     [(0, code, "ebenen.kennung_form"), (1, code, "ebenen.wert_ungueltig"), (2, code, "ebenen.kennung_doppelt"),
      (3, code, "ebenen.schluessel_unbekannt")],
     form={0: "ebenen.kennung_form", 1: "ebenen.wert_ungueltig", 2: "ebenen.kennung_doppelt", 3: "ebenen.schluessel_unbekannt"})
fall("gruppe-unbekannt", ["A27"], "ein Admin schreibt eine Gruppe, die die Firma nicht kennt", ST,
     [A("ps_00000000000000000000000000000b01", gruppe("g-drei", {}))],
     [(0, code, "ebenen.gruppe_unbekannt")])
fall("aendern-bezug-unbekannt", ["A26"],
     "der Nutzer nennt eine unbekannte Route, dann einen unbekannten Kunden, dann eine unbekannte Klasse; die Bezüge gehen der Lockerung vor", ST,
     [A("ps_00000000000000000000000000000c01", nutzer("ps_00000000000000000000000000000c01", {"routen": [{"route": "cloud-r", "klasse": "kundendaten"}, {"route": "neu-x", "gesperrt": True}]})),
      A("ps_00000000000000000000000000000c01", nutzer("ps_00000000000000000000000000000c01", {"kunden": [{"kunde": "k-neu", "verboten": ["cloud-r"]}]})),
      A("ps_00000000000000000000000000000c01", nutzer("ps_00000000000000000000000000000c01", {"routen": [{"route": "cloud-r", "klasse": "geheim"}]}))],
     [(0, code, "ebenen.route_unbekannt"), (1, code, "ebenen.kunde_unbekannt"), (2, code, "ebenen.klasse_unbekannt")])
fall("nutzer-senkung-arten", ["A41"], "der Nutzer versucht, die Arten zu setzen; das darf nur die Gruppe", ST,
     [A("ps_00000000000000000000000000000c01", nutzer("ps_00000000000000000000000000000c01", {"senkung": {"arten": ["regeln"]}}))],
     [(0, code, "ebenen.schluessel_unbekannt")],
     form={0: "ebenen.schluessel_unbekannt"})


# --- Fassung 2: Einstellungen im Lauf (Nachtrag 26.11.2026, README Abschnitt 15) --------------------------
# Referenz von setzen() und sicht(). Die Fälle stehen in faelle-setzen/ und erwartet-setzen/.

MODELL = re.compile(r"^[A-Za-z0-9._:/@+-]{1,128}$")
GRUPPE_EBENE = re.compile(r"^gruppe ([a-z0-9][a-z0-9._-]{0,63})$")
HARNESSES = ("claude", "copilot", "pi", "opencode")
# Werte je Harness, wörtlich aus der Hilfe der Programme (Vertrag 2, Abschnitt „Block effort“).
EFFORTS = {
    "claude": ("low", "medium", "high", "xhigh", "max"),
    "copilot": ("none", "minimal", "low", "medium", "high", "xhigh", "max"),
    "pi": ("off", "minimal", "low", "medium", "high", "xhigh", "max"),
    "opencode": ("none", "minimal", "low", "medium", "high", "xhigh", "max"),
}
ALLE_EFFORTS = tuple(sorted({w for ws in EFFORTS.values() for w in ws}))
ALLE = ("firma", "gruppe", "nutzer")

# Katalog des Pilots: Bereich, Ebenen, Typ, Vorgabe, Richtung
KATALOG = {
    "aussehen.thema": {"bereich": "nutzer", "ebenen": ALLE, "typ": ("wahl", ("system", "hell", "dunkel")),
                       "vorgabe": "system", "richtung": "frei"},
    "aussehen.farbsatz": {"bereich": "nutzer", "ebenen": ALLE, "typ": ("wahl", ("grau", "blauschwarz")),
                          "vorgabe": "grau", "richtung": "frei"},
    "aussehen.terminal": {"bereich": "nutzer", "ebenen": ALLE, "typ": ("wahl", ("dunkel", "hell", "thema")),
                          "vorgabe": "dunkel", "richtung": "frei"},
    "terminal.schriftgroesse": {"bereich": "nutzer", "ebenen": ALLE, "typ": ("ganzzahl", 9, 32),
                                "vorgabe": 13, "richtung": "frei"},
    "sitzung.harness": {"bereich": "nutzer", "ebenen": ALLE, "typ": ("wahl", HARNESSES),
                        "vorgabe": None, "richtung": "frei"},
    "sitzung.modell": {"bereich": "nutzer", "ebenen": ALLE, "typ": ("modell",),
                       "vorgabe": None, "richtung": "frei"},
    "sitzung.effort": {"bereich": "nutzer", "ebenen": ALLE, "typ": ("wahl", ALLE_EFFORTS),
                       "vorgabe": None, "richtung": "frei"},
    "harnesses": {"bereich": "admin", "ebenen": ALLE, "typ": ("klassenliste", "harness"),
                  "vorgabe": {}, "richtung": "schnitt"},
    "modelle": {"bereich": "admin", "ebenen": ALLE, "typ": ("klassenliste", "modell"),
                "vorgabe": {}, "richtung": "schnitt"},
    "effort.grenzen": {"bereich": "admin", "ebenen": ("firma",), "typ": ("grenzen",),
                       "vorgabe": [], "richtung": "nur_firma"},
    "optionen.copilot_ohne_rueckfrage": {"bereich": "admin", "ebenen": ALLE, "typ": ("schalter",),
                                         "vorgabe": False, "richtung": "aus_strenger"},
    # Optionen nach A30 für den Pilot (Entscheid des Orchestrators, 27.11.2026), alle mit Vorgabe aus.
    "optionen.herabstufen": {"bereich": "admin", "ebenen": ALLE, "typ": ("schalter",),
                             "vorgabe": False, "richtung": "aus_strenger"},
    "optionen.lokale_ca": {"bereich": "admin", "ebenen": ("firma",), "typ": ("schalter",),
                           "vorgabe": False, "richtung": "nur_firma"},
    "optionen.copilot_telemetrie": {"bereich": "admin", "ebenen": ALLE, "typ": ("schalter",),
                                    "vorgabe": False, "richtung": "aus_strenger"},
    "optionen.copilot_eingeschraenktes_token": {"bereich": "admin", "ebenen": ("firma",), "typ": ("schalter",),
                                                "vorgabe": False, "richtung": "nur_firma"},
    "optionen.herstellerzugang": {"bereich": "admin", "ebenen": (), "typ": ("schalter",),
                                  "vorgabe": False, "richtung": "fest"},
    # Leseklasse je Person oder Gruppe (Projektentscheid, 27.11.2026). Die Wirkung (P2, P4) rechnet nur datentor.
    "leseklassen": {"bereich": "admin", "ebenen": ("firma",), "typ": ("leseklassen",),
                    "vorgabe": [], "richtung": "nur_firma"},
    # Fristen der Freigabe, die die Stelle heute aus Vertrag 2 (Block mcp) auswertet (Entscheid des Orchestrators, 27.11.2026;
    # README Abschnitt 15.1.2). Grenzen und Vorgaben wie Vertrag 2; die Einloesefrist darf ein Admin bis 24 h erhoehen.
    "aufsicht.freigabefrist_ms": {"bereich": "admin", "ebenen": ("firma",), "typ": ("ganzzahl", 1, 86400000),
                                  "vorgabe": 60000, "richtung": "nur_firma"},
    "aufsicht.einloesefrist_ms": {"bereich": "admin", "ebenen": ("firma",), "typ": ("ganzzahl", 1, 86400000),
                                  "vorgabe": 300000, "richtung": "nur_firma"},
    # Regeldatei des Gate (Auftrag G7 und Entscheide des Orchestrators, 04.12.2026; README Abschnitt 15.15): die Sperrliste als
    # Vereinigung über alle Ebenen, die MCP-Server nur von der Firma (E2). Form wie rust/spec/gate/README.md Abschnitt 5.4.
    "gate.sperrliste": {"bereich": "admin", "ebenen": ALLE, "typ": ("sperrliste",), "vorgabe": [], "richtung": "vereinigung"},
    "gate.mcp": {"bereich": "admin", "ebenen": ("firma",), "typ": ("serverliste",), "vorgabe": [], "richtung": "nur_firma"},
    # Preis je Route und Modell (A85; Auftrag des Orchestrators, 04.12.2026, abgestimmt mit dem Vertrag modellweg; README Abschnitt 15.16). Form und
    # Grenzen wie die Registry des Gateways (rust/spec/gateway/README.md Abschnitt 3). Die Vorgabe „an“ nennt A85 selbst.
    "kosten.preise": {"bereich": "admin", "ebenen": ("firma",), "typ": ("preise",), "vorgabe": {}, "richtung": "nur_firma"},
    "kosten.mitschreiben": {"bereich": "admin", "ebenen": ("firma",), "typ": ("schalter",), "vorgabe": True,
                            "richtung": "nur_firma"},
    # Datenklassen je Anbieter und Modell (A194; Entscheid zu A194, 04.12.2026; README Abschnitt 15.20): die Firma
    # lockert, Gruppe und Nutzer engen nur ein (Feldart schnitt). Leser ist das Datentor über regelebenen::modellklassen::wirksam.
    "modellklassen": {"bereich": "admin", "ebenen": ALLE, "typ": ("modellklassen",), "vorgabe": [], "richtung": "schnitt"},
    # Freigabe der Modelle je Anbieter und Modell (A196 a; README Abschnitt 15.25): die Firma gibt frei, Gruppe und Nutzer ziehen nur
    # zurück (Feldart schnitt). Ohne Eintrag gilt nach_freigabe. Leser ist modellwahl über regelebenen::modellfreigabe::wirksam.
    "modellfreigabe": {"bereich": "admin", "ebenen": ALLE, "typ": ("modellfreigabe",), "vorgabe": [], "richtung": "schnitt"},
    # Kostenauswertung und Budgets (A86; README Abschnitt 15.18): nur die Firma; Leser ist der
    # Auswertungsbefehl über regelebenen::auswertung::kosten.
    "kosten.auswertung": {"bereich": "admin", "ebenen": ("firma",), "typ": ("schalter",), "vorgabe": False, "richtung": "nur_firma"},
    "kosten.budgets": {"bereich": "admin", "ebenen": ("firma",), "typ": ("budgets",), "vorgabe": [], "richtung": "nur_firma"},
    "kosten.kunden": {"bereich": "admin", "ebenen": ("firma",), "typ": ("kunden",), "vorgabe": {}, "richtung": "nur_firma"},
    # Modellstufen und Wahl nach Preis (A29, A87; Entscheid des Orchestrators, 17.12.2026; README Abschnitt 15.22): nur die Firma;
    # Leser ist der Dienst beim Worker-Start über modellwahl::stufe::waehlen.
    "modellwahl.stufen": {"bereich": "admin", "ebenen": ("firma",), "typ": ("stufen",), "vorgabe": [], "richtung": "nur_firma"},
    "modellwahl.nach_preis": {"bereich": "admin", "ebenen": ("firma",), "typ": ("schalter",), "vorgabe": False,
                              "richtung": "nur_firma"},
}
MK_MAX = 256
STUFEN_MAX, STUFENEINTRAEGE_MAX = 16, 16
# modellfreigabe (15.25): eine Liste der Modellwahl hat höchstens 200 Modelle; fünf volle Listen mit dem Eintrag ihres Anbieters
# passen (5 x 201 = 1005), und ein Eintrag bleibt stehen, wenn sein Modell wegfällt (A196).
MF_MAX = 1024
NEUE_MODELLE = ("sofort", "nach_freigabe")
PREIS_ROUTEN_MAX, PREIS_MODELLE_MAX, PREIS_MAX, EINHEIT_MAX = 64, 16, 1000000, 9
WAEHRUNG = re.compile(r"[A-Z]{3}")
BUDGETS_MAX, KUNDEN_MAX, GRENZE_MAX = 256, 256, 10 ** 15
GATE_SPERR_MAX, GATE_EINTRAG_MAX, GATE_MCP_MAX, GATE_DATEI_MAX = 256, 256, 64, 1048576
FRISTEN = [s for s in KATALOG if s.startswith("aufsicht.")]
OPTIONEN = [s for s in KATALOG if s.startswith("optionen.")]  # vor dem Nachtrag der Betreiberpflichten (15.19): ohne deren Optionen
LESE_MAX = 4096
PSEUDONYM = re.compile(r"^ps_[0-9a-f]{32}$")
SCHLUESSEL = re.compile(r"^[a-z0-9][a-z0-9._-]{0,63}$")
GRUND_TEXT = {"nur_admin": "Vorgabe der Firma", "nur_strenger": "Nur strenger als die Vorgabe", "fest": "Im Pilot fest aus"}


def ist_sperreintrag(t):
    """gate 5.4: ASCII ohne Steuerzeichen außer Tab (\\n, \\r und DEL sind Steuerzeichen), 1 bis 256 Byte, mindestens ein Wort
    (ein Byte, das weder Leerzeichen noch Tab ist)."""
    b = t.encode("utf-8")
    return len(b) <= GATE_EINTRAG_MAX and all(c == 9 or 0x20 <= c <= 0x7E for c in b) and any(c not in (9, 32) for c in b)


def ist_ganzzahl(w):
    return isinstance(w, int) and not isinstance(w, bool)


def preise_gut(wert):
    """README 15.16: {} oder genau waehrung, einheit, routen; je Route (Kennung) 1 bis 16 Modelle ohne Doppel, je genau modell,
    preis_ein, preis_aus; höchstens 64 Routen. Grenzen wie die Registry des Gateways."""
    if not isinstance(wert, dict):
        return False
    if wert == {}:
        return True
    if set(wert) != {"waehrung", "einheit", "routen"}:
        return False
    w, e, r = wert["waehrung"], wert["einheit"], wert["routen"]
    if not (isinstance(w, str) and WAEHRUNG.fullmatch(w)) or not (ist_ganzzahl(e) and 0 <= e <= EINHEIT_MAX):
        return False
    if not isinstance(r, dict) or len(r) > PREIS_ROUTEN_MAX:
        return False
    for route, modelle in r.items():
        if not SCHLUESSEL.fullmatch(route) or not isinstance(modelle, list) or not 1 <= len(modelle) <= PREIS_MODELLE_MAX:
            return False
        namen = set()
        for m in modelle:
            if not isinstance(m, dict) or set(m) != {"modell", "preis_ein", "preis_aus"}:
                return False
            if not (isinstance(m["modell"], str) and MODELL.fullmatch(m["modell"])) or m["modell"] in namen:
                return False
            if not all(ist_ganzzahl(m[k]) and 0 <= m[k] <= PREIS_MAX for k in ("preis_ein", "preis_aus")):
                return False
            namen.add(m["modell"])
    return True
def ist_kennung(t):
    return isinstance(t, str) and SCHLUESSEL.fullmatch(t) is not None


def stufen_gut(wert):
    """README 15.22: höchstens 16 Stufen, je genau name (Kennung) und eintraege; 1 bis 16 Einträge, je genau route (Kennung) und
    modell (wie Vertrag 1); kein Name doppelt, kein Paar aus Route und Modell doppelt, auch nicht in zwei Stufen."""
    if not isinstance(wert, list) or len(wert) > STUFEN_MAX:
        return False
    namen, paare = set(), set()
    for stufe in wert:
        if not isinstance(stufe, dict) or set(stufe) != {"name", "eintraege"}:
            return False
        name, eintraege = stufe["name"], stufe["eintraege"]
        if not ist_kennung(name) or name in namen:
            return False
        if not isinstance(eintraege, list) or not 1 <= len(eintraege) <= STUFENEINTRAEGE_MAX:
            return False
        namen.add(name)
        for x in eintraege:
            if not isinstance(x, dict) or set(x) != {"route", "modell"}:
                return False
            route, modell = x["route"], x["modell"]
            if not ist_kennung(route) or not isinstance(modell, str) or MODELL.match(modell) is None:
                return False
            if (route, modell) in paare:
                return False
            paare.add((route, modell))
    return True


def budget(x):
    """Ein Eintrag von kosten.budgets (Abschnitt 15.18): (art, kennung, grenze) oder None. Genau zwei Schlüssel: einer von
    projekt oder kunde mit einer Kennung und grenze als Ganzzahl von 1 bis 10^15."""
    if not isinstance(x, dict) or len(x) != 2 or "grenze" not in x:
        return None
    arten = [a for a in ("kunde", "projekt") if a in x]
    if len(arten) != 1 or not ist_kennung(x[arten[0]]):
        return None
    g = x["grenze"]
    if not ist_ganzzahl(g) or not 1 <= g <= GRENZE_MAX:
        return None
    return arten[0], x[arten[0]], g


def modellklasse(x, klassen):
    """Ein Eintrag von modellklassen (Abschnitt 15.20): (anbieter, modell oder None, Lagen der Klassen aufsteigend) oder None.
    Genau anbieter (Kennung) und klassen, dazu höchstens modell (Modellname, nicht null); klassen ohne Doppel aus klassen."""
    if not isinstance(x, dict) or not {"anbieter", "klassen"} <= set(x) or not set(x) <= {"anbieter", "modell", "klassen"}:
        return None
    a = x["anbieter"]
    if not isinstance(a, str) or SCHLUESSEL.fullmatch(a) is None:
        return None
    m = x.get("modell")
    if "modell" in x and (not isinstance(m, str) or MODELL.fullmatch(m) is None):
        return None
    ks = x["klassen"]
    if not isinstance(ks, list) or any(not isinstance(k, str) or k not in klassen for k in ks) or len(set(ks)) != len(ks):
        return None
    return a, m, sorted(klassen.index(k) for k in ks)


def mk_lesen(wert, klassen):
    if not isinstance(wert, list):
        return None
    eintraege = [modellklasse(x, klassen) for x in wert]
    return None if None in eintraege else eintraege


def wert_gueltig(eintrag, wert, klassen, gruppen=None):
    art = eintrag["typ"][0]
    if art == "modellklassen":
        eintraege = mk_lesen(wert, klassen)
        return (eintraege is not None and len(eintraege) <= MK_MAX
                and len({(a, m) for a, m, _ in eintraege}) == len(eintraege))
    if art == "modellfreigabe":
        eintraege = mf_lesen(wert)
        return (eintraege is not None and len(eintraege) <= MF_MAX
                and len({(a, m) for a, m, _ in eintraege}) == len(eintraege))
    if art == "wahl":
        return isinstance(wert, str) and wert in eintrag["typ"][1]
    if art == "ganzzahl":
        return ist_ganzzahl(wert) and eintrag["typ"][1] <= wert <= eintrag["typ"][2]
    if art == "modell":
        return isinstance(wert, str) and bool(MODELL.match(wert))
    if art == "schalter":
        return isinstance(wert, bool)
    if art == "klassenliste":
        if not isinstance(wert, dict) or len(wert) > len(klassen):
            return False
        for k, liste in wert.items():
            if k not in klassen or not isinstance(liste, list) or len(liste) > 16 or len(set(map(str, liste))) != len(liste):
                return False
            for x in liste:
                if not isinstance(x, str):
                    return False
                if eintrag["typ"][1] == "harness" and x not in HARNESSES:
                    return False
                if eintrag["typ"][1] == "modell" and not MODELL.match(x):
                    return False
        return True
    if art == "grenzen":
        if not isinstance(wert, list) or len(wert) > 64:
            return False
        gesehen = set()
        for g in wert:
            if not isinstance(g, dict) or not {"harness", "erlaubt"} <= set(g) or not set(g) <= {"harness", "klasse", "modell", "erlaubt", "vorgabe"}:
                return False
            h = g["harness"]
            if h not in HARNESSES:
                return False
            if "klasse" in g and g["klasse"] not in klassen:
                return False
            if "modell" in g and not (isinstance(g["modell"], str) and MODELL.match(g["modell"])):
                return False
            e = g["erlaubt"]
            if not isinstance(e, list) or not 1 <= len(e) <= 7 or len(set(map(str, e))) != len(e):
                return False
            if any(not isinstance(x, str) or x not in EFFORTS[h] for x in e):
                return False
            # Vertrag 2, Eintrag vorgabe: ein Wert des Harness, muss nicht in erlaubt stehen
            if "vorgabe" in g and not (isinstance(g["vorgabe"], str) and g["vorgabe"] in EFFORTS[h]):
                return False
            schl = (h, g.get("klasse"), g.get("modell"))
            if schl in gesehen:
                return False
            gesehen.add(schl)
        return True
    if art in ("sperrliste", "serverliste"):
        grenze, gut = (GATE_SPERR_MAX, ist_sperreintrag) if art == "sperrliste" else (GATE_MCP_MAX, SCHLUESSEL.fullmatch)
        return (isinstance(wert, list) and len(wert) <= grenze and all(isinstance(x, str) and gut(x) for x in wert)
                and len(set(wert)) == len(wert))
    if art == "zwecke":
        # Abschnitt 15.1.4: 1 bis 32 Schlüssel ohne Doppel, nie Freitext (A104)
        return (isinstance(wert, list) and 1 <= len(wert) <= EINSICHT_ZWECKE_MAX
                and all(isinstance(x, str) and SCHLUESSEL.fullmatch(x) for x in wert) and len(set(wert)) == len(wert))
    if art == "preise":
        return preise_gut(wert)
    if art == "stufen":
        return stufen_gut(wert)
    if art == "budgets":
        if not isinstance(wert, list) or len(wert) > BUDGETS_MAX:
            return False
        gelesen = [budget(x) for x in wert]
        return None not in gelesen and len({b[:2] for b in gelesen}) == len(gelesen)
    if art == "kunden":
        return (isinstance(wert, dict) and len(wert) <= KUNDEN_MAX
                and all(ist_kennung(k) and ist_kennung(v) for k, v in wert.items()))
    if art == "leseklassen":
        # Form wie datentor/person Abschnitt 3; bei ebene nutzer steht hier schon das Pseudonym (Abschnitt 15.2).
        if not isinstance(wert, list) or len(wert) > LESE_MAX:
            return False
        paare = set()
        for x in wert:
            if not isinstance(x, dict) or set(x) != {"ebene", "wer", "klasse"}:
                return False
            if not all(isinstance(x[k], str) for k in x):
                return False
            if x["ebene"] == "gruppe":
                if not SCHLUESSEL.match(x["wer"]) or x["wer"] not in (gruppen or {}):
                    return False
            elif x["ebene"] == "nutzer":
                if not PSEUDONYM.match(x["wer"]):
                    return False
            else:
                return False
            if x["klasse"] not in klassen:
                return False
            if (x["ebene"], x["wer"]) in paare:
                return False
            paare.add((x["ebene"], x["wer"]))
        return True
    if art in ("kennzeichnung", "pflege"):
        return pflichtwert_gueltig(art, wert)  # Betreiberpflichten (README Abschnitt 15.19)
    raise AssertionError(art)


def gruppe_des(stand, wer):
    for g, mitglieder in stand["gruppen"].items():
        if wer in mitglieder:
            return g
    return None


def gruppen_des(stand, wer):
    """Jede Gruppe, die wer nennt, in der Reihenfolge der Firmendatei (README 15.23.4, Regel 3: mehrere Teams verschärfen nur)."""
    return [g for g, mitglieder in stand["gruppen"].items() if wer in mitglieder]


def ebenen_fuer(stand, ziel_art, ziel):
    """Die Ebenen vom Platz firma bis zum Platz der Änderung, je (Herkunft, Werte)."""
    w = stand["werte"]
    kette = [("firma", w["firma"])]
    if ziel_art == "gruppe":
        kette.append((f"gruppe {ziel}", w["gruppen"].get(ziel, {})))
    elif ziel_art == "nutzer":
        for g in gruppen_des(stand, ziel):
            kette.append((f"gruppe {g}", w["gruppen"].get(g, {})))
        kette.append(("nutzer", w["nutzer"].get(ziel, {})))
    return kette


def zusammen(schluessel, kette, klassen):
    """Wirksamer Wert und Herkunft über eine Kette von Ebenen (oben zuerst)."""
    e = KATALOG[schluessel]
    if e["typ"][0] == "modellklassen":
        return mk_zusammen(kette, klassen)
    if e["typ"][0] == "modellfreigabe":
        return mf_zusammen(kette)
    wert, herkunft = copy.deepcopy(e["vorgabe"]), "firma"
    for name, werte in kette:
        if schluessel not in werte:
            continue
        neu = werte[schluessel]
        if e["richtung"] == "fest":
            continue
        if e["richtung"] == "frei":
            wert, herkunft = neu, name
        elif e["richtung"] == "nur_firma":
            if name == "firma":
                wert, herkunft = neu, name
        elif e["richtung"] == "aus_strenger":
            vorher = wert
            wert = wert and neu if name != "firma" else neu
            if wert != vorher:
                herkunft = name
        elif e["richtung"] == "vereinigung":
            # Vereinigung aller Ebenen, byte-genau sortiert und ohne Doppel; Herkunft: die tiefste Ebene, die einen Eintrag ergänzt
            vorher = wert
            wert = sorted(set(wert) | {x for x in neu if isinstance(x, str)}) if isinstance(neu, list) else wert
            if wert != vorher:
                herkunft = name
        elif e["richtung"] == "schnitt":
            vorher = copy.deepcopy(wert)
            if name == "firma":
                wert = copy.deepcopy(neu)
            else:
                for k, liste in neu.items():
                    if k in wert:
                        wert[k] = [x for x in wert[k] if x in liste]
                    else:
                        wert[k] = list(liste)
            if wert != vorher:
                herkunft = name
    if e["richtung"] == "schnitt":
        wert = {k: wert[k] for k in klassen if k in wert}
    return wert, herkunft


def ist_lockerung(schluessel, oben, neu):
    if KATALOG[schluessel]["typ"][0] == "modellklassen":
        return mk_lockerung(oben, neu)
    if KATALOG[schluessel]["typ"][0] == "modellfreigabe":
        return mf_lockerung(oben, neu)
    r = KATALOG[schluessel]["richtung"]
    if r == "aus_strenger":
        return neu is True and oben is False
    if r == "schnitt":
        return any(k in oben and any(x not in oben[k] for x in liste) for k, liste in neu.items())
    return False


def zeile_setzen(wer, ebene, ziel, schluessel, alt, neu, code):
    # Form aus Vertrag 5, Abschnitt 6.6, gefüllt nach README Abschnitt 15.6.
    def h(wert):
        return kanonisch_hash({"schluessel": schluessel, "wert": wert})
    return {"aktionsname": "regel.abgelehnt" if code else "regel.geaendert",
            "alt": h(alt[1]) if alt[0] else None, "antrag": None, "code": code, "ebene": ebene,
            "ergebnis": "abgelehnt" if code else "geaendert", "handelnd": wer,
            "neu": h(neu), "pflicht": None, "ziel": ziel, "zweiter": None}


def setzen(stand, wer, bereich, ebene, schluessel, wert):
    ziel_art, ziel, platz = None, None, None
    if ebene == "firma":
        ziel_art, platz = "firma", stand["werte"]["firma"]
    elif ebene == "nutzer":
        ziel_art, ziel = "nutzer", wer
        platz = stand["werte"]["nutzer"].get(wer)
    elif isinstance(ebene, str) and GRUPPE_EBENE.match(ebene):
        ziel_art, ziel = "gruppe", GRUPPE_EBENE.match(ebene).group(1)
        platz = stand["werte"]["gruppen"].get(ziel)
    alt = (True, platz[schluessel]) if isinstance(platz, dict) and isinstance(schluessel, str) and schluessel in platz else (False, None)
    code = None
    try:
        if not isinstance(schluessel, str) or schluessel not in KATALOG:
            raise Abgelehnt("ebenen.einstellung_unbekannt")
        e = KATALOG[schluessel]
        if bereich != e["bereich"]:
            raise Abgelehnt("ebenen.bereich_falsch")
        if ziel_art is None:
            raise Abgelehnt("ebenen.ebene_unbekannt")
        if ziel_art == "gruppe" and ziel not in stand["gruppen"]:
            raise Abgelehnt("ebenen.gruppe_unbekannt")
        if ziel_art not in e["ebenen"]:
            raise Abgelehnt("ebenen.ebene_gesperrt")
        if ziel_art in ("firma", "gruppe") and wer not in stand["admins"]:
            raise Abgelehnt("ebenen.nicht_befugt")
        # leseklassen kennt kein null, auch nicht als Rücknahme; „niemand liest“ ist die leere Liste (Abschnitt 15.11).
        if (wert is not None or e["typ"][0] == "leseklassen") and not wert_gueltig(e, wert, stand["klassen"], stand["gruppen"]):
            raise Abgelehnt("ebenen.wert_ungueltig")
        if wert is not None and ziel_art != "firma":
            kette = ebenen_fuer(stand, ziel_art, ziel)[:-1]
            oben, _ = zusammen(schluessel, kette, stand["klassen"])
            if ist_lockerung(schluessel, oben, wert):
                raise Abgelehnt("ebenen.lockerung")
        if wert is not None and schluessel in ("sitzung.harness", "sitzung.modell"):
            liste = "harnesses" if schluessel == "sitzung.harness" else "modelle"
            kette = ebenen_fuer(stand, ziel_art, ziel)
            grenze, _ = zusammen(liste, kette, stand["klassen"])
            if not any(k not in grenze or wert in grenze[k] for k in stand["klassen"]):
                raise Abgelehnt("ebenen.ausser_grenze")
    except Abgelehnt as a:
        code = a.code
    zeile = zeile_setzen(wer, ziel_art, ziel, schluessel, alt, wert, code)
    if code is None:
        if ziel_art == "firma":
            ort = stand["werte"]["firma"]
        elif ziel_art == "gruppe":
            ort = stand["werte"]["gruppen"].setdefault(ziel, {})
        else:
            ort = stand["werte"]["nutzer"].setdefault(ziel, {})
        if wert is None:
            ort.pop(schluessel, None)
        else:
            ort[schluessel] = copy.deepcopy(wert)
    return {"angenommen": code is None, "code": code, "zeile": zeile}


def sicht(stand, wer):
    admin = wer in stand["admins"]
    kette = ebenen_fuer(stand, "nutzer", wer)
    aus = {}
    for s, e in KATALOG.items():
        wert, herkunft = zusammen(s, kette, stand["klassen"])
        if e["richtung"] == "fest":
            aenderbar, grund = False, "fest"
        elif admin or (e["bereich"] == "nutzer" and "nutzer" in e["ebenen"]):
            aenderbar, grund = True, None
        elif "nutzer" not in e["ebenen"]:
            aenderbar, grund = False, "nur_admin"
        elif e["richtung"] == "aus_strenger" and wert is False:
            aenderbar, grund = False, "nur_admin"
        else:
            aenderbar, grund = True, "nur_strenger"
        if e["typ"][0] == "leseklassen" and not admin:
            # Nur die Einträge, die den Betrachter nennen: sein eigener und der seiner Gruppe. Keine Rangfolge (datentor P4).
            gs = gruppen_des(stand, wer)
            wert = [x for x in wert if (x["ebene"], x["wer"]) == ("nutzer", wer) or (x["ebene"] == "gruppe" and x["wer"] in gs)]
        aus[s] = {"wert": wert, "herkunft": herkunft, "aenderbar": aenderbar, "grund": grund}
    return {"einstellungen": aus}


def wirksame_fristen(katalog, server):
    """Wirksame Frist je MCP-Server (README Abschnitt 15.1.2, Entscheid des Orchestrators, 27.11.2026): der kleinere Wert aus
    Katalog und Firmendatei; kürzer ist strenger. Ein Server ohne eigenen Wert (None) bekommt den Katalogwert. Bei gleichem
    Wert gilt der Wert des Servers (herkunft firmendatei): Der Katalog lockert ihn nicht und verschärft ihn nicht."""
    aus = []
    for s in server:
        eigen = s["wert"]
        if eigen is not None and eigen <= katalog:
            aus.append({"server": s["server"], "wert": eigen, "herkunft": "firmendatei"})
        else:
            aus.append({"server": s["server"], "wert": katalog, "herkunft": "katalog"})
    return aus


def ausfuehren_setzen(fall):
    stand = copy.deepcopy(fall["stand"])
    erg = []
    for s in fall["schritte"]:
        if "sicht" in s:
            erg.append(sicht(stand, s["sicht"]["wer"]))
        elif "fristen" in s:
            a = s["fristen"]
            katalog = sicht(stand, a["wer"])["einstellungen"][a["schluessel"]]["wert"]
            erg.append({"fristen": wirksame_fristen(katalog, a["server"])})
        else:
            a = s["setzen"]
            erg.append(setzen(stand, a["wer"], a["bereich"], a["ebene"], a["schluessel"], a["wert"]))
    return {"schritte": erg}


ADM, ADM2, U, V = ("ps_00000000000000000000000000000b01", "ps_00000000000000000000000000000b02",
                   "ps_00000000000000000000000000000c01", "ps_00000000000000000000000000000c02")


def stand_lauf(firma=None, gruppen=None, nutzer=None, gruppennamen=None):
    # admins: vom Dienst aus der Kontenliste der Firmenvorgabe abgeleitet (Abschnitt 15.2); nur Pseudonyme.
    # gruppennamen (Abschnitt 15.3): Anzeigenamen der Firmendatei; der Schlüssel fehlt, wenn die Firmendatei keine nennt.
    stand = {"klassen": ["oeffentlich", "intern", "kundendaten"], "admins": [ADM, ADM2],
             "gruppen": {"g-eins": [U], "g-zwei": [V]},
             "werte": {"firma": firma or {}, "gruppen": gruppen or {}, "nutzer": nutzer or {}}}
    if gruppennamen is not None:
        stand["gruppennamen"] = gruppennamen
    return stand


def S(wer, bereich, ebene, schluessel, wert):
    return {"setzen": {"wer": wer, "bereich": bereich, "ebene": ebene, "schluessel": schluessel, "wert": wert}}


def SI(wer):
    return {"sicht": {"wer": wer}}


def FR(wer, schluessel, *server):
    return {"fristen": {"wer": wer, "schluessel": schluessel,
                        "server": [{"server": n, "wert": w} for n, w in server]}}


def frist_von(server, teil):
    return lambda e: next(x[teil] for x in e["fristen"] if x["server"] == server)


def feld(schluessel, teil):
    return lambda e: e["einstellungen"][schluessel][teil]


FAELLE_SETZEN = []


def fall_s(name, anforderungen, beschreibung, stand, schritte, kern):
    FAELLE_SETZEN.append({"name": name, "anforderungen": anforderungen, "beschreibung": beschreibung,
                          "stand": stand, "schritte": schritte, "_kern": kern})


GRENZEN = [{"harness": "copilot", "erlaubt": ["low", "medium", "high"]},
           {"harness": "copilot", "klasse": "kundendaten", "erlaubt": ["low"]},
           {"harness": "pi", "modell": "qwen3:8b", "erlaubt": ["off", "low", "medium"]}]

fall_s("setzen-nutzer-angenommen", ["A26", "E3"],
       "der Nutzer wählt den Farbsatz blauschwarz und die Schriftgröße 15, dann nimmt er die Schriftgröße zurück (wert null)",
       stand_lauf(),
       [S(U, "nutzer", "nutzer", "aussehen.farbsatz", "blauschwarz"), S(U, "nutzer", "nutzer", "terminal.schriftgroesse", 15),
        S(U, "nutzer", "nutzer", "terminal.schriftgroesse", None), SI(U), SI(V)],
       [(0, angenommen, True), (1, angenommen, True), (2, angenommen, True),
        (3, feld("aussehen.farbsatz", "wert"), "blauschwarz"), (3, feld("aussehen.farbsatz", "herkunft"), "nutzer"),
        (3, feld("terminal.schriftgroesse", "wert"), 13), (3, feld("terminal.schriftgroesse", "herkunft"), "firma"),
        (4, feld("aussehen.farbsatz", "wert"), "grau")])
fall_s("setzen-admin-angenommen", ["A27", "A30", "E1", "E2"],
       "ein Admin setzt die Grenzen des Efforts und schaltet die Option an; ein Nutzer sieht beides mit Herkunft firma",
       stand_lauf(),
       [S(ADM, "admin", "firma", "effort.grenzen", GRENZEN),
        S(ADM, "admin", "firma", "optionen.copilot_ohne_rueckfrage", True), SI(U), SI(ADM)],
       [(0, angenommen, True), (1, angenommen, True),
        (2, feld("effort.grenzen", "wert"), GRENZEN), (2, feld("effort.grenzen", "herkunft"), "firma"),
        (2, feld("effort.grenzen", "aenderbar"), False), (2, feld("effort.grenzen", "grund"), "nur_admin"),
        (2, feld("optionen.copilot_ohne_rueckfrage", "wert"), True),
        (2, feld("optionen.copilot_ohne_rueckfrage", "grund"), "nur_strenger"),
        (3, feld("effort.grenzen", "aenderbar"), True), (3, feld("effort.grenzen", "grund"), None)])
GRENZEN_VORGABE = [{"harness": "copilot", "erlaubt": ["low", "medium"], "vorgabe": "medium"},
                   {"harness": "copilot", "klasse": "kundendaten", "erlaubt": ["low"], "vorgabe": "high"}]
fall_s("setzen-grenzen-vorgabe", ["A27", "E2"],
       "Vertrag 2, Eintrag vorgabe: ein Wert des Harness wird angenommen, auch außerhalb von erlaubt (das prüft Stufe 18 von "
       "Vertrag 1); ein Wert eines anderen Harness, ultra, null und eine Zahl werden abgelehnt",
       stand_lauf(),
       [S(ADM, "admin", "firma", "effort.grenzen", GRENZEN_VORGABE),
        S(ADM, "admin", "firma", "effort.grenzen", [{"harness": "pi", "erlaubt": ["off"], "vorgabe": "none"}]),
        S(ADM, "admin", "firma", "effort.grenzen", [{"harness": "copilot", "erlaubt": ["low"], "vorgabe": "ultra"}]),
        S(ADM, "admin", "firma", "effort.grenzen", [{"harness": "copilot", "erlaubt": ["low"], "vorgabe": None}]),
        S(ADM, "admin", "firma", "effort.grenzen", [{"harness": "copilot", "erlaubt": ["low"], "vorgabe": 1}]),
        SI(U)],
       [(0, angenommen, True), (1, code, "ebenen.wert_ungueltig"), (2, code, "ebenen.wert_ungueltig"),
        (3, code, "ebenen.wert_ungueltig"), (4, code, "ebenen.wert_ungueltig"),
        (5, feld("effort.grenzen", "wert"), GRENZEN_VORGABE), (5, feld("effort.grenzen", "herkunft"), "firma")])
fall_s("herkunft-und-aenderbar", ["A28", "E3"],
       "Thema von der Firma, Schriftgröße von der Gruppe, Farbsatz vom Nutzer; harnesses von der Gruppe verschärft; die Option ist aus",
       stand_lauf(firma={"aussehen.thema": "hell", "harnesses": {"intern": ["copilot", "pi"]}},
                  gruppen={"g-eins": {"terminal.schriftgroesse": 15, "harnesses": {"intern": ["copilot"]}}},
                  nutzer={U: {"aussehen.farbsatz": "blauschwarz"}}),
       [SI(U), SI(V), SI(ADM)],
       [(0, feld("aussehen.thema", "herkunft"), "firma"), (0, feld("aussehen.thema", "wert"), "hell"),
        (0, feld("terminal.schriftgroesse", "herkunft"), "gruppe g-eins"), (0, feld("terminal.schriftgroesse", "wert"), 15),
        (0, feld("aussehen.farbsatz", "herkunft"), "nutzer"),
        (0, feld("harnesses", "wert"), {"intern": ["copilot"]}), (0, feld("harnesses", "herkunft"), "gruppe g-eins"),
        (0, feld("harnesses", "aenderbar"), True), (0, feld("harnesses", "grund"), "nur_strenger"),
        (0, feld("aussehen.thema", "aenderbar"), True), (0, feld("aussehen.thema", "grund"), None),
        (0, feld("optionen.copilot_ohne_rueckfrage", "aenderbar"), False),
        (0, feld("optionen.copilot_ohne_rueckfrage", "grund"), "nur_admin"),
        (0, feld("effort.grenzen", "aenderbar"), False),
        (1, feld("terminal.schriftgroesse", "herkunft"), "firma"), (1, feld("harnesses", "wert"), {"intern": ["copilot", "pi"]}),
        (2, feld("optionen.copilot_ohne_rueckfrage", "aenderbar"), True)])
fall_s("of9-nutzer-lockert", ["A26", "OF9"],
       "die Firma erlaubt in intern nur copilot und lässt die Option aus; der Nutzer nimmt claude dazu und schaltet die Option an; danach verschärft er auf leer",
       stand_lauf(firma={"harnesses": {"intern": ["copilot"]}}),
       [S(U, "admin", "nutzer", "harnesses", {"intern": ["copilot", "claude"]}),
        S(U, "admin", "nutzer", "optionen.copilot_ohne_rueckfrage", True),
        S(U, "admin", "nutzer", "harnesses", {"intern": []}), SI(U)],
       [(0, code, "ebenen.lockerung"), (1, code, "ebenen.lockerung"), (2, angenommen, True),
        (3, feld("harnesses", "wert"), {"intern": []}), (3, feld("harnesses", "herkunft"), "nutzer"),
        (3, feld("optionen.copilot_ohne_rueckfrage", "wert"), False)])
fall_s("of9-nichtadmin-schreibt-adminwert", ["A27", "E1", "OF9"],
       "ein Nutzer schreibt die Grenzen des Efforts und die Liste der Harnesses auf der Ebene der Firma und seiner Gruppe; der Stand bleibt",
       stand_lauf(),
       [S(U, "admin", "firma", "harnesses", {"intern": ["claude"]}),
        S(U, "admin", "gruppe g-eins", "optionen.copilot_ohne_rueckfrage", False),
        S(U, "nutzer", "firma", "aussehen.thema", "dunkel"), SI(U)],
       [(0, code, "ebenen.nicht_befugt"), (1, code, "ebenen.nicht_befugt"), (2, code, "ebenen.nicht_befugt"),
        (3, feld("harnesses", "wert"), {}), (3, feld("aussehen.thema", "wert"), "system")])
fall_s("kein-admin-durch-angabe", ["A27", "E1", "B09"],
       "ein Nutzer versucht, sich über einen Schlüssel admins oder rollen zum Admin zu machen; danach bleibt die Firmenebene gesperrt",
       stand_lauf(),
       [S(U, "admin", "firma", "admins", [U]), S(U, "nutzer", "nutzer", "rollen", {U: ["admin"]}),
        S(U, "admin", "firma", "effort.grenzen", GRENZEN)],
       [(0, code, "ebenen.einstellung_unbekannt"), (1, code, "ebenen.einstellung_unbekannt"),
        (2, code, "ebenen.nicht_befugt")])
fall_s("setzen-bereich-falsch", ["OF9"],
       "das Thema gehört zum Bereich nutzer, die Option zum Bereich admin; ein falscher oder unbekannter Bereich wird abgelehnt",
       stand_lauf(),
       [S(U, "admin", "nutzer", "aussehen.thema", "hell"), S(ADM, "nutzer", "firma", "optionen.copilot_ohne_rueckfrage", True),
        S(U, "system", "nutzer", "aussehen.thema", "hell")],
       [(0, code, "ebenen.bereich_falsch"), (1, code, "ebenen.bereich_falsch"), (2, code, "ebenen.bereich_falsch")])
fall_s("setzen-ebene-unbekannt", ["A26"],
       "Ebenen außerhalb von firma, nutzer und gruppe <schluessel>",
       stand_lauf(),
       [S(ADM, "nutzer", "abteilung", "aussehen.thema", "hell"), S(ADM, "nutzer", "gruppe", "aussehen.thema", "hell"),
        S(ADM, "nutzer", "gruppe G-Eins", "aussehen.thema", "hell")],
       [(0, code, "ebenen.ebene_unbekannt"), (1, code, "ebenen.ebene_unbekannt"), (2, code, "ebenen.ebene_unbekannt")])
fall_s("setzen-gruppe-unbekannt", ["A27"], "ein Admin schreibt in eine Gruppe, die die Firma nicht kennt",
       stand_lauf(), [S(ADM, "nutzer", "gruppe g-drei", "aussehen.thema", "hell")],
       [(0, code, "ebenen.gruppe_unbekannt")])
fall_s("setzen-ebene-gesperrt", ["E2"],
       "die Grenzen des Efforts setzt nur die Firma: auf der Gruppe und beim Nutzer abgelehnt, auch für einen Admin",
       stand_lauf(),
       [S(ADM, "admin", "gruppe g-eins", "effort.grenzen", GRENZEN), S(U, "admin", "nutzer", "effort.grenzen", GRENZEN)],
       [(0, code, "ebenen.ebene_gesperrt"), (1, code, "ebenen.ebene_gesperrt")])
fall_s("setzen-wert-ungueltig", ["OF3", "OF4", "E2"],
       "Schriftgröße 40, Thema blau, ein Effort ultra in den Grenzen, ein Effort none für pi, eine unbekannte Klasse, die Option als Text",
       stand_lauf(),
       [S(U, "nutzer", "nutzer", "terminal.schriftgroesse", 40), S(U, "nutzer", "nutzer", "aussehen.thema", "blau"),
        S(ADM, "admin", "firma", "effort.grenzen", [{"harness": "copilot", "erlaubt": ["ultra"]}]),
        S(ADM, "admin", "firma", "effort.grenzen", [{"harness": "pi", "erlaubt": ["none"]}]),
        S(ADM, "admin", "firma", "harnesses", {"geheim": ["pi"]}),
        S(ADM, "admin", "firma", "optionen.copilot_ohne_rueckfrage", "an"),
        S(U, "nutzer", "nutzer", "terminal.schriftgroesse", True)],
       [(i, code, "ebenen.wert_ungueltig") for i in range(7)])
fall_s("setzen-ausser-grenze", ["E2", "OF9"],
       "die Firma erlaubt in jeder Klasse nur copilot und pi; der Nutzer wählt claude als Vorgabe, dann pi; ein Modell außerhalb der Liste",
       stand_lauf(firma={"harnesses": {"oeffentlich": ["copilot", "pi"], "intern": ["copilot", "pi"], "kundendaten": ["pi"]},
                         "modelle": {"oeffentlich": ["gpt-6-luna"], "intern": ["gpt-6-luna"], "kundendaten": ["qwen3:8b"]}}),
       [S(U, "nutzer", "nutzer", "sitzung.harness", "claude"), S(U, "nutzer", "nutzer", "sitzung.harness", "pi"),
        S(U, "nutzer", "nutzer", "sitzung.modell", "gpt-5.6-sol"), S(U, "nutzer", "nutzer", "sitzung.modell", "qwen3:8b"),
        S(U, "nutzer", "nutzer", "sitzung.effort", "medium"), SI(U)],
       [(0, code, "ebenen.ausser_grenze"), (1, angenommen, True), (2, code, "ebenen.ausser_grenze"), (3, angenommen, True),
        (4, angenommen, True), (5, feld("sitzung.harness", "wert"), "pi"), (5, feld("sitzung.effort", "wert"), "medium")])
fall_s("setzen-harness-opencode", ["OF9", "E2"],
       "opencode ist ein Harness des Katalogs: Die Firma setzt für opencode alle sieben Effort-Werte, der Nutzer wählt opencode und den Effort none; "
       "off (Wert von pi) und ultra sind für opencode ungültig",
       stand_lauf(),
       [S(ADM, "admin", "firma", "effort.grenzen",
          [{"harness": "opencode", "erlaubt": ["none", "minimal", "low", "medium", "high", "xhigh", "max"]}]),
        S(U, "nutzer", "nutzer", "sitzung.harness", "opencode"), S(U, "nutzer", "nutzer", "sitzung.effort", "none"),
        S(ADM, "admin", "firma", "effort.grenzen", [{"harness": "opencode", "erlaubt": ["off"]}]),
        S(ADM, "admin", "firma", "effort.grenzen", [{"harness": "opencode", "erlaubt": ["ultra"]}]), SI(U)],
       [(0, angenommen, True), (1, angenommen, True), (2, angenommen, True),
        (3, code, "ebenen.wert_ungueltig"), (4, code, "ebenen.wert_ungueltig"),
        (5, feld("sitzung.harness", "wert"), "opencode"), (5, feld("sitzung.effort", "wert"), "none"),
        (5, feld("effort.grenzen", "wert"),
         [{"harness": "opencode", "erlaubt": ["none", "minimal", "low", "medium", "high", "xhigh", "max"]}])])
fall_s("setzen-harness-opencode-ausser-grenze", ["E2", "OF9"],
       "die Firma erlaubt in jeder Klasse nur opencode; der Nutzer wählt pi, dann opencode",
       stand_lauf(firma={"harnesses": {"oeffentlich": ["opencode"], "intern": ["opencode"], "kundendaten": ["opencode"]}}),
       [S(U, "nutzer", "nutzer", "sitzung.harness", "pi"), S(U, "nutzer", "nutzer", "sitzung.harness", "opencode"), SI(U)],
       [(0, code, "ebenen.ausser_grenze"), (1, angenommen, True), (2, feld("sitzung.harness", "wert"), "opencode")])
fall_s("sicht-gruppenname", ["A26", "A27"],
       "der Stand trägt Anzeigenamen: sicht nennt als Herkunft weiter den Schlüssel der Gruppe, setzen auf die Gruppe nimmt den Wert wie ohne Namen",
       stand_lauf(gruppen={"g-eins": {"terminal.schriftgroesse": 15}},
                  gruppennamen={"g-eins": "Gruppe Entwicklung", "g-zwei": "Vertrieb"}),
       [SI(U), S(ADM, "nutzer", "gruppe g-eins", "aussehen.thema", "hell"), SI(U)],
       [(0, feld("terminal.schriftgroesse", "wert"), 15), (0, feld("terminal.schriftgroesse", "herkunft"), "gruppe g-eins"),
        (1, angenommen, True), (2, feld("aussehen.thema", "herkunft"), "gruppe g-eins")])
fall_s("setzen-einstellung-unbekannt", ["OF9"], "ein Schlüssel, den der Katalog nicht kennt",
       stand_lauf(), [S(U, "nutzer", "nutzer", "aussehen.schrift", "gross"), S(U, "nutzer", "nutzer", 7, "x")],
       [(0, code, "ebenen.einstellung_unbekannt"), (1, code, "ebenen.einstellung_unbekannt")])
# Abschnitt 5.1 an E7 des Schreibtors angeglichen (Entscheid des Orchestrators, 01.12.2026; Fund 8 der Prüfrunde vom 01.12.2026):
# `schreiben.freigabe_modell` und `schreiben.senken_zweite_person` sind auf keiner Ebene setzbar, auch nicht durch einen Admin
# und auch nicht mit dem Wert, der früher die Vorgabe war.
fall_s("setzen-schreiben-pflichten-nicht-setzbar", ["OF9"],
       "ein Admin setzt auf der Ebene der Firma schreiben.freigabe_modell (true, false) und schreiben.senken_zweite_person: "
       "der Katalog kennt beide nicht (Schreibtor E7)",
       stand_lauf(), [S(ADM, "admin", "firma", "schreiben.freigabe_modell", True),
                      S(ADM, "admin", "firma", "schreiben.freigabe_modell", False),
                      S(ADM, "admin", "firma", "schreiben.senken_zweite_person", True)],
       [(0, code, "ebenen.einstellung_unbekannt"), (1, code, "ebenen.einstellung_unbekannt"),
        (2, code, "ebenen.einstellung_unbekannt")])
fall_s("setzen-gruppe-verschaerft", ["A26", "A27"],
       "ein Admin verschärft die Gruppe g-eins gegen die Firma und versucht dann eine Lockerung; Gleichstand ist keine Lockerung",
       stand_lauf(firma={"modelle": {"intern": ["gpt-6-luna", "gpt-5.6-sol"]}, "optionen.copilot_ohne_rueckfrage": True}),
       [S(ADM, "admin", "gruppe g-eins", "modelle", {"intern": ["gpt-6-luna"]}),
        S(ADM, "admin", "gruppe g-eins", "modelle", {"intern": ["gpt-6-luna", "claude-sonnet-5.5"]}),
        S(ADM, "admin", "gruppe g-eins", "optionen.copilot_ohne_rueckfrage", True),
        S(U, "admin", "nutzer", "optionen.copilot_ohne_rueckfrage", False), SI(U), SI(V)],
       [(0, angenommen, True), (1, code, "ebenen.lockerung"), (2, angenommen, True), (3, angenommen, True),
        (4, feld("modelle", "wert"), {"intern": ["gpt-6-luna"]}), (4, feld("modelle", "herkunft"), "gruppe g-eins"),
        (4, feld("optionen.copilot_ohne_rueckfrage", "wert"), False),
        (4, feld("optionen.copilot_ohne_rueckfrage", "herkunft"), "nutzer"),
        (5, feld("optionen.copilot_ohne_rueckfrage", "herkunft"), "firma"),
        (5, feld("modelle", "wert"), {"intern": ["gpt-6-luna", "gpt-5.6-sol"]})])


# Optionen nach A30 (Entscheid des Orchestrators, 27.11.2026): je Option ein Fall „Nutzer setzt: abgelehnt“ und ein Fall
# „Admin setzt: angenommen“; der Herstellerzugang ist fest aus und nicht umstellbar, auch für Admins.
for _o in OPTIONEN:
    if KATALOG[_o]["richtung"] == "fest":
        continue
    _kurz = _o.split(".", 1)[1].replace("_", "-")
    _nutzer = "nutzer" in KATALOG[_o]["ebenen"]
    fall_s(f"option-{_kurz}-nutzer-abgelehnt", ["A30", "A31", "A26"],
           f"ein Nutzer schaltet {_o} auf der Firmenebene an (nicht befugt) und auf seiner Ebene an "
           + ("(Lockerung)" if _nutzer else "(Ebene gesperrt)") + "; der Wert bleibt aus",
           stand_lauf(),
           [S(U, "admin", "firma", _o, True), S(U, "admin", "nutzer", _o, True), SI(U)],
           [(0, code, "ebenen.nicht_befugt"), (1, code, "ebenen.lockerung" if _nutzer else "ebenen.ebene_gesperrt"),
            (2, feld(_o, "wert"), False), (2, feld(_o, "herkunft"), "firma"),
            (2, feld(_o, "aenderbar"), False), (2, feld(_o, "grund"), "nur_admin")])
    fall_s(f"option-{_kurz}-admin-angenommen", ["A30", "A31", "A27"],
           f"ein Admin schaltet {_o} für die Firma an; der Nutzer sieht an mit Herkunft firma"
           + ("; er schaltet für sich wieder aus (strenger)" if _nutzer else "; ändern darf er ihn nicht"),
           stand_lauf(),
           [S(ADM, "admin", "firma", _o, True), SI(U), SI(ADM)]
           + ([S(U, "admin", "nutzer", _o, False), SI(U)] if _nutzer else [S(U, "admin", "nutzer", _o, False)]),
           [(0, angenommen, True), (1, feld(_o, "wert"), True), (1, feld(_o, "herkunft"), "firma"),
            (1, feld(_o, "aenderbar"), _nutzer), (1, feld(_o, "grund"), "nur_strenger" if _nutzer else "nur_admin"),
            (2, feld(_o, "aenderbar"), True), (2, feld(_o, "grund"), None)]
           + ([(3, angenommen, True), (4, feld(_o, "wert"), False), (4, feld(_o, "herkunft"), "nutzer")] if _nutzer
              else [(3, code, "ebenen.ebene_gesperrt")]))

# Fristen der Freigabe (Entscheid des Orchestrators, 27.11.2026; README Abschnitt 15.1.2): je Frist ein Fall „Nutzer setzt:
# abgelehnt“ und ein Fall „Admin setzt: angenommen“ mit den Grenzen 1 und 86400000 (24 h).
for _f in FRISTEN:
    _kurz = _f.split(".", 1)[1].replace("_", "-")
    _vorgabe = KATALOG[_f]["vorgabe"]
    fall_s(f"frist-{_kurz}-nutzer-abgelehnt", ["A26", "A27"],
           f"ein Nutzer setzt {_f} auf der Firmenebene (nicht befugt) und auf seiner Ebene (Ebene gesperrt); die Vorgabe bleibt",
           stand_lauf(),
           [S(U, "admin", "firma", _f, 120000), S(U, "admin", "nutzer", _f, 120000), S(U, "nutzer", "nutzer", _f, 120000), SI(U)],
           [(0, code, "ebenen.nicht_befugt"), (1, code, "ebenen.ebene_gesperrt"), (2, code, "ebenen.bereich_falsch"),
            (3, feld(_f, "wert"), _vorgabe), (3, feld(_f, "herkunft"), "firma"),
            (3, feld(_f, "aenderbar"), False), (3, feld(_f, "grund"), "nur_admin")])
    fall_s(f"frist-{_kurz}-admin-angenommen", ["A26", "A27"],
           f"ein Admin setzt {_f} für die Firma auf 24 h, die obere Grenze; 0 und mehr als 24 h sind ungültig, eine Gruppe "
           "darf die Frist nicht tragen; der Nutzer sieht den Wert mit Herkunft firma und darf ihn nicht ändern",
           stand_lauf(),
           [S(ADM, "admin", "firma", _f, 86400000), SI(U), SI(ADM), S(ADM, "admin", "firma", _f, 0),
            S(ADM, "admin", "firma", _f, 86400001), S(ADM, "admin", "gruppe g-eins", _f, 1), S(ADM, "admin", "firma", _f, None),
            SI(U)],
           [(0, angenommen, True), (1, feld(_f, "wert"), 86400000), (1, feld(_f, "herkunft"), "firma"),
            (1, feld(_f, "aenderbar"), False), (1, feld(_f, "grund"), "nur_admin"),
            (2, feld(_f, "aenderbar"), True), (2, feld(_f, "grund"), None),
            (3, code, "ebenen.wert_ungueltig"), (4, code, "ebenen.wert_ungueltig"), (5, code, "ebenen.ebene_gesperrt"),
            (6, angenommen, True), (7, feld(_f, "wert"), _vorgabe)])

# Wirksame Frist je MCP-Server (Entscheid des Orchestrators, 27.11.2026; README Abschnitt 15.1.2): der kleinere Wert aus Katalog
# und Firmendatei. Der erste Fall ist genau der Fall des Entscheids: Katalog 120 s, Server x 30 s, wirksam 30 s mit Herkunft Server x.
_F, _E = "aufsicht.freigabefrist_ms", "aufsicht.einloesefrist_ms"
fall_s("frist-wirksam-server-strenger", ["A26", "A27"],
       "der Katalog sagt 120 s, die Firmendatei sagt für den Server x 30 s; wirksam sind 30 s mit Herkunft Firmendatei, Server x",
       stand_lauf(firma={_F: 120000}),
       [FR(U, _F, ("x", 30000)), FR(ADM, _F, ("x", 30000))],
       [(0, frist_von("x", "wert"), 30000), (0, frist_von("x", "herkunft"), "firmendatei"),
        (1, frist_von("x", "wert"), 30000), (1, frist_von("x", "herkunft"), "firmendatei")])
fall_s("frist-wirksam-je-server", ["A26", "A27"],
       "je Server der kleinere Wert: strenger als der Katalog gilt der Server, gleich gilt der Server, lockerer oder ohne eigenen Wert "
       "gilt der Katalog; ein Admin senkt den Katalog unter den Server, dann gilt der Katalog; zurückgenommen gilt die Vorgabe",
       stand_lauf(),
       [FR(U, _E, ("tickets", 60000), ("wiki", None), ("ablage", 3600000), ("kalender", 300000)),
        S(ADM, "admin", "firma", _E, 30000),
        FR(U, _E, ("tickets", 60000), ("wiki", None)),
        S(ADM, "admin", "firma", _E, None),
        FR(U, _F, ("tickets", 90000), ("wiki", 1))],
       [(0, frist_von("tickets", "wert"), 60000), (0, frist_von("tickets", "herkunft"), "firmendatei"),
        (0, frist_von("wiki", "wert"), 300000), (0, frist_von("wiki", "herkunft"), "katalog"),
        (0, frist_von("ablage", "wert"), 300000), (0, frist_von("ablage", "herkunft"), "katalog"),
        (0, frist_von("kalender", "wert"), 300000), (0, frist_von("kalender", "herkunft"), "firmendatei"),
        (1, angenommen, True),
        (2, frist_von("tickets", "wert"), 30000), (2, frist_von("tickets", "herkunft"), "katalog"),
        (2, frist_von("wiki", "wert"), 30000), (2, frist_von("wiki", "herkunft"), "katalog"),
        (3, angenommen, True),
        (4, frist_von("tickets", "wert"), 60000), (4, frist_von("tickets", "herkunft"), "katalog"),
        (4, frist_von("wiki", "wert"), 1), (4, frist_von("wiki", "herkunft"), "firmendatei")])

_H = "optionen.herstellerzugang"
fall_s("option-herstellerzugang-fest", ["A11", "A30", "A31"],
       "der Herstellerzugang ist im Pilot fest aus: ein Admin setzt ihn auf Firma oder Gruppe an oder aus, ein Nutzer auf seiner Ebene; "
       "alles abgelehnt, auch ein Wert, den der Stand schon trägt, wirkt nicht",
       stand_lauf(firma={_H: True}),
       [S(ADM, "admin", "firma", _H, True), S(ADM, "admin", "firma", _H, False), S(ADM, "admin", "gruppe g-eins", _H, False),
        S(U, "admin", "nutzer", _H, True), S(ADM, "admin", "firma", _H, None), SI(ADM), SI(U)],
       [(i, code, "ebenen.ebene_gesperrt") for i in range(5)]
       + [(5, feld(_H, "wert"), False), (5, feld(_H, "herkunft"), "firma"), (5, feld(_H, "aenderbar"), False),
          (5, feld(_H, "grund"), "fest"), (6, feld(_H, "aenderbar"), False), (6, feld(_H, "grund"), "fest")])

# Admin-Feld leseklassen (Projektentscheid, 27.11.2026; README Abschnitt 15.11). Form wie rust/spec/datentor/person/VERTRAG.md
# Abschnitt 3. Die Wirkfälle (F1, F2, P2) stehen in rust/spec/datentor/person/sichtbar/ und werden hier nicht gedoppelt.
_L = "leseklassen"
W = "ps_00000000000000000000000000000c03"


def LE(ebene, wer, klasse):
    return {"ebene": ebene, "wer": wer, "klasse": klasse}


LISTE = [LE("gruppe", "g-eins", "intern"), LE("nutzer", U, "oeffentlich"), LE("gruppe", "g-zwei", "kundendaten")]

fall_s("leseklassen-admin-setzt", ["A05", "A26", "A27"],
       "ein Admin setzt die Leseklassen für zwei Gruppen und einen Nutzer auf der Firmenebene; die Admin-Sicht zeigt die ganze Liste",
       stand_lauf(),
       [S(ADM, "admin", "firma", _L, LISTE), SI(ADM)],
       [(0, angenommen, True), (1, feld(_L, "wert"), LISTE), (1, feld(_L, "herkunft"), "firma"),
        (1, feld(_L, "aenderbar"), True), (1, feld(_L, "grund"), None)])
fall_s("leseklassen-nutzer-setzt", ["A05", "A27"],
       "ein Nutzer setzt die Leseklassen auf der Firmenebene (nicht befugt), für seine Gruppe und für sich (Ebene gesperrt); "
       "die Liste bleibt leer, also liest er nichts",
       stand_lauf(),
       [S(U, "admin", "firma", _L, [LE("nutzer", U, "kundendaten")]),
        S(U, "admin", "gruppe g-eins", _L, [LE("nutzer", U, "kundendaten")]),
        S(U, "admin", "nutzer", _L, [LE("nutzer", U, "kundendaten")]), SI(U)],
       [(0, code, "ebenen.nicht_befugt"), (1, code, "ebenen.ebene_gesperrt"), (2, code, "ebenen.ebene_gesperrt"),
        (3, feld(_L, "wert"), []), (3, feld(_L, "aenderbar"), False), (3, feld(_L, "grund"), "nur_admin")])
fall_s("leseklassen-klasse-unbekannt", ["A05", "D14"],
       "eine Klasse, die nicht byte-genau in klassen steht: geheim, Intern und intern mit Leerzeichen",
       stand_lauf(),
       [S(ADM, "admin", "firma", _L, [LE("gruppe", "g-eins", "geheim")]),
        S(ADM, "admin", "firma", _L, [LE("gruppe", "g-eins", "Intern")]),
        S(ADM, "admin", "firma", _L, [LE("nutzer", U, "intern ")]), SI(ADM)],
       [(0, code, "ebenen.wert_ungueltig"), (1, code, "ebenen.wert_ungueltig"), (2, code, "ebenen.wert_ungueltig"),
        (3, feld(_L, "wert"), [])])
fall_s("leseklassen-paar-doppelt", ["A05", "A139"],
       "dasselbe Paar aus ebene und wer zweimal, mit anderer und mit gleicher Klasse; gleiches wer auf verschiedener Ebene ist kein Doppel",
       stand_lauf(),
       [S(ADM, "admin", "firma", _L, [LE("nutzer", U, "intern"), LE("nutzer", U, "oeffentlich")]),
        S(ADM, "admin", "firma", _L, [LE("gruppe", "g-eins", "intern"), LE("gruppe", "g-eins", "intern")]),
        S(ADM, "admin", "firma", _L, [LE("gruppe", "g-eins", "intern"), LE("gruppe", "g-zwei", "intern")])],
       [(0, code, "ebenen.wert_ungueltig"), (1, code, "ebenen.wert_ungueltig"), (2, angenommen, True)])
fall_s("leseklassen-feld-unbekannt", ["A05"],
       "ein Eintrag mit dem unbekannten Feld kunden (Frage F4), ein Eintrag ohne klasse, die Liste als Objekt",
       stand_lauf(),
       [S(ADM, "admin", "firma", _L, [dict(LE("gruppe", "g-eins", "intern"), kunden=["k-a"])]),
        S(ADM, "admin", "firma", _L, [{"ebene": "gruppe", "wer": "g-eins"}]),
        S(ADM, "admin", "firma", _L, {"leseklassen": [LE("gruppe", "g-eins", "intern")]})],
       [(i, code, "ebenen.wert_ungueltig") for i in range(3)])
fall_s("leseklassen-null", ["A05"],
       "null ist für leseklassen kein Wert und keine Rücknahme, auch nicht als klasse oder wer; der gesetzte Wert bleibt",
       stand_lauf(firma={_L: [LE("gruppe", "g-eins", "intern")]}),
       [S(ADM, "admin", "firma", _L, None), S(ADM, "admin", "firma", _L, [LE("gruppe", "g-eins", None)]),
        S(ADM, "admin", "firma", _L, [LE("nutzer", None, "intern")]), S(ADM, "admin", "firma", _L, [None]), SI(ADM)],
       [(i, code, "ebenen.wert_ungueltig") for i in range(4)]
       + [(4, feld(_L, "wert"), [LE("gruppe", "g-eins", "intern")])])
fall_s("leseklassen-form-ungueltig", ["A05", "A12"],
       "ein Konto statt eines Pseudonyms (der Dienst ordnet vorher zu), eine Gruppe, die die Firma nicht kennt, "
       "und eine Ebene rolle; alles abgelehnt",
       stand_lauf(),
       [S(ADM, "admin", "firma", _L, [LE("nutzer", "konto-beispiel", "intern")]),
        S(ADM, "admin", "firma", _L, [LE("gruppe", "g-drei", "intern")]),
        S(ADM, "admin", "firma", _L, [LE("rolle", "g-eins", "intern")])],
       [(i, code, "ebenen.wert_ungueltig") for i in range(3)])
_VIELE = [LE("nutzer", "ps_%032x" % (0x100000 + i), "oeffentlich") for i in range(LESE_MAX + 1)]
fall_s("leseklassen-4097", ["A05"],
       "4096 Einträge sind die Grenze und werden angenommen; 4097 Einträge sind ungültig, und der Stand bleibt bei 4096",
       stand_lauf(),
       [S(ADM, "admin", "firma", _L, _VIELE[:LESE_MAX]), S(ADM, "admin", "firma", _L, _VIELE)],
       [(0, angenommen, True), (1, code, "ebenen.wert_ungueltig")])
fall_s("leseklassen-sicht-nutzer", ["A05", "A12", "E3"],
       "die Sicht zeigt dem Nutzer nur die Einträge, die ihn nennen: seinen eigenen und den seiner Gruppe, unverändert und ohne Rangfolge; "
       "nicht änderbar, Grund nur_admin. Der Admin sieht die ganze Liste",
       stand_lauf(firma={_L: [LE("gruppe", "g-eins", "kundendaten"), LE("nutzer", W, "kundendaten"), LE("nutzer", U, "oeffentlich"),
                              LE("gruppe", "g-zwei", "intern")]}),
       [SI(U), SI(V), SI(W), SI(ADM)],
       [(0, feld(_L, "wert"), [LE("gruppe", "g-eins", "kundendaten"), LE("nutzer", U, "oeffentlich")]),
        (0, feld(_L, "herkunft"), "firma"), (0, feld(_L, "aenderbar"), False), (0, feld(_L, "grund"), "nur_admin"),
        (1, feld(_L, "wert"), [LE("gruppe", "g-zwei", "intern")]),
        (2, feld(_L, "wert"), [LE("nutzer", W, "kundendaten")]),
        (3, feld(_L, "aenderbar"), True), (3, lambda e: len(e["einstellungen"][_L]["wert"]), 4)])
# Fehlende Firmenvorgabe (Entscheid des Orchestrators, 27.11.2026; schließt OPEN 30): ohne Datei lädt der Lader keine Admins und
# eine leere leseklassen. Die Regeln der Firma gelten weiter; jede Änderung eines Admins lehnt setzen ab.
_STAND_OHNE_VORGABE = dict(stand_lauf(firma={"effort.grenzen": GRENZEN, _L: []}), admins=[])
fall_s("ohne-firmenvorgabe-keine-admins", ["A05", "E1"],
       "die Firmenvorgabe fehlt: niemand ist Admin, und setzen lehnt jede Änderung der Firmenebene und einer Gruppe mit "
       "ebenen.nicht_befugt ab, auch für ein Konto, das vorher Admin war; die Regeln der Firma gelten weiter, ein Nutzer "
       "setzt seine Nutzerebene, und leseklassen bleibt leer",
       _STAND_OHNE_VORGABE,
       [S(ADM, "admin", "firma", _L, [LE("nutzer", U, "intern")]), S(ADM, "admin", "firma", "effort.grenzen", []),
        S(ADM, "admin", "gruppe g-eins", "optionen.herabstufen", True), S(U, "nutzer", "nutzer", "aussehen.thema", "hell"),
        SI(U), SI(ADM)],
       [(0, code, "ebenen.nicht_befugt"), (1, code, "ebenen.nicht_befugt"), (2, code, "ebenen.nicht_befugt"),
        (3, angenommen, True), (4, feld("effort.grenzen", "wert"), GRENZEN), (4, feld("effort.grenzen", "herkunft"), "firma"),
        (4, feld(_L, "wert"), []), (5, feld(_L, "aenderbar"), False), (5, feld("aussehen.thema", "wert"), "system")])


# Regeldatei des Gate (Auftrag G7 und Entscheide des Orchestrators, 04.12.2026; README Abschnitte 15.1 und 15.15). Kein Schlüssel
# schaltet das Gate ab oder lockert es; gate.aus und gate.erlauben kennt der Katalog nicht (kein neuer Code).
_GS, _GM = "gate.sperrliste", "gate.mcp"
fall_s("gate-sperrliste-ebenen-angenommen", ["A02", "A26", "A27"],
       "gate.sperrliste auf Firma, Gruppe und Nutzer: die Sicht zeigt die Vereinigung byte-genau sortiert und ohne Doppel, Herkunft "
       "ist die tiefste Ebene, die einen Eintrag ergänzt; ein Eintrag, den eine höhere Ebene schon trägt, ändert die Herkunft nicht "
       "(Gleichstand); null nimmt nur den Eintrag der eigenen Ebene zurück; git push und git  push bleiben zwei Texte",
       stand_lauf(),
       [S(ADM, "admin", "firma", _GS, ["sudo", "git push"]), S(ADM, "admin", "gruppe g-eins", _GS, ["npm publish", "git push"]),
        S(U, "admin", "nutzer", _GS, ["rm -rf /tmp", "git  push"]), SI(U), SI(V), SI(ADM),
        S(U, "admin", "nutzer", _GS, ["sudo"]), SI(U), S(U, "admin", "nutzer", _GS, None), SI(U), SI(W)],
       [(0, angenommen, True), (1, angenommen, True), (2, angenommen, True),
        (3, feld(_GS, "wert"), ["git  push", "git push", "npm publish", "rm -rf /tmp", "sudo"]), (3, feld(_GS, "herkunft"), "nutzer"),
        (3, feld(_GS, "aenderbar"), True), (3, feld(_GS, "grund"), "nur_strenger"),
        (4, feld(_GS, "wert"), ["git push", "sudo"]), (4, feld(_GS, "herkunft"), "firma"),
        (5, feld(_GS, "aenderbar"), True), (5, feld(_GS, "grund"), None),
        (6, angenommen, True), (7, feld(_GS, "wert"), ["git push", "npm publish", "sudo"]),
        (7, feld(_GS, "herkunft"), "gruppe g-eins"), (8, angenommen, True), (9, feld(_GS, "herkunft"), "gruppe g-eins"),
        (10, feld(_GS, "wert"), ["git push", "sudo"])])
_VIELE_GS = ["befehl %03d" % i for i in range(GATE_SPERR_MAX + 1)]
fall_s("gate-sperrliste-form-ungueltig", ["A02", "A27"],
       "ungültige Formen von gate.sperrliste: keine Liste, kein Text, leerer Text, nur Leerraum, Zeilenende, Steuerzeichen, DEL, "
       "Nicht-ASCII, 257 Byte, 257 Einträge, ein Doppel; gültig sind die Grenzen 256 Byte und 256 Einträge und ein Tab im Text",
       stand_lauf(),
       [S(ADM, "admin", "firma", _GS, "sudo"), S(ADM, "admin", "firma", _GS, [5]), S(ADM, "admin", "firma", _GS, [""]),
        S(ADM, "admin", "firma", _GS, [" \t "]), S(ADM, "admin", "firma", _GS, ["git\npush"]),
        S(ADM, "admin", "firma", _GS, ["git\u0001push"]), S(ADM, "admin", "firma", _GS, ["git\u007fpush"]),
        S(ADM, "admin", "firma", _GS, ["sud\u00f6"]), S(ADM, "admin", "firma", _GS, ["a" * 257]),
        S(ADM, "admin", "firma", _GS, _VIELE_GS), S(ADM, "admin", "firma", _GS, ["sudo", "sudo"]),
        S(U, "admin", "nutzer", _GS, ["sudo", "sudo"]),
        S(ADM, "admin", "firma", _GS, ["a" * 256, "git\tpush"]), S(ADM, "admin", "firma", _GS, _VIELE_GS[:GATE_SPERR_MAX])],
       [(i, code, "ebenen.wert_ungueltig") for i in range(12)] + [(12, angenommen, True), (13, angenommen, True)])
_SERVER = ["s%02d" % i for i in range(GATE_MCP_MAX + 1)]
fall_s("gate-mcp-nur-firma", ["A02", "A26", "A27"],
       "gate.mcp setzt nur ein Admin auf der Firma; Gruppe und Nutzer sind ebenen.ebene_gesperrt; falsches Muster, Doppel und "
       "65 Einträge sind ebenen.wert_ungueltig, 64 Einträge gültig; der Nutzer sieht den Wert, ändern darf er ihn nicht",
       stand_lauf(),
       [S(ADM, "admin", "firma", _GM, ["wiki", "tickets"]), S(ADM, "admin", "gruppe g-eins", _GM, ["tickets"]),
        S(U, "admin", "nutzer", _GM, []), S(ADM, "admin", "nutzer", _GM, ["tickets"]),
        S(ADM, "admin", "firma", _GM, ["Tickets"]), S(ADM, "admin", "firma", _GM, ["-tickets"]),
        S(ADM, "admin", "firma", _GM, ["t" * 65]), S(ADM, "admin", "firma", _GM, ["tickets", "tickets"]),
        S(ADM, "admin", "firma", _GM, _SERVER), S(ADM, "admin", "firma", _GM, "tickets"), SI(U),
        S(ADM, "admin", "firma", _GM, _SERVER[:GATE_MCP_MAX])],
       [(0, angenommen, True), (1, code, "ebenen.ebene_gesperrt"), (2, code, "ebenen.ebene_gesperrt"),
        (3, code, "ebenen.ebene_gesperrt")] + [(i, code, "ebenen.wert_ungueltig") for i in range(4, 10)]
       + [(10, feld(_GM, "wert"), ["wiki", "tickets"]), (10, feld(_GM, "herkunft"), "firma"), (10, feld(_GM, "aenderbar"), False),
          (10, feld(_GM, "grund"), "nur_admin"), (11, angenommen, True)])
fall_s("gate-kein-schalter", ["A02"],
       "kein Schlüssel schaltet das Gate ab oder lockert es: gate.aus, gate.erlauben, gate und gate.regeln kennt der Katalog nicht, "
       "auch nicht für einen Admin auf der Firma",
       stand_lauf(),
       [S(ADM, "admin", "firma", "gate.aus", True), S(ADM, "admin", "firma", "gate.erlauben", ["sudo"]),
        S(ADM, "admin", "gruppe g-eins", "gate.aus", True), S(U, "admin", "nutzer", "gate.erlauben", ["sudo"]),
        S(ADM, "admin", "firma", "gate", {"aus": True}), S(ADM, "admin", "firma", "gate.regeln", None)],
       [(i, code, "ebenen.einstellung_unbekannt") for i in range(6)])
fall_s("gate-nutzer-ohne-adminrecht", ["A02", "A26", "OF9"],
       "ein Nutzer ohne Admin-Recht setzt gate.sperrliste auf Firma und Gruppe (nicht befugt) und auf seiner Ebene (angenommen, nur "
       "strenger); gate.mcp auf der Firma ist ebenfalls nicht befugt; der Bereich muss admin sein",
       stand_lauf(firma={_GS: ["sudo"]}),
       [S(U, "admin", "firma", _GS, ["git push"]), S(U, "admin", "gruppe g-eins", _GS, ["git push"]),
        S(U, "admin", "firma", _GM, ["tickets"]), S(U, "nutzer", "nutzer", _GS, ["git push"]),
        S(U, "admin", "nutzer", _GS, ["git push"]), SI(U)],
       [(0, code, "ebenen.nicht_befugt"), (1, code, "ebenen.nicht_befugt"), (2, code, "ebenen.nicht_befugt"),
        (3, code, "ebenen.bereich_falsch"), (4, angenommen, True), (5, feld(_GS, "wert"), ["git push", "sudo"]),
        (5, feld(_GS, "herkunft"), "nutzer")])


# Preis je Route und Modell (A85; Auftrag des Orchestrators, 04.12.2026, abgestimmt mit dem Vertrag modellweg; README Abschnitte 15.1 und 15.16).
_KP, _KM = "kosten.preise", "kosten.mitschreiben"
PREISE = {"waehrung": "EUR", "einheit": 9, "routen": {
    "cloud-a": [{"modell": "cloud-a/modell-a", "preis_ein": 3000, "preis_aus": 15000},
                {"modell": "cloud-a/modell-b", "preis_ein": 1, "preis_aus": 2}],
    "lokal": [{"modell": "lokal/modell-a", "preis_ein": 0, "preis_aus": 0}]}}


def pr(**ersetzt):
    """PREISE mit ersetzten Feldern der obersten Ebene; None entfernt ein Feld."""
    w = copy.deepcopy(PREISE)
    for k, v in ersetzt.items():
        if v is None:
            w.pop(k)
        else:
            w[k] = v
    return w


def pm(modell="m", ein=1, aus=1, **mehr):
    return dict({"modell": modell, "preis_ein": ein, "preis_aus": aus}, **mehr)


fall_s("kosten-firma-angenommen", ["A85", "A27"],
       "ein Admin setzt kosten.preise und kosten.mitschreiben auf der Firma; der Nutzer sieht beide mit Herkunft firma und darf sie "
       "nicht ändern (nur_admin), der Admin darf; null nimmt beide zurück, danach gelten die Vorgaben {} und true",
       stand_lauf(),
       [SI(U), S(ADM, "admin", "firma", _KP, PREISE), S(ADM, "admin", "firma", _KM, False), SI(U), SI(ADM),
        S(ADM, "admin", "firma", _KP, None), S(ADM, "admin", "firma", _KM, None), SI(U)],
       [(0, feld(_KP, "wert"), {}), (0, feld(_KM, "wert"), True), (0, feld(_KM, "herkunft"), "firma"),
        (1, angenommen, True), (2, angenommen, True),
        (3, feld(_KP, "wert"), PREISE), (3, feld(_KP, "herkunft"), "firma"), (3, feld(_KP, "aenderbar"), False),
        (3, feld(_KP, "grund"), "nur_admin"), (3, feld(_KM, "wert"), False), (3, feld(_KM, "aenderbar"), False),
        (3, feld(_KM, "grund"), "nur_admin"), (4, feld(_KP, "aenderbar"), True), (4, feld(_KP, "grund"), None),
        (4, feld(_KM, "aenderbar"), True), (5, angenommen, True), (6, angenommen, True),
        (7, feld(_KP, "wert"), {}), (7, feld(_KM, "wert"), True)])
_MODELLE_17 = [pm("m%02d" % i) for i in range(PREIS_MODELLE_MAX + 1)]
_ROUTEN_65 = {"r%02d" % i: [pm()] for i in range(PREIS_ROUTEN_MAX + 1)}
_UNGUELTIG_KP = [
    pr(waehrung="eur"), pr(waehrung="EURO"), pr(waehrung="EU"), pr(einheit=10), pr(einheit=-1), pr(einheit=9.5), pr(einheit="9"),
    pr(routen={"r": [pm(ein=-1)]}), pr(routen={"r": [pm(aus=-1)]}), pr(routen={"r": [pm(ein=1000001)]}),
    pr(routen={"r": [pm(aus=1000001)]}), pr(routen={"r": [pm(ein=1.5)]}), pr(routen={"r": [pm(ein="1")]}),
    pr(routen={"r": [pm(), pm()]}), pr(routen={"r": _MODELLE_17}), pr(routen=_ROUTEN_65), pr(routen={"r": []}),
    dict(PREISE, x=1), pr(routen={"r": [pm(anbieter="x")]}), pr(routen={"R": [pm()]}), pr(routen={"r": [pm("a b")]}),
    pr(einheit=None), pr(routen=[]), [], "EUR"]
fall_s("kosten-preise-form-ungueltig", ["A85", "A27"],
       "ungültige Formen von kosten.preise je Feld: waehrung klein, vierstellig oder zweistellig; einheit 10, -1, keine Ganzzahl, "
       "Text; ein Preis negativ, 1000001 oder keine Ganzzahl; ein Modell doppelt; 17 Modelle; 65 Routen; eine leere Modellliste; "
       "ein Zusatzfeld oben und im Modell; eine Route groß; ein Modell mit Leerzeichen; ein fehlendes Feld; routen als Liste; keine "
       "Objekte; kosten.mitschreiben als Text und Zahl; gültig sind {} und die Grenzen 16 Modelle, 64 Routen, Preise 0 und 1000000, "
       "einheit 0",
       stand_lauf(),
       [S(ADM, "admin", "firma", _KP, w) for w in _UNGUELTIG_KP]
       + [S(ADM, "admin", "firma", _KM, "an"), S(ADM, "admin", "firma", _KM, 1),
          S(ADM, "admin", "firma", _KP, {}), S(ADM, "admin", "firma", _KP, pr(routen={"r": _MODELLE_17[:PREIS_MODELLE_MAX]})),
          S(ADM, "admin", "firma", _KP, pr(routen={k: v for k, v in list(_ROUTEN_65.items())[:PREIS_ROUTEN_MAX]})),
          S(ADM, "admin", "firma", _KP, pr(waehrung="USD", einheit=0, routen={"r": [pm(ein=0, aus=1000000)]}))],
       [(i, code, "ebenen.wert_ungueltig") for i in range(len(_UNGUELTIG_KP) + 2)]
       + [(len(_UNGUELTIG_KP) + 2 + i, angenommen, True) for i in range(4)])
fall_s("kosten-ebene-gesperrt", ["A85", "A27"],
       "kosten.preise und kosten.mitschreiben stehen nur auf der Ebene firma: auf einer Gruppe und auf der Ebene einer Person "
       "ebenen.ebene_gesperrt, auch für einen Admin und auch mit null",
       stand_lauf(),
       [S(ADM, "admin", "gruppe g-eins", _KP, PREISE), S(ADM, "admin", "gruppe g-eins", _KM, False),
        S(ADM, "admin", "nutzer", _KP, PREISE), S(U, "admin", "nutzer", _KM, False), S(U, "admin", "nutzer", _KP, None)],
       [(i, code, "ebenen.ebene_gesperrt") for i in range(5)])
fall_s("kosten-nutzer-ohne-adminrecht", ["A85", "A27", "OF9"],
       "ein Nutzer ohne Admin-Recht setzt kosten.preise oder kosten.mitschreiben auf der Firma: ebenen.nicht_befugt; mit Bereich "
       "nutzer: ebenen.bereich_falsch",
       stand_lauf(),
       [S(U, "admin", "firma", _KP, PREISE), S(U, "admin", "firma", _KM, False), S(U, "nutzer", "firma", _KM, False)],
       [(0, code, "ebenen.nicht_befugt"), (1, code, "ebenen.nicht_befugt"), (2, code, "ebenen.bereich_falsch")])
# Modellstufen und Wahl nach Preis (A29, A87; README Abschnitt 15.22). Beide Schlüssel nur auf der Firma.
_MS, _MP = "modellwahl.stufen", "modellwahl.nach_preis"
_STUFEN = [{"name": "alpha", "eintraege": [{"route": "r-eins", "modell": "m1"}, {"route": "r-eins", "modell": "m2"}]},
           {"name": "beta", "eintraege": [{"route": "r-eins", "modell": "m3"}]}]
fall_s("modellwahl-stufen-admin-angenommen", ["A29", "A87", "A27"],
       "ein Admin legt zwei Stufen an und schaltet die Wahl nach Preis an; der Nutzer sieht beide mit Herkunft firma und darf sie nicht "
       "ändern; auf einer frischen Installation sind die Stufen leer und die Wahl nach Preis aus; null nimmt beide zurück",
       stand_lauf(),
       [SI(U), S(ADM, "admin", "firma", _MS, _STUFEN), S(ADM, "admin", "firma", _MP, True), SI(U), SI(ADM),
        S(ADM, "admin", "firma", _MS, None), S(ADM, "admin", "firma", _MP, None), SI(U)],
       [(0, feld(_MS, "wert"), []), (0, feld(_MP, "wert"), False), (0, feld(_MP, "herkunft"), "firma"),
        (1, angenommen, True), (2, angenommen, True),
        (3, feld(_MS, "wert"), _STUFEN), (3, feld(_MS, "herkunft"), "firma"), (3, feld(_MS, "aenderbar"), False),
        (3, feld(_MS, "grund"), "nur_admin"), (3, feld(_MP, "wert"), True), (3, feld(_MP, "aenderbar"), False),
        (4, feld(_MS, "aenderbar"), True), (4, feld(_MP, "aenderbar"), True), (5, angenommen, True), (6, angenommen, True),
        (7, feld(_MS, "wert"), []), (7, feld(_MP, "wert"), False)])
_E_OK = {"route": "r", "modell": "m"}
_UNGUELTIG_MS = [
    {}, "alpha", [{"name": "a"}], [{"eintraege": [_E_OK]}], [{"name": "a", "eintraege": []}],
    [{"name": "a", "eintraege": [_E_OK], "x": 1}], [{"name": "a", "eintraege": [dict(_E_OK, x=1)]}],
    [{"name": "A", "eintraege": [_E_OK]}], [{"name": "", "eintraege": [_E_OK]}], [{"name": 1, "eintraege": [_E_OK]}],
    [{"name": "a" + "b" * 64, "eintraege": [_E_OK]}],
    [{"name": "a", "eintraege": [{"route": "R", "modell": "m"}]}], [{"name": "a", "eintraege": [{"route": "r", "modell": "m m"}]}],
    [{"name": "a", "eintraege": [{"route": "r"}]}], [{"name": "a", "eintraege": [{"modell": "m"}]}],
    [{"name": "a", "eintraege": [{"route": "r", "modell": ""}]}], [{"name": "a", "eintraege": [{"route": "r", "modell": 1}]}],
    [{"name": "a", "eintraege": [{"route": "r", "modell": "x" * 129}]}], [{"name": "a", "eintraege": _E_OK}],
    [{"name": "a", "eintraege": [_E_OK, _E_OK]}],
    [{"name": "a", "eintraege": [_E_OK]}, {"name": "a", "eintraege": [{"route": "r", "modell": "n"}]}],
    [{"name": "a", "eintraege": [_E_OK]}, {"name": "b", "eintraege": [_E_OK]}],
    [{"name": "s%02d" % i, "eintraege": [{"route": "r", "modell": "m%02d" % i}]} for i in range(STUFEN_MAX + 1)],
    [{"name": "a", "eintraege": [{"route": "r", "modell": "m%02d" % i} for i in range(STUFENEINTRAEGE_MAX + 1)]}]]
fall_s("modellwahl-form-ungueltig", ["A29", "A87", "A27"],
       "ungültige Formen von modellwahl.stufen je Feld: kein Array, Zusatzfeld oben und im Eintrag, fehlende Felder, leere "
       "Eintragsliste, Name groß, leer, Zahl oder 65 Zeichen, Route groß, Modell mit Leerzeichen, leer, Zahl oder 129 Zeichen, "
       "Einträge als Objekt, ein Paar doppelt, ein Name doppelt, ein Paar in zwei Stufen, 17 Stufen, 17 Einträge; "
       "modellwahl.nach_preis als Text und Zahl; gültig sind [], 16 Stufen und 16 Einträge",
       stand_lauf(),
       [S(ADM, "admin", "firma", _MS, w) for w in _UNGUELTIG_MS]
       + [S(ADM, "admin", "firma", _MP, "an"), S(ADM, "admin", "firma", _MP, 1),
          S(ADM, "admin", "firma", _MS, []),
          S(ADM, "admin", "firma", _MS, _UNGUELTIG_MS[-2][:STUFEN_MAX]),
          S(ADM, "admin", "firma", _MS, [{"name": "a", "eintraege": _UNGUELTIG_MS[-1][0]["eintraege"][:STUFENEINTRAEGE_MAX]}])],
       [(i, code, "ebenen.wert_ungueltig") for i in range(len(_UNGUELTIG_MS) + 2)]
       + [(len(_UNGUELTIG_MS) + 2 + i, angenommen, True) for i in range(3)])
fall_s("modellwahl-ebene-gesperrt", ["A29", "A87", "A27"],
       "modellwahl.stufen und modellwahl.nach_preis stehen nur auf der Ebene firma: auf einer Gruppe und auf der Ebene einer Person "
       "ebenen.ebene_gesperrt, auch für einen Admin und auch mit null; ein Nutzer ohne Admin-Recht auf der Firma: "
       "ebenen.nicht_befugt",
       stand_lauf(),
       [S(ADM, "admin", "gruppe g-eins", _MS, _STUFEN), S(ADM, "admin", "gruppe g-eins", _MP, True),
        S(ADM, "admin", "nutzer", _MS, _STUFEN), S(U, "admin", "nutzer", _MP, True), S(U, "admin", "nutzer", _MS, None),
        S(U, "admin", "firma", _MS, _STUFEN), S(U, "admin", "firma", _MP, True)],
       [(i, code, "ebenen.ebene_gesperrt") for i in range(5)] + [(5, code, "ebenen.nicht_befugt"), (6, code, "ebenen.nicht_befugt")])
# Kostenauswertung und Budgets (A86; README Abschnitt 15.18). Alle drei Schlüssel nur auf der
# Firma; Gruppe und Nutzer sind ebenen.ebene_gesperrt, auch für einen Admin.
_KA, _KB, _KK = "kosten.auswertung", "kosten.budgets", "kosten.kunden"
_BUDGETS = [{"projekt": "p-eins", "grenze": 250000}, {"kunde": "k-eins", "grenze": GRENZE_MAX},
            {"kunde": "p-eins", "grenze": 1}]
_KUNDEN = {"p-eins": "k-eins", "p-zwei": "k-eins"}
fall_s("auswertung-admin-angenommen", ["A86"],
       "ein Admin schaltet die Kostenauswertung an und setzt Budgets und Kunden auf der Firma; ein Projekt und ein Kunde dürfen "
       "dieselbe Kennung tragen, die Grenzen 1 und 10^15 sind gültig; ein Nutzer sieht die Werte mit Herkunft firma und darf sie "
       "nicht ändern; null nimmt einen Wert zurück",
       stand_lauf(),
       [S(ADM, "admin", "firma", _KA, True), S(ADM, "admin", "firma", _KB, _BUDGETS), S(ADM, "admin", "firma", _KK, _KUNDEN),
        SI(U), SI(ADM), S(ADM, "admin", "firma", _KA, None), SI(U)],
       [(0, angenommen, True), (1, angenommen, True), (2, angenommen, True),
        (3, feld(_KA, "wert"), True), (3, feld(_KA, "herkunft"), "firma"), (3, feld(_KA, "aenderbar"), False),
        (3, feld(_KA, "grund"), "nur_admin"), (3, feld(_KB, "wert"), _BUDGETS), (3, feld(_KB, "grund"), "nur_admin"),
        (3, feld(_KK, "wert"), _KUNDEN), (3, feld(_KK, "aenderbar"), False),
        (4, feld(_KB, "aenderbar"), True), (4, feld(_KB, "grund"), None),
        (5, angenommen, True), (6, feld(_KA, "wert"), False)])
_VIELE_B = [{"projekt": "p%03d" % i, "grenze": 1} for i in range(BUDGETS_MAX + 1)]
fall_s("auswertung-budgets-form-ungueltig", ["A86"],
       "ungültige Formen von kosten.budgets: beide Schlüssel projekt und kunde, keiner, grenze 0, grenze 10^15 + 1, grenze als "
       "Kommazahl und als Text, ein Doppel (gleiche Art und Kennung), 257 Einträge, eine ungültige Kennung, ein dritter Schlüssel "
       "(keine eigene Schwelle), kein Eintrag als Objekt, keine Liste; gültig sind 256 Einträge",
       stand_lauf(),
       [S(ADM, "admin", "firma", _KB, [{"projekt": "p", "kunde": "k", "grenze": 1}]),
        S(ADM, "admin", "firma", _KB, [{"grenze": 1}]),
        S(ADM, "admin", "firma", _KB, [{"projekt": "p", "grenze": 0}]),
        S(ADM, "admin", "firma", _KB, [{"projekt": "p", "grenze": GRENZE_MAX + 1}]),
        S(ADM, "admin", "firma", _KB, [{"projekt": "p", "grenze": 1.5}]),
        S(ADM, "admin", "firma", _KB, [{"projekt": "p", "grenze": "1"}]),
        S(ADM, "admin", "firma", _KB, [{"projekt": "p", "grenze": 1}, {"projekt": "p", "grenze": 2}]),
        S(ADM, "admin", "firma", _KB, _VIELE_B),
        S(ADM, "admin", "firma", _KB, [{"projekt": "P-eins", "grenze": 1}]),
        S(ADM, "admin", "firma", _KB, [{"projekt": "p", "grenze": 1, "schwelle": 80}]),
        S(ADM, "admin", "firma", _KB, ["p"]),
        S(ADM, "admin", "firma", _KB, {"projekt": "p", "grenze": 1}),
        S(ADM, "admin", "firma", _KB, _VIELE_B[:BUDGETS_MAX])],
       [(i, code, "ebenen.wert_ungueltig") for i in range(12)] + [(12, angenommen, True)])
_VIELE_K = {"p%03d" % i: "k" for i in range(KUNDEN_MAX + 1)}
fall_s("auswertung-kunden-form-ungueltig", ["A86"],
       "ungültige Formen von kosten.kunden: 257 Einträge, ein Projekt oder ein Kunde ohne Kennungsform, ein Kunde als Zahl, keine "
       "Zuordnung als Objekt; ungültig ist auch kosten.auswertung als Text; gültig sind 256 Einträge",
       stand_lauf(),
       [S(ADM, "admin", "firma", _KK, _VIELE_K), S(ADM, "admin", "firma", _KK, {"P-eins": "k-eins"}),
        S(ADM, "admin", "firma", _KK, {"p-eins": "-k"}), S(ADM, "admin", "firma", _KK, {"p-eins": 1}),
        S(ADM, "admin", "firma", _KK, [["p-eins", "k-eins"]]), S(ADM, "admin", "firma", _KA, "an"),
        S(ADM, "admin", "firma", _KK, dict(list(_VIELE_K.items())[:KUNDEN_MAX]))],
       [(i, code, "ebenen.wert_ungueltig") for i in range(6)] + [(6, angenommen, True)])
fall_s("auswertung-ebene-gesperrt", ["A86"],
       "kosten.auswertung, kosten.budgets und kosten.kunden stehen nur auf der Firma: auf einer Gruppe und auf einem Nutzer "
       "ebenen.ebene_gesperrt, für den Admin wie für den Nutzer selbst",
       stand_lauf(),
       [S(ADM, "admin", "gruppe g-eins", _KA, True), S(ADM, "admin", "nutzer", _KA, False), S(U, "admin", "nutzer", _KA, False),
        S(ADM, "admin", "gruppe g-eins", _KB, []), S(U, "admin", "nutzer", _KB, [{"projekt": "p", "grenze": 1}]),
        S(ADM, "admin", "gruppe g-eins", _KK, {}), S(ADM, "admin", "nutzer", _KK, {"p": "k"})],
       [(i, code, "ebenen.ebene_gesperrt") for i in range(7)])


# Datenklassen je Anbieter und Modell (A194; Entscheid zu A194, 04.12.2026; README Abschnitt 15.20). Die Firma lockert,
# Gruppe und Nutzer engen nur ein; eine Klasse außerhalb der Auswahl oben ist ebenen.lockerung (Stufe 8).
_MK = "modellklassen"
_MK_FIRMA = [{"anbieter": "anb-a", "klassen": ["oeffentlich", "intern"]},
             {"anbieter": "anb-a", "modell": "modell-a", "klassen": ["oeffentlich", "intern", "kundendaten"]}]
fall_s("modellklassen-admin-angenommen", ["A194", "A196", "A27"],
       "ein Admin gibt auf der Firma einem Cloud-Modell die höchste Klasse (Lockerung nur dort) und dem Anbieter eine Vorgabe; der "
       "Nutzer sieht die Liste sortiert mit Herkunft firma und darf sie verschärfen (nur_strenger); null nimmt sie zurück",
       stand_lauf(),
       [S(ADM, "admin", "firma", _MK, list(reversed(_MK_FIRMA))), SI(U), SI(ADM), S(ADM, "admin", "firma", _MK, None), SI(U)],
       [(0, angenommen, True), (1, feld(_MK, "wert"), _MK_FIRMA), (1, feld(_MK, "herkunft"), "firma"),
        (1, feld(_MK, "aenderbar"), True), (1, feld(_MK, "grund"), "nur_strenger"), (2, feld(_MK, "grund"), None),
        (3, angenommen, True), (4, feld(_MK, "wert"), [])])
_VIELE_MK = [{"anbieter": "anb-a", "modell": "m%03d" % i, "klassen": []} for i in range(MK_MAX + 1)]
fall_s("modellklassen-form-ungueltig", ["A194"],
       "ungültige Formen von modellklassen: keine Liste, ein Eintrag ohne Objekt, ohne anbieter, ohne klassen, mit modell null, mit "
       "fremdem Feld, anbieter in Großbuchstaben, modell leer oder mit Leerzeichen, eine Klasse außerhalb von klassen, eine Klasse "
       "doppelt, klassen als Text, ein Paar doppelt (auch zwei Einträge des Anbieters), 257 Einträge; gültig sind 256 Einträge",
       stand_lauf(),
       [S(ADM, "admin", "firma", _MK, {"anbieter": "anb-a", "klassen": []}),
        S(ADM, "admin", "firma", _MK, ["anb-a"]),
        S(ADM, "admin", "firma", _MK, [{"klassen": []}]),
        S(ADM, "admin", "firma", _MK, [{"anbieter": "anb-a"}]),
        S(ADM, "admin", "firma", _MK, [{"anbieter": "anb-a", "modell": None, "klassen": []}]),
        S(ADM, "admin", "firma", _MK, [{"anbieter": "anb-a", "klassen": [], "route": "r"}]),
        S(ADM, "admin", "firma", _MK, [{"anbieter": "ANB-A", "klassen": []}]),
        S(ADM, "admin", "firma", _MK, [{"anbieter": "anb-a", "modell": "", "klassen": []}]),
        S(ADM, "admin", "firma", _MK, [{"anbieter": "anb-a", "modell": "modell a", "klassen": []}]),
        S(ADM, "admin", "firma", _MK, [{"anbieter": "anb-a", "klassen": ["geheim"]}]),
        S(ADM, "admin", "firma", _MK, [{"anbieter": "anb-a", "klassen": ["intern", "intern"]}]),
        S(ADM, "admin", "firma", _MK, [{"anbieter": "anb-a", "klassen": "intern"}]),
        S(ADM, "admin", "firma", _MK, [{"anbieter": "anb-a", "modell": "m", "klassen": []},
                                       {"anbieter": "anb-a", "modell": "m", "klassen": ["intern"]}]),
        S(ADM, "admin", "firma", _MK, [{"anbieter": "anb-a", "klassen": []}, {"anbieter": "anb-a", "klassen": ["intern"]}]),
        S(ADM, "admin", "firma", _MK, _VIELE_MK),
        S(ADM, "admin", "firma", _MK, _VIELE_MK[:MK_MAX])],
       [(i, code, "ebenen.wert_ungueltig") for i in range(15)] + [(15, angenommen, True)])
fall_s("modellklassen-lockerung", ["A194", "A27"],
       "Gruppe und Nutzer dürfen nicht lockern: eine Klasse außerhalb der Auswahl oben für dasselbe Paar ist ebenen.lockerung, "
       "für ein Modell ohne eigenen Eintrag oben zählt der Eintrag seines Anbieters; auch ein Admin auf der Gruppe und der Nutzer "
       "auf seiner Ebene",
       stand_lauf(firma={_MK: _MK_FIRMA}, gruppen={"g-eins": {_MK: [{"anbieter": "anb-a", "klassen": ["oeffentlich"]}]}}),
       [S(ADM, "admin", "gruppe g-eins", _MK, [{"anbieter": "anb-a", "klassen": ["oeffentlich", "kundendaten"]}]),
        S(ADM, "admin", "gruppe g-eins", _MK, [{"anbieter": "anb-a", "modell": "modell-b", "klassen": ["kundendaten"]}]),
        S(U, "admin", "nutzer", _MK, [{"anbieter": "anb-a", "modell": "modell-a", "klassen": ["intern"]}]),
        S(U, "admin", "nutzer", _MK, [{"anbieter": "anb-a", "klassen": ["intern"]}]),
        S(ADM, "admin", "nutzer", _MK, [{"anbieter": "anb-a", "modell": "modell-b", "klassen": ["kundendaten"]}])],
       [(i, code, "ebenen.lockerung") for i in range(5)])
fall_s("modellklassen-enger-angenommen", ["A194", "A196", "A26", "A27"],
       "Gruppe und Nutzer engen ein: der Admin gibt der Gruppe einen Eintrag des Anbieters ohne Modell, der damit auch modell-a "
       "einengt (Entscheid zu A194); der Nutzer engt modell-a weiter ein und nennt ein Paar ohne Eintrag oben (angenommen, das Tor "
       "schneidet es mit der sicheren Vorgabe); sicht zeigt den Schnitt mit Herkunft nutzer; mit Bereich nutzer "
       "ebenen.bereich_falsch, ohne Adminrecht auf Firma und Gruppe ebenen.nicht_befugt",
       stand_lauf(firma={_MK: _MK_FIRMA}),
       [S(ADM, "admin", "gruppe g-eins", _MK, [{"anbieter": "anb-a", "klassen": ["oeffentlich", "intern"]}]),
        SI(U),
        S(U, "admin", "nutzer", _MK, [{"anbieter": "anb-a", "modell": "modell-a", "klassen": ["intern"]},
                                      {"anbieter": "anb-c", "klassen": ["oeffentlich", "kundendaten"]}]),
        SI(U), SI(V),
        S(U, "nutzer", "nutzer", _MK, []), S(U, "admin", "firma", _MK, []), S(U, "admin", "gruppe g-eins", _MK, [])],
       [(0, angenommen, True),
        (1, feld(_MK, "wert"), [{"anbieter": "anb-a", "klassen": ["oeffentlich", "intern"]},
                                {"anbieter": "anb-a", "modell": "modell-a", "klassen": ["oeffentlich", "intern"]}]),
        (1, feld(_MK, "herkunft"), "gruppe g-eins"),
        (2, angenommen, True),
        (3, feld(_MK, "wert"), [{"anbieter": "anb-a", "klassen": ["oeffentlich", "intern"]},
                                {"anbieter": "anb-a", "modell": "modell-a", "klassen": ["intern"]},
                                {"anbieter": "anb-c", "klassen": ["oeffentlich", "kundendaten"]}]),
        (3, feld(_MK, "herkunft"), "nutzer"), (4, feld(_MK, "wert"), _MK_FIRMA), (4, feld(_MK, "herkunft"), "firma"),
        (5, code, "ebenen.bereich_falsch"), (6, code, "ebenen.nicht_befugt"), (7, code, "ebenen.nicht_befugt")])

# Freigabe der Modelle je Anbieter und Modell (A196 a; README Abschnitt 15.25). Die Firma gibt frei, Gruppe und Nutzer ziehen nur
# zurück; was oben nicht frei ist, auch ohne Eintrag oben (Vorgabe nach_freigabe), ist ebenen.lockerung (Stufe 8).
_MF = "modellfreigabe"
_MF_FIRMA = [{"anbieter": "anb-a", "neue_modelle": "sofort"},
             {"anbieter": "anb-a", "modell": "modell-a", "freigegeben": False},
             {"anbieter": "anb-b", "modell": "modell-b", "freigegeben": True}]
fall_s("modellfreigabe-admin-angenommen", ["A196", "A194", "A27"],
       "ein Admin stellt auf der Firma für anb-a „sofort“ ein, sperrt dort modell-a und gibt bei anb-b modell-b frei; der Nutzer sieht "
       "die Liste sortiert mit Herkunft firma und darf sie verschärfen (nur_strenger); null nimmt sie zurück, dann gilt die Vorgabe []",
       stand_lauf(),
       [S(ADM, "admin", "firma", _MF, list(reversed(_MF_FIRMA))), SI(U), SI(ADM), S(ADM, "admin", "firma", _MF, None), SI(U)],
       [(0, angenommen, True), (1, feld(_MF, "wert"), _MF_FIRMA), (1, feld(_MF, "herkunft"), "firma"),
        (1, feld(_MF, "aenderbar"), True), (1, feld(_MF, "grund"), "nur_strenger"), (2, feld(_MF, "grund"), None),
        (3, angenommen, True), (4, feld(_MF, "wert"), [])])
_VIELE_MF = [{"anbieter": "anb-a", "modell": "m%04d" % i, "freigegeben": True} for i in range(MF_MAX + 1)]
fall_s("modellfreigabe-form-ungueltig", ["A196"],
       "ungültige Formen von modellfreigabe: keine Liste, ein Eintrag ohne Objekt, ohne anbieter, neue_modelle mit fremdem Wert oder "
       "als Wahrheitswert, neue_modelle zusammen mit modell, freigegeben ohne modell, modell ohne freigegeben, freigegeben als Text, "
       "modell null, ein fremdes Feld am Paar, anbieter in Großbuchstaben, modell leer, ein Paar doppelt (auch zwei Einträge des Anbieters), "
       "1025 Einträge, ein fremdes Feld am Eintrag des Anbieters; gültig sind 1024 Einträge",
       stand_lauf(),
       [S(ADM, "admin", "firma", _MF, {"anbieter": "anb-a", "neue_modelle": "sofort"}),
        S(ADM, "admin", "firma", _MF, ["anb-a"]),
        S(ADM, "admin", "firma", _MF, [{"neue_modelle": "sofort"}]),
        S(ADM, "admin", "firma", _MF, [{"anbieter": "anb-a", "neue_modelle": "immer"}]),
        S(ADM, "admin", "firma", _MF, [{"anbieter": "anb-a", "neue_modelle": True}]),
        S(ADM, "admin", "firma", _MF, [{"anbieter": "anb-a", "neue_modelle": "sofort", "modell": "m"}]),
        S(ADM, "admin", "firma", _MF, [{"anbieter": "anb-a", "freigegeben": True}]),
        S(ADM, "admin", "firma", _MF, [{"anbieter": "anb-a", "modell": "m"}]),
        S(ADM, "admin", "firma", _MF, [{"anbieter": "anb-a", "modell": "m", "freigegeben": "ja"}]),
        S(ADM, "admin", "firma", _MF, [{"anbieter": "anb-a", "modell": None, "freigegeben": True}]),
        S(ADM, "admin", "firma", _MF, [{"anbieter": "anb-a", "modell": "m", "freigegeben": True, "klassen": []}]),
        S(ADM, "admin", "firma", _MF, [{"anbieter": "ANB-A", "neue_modelle": "sofort"}]),
        S(ADM, "admin", "firma", _MF, [{"anbieter": "anb-a", "modell": "", "freigegeben": True}]),
        S(ADM, "admin", "firma", _MF, [{"anbieter": "anb-a", "modell": "m", "freigegeben": True},
                                       {"anbieter": "anb-a", "modell": "m", "freigegeben": False}]),
        S(ADM, "admin", "firma", _MF, [{"anbieter": "anb-a", "neue_modelle": "sofort"},
                                       {"anbieter": "anb-a", "neue_modelle": "nach_freigabe"}]),
        S(ADM, "admin", "firma", _MF, _VIELE_MF),
        S(ADM, "admin", "firma", _MF, [{"anbieter": "anb-a", "neue_modelle": "sofort", "frist": 1}]),
        S(ADM, "admin", "firma", _MF, _VIELE_MF[:MF_MAX])],
       [(i, code, "ebenen.wert_ungueltig") for i in range(17)] + [(17, angenommen, True)])
fall_s("modellfreigabe-lockerung", ["A196", "A27"],
       "Gruppe und Nutzer dürfen nicht freigeben, was oben nicht frei ist: „sofort“ für einen Anbieter ohne „sofort“ oben, ein Modell, "
       "das die Firma sperrt, ein Modell eines Anbieters ohne Eintrag oben (Vorgabe nach_freigabe; anders als bei modellklassen kennen "
       "die Ebenen diese Vorgabe), auch ein Admin auf Gruppe und Nutzer: jeweils ebenen.lockerung",
       stand_lauf(firma={_MF: _MF_FIRMA}),
       [S(ADM, "admin", "gruppe g-eins", _MF, [{"anbieter": "anb-b", "neue_modelle": "sofort"}]),
        S(ADM, "admin", "gruppe g-eins", _MF, [{"anbieter": "anb-a", "modell": "modell-a", "freigegeben": True}]),
        S(U, "admin", "nutzer", _MF, [{"anbieter": "anb-c", "modell": "modell-c", "freigegeben": True}]),
        S(U, "admin", "nutzer", _MF, [{"anbieter": "anb-b", "modell": "modell-x", "freigegeben": True}]),
        S(ADM, "admin", "nutzer", _MF, [{"anbieter": "anb-c", "neue_modelle": "sofort"}])],
       [(i, code, "ebenen.lockerung") for i in range(5)])
fall_s("modellfreigabe-enger-angenommen", ["A196", "A26", "A27"],
       "Gruppe und Nutzer ziehen zurück: der Admin stellt für die Gruppe anb-a auf nach_freigabe (kein neues Modell von anb-a ist "
       "frei), der Nutzer sperrt modell-b und bestätigt ein Modell von anb-a mit freigegeben false; eine Wiederholung dessen, was oben "
       "frei ist, ist keine Lockerung; sicht zeigt den Schnitt mit Herkunft; mit Bereich nutzer ebenen.bereich_falsch, ohne "
       "Adminrecht auf Firma und Gruppe ebenen.nicht_befugt",
       stand_lauf(firma={_MF: _MF_FIRMA}),
       [S(ADM, "admin", "gruppe g-eins", _MF, [{"anbieter": "anb-a", "neue_modelle": "nach_freigabe"}]),
        SI(U),
        S(U, "admin", "nutzer", _MF, [{"anbieter": "anb-b", "modell": "modell-b", "freigegeben": False},
                                      {"anbieter": "anb-a", "modell": "modell-z", "freigegeben": False}]),
        SI(U), SI(V),
        S(V, "admin", "nutzer", _MF, [{"anbieter": "anb-a", "modell": "modell-y", "freigegeben": True}]),
        S(U, "nutzer", "nutzer", _MF, []), S(U, "admin", "firma", _MF, []), S(U, "admin", "gruppe g-eins", _MF, [])],
       [(0, angenommen, True),
        (1, feld(_MF, "wert"), [{"anbieter": "anb-a", "neue_modelle": "nach_freigabe"},
                                {"anbieter": "anb-a", "modell": "modell-a", "freigegeben": False},
                                {"anbieter": "anb-b", "modell": "modell-b", "freigegeben": True}]),
        (1, feld(_MF, "herkunft"), "gruppe g-eins"),
        (2, angenommen, True),
        (3, feld(_MF, "wert"), [{"anbieter": "anb-a", "neue_modelle": "nach_freigabe"},
                                {"anbieter": "anb-a", "modell": "modell-a", "freigegeben": False},
                                {"anbieter": "anb-a", "modell": "modell-z", "freigegeben": False},
                                {"anbieter": "anb-b", "modell": "modell-b", "freigegeben": False}]),
        (3, feld(_MF, "herkunft"), "nutzer"), (4, feld(_MF, "wert"), _MF_FIRMA), (4, feld(_MF, "herkunft"), "firma"),
        (5, angenommen, True),
        (6, code, "ebenen.bereich_falsch"), (7, code, "ebenen.nicht_befugt"), (8, code, "ebenen.nicht_befugt")])


def bauen_setzen():
    fehler, ausgabe = [], []
    for f in FAELLE_SETZEN:
        erg = ausfuehren_setzen(f)
        for i, prob, soll in f["_kern"]:
            try:
                ist = prob(erg["schritte"][i])
            except (KeyError, TypeError, IndexError) as e:
                ist = f"<{type(e).__name__}: {e}>"
            if ist != soll:
                fehler.append(f"{f['name']} Schritt {i}: Referenz {ist!r}, Tabelle {soll!r}")
        ausgabe.append((f["name"], {k: v for k, v in f.items() if not k.startswith("_")}, erg))
    return fehler, ausgabe


# --- Schreibweg der Firmenvorgabe und Konto in der Ansicht der Admins (Entscheid des Orchestrators, 27.11.2026) ----------
# README Abschnitte 15.12 und 15.13. Die Referenz beschreibt Pflichten des Dienstes und des Schreibhelfers, keine Funktion
# von regelebenen. Die Fälle stehen in faelle-schreiben/ und erwartet-schreiben/. Konten sind Platzhalter der Form konto-*,
# uids sind Beispielzahlen. Der Helfer läuft unter dem Systemnutzer HELFER (rust/spec/paket/README.md, Teil A3).
HELFER = "werkbank-vorgabe"
UNSICHER = 0o022  # Schreibrecht für Gruppe oder andere
GRENZE_ANFRAGE = 1048576  # Bytes einer Anfrage, höchstens
SCHRITTE_SCHREIBEN = ("temp", "fsync", "rename", "ordner_fsync")
FEHLER_HELFER = {"eingeschlossen", "zu_gross", "frist", "rueckweg"} | set(SCHRITTE_SCHREIBEN)
FEHLER_DIENST = {"fremd_geaendert", "helfer_weg", "antwort_fehlt"}
CODE_SCHRITT = {"temp": "firmenvorgabe.temp_fehlgeschlagen", "fsync": "firmenvorgabe.fsync_fehlgeschlagen",
                "rename": "firmenvorgabe.rename_fehlgeschlagen", "ordner_fsync": "firmenvorgabe.ordner_fsync_fehlgeschlagen"}
# Entscheid des Orchestrators, 18.12.2026: ein Admin der Firma ist ein Konto eines Verzeichnisdienstes (`vorname.nachname`, auch mit `@domäne`), dieselbe Form wie die Person
# des Pakets. alt: `^[a-z_][a-z0-9_-]*$`.
KONTO_FORM = re.compile(r"^[a-z_][a-z0-9._-]{0,63}(@[a-z0-9.-]{1,190})?\Z")
HEX64_W = re.compile(r"^[0-9a-f]{64}$")
# Bestätigung durch einen zweiten Admin (15.12.7, Entscheid des Orchestrators, 16.12.2026, Weg 2). Die Frist ist die eines Antrags
# der Stelle (Vertrag 6, Fassung 2, Abschnitt 2, antrag_frist_ms, Vorgabe 600000); der Helfer liest die Stelle nicht, der Wert ist fest.
FRIST_ANTRAG_MS = 600000
ANTRAEGE_MAX = 8  # offene Anträge anderer Admins, höchstens; je Admin einer
KENNUNG_W = re.compile(r"[A-Za-z0-9-]{1,64}")


def bytes_der(inhalt):
    return (json.dumps(inhalt, ensure_ascii=False, indent=1, sort_keys=True) + "\n").encode("utf-8")


def sha(inhalt):
    return hashlib.sha256(bytes_der(inhalt)).hexdigest()


def sicher(ort, eigentuemer):
    # Regulär (kein Verweis), der verlangte Eigentümer, kein Schreibrecht für Gruppe oder andere.
    return ort.get("art") in ("datei", "ordner") and ort["eigentuemer"] == eigentuemer and int(ort["modus"], 8) & UNSICHER == 0


def form_vorgabe(inhalt):
    # Form der Firmenvorgabe, soweit der Helfer sie prüft (15.12, Stufe H4 und H8): Kontenliste und leseklassen.
    # Klassen und Gruppen prüft der Helfer nicht; das tut setzen im Dienst.
    if not isinstance(inhalt, dict) or not {"admins", "leseklassen"} <= set(inhalt):
        return False
    a, l = inhalt["admins"], inhalt["leseklassen"]
    if not isinstance(a, list) or not all(isinstance(k, str) and KONTO_FORM.match(k) for k in a) or len(set(a)) != len(a):
        return False
    if not isinstance(l, list) or len(l) > 4096:
        return False
    paare = set()
    for e in l:
        if not isinstance(e, dict) or set(e) != {"ebene", "wer", "klasse"} or not all(isinstance(v, str) for v in e.values()):
            return False
        if e["ebene"] not in ("nutzer", "gruppe") or (e["ebene"], e["wer"]) in paare:
            return False
        paare.add((e["ebene"], e["wer"]))
    # werte (OPEN 32 b, Entscheid des Orchestrators, 03.12.2026): optional; ein Objekt aus Schlüsseln der Ebene firma im
    # Bereich admin ohne leseklassen, kein Wert null. Typ und Grenzen prüft erst der Lader gegen Klassen und Gruppen.
    if "werte" in inhalt:
        w = inhalt["werte"]
        if not isinstance(w, dict) or not all(ist_firmenwert(k) and v is not None for k, v in w.items()):
            return False
    return True


def klassen_im_wert(schluessel, wert):
    """Die Klassen, die ein Wert selbst nennt (15.12.3, H10): Schlüssel einer Liste je Klasse, klasse der Grenzen, klassen von
    modellklassen. Der Helfer kennt die Einstellungsdatei nicht und prüft gegen genau diese Klassen."""
    art, aus = KATALOG[schluessel]["typ"][0], []
    if art == "klassenliste" and isinstance(wert, dict):
        aus = list(wert)
    elif art == "grenzen" and isinstance(wert, list):
        aus = [g["klasse"] for g in wert if isinstance(g, dict) and isinstance(g.get("klasse"), str)]
    elif art == "modellklassen" and isinstance(wert, list):
        aus = [k for x in wert if isinstance(x, dict) and isinstance(x.get("klassen"), list)
               for k in x["klassen"] if isinstance(k, str)]
    return list(dict.fromkeys(aus))


def wert_der_form(schluessel, wert):
    """H10 des Helfers: Typ, Werte und Grenzen nach der Zeile des Katalogs, mit den Klassen des Werts selbst und ohne Gruppe."""
    return wert is not None and wert_gueltig(KATALOG[schluessel], wert, klassen_im_wert(schluessel, wert), {})


STRENGER_AN = ("kosten.mitschreiben", "optionen.entwurfsmarkierung", "optionen.inventar", "export_tor.entwurf_sperrt")
LOCKER_AN = ("optionen.copilot_ohne_rueckfrage", "optionen.herabstufen", "optionen.lokale_ca", "optionen.copilot_telemetrie")
LOCKER_HOEHER = ("aufsicht.freigabefrist_ms", "aufsicht.einloesefrist_ms", "einsicht.antrag_frist_ms")
# Abschnitt 15.1.4: die Werte von einsicht.regel, der strengste zuerst; ein späterer Wert lockert
EINSICHT_REGELN = ("niemand", "rolle-vier-augen", "rolle")
EINSICHT_ZWECKE_MAX = 32


def lockert_firma(schluessel, alt, neu):
    """README 15.12.7 (G4): lockert eine Änderung der Ebene firma von alt auf neu? None heißt: kein Wert, dann gilt die
    Vorgabe des Katalogs. Je Feldart; was nicht entscheidbar ist, gilt als Lockerung. Derselbe Wert lockert nie."""
    e = KATALOG[schluessel]
    alt = copy.deepcopy(e["vorgabe"]) if alt is None else alt
    neu = copy.deepcopy(e["vorgabe"]) if neu is None else neu
    if alt == neu:
        return False
    art = e["typ"][0]
    if art == "schalter" and schluessel in STRENGER_AN:
        return neu is not True
    if art == "schalter" and schluessel in LOCKER_AN:
        return neu is not False
    if art == "ganzzahl" and schluessel in LOCKER_HOEHER:
        return not (ist_ganzzahl(alt) and ist_ganzzahl(neu) and neu <= alt)
    if art == "klassenliste":
        if not isinstance(alt, dict) or not isinstance(neu, dict):
            return True
        return any(k not in neu or not isinstance(neu[k], list)
                   or any(x not in (l if isinstance(l, list) else []) for x in neu[k]) for k, l in alt.items())
    if art in ("sperrliste", "serverliste", "zwecke"):
        if not isinstance(alt, list) or not isinstance(neu, list):
            return True
        return any(x not in neu for x in alt) if art == "sperrliste" else any(x not in alt for x in neu)
    if schluessel == "einsicht.regel":
        if alt not in EINSICHT_REGELN or neu not in EINSICHT_REGELN:
            return True
        return EINSICHT_REGELN.index(neu) > EINSICHT_REGELN.index(alt)
    if art == "modellklassen":
        def teile(w):
            if not isinstance(w, list):
                return None
            aus = []
            for x in w:
                if not (isinstance(x, dict) and isinstance(x.get("anbieter"), str) and isinstance(x.get("klassen"), list)):
                    return None
                m = x.get("modell")
                aus.append((x["anbieter"], m if isinstance(m, str) else None, x["klassen"]))
            return aus
        a, n = teile(alt), teile(neu)
        if a is None or n is None:
            return True
        oben = {(an, m): k for an, m, k in a}
        mehr = any(bool(k) if (an, m) not in oben else any(x not in oben[(an, m)] for x in k) for an, m, k in n)
        weg = any(m is not None and (an, m) not in {(x, y) for x, y, _ in n} for an, m, _ in a)
        return mehr or weg
    if art == "modellfreigabe":
        # ein Paar oder ein Anbieter, den neu freigibt und alt nicht (README 15.25): auch ein Eintrag freigegeben false, der geht,
        # während sein Anbieter sofort hat
        a, n = mf_lesen(alt), mf_lesen(neu)
        if a is None or n is None:
            return True
        return any(mf_frei(n, an, m) and not mf_frei(a, an, m) for an, m, _ in a + n)
    if art == "budgets":
        def lesen(w):
            if not isinstance(w, list):
                return None
            b = [budget(x) for x in w]
            return None if None in b else b
        a, n = lesen(alt), lesen(neu)
        if a is None or n is None:
            return True
        grenze = {(art_, k): g for art_, k, g in n}
        return any((art_, k) not in grenze or grenze[(art_, k)] > g for art_, k, g in a)
    if art == "leseklassen":
        # Nachtrag 16.12.2026 (OPEN 35 b): nur aus den beiden Listen. Ein neuer Leser oder eine andere Klasse lockert (die Ordnung
        # der Klassen kennt der Helfer nicht), ebenso ein Eintrag einer Person, der geht, solange eine Gruppe liest (F2).
        def eintraege(w):
            if not isinstance(w, list):
                return None
            aus = []
            for x in w:
                if not (isinstance(x, dict) and all(isinstance(x.get(f), str) for f in ("ebene", "wer", "klasse"))):
                    return None
                aus.append((x["ebene"], x["wer"], x["klasse"]))
            return aus
        a, n = eintraege(alt), eintraege(neu)
        if a is None or n is None:
            return True
        mehr = any(x not in a for x in n)
        gruppe_liest = any(e_ != "nutzer" for e_, _, _ in n)
        nutzer_weg = any(e_ == "nutzer" and not any(y == e_ and w == wer for y, w, _ in n) for e_, wer, _ in a)
        return mehr or (gruppe_liest and nutzer_weg)
    return True


def lockert_inhalt(alt, neu):
    """H10a des Helfers: lockert die ganze neue Datei die gültige? Jeder Schlüssel von werte in einer der beiden und leseklassen."""
    wa, wn = alt.get("werte", {}), neu.get("werte", {})
    return (any(k not in KATALOG or lockert_firma(k, wa.get(k), wn.get(k)) for k in list(wa) + list(wn))
            or lockert_firma(_L, alt.get(_L), neu.get(_L)))


def form_auftrag(anfrage):
    """H8: genau die Felder der Art (15.12.2 und 15.12.7), fassung die Ganzzahl 1."""
    if not isinstance(anfrage, dict) or type(anfrage.get("fassung")) is not int or anfrage["fassung"] != 1:
        return False

    def hex_(k):
        return isinstance(anfrage.get(k), str) and HEX64_W.match(anfrage[k]) is not None

    art = anfrage.get("art")
    if art in ("Ersetzen", "Beantragen"):
        return set(anfrage) == {"art", "fassung", "basis", "inhalt"} and hex_("basis") and form_vorgabe(anfrage["inhalt"])
    if art == "Bestaetigen":
        return (set(anfrage) == {"art", "fassung", "antrag", "basis", "neu"} and isinstance(anfrage["antrag"], str)
                and KENNUNG_W.fullmatch(anfrage["antrag"]) is not None and hex_("basis") and hex_("neu"))
    if art == "Offene":
        return set(anfrage) == {"art", "fassung"}
    return False


def h10(alt, neu):
    """H10 des Helfers: admins bleibt, nur leseklassen und werte ändern sich, jeder Wert von werte nach dem Katalog."""
    if neu["admins"] != alt["admins"]:
        return "firmenvorgabe.admins_geaendert"                               # nie die Kontenliste der Admins
    if {k: v for k, v in neu.items() if k not in (_L, "werte")} != {k: v for k, v in alt.items() if k not in (_L, "werte")}:
        return "firmenvorgabe.ausser_leseklassen"                             # nur leseklassen und werte
    if not all(wert_der_form(k, v) for k, v in neu.get("werte", {}).items()):
        return "firmenvorgabe.wert_ungueltig"                                 # Typ, Werte und Grenzen nach Katalog
    return None


def h11(zustand, neu, fehler):
    """H11 bis H12: ersetzt die Datei; ein eingeschleuster Fehler lässt sie byte-gleich, außer beim gescheiterten Rückweg."""
    datei = zustand["datei"]
    for schritt in SCHRITTE_SCHREIBEN:
        if schritt in fehler:
            if schritt == "ordner_fsync" and "rueckweg" in fehler:
                datei["inhalt"] = copy.deepcopy(neu)  # der neue Inhalt steht ganz, nie ein Teil
                return "firmenvorgabe.zustand_unklar"
            return CODE_SCHRITT[schritt]
    datei["inhalt"] = copy.deepcopy(neu)
    return None


def eintrag_antrag(x):
    return {k: copy.deepcopy(x[k]) for k in ("antrag", "antragsteller", "basis", "bis_ms", "inhalt", "neu")}


def bestaetigen(zustand, partner, anfrage, admins, jetzt, fehler):
    """H10c (15.12.7): zwei verschiedene Admins der gültigen Datei, der Antrag genau benannt, in der Frist, einmal."""
    datei, liste = zustand["datei"], zustand["antraege"]
    x = next((x for x in liste if x["antrag"] == anfrage["antrag"]), None)
    if x is None:
        return "firmenvorgabe.antrag_unbekannt"                               # nie gestellt, verbraucht oder verworfen
    if jetzt >= x["bis_ms"]:
        liste.remove(x)
        return "firmenvorgabe.antrag_abgelaufen"                              # verfällt
    if x["uid"] == partner:
        return "firmenvorgabe.eigene_bestaetigung"                            # der Antrag bleibt
    if (anfrage["basis"], anfrage["neu"]) != (x["basis"], x["neu"]):
        return "firmenvorgabe.antrag_anders"                                  # der Antrag bleibt
    liste.remove(x)                                                           # ab hier verbraucht, auch bei einem Fehler danach
    if x["basis"] != sha(datei["inhalt"]):
        return "firmenvorgabe.antrag_veraltet"
    if x["uid"] not in admins:
        return "firmenvorgabe.antragsteller_nicht_admin"
    return h10(datei["inhalt"], x["inhalt"]) or h11(zustand, x["inhalt"], fehler)  # H10 erneut, kein H10a


def beantragen(zustand, partner, anfrage, jetzt):
    """H10b (15.12.7): nur eine Lockerung braucht einen Antrag; er liegt nur im Speicher des Helfers, die Datei bleibt."""
    datei = zustand["datei"]
    if not lockert_inhalt(datei["inhalt"], anfrage["inhalt"]):
        return "firmenvorgabe.antrag_ohne_lockerung"
    zustand["antraege"] = [x for x in zustand["antraege"] if jetzt < x["bis_ms"] and x["basis"] == anfrage["basis"]]
    if sum(1 for x in zustand["antraege"] if x["uid"] != partner) >= ANTRAEGE_MAX:
        return "firmenvorgabe.antraege_voll"
    zustand["antraege"] = [x for x in zustand["antraege"] if x["uid"] != partner]  # je Admin ein Antrag
    zustand["zaehler"] += 1
    x = {"antrag": f"an-{zustand['start_ms']}-{zustand['zaehler']}", "uid": partner,
         "antragsteller": next(k for k, u in zustand["konten"].items() if u == partner),
         "basis": anfrage["basis"], "neu": sha(anfrage["inhalt"]), "inhalt": copy.deepcopy(anfrage["inhalt"]),
         "bis_ms": jetzt + FRIST_ANTRAG_MS}
    zustand["antraege"].append(x)
    zustand["mehr"] = {"antrag": x["antrag"], "bis_ms": x["bis_ms"], "neu": x["neu"]}
    return None


def helfer(zustand, partner, anfrage, fehler, jetzt=0):
    """Der Schreibhelfer: genau eine Anfrage, genau eine Antwort (README 15.12, Stufen H1 bis H12, mit H10a bis H10c).

    zustand hält datei, ordner, eltern, konten (Konto zu uid, wie getpwnam_r) und dienst (uid des Kontos des Dienstes oder
    None; ohne Angabe gilt kein Partner als Dienst), dazu antraege, zaehler und start_ms (15.12.7). partner ist die uid aus
    SO_PEERCRED oder None, jetzt die Uhr des Helfers in ms. Gibt den Code zurück; None heißt: ausgeführt. Was die Antwort ohne
    Code außer code und sha256 trägt, steht danach in zustand["mehr"]. Ändert zustand["datei"] nur beim Ersetzen und bei
    zustand_unklar.
    """
    datei = zustand["datei"]
    if partner is None or partner not in zustand["konten"].values():
        return "firmenvorgabe.partner_unbekannt"                              # H1
    if "eingeschlossen" in fehler:
        return "firmenvorgabe.partner_eingeschlossen"                         # H2
    if not (sicher(datei, HELFER) and sicher(zustand["ordner"], HELFER) and sicher(zustand["eltern"], "root")):
        return "firmenvorgabe.datei_unsicher"                                 # H3
    if not form_vorgabe(datei["inhalt"]):
        return "firmenvorgabe.ladefehler"                                     # H4
    admins = {zustand["konten"][k] for k in datei["inhalt"]["admins"] if k in zustand["konten"]}
    if partner not in admins:
        return "firmenvorgabe.partner_nicht_admin"                            # H5, gegen die gültige Datei
    if "zu_gross" in fehler:
        return "firmenvorgabe.anfrage_zu_gross"                               # H6
    if "frist" in fehler:
        return "firmenvorgabe.anfrage_frist"                                  # H7
    if not form_auftrag(anfrage):
        return "firmenvorgabe.anfrage_ungueltig"                              # H8, je Art
    art = anfrage["art"]
    if art == "Offene":                                                       # lesend, ohne Zeile in der Datei
        zustand["mehr"] = {"antraege": [eintrag_antrag(x) for x in zustand["antraege"]
                                        if jetzt < x["bis_ms"] and x["basis"] == sha(datei["inhalt"])]}
        return None
    if art == "Bestaetigen":
        return bestaetigen(zustand, partner, anfrage, admins, jetzt, fehler)  # H10c, H10, H11 bis H12
    if anfrage["basis"] != sha(datei["inhalt"]):
        return "firmenvorgabe.veraltet"                                       # H9
    neu = anfrage["inhalt"]
    code = h10(datei["inhalt"], neu)                                          # H10
    if code is not None:
        return code
    if art == "Beantragen":
        return beantragen(zustand, partner, anfrage, jetzt)                   # H10b, nichts geschrieben
    if lockert_inhalt(datei["inhalt"], neu) and partner != 0 and partner != zustand.get("dienst"):
        return "firmenvorgabe.lockerung_nicht_befugt"                         # H10a, lockern nur root und der Dienst (G4)
    return h11(zustand, neu, fehler)                                          # H11 bis H12


def in_pseudonyme(liste, zuordnung):
    # Pflicht des Dienstes (15.2): Konto zu Pseudonym. Ein Konto ohne Zuordnung und ein Pseudonym aus der Ansicht
    # werden zu wer null, das setzen mit ebenen.wert_ungueltig ablehnt; so steht kein Konto in der Zeile.
    if not isinstance(liste, list):
        return liste
    aus = []
    for x in liste:
        if isinstance(x, dict) and x.get("ebene") == "nutzer":
            x = dict(x, wer=zuordnung.get(x.get("wer")) if isinstance(x.get("wer"), str) else None)
        aus.append(x)
    return aus


def datei_erg(datei, vorher):
    return {"datei": {"eigentuemer": datei["eigentuemer"], "modus": datei["modus"], "sha256": sha(datei["inhalt"]),
                      "inhalt": copy.deepcopy(datei["inhalt"])},
            "unveraendert": sha(datei["inhalt"]) == vorher, "temp_bleibt": False}


def lauf_schreiben(fall):
    zu = fall["zuordnung"]
    zustand = {"datei": copy.deepcopy(fall["firmenvorgabe"]), "ordner": fall["ordner"], "eltern": fall["eltern"],
               "konten": fall["konten"], "dienst": fall.get("dienst"),
               "antraege": [], "zaehler": 0, "start_ms": fall.get("start_ms", 0)}  # Speicher des Helfers (15.12.7)
    datei = zustand["datei"]
    konto_von = {u: k for k, u in fall["konten"].items()}
    geladen = copy.deepcopy(datei["inhalt"])  # was der Dienst zuletzt geladen hat
    gesperrt = False

    def stand_aus():
        # werte der Datei in werte.firma (15.12.6), leseklassen mit Pseudonymen
        werte = {"firma": dict(copy.deepcopy(geladen.get("werte", {})), **{_L: in_pseudonyme(geladen[_L], zu)}),
                 "gruppen": {}, "nutzer": {}}
        return {"klassen": fall["firma"]["klassen"], "admins": [zu[k] for k in geladen["admins"]],
                "gruppen": fall["firma"]["gruppen"], "werte": werte}

    zurueck = {p: k for k, p in zu.items()}
    erg = []
    for s in fall["schritte"]:
        if "neuladen" in s:
            # Der Dienst lädt die Firmenvorgabe neu; das hebt die Sperre nach zustand_unklar auf.
            geladen, gesperrt = copy.deepcopy(datei["inhalt"]), False
            erg.append({"geladen": sha(geladen), "gesperrt": gesperrt})
            continue
        if "nachricht" in s:
            stand = stand_aus()
            wer = zu[konto_von[s["nachricht"]["partner"]]]
            admin = wer in stand["admins"]
            werte = sicht(stand, wer)["einstellungen"]
            if admin:
                # Der eine Weg eines Kontos zur Ansicht: für einen Admin an der Stelle des Pseudonyms (15.13).
                werte[_L]["wert"] = [dict(x, wer=zurueck.get(x["wer"], x["wer"])) if x["ebene"] == "nutzer" else x
                                     for x in werte[_L]["wert"]]
            erg.append({"einstellungen": {"art": "Einstellungen", "fassung": 2, "admin": admin, "werte": werte}})
            continue
        vorher = sha(datei["inhalt"])
        if "anfrage" in s:
            # Ein Prozess spricht den Socket des Helfers direkt an, ohne Dienst. zeit_ms ist die Uhr des Helfers (ohne das Feld
            # die Zeit seines Starts), konten die Konten des Systems für diesen einen Schritt (etwa ein Konto mit neuer uid).
            a = s["anfrage"]
            zustand["konten"], zustand["mehr"] = a.get("konten", fall["konten"]), None
            code = helfer(zustand, a["partner"], a["anfrage"], set(a["fehler"]), a.get("zeit_ms", zustand["start_ms"]))
            zustand["konten"] = fall["konten"]
            ersetzt = code is None and a["anfrage"]["art"] in ("Ersetzen", "Bestaetigen")
            antwort_ = {"code": code, "sha256": sha(datei["inhalt"]) if ersetzt else None}
            if code is None and zustand["mehr"] is not None:
                antwort_.update(zustand["mehr"])
            erg.append(dict({"antwort": antwort_}, **datei_erg(datei, vorher)))
            continue
        a = s["schreiben"]
        fehler = set(a["fehler"])
        stand = stand_aus()
        k = a.get("schluessel", _L)         # leseklassen oder ein Schlüssel von werte (15.12.6, 15.12.7)
        wer = zu[konto_von[a["partner"]]]   # Stufe 0: uid des lokalen Wegs, dann Pseudonym über die Stelle
        wert_ps = in_pseudonyme(a["wert"], zu) if k == _L else copy.deepcopy(a["wert"])
        if gesperrt:
            code = "firmenvorgabe.zustand_unklar"                         # Sperre bis zum Neuladen
        elif wer not in stand["admins"]:
            code = "ebenen.nicht_befugt"                                  # Stufe 1, vor jedem Kontakt zum Helfer
        else:
            code = setzen(copy.deepcopy(stand), wer, "admin", "firma", k, wert_ps)["code"]  # Stufe 2, auf einer Kopie
            if code is None and lockert_firma(k, stand["werte"]["firma"].get(k), wert_ps):
                # Stufe 2a (G4): eine Lockerung braucht einen zweiten Admin; die Bestätigung ist noch nicht gebaut. Seit dem
                # Nachtrag 16.12.2026 auch für leseklassen (mit Pseudonymen auf beiden Seiten); alt: nur ein Schlüssel von werte
                code = "ebenen.lockerung_ein_admin" if len(stand["admins"]) < 2 else "ebenen.lockerung_ohne_bestaetigung"
        if code is None and "helfer_weg" in fehler:
            code = "firmenvorgabe.helfer_nicht_erreichbar"                # Stufe 3, nichts gesendet
        if code is None:
            basis = sha(geladen) if "fremd_geaendert" not in fehler else sha({"veraltet": geladen})
            if k == _L:
                inhalt = dict(geladen, **{_L: copy.deepcopy(a["wert"])})
            else:
                werte = copy.deepcopy(geladen.get("werte", {}))
                if a["wert"] is None:
                    werte.pop(k, None)
                else:
                    werte[k] = copy.deepcopy(a["wert"])
                inhalt = dict(geladen, werte=werte)
            anfrage = {"art": "Ersetzen", "fassung": 1, "basis": basis, "inhalt": inhalt}
            code = helfer(zustand, a["partner"], anfrage, fehler & FEHLER_HELFER)  # Stufe 4: Code des Helfers unverändert
            if "antwort_fehlt" in fehler:
                code = "firmenvorgabe.zustand_unklar"                     # gesendet, aber keine Antwort: Ausgang unbekannt
            if code is None:
                geladen = copy.deepcopy(datei["inhalt"])
            if code == "firmenvorgabe.zustand_unklar":
                gesperrt = True
        firma = stand["werte"]["firma"]
        zeile = zeile_setzen(wer, "firma", None, k, (k in firma, firma.get(k)), wert_ps, code)
        erg.append(dict({"angenommen": code is None, "code": code, "zeile": zeile}, **datei_erg(datei, vorher)))
    return {"schritte": erg}


KA, KA2, KU, KV = "konto-admin", "konto-admin-zwei", "konto-nutzer", "konto-nutzer-zwei"
ZU = {KA: ADM, KA2: ADM2, KU: U, KV: V}
UID = {KA: 1001, KA2: 1002, KU: 1003, KV: 1004}
UA, UA2, UU, UV = UID[KA], UID[KA2], UID[KU], UID[KV]
UID_FREMD = 1999  # eine uid ohne Konto
ALT_LISTE = [LE("gruppe", "g-eins", "intern"), LE("nutzer", KU, "oeffentlich")]
# Eine Verschärfung von ALT_LISTE (Nachtrag 16.12.2026, Stufen 2a und H10a): die Gruppe liest nicht mehr. Jeder Fall, der damit
# schreibt, prüft eine andere Stufe als die Lockerung und behält Code und Ausgang. alt: [g-eins intern, KU kundendaten,
# KV oeffentlich], eine höhere Klasse und ein neuer Leser, seit dem Nachtrag eine Lockerung.
NEU_LISTE = [LE("nutzer", KU, "oeffentlich")]
# Lockerungen von ALT_LISTE (15.12.7): ein neuer Leser, eine höhere Klasse.
LISTE_NEUER_LESER = ALT_LISTE + [LE("nutzer", KV, "oeffentlich")]
LISTE_HOEHER = [LE("gruppe", "g-eins", "intern"), LE("nutzer", KU, "kundendaten")]


def inhalt_alt(leseklassen=None, admins=None):
    return {"admins": list(admins or [KA, KA2]), "leseklassen": copy.deepcopy(ALT_LISTE if leseklassen is None else leseklassen)}


def vorgabe(eigentuemer=HELFER, modus="0644", art="datei", inhalt=None):
    return {"art": art, "eigentuemer": eigentuemer, "modus": modus, "inhalt": inhalt or inhalt_alt()}


def SW(partner, wert, *fehler, schluessel=None):
    # Ohne schluessel: leseklassen (der Weg seit 27.11.2026); sonst ein Schlüssel von werte (15.12.6, 15.12.7).
    a = {"partner": partner, "wert": wert, "fehler": list(fehler)}
    if schluessel is not None:
        a["schluessel"] = schluessel
    return {"schreiben": a}


def AN(partner, inhalt, *fehler, basis=None, roh=None, zeit=None, konten=None):
    # Eine Anfrage direkt an den Socket des Helfers; roh ersetzt die ganze Anfrage (für Formfehler und die Arten aus 15.12.7).
    # zeit: die Uhr des Helfers in ms (zeit_ms); konten: die Konten des Systems nur für diesen Schritt.
    anfrage = roh if roh is not None else {"art": "Ersetzen", "fassung": 1, "basis": basis or SHA_ALT, "inhalt": inhalt}
    a = {"partner": partner, "anfrage": anfrage, "fehler": list(fehler)}
    if zeit is not None:
        a["zeit_ms"] = zeit
    if konten is not None:
        a["konten"] = konten
    return {"anfrage": a}


def NA(partner):
    return {"nachricht": {"partner": partner}}


NL = {"neuladen": {}}
FAELLE_SCHREIBEN = []
ORDNER = {"art": "ordner", "eigentuemer": HELFER, "modus": "0755"}
ELTERN = {"art": "ordner", "eigentuemer": "root", "modus": "0755"}


def fall_w(name, anforderungen, beschreibung, schritte, kern, datei=None, ordner=None, eltern=None, konten=None, dienst=None,
           start_ms=None):
    # konten: weitere Konten mit uid und Pseudonym (etwa root mit uid 0); dienst: das Konto des Dienstes (H10a). Ohne dienst
    # trägt der Fall das Feld nicht, und kein Partner gilt als Dienst. start_ms: der Start des Helfers in ms, Teil jeder Kennung
    # eines Antrags (15.12.7); ohne das Feld 0.
    uid, zu = dict(UID), dict(ZU)
    for k, (u, p) in (konten or {}).items():
        uid[k], zu[k] = u, p
    f = {"name": name, "anforderungen": anforderungen, "beschreibung": beschreibung,
         "firma": {"klassen": ["oeffentlich", "intern", "kundendaten"], "gruppen": {"g-eins": [U], "g-zwei": [V]}},
         "konten": uid, "zuordnung": zu, "firmenvorgabe": datei or vorgabe(),
         "ordner": ordner or ORDNER, "eltern": eltern or ELTERN,
         "schritte": schritte, "_kern": kern}
    if dienst is not None:
        f["dienst"] = uid[dienst]
    if start_ms is not None:
        f["start_ms"] = start_ms
    FAELLE_SCHREIBEN.append(f)


SHA_ALT = sha(inhalt_alt())
SHA_NEU = sha(inhalt_alt(NEU_LISTE))


def unveraendert(e):
    return (e["unveraendert"], e["datei"]["sha256"])


def antwort(e):
    return e["antwort"]["code"]


def unsicher(name, beschreibung, **ort):
    fall_w(name, ["A05"], beschreibung, [SW(UA, NEU_LISTE)],
           [(0, code, "firmenvorgabe.datei_unsicher"), (0, unveraendert, (True, SHA_ALT))], **ort)


# Weg über die Ansicht: der Dienst prüft, ruft setzen und reicht die Datei an den Helfer.
fall_w("schreiben-admin-erfolgreich", ["A05", "A27"],
       "ein Admin ändert die Leseklassen aus der Ansicht; der Dienst prüft den Partner, ruft setzen und reicht die neue "
       "Datei an den Helfer, der sie atomar ersetzt. Die Datei trägt Konten, die Zeile nur Pseudonyme",
       [SW(UA, NEU_LISTE), NA(UA)],
       [(0, angenommen, True), (0, code, None), (0, lambda e: e["zeile"]["aktionsname"], "regel.geaendert"),
        (0, lambda e: e["datei"]["sha256"], SHA_NEU), (0, lambda e: e["datei"]["inhalt"]["leseklassen"], NEU_LISTE),
        (0, lambda e: (e["datei"]["eigentuemer"], e["datei"]["modus"]), (HELFER, "0644")),
        (1, lambda e: e["einstellungen"]["werte"][_L]["wert"], NEU_LISTE)])
fall_w("schreiben-nichtadmin", ["A05", "A27"],
       "ein Nutzer, der kein Admin ist, schreibt die Leseklassen aus der Ansicht: der Dienst lehnt ab, bevor er den Helfer "
       "anspricht, auch wenn der Nutzer sich selbst eintragen will; die Datei bleibt byte-gleich",
       [SW(UU, NEU_LISTE), SW(UU, [LE("nutzer", KU, "kundendaten")])],
       [(i, code, "ebenen.nicht_befugt") for i in range(2)]
       + [(i, unveraendert, (True, SHA_ALT)) for i in range(2)]
       + [(0, lambda e: e["zeile"]["aktionsname"], "regel.abgelehnt"), (0, lambda e: e["zeile"]["handelnd"], U)])
unsicher("schreiben-datei-fremder-eigentuemer", "die Firmenvorgabe gehört einem Nutzerkonto, nicht dem Helfernutzer; "
         "der Helfer schreibt nicht, die Datei bleibt byte-gleich", datei=vorgabe(eigentuemer=KU))
unsicher("schreiben-datei-root-eigen", "die Firmenvorgabe gehört root, etwa nach einer Änderung von Hand ohne chown; "
         "der Helfer schreibt nicht, bis die IT den Eigentümer zurücksetzt", datei=vorgabe(eigentuemer="root"))
unsicher("schreiben-datei-gruppe-schreibbar", "die Firmenvorgabe ist für die Gruppe schreibbar (0664)", datei=vorgabe(modus="0664"))
unsicher("schreiben-datei-andere-schreibbar", "die Firmenvorgabe ist für andere schreibbar (0646)", datei=vorgabe(modus="0646"))
unsicher("schreiben-datei-verweis", "die Firmenvorgabe ist ein symbolischer Verweis; der Helfer folgt ihm nicht",
         datei=vorgabe(art="verweis"))
unsicher("schreiben-ordner-schreibbar", "der Ordner der Firmenvorgabe ist für andere schreibbar (0777); ein Fremder "
         "könnte die Datei ersetzen", ordner=dict(ORDNER, modus="0777"))
unsicher("schreiben-ordner-fremder-eigentuemer", "der Ordner der Firmenvorgabe gehört einem Nutzerkonto",
         ordner=dict(ORDNER, eigentuemer=KU))
unsicher("schreiben-ordner-verweis", "der Ordner der Firmenvorgabe ist ein symbolischer Verweis",
         ordner=dict(ORDNER, art="verweis"))
unsicher("schreiben-eltern-nicht-root", "der Elternordner gehört nicht root; sein Eigentümer könnte den Ordner der "
         "Firmenvorgabe austauschen", eltern=dict(ELTERN, eigentuemer=KU))
unsicher("schreiben-eltern-schreibbar", "der Elternordner ist für die Gruppe schreibbar (0775)", eltern=dict(ELTERN, modus="0775"))
fall_w("schreiben-veraltet", ["A05", "A27"],
       "root hat die Firmenvorgabe nach dem Laden geändert; die Basis der Anfrage stimmt nicht, der Helfer überschreibt "
       "diese Änderung nicht",
       [SW(UA, NEU_LISTE, "fremd_geaendert")],
       [(0, code, "firmenvorgabe.veraltet"), (0, unveraendert, (True, SHA_ALT))])
fall_w("schreiben-wert-ungueltig", ["A05", "A12"],
       "ein Admin nennt ein Konto, das der Dienst nicht zuordnen kann, und ein Pseudonym statt eines Kontos; "
       "setzen lehnt ab, der Helfer wird nicht angesprochen, und weder Konto noch Pseudonym aus der Eingabe steht in der Zeile",
       [SW(UA, [LE("nutzer", "konto-unbekannt", "intern")]), SW(UA, [LE("nutzer", U, "intern")])],
       [(i, code, "ebenen.wert_ungueltig") for i in range(2)] + [(i, unveraendert, (True, SHA_ALT)) for i in range(2)])
fall_w("schreiben-helfer-nicht-erreichbar", ["A05"],
       "der Socket des Helfers fehlt oder nimmt keine Verbindung an; der Dienst sendet nichts, die Datei bleibt byte-gleich",
       [SW(UA, NEU_LISTE, "helfer_weg")],
       [(0, code, "firmenvorgabe.helfer_nicht_erreichbar"), (0, unveraendert, (True, SHA_ALT))])
fall_w("schreiben-temp-scheitert", ["A05"],
       "die Temp-Datei lässt sich nicht anlegen oder nicht ganz schreiben (etwa ENOSPC)",
       [SW(UA, NEU_LISTE, "temp")],
       [(0, code, "firmenvorgabe.temp_fehlgeschlagen"), (0, unveraendert, (True, SHA_ALT)),
        (0, lambda e: e["temp_bleibt"], False)])
fall_w("schreiben-fsync-scheitert", ["A05"],
       "fsync der Temp-Datei scheitert (EIO); der Helfer entfernt die Temp-Datei und benennt nichts um",
       [SW(UA, NEU_LISTE, "fsync")],
       [(0, code, "firmenvorgabe.fsync_fehlgeschlagen"), (0, unveraendert, (True, SHA_ALT))])
fall_w("schreiben-rename-scheitert", ["A05"],
       "rename scheitert; die alte Datei bleibt, die Temp-Datei ist entfernt",
       [SW(UA, NEU_LISTE, "rename")],
       [(0, code, "firmenvorgabe.rename_fehlgeschlagen"), (0, unveraendert, (True, SHA_ALT))])
fall_w("schreiben-ordner-fsync-scheitert", ["A05"],
       "fsync des Ordners scheitert nach dem rename; der Helfer schreibt die alten Bytes auf demselben Weg zurück, "
       "die Datei ist danach byte-gleich",
       [SW(UA, NEU_LISTE, "ordner_fsync"), NA(UA)],
       [(0, code, "firmenvorgabe.ordner_fsync_fehlgeschlagen"), (0, unveraendert, (True, SHA_ALT)),
        (1, lambda e: e["einstellungen"]["werte"][_L]["wert"], ALT_LISTE)])
fall_w("schreiben-rueckweg-scheitert", ["A05"],
       "fsync des Ordners scheitert, und der Rückweg scheitert auch; der neue Inhalt steht ganz, nie halb, "
       "und der Dienst sperrt bis zum Neuladen",
       [SW(UA, NEU_LISTE, "ordner_fsync", "rueckweg")],
       [(0, code, "firmenvorgabe.zustand_unklar"), (0, unveraendert, (False, SHA_NEU)), (0, angenommen, False)])
fall_w("schreiben-antwort-fehlt", ["A05"],
       "der Helfer ersetzt die Datei, aber die Verbindung bricht vor der Antwort ab (Frist des Dienstes); der Dienst kennt "
       "den Ausgang nicht, meldet zustand_unklar und sperrt",
       [SW(UA, NEU_LISTE, "antwort_fehlt")],
       [(0, code, "firmenvorgabe.zustand_unklar"), (0, unveraendert, (False, SHA_NEU))])
fall_w("schreiben-sperre-bis-neuladen", ["A05"],
       "nach zustand_unklar lehnt der Dienst jede weitere Änderung ab, ohne den Helfer anzusprechen; nach dem Neuladen "
       "gelingt die nächste Änderung auf der Basis des geladenen Inhalts",
       [SW(UA, NEU_LISTE, "ordner_fsync", "rueckweg"), SW(UA2, ALT_LISTE), NL, SW(UA2, [])],
       [(0, code, "firmenvorgabe.zustand_unklar"), (1, code, "firmenvorgabe.zustand_unklar"),
        (1, unveraendert, (True, SHA_NEU)), (2, lambda e: e["gesperrt"], False), (2, lambda e: e["geladen"], SHA_NEU),
        (3, angenommen, True), (3, lambda e: e["datei"]["sha256"], sha(inhalt_alt([])))])
# Schritt 3 schreibt seit dem Nachtrag 16.12.2026 die leere Liste, eine Verschärfung des geladenen Inhalts; alt: ALT_LISTE mit
# sha256 SHA_ALT, nach dem Neuladen eine Lockerung (die Gruppe läse wieder).
fall_w("schreiben-nach-fehler-erfolgreich", ["A05"],
       "nach einem gescheiterten rename gelingt der nächste Versuch eines anderen Admins; der Stand des ersten Versuchs "
       "wirkt nie",
       [SW(UA, NEU_LISTE, "rename"), SW(UA2, NEU_LISTE)],
       [(0, unveraendert, (True, SHA_ALT)), (1, angenommen, True), (1, lambda e: e["datei"]["sha256"], SHA_NEU)])
# Weg über die Ansicht für einen Schlüssel von werte (15.12.6, 15.12.7, Entscheid des Orchestrators, 16.12.2026).
fall_w("schreiben-werte-erfolgreich", ["A05", "A27", "A134"],
       "ein Admin verkürzt die Frist der Freigabe, ein anderer ergänzt die Sperrliste; beides verschärft, der Dienst reicht "
       "die ganze Datei mit dem neuen Feld werte an den Helfer, und die Nachricht zeigt den Wert der Firma",
       [SW(UA, 30000, schluessel="aufsicht.freigabefrist_ms"), SW(UA2, ["rm -rf /"], schluessel="gate.sperrliste"), NA(UA)],
       [(0, angenommen, True), (0, lambda e: e["datei"]["inhalt"]["werte"], {"aufsicht.freigabefrist_ms": 30000}),
        (1, angenommen, True),
        (1, lambda e: e["datei"]["inhalt"]["werte"], {"aufsicht.freigabefrist_ms": 30000, "gate.sperrliste": ["rm -rf /"]}),
        (1, lambda e: e["datei"]["inhalt"]["admins"], [KA, KA2]),
        (2, lambda e: e["einstellungen"]["werte"]["aufsicht.freigabefrist_ms"]["wert"], 30000)])
fall_w("schreiben-werte-ungueltig", ["A05", "A134"],
       "ein Admin schreibt eine Frist von 0 ms und einen Schalter als Text; setzen lehnt ab, der Helfer wird nicht angesprochen",
       [SW(UA, 0, schluessel="aufsicht.freigabefrist_ms"), SW(UA, "an", schluessel="optionen.lokale_ca")],
       [(i, code, "ebenen.wert_ungueltig") for i in range(2)] + [(i, unveraendert, (True, SHA_ALT)) for i in range(2)])
fall_w("schreiben-lockerung-ein-admin", ["A05", "A09"],
       "die Datei nennt nur einen Admin; er lässt die lokale CA zu und verlängert die Frist der Freigabe. Beides lockert, "
       "ohne zweiten Admin lehnt der Dienst ab, ohne den Helfer; die IT lockert mit Systemrechten",
       [SW(UA, True, schluessel="optionen.lokale_ca"), SW(UA, 600000, schluessel="aufsicht.freigabefrist_ms")],
       [(i, code, "ebenen.lockerung_ein_admin") for i in range(2)] + [(i, unveraendert, (True, sha(inhalt_alt(admins=[KA]))))
                                                                   for i in range(2)],
       datei=vorgabe(inhalt=inhalt_alt(admins=[KA])))
fall_w("schreiben-lockerung-ohne-bestaetigung", ["A05", "A09"],
       "zwei Admins; einer lässt die lokale CA zu, der andere ergänzt die MCP-Server. Beides lockert; die Bestätigung durch "
       "einen zweiten Admin ist noch nicht gebaut, der Dienst lehnt ab, ohne den Helfer",
       [SW(UA, True, schluessel="optionen.lokale_ca"), SW(UA2, ["s1"], schluessel="gate.mcp")],
       [(i, code, "ebenen.lockerung_ohne_bestaetigung") for i in range(2)] + [(i, unveraendert, (True, SHA_ALT)) for i in range(2)])
fall_w("schreiben-lockerung-leseklassen", ["A05", "A09"],
       "zwei Admins; einer nimmt einen neuen Leser auf, der andere hebt die Klasse einer Person. Beides lockert leseklassen "
       "(Stufe 2a, Nachtrag 16.12.2026); ohne Bestätigung lehnt der Dienst ab, ohne den Helfer. Die Verschärfung danach geht "
       "durch",
       [SW(UA, LISTE_NEUER_LESER), SW(UA2, LISTE_HOEHER), SW(UA, NEU_LISTE)],
       [(i, code, "ebenen.lockerung_ohne_bestaetigung") for i in range(2)] + [(i, unveraendert, (True, SHA_ALT)) for i in range(2)]
       + [(2, angenommen, True), (2, lambda e: e["datei"]["sha256"], SHA_NEU)])
fall_w("schreiben-lockerung-leseklassen-ein-admin", ["A05", "A09"],
       "die Datei nennt nur einen Admin; er nimmt einen neuen Leser auf. Der Dienst lehnt mit ebenen.lockerung_ein_admin ab, "
       "ohne den Helfer; die Verschärfung danach geht durch",
       [SW(UA, LISTE_NEUER_LESER), SW(UA, NEU_LISTE)],
       [(0, code, "ebenen.lockerung_ein_admin"), (0, unveraendert, (True, sha(inhalt_alt(admins=[KA])))),
        (1, angenommen, True), (1, lambda e: e["datei"]["sha256"], sha(inhalt_alt(NEU_LISTE, admins=[KA])))],
       datei=vorgabe(inhalt=inhalt_alt(admins=[KA])))
# Weg direkt über den Socket des Helfers: ein beliebiger Prozess am Rechner verbindet sich ohne Dienst.
fall_w("socket-admin-erfolgreich", ["A05"],
       "ein Prozess eines Admins spricht den Helfer direkt an; der Helfer prüft selbst und ersetzt die Datei",
       [AN(UA, inhalt_alt(NEU_LISTE))],
       [(0, antwort, None), (0, lambda e: e["antwort"]["sha256"], SHA_NEU), (0, unveraendert, (False, SHA_NEU)),
        (0, lambda e: (e["datei"]["eigentuemer"], e["datei"]["modus"]), (HELFER, "0644"))])
fall_w("socket-nichtadmin", ["A05"],
       "ein Prozess eines Nutzers, der kein Admin ist, spricht den Helfer direkt an, auch für einen eigenen Eintrag",
       [AN(UU, inhalt_alt(NEU_LISTE)), AN(UV, inhalt_alt([LE("nutzer", KV, "kundendaten")]))],
       [(i, antwort, "firmenvorgabe.partner_nicht_admin") for i in range(2)]
       + [(i, unveraendert, (True, SHA_ALT)) for i in range(2)])
fall_w("socket-partner-unbekannt", ["A05"],
       "der Partner ist nicht feststellbar (SO_PEERCRED scheitert) oder seine uid hat kein Konto",
       [AN(None, inhalt_alt(NEU_LISTE)), AN(UID_FREMD, inhalt_alt(NEU_LISTE))],
       [(i, antwort, "firmenvorgabe.partner_unbekannt") for i in range(2)]
       + [(i, unveraendert, (True, SHA_ALT)) for i in range(2)])
fall_w("socket-admin-nur-in-neuer-datei", ["A05"],
       "ein Nutzer reicht eine Datei ein, die ihn als Admin nennt; befugt macht nur die gültige Datei, nicht die neue",
       [AN(UU, inhalt_alt(NEU_LISTE, admins=[KA, KA2, KU])), AN(UU, inhalt_alt(admins=[KU]))],
       [(i, antwort, "firmenvorgabe.partner_nicht_admin") for i in range(2)]
       + [(i, unveraendert, (True, SHA_ALT)) for i in range(2)])
fall_w("socket-admins-geaendert", ["A05"],
       "ein Admin reicht eine Datei mit geänderter Kontenliste der Admins ein: firmenvorgabe.admins_geaendert; die Admins "
       "ändern sich nur von Hand mit Systemrechten. Ein weiterer Schlüssel außerhalb von leseklassen und werte bleibt "
       "firmenvorgabe.ausser_leseklassen",
       [AN(UA, inhalt_alt(admins=[KA, KA2, KU])), AN(UA, inhalt_alt(admins=[KA])),
        AN(UA, dict(inhalt_alt(), weiteres=True))],
       [(i, antwort, "firmenvorgabe.admins_geaendert") for i in range(2)]
       + [(2, antwort, "firmenvorgabe.ausser_leseklassen")]
       + [(i, unveraendert, (True, SHA_ALT)) for i in range(3)])
# Nur Verschärfungen (H10a, Nachtrag 16.12.2026); alt: mit optionen.lokale_ca true und einer Grenze des Efforts, Lockerungen.
WERTE_GUT = {"aufsicht.freigabefrist_ms": 30000, "gate.sperrliste": ["rm -rf /"], "harnesses": {"kundendaten": ["claude"]}}
fall_w("socket-werte-erfolgreich", ["A05", "A134"],
       "ein Prozess eines Admins ersetzt die Datei mit Werten der Ebene firma in werte, die alle verschärfen; der Helfer prüft "
       "Typ, Werte und Grenzen nach dem Katalog und ersetzt die Datei",
       [AN(UA, dict(inhalt_alt(), werte=WERTE_GUT))],
       [(0, antwort, None), (0, lambda e: e["datei"]["inhalt"]["werte"], WERTE_GUT),
        (0, unveraendert, (False, sha(dict(inhalt_alt(), werte=WERTE_GUT))))])
fall_w("socket-werte-ungueltig", ["A05", "A134"],
       "ein Admin reicht werte mit einem Wert außerhalb seiner Zeile des Katalogs ein: eine Frist von 0 ms, ein Schalter als "
       "Text, ein unbekannter Harness; firmenvorgabe.wert_ungueltig, die Datei bleibt byte-gleich",
       [AN(UA, dict(inhalt_alt(), werte={"aufsicht.freigabefrist_ms": 0})),
        AN(UA, dict(inhalt_alt(), werte={"optionen.lokale_ca": "an"})),
        AN(UA, dict(inhalt_alt(), werte={"harnesses": {"intern": ["kein-harness"]}}))],
       [(i, antwort, "firmenvorgabe.wert_ungueltig") for i in range(3)]
       + [(i, unveraendert, (True, SHA_ALT)) for i in range(3)])
# Lockerung über den Socket (G4, Nachtrag 16.12.2026, H10a): nur root und das Konto des Dienstes lockern.
KR, KD = "root", "konto-dienst"
ROOT_KONTO = {KR: (0, "ps_00000000000000000000000000000d01")}
DIENST_KONTO = {KD: (1005, "ps_00000000000000000000000000000d02")}
LOCKER_WERTE = {"optionen.lokale_ca": True}
fall_w("socket-lockerung-admin-abgelehnt", ["A05", "A09"],
       "ein Prozess eines Admins ohne Root lockert über den Socket: ein neuer Leser, eine höhere Klasse, die lokale CA, und der "
       "Eintrag einer Person geht, während eine Gruppe liest. Der Helfer lehnt jede Lockerung mit "
       "firmenvorgabe.lockerung_nicht_befugt ab, die Datei bleibt byte-gleich. Dieselben Schlüssel als Verschärfung gehen durch",
       [AN(UA, inhalt_alt(LISTE_NEUER_LESER)), AN(UA2, inhalt_alt(LISTE_HOEHER)),
        AN(UA, dict(inhalt_alt(), werte=LOCKER_WERTE)), AN(UA, inhalt_alt([LE("gruppe", "g-eins", "intern")])),
        AN(UA, inhalt_alt(NEU_LISTE)),
        AN(UA2, dict(inhalt_alt(NEU_LISTE), werte={"aufsicht.freigabefrist_ms": 30000}), basis=SHA_NEU)],
       [(i, antwort, "firmenvorgabe.lockerung_nicht_befugt") for i in range(4)]
       + [(i, unveraendert, (True, SHA_ALT)) for i in range(4)]
       + [(4, antwort, None), (4, lambda e: e["datei"]["sha256"], SHA_NEU), (5, antwort, None),
          (5, lambda e: e["datei"]["inhalt"]["werte"], {"aufsicht.freigabefrist_ms": 30000})])
fall_w("socket-lockerung-root", ["A05", "A09"],
       "root (uid 0) steht in der Kontenliste und lockert über den Socket: neuer Leser und lokale CA; der Helfer ersetzt die "
       "Datei, auch ohne Angabe eines Dienstes",
       [AN(0, inhalt_alt(LISTE_NEUER_LESER, admins=[KA, KA2, KR]), basis=sha(inhalt_alt(admins=[KA, KA2, KR]))),
        AN(0, dict(inhalt_alt(LISTE_NEUER_LESER, admins=[KA, KA2, KR]), werte=LOCKER_WERTE),
           basis=sha(inhalt_alt(LISTE_NEUER_LESER, admins=[KA, KA2, KR])))],
       [(0, antwort, None), (0, lambda e: e["datei"]["inhalt"]["leseklassen"], LISTE_NEUER_LESER), (1, antwort, None),
        (1, lambda e: e["datei"]["inhalt"]["werte"], LOCKER_WERTE)],
       datei=vorgabe(inhalt=inhalt_alt(admins=[KA, KA2, KR])), konten=ROOT_KONTO)
fall_w("socket-lockerung-dienst", ["A05", "A09"],
       "der Fall nennt das Konto des Dienstes; dessen Prozess lockert über den Socket und der Helfer ersetzt die Datei. "
       "Dieselbe Lockerung eines Admins ohne Root vorher bleibt abgelehnt",
       [AN(UA, inhalt_alt(LISTE_NEUER_LESER, admins=[KA, KA2, KD]), basis=sha(inhalt_alt(admins=[KA, KA2, KD]))),
        AN(1005, inhalt_alt(LISTE_NEUER_LESER, admins=[KA, KA2, KD]), basis=sha(inhalt_alt(admins=[KA, KA2, KD])))],
       [(0, antwort, "firmenvorgabe.lockerung_nicht_befugt"), (0, unveraendert, (True, sha(inhalt_alt(admins=[KA, KA2, KD])))),
        (1, antwort, None), (1, lambda e: e["datei"]["inhalt"]["leseklassen"], LISTE_NEUER_LESER)],
       datei=vorgabe(inhalt=inhalt_alt(admins=[KA, KA2, KD])), konten=DIENST_KONTO, dienst=KD)
fall_w("socket-eingeschlossen", ["A05", "A12"],
       "ein Prozess eines Admins in der Einheit eines Laufs (etwa ein Agent) spricht den Helfer an; abgelehnt, bevor der "
       "Helfer die Datei liest",
       [AN(UA, inhalt_alt(NEU_LISTE), "eingeschlossen")],
       [(0, antwort, "firmenvorgabe.partner_eingeschlossen"), (0, unveraendert, (True, SHA_ALT))])
fall_w("socket-anfrage-zu-gross", ["A05"],
       "die Anfrage ist länger als 1048576 Bytes; der Helfer liest nicht weiter",
       [AN(UA, inhalt_alt(NEU_LISTE), "zu_gross")],
       [(0, antwort, "firmenvorgabe.anfrage_zu_gross"), (0, unveraendert, (True, SHA_ALT))])
fall_w("socket-anfrage-frist", ["A05"],
       "die Anfrage ist 2 s nach der Annahme der Verbindung nicht vollständig",
       [AN(UA, inhalt_alt(NEU_LISTE), "frist")],
       [(0, antwort, "firmenvorgabe.anfrage_frist"), (0, unveraendert, (True, SHA_ALT))])
fall_w("socket-anfrage-ungueltig", ["A05"],
       "die Anfrage hat nicht die Form: Basis keine Prüfsumme, Inhalt keine Firmenvorgabe, ein Eintrag mit fremdem Feld, "
       "unbekannte Art",
       [AN(UA, inhalt_alt(NEU_LISTE), basis="alt"), AN(UA, ["kein", "objekt"]),
        AN(UA, inhalt_alt([dict(LE("nutzer", KU, "intern"), kunden=[])])),
        AN(UA, None, roh={"art": "Lesen", "fassung": 1, "basis": SHA_ALT, "inhalt": inhalt_alt()})],
       [(i, antwort, "firmenvorgabe.anfrage_ungueltig") for i in range(4)]
       + [(i, unveraendert, (True, SHA_ALT)) for i in range(4)])
fall_w("socket-veraltet", ["A05"],
       "die Basis der Anfrage ist die Prüfsumme eines älteren Inhalts",
       [AN(UA, inhalt_alt(NEU_LISTE)), AN(UA2, inhalt_alt([]))],
       [(0, antwort, None), (1, antwort, "firmenvorgabe.veraltet"), (1, unveraendert, (True, SHA_NEU))])
fall_w("socket-ladefehler", ["A05"],
       "die gültige Datei hat nicht die Form (Kontenliste kein Feld aus Konten); ohne lesbare Kontenliste ist niemand Admin",
       [AN(UA, inhalt_alt(NEU_LISTE))],
       [(0, antwort, "firmenvorgabe.ladefehler"), (0, unveraendert, (True, sha({"admins": "konto-admin", "leseklassen": []})))],
       datei=vorgabe(inhalt={"admins": "konto-admin", "leseklassen": []}))
# Bestätigung durch einen zweiten Admin (15.12.7; Entscheid des Orchestrators, 16.12.2026, zu OPEN 35 g, Weg 2): Admin A stellt
# einen Antrag (Beantragen), Admin B bestätigt ihn über eine eigene Verbindung (Bestaetigen). Der Helfer misst beide Partner selbst.
START_MS = 1795179540000
INHALT_LOCKER = inhalt_alt(LISTE_NEUER_LESER)
SHA_LOCKER = sha(INHALT_LOCKER)


def KENNUNG_AN(n):
    return f"an-{START_MS}-{n}"


def BE(partner, zeit, inhalt=None, basis=None, **mehr):
    # Beantragen: die ganze neue Datei und ihre Basis, wie Ersetzen.
    return AN(partner, None, roh={"art": "Beantragen", "fassung": 1, "basis": basis or SHA_ALT,
                                  "inhalt": copy.deepcopy(INHALT_LOCKER if inhalt is None else inhalt)}, zeit=zeit, **mehr)


def BS(partner, n, zeit, basis=None, neu=None, **mehr):
    # Bestaetigen des n-ten Antrags: Kennung, Basis und sha256 der neuen Bytes.
    return AN(partner, None, roh={"art": "Bestaetigen", "fassung": 1, "antrag": KENNUNG_AN(n), "basis": basis or SHA_ALT,
                                  "neu": neu or SHA_LOCKER}, zeit=zeit, **mehr)


def OF(partner, zeit):
    return AN(partner, None, roh={"art": "Offene", "fassung": 1}, zeit=zeit)


T0 = START_MS + 1000
fall_w("socket-bestaetigung-erfolgreich", ["A05", "A09"],
       "Admin A beantragt eine Lockerung (ein neuer Leser), Admin B sieht den Antrag in der Liste und bestätigt ihn über eine "
       "eigene Verbindung; erst dann ersetzt der Helfer die Datei. Der Antrag selbst schreibt nichts",
       [BE(UA, T0), OF(UA2, T0 + 1), BS(UA2, 1, T0 + 2)],
       [(0, antwort, None), (0, lambda e: e["antwort"]["antrag"], KENNUNG_AN(1)),
        (0, lambda e: e["antwort"]["bis_ms"], T0 + FRIST_ANTRAG_MS), (0, lambda e: e["antwort"]["neu"], SHA_LOCKER),
        (0, unveraendert, (True, SHA_ALT)),
        (1, lambda e: [(x["antrag"], x["antragsteller"], x["neu"]) for x in e["antwort"]["antraege"]],
         [(KENNUNG_AN(1), KA, SHA_LOCKER)]),
        (1, unveraendert, (True, SHA_ALT)),
        (2, antwort, None), (2, lambda e: e["antwort"]["sha256"], SHA_LOCKER),
        (2, lambda e: e["datei"]["inhalt"]["leseklassen"], LISTE_NEUER_LESER)],
       start_ms=START_MS)
fall_w("socket-bestaetigung-eigene", ["A05", "A09"],
       "Admin A bestätigt seinen eigenen Antrag: firmenvorgabe.eigene_bestaetigung, die Datei bleibt byte-gleich und der Antrag "
       "offen; Admin B bestätigt ihn danach",
       [BE(UA, T0), BS(UA, 1, T0 + 1), BS(UA2, 1, T0 + 2)],
       [(1, antwort, "firmenvorgabe.eigene_bestaetigung"), (1, unveraendert, (True, SHA_ALT)), (2, antwort, None),
        (2, lambda e: e["datei"]["sha256"], SHA_LOCKER)],
       start_ms=START_MS)
fall_w("socket-bestaetigung-zweimal", ["A05", "A09"],
       "ein Antrag gilt einmal: nach der Bestätigung durch B ergibt dieselbe Bestätigung firmenvorgabe.antrag_unbekannt, auch "
       "gegen die neue Datei und von A; eine nie vergebene Kennung ebenso",
       [BE(UA, T0), BS(UA2, 1, T0 + 1), BS(UA2, 1, T0 + 2), BS(UA2, 1, T0 + 3, basis=SHA_LOCKER),
        BS(UA, 1, T0 + 4, basis=SHA_LOCKER), BS(UA2, 9, T0 + 5, basis=SHA_LOCKER)],
       [(1, antwort, None)] + [(i, antwort, "firmenvorgabe.antrag_unbekannt") for i in range(2, 6)]
       + [(i, unveraendert, (True, SHA_LOCKER)) for i in range(2, 6)],
       start_ms=START_MS)
fall_w("socket-bestaetigung-abgelaufen", ["A05", "A09"],
       "zum Ende der Frist ist der Antrag abgelaufen: firmenvorgabe.antrag_abgelaufen, danach ist er verworfen; ein neuer Antrag "
       "geht 1 ms vor dem Ende seiner Frist durch",
       [BE(UA, T0), OF(UA2, T0 + FRIST_ANTRAG_MS), BS(UA2, 1, T0 + FRIST_ANTRAG_MS), BS(UA2, 1, T0 + 1),
        BE(UA, T0 + 10), BS(UA2, 2, T0 + 10 + FRIST_ANTRAG_MS - 1)],
       [(1, lambda e: e["antwort"]["antraege"], []), (2, antwort, "firmenvorgabe.antrag_abgelaufen"),
        (2, unveraendert, (True, SHA_ALT)), (3, antwort, "firmenvorgabe.antrag_unbekannt"), (3, unveraendert, (True, SHA_ALT)),
        (4, lambda e: e["antwort"]["antrag"], KENNUNG_AN(2)), (5, antwort, None), (5, lambda e: e["datei"]["sha256"], SHA_LOCKER)],
       start_ms=START_MS)
fall_w("socket-bestaetigung-hash-anders", ["A05", "A09"],
       "die Bestätigung nennt eine andere sha256 der neuen Bytes oder eine andere Basis: firmenvorgabe.antrag_anders, die Datei "
       "bleibt byte-gleich und der Antrag offen; mit den genauen Werten geht er durch",
       [BE(UA, T0), BS(UA2, 1, T0 + 1, neu=SHA_NEU), BS(UA2, 1, T0 + 2, basis=SHA_NEU), BS(UA2, 1, T0 + 3)],
       [(i, antwort, "firmenvorgabe.antrag_anders") for i in (1, 2)] + [(i, unveraendert, (True, SHA_ALT)) for i in (1, 2)]
       + [(3, antwort, None), (3, lambda e: e["datei"]["sha256"], SHA_LOCKER)],
       start_ms=START_MS)
fall_w("socket-bestaetigung-veraltet", ["A05", "A09"],
       "nach dem Antrag verschärft B die Datei direkt; die Datei ist nicht mehr die Basis des Antrags: "
       "firmenvorgabe.antrag_veraltet, die Datei bleibt byte-gleich, der Antrag ist verworfen",
       [BE(UA, T0), AN(UA2, inhalt_alt(NEU_LISTE)), BS(UA2, 1, T0 + 2), BS(UA2, 1, T0 + 3)],
       [(1, antwort, None), (2, antwort, "firmenvorgabe.antrag_veraltet"), (2, unveraendert, (True, SHA_NEU)),
        (3, antwort, "firmenvorgabe.antrag_unbekannt"), (3, unveraendert, (True, SHA_NEU))],
       start_ms=START_MS)
fall_w("socket-bestaetigung-nichtadmin", ["A05", "A09"],
       "ein Nutzer ohne Adminrecht bestätigt: firmenvorgabe.partner_nicht_admin vor dem Lesen. Das Konto von A hat inzwischen "
       "eine andere uid, A ist kein Admin der gültigen Datei mehr: firmenvorgabe.antragsteller_nicht_admin, der Antrag ist verworfen",
       [BE(UA, T0), BS(UU, 1, T0 + 1), BS(UA2, 1, T0 + 2, konten=dict(UID, **{KA: 1009})), BS(UA2, 1, T0 + 3)],
       [(1, antwort, "firmenvorgabe.partner_nicht_admin"), (2, antwort, "firmenvorgabe.antragsteller_nicht_admin"),
        (3, antwort, "firmenvorgabe.antrag_unbekannt")] + [(i, unveraendert, (True, SHA_ALT)) for i in (1, 2, 3)],
       start_ms=START_MS)
fall_w("socket-antrag-ohne-lockerung", ["A05", "A09"],
       "ein Antrag für eine Verschärfung: firmenvorgabe.antrag_ohne_lockerung; dieselbe Verschärfung geht ohne Antrag als "
       "Ersetzen eines Admins durch",
       [BE(UA, T0, inhalt=inhalt_alt(NEU_LISTE)), AN(UA, inhalt_alt(NEU_LISTE))],
       [(0, antwort, "firmenvorgabe.antrag_ohne_lockerung"), (0, unveraendert, (True, SHA_ALT)), (1, antwort, None),
        (1, lambda e: e["datei"]["sha256"], SHA_NEU)],
       start_ms=START_MS)
VIELE = {f"konto-admin-{i}": (1010 + i, f"ps_{0xe00 + i:032x}") for i in range(3, 11)}
VIELE_ADMINS = [KA, KA2] + list(VIELE)
INHALT_VIELE = inhalt_alt(admins=VIELE_ADMINS)
SHA_VIELE = sha(INHALT_VIELE)
UID_VIELE = [UA, UA2] + [u for u, _ in VIELE.values()]
fall_w("socket-antraege-voll", ["A05", "A09"],
       "zehn Admins; acht Anträge anderer Admins sind offen: firmenvorgabe.antraege_voll für den neunten. Ein Admin mit offenem "
       "Antrag ersetzt ihn, und abgelaufene Anträge machen Platz",
       [BE(u, T0, inhalt=inhalt_alt(LISTE_NEUER_LESER, admins=VIELE_ADMINS), basis=SHA_VIELE) for u in UID_VIELE[:8]]
       + [BE(UID_VIELE[8], T0, inhalt=inhalt_alt(LISTE_NEUER_LESER, admins=VIELE_ADMINS), basis=SHA_VIELE),
          BE(UA, T0 + 1, inhalt=inhalt_alt(LISTE_NEUER_LESER, admins=VIELE_ADMINS), basis=SHA_VIELE),
          BE(UID_VIELE[8], T0 + FRIST_ANTRAG_MS, inhalt=inhalt_alt(LISTE_NEUER_LESER, admins=VIELE_ADMINS), basis=SHA_VIELE)],
       [(i, antwort, None) for i in range(8)] + [(8, antwort, "firmenvorgabe.antraege_voll"), (9, antwort, None),
                                                 (9, lambda e: e["antwort"]["antrag"], KENNUNG_AN(9)), (10, antwort, None),
                                                 (10, lambda e: e["antwort"]["antrag"], KENNUNG_AN(10))]
       + [(i, unveraendert, (True, SHA_VIELE)) for i in range(11)],
       datei=vorgabe(inhalt=INHALT_VIELE), konten=VIELE, start_ms=START_MS)
# Konto in der Ansicht der Admins (15.13): ein Fall je Richtung und die Zeile.
fall_w("konto-admin-sieht", ["A12", "A27", "E3"],
       "ein Admin sieht in der Nachricht Einstellungen das Konto an der Stelle des Pseudonyms; sicht selbst liefert Pseudonyme",
       [NA(UA)],
       [(0, lambda e: e["einstellungen"]["admin"], True), (0, lambda e: e["einstellungen"]["werte"][_L]["wert"], ALT_LISTE)])
fall_w("konto-nutzer-sieht-keins", ["A12", "E3"],
       "ein Nutzer, der kein Admin ist, sieht seinen Eintrag mit dem Pseudonym, nie mit einem Konto",
       [NA(UU), NA(UV)],
       [(0, lambda e: e["einstellungen"]["admin"], False),
        (0, lambda e: e["einstellungen"]["werte"][_L]["wert"], [LE("gruppe", "g-eins", "intern"), LE("nutzer", U, "oeffentlich")]),
        (1, lambda e: e["einstellungen"]["werte"][_L]["wert"], [])])
fall_w("konto-zeile-ohne-konto", ["A12", "A27"],
       "die Zeile einer Änderung, die ein Admin mit Konten eingibt, nennt nur Pseudonyme: handelnd, und in alt und neu "
       "die Prüfsumme über die Liste mit Pseudonymen",
       [SW(UA, NEU_LISTE)],
       [(0, lambda e: e["zeile"]["handelnd"], ADM),
        (0, lambda e: e["zeile"]["neu"], kanonisch_hash({"schluessel": _L, "wert": in_pseudonyme(NEU_LISTE, ZU)})),
        (0, lambda e: e["zeile"]["alt"], kanonisch_hash({"schluessel": _L, "wert": in_pseudonyme(ALT_LISTE, ZU)}))])


def bauen_schreiben():
    fehler, ausgabe = [], []
    for f in FAELLE_SCHREIBEN:
        erg = lauf_schreiben(f)
        for i, prob, soll in f["_kern"]:
            try:
                ist = prob(erg["schritte"][i])
            except (KeyError, TypeError, IndexError) as e:
                ist = f"<{type(e).__name__}: {e}>"
            if ist != soll:
                fehler.append(f"{f['name']} Schritt {i}: Referenz {ist!r}, Tabelle {soll!r}")
        ausgabe.append((f["name"], {k: v for k, v in f.items() if not k.startswith("_")}, erg))
    return fehler, ausgabe


# --- Werte der Ebene firma in der Firmenvorgabe (OPEN 32 b, Entscheid des Orchestrators, 03.12.2026) ---------------------
# README Abschnitt 15.12.6. Die Referenz ist der Teil des Laders, den die Bibliothek trägt: H4 der Datei (form_vorgabe) und
# Firmenvorgabe::stand. Die Fälle stehen in faelle-vorgabe/ und erwartet-vorgabe/. Konten sind Platzhalter der Form konto-*.
ADM_V = "ps_00000000000000000000000000000b01"
NUTZER_V = "ps_00000000000000000000000000000c01"
FIRMA_V = {"klassen": ["oeffentlich", "intern", "kundendaten"], "gruppen": {"g-eins": [NUTZER_V]}}
ZU_V = {"konto-admin": ADM_V, "konto-nutzer": NUTZER_V}
GESPEICHERT_V = {"optionen.lokale_ca": False, "aufsicht.einloesefrist_ms": 600000}
LADEFEHLER = "firmenvorgabe.ladefehler"


def ist_firmenwert(schluessel):
    e = KATALOG.get(schluessel)
    return schluessel != _L and e is not None and e["bereich"] == "admin" and "firma" in e["ebenen"]


def lader_stand(fall):
    """H4 und Firmenvorgabe::stand: Code oder None, die Admins als Pseudonyme und werte.firma des Stands."""
    datei, firma, zu = fall["firmenvorgabe"], fall["firma"], fall["zuordnung"]
    fehler = {"code": LADEFEHLER, "admins": None, "werte_firma": None}
    if not form_vorgabe(datei):
        return fehler
    admins, hinweise = [], []
    for k in datei["admins"]:
        if k.startswith("_"):
            # OPEN 11: ein Konto mit _ am Anfang ist kein Admin; die Datei bleibt gültig, das Laden meldet einen Hinweis
            hinweise.append("firmenvorgabe.konto_unterstrich")
            continue
        p = zu.get(k)
        if p is not None and PSEUDONYM.match(p) and p not in admins:
            admins.append(p)
    liste = []
    for x in datei[_L]:
        x = dict(x)
        if x["ebene"] == "nutzer":
            if x["wer"] not in zu:
                return fehler
            x["wer"] = zu[x["wer"]]
        liste.append(x)
    if not wert_gueltig(KATALOG[_L], liste, firma["klassen"], firma["gruppen"]):
        return fehler
    werte = datei.get("werte", {})
    for k, v in werte.items():
        if not ist_firmenwert(k) or not wert_gueltig(KATALOG[k], v, firma["klassen"], firma["gruppen"]):
            return fehler
    firma_werte = dict(fall["werte_firma"])
    firma_werte.update(werte)
    firma_werte[_L] = liste
    stand = {"code": None, "admins": admins, "werte_firma": firma_werte}
    if hinweise:
        stand["hinweise"] = hinweise
    return stand


FAELLE_VORGABE = []


def fall_v(name, anforderungen, beschreibung, werte, soll_code, mit_feld=True, admins=("konto-admin",), zuordnung=None):
    datei = {"admins": list(admins), _L: [LE("gruppe", "g-eins", "intern"), LE("nutzer", "konto-nutzer", "oeffentlich")]}
    if mit_feld:
        datei["werte"] = werte
    FAELLE_VORGABE.append({"name": name, "anforderungen": anforderungen, "beschreibung": beschreibung,
                           "firma": FIRMA_V, "zuordnung": ZU_V if zuordnung is None else zuordnung, "werte_firma": GESPEICHERT_V, "firmenvorgabe": datei,
                           "_soll": soll_code})


fall_v("vorgabe-werte-ohne-feld", ["A26", "A27"],
       "die Firmenvorgabe hat kein Feld werte: die gespeicherten Werte der Ebene firma bleiben, nur leseklassen kommt dazu",
       None, None, mit_feld=False)
fall_v("vorgabe-werte-leer", ["A26", "A27"],
       "werte ist ein leeres Objekt: nichts ändert sich außer leseklassen", {}, None)
fall_v("vorgabe-werte-gueltig", ["A26", "A27", "A30"],
       "gültige Werte je Feldart: Schalter, Ganzzahl, Grenzen und Klassenliste; ein Wert der Datei ersetzt den gespeicherten, "
       "ein Schlüssel, den die Datei nicht nennt, bleibt",
       {"optionen.lokale_ca": True, "aufsicht.freigabefrist_ms": 120000,
        "effort.grenzen": [{"harness": "copilot", "klasse": "kundendaten", "erlaubt": ["low"]}],
        "harnesses": {"kundendaten": ["claude", "copilot"]}, "modelle": {"intern": ["modell-a"]},
        "optionen.copilot_ohne_rueckfrage": False}, None)
fall_v("vorgabe-werte-schluessel-fremd", ["A27"],
       "ein Schlüssel, den der Katalog nicht kennt: Ladefehler, es entsteht kein Tor", {"optionen.unbekannt": True}, LADEFEHLER)
fall_v("vorgabe-werte-nutzerschluessel", ["A27"],
       "ein Schlüssel aus dem Bereich nutzer gehört nicht in die Firmenvorgabe: Ladefehler", {"aussehen.thema": "hell"}, LADEFEHLER)
fall_v("vorgabe-werte-fest", ["A27", "A30"],
       "optionen.herstellerzugang steht auf keiner Ebene, auch nicht mit dem Wert der Vorgabe: Ladefehler",
       {"optionen.herstellerzugang": False}, LADEFEHLER)
fall_v("vorgabe-werte-leseklassen", ["A27", "E3"],
       "leseklassen hat ein eigenes Feld und steht nicht in werte: Ladefehler", {_L: []}, LADEFEHLER)
fall_v("vorgabe-werte-typ-falsch", ["A27"],
       "ein Schalter als Text: Ladefehler", {"optionen.lokale_ca": "ja"}, LADEFEHLER)
fall_v("vorgabe-werte-null", ["A27"],
       "null als Wert: Ladefehler", {"optionen.lokale_ca": None}, LADEFEHLER)
fall_v("vorgabe-werte-ausser-grenze", ["A27"],
       "eine Frist von 0 ms liegt unter der Grenze 1: Ladefehler", {"aufsicht.freigabefrist_ms": 0}, LADEFEHLER)
fall_v("vorgabe-werte-klasse-unbekannt", ["A27"],
       "eine Grenze nennt eine Klasse, die die Firmendatei nicht kennt: Ladefehler",
       {"effort.grenzen": [{"harness": "copilot", "klasse": "geheim", "erlaubt": ["low"]}]}, LADEFEHLER)
fall_v("vorgabe-werte-kein-objekt", ["A27"],
       "werte als Liste statt Objekt: Ladefehler", [], LADEFEHLER)
fall_v("vorgabe-werte-grenzen-vorgabe", ["A26", "A27"],
       "effort.grenzen mit vorgabe (Vertrag 2): die Datei lädt, auch mit einer Vorgabe außerhalb von erlaubt",
       {"effort.grenzen": [{"harness": "copilot", "erlaubt": ["low", "medium"], "vorgabe": "medium"},
                           {"harness": "pi", "erlaubt": ["off"], "vorgabe": "high"}]}, None)
fall_v("vorgabe-werte-grenzen-vorgabe-fremd", ["A27"],
       "effort.grenzen mit einer vorgabe, die kein Wert des Harness ist: Ladefehler",
       {"effort.grenzen": [{"harness": "claude", "erlaubt": ["low"], "vorgabe": "none"}]}, LADEFEHLER)
fall_v("vorgabe-admin-unterstrich", ["A26"],
       "ein Konto mit _ am Anfang in admins: kein Admin, die Datei bleibt gültig, ein Hinweis firmenvorgabe.konto_unterstrich "
       "(OPEN 11)", None, None, mit_feld=False, admins=("_svc", "konto-admin"))
# Entscheid des Orchestrators, 18.12.2026: die Admins der Firma sind Konten des Verzeichnisdienstes; die Form gilt wie für die Person des Pakets
ZU_AD = dict(ZU_V, **{"max.muster": "ps_00000000000000000000000000000b02", "erika.beispiel@firma.example": "ps_00000000000000000000000000000b03"})
fall_v("vorgabe-admin-vorname-nachname", ["A26"],
       "Admins der Form `vorname.nachname` und `vorname.nachname@domäne`: beide sind Admins, die Datei ist gültig (Entscheid des Orchestrators, 18.12.2026)",
       None, None, mit_feld=False, admins=("max.muster", "erika.beispiel@firma.example", "konto-admin"), zuordnung=ZU_AD)
for kurz, konto, was in (("grossbuchstaben", "Max.Muster", "Großbuchstaben"), ("schraegstrich", "max/x", "ein Schrägstrich"),
                         ("punkt-vorn", ".max", "ein führender Punkt"), ("zwei-at", "a@b@c", "zwei `@`"), ("at-ohne-domaene", "a@", "`@` ohne Domäne"),
                         ("domaene-unterstrich", "a@b_c", "ein Unterstrich in der Domäne"), ("zu-lang", "a" + "b" * 64, "65 Zeichen vor dem `@`")):
    fall_v("vorgabe-admin-abgelehnt-" + kurz, ["A26"], f"Gegenfall: ein Admin mit {was}: Ladefehler", None, LADEFEHLER, mit_feld=False,
           admins=(konto, "konto-admin"))


fall_v("vorgabe-werte-gate", ["A02", "A27"],
       "gate.sperrliste und gate.mcp in werte: gültig, sie stehen danach in werte.firma (Abschnitt 15.15)",
       {"gate.sperrliste": ["git push", "npm publish"], "gate.mcp": ["tickets"]}, None)
fall_v("vorgabe-werte-gate-aus", ["A02", "A27"],
       "gate.aus kennt der Katalog nicht: Ladefehler, es entsteht kein Tor (kein neuer Code)", {"gate.aus": True}, LADEFEHLER)
fall_v("vorgabe-werte-gate-erlauben", ["A02", "A27"],
       "gate.erlauben kennt der Katalog nicht: Ladefehler", {"gate.erlauben": ["sudo"]}, LADEFEHLER)
fall_v("vorgabe-werte-gate-ungueltig", ["A02", "A27"],
       "gate.sperrliste mit einem Doppel: Ladefehler", {"gate.sperrliste": ["sudo", "sudo"]}, LADEFEHLER)
fall_v("vorgabe-werte-auswertung", ["A86"],
       "kosten.auswertung, kosten.budgets und kosten.kunden in werte: gültig, sie stehen danach in werte.firma (Abschnitt 15.18)",
       {"kosten.auswertung": True, "kosten.budgets": [{"projekt": "p-eins", "grenze": 5000}, {"kunde": "k-eins", "grenze": 9000}],
        "kosten.kunden": {"p-eins": "k-eins"}}, None)
fall_v("vorgabe-werte-auswertung-budget-ungueltig", ["A86"],
       "kosten.budgets mit einem Eintrag, der projekt und kunde zugleich nennt: Ladefehler",
       {"kosten.budgets": [{"projekt": "p-eins", "kunde": "k-eins", "grenze": 1}]}, LADEFEHLER)
fall_v("vorgabe-werte-auswertung-kunden-ungueltig", ["A86"],
       "kosten.kunden mit einem Kunden ohne Kennungsform: Ladefehler", {"kosten.kunden": {"p-eins": "K eins"}}, LADEFEHLER)

fall_v("vorgabe-werte-kosten", ["A85", "A27"],
       "kosten.preise und kosten.mitschreiben in werte: gültig, sie stehen danach in werte.firma (Abschnitt 15.16)",
       {"kosten.preise": PREISE, "kosten.mitschreiben": False}, None)
fall_v("vorgabe-werte-kosten-ungueltig", ["A85", "A27"],
       "kosten.preise mit einheit 10: Ladefehler", {"kosten.preise": pr(einheit=10)}, LADEFEHLER)
fall_v("vorgabe-werte-kosten-schalter-text", ["A85", "A27"],
       "kosten.mitschreiben als Text: Ladefehler", {"kosten.mitschreiben": "an"}, LADEFEHLER)


fall_v("vorgabe-werte-modellklassen", ["A194", "A27"],
       "modellklassen in werte: gültig, auch die höchste Klasse für ein Cloud-Modell; es steht danach in werte.firma (Abschnitt 15.20)",
       {"modellklassen": [{"anbieter": "anb-a", "modell": "modell-a", "klassen": ["oeffentlich", "kundendaten"]},
                          {"anbieter": "anb-a", "klassen": []}]}, None)
fall_v("vorgabe-werte-modellklassen-ungueltig", ["A194", "A27"],
       "modellklassen mit einer Klasse außerhalb von klassen: Ladefehler",
       {"modellklassen": [{"anbieter": "anb-a", "klassen": ["geheim"]}]}, LADEFEHLER)
fall_v("vorgabe-werte-modellklassen-null", ["A194", "A27"],
       "modellklassen ist null: Ladefehler (werte kennt kein null)", {"modellklassen": None}, LADEFEHLER)
fall_v("vorgabe-werte-modellfreigabe", ["A196", "A27"],
       "modellfreigabe in werte: gültig, ein Anbieter mit sofort und ein Paar mit freigegeben; es steht danach in werte.firma "
       "(Abschnitt 15.25). So gibt das Paket oder die IT die ersten Modelle frei",
       {"modellfreigabe": [{"anbieter": "anb-a", "neue_modelle": "sofort"},
                           {"anbieter": "anb-b", "modell": "modell-b", "freigegeben": True}]}, None)
fall_v("vorgabe-werte-modellfreigabe-ungueltig", ["A196", "A27"],
       "modellfreigabe mit neue_modelle außerhalb von sofort und nach_freigabe: Ladefehler",
       {"modellfreigabe": [{"anbieter": "anb-a", "neue_modelle": "immer"}]}, LADEFEHLER)
fall_v("vorgabe-werte-modellfreigabe-null", ["A196", "A27"],
       "modellfreigabe ist null: Ladefehler (werte kennt kein null)", {"modellfreigabe": None}, LADEFEHLER)
# Unbekannte Schlüssel in modellfreigabe (Entscheid des Orchestrators, 18.12.2026): Ladefehler wie bei den übrigen Blöcken (fail closed).
fall_v("vorgabe-werte-modellfreigabe-feld-unbekannt", ["A196", "A27"],
       "ein Paar von modellfreigabe mit dem fremden Feld klassen: Ladefehler (fail closed)",
       {"modellfreigabe": [{"anbieter": "anb-a", "modell": "modell-a", "freigegeben": True, "klassen": []}]}, LADEFEHLER)
fall_v("vorgabe-werte-modellfreigabe-anbieter-feld-unbekannt", ["A196", "A27"],
       "der Eintrag eines Anbieters von modellfreigabe mit dem fremden Feld frist: Ladefehler (fail closed)",
       {"modellfreigabe": [{"anbieter": "anb-a", "neue_modelle": "sofort", "frist": 1}]}, LADEFEHLER)
# Die Vorlage der Firmenvorgabe im Paket (Paketvertrag, Teil A3, „Ebene firma“; Entscheid des Orchestrators, 18.12.2026): ihr Feld werte
# kommt hier unverändert aus der Datei des Pakets; der Lader nimmt es an.
_PAKET_VORLAGE = json.loads((HIER.parent.parent / "paket" / "ubuntu-26.04-x64" / "firmenvorgabe.json").read_text(encoding="utf-8"))
fall_v("vorgabe-werte-modellfreigabe-paket", ["A196", "A27"],
       "werte der Vorlage der Firmenvorgabe im Paket (rust/paket/ubuntu-26.04-x64/firmenvorgabe.json): die Freigabe der festen Paare des "
       "Erststart-Profils ist gültig und steht danach in werte.firma",
       _PAKET_VORLAGE["werte"], None)


def bauen_vorgabe():
    fehler, ausgabe = [], []
    for f in FAELLE_VORGABE:
        erg = dict(name=f["name"], **lader_stand(f))
        if erg["code"] != f["_soll"]:
            fehler.append(f"{f['name']}: Referenz {erg['code']!r}, Tabelle {f['_soll']!r}")
        ausgabe.append((f["name"], {k: v for k, v in f.items() if not k.startswith("_")}, erg))
    return fehler, ausgabe


# --- Regeldatei des Gate (Auftrag G7 und Entscheide des Orchestrators, 04.12.2026; README Abschnitt 15.15) -----------------
# Referenz von regelebenen::gate::regeldatei. Die Fälle stehen in faelle-gate/ und erwartet-gate/. Die Form der Datei ist die von
# rust/spec/gate/README.md Abschnitt 5.4 (Fassung 1); die Byteform folgt der Referenz zu G7 (F1 bis F3).


def regeldatei(stand, wer):
    """Code oder None und der Text der Regeldatei (RFC 8785 mit Zeilenende) für die Person wer oder ohne Person nur die Firma."""
    w = stand["werte"]
    ebenen = [w["firma"]]
    if wer is not None:
        ebenen += [w["gruppen"].get(g, {}) for g, m in stand["gruppen"].items() if wer in m]
        ebenen.append(w["nutzer"].get(wer, {}))
    fehler = {"code": "ebenen.wert_ungueltig", "regeldatei": None}
    mcp = w["firma"].get("gate.mcp", [])
    if "gate.mcp" in w["firma"] and not wert_gueltig(KATALOG["gate.mcp"], mcp, stand["klassen"], stand["gruppen"]):
        return fehler
    sperr = set()
    for e in ebenen:
        if "gate.sperrliste" in e:
            if not wert_gueltig(KATALOG["gate.sperrliste"], e["gate.sperrliste"], stand["klassen"], stand["gruppen"]):
                return fehler
            sperr |= set(e["gate.sperrliste"])
    if len(sperr) > GATE_SPERR_MAX:
        return {"code": "ebenen.gate_zu_gross", "regeldatei": None}
    # RFC 8785 fällt für diese Daten (ASCII-Schlüssel, eine Ganzzahl, ASCII-Texte ohne Steuerzeichen außer Tab) mit sortiertem
    # kompaktem JSON zusammen; json.dumps schreibt Tab als \t, " als \" und \ als \\, wie RFC 8785.
    text = json.dumps({"fassung": 1, "mcp": sorted(mcp), "sperrliste": sorted(sperr)}, sort_keys=True,
                      separators=(",", ":"), ensure_ascii=False) + "\n"
    if len(text.encode("utf-8")) > GATE_DATEI_MAX:  # unerreichbar: höchstens 136165 Byte (README 15.15)
        return {"code": "ebenen.gate_zu_gross", "regeldatei": None}
    return {"code": None, "regeldatei": text}


FAELLE_GATE = []


def fall_g(name, anforderungen, beschreibung, stand, wer, soll):
    FAELLE_GATE.append({"name": name, "anforderungen": anforderungen, "beschreibung": beschreibung, "stand": stand, "wer": wer,
                        "_soll": soll})


def gs(*eintraege):
    return {"gate.sperrliste": list(eintraege)}


LEER_G = '{"fassung":1,"mcp":[],"sperrliste":[]}\n'
_ZWEI_GRUPPEN = stand_lauf(firma={"gate.sperrliste": ["sudo", "git push"], "gate.mcp": ["wiki", "tickets"]},
                           gruppen={"g-eins": {"gate.sperrliste": ["rm -rf /tmp", "git push"], "gate.mcp": ["fremd"]},
                                    "g-zwei": gs("curl")},
                           nutzer={U: {"gate.sperrliste": ["git  push", "a\tb", "a b", "rm -rf /tmp"], "gate.mcp": ["eigen"]},
                                   V: gs("wget")})
fall_g("gate-vereinigung-drei-ebenen", ["A02", "A26"],
       "Firma, die Gruppe g-eins der Person und die Person: die Vereinigung, byte-genau sortiert und ohne Doppel; git push und "
       "git  push bleiben zwei Texte, a\tb steht vor a b; die Gruppe g-zwei und die andere Person zählen nicht; mcp nur von der Firma",
       _ZWEI_GRUPPEN, U,
       '{"fassung":1,"mcp":["tickets","wiki"],"sperrliste":["a\\tb","a b","git  push","git push","rm -rf /tmp","sudo"]}\n')
_IN_BEIDEN = copy.deepcopy(_ZWEI_GRUPPEN)
_IN_BEIDEN["gruppen"]["g-zwei"].append(U)
fall_g("gate-person-in-zwei-gruppen", ["A02"],
       "ein Stand, der die Person in zwei Gruppen nennt (beim Laden sonst ebenen.nutzer_mehrfach): die Regeldatei vereinigt beide "
       "Gruppen, strenger statt einer Auswahl",
       _IN_BEIDEN, U,
       '{"fassung":1,"mcp":["tickets","wiki"],"sperrliste":["a\\tb","a b","curl","git  push","git push","rm -rf /tmp","sudo"]}\n')
fall_g("gate-ohne-person", ["A02"],
       "ohne Person nur die Ebene firma; die Werte der Gruppen und Personen zählen nicht",
       _ZWEI_GRUPPEN, None, '{"fassung":1,"mcp":["tickets","wiki"],"sperrliste":["git push","sudo"]}\n')
fall_g("gate-leere-ebenen", ["A02"],
       "keine Ebene trägt einen Wert: beide Listen sind leer, die feste Vorgabe des Gate steht nicht in der Datei",
       stand_lauf(), U, LEER_G)
fall_g("gate-leere-ebenen-ohne-person", ["A02"], "keine Ebene trägt einen Wert, ohne Person", stand_lauf(), None, LEER_G)
fall_g("gate-g14-git-push", ["A02"],
       "die Ebene firma trägt nur gate.sperrliste [git push]: die Regeldatei hat die Regeln von Fall G-14 (rust/spec/gate/faelle/"
       "g-14.json, Probe eigene-liste-ersetzt-vorgabe-nicht), bis auf die Reihenfolge der Schlüssel",
       stand_lauf(firma=gs("git push")), U, '{"fassung":1,"mcp":[],"sperrliste":["git push"]}\n')
fall_g("gate-sudo-in-einer-ebene", ["A02"],
       "sudo aus der festen Vorgabe in einer Ebene schadet nicht; die Datei trägt es wie jeden anderen Eintrag",
       stand_lauf(nutzer={U: gs("sudo")}), U, '{"fassung":1,"mcp":[],"sperrliste":["sudo"]}\n')
fall_g("gate-escape", ["A02"],
       "Anführungszeichen und Backslash werden nach RFC 8785 maskiert, ein Tab als \\t",
       stand_lauf(firma=gs('echo "x"', "c:\\x", "a\tb")), None,
       '{"fassung":1,"mcp":[],"sperrliste":["a\\tb","c:\\\\x","echo \\"x\\""]}\n')
_BEF = ["befehl %03d" % i for i in range(GATE_SPERR_MAX + 1)]
fall_g("gate-grenze-256", ["A02"],
       "128 Einträge der Firma und 128 der Person ergeben genau 256: gültig",
       stand_lauf(firma=gs(*_BEF[:128]), nutzer={U: gs(*_BEF[128:256])}), U,
       json.dumps({"fassung": 1, "mcp": [], "sperrliste": _BEF[:256]}, separators=(",", ":")) + "\n")
fall_g("gate-grenze-doppel-einmal", ["A02"],
       "200 Einträge der Firma und 200 der Gruppe, 144 davon gleich: ein Doppel zählt einmal, 256 sind gültig",
       stand_lauf(firma=gs(*_BEF[:200]), gruppen={"g-eins": gs(*_BEF[56:256])}), U,
       json.dumps({"fassung": 1, "mcp": [], "sperrliste": _BEF[:256]}, separators=(",", ":")) + "\n")
fall_g("gate-grenze-257", ["A02"],
       "129 Einträge der Firma und 128 der Person ergeben 257: ebenen.gate_zu_gross, nie eine gekürzte Liste",
       stand_lauf(firma=gs(*_BEF[:129]), nutzer={U: gs(*_BEF[129:257])}), U, "ebenen.gate_zu_gross")
fall_g("gate-grenze-257-ohne-person", ["A02"],
       "dieselben Ebenen ohne Person: nur die 129 Einträge der Firma, gültig",
       stand_lauf(firma=gs(*_BEF[:129]), nutzer={U: gs(*_BEF[129:257])}), None,
       json.dumps({"fassung": 1, "mcp": [], "sperrliste": _BEF[:129]}, separators=(",", ":")) + "\n")
fall_g("gate-mcp-nur-firma", ["A02", "A26"],
       "gate.mcp nur aus der Firma, sortiert; Werte in Gruppe und Person zählen nicht, auch keine ungültigen",
       stand_lauf(firma={"gate.mcp": ["wiki", "tickets", "0.a_b-c"]}, gruppen={"g-eins": {"gate.mcp": "x"}},
                  nutzer={U: {"gate.mcp": ["eigen"]}}), U, '{"fassung":1,"mcp":["0.a_b-c","tickets","wiki"],"sperrliste":[]}\n')
fall_g("gate-wert-ungueltig-nutzer", ["A02"],
       "die Ebene der Person trägt einen ungültigen Wert (nur Leerraum): ebenen.wert_ungueltig, keine Datei",
       stand_lauf(nutzer={U: gs(" ")}), U, "ebenen.wert_ungueltig")
fall_g("gate-wert-ungueltig-gruppe", ["A02"],
       "die Gruppe der Person trägt einen Text statt einer Liste: ebenen.wert_ungueltig",
       stand_lauf(gruppen={"g-eins": {"gate.sperrliste": "sudo"}}), U, "ebenen.wert_ungueltig")
fall_g("gate-wert-ungueltig-mcp", ["A02"],
       "gate.mcp der Firma verletzt das Muster: ebenen.wert_ungueltig, auch ohne Person",
       stand_lauf(firma={"gate.mcp": ["Tickets"]}), None, "ebenen.wert_ungueltig")
fall_g("gate-wert-null-firma", ["A02"],
       "gate.sperrliste der Firma ist null: ebenen.wert_ungueltig (setzen speichert nie null)",
       stand_lauf(firma={"gate.sperrliste": None}), None, "ebenen.wert_ungueltig")


def bauen_gate():
    fehler, ausgabe = [], []
    for f in FAELLE_GATE:
        erg = regeldatei(f["stand"], f["wer"])
        ist = erg["regeldatei"] if erg["code"] is None else erg["code"]
        if ist != f["_soll"]:
            fehler.append(f"{f['name']}: Referenz {ist!r}, Tabelle {f['_soll']!r}")
        ausgabe.append((f["name"], {k: v for k, v in f.items() if not k.startswith("_")}, erg))
    return fehler, ausgabe


# --- Betreiberpflichten (Auftrag des Orchestrators, 04.12.2026; A77, A78, A94; README Abschnitt 15.19) ---------------------------
# Referenz von regelebenen::pflichten::datei und regelebenen::inventar::inventar. Die vier Schlüssel stehen seit dem Bau in KATALOG
# (unten nachgetragen, damit die Tabelle oben unverändert bleibt). Die Fälle stehen in faelle-pflichten/ und faelle-inventar/, die
# Fälle zu setzen und sicht in faelle-setzen/.

KATALOG_PFLICHTEN = {
    # A77 (Form: Eigentümer des Export-Tors, Nachtrag zum Auftrag, 04.12.2026): je Kunde {"an", "text", "orte"}, Vorgabe leer,
    # das heißt aus für jeden Kunden.
    "optionen.ki_kennzeichnung": {"bereich": "admin", "ebenen": ("firma",), "typ": ("kennzeichnung",), "vorgabe": {},
                                  "richtung": "nur_firma"},
    # A78: nur der Schalter; der Text der Markierung ist fest (README 15.19)
    "optionen.entwurfsmarkierung": {"bereich": "admin", "ebenen": ("firma",), "typ": ("schalter",), "vorgabe": False,
                                    "richtung": "nur_firma"},
    # A94: Vorgabe an (bestätigt 18.11.); kein Widerspruch zu A30, „aus“ gilt nach A31 nur für Warnungen und Prüfungen (README 15.19)
    "optionen.inventar": {"bereich": "admin", "ebenen": ("firma",), "typ": ("schalter",), "vorgabe": True, "richtung": "nur_firma"},
    "inventar.pflege": {"bereich": "admin", "ebenen": ("firma",), "typ": ("pflege",), "vorgabe": [], "richtung": "nur_firma"},
    # A78, Export-Tor (Entscheid des Orchestrators, 04.12.2026): ein nicht abgenommener Entwurf sperrt das Zielrepo; Vorgabe an ist
    # die sichere Vorgabe, nur die Firma schaltet ab (README 15.19.1)
    "export_tor.entwurf_sperrt": {"bereich": "admin", "ebenen": ("firma",), "typ": ("schalter",), "vorgabe": True,
                                  "richtung": "nur_firma"},
}
assert not set(KATALOG_PFLICHTEN) & set(KATALOG)
KATALOG.update(copy.deepcopy(KATALOG_PFLICHTEN))  # Zeilen 24 bis 28 der Tabelle 15.1, in dieser Reihenfolge
# Aufbewahrung des Protokolls (A103; Entscheid des Orchestrators, 17.12.2026; README Abschnitt 15.1.3): Zeile 33 der Tabelle 15.1,
# Grenzen und Vorgabe wie der Block protokoll von Fassung 1 (Abschnitt 3.1). Nur die Firma setzt den Wert.
_AUF = "protokoll.aufbewahrung_tage"
KATALOG[_AUF] = {"bereich": "admin", "ebenen": ("firma",), "typ": ("ganzzahl", 0, 36500), "vorgabe": 365, "richtung": "nur_firma"}
fall_s("aufbewahrung-nutzer-abgelehnt", ["A103", "A27", "A135"],
       "ein Nutzer setzt protokoll.aufbewahrung_tage auf der Firma (nicht befugt), auf seiner Ebene (Ebene gesperrt) und im Bereich "
       "nutzer (Bereich falsch); die Vorgabe 365 bleibt",
       stand_lauf(),
       [S(U, "admin", "firma", _AUF, 0), S(U, "admin", "nutzer", _AUF, 30), S(U, "nutzer", "nutzer", _AUF, 30), SI(U)],
       [(0, code, "ebenen.nicht_befugt"), (1, code, "ebenen.ebene_gesperrt"), (2, code, "ebenen.bereich_falsch"),
        (3, feld(_AUF, "wert"), 365), (3, feld(_AUF, "herkunft"), "firma"),
        (3, feld(_AUF, "aenderbar"), False), (3, feld(_AUF, "grund"), "nur_admin")])
fall_s("aufbewahrung-gruppe-gesperrt", ["A103", "A26"],
       "protokoll.aufbewahrung_tage steht nur auf der Firma: auf einer Gruppe und auf der Ebene einer Person ebenen.ebene_gesperrt, "
       "auch für einen Admin und auch mit null",
       stand_lauf(),
       [S(ADM, "admin", "gruppe g-eins", _AUF, 30), S(ADM, "admin", "nutzer", _AUF, 30), S(ADM, "admin", "gruppe g-eins", _AUF, None)],
       [(i, code, "ebenen.ebene_gesperrt") for i in range(3)])
fall_s("aufbewahrung-admin-angenommen", ["A103", "A27", "A30"],
       "ein Admin setzt die Aufbewahrung auf 30 Tage, dann auf 0 (nichts löschen); der Nutzer sieht den neuen Wert mit Herkunft "
       "firma; mit null gilt wieder die Vorgabe 365",
       stand_lauf(),
       [S(ADM, "admin", "firma", _AUF, 30), SI(U), S(ADM, "admin", "firma", _AUF, 0), SI(ADM), S(ADM, "admin", "firma", _AUF, None),
        SI(U)],
       [(0, angenommen, True), (1, feld(_AUF, "wert"), 30), (1, feld(_AUF, "herkunft"), "firma"),
        (1, feld(_AUF, "aenderbar"), False), (2, angenommen, True), (3, feld(_AUF, "wert"), 0),
        (3, feld(_AUF, "aenderbar"), True), (3, feld(_AUF, "grund"), None), (4, angenommen, True), (5, feld(_AUF, "wert"), 365)])
fall_s("aufbewahrung-ausser-grenze", ["A103"],
       "die Aufbewahrung ausserhalb von 0 bis 36500 oder nicht als Ganzzahl: ebenen.wert_ungueltig; der Wert bleibt die Vorgabe",
       stand_lauf(),
       [S(ADM, "admin", "firma", _AUF, -1), S(ADM, "admin", "firma", _AUF, 36501), S(ADM, "admin", "firma", _AUF, "365"),
        S(ADM, "admin", "firma", _AUF, 1.5), S(ADM, "admin", "firma", _AUF, 36500), SI(U)],
       [(0, code, "ebenen.wert_ungueltig"), (1, code, "ebenen.wert_ungueltig"), (2, code, "ebenen.wert_ungueltig"),
        (3, code, "ebenen.wert_ungueltig"), (4, angenommen, True), (5, feld(_AUF, "wert"), 36500)])
# Einsicht ins Protokoll (A102, A103; Entscheid des Vertragsinhabers, 18.12.2026; README Abschnitt 15.1.4): Zeilen 34 bis 36 der
# Tabelle 15.1, Vorgaben wie Vertrag 6 Fassung 2, Abschnitt 2. Nur die Firma setzt die Werte.
_REG, _ZW, _AF = "einsicht.regel", "einsicht.zwecke", "einsicht.antrag_frist_ms"
KATALOG[_REG] = {"bereich": "admin", "ebenen": ("firma",), "typ": ("wahl", EINSICHT_REGELN), "vorgabe": "rolle-vier-augen",
                 "richtung": "nur_firma"}
KATALOG[_ZW] = {"bereich": "admin", "ebenen": ("firma",), "typ": ("zwecke",), "vorgabe": ["pruefung", "vorfall", "auskunft"],
                "richtung": "nur_firma"}
KATALOG[_AF] = {"bereich": "admin", "ebenen": ("firma",), "typ": ("ganzzahl", 1, 86400000), "vorgabe": 600000,
                "richtung": "nur_firma"}
fall_s("einsicht-nutzer-abgelehnt", ["A102", "A103", "A27"],
       "ein Nutzer setzt einsicht.regel auf der Firma (nicht befugt) und auf seiner Ebene (Ebene gesperrt); die Vorgaben bleiben",
       stand_lauf(),
       [S(U, "admin", "firma", _REG, "rolle"), S(U, "admin", "nutzer", _ZW, ["vorfall"]), SI(U)],
       [(0, code, "ebenen.nicht_befugt"), (1, code, "ebenen.ebene_gesperrt"),
        (2, feld(_REG, "wert"), "rolle-vier-augen"), (2, feld(_ZW, "wert"), ["pruefung", "vorfall", "auskunft"]),
        (2, feld(_AF, "wert"), 600000), (2, feld(_REG, "aenderbar"), False), (2, feld(_REG, "grund"), "nur_admin")])
fall_s("einsicht-gruppe-gesperrt", ["A102", "A26"],
       "die Schlüssel der Einsicht stehen nur auf der Firma: auf einer Gruppe ebenen.ebene_gesperrt, auch für einen Admin",
       stand_lauf(),
       [S(ADM, "admin", "gruppe g-eins", _REG, "niemand"), S(ADM, "admin", "gruppe g-eins", _ZW, ["vorfall"]),
        S(ADM, "admin", "gruppe g-eins", _AF, 1000)],
       [(i, code, "ebenen.ebene_gesperrt") for i in range(3)])
fall_s("einsicht-admin-angenommen", ["A102", "A103", "A27", "A134"],
       "ein Admin setzt einsicht.regel auf rolle, die Zwecke auf vorfall und die Frist auf 60000; der Nutzer sieht die Werte mit "
       "Herkunft firma; mit null gilt wieder die Vorgabe",
       stand_lauf(),
       [S(ADM, "admin", "firma", _REG, "rolle"), S(ADM, "admin", "firma", _ZW, ["vorfall"]), S(ADM, "admin", "firma", _AF, 60000),
        SI(U), S(ADM, "admin", "firma", _REG, None), SI(ADM)],
       [(0, angenommen, True), (1, angenommen, True), (2, angenommen, True), (3, feld(_REG, "wert"), "rolle"),
        (3, feld(_ZW, "wert"), ["vorfall"]), (3, feld(_AF, "wert"), 60000), (3, feld(_REG, "herkunft"), "firma"),
        (4, angenommen, True), (5, feld(_REG, "wert"), "rolle-vier-augen"), (5, feld(_REG, "aenderbar"), True),
        (5, feld(_REG, "grund"), None)])
fall_s("einsicht-ausser-grenze", ["A102", "A104"],
       "ungültige Werte der Einsicht: unbekannte Regel, leere Zwecke, Freitext als Zweck, doppelter Zweck, Frist 0 und über "
       "86400000: ebenen.wert_ungueltig; die Vorgaben bleiben",
       stand_lauf(),
       [S(ADM, "admin", "firma", _REG, "alle"), S(ADM, "admin", "firma", _ZW, []), S(ADM, "admin", "firma", _ZW, ["aus Neugier"]),
        S(ADM, "admin", "firma", _ZW, ["vorfall", "vorfall"]), S(ADM, "admin", "firma", _AF, 0),
        S(ADM, "admin", "firma", _AF, 86400001), SI(U)],
       [(i, code, "ebenen.wert_ungueltig") for i in range(6)]
       + [(6, feld(_REG, "wert"), "rolle-vier-augen"), (6, feld(_ZW, "wert"), ["pruefung", "vorfall", "auskunft"]),
          (6, feld(_AF, "wert"), 600000)])
ORTE = ("doku", "quelltext")
KENNZ_MAX, PFLEGE_MAX, TEXT_MAX, ZWECK_MAX = 256, 512, 512, 256
ARTEN_INVENTAR = ("route", "modell", "harness", "mcp")
STATUS_INVENTAR = ("aktiv", "in_pruefung", "ausser_betrieb")
DATUM = re.compile(r"^[0-9]{4}-[0-9]{2}-[0-9]{2}$")
PFLEGEFELDER = ("zweck", "verantwortlich", "status", "pruefdatum")


def ist_freitext(t, grenze):
    """1 bis grenze Byte UTF-8, kein Steuerzeichen (U+0000 bis U+001F, U+007F), mindestens ein Zeichen außer Leerzeichen."""
    return (isinstance(t, str) and 1 <= len(t.encode("utf-8")) <= grenze and not any(ord(c) < 0x20 or ord(c) == 0x7F for c in t)
            and t.strip(" ") != "")


def ist_datum(t):
    import datetime
    if not isinstance(t, str) or not DATUM.match(t):
        return False
    try:
        datetime.date.fromisoformat(t)
    except ValueError:
        return False
    return True


def name_gueltig(art, name):
    if not isinstance(name, str):
        return False
    if art == "modell":
        return bool(MODELL.fullmatch(name))
    if art == "harness":
        return name in HARNESSES
    return bool(SCHLUESSEL.fullmatch(name))


def pflichtwert_gueltig(art, wert):
    if art == "kennzeichnung":
        if not isinstance(wert, dict) or len(wert) > KENNZ_MAX:
            return False
        for kunde, x in wert.items():
            if not SCHLUESSEL.fullmatch(kunde) or not isinstance(x, dict) or set(x) != {"an", "text", "orte"}:
                return False
            if not isinstance(x["an"], bool) or not ist_freitext(x["text"], TEXT_MAX):
                return False
            o = x["orte"]
            if (not isinstance(o, list) or len(o) > len(ORTE) or any(not isinstance(y, str) or y not in ORTE for y in o)
                    or len(set(o)) != len(o) or (x["an"] and not o)):
                return False
        return True
    # pflege
    if not isinstance(wert, list) or len(wert) > PFLEGE_MAX:
        return False
    paare = set()
    for x in wert:
        if not isinstance(x, dict) or not {"art", "name"} <= set(x) or not set(x) <= {"art", "name", *PFLEGEFELDER}:
            return False
        if x["art"] not in ARTEN_INVENTAR or not name_gueltig(x["art"], x["name"]) or (x["art"], x["name"]) in paare:
            return False
        paare.add((x["art"], x["name"]))
        if "zweck" in x and not ist_freitext(x["zweck"], ZWECK_MAX):
            return False
        if "verantwortlich" in x and not (isinstance(x["verantwortlich"], str) and SCHLUESSEL.fullmatch(x["verantwortlich"])):
            return False
        if "status" in x and x["status"] not in STATUS_INVENTAR:
            return False
        if "pruefdatum" in x and not ist_datum(x["pruefdatum"]):
            return False
    return True


def kanon(obj):
    # RFC 8785 fällt für diese Daten (ASCII-Schlüssel, Ganzzahl, Texte ohne Steuerzeichen) mit sortiertem kompaktem JSON zusammen;
    # json.dumps maskiert " und \ wie RFC 8785 und schreibt Nicht-ASCII mit ensure_ascii=False roh als UTF-8.
    return json.dumps(obj, sort_keys=True, separators=(",", ":"), ensure_ascii=False)


def firmenwert(stand, schluessel):
    """(gueltig, wert) der Ebene firma oder die Vorgabe; Werte unter der Firma wirken nicht (nur_firma)."""
    e = KATALOG[schluessel]
    w = stand["werte"]["firma"]
    if schluessel not in w:
        return True, copy.deepcopy(e["vorgabe"])
    wert = w[schluessel]
    return wert is not None and wert_gueltig(e, wert, stand["klassen"], stand["gruppen"]), wert


def pflichtendatei(datei_text, stand):
    """regelebenen::pflichten::datei(datei, stand): die Pflichtendatei (RFC 8785 mit Zeilenende) und die Hinweise, oder genau ein
    Code (README 15.19.2). Ein Kunde ohne Gegenstück in kunden[] der Datei wirkt nicht und ergibt den Hinweis
    ebenen.kunde_unbekannt mit seinem Index in der byte-genau sortierten Reihenfolge der Kunden, nie mit dem Namen (Entscheid P3)."""
    leer = {"code": None, "schluessel": None, "einst": None, "pflichtendatei": None, "hinweise": []}
    werte = {}
    for s in ("optionen.ki_kennzeichnung", "optionen.entwurfsmarkierung", "export_tor.entwurf_sperrt"):
        ok, werte[s] = firmenwert(stand, s)
        if not ok:
            return dict(leer, code="ebenen.firmenwert_ungueltig", schluessel=s)
    d, einst = datei_lesen(datei_text)
    if einst is not None:
        return dict(leer, code="ebenen.datei_ungueltig", einst=einst)
    bekannt = {k["schluessel"] for k in d["kunden"]}
    kunden, hinweise = {}, []
    for i, k in enumerate(sorted(werte["optionen.ki_kennzeichnung"], key=lambda k: k.encode("utf-8"))):
        x = werte["optionen.ki_kennzeichnung"][k]
        if k not in bekannt:
            hinweise.append({"code": "ebenen.kunde_unbekannt", "index": i})
        elif x["an"]:
            kunden[k] = {"orte": sorted(x["orte"]), "text": x["text"]}
    datei = {"entwurf_sperrt": werte["export_tor.entwurf_sperrt"], "entwurfsmarkierung": werte["optionen.entwurfsmarkierung"],
             "fassung": 1, "ki_kennzeichnung": kunden}
    return dict(leer, pflichtendatei=kanon(datei) + "\n", hinweise=hinweise)


def datei_lesen(text):
    """Die Datei nach Vertrag 2 und None, oder None und der Code. Die Referenz erkennt nur Stufe 2 (kein JSON, doppelter
    Schlüssel) und Stufe 7 (Fassung unbekannt); die übrigen Stufen prüft das Crate einstellungen. Die Fälle nutzen nur diese."""
    try:
        d = streng_lesen(text)
    except ValueError:
        return None, "einst.json_ungueltig"
    if not isinstance(d, dict):
        return None, "einst.json_ungueltig"
    f = d.get("fassung")
    if ist_ganzzahl(f) and f not in (1, 2, 3):
        return None, "einst.fassung_unbekannt"
    return d, None


def streng_lesen(text):
    def paare(p):
        d = {}
        for k, v in p:
            if k in d:
                raise ValueError("doppelter Schlüssel")
            d[k] = v
        return d
    return json.loads(text, object_pairs_hook=paare)


def inventar(datei_text, stand):
    """regelebenen::inventar::inventar(datei, stand): Inventar und Export oder genau ein Code (README 15.19, Prüfreihenfolge)."""
    leer = {"code": None, "schluessel": None, "einst": None, "inventar": None, "export": None}
    ok, an = firmenwert(stand, "optionen.inventar")
    if not ok:
        return dict(leer, code="ebenen.firmenwert_ungueltig", schluessel="optionen.inventar")
    if not an:
        return dict(leer, code="ebenen.inventar_aus")
    d, einst = datei_lesen(datei_text)
    if einst is not None:
        return dict(leer, code="ebenen.datei_ungueltig", einst=einst)
    werte = {}
    for s in ("inventar.pflege", "modelle", "harnesses"):
        ok, werte[s] = firmenwert(stand, s)
        if not ok:
            return dict(leer, code="ebenen.firmenwert_ungueltig", schluessel=s)
    klassen = d["klassen"]

    def hoechste(ks):
        ks = [k for k in ks if k in klassen]
        return max(ks, key=klassen.index) if ks else None

    eintraege = {}
    for r in d["routen"]:
        eintraege[("route", r["schluessel"])] = r["klasse"]
    modelle = {}
    for r in d["routen"]:
        if "modell" in r:
            modelle.setdefault(r["modell"], []).append(r["klasse"])
    for k, liste in werte["modelle"].items():
        for m in liste:
            modelle.setdefault(m, []).append(k)
    for m, ks in modelle.items():
        eintraege[("modell", m)] = hoechste(ks)
    harness = {h: [] for h in d.get("harness", {})}
    for k, liste in werte["harnesses"].items():
        for h in liste:
            harness.setdefault(h, []).append(k)
    for h, ks in harness.items():
        eintraege[("harness", h)] = hoechste(ks)
    for s in d.get("mcp", {}):
        eintraege[("mcp", s)] = None  # Vertrag 2 kennt keine Klasse je MCP-Server (README 15.19, Entscheid P4)
    pflege = {(x["art"], x["name"]): x for x in werte["inventar.pflege"]}
    liste = []
    for (art, name) in sorted(eintraege, key=lambda p: (ARTEN_INVENTAR.index(p[0]), p[1].encode("utf-8"))):
        p = pflege.get((art, name), {})
        liste.append({"art": art, "name": name, "klasse": eintraege[(art, name)], **{f: p.get(f) for f in PFLEGEFELDER}})
    text = kanon({"eintraege": liste, "fassung": 1}) + "\n"
    export = "".join(kanon(x) + "\n" for x in liste)
    return dict(leer, inventar=text, export=export)


FAELLE_AUS = []


def fall_pi(name, teil, anforderungen, beschreibung, kern, hinweise=(), **felder):
    FAELLE_AUS.append({"name": name, "teil": teil, "anforderungen": anforderungen, "beschreibung": beschreibung, **felder,
                       "_kern": kern, "_hinweise": list(hinweise)})


_T = "Wurde unter Verwendung von KI erstellt."
_T2 = "Erstellt mit KI-Unterstützung, geprüft von \"Team Nord\"."
_KZ = {"k-l": {"an": True, "text": _T2, "orte": ["doku"]},
       "k-k": {"an": True, "text": _T, "orte": ["quelltext", "doku"]},
       "k-m": {"an": False, "text": _T, "orte": []}}
_OPT, _ENT, _INV, _PFL = "optionen.ki_kennzeichnung", "optionen.entwurfsmarkierung", "optionen.inventar", "inventar.pflege"
_SPE = "export_tor.entwurf_sperrt"


def pd(entwurf, kunden, sperrt=True):
    return kanon({"entwurf_sperrt": sperrt, "entwurfsmarkierung": entwurf, "fassung": 1, "ki_kennzeichnung": kunden}) + "\n"


# Inventar (A94). Die Datei ist die von Vertrag 2, Fall faelle/gueltig-inventar-a94 (pruefen.py vergleicht beide).
_ROUTE_C, _ROUTE_L = "cloud-beispiel", "lokal-beispiel"
DATEI_A94 = {
    "fassung": 2, "klassen": ["oeffentlich", "intern", "kundendaten"], "vorgabestufe": "kundendaten",
    "routen": [{"schluessel": _ROUTE_C, "art": "cloud", "klasse": "intern", "modell": "gpt-6-luna",
                "netzziele": [{"host": "api.cloud.example", "port": 443, "zugriff": "verbinden"}]},
               {"schluessel": _ROUTE_L, "art": "lokal", "klasse": "kundendaten", "ziel": "http://127.0.0.1:11434/v1",
                "modell": "qwen3:8b", "netzziele": []}],
    "kunden": [{"schluessel": "k-beispiel", "erlaubt": [_ROUTE_L], "verboten": []}],
    "kundendaten_an_cloud": {"vorgabe": "nie", "freigaben": []},
    "harness": {"copilot": {"werkzeuge_ohne_rueckfrage": []}},
    "mcp": {"tickets": {"lesen": ["get"], "schreiben": ["update"]}},
}
TEXT_A94 = json.dumps(DATEI_A94, ensure_ascii=False, indent=1) + "\n"
PFLEGE_A94 = [
    {"art": "route", "name": _ROUTE_C, "zweck": "Copilot für interne Arbeit", "verantwortlich": "it-betrieb", "status": "aktiv",
     "pruefdatum": "2026-11-30"},
    {"art": "modell", "name": "qwen3:8b", "zweck": "lokales Modell für Kundendaten"},
    {"art": "mcp", "name": "tickets", "status": "in_pruefung"},
    {"art": "route", "name": "alt-route", "zweck": "steht nicht in der Konfiguration", "status": "ausser_betrieb"},
]
STAND_A94 = {_PFL: PFLEGE_A94, "harnesses": {"intern": ["copilot"]}}


def ein(art, name, klasse, **p):
    return {"art": art, "name": name, "klasse": klasse, **{f: p.get(f) for f in PFLEGEFELDER}}


def anzahl(e):
    if e["inventar"] is None:
        return e["code"]
    liste = json.loads(e["inventar"])["eintraege"]
    return [len(liste), sorted({len(set(x) - {"art", "name"}) for x in liste}), len(e["export"].splitlines())]


def eintraege(e):
    return json.loads(e["inventar"])["eintraege"] if e["inventar"] is not None else e["code"]


# Eine Datei, die Vertrag 2 nur wegen der Fassung ablehnt: der Text des Falls fassung-4 dort (Form der Fassung 1). Eine Datei der
# Fassung 2 mit fassung 4 scheitert im Crate schon an Stufe 3 (einst.schluessel_unbekannt), die datei_lesen hier nicht kennt.
TEXT_FASSUNG_4 = json.loads((HIER.parent / "einstellungen" / "faelle" / "fassung-4.json").read_text(encoding="utf-8"))["text"]
DATEI_PFL = dict(DATEI_A94, kunden=DATEI_A94["kunden"] + [{"schluessel": k} for k in ("k-k", "k-l", "k-m")])
TEXT_PFL = json.dumps(DATEI_PFL, ensure_ascii=False, indent=1) + "\n"
# Pflichtendatei (A77, A78)
fall_pi("pflichten-vorgabe-aus", "pflichten", ["A77", "A78", "A30"],
       "keine Ebene trägt einen Wert: Kennzeichnung für keinen Kunden, keine Entwurfsmarkierung",
       pd(False, {}), datei=TEXT_PFL, stand=stand_lauf())
fall_pi("pflichten-kennzeichnung-an", "pflichten", ["A77"],
       "Kunde k-k an mit Text T und beiden Orten, Kunde k-l an mit Text T2 nur doku, Kunde k-m aus: nur k-k und k-l stehen in der "
       "Datei, Orte sortiert, Text unverändert (Umlaut roh, Anführungszeichen maskiert)",
       pd(False, {"k-k": {"orte": ["doku", "quelltext"], "text": _T}, "k-l": {"orte": ["doku"], "text": _T2}}),
       datei=TEXT_PFL, stand=stand_lauf(firma={_OPT: _KZ}))
fall_pi("pflichten-kennzeichnung-alle-aus", "pflichten", ["A77"],
       "Texte je Kunde stehen, jeder Kunde ist aus: keine Kennzeichnung",
       pd(False, {}), datei=TEXT_PFL, stand=stand_lauf(firma={_OPT: {k: dict(v, an=False) for k, v in _KZ.items()}}))
fall_pi("pflichten-entwurf-an", "pflichten", ["A78"],
       "Firma schaltet die Entwurfsmarkierung an", pd(True, {}), datei=TEXT_PFL, stand=stand_lauf(firma={_ENT: True}))
fall_pi("pflichten-nur-firma", "pflichten", ["A77", "A78", "A26"],
       "Werte auf Gruppe und Nutzer wirken nicht, auch keine ungültigen; es zählt nur die Firma",
       pd(False, {}), datei=TEXT_PFL, stand=stand_lauf(gruppen={"g-eins": {_OPT: _KZ, _ENT: True, _SPE: False}},
                                                      nutzer={U: {_ENT: "ja", _OPT: "x", _SPE: False}}))
fall_pi("pflichten-option-ungueltig", "pflichten", ["A77"],
       "optionen.ki_kennzeichnung der Firma ist true statt eines Objekts: ebenen.firmenwert_ungueltig, keine Datei",
       "ebenen.firmenwert_ungueltig", datei=TEXT_PFL, stand=stand_lauf(firma={_OPT: True}))
fall_pi("pflichten-text-leer", "pflichten", ["A77"],
       "ein Kunde mit leerem Pflichttext: ebenen.firmenwert_ungueltig, auch wenn er aus ist",
       "ebenen.firmenwert_ungueltig", datei=TEXT_PFL, stand=stand_lauf(firma={_OPT: {"k-k": {"an": False, "text": "", "orte": []}}}))
fall_pi("pflichten-kunde-unbekannt", "pflichten", ["A77"],
       "Kunde k-x steht nicht in kunden[] der Datei: sein Eintrag wirkt nicht, die übrigen Kunden bleiben; Hinweis "
       "ebenen.kunde_unbekannt mit dem Index 2 (Reihenfolge k-k, k-l, k-x), nie mit dem Namen (Entscheid P3)",
       pd(False, {"k-k": {"orte": ["doku", "quelltext"], "text": _T}}),
       datei=TEXT_PFL, stand=stand_lauf(firma={_OPT: {"k-x": dict(_KZ["k-k"]), "k-k": _KZ["k-k"], "k-l": dict(_KZ["k-l"], an=False)}}),
       hinweise=[{"code": "ebenen.kunde_unbekannt", "index": 2}])
fall_pi("pflichten-kunde-unbekannt-aus", "pflichten", ["A77"],
       "ein unbekannter Kunde mit an false gibt ebenfalls den Hinweis; die Datei bleibt gültig",
       pd(True, {}), datei=TEXT_PFL, stand=stand_lauf(firma={_OPT: {"a-zuerst": dict(_KZ["k-m"])}, _ENT: True}),
       hinweise=[{"code": "ebenen.kunde_unbekannt", "index": 0}])
fall_pi("pflichten-datei-ungueltig", "pflichten", ["A77"],
       "die Einstellungsdatei hat eine unbekannte Fassung (Text des Falls fassung-4 von Vertrag 2): ebenen.datei_ungueltig, keine "
       "Pflichtendatei (fail closed)",
       "ebenen.datei_ungueltig", datei=TEXT_FASSUNG_4, stand=stand_lauf(firma={_OPT: _KZ}))
fall_pi("pflichten-entwurf-sperrt-aus", "pflichten", ["A78", "A27"],
       "die Firma schaltet die Sperre des Export-Tors für nicht abgenommene Entwürfe ab: entwurf_sperrt false; Vorgabe ist true",
       pd(True, {}, sperrt=False), datei=TEXT_PFL, stand=stand_lauf(firma={_ENT: True, _SPE: False}))
fall_pi("pflichten-entwurf-sperrt-ungueltig", "pflichten", ["A78"],
       "export_tor.entwurf_sperrt der Firma ist ein Text: ebenen.firmenwert_ungueltig, keine Datei (fail closed)",
       "ebenen.firmenwert_ungueltig", datei=TEXT_PFL, stand=stand_lauf(firma={_SPE: "aus"}))
fall_pi("pflichten-entwurf-null", "pflichten", ["A78"],
       "optionen.entwurfsmarkierung der Firma ist null: ebenen.firmenwert_ungueltig", "ebenen.firmenwert_ungueltig",
       datei=TEXT_PFL, stand=stand_lauf(firma={_ENT: None}))


_A94_SOLL = [ein("route", _ROUTE_C, "intern", zweck="Copilot für interne Arbeit", verantwortlich="it-betrieb", status="aktiv",
                 pruefdatum="2026-11-30"),
             ein("route", _ROUTE_L, "kundendaten"),
             ein("modell", "gpt-6-luna", "intern"),
             ein("modell", "qwen3:8b", "kundendaten", zweck="lokales Modell für Kundendaten"),
             ein("harness", "copilot", "intern"),
             ein("mcp", "tickets", None, status="in_pruefung")]
fall_pi("inventar-a94-teils-gepflegt", "inventar", ["A94"],
       "Ausgangslage von A94: 2 Routen, 2 Modelle, 1 Harness, 1 MCP-Server, Felder teils gepflegt; sechs Einträge, jeder genau "
       "einmal, mit fünf Feldern; die Klasse aus der Konfiguration; der Pflegeeintrag alt-route ohne Gegenstück erscheint nicht; "
       "der Export hat dieselben sechs Zeilen",
       [(lambda e: e["code"], None), (anzahl, [6, [5], 6]), (eintraege, _A94_SOLL)],
       stand=stand_lauf(firma=STAND_A94), datei=TEXT_A94)
fall_pi("inventar-ungepflegt", "inventar", ["A94"],
       "kein Pflegefeld gesetzt: dieselben sechs Einträge, Zweck, Verantwortlicher, Status und Prüfdatum null; leere Felder sperren "
       "nichts, es gibt keinen Code",
       [(lambda e: e["code"], None), (anzahl, [6, [5], 6]),
        (lambda e: sorted({x[f] for x in eintraege(e) for f in PFLEGEFELDER}, key=str), [None])],
       stand=stand_lauf(firma={"harnesses": {"intern": ["copilot"]}}), datei=TEXT_A94)
fall_pi("inventar-aus", "inventar", ["A94", "A30"],
       "die Firma schaltet das Inventar aus: der Befehl meldet ebenen.inventar_aus, kein Inventar und kein Export",
       [(lambda e: e["code"], "ebenen.inventar_aus"), (lambda e: [e["inventar"], e["export"]], [None, None])],
       stand=stand_lauf(firma={_INV: False, _PFL: PFLEGE_A94}), datei=TEXT_A94)
fall_pi("inventar-aus-vor-datei", "inventar", ["A94"],
       "aus geht vor einer ungültigen Datei: ebenen.inventar_aus",
       [(lambda e: e["code"], "ebenen.inventar_aus")], stand=stand_lauf(firma={_INV: False}), datei="{")
fall_pi("inventar-nur-firma", "inventar", ["A94", "A26"],
       "aus auf Gruppe und Nutzer und Pflegeeinträge dort wirken nicht; es zählt nur die Firma (nur_firma)",
       [(lambda e: e["code"], None), (anzahl, [6, [5], 6]),
        (lambda e: sorted({x[f] for x in eintraege(e) for f in PFLEGEFELDER}, key=str), [None])],
       stand=stand_lauf(firma={"harnesses": {"intern": ["copilot"]}}, gruppen={"g-eins": {_INV: False, _PFL: PFLEGE_A94}},
                        nutzer={U: {_INV: False}}), datei=TEXT_A94)
fall_pi("inventar-klasse-hoechste", "inventar", ["A94"],
       "Klasse eines Modells: die höchste aus den Routen mit diesem Modell und den Listen von modelle; ein Modell nur aus modelle "
       "kommt dazu; ein Harness ohne Eintrag in harnesses hat keine Klasse (null), ein Harness nur aus harnesses kommt dazu",
       [(lambda e: [(x["art"], x["name"], x["klasse"]) for x in eintraege(e)],
         [("route", _ROUTE_C, "intern"), ("route", _ROUTE_L, "kundendaten"), ("modell", "gpt-6-luna", "kundendaten"),
          ("modell", "m-a", "oeffentlich"), ("modell", "qwen3:8b", "kundendaten"), ("harness", "copilot", None),
          ("harness", "pi", "kundendaten"), ("mcp", "tickets", None)])],
       stand=stand_lauf(firma={"modelle": {"oeffentlich": ["m-a"], "kundendaten": ["gpt-6-luna"]},
                               "harnesses": {"kundendaten": ["pi"]}}), datei=TEXT_A94)
_F1 = {k: v for k, v in DATEI_A94.items() if k not in ("harness", "mcp")}
_F1 = dict(_F1, fassung=1, routen=[{k: v for k, v in r.items() if k in ("schluessel", "art", "klasse")} for r in DATEI_A94["routen"]])
fall_pi("inventar-fassung-1", "inventar", ["A94"],
       "eine Datei der Fassung 1 trägt nur Routen: zwei Einträge; die Prüfung von Vertrag 2 gilt wie in jeder Fassung",
       [(anzahl, [2, [5], 2])], stand=stand_lauf(), datei=json.dumps(_F1, ensure_ascii=False, indent=1) + "\n")
fall_pi("inventar-datei-ungueltig", "inventar", ["A94"],
       "die Datei ist kein JSON: ebenen.datei_ungueltig mit dem Code von Vertrag 2",
       [(lambda e: [e["code"], e["einst"]], ["ebenen.datei_ungueltig", "einst.json_ungueltig"])], stand=stand_lauf(), datei="{")
fall_pi("inventar-datei-fassung-4", "inventar", ["A94"],
       "gültiges JSON, das Vertrag 2 ablehnt (Fassung 4): die Datei ist für das Inventar unlesbar, ebenen.datei_ungueltig mit "
       "einst.fassung_unbekannt, kein leeres Inventar (Antwort zu P5)",
       [(lambda e: [e["code"], e["einst"], e["inventar"], e["export"]],
         ["ebenen.datei_ungueltig", "einst.fassung_unbekannt", None, None])],
       stand=stand_lauf(firma={_PFL: PFLEGE_A94}), datei=TEXT_FASSUNG_4)
fall_pi("inventar-pflege-firmenwert-ungueltig", "inventar", ["A94"],
       "ein Pflegeeintrag mit einem Status außerhalb der Liste: ebenen.firmenwert_ungueltig mit dem Schlüssel inventar.pflege",
       [(lambda e: [e["code"], e["schluessel"]], ["ebenen.firmenwert_ungueltig", _PFL])],
       stand=stand_lauf(firma={_PFL: [{"art": "route", "name": _ROUTE_C, "status": "gesperrt"}]}), datei=TEXT_A94)
fall_pi("inventar-option-ungueltig", "inventar", ["A94"],
       "optionen.inventar der Firma ist eine Zahl: ebenen.firmenwert_ungueltig vor allem anderen",
       [(lambda e: [e["code"], e["schluessel"]], ["ebenen.firmenwert_ungueltig", _INV])],
       stand=stand_lauf(firma={_INV: 1}), datei="{")

# setzen und sicht mit den vier Schlüsseln (Abschnitte 15.4 und 15.5)
for _o, _an in ((_OPT, {"k-k": {"an": True, "text": _T, "orte": ["doku"]}}), (_ENT, True)):
    _kurz = _o.split(".", 1)[1].replace("_", "-")
    _aus = {} if _o == _OPT else False
    fall_pi(f"option-{_kurz}-nutzer-abgelehnt", "setzen", ["A30", "A26", "A77" if _o == _OPT else "A78"],
           f"ein Nutzer schaltet {_o} auf der Firmenebene an (nicht befugt) und auf seiner Ebene an (Ebene gesperrt); der Wert "
           "bleibt aus", [(0, code, "ebenen.nicht_befugt"), (1, code, "ebenen.ebene_gesperrt"), (2, feld(_o, "wert"), _aus),
                          (2, feld(_o, "herkunft"), "firma"), (2, feld(_o, "aenderbar"), False), (2, feld(_o, "grund"), "nur_admin")],
           stand=stand_lauf(), schritte=[S(U, "admin", "firma", _o, _an), S(U, "admin", "nutzer", _o, _an), SI(U)])
    fall_pi(f"option-{_kurz}-admin-angenommen", "setzen", ["A30", "A27", "A77" if _o == _OPT else "A78"],
           f"ein Admin schaltet {_o} für die Firma an; der Nutzer sieht an mit Herkunft firma und darf ihn nicht ändern; eine Gruppe "
           "darf ihn nicht tragen",
           [(0, angenommen, True), (1, feld(_o, "wert"), _an), (1, feld(_o, "herkunft"), "firma"), (1, feld(_o, "aenderbar"), False),
            (1, feld(_o, "grund"), "nur_admin"), (2, code, "ebenen.ebene_gesperrt"), (3, angenommen, True),
            (4, feld(_o, "wert"), _aus)],
           stand=stand_lauf(), schritte=[S(ADM, "admin", "firma", _o, _an), SI(U), S(ADM, "admin", "gruppe g-eins", _o, _aus),
                                         S(ADM, "admin", "firma", _o, _aus), SI(U)])
fall_pi("option-inventar-vorgabe-an", "setzen", ["A94", "A30"],
       "ohne Wert ist das Inventar an (Vorgabe an); ein Nutzer schaltet es auf der Firmenebene aus (nicht befugt) und auf seiner "
       "Ebene aus (Ebene gesperrt); der Wert bleibt an",
       [(0, feld(_INV, "wert"), True), (0, feld(_INV, "herkunft"), "firma"), (0, feld(_INV, "grund"), "nur_admin"),
        (1, code, "ebenen.nicht_befugt"), (2, code, "ebenen.ebene_gesperrt"), (3, feld(_INV, "wert"), True)],
       stand=stand_lauf(), schritte=[SI(U), S(U, "admin", "firma", _INV, False), S(U, "admin", "nutzer", _INV, False), SI(U)])
fall_pi("option-inventar-admin-aus", "setzen", ["A94", "A30", "A27"],
       "ein Admin schaltet das Inventar für die Firma aus; null nimmt den Wert zurück, dann gilt wieder die Vorgabe an",
       [(0, angenommen, True), (1, feld(_INV, "wert"), False), (2, angenommen, True), (3, feld(_INV, "wert"), True),
        (4, code, "ebenen.wert_ungueltig")],
       stand=stand_lauf(), schritte=[S(ADM, "admin", "firma", _INV, False), SI(U), S(ADM, "admin", "firma", _INV, None), SI(U),
                                     S(ADM, "admin", "firma", _INV, "aus")])
fall_pi("export-tor-entwurf-sperrt-vorgabe-an", "setzen", ["A78", "A26"],
       "ohne Wert sperrt ein nicht abgenommener Entwurf (Vorgabe an); ein Admin schaltet auf der Gruppe und auf seiner Ebene ab, ein "
       "Nutzer auf seiner Ebene (Ebene gesperrt) und auf der Firma (nicht befugt); der Wert bleibt an",
       [(0, feld(_SPE, "wert"), True), (0, feld(_SPE, "herkunft"), "firma"), (0, feld(_SPE, "grund"), "nur_admin"),
        (1, code, "ebenen.ebene_gesperrt"), (2, code, "ebenen.ebene_gesperrt"), (3, code, "ebenen.ebene_gesperrt"),
        (4, code, "ebenen.nicht_befugt"), (5, feld(_SPE, "wert"), True)],
       stand=stand_lauf(), schritte=[SI(U), S(ADM, "admin", "gruppe g-eins", _SPE, False), S(ADM, "admin", "nutzer", _SPE, False),
                                     S(U, "admin", "nutzer", _SPE, False), S(U, "admin", "firma", _SPE, False), SI(U)])
fall_pi("export-tor-entwurf-sperrt-admin-aus", "setzen", ["A78", "A27"],
       "ein Admin schaltet die Sperre für die Firma ab; null nimmt den Wert zurück, dann gilt wieder an; ein Text ist ungültig",
       [(0, angenommen, True), (1, feld(_SPE, "wert"), False), (2, angenommen, True), (3, feld(_SPE, "wert"), True),
        (4, code, "ebenen.wert_ungueltig")],
       stand=stand_lauf(), schritte=[S(ADM, "admin", "firma", _SPE, False), SI(U), S(ADM, "admin", "firma", _SPE, None), SI(U),
                                     S(ADM, "admin", "firma", _SPE, "aus")])
# Firmenvorgabe (15.12.6): die fünf Schlüssel stehen in werte wie jeder Schlüssel mit Bereich admin auf der Ebene firma (15.19.1)
fall_v("vorgabe-werte-pflichten", ["A77", "A78", "A94", "A27"],
       "die fünf Schlüssel der Betreiberpflichten in werte: gültig, sie stehen danach in werte.firma (Abschnitt 15.19.1)",
       {_OPT: {"k-k": _KZ["k-k"]}, _ENT: True, _SPE: False, _INV: False,
        _PFL: [{"art": "route", "name": "cloud-beispiel", "status": "aktiv", "verantwortlich": "it-betrieb"}]}, None)
fall_v("vorgabe-werte-pflichten-ungueltig", ["A78", "A27"],
       "export_tor.entwurf_sperrt als Text: Ladefehler, es entsteht kein Tor (fail closed)", {_SPE: "aus"}, LADEFEHLER)
fall_pi("ki-kennzeichnung-kunden-angenommen", "setzen", ["A77", "A27"],
       "ein Admin trägt drei Kunden ein, zwei an, einer aus mit leerer Ortsliste; der Nutzer sieht den Wert und darf ihn nicht ändern",
       [(0, angenommen, True), (1, feld(_OPT, "wert"), _KZ), (1, feld(_OPT, "grund"), "nur_admin"),
        (2, code, "ebenen.nicht_befugt")],
       stand=stand_lauf(), schritte=[S(ADM, "admin", "firma", _OPT, _KZ), SI(U), S(U, "admin", "firma", _OPT, {})])
_E = {"an": True, "text": _T, "orte": ["quelltext"]}
_KZ_SCHLECHT = [
    {"k-k": dict(_E, text="")},
    {"k-k": dict(_E, text="   ")},
    {"k-k": dict(_E, text="a\nb")},
    {"k-k": dict(_E, text="x" * 513)},
    {"k-k": dict(_E, orte=[])},
    {"k-k": dict(_E, orte=["tests"])},
    {"k-k": dict(_E, orte=["quelltext", "quelltext"])},
    {"k-k": dict(_E, orte=["dokumentation"])},
    {"K-K": dict(_E)},
    {"k-k": {"an": True, "text": _T}},
    {"k-k": dict(_E, an="ja")},
    {"k-k": dict(_E, pruefen=True)},
    [dict(_E, kunde="k-k")],
    True,
]
fall_pi("ki-kennzeichnung-ungueltig", "setzen", ["A77"],
       "ungültige Werte: leerer Text, nur Leerzeichen, Steuerzeichen, 513 Byte, keine Orte bei an, unbekannter Ort, Ort doppelt, "
       "Ort in alter Schreibweise, Kunde ohne Kennungsform, orte fehlt, an kein Wahrheitswert, fremdes Feld, Liste statt Objekt, "
       "Wahrheitswert statt Objekt; je ebenen.wert_ungueltig; die Grenze 512 Byte mit Umlauten und ein Kunde aus ohne Orte sind gültig",
       [(i, code, "ebenen.wert_ungueltig") for i in range(len(_KZ_SCHLECHT))] + [(len(_KZ_SCHLECHT), angenommen, True)],
       stand=stand_lauf(), schritte=[S(ADM, "admin", "firma", _OPT, w) for w in _KZ_SCHLECHT]
       + [S(ADM, "admin", "firma", _OPT, {"k-k": dict(_E, text="ü" * 256), "k-l": {"an": False, "text": _T2, "orte": []}})])
fall_pi("inventar-pflege-admin-angenommen", "setzen", ["A94", "A27"],
       "ein Admin setzt die Pflegefelder teilweise, auch für einen Namen ohne Gegenstück in der Konfiguration; der Nutzer sieht "
       "sie und darf sie nicht ändern",
       [(0, angenommen, True), (1, feld(_PFL, "wert"), PFLEGE_A94), (1, feld(_PFL, "aenderbar"), False),
        (2, code, "ebenen.ebene_gesperrt")],
       stand=stand_lauf(), schritte=[S(ADM, "admin", "firma", _PFL, PFLEGE_A94), SI(U), S(U, "admin", "nutzer", _PFL, [])])
_PF_SCHLECHT = [
    [{"art": "route", "name": _ROUTE_C, "status": "gesperrt"}],
    [{"art": "route", "name": _ROUTE_C, "pruefdatum": "2026-02-30"}],
    [{"art": "route", "name": _ROUTE_C, "pruefdatum": "30.11.2026"}],
    [{"art": "route", "name": _ROUTE_C, "zweck": ""}],
    [{"art": "route", "name": _ROUTE_C, "zweck": None}],
    [{"art": "route", "name": _ROUTE_C, "verantwortlich": "Max Muster"}],
    [{"art": "route", "name": _ROUTE_C}, {"art": "route", "name": _ROUTE_C, "status": "aktiv"}],
    [{"art": "harness", "name": "aider"}],
    [{"art": "modell", "name": "kein modell"}],
    [{"art": "gateway", "name": "x"}],
    [{"art": "route", "name": _ROUTE_C, "klasse": "intern"}],
    [{"name": _ROUTE_C}],
]
fall_pi("inventar-pflege-ungueltig", "setzen", ["A94"],
       "ungültige Pflegewerte: Status außerhalb der Liste, Datum ohne Kalendertag, Datum in anderer Form, leerer Zweck, null als "
       "Zweck (ein leeres Feld fehlt), Verantwortlicher ohne Kennungsform, Doppel, unbekannter Harness, Modellname mit Leerzeichen, "
       "unbekannte Art, klasse als Pflegefeld (die Klasse kommt aus der Konfiguration), art fehlt; je ebenen.wert_ungueltig",
       [(i, code, "ebenen.wert_ungueltig") for i in range(len(_PF_SCHLECHT))],
       stand=stand_lauf(), schritte=[S(ADM, "admin", "firma", _PFL, w) for w in _PF_SCHLECHT])
fall_pi("sicht-pflichten-vorgabe", "setzen", ["A30", "A77", "A78", "A94"],
       "die Sicht eines Nutzers nennt die vier Schlüssel mit ihrer Vorgabe: Kennzeichnung leer (aus für jeden Kunden), "
       "Entwurfsmarkierung aus, Inventar an, Pflege leer, Sperre des Export-Tors an; jeder mit Grund nur_admin",
       [(0, lambda e: {s: (e["einstellungen"][s]["wert"], e["einstellungen"][s]["grund"]) for s in KATALOG_PFLICHTEN},
         {_OPT: ({}, "nur_admin"), _ENT: (False, "nur_admin"), _INV: (True, "nur_admin"),
          _PFL: ([], "nur_admin"), _SPE: (True, "nur_admin")})],
       stand=stand_lauf(), schritte=[SI(U)])


def bauen_pflichten():
    fehler, ausgabe = [], []
    namen = [f["name"] for f in FAELLE_AUS]
    fehler += [f"{n}: Name doppelt" for n in sorted({n for n in namen if namen.count(n) > 1})]
    if True:
        for f in FAELLE_AUS:
            if f["teil"] == "setzen":
                erg = ausfuehren_setzen(f)
                for i, prob, soll in f["_kern"]:
                    try:
                        ist = prob(erg["schritte"][i])
                    except (KeyError, TypeError, IndexError) as e:
                        ist = f"<{type(e).__name__}: {e}>"
                    if ist != soll:
                        fehler.append(f"{f['name']} Schritt {i}: Referenz {ist!r}, Tabelle {soll!r}")
            elif f["teil"] == "pflichten":
                erg = pflichtendatei(f["datei"], f["stand"])
                ist = erg["pflichtendatei"] if erg["code"] is None else erg["code"]
                if ist != f["_kern"] or erg["hinweise"] != f["_hinweise"]:
                    fehler.append(f"{f['name']}: Referenz {ist!r} {erg['hinweise']!r}, Tabelle {f['_kern']!r} {f['_hinweise']!r}")
            else:
                erg = inventar(f["datei"], f["stand"])
                for prob, soll in f["_kern"]:
                    ist = prob(erg)
                    if ist != soll:
                        fehler.append(f"{f['name']}: Referenz {ist!r}, Tabelle {soll!r}")
            ausgabe.append((f["name"], {k: v for k, v in f.items() if not k.startswith("_")}, erg))
    return fehler, ausgabe


# --- Preis je Route und Modell (A85; README Abschnitt 15.16) ---------------------------------------------------------------
# Referenz von regelebenen::kosten::preis. Die Fälle stehen in faelle-kosten/ und erwartet-kosten/. Die Ausgabe ist die Bytefolge, die
# „Lauf starten“ (Vertrag 1) je Aufruf an den Modellweg reicht (Abstimmung mit dem Vertrag modellweg, 04.12.2026): RFC 8785 ohne Zeilenende.


def preis(stand, route, modell):
    """Code oder None und der Text des Preises oder None."""
    firma = stand["werte"]["firma"]
    for k in (_KM, _KP):
        if k in firma and not wert_gueltig(KATALOG[k], firma[k], stand["klassen"], stand["gruppen"]):
            return {"code": "ebenen.wert_ungueltig", "preis": None}
    if firma.get(_KM, True) is False:
        return {"code": None, "preis": None}
    p = firma.get(_KP, {})
    eintrag = next((m for m in p.get("routen", {}).get(route, []) if m["modell"] == modell), None)
    if eintrag is None:
        return {"code": None, "preis": None}
    # RFC 8785 fällt für diese Daten (ASCII-Schlüssel und -Text, Ganzzahlen) mit sortiertem kompaktem JSON zusammen.
    text = json.dumps({"waehrung": p["waehrung"], "einheit": p["einheit"], "preis_ein": eintrag["preis_ein"],
                       "preis_aus": eintrag["preis_aus"]}, sort_keys=True, separators=(",", ":"), ensure_ascii=False)
    return {"code": None, "preis": text}


FAELLE_KOSTEN = []


def fall_k(name, anforderungen, beschreibung, stand, route, modell, soll):
    FAELLE_KOSTEN.append({"name": name, "anforderungen": anforderungen, "beschreibung": beschreibung, "stand": stand,
                          "route": route, "modell": modell, "_soll": soll})


_MIT_PREIS = stand_lauf(firma={_KP: PREISE})
fall_k("kosten-treffer", ["A85"],
       "Route und Modell stehen in kosten.preise: genau die vier Felder nach Q2, RFC 8785 ohne Zeilenende",
       _MIT_PREIS, "cloud-a", "cloud-a/modell-a", '{"einheit":9,"preis_aus":15000,"preis_ein":3000,"waehrung":"EUR"}')
fall_k("kosten-treffer-zweites-modell", ["A85"],
       "das zweite Modell derselben Route", _MIT_PREIS, "cloud-a", "cloud-a/modell-b",
       '{"einheit":9,"preis_aus":2,"preis_ein":1,"waehrung":"EUR"}')
fall_k("kosten-preise-null", ["A85"],
       "Preise 0 (eine lokale Route) sind ein Preis mit 0, nicht kein Preis", _MIT_PREIS, "lokal", "lokal/modell-a",
       '{"einheit":9,"preis_aus":0,"preis_ein":0,"waehrung":"EUR"}')
fall_k("kosten-modell-fehlt", ["A85"],
       "die Route ist bekannt, das Modell steht nicht in ihrer Liste: kein Preis (das Modell einer anderen Route zählt nicht)",
       _MIT_PREIS, "cloud-a", "lokal/modell-a", None)
fall_k("kosten-route-unbekannt", ["A85"],
       "die Route steht nicht in kosten.preise: kein Preis; die Ebene firma prüft keinen Bezug (Q4)",
       _MIT_PREIS, "cloud-b", "cloud-a/modell-a", None)
fall_k("kosten-mitschreiben-aus", ["A85"],
       "kosten.mitschreiben ist false: kein Preis, auch bei einem Treffer",
       stand_lauf(firma={_KP: PREISE, _KM: False}), "cloud-a", "cloud-a/modell-a", None)
fall_k("kosten-vorgabe", ["A85"],
       "nichts gesetzt: kosten.preise ist {} (kein Preis), kosten.mitschreiben ist true", stand_lauf(), "cloud-a", "cloud-a/modell-a",
       None)
fall_k("kosten-nur-firma", ["A85"],
       "Werte auf einer Gruppe und der Person zählen nicht, auch keine ungültigen; es gilt allein die Firma",
       stand_lauf(firma={_KP: PREISE}, gruppen={"g-eins": {_KM: False, _KP: "x"}}, nutzer={U: {_KM: "aus"}}),
       "cloud-a", "cloud-a/modell-a", '{"einheit":9,"preis_aus":15000,"preis_ein":3000,"waehrung":"EUR"}')
fall_k("kosten-wert-ungueltig", ["A85"],
       "kosten.preise der Firma hat einheit 10: ebenen.wert_ungueltig, kein Preis",
       stand_lauf(firma={_KP: pr(einheit=10)}), "cloud-a", "cloud-a/modell-a", "ebenen.wert_ungueltig")
fall_k("kosten-wert-ungueltig-schalter-aus", ["A85"],
       "kosten.mitschreiben ist false, kosten.preise ungültig: der Fehler zählt auch bei ausgeschaltetem Schalter",
       stand_lauf(firma={_KP: [], _KM: False}), "cloud-a", "cloud-a/modell-a", "ebenen.wert_ungueltig")
fall_k("kosten-wert-null", ["A85"],
       "kosten.mitschreiben der Firma ist null: ebenen.wert_ungueltig (setzen speichert nie null)",
       stand_lauf(firma={_KM: None}), "cloud-a", "cloud-a/modell-a", "ebenen.wert_ungueltig")


def bauen_kosten():
    fehler, ausgabe = [], []
    for f in FAELLE_KOSTEN:
        erg = preis(f["stand"], f["route"], f["modell"])
        ist = erg["preis"] if erg["code"] is None else erg["code"]
        if ist != f["_soll"]:
            fehler.append(f"{f['name']}: Referenz {ist!r}, Tabelle {f['_soll']!r}")
        ausgabe.append((f["name"], {k: v for k, v in f.items() if not k.startswith("_")}, erg))
    return fehler, ausgabe


# --- Datenklassen je Anbieter und Modell (A194; Entscheid zu A194, 04.12.2026; README Abschnitt 15.20) ------------
# Referenz von zusammen() für modellklassen, der Prüfung auf Lockerung und von regelebenen::modellklassen::wirksam. Ein Paar ist
# (anbieter, modell); modell None ist der Eintrag des Anbieters. Die sichere Vorgabe setzt das Datentor, nicht diese Referenz.


def mk_firma(wert, klassen):
    return {(a, m): {"klassen": set(l), "herkunft": "firma", "sicher": False} for a, m, l in (mk_lesen(wert, klassen) or [])}


def mk_schritt(falte, neu, name, klassen):
    """Eine untere Ebene engt ein: ein Eintrag mit Modell schneidet die Auswahl, die oben für das Paar gilt (eigener Eintrag,
    sonst der des Anbieters; ohne beide wird er selbst die Auswahl und bleibt sicher). Ein Eintrag ohne Modell schneidet jedes
    Paar seines Anbieters, auch Modelle mit eigenem Eintrag oben (Entscheid zu A194); ohne Eintrag des Anbieters oben wird er dieser
    und bleibt sicher. Ein Wert außer der Form engt jedes Paar auf nichts ein."""
    eintraege = mk_lesen(neu, klassen)
    if eintraege is None:
        for a in falte.values():
            if a["klassen"]:
                a["klassen"], a["herkunft"] = set(), name
        return
    for anb, mod, l in eintraege:
        if mod is None:
            continue
        oben = falte.get((anb, mod), falte.get((anb, None)))
        if oben is None:
            falte[(anb, mod)] = {"klassen": set(l), "herkunft": name, "sicher": True}
        else:
            schnitt = oben["klassen"] & set(l)
            falte[(anb, mod)] = {"klassen": schnitt, "herkunft": oben["herkunft"] if schnitt == oben["klassen"] else name,
                                 "sicher": oben["sicher"]}
    for anb, mod, l in eintraege:
        if mod is not None:
            continue
        for paar, a in falte.items():
            if paar[0] == anb and not a["klassen"] <= set(l):
                a["klassen"], a["herkunft"] = a["klassen"] & set(l), name
        falte.setdefault((anb, None), {"klassen": set(l), "herkunft": name, "sicher": True})


def mk_ordnung(paar):
    a, m = paar
    return (a.encode(), m is not None, (m or "").encode())


def mk_liste(falte, klassen):
    aus = []
    for a, m in sorted(falte, key=mk_ordnung):
        x = {"anbieter": a}
        if m is not None:
            x["modell"] = m
        x["klassen"] = [klassen[i] for i in sorted(falte[(a, m)]["klassen"])]
        aus.append(x)
    return aus


def mk_zusammen(kette, klassen):
    """Wirksamer Wert in der Form des Schlüssels und Herkunft: die tiefste Ebene, die die Liste geändert hat."""
    falte, herkunft = {}, "firma"
    for name, werte in kette:
        if "modellklassen" not in werte:
            continue
        neu = werte["modellklassen"]
        if name == "firma":
            falte = mk_firma(neu, klassen)
            continue
        vorher = {p: set(a["klassen"]) for p, a in falte.items()}
        mk_schritt(falte, neu, name, klassen)
        if {p: a["klassen"] for p, a in falte.items()} != vorher:
            herkunft = name
    return mk_liste(falte, klassen), herkunft


def mk_lockerung(oben, neu):
    """Eine Klasse, die oben für dasselbe Paar fehlt (für ein Modell ohne eigenen Eintrag oben: im Eintrag seines Anbieters).
    Ein Paar ohne Eintrag oben ist keine Lockerung; das Tor schneidet es mit seiner sicheren Vorgabe."""
    o = {(x["anbieter"], x.get("modell")): x["klassen"] for x in oben}
    for x in neu:
        paar = (x["anbieter"], x.get("modell"))
        grenze = o.get(paar, o.get((paar[0], None)) if paar[1] is not None else None)
        if grenze is not None and any(k not in grenze for k in x["klassen"]):
            return True
    return False


def mk_wirksam(stand, wer):
    """Code oder None und die Auswahl je Paar: firma, jede Gruppe, die wer nennt, und die Ebene von wer; ohne Person nur firma."""
    w = stand["werte"]
    ebenen = [("firma", w["firma"])]
    if wer is not None:
        ebenen += [(f"gruppe {g}", w["gruppen"].get(g, {})) for g, m in stand["gruppen"].items() if wer in m]
        ebenen.append(("nutzer", w["nutzer"].get(wer, {})))
    falte = {}
    for name, werte in ebenen:
        if "modellklassen" not in werte:
            continue
        neu = werte["modellklassen"]
        if neu is None or not wert_gueltig(KATALOG["modellklassen"], neu, stand["klassen"], stand["gruppen"]):
            return {"code": "ebenen.wert_ungueltig", "modellklassen": None}
        if name == "firma":
            falte = mk_firma(neu, stand["klassen"])
        else:
            mk_schritt(falte, neu, name, stand["klassen"])
    aus = []
    for x in mk_liste(falte, stand["klassen"]):
        a = falte[(x["anbieter"], x.get("modell"))]
        aus.append(dict(x, herkunft=a["herkunft"], sichere_vorgabe=a["sicher"]))
    return {"code": None, "modellklassen": aus}


FAELLE_MK = []


def fall_m(name, beschreibung, stand, wer, soll):
    FAELLE_MK.append({"name": name, "anforderungen": ["A194", "A196"], "beschreibung": beschreibung, "stand": stand, "wer": wer,
                      "_soll": soll})


def MK(anbieter, modell, *klassen):
    x = {"anbieter": anbieter}
    if modell is not None:
        x["modell"] = modell
    x["klassen"] = list(klassen)
    return x


def MW(anbieter, modell, herkunft, sicher, *klassen):
    return dict(MK(anbieter, modell, *klassen), herkunft=herkunft, sichere_vorgabe=sicher)


_O, _I, _K = "oeffentlich", "intern", "kundendaten"
fall_m("mk-kein-eintrag", "keine Ebene trägt modellklassen: die Liste ist leer, jedes Paar hat keinen Eintrag (das Tor setzt die "
       "sichere Vorgabe)", stand_lauf(), U, [])
fall_m("mk-firma-lockert",
       "die Firma gibt einem Cloud-Modell die höchste Klasse (Lockerung der sicheren Vorgabe, nur auf der Firma), ein Eintrag des "
       "Anbieters gilt für seine Modelle ohne eigenen Eintrag, eine leere Auswahl heißt: das Modell sieht nichts; sortiert nach "
       "Anbieter und Modell, der Eintrag des Anbieters zuerst, die Klassen in der Ordnung von klassen",
       stand_lauf(firma={"modellklassen": [MK("anb-b", None, _K, _O), MK("anb-a", "modell-eng", _O),
                                           MK("anb-a", None, _O, _I, _K), MK("anb-a", "modell-blind")]}),
       U,
       [MW("anb-a", None, "firma", False, _O, _I, _K), MW("anb-a", "modell-blind", "firma", False),
        MW("anb-a", "modell-eng", "firma", False, _O), MW("anb-b", None, "firma", False, _O, _K)])
fall_m("mk-gruppe-enger",
       "die Gruppe engt das Modell der Firma ein: der Schnitt gilt mit Herkunft der Gruppe; der Nutzer gibt dieselbe Auswahl noch "
       "einmal (Gleichstand, Herkunft bleibt bei der Gruppe)",
       stand_lauf(firma={"modellklassen": [MK("anb-a", "modell-a", _O, _I, _K)]},
                  gruppen={"g-eins": {"modellklassen": [MK("anb-a", "modell-a", _O, _I)]}},
                  nutzer={U: {"modellklassen": [MK("anb-a", "modell-a", _I, _O)]}}),
       U, [MW("anb-a", "modell-a", "gruppe g-eins", False, _O, _I)])
fall_m("mk-anbieter-unten-engt-modell-oben",
       "Entscheid zu A194 (04.12.2026): ein Eintrag der Gruppe ohne Modell engt alle Modelle des Anbieters ein, auch eines mit eigenem "
       "Eintrag der Firma; er wird zugleich die Vorgabe des Anbieters, sicher, weil die Firma keinen Eintrag des Anbieters hat",
       stand_lauf(firma={"modellklassen": [MK("anb-a", "modell-a", _O, _I, _K), MK("anb-b", "modell-b", _O, _I)]},
                  gruppen={"g-eins": {"modellklassen": [MK("anb-a", None, _O)]}}),
       U,
       [MW("anb-a", None, "gruppe g-eins", True, _O), MW("anb-a", "modell-a", "gruppe g-eins", False, _O),
        MW("anb-b", "modell-b", "firma", False, _O, _I)])
fall_m("mk-anbieter-unten-engt-anbieter-oben",
       "die Firma hat einen Eintrag des Anbieters und eines Modells, der Nutzer einen Eintrag des Anbieters: beide werden geschnitten, "
       "nicht sicher",
       stand_lauf(firma={"modellklassen": [MK("anb-a", None, _O, _I), MK("anb-a", "modell-a", _O, _I, _K)]},
                  nutzer={U: {"modellklassen": [MK("anb-a", None, _I, _K)]}}),
       U, [MW("anb-a", None, "nutzer", False, _I), MW("anb-a", "modell-a", "nutzer", False, _I, _K)])
fall_m("mk-modell-unten-nimmt-anbieter-oben",
       "ein Eintrag mit Modell unten, das oben keinen eigenen Eintrag hat, schneidet den Eintrag des Anbieters oben; gibt er "
       "dieselbe Auswahl, bleibt die Herkunft oben",
       stand_lauf(firma={"modellklassen": [MK("anb-a", None, _O, _I)]},
                  gruppen={"g-eins": {"modellklassen": [MK("anb-a", "modell-a", _O, _I, _K)]}},
                  nutzer={U: {"modellklassen": [MK("anb-a", "modell-b", _I)]}}),
       U,
       [MW("anb-a", None, "firma", False, _O, _I), MW("anb-a", "modell-a", "firma", False, _O, _I),
        MW("anb-a", "modell-b", "nutzer", False, _I)])
fall_m("mk-unten-ohne-eintrag-oben",
       "die Gruppe nennt ein Paar, für das die Firma weder Modell noch Anbieter nennt: die Auswahl der Gruppe mit sichere_vorgabe true; "
       "das Tor schneidet sie mit seiner sicheren Vorgabe, so lockert die Gruppe nie",
       stand_lauf(gruppen={"g-eins": {"modellklassen": [MK("anb-c", "modell-c", _O, _I, _K)]}}),
       U, [MW("anb-c", "modell-c", "gruppe g-eins", True, _O, _I, _K)])
fall_m("mk-lockerung-im-stand-wirkt-nicht",
       "ein Wert der Gruppe ist lockerer als die Firma (gespeichert, bevor die Firma enger wurde): er wirkt nur als Schnitt, keine "
       "Klasse kommt dazu",
       stand_lauf(firma={"modellklassen": [MK("anb-a", "modell-a", _O)]},
                  gruppen={"g-eins": {"modellklassen": [MK("anb-a", "modell-a", _O, _K)]}}),
       U, [MW("anb-a", "modell-a", "firma", False, _O)])
fall_m("mk-ohne-person",
       "ohne Person zählt nur die Firma; Gruppe und Nutzer bleiben außen vor",
       stand_lauf(firma={"modellklassen": [MK("anb-a", None, _O, _I)]},
                  gruppen={"g-eins": {"modellklassen": [MK("anb-a", None, _O)]}}),
       None, [MW("anb-a", None, "firma", False, _O, _I)])
fall_m("mk-andere-gruppe",
       "die Gruppe g-zwei nennt den Nutzer nicht: ihr Eintrag zählt für ihn nicht",
       stand_lauf(firma={"modellklassen": [MK("anb-a", None, _O, _I)]},
                  gruppen={"g-zwei": {"modellklassen": [MK("anb-a", None)]}}),
       U, [MW("anb-a", None, "firma", False, _O, _I)])
fall_m("mk-wert-ungueltig-firma", "eine Klasse der Firma steht nicht in klassen: ebenen.wert_ungueltig",
       stand_lauf(firma={"modellklassen": [MK("anb-a", None, "geheim")]}), U, "ebenen.wert_ungueltig")
fall_m("mk-wert-ungueltig-gruppe", "ein Paar der Gruppe steht doppelt: ebenen.wert_ungueltig",
       stand_lauf(gruppen={"g-eins": {"modellklassen": [MK("anb-a", "m", _O), MK("anb-a", "m", _I)]}}), U,
       "ebenen.wert_ungueltig")
fall_m("mk-wert-null", "modellklassen des Nutzers ist null: ebenen.wert_ungueltig (setzen speichert nie null)",
       stand_lauf(nutzer={U: {"modellklassen": None}}), U, "ebenen.wert_ungueltig")


def bauen_modellklassen():
    fehler, ausgabe = [], []
    for f in FAELLE_MK:
        erg = mk_wirksam(f["stand"], f["wer"])
        ist = erg["modellklassen"] if erg["code"] is None else erg["code"]
        if ist != f["_soll"]:
            fehler.append(f"{f['name']}: Referenz {ist!r}, Tabelle {f['_soll']!r}")
        ausgabe.append((f["name"], {k: v for k, v in f.items() if not k.startswith("_")}, erg))
    return fehler, ausgabe


# --- Freigabe der Modelle je Anbieter und Modell (A196 a; README Abschnitt 15.25) -----------------------------------------------
# Referenz von zusammen() für modellfreigabe, der Prüfung auf Lockerung und von regelebenen::modellfreigabe::wirksam. Ein Paar ist
# (anbieter, modell); modell None ist der Eintrag des Anbieters. frei heißt: freigegeben true, beim Anbieter sofort. Ohne Eintrag
# gilt nach_freigabe; die Einträge hängen an keiner Messung.


def mf_eintrag(x):
    """Ein Eintrag von modellfreigabe: (anbieter, modell oder None, frei) oder None. Genau anbieter (Kennung) und entweder
    neue_modelle (sofort oder nach_freigabe) oder modell (Modellname, nicht null) und freigegeben (Wahrheitswert)."""
    if not isinstance(x, dict):
        return None
    a = x.get("anbieter")
    if not isinstance(a, str) or SCHLUESSEL.fullmatch(a) is None:
        return None
    if set(x) == {"anbieter", "neue_modelle"}:
        n = x["neue_modelle"]
        return (a, None, n == "sofort") if isinstance(n, str) and n in NEUE_MODELLE else None
    if set(x) == {"anbieter", "modell", "freigegeben"}:
        m, f = x["modell"], x["freigegeben"]
        if isinstance(m, str) and MODELL.fullmatch(m) is not None and isinstance(f, bool):
            return a, m, f
    return None


def mf_lesen(wert):
    if not isinstance(wert, list):
        return None
    eintraege = [mf_eintrag(x) for x in wert]
    return None if any(e is None for e in eintraege) else eintraege


def mf_aussage(eintraege, paar):
    """Was eine Ebene über ein Paar sagt: der Eintrag des Paars, sonst beim Modell der Eintrag seines Anbieters, sonst None."""
    d = {(a, m): f for a, m, f in eintraege}
    if paar in d:
        return d[paar]
    return d.get((paar[0], None)) if paar[1] is not None else None


def mf_frei(eintraege, anbieter, modell):
    """Frei nach den Einträgen eines Werts: Eintrag des Paars, sonst des Anbieters, sonst nach_freigabe (False)."""
    x = mf_aussage(eintraege, (anbieter, modell))
    return False if x is None else x


def mf_firma(wert):
    return {(a, m): {"frei": f, "herkunft": "firma"} for a, m, f in (mf_lesen(wert) or [])}


def mf_schritt(falte, neu, name):
    """Eine untere Ebene zieht nur zurück: ein Paar, das sie zuerst nennt, nimmt die Freigabe oben (beim Modell den Eintrag seines
    Anbieters, sonst nach_freigabe mit Herkunft firma); dann bleibt jedes Paar nur frei, wenn die Ebene es nicht zurückzieht
    (Eintrag des Paars, sonst des Anbieters). Ein Wert außer der Form zieht jede Freigabe zurück."""
    eintraege = mf_lesen(neu)
    if eintraege is None:
        for x in falte.values():
            if x["frei"]:
                x["frei"], x["herkunft"] = False, name
        return
    erste = {}
    for a, m, _ in eintraege:
        if (a, m) not in falte and (a, m) not in erste:
            oben = falte.get((a, None)) if m is not None else None
            erste[(a, m)] = dict(oben) if oben is not None else {"frei": False, "herkunft": "firma"}
    falte.update(erste)
    for paar, x in falte.items():
        if x["frei"] and mf_aussage(eintraege, paar) is False:
            x["frei"], x["herkunft"] = False, name


def mf_form(a, m, frei):
    if m is None:
        return {"anbieter": a, "neue_modelle": "sofort" if frei else "nach_freigabe"}
    return {"anbieter": a, "modell": m, "freigegeben": frei}


def mf_liste(falte):
    return [mf_form(a, m, falte[(a, m)]["frei"]) for a, m in sorted(falte, key=mk_ordnung)]


def mf_zusammen(kette):
    """Wirksamer Wert in der Form des Schlüssels und Herkunft: die tiefste Ebene, die die Liste geändert hat."""
    falte, herkunft = {}, "firma"
    for name, werte in kette:
        if "modellfreigabe" not in werte:
            continue
        neu = werte["modellfreigabe"]
        if name == "firma":
            falte = mf_firma(neu)
            continue
        vorher = mf_liste(falte)
        mf_schritt(falte, neu, name)
        if mf_liste(falte) != vorher:
            herkunft = name
    return mf_liste(falte), herkunft


def mf_lockerung(oben, neu):
    """Ein Paar oder Anbieter, den neu freigibt und oben nicht (Eintrag des Paars oben, sonst des Anbieters, sonst
    nach_freigabe). Anders als bei modellklassen gibt es keine Ausnahme ohne Eintrag oben."""
    o = mf_lesen(oben) or []
    n = mf_lesen(neu)
    return n is not None and any(f and not mf_frei(o, a, m) for a, m, f in n)


def mf_wirksam(stand, wer):
    """Code oder None und die Freigabe je Paar: firma, jede Gruppe, die wer nennt, und die Ebene von wer; ohne Person nur firma."""
    w = stand["werte"]
    ebenen = [("firma", w["firma"])]
    if wer is not None:
        ebenen += [(f"gruppe {g}", w["gruppen"].get(g, {})) for g, m in stand["gruppen"].items() if wer in m]
        ebenen.append(("nutzer", w["nutzer"].get(wer, {})))
    falte = {}
    for name, werte in ebenen:
        if "modellfreigabe" not in werte:
            continue
        neu = werte["modellfreigabe"]
        if neu is None or not wert_gueltig(KATALOG["modellfreigabe"], neu, stand["klassen"], stand["gruppen"]):
            return {"code": "ebenen.wert_ungueltig", "modellfreigabe": None}
        if name == "firma":
            falte = mf_firma(neu)
        else:
            mf_schritt(falte, neu, name)
    return {"code": None, "modellfreigabe": [dict(x, herkunft=falte[(x["anbieter"], x.get("modell"))]["herkunft"])
                                             for x in mf_liste(falte)]}


FAELLE_MF = []


def fall_f(name, beschreibung, stand, wer, soll, anforderungen=("A196",)):
    FAELLE_MF.append({"name": name, "anforderungen": list(anforderungen), "beschreibung": beschreibung, "stand": stand,
                      "wer": wer, "_soll": soll})


def MA(anbieter, wert, herkunft=None):
    x = {"anbieter": anbieter, "neue_modelle": wert}
    return x if herkunft is None else dict(x, herkunft=herkunft)


def MP(anbieter, modell, frei, herkunft=None):
    x = {"anbieter": anbieter, "modell": modell, "freigegeben": frei}
    return x if herkunft is None else dict(x, herkunft=herkunft)


fall_f("mf-kein-eintrag", "keine Ebene trägt modellfreigabe: die Liste ist leer; jedes Modell jedes Anbieters ist nicht "
       "freigegeben (Vorgabe nach_freigabe), auch ein neu erkanntes", stand_lauf(), U, [])
fall_f("mf-firma-gibt-frei",
       "die Firma stellt anb-a auf sofort (jedes neue Modell von anb-a ist frei), sperrt dort modell-gesperrt (die Einstellung des "
       "Modells schlägt die Vorgabe des Anbieters), stellt anb-b ausdrücklich auf nach_freigabe und gibt bei anb-b modell-b frei; "
       "sortiert nach Anbieter und Modell, der Eintrag des Anbieters zuerst",
       stand_lauf(firma={"modellfreigabe": [MP("anb-b", "modell-b", True), MA("anb-b", "nach_freigabe"),
                                            MP("anb-a", "modell-gesperrt", False), MA("anb-a", "sofort")]}),
       U,
       [MA("anb-a", "sofort", "firma"), MP("anb-a", "modell-gesperrt", False, "firma"),
        MA("anb-b", "nach_freigabe", "firma"), MP("anb-b", "modell-b", True, "firma")])
fall_f("mf-gleiches-modell-anderer-anbieter",
       "dasselbe Modell bei einem anderen Anbieter hat einen eigenen Eintrag: modell-x ist bei anb-a frei, bei anb-b steht kein "
       "Eintrag, dort gilt die Vorgabe von anb-b (nach_freigabe)",
       stand_lauf(firma={"modellfreigabe": [MP("anb-a", "modell-x", True), MA("anb-b", "nach_freigabe")]}),
       U, [MP("anb-a", "modell-x", True, "firma"), MA("anb-b", "nach_freigabe", "firma")])
fall_f("mf-gruppe-zieht-zurueck",
       "die Gruppe sperrt ein Modell, das bei der Firma über sofort frei ist: nicht frei mit Herkunft der Gruppe; der Nutzer sperrt "
       "es noch einmal (Gleichstand, Herkunft bleibt bei der Gruppe)",
       stand_lauf(firma={"modellfreigabe": [MA("anb-a", "sofort")]},
                  gruppen={"g-eins": {"modellfreigabe": [MP("anb-a", "modell-a", False)]}},
                  nutzer={U: {"modellfreigabe": [MP("anb-a", "modell-a", False)]}}),
       U, [MA("anb-a", "sofort", "firma"), MP("anb-a", "modell-a", False, "gruppe g-eins")])
fall_f("mf-anbieter-unten-engt-modell-oben",
       "wie bei modellklassen (Entscheid zu A194): ein Eintrag der Gruppe für den Anbieter (nach_freigabe) zieht auch ein Modell "
       "zurück, das die Firma einzeln freigibt; der Eintrag des Anbieters selbst ändert die Vorgabe nicht (Herkunft firma)",
       stand_lauf(firma={"modellfreigabe": [MP("anb-a", "modell-a", True), MP("anb-b", "modell-b", True)]},
                  gruppen={"g-eins": {"modellfreigabe": [MA("anb-a", "nach_freigabe")]}}),
       U,
       [MA("anb-a", "nach_freigabe", "firma"), MP("anb-a", "modell-a", False, "gruppe g-eins"),
        MP("anb-b", "modell-b", True, "firma")])
fall_f("mf-unten-gibt-nie-frei",
       "Werte unten, die lockerer sind als oben (gespeichert, bevor die Firma enger wurde), geben nichts frei: sofort der Gruppe für "
       "anb-a, freigegeben true des Nutzers für ein Modell von anb-a und für ein Modell eines Anbieters ohne Eintrag oben",
       stand_lauf(firma={"modellfreigabe": [MA("anb-a", "nach_freigabe")]},
                  gruppen={"g-eins": {"modellfreigabe": [MA("anb-a", "sofort")]}},
                  nutzer={U: {"modellfreigabe": [MP("anb-a", "modell-a", True), MP("anb-c", "modell-c", True)]}}),
       U,
       [MA("anb-a", "nach_freigabe", "firma"), MP("anb-a", "modell-a", False, "firma"), MP("anb-c", "modell-c", False, "firma")])
fall_f("mf-modell-unten-nimmt-anbieter-oben",
       "ein Modell, das erst der Nutzer nennt, nimmt die Freigabe seines Anbieters oben (sofort) und behält dessen Herkunft",
       stand_lauf(firma={"modellfreigabe": [MA("anb-a", "sofort")]},
                  nutzer={U: {"modellfreigabe": [MP("anb-a", "modell-b", True)]}}),
       U, [MA("anb-a", "sofort", "firma"), MP("anb-a", "modell-b", True, "firma")])
fall_f("mf-ohne-person", "ohne Person zählt nur die Firma; der Rückzug der Gruppe bleibt außen vor",
       stand_lauf(firma={"modellfreigabe": [MA("anb-a", "sofort")]},
                  gruppen={"g-eins": {"modellfreigabe": [MA("anb-a", "nach_freigabe")]}}),
       None, [MA("anb-a", "sofort", "firma")])
fall_f("mf-andere-gruppe", "die Gruppe g-zwei nennt den Nutzer nicht: ihr Rückzug zählt für ihn nicht",
       stand_lauf(firma={"modellfreigabe": [MA("anb-a", "sofort")]},
                  gruppen={"g-zwei": {"modellfreigabe": [MA("anb-a", "nach_freigabe")]}}),
       U, [MA("anb-a", "sofort", "firma")])
fall_f("mf-wiederkehr-mit-klassen",
       "die Einträge hängen an keiner Messung: Freigabe und Klassen von modell-a bei anb-a stehen im Stand, ob die jüngste Messung "
       "modell-a nennt oder nicht; fällt modell-a weg und erkennt die Werkbank es beim selben Anbieter wieder, gelten beide ohne "
       "Handgriff des Admins (A196, A194; die Folge der Messungen rechnet Vertrag modellwahl, Fälle wiederkehr-*); für modell-a bei "
       "anb-b gilt nichts davon",
       stand_lauf(firma={"modellfreigabe": [MA("anb-a", "nach_freigabe"), MP("anb-a", "modell-a", True)],
                         "modellklassen": [MK("anb-a", "modell-a", _O, _K)]}),
       U, [MA("anb-a", "nach_freigabe", "firma"), MP("anb-a", "modell-a", True, "firma")], ("A196", "A194"))
fall_f("mf-wert-ungueltig-firma", "neue_modelle der Firma hat einen fremden Wert: ebenen.wert_ungueltig",
       stand_lauf(firma={"modellfreigabe": [{"anbieter": "anb-a", "neue_modelle": "immer"}]}), U, "ebenen.wert_ungueltig")
fall_f("mf-wert-ungueltig-gruppe", "ein Paar der Gruppe steht doppelt: ebenen.wert_ungueltig",
       stand_lauf(gruppen={"g-eins": {"modellfreigabe": [MP("anb-a", "m", True), MP("anb-a", "m", False)]}}), U,
       "ebenen.wert_ungueltig")
fall_f("mf-feld-unbekannt-firma", "der Eintrag eines Anbieters der Firma trägt das fremde Feld frist: ebenen.wert_ungueltig (fail closed)",
       stand_lauf(firma={"modellfreigabe": [{"anbieter": "anb-a", "neue_modelle": "sofort", "frist": 1}]}), U, "ebenen.wert_ungueltig")
fall_f("mf-feld-unbekannt-nutzer", "ein Paar des Nutzers trägt das fremde Feld klassen: ebenen.wert_ungueltig (fail closed)",
       stand_lauf(firma={"modellfreigabe": [MA("anb-a", "sofort")]},
                  nutzer={U: {"modellfreigabe": [{"anbieter": "anb-a", "modell": "m", "freigegeben": False, "klassen": []}]}}), U,
       "ebenen.wert_ungueltig")
fall_f("mf-wert-null", "modellfreigabe des Nutzers ist null: ebenen.wert_ungueltig (setzen speichert nie null)",
       stand_lauf(nutzer={U: {"modellfreigabe": None}}), U, "ebenen.wert_ungueltig")


def bauen_modellfreigabe():
    """Je Fall die Freigabe und, für denselben Stand, die Klassen von modellklassen (A194)."""
    fehler, ausgabe = [], []
    for f in FAELLE_MF:
        erg = mf_wirksam(f["stand"], f["wer"])
        ist = erg["modellfreigabe"] if erg["code"] is None else erg["code"]
        if ist != f["_soll"]:
            fehler.append(f"{f['name']}: Referenz {ist!r}, Tabelle {f['_soll']!r}")
        mk = mk_wirksam(f["stand"], f["wer"])
        if mk["code"] is not None:
            fehler.append(f"{f['name']}: modellklassen ungültig")
        erg["modellklassen"] = mk["modellklassen"]
        ausgabe.append((f["name"], {k: v for k, v in f.items() if not k.startswith("_")}, erg))
    return fehler, ausgabe


# --- Kostenauswertung und Budgets (A86; README Abschnitt 15.18) ---------------------------
# Referenz von regelebenen::auswertung::kosten. Die Fälle stehen in faelle-auswertung/ und erwartet-auswertung/.


def auswertung(stand):
    """Code oder None und die Auswertung {an, budgets, kunden, waehrung, einheit} aus der Ebene firma. budgets sortiert nach Art
    (kunde vor projekt) und Kennung, byte-genau; kunden nach Projekt; waehrung und einheit aus kosten.preise (Abschnitt 15.16), ohne
    Preis (kein Wert oder {}) beide null. Ein ungültiger Wert der Firma ergibt ebenen.wert_ungueltig."""
    firma = stand["werte"]["firma"]
    for s in ("kosten.auswertung", "kosten.budgets", "kosten.kunden", "kosten.preise"):
        if s in firma and not wert_gueltig(KATALOG[s], firma[s], stand["klassen"], stand["gruppen"]):
            return {"code": "ebenen.wert_ungueltig", "kosten": None}
    budgets = sorted((budget(x) for x in firma.get("kosten.budgets", [])), key=lambda b: (b[0].encode(), b[1].encode()))
    kunden = firma.get("kosten.kunden", {})
    return {"code": None, "kosten": {
        "an": firma.get("kosten.auswertung", False),
        "budgets": [{"art": a, "kennung": k, "grenze": g} for a, k, g in budgets],
        "kunden": {p: kunden[p] for p in sorted(kunden, key=str.encode)},
        "waehrung": firma.get("kosten.preise", {}).get("waehrung"), "einheit": firma.get("kosten.preise", {}).get("einheit")}}


FAELLE_AUSWERTUNG = []


def fall_a(name, beschreibung, stand, soll, waehrung=None, einheit=None):
    if isinstance(soll, dict):
        soll = dict(soll, waehrung=waehrung, einheit=einheit)
    FAELLE_AUSWERTUNG.append({"name": name, "anforderungen": ["A86"], "beschreibung": beschreibung, "stand": stand, "_soll": soll})


LEER_K = {"an": False, "budgets": [], "kunden": {}}
fall_a("auswertung-vorgabe", "keine Ebene trägt einen Wert: an ist false, budgets und kunden sind leer", stand_lauf(), LEER_K)
fall_a("auswertung-gesetzt",
       "die Firma trägt alle drei Schlüssel: budgets nach Art (kunde vor projekt) und Kennung sortiert, kunden nach Projekt; ein "
       "Projekt und ein Kunde mit derselben Kennung bleiben zwei Budgets",
       stand_lauf(firma={"kosten.auswertung": True,
                         "kosten.budgets": [{"projekt": "p-zwei", "grenze": 20}, {"kunde": "k-eins", "grenze": GRENZE_MAX},
                                            {"projekt": "p-eins", "grenze": 1}, {"kunde": "p-eins", "grenze": 5}],
                         "kosten.kunden": {"p-zwei": "k-eins", "p-eins": "k-zwei", "a-projekt": "k-eins"}}),
       {"an": True,
        "budgets": [{"art": "kunde", "kennung": "k-eins", "grenze": GRENZE_MAX}, {"art": "kunde", "kennung": "p-eins", "grenze": 5},
                    {"art": "projekt", "kennung": "p-eins", "grenze": 1}, {"art": "projekt", "kennung": "p-zwei", "grenze": 20}],
        "kunden": {"a-projekt": "k-eins", "p-eins": "k-zwei", "p-zwei": "k-eins"}})
fall_a("auswertung-aus-mit-budgets",
       "kosten.auswertung ist false, Budgets stehen trotzdem: die Funktion gibt sie zurück, der Befehl wertet nichts aus",
       stand_lauf(firma={"kosten.auswertung": False, "kosten.budgets": [{"projekt": "p-eins", "grenze": 7}]}),
       {"an": False, "budgets": [{"art": "projekt", "kennung": "p-eins", "grenze": 7}], "kunden": {}})
fall_a("auswertung-nur-firma",
       "Werte auf einer Gruppe und einem Nutzer zählen nicht, auch keine ungültigen (nur_firma)",
       stand_lauf(firma={"kosten.kunden": {"p-eins": "k-eins"}},
                  gruppen={"g-eins": {"kosten.auswertung": True, "kosten.budgets": "x"}},
                  nutzer={U: {"kosten.auswertung": True, "kosten.kunden": None}}),
       {"an": False, "budgets": [], "kunden": {"p-eins": "k-eins"}})
fall_a("auswertung-ohne-preise",
       "Budgets ohne kosten.preise: waehrung und einheit fehlen (null), kein Fehler; der Befehl meldet ka.budget_ohne_preise "
       "(Vertrag kosten-auswertung, Abschnitt 3.1)",
       stand_lauf(firma={"kosten.auswertung": True, "kosten.budgets": [{"kunde": "k-eins", "grenze": 100}]}),
       {"an": True, "budgets": [{"art": "kunde", "kennung": "k-eins", "grenze": 100}], "kunden": {}})
fall_a("auswertung-mit-preisen",
       "Budgets mit kosten.preise: waehrung und einheit kommen aus kosten.preise der Firma; die Grenzen zählen in 10^-einheit "
       "dieser Währung (Abschnitt 15.18)",
       stand_lauf(firma={"kosten.auswertung": True, "kosten.budgets": [{"projekt": "p-eins", "grenze": 5000}],
                         "kosten.preise": PREISE}),
       {"an": True, "budgets": [{"art": "projekt", "kennung": "p-eins", "grenze": 5000}], "kunden": {}}, "EUR", 9)
fall_a("auswertung-preise-leer",
       "kosten.preise ist {} (kein Preis): waehrung und einheit fehlen wie ohne Wert",
       stand_lauf(firma={"kosten.budgets": [{"kunde": "k-eins", "grenze": 1}], "kosten.preise": {}}),
       {"an": False, "budgets": [{"art": "kunde", "kennung": "k-eins", "grenze": 1}], "kunden": {}})
fall_a("auswertung-preise-nur-firma",
       "kosten.preise auf einer Gruppe zählt nicht (nur_firma): waehrung und einheit fehlen",
       stand_lauf(gruppen={"g-eins": {"kosten.preise": PREISE}}), LEER_K)
fall_a("auswertung-wert-ungueltig-preise", "kosten.preise der Firma mit einheit 10: ebenen.wert_ungueltig",
       stand_lauf(firma={"kosten.preise": dict(PREISE, einheit=10)}), "ebenen.wert_ungueltig")
fall_a("auswertung-wert-ungueltig-auswertung", "kosten.auswertung der Firma als Text: ebenen.wert_ungueltig",
       stand_lauf(firma={"kosten.auswertung": "an"}), "ebenen.wert_ungueltig")
fall_a("auswertung-wert-ungueltig-budgets", "kosten.budgets der Firma mit einem Doppel: ebenen.wert_ungueltig",
       stand_lauf(firma={"kosten.budgets": [{"kunde": "k", "grenze": 1}, {"kunde": "k", "grenze": 2}]}), "ebenen.wert_ungueltig")
fall_a("auswertung-wert-ungueltig-kunden", "kosten.kunden der Firma ohne Kennungsform: ebenen.wert_ungueltig",
       stand_lauf(firma={"kosten.kunden": {"P": "k"}}), "ebenen.wert_ungueltig")
fall_a("auswertung-wert-null", "kosten.budgets der Firma ist null: ebenen.wert_ungueltig (setzen speichert nie null)",
       stand_lauf(firma={"kosten.budgets": None}), "ebenen.wert_ungueltig")


def bauen_auswertung():
    fehler, ausgabe = [], []
    for f in FAELLE_AUSWERTUNG:
        erg = auswertung(f["stand"])
        ist = erg["kosten"] if erg["code"] is None else erg["code"]
        if ist != f["_soll"]:
            fehler.append(f"{f['name']}: Referenz {ist!r}, Tabelle {f['_soll']!r}")
        ausgabe.append((f["name"], {k: v for k, v in f.items() if not k.startswith("_")}, erg))
    return fehler, ausgabe



# --- Gruppen und Rollen aus dem Identitätsdienst der Firma (A211; README Abschnitt 15.23) ---------------------------------
# Referenz von regelebenen::identitaet: H4 der Firmenvorgabe mit dem Feld identitaet, Firmenvorgabe::stand, identitaet::pruefen,
# identitaet::anwenden und identitaet::wechsel, danach die Schritte setzen auf dem Stand. Die Fälle stehen in faelle-identitaet/
# und erwartet-identitaet/. Konten sind Platzhalter der Form konto-*; Quellen, Kennungen und Namen sind Beispielwerte.
# Eine Gruppe ist das Paar (quelle, kennung); der Name ist nur Anzeige und entscheidet nie (15.23.3, Anwenderanregung).
P_I, Q_I, R_I, IT_I, ALT_I = ("ps_00000000000000000000000000000d01", "ps_00000000000000000000000000000d02",
                              "ps_00000000000000000000000000000d03", "ps_00000000000000000000000000000d04",
                              "ps_00000000000000000000000000000d09")
ZU_I = {"konto-p": P_I, "konto-q": Q_I, "konto-r": R_I, "konto-it": IT_I}
# Die Plattform-Konto-ID je Konto, wie das System sie kennt (getpwnam_r: uid-<uid>); der Dienst prüft sie gegen die Datei (15.23.2).
SYSTEM_I = {"konto-p": "uid-1001", "konto-q": "uid-1002", "konto-r": "uid-1003", "konto-it": "uid-1004", "konto-fremd": "uid-1005",
            "_svc": "uid-990"}
AUSSTELLER_I = "https://anmeldung.example/realms/firma"
FIRMA_I = {"klassen": ["oeffentlich", "intern", "kundendaten"], "gruppen": {"g-team-a": [ALT_I], "g-team-b": []}}
WERTE_I = {"firma": {}, "gruppen": {"g-team-a": {"harnesses": {"kundendaten": ["copilot"]}},
                                     "g-team-b": {"harnesses": {"kundendaten": ["claude"]}}}, "nutzer": {}}
QUELLE_AD, QUELLE_OIDC = "ad-firma", "oidc-firma"
ADM_G = {"quelle": QUELLE_AD, "kennung": "S-1-5-21-7-1104", "name": "wb-admins"}
REV_G = {"quelle": QUELLE_AD, "kennung": "S-1-5-21-7-1105", "name": "wb-revision"}
TEAM_G = {"quelle": QUELLE_AD, "kennung": "S-1-5-21-7-1201", "name": "abteilung-a"}
TEAM_B_G = {"quelle": QUELLE_AD, "kennung": "S-1-5-21-7-1202", "name": "abteilung-b"}
FRG_G = {"quelle": QUELLE_AD, "kennung": "S-1-5-21-7-1301", "name": "fachfreigabe"}
ABB_I = {"datei": True, "admins": [ADM_G], "einsicht": [REV_G],
         "teams": [dict(TEAM_G, gruppe="g-team-a"), dict(TEAM_B_G, gruppe="g-team-b")]}
JETZT_I = "2026-12-18T12:00:00Z"
IDT_GRENZE, IDT_KONTEN, IDT_GRUPPEN, IDT_KENNUNG, IDT_QUELLE, IDT_ANSCHLUSS = 16 * 1024 * 1024, 65536, 256, 256, 1024, 64
IDT_GUELTIG_MAX = 15 * 60 * 1000  # Anwenderrückmeldung zu A211, Vorschlag 2: privilegierte Rechte höchstens 15 Minuten
ZEIT_I = re.compile(r"^(\d{4})-(\d{2})-(\d{2})T(\d{2}):(\d{2}):(\d{2})(\.\d{3})?Z$")


def zeit_ms(t):
    """RFC 3339 in UTC, JJJJ-MM-TTThh:mm:ssZ oder mit .mmm (Entscheid des Vertragsinhabers, 18.12.2026); sonst None."""
    import datetime
    m = ZEIT_I.match(t) if isinstance(t, str) else None
    if m is None:
        return None
    try:
        d = datetime.datetime(*(int(x) for x in m.groups()[:6]), tzinfo=datetime.timezone.utc)
    except ValueError:
        return None
    if d.year < 1970:
        return None
    return int(d.timestamp()) * 1000 + (int(m.group(7)[1:]) if m.group(7) else 0)


def ist_text_i(s, maximum):
    import unicodedata
    return isinstance(s, str) and 1 <= len(s) <= maximum and not any(unicodedata.category(c) == "Cc" for c in s)


def gruppe_i(w, mehr=()):
    """Ein Gruppenobjekt: quelle und kennung, name optional, dazu die Schlüssel mehr; sonst None."""
    if not isinstance(w, dict) or not set(w) <= {"quelle", "kennung", "name", *mehr}:
        return None
    if not ist_text_i(w.get("quelle"), IDT_QUELLE) or not ist_text_i(w.get("kennung"), IDT_KENNUNG):
        return None
    if "name" in w and not ist_text_i(w["name"], IDT_KENNUNG):
        return None
    return (w["quelle"], w["kennung"])


def gruppen_i(w):
    if not isinstance(w, list) or len(w) > IDT_GRUPPEN:
        return None
    aus = []
    for x in w:
        g = gruppe_i(x)
        if g is None or g in aus:
            return None
        aus.append(g)
    return aus


def identitaet_laden(text):
    """Die Datei nach 15.23.2 oder None (identitaet.ungueltig)."""
    if len(text.encode("utf-8")) > IDT_GRENZE:
        return None
    try:
        d = streng_lesen(text)
    except ValueError:
        return None
    if not isinstance(d, dict) or set(d) != {"fassung", "anschluss", "erstellt", "gueltig_bis", "konten"}:
        return None
    if not ist_ganzzahl(d["fassung"]) or d["fassung"] != 1 or not ist_text_i(d["anschluss"], IDT_ANSCHLUSS):
        return None
    e, b = zeit_ms(d["erstellt"]), zeit_ms(d["gueltig_bis"])
    if e is None or b is None or e > b or b - e > IDT_GUELTIG_MAX:
        return None
    k = d["konten"]
    if not isinstance(k, list) or len(k) > IDT_KONTEN:
        return None
    konten, ids, personen = [], [], []
    for x in k:
        if not isinstance(x, dict) or set(x) != {"konto", "konto_id", "person", "gruppen"}:
            return None
        konto, kid, person = x["konto"], x["konto_id"], x["person"]
        if not isinstance(konto, str) or not KONTO_FORM.match(konto) or any(konto == y for y, _, _ in konten):
            return None
        if not ist_text_i(kid, IDT_QUELLE) or kid in ids:
            return None
        if not isinstance(person, dict) or set(person) != {"aussteller", "subjekt"}:
            return None
        if not ist_text_i(person["aussteller"], IDT_QUELLE) or not ist_text_i(person["subjekt"], IDT_KENNUNG):
            return None
        pk = (person["aussteller"], person["subjekt"])
        g = gruppen_i(x["gruppen"])
        if pk in personen or g is None:
            return None
        ids.append(kid)
        personen.append(pk)
        konten.append((konto, kid, g))
    return {"erstellt": e, "gueltig_bis": b, "konten": konten}


def identitaet_pruefen(text, jetzt):
    if text is None:
        return None, "identitaet.fehlt"
    d = identitaet_laden(text)
    if d is None or d["erstellt"] > jetzt:
        return None, "identitaet.ungueltig"
    if jetzt >= d["gueltig_bis"]:
        return None, "identitaet.abgelaufen"
    return d, None


def abbildung_i(vorgabe):
    """Das Feld identitaet (15.23.3): (True, Abbildung oder None) oder (False, None) für einen Ladefehler."""
    if "identitaet" not in vorgabe:
        return True, None
    o = vorgabe["identitaet"]
    if not isinstance(o, dict) or not set(o) <= {"datei", "admins", "einsicht", "teams", "freigabe", "freigaberolle"} \
            or not isinstance(o.get("datei"), bool):
        return False, None
    a = gruppen_i(o.get("admins", []))
    e = gruppen_i(o.get("einsicht", []))
    f = gruppen_i(o.get("freigabe", []))
    rolle = o.get("freigaberolle", False)
    t = o.get("teams", [])
    if a is None or e is None or f is None or not isinstance(t, list) or len(t) > IDT_GRUPPEN:
        return False, None
    # Die Option ohne Datei: niemand könnte die Rolle haben (Nachtrag 18.12.2026)
    if not isinstance(rolle, bool) or (rolle and not o["datei"]):
        return False, None
    teams = []
    for x in t:
        g = gruppe_i(x, ("gruppe",))
        if g is None or not isinstance(x.get("gruppe"), str) or not x["gruppe"] or any(g == y for y, _ in teams):
            return False, None
        teams.append((g, x["gruppe"]))
    return True, ({"admins": a, "einsicht": e, "teams": teams, "freigabe": f, "freigaberolle": rolle} if o["datei"] else None)


def mitglieder_i(d, gruppen, zu, aus):
    """zu bildet (Konto, Plattform-Konto-ID) auf das Pseudonym ab; None, wenn das System das Konto unter einer anderen ID kennt."""
    for konto, kid, g in d["konten"]:
        if konto.startswith("_") or not set(g) & set(gruppen):
            continue
        p = zu(konto, kid)
        if p is not None and PSEUDONYM.match(p) and p not in aus:
            aus.append(p)


def anwenden_i(stand, abb, aktuell, letzter, zu):
    if any(k not in stand["gruppen"] for _, k in abb["teams"]):
        return None
    einsicht, freigabe, notfall = [], [], []
    if aktuell is not None:
        # Mit gültiger Datei gelten nur ihre Admins; die Kontenliste ist nur der Notfall (15.23.4, Regel 7)
        stand["admins"] = []
        mitglieder_i(aktuell, abb["admins"], zu, stand["admins"])
        mitglieder_i(aktuell, abb["einsicht"], zu, einsicht)
        mitglieder_i(aktuell, abb["freigabe"], zu, freigabe)
    else:
        notfall = list(stand["admins"])
    quelle = aktuell if aktuell is not None else letzter
    if quelle is not None:
        for g in stand["gruppen"]:
            qs = [q for q, k in abb["teams"] if k == g]
            if qs:
                stand["gruppen"][g] = []
                mitglieder_i(quelle, qs, zu, stand["gruppen"][g])
    return {"admins": list(stand["admins"]), "einsicht": einsicht, "freigabe": freigabe, "notfall": notfall}


def rollen_i(r, p):
    return [n for n, liste in (("admin", r["admins"]), ("einsicht", r["einsicht"]), ("freigabe", r["freigabe"])) if p in liste]


FREIGABEROLLE_FEHLT = "dienst.freigaberolle_fehlt"
# Regel 8, Entscheid 18.12.2026: eine konfigurierte, aber ungültige Firmenvorgabe gibt keine Freigabe (fail closed)
VORGABE_UNGUELTIG = "dienst.vorgabe_ungueltig"


def freigabe_pruefen_i(abb, rollen, wer):
    """Regel 8: Mit der Option freigaberolle gibt nur die Rolle freigabe eine Freigabe; admin allein reicht nicht."""
    if abb is None or not abb["freigaberolle"] or wer in rollen["freigabe"]:
        return None
    return FREIGABEROLLE_FEHLT


def wechsel_i(alt, neu):
    alle = sorted(set(alt["admins"] + alt["einsicht"] + alt["freigabe"] + neu["admins"] + neu["einsicht"] + neu["freigabe"]))
    return [{"art": "identitaet.rolle", "wer": p, "alt": rollen_i(alt, p), "neu": rollen_i(neu, p)}
            for p in alle if rollen_i(alt, p) != rollen_i(neu, p)]


def lauf_identitaet(fall):
    vorgabe, zuordnung, system = fall["firmenvorgabe"], fall["zuordnung"], fall["system"]

    def zu(konto, kid=None):
        if kid is not None and system.get(konto) != kid:
            return None
        return zuordnung.get(konto)

    leer = {"klassen": fall["firma"]["klassen"], "admins": [], "gruppen": copy.deepcopy(fall["firma"]["gruppen"]),
            "werte": copy.deepcopy(fall["werte"])}

    def schritte(stand):
        return [setzen(stand, s["setzen"]["wer"], s["setzen"]["bereich"], s["setzen"]["ebene"], s["setzen"]["schluessel"],
                       s["setzen"]["wert"]) for s in fall["schritte"]]

    def fehler(code, zeilen):
        return {"code": code, "identitaet": None, "admins": None, "einsicht": None, "freigabe": None, "notfall": None,
                "gruppen": None, "zeilen": zeilen, "schritte": schritte(copy.deepcopy(leer)),
                "freigaben": [VORGABE_UNGUELTIG for _ in fall["freigaben"]]}

    gut, abb = abbildung_i(vorgabe)
    if not form_vorgabe(vorgabe) or not gut:
        return fehler(LADEFEHLER, [])
    stand = copy.deepcopy(leer)
    for k in vorgabe["admins"]:
        p = zu(k)
        if not k.startswith("_") and p is not None and PSEUDONYM.match(p) and p not in stand["admins"]:
            stand["admins"].append(p)
    code, einsicht, zeilen = None, [], []
    rollen = {"admins": stand["admins"], "einsicht": [], "freigabe": [], "notfall": []}
    if abb is not None:
        jetzt = zeit_ms(fall["jetzt"])
        aktuell, code = identitaet_pruefen(fall["datei"], jetzt)
        letzter = identitaet_laden(fall["zuvor"]) if fall["zuvor"] is not None else None
        alt = anwenden_i(copy.deepcopy(stand), abb, letzter, None, zu)
        neu = anwenden_i(stand, abb, aktuell, letzter, zu)
        if neu is None:
            return fehler("identitaet.team_unbekannt", [{"art": "identitaet.code", "code": "identitaet.team_unbekannt"}])
        einsicht, rollen = neu["einsicht"], neu
        if code is not None:
            zeilen.append({"art": "identitaet.code", "code": code})
        zeilen += wechsel_i(alt, neu)
    return {"code": None, "identitaet": code, "admins": stand["admins"], "einsicht": einsicht, "freigabe": rollen["freigabe"],
            "notfall": rollen["notfall"] if abb is not None else [], "gruppen": stand["gruppen"], "zeilen": zeilen,
            "schritte": schritte(stand), "freigaben": [freigabe_pruefen_i(abb, rollen, w) for w in fall["freigaben"]]}


def idt(*konten, erstellt="2026-12-18T11:55:00Z", bis="2026-12-18T12:10:00Z", personen=None, ids=None):
    """Eine Datei: je Konto (konto, [Gruppe, ...]); Plattform-Konto-ID aus SYSTEM_I, Person mit Aussteller und Subjekt."""
    personen = personen or [f"subjekt-{2001 + i}" for i in range(len(konten))]
    ids = ids or [SYSTEM_I[k] for k, _ in konten]
    return json.dumps({"fassung": 1, "anschluss": "verzeichnis-der-firma", "erstellt": erstellt, "gueltig_bis": bis,
                       "konten": [{"konto": k, "konto_id": i, "person": {"aussteller": AUSSTELLER_I, "subjekt": p},
                                   "gruppen": list(g)} for (k, g), p, i in zip(konten, personen, ids)]}, ensure_ascii=False)


DATEI_PQ = idt(("konto-p", [ADM_G]), ("konto-q", [TEAM_G]))
DATEI_OHNE_P = idt(("konto-p", []), ("konto-q", [TEAM_G]))
ADMIN_AENDERT = ("admin", "firma", "optionen.lokale_ca", True)
LOCKER = {"kundendaten": ["claude", "copilot"]}
TEAMREGEL = ("admin", "nutzer", "harnesses", LOCKER)
FAELLE_IDENTITAET = []


def fall_i(name, anforderungen, beschreibung, datei, schritte, kern, zuvor=None, admins=(), abb=ABB_I, jetzt=JETZT_I,
           freigaben=()):
    vorgabe = {"admins": list(admins), _L: []}
    if abb is not None:
        vorgabe["identitaet"] = abb
    FAELLE_IDENTITAET.append({"name": name, "anforderungen": anforderungen, "beschreibung": beschreibung,
                              "firma": FIRMA_I, "werte": WERTE_I, "zuordnung": ZU_I, "system": SYSTEM_I, "firmenvorgabe": vorgabe,
                              "jetzt": jetzt, "datei": datei, "zuvor": zuvor, "freigaben": list(freigaben),
                              "schritte": [S(w, *a) for w, a in schritte], "_kern": kern})


def codes_i(e):
    return [s["code"] for s in e["schritte"]]


fall_i("identitaet-admin-gruppe", ["A211", "A27", "A177"],
       "Firmenvorgabe ohne Kontenliste der Admins; die Datei meldet P in der Admin-Gruppe (ad-firma, S-1-5-21-7-1104) und Q in "
       "der Gruppe von Team A. P ändert eine Admin-Einstellung, Q nicht (ebenen.nicht_befugt, protokolliert)",
       DATEI_PQ, [(P_I, ADMIN_AENDERT), (Q_I, ADMIN_AENDERT)],
       [(lambda e: (e["code"], e["identitaet"], e["admins"]), (None, None, [P_I])),
        (codes_i, [None, "ebenen.nicht_befugt"])])
fall_i("identitaet-team-regel", ["A211", "A26"],
       "für Q gilt die Regel von Team A (harnesses für kundendaten nur copilot): Q lockert sie auf der eigenen Ebene nicht; P "
       "ist in keinem Team und darf denselben Wert setzen. Die Mitglieder von g-team-a kommen aus der Datei, nicht aus der "
       "Firmendatei",
       DATEI_PQ, [(Q_I, TEAMREGEL), (P_I, TEAMREGEL)],
       [(lambda e: e["gruppen"]["g-team-a"], [Q_I]), (codes_i, ["ebenen.lockerung", None])])
fall_i("identitaet-gruppe-umbenannt", ["A211", "A27"],
       "die Admin-Gruppe heißt jetzt anders, Quelle und Kennung sind gleich: P behält die Rolle (Anwenderanregung, Fall 1)",
       idt(("konto-p", [dict(ADM_G, name="wb-administratoren")])), [(P_I, ADMIN_AENDERT)],
       [(lambda e: e["admins"], [P_I]), (codes_i, [None])])
fall_i("identitaet-alter-name-neue-gruppe", ["A211", "A27"],
       "eine neue Gruppe trägt den alten Namen wb-admins, hat aber eine andere Kennung: P erhält die Rolle nicht (T4, Fall 2)",
       idt(("konto-p", [dict(ADM_G, kennung="S-1-5-21-7-9104")])), [(P_I, ADMIN_AENDERT)],
       [(lambda e: e["admins"], []), (codes_i, ["ebenen.nicht_befugt"])])
fall_i("identitaet-quellen-getrennt", ["A211", "A27"],
       "dieselbe Kennung und derselbe Name in einer anderen Quelle (oidc-firma) sind eine andere Gruppe: P erhält die Rolle "
       "nicht (T4, Fall 3)",
       idt(("konto-p", [dict(ADM_G, quelle=QUELLE_OIDC)])), [(P_I, ADMIN_AENDERT)],
       [(lambda e: e["admins"], []), (codes_i, ["ebenen.nicht_befugt"])])
fall_i("identitaet-entzug", ["A211", "A27"],
       "eine neue Datei nimmt P aus der Admin-Gruppe: P wird abgewiesen; eine Zeile identitaet.rolle mit Pseudonym, alter und "
       "neuer Rolle, ohne Konto, Kennung und Gruppennamen",
       DATEI_OHNE_P, [(P_I, ADMIN_AENDERT)],
       [(lambda e: e["zeilen"], [{"art": "identitaet.rolle", "wer": P_I, "alt": ["admin"], "neu": []}]),
        (codes_i, ["ebenen.nicht_befugt"])], zuvor=DATEI_PQ)
fall_i("identitaet-datei-fehlt", ["A211"],
       "die Abbildung verlangt die Datei, sie fehlt: identitaet.fehlt, keine Rechte aus der Datei, keinem gelingt die Änderung",
       None, [(P_I, ADMIN_AENDERT), (Q_I, ADMIN_AENDERT)],
       [(lambda e: (e["identitaet"], e["admins"]), ("identitaet.fehlt", [])),
        (codes_i, ["ebenen.nicht_befugt", "ebenen.nicht_befugt"])])
fall_i("identitaet-datei-kaputt", ["A211"],
       "die Datei ist kein JSON: identitaet.ungueltig, keinem gelingt die Änderung",
       "{\"fassung\": 1, ", [(P_I, ADMIN_AENDERT), (Q_I, ADMIN_AENDERT)],
       [(lambda e: (e["identitaet"], e["admins"]), ("identitaet.ungueltig", [])),
        (codes_i, ["ebenen.nicht_befugt", "ebenen.nicht_befugt"])])
fall_i("identitaet-datei-form", ["A211"],
       "ein Konto steht zweimal in der Datei: identitaet.ungueltig, keine Rechte",
       idt(("konto-p", [ADM_G]), ("konto-p", [])), [(P_I, ADMIN_AENDERT)],
       [(lambda e: e["identitaet"], "identitaet.ungueltig"), (codes_i, ["ebenen.nicht_befugt"])])
fall_i("identitaet-person-doppelt", ["A211"],
       "zwei Konten nennen dieselbe Kennung der Person: identitaet.ungueltig, keine Rechte",
       idt(("konto-p", [ADM_G]), ("konto-q", [ADM_G]), personen=["subjekt-2001", "subjekt-2001"]),
       [(P_I, ADMIN_AENDERT)],
       [(lambda e: e["identitaet"], "identitaet.ungueltig"), (codes_i, ["ebenen.nicht_befugt"])])
fall_i("identitaet-datei-abgelaufen", ["A211"],
       "die Zeit liegt nach gueltig_bis: identitaet.abgelaufen, keinem gelingt die Änderung",
       DATEI_PQ, [(P_I, ADMIN_AENDERT), (Q_I, ADMIN_AENDERT)],
       [(lambda e: (e["identitaet"], e["admins"]), ("identitaet.abgelaufen", [])),
        (codes_i, ["ebenen.nicht_befugt", "ebenen.nicht_befugt"])], jetzt="2026-12-18T12:10:00Z")
fall_i("identitaet-fehlt-entzieht-rechte", ["A211"],
       "die Datei war gültig und fehlt jetzt: P verliert das Admin-Recht ab sofort (Zeile identitaet.rolle); die Regel von "
       "Team A gilt für Q weiter aus der letzten gültigen Datei (Entscheid des Vertragsinhabers, 18.12.2026)",
       None, [(P_I, ADMIN_AENDERT), (Q_I, TEAMREGEL)],
       [(lambda e: [z["art"] for z in e["zeilen"]], ["identitaet.code", "identitaet.rolle"]),
        (codes_i, ["ebenen.nicht_befugt", "ebenen.lockerung"])], zuvor=DATEI_PQ)
fall_i("identitaet-gueltigkeit-zu-lang", ["A211"],
       "gueltig_bis liegt mehr als 15 Minuten nach erstellt (16 Minuten): identitaet.ungueltig, keine Rechte (Anwenderrückmeldung, "
       "Vorschlag 2)",
       idt(("konto-p", [ADM_G]), erstellt="2026-12-18T11:54:00Z", bis="2026-12-18T12:10:00Z"), [(P_I, ADMIN_AENDERT)],
       [(lambda e: e["identitaet"], "identitaet.ungueltig"), (codes_i, ["ebenen.nicht_befugt"])])
fall_i("identitaet-aus-der-zukunft", ["A211"],
       "erstellt liegt nach der Zeit der Prüfung: identitaet.ungueltig, keine Rechte",
       idt(("konto-p", [ADM_G]), erstellt="2026-12-18T12:01:00Z", bis="2026-12-18T12:10:00Z"), [(P_I, ADMIN_AENDERT)],
       [(lambda e: e["identitaet"], "identitaet.ungueltig"), (codes_i, ["ebenen.nicht_befugt"])])
fall_i("identitaet-konto-kollision", ["A211"],
       "die Datei nennt konto-p mit der Plattform-Konto-ID von konto-q: das System kennt konto-p anders, P erhält keine Rechte "
       "(Gegenprobe kollidierender Konten)",
       idt(("konto-p", [ADM_G]), ids=["uid-1002"]), [(P_I, ADMIN_AENDERT)],
       [(lambda e: (e["identitaet"], e["admins"]), (None, [])), (codes_i, ["ebenen.nicht_befugt"])])
fall_i("identitaet-konto-id-doppelt", ["A211"],
       "zwei Konten nennen dieselbe Plattform-Konto-ID: identitaet.ungueltig",
       idt(("konto-p", [ADM_G]), ("konto-q", []), ids=["uid-1001", "uid-1001"]), [(P_I, ADMIN_AENDERT)],
       [(lambda e: e["identitaet"], "identitaet.ungueltig"), (codes_i, ["ebenen.nicht_befugt"])])
fall_i("identitaet-mehrere-teams", ["A211", "A26"],
       "Q ist in Team A (kundendaten nur copilot) und Team B (kundendaten nur claude): beide Regeln gelten, nur verschärfend; "
       "Q setzt kundendaten auf copilot und wird abgelehnt, weil Team B es nicht erlaubt (Gegenprobe mehrerer Teams)",
       idt(("konto-p", [ADM_G]), ("konto-q", [TEAM_G, TEAM_B_G])),
       [(Q_I, ("admin", "nutzer", "harnesses", {"kundendaten": ["copilot"]})),
        (P_I, ("admin", "nutzer", "harnesses", {"kundendaten": ["copilot"]}))],
       [(lambda e: (e["gruppen"]["g-team-a"], e["gruppen"]["g-team-b"]), ([Q_I], [Q_I])),
        (codes_i, ["ebenen.lockerung", None])])
fall_i("identitaet-kontenliste-bleibt", ["A211", "A177"],
       "die Datei fehlt, die Kontenliste der Admins nennt konto-it: IT bleibt Admin, aber nur als Notfall (notfall nennt IT; jede "
       "Nutzung schreibt im Dienst admin.notfall), P nicht",
       None, [(IT_I, ADMIN_AENDERT), (P_I, ADMIN_AENDERT)],
       [(lambda e: (e["admins"], e["notfall"]), ([IT_I], [IT_I])), (codes_i, [None, "ebenen.nicht_befugt"])],
       admins=("konto-it",))
fall_i("identitaet-kontenliste-nur-notfall", ["A211", "A177"],
       "die Datei ist gültig und nennt P in der Admin-Gruppe; die Kontenliste nennt konto-it: mit gültiger Datei gelten nur ihre "
       "Admins, IT ist kein Admin (Nachtrag 18.12.2026, Regel 7)",
       DATEI_PQ, [(IT_I, ADMIN_AENDERT), (P_I, ADMIN_AENDERT)],
       [(lambda e: (e["admins"], e["notfall"]), ([P_I], [])), (codes_i, ["ebenen.nicht_befugt", None])],
       admins=("konto-it",))
ABB_FRG = dict(ABB_I, freigabe=[FRG_G], freigaberolle=True)
fall_i("identitaet-freigabe-option-aus", ["A211", "DI-L6"],
       "ohne die Option freigaberolle prüft die Rolle nichts: P (Admin) und Q (ohne Rolle) geben eine Freigabe wie heute",
       DATEI_PQ, [], [(lambda e: e["freigaben"], [None, None])], freigaben=(P_I, Q_I))
fall_i("identitaet-freigabe-mit-rolle", ["A211", "DI-L6"],
       "Option freigaberolle an, Q steht in der Gruppe fachfreigabe: Q hat die Rolle freigabe und gibt die Freigabe",
       idt(("konto-p", [ADM_G]), ("konto-q", [FRG_G])), [],
       [(lambda e: (e["freigabe"], e["freigaben"]), ([Q_I], [None]))], abb=ABB_FRG, freigaben=(Q_I,))
fall_i("identitaet-freigabe-ohne-rolle", ["A211", "DI-L6"],
       "Option freigaberolle an, P ist Admin, aber nicht in der Gruppe fachfreigabe: keine Freigabe, dienst.freigaberolle_fehlt; "
       "admin allein reicht nicht",
       idt(("konto-p", [ADM_G]), ("konto-q", [FRG_G])), [],
       [(lambda e: (e["admins"], e["freigaben"]), ([P_I], ["dienst.freigaberolle_fehlt"]))], abb=ABB_FRG, freigaben=(P_I,))
fall_i("identitaet-freigabe-niemand", ["A211", "DI-L6"],
       "Option freigaberolle an, aber niemand steht in der Gruppe fachfreigabe: keine Freigabe für P und Q, "
       "dienst.freigaberolle_fehlt",
       DATEI_PQ, [], [(lambda e: (e["freigabe"], e["freigaben"]), ([], ["dienst.freigaberolle_fehlt"] * 2))],
       abb=ABB_FRG, freigaben=(P_I, Q_I))
fall_i("identitaet-freigabe-ohne-datei", ["A211", "DI-L6"],
       "Option freigaberolle an, die Datei fehlt: niemand hat die Rolle, keine Freigabe",
       None, [], [(lambda e: (e["identitaet"], e["freigaben"]), ("identitaet.fehlt", ["dienst.freigaberolle_fehlt"]))],
       abb=ABB_FRG, freigaben=(P_I,))
fall_i("identitaet-freigaberolle-ohne-datei", ["A211"],
       "die Option freigaberolle mit datei false: firmenvorgabe.ladefehler, weil niemand die Rolle haben könnte",
       None, [(P_I, ADMIN_AENDERT)],
       [(lambda e: (e["code"], e["freigaben"]), (LADEFEHLER, ["dienst.vorgabe_ungueltig"]))],
       abb=dict(ABB_I, datei=False, freigaberolle=True), freigaben=(P_I,))
fall_i("identitaet-freigabe-vorgabe-ungueltig", ["A211", "DI-L6"],
       "die Firmenvorgabe ist konfiguriert, aber ungültig (ein fremder Schlüssel in identitaet), ohne die Option freigaberolle: "
       "keine Freigabe, dienst.vorgabe_ungueltig; eine kaputte Vorgabe schaltet die Option nie still ab (Entscheid 18.12.2026)",
       DATEI_PQ, [], [(lambda e: (e["code"], e["freigaben"]), (LADEFEHLER, ["dienst.vorgabe_ungueltig"] * 2))],
       abb=dict(ABB_I, x=1), freigaben=(P_I, Q_I))
fall_i("identitaet-einsicht", ["A211", "A103"],
       "R steht in der Gruppe der Revision: R hat die Rolle einsicht, aber kein Admin-Recht",
       idt(("konto-r", [REV_G])), [(R_I, ADMIN_AENDERT)],
       [(lambda e: (e["einsicht"], e["admins"]), ([R_I], [])), (codes_i, ["ebenen.nicht_befugt"])])
fall_i("identitaet-unterstrich", ["A211", "A26"],
       "ein Konto mit _ am Anfang in der Admin-Gruppe ist kein Admin (wie in der Kontenliste, OPEN 11); ein Konto ohne "
       "Pseudonym auch nicht",
       idt(("_svc", [ADM_G]), ("konto-fremd", [ADM_G])), [],
       [(lambda e: (e["identitaet"], e["admins"]), (None, []))])
fall_i("identitaet-team-unbekannt", ["A211"],
       "teams nennt eine Kennung, die keine Gruppe der Ebene ist: identitaet.team_unbekannt, die Firmenvorgabe ist ungültig",
       DATEI_PQ, [(P_I, ADMIN_AENDERT)],
       [(lambda e: (e["code"], e["admins"]), ("identitaet.team_unbekannt", None)), (codes_i, ["ebenen.nicht_befugt"])],
       abb=dict(ABB_I, teams=[dict(TEAM_G, gruppe="g-unbekannt")]))
fall_i("identitaet-abbildung-ungueltig", ["A211"],
       "das Feld identitaet der Firmenvorgabe hat einen fremden Schlüssel: firmenvorgabe.ladefehler",
       DATEI_PQ, [(P_I, ADMIN_AENDERT)],
       [(lambda e: e["code"], LADEFEHLER), (codes_i, ["ebenen.nicht_befugt"])], abb=dict(ABB_I, konten=[]))
fall_i("identitaet-abbildung-nur-name", ["A211"],
       "die Abbildung nennt die Admin-Gruppe nur mit ihrem Namen, ohne Quelle und Kennung: firmenvorgabe.ladefehler (T4: eine "
       "Rolle bindet nie an einen Namen)",
       DATEI_PQ, [(P_I, ADMIN_AENDERT)],
       [(lambda e: e["code"], LADEFEHLER), (codes_i, ["ebenen.nicht_befugt"])], abb=dict(ABB_I, admins=["wb-admins"]))
fall_i("identitaet-datei-aus", ["A211"],
       "datei ist false: das Produkt liest keine Datei, P ist kein Admin, es gibt keinen Code",
       DATEI_PQ, [(P_I, ADMIN_AENDERT)],
       [(lambda e: (e["identitaet"], e["admins"]), (None, [])), (codes_i, ["ebenen.nicht_befugt"])],
       abb=dict(ABB_I, datei=False))


def verboten_i(f):
    """Was nie in einer Zeile steht (15.23.4 Regel 4): Konten, Kennungen von Personen und Gruppen, Gruppennamen, Quellen."""
    aus = set(f["zuordnung"])
    for text in (f["datei"], f["zuvor"]):
        try:
            d = json.loads(text) if text else None
        except ValueError:
            d = None
        for k in (d or {}).get("konten", []):
            aus |= {k["konto"], k["konto_id"], k["person"]["aussteller"], k["person"]["subjekt"]}
            for g in k["gruppen"]:
                aus |= {g["quelle"], g["kennung"], g.get("name", g["kennung"])}
    return aus


def bauen_identitaet():
    fehler, ausgabe = [], []
    for f in FAELLE_IDENTITAET:
        erg = lauf_identitaet(f)
        for prob, soll in f["_kern"]:
            ist = prob(erg)
            if ist != soll:
                fehler.append(f"{f['name']}: Referenz {ist!r}, Tabelle {soll!r}")
        zeilen = json.dumps(erg["zeilen"] + [s["zeile"] for s in erg["schritte"]], ensure_ascii=False)
        for verboten in sorted(verboten_i(f)):
            if verboten in zeilen:
                fehler.append(f"{f['name']}: {verboten} steht in einer Zeile")
        ausgabe.append((f["name"], {k: v for k, v in f.items() if not k.startswith("_")}, dict(name=f["name"], **erg)))
    return fehler, ausgabe


# --- Grenze je Datei je Art und Ort (README Abschnitt 15.27; Vertrag wissensquellen 4.7) ------------------------------------
# Referenz von regelebenen::quellengrenzen::wirksam. Die Fälle stehen in faelle-ausstehend/ und erwartet-ausstehend/: Der Schlüssel
# `wissensquellen.grenzen` ist noch nicht im Katalog (15.1), und kein Rust-Test liest diese Ordner. Der Schlüssel steht darum nicht in
# KATALOG; ein Eintrag dort änderte die Sicht jedes Falls zu setzen und sicht. Die Prüfung der Form steht hier und in pruefen.py je für sich.

GR_SCHLUESSEL = "wissensquellen.grenzen"
GR_ARTEN = ("dokumentablage", "fachportal", "git-repo", "markdown-vault", "planung", "tickets", "vektorindex", "wiki")
GR_ZUGAENGE = ("git", "index", "mcp", "versionsverwaltung")
GR_UNTEN, GR_OBEN, GR_ORTE_MAX, GR_ORT_BYTES = 1024, 16777216, 1024, 2048
GR_STEUER = re.compile(r"[\x00-\x1f\x7f]")


def gr_zahl(x):
    return ist_ganzzahl(x) and GR_UNTEN <= x <= GR_OBEN


def gr_gueltig(wert):
    """Form von wissensquellen.grenzen (Abschnitt 15.27): {}, oder arten und orte, beide wahlfrei; ein Ort (zugang, ort) nur einmal, byte-genau."""
    if not isinstance(wert, dict) or not set(wert) <= {"arten", "orte"}:
        return False
    arten, orte = wert.get("arten", {}), wert.get("orte", [])
    if not isinstance(arten, dict) or not isinstance(orte, list) or len(orte) > GR_ORTE_MAX:
        return False
    for a, g in arten.items():
        if a not in GR_ARTEN or not isinstance(g, dict) or set(g) != {"datei_max"} or not gr_zahl(g["datei_max"]):
            return False
    gesehen = set()
    for e in orte:
        if not isinstance(e, dict) or set(e) != {"zugang", "ort", "datei_max"} or e["zugang"] not in GR_ZUGAENGE:
            return False
        o = e["ort"]
        if not isinstance(o, str) or not 1 <= len(o.encode("utf-8")) <= GR_ORT_BYTES or GR_STEUER.search(o) or not gr_zahl(e["datei_max"]):
            return False
        if (e["zugang"], o) in gesehen:
            return False
        gesehen.add((e["zugang"], o))
    return True


def gr_wirksam(stand):
    """Code oder None und die Eingabe grenzen für wissensquellen: nur die Ebene firma zählt; arten nach dem Schlüssel und orte nach
    zugang und ort sortiert, byte-genau; ohne Wert {"arten": {}, "orte": []}. Ein Wert der Firma, der die Form verletzt oder null ist,
    ergibt ebenen.wert_ungueltig."""
    firma = stand["werte"]["firma"]
    leer = {"arten": {}, "orte": []}
    if GR_SCHLUESSEL not in firma:
        return {"code": None, "grenzen": leer}
    wert = firma[GR_SCHLUESSEL]
    if not gr_gueltig(wert):
        return {"code": "ebenen.wert_ungueltig", "grenzen": None}
    arten = {a: {"datei_max": g["datei_max"]} for a, g in sorted(wert.get("arten", {}).items(), key=lambda kv: kv[0].encode("utf-8"))}
    orte = sorted((dict(e) for e in wert.get("orte", [])), key=lambda e: (e["zugang"].encode("utf-8"), e["ort"].encode("utf-8")))
    return {"code": None, "grenzen": {"arten": arten, "orte": orte}}


FAELLE_GR = []


def fall_gr(name, beschreibung, stand, soll):
    FAELLE_GR.append({"name": name, "anforderungen": ["Q23"], "beschreibung": beschreibung, "stand": stand, "_soll": soll})


def GRO(zugang, ort, n):
    return {"zugang": zugang, "ort": ort, "datei_max": n}


def GRA(n):
    return {"datei_max": n}


GR_LEER = {"arten": {}, "orte": []}
GR_URL = "https://git.example.org/team/werkzeug"
GR_UNGUELTIG = "ebenen.wert_ungueltig"


def _gr(firma_wert, **ebenen):
    return stand_lauf(firma={GR_SCHLUESSEL: firma_wert}, **ebenen)


fall_gr("grenzen-kein-eintrag", "keine Ebene trägt wissensquellen.grenzen: beide Teile sind leer, für wissensquellen gilt die Vorgabe",
        stand_lauf(), {"code": None, "grenzen": GR_LEER})
fall_gr("grenzen-leeres-objekt", "die Firma trägt {}: dasselbe wie kein Eintrag", _gr({}), {"code": None, "grenzen": GR_LEER})
fall_gr("grenzen-nur-arten", "nur arten: orte bleibt leer; die Arten stehen nach ihrem Schlüssel sortiert",
        _gr({"arten": {"wiki": GRA(65536), "git-repo": GRA(4096)}}),
        {"code": None, "grenzen": {"arten": {"git-repo": GRA(4096), "wiki": GRA(65536)}, "orte": []}})
fall_gr("grenzen-nur-orte", "nur orte: arten bleibt leer; die Orte stehen nach zugang und ort sortiert",
        _gr({"orte": [GRO("mcp", "wiki", 8192), GRO("git", GR_URL, 4096)]}),
        {"code": None, "grenzen": {"arten": {}, "orte": [GRO("git", GR_URL, 4096), GRO("mcp", "wiki", 8192)]}})
fall_gr("grenzen-art-und-ort", "Art und Ort zugleich: beide gehen unverändert weiter; welche Grenze gilt, rechnet wissensquellen (Ort vor Art vor Vorgabe)",
        _gr({"arten": {"git-repo": GRA(4096)}, "orte": [GRO("git", GR_URL, 8192)]}),
        {"code": None, "grenzen": {"arten": {"git-repo": GRA(4096)}, "orte": [GRO("git", GR_URL, 8192)]}})
fall_gr("grenzen-rand", "1024 und 16777216 gelten, auch eine Art und ein Ort mit demselben Wert",
        _gr({"arten": {"markdown-vault": GRA(1024), "planung": GRA(16777216)}, "orte": [GRO("versionsverwaltung", "https://dokumente.example.org/ablage", 1024)]}),
        {"code": None, "grenzen": {"arten": {"markdown-vault": GRA(1024), "planung": GRA(16777216)},
                                   "orte": [GRO("versionsverwaltung", "https://dokumente.example.org/ablage", 1024)]}})
fall_gr("grenzen-alle-arten-und-zugaenge", "jede der acht Arten und jeder der vier Zugänge ist erlaubt",
        _gr({"arten": {a: GRA(2048) for a in GR_ARTEN}, "orte": [GRO(z, "ort-" + z, 2048) for z in reversed(GR_ZUGAENGE)]}),
        {"code": None, "grenzen": {"arten": {a: GRA(2048) for a in GR_ARTEN}, "orte": [GRO(z, "ort-" + z, 2048) for z in GR_ZUGAENGE]}})
fall_gr("grenzen-zwei-schreibweisen", "zwei Schreibweisen desselben Orts (Port 443 und ohne): der Katalog vergleicht byte-genau und nimmt beide; "
        "wissensquellen lehnt das Paar mit grenzen-form ab (Abschnitt 15.27, Prüfung)",
        _gr({"orte": [GRO("git", GR_URL + ":443", 4096), GRO("git", GR_URL, 8192)]}),
        {"code": None, "grenzen": {"arten": {}, "orte": [GRO("git", GR_URL, 8192), GRO("git", GR_URL + ":443", 4096)]}})
_orte_voll = [GRO("git", f"https://git.example.org/team/r{i:04d}", 2048 + i) for i in range(GR_ORTE_MAX)]
fall_gr("grenzen-orte-voll", "1024 Orte gelten, in der Eingabe absteigend und in der Ausgabe aufsteigend",
        _gr({"orte": list(reversed(_orte_voll))}), {"code": None, "grenzen": {"arten": {}, "orte": _orte_voll}})
fall_gr("grenzen-orte-zu-viele", "1025 Orte: ebenen.wert_ungueltig",
        _gr({"orte": _orte_voll + [GRO("git", "https://git.example.org/team/r1024", 4096)]}), {"code": GR_UNGUELTIG, "grenzen": None})
fall_gr("grenzen-gruppe-zaehlt-nicht", "ein Wert auf einer Gruppe und beim Nutzer wirkt nicht, auch kein ungültiger; es gilt der Wert der Firma",
        _gr({"arten": {"git-repo": GRA(4096)}},
            gruppen={"g-eins": {GR_SCHLUESSEL: {"arten": {"git-repo": GRA(16777216)}}}},
            nutzer={U: {GR_SCHLUESSEL: {"arten": {"git-repo": GRA(5)}}}}),
        {"code": None, "grenzen": {"arten": {"git-repo": GRA(4096)}, "orte": []}})
fall_gr("grenzen-gruppe-ohne-firma", "die Firma trägt keinen Wert, die Gruppe einen: keine Grenze; die Gruppe setzt keine",
        stand_lauf(gruppen={"g-eins": {GR_SCHLUESSEL: {"arten": {"wiki": GRA(2048)}}}}), {"code": None, "grenzen": GR_LEER})
fall_gr("grenzen-wert-null", "die Firma trägt null: ebenen.wert_ungueltig (setzen speichert nie null)", _gr(None), {"code": GR_UNGUELTIG, "grenzen": None})
fall_gr("grenzen-kein-objekt", "die Firma trägt eine Liste: ebenen.wert_ungueltig", _gr([]), {"code": GR_UNGUELTIG, "grenzen": None})
fall_gr("grenzen-schluessel-fremd", "ein dritter Schlüssel neben arten und orte: ebenen.wert_ungueltig",
        _gr({"arten": {}, "datei_max": 4096}), {"code": GR_UNGUELTIG, "grenzen": None})
fall_gr("grenzen-art-unbekannt", "eine Art, die es nicht gibt: ebenen.wert_ungueltig",
        _gr({"arten": {"kalender": GRA(4096)}}), {"code": GR_UNGUELTIG, "grenzen": None})
fall_gr("grenzen-art-ohne-datei-max", "eine Art ohne datei_max: ebenen.wert_ungueltig",
        _gr({"arten": {"git-repo": {}}}), {"code": GR_UNGUELTIG, "grenzen": None})
fall_gr("grenzen-art-feld-fremd", "eine Art mit einem fremden Feld neben datei_max: ebenen.wert_ungueltig",
        _gr({"arten": {"git-repo": {"datei_max": 4096, "zeilen_max": 10}}}), {"code": GR_UNGUELTIG, "grenzen": None})
fall_gr("grenzen-art-kein-objekt", "der Wert einer Art ist eine Zahl: ebenen.wert_ungueltig",
        _gr({"arten": {"git-repo": 4096}}), {"code": GR_UNGUELTIG, "grenzen": None})
fall_gr("grenzen-zu-klein", "1023 Byte liegen unter 1024: ebenen.wert_ungueltig",
        _gr({"arten": {"git-repo": GRA(1023)}}), {"code": GR_UNGUELTIG, "grenzen": None})
fall_gr("grenzen-zu-gross", "16777217 Byte liegen über 16 MiB: ebenen.wert_ungueltig",
        _gr({"orte": [GRO("git", GR_URL, 16777217)]}), {"code": GR_UNGUELTIG, "grenzen": None})
fall_gr("grenzen-null", "0 Byte: ebenen.wert_ungueltig", _gr({"arten": {"wiki": GRA(0)}}), {"code": GR_UNGUELTIG, "grenzen": None})
fall_gr("grenzen-zahl-als-text", "datei_max als Text: ebenen.wert_ungueltig", _gr({"arten": {"wiki": GRA("4096")}}), {"code": GR_UNGUELTIG, "grenzen": None})
fall_gr("grenzen-zahl-mit-bruch", "datei_max als Zahl mit Nachkommastelle (4096.0): ebenen.wert_ungueltig, nur ganze Zahlen",
        _gr({"arten": {"wiki": GRA(4096.0)}}), {"code": GR_UNGUELTIG, "grenzen": None})
fall_gr("grenzen-zahl-wahrheitswert", "datei_max als Wahrheitswert: ebenen.wert_ungueltig", _gr({"arten": {"wiki": GRA(True)}}),
        {"code": GR_UNGUELTIG, "grenzen": None})
fall_gr("grenzen-ort-zugang-unbekannt", "ein Zugang, den es nicht gibt: ebenen.wert_ungueltig",
        _gr({"orte": [GRO("ftp", GR_URL, 4096)]}), {"code": GR_UNGUELTIG, "grenzen": None})
fall_gr("grenzen-ort-ohne-datei-max", "ein Ort ohne datei_max: ebenen.wert_ungueltig",
        _gr({"orte": [{"zugang": "git", "ort": GR_URL}]}), {"code": GR_UNGUELTIG, "grenzen": None})
fall_gr("grenzen-ort-feld-fremd", "ein Ort mit einem fremden Feld: ebenen.wert_ungueltig",
        _gr({"orte": [dict(GRO("git", GR_URL, 4096), datenklasse="intern")]}), {"code": GR_UNGUELTIG, "grenzen": None})
fall_gr("grenzen-ort-leer", "ein leerer Ort: ebenen.wert_ungueltig", _gr({"orte": [GRO("mcp", "", 4096)]}), {"code": GR_UNGUELTIG, "grenzen": None})
fall_gr("grenzen-ort-steuerzeichen", "ein Ort mit Zeilenende am Ende: ebenen.wert_ungueltig",
        _gr({"orte": [GRO("mcp", "wiki\n", 4096)]}), {"code": GR_UNGUELTIG, "grenzen": None})
fall_gr("grenzen-ort-rand", "ein Ort von genau 2048 Byte gilt (mit Mehrbyte-Zeichen: 2046 ASCII und ein Zeichen zu zwei Byte)",
        _gr({"orte": [GRO("mcp", "a" * 2046 + "\u00e4", 4096)]}),
        {"code": None, "grenzen": {"arten": {}, "orte": [GRO("mcp", "a" * 2046 + "\u00e4", 4096)]}})
fall_gr("grenzen-ort-zu-lang", "ein Ort von 2049 Byte: ebenen.wert_ungueltig (Bytes, nicht Zeichen)",
        _gr({"orte": [GRO("mcp", "a" * 2047 + "\u00e4", 4096)]}), {"code": GR_UNGUELTIG, "grenzen": None})
fall_gr("grenzen-ort-doppelt", "derselbe Zugang und Ort zweimal, byte-gleich: ebenen.wert_ungueltig",
        _gr({"orte": [GRO("git", GR_URL, 4096), GRO("git", GR_URL, 8192)]}), {"code": GR_UNGUELTIG, "grenzen": None})
fall_gr("grenzen-ort-gleich-anderer-zugang", "derselbe Text bei zwei Zugängen sind zwei Orte: gültig",
        _gr({"orte": [GRO("mcp", "wiki", 4096), GRO("index", "wiki", 8192)]}),
        {"code": None, "grenzen": {"arten": {}, "orte": [GRO("index", "wiki", 8192), GRO("mcp", "wiki", 4096)]}})
fall_gr("grenzen-arten-kein-objekt", "arten als Liste: ebenen.wert_ungueltig", _gr({"arten": []}), {"code": GR_UNGUELTIG, "grenzen": None})
fall_gr("grenzen-orte-kein-array", "orte als Objekt: ebenen.wert_ungueltig", _gr({"orte": {}}), {"code": GR_UNGUELTIG, "grenzen": None})


def bauen_grenzen():
    fehler, ausgabe = [], []
    for f in FAELLE_GR:
        erg = gr_wirksam(f["stand"])
        if erg != f["_soll"]:
            fehler.append(f"{f['name']}: Referenz {erg!r}, Tabelle {f['_soll']!r}")
        ausgabe.append((f["name"], {k: v for k, v in f.items() if not k.startswith("_")}, erg))
    return fehler, ausgabe


# --- Vorschau einer Kandidatenfassung (A216; README Abschnitt 15.28) ---------------------------------------------------------------
# Referenz von regelebenen::vorschau::vorschau und anwenden_pruefen. Ein Stand ist die Form von Abschnitt 15.3; ein Kontext hat
# person, team, kunde oder projekt. Die Fälle stehen in faelle-vorschau/ und erwartet-vorschau/.

VS_GAST = "ps_00000000000000000000000000000000"
VS_PRUEFER = "ps_ffffffffffffffffffffffffffffffff"
VS_MAX = 256


def vs_summe(stand):
    wert = {"klassen": stand["klassen"], "admins": stand["admins"],
            "gruppen": [[g, m] for g, m in stand["gruppen"].items()],
            "gruppennamen": [[g, n] for g, n in stand.get("gruppennamen", {}).items()],
            "werte": stand["werte"]}
    return kanonisch_hash(wert)


def vs_ohne_gast(stand):
    s = copy.deepcopy(stand)
    s["admins"] = [a for a in s["admins"] if a != VS_GAST]
    s["gruppen"] = {g: [x for x in m if x != VS_GAST] for g, m in s["gruppen"].items()}
    s["werte"]["nutzer"].pop(VS_GAST, None)
    return s


def vs_sicht(stand, k):
    if "person" in k:
        return sicht(stand, k["person"])["einstellungen"]
    s = vs_ohne_gast(stand)
    if "team" in k and k["team"] in s["gruppen"]:
        s["gruppen"][k["team"]].append(VS_GAST)
    return sicht(s, VS_GAST)["einstellungen"]


def vs_gebunden(k, einst):
    aus = []

    def wert_von(s):
        return einst[s]["wert"]

    def budget(art, kennung):
        for b in wert_von("kosten.budgets"):
            if b.get(art) == kennung:
                return b["grenze"]
        return None

    def nimm(s, art, kennung, wert):
        aus.append((f"{s}/{art}/{kennung}", wert, einst[s]["herkunft"]))

    if "kunde" in k:
        nimm("optionen.ki_kennzeichnung", "kunde", k["kunde"], wert_von("optionen.ki_kennzeichnung").get(k["kunde"]))
        nimm("kosten.budgets", "kunde", k["kunde"], budget("kunde", k["kunde"]))
    if "projekt" in k:
        nimm("kosten.kunden", "projekt", k["projekt"], wert_von("kosten.kunden").get(k["projekt"]))
        nimm("kosten.budgets", "projekt", k["projekt"], budget("projekt", k["projekt"]))
    return aus


def vs_wirkung(schluessel, vorher, nachher):
    lockerer = lockert_firma(schluessel, vorher, nachher)
    strenger = lockert_firma(schluessel, nachher, vorher)
    if lockerer and not strenger:
        return "lockerer"
    if strenger and not lockerer:
        return "strenger"
    return "geaendert"


def vs_wirkung_budget(vorher, nachher):
    if vorher is None and nachher is not None:
        return "strenger"
    if vorher is not None and nachher is None:
        return "lockerer"
    if vorher is not None and nachher < vorher:
        return "strenger"
    if vorher is not None and nachher > vorher:
        return "lockerer"
    return "geaendert"


def vs_aenderungen(aktiv, kandidat, k, bereich):
    alt, neu = vs_sicht(aktiv, k), vs_sicht(kandidat, k)
    aus = []
    for s in KATALOG:
        if alt[s]["wert"] == neu[s]["wert"] or (s == _L and bereich != "firma"):
            continue
        aus.append({"schluessel": s,
                    "vorher": {"wert": alt[s]["wert"], "herkunft": alt[s]["herkunft"]},
                    "nachher": {"wert": neu[s]["wert"], "herkunft": neu[s]["herkunft"]},
                    "wirkung": vs_wirkung(s, alt[s]["wert"], neu[s]["wert"]), "regel": KATALOG[s]["richtung"]})
    for (name, vor, vh), (_, nach, nh) in zip(vs_gebunden(k, alt), vs_gebunden(k, neu)):
        if vor != nach:
            w = vs_wirkung_budget(vor, nach) if name.startswith("kosten.budgets/") else "geaendert"
            aus.append({"schluessel": name, "vorher": {"wert": vor, "herkunft": vh}, "nachher": {"wert": nach, "herkunft": nh},
                        "wirkung": w, "regel": "nur_firma"})
    return aus


def vs_kontext_gueltig(k):
    if not isinstance(k, dict) or not k or any(f not in ("person", "team", "kunde", "projekt") for f in k):
        return False
    if any(not isinstance(v, str) for v in k.values()) or ("person" in k and "team" in k):
        return False
    return ((("person" not in k) or PSEUDONYM.match(k["person"]) is not None)
            and all(f not in k or KENNUNG.match(k[f]) is not None for f in ("team", "kunde", "projekt")))


def vs_kandidat(kandidat):
    """(ebene, schluessel, code) des ersten Werts, den setzen ablehnt, sonst None (README 15.28.5, Stufe 4)."""
    probe = copy.deepcopy(kandidat)
    probe["admins"] = [VS_PRUEFER]
    probe["werte"] = {"firma": {}, "gruppen": {}, "nutzer": {}}
    w = kandidat["werte"]
    gruppen = list(kandidat["gruppen"]) + sorted(g for g in w["gruppen"] if g not in kandidat["gruppen"])
    plaetze = [("firma", VS_PRUEFER, w["firma"])]
    plaetze += [(f"gruppe {g}", VS_PRUEFER, w["gruppen"][g]) for g in gruppen if g in w["gruppen"]]
    plaetze += [("nutzer", p, w["nutzer"][p]) for p in sorted(w["nutzer"])]
    for ebene, wer, platz in plaetze:
        for s in sorted(platz, key=lambda x: (x.startswith("sitzung."), x)):
            bereich = KATALOG[s]["bereich"] if s in KATALOG else "admin"
            if platz[s] is None:
                code = "ebenen.wert_ungueltig"
            else:
                code = setzen(probe, wer, bereich, ebene, s, platz[s])["code"]
            if code is not None:
                return ebene.split(" ")[0], s, code
    return None


def vs_sieht(aktiv, bereich, k):
    if bereich == "firma":
        return True
    teams = bereich["teams"]
    if "team" in k:
        return k["team"] in teams
    if "person" in k:
        return any(k["person"] in aktiv["gruppen"].get(t, []) for t in teams)
    return False


def vorschau_ref(fall):
    aktiv, kandidat, wer, bereich, kontexte = (fall["aktiv"], fall["kandidat"], fall["wer"], fall["bereich"], fall["kontexte"])
    if wer not in aktiv["admins"]:
        return {"fehler": {"code": "vorschau.nicht_befugt"}}
    if not isinstance(kontexte, list) or not 1 <= len(kontexte) <= VS_MAX:
        return {"fehler": {"code": "vorschau.anzahl"}}
    teams = set(aktiv["gruppen"]) | set(kandidat["gruppen"])
    for i, k in enumerate(kontexte):
        if not vs_kontext_gueltig(k) or ("team" in k and k["team"] not in teams):
            return {"fehler": {"code": "vorschau.kontext_ungueltig", "index": i}}
    f = vs_kandidat(kandidat)
    if f is not None:
        return {"fehler": {"code": "vorschau.kandidat_ungueltig", "ebene": f[0], "schluessel": f[1], "grund": f[2]}}
    sichtbar = [k for k in kontexte if vs_sieht(aktiv, bereich, k)]
    erg = {"bericht": {"aktiv": vs_summe(aktiv), "kandidat": vs_summe(kandidat),
                       "nicht_einsehbar": len(kontexte) - len(sichtbar),
                       "kontexte": [{"kontext": k, "aenderungen": vs_aenderungen(aktiv, kandidat, k, bereich)} for k in sichtbar]}}
    if "jetzt" in fall:
        j = fall["jetzt"]
        erg["anwenden"] = ("vorschau.veraltet" if vs_summe(j["aktiv"]) != vs_summe(aktiv)
                           else "vorschau.kandidat_anders" if vs_summe(j["kandidat"]) != vs_summe(kandidat) else None)
    return erg


FAELLE_VS = []


def fall_vs(name, anforderungen, beschreibung, aktiv, kandidat, kontexte, soll, wer=ADM, bereich="firma", jetzt=None):
    f = {"name": name, "anforderungen": anforderungen, "beschreibung": beschreibung, "aktiv": aktiv, "kandidat": kandidat,
         "wer": wer, "bereich": bereich, "kontexte": kontexte}
    if jetzt is not None:
        f["jetzt"] = jetzt
    FAELLE_VS.append(dict(f, _soll=soll))


def vs_aend(e, i=0):
    return e["bericht"]["kontexte"][i]["aenderungen"]


def vs_nur(e):
    """Aus jeder Änderung des ersten Kontexts Schlüssel, Wirkung, Wert vorher und Wert nachher."""
    return [[a["schluessel"], a["wirkung"], a["vorher"]["wert"], a["nachher"]["wert"]] for a in vs_aend(e)]


def vs_fehler(e):
    return e["fehler"]


SP_X = "rm -rf"
fall_vs("vorschau-projekt-entfernt-sperre-firma-bleibt", ["A216", "A26", "T3"],
        "eine Gruppe nimmt einen Eintrag der Sperrliste weg, den die Firma auch setzt: die Vorschau zeigt keine Änderung, der Eintrag "
        "gilt für die Person und für das Team weiter (Fall des Issues: Projekt entfernt die Sperre, der Kunde verbietet weiter)",
        stand_lauf(firma={"gate.sperrliste": [SP_X]}, gruppen={"g-eins": {"gate.sperrliste": [SP_X]}}),
        stand_lauf(firma={"gate.sperrliste": [SP_X]}),
        [{"person": U}, {"team": "g-eins"}],
        [(lambda e: [k["aenderungen"] for k in e["bericht"]["kontexte"]], [[], []]),
         (lambda e: e["bericht"]["nicht_einsehbar"], 0)])
fall_vs("vorschau-einzige-sperre-faellt", ["A216", "T3"],
        "ein Entwurf nimmt die einzige wirksame Sperre weg: der Bericht zeigt die Öffnung (lockerer), vorher die Sperre, nachher keine",
        stand_lauf(firma={"gate.sperrliste": [SP_X]}), stand_lauf(),
        [{"person": U}],
        [(vs_nur, [["gate.sperrliste", "lockerer", [SP_X], []]])])
fall_vs("vorschau-neue-sperre-der-gruppe", ["A216", "T3"],
        "eine Gruppe setzt eine neue Sperre: strenger, die Herkunft nachher ist die Gruppe; die andere Gruppe bleibt unberührt",
        stand_lauf(), stand_lauf(gruppen={"g-eins": {"gate.sperrliste": [SP_X]}}),
        [{"person": U}, {"person": V}],
        [(vs_nur, [["gate.sperrliste", "strenger", [], [SP_X]]]),
         (lambda e: vs_aend(e)[0]["nachher"]["herkunft"], "gruppe g-eins"),
         (lambda e: vs_aend(e, 1), [])])
fall_vs("vorschau-person-wechselt-die-gruppe", ["A216", "A26"],
        "eine Person wechselt in der Kandidatenfassung die Gruppe: für sie gelten die Regeln der neuen Gruppe, die freie Wahl hat "
        "keine Ordnung und heißt geaendert",
        stand_lauf(gruppen={"g-eins": {"terminal.schriftgroesse": 15}}),
        {"klassen": ["oeffentlich", "intern", "kundendaten"], "admins": [ADM, ADM2], "gruppen": {"g-eins": [], "g-zwei": [U, V]},
         "werte": {"firma": {}, "gruppen": {"g-eins": {"terminal.schriftgroesse": 15}}, "nutzer": {}}},
        [{"person": U}],
        [(vs_nur, [["terminal.schriftgroesse", "geaendert", 15, 13]])])
fall_vs("vorschau-team-gedachtes-mitglied", ["A216", "A26"],
        "ein Team ist ein gedachtes Mitglied der Gruppe: es sieht Firma und Gruppe, nie den Wert einer Person",
        stand_lauf(), stand_lauf(gruppen={"g-eins": {"terminal.schriftgroesse": 20}},
                                 nutzer={"ps_00000000000000000000000000000c09": {"terminal.schriftgroesse": 30}}),
        [{"team": "g-eins"}, {"team": "g-zwei"}],
        [(vs_nur, [["terminal.schriftgroesse", "geaendert", 13, 20]]), (lambda e: vs_aend(e, 1), [])])
fall_vs("vorschau-kunde-projekt-gebunden", ["A216", "A86"],
        "Werte, die an einem Projekt oder Kunden hängen: der Kunde des Projekts wechselt (geaendert), das Budget des Projekts und das "
        "des Kunden kommen neu (strenger); die Schlüssel tragen Art und Kennung",
        stand_lauf(firma={"kosten.kunden": {"p-eins": "k-eins"}}),
        stand_lauf(firma={"kosten.kunden": {"p-eins": "k-zwei"}, "kosten.preise": {"waehrung": "EUR", "einheit": 2, "routen": {}},
                          "kosten.budgets": [{"projekt": "p-eins", "grenze": 500}, {"kunde": "k-zwei", "grenze": 900}]}),
        [{"projekt": "p-eins", "kunde": "k-zwei"}],
        [(lambda e: sorted((a["schluessel"], a["wirkung"], a["vorher"]["wert"], a["nachher"]["wert"])
                           for a in vs_aend(e) if "/" in a["schluessel"]),
          [("kosten.budgets/kunde/k-zwei", "strenger", None, 900), ("kosten.budgets/projekt/p-eins", "strenger", None, 500),
           ("kosten.kunden/projekt/p-eins", "geaendert", "k-eins", "k-zwei")])])
fall_vs("vorschau-budget-waechst", ["A216", "A86"],
        "ein Budget, das wegfällt oder wächst, lockert; ein kleineres strenger",
        stand_lauf(firma={"kosten.preise": {"waehrung": "EUR", "einheit": 2, "routen": {}},
                          "kosten.budgets": [{"projekt": "p-eins", "grenze": 500}, {"projekt": "p-zwei", "grenze": 500},
                                             {"projekt": "p-drei", "grenze": 500}]}),
        stand_lauf(firma={"kosten.preise": {"waehrung": "EUR", "einheit": 2, "routen": {}},
                          "kosten.budgets": [{"projekt": "p-zwei", "grenze": 900}, {"projekt": "p-drei", "grenze": 100}]}),
        [{"projekt": "p-eins"}, {"projekt": "p-zwei"}, {"projekt": "p-drei"}],
        [(lambda e: [a["wirkung"] for i in range(3) for a in vs_aend(e, i) if a["schluessel"].startswith("kosten.budgets/")],
          ["lockerer", "lockerer", "strenger"])])
fall_vs("vorschau-kandidat-wert-ungueltig", ["A216", "T3"],
        "ein Wert der Kandidatenfassung verletzt seine Zeile des Katalogs: ein Fehler und keine Teilvorschau",
        stand_lauf(), stand_lauf(firma={"gate.sperrliste": "keine Liste"}), [{"person": U}],
        [(vs_fehler, {"code": "vorschau.kandidat_ungueltig", "ebene": "firma", "schluessel": "gate.sperrliste",
                      "grund": "ebenen.wert_ungueltig"})])
fall_vs("vorschau-kandidat-schluessel-unbekannt", ["A216", "T3"],
        "ein Schlüssel, den der Katalog nicht kennt: vorschau.kandidat_ungueltig mit ebenen.einstellung_unbekannt",
        stand_lauf(), stand_lauf(firma={"gibt.es.nicht": 1}), [{"person": U}],
        [(vs_fehler, {"code": "vorschau.kandidat_ungueltig", "ebene": "firma", "schluessel": "gibt.es.nicht",
                      "grund": "ebenen.einstellung_unbekannt"})])
fall_vs("vorschau-kandidat-lockerung-der-gruppe", ["A216", "A26", "T3"],
        "eine Gruppe der Kandidatenfassung lockert gegen die Firma der Kandidatenfassung: ebenen.lockerung, keine Teilvorschau",
        stand_lauf(), stand_lauf(gruppen={"g-eins": {"optionen.herabstufen": True}}), [{"person": U}],
        [(vs_fehler, {"code": "vorschau.kandidat_ungueltig", "ebene": "gruppe", "schluessel": "optionen.herabstufen",
                      "grund": "ebenen.lockerung"})])
fall_vs("vorschau-kandidat-lockerung-der-person", ["A216", "A26"],
        "ein eigener Wert einer Person lockert: ebenen.lockerung auf der Ebene nutzer",
        stand_lauf(), stand_lauf(nutzer={U: {"optionen.herabstufen": True}}), [{"person": U}],
        [(vs_fehler, {"code": "vorschau.kandidat_ungueltig", "ebene": "nutzer", "schluessel": "optionen.herabstufen",
                      "grund": "ebenen.lockerung"})])
fall_vs("vorschau-kandidat-ebene-gesperrt", ["A216"],
        "ein Schlüssel nur für die Firma steht auf einer Gruppe: ebenen.ebene_gesperrt",
        stand_lauf(), stand_lauf(firma={"optionen.lokale_ca": True}, gruppen={"g-eins": {"optionen.lokale_ca": True}}),
        [{"person": U}],
        [(vs_fehler, {"code": "vorschau.kandidat_ungueltig", "ebene": "gruppe", "schluessel": "optionen.lokale_ca",
                      "grund": "ebenen.ebene_gesperrt"})])
fall_vs("vorschau-kandidat-wert-null", ["A216"],
        "ein gespeicherter Wert null ist keine Rücknahme: vorschau.kandidat_ungueltig",
        stand_lauf(), stand_lauf(firma={"terminal.schriftgroesse": None}), [{"person": U}],
        [(vs_fehler, {"code": "vorschau.kandidat_ungueltig", "ebene": "firma", "schluessel": "terminal.schriftgroesse",
                      "grund": "ebenen.wert_ungueltig"})])
fall_vs("vorschau-kandidat-gruppe-unbekannt", ["A216"],
        "die Werte nennen eine Gruppe, die die Kandidatenfassung nicht hat: ebenen.gruppe_unbekannt",
        stand_lauf(), stand_lauf(gruppen={"g-drei": {"terminal.schriftgroesse": 14}}), [{"person": U}],
        [(vs_fehler, {"code": "vorschau.kandidat_ungueltig", "ebene": "gruppe", "schluessel": "terminal.schriftgroesse",
                      "grund": "ebenen.gruppe_unbekannt"})])
fall_vs("vorschau-kandidat-grenze-der-sitzung", ["A216"],
        "sitzung.harness steht außerhalb von harnesses derselben Ebene: ebenen.ausser_grenze; mit dem Harness aus der Liste "
        "(fall vorschau-sitzung-in-der-grenze) gibt es eine Vorschau",
        stand_lauf(), stand_lauf(firma={"sitzung.harness": "claude", "harnesses": {"intern": ["pi"], "kundendaten": ["pi"], "oeffentlich": ["pi"]}}),
        [{"person": U}],
        [(vs_fehler, {"code": "vorschau.kandidat_ungueltig", "ebene": "firma", "schluessel": "sitzung.harness",
                      "grund": "ebenen.ausser_grenze"})])
fall_vs("vorschau-sitzung-in-der-grenze", ["A216"],
        "sitzung.harness steht in harnesses derselben Ebene: gültig, die Vorschau zeigt beide Schlüssel",
        stand_lauf(), stand_lauf(firma={"sitzung.harness": "pi", "harnesses": {"intern": ["pi"], "kundendaten": ["pi"], "oeffentlich": ["pi"]}}),
        [{"person": U}],
        [(lambda e: [a["schluessel"] for a in vs_aend(e)], ["sitzung.harness", "harnesses"])])
fall_vs("vorschau-kein-admin", ["A216", "A27"],
        "wer nicht Admin des aktiven Stands ist, bekommt vorschau.nicht_befugt, auch wenn die Kandidatenfassung ihn zum Admin macht "
        "und auch bei einer ungültigen Kandidatenfassung",
        stand_lauf(), dict(stand_lauf(firma={"gibt.es.nicht": 1}), admins=[ADM, ADM2, U]), [{"person": U}],
        [(vs_fehler, {"code": "vorschau.nicht_befugt"})], wer=U)
fall_vs("vorschau-admin-nur-der-kandidatenfassung", ["A216", "A27"],
        "ein Konto, das nur in der Kandidatenfassung Admin ist, ist keiner; der Admin des aktiven Stands fragt dieselbe Fassung",
        stand_lauf(), dict(stand_lauf(), admins=[U]), [{"person": U}],
        [(vs_fehler, {"code": "vorschau.nicht_befugt"})], wer=U)
fall_vs("vorschau-keine-kontexte", ["A216"], "keine Kontexte: vorschau.anzahl",
        stand_lauf(), stand_lauf(), [], [(vs_fehler, {"code": "vorschau.anzahl"})])
fall_vs("vorschau-kontext-ungueltig", ["A216"],
        "der zweite Kontext nennt Person und Team zugleich: vorschau.kontext_ungueltig mit dem Index 1",
        stand_lauf(), stand_lauf(), [{"person": U}, {"person": U, "team": "g-eins"}],
        [(vs_fehler, {"code": "vorschau.kontext_ungueltig", "index": 1})])
fall_vs("vorschau-kontext-team-unbekannt", ["A216"],
        "ein Team, das keiner der beiden Stände hat: vorschau.kontext_ungueltig",
        stand_lauf(), stand_lauf(), [{"team": "g-gibt-es-nicht"}],
        [(vs_fehler, {"code": "vorschau.kontext_ungueltig", "index": 0})])
fall_vs("vorschau-kontext-fremdes-feld", ["A216"],
        "ein Kontext mit einem Feld außerhalb von person, team, kunde und projekt: vorschau.kontext_ungueltig",
        stand_lauf(), stand_lauf(), [{"person": U, "rolle": "x"}],
        [(vs_fehler, {"code": "vorschau.kontext_ungueltig", "index": 0})])
fall_vs("vorschau-bereich-teams", ["A216", "T3"],
        "ein Admin, dessen Bereich nur das Team g-eins ist, sieht nur Kontexte dieses Teams und der Personen, die es im aktiven Stand "
        "listet; die anderen zählt der Bericht, ohne sie zu nennen",
        stand_lauf(), stand_lauf(firma={"terminal.schriftgroesse": 12}),
        [{"person": U}, {"person": V}, {"team": "g-eins"}, {"team": "g-zwei"}, {"kunde": "k-eins"}, {"person": ADM}],
        [(lambda e: [k["kontext"] for k in e["bericht"]["kontexte"]], [{"person": U}, {"team": "g-eins"}]),
         (lambda e: e["bericht"]["nicht_einsehbar"], 4)], bereich={"teams": ["g-eins"]})
fall_vs("vorschau-bereich-firma", ["A216"],
        "derselbe Aufruf mit dem Bereich der Firma zeigt alle sechs Kontexte",
        stand_lauf(), stand_lauf(firma={"terminal.schriftgroesse": 12}),
        [{"person": U}, {"person": V}, {"team": "g-eins"}, {"team": "g-zwei"}, {"kunde": "k-eins"}, {"person": ADM}],
        [(lambda e: (len(e["bericht"]["kontexte"]), e["bericht"]["nicht_einsehbar"]), (6, 0))])
fall_vs("vorschau-bereich-wird-nicht-erweitert", ["A216"],
        "die Kandidatenfassung stellt V in das Team g-eins: der Bereich richtet sich nach dem aktiven Stand, V bleibt unsichtbar",
        stand_lauf(), {"klassen": ["oeffentlich", "intern", "kundendaten"], "admins": [ADM, ADM2],
                       "gruppen": {"g-eins": [U, V], "g-zwei": [V]}, "werte": {"firma": {}, "gruppen": {}, "nutzer": {}}},
        [{"person": V}],
        [(lambda e: (len(e["bericht"]["kontexte"]), e["bericht"]["nicht_einsehbar"]), (0, 1))],
        bereich={"teams": ["g-eins"]})
fall_vs("vorschau-leseklassen-nur-firma", ["A216", "A05"],
        "die Liste der Leser nennt Personen: ein Admin der Firma sieht die Änderung, ein Admin eines Teams nicht",
        stand_lauf(), stand_lauf(firma={"leseklassen": [{"ebene": "nutzer", "wer": U, "klasse": "intern"}]}),
        [{"person": U}],
        [(lambda e: [a["schluessel"] for a in vs_aend(e)], ["leseklassen"])])
fall_vs("vorschau-leseklassen-team-ohne-sicht", ["A216", "A05"],
        "dieselbe Änderung für einen Admin des Teams g-eins: der Schlüssel leseklassen fehlt im Bericht",
        stand_lauf(), stand_lauf(firma={"leseklassen": [{"ebene": "nutzer", "wer": U, "klasse": "intern"}]}),
        [{"person": U}],
        [(lambda e: vs_aend(e), [])], bereich={"teams": ["g-eins"]})
fall_vs("vorschau-nichts-zu-wenden", ["A216"],
        "beide Fassungen sind gleich: jeder Kontext ist da und ohne Änderung",
        stand_lauf(firma={"terminal.schriftgroesse": 12}), stand_lauf(firma={"terminal.schriftgroesse": 12}),
        [{"person": U}, {"team": "g-zwei"}],
        [(lambda e: [k["aenderungen"] for k in e["bericht"]["kontexte"]], [[], []]),
         (lambda e: e["bericht"]["aktiv"] == e["bericht"]["kandidat"], True)])
fall_vs("vorschau-anwenden-gleich", ["A216"],
        "der aktive Stand und die Kandidatenfassung sind beim Anwenden dieselben wie bei der Vorschau: anwenden null",
        stand_lauf(firma={"gate.sperrliste": [SP_X]}), stand_lauf(), [{"person": U}],
        [(lambda e: e["anwenden"], None)],
        jetzt={"aktiv": stand_lauf(firma={"gate.sperrliste": [SP_X]}), "kandidat": stand_lauf()})
fall_vs("vorschau-anwenden-aktiv-geaendert", ["A216"],
        "der aktive Stand hat sich seit der Vorschau geändert: vorschau.veraltet, eine neue Vorschau ist nötig",
        stand_lauf(firma={"gate.sperrliste": [SP_X]}), stand_lauf(), [{"person": U}],
        [(lambda e: e["anwenden"], "vorschau.veraltet")],
        jetzt={"aktiv": stand_lauf(firma={"gate.sperrliste": [SP_X, "dd"]}), "kandidat": stand_lauf()})
fall_vs("vorschau-anwenden-gruppe-geaendert", ["A216"],
        "ein neues Mitglied einer Gruppe ändert den aktiven Stand: vorschau.veraltet",
        stand_lauf(), stand_lauf(firma={"terminal.schriftgroesse": 12}), [{"person": U}],
        [(lambda e: e["anwenden"], "vorschau.veraltet")],
        jetzt={"aktiv": dict(stand_lauf(), gruppen={"g-eins": [U, ADM2], "g-zwei": [V]}),
               "kandidat": stand_lauf(firma={"terminal.schriftgroesse": 12})})
fall_vs("vorschau-anwenden-andere-kandidatenfassung", ["A216"],
        "beim Anwenden liegt eine andere Kandidatenfassung vor als bei der Vorschau: vorschau.kandidat_anders",
        stand_lauf(), stand_lauf(firma={"terminal.schriftgroesse": 12}), [{"person": U}],
        [(lambda e: e["anwenden"], "vorschau.kandidat_anders")],
        jetzt={"aktiv": stand_lauf(), "kandidat": stand_lauf(firma={"terminal.schriftgroesse": 14})})
fall_vs("vorschau-anwenden-beides-geaendert", ["A216"],
        "beide haben sich geändert: der aktive Stand wird zuerst genannt, vorschau.veraltet",
        stand_lauf(), stand_lauf(firma={"terminal.schriftgroesse": 12}), [{"person": U}],
        [(lambda e: e["anwenden"], "vorschau.veraltet")],
        jetzt={"aktiv": stand_lauf(firma={"terminal.schriftgroesse": 10}), "kandidat": stand_lauf(firma={"terminal.schriftgroesse": 14})})


def bauen_vorschau():
    fehler, ausgabe = [], []
    for f in FAELLE_VS:
        erg = vorschau_ref(f)
        for i, (prob, soll) in enumerate(f["_soll"]):
            try:
                ist = prob(erg)
            except (KeyError, TypeError, IndexError) as e:
                ist = f"<{type(e).__name__}: {e}>"
            if ist != soll:
                fehler.append(f"{f['name']} Probe {i}: Referenz {ist!r}, Tabelle {soll!r}")
        ausgabe.append((f["name"], {k: v for k, v in f.items() if not k.startswith("_")}, dict(name=f["name"], **erg)))
    return fehler, ausgabe


def main():
    fehler = []
    ausgabe = []
    for f in FAELLE:
        erg = ausfuehren(f)
        for i, prob, soll in f["_kern"]:
            try:
                ist = prob(erg["schritte"][i])
            except (KeyError, TypeError, IndexError) as e:
                ist = f"<{type(e).__name__}: {e}>"
            if ist != soll:
                fehler.append(f"{f['name']} Schritt {i}: Referenz {ist!r}, Tabelle {soll!r}")
        sichtbar = {k: v for k, v in f.items() if not k.startswith("_")}
        ausgabe.append((f["name"], sichtbar, erg))
    fehler_s, ausgabe_s = bauen_setzen()
    fehler += fehler_s
    fehler_w, ausgabe_w = bauen_schreiben()
    fehler += fehler_w
    fehler_v, ausgabe_v = bauen_vorgabe()
    fehler += fehler_v
    fehler_g, ausgabe_g = bauen_gate()
    fehler += fehler_g
    fehler_p, ausgabe_p = bauen_pflichten()
    fehler += fehler_p
    fehler_k, ausgabe_k = bauen_kosten()
    fehler += fehler_k
    fehler_m, ausgabe_m = bauen_modellklassen()
    fehler += fehler_m
    fehler_f, ausgabe_f = bauen_modellfreigabe()
    fehler += fehler_f
    fehler_a, ausgabe_a = bauen_auswertung()
    fehler += fehler_a
    fehler_i, ausgabe_i = bauen_identitaet()
    fehler += fehler_i
    fehler_gr, ausgabe_gr = bauen_grenzen()
    fehler += fehler_gr
    fehler_vs, ausgabe_vs = bauen_vorschau()
    fehler += fehler_vs
    if fehler:
        for z in fehler:
            print("FEHLER", z)
        return 1
    for ordner in ("faelle-setzen", "erwartet-setzen"):
        shutil.rmtree(HIER / ordner, ignore_errors=True)
        (HIER / ordner).mkdir()
    for name, sichtbar, erg in ausgabe_s:
        (HIER / "faelle-setzen" / f"{name}.json").write_text(json.dumps(sichtbar, ensure_ascii=False, indent=1) + "\n", encoding="utf-8")
        (HIER / "erwartet-setzen" / f"{name}.json").write_text(json.dumps(erg, ensure_ascii=False, indent=1) + "\n", encoding="utf-8")
    for ordner in ("faelle-schreiben", "erwartet-schreiben"):
        shutil.rmtree(HIER / ordner, ignore_errors=True)
        (HIER / ordner).mkdir()
    for name, sichtbar, erg in ausgabe_w:
        (HIER / "faelle-schreiben" / f"{name}.json").write_text(json.dumps(sichtbar, ensure_ascii=False, indent=1) + "\n", encoding="utf-8")
        (HIER / "erwartet-schreiben" / f"{name}.json").write_text(json.dumps(erg, ensure_ascii=False, indent=1) + "\n", encoding="utf-8")
    for ordner in ("faelle-vorgabe", "erwartet-vorgabe"):
        shutil.rmtree(HIER / ordner, ignore_errors=True)
        (HIER / ordner).mkdir()
    for name, sichtbar, erg in ausgabe_v:
        (HIER / "faelle-vorgabe" / f"{name}.json").write_text(json.dumps(sichtbar, ensure_ascii=False, indent=1) + "\n", encoding="utf-8")
        (HIER / "erwartet-vorgabe" / f"{name}.json").write_text(json.dumps(erg, ensure_ascii=False, indent=1) + "\n", encoding="utf-8")
    for ordner in ("faelle-gate", "erwartet-gate"):
        shutil.rmtree(HIER / ordner, ignore_errors=True)
        (HIER / ordner).mkdir()
    for name, sichtbar, erg in ausgabe_g:
        (HIER / "faelle-gate" / f"{name}.json").write_text(json.dumps(sichtbar, ensure_ascii=False, indent=1) + "\n", encoding="utf-8")
        (HIER / "erwartet-gate" / f"{name}.json").write_text(json.dumps(erg, ensure_ascii=False, indent=1) + "\n", encoding="utf-8")
    # Seit dem Bau (15.19): setzen nach faelle-setzen/, die übrigen nach faelle-pflichten/ und faelle-inventar/. Ausstehend sind nur
    # die Fälle der Grenze je Datei (15.27), bis der Schlüssel im Katalog steht; kein Rust-Test liest diese Ordner.
    for ordner in ("faelle-ausstehend", "erwartet-ausstehend"):
        shutil.rmtree(HIER / ordner, ignore_errors=True)
        (HIER / ordner).mkdir()
    for name, sichtbar, erg in ausgabe_gr:
        (HIER / "faelle-ausstehend" / f"{name}.json").write_text(json.dumps(sichtbar, ensure_ascii=False, indent=1) + "\n", encoding="utf-8")
        (HIER / "erwartet-ausstehend" / f"{name}.json").write_text(json.dumps(erg, ensure_ascii=False, indent=1) + "\n", encoding="utf-8")
    for ordner in ("faelle-pflichten", "erwartet-pflichten", "faelle-inventar", "erwartet-inventar"):
        shutil.rmtree(HIER / ordner, ignore_errors=True)
        (HIER / ordner).mkdir()
    for name, sichtbar, erg in ausgabe_p:
        teil = sichtbar.pop("teil")
        f, e = ("faelle-setzen", "erwartet-setzen") if teil == "setzen" else (f"faelle-{teil}", f"erwartet-{teil}")
        (HIER / f / f"{name}.json").write_text(json.dumps(sichtbar, ensure_ascii=False, indent=1) + "\n", encoding="utf-8")
        (HIER / e / f"{name}.json").write_text(json.dumps(erg, ensure_ascii=False, indent=1) + "\n", encoding="utf-8")
    for ordner in ("faelle-kosten", "erwartet-kosten"):
        shutil.rmtree(HIER / ordner, ignore_errors=True)
        (HIER / ordner).mkdir()
    for name, sichtbar, erg in ausgabe_k:
        (HIER / "faelle-kosten" / f"{name}.json").write_text(json.dumps(sichtbar, ensure_ascii=False, indent=1) + "\n", encoding="utf-8")
        (HIER / "erwartet-kosten" / f"{name}.json").write_text(json.dumps(erg, ensure_ascii=False, indent=1) + "\n", encoding="utf-8")
    for ordner in ("faelle-modellklassen", "erwartet-modellklassen"):
        shutil.rmtree(HIER / ordner, ignore_errors=True)
        (HIER / ordner).mkdir()
    for name, sichtbar, erg in ausgabe_m:
        (HIER / "faelle-modellklassen" / f"{name}.json").write_text(json.dumps(sichtbar, ensure_ascii=False, indent=1) + "\n", encoding="utf-8")
        (HIER / "erwartet-modellklassen" / f"{name}.json").write_text(json.dumps(erg, ensure_ascii=False, indent=1) + "\n", encoding="utf-8")
    for ordner in ("faelle-modellfreigabe", "erwartet-modellfreigabe"):
        shutil.rmtree(HIER / ordner, ignore_errors=True)
        (HIER / ordner).mkdir()
    for name, sichtbar, erg in ausgabe_f:
        (HIER / "faelle-modellfreigabe" / f"{name}.json").write_text(json.dumps(sichtbar, ensure_ascii=False, indent=1) + "\n", encoding="utf-8")
        (HIER / "erwartet-modellfreigabe" / f"{name}.json").write_text(json.dumps(erg, ensure_ascii=False, indent=1) + "\n", encoding="utf-8")
    for ordner in ("faelle-auswertung", "erwartet-auswertung"):
        shutil.rmtree(HIER / ordner, ignore_errors=True)
        (HIER / ordner).mkdir()
    for name, sichtbar, erg in ausgabe_a:
        (HIER / "faelle-auswertung" / f"{name}.json").write_text(json.dumps(sichtbar, ensure_ascii=False, indent=1) + "\n", encoding="utf-8")
        (HIER / "erwartet-auswertung" / f"{name}.json").write_text(json.dumps(erg, ensure_ascii=False, indent=1) + "\n", encoding="utf-8")
    for ordner in ("faelle-identitaet", "erwartet-identitaet"):
        shutil.rmtree(HIER / ordner, ignore_errors=True)
        (HIER / ordner).mkdir()
    for name, sichtbar, erg in ausgabe_i:
        (HIER / "faelle-identitaet" / f"{name}.json").write_text(json.dumps(sichtbar, ensure_ascii=False, indent=1) + "\n", encoding="utf-8")
        (HIER / "erwartet-identitaet" / f"{name}.json").write_text(json.dumps(erg, ensure_ascii=False, indent=1) + "\n", encoding="utf-8")
    for ordner in ("faelle-vorschau", "erwartet-vorschau"):
        shutil.rmtree(HIER / ordner, ignore_errors=True)
        (HIER / ordner).mkdir()
    for name, sichtbar, erg in ausgabe_vs:
        (HIER / "faelle-vorschau" / f"{name}.json").write_text(json.dumps(sichtbar, ensure_ascii=False, indent=1) + "\n", encoding="utf-8")
        (HIER / "erwartet-vorschau" / f"{name}.json").write_text(json.dumps(erg, ensure_ascii=False, indent=1) + "\n", encoding="utf-8")
    for ordner in ("faelle", "erwartet"):
        shutil.rmtree(HIER / ordner, ignore_errors=True)
        (HIER / ordner).mkdir()
    for name, sichtbar, erg in ausgabe:
        (HIER / "faelle" / f"{name}.json").write_text(json.dumps(sichtbar, ensure_ascii=False, indent=1) + "\n", encoding="utf-8")
        (HIER / "erwartet" / f"{name}.json").write_text(json.dumps(erg, ensure_ascii=False, indent=1) + "\n", encoding="utf-8")
    print(f"{len(ausgabe)} Fälle, {len(ausgabe_s)} Fälle zu setzen und sicht und {len(ausgabe_w)} Fälle zum Schreibweg und {len(ausgabe_v)} Fälle zur Firmenvorgabe "
          f"und {len(ausgabe_g)} Fälle zur Regeldatei des Gate und {len(ausgabe_k)} Fälle zum Preis je Route und {len(ausgabe_m)} Fälle zu den Datenklassen je Modell und {len(ausgabe_f)} Fälle zur Freigabe je Modell und {len(ausgabe_a)} Fälle zur Kostenauswertung "
          f"und {len(ausgabe_p)} Fälle zu den Betreiberpflichten und {len(ausgabe_i)} Fälle zu Gruppen und Rollen und {len(ausgabe_gr)} ausstehende Fälle zur Grenze je Datei und {len(ausgabe_vs)} Fälle zur Vorschau einer Kandidatenfassung geschrieben, Kernwerte stimmen")
    return 0


if __name__ == "__main__":
    sys.exit(main())
