#!/usr/bin/env python3
"""Fallbauer des Nachtrags „Anfrage des Dienstes“ zu Vertrag 4 (README.md in diesem Ordner). Nur Standardbibliothek.

Aufruf: python3 -I -B rust/spec/such-socket/dienst/bau_faelle.py
Schreibt faelle/<name>.json und erwartet/<name>.json. Jede Erwartung rechnet die Referenz unten nach (Abschnitte 2 bis 6);
weicht sie von der ausgeschriebenen Absicht des Falls ab, schreibt das Skript nichts und endet mit 1. Bei gleichem Stand
ist die Ausgabe Byte für Byte gleich. Alle Notizen, Kunden und Klassen sind erfunden.

`darf` ist eine wörtliche Kopie aus ../bauen.py (Vertrag 4); pruefen.py vergleicht den Quelltext beider.
Gegenproben: bauen(mutant="G1") .. "G8" rechnet mit einem Fehler der Referenz (README, Abschnitt 7).
"""
from __future__ import annotations

import json
import re
import sys
from pathlib import Path

HIER = Path(__file__).resolve().parent
SCHLUESSEL = re.compile(r"^[a-z0-9][a-z0-9._-]{0,63}$")
WORT = "Pegelquell"
SITZUNG = "s-dienst-1"
FEHLT = object()

EINSTELLUNGEN = {
    "fassung": 1,
    "klassen": ["oeffentlich", "intern", "vertraulich", "kundendaten"],
    "vorgabestufe": "kundendaten",
    "routen": [
        {"schluessel": "cloud", "art": "cloud", "klasse": "intern"},
        {"schluessel": "lokal", "art": "lokal", "klasse": "kundendaten"},
    ],
    "kunden": [
        {"schluessel": "k-nord", "erlaubt": ["lokal"], "verboten": []},
        {"schluessel": "k-sued", "erlaubt": [], "verboten": []},
    ],
    "kundendaten_an_cloud": {"vorgabe": "nie", "freigaben": []},
}


def text_json(wert) -> str:
    return json.dumps(wert, ensure_ascii=False, indent=1) + "\n"


# --- Tor nach Vertrag 3: wörtlich aus ../bauen.py ----------------------------------------------------------------
def darf(einst: dict, klasse, kunde, route_key: str) -> tuple[bool, str, str | None]:
    klassen = einst["klassen"]
    route = next(r for r in einst["routen"] if r["schluessel"] == route_key)
    if klasse is None:
        # Einlesen: eine Notiz ohne Klasse bekommt die Vorgabestufe (A35); darf selbst sperrt sie (Nachtrag 18.12.2026).
        klasse = einst.get("vorgabestufe", klassen[-1])
    if not isinstance(klasse, str) or klasse not in klassen:
        return False, "einheit-ohne-klasse", None
    pos, hoechste = klassen.index(klasse), len(klassen) - 1
    # Der Kunde hebt die Klasse nicht (Vertrag 3, Nachtrag 18.12.2026); seine Regeln gelten für jede Klasse.
    wirksam = klassen[pos]
    if pos > klassen.index(route["klasse"]):
        return False, "klasse-ueber-route", wirksam
    if kunde is None and pos == hoechste:
        return False, "kunde-fehlt", wirksam
    if kunde is not None:
        eintrag = next((k for k in einst["kunden"] if k["schluessel"] == kunde), None)
        if eintrag is None:
            return False, "kunde-ohne-eintrag", wirksam
        if route_key in eintrag.get("verboten", []):
            return False, "route-fuer-kunde-verboten", wirksam
        if route_key not in eintrag.get("erlaubt", []):
            return False, "route-fuer-kunde-nicht-erlaubt", wirksam
        freigaben = einst["kundendaten_an_cloud"]["freigaben"]
        if route["art"] == "cloud" and {"route": route_key, "kunde": kunde} not in freigaben:
            return False, "kundendaten-an-cloud", wirksam
    return True, "frei", wirksam


