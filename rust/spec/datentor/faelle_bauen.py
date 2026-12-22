"""Builds the visible cases of the contract `datentor` (rust/spec/VERTRAEGE.md).

  python3 -I -B faelle_bauen.py

Writes sichtbar/faelle/<name>.json (the input on stdin of the program) and sichtbar/erwartet/<name>.json (exit code and
expected output). Every expectation is written out by hand in the tables below. The script also checks each one against a
small reference of the rules in rust/spec/VERTRAEGE.md, section 4, and each vorgabe against the validity rules of section 2; a
mismatch stops the script before anything is written. All data is invented.
"""
import json
import re
import shutil
import sys
from pathlib import Path

HIER = Path(__file__).resolve().parent
ZIEL = HIER / "sichtbar"
SCHLUESSEL = re.compile(r"[a-z0-9][a-z0-9._-]{0,63}")
MODELL = re.compile(r"[A-Za-z0-9._:/@+-]{1,128}")

MELDUNG = {
    "frei": "frei",
    "route-fehlt": "Anfrage ohne Route",
    "route-ohne-klasse": "Route {route} hat keine Klasse",
    "einheit-ohne-klasse": "Einheit ohne gültige Klasse",
    "klasse-ueber-route": "Klasse der Einheit liegt über Route {route}",
    "kunde-fehlt": "Kundendaten ohne Kunde",
    "kunde-ohne-eintrag": "Kunde ohne Eintrag in der Kundenvorgabe",
    "route-fuer-kunde-verboten": "Route {route} ist für diesen Kunden verboten",
    "route-fuer-kunde-nicht-erlaubt": "Route {route} ist für diesen Kunden nicht erlaubt",
    "kundendaten-an-cloud": "Kundendaten an Cloud-Route {route} ohne Freigabe",
    "klasse-nicht-fuer-modell": "Klasse der Einheit ist für das Modell auf Route {route} nicht freigegeben",
    "klasse-nur-eigene-route": "Klasse der Einheit darf nur auf eine Route ihrer Klasse, nicht auf Route {route}",
}

KL3 = ["oeffentlich", "intern", "kundendaten"]
NIE = {"vorgabe": "nie", "freigaben": []}


def route(schluessel, art, klasse="-"):
    r = {"schluessel": schluessel, "art": art}
    if klasse != "-":
        r["klasse"] = klasse
    return r


def kunde(schluessel, erlaubt=None, verboten=None):
    k = {"schluessel": schluessel}
    if erlaubt is not None:
        k["erlaubt"] = erlaubt
    if verboten is not None:
        k["verboten"] = verboten
    return k


def freigaben(*paare):
    return {"vorgabe": "nie", "freigaben": [{"route": r, "kunde": k} for r, k in paare]}


# The settings of the demonstration (same as the visible cases of contract 4).
V_VORFUEHRUNG = {
    "klassen": KL3,
    "routen": [route("cloud", "cloud", "intern"), route("lokal", "lokal", "kundendaten")],
    "kunden": [kunde("k-nord", erlaubt=["lokal"])],
    "kundendaten_an_cloud": NIE,
}
V_A42 = {
    "klassen": KL3,
    "routen": [route("cloud", "cloud", "intern"), route("cloud-n", "cloud", None), route("cloud-o", "cloud"),
               route("lokal", "lokal", "kundendaten")],
    "kunden": [kunde("k-nord", erlaubt=["lokal"])],
}
V_STUFE_INTERN = dict(V_VORFUEHRUNG, vorgabestufe="intern")
V_ORDNUNG = {
    "klassen": KL3,
    "routen": [route("r-oeff", "lokal", "oeffentlich"), route("r-intern", "lokal", "intern"),
               route("r-kd", "lokal", "kundendaten")],
    "kunden": [],
}
V_VIER = {"klassen": ["s0", "s1", "s2", "s3"], "routen": [route("r2", "lokal", "s2"), route("r3", "lokal", "s3")],
          "kunden": [kunde("k-a", erlaubt=["r3"])]}
V_EINE = {"klassen": ["nur"], "routen": [route("r", "lokal", "nur")], "kunden": [kunde("k-a", erlaubt=["r"])]}
V_A51 = {
    "klassen": KL3,
    "routen": [route("r1", "lokal", "kundendaten"), route("r2", "lokal", "kundendaten")],
    "kunden": [kunde("k-a", erlaubt=["r1"]), kunde("k-b", erlaubt=["r1"], verboten=["r1"]), kunde("k-ohne-liste")],
}
V_A50_ROUTEN = [route("c1", "cloud", "kundendaten"), route("c2", "cloud", "kundendaten"),
                route("c-intern", "cloud", "intern"), route("lokal", "lokal", "kundendaten")]
V_A50_KUNDEN = [kunde("k-k", erlaubt=["c1", "c2", "c-intern", "lokal"]), kunde("k-l", erlaubt=["c1", "lokal"])]
V_A50 = {"klassen": KL3, "routen": V_A50_ROUTEN, "kunden": V_A50_KUNDEN, "kundendaten_an_cloud": NIE}
V_A50_FREI = {"klassen": KL3, "routen": V_A50_ROUTEN, "kunden": V_A50_KUNDEN,
              "kundendaten_an_cloud": freigaben(("c1", "k-k"), ("c-intern", "k-k"))}
V_A52_ROUTEN = [route("k-k-werkzeug", "cloud", "kundendaten"), route("c1", "cloud", "kundendaten"),
                route("lokal", "lokal", "kundendaten")]
V_A52_KUNDEN = [kunde("k-k", erlaubt=["k-k-werkzeug", "c1", "lokal"])]
V_A52 = {"klassen": KL3, "routen": V_A52_ROUTEN, "kunden": V_A52_KUNDEN}
V_A52_FREI = {"klassen": KL3, "routen": V_A52_ROUTEN, "kunden": V_A52_KUNDEN,
              "kundendaten_an_cloud": freigaben(("k-k-werkzeug", "k-k"))}
V_DOPPEL = {
    "klassen": KL3,
    "routen": [route("c1", "cloud", "kundendaten"), route("c2", "cloud", "kundendaten"), route("lokal", "lokal", "kundendaten")],
    "kunden": [kunde("k", erlaubt=["c1", "c1", "lokal"], verboten=["c2", "c2"])],
    "kundendaten_an_cloud": freigaben(("c1", "k"), ("c1", "k")),
}
V_ACHSEN = {
    "klassen": KL3,
    "routen": [route("c-oeff", "cloud", "oeffentlich"), route("l-intern", "lokal", "intern"),
               route("l-kd", "lokal", "kundendaten"), route("c-kd", "cloud", "kundendaten")],
    "kunden": [kunde("k-a", erlaubt=["c-oeff", "l-intern", "l-kd", "c-kd"]),
               kunde("k-b", erlaubt=["l-kd", "l-intern"], verboten=["l-intern"])],
    "vorgabestufe": "intern",
    "kundendaten_an_cloud": freigaben(("c-kd", "k-a")),
}
V_REIHE = {
    "klassen": KL3,
    "routen": [route("c-intern", "cloud", "intern"), route("c1", "cloud", "kundendaten")],
    "kunden": [kunde("k-v", erlaubt=["c1"], verboten=["c1"]), kunde("k-n", erlaubt=[])],
}

FEHLT = object()


def anf(klasse, route_, kunde_=None, anbieter=FEHLT, modell=FEHLT, empfaenger=FEHLT):
    """One request. FEHLT leaves the field out."""
    a = {"einheit": {} if klasse is FEHLT else {"klasse": klasse}}
    if route_ is not FEHLT:
        a["route"] = route_
    if kunde_ is not FEHLT:
        a["kunde"] = kunde_
    if anbieter is not FEHLT:
        a["anbieter"] = anbieter
    if modell is not FEHLT:
        a["modell"] = modell
    if empfaenger is not FEHLT:
        a["empfaenger"] = empfaenger
    return a


def empf(anbieter, modell=FEHLT, rolle="arbeitet"):
    """A recipient of the addendum A199: provider, model (optional) and role."""
    e = {"anbieter": anbieter, "rolle": rolle}
    if modell is not FEHLT:
        e["modell"] = modell
    return e


ROLLEN = ("arbeitet", "beraet")
EMPFAENGER_MAX = 16


def empfaenger_von(a):
    """The recipients of a request: the list, or the old form as one recipient with the role arbeitet (A199)."""
    if "empfaenger" in a:
        return [(e.get("anbieter") or None, e.get("modell") or None) for e in a["empfaenger"]]
    return [(a.get("anbieter") or None, a.get("modell") or None)]


def anfrage_form_gueltig(a):
    """The form of a request (section 5 with the addenda A194 and A199)."""
    if not (isinstance(a, dict) and not set(a) - {"einheit", "route", "kunde", "anbieter", "modell", "empfaenger"}
            and isinstance(a.get("einheit"), dict) and not set(a["einheit"]) - {"klasse"}
            and all(isinstance(a.get(f), (str, type(None))) for f in ("route", "kunde", "anbieter", "modell"))):
        return False
    if "empfaenger" not in a:
        return True
    liste = a["empfaenger"]
    return ("anbieter" not in a and "modell" not in a and isinstance(liste, list) and len(liste) <= EMPFAENGER_MAX
            and all(isinstance(e, dict) and not set(e) - {"anbieter", "modell", "rolle"} and {"anbieter", "rolle"} <= set(e)
                    and isinstance(e["anbieter"], (str, type(None))) and isinstance(e.get("modell"), (str, type(None)))
                    and e["rolle"] in ROLLEN for e in liste))


def eintrag(anbieter, klassen, modell=None):
    """One entry of the block modellklassen (addendum A194)."""
    e = {"anbieter": anbieter, "klassen": klassen}
    if modell is not None:
        e["modell"] = modell
    return e


# Addendum A194, point 5: the cases of D7 to D11 with customer data on a cloud route keep their rule with a provider whose
# default allows every class; their requests name that provider. The counter-check without an entry is a194-alte-datei.
MIT_ANBIETER = {"d11-cloud-nie", "d11-cloud-freigabe", "d11-kundenwerkzeug", "d11-kundenwerkzeug-freigabe",
                "d12-reihenfolge", "d13-doppel-in-listen"}
ANB_ALLE = [eintrag("anb-a", KL3)]