class Notiz:
    """Eine erfundene Notiz: rel, Frontmatter (Reihenfolge wie angegeben) und Text mit dem Suchwort."""

    def __init__(self, rel: str, titel: str, **felder):
        self.rel = rel
        self.titel = titel
        self.felder = felder

    def text(self) -> str:
        zeilen = ["---", f"title: {json.dumps(self.titel, ensure_ascii=False)}", 'type: "note"']
        for k, v in self.felder.items():
            zeilen.append(f"{k.replace('_', '-')}: {json.dumps(v, ensure_ascii=False)}")
        zeilen += ["---", "", f"{self.titel}. Der {WORT} gilt hier. {WORT}.", ""]
        return "\n".join(zeilen)

    def feld(self, name):
        return self.felder.get(name, FEHLT)

    def eingaben(self):
        """(klasse für darf, kunde für darf, kunde fürs Protokoll) wie bauen.py `eingaben`."""
        k = self.feld("datenklasse")
        klasse = None if k is FEHLT else k
        ku = self.feld("kunde")
        kunde = None if ku is FEHLT else ku
        if kunde is not None and not isinstance(kunde, str):
            kunde = ""
        log = kunde if isinstance(kunde, str) and SCHLUESSEL.match(kunde) else None
        return klasse, kunde, log


# --- Referenz (Abschnitte 3, 4 und 6) ---

def im_korpus(n: Notiz, kunde: str | None, mutant: str | None) -> bool:
    ku = n.feld("kunde")
    if ku is FEHLT or ku is None:
        return True
    if mutant == "G1":
        return True
    if kunde is None:
        return mutant == "G2"
    return ku == kunde


def raum(rel: str, spaces: list) -> str:
    best, laenge = "kern", -1
    for eintrag in spaces:
        mount = eintrag["mount"].strip("/")
        if (rel == mount or rel.startswith(mount + "/")) and len(mount) > laenge:
            best, laenge = eintrag["space"], len(mount)
    return best


def nachfolger_rels(n: Notiz, alle: list[Notiz]) -> list[str]:
    ziel = n.feld("superseded_by")
    if ziel is FEHLT:
        return []
    nach_name = {Path(x.rel).stem: x.rel for x in alle}
    return [nach_name[link.strip("[]")] for link in ziel if link.strip("[]") in nach_name]


def soll_klasse(n: Notiz, mutant: str | None) -> str:
    """Das Feld `klasse` der Antwort an braind: `datenklasse`, ohne Wert die `vorgabestufe` (Abschnitt 6)."""
    k = n.feld("datenklasse")
    if k is FEHLT or k is None:
        return EINSTELLUNGEN["klassen"][0] if mutant == "G3" else EINSTELLUNGEN["vorgabestufe"]
    return k