# (name, rules, description, vorgabe, [(request, (expected reason, expected effective class))])
FAELLE = [
    ("d1-vorfuehrung", ["D1", "D5", "D6", "A34"],
     "Schritt 3 und 5 der Vorführung: intern kommt über die Cloud-Route, die Kundennotiz nur über die lokale Route.",
     V_VORFUEHRUNG, [
         (anf("intern", "cloud"), ("frei", "intern")),
         (anf("kundendaten", "cloud", "k-nord"), ("klasse-ueber-route", "kundendaten")),
         (anf("kundendaten", "lokal", "k-nord"), ("frei", "kundendaten")),
         (anf("oeffentlich", "cloud"), ("frei", "oeffentlich")),
         (anf("intern", "lokal"), ("frei", "intern")),
     ]),
    ("d1-keine-anfrage", ["D1"], "Eine leere Liste von Anfragen ergibt eine leere Liste von Antworten.",
     V_VORFUEHRUNG, []),
    ("d2-route-fehlt", ["D2", "A43", "D12"],
     "Leere, fehlende und null-Route werden abgelehnt, vor jeder anderen Prüfung; die Klasse steht trotzdem in der Antwort.",
     V_VORFUEHRUNG, [
         (anf("intern", ""), ("route-fehlt", "intern")),
         (anf("intern", None), ("route-fehlt", "intern")),
         (anf("intern", FEHLT), ("route-fehlt", "intern")),
         (anf(7, None), ("route-fehlt", None)),
         (anf("intern", "", "k-nord"), ("route-fehlt", "intern")),
     ]),
    ("d3-route-ohne-klasse", ["D3", "A42", "D12"],
     "Unbekannte Route, Route mit Klasse null und Route ohne Feld klasse sind gesperrt; die Gegenprobe mit Klasse ist frei.",
     V_A42, [
         (anf("intern", "cloud-x"), ("route-ohne-klasse", "intern")),
         (anf("intern", "cloud-n"), ("route-ohne-klasse", "intern")),
         (anf("intern", "cloud-o"), ("route-ohne-klasse", "intern")),
         (anf("intern", "cloud"), ("frei", "intern")),
         (anf("geheim", "cloud-x"), ("route-ohne-klasse", None)),
         (anf("kundendaten", "cloud-n", "k-nord"), ("route-ohne-klasse", "kundendaten")),
     ]),
    ("d4-einheit-ohne-klasse", ["D4", "D14"],
     "Eine Klasse, die kein Text ist oder nicht in klassen steht, sperrt; auch mit Kunde. Vergleich byte-genau.",
     V_VORFUEHRUNG, [
         (anf("geheim", "lokal"), ("einheit-ohne-klasse", None)),
         (anf("INTERN", "lokal"), ("einheit-ohne-klasse", None)),
         (anf(" intern", "lokal"), ("einheit-ohne-klasse", None)),
         (anf("", "lokal"), ("einheit-ohne-klasse", None)),
         (anf(5, "lokal"), ("einheit-ohne-klasse", None)),
         (anf(True, "lokal"), ("einheit-ohne-klasse", None)),
         (anf(["intern"], "lokal"), ("einheit-ohne-klasse", None)),
         (anf({"name": "intern"}, "lokal"), ("einheit-ohne-klasse", None)),
         (anf("geheim", "lokal", "k-nord"), ("einheit-ohne-klasse", None)),
     ]),
    ("d5-vorgabestufe-fehlt", ["D4", "D5", "A35", "D12"],
     "Eine Einheit ohne Klasse sperrt mit einheit-ohne-klasse, auch ohne Feld vorgabestufe; die Vorgabestufe gibt erst das Einlesen.",
     V_VORFUEHRUNG, [
         (anf(None, "cloud"), ("einheit-ohne-klasse", None)),
         (anf(FEHLT, "lokal"), ("einheit-ohne-klasse", None)),
         (anf(None, "lokal", "k-nord"), ("einheit-ohne-klasse", None)),
     ]),
    ("d5-vorgabestufe-intern", ["D4", "D5", "A35"],
     "Auch mit Vorgabestufe intern sperrt eine Einheit ohne Klasse; dieselbe Einheit mit der Klasse intern kommt über die Cloud-Route an.",
     V_STUFE_INTERN, [
         (anf(None, "cloud"), ("einheit-ohne-klasse", None)),
         (anf(FEHLT, "cloud"), ("einheit-ohne-klasse", None)),
         (anf(None, "cloud", "k-nord"), ("einheit-ohne-klasse", None)),
         (anf("intern", "cloud"), ("frei", "intern")),
     ]),
    ("d5-kunde-hebt-nicht", ["D5", "D10", "D14"],
     "Der Kunde hebt die Klasse nicht; intern mit Kunde k-nord bleibt intern, und die Kundenregeln gelten. Ein leerer Text ist ein Kunde.",
     V_VORFUEHRUNG, [
         (anf("intern", "lokal", "k-nord"), ("frei", "intern")),
         (anf("intern", "cloud", "k-nord"), ("route-fuer-kunde-nicht-erlaubt", "intern")),
         (anf("oeffentlich", "lokal", "k-nord"), ("frei", "oeffentlich")),
         (anf("intern", "lokal", None), ("frei", "intern")),
         (anf("intern", "cloud", ""), ("kunde-ohne-eintrag", "intern")),
         (anf("intern", "lokal", ""), ("kunde-ohne-eintrag", "intern")),
     ]),
    ("d5-fehlende-klasse-mit-kunde", ["D4", "D5", "D12"],
     "Eine Einheit ohne Klasse sperrt mit und ohne Kunde, vor jeder Regel der Klasse und des Kunden.",
     V_ACHSEN, [
         (anf(None, "l-intern"), ("einheit-ohne-klasse", None)),
         (anf(FEHLT, "l-kd"), ("einheit-ohne-klasse", None)),
         (anf(None, "c-oeff"), ("einheit-ohne-klasse", None)),
         (anf(None, "l-intern", "k-a"), ("einheit-ohne-klasse", None)),
         (anf(None, "l-kd", "k-a"), ("einheit-ohne-klasse", None)),
         (anf(None, "l-kd", "k-x"), ("einheit-ohne-klasse", None)),
     ]),
    ("d5-ein-kunde-drei-klassen", ["D4", "D5", "D6", "D11"],
     "Jede Klasse desselben Kunden wird für sich geprüft; die Cloud-Route ohne Freigabe sperrt jede, die fehlende Klasse sperrt immer.",
     V_ACHSEN, [
         (anf("oeffentlich", "l-intern", "k-a"), ("frei", "oeffentlich")),
         (anf("oeffentlich", "l-kd", "k-a"), ("frei", "oeffentlich")),
         (anf("oeffentlich", "c-oeff", "k-a"), ("kundendaten-an-cloud", "oeffentlich")),
         (anf("intern", "l-intern", "k-a"), ("frei", "intern")),
         (anf("intern", "l-kd", "k-a"), ("frei", "intern")),
         (anf("intern", "c-oeff", "k-a"), ("klasse-ueber-route", "intern")),
         (anf("kundendaten", "l-intern", "k-a"), ("klasse-ueber-route", "kundendaten")),
         (anf("kundendaten", "l-kd", "k-a"), ("frei", "kundendaten")),
         (anf("kundendaten", "c-oeff", "k-a"), ("klasse-ueber-route", "kundendaten")),
         (anf(None, "l-intern", "k-a"), ("einheit-ohne-klasse", None)),
         (anf(None, "l-kd", "k-a"), ("einheit-ohne-klasse", None)),
         (anf(None, "c-oeff", "k-a"), ("einheit-ohne-klasse", None)),
     ]),
    ("d5-kundenregel-gegen-klasse", ["D5", "D6", "D7", "D9", "D10", "D11", "D12", "D16"],
     "Der Kunde verschärft nur: Seine Liste erlaubt öffnet keine Route über der Klasse, sein Verbot sperrt auch eine passende Klasse.",
     V_ACHSEN, [
         (anf("oeffentlich", "c-oeff", "k-a"), ("kundendaten-an-cloud", "oeffentlich")),
         (anf("oeffentlich", "c-oeff"), ("frei", "oeffentlich")),
         (anf("intern", "l-intern"), ("frei", "intern")),
         (anf("intern", "l-intern", "k-b"), ("route-fuer-kunde-verboten", "intern")),
         (anf("kundendaten", "l-kd", "k-b"), ("frei", "kundendaten")),
         (anf("kundendaten", "l-kd"), ("kunde-fehlt", "kundendaten")),
         (anf("kundendaten", "c-kd", "k-a"), ("klasse-nicht-fuer-modell", "kundendaten")),
         (anf("intern", "c-kd", "k-b"), ("route-fuer-kunde-nicht-erlaubt", "intern")),
         (anf("kundendaten", "l-intern", "k-a"), ("klasse-ueber-route", "kundendaten")),
     ]),
    ("d8-d11-jede-klasse-mit-kunde", ["D8", "D9", "D10", "D11", "A50", "A51"],
     "Die Kundenregeln gelten für jede Einheit mit Kunde, auch unter der höchsten Klasse; ohne Kunde gelten sie nicht.",
     V_A51, [
         (anf("intern", "r1", "k-a"), ("frei", "intern")),
         (anf("intern", "r1", "k-b"), ("route-fuer-kunde-verboten", "intern")),
         (anf("oeffentlich", "r1", "k-c"), ("kunde-ohne-eintrag", "oeffentlich")),
         (anf("intern", "r2", "k-a"), ("route-fuer-kunde-nicht-erlaubt", "intern")),
         (anf("oeffentlich", "r1", "k-ohne-liste"), ("route-fuer-kunde-nicht-erlaubt", "oeffentlich")),
         (anf("intern", "r2"), ("frei", "intern")),
         (anf("oeffentlich", "r1"), ("frei", "oeffentlich")),
     ]),
    ("d11-jede-kundeneinheit-cloud-nie", ["D11", "A50"],
     "Vorgabe nie: Eine Einheit mit Kunde geht in keiner Klasse ohne Freigabe an eine Cloud-Route; ohne Kunde geht dieselbe Klasse.",
     V_A50, [
         (anf("intern", "c-intern", "k-k"), ("kundendaten-an-cloud", "intern")),
         (anf("oeffentlich", "c1", "k-l"), ("kundendaten-an-cloud", "oeffentlich")),
         (anf("oeffentlich", "c-intern", "k-k"), ("kundendaten-an-cloud", "oeffentlich")),
         (anf("intern", "c-intern"), ("frei", "intern")),
         (anf("oeffentlich", "c1"), ("frei", "oeffentlich")),
         (anf("intern", "lokal", "k-k"), ("frei", "intern")),
     ]),
    ("d11-jede-kundeneinheit-freigabe", ["D11", "A50"],
     "Die Freigabe für genau das Paar öffnet die Cloud-Route für jede Klasse unter der Route; ein anderes Paar bleibt gesperrt.",
     V_A50_FREI, [
         (anf("intern", "c-intern", "k-k"), ("frei", "intern")),
         (anf("oeffentlich", "c-intern", "k-k"), ("frei", "oeffentlich")),
         (anf("intern", "c2", "k-k"), ("kundendaten-an-cloud", "intern")),
         (anf("intern", "c1", "k-l"), ("kundendaten-an-cloud", "intern")),
         (anf("kundendaten", "c-intern", "k-k"), ("klasse-ueber-route", "kundendaten")),
     ]),
    ("d6-klassenordnung", ["D6", "D7", "A34"],
     "Die Klasse der Route ist die höchste, die sie sehen darf.",
     V_ORDNUNG, [
         (anf("oeffentlich", "r-oeff"), ("frei", "oeffentlich")),
         (anf("intern", "r-oeff"), ("klasse-ueber-route", "intern")),
         (anf("kundendaten", "r-oeff"), ("klasse-ueber-route", "kundendaten")),
         (anf("intern", "r-intern"), ("frei", "intern")),
         (anf("oeffentlich", "r-kd"), ("frei", "oeffentlich")),
         (anf("kundendaten", "r-kd"), ("kunde-fehlt", "kundendaten")),
     ]),
    ("d6-vier-klassen", ["D6", "D5"],
     "Das Tor vergleicht nur Positionen; die Namen der Klassen bedeuten ihm nichts.",
     V_VIER, [
         (anf("s1", "r2"), ("frei", "s1")),
         (anf("s2", "r2"), ("frei", "s2")),
         (anf("s3", "r2", "k-a"), ("klasse-ueber-route", "s3")),
         (anf("s0", "r3", "k-a"), ("frei", "s0")),
         (anf("s3", "r3"), ("kunde-fehlt", "s3")),
     ]),
    ("d6-eine-klasse", ["D6", "D7"], "Mit nur einer Klasse ist jede Einheit Kundendaten.",
     V_EINE, [
         (anf("nur", "r"), ("kunde-fehlt", "nur")),
         (anf("nur", "r", "k-a"), ("frei", "nur")),
     ]),
    ("d8-d10-kundenvorgabe", ["D8", "D9", "D10", "A51", "D14"],
     "Kunde ohne Eintrag bekommt keine Route; verboten geht vor erlaubt; ohne Liste nichts erlaubt.",
     V_A51, [
         (anf("kundendaten", "r1", "k-a"), ("frei", "kundendaten")),
         (anf("kundendaten", "r1", "k-b"), ("route-fuer-kunde-verboten", "kundendaten")),
         (anf("kundendaten", "r1", "k-c"), ("kunde-ohne-eintrag", "kundendaten")),
         (anf("kundendaten", "r2", "k-a"), ("route-fuer-kunde-nicht-erlaubt", "kundendaten")),
         (anf("kundendaten", "r1", "k-ohne-liste"), ("route-fuer-kunde-nicht-erlaubt", "kundendaten")),
         (anf("kundendaten", "r1", ""), ("kunde-ohne-eintrag", "kundendaten")),
         (anf("kundendaten", "r1", "K-A"), ("kunde-ohne-eintrag", "kundendaten")),
         (anf("intern", "r1"), ("frei", "intern")),
     ]),
    ("d11-cloud-nie", ["D11", "A50"],
     "Vorgabe nie: Kundendaten gehen nicht an eine Cloud-Route, auch nicht mit höchster Klasse und Eintrag beim Kunden.",
     V_A50, [
         (anf("kundendaten", "c1", "k-k"), ("kundendaten-an-cloud", "kundendaten")),
         (anf("kundendaten", "lokal", "k-k"), ("frei", "kundendaten")),
         (anf("intern", "c1"), ("frei", "intern")),
     ]),
    ("d11-cloud-freigabe", ["D11", "A50"],
     "Freigabe für genau (c1, k-k): k-k über c1 frei; k-l über c1 und k-k über c2 nicht; die Freigabe hebt die Klasse nicht.",
     V_A50_FREI, [
         (anf("kundendaten", "c1", "k-k"), ("frei", "kundendaten")),
         (anf("kundendaten", "c1", "k-l"), ("kundendaten-an-cloud", "kundendaten")),
         (anf("kundendaten", "c2", "k-k"), ("kundendaten-an-cloud", "kundendaten")),
         (anf("kundendaten", "c-intern", "k-k"), ("klasse-ueber-route", "kundendaten")),
         (anf("intern", "c1", "k-k"), ("frei", "intern")),
     ]),
    ("d11-kundenwerkzeug", ["D11", "A52"],
     "Das Cloud-Werkzeug des Kunden ist eine eigene Route; ohne Freigabe gehen keine Kundendaten dorthin.",
     V_A52, [
         (anf("kundendaten", "k-k-werkzeug", "k-k"), ("kundendaten-an-cloud", "kundendaten")),
         (anf("kundendaten", "lokal", "k-k"), ("frei", "kundendaten")),
     ]),
    ("d11-kundenwerkzeug-freigabe", ["D11", "A52"],
     "Freigabe nur für diese Route und k-k; eine andere Cloud-Route bleibt ohne Kundendaten.",
     V_A52_FREI, [
         (anf("kundendaten", "k-k-werkzeug", "k-k"), ("frei", "kundendaten")),
         (anf("kundendaten", "c1", "k-k"), ("kundendaten-an-cloud", "kundendaten")),
     ]),
    ("d12-reihenfolge", ["D12"],
     "Treffen mehrere Gründe zu, gilt der erste in der Reihenfolge der Tabelle.",
     V_REIHE, [
         (anf("kundendaten", "c-intern", "k-x"), ("klasse-ueber-route", "kundendaten")),
         (anf("kundendaten", "c1", "k-x"), ("kunde-ohne-eintrag", "kundendaten")),
         (anf("kundendaten", "c1", "k-v"), ("route-fuer-kunde-verboten", "kundendaten")),
         (anf("kundendaten", "c1", "k-n"), ("route-fuer-kunde-nicht-erlaubt", "kundendaten")),
         (anf("geheim", "c-x", "k-x"), ("route-ohne-klasse", None)),
         (anf("geheim", "c1", "k-x"), ("einheit-ohne-klasse", None)),
     ]),
    ("d12-fehlende-klasse", ["D2", "D3", "D4", "D12"],
     "Eine fehlende Klasse sperrt nach Route fehlt und Route ohne Klasse und vor Klasse über Route und jeder Kundenregel.",
     V_REIHE, [
         (anf(None, "", "k-x"), ("route-fehlt", None)),
         (anf(None, "c-x", "k-x"), ("route-ohne-klasse", None)),
         (anf(None, "c-intern", "k-x"), ("einheit-ohne-klasse", None)),
         (anf(FEHLT, "c1", "k-v"), ("einheit-ohne-klasse", None)),
         (anf(None, "c1"), ("einheit-ohne-klasse", None)),
         (anf("kundendaten", "c-intern", "k-x"), ("klasse-ueber-route", "kundendaten")),
     ]),
    ("d14-byte-genau", ["D14", "D3"],
     "Route und Kunde werden byte-genau verglichen; die Meldung nennt die Route so, wie sie übergeben wurde.",
     V_VORFUEHRUNG, [
         (anf("intern", "Cloud"), ("route-ohne-klasse", "intern")),
         (anf("intern", "cloud "), ("route-ohne-klasse", "intern")),
         (anf("intern", "clöud"), ("route-ohne-klasse", "intern")),
         (anf("kundendaten", "lokal", "k-nörd"), ("kunde-ohne-eintrag", "kundendaten")),
         (anf("kundendaten", "lokal", "k-nord "), ("kunde-ohne-eintrag", "kundendaten")),
     ]),
    ("d13-doppel-in-listen", ["D9", "D10", "D11", "D13"],
     "Doppelte Routen in erlaubt und verboten und doppelte Freigaben sind gültig und ändern nichts (Nachtrag 20.11.).",
     V_DOPPEL, [
         (anf("kundendaten", "c1", "k"), ("frei", "kundendaten")),
         (anf("kundendaten", "c2", "k"), ("route-fuer-kunde-verboten", "kundendaten")),
         (anf("kundendaten", "lokal", "k"), ("frei", "kundendaten")),
     ]),
    ("d13-tiefe-64", ["D13"], "Verschachtelung genau 64; das oberste Objekt ist Ebene 1 (Nachtrag 20.11.).",
     V_VORFUEHRUNG, [
         (anf("intern", "cloud"), ("frei", "intern")),
     ]),
]
# Faelle, deren nicht ausgewertetes Feld beschreibung eine Verschachtelung traegt (Name -> Tiefe des ganzen Falls).
TIEFE = {"d13-tiefe-64": 64}


def ungueltig_vorgabe(name, beschreibung, aendern):
    v = json.loads(json.dumps(V_VORFUEHRUNG))
    aendern(v)
    return (name, ["D13"], beschreibung, {"vorgabe": v, "anfragen": [anf("intern", "cloud")]})


def setze(pfad, wert):
    def f(v):
        ziel = v
        for teil in pfad[:-1]:
            ziel = ziel[teil]
        ziel[pfad[-1]] = wert
    return f


def loesche(pfad):
    def f(v):
        ziel = v
        for teil in pfad[:-1]:
            ziel = ziel[teil]
        del ziel[pfad[-1]]
    return f


def tief(n):
    x = []
    for _ in range(n):
        x = [x]
    return x


# (name, rules, description, case as object, or bytes for a raw input)
UNGUELTIG = [
    ("u-kein-json", ["D13"], "Die Eingabe ist kein JSON.", b'{"vorgabe": '),
    ("u-liste", ["D13"], "Die Eingabe ist kein Objekt.", b"[]"),
    ("u-ohne-vorgabe", ["D13"], "Das Feld vorgabe fehlt.", {"anfragen": []}),
    ("u-ohne-anfragen", ["D13"], "Das Feld anfragen fehlt.", {"vorgabe": V_VORFUEHRUNG}),
    ("u-anfragen-objekt", ["D13"], "anfragen ist keine Liste.", {"vorgabe": V_VORFUEHRUNG, "anfragen": {}}),
    ("u-feld-im-fall", ["D13"], "Ein unbekanntes Feld im Fall.",
     {"vorgabe": V_VORFUEHRUNG, "anfragen": [], "zusatz": 1}),
    ("u-anfrage-ohne-einheit", ["D13"], "Eine Anfrage ohne einheit.",
     {"vorgabe": V_VORFUEHRUNG, "anfragen": [{"route": "cloud"}]}),
    ("u-einheit-text", ["D13"], "einheit ist kein Objekt.",
     {"vorgabe": V_VORFUEHRUNG, "anfragen": [{"einheit": "intern", "route": "cloud"}]}),
    ("u-einheit-feld", ["D13"], "Die Einheit trägt ein Feld außer klasse.",
     {"vorgabe": V_VORFUEHRUNG, "anfragen": [{"einheit": {"klasse": "intern", "titel": "x"}, "route": "cloud"}]}),
    ("u-anfrage-feld", ["D13"], "Die Anfrage trägt ein Feld außer einheit, route und kunde.",
     {"vorgabe": V_VORFUEHRUNG, "anfragen": [dict(anf("intern", "cloud"), person="p")]}),
    ("u-route-zahl", ["D13"], "route ist weder Text noch null.",
     {"vorgabe": V_VORFUEHRUNG, "anfragen": [anf("intern", 5)]}),
    ("u-kunde-zahl", ["D13"], "kunde ist weder Text noch null.",
     {"vorgabe": V_VORFUEHRUNG, "anfragen": [anf("intern", "lokal", 5)]}),
    ("u-zu-tief", ["D13"], "Verschachtelung über 64 Ebenen (im nicht ausgewerteten Feld beschreibung).",
     {"beschreibung": tief(70), "vorgabe": V_VORFUEHRUNG, "anfragen": []}),
    ("u-tiefe-65", ["D13"], "Verschachtelung 65; das oberste Objekt ist Ebene 1 (Nachtrag 20.11.).",
     {"beschreibung": tief(63), "vorgabe": V_VORFUEHRUNG, "anfragen": []}),
    ("u-doppel-fall", ["D13"], "Ein doppelter Schlüssel im Fall (Nachtrag 20.11., fail closed).",
     b'{"vorgabe": {"klassen": ["a"], "routen": [], "kunden": []}, "anfragen": [], "anfragen": []}'),
    ("u-doppel-route", ["D13"], "Ein doppelter Schlüssel in einer Route; der letzte Wert wäre lockerer (Nachtrag 20.11.).",
     b'{"vorgabe": {"klassen": ["intern", "kundendaten"], "routen": [{"schluessel": "cloud", "art": "cloud", '
     b'"klasse": "intern", "klasse": "kundendaten"}], "kunden": []}, "anfragen": [{"einheit": {"klasse": "kundendaten"}, '
     b'"route": "cloud"}]}'),
    ("u-doppel-einheit", ["D13"], "Ein doppelter Schlüssel in der Einheit (Nachtrag 20.11.).",
     b'{"vorgabe": {"klassen": ["intern", "kundendaten"], "routen": [{"schluessel": "lokal", "art": "lokal", '
     b'"klasse": "kundendaten"}], "kunden": []}, "anfragen": [{"einheit": {"klasse": "kundendaten", "klasse": "intern"}, '
     b'"route": "lokal"}]}'),
    ("u-doppel-tief", ["D13"], "Ein doppelter Schlüssel tief im nicht ausgewerteten Feld beschreibung (Nachtrag 20.11.).",
     b'{"beschreibung": [[{"x": 1, "x": 2}]], "vorgabe": {"klassen": ["a"], "routen": [], "kunden": []}, "anfragen": []}'),
    ungueltig_vorgabe("u-vorgabestufe-null", "vorgabestufe ist null (Nachtrag 20.11.).", setze(["vorgabestufe"], None)),
    ungueltig_vorgabe("u-klassen-leer", "klassen ist leer.", setze(["klassen"], [])),
    ungueltig_vorgabe("u-klassen-doppelt", "Eine Klasse steht doppelt in klassen.",
                      setze(["klassen"], ["oeffentlich", "intern", "intern", "kundendaten"])),
    ungueltig_vorgabe("u-klasse-form", "Ein Klassenschlüssel hat nicht die Schlüsselform.",
                      setze(["klassen"], ["oeffentlich", "Intern", "kundendaten"])),
    ungueltig_vorgabe("u-ohne-routen", "Das Pflichtfeld routen fehlt.", loesche(["routen"])),
    ungueltig_vorgabe("u-ohne-kunden", "Das Pflichtfeld kunden fehlt.", loesche(["kunden"])),
    ungueltig_vorgabe("u-vorgabe-feld", "Ein unbekanntes Feld in der Vorgabe.", setze(["zonen"], [])),
    ungueltig_vorgabe("u-route-doppelt", "Ein Routenschlüssel steht doppelt.",
                      setze(["routen", 1, "schluessel"], "cloud")),
    ungueltig_vorgabe("u-route-form", "Ein Routenschlüssel hat nicht die Schlüsselform.",
                      setze(["routen", 0, "schluessel"], "Cloud")),
    ungueltig_vorgabe("u-route-art", "art ist weder cloud noch lokal.", setze(["routen", 0, "art"], "hybrid")),
    ungueltig_vorgabe("u-route-ohne-art", "Das Pflichtfeld art fehlt.", loesche(["routen", 0, "art"])),
    ungueltig_vorgabe("u-route-klasse-unbekannt", "Die Klasse einer Route steht nicht in klassen.",
                      setze(["routen", 0, "klasse"], "geheim")),
    ungueltig_vorgabe("u-route-klasse-zahl", "Die Klasse einer Route ist weder Text noch null.",
                      setze(["routen", 0, "klasse"], 1)),
    ungueltig_vorgabe("u-route-feld", "Ein unbekanntes Feld an einer Route.", setze(["routen", 0, "zone"], "z1")),
    ungueltig_vorgabe("u-kunde-form", "Ein Kundenschlüssel hat nicht die Schlüsselform.",
                      setze(["kunden", 0, "schluessel"], "k nord")),
    ungueltig_vorgabe("u-kunde-doppelt", "Ein Kundenschlüssel steht doppelt.",
                      setze(["kunden"], [kunde("k-nord", erlaubt=["lokal"]), kunde("k-nord")])),
    ungueltig_vorgabe("u-erlaubt-unbekannt", "erlaubt nennt eine Route, die es nicht gibt.",
                      setze(["kunden", 0, "erlaubt"], ["lokal", "lokal-x"])),
    ungueltig_vorgabe("u-verboten-unbekannt", "verboten nennt eine Route, die es nicht gibt.",
                      setze(["kunden", 0, "verboten"], ["cloud-x"])),
    ungueltig_vorgabe("u-cloud-immer", "vorgabe in kundendaten_an_cloud ist nicht nie.",
                      setze(["kundendaten_an_cloud", "vorgabe"], "immer")),
    ungueltig_vorgabe("u-freigabe-lokal", "Eine Freigabe nennt eine Route der Art lokal.",
                      setze(["kundendaten_an_cloud", "freigaben"], [{"route": "lokal", "kunde": "k-nord"}])),
    ungueltig_vorgabe("u-freigabe-route-unbekannt", "Eine Freigabe nennt eine unbekannte Route.",
                      setze(["kundendaten_an_cloud", "freigaben"], [{"route": "cloud-x", "kunde": "k-nord"}])),
    ungueltig_vorgabe("u-freigabe-route-liste", "Nachtrag 20.11., 3: Die Route einer Freigabe ist eine Liste statt Text.",
                      setze(["kundendaten_an_cloud", "freigaben"], [{"route": ["cloud"], "kunde": "k-nord"}])),
    ungueltig_vorgabe("u-freigabe-kunde-unbekannt", "Eine Freigabe nennt einen unbekannten Kunden.",
                      setze(["kundendaten_an_cloud", "freigaben"], [{"route": "cloud", "kunde": "k-sued"}])),
    ungueltig_vorgabe("u-vorgabestufe-unbekannt", "vorgabestufe steht nicht in klassen.",
                      setze(["vorgabestufe"], "geheim")),
]