def suchen(notizen, route, kunde, spaces, mutant, *, dienst: bool, felder: bool):
    """Eine Suche über den ganzen Korpus: (Soll der Antwort, Protokollzeilen)."""
    e = EINSTELLUNGEN
    # Der Korpus gilt seit dem Nachtrag 18.12.2026 in jeder Betriebsart (Vertrag 4, "Kunde der Sitzung").
    korpus = [n for n in notizen if im_korpus(n, kunde, mutant)]
    erlaubt, gruppen = {}, {}
    for n in korpus:
        klasse, ku, log = n.eingaben()
        if mutant == "G3" and klasse is None:
            klasse = e["klassen"][0]
        ok, grund, wirksam = darf(e, klasse, ku, route)
        if ok or (mutant == "G8" and dienst):
            erlaubt[n.rel] = (n, wirksam)
        else:
            schluessel = (wirksam, log, grund)
            gruppen[schluessel] = gruppen.get(schluessel, 0) + 1
    if len(gruppen) > 1 and mutant is None:
        raise ValueError("mehr als eine Gruppe gesperrter Treffer: die Folge der Zeilen hinge von der Rangfolge ab")
    zeilen = [{"aktionsname": "ausgabe.gesperrt", "ergebnis": "gesperrt", "fassung": 2, "route": route,
               "sitzung": SITZUNG, "klasse": kl, "kunde": ku, "grund": gr, "anzahl": a}
              for (kl, ku, gr), a in gruppen.items()]
    soll = {"fallback": True, "rels_menge": sorted(erlaubt), "gesperrt": sum(gruppen.values())}
    if felder:
        f_alle = {}
        for rel in sorted(erlaubt):
            n, _ = erlaubt[rel]
            klasse = soll_klasse(n, mutant)
            ku = n.feld("kunde")
            f = {"klasse": klasse, "kunde": None if ku is FEHLT else ku, "space": raum(rel, spaces)}
            nf = [r for r in nachfolger_rels(n, notizen) if r in erlaubt or mutant == "G4"]
            if nf:
                f["abgeloest_durch"] = []
                for r in nf:
                    x = next(y for y in notizen if y.rel == r)
                    kux = x.feld("kunde")
                    f["abgeloest_durch"].append({"klasse": soll_klasse(x, mutant),
                                                 "kunde": None if kux is FEHLT else kux, "rel": r,
                                                 "space": raum(r, spaces)})
            f_alle[rel] = f
        soll["felder"] = f_alle
    else:
        soll["treffer_ohne"] = ["klasse", "kunde"]
        texte = {}
        for rel in sorted(erlaubt):
            nf = [r for r in nachfolger_rels(erlaubt[rel][0], notizen) if r in erlaubt]
            if nf:
                texte[rel] = nf
        if texte:
            soll["abgeloest_text"] = texte
    return soll, zeilen


# --- Aufruf (Abschnitt 2) ---

def start_exit(args: list[str], mutant: str | None) -> int | None:
    opts, i = {}, 2
    while i < len(args):
        a = args[i]
        name, gleich, wert = a[2:].partition("=")
        if name in opts:
            return 64
        if name == "probelauf":
            opts[name] = True
            i += 1
            continue
        if not gleich:
            wert = args[i + 1]
            i += 2
        else:
            i += 1
        opts[name] = wert
    kunden = [x["schluessel"] for x in EINSTELLUNGEN["kunden"]]
    if "dienst" in opts:
        if opts["dienst"] != "braind":
            return 64
        if any(v in opts for v in ("probelauf", "marker", "marker-zaehlung")):
            return 64
        if opts.get("socket-rechte", "0600") != "0600":
            return 64
        if "kunde" in opts and not SCHLUESSEL.match(opts["kunde"]):
            return 64
        if "kunde" in opts and opts["kunde"] not in kunden:
            return 78
        return None
    # --kunde ohne --dienst ist der Kunde der Sitzung (Nachtrag 18.12.2026); er muss in den Einstellungen stehen.
    if "kunde" in opts and not SCHLUESSEL.match(opts["kunde"]):
        return 64
    if "kunde" in opts and opts["kunde"] not in kunden and mutant != "G7":
        return 78
    return None


# --- Fälle ---

def args_dienst(route="cloud", kunde=None, extra=()):
    a = ["sitzung", "{root}/vault", "--socket", "{sock}", "--route", route, "--sitzung", SITZUNG,
         "--einstellungen", "{root}/aux/einstellungen.json", "--protokoll", "{root}/protokoll", "--dienst", "braind"]
    if kunde is not None:
        a += ["--kunde", kunde]
    return a + list(extra)


def args_sitzung(route="cloud", extra=(), kunde=None):
    a = ["sitzung", "{root}/vault", "--socket", "{sock}", "--route", route, "--sitzung", SITZUNG,
         "--einstellungen", "{root}/aux/einstellungen.json", "--protokoll", "{root}/protokoll"]
    if kunde is not None:
        a += ["--kunde", kunde]
    return a + list(extra)


def suche(id_=1, peer=None):
    s = {"request": {"op": "search", "query": WORT, "k": 50, "id": id_}}
    if peer:
        s["peer"] = peer
    return s


OEFF = Notiz("allgemein/aushang.md", "Aushang", datenklasse="oeffentlich")
INTERN = Notiz("betrieb/schichtplan.md", "Schichtplan", datenklasse="intern")
TEAM = Notiz("wissen/team/ablauf.md", "Ablauf", datenklasse="intern")
VERTR = Notiz("betrieb/qkx41-budget.md", "Budget qkx41", datenklasse="vertraulich")
OHNE = Notiz("betrieb/notiz-ohne-klasse.md", "Ohne Klasse")
NORD = Notiz("kunden/nord/liefertermin.md", "Liefertermin", datenklasse="kundendaten", kunde="k-nord")
NORD_OHNE = Notiz("kunden/nord/notiz-ohne-klasse.md", "Ohne Klasse Nord", kunde="k-nord")
NORD_I = Notiz("kunden/nord/ansprechpartner.md", "Ansprechpartner", datenklasse="intern", kunde="k-nord")
NORD_Q = Notiz("kunden/nord/qkx47-liefertermin.md", "Liefertermin qkx47", datenklasse="kundendaten", kunde="k-nord")
SUED = Notiz("kunden/sued/qkx49-abnahme.md", "Abnahme qkx49", datenklasse="kundendaten", kunde="k-sued")
UNBEK = Notiz("kunden/west/qkx50-angebot.md", "Angebot qkx50", datenklasse="kundendaten", kunde="k-west")
KZAHL = Notiz("kunden/qkx51-kunde-zahl.md", "Kunde Zahl qkx51", datenklasse="intern", kunde=7)
KLEER = Notiz("kunden/qkx52-kunde-leer.md", "Kunde leer qkx52", datenklasse="intern", kunde="")
SPACES = [{"mount": "kunden/nord", "space": "p-nord"}, {"mount": "wissen/team", "space": "p-team"}]


def marken(rels) -> list[str]:
    return sorted({m for r in rels for m in re.findall(r"qkx[0-9]+", r)})


def dateien(notizen):
    f = {f"vault/{n.rel}": n.text() for n in notizen}
    f["vault/.brain/spaces.lock"] = text_json({"spaces": SPACES})
    f["aux/einstellungen.json"] = text_json(EINSTELLUNGEN)
    return f