# ---------------------------------------------------------------- addendum A194 (rule D16, block modellklassen)

ROUTEN = [route("cloud-a", "cloud", "kundendaten"), route("cloud-i", "cloud", "intern"),
          route("lokal-a", "lokal", "kundendaten")]
KUNDEN = [kunde("k-a", erlaubt=["cloud-a", "cloud-i", "lokal-a"]), kunde("k-b", erlaubt=["cloud-a", "lokal-a"])]
V_LEER = {"klassen": KL3, "routen": ROUTEN, "kunden": KUNDEN, "kundendaten_an_cloud": freigaben(("cloud-a", "k-a"))}
V_AUSWAHL = dict(V_LEER, modellklassen=[eintrag("anb-a", ["oeffentlich", "kundendaten"], "modell-x"),
                                        eintrag("anb-a", ["oeffentlich", "intern"], "modell-y")])
V_ANBIETER = dict(V_LEER, modellklassen=[eintrag("anb-a", ["oeffentlich", "intern", "kundendaten"]),
                                         eintrag("anb-a", ["oeffentlich"], "modell-eng")])
V_LOKAL_ENG = dict(V_LEER, modellklassen=[eintrag("wb-lokal", ["oeffentlich", "intern"], "lokal-klein")])
V_ALT = {"klassen": KL3, "routen": ROUTEN, "kunden": KUNDEN,
         "kundendaten_an_cloud": freigaben(("cloud-a", "k-a"), ("cloud-a", "k-b"))}