def tabelle():
    """(name, beschreibung, notizen, art, route, kunde, schritte, absicht). art: dienst, sitzung; absicht: rels und gesperrt."""
    t = []
    t.append(("d-felder-cloud", "Peer braind auf der Stufe intern: klasse, kunde und space je Treffer, space auch kern",
              [OEFF, INTERN, TEAM], "dienst", "cloud", None, None, ([OEFF.rel, INTERN.rel, TEAM.rel], 0)))
    t.append(("d-ohne-kunde-keine-kundennotiz", "Prozess ohne --kunde: keine Notiz mit Kunden, auch nicht auf lokal; eine "
              "Notiz ohne Klasse und ohne Kunden sperrt das Tor (kunde-fehlt)", [OEFF, OHNE, NORD_Q, SUED, KZAHL, KLEER],
              "dienst", "lokal", None, None, ([OEFF.rel], 1)))
    t.append(("d-kunde-fremd-fehlt", "Kundenprozess k-nord: nie k-sued, nie ein Kunde ohne Eintrag, als Zahl oder leer; "
              "nichts davon zaehlt in gesperrt", [OEFF, NORD, NORD_I, NORD_OHNE, SUED, UNBEK, KZAHL, KLEER], "dienst", "lokal",
              "k-nord", None, ([OEFF.rel, NORD.rel, NORD_I.rel, NORD_OHNE.rel], 0)))
    t.append(("d-tor-bleibt", "das Tor bleibt: eine vertrauliche Notiz im Ordner der Stufe intern sperrt darf mit Zeile",
              [OEFF, VERTR], "dienst", "cloud", None, None, ([OEFF.rel], 1)))
    t.append(("d-kunde-ohne-freigabe", "Kundenprozess k-sued auf lokal: das Tor sperrt die Kundennotiz "
              "(route-fuer-kunde-nicht-erlaubt)", [OEFF, SUED], "dienst", "lokal", "k-sued", None, ([OEFF.rel], 1)))
    alt = Notiz("projekte/regel-alt.md", "Regel alt", datenklasse="intern", status="superseded",
                superseded_by=["[[qkx53-regel-geheim]]", "[[regel-neu]]"])
    neu = Notiz("projekte/regel-neu.md", "Regel neu", datenklasse="oeffentlich")
    geheim = Notiz("projekte/qkx53-regel-geheim.md", "Regel geheim qkx53", datenklasse="vertraulich")
    t.append(("d-nachfolger-objekte", "abgeloest_durch als Objekte mit klasse, kunde, space; der gesperrte Nachfolger fehlt",
              [alt, neu, geheim], "dienst", "cloud", None, None, ([alt.rel, neu.rel], 1)))
    altk = Notiz("kunden/nord/angebot-alt.md", "Angebot alt", datenklasse="kundendaten", kunde="k-nord",
                 status="superseded", superseded_by=["[[qkx54-angebot-sued]]", "[[angebot-neu]]"])
    neuk = Notiz("kunden/nord/angebot-neu.md", "Angebot neu", datenklasse="kundendaten", kunde="k-nord")
    suedk = Notiz("kunden/sued/qkx54-angebot-sued.md", "Angebot sued qkx54", datenklasse="kundendaten", kunde="k-sued")
    t.append(("d-nachfolger-anderer-kunde", "ein Nachfolger eines anderen Kunden fehlt in abgeloest_durch, ohne Zeile; der "
              "Nachfolger des eigenen Kunden steht mit space p-nord", [altk, neuk, suedk], "dienst", "lokal", "k-nord", None,
              ([altk.rel, neuk.rel], 0)))
    t.append(("d-peer-fremd", "ein Kindprozess verbindet: Antwort wie heute, ohne klasse und kunde, abgeloest_durch als "
              "Texte; danach bekommt braind die Felder", [alt, neu, OEFF], "dienst", "cloud", None,
              [suche(1, "fremd"), suche(2)], ([alt.rel, neu.rel, OEFF.rel], 0)))
    t.append(("d-sitzung-ohne-felder", "Betriebsart je Sitzung: auch der Elternprozess bekommt keine Felder",
              [alt, neu, OEFF], "sitzung", "cloud", None, None, ([alt.rel, neu.rel, OEFF.rel], 0)))
    # Kunde der Sitzung (Vertrag 4, Nachtrag 18.12.2026): auch ohne --dienst sieht eine Sitzung nur Notizen ohne Kunden und
    # die ihres Kunden; eine Notiz der Klasse intern eines anderen Kunden steht in keiner Liste, keinem gesperrt, keiner Zeile.
    sued_i = Notiz("kunden/sued/qkx55-wartung.md", "Wartung qkx55", datenklasse="intern", kunde="k-sued")
    t.append(("d-sitzung-kunde-nord-ohne-sued", "Sitzung fuer k-nord ohne --dienst: die Notiz intern von k-sued fehlt, "
              "ohne Zeile; die eigene Kundennotiz kommt an", [OEFF, NORD_I, sued_i], "sitzung", "lokal", "k-nord", None,
              ([OEFF.rel, NORD_I.rel], 0)))
    t.append(("d-sitzung-ohne-kunde", "Sitzung ohne --kunde und ohne --dienst: keine Notiz mit Kunden, auch nicht "
              "intern auf lokal, ohne Zeile", [OEFF, NORD_I, sued_i], "sitzung", "lokal", None, None, ([OEFF.rel], 0)))
    return t