FAELLE += [
    ("a194-ohne-eintrag-cloud", ["D16", "A194", "A50"],
     "Ohne Eintrag sieht ein Cloud-Modell keine Kundendaten, auch mit Freigabe und Route der höchsten Klasse; intern geht.",
     V_LEER, [
         (anf("kundendaten", "cloud-a", "k-a", "anb-a", "modell-x"), ("klasse-nicht-fuer-modell", "kundendaten")),
         (anf("intern", "cloud-a", None, "anb-a", "modell-x"), ("frei", "intern")),
         (anf("kundendaten", "lokal-a", "k-a", "wb-lokal", "lokal-klein"), ("frei", "kundendaten")),
     ]),
    ("a194-auswahl-statt-hoechstklasse", ["D16", "A194"],
     "Die Auswahl ist eine Menge: modell-x sieht kundendaten, aber nicht intern; modell-y desselben Anbieters sieht intern, aber keine Kundendaten.",
     V_AUSWAHL, [
         (anf("intern", "cloud-a", None, "anb-a", "modell-x"), ("klasse-nicht-fuer-modell", "intern")),
         (anf("oeffentlich", "cloud-a", None, "anb-a", "modell-x"), ("frei", "oeffentlich")),
         (anf("kundendaten", "cloud-a", "k-a", "anb-a", "modell-x"), ("frei", "kundendaten")),
         (anf("intern", "cloud-a", None, "anb-a", "modell-y"), ("frei", "intern")),
         (anf("kundendaten", "cloud-a", "k-a", "anb-a", "modell-y"), ("klasse-nicht-fuer-modell", "kundendaten")),
     ]),
    ("a194-route-enger-als-modell", ["D6", "D16", "A34"],
     "Der strengere Wert gewinnt: modell-x darf kundendaten, die Route cloud-i aber nur bis intern; umgekehrt sperrt das Modell auf der weiten Route.",
     V_AUSWAHL, [
         (anf("kundendaten", "cloud-i", "k-a", "anb-a", "modell-x"), ("klasse-ueber-route", "kundendaten")),
         (anf("intern", "cloud-i", None, "anb-a", "modell-x"), ("klasse-nicht-fuer-modell", "intern")),
         (anf("oeffentlich", "cloud-i", None, "anb-a", "modell-x"), ("frei", "oeffentlich")),
     ]),
    ("a194-modell-enger-als-route", ["D16", "A194"],
     "Ein lokales Modell mit eigenem Eintrag ist enger als seine Route; ein anderes Modell derselben Route bleibt bei der Vorgabe.",
     V_LOKAL_ENG, [
         (anf("kundendaten", "lokal-a", "k-a", "wb-lokal", "lokal-klein"), ("klasse-nicht-fuer-modell", "kundendaten")),
         (anf("intern", "lokal-a", None, "wb-lokal", "lokal-klein"), ("frei", "intern")),
         (anf("kundendaten", "lokal-a", "k-a", "wb-lokal", "lokal-gross"), ("frei", "kundendaten")),
     ]),
    ("a194-vorgabe-des-anbieters", ["D16", "A194", "A196"],
     "Der Eintrag ohne Modell ist die Vorgabe des Anbieters für jedes Modell ohne eigenen Eintrag; ein eigener Eintrag ersetzt sie.",
     V_ANBIETER, [
         (anf("kundendaten", "cloud-a", "k-a", "anb-a", "modell-neu"), ("frei", "kundendaten")),
         (anf("intern", "cloud-a", None, "anb-a", "modell-eng"), ("klasse-nicht-fuer-modell", "intern")),
         (anf("oeffentlich", "cloud-a", None, "anb-a", "modell-eng"), ("frei", "oeffentlich")),
         (anf("kundendaten", "cloud-a", "k-a", "anb-b", "modell-neu"), ("klasse-nicht-fuer-modell", "kundendaten")),
     ]),
    ("a194-modell-oder-anbieter-fehlt", ["D16", "D14", "A194"],
     "Fehlt das Modell, gilt der Schnitt aus Vorgabe des Anbieters und allen Modelleinträgen; fehlt der Anbieter, der Schnitt über alles samt sicherer Vorgabe. Leerer Text zählt wie null.",
     V_ANBIETER, [
         (anf("intern", "cloud-a", None, "anb-a", None), ("klasse-nicht-fuer-modell", "intern")),
         (anf("oeffentlich", "cloud-a", None, "anb-a", FEHLT), ("frei", "oeffentlich")),
         (anf("oeffentlich", "cloud-a", None, None, "modell-neu"), ("frei", "oeffentlich")),
         (anf("intern", "cloud-a", None, FEHLT, FEHLT), ("klasse-nicht-fuer-modell", "intern")),
         (anf("kundendaten", "lokal-a", "k-a", "", ""), ("klasse-nicht-fuer-modell", "kundendaten")),
         (anf("kundendaten", "cloud-a", "k-a", "ANB-A", "modell-neu"), ("klasse-nicht-fuer-modell", "kundendaten")),
     ]),
    ("a194-lockerung-je-kunde", ["D16", "D10", "D11", "A50", "A194"],
     "Das Modell darf Kundendaten (Vorgabe des Anbieters); geliefert wird nur an den Kunden mit Freigabe für die Route.",
     V_ANBIETER, [
         (anf("kundendaten", "cloud-a", "k-a", "anb-a", "modell-neu"), ("frei", "kundendaten")),
         (anf("kundendaten", "cloud-a", "k-b", "anb-a", "modell-neu"), ("kundendaten-an-cloud", "kundendaten")),
         (anf("kundendaten", "cloud-a", "k-c", "anb-a", "modell-neu"), ("kunde-ohne-eintrag", "kundendaten")),
         (anf("kundendaten", "cloud-a", None, "anb-a", "modell-neu"), ("kunde-fehlt", "kundendaten")),
     ]),
    ("a194-alte-datei", ["D16", "A194", "A50"],
     "Eine Vorgabe ohne Block modellklassen (alte Datei) wird gelesen; Freigaben je Route und Kunde allein reichen nicht mehr für die Cloud.",
     V_ALT, [
         (anf("kundendaten", "cloud-a", "k-a", "anb-a", "modell-x"), ("klasse-nicht-fuer-modell", "kundendaten")),
         (anf("kundendaten", "cloud-a", "k-a"), ("klasse-nicht-fuer-modell", "kundendaten")),
         (anf("intern", "cloud-a"), ("frei", "intern")),
         (anf("kundendaten", "lokal-a", "k-b"), ("frei", "kundendaten")),
     ]),
    # Addendum A199: a list of recipients; every recipient must have the class (the advisor has no rule of its own)
    ("a199-zwei-empfaenger-einer-ohne-klasse", ["D16", "A199"],
     "Zwei Empfänger: modell-x arbeitet und darf kundendaten, modell-y berät und darf es nicht; das Tor sperrt. Leere Liste: gesperrt.",
     V_AUSWAHL, [
         (anf("kundendaten", "cloud-a", "k-a", empfaenger=[empf("anb-a", "modell-x"), empf("anb-a", "modell-y", "beraet")]),
          ("klasse-nicht-fuer-modell", "kundendaten")),
         (anf("kundendaten", "cloud-a", "k-a", empfaenger=[empf("anb-a", "modell-x")]), ("frei", "kundendaten")),
         (anf("oeffentlich", "cloud-a", None, empfaenger=[empf("anb-a", "modell-x"), empf("anb-a", "modell-y", "beraet")]),
          ("frei", "oeffentlich")),
         (anf("oeffentlich", "lokal-a", None, empfaenger=[]), ("klasse-nicht-fuer-modell", "oeffentlich")),
     ]),
    ("a199-zwei-empfaenger-mit-klasse", ["D16", "A199", "A196"],
     "Zwei Empfänger mit der Klasse in ihrer Auswahl (Vorgabe des Anbieters): das Tor erlaubt; die alte Form gilt wie ein Empfänger mit rolle arbeitet.",
     V_ANBIETER, [
         (anf("kundendaten", "cloud-a", "k-a", empfaenger=[empf("anb-a", "modell-neu"), empf("anb-a", "modell-zwei", "beraet")]),
          ("frei", "kundendaten")),
         (anf("kundendaten", "cloud-a", "k-a", "anb-a", "modell-neu"), ("frei", "kundendaten")),
         (anf("kundendaten", "cloud-a", "k-a", empfaenger=[empf("anb-a", "modell-neu"), empf("anb-a", "modell-eng", "beraet")]),
          ("klasse-nicht-fuer-modell", "kundendaten")),
     ]),
]


def ungueltig_mit(name, beschreibung, mk):
    v = json.loads(json.dumps(V_LEER))
    v["modellklassen"] = mk
    return (name, ["D13", "A194"], beschreibung,
            {"name": name, "vorgabe": v, "anfragen": [anf("intern", "cloud-a", None, "anb-a", "modell-x")]})


UNGUELTIG += [
    ungueltig_mit("a194-u-klasse-unbekannt", "Eine Klasse der Auswahl steht nicht in klassen.",
                  [eintrag("anb-a", ["geheim"])]),
    ungueltig_mit("a194-u-klasse-doppelt", "Eine Klasse steht zweimal in der Auswahl.",
                  [eintrag("anb-a", ["intern", "intern"])]),
    ungueltig_mit("a194-u-eintrag-doppelt", "Zwei Einträge für dasselbe Paar aus Anbieter und Modell.",
                  [eintrag("anb-a", ["intern"], "m"), eintrag("anb-a", ["oeffentlich"], "m")]),
    ungueltig_mit("a194-u-vorgabe-doppelt", "Zwei Vorgaben desselben Anbieters (Einträge ohne Modell).",
                  [eintrag("anb-a", ["intern"]), eintrag("anb-a", [])]),
    ungueltig_mit("a194-u-anbieter-form", "Der Anbieter hat nicht die Schlüsselform.",
                  [eintrag("Anb-A", ["intern"])]),
    ungueltig_mit("a194-u-modell-form", "Das Modell verletzt die Namensregel von Vertrag 1.",
                  [eintrag("anb-a", ["intern"], "modell x")]),
    ungueltig_mit("a194-u-modell-null", "modell null ist kein gültiger Wert; ohne Modell fehlt das Feld.",
                  [{"anbieter": "anb-a", "modell": None, "klassen": ["intern"]}]),
    ungueltig_mit("a194-u-feld-unbekannt", "Ein Eintrag mit unbekanntem Feld.",
                  [{"anbieter": "anb-a", "klassen": ["intern"], "route": "cloud-a"}]),
    ungueltig_mit("a194-u-klassen-fehlt", "Ein Eintrag ohne klassen.", [{"anbieter": "anb-a"}]),
    ungueltig_mit("a194-u-block-objekt", "modellklassen ist keine Liste.", {"anb-a": ["intern"]}),
    ungueltig_mit("a194-u-block-null", "modellklassen null ist kein gültiger Wert.", None),
    ("a194-u-anfrage-anbieter-zahl", ["A194"], "anbieter in der Anfrage ist weder Text noch null.",
     {"name": "x", "vorgabe": V_LEER, "anfragen": [anf("intern", "cloud-a", None, 7, "m")]}),
    ("a194-u-anfrage-modell-liste", ["A194"], "modell in der Anfrage ist weder Text noch null.",
     {"name": "x", "vorgabe": V_LEER, "anfragen": [anf("intern", "cloud-a", None, "anb-a", ["m"])]}),
    ("a199-u-rolle-unbekannt", ["A199"], "Ein Empfänger mit einer Rolle außer arbeitet und beraet.",
     {"name": "x", "vorgabe": V_LEER, "anfragen": [anf("intern", "cloud-a", empfaenger=[empf("anb-a", "m", "prueft")])]}),
    ("a199-u-beide-formen", ["A199"], "Eine Anfrage mit empfaenger und zugleich anbieter.",
     {"name": "x", "vorgabe": V_LEER, "anfragen": [anf("intern", "cloud-a", None, "anb-a", empfaenger=[empf("anb-a")])]}),
]


# ---------------------------------------------------------------- addendum 18.12.2026 (rule D17, strenge_klassen)

KL4 = ["oeffentlich", "intern", "streng", "kundendaten"]
V_STRENG = {"klassen": KL4,
            "routen": [route("l-streng", "lokal", "streng"), route("l-kd", "lokal", "kundendaten"),
                       route("l-intern", "lokal", "intern")],
            "kunden": [kunde("k-a", erlaubt=["l-streng", "l-kd", "l-intern"])],
            "kundendaten_an_cloud": NIE, "strenge_klassen": ["streng"]}
V_STRENG_OHNE = {k: w for k, w in V_STRENG.items() if k != "strenge_klassen"}

FAELLE += [
    ("d17-strenge-klasse-nur-eigene-route", ["D17", "D6"],
     "Eine strenge Klasse geht nur auf eine Route genau ihrer Klasse; eine höhere Route sperrt sie, eine niedrigere sperrt D6.",
     V_STRENG, [
         (anf("streng", "l-streng"), ("frei", "streng")),
         (anf("streng", "l-kd"), ("klasse-nur-eigene-route", "streng")),
         (anf("streng", "l-kd", "k-a"), ("klasse-nur-eigene-route", "streng")),
         (anf("streng", "l-intern"), ("klasse-ueber-route", "streng")),
         (anf("intern", "l-streng"), ("frei", "intern")),
         (anf("intern", "l-kd"), ("frei", "intern")),
         (anf("kundendaten", "l-streng", "k-a"), ("klasse-ueber-route", "kundendaten")),
     ]),
    ("d17-ohne-strenge-klassen", ["D6", "D17"],
     "Ohne strenge_klassen gilt D6 allein: die Route der höchsten Klasse nimmt auch streng an.",
     V_STRENG_OHNE, [
         (anf("streng", "l-kd"), ("frei", "streng")),
         (anf("streng", "l-streng"), ("frei", "streng")),
     ]),
]


def ungueltig_streng(name, beschreibung, sk):
    v = json.loads(json.dumps(V_STRENG))
    v["strenge_klassen"] = sk
    return (name, ["D13", "D17"], beschreibung, {"name": name, "vorgabe": v, "anfragen": [anf("intern", "l-intern")]})


UNGUELTIG += [
    ungueltig_streng("d17-u-klasse-unbekannt", "Eine strenge Klasse steht nicht in klassen.", ["geheim"]),
    ungueltig_streng("d17-u-klasse-doppelt", "Eine strenge Klasse steht zweimal in der Liste.", ["streng", "streng"]),
    ungueltig_streng("d17-u-keine-liste", "strenge_klassen ist keine Liste.", "streng"),
    ungueltig_streng("d17-u-null", "strenge_klassen null ist kein gültiger Wert.", None),
]


# ---------------------------------------------------------------- reference (only to check the tables above)

def modellklassen_gueltig(mk, klassen):
    """The block modellklassen of the addendum A194, point 1."""
    if not isinstance(mk, list) or len(mk) > 256 or not isinstance(klassen, list):
        return False
    gesehen = set()
    for e in mk:
        if not isinstance(e, dict) or not set(e) <= {"anbieter", "modell", "klassen"} or not {"anbieter", "klassen"} <= set(e):
            return False
        if not isinstance(e["anbieter"], str) or SCHLUESSEL.fullmatch(e["anbieter"]) is None:
            return False
        if "modell" in e and (not isinstance(e["modell"], str) or MODELL.fullmatch(e["modell"]) is None):
            return False
        kl = e["klassen"]
        if not isinstance(kl, list) or not all(isinstance(x, str) and x in klassen for x in kl) or len(kl) != len(set(kl)):
            return False
        if (e["anbieter"], e.get("modell")) in gesehen:
            return False
        gesehen.add((e["anbieter"], e.get("modell")))
    return True


def gueltig(v):
    """True if the vorgabe is valid by rust/spec/VERTRAEGE.md, section 2."""
    def ist_schl(x):
        return isinstance(x, str) and SCHLUESSEL.fullmatch(x) is not None

    def einmalig(xs):
        return len(xs) == len(set(xs))

    if not isinstance(v, dict) or not set(v) <= {"klassen", "vorgabestufe", "routen", "kunden", "kundendaten_an_cloud",
                                                 "modellklassen", "strenge_klassen"}:
        return False
    if "strenge_klassen" in v:
        sk = v["strenge_klassen"]
        if (not isinstance(sk, list) or not isinstance(v.get("klassen"), list)
                or not all(isinstance(x, str) and x in v["klassen"] for x in sk) or len(sk) != len(set(sk))):
            return False
    if "modellklassen" in v and not modellklassen_gueltig(v["modellklassen"], v.get("klassen")):
        return False
    if not {"klassen", "routen", "kunden"} <= set(v):
        return False
    kl = v["klassen"]
    if not isinstance(kl, list) or not kl or not all(ist_schl(k) for k in kl) or not einmalig(kl):
        return False
    if "vorgabestufe" in v and v["vorgabestufe"] not in kl:
        return False
    routen = v["routen"]
    if not isinstance(routen, list):
        return False
    for r in routen:
        if not isinstance(r, dict) or not set(r) <= {"schluessel", "art", "klasse"} or not {"schluessel", "art"} <= set(r):
            return False
        if not ist_schl(r["schluessel"]) or r["art"] not in ("cloud", "lokal"):
            return False
        if r.get("klasse") is not None and r["klasse"] not in kl:
            return False
    rn = [r["schluessel"] for r in routen]
    if not einmalig(rn):
        return False
    art = {r["schluessel"]: r["art"] for r in routen}
    kunden = v["kunden"]
    if not isinstance(kunden, list):
        return False
    for k in kunden:
        if not isinstance(k, dict) or not set(k) <= {"schluessel", "erlaubt", "verboten"} or "schluessel" not in k:
            return False
        if not ist_schl(k["schluessel"]):
            return False
        for feld in ("erlaubt", "verboten"):
            liste = k.get(feld, [])
            if not isinstance(liste, list) or not all(isinstance(x, str) and x in art for x in liste):
                return False
    kn = [k["schluessel"] for k in kunden]
    if not einmalig(kn):
        return False
    kc = v.get("kundendaten_an_cloud", {"vorgabe": "nie"})
    if not isinstance(kc, dict) or not set(kc) <= {"vorgabe", "freigaben"} or kc.get("vorgabe") != "nie":
        return False
    fr = kc.get("freigaben", [])
    if not isinstance(fr, list):
        return False
    for f in fr:
        if not isinstance(f, dict) or set(f) != {"route", "kunde"}:
            return False
        # Nachtrag 20.11., 3: a route that is not a text is invalid (a list is not hashable and must not raise)
        if not isinstance(f["route"], str) or art.get(f["route"]) != "cloud" or f["kunde"] not in kn:
            return False
    return True