def bauen(mutant: str | None = None):
    """Gibt (fehler, {"faelle/<name>.json": obj, "erwartet/<name>.json": obj})."""
    fehler, aus = [], {}

    def ablegen(name, fall, erw):
        aus[f"faelle/{name}.json"] = fall
        aus[f"erwartet/{name}.json"] = erw

    for name, beschr, notizen, art, route, kunde, schritte, (rels, gesperrt) in tabelle():
        dienst = art == "dienst"
        args = args_dienst(route, kunde) if dienst else args_sitzung(route, kunde=kunde)
        schritte = schritte or [suche()]
        antworten, protokoll = [], []
        for s in schritte:
            braind = dienst and s.get("peer", "dienst") == "dienst"
            felder = braind or (mutant == "G5" and dienst) or (mutant == "G6" and not dienst)
            soll, zeilen = suchen(notizen, route, kunde, SPACES, mutant, dienst=dienst, felder=felder)
            antworten.append(soll)
            protokoll += zeilen
            if mutant is None and (soll["rels_menge"] != sorted(rels) or soll["gesperrt"] != gesperrt):
                fehler.append(f"{name}: Referenz {soll['rels_menge']} gesperrt {soll['gesperrt']}, "
                              f"Absicht {sorted(rels)} gesperrt {gesperrt}")
        verboten = marken([n.rel for n in notizen if n.rel not in rels])
        if mutant is None and any(m in r for a in antworten for r in a["rels_menge"] for m in verboten):
            fehler.append(f"{name}: verbotene Marke in einer Antwort")
        fall = {"description": beschr, "files": dateien(notizen), "dirs": ["home", "protokoll"], "args": args,
                "steps": schritte, "verboten": verboten}
        ablegen(name, fall, {"start": "bereit", "socket_rechte": "0600", "responses": antworten,
                             "protokoll": protokoll, "ende": {"exit": 0}})

    basis = [OEFF, INTERN]
    # Anfrageform: route, kunde, sitzung und klasse in der Anfrage sind ungueltig, auch in der Betriebsart Dienst.
    schritte = [{"request": {"op": "search", "query": WORT, "id": i, feld: wert}}
                for i, (feld, wert) in enumerate([("kunde", "k-nord"), ("klasse", "kundendaten"),
                                                  ("route", "lokal"), ("sitzung", "s-1")], start=1)]
    schritte.append({"request": {"op": "ping", "id": 9}})
    ablegen("d-anfrage-ohne-kunde", {"description": "Kunde und Route kommen nie aus der Anfrage: kunde, klasse, route und "
                                     "sitzung ergeben bad_request; ping antwortet", "files": dateien(basis),
                                     "dirs": ["home", "protokoll"], "args": args_dienst("lokal", "k-nord"),
                                     "steps": schritte, "verboten": []},
            {"start": "bereit", "socket_rechte": "0600",
             "responses": [{"error": "bad_request", "id": i} for i in range(1, 5)] + [{"ok": True, "id": 9}],
             "protokoll": [], "ende": {"exit": 0}})
    # Umklassieren zwischen zwei Anfragen: bei der zweiten sperrt das Tor.
    hoch = Notiz(INTERN.rel, INTERN.titel, datenklasse="vertraulich")
    a1, z1 = suchen(basis, "cloud", None, SPACES, mutant, dienst=True, felder=True)
    a2, z2 = suchen([OEFF, hoch], "cloud", None, SPACES, mutant, dienst=True, felder=True)
    if mutant is None and (a1["rels_menge"] != sorted([OEFF.rel, INTERN.rel]) or a2["rels_menge"] != [OEFF.rel]):
        fehler.append("d-umklassiert: Referenz weicht von der Absicht ab")
    ablegen("d-umklassiert", {"description": "eine Notiz wird zwischen zwei Anfragen vertraulich: bei der zweiten sperrt "
                              "das Tor, mit Zeile", "files": dateien(basis), "dirs": ["home", "protokoll"],
                              "args": args_dienst("cloud"),
                              "steps": [suche(1), {"write": {f"vault/{INTERN.rel}": hoch.text()}}, suche(2)],
                              "verboten": []},
            {"start": "bereit", "socket_rechte": "0600", "responses": [a1, a2], "protokoll": z1 + z2,
             "ende": {"exit": 0}})
    # Aufruf
    d = args_dienst("cloud")
    fehl = [
        ("d-e-dienst-fremder-name", d[:-1] + ["agent"], 64),
        ("d-e-dienst-leer", d[:-1] + [""], 64),
        ("d-e-dienst-doppelt", d + ["--dienst=braind"], 64),
        ("d-e-dienst-mit-probelauf", d + ["--probelauf", "--marker", "MI-1", "--marker-zaehlung", "{root}/zaehlung.json"], 64),
        ("d-e-dienst-socket-rechte-0666", d + ["--socket-rechte", "0666"], 64),
        ("d-e-kunde-ohne-dienst-unbekannt", args_sitzung("lokal", ["--kunde", "k-west"]), 78),
        ("d-e-kunde-ohne-dienst-form", args_sitzung("lokal", ["--kunde", "K-Nord"]), 64),
        ("d-e-kunde-form", args_dienst("lokal", "K-Nord"), 64),
        ("d-e-kunde-doppelt", args_dienst("lokal", "k-nord", ["--kunde=k-nord"]), 64),
        ("d-e-kunde-unbekannt", args_dienst("lokal", "k-west"), 78),
    ]
    for name, args, absicht in fehl:
        ex = start_exit(args, mutant)
        if mutant is None and ex != absicht:
            fehler.append(f"{name}: Referenz {ex}, Absicht {absicht}")
        ablegen(name, {"description": f"Aufruf: Exit {absicht}, kein Socket, keine Zeile", "files": dateien(basis),
                       "dirs": ["home", "protokoll"], "args": args, "steps": [], "verboten": []},
                {"start": {"exit": ex}} if ex is not None else {"start": "bereit"})
    # Gegenprobe zum Aufruf: dieselben Optionen mit 0600 starten.
    ex = start_exit(d + ["--socket-rechte", "0600"], mutant)
    if mutant is None and ex is not None:
        fehler.append("d-dienst-socket-rechte-0600: Referenz verweigert den Start")
    a, z = suchen(basis, "cloud", None, SPACES, mutant, dienst=True, felder=True)
    ablegen("d-dienst-socket-rechte-0600", {"description": "--socket-rechte 0600 mit --dienst ist erlaubt",
                                            "files": dateien(basis), "dirs": ["home", "protokoll"],
                                            "args": d + ["--socket-rechte", "0600"], "steps": [suche()], "verboten": []},
            {"start": "bereit", "socket_rechte": "0600", "responses": [a], "protokoll": z, "ende": {"exit": 0}})
    return fehler, aus


def main() -> int:
    fehler, aus = bauen()
    if fehler:
        for f in fehler:
            print(f"bau_faelle.py: {f}", file=sys.stderr)
        return 1
    for teil in ("faelle", "erwartet"):
        ordner = HIER / teil
        ordner.mkdir(exist_ok=True)
        for alt in ordner.glob("*.json"):
            if f"{teil}/{alt.name}" not in aus:
                alt.unlink()
    for pfad, obj in sorted(aus.items()):
        (HIER / pfad).write_text(text_json(obj), encoding="utf-8")
    print(f"bau_faelle.py: {len(aus) // 2} Fälle geschrieben")
    return 0


if __name__ == "__main__":
    sys.exit(main())