def auswahl(v, art, anbieter, modell):
    """The classes the model may see (addendum A194, point 3), before the class of the route."""
    kl = v["klassen"]
    sicher = set(kl) if art == "lokal" else set(kl[:-1])
    mk = v.get("modellklassen", [])
    if anbieter is None:
        s = set(sicher)
        for e in mk:
            s &= set(e["klassen"])
        return s
    eigene = [e for e in mk if e["anbieter"] == anbieter]
    vorgabe = next((set(e["klassen"]) for e in eigene if "modell" not in e), sicher)
    if modell is None:
        s = set(vorgabe)
        for e in eigene:
            if "modell" in e:
                s &= set(e["klassen"])
        return s
    return next((set(e["klassen"]) for e in eigene if e.get("modell") == modell), vorgabe)


def referenz(v, a):
    """(reason, effective class) by rust/spec/VERTRAEGE.md, section 4, with the addendum of 18.12.2026 (separate axes)."""
    kl = v["klassen"]
    top = kl[-1]
    routen = {r["schluessel"]: r for r in v["routen"]}
    kunden = {k["schluessel"]: k for k in v["kunden"]}
    frei = {(f["route"], f["kunde"]) for f in v.get("kundendaten_an_cloud", {}).get("freigaben", [])}
    roh = a["einheit"].get("klasse")
    r_ = a.get("route")
    k_ = a.get("kunde")
    # D4 and D5: the effective class is the own class; a missing (null) or unknown class has none, and the customer
    # does not raise it. The vorgabestufe is given when a unit is read in, never in the gate (A35, way i).
    eigene = roh if isinstance(roh, str) and roh in kl else None
    wirksam = eigene
    if not r_:
        return "route-fehlt", wirksam
    r = routen.get(r_)
    if r is None or r.get("klasse") is None:
        return "route-ohne-klasse", wirksam
    if eigene is None:
        return "einheit-ohne-klasse", wirksam
    if kl.index(wirksam) > kl.index(r["klasse"]):
        return "klasse-ueber-route", wirksam
    # D17 (addendum of 18.12.2026): a strict class goes only to a route of exactly this class
    if wirksam in v.get("strenge_klassen", []) and r["klasse"] != wirksam:
        return "klasse-nur-eigene-route", wirksam
    # A199: the class must be in the selection of every recipient; no recipient at all frees nothing (fail closed)
    empfaenger = empfaenger_von(a)
    if not empfaenger or any(wirksam not in auswahl(v, r["art"], an, mo) for an, mo in empfaenger):
        return "klasse-nicht-fuer-modell", wirksam
    # D7: the highest class without a customer
    if k_ is None:
        return ("kunde-fehlt" if wirksam == top else "frei"), wirksam
    # D8 to D11 for every unit with a customer, whatever its class; the customer only narrows
    k = kunden.get(k_)
    if k is None:
        return "kunde-ohne-eintrag", wirksam
    if r_ in k.get("verboten", []):
        return "route-fuer-kunde-verboten", wirksam
    if r_ not in k.get("erlaubt", []):
        return "route-fuer-kunde-nicht-erlaubt", wirksam
    if r["art"] == "cloud" and (r_, k_) not in frei:
        return "kundendaten-an-cloud", wirksam
    return "frei", wirksam


def antwort(grund, klasse, route_):
    text = MELDUNG[grund]
    if "{route}" in text:
        text = text.replace("{route}", route_)
    return {"darf": grund == "frei", "grund": grund, "klasse": klasse, "meldung": text}


def tiefe(x):
    if isinstance(x, dict):
        return 1 + max((tiefe(y) for y in x.values()), default=0)
    if isinstance(x, list):
        return 1 + max((tiefe(y) for y in x), default=0)
    return 0


FEHLER = []


def main():
    dateien = {}
    namen = set()
    for name, regeln, beschreibung, v, paare in FAELLE:
        assert name not in namen, name
        namen.add(name)
        if name in MIT_ANBIETER:
            v = dict(v, modellklassen=ANB_ALLE)
            paare = [(dict(a, anbieter="anb-a"), erw) for a, erw in paare]
        assert gueltig(v), f"{name}: Vorgabe ungueltig"
        anfragen, antworten = [], []
        for a, (grund, klasse) in paare:
            assert anfrage_form_gueltig(a), (name, a)
            ref = referenz(v, a)
            if ref != (grund, klasse):
                FEHLER.append(f"{name}[{len(anfragen)}]: {a} erwartet {(grund, klasse)}, Referenz {ref}")
            anfragen.append(a)
            antworten.append(antwort(grund, klasse, a.get("route")))
        fall = {"name": name, "regeln": regeln, "beschreibung": beschreibung, "vorgabe": v, "anfragen": anfragen}
        if name in TIEFE:
            fall["beschreibung"] = tief(TIEFE[name] - 2)
            assert tiefe(fall) == TIEFE[name], (name, tiefe(fall))
        dateien[name] = (json.dumps(fall, ensure_ascii=False, indent=1).encode() + b"\n",
                         {"exit": 0, "ausgabe": {"antworten": antworten}})
    assert not FEHLER, "Erwartungen gegen die Referenz:\n" + "\n".join(FEHLER)
    # Nachtrag 20.11., 3: each new invalid case has a valid twin that differs only in the changed value
    zwilling = json.loads(json.dumps(V_VORFUEHRUNG))
    zwilling["kundendaten_an_cloud"] = {"vorgabe": "nie", "freigaben": [{"route": "cloud", "kunde": "k-nord"}]}
    assert gueltig(zwilling), "Zwilling von u-freigabe-route-liste ungueltig"
    for name, regeln, beschreibung, fall in UNGUELTIG:
        assert name not in namen, name
        namen.add(name)
        if isinstance(fall, bytes):
            roh = fall
        else:
            v = fall.get("vorgabe")
            erwartet_ungueltig = (v is None or not gueltig(v) or set(fall) - {"name", "regeln", "beschreibung", "vorgabe", "anfragen"}
                                  or not isinstance(fall.get("anfragen"), list) or tiefe(fall) > 64
                                  or any(not anfrage_form_gueltig(a) for a in fall["anfragen"]))
            assert erwartet_ungueltig, f"{name}: Fall waere gueltig"
            roh = json.dumps(fall, ensure_ascii=False).encode() + b"\n"
        dateien[name] = (roh, {"exit": 2, "regeln": regeln, "beschreibung": beschreibung})
    if ZIEL.exists():
        shutil.rmtree(ZIEL)
    (ZIEL / "faelle").mkdir(parents=True)
    (ZIEL / "erwartet").mkdir(parents=True)
    for name, (roh, erw) in sorted(dateien.items()):
        (ZIEL / "faelle" / f"{name}.json").write_bytes(roh)
        (ZIEL / "erwartet" / f"{name}.json").write_text(json.dumps(erw, ensure_ascii=False, indent=1) + "\n",
                                                       encoding="utf-8")
    gueltige = sum(1 for _, (_, e) in dateien.items() if e["exit"] == 0)
    anfragen = sum(len(p) for *_, p in FAELLE)
    print(f"{len(dateien)} Faelle ({gueltige} gueltig mit {anfragen} Anfragen, {len(dateien) - gueltige} ungueltig)")
    return 0


if __name__ == "__main__":
    sys.exit(main())
