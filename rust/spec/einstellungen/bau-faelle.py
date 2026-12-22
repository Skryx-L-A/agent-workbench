#!/usr/bin/env python3
"""Erzeugt die sichtbaren Fälle des Vertrags Einstellungsdatei (faelle/, erwartet/), vorfuehrung.json und erststart.json.

Aufruf: python3 -I rust/spec/einstellungen/bau-faelle.py
Jeder Fall trägt die Datei als Text (`text`) oder als Bytes in Base64 (`b64`).
"""
import base64
import copy
import json
import re
from pathlib import Path

HIER = Path(__file__).resolve().parent
ALLE = "/" + "*"  # Pfad, der jeden Pfad eines Hosts trifft

VORFUEHRUNG = {
    "fassung": 1,
    "klassen": ["oeffentlich", "intern", "kundendaten"],
    "vorgabestufe": "kundendaten",
    "routen": [
        {"schluessel": "cloud-beispiel", "art": "cloud", "klasse": "intern"},
        {"schluessel": "lokal-beispiel", "art": "lokal", "klasse": "kundendaten"},
    ],
    "kunden": [
        {"schluessel": "k-beispiel", "erlaubt": ["lokal-beispiel"], "verboten": []},
    ],
    "kundendaten_an_cloud": {"vorgabe": "nie", "freigaben": []},
}

# Vorführdatei (Fassung 2): eigener Datensatz, damit die abgeleiteten Fälle oben stabil bleiben.
# Die Netzziele der Route copilot sind gemessen (Messzug zum Token der Copilot CLI, Copilot CLI 1.0.88, ohne echtes Konto);
# Plan und exp-Ziel aus dem echten Lauf (1.0.88, Testkonto, 20.11.).
VORFUEHRDATEI = {
    "fassung": 2,
    "klassen": ["public", "internal", "confidential", "customer"],
    "vorgabestufe": "customer",
    "routen": [
        {"schluessel": "copilot", "art": "cloud", "klasse": "internal", "netzziele": [
            # Nur genaue Pfade an api.github.com, kein Teilbaum (Entscheid der Leitung, 25.11.2026, Sicherheitsprüfung
            # F1): `GET /copilot_internal/v2/token` gäbe ein abgeleitetes Token aus, das die Leck-Sperre nicht kennt.
            # alt: `GET /copilot_internal/*`.
            {"host": "api.github.com", "port": 443, "zugriff": "kopf-einsetzen", "schluessel": True,
             "pfade": [{"methode": "GET", "pfad": "/copilot_internal/user"},
                       {"methode": "GET", "pfad": "/copilot/mcp_registry"}]},
            # GET /meta: erster Abruf der Copilot CLI ab 1.0.117 (gemessen in der Windows-VM, M9, 12.12.2026, und lokal mit
            # 1.0.117, 15.12.2026); Entscheid des Orchestrators, 15.12.2026. Genau dieser Pfad, nur GET.
            {"host": "api.githubcopilot.com", "port": 443, "zugriff": "kopf-einsetzen", "schluessel": True,
             "pfade": [{"methode": "GET", "pfad": "/agents/swe/internal/memory/v0/enabled"},
                       {"methode": "GET", "pfad": "/meta"}]},
            # Wert von endpoints.api (gemessen im echten Lauf mit dem Testkonto). Nur genaue Pfade, kein Teilbaum
            # (Entscheid der Leitung, 25.11.2026, Sicherheitsprüfung N1): Ein Pfad, der ein Token ausgibt, steht nie in
            # einer Regel eines gebundenen Ziels (Halter-Vertrag, Abschnitt 4). alt: GET /* und POST /* dazu.
            {"host": "api.individual.githubcopilot.com", "port": 443, "zugriff": "kopf-einsetzen", "schluessel": True,
             "pfade": [# gemessen (Vertrag 8, Messung der Copilot CLI 1.0.88 am Wert von endpoints.api): Modellliste
                       {"methode": "GET", "pfad": "/models"},
                       # gemessen im zweiten angemeldeten Start (1.0.88): Modellaufruf als WebSocket, Upgrade 101
                       {"methode": "GET", "pfad": "/responses"},
                       # gemessen mit 1.0.88 (Messung zum Token der CLI): Modellaufrufe, per CONNECT am Proxy
                       {"methode": "POST", "pfad": "/auto"}, {"methode": "POST", "pfad": "/models/session"},
                       {"methode": "POST", "pfad": "/models/session/intent"},
                       {"methode": "POST", "pfad": "/chat/completions"},
                       {"methode": "POST", "pfad": "/agents/sessions"},
                       # GET /meta (CLI 1.0.117, Entscheid des Orchestrators, 15.12.2026): erster Abruf der CLI
                       {"methode": "GET", "pfad": "/meta"}]},
            # Wert von endpoints.telemetry; ohne Schlüssel, nur POST /telemetry. Im echten Lauf NXDOMAIN, die CLI lief
            # weiter; der Eintrag bleibt (Entscheidung).
            {"host": "telemetry.individual.githubcopilot.com", "port": 443, "zugriff": "kopf-einsetzen",
             "schluessel": False, "pfade": [{"methode": "POST", "pfad": "/telemetry"}]},
            # gemessen im echten Lauf: Zuteilung von Experimenten, ohne Authorization.
            {"host": "exp.individual.githubcopilot.com", "port": 443, "zugriff": "kopf-einsetzen",
             "schluessel": False, "pfade": [{"methode": "POST", "pfad": "/api/v1/assignments"}]},
            # Plan Business (Nachtrag Business, 26.11.2026): Die GitHub-Doku "Copilot allowlist reference" nennt für den Plan nur
            # die Unterdomänen-Form *.business.githubcopilot.com. Statt dieser Form stehen hier einzelne Hosts darunter, die
            # engere Form; der Schlüssel geht nie an eine Unterdomänen-Form (Stufe 31). Der Modell-Host trägt dieselben
            # genauen Pfade wie der Modell-Host des Plans individual (hergeleitet, mit Business nicht gemessen).
            {"host": "api.business.githubcopilot.com", "port": 443, "zugriff": "kopf-einsetzen", "schluessel": True,
             "pfade": "MODELL_PFADE"},
            # Telemetrie des Plans Business (gemeldet aus dem Betrieb mit dem Plan, nicht selbst gemessen); ohne Schlüssel, nur POST /telemetry
            {"host": "telemetry.business.githubcopilot.com", "port": 443, "zugriff": "kopf-einsetzen",
             "schluessel": False, "pfade": [{"methode": "POST", "pfad": "/telemetry"}]},
            # Experimente des Plans Business: hergeleitet aus exp.individual.githubcopilot.com, ohne Schlüssel
            {"host": "exp.business.githubcopilot.com", "port": 443, "zugriff": "kopf-einsetzen",
             "schluessel": False, "pfade": [{"methode": "POST", "pfad": "/api/v1/assignments"}]},
        ]},
        {"schluessel": "lokal", "art": "lokal", "klasse": "customer",
         "ziel": "http://127.0.0.1:11434/v1", "modell": "qwen3:8b", "netzziele": []},
    ],
    "kunden": [
        {"schluessel": "k-nord", "erlaubt": ["lokal"], "verboten": []},
        {"schluessel": "k-sued", "erlaubt": [], "verboten": []},
    ],
    "kundendaten_an_cloud": {"vorgabe": "nie", "freigaben": []},
}
# Die Modell-Hosts der Pläne individual und Business: dieselben genauen Pfade, derselbe Schlüssel der Route.
MODELL_HOSTS = ("api.individual.githubcopilot.com", "api.business.githubcopilot.com")
_MODELL_PFADE = next(z["pfade"] for z in VORFUEHRDATEI["routen"][0]["netzziele"] if z["host"] == MODELL_HOSTS[0])
for _z in VORFUEHRDATEI["routen"][0]["netzziele"]:
    if _z["pfade"] == "MODELL_PFADE":
        _z["pfade"] = copy.deepcopy(_MODELL_PFADE)

# Die Vorführung setzt alle drei Werte (Entscheidung vom 20.11.2026). `vorfuehrung.json` trägt sie; der Fall
# `gueltig-vorfuehrung` bleibt mit dem alten Stand (ohne harness) unverändert, der neue Fall steht daneben.
VORFUEHRDATEI_MIT_WERKZEUGEN = {**VORFUEHRDATEI, "harness": {"copilot": {"werkzeuge_ohne_rueckfrage": ["shell", "write", "such-mcp"]}}}

# Erststart-Profil (Entscheid der Leitung, 25.11.2026): beim ersten echten Start am Modell-Host nur GET /models und
# POST /chat/completions, nie auto. Die übrigen fünf gemessenen Pfade der Vorführdatei sind nicht freigeschaltet; ihre Anfragen
# enden beim Halter mit halter.pfad_verboten und stehen in der Kette. Alles andere wie in der Vorführdatei.
# Entscheid des Orchestrators, 15.12.2026: zusätzlich GET /meta am Modell-Host, weil die Copilot CLI 1.0.117 ihn als ersten
# Abruf stellt. Der Schalter erststart_antwortform des Postinst bleibt bei GET /models und POST /chat/completions (offen).
# alt: nur GET /models und POST /chat/completions.
# Entscheid des Orchestrators, 29.11.2026: Die Route copilot trägt kein festes Modell. Das Modell kommt aus der Liste des Halters
# (der erste wählbare Eintrag, so wie das Konto es erlaubt), und die Werkbank übergibt es immer mit --model <id>.
# alt: Die Route trug das feste Modell gpt-6-luna (ERSTSTART_MODELL).
ERSTSTART_GRENZE_MODELL = "gpt-6-luna"
ERSTSTART_PFADE = [{"methode": "GET", "pfad": "/models"}, {"methode": "POST", "pfad": "/chat/completions"},
                   {"methode": "GET", "pfad": "/meta"}]
ERSTSTARTDATEI = copy.deepcopy(VORFUEHRDATEI_MIT_WERKZEUGEN)
assert "modell" not in ERSTSTARTDATEI["routen"][0]
for _z in ERSTSTARTDATEI["routen"][0]["netzziele"]:
    if _z["host"] in MODELL_HOSTS:
        _z["pfade"] = copy.deepcopy(ERSTSTART_PFADE)
# Block effort des Erststart-Profils (Entscheid des Orchestrators, 28.11.2026): für copilot an der Route des Profils (Klasse
# internal) mit gpt-6-luna genau none und low, ohne Vorgabe. Ein Start ohne effort bekommt none (Nachtrag 28.11.2026); mit none lässt die
# Copilot CLI 1.0.88 das Feld reasoning_effort weg (gemessen 27.11.2026, ohne Option sendet sie medium).
# Der Block bleibt nach dem Entscheid vom 29.11.2026 und greift nur, wenn die Wahl gpt-6-luna trifft (Vertrag 2, Erststart-Profil).
ERSTSTART_EFFORT = {"grenzen": [{"harness": "copilot", "klasse": "internal", "modell": ERSTSTART_GRENZE_MODELL,
                                 "erlaubt": ["none", "low"]}]}
ERSTSTARTDATEI["effort"] = copy.deepcopy(ERSTSTART_EFFORT)


def text(obj):
    return json.dumps(obj, ensure_ascii=False, indent=1) + "\n"


def mit(aendern):
    obj = copy.deepcopy(VORFUEHRUNG)
    aendern(obj)
    return obj


def f2(aendern=lambda o: None):
    """Fassung 2, abgeleitet aus VORFUEHRUNG: Netzziele an der Cloud-Route, Ziel an der lokalen Route."""
    def zu_f2(o):
        o["fassung"] = 2
        o["routen"][0]["netzziele"] = [{"host": "api.cloud.example", "port": 443, "zugriff": "verbinden"}]
        o["routen"][1]["ziel"] = "http://127.0.0.1:11434/v1"
        o["routen"][1]["modell"] = "qwen3:8b"
        o["routen"][1]["netzziele"] = []
        aendern(o)
    return mit(zu_f2)


def ziel(wert):
    return f2(lambda o: o["routen"][1].update(ziel=wert))


def netzziel(host, port=443):
    return f2(lambda o: o["routen"][0].update(netzziele=[{"host": host, "port": port, "zugriff": "verbinden"}]))


def kopf(pfade=None, schluessel=True, host="api.cloud.example", dazu=()):
    """Cloud-Route mit einem Ziel der Zugriffsart kopf-einsetzen, optional weitere Ziele."""
    ziel = {"host": host, "port": 443, "zugriff": "kopf-einsetzen", "schluessel": schluessel,
            "pfade": pfade if pfade is not None else [{"methode": "GET", "pfad": "/copilot_internal/*"}]}
    return f2(lambda o: o["routen"][0].update(netzziele=[ziel, *dazu]))


FAELLE = []


def fall(name, beschreibung, inhalt, code=None):
    eintrag = {"beschreibung": beschreibung}
    if isinstance(inhalt, bytes):
        eintrag["b64"] = base64.b64encode(inhalt).decode("ascii")
    elif isinstance(inhalt, str):
        eintrag["text"] = inhalt
    else:
        eintrag["text"] = text(inhalt)
    erwartet = {"gueltig": True} if code is None else {"gueltig": False, "code": code}
    FAELLE.append((name, eintrag, erwartet))


# Gültige Fälle
fall("gueltig-vorfuehrung", "Vorführdatei (Fassung 2): Route copilot mit Netzzielen, Route lokal mit Ziel, Kunde k-nord",
     VORFUEHRDATEI)
fall("gueltig-meta-an-drei-hosts", "Vorführdatei (Fassung 2) mit GET /meta an api.githubcopilot.com, api.individual.githubcopilot.com "
     "und api.business.githubcopilot.com (Entscheid des Orchestrators, 15.12.2026)", VORFUEHRDATEI)
fall("gueltig-fassung-1", "Basis der abgeleiteten Fälle: Fassung 1 ohne Ziel und Netzziele bleibt gültig", VORFUEHRUNG)
fall("gueltig-ohne-kunden", "keine Kunden: gültig, Kundendaten bekommen keine Route",
     mit(lambda o: o.update(kunden=[])))
fall("gueltig-kunde-ohne-erlaubt", "Kunde ohne erlaubt und verboten: gültig, der Kunde bekommt keine Route",
     mit(lambda o: o.update(kunden=[{"schluessel": "k-beispiel"}])))
fall("gueltig-freigabe-cloud", "eine Freigabe für Cloud-Route und Kunde: Form gültig (Schalter folgt später in der Konsole)",
     mit(lambda o: o["kundendaten_an_cloud"].update(freigaben=[{"route": "cloud-beispiel", "kunde": "k-beispiel"}])))
fall("gueltig-kennung-64", "Routenschlüssel mit 64 Zeichen ist die Grenze und gültig",
     mit(lambda o: (o["routen"][0].update(schluessel="c" * 64))))
fall("gueltig-reihenfolge-schluessel", "Schlüssel in anderer Reihenfolge: gültig",
     json.dumps(dict(reversed(list(VORFUEHRUNG.items()))), ensure_ascii=False))

basis = text(VORFUEHRUNG)
fall("gueltig-groesse-65536", "genau 65536 Byte (aufgefüllt mit Leerzeichen): gültig",
     basis + " " * (65536 - len(basis.encode())))

# einst.zu_gross
fall("zu-gross-65537", "65537 Byte: zu groß, auch wenn der Inhalt gültig ist",
     basis + " " * (65537 - len(basis.encode())), "einst.zu_gross")

# einst.json_ungueltig
fall("json-syntax", "abgeschnittenes JSON", basis[:40], "einst.json_ungueltig")
fall("json-bom", "UTF-8 mit BOM", b"\xef\xbb\xbf" + basis.encode(), "einst.json_ungueltig")
fall("json-kein-utf8", "Byte 0xFF ist kein UTF-8", basis.encode().replace(b"intern", b"intern\xff", 1),
     "einst.json_ungueltig")
fall("json-doppelter-schluessel", "Schlüssel fassung doppelt im Objekt",
     basis.replace('"fassung": 1,', '"fassung": 1,\n "fassung": 1,', 1), "einst.json_ungueltig")
fall("json-kein-objekt", "oberste Ebene ist eine Liste", "[]\n", "einst.json_ungueltig")
fall("json-nachlauf", "Text nach dem Objekt", basis + "{}\n", "einst.json_ungueltig")

# Verschachtelungstiefe (Nachtrag 20.11.): das Objekt der obersten Ebene ist Ebene 1; mehr als 127 Ebenen sind
# einst.json_ungueltig (Stackschutz, fail closed). Die Form kennt keinen tief verschachtelten Wert; die Tiefe steckt
# darum unter einem unbekannten Schlüssel x.
def tief(ebenen, innen="["):
    if innen == "{":
        kern = '{"a":' * (ebenen - 1) + "0" + "}" * (ebenen - 1)
    else:
        kern = "[" * (ebenen - 1) + "]" * (ebenen - 1)
    return basis.replace('"fassung": 1,', '"fassung": 1,\n "x": ' + kern + ",", 1)


fall("json-tiefe-127", "Tiefe 127 (Objekt plus 126 Listen) ist die Grenze: JSON gelesen, erst die Form lehnt x ab",
     tief(127), "einst.schluessel_unbekannt")
fall("json-tiefe-128", "Tiefe 128 (Objekt plus 127 Listen)", tief(128), "einst.json_ungueltig")
fall("json-tiefe-objekte-127", "Tiefe 127 aus Objekten: JSON gelesen, erst die Form lehnt x ab", tief(127, "{"),
     "einst.schluessel_unbekannt")
fall("json-tiefe-objekte-128", "Tiefe 128 aus Objekten", tief(128, "{"), "einst.json_ungueltig")
fall("json-tiefe-20000", "20000 Ebenen: das Lesen darf nicht an der Stapeltiefe scheitern", tief(20000),
     "einst.json_ungueltig")
fall("json-tiefe-vor-schluessel", "Tiefe 128 geht vor einem unbekannten Schlüssel (Stufe 2 vor 3)",
     tief(128).replace('"x":', '"y": 1,\n "x":', 1), "einst.json_ungueltig")

# einst.schluessel_unbekannt
fall("schluessel-unbekannt-oben", "unbekannter Schlüssel oben (geschlossene Form)",
     mit(lambda o: o.update(konsole=True)), "einst.schluessel_unbekannt")
fall("schluessel-unbekannt-route", "unbekannter Schlüssel in einer Route",
     mit(lambda o: o["routen"][0].update(zone="z1")), "einst.schluessel_unbekannt")
fall("schluessel-unbekannt-vor-ohne-klasse", "unbekannter Schlüssel geht vor Route ohne Klasse",
     mit(lambda o: (o.update(regeln=[]), o["routen"][0].pop("klasse"))), "einst.schluessel_unbekannt")

# einst.route_ohne_klasse
fall("route-ohne-klasse", "Route ohne Feld klasse: ungültig, das Tor sperrt sie",
     mit(lambda o: o["routen"][1].pop("klasse")), "einst.route_ohne_klasse")
fall("route-klasse-null", "Route mit klasse null zählt als Route ohne Klasse",
     mit(lambda o: o["routen"][1].update(klasse=None)), "einst.route_ohne_klasse")
fall("route-ohne-klasse-vor-fehlt", "Route ohne Klasse geht vor einem anderen fehlenden Schlüssel",
     mit(lambda o: (o["routen"][1].pop("klasse"), o.pop("kunden"))), "einst.route_ohne_klasse")

# einst.schluessel_fehlt
fall("schluessel-fehlt-kunden", "Feld kunden fehlt", mit(lambda o: o.pop("kunden")), "einst.schluessel_fehlt")
fall("gueltig-ohne-vorgabestufe", "ohne vorgabestufe: gültig, es gilt die höchste Klasse",
     mit(lambda o: o.pop("vorgabestufe")))
fall("schluessel-fehlt-freigaben", "kundendaten_an_cloud ohne freigaben",
     mit(lambda o: o["kundendaten_an_cloud"].pop("freigaben")), "einst.schluessel_fehlt")


# Jedes required des Schemas hat einen Fall "fehlt" (Nachtrag 21.11.): je Pfad Fassung 1 und Fassung 2, soweit der Pfad
# in beiden Fassungen gilt. Der Pfad "klasse" einer Route steht bei route_ohne_klasse (Stufe 4).
def freigabe_dazu(o):
    o["kundendaten_an_cloud"]["freigaben"] = [{"route": "cloud-beispiel", "kunde": "k-beispiel"}]


def pflicht_fehlt(kurz, beschreibung, aendern, nur_f2=False):
    """Zwei Fälle (Fassung 1 und 2), in denen der Pfad fehlt; das Ergebnis ist je einst.schluessel_fehlt."""
    if not nur_f2:
        fall(f"schluessel-fehlt-{kurz}-fassung-1", f"Fassung 1: {beschreibung}", mit(aendern),
             "einst.schluessel_fehlt")
    fall(f"schluessel-fehlt-{kurz}-fassung-2", f"Fassung 2: {beschreibung}", f2(aendern), "einst.schluessel_fehlt")


# Ohne fassung gilt die Form der Fassung 1; ein Fall der Fassung 2 wäre schon an netzziele ein unbekannter Schlüssel.
fall("schluessel-fehlt-fassungsfeld-fassung-1", "Fassung 1: Feld fassung fehlt", mit(lambda o: o.pop("fassung")),
     "einst.schluessel_fehlt")
pflicht_fehlt("klassen", "Feld klassen fehlt", lambda o: o.pop("klassen"))
pflicht_fehlt("routen", "Feld routen fehlt", lambda o: o.pop("routen"))
pflicht_fehlt("kunden", "Feld kunden fehlt", lambda o: o.pop("kunden"), nur_f2=True)  # Fassung 1: schluessel-fehlt-kunden
pflicht_fehlt("kundendaten", "Objekt kundendaten_an_cloud fehlt", lambda o: o.pop("kundendaten_an_cloud"))
pflicht_fehlt("vorgabe", "kundendaten_an_cloud ohne vorgabe", lambda o: o["kundendaten_an_cloud"].pop("vorgabe"))
pflicht_fehlt("freigaben", "kundendaten_an_cloud ohne freigaben", lambda o: o["kundendaten_an_cloud"].pop("freigaben"),
              nur_f2=True)  # Fassung 1: schluessel-fehlt-freigaben
pflicht_fehlt("freigabe-route", "Freigabe ohne route",
              lambda o: (freigabe_dazu(o), o["kundendaten_an_cloud"]["freigaben"][0].pop("route")))
pflicht_fehlt("freigabe-kunde", "Freigabe ohne kunde",
              lambda o: (freigabe_dazu(o), o["kundendaten_an_cloud"]["freigaben"][0].pop("kunde")))
pflicht_fehlt("route-schluessel", "Route ohne schluessel", lambda o: o["routen"][0].pop("schluessel"))
pflicht_fehlt("route-art", "Route ohne art", lambda o: o["routen"][0].pop("art"))
pflicht_fehlt("kunde-schluessel", "Kunde ohne schluessel", lambda o: o["kunden"][0].pop("schluessel"))
pflicht_fehlt("netzziel-host", "Netzziel ohne host",
              lambda o: o["routen"][0].update(netzziele=[{"port": 443, "zugriff": "verbinden"}]), nur_f2=True)
pflicht_fehlt("pfad-methode", "Pfadeintrag ohne methode",
              lambda o: o["routen"][0].update(netzziele=[{"host": "api.cloud.example", "port": 443,
                                                           "zugriff": "kopf-einsetzen", "schluessel": True,
                                                           "pfade": [{"pfad": "/a"}]}]), nur_f2=True)
pflicht_fehlt("pfad-pfad", "Pfadeintrag ohne pfad",
              lambda o: o["routen"][0].update(netzziele=[{"host": "api.cloud.example", "port": 443,
                                                           "zugriff": "kopf-einsetzen", "schluessel": True,
                                                           "pfade": [{"methode": "GET"}]}]), nur_f2=True)

# einst.typ_falsch
fall("typ-fassung-text", "fassung als Text", mit(lambda o: o.update(fassung="1")), "einst.typ_falsch")
fall("typ-fassung-bruch", "fassung als 1.0 ist keine Ganzzahl", basis.replace('"fassung": 1', '"fassung": 1.0', 1),
     "einst.typ_falsch")
fall("typ-vorgabe-bool", "kundendaten_an_cloud.vorgabe als true",
     mit(lambda o: o["kundendaten_an_cloud"].update(vorgabe=True)), "einst.typ_falsch")
fall("typ-vorgabe-einfaches-feld", "kundendaten_an_cloud als Text statt Objekt",
     mit(lambda o: o.update(kundendaten_an_cloud="nie")), "einst.typ_falsch")

# einst.fassung_unbekannt

# einst.anzahl
fall("anzahl-routen-leer", "keine Route", mit(lambda o: o.update(routen=[])), "einst.anzahl")
fall("anzahl-klassen-leer", "keine Klasse", mit(lambda o: o.update(klassen=[])), "einst.anzahl")

# einst.kennung_form
fall("kennung-form-gross", "Großbuchstabe im Routenschlüssel",
     mit(lambda o: o["routen"][0].update(schluessel="Cloud-beispiel")), "einst.kennung_form")
fall("kennung-laenge-65", "Routenschlüssel mit 65 Zeichen",
     mit(lambda o: o["routen"][0].update(schluessel="c" * 65)), "einst.kennung_form")
fall("kennung-form-klasse", "Klassenschlüssel beginnt mit Punkt",
     mit(lambda o: o["klassen"].append(".geheim")), "einst.kennung_form")
fall("kennung-form-kunde-leer", "leerer Kundenschlüssel",
     mit(lambda o: o["kunden"][0].update(schluessel="")), "einst.kennung_form")

# einst.kennung_doppelt
fall("doppelt-routenschluessel", "zwei Routen mit demselben Schlüssel",
     mit(lambda o: o["routen"][1].update(schluessel="cloud-beispiel")), "einst.kennung_doppelt")
fall("doppelt-klasse", "Klasse intern zweimal", mit(lambda o: o["klassen"].append("intern")), "einst.kennung_doppelt")
fall("doppelt-kunde", "Kunde zweimal",
     mit(lambda o: o["kunden"].append({"schluessel": "k-beispiel"})), "einst.kennung_doppelt")

# einst.art_unbekannt
fall("art-unbekannt", "art hybrid ist weder cloud noch lokal",
     mit(lambda o: o["routen"][0].update(art="hybrid")), "einst.art_unbekannt")

# einst.klasse_unbekannt
fall("klasse-unbekannt-route", "Routenklasse steht nicht in klassen",
     mit(lambda o: o["routen"][0].update(klasse="geheim")), "einst.klasse_unbekannt")

# einst.vorgabestufe_unbekannt
fall("vorgabestufe-unbekannt", "vorgabestufe steht nicht in klassen",
     mit(lambda o: o.update(vorgabestufe="customer")), "einst.vorgabestufe_unbekannt")
fall("vorgabestufe-null", "vorgabestufe null ist der falsche Typ (weglassen heißt höchste Klasse)",
     mit(lambda o: o.update(vorgabestufe=None)), "einst.typ_falsch")

# einst.route_unbekannt
fall("route-unbekannt-erlaubt", "erlaubt nennt eine Route, die es nicht gibt",
     mit(lambda o: o["kunden"][0].update(erlaubt=["lokal-anders"])), "einst.route_unbekannt")
fall("route-unbekannt-freigabe", "Freigabe nennt eine Route, die es nicht gibt",
     mit(lambda o: o["kundendaten_an_cloud"].update(freigaben=[{"route": "cloud-anders", "kunde": "k-beispiel"}])),
     "einst.route_unbekannt")

# einst.kunde_unbekannt
fall("kunde-unbekannt-freigabe", "Freigabe nennt einen Kunden, den es nicht gibt",
     mit(lambda o: o["kundendaten_an_cloud"].update(freigaben=[{"route": "cloud-beispiel", "kunde": "k-anders"}])),
     "einst.kunde_unbekannt")

# einst.vorgabe_wert
fall("vorgabe-wert-erlaubt", "Vorgabe mit anderem Wert als nie",
     mit(lambda o: o["kundendaten_an_cloud"].update(vorgabe="erlaubt")), "einst.vorgabe_wert")

# einst.freigabe_route_lokal
fall("freigabe-route-lokal", "Freigabe für eine lokale Route ist sinnlos und ungültig",
     mit(lambda o: o["kundendaten_an_cloud"].update(freigaben=[{"route": "lokal-beispiel", "kunde": "k-beispiel"}])),
     "einst.freigabe_route_lokal")


# Fassung 2: Ziel, Modell und Netzziele (Nachtrag 20.11.)
fall("gueltig-fassung-2", "Fassung 2: Cloud-Route mit einem Netzziel, lokale Route mit Ziel auf dem Loopback", f2())
fall("gueltig-netzziel-unterdomaene", "Netzziel in Unterdomänen-Form *.<name> mit zwei Teilen dahinter",
     netzziel("*.cloud.example"))
fall("gueltig-netzziel-port-65535", "Port 65535 ist die Grenze", netzziel("api.cloud.example", 65535))
fall("gueltig-cloud-ohne-netzziele", "Cloud-Route mit leerer Liste: gültig, der Einschluss lässt nichts hinaus",
     f2(lambda o: o["routen"][0].update(netzziele=[])))
fall("gueltig-ziel-https-name", "https zu einem Namen im Firmennetz, Pfad mit /v1 am Ende",
     ziel("https://modell.beispiel.example:8443/api/v1"))
fall("gueltig-ziel-privat-https", "https zu einer privaten IPv4-Adresse", ziel("https://10.0.0.5:8443/v1"))
fall("ziel-host-http-privat", "http zu einer privaten IPv4-Adresse: Klartext nur zu 127.0.0.1 (wie Vertrag 8)",
     ziel("http://10.0.0.5:8000/v1"), "einst.ziel_host")
fall("ziel-host-http-localhost", "http zu localhost: Klartext nur zu 127.0.0.1", ziel("http://localhost:11434/v1"),
     "einst.ziel_host")
fall("ziel-host-http-loopback-anders", "http zu 127.0.0.2: Klartext nur zu 127.0.0.1", ziel("http://127.0.0.2:11434/v1"),
     "einst.ziel_host")
fall("ziel-form-ohne-v1", "Ziel ohne /v1 am Ende", ziel("http://127.0.0.1:11434"), "einst.ziel_form")
fall("ziel-form-anderer-pfad", "Pfad endet nicht auf /v1", ziel("http://127.0.0.1:11434/v2"), "einst.ziel_form")

fall("gueltig-modell-gateway-name", "Modellname eines Gateways mit /, : und .",
     f2(lambda o: o["routen"][1].update(modell="beispiel-ollama/qwen3.8:27b")))
# Entscheid der Leitung, 30.11.2026: Eine lokale Route der Fassung 2 darf ziel ohne modell tragen; das Modell kommt aus
# dem Start. alt: Der Fall erwartete einst.ziel_art.
fall("modell-fehlt-lokal", "Fassung 2: lokale Route mit ziel ohne modell ist gültig (Entscheid 30.11.2026): das Modell "
     "kommt aus dem Start (Vertrag 1, Schritt 4a und Aufruf); alt: einst.ziel_art", f2(lambda o: o["routen"][1].pop("modell")))
fall("gueltig-cloud-mit-modell", "Cloud-Route mit modell: erlaubt, die Route legt dann das Modell fest",
     f2(lambda o: o["routen"][0].update(modell="claude-sonnet-5.5")))
fall("modell-form-leerzeichen", "Modell mit Leerzeichen und Option",
     f2(lambda o: o["routen"][1].update(modell="qwen3:8b --frei")), "einst.modell_form")
fall("modell-form-129", "Modell mit 129 Zeichen", f2(lambda o: o["routen"][1].update(modell="m" * 129)),
     "einst.modell_form")
fall("typ-modell-zahl", "Modell als Zahl", f2(lambda o: o["routen"][1].update(modell=8)), "einst.typ_falsch")
fall("ziel-host-vor-modell", "Hostregel geht vor der Form des Modells",
     f2(lambda o: o["routen"][1].update(ziel="http://0.0.0.0:11434/v1", modell="")), "einst.ziel_host")
fall("fassung-2-ohne-netzziele", "Fassung 2: Route ohne netzziele", f2(lambda o: o["routen"][0].pop("netzziele")),
     "einst.schluessel_fehlt")
fall("fassung-1-mit-netzziele", "Fassung 1 kennt netzziele nicht",
     mit(lambda o: o["routen"][0].update(netzziele=[])), "einst.schluessel_unbekannt")
fall("fassung-1-mit-modell", "Fassung 1 kennt modell an der Route nicht",
     mit(lambda o: o["routen"][1].update(modell="qwen3:8b")), "einst.schluessel_unbekannt")
fall("fassung-1-mit-ziel", "Fassung 1 kennt ziel nicht",
     mit(lambda o: o["routen"][1].update(ziel="http://127.0.0.1:11434/v1")), "einst.schluessel_unbekannt")
fall("netzziel-schluessel-unbekannt", "Netzziel mit Schlüssel schema",
     f2(lambda o: o["routen"][0].update(netzziele=[{"host": "api.cloud.example", "port": 443, "zugriff": "verbinden", "schema": "https"}])),
     "einst.schluessel_unbekannt")
fall("netzziel-ohne-port", "Netzziel ohne port",
     f2(lambda o: o["routen"][0].update(netzziele=[{"host": "api.cloud.example", "zugriff": "verbinden"}])),
     "einst.schluessel_fehlt")
fall("netzziel-ohne-zugriff", "Netzziel ohne zugriff: Pflicht nach A141 (fehlende Angabe ist ein Ladefehler)",
     f2(lambda o: o["routen"][0].update(netzziele=[{"host": "api.cloud.example", "port": 443}])), "einst.schluessel_fehlt")
fall("typ-netzziel-port-text", "Port als Text", netzziel("api.cloud.example", "443"), "einst.typ_falsch")
fall("typ-ziel-objekt", "Ziel als Objekt statt Text",
     f2(lambda o: o["routen"][1].update(ziel={"host": "127.0.0.1", "port": 11434})), "einst.typ_falsch")
fall("anzahl-netzziele-65", "65 Netzziele an einer Route",
     f2(lambda o: o["routen"][0].update(netzziele=[{"host": "api.cloud.example", "port": p, "zugriff": "verbinden"} for p in range(1, 66)])),
     "einst.anzahl")
fall("doppelt-netzziel", "dasselbe Paar host und port zweimal",
     f2(lambda o: o["routen"][0].update(netzziele=[{"host": "api.cloud.example", "port": 443, "zugriff": "verbinden"}] * 2)),
     "einst.kennung_doppelt")

fall("ziel-fehlt-lokal", "Fassung 2: lokale Route ohne ziel", f2(lambda o: o["routen"][1].pop("ziel")),
     "einst.ziel_art")
fall("ziel-fehlt-lokal-ohne-modell", "Fassung 2: lokale Route ohne ziel und ohne modell bleibt ungültig: ohne modell "
     "verlangt Stufe 18 weiter das ziel", f2(lambda o: (o["routen"][1].pop("ziel"), o["routen"][1].pop("modell"))),
     "einst.ziel_art")
fall("ziel-bei-cloud", "Cloud-Route mit ziel",
     f2(lambda o: o["routen"][0].update(ziel="https://api.cloud.example:443")), "einst.ziel_art")
fall("ziel-art-vor-schema", "Ziel an einer Cloud-Route geht vor dem falschen Schema",
     f2(lambda o: o["routen"][0].update(ziel="ftp://api.cloud.example:21")), "einst.ziel_art")
fall("klasse-unbekannt-vor-ziel", "unbekannte Klasse geht vor jedem Fehler des Ziels",
     f2(lambda o: o["routen"][1].update(klasse="geheim", ziel="ftp://x")), "einst.klasse_unbekannt")
fall("ziel-schema-ftp", "Schema ftp", ziel("ftp://127.0.0.1:21/v1"), "einst.ziel_schema")
fall("ziel-schema-gross", "Schema in Großbuchstaben", ziel("HTTP://127.0.0.1:11434/v1"), "einst.ziel_schema")
fall("ziel-ohne-schema", "Host und Port ohne Schema", ziel("127.0.0.1:11434"), "einst.ziel_schema")
fall("ziel-form-ohne-port", "ohne Port", ziel("http://127.0.0.1/v1"), "einst.ziel_form")
fall("ziel-form-nutzer", "mit Nutzerteil vor dem Host", ziel("http://nutzer@127.0.0.1:11434/v1"),
     "einst.ziel_form")
fall("ziel-form-anfrage", "mit Anfrageteil", ziel("http://127.0.0.1:11434/v1?schluessel=x"), "einst.ziel_form")
fall("ziel-form-schraegstrich-ende", "Pfad endet mit /", ziel("http://127.0.0.1:11434/v1/"), "einst.ziel_form")
fall("ziel-form-punktpunkt", "Pfad mit ..", ziel("http://127.0.0.1:11434/x/../v1"), "einst.ziel_form")
fall("ziel-form-ipv4-256", "IPv4 mit Teil 256", ziel("http://127.0.0.256:11434/v1"), "einst.ziel_form")
fall("ziel-form-ipv6", "IPv6 gehört nicht zu Fassung 2", ziel("http://[::1]:11434/v1"), "einst.ziel_form")
fall("ziel-form-port-null-vorn", "Port mit führender Null", ziel("http://127.0.0.1:011434/v1"),
     "einst.ziel_form")
fall("ziel-form-257", "Ziel mit 257 Byte", ziel("http://127.0.0.1:11434/" + "v" * 231 + "/v1"), "einst.ziel_form")
fall("ziel-port-0", "Port 0", ziel("http://127.0.0.1:0/v1"), "einst.ziel_port")
fall("ziel-port-65536", "Port 65536", ziel("http://127.0.0.1:65536/v1"), "einst.ziel_port")
fall("ziel-host-http-name", "http zu einem Namen: Klartext nur zu 127.0.0.1",
     ziel("http://modell.beispiel.example:8000/v1"), "einst.ziel_host")
fall("ziel-host-oeffentlich", "öffentliche IPv4-Adresse, auch mit https",
     ziel("https://203.0.113.7:443/v1"), "einst.ziel_host")
fall("ziel-host-unbestimmt", "0.0.0.0 ist kein Loopback", ziel("http://0.0.0.0:11434/v1"), "einst.ziel_host")

fall("netzziel-lokal", "lokale Route mit einem Netzziel",
     f2(lambda o: o["routen"][1].update(netzziele=[{"host": "api.cloud.example", "port": 443, "zugriff": "verbinden"}])),
     "einst.netzziel_lokal")
fall("netzziel-lokal-vor-form", "Netzziel an lokaler Route geht vor der Form des Netzziels",
     f2(lambda o: o["routen"][1].update(netzziele=[{"host": "localhost", "port": 0, "zugriff": "verbinden"}])), "einst.netzziel_lokal")
for name, host, was in [
    ("netzziel-form-ip", "203.0.113.7", "IPv4-Adresse statt Name"),
    ("netzziel-form-localhost", "localhost", "localhost"),
    ("netzziel-form-unter-localhost", "modell.localhost", "Name unter localhost"),
    ("netzziel-form-ein-teil", "intranet", "Name aus einem Teil"),
    ("netzziel-form-stern-tld", "*.example", "Unterdomänen-Form mit nur einem Teil dahinter"),
    ("netzziel-form-stern-mitte", "api.*.cloud.example", "Stern nicht am Anfang"),
    ("netzziel-form-stern-allein", "*", "Stern allein"),
    ("netzziel-form-schema", "https://api.cloud.example", "Schema im Host"),
    ("netzziel-form-gross", "API.cloud.example", "Großbuchstaben"),
]:
    fall(name, was, netzziel(host), "einst.netzziel_form")
fall("gueltig-netzziel-http-lesen", "Netzziel mit Zugriffsart http-lesen (A141)",
     f2(lambda o: o["routen"][0].update(netzziele=[{"host": "api.cloud.example", "port": 80, "zugriff": "http-lesen"}])))
fall("doppelt-netzziel-andere-zugriffsart", "dasselbe Paar host und port mit zwei Zugriffsarten ist doppelt",
     f2(lambda o: o["routen"][0].update(netzziele=[{"host": "api.cloud.example", "port": 443, "zugriff": "verbinden"},
                                                     {"host": "api.cloud.example", "port": 443, "zugriff": "http-lesen"}])),
     "einst.kennung_doppelt")
fall("typ-zugriff-bool", "Zugriffsart als true",
     f2(lambda o: o["routen"][0].update(netzziele=[{"host": "api.cloud.example", "port": 443, "zugriff": True}])),
     "einst.typ_falsch")
fall("zugriff-unbekannt", "Zugriffsart schreiben gibt es nicht",
     f2(lambda o: o["routen"][0].update(netzziele=[{"host": "api.cloud.example", "port": 443, "zugriff": "schreiben"}])),
     "einst.zugriff_unbekannt")
# Zugriffsart kopf-einsetzen (Nachtrag 6): TLS-Abschluss am Modellweg, Methode und Pfad je Ziel, Schlüssel gebunden oder nicht
fall("gueltig-kopf-einsetzen", "Ziel mit Schlüssel und Pfadliste", kopf())
fall("gueltig-kopf-ohne-schluessel-neben-verbinden", "Route ohne gebundenen Schlüssel darf daneben verbinden haben",
     kopf([{"methode": "POST", "pfad": "/telemetry"}], schluessel=False,
          dazu=[{"host": "dl.cloud.example", "port": 443, "zugriff": "verbinden"}]))
fall("gueltig-pfad-alles", "Pfad ALLE trifft jeden Pfad des Hosts", kopf([{"methode": "POST", "pfad": ALLE}]))
fall("gueltig-kopf-unterdomaene-ohne-schluessel", "Unterdomänen-Form ohne Schlüssel",
     kopf([{"methode": "POST", "pfad": "/telemetry"}], schluessel=False, host="*.cloud.example"))
fall("zugriff-kopf-ohne-pfade", "kopf-einsetzen ohne pfade",
     f2(lambda o: o["routen"][0].update(netzziele=[{"host": "api.cloud.example", "port": 443, "zugriff": "kopf-einsetzen",
                                                     "schluessel": True}])), "einst.zugriff_felder")
fall("zugriff-kopf-ohne-schluessel", "kopf-einsetzen ohne Angabe schluessel",
     f2(lambda o: o["routen"][0].update(netzziele=[{"host": "api.cloud.example", "port": 443, "zugriff": "kopf-einsetzen",
                                                     "pfade": [{"methode": "GET", "pfad": ALLE}]}])),
     "einst.zugriff_felder")
fall("zugriff-verbinden-mit-pfaden", "verbinden mit pfade: ein Tunnel kann keine Pfade durchsetzen",
     f2(lambda o: o["routen"][0].update(netzziele=[{"host": "api.cloud.example", "port": 443, "zugriff": "verbinden",
                                                     "pfade": [{"methode": "GET", "pfad": ALLE}]}])),
     "einst.zugriff_felder")
fall("zugriff-http-lesen-mit-schluessel", "http-lesen mit schluessel",
     f2(lambda o: o["routen"][0].update(netzziele=[{"host": "api.cloud.example", "port": 80, "zugriff": "http-lesen",
                                                     "schluessel": False}])), "einst.zugriff_felder")
fall("typ-schluessel-text", "schluessel als Text", kopf(schluessel="ja"), "einst.typ_falsch")
fall("anzahl-pfade-leer", "kopf-einsetzen mit leerer Pfadliste", kopf([]), "einst.anzahl")
fall("anzahl-pfade-33", "33 Pfade an einem Ziel",
     kopf([{"methode": "GET", "pfad": f"/p{i}"} for i in range(33)]), "einst.anzahl")
fall("doppelt-pfad", "dasselbe Paar methode und pfad zweimal",
     kopf([{"methode": "GET", "pfad": "/a"}, {"methode": "GET", "pfad": "/a"}]), "einst.kennung_doppelt")
fall("pfad-schluessel-unbekannt", "Pfadeintrag mit Schlüssel kopf",
     kopf([{"methode": "GET", "pfad": "/a", "kopf": "Authorization"}]), "einst.schluessel_unbekannt")
for name, eintrag, was in [
    ("pfad-methode-klein", {"methode": "get", "pfad": "/a"}, "Methode klein geschrieben"),
    ("pfad-methode-connect", {"methode": "CONNECT", "pfad": "/a"}, "Methode CONNECT gibt es nicht"),
    ("pfad-relativ", {"methode": "GET", "pfad": "copilot_internal/user"}, "Pfad ohne / am Anfang"),
    ("pfad-wurzel", {"methode": "GET", "pfad": "/"}, "Pfad / allein (alle Pfade schreibt man mit Stern)"),
    ("pfad-stern-mitte", {"methode": "GET", "pfad": "/a/" + "*" + "/b"}, "Stern nicht am Ende"),
    ("pfad-stern-ohne-strich", {"methode": "GET", "pfad": "/a" + "*"}, "Stern ohne / davor"),
    ("pfad-punktpunkt", {"methode": "GET", "pfad": "/a/../b"}, "Pfad mit .."),
    ("pfad-anfrage", {"methode": "GET", "pfad": "/a?b=1"}, "Pfad mit Anfrageteil"),
    ("pfad-prozent", {"methode": "GET", "pfad": "/a%2Fb"}, "Pfad mit Prozentzeichen"),
    ("pfad-strich-ende", {"methode": "GET", "pfad": "/a/"}, "Pfad mit / am Ende"),
]:
    fall(name, was, kopf([eintrag]), "einst.pfad_form")
fall("verbinden-mit-schluessel", "Route mit gebundenem Schlüssel hat zusätzlich ein Ziel mit verbinden",
     kopf(dazu=[{"host": "dl.cloud.example", "port": 443, "zugriff": "verbinden"}]), "einst.verbinden_mit_schluessel")
fall("gueltig-schluessel-neben-http-lesen", "Route mit gebundenem Schlüssel darf http-lesen haben",
     kopf(dazu=[{"host": "dl.cloud.example", "port": 80, "zugriff": "http-lesen"}]))
fall("schluessel-unterdomaene", "Schlüssel an ein Ziel in Unterdomänen-Form gebunden",
     kopf(host="*.cloud.example"), "einst.schluessel_unterdomaene")
fall("zugriff-felder-vor-pfad-form", "fehlende Angabe schluessel geht vor der Form eines Pfads",
     f2(lambda o: o["routen"][0].update(netzziele=[{"host": "api.cloud.example", "port": 443, "zugriff": "kopf-einsetzen",
                                                     "pfade": [{"methode": "get", "pfad": "x"}]}])),
     "einst.zugriff_felder")
fall("pfad-form-vor-verbinden", "Form eines Pfads geht vor verbinden_mit_schluessel",
     kopf([{"methode": "GET", "pfad": "x"}], dazu=[{"host": "dl.cloud.example", "port": 443, "zugriff": "verbinden"}]),
     "einst.pfad_form")

# Stufe 41: kein Tunnel zu einem Git-Host. Grund: Durch einen Tunnel ginge ein git push am Export-Tor vorbei.
for name, host, port in [("verbinden-git-port-22", "dl.cloud.example", 22), ("verbinden-git-github", "github.com", 443),
                         ("verbinden-git-github-unterdomaene", "ssh.github.com", 443),
                         ("verbinden-git-github-stern", "*.github.com", 443),
                         ("verbinden-git-gitlab-unterdomaene", "altssh.gitlab.com", 443),
                         # G3 (Nachtrag 08.12.2026): weitere Hosts, jeder Name mit git als erstem Teil, Port 2222.
                         ("verbinden-git-port-2222", "dl.cloud.example", 2222),
                         # D6: Bitbucket Server und Gerrit.
                         ("verbinden-git-port-7999", "dl.cloud.example", 7999),
                         ("verbinden-git-port-29418", "dl.cloud.example", 29418),
                         ("verbinden-git-bitbucket", "bitbucket.org", 443),
                         ("verbinden-git-bitbucket-altssh", "altssh.bitbucket.org", 443),
                         ("verbinden-git-codeberg", "codeberg.org", 443),
                         ("verbinden-git-azure", "dev.azure.com", 443),
                         ("verbinden-git-azure-ssh", "ssh.dev.azure.com", 443),
                         ("verbinden-git-visualstudio", "vs-ssh.visualstudio.com", 443),
                         ("verbinden-git-gitea", "gitea.com", 443),
                         ("verbinden-git-sourcehut", "git.sr.ht", 443),
                         ("verbinden-git-erster-teil", "git.firma.example", 443)]:
    fall(name, f"verbinden zu {host}:{port}: ein Git-Host", netzziel(host, port), "einst.verbinden_git_host")
fall("verbinden-git-github-gross", "verbinden zu GitHub.com: die Form (Stufe 25) geht vor dem Git-Host (Stufe 41)",
     netzziel("GitHub.com"), "einst.netzziel_form")
fall("verbinden-git-github-punkt", "verbinden zu github.com. mit Punkt am Ende: die Form geht vor",
     netzziel("github.com."), "einst.netzziel_form")
fall("gueltig-kopf-github", "kopf-einsetzen an api.github.com ist kein Tunnel", kopf(host="api.github.com"))
fall("gueltig-verbinden-aehnlicher-name", "verbinden zu notgithub.com und github.com.example (Port 2200): kein Git-Host",
     f2(lambda o: o["routen"][0].update(netzziele=[{"host": "notgithub.com", "port": 443, "zugriff": "verbinden"},
                                                    {"host": "github.com.example", "port": 2200, "zugriff": "verbinden"}])))
fall("netzziel-port-0", "Port 0", netzziel("api.cloud.example", 0), "einst.netzziel_port")
fall("netzziel-port-65536", "Port 65536", netzziel("api.cloud.example", 65536), "einst.netzziel_port")

# Block mcp (Nachtrag 20.11., Fassung 2; Form wortgleich nach Vertrag 6, Abschnitt 2): optional, je Server die
# Zuordnung der Werkzeuge. Fehlt der Block, ist kein MCP-Server freigegeben (fail closed).
MCP = {
    "tickets": {"lesen": ["get"], "schreiben": ["update"], "freigabe": True, "frist_ms": 60000, "einloesefrist_ms": 30000},
    "notizen": {"lesen": [], "schreiben": ["anlegen"], "freigabe": False},
    "such-mcp": {"lesen": ["brain_suche"], "schreiben": []},
}


def mcp(block, fassung=2):
    """Fassung 2 mit Block mcp; fassung=1 hängt den Block an die Basis der Fassung 1."""
    if fassung == 1:
        return mit(lambda o: o.update(mcp=block))
    return f2(lambda o: o.update(mcp=block))


def server(**felder):
    return {"tickets": {"lesen": [], "schreiben": [], **felder}}


fall("gueltig-mcp", "Fassung 2 mit Block mcp: drei Server, Vorgaben für freigabe und Fristen", mcp(MCP))
fall("gueltig-ohne-mcp", "Fassung 2 ohne Block mcp: gültig, kein Server freigegeben", f2())
fall("gueltig-mcp-leer", "Block mcp ohne Server: gültig, kein Server freigegeben", mcp({}))
fall("gueltig-mcp-fristen-grenzen", "Fristen 1 und 86400000 sind die Grenzen und gültig",
     mcp(server(frist_ms=1, einloesefrist_ms=86400000)))
fall("gueltig-mcp-werkzeug-128", "Werkzeugname mit 128 Zeichen ist die Grenze und gültig",
     mcp(server(lesen=["a" * 128])))
fall("gueltig-mcp-server-64", "64 Server sind die Grenze und gültig",
     mcp({f"s{i}": {"lesen": [], "schreiben": []} for i in range(64)}))
fall("mcp-in-fassung-1", "Block mcp in einer Datei der Fassung 1", mcp(MCP, fassung=1), "einst.schluessel_unbekannt")
fall("mcp-schluessel-unbekannt-server", "unbekannter Schlüssel im Block eines Servers",
     mcp(server(modus="lesen")), "einst.schluessel_unbekannt")
fall("mcp-schluessel-unbekannt-oben", "zweiter Block neben mcp: nur die Form der Fassung 2 gilt",
     f2(lambda o: o.update(mcp={}, mcp2={})), "einst.schluessel_unbekannt")
fall("mcp-lesen-fehlt", "lesen fehlt", mcp({"tickets": {"schreiben": []}}), "einst.schluessel_fehlt")
fall("mcp-schreiben-fehlt", "schreiben fehlt", mcp({"tickets": {"lesen": []}}), "einst.schluessel_fehlt")
fall("mcp-frist-text", "frist_ms als Text", mcp(server(frist_ms="60000")), "einst.typ_falsch")
fall("mcp-frist-null", "einloesefrist_ms null", mcp(server(einloesefrist_ms=None)), "einst.typ_falsch")
fall("mcp-freigabe-text", "freigabe als Text", mcp(server(freigabe="true")), "einst.typ_falsch")
fall("mcp-block-liste", "mcp als Liste statt Objekt", mcp([]), "einst.typ_falsch")
fall("mcp-anzahl-server-65", "65 Server", mcp({f"s{i}": {"lesen": [], "schreiben": []} for i in range(65)}),
     "einst.anzahl")
fall("mcp-anzahl-werkzeuge-257", "257 Werkzeuge in lesen", mcp(server(lesen=[f"w{i}" for i in range(257)])),
     "einst.anzahl")
fall("mcp-server-kennung-form", "Servername mit Großbuchstaben", mcp({"Tickets": {"lesen": [], "schreiben": []}}),
     "einst.kennung_form")
fall("mcp-werkzeug-form-129", "Werkzeugname mit 129 Zeichen", mcp(server(lesen=["a" * 129])), "einst.kennung_form")
fall("mcp-werkzeug-form-leerzeichen", "Werkzeugname mit Leerzeichen", mcp(server(lesen=["a b"])), "einst.kennung_form")
fall("mcp-werkzeug-doppelt-in-liste", "derselbe Name zweimal in lesen", mcp(server(lesen=["get", "get"])),
     "einst.kennung_doppelt")
fall("mcp-frist-0", "frist_ms 0", mcp(server(frist_ms=0)), "einst.frist_bereich")
fall("mcp-frist-86400001", "frist_ms 86400001", mcp(server(frist_ms=86400001)), "einst.frist_bereich")
fall("mcp-einloesefrist-0", "einloesefrist_ms 0", mcp(server(einloesefrist_ms=0)), "einst.frist_bereich")
fall("mcp-einloesefrist-86400001", "einloesefrist_ms 86400001", mcp(server(einloesefrist_ms=86400001)),
     "einst.frist_bereich")
fall("mcp-frist-negativ", "frist_ms -1", mcp(server(frist_ms=-1)), "einst.frist_bereich")
fall("mcp-doppelt", "derselbe Name in lesen und schreiben", mcp(server(lesen=["x"], schreiben=["x"])),
     "einst.mcp_doppelt")
fall("mcp-doppelt-in-zweitem-server", "Doppel in einem späteren Server",
     mcp({"a": {"lesen": [], "schreiben": []}, "b": {"lesen": ["x"], "schreiben": ["y", "x"]}}), "einst.mcp_doppelt")
# Nachtrag 18.12.2026: umkehrbar (dritte Liste) und review_by (Pruefdatum, Stufe 48 einst.datum_form)
fall("gueltig-mcp-umkehrbar-pruefdatum", "umkehrbar und review_by: drei getrennte Listen, Datum als Kalendertag",
     mcp(server(lesen=["get"], schreiben=["loeschen"], umkehrbar=["anlegen"], review_by="2027-12-31")))
fall("gueltig-mcp-pruefdatum-grenzen", "review_by 1970-01-01 und ein Schalttag sind gueltig",
     mcp({"a": {"lesen": [], "schreiben": [], "review_by": "1970-01-01"}, "b": {"lesen": [], "schreiben": [], "review_by": "2028-02-29"}}))
fall("mcp-doppelt-umkehrbar-lesen", "derselbe Name in lesen und umkehrbar", mcp(server(lesen=["x"], umkehrbar=["x"])),
     "einst.mcp_doppelt")
fall("mcp-doppelt-umkehrbar-schreiben", "derselbe Name in schreiben und umkehrbar", mcp(server(schreiben=["x"], umkehrbar=["x"])),
     "einst.mcp_doppelt")
fall("mcp-umkehrbar-doppelt-in-liste", "derselbe Name zweimal in umkehrbar", mcp(server(umkehrbar=["x", "x"])),
     "einst.kennung_doppelt")
fall("mcp-umkehrbar-text", "umkehrbar als Text", mcp(server(umkehrbar="x")), "einst.typ_falsch")
fall("gueltig-mcp-inventar-freigegeben", "inventar_freigegeben true", mcp(server(inventar_freigegeben=True)))
fall("mcp-inventar-freigegeben-text", "inventar_freigegeben als Text", mcp(server(inventar_freigegeben="true")), "einst.typ_falsch")
fall("mcp-pruefdatum-zahl", "review_by als Zahl", mcp(server(review_by=20271231)), "einst.typ_falsch")
for kurz, wert, warum in [("kurz", "2027-1-31", "Monat einstellig"), ("kein-schalttag", "2027-02-29", "29. Februar ohne Schaltjahr"),
                          ("jahrhundert", "2100-02-29", "2100 ist kein Schaltjahr"), ("vor-1970", "1969-12-31", "vor 1970"),
                          ("monat-13", "2027-13-01", "Monat 13"), ("tag-31", "2027-04-31", "31. April"),
                          ("schraeg", "2027/01/31", "Schraegstrich"), ("leer", "", "leer")]:
    fall(f"mcp-pruefdatum-{kurz}", f"review_by: {warum}", mcp(server(review_by=wert)), "einst.datum_form")
fall("mcp-typ-vor-pruefdatum", "ein falscher Typ geht dem Pruefdatum vor (6 vor 48)",
     mcp({"a": {"lesen": [], "schreiben": [], "review_by": "2027-02-30"}, "b": {"lesen": [], "schreiben": [], "freigabe": "x"}}),
     "einst.typ_falsch")
fall("mcp-doppelt-vor-pruefdatum", "mcp_doppelt geht dem Pruefdatum vor (33 vor 48)",
     mcp(server(lesen=["x"], umkehrbar=["x"], review_by="2027-02-30")), "einst.mcp_doppelt")
fall("mcp-frist-vor-doppelt", "frist_bereich geht vor mcp_doppelt (Stufe 32 vor 33)",
     mcp(server(lesen=["x"], schreiben=["x"], frist_ms=0)), "einst.frist_bereich")
fall("mcp-typ-vor-frist", "falscher Typ geht vor Frist außerhalb des Bereichs",
     mcp({"a": {"lesen": [], "schreiben": [], "frist_ms": 0}, "b": {"lesen": [], "schreiben": [], "freigabe": "x"}}),
     "einst.typ_falsch")
fall("mcp-netzziel-vor-frist", "Fehler im Netzziel gehen vor Fristen des Blocks mcp",
     f2(lambda o: (o.update(mcp=server(frist_ms=0)), o["routen"][0].update(netzziele=[{"host": "localhost", "port": 443, "zugriff": "verbinden"}]))),
     "einst.netzziel_form")
fall("mcp-doppelter-server", "derselbe Server zweimal im Objekt mcp (doppelter JSON-Schlüssel)",
     text(mcp({"tickets": {"lesen": [], "schreiben": []}})).replace(
         '"tickets": {', '"tickets": {"lesen": [], "schreiben": []},\n  "tickets": {', 1), "einst.json_ungueltig")


# Block harness (Entscheidung vom 20.11.2026, Fassung 2): optional, je Harness. Für copilot nennt
# werkzeuge_ohne_rueckfrage, welche Werkzeugarten die Rückfrage der CLI in Läufen im Einschluss nicht stellen.
# Erlaubt sind genau shell, write und such-mcp; jeder andere Wert ist ein Ladefehler. Fehlt der Block, bleibt die Rückfrage.
def harness(block, fassung=2):
    """Fassung 2 mit Block harness; fassung=1 hängt den Block an die Basis der Fassung 1."""
    if fassung == 1:
        return mit(lambda o: o.update(harness=block))
    return f2(lambda o: o.update(harness=block))


def cop(liste):
    return {"copilot": {"werkzeuge_ohne_rueckfrage": liste}}


fall("gueltig-harness-alle-drei", "Fassung 2 mit harness.copilot: shell, write und such-mcp ohne Rückfrage",
     harness(cop(["shell", "write", "such-mcp"])))
fall("gueltig-harness-eins", "ein Wert: gültig", harness(cop(["write"])))
fall("gueltig-harness-liste-leer", "leere Liste: gültig, die Rückfrage bleibt für alles", harness(cop([])))
fall("gueltig-harness-leer", "Block harness ohne Eintrag: gültig, die Rückfrage bleibt", harness({}))
fall("gueltig-harness-und-mcp", "harness und mcp zugleich: gültig",
     f2(lambda o: o.update(harness=cop(["such-mcp"]), mcp=MCP)))
fall("gueltig-vorfuehrung-mit-werkzeugen",
     "Vorführdatei mit harness.copilot: shell, write und such-mcp ohne Rückfrage", VORFUEHRDATEI_MIT_WERKZEUGEN)
fall("harness-in-fassung-1", "Block harness in einer Datei der Fassung 1", harness(cop(["shell"]), fassung=1),
     "einst.schluessel_unbekannt")
fall("harness-harness-unbekannt", "harness.claude: nur copilot hat in Fassung 2 einen Eintrag",
     harness({"claude": {"werkzeuge_ohne_rueckfrage": []}}), "einst.schluessel_unbekannt")
fall("harness-schluessel-unbekannt", "unbekannter Schlüssel in harness.copilot",
     harness({"copilot": {"werkzeuge_ohne_rueckfrage": [], "alles_erlaubt": True}}), "einst.schluessel_unbekannt")
fall("harness-schluessel-fehlt", "harness.copilot ohne werkzeuge_ohne_rueckfrage", harness({"copilot": {}}),
     "einst.schluessel_fehlt")
fall("harness-block-liste", "harness als Liste statt Objekt", harness([]), "einst.typ_falsch")
fall("harness-copilot-text", "harness.copilot als Text", harness({"copilot": "shell"}), "einst.typ_falsch")
fall("harness-werkzeuge-text", "werkzeuge_ohne_rueckfrage als Text statt Liste", harness(cop("shell")),
     "einst.typ_falsch")
fall("harness-wert-zahl", "ein Wert ist eine Zahl", harness(cop(["shell", 1])), "einst.typ_falsch")
fall("harness-wert-null", "ein Wert ist null", harness(cop([None])), "einst.typ_falsch")
fall("harness-doppelt", "derselbe Wert zweimal", harness(cop(["shell", "shell"])), "einst.kennung_doppelt")
for _name, _wert in [("allow-all-tools", "allow-all-tools"), ("allow-all-paths", "allow-all-paths"),
                     ("allow-all-urls", "allow-all-urls"), ("allow-all", "allow-all"), ("yolo", "yolo"),
                     ("gross", "Shell"), ("leer", ""), ("muster", "shell(git:*)"), ("stern", "*"),
                     ("mit-option", "--allow-all-tools"), ("fremd", "read")]:
    fall(f"harness-wert-{_name}", f"Wert {_wert!r} steht nicht unter den erlaubten Werten",
         harness(cop(["shell", _wert])), "einst.werkzeug_wert")
fall("harness-wert-nur-einer-falsch", "ein falscher Wert unter gültigen macht die Datei ungültig",
     harness(cop(["shell", "write", "yolo", "such-mcp"])), "einst.werkzeug_wert")
fall("harness-doppelt-vor-wert", "Doppel geht vor falschem Wert (Stufe 10 vor 34)",
     harness(cop(["yolo", "yolo"])), "einst.kennung_doppelt")
fall("harness-typ-vor-wert", "falscher Typ geht vor falschem Wert (Stufe 6 vor 34)",
     harness(cop(["yolo", 1])), "einst.typ_falsch")
fall("harness-netzziel-vor-wert", "Fehler im Netzziel gehen vor dem Wert in harness (Stufe 25 vor 34)",
     f2(lambda o: (o.update(harness=cop(["yolo"])), o["routen"][0].update(netzziele=[{"host": "localhost", "port": 443, "zugriff": "verbinden"}]))),
     "einst.netzziel_form")
fall("harness-wert-nach-frist", "mcp-Frist (Stufe 32) geht vor dem Wert in harness (Stufe 34)",
     f2(lambda o: o.update(harness=cop(["yolo"]), mcp=server(frist_ms=0))), "einst.frist_bereich")
fall("harness-wert-nach-mcp-doppelt", "mcp_doppelt (Stufe 33) geht vor dem Wert in harness (Stufe 34)",
     f2(lambda o: o.update(harness=cop(["yolo"]), mcp=server(lesen=["x"], schreiben=["x"]))), "einst.mcp_doppelt")
fall("harness-doppelter-schluessel", "harness.copilot zweimal im Objekt harness (doppelter JSON-Schlüssel)",
     text(harness(cop([]))).replace(
         '"copilot": {', '"copilot": {"werkzeuge_ohne_rueckfrage": []},\n  "copilot": {', 1), "einst.json_ungueltig")


# Plan Business (Nachtrag Business, 26.11.2026): der Schlüssel nie an der Unterdomänen-Form des Plans (Stufe 31); die
# Unterdomänen-Form ohne Schlüssel bleibt der Form nach gültig.
fall("schluessel-unterdomaene-business", "Schlüssel an *.business.githubcopilot.com gebunden (die Form der Doku)",
     kopf([{"methode": "POST", "pfad": "/chat/completions"}], host="*.business.githubcopilot.com"), "einst.schluessel_unterdomaene")
fall("schluessel-unterdomaene-business-neben-modell-host",
     "Modell-Host mit Schlüssel und daneben *.business.githubcopilot.com mit Schlüssel",
     kopf([{"methode": "POST", "pfad": "/chat/completions"}], host="api.business.githubcopilot.com",
          dazu=[{"host": "*.business.githubcopilot.com", "port": 443, "zugriff": "kopf-einsetzen", "schluessel": True,
                 "pfade": [{"methode": "POST", "pfad": "/telemetry"}]}]), "einst.schluessel_unterdomaene")


# Admin-Schalter eingeschraenktes_token (Nachtrag Business, 26.11.2026): optional an einer Route der Fassung 2, Vorgabe aus.
# true heißt: Der Halter setzt an den Zielen der Route mit Schlüssel das eingeschränkte Token der Admins ein, nicht das Token
# der Geräte-Anmeldung. Gesetzt an einer Route ohne Ziel mit schluessel: true ist es Stufe 37 (der Schalter liefe ins Leere).
def schalter(wert, route=0, aendern=lambda o: None):
    def setzen(o):
        o["routen"][route]["eingeschraenktes_token"] = wert
        aendern(o)
    return setzen


_KOPF_ZIEL = {"host": "api.cloud.example", "port": 443, "zugriff": "kopf-einsetzen", "schluessel": True,
              "pfade": [{"methode": "POST", "pfad": "/chat/completions"}]}


def mit_kopf(o):
    o["routen"][0]["netzziele"] = [copy.deepcopy(_KOPF_ZIEL)]


fall("gueltig-eingeschraenktes-token", "Schalter an einer Cloud-Route mit Ziel mit Schlüssel",
     f2(schalter(True, aendern=mit_kopf)))
fall("gueltig-eingeschraenktes-token-aus", "Schalter false (die Vorgabe) an einer Cloud-Route mit Ziel mit Schlüssel",
     f2(schalter(False, aendern=mit_kopf)))
fall("gueltig-eingeschraenktes-token-aus-lokal", "Schalter false an der lokalen Route: gültig, er wirkt nirgends",
     f2(schalter(False, route=1)))
_ERSTSTART_SCHALTER = copy.deepcopy(ERSTSTARTDATEI)
_ERSTSTART_SCHALTER["routen"][0]["eingeschraenktes_token"] = True
fall("gueltig-erststart-eingeschraenktes-token", "Erststart-Profil mit gesetztem Schalter an der Route copilot",
     _ERSTSTART_SCHALTER)
fall("eingeschraenktes-token-fassung-1", "Schalter in einer Datei der Fassung 1",
     mit(lambda o: o["routen"][0].update(eingeschraenktes_token=True)), "einst.schluessel_unbekannt")
fall("eingeschraenktes-token-text", "Schalter als Text", f2(schalter("ja", aendern=mit_kopf)), "einst.typ_falsch")
fall("eingeschraenktes-token-null", "Schalter null", f2(schalter(None, aendern=mit_kopf)), "einst.typ_falsch")
fall("eingeschraenktes-token-zahl", "Schalter als Zahl 1", f2(schalter(1, aendern=mit_kopf)), "einst.typ_falsch")
fall("eingeschraenktes-token-lokal", "Schalter true an der lokalen Route (ohne Netzziel)",
     f2(schalter(True, route=1)), "einst.token_ohne_schluessel")
fall("eingeschraenktes-token-ohne-schluessel", "Schalter true an einer Cloud-Route, deren Ziele keinen Schlüssel tragen",
     f2(schalter(True, aendern=lambda o: o["routen"][0].update(netzziele=[
         {"host": "telemetry.business.githubcopilot.com", "port": 443, "zugriff": "kopf-einsetzen", "schluessel": False,
          "pfade": [{"methode": "POST", "pfad": "/telemetry"}]}]))), "einst.token_ohne_schluessel")
fall("eingeschraenktes-token-ohne-netzziele", "Schalter true an einer Cloud-Route ohne Netzziel",
     f2(schalter(True, aendern=lambda o: o["routen"][0].update(netzziele=[]))), "einst.token_ohne_schluessel")
fall("eingeschraenktes-token-wert-vor-schalter", "Werkzeugwert (Stufe 34) geht vor dem Schalter (Stufe 37)",
     f2(schalter(True, route=1, aendern=lambda o: o.update(harness=cop(["yolo"])))), "einst.werkzeug_wert")
fall("eingeschraenktes-token-typ-vor-schalter", "falscher Typ des Schalters an der lokalen Route ist Stufe 6, nicht 37",
     f2(schalter("ja", route=1)), "einst.typ_falsch")


# Block effort (Nachtrag 26.11.2026, Fassung 2): Grenzen der Admins je Harness, Klasse und Modell. Das Crate liest den Block;
# die Fälle stehen in faelle/ und erwartet/, gültige Fälle mit der Liste `efforts` (README, Abschnitt „Block effort“).
# Werte je Harness, wörtlich aus der Hilfe der Programme (gemessen 26.11.2026: claude 2.1.332 --effort,
# copilot 1.0.116 --reasoning-effort, pi 1.6.1 --thinking).
EFFORTS = {
    "claude": ("low", "medium", "high", "xhigh", "max"),
    "copilot": ("none", "minimal", "low", "medium", "high", "xhigh", "max"),
    "pi": ("off", "minimal", "low", "medium", "high", "xhigh", "max"),
    # opencode 1.19.5: Wert von options.reasoningEffort am Modell, im Anfragekörper als reasoning_effort (gemessen 27.11.2026)
    "opencode": ("none", "minimal", "low", "medium", "high", "xhigh", "max"),
}
KENNUNG_E = re.compile(r"^[a-z0-9][a-z0-9._-]{0,63}$")
MODELL_E = re.compile(r"^[A-Za-z0-9._:/@+-]{1,128}$")


def effort_code(datei):
    """Referenz der Stufen für den Block effort; die übrige Datei ist in diesen Fällen gültig."""
    if datei.get("fassung") != 2 and "effort" in datei:
        return "einst.schluessel_unbekannt"
    if "effort" not in datei:
        return None
    b = datei["effort"]
    stufen = []  # (stufe, code)
    if not isinstance(b, dict):
        return "einst.typ_falsch"
    if set(b) - {"grenzen"}:
        stufen.append((3, "einst.schluessel_unbekannt"))
    if "grenzen" not in b:
        stufen.append((5, "einst.schluessel_fehlt"))
        return min(stufen)[1]
    g = b["grenzen"]
    if not isinstance(g, list):
        stufen.append((6, "einst.typ_falsch"))
        return min(stufen)[1]
    if len(g) > 64:
        stufen.append((8, "einst.anzahl"))
    gesehen = set()
    klassen = datei["klassen"]
    for e in g:
        if not isinstance(e, dict):
            stufen.append((6, "einst.typ_falsch"))
            continue
        if set(e) - {"harness", "klasse", "modell", "erlaubt", "vorgabe"}:
            stufen.append((3, "einst.schluessel_unbekannt"))
        if not {"harness", "erlaubt"} <= set(e):
            stufen.append((5, "einst.schluessel_fehlt"))
            continue
        if not isinstance(e["harness"], str) or ("klasse" in e and not isinstance(e["klasse"], str)) \
                or ("modell" in e and not isinstance(e["modell"], str)) or not isinstance(e["erlaubt"], list) \
                or ("vorgabe" in e and not isinstance(e["vorgabe"], str)) \
                or any(not isinstance(x, str) for x in e["erlaubt"]):
            stufen.append((6, "einst.typ_falsch"))
            continue
        if not 1 <= len(e["erlaubt"]) <= 7:
            stufen.append((8, "einst.anzahl"))
        if not KENNUNG_E.match(e["harness"]) or ("klasse" in e and not KENNUNG_E.match(e["klasse"])):
            stufen.append((9, "einst.kennung_form"))
        if len(set(e["erlaubt"])) != len(e["erlaubt"]):
            stufen.append((10, "einst.kennung_doppelt"))
        schl = (e["harness"], e.get("klasse"), e.get("modell"))
        if schl in gesehen:
            stufen.append((10, "einst.kennung_doppelt"))
        gesehen.add(schl)
        if "klasse" in e and e["klasse"] not in klassen:
            stufen.append((12, "einst.klasse_unbekannt"))
        if "modell" in e and not MODELL_E.match(e["modell"]):
            stufen.append((23, "einst.modell_form"))
        if e["harness"] not in EFFORTS:
            stufen.append((35, "einst.effort_harness"))
        elif any(x not in EFFORTS[e["harness"]] for x in e["erlaubt"] + ([e["vorgabe"]] if "vorgabe" in e else [])):
            stufen.append((36, "einst.effort_wert"))
    # Stufe 34 (harness.copilot.werkzeuge_ohne_rueckfrage) steht vor dem Effort; nur für den Fall der Reihenfolge.
    werkzeuge = datei.get("harness", {}).get("copilot", {}).get("werkzeuge_ohne_rueckfrage", [])
    if any(w not in ("shell", "write", "such-mcp") for w in werkzeuge):
        stufen.append((34, "einst.werkzeug_wert"))
    return min(stufen)[1] if stufen else None


def erlaubte_efforts(datei, harness, route, modell):
    """Die Efforts, die ein Start mit diesem Harness, dieser Route und diesem Modell wählen darf (Reihenfolge der Hilfe)."""
    klasse = next(r["klasse"] for r in datei["routen"] if r["schluessel"] == route)
    passend = [e for e in datei.get("effort", {}).get("grenzen", []) if e["harness"] == harness
               and e.get("klasse", klasse) == klasse and e.get("modell", modell) == modell]
    if not passend:
        return []
    return [w for w in EFFORTS[harness] if all(w in e["erlaubt"] for e in passend)]


def effort_vorgabe(datei, harness, route, modell):
    """Die Vorgabe der Admins (Entscheid des Orchestrators, 28.11.2026): `vorgabe` der ersten passenden Grenze, die eine trägt."""
    klasse = next(r["klasse"] for r in datei["routen"] if r["schluessel"] == route)
    return next((e["vorgabe"] for e in datei.get("effort", {}).get("grenzen", []) if e["harness"] == harness
                 and e.get("klasse", klasse) == klasse and e.get("modell", modell) == modell and "vorgabe" in e), None)


def fall_effort(name, beschreibung, datei, soll, efforts=None, vorgaben=None):
    """Ein Fall zum Block effort; soll ist der ausgeschriebene Code, die Referenz muss ihn treffen. `efforts` nennt
    für gültige Fälle die erlaubten Efforts je (Harness, Route, Modell); sie stehen auch in der Erwartung. `vorgaben` nennt
    je Eintrag von `efforts` die Vorgabe (oder None); dann trägt jeder Eintrag der Erwartung dazu `vorgabe`."""
    ist = effort_code(datei)
    if ist != soll:
        raise SystemExit(f"FEHLER {name}: Referenz {ist!r}, Tabelle {soll!r}")
    if efforts:
        for (h, r, m), liste in efforts:
            if erlaubte_efforts(datei, h, r, m) != liste:
                raise SystemExit(f"FEHLER {name}: erlaubte_efforts({h}, {r}, {m}) = {erlaubte_efforts(datei, h, r, m)!r}, Tabelle {liste!r}")
    if vorgaben is not None:
        for ((h, r, m), _), v in zip(efforts, vorgaben):
            if effort_vorgabe(datei, h, r, m) != v:
                raise SystemExit(f"FEHLER {name}: effort_vorgabe({h}, {r}, {m}) = {effort_vorgabe(datei, h, r, m)!r}, Tabelle {v!r}")
    erwartet = {"gueltig": True} if soll is None else {"gueltig": False, "code": soll}
    if efforts:
        erwartet["efforts"] = [{"harness": h, "route": r, "modell": m, "erlaubt": liste} for (h, r, m), liste in efforts]
    if vorgaben is not None:
        for eintrag, v in zip(erwartet["efforts"], vorgaben):
            eintrag["vorgabe"] = v
    FAELLE.append((name, {"beschreibung": beschreibung, "text": text(datei)}, erwartet))


def eff(grenzen, **mehr):
    block = {"grenzen": grenzen}
    block.update(mehr)
    return f2(lambda o: o.update(effort=block))


GRENZEN = [{"harness": "copilot", "erlaubt": ["low", "medium", "high"]},
           {"harness": "copilot", "klasse": "intern", "modell": "gpt-6-luna", "erlaubt": ["low", "medium"]},
           {"harness": "pi", "klasse": "kundendaten", "erlaubt": ["off", "low"]}]
fall_effort("gueltig-effort", "Grenzen für copilot allgemein, für copilot mit gpt-6-luna in intern enger, für pi in kundendaten",
             eff(GRENZEN), None,
             [(("copilot", "cloud-beispiel", "gpt-6-luna"), ["low", "medium"]),
            (("copilot", "cloud-beispiel", "auto"), ["low", "medium", "high"]),
            (("pi", "lokal-beispiel", "qwen3:8b"), ["off", "low"]),
            (("claude", "cloud-beispiel", "claude-sonnet-5-5"), [])])
fall_effort("gueltig-erststart",
             "Erststart-Profil: am Modell-Host nur GET /models, POST /chat/completions und GET /meta, Route copilot ohne festes Modell, "
             "Effort für copilot mit gpt-6-luna nur none und low", ERSTSTARTDATEI, None,
             [(("copilot", "copilot", "gpt-6-luna"), ["none", "low"]),
              (("copilot", "copilot", "gpt-4.1"), []),
              (("copilot", "copilot", "auto"), []),
              (("pi", "lokal", "qwen3:8b"), [])])
fall_effort("gueltig-effort-leer", "leere Liste: gültig, kein Harness bekommt einen Effort", eff([]), None,
             [(("copilot", "cloud-beispiel", "auto"), [])])
fall_effort("gueltig-ohne-effort", "Fassung 2 ohne Block: gültig, kein Effort wählbar (fail closed)", f2(), None,
             [(("pi", "lokal-beispiel", "qwen3:8b"), [])])
fall_effort("effort-in-fassung-1", "Block effort in einer Datei der Fassung 1",
             mit(lambda o: o.update(effort={"grenzen": []})), "einst.schluessel_unbekannt")
fall_effort("effort-schluessel-unbekannt", "unbekannter Schlüssel im Block", eff([], vorgabe="low"), "einst.schluessel_unbekannt")
fall_effort("effort-eintrag-unbekannt", "unbekannter Schlüssel in einer Grenze",
             eff([{"harness": "pi", "erlaubt": ["low"], "route": "lokal-beispiel"}]), "einst.schluessel_unbekannt")
fall_effort("effort-grenzen-fehlt", "Block ohne grenzen", f2(lambda o: o.update(effort={})), "einst.schluessel_fehlt")
fall_effort("effort-erlaubt-fehlt", "Grenze ohne erlaubt", eff([{"harness": "pi"}]), "einst.schluessel_fehlt")
fall_effort("effort-typ", "erlaubt als Text", eff([{"harness": "pi", "erlaubt": "low"}]), "einst.typ_falsch")
fall_effort("effort-anzahl-leer", "erlaubt leer", eff([{"harness": "pi", "erlaubt": []}]), "einst.anzahl")
fall_effort("effort-anzahl-65", "65 Grenzen",
             eff([{"harness": "pi", "modell": f"m{i}", "erlaubt": ["low"]} for i in range(65)]), "einst.anzahl")
fall_effort("effort-doppelt-wert", "derselbe Wert zweimal", eff([{"harness": "pi", "erlaubt": ["low", "low"]}]),
             "einst.kennung_doppelt")
fall_effort("effort-doppelt-eintrag", "zwei Grenzen für denselben Harness, dieselbe Klasse und dasselbe Modell",
             eff([{"harness": "pi", "erlaubt": ["low"]}, {"harness": "pi", "erlaubt": ["high"]}]), "einst.kennung_doppelt")
fall_effort("effort-klasse-unbekannt", "Klasse, die nicht in klassen steht",
             eff([{"harness": "pi", "klasse": "geheim", "erlaubt": ["low"]}]), "einst.klasse_unbekannt")
fall_effort("effort-modell-form", "Modell mit Leerzeichen", eff([{"harness": "copilot", "modell": "gpt 6", "erlaubt": ["low"]}]),
             "einst.modell_form")
fall_effort("effort-harness-unbekannt", "Harness, der nicht in der Harness-Tabelle von Vertrag 1 steht",
             eff([{"harness": "codex", "erlaubt": ["low"]}]), "einst.effort_harness")
fall_effort("effort-wert-fremd", "none gibt es bei copilot, nicht bei pi", eff([{"harness": "pi", "erlaubt": ["none"]}]),
             "einst.effort_wert")
fall_effort("gueltig-effort-opencode", "opencode (Entscheid des Betreibers, 27.11.2026) in kundendaten mit none und high",
             eff([{"harness": "opencode", "klasse": "kundendaten", "erlaubt": ["none", "high"]}]), None,
             [(("opencode", "lokal-beispiel", "qwen3:8b"), ["none", "high"]),
              (("pi", "lokal-beispiel", "qwen3:8b"), [])])
fall_effort("effort-wert-fremd-opencode", "off gibt es bei pi, nicht bei opencode", eff([{"harness": "opencode", "erlaubt": ["off"]}]),
             "einst.effort_wert")
fall_effort("effort-wert-gross", "Groß geschrieben", eff([{"harness": "claude", "erlaubt": ["High"]}]), "einst.effort_wert")
fall_effort("effort-wert-ultra", "ein Wert, den kein Harness kennt", eff([{"harness": "copilot", "erlaubt": ["low", "ultra"]}]),
             "einst.effort_wert")
fall_effort("effort-harness-vor-wert", "unbekannter Harness geht vor dem Wert (Stufe 35 vor 36)",
             eff([{"harness": "pi", "erlaubt": ["ultra"]}, {"harness": "codex", "erlaubt": ["low"]}]), "einst.effort_harness")
fall_effort("effort-nach-werkzeug", "Werkzeugwert in harness (Stufe 34) geht vor dem Effort (Stufe 36)",
             f2(lambda o: o.update(harness={"copilot": {"werkzeuge_ohne_rueckfrage": ["yolo"]}},
                                   effort={"grenzen": [{"harness": "pi", "erlaubt": ["ultra"]}]})), "einst.werkzeug_wert")
# Vorgabe einer Grenze (Entscheid des Orchestrators, 28.11.2026): der Effort, den „Lauf starten“ für einen Start ohne effort
# weitergibt. Ein Wert des Harness (Stufe 36); ob er erlaubt ist, prüft erst Stufe 18 von Vertrag 1.
fall_effort("gueltig-effort-vorgabe", "Vorgabe low für copilot, none für gpt-6-luna; es gilt die erste passende Grenze mit Vorgabe",
             eff([{"harness": "copilot", "erlaubt": ["none", "low"], "vorgabe": "low"},
                  {"harness": "copilot", "modell": "gpt-6-luna", "erlaubt": ["none", "low"], "vorgabe": "none"},
                  {"harness": "pi", "klasse": "kundendaten", "erlaubt": ["off", "low"]}]), None,
             [(("copilot", "cloud-beispiel", "auto"), ["none", "low"]),
              (("copilot", "cloud-beispiel", "gpt-6-luna"), ["none", "low"]),
              (("pi", "lokal-beispiel", "qwen3:8b"), ["off", "low"])],
             ["low", "low", None])
fall_effort("gueltig-effort-vorgabe-ausserhalb", "Vorgabe medium außerhalb von erlaubt: die Datei ist gültig, der Start nicht",
             eff([{"harness": "copilot", "erlaubt": ["none", "low"], "vorgabe": "medium"}]), None,
             [(("copilot", "cloud-beispiel", "auto"), ["none", "low"])], ["medium"])
fall_effort("effort-vorgabe-typ", "Vorgabe als Zahl", eff([{"harness": "copilot", "erlaubt": ["low"], "vorgabe": 1}]),
             "einst.typ_falsch")
fall_effort("effort-vorgabe-wert-fremd", "Vorgabe none gibt es bei copilot, nicht bei pi",
             eff([{"harness": "pi", "erlaubt": ["low"], "vorgabe": "none"}]), "einst.effort_wert")
fall_effort("effort-vorgabe-wert-gross", "Vorgabe groß geschrieben",
             eff([{"harness": "copilot", "erlaubt": ["low"], "vorgabe": "Low"}]), "einst.effort_wert")


# Fassung 3 (Nachtrag 03.12.2026, Entscheide des Orchestrators E2 und E3; Feld herabstufen, Entscheid vom 04.12.2026): Fassung 2
# plus das optionale Feld leseklassen, der Admin-Schalter ziel_oeffentlich an einer lokalen Route und das Feld herabstufen
# (Abschnitt „Fassung 3“); seit dem 10.12.2026 dazu der Admin-Schalter protokoll_pfad_voll an jeder Route. Die Fälle standen bis zum Bau in faelle-ausstehend/ und erwartet-ausstehend/; seit dem Bau stehen sie in
# faelle/ und erwartet/. Der Fall fassung-3 ist entfallen (ersetzt durch fassung-4 und fassung-3-form-1).
PSEUDONYM_E = re.compile(r"^ps_[0-9a-f]{32}$")
PS_A = "ps_" + "0123456789abcdef" * 2
PS_B = "ps_" + "fedcba9876543210" * 2
NAMENSZIEL = "https://gateway.firma.example:8443/v1"


def f3(aendern=lambda o: None):
    """Fassung 3, abgeleitet aus f2: dieselbe Datei mit fassung 3."""
    def zu_f3(o):
        o["fassung"] = 3
        aendern(o)
    return f2(zu_f3)


def lk(*eintraege, fassung=3):
    """Datei mit dem Feld leseklassen; ein Tupel (ebene, wer, klasse) wird ein Eintrag, alles andere steht wörtlich."""
    liste = [{"ebene": e[0], "wer": e[1], "klasse": e[2]} if isinstance(e, tuple) else e for e in eintraege]
    return (f3 if fassung == 3 else f2)(lambda o: o.update(leseklassen=liste)) if fassung in (2, 3) else \
        mit(lambda o: o.update(leseklassen=liste))


def oeffentlich(wert, route=1, ziel_wert=NAMENSZIEL, fassung=3):
    """Datei mit ziel_oeffentlich an einer Route; die lokale Route bekommt dazu ein Ziel mit Namen."""
    def setzen(o):
        o["routen"][1]["ziel"] = ziel_wert
        o["routen"][route]["ziel_oeffentlich"] = wert
    return (f3 if fassung == 3 else f2)(setzen)


def pfad_voll(wert, route=1, fassung=3):
    """Datei mit protokoll_pfad_voll an einer Route; fassung 1 nimmt die Form der Fassung 1 (mit)."""
    def setzen(o):
        o["routen"][route]["protokoll_pfad_voll"] = wert
    if fassung == 1:
        return mit(setzen)
    return (f3 if fassung == 3 else f2)(setzen)


def rg(rollen=None, gruppen=None, fassung=3, **mehr):
    """Datei mit den Feldern rollen und gruppen (Nachtrag 16.12.2026); ein Wert None lässt das Feld weg, alles andere steht
    wörtlich. fassung 1 nimmt die Form der Fassung 1."""
    def setzen(o):
        if rollen is not None:
            o["rollen"] = rollen
        if gruppen is not None:
            o["gruppen"] = gruppen
        o.update(mehr)
    if fassung == 1:
        return mit(setzen)
    return (f3 if fassung == 3 else f2)(setzen)


def ps(i):
    """Das Pseudonym Nummer i (erfunden, nur zur Prüfung der Form)."""
    return "ps_%032x" % i


def grp(schluessel, *mitglieder):
    return {"schluessel": schluessel, "mitglieder": list(mitglieder)}


def fassung3_code(datei):
    """Referenz der Stufen für leseklassen, ziel_oeffentlich, protokoll_pfad_voll, rollen und gruppen; die übrige Datei ist in
    diesen Fällen gültig."""
    fz = datei.get("fassung")
    drei = type(fz) in (int, float) and not isinstance(fz, bool) and fz == 3
    routen = datei["routen"]
    if "gate" in datei:
        return "einst.schluessel_unbekannt"                                            # Stufe 3, Block gate: in keiner Fassung
    if "kosten" in datei:
        return "einst.schluessel_unbekannt"                                            # Stufe 3, Preis und Kostenauswertung: in keiner Fassung
    if "modellklassen" in datei:
        return "einst.schluessel_unbekannt"                                            # Stufe 3, Datenklassen je Modell: in keiner Fassung
    if "modellfreigabe" in datei or any("modellfreigabe" in r for r in routen):
        return "einst.schluessel_unbekannt"                                            # Stufe 3, Freigabe je Modell: in keiner Fassung
    if not drei and ("leseklassen" in datei or "rollen" in datei or "gruppen" in datei
                     or any("ziel_oeffentlich" in r or "protokoll_pfad_voll" in r for r in routen)):
        return "einst.schluessel_unbekannt"                                            # Stufe 3
    grs = datei.get("gruppen", [])
    if isinstance(grs, list) and any(isinstance(g, dict) and set(g) - {"schluessel", "mitglieder"} for g in grs):
        return "einst.schluessel_unbekannt"                                            # Stufe 3, Eintrag von gruppen
    lks = datei.get("leseklassen", [])
    hs = datei.get("herabstufen")
    if not drei and "herabstufen" in datei:
        return "einst.schluessel_unbekannt"                                            # Stufe 3
    if isinstance(hs, dict) and set(hs) - {"an"}:
        return "einst.schluessel_unbekannt"                                            # Stufe 3
    gr = datei.get("geteilte_raeume")
    if not drei and "geteilte_raeume" in datei:
        return "einst.schluessel_unbekannt"                                            # Stufe 3
    if isinstance(gr, dict) and set(gr) - {"an"}:
        return "einst.schluessel_unbekannt"                                            # Stufe 3, geteilte_raeume
    if isinstance(lks, list) and any(isinstance(e, dict) and set(e) - {"ebene", "wer", "klasse"} for e in lks):
        return "einst.schluessel_unbekannt"                                            # Stufe 3
    if isinstance(lks, list) and any(isinstance(e, dict) and {"ebene", "wer", "klasse"} - set(e) for e in lks):
        return "einst.schluessel_fehlt"                                                # Stufe 5
    if isinstance(hs, dict) and "an" not in hs:
        return "einst.schluessel_fehlt"                                                # Stufe 5
    if isinstance(gr, dict) and "an" not in gr:
        return "einst.schluessel_fehlt"                                                # Stufe 5, geteilte_raeume
    if isinstance(grs, list) and any(isinstance(g, dict) and {"schluessel", "mitglieder"} - set(g) for g in grs):
        return "einst.schluessel_fehlt"                                                # Stufe 5, Eintrag von gruppen
    if drei and any("netzziele" not in r for r in routen):
        return "einst.schluessel_fehlt"                                                # Stufe 5, Form der Fassung 2
    if type(fz) is not int:
        return "einst.typ_falsch"                                                      # Stufe 6 (3.0)
    if not isinstance(lks, list) or any(not isinstance(e, dict) or not all(isinstance(v, str) for v in e.values())
                                        for e in lks):
        return "einst.typ_falsch"                                                      # Stufe 6 (auch null)
    if any("ziel_oeffentlich" in r and not isinstance(r["ziel_oeffentlich"], bool) for r in routen):
        return "einst.typ_falsch"                                                      # Stufe 6
    if any("protokoll_pfad_voll" in r and not isinstance(r["protokoll_pfad_voll"], bool) for r in routen):
        return "einst.typ_falsch"                                                      # Stufe 6, keine eigene Stufe
    if "herabstufen" in datei and (not isinstance(hs, dict) or not isinstance(hs["an"], bool)):
        return "einst.typ_falsch"                                                      # Stufe 6 (auch null)
    if "geteilte_raeume" in datei and (not isinstance(gr, dict) or not isinstance(gr["an"], bool)):
        return "einst.typ_falsch"                                                      # Stufe 6 (auch null), geteilte_raeume
    rls = datei.get("rollen", {})
    if not isinstance(rls, dict) or any(not isinstance(v, list) or any(not isinstance(w, str) for w in v)
                                        for v in rls.values()):
        return "einst.typ_falsch"                                                      # Stufe 6, rollen (auch null)
    if not isinstance(grs, list) or any(not isinstance(g, dict) or not isinstance(g["schluessel"], str)
                                        or not isinstance(g["mitglieder"], list)
                                        or any(not isinstance(m, str) for m in g["mitglieder"]) for g in grs):
        return "einst.typ_falsch"                                                      # Stufe 6, gruppen (auch null)
    if fz not in (1, 2, 3):
        return "einst.fassung_unbekannt"                                               # Stufe 7
    if len(lks) > 1024:
        return "einst.anzahl"                                                          # Stufe 8
    if "rollen" in datei and (not 1 <= len(rls) <= 1024 or any(not 1 <= len(v) <= 2 for v in rls.values())):
        return "einst.anzahl"                                                          # Stufe 8, rollen
    if len(grs) > 256 or any(len(g["mitglieder"]) > 4096 for g in grs):
        return "einst.anzahl"                                                          # Stufe 8, gruppen
    if any(not KENNUNG_E.match(e["wer"]) or not KENNUNG_E.match(e["klasse"]) for e in lks):
        return "einst.kennung_form"                                                    # Stufe 9
    if any(not KENNUNG_E.match(g["schluessel"]) for g in grs):
        return "einst.kennung_form"                                                    # Stufe 9, Schlüssel einer Gruppe
    paare = [(e["ebene"], e["wer"]) for e in lks]
    if len(paare) != len(set(paare)):
        return "einst.kennung_doppelt"                                                 # Stufe 10
    schluessel = [g["schluessel"] for g in grs]
    if len(schluessel) != len(set(schluessel)) or any(len(v) != len(set(v)) for v in rls.values()):
        return "einst.kennung_doppelt"                                                 # Stufe 10, Gruppen und Rollen
    if any(e["klasse"] not in datei["klassen"] for e in lks):
        return "einst.klasse_unbekannt"                                                # Stufe 12
    if any(e["ebene"] not in ("nutzer", "gruppe") for e in lks):
        return "einst.leseklasse_ebene"                                                # Stufe 38
    if any(e["ebene"] == "nutzer" and not PSEUDONYM_E.match(e["wer"]) for e in lks):
        return "einst.leseklasse_pseudonym"                                            # Stufe 39
    for r in routen:
        if r.get("ziel_oeffentlich") is True:
            host = r.get("ziel", "").split("://", 1)[-1].split(":", 1)[0]
            if r["art"] != "lokal" or re.fullmatch(r"[0-9.]+", host):
                return "einst.oeffentlich_ohne_name"                                   # Stufe 40
    mitglieder = [m for g in grs for m in g["mitglieder"]]
    if any(not PSEUDONYM_E.match(k) for k in rls) or any(not PSEUDONYM_E.match(m) for m in mitglieder):
        return "einst.pseudonym_form"                                                  # Stufe 42
    if any(w not in ("admin", "einsicht") for v in rls.values() for w in v):
        return "einst.rolle_unbekannt"                                                 # Stufe 43
    if rls and not any("admin" in v for v in rls.values()):
        return "einst.admin_fehlt"                                                     # Stufe 44
    if len(mitglieder) != len(set(mitglieder)):
        return "einst.mitglied_doppelt"                                                # Stufe 45
    return None


def knapp(obj):
    """Die Datei ohne Leerzeichen; die Referenz prüft sie wie ein Objekt (Tupel aus Text und Objekt)."""
    return (json.dumps(obj, ensure_ascii=False, separators=(",", ":")), obj)


def fall3(name, beschreibung, inhalt, soll):
    if isinstance(inhalt, tuple):
        inhalt, obj = inhalt
        if fassung3_code(obj) != soll:
            raise SystemExit(f"FEHLER {name}: Referenz {fassung3_code(obj)!r}, Tabelle {soll!r}")
        if len(inhalt.encode("utf-8")) > 65536:
            raise SystemExit(f"FEHLER {name}: {len(inhalt.encode('utf-8'))} Byte, über der Grenze von Stufe 1")
    if not isinstance(inhalt, str) and fassung3_code(inhalt) != soll:
        raise SystemExit(f"FEHLER {name}: Referenz {fassung3_code(inhalt)!r}, Tabelle {soll!r}")
    eintrag = {"beschreibung": beschreibung, "text": inhalt if isinstance(inhalt, str) else text(inhalt)}
    FAELLE.append((name, eintrag, {"gueltig": True} if soll is None else {"gueltig": False, "code": soll}))


# Gültig
fall3("gueltig-fassung-3", "Fassung 3 ohne leseklassen: dieselbe Wirkung wie Fassung 2, niemand liest (datentor P2)", f3(), None)
fall3("gueltig-fassung-3-voll", "Fassung 3 mit mcp, harness, effort, leseklassen und ziel_oeffentlich",
      f3(lambda o: (o.update(mcp={"such-mcp": {"lesen": ["brain_suche"], "schreiben": []}},
                             harness={"copilot": {"werkzeuge_ohne_rueckfrage": ["shell"]}},
                             effort={"grenzen": [{"harness": "pi", "erlaubt": ["off", "low"]}]},
                             leseklassen=[{"ebene": "gruppe", "wer": "g-a", "klasse": "intern"}]),
                    o["routen"][1].update(ziel=NAMENSZIEL, ziel_oeffentlich=True))), None)
fall3("gueltig-leseklassen", "eine Person mit Pseudonym und eine Gruppe",
      lk(("nutzer", PS_A, "kundendaten"), ("gruppe", "g-a", "oeffentlich")), None)
fall3("gueltig-leseklassen-leer", "leere Liste: niemand hat eine Leseklasse", lk(), None)
fall3("gueltig-leseklassen-gleicher-wer", "derselbe Schlüssel als Nutzer und als Gruppe ist kein Doppel (getrennte Ebenen)",
      lk(("gruppe", PS_A, "intern"), ("nutzer", PS_A, "oeffentlich")), None)
fall3("gueltig-leseklassen-1024", "genau 1024 Einträge, ohne Leerzeichen geschrieben (sonst greift vorher Stufe 1)",
      knapp(lk(*[("gruppe", f"g-{i}", "intern") for i in range(1024)])), None)
fall3("gueltig-ziel-oeffentlich", "lokale Route mit Namen im Ziel, Admin-Schalter an", oeffentlich(True), None)
fall3("gueltig-ziel-oeffentlich-aus", "Schalter aus an einer Cloud-Route ändert nichts", oeffentlich(False, route=0), None)
fall3("gueltig-ziel-oeffentlich-aus-ipv4", "Schalter aus an einer lokalen Route mit IPv4-Ziel",
      oeffentlich(False, ziel_wert="http://127.0.0.1:11434/v1"), None)

# Fassung
fall3("fassung-4", "fassung 4 ist unbekannt, Datei in der Form der Fassung 1 (ersetzt den Fall fassung-3)",
      mit(lambda o: o.update(fassung=4)), "einst.fassung_unbekannt")
fall3("fassung-3-form-1", "fassung 3 mit der Form der Fassung 1: netzziele fehlt (Stufe 5 mit Bezugsfassung 3)",
      mit(lambda o: o.update(fassung=3)), "einst.schluessel_fehlt")
fall3("fassung-3-bruch", "fassung als 3.0 ist keine Ganzzahl", text(f3()).replace('"fassung": 3', '"fassung": 3.0', 1),
      "einst.typ_falsch")

# Feld in einer älteren Fassung
fall3("leseklassen-in-fassung-2", "leseklassen gibt es erst in Fassung 3", lk(("gruppe", "g-a", "intern"), fassung=2),
      "einst.schluessel_unbekannt")
fall3("leseklassen-in-fassung-1", "leseklassen gibt es erst in Fassung 3", lk(("gruppe", "g-a", "intern"), fassung=1),
      "einst.schluessel_unbekannt")
fall3("ziel-oeffentlich-in-fassung-2", "ziel_oeffentlich gibt es erst in Fassung 3", oeffentlich(True, fassung=2),
      "einst.schluessel_unbekannt")

# leseklassen in den vorhandenen Stufen
fall3("leseklassen-feld-unbekannt", "Eintrag mit Feld kunde", lk({"ebene": "gruppe", "wer": "g-a", "klasse": "intern",
                                                                   "kunde": "k-beispiel"}), "einst.schluessel_unbekannt")
fall3("leseklassen-feld-fehlt", "Eintrag ohne klasse", lk({"ebene": "gruppe", "wer": "g-a"}), "einst.schluessel_fehlt")
fall3("leseklassen-null", "leseklassen null", f3(lambda o: o.update(leseklassen=None)), "einst.typ_falsch")
fall3("leseklassen-objekt", "Karte Konto auf Klasse statt Liste (keine gültige Form, datentor person Abschnitt 10)",
      f3(lambda o: o.update(leseklassen={"g-a": "intern"})), "einst.typ_falsch")
fall3("leseklassen-klasse-null", "klasse null", lk({"ebene": "gruppe", "wer": "g-a", "klasse": None}), "einst.typ_falsch")
fall3("leseklassen-eintrag-text", "ein Eintrag als Text", lk("g-a"), "einst.typ_falsch")
fall3("leseklassen-1025", "1025 Einträge, ohne Leerzeichen geschrieben",
      knapp(lk(*[("gruppe", f"g-{i}", "intern") for i in range(1025)])), "einst.anzahl")
fall3("leseklassen-wer-form", "Gruppe in Großbuchstaben", lk(("gruppe", "G-A", "intern")), "einst.kennung_form")
fall3("leseklassen-pseudonym-gross", "Pseudonym mit Großbuchstaben verletzt schon die Kennung (Stufe 9 vor 39)",
      lk(("nutzer", PS_A.upper(), "intern")), "einst.kennung_form")
fall3("leseklassen-doppelt", "dasselbe Paar zweimal mit anderer Klasse", lk(("gruppe", "g-a", "intern"),
                                                                           ("gruppe", "g-a", "oeffentlich")),
      "einst.kennung_doppelt")
fall3("leseklassen-doppelt-gleich", "dasselbe Paar zweimal mit derselben Klasse", lk(("nutzer", PS_A, "intern"),
                                                                                     ("nutzer", PS_A, "intern")),
      "einst.kennung_doppelt")
fall3("leseklassen-klasse-gross", "Klasse groß geschrieben verletzt schon die Kennung (Stufe 9; byte-genau, D14)", lk(("gruppe", "g-a", "Intern")),
      "einst.kennung_form")
fall3("leseklassen-klasse-fremd", "Klasse, die nicht in klassen steht", lk(("gruppe", "g-a", "geheim")),
      "einst.klasse_unbekannt")
fall3("leseklassen-doppelt-vor-klasse", "Doppel (Stufe 10) geht vor der unbekannten Klasse (Stufe 12)",
      lk(("gruppe", "g-a", "geheim"), ("gruppe", "g-a", "geheim")), "einst.kennung_doppelt")

# neue Stufen 38 bis 40
fall3("leseklassen-ebene", "Ebene firma gibt es in leseklassen nicht", lk(("firma", "g-a", "intern")), "einst.leseklasse_ebene")
fall3("leseklassen-ebene-gross", "Ebene Nutzer groß geschrieben", lk(("Nutzer", PS_A, "intern")), "einst.leseklasse_ebene")
fall3("leseklassen-klasse-vor-ebene", "unbekannte Klasse (Stufe 12) geht vor der Ebene (Stufe 38)",
      lk(("firma", "g-a", "geheim")), "einst.klasse_unbekannt")
fall3("leseklassen-pseudonym", "Nutzer mit Kontoname statt Pseudonym", lk(("nutzer", "konto-a", "intern")),
      "einst.leseklasse_pseudonym")
fall3("leseklassen-pseudonym-kurz", "Pseudonym mit 31 Hexzeichen", lk(("nutzer", PS_A[:-1], "intern")),
      "einst.leseklasse_pseudonym")
fall3("leseklassen-ebene-vor-pseudonym", "Ebene (Stufe 38) geht vor dem Pseudonym (Stufe 39)",
      lk(("nutzer", "konto-a", "intern"), ("firma", "g-a", "intern")), "einst.leseklasse_ebene")
fall3("ziel-oeffentlich-typ", "Schalter als Text", oeffentlich("ja"), "einst.typ_falsch")
fall3("ziel-oeffentlich-null", "Schalter null", oeffentlich(None), "einst.typ_falsch")
fall3("ziel-oeffentlich-cloud", "Schalter an an einer Cloud-Route (kein Ziel)", oeffentlich(True, route=0),
      "einst.oeffentlich_ohne_name")
fall3("ziel-oeffentlich-ipv4", "Schalter an an einer lokalen Route mit IPv4-Ziel",
      oeffentlich(True, ziel_wert="http://127.0.0.1:11434/v1"), "einst.oeffentlich_ohne_name")
fall3("ziel-oeffentlich-privat", "Schalter an an einer lokalen Route mit privater IPv4",
      oeffentlich(True, ziel_wert="https://10.1.2.3:8443/v1"), "einst.oeffentlich_ohne_name")
fall3("pseudonym-vor-oeffentlich", "Pseudonym (Stufe 39) geht vor dem Schalter (Stufe 40)",
      f3(lambda o: (o.update(leseklassen=[{"ebene": "nutzer", "wer": "konto-a", "klasse": "intern"}]),
                    o["routen"][0].update(ziel_oeffentlich=True))), "einst.leseklasse_pseudonym")

# Schalter protokoll_pfad_voll (Nachtrag 10.12.2026, Entscheid des Vertragsinhabers; zu Vertrag 8 OPEN 26): ein Wahrheitswert an
# jeder Route, ohne eigene Stufe
fall3("gueltig-protokoll-pfad-voll-lokal", "Schalter an an der lokalen Route", pfad_voll(True), None)
fall3("gueltig-protokoll-pfad-voll-cloud", "Schalter an an einer Cloud-Route mit Ziel kopf-einsetzen",
      f3(lambda o: o["routen"][0].update(protokoll_pfad_voll=True, netzziele=[
          {"host": "api.cloud.example", "port": 443, "zugriff": "kopf-einsetzen", "schluessel": True,
           "pfade": [{"methode": "POST", "pfad": "/chat/completions"}]}])), None)
fall3("gueltig-protokoll-pfad-voll-ohne-kopf", "Schalter an an einer Cloud-Route ohne Ziel kopf-einsetzen: gültig, ohne eigene "
      "Stufe; die Route startet nie (Vertrag 1, Schritt 7a0)", pfad_voll(True, route=0), None)
fall3("gueltig-protokoll-pfad-voll-aus", "Schalter aus an beiden Routen ändert nichts",
      f3(lambda o: [r.update(protokoll_pfad_voll=False) for r in o["routen"]]), None)
fall3("gueltig-protokoll-pfad-voll-mit-oeffentlich", "beide Schalter der Fassung 3 an derselben lokalen Route",
      f3(lambda o: o["routen"][1].update(ziel=NAMENSZIEL, ziel_oeffentlich=True, protokoll_pfad_voll=True)), None)
fall3("protokoll-pfad-voll-in-fassung-2", "protokoll_pfad_voll gibt es erst in Fassung 3", pfad_voll(True, fassung=2),
      "einst.schluessel_unbekannt")
fall3("protokoll-pfad-voll-aus-in-fassung-2", "auch false ist in Fassung 2 ein unbekannter Schlüssel",
      pfad_voll(False, route=0, fassung=2), "einst.schluessel_unbekannt")
fall3("protokoll-pfad-voll-in-fassung-1", "protokoll_pfad_voll gibt es erst in Fassung 3", pfad_voll(True, fassung=1),
      "einst.schluessel_unbekannt")
fall3("protokoll-pfad-voll-null", "Schalter null", pfad_voll(None), "einst.typ_falsch")
fall3("protokoll-pfad-voll-text", "Schalter als Text", pfad_voll("ja"), "einst.typ_falsch")
fall3("protokoll-pfad-voll-zahl", "Schalter als Zahl 1", pfad_voll(1), "einst.typ_falsch")
fall3("protokoll-pfad-voll-typ-vor-oeffentlich", "Typ des Schalters (Stufe 6) geht vor ziel_oeffentlich an einer Cloud-Route "
      "(Stufe 40)", f3(lambda o: o["routen"][0].update(ziel_oeffentlich=True, protokoll_pfad_voll="ja")), "einst.typ_falsch")

# Feld herabstufen (Entscheid des Orchestrators, 04.12.2026): ein Objekt mit genau dem Schlüssel an
def hs(wert, fassung=3):
    """Datei mit dem Feld herabstufen; der Wert steht wörtlich."""
    return (f3 if fassung == 3 else f2)(lambda o: o.update(herabstufen=wert))


fall3("gueltig-herabstufen-an", "Fassung 3 mit herabstufen an: Die Automatik darf eine Klasse senken", hs({"an": True}), None)
fall3("gueltig-herabstufen-aus", "Fassung 3 mit herabstufen aus: Die Automatik senkt keine Klasse", hs({"an": False}), None)
fall3("herabstufen-fassung-2", "herabstufen gibt es erst in Fassung 3", hs({"an": True}, fassung=2), "einst.schluessel_unbekannt")
fall3("herabstufen-null", "herabstufen null", hs(None), "einst.typ_falsch")
fall3("herabstufen-an-text", "an als Text", hs({"an": "ja"}), "einst.typ_falsch")
fall3("herabstufen-ohne-an", "herabstufen ohne den Schlüssel an", hs({}), "einst.schluessel_fehlt")
fall3("herabstufen-feld-fremd", "herabstufen mit dem Schlüssel arten, den es hier nicht gibt (Teilvertrag Klassen)",
      hs({"an": True, "arten": []}), "einst.schluessel_unbekannt")


# Feld geteilte_raeume (Nachtrag 21.12.2026, F8; Abschnitt „Fassung 3: Feld geteilte_raeume“): ein Objekt mit genau dem Schlüssel an,
# Vorgabe aus wie herabstufen. Die Liste der Zielräume bleibt in der Konfiguration von braind (Vertrag braind, Abschnitt 18.1).
def gr(wert, fassung=3):
    """Datei mit dem Feld geteilte_raeume; der Wert steht wörtlich."""
    return (f3 if fassung == 3 else f2)(lambda o: o.update(geteilte_raeume=wert))


fall3("gueltig-geteilte-raeume-an", "Fassung 3 mit geteilte_raeume an: braind darf in einen geteilten Raum teilen", gr({"an": True}), None)
fall3("gueltig-geteilte-raeume-aus", "Fassung 3 mit geteilte_raeume aus: Teilen in einen geteilten Raum ist abgelehnt",
      gr({"an": False}), None)
fall3("geteilte-raeume-fassung-2", "geteilte_raeume gibt es erst in Fassung 3", gr({"an": True}, fassung=2), "einst.schluessel_unbekannt")
fall3("geteilte-raeume-null", "geteilte_raeume null", gr(None), "einst.typ_falsch")
fall3("geteilte-raeume-an-text", "an als Text", gr({"an": "ja"}), "einst.typ_falsch")
fall3("geteilte-raeume-an-null", "an als null", gr({"an": None}), "einst.typ_falsch")
fall3("geteilte-raeume-ohne-an", "geteilte_raeume ohne den Schlüssel an", gr({}), "einst.schluessel_fehlt")
fall3("geteilte-raeume-feld-fremd", "geteilte_raeume mit einem Schlüssel, den es hier nicht gibt (die Zielräume stehen in braind)",
      gr({"an": True, "zielraeume": []}), "einst.schluessel_unbekannt")


# Felder rollen und gruppen (Nachtrag 16.12.2026; Form wie rollen und gruppen in regelebenen, Abschnitt 3.1). Der Lader von regelebenen ist
# der einzige Schreiber; diese Fälle prüfen nur die Form. Fehlt ein Feld, gibt es niemanden mit Rolle und keine Gruppe (fail closed).
fall3("gueltig-rollen-admin", "ein Admin", rg({PS_A: ["admin"]}), None)
fall3("gueltig-rollen-zwei-rollen", "ein Admin mit beiden Rollen, eine Person mit Einsicht",
      rg({PS_A: ["admin", "einsicht"], PS_B: ["einsicht"]}), None)
fall3("gueltig-rollen-einsicht-zuerst", "die Rolle einsicht vor admin in einer Liste", rg({PS_A: ["einsicht", "admin"]}), None)
fall3("gueltig-rollen-1024", "1024 Personen, ohne Leerzeichen geschrieben",
      knapp(rg({ps(i): ["admin"] for i in range(1024)})), None)
fall3("gueltig-gruppen-leer", "gruppen ohne Eintrag", rg(gruppen=[]), None)
fall3("gueltig-gruppen", "zwei Gruppen mit Mitgliedern", rg(gruppen=[grp("g-a", PS_A, PS_B), grp("g-b", ps(3))]), None)
fall3("gueltig-gruppe-ohne-mitglieder", "eine Gruppe ohne Mitglieder", rg(gruppen=[grp("g-a")]), None)
fall3("gueltig-gruppen-256", "256 Gruppen, ohne Leerzeichen geschrieben", knapp(rg(gruppen=[grp(f"g-{i}") for i in range(256)])), None)
fall3("gueltig-gruppe-1500-mitglieder", "eine Gruppe mit 1500 Mitgliedern, ohne Leerzeichen geschrieben (die Grenze der Datei liegt "
      "vor der Grenze von 4096)", knapp(rg(gruppen=[grp("g-a", *[ps(i) for i in range(1500)])])), None)
fall3("gueltig-rollen-und-gruppen", "beide Felder und eine Leseklasse für die Gruppe",
      rg({PS_A: ["admin"], PS_B: ["einsicht"]}, [grp("g-a", PS_B)],
         leseklassen=[{"ebene": "gruppe", "wer": "g-a", "klasse": "intern"}]), None)
fall3("gueltig-gruppe-mitglied-ohne-rolle", "ein Mitglied ohne Eintrag in rollen",
      rg({PS_A: ["admin"]}, [grp("g-a", PS_B)]), None)
fall3("gueltig-gruppe-schluessel-wie-klasse", "Gruppe mit dem Schlüssel einer Klasse: die Namensräume sind getrennt",
      rg(gruppen=[grp("intern", PS_A)]), None)

# Stufe 3: in Fassung 1 und 2 gibt es die Felder nicht; ein fremder Schlüssel im Eintrag einer Gruppe
fall3("rollen-in-fassung-2", "rollen gibt es erst in Fassung 3", rg({PS_A: ["admin"]}, fassung=2), "einst.schluessel_unbekannt")
fall3("rollen-in-fassung-1", "rollen gibt es erst in Fassung 3", rg({PS_A: ["admin"]}, fassung=1), "einst.schluessel_unbekannt")
fall3("gruppen-in-fassung-2", "gruppen gibt es erst in Fassung 3", rg(gruppen=[], fassung=2), "einst.schluessel_unbekannt")
fall3("gruppen-in-fassung-1", "gruppen gibt es erst in Fassung 3", rg(gruppen=[], fassung=1), "einst.schluessel_unbekannt")
fall3("gruppen-eintrag-feld-fremd", "eine Gruppe mit dem Schlüssel name",
      rg(gruppen=[{"schluessel": "g-a", "mitglieder": [], "name": "A"}]), "einst.schluessel_unbekannt")
# Stufe 5
fall3("gruppen-ohne-schluessel", "eine Gruppe ohne schluessel", rg(gruppen=[{"mitglieder": []}]), "einst.schluessel_fehlt")
fall3("gruppen-ohne-mitglieder", "eine Gruppe ohne mitglieder", rg(gruppen=[{"schluessel": "g-a"}]), "einst.schluessel_fehlt")
# Stufe 6
fall3("rollen-null", "rollen null", f3(lambda o: o.update(rollen=None)), "einst.typ_falsch")
fall3("rollen-liste", "rollen als Liste", rg([{"ps": PS_A, "rolle": "admin"}]), "einst.typ_falsch")
fall3("rollen-wert-text", "die Rollen einer Person als Text statt als Liste", rg({PS_A: "admin"}), "einst.typ_falsch")
fall3("rollen-rolle-zahl", "eine Rolle als Zahl", rg({PS_A: ["admin", 1]}), "einst.typ_falsch")
fall3("rollen-rolle-null", "eine Rolle null", rg({PS_A: [None]}), "einst.typ_falsch")
fall3("gruppen-null", "gruppen null", f3(lambda o: o.update(gruppen=None)), "einst.typ_falsch")
fall3("gruppen-objekt", "gruppen als Objekt", rg(gruppen={"g-a": []}), "einst.typ_falsch")
fall3("gruppen-eintrag-text", "eine Gruppe als Text", rg(gruppen=["g-a"]), "einst.typ_falsch")
fall3("gruppen-schluessel-zahl", "der Schlüssel einer Gruppe als Zahl", rg(gruppen=[{"schluessel": 1, "mitglieder": []}]),
      "einst.typ_falsch")
fall3("gruppen-mitglieder-null", "mitglieder null", rg(gruppen=[{"schluessel": "g-a", "mitglieder": None}]), "einst.typ_falsch")
fall3("gruppen-mitglieder-text", "mitglieder als Text", rg(gruppen=[{"schluessel": "g-a", "mitglieder": PS_A}]), "einst.typ_falsch")
fall3("gruppen-mitglied-zahl", "ein Mitglied als Zahl", rg(gruppen=[grp("g-a", 1)]), "einst.typ_falsch")
fall3("rollen-typ-vor-anzahl", "falscher Typ (Stufe 6) geht vor der Anzahl (Stufe 8): zwei Rollen, eine davon eine Zahl, plus "
      "eine leere Liste", rg({PS_A: ["admin", 1], PS_B: []}), "einst.typ_falsch")
# Stufe 8
fall3("rollen-leer", "rollen ohne Person", rg({}), "einst.anzahl")
fall3("rollen-1025", "1025 Personen, ohne Leerzeichen geschrieben", knapp(rg({ps(i): ["admin"] for i in range(1025)})), "einst.anzahl")
fall3("rollen-liste-leer", "eine Person ohne Rolle", rg({PS_A: ["admin"], PS_B: []}), "einst.anzahl")
fall3("rollen-drei-rollen", "drei Rollen bei einer Person (auch mit Doppel: Stufe 8 geht vor 10)",
      rg({PS_A: ["admin", "einsicht", "admin"]}), "einst.anzahl")
fall3("gruppen-257", "257 Gruppen, ohne Leerzeichen geschrieben", knapp(rg(gruppen=[grp(f"g-{i}") for i in range(257)])),
      "einst.anzahl")
# Stufe 9
fall3("gruppen-schluessel-gross", "Schlüssel einer Gruppe in Großbuchstaben", rg(gruppen=[grp("G-A")]), "einst.kennung_form")
fall3("gruppen-schluessel-leer", "Schlüssel einer Gruppe leer", rg(gruppen=[grp("")]), "einst.kennung_form")
# Stufe 10
fall3("gruppen-schluessel-doppelt", "derselbe Schlüssel zweimal, mit verschiedenen Mitgliedern",
      rg(gruppen=[grp("g-a", PS_A), grp("g-a", PS_B)]), "einst.kennung_doppelt")
fall3("rollen-rolle-doppelt", "dieselbe Rolle zweimal in einer Liste", rg({PS_A: ["admin", "admin"]}), "einst.kennung_doppelt")
fall3("rollen-rolle-doppelt-vor-unbekannt", "Doppel (Stufe 10) geht vor der unbekannten Rolle (Stufe 43)",
      rg({PS_A: ["boss", "boss"]}), "einst.kennung_doppelt")
# Stufen 42 bis 45
fall3("rollen-pseudonym-konto", "Kontoname statt Pseudonym als Schlüssel", rg({"konto-a": ["admin"]}), "einst.pseudonym_form")
fall3("rollen-pseudonym-gross", "Pseudonym mit Großbuchstaben", rg({PS_A.upper(): ["admin"]}), "einst.pseudonym_form")
fall3("rollen-pseudonym-kurz", "Pseudonym mit 31 Hexzeichen", rg({PS_A[:-1]: ["admin"]}), "einst.pseudonym_form")
fall3("gruppen-mitglied-konto", "Kontoname statt Pseudonym als Mitglied", rg(gruppen=[grp("g-a", "konto-a")]), "einst.pseudonym_form")
fall3("gruppen-mitglied-kurz", "Mitglied mit 31 Hexzeichen", rg(gruppen=[grp("g-a", PS_A[:-1])]), "einst.pseudonym_form")
fall3("rollen-rolle-unbekannt", "Rolle boss", rg({PS_A: ["boss"]}), "einst.rolle_unbekannt")
fall3("rollen-rolle-gross", "Rolle Admin groß geschrieben (byte-genau)", rg({PS_A: ["Admin"]}), "einst.rolle_unbekannt")
fall3("rollen-rolle-leer", "Rolle als leerer Text", rg({PS_A: ["admin", ""]}), "einst.rolle_unbekannt")
fall3("rollen-ohne-admin", "nur Einsicht, kein Admin", rg({PS_A: ["einsicht"], PS_B: ["einsicht"]}), "einst.admin_fehlt")
fall3("gruppen-mitglied-zwei-gruppen", "dasselbe Pseudonym in zwei Gruppen", rg(gruppen=[grp("g-a", PS_A), grp("g-b", PS_A)]),
      "einst.mitglied_doppelt")
fall3("gruppen-mitglied-zweimal", "dasselbe Pseudonym zweimal in einer Gruppe", rg(gruppen=[grp("g-a", PS_A, PS_A)]),
      "einst.mitglied_doppelt")
# Reihenfolge der neuen Stufen
fall3("rollen-pseudonym-vor-rolle", "Pseudonym (Stufe 42) geht vor der Rolle (Stufe 43)", rg({"konto-a": ["boss"]}),
      "einst.pseudonym_form")
fall3("rollen-rolle-vor-admin", "unbekannte Rolle (Stufe 43) geht vor dem fehlenden Admin (Stufe 44)", rg({PS_A: ["boss"]}),
      "einst.rolle_unbekannt")
fall3("rollen-admin-vor-mitglied", "fehlender Admin (Stufe 44) geht vor dem Doppel eines Mitglieds (Stufe 45)",
      rg({PS_A: ["einsicht"]}, [grp("g-a", PS_A), grp("g-b", PS_A)]), "einst.admin_fehlt")
fall3("gruppen-pseudonym-vor-mitglied-doppel", "Pseudonym (Stufe 42) geht vor dem Doppel (Stufe 45)",
      rg(gruppen=[grp("g-a", "konto-a", "konto-a")]), "einst.pseudonym_form")
fall3("rollen-typ-vor-pseudonym", "Typ (Stufe 6) geht vor dem Pseudonym (Stufe 42)", rg({"konto-a": "admin"}), "einst.typ_falsch")
fall3("leseklasse-pseudonym-vor-rollen", "Pseudonym der Leseklasse (Stufe 39) geht vor dem der Rollen (Stufe 42)",
      rg({"konto-a": ["admin"]}, leseklassen=[{"ebene": "nutzer", "wer": "konto-b", "klasse": "intern"}]),
      "einst.leseklasse_pseudonym")
fall3("oeffentlich-vor-rollen", "Schalter ziel_oeffentlich an einer Cloud-Route (Stufe 40) geht vor dem Pseudonym der Rollen (Stufe 42)",
      f3(lambda o: (o.update(rollen={"konto-a": ["admin"]}), o["routen"][0].update(ziel_oeffentlich=True))),
      "einst.oeffentlich_ohne_name")
fall3("klasse-vor-admin", "unbekannte Klasse einer Leseklasse (Stufe 12) geht vor dem fehlenden Admin (Stufe 44)",
      rg({PS_A: ["einsicht"]}, leseklassen=[{"ebene": "gruppe", "wer": "g-a", "klasse": "geheim"}]), "einst.klasse_unbekannt")


# Block gate (Nachtrag 04.12.2026, Entscheid des Orchestrators E1 zu G7): kein Feld in der Einstellungsdatei; die Regeldatei des Gate
# kommt aus regelebenen (README dort, Abschnitt 15.15). gate auf oberster Ebene bleibt ein unbekannter Schlüssel, in jeder Fassung.
_GATE = {"fassung": 1, "sperrliste": [], "mcp": []}
fall3("gate-in-fassung-3", "gate auf oberster Ebene einer Datei der Fassung 3: es gibt kein Feld gate (Abschnitt „Block gate“)",
      f3(lambda o: o.update(gate=dict(_GATE))), "einst.schluessel_unbekannt")
fall3("gate-in-fassung-2", "gate auf oberster Ebene einer Datei der Fassung 2: es gibt kein Feld gate (Abschnitt „Block gate“)",
      f2(lambda o: o.update(gate=dict(_GATE))), "einst.schluessel_unbekannt")

# Kostenauswertung und Budgets (A86): kein Feld in der Einstellungsdatei; der Auswertungsbefehl
# liest die Schlüssel kosten.* aus regelebenen (README dort, Abschnitt 15.18). kosten auf oberster Ebene bleibt ein unbekannter
# Schlüssel, in jeder Fassung.
_KOSTEN = {"auswertung": True, "budgets": [{"projekt": "p-eins", "grenze": 1}], "kunden": {"p-eins": "k-beispiel"}}
fall3("auswertung-in-fassung-3", "kosten auf oberster Ebene einer Datei der Fassung 3: es gibt kein Feld kosten (Abschnitt "
      "„Kostenauswertung und Budgets“)", f3(lambda o: o.update(kosten=dict(_KOSTEN))), "einst.schluessel_unbekannt")
fall3("auswertung-in-fassung-2", "kosten auf oberster Ebene einer Datei der Fassung 2: es gibt kein Feld kosten (Abschnitt "
      "„Kostenauswertung und Budgets“)", f2(lambda o: o.update(kosten=dict(_KOSTEN))), "einst.schluessel_unbekannt")

# Betreiberpflichten (Auftrag des Orchestrators, 04.12.2026; A77, A78, A94; Abschnitt „Betreiberpflichten“): kein Feld in der
# Einstellungsdatei. Die Optionen und die Pflegefelder sind Schlüssel von regelebenen; Pflichtendatei und Inventar sind Ausgaben des
# Laders dort (README von regelebenen, Abschnitt 15.19). Die Fälle standen bis zum Bau in faelle-ausstehend/ und erwartet-ausstehend/;
# seit dem Bau stehen sie in faelle/ und erwartet/.
# Sie halten die Grenze fest: kein Schlüssel der Pflichten in der Datei, in keiner Fassung; die Datei des Falls A94 ist gültig.
AUSSTEHEND = []  # seit dem Bau der Betreiberpflichten leer


def fall_aus(name, beschreibung, inhalt, code=None):
    fall(name, beschreibung, inhalt, code)


def inventar_a94(o):
    """Ausgangslage von A94: 2 Routen, 2 Modelle (an jeder Route eines), 1 Harness (copilot), 1 MCP-Server (tickets)."""
    o["routen"][0]["modell"] = "gpt-6-luna"
    o["harness"] = {"copilot": {"werkzeuge_ohne_rueckfrage": []}}
    o["mcp"] = {"tickets": {"lesen": ["get"], "schreiben": ["update"]}}


INVENTAR_A94 = f2(inventar_a94)
fall_aus("gueltig-inventar-a94", "Ausgangslage von A94 (Fassung 2): 2 Routen, 2 Modelle, 1 Harness, 1 MCP-Server, ohne Pflegefeld; "
         "regelebenen baut daraus das Inventar (Fall inventar-a94-teils-gepflegt dort)", INVENTAR_A94)
_PFLICHTEN = {"fassung": 1, "entwurfsmarkierung": False, "ki_kennzeichnung": []}
fall_aus("pflichten-in-fassung-3", "pflichten auf oberster Ebene einer Datei der Fassung 3: die Pflichtendatei ist eine Ausgabe des "
         "Laders, kein Feld (Abschnitt „Betreiberpflichten“)", f3(lambda o: o.update(pflichten=dict(_PFLICHTEN))),
         "einst.schluessel_unbekannt")
fall_aus("pflichten-in-fassung-2", "pflichten auf oberster Ebene einer Datei der Fassung 2",
         f2(lambda o: o.update(pflichten=dict(_PFLICHTEN))), "einst.schluessel_unbekannt")
fall_aus("inventar-in-fassung-3", "inventar auf oberster Ebene einer Datei der Fassung 3: das Inventar ist eine Ausgabe des Laders",
         f3(lambda o: o.update(inventar={"fassung": 1, "eintraege": []})), "einst.schluessel_unbekannt")
fall_aus("optionen-in-fassung-3", "ein Block optionen mit ki_kennzeichnung, entwurfsmarkierung und inventar: die Optionen stehen nur "
         "in den Ebenen", f3(lambda o: o.update(optionen={"ki_kennzeichnung": {}, "entwurfsmarkierung": True, "inventar": True})),
         "einst.schluessel_unbekannt")
fall_aus("kunde-mit-kennzeichnung", "Pflichttext und Orte an einem Kunden: sie stehen im Schlüssel optionen.ki_kennzeichnung der Ebene "
         "firma, nicht in der Datei",
         f3(lambda o: o["kunden"][0].update(ki_kennzeichnung={"an": True, "text": "Wurde unter Verwendung von KI erstellt.",
                                                              "orte": ["doku"]})), "einst.schluessel_unbekannt")
fall_aus("route-mit-zweck", "Pflegefeld zweck an einer Route: die Pflegefelder stehen im Schlüssel inventar.pflege",
         f2(lambda o: (inventar_a94(o), o["routen"][0].update(zweck="Copilot fuer interne Arbeit"))), "einst.schluessel_unbekannt")
fall_aus("mcp-mit-verantwortlich", "Pflegefeld verantwortlich an einem MCP-Server",
         f2(lambda o: (inventar_a94(o), o["mcp"]["tickets"].update(verantwortlich="it-betrieb"))), "einst.schluessel_unbekannt")
fall_aus("harness-mit-status", "Pflegefeld status am Eintrag copilot des Blocks harness",
         f2(lambda o: (inventar_a94(o), o["harness"]["copilot"].update(status="aktiv"))), "einst.schluessel_unbekannt")

# Preis je Route (A85; Auftrag des Orchestrators, 04.12.2026; abgestimmt mit dem Vertrag modellweg): kein Feld in der Einstellungsdatei; der Preis ist
# eine Ausgabe des Laders von regelebenen (README dort, Abschnitt 15.16). kosten auf oberster Ebene bleibt ein unbekannter Schlüssel.
fall3("kosten-in-fassung-3", "kosten auf oberster Ebene einer Datei der Fassung 3: es gibt kein Feld kosten (Abschnitt „Preis je "
      "Route“)", f3(lambda o: o.update(kosten={"waehrung": "EUR", "einheit": 9, "routen": {}})), "einst.schluessel_unbekannt")


# Datenklassen je Anbieter und Modell (A194; Entscheid zu A194, 04.12.2026): kein Feld in der Einstellungsdatei; die Auswahl je Anbieter
# und Modell ist der Schlüssel modellklassen von regelebenen (README dort, Abschnitt 15.20). modellklassen auf oberster Ebene bleibt ein
# unbekannter Schlüssel, in jeder Fassung.
_MK = [{"anbieter": "anb-a", "modell": "modell-a", "klassen": ["oeffentlich"]}]
fall3("modellklassen-in-fassung-3", "modellklassen auf oberster Ebene einer Datei der Fassung 3: es gibt kein Feld modellklassen "
      "(Abschnitt „Datenklassen je Anbieter und Modell“)", f3(lambda o: o.update(modellklassen=list(_MK))), "einst.schluessel_unbekannt")
fall3("modellklassen-in-fassung-2", "modellklassen auf oberster Ebene einer Datei der Fassung 2: es gibt kein Feld modellklassen "
      "(Abschnitt „Datenklassen je Anbieter und Modell“)", f2(lambda o: o.update(modellklassen=list(_MK))), "einst.schluessel_unbekannt")

# Freigabe der Modelle je Anbieter und Modell (A196; Entscheid des Orchestrators, 18.12.2026): kein Feld in der Einstellungsdatei; die
# Freigabe ist der Schlüssel modellfreigabe von regelebenen (README dort, Abschnitt 15.25). modellfreigabe auf oberster Ebene bleibt ein
# unbekannter Schlüssel, in jeder Fassung (fail closed wie jeder fremde Schlüssel).
_MF = [{"anbieter": "wb-lokal", "modell": "qwen3:8b", "freigegeben": True}]
fall3("modellfreigabe-in-fassung-3", "modellfreigabe auf oberster Ebene einer Datei der Fassung 3: es gibt kein Feld modellfreigabe "
      "(Abschnitt „Freigabe der Modelle je Anbieter und Modell“)", f3(lambda o: o.update(modellfreigabe=list(_MF))),
      "einst.schluessel_unbekannt")
fall3("modellfreigabe-in-fassung-2", "modellfreigabe auf oberster Ebene einer Datei der Fassung 2, etwa im Erststart-Profil: es gibt kein "
      "Feld modellfreigabe (Abschnitt „Freigabe der Modelle je Anbieter und Modell“)", f2(lambda o: o.update(modellfreigabe=list(_MF))),
      "einst.schluessel_unbekannt")
fall3("modellfreigabe-in-fassung-1", "modellfreigabe auf oberster Ebene einer Datei der Fassung 1: es gibt kein Feld modellfreigabe "
      "(Abschnitt „Freigabe der Modelle je Anbieter und Modell“)", mit(lambda o: o.update(modellfreigabe=list(_MF))),
      "einst.schluessel_unbekannt")
fall3("modellfreigabe-in-route", "modellfreigabe an der Route lokal einer Datei der Fassung 2: kein Feld einer Route "
      "(Abschnitt „Freigabe der Modelle je Anbieter und Modell“)", f2(lambda o: o["routen"][1].update(modellfreigabe=list(_MF))),
      "einst.schluessel_unbekannt")


# Feld llm_sortierung (Nachtrag 18.12.2026, A138; Abschnitt „Fassung 3: Feld llm_sortierung“): die Option LLM-Sortierung der
# Brain-Suche. Ein optionales Objekt nur in Fassung 3; jede Verletzung fällt in eine Stufe, die es schon gibt.
SORT_FELDER = {"an", "route", "tiefe", "frist_ms"}


def sortierung_code(datei):
    """Referenz der Stufen für llm_sortierung; die übrige Datei ist in diesen Fällen gültig."""
    if "llm_sortierung" not in datei:
        return None
    ls = datei["llm_sortierung"]
    fz = datei.get("fassung")
    if not (type(fz) is int and fz == 3):
        return "einst.schluessel_unbekannt"                                            # Stufe 3: nur in Fassung 3
    if isinstance(ls, dict) and set(ls) - SORT_FELDER:
        return "einst.schluessel_unbekannt"                                            # Stufe 3
    if isinstance(ls, dict) and {"an", "route"} - set(ls):
        return "einst.schluessel_fehlt"                                                # Stufe 5
    if (not isinstance(ls, dict) or not isinstance(ls["an"], bool) or not isinstance(ls["route"], str)
            or any(k in ls and type(ls[k]) is not int for k in ("tiefe", "frist_ms"))):
        return "einst.typ_falsch"                                                      # Stufe 6 (auch null)
    if "tiefe" in ls and not 2 <= ls["tiefe"] <= 50:
        return "einst.anzahl"                                                          # Stufe 8: Zahl der Kandidaten
    if not KENNUNG_E.match(ls["route"]):
        return "einst.kennung_form"                                                    # Stufe 9
    if ls["route"] not in [r["schluessel"] for r in datei["routen"]]:
        return "einst.route_unbekannt"                                                 # Stufe 14
    if "frist_ms" in ls and not 500 <= ls["frist_ms"] <= 60000:
        return "einst.frist_bereich"                                                   # Stufe 32
    return None


def sortierung(wert, fassung=3):
    """Datei mit dem Feld llm_sortierung; der Wert steht wörtlich."""
    return (f3 if fassung == 3 else f2)(lambda o: o.update(llm_sortierung=wert))


def fall_sort(name, beschreibung, obj, soll):
    if sortierung_code(obj) != soll:
        raise SystemExit(f"FEHLER {name}: Referenz {sortierung_code(obj)!r}, Tabelle {soll!r}")
    fall(name, beschreibung, obj, soll)


CLOUD = VORFUEHRUNG["routen"][0]["schluessel"]
LOKAL = VORFUEHRUNG["routen"][1]["schluessel"]
fall_sort("gueltig-llm-sortierung-an", "Fassung 3 mit LLM-Sortierung an über die Cloud-Route, Tiefe und Frist mit Vorgabe",
          sortierung({"an": True, "route": CLOUD}), None)
fall_sort("gueltig-llm-sortierung-aus", "Fassung 3 mit LLM-Sortierung aus: dieselbe Wirkung wie ohne das Feld",
          sortierung({"an": False, "route": LOKAL}), None)
fall_sort("gueltig-llm-sortierung-untergrenzen", "Tiefe 2 und Frist 500 ms: die Untergrenzen",
          sortierung({"an": True, "route": CLOUD, "tiefe": 2, "frist_ms": 500}), None)
fall_sort("gueltig-llm-sortierung-obergrenzen", "Tiefe 50 und Frist 60000 ms: die Obergrenzen",
          sortierung({"an": True, "route": LOKAL, "tiefe": 50, "frist_ms": 60000}), None)
fall_sort("llm-sortierung-fassung-2", "llm_sortierung gibt es erst in Fassung 3, auch mit an false",
          sortierung({"an": False, "route": CLOUD}, fassung=2), "einst.schluessel_unbekannt")
fall_sort("llm-sortierung-modell", "ein Modell in der Option: das Modell kommt aus der Registry, nie aus dieser Datei",
          sortierung({"an": True, "route": CLOUD, "modell": "modell-a"}), "einst.schluessel_unbekannt")
fall_sort("llm-sortierung-ohne-route", "an ohne route", sortierung({"an": True}), "einst.schluessel_fehlt")
fall_sort("llm-sortierung-ohne-an", "route ohne an", sortierung({"route": CLOUD}), "einst.schluessel_fehlt")
fall_sort("llm-sortierung-null", "llm_sortierung null", sortierung(None), "einst.typ_falsch")
fall_sort("llm-sortierung-an-text", "an als Text", sortierung({"an": "ja", "route": CLOUD}), "einst.typ_falsch")
fall_sort("llm-sortierung-tiefe-text", "tiefe als Text", sortierung({"an": True, "route": CLOUD, "tiefe": "30"}),
          "einst.typ_falsch")
fall_sort("llm-sortierung-tiefe-1", "Tiefe 1: ein Kandidat hat keine Reihenfolge",
          sortierung({"an": True, "route": CLOUD, "tiefe": 1}), "einst.anzahl")
fall_sort("llm-sortierung-tiefe-51", "Tiefe 51: über den 50 Treffern, die die Suche je Stufe fragt",
          sortierung({"an": True, "route": CLOUD, "tiefe": 51}), "einst.anzahl")
fall_sort("llm-sortierung-route-form", "route groß geschrieben", sortierung({"an": True, "route": "Cloud"}),
          "einst.kennung_form")
fall_sort("llm-sortierung-route-unbekannt", "route nicht in routen", sortierung({"an": True, "route": "cloud-fremd"}),
          "einst.route_unbekannt")
fall_sort("llm-sortierung-frist-499", "Frist unter 500 ms", sortierung({"an": True, "route": CLOUD, "frist_ms": 499}),
          "einst.frist_bereich")
fall_sort("llm-sortierung-frist-60001", "Frist über 60000 ms",
          sortierung({"an": True, "route": CLOUD, "frist_ms": 60001}), "einst.frist_bereich")
fall_sort("llm-sortierung-route-vor-frist", "route unbekannt und Frist außerhalb: Stufe 14 vor Stufe 32",
          sortierung({"an": True, "route": "cloud-fremd", "frist_ms": 1}), "einst.route_unbekannt")


# Block schreiben und Liste orte (Nachtrag 17.12.2026, Entscheid 4 des Werkbank-Orchestrators): Fassung 3, Form des Schreibtors
# (rust/spec/schreibtor/VERTRAG.md, Abschnitt 7) und die Ortsklassen nach A32. Eigene Referenz der Stufen; die übrige Datei ist in
# diesen Fällen eine gültige Datei der Fassung 3 (oder 2 für die Fälle der Stufe 3).
REGEL_FELDER = {"schluessel", "ordner", "kennzeichen", "klasse"}
ORT_FELDER = {"schluessel", "raum", "ordner", "klasse"}


def ordner_form(o):
    return (o != "" and not o.startswith("/") and not o.endswith("/") and "//" not in o
            and ".." not in o.split("/") and not any(ord(c) < 0x20 or ord(c) == 0x7f for c in o))


def schreiben_code(datei):
    """Referenz der Stufen für schreiben und orte, in der Reihenfolge des Vertrags."""
    drei = datei.get("fassung") == 3
    if not drei and ("schreiben" in datei or "orte" in datei):
        return "einst.schluessel_unbekannt"                                            # Stufe 3, erst Fassung 3
    b = datei.get("schreiben", {})
    regeln = b.get("regeln", []) if isinstance(b, dict) else []
    orte = datei.get("orte", [])
    regeln_o = [r for r in regeln if isinstance(r, dict)] if isinstance(regeln, list) else []
    orte_o = [o for o in orte if isinstance(o, dict)] if isinstance(orte, list) else []
    if (isinstance(b, dict) and set(b) - {"vorbelegung_mensch", "regeln"}) \
            or any(set(r) - REGEL_FELDER for r in regeln_o) or any(set(o) - ORT_FELDER for o in orte_o):
        return "einst.schluessel_unbekannt"                                            # Stufe 3
    if any({"schluessel", "ordner", "klasse"} - set(r) for r in regeln_o) \
            or any({"schluessel", "raum", "klasse"} - set(o) for o in orte_o):
        return "einst.schluessel_fehlt"                                                # Stufe 5
    if not isinstance(b, dict) or not isinstance(regeln, list) or not isinstance(orte, list) \
            or ("vorbelegung_mensch" in b and not isinstance(b["vorbelegung_mensch"], str)) \
            or len(regeln_o) != len(regeln) or len(orte_o) != len(orte) \
            or any(not isinstance(v, str) for x in regeln_o + orte_o for v in x.values()):
        return "einst.typ_falsch"                                                      # Stufe 6 (auch null)
    if len(regeln) > 1024 or len(orte) > 1024:
        return "einst.anzahl"                                                          # Stufe 8
    namen = [x[k] for x in regeln_o for k in ("schluessel", "kennzeichen", "klasse") if k in x] + \
            [x[k] for x in orte_o for k in ("schluessel", "raum", "klasse")]
    if any(not KENNUNG_E.match(n) for n in namen):
        return "einst.kennung_form"                                                    # Stufe 9
    rs = [r["schluessel"] for r in regeln_o]
    os_ = [o["schluessel"] for o in orte_o]
    paare = [(o["raum"], o.get("ordner")) for o in orte_o]
    if len(rs) != len(set(rs)) or len(os_) != len(set(os_)) or len(paare) != len(set(paare)):
        return "einst.kennung_doppelt"                                                 # Stufe 10
    if any(x["klasse"] not in datei["klassen"] for x in regeln_o + orte_o):
        return "einst.klasse_unbekannt"                                                # Stufe 12
    if b.get("vorbelegung_mensch", "auto") not in ("auto", "keine"):
        return "einst.vorbelegung_unbekannt"                                           # Stufe 46
    if any("ordner" in x and not ordner_form(x["ordner"]) for x in regeln_o + orte_o):
        return "einst.ordner_form"                                                     # Stufe 47
    return None


def fall_schreiben(name, beschreibung, inhalt, soll):
    obj = inhalt[1] if isinstance(inhalt, tuple) else inhalt
    if schreiben_code(obj) != soll:
        raise SystemExit(f"FEHLER {name}: Referenz {schreiben_code(obj)!r}, Tabelle {soll!r}")
    if fassung3_code(obj) is not None:
        raise SystemExit(f"FEHLER {name}: die übrige Datei ist nicht gültig ({fassung3_code(obj)!r})")
    text_ = inhalt[0] if isinstance(inhalt, tuple) else text(inhalt)
    if len(text_.encode("utf-8")) > 65536:
        raise SystemExit(f"FEHLER {name}: über der Grenze von Stufe 1")
    eintrag = {"beschreibung": beschreibung, "text": text_}
    FAELLE.append((name, eintrag, {"gueltig": True} if soll is None else {"gueltig": False, "code": soll}))


def sw(block=None, orte=None, fassung=3):
    """Datei mit dem Block schreiben und der Liste orte; None lässt das Feld weg, alles andere steht wörtlich."""
    def setzen(o):
        if block is not None:
            o["schreiben"] = block
        if orte is not None:
            o["orte"] = orte
    return (f3 if fassung == 3 else f2)(setzen)


def regel(**felder):
    return {"schluessel": "r-kunden-o", "ordner": "kunden/o", "klasse": "kundendaten", **felder}


def ort(**felder):
    return {"schluessel": "o-team", "raum": "r-team", "klasse": "intern", **felder}


def ohne(obj, feld):
    return {k: v for k, v in obj.items() if k != feld}


# Gültig
fall_schreiben("gueltig-schreiben-beispiel", "der Block aus dem Vertrag schreibtor, Abschnitt 7",
               sw({"vorbelegung_mensch": "auto", "regeln": [regel(kennzeichen="k-markt")]}), None)
fall_schreiben("gueltig-schreiben-leer", "ein leerer Block: vorbelegung_mensch auto, keine Regel", sw({}), None)
fall_schreiben("gueltig-schreiben-keine", "vorbelegung_mensch keine: eine Person muss eine Klasse wählen",
               sw({"vorbelegung_mensch": "keine", "regeln": []}), None)
fall_schreiben("gueltig-schreiben-1024-regeln", "1024 Regeln, ohne Leerzeichen geschrieben",
               knapp(sw({"regeln": [{"schluessel": f"r{i}", "ordner": "a", "klasse": "intern"} for i in range(1024)]})), None)
fall_schreiben("gueltig-schreiben-ordner-punkt", "ein Ordner mit Punkt am Anfang eines Segments ist gültig (Form des Schreibtors)",
               sw({"regeln": [regel(ordner=".a/b.c")]}), None)
fall_schreiben("gueltig-orte-beispiel", "ein Raum und ein Ordner im Raum, wie im Vertrag",
               sw(orte=[ort(), ort(schluessel="o-team-kunden", ordner="kunden", klasse="kundendaten")]), None)
fall_schreiben("gueltig-orte-leer", "orte ohne Eintrag: kein Ort hat eine Klasse", sw(orte=[]), None)
fall_schreiben("gueltig-orte-zwei-raeume", "derselbe Ordner in zwei Räumen ist kein Doppel",
               sw(orte=[ort(ordner="a"), ort(schluessel="o-2", raum="r-zwei", ordner="a")]), None)
fall_schreiben("gueltig-orte-1024", "1024 Orte, ohne Leerzeichen geschrieben",
               knapp(sw(orte=[{"schluessel": f"o{i}", "raum": f"r{i}", "klasse": "intern"} for i in range(1024)])), None)
fall_schreiben("gueltig-schreiben-und-orte", "Block und Orte zusammen, mit Leseklassen",
               f3(lambda o: o.update(schreiben={"regeln": [regel()]}, orte=[ort()],
                                     leseklassen=[{"ebene": "nutzer", "wer": PS_A, "klasse": "intern"}])), None)
# Stufe 3
fall_schreiben("schreiben-in-fassung-2", "schreiben gibt es erst in Fassung 3", sw({}, fassung=2), "einst.schluessel_unbekannt")
fall_schreiben("orte-in-fassung-2", "orte gibt es erst in Fassung 3", sw(orte=[], fassung=2), "einst.schluessel_unbekannt")
fall_schreiben("schreiben-freigabe-modell", "freigabe_modell gibt es seit E7 nicht mehr, auch nicht mit dem alten Wert",
               sw({"freigabe_modell": True}), "einst.schluessel_unbekannt")
fall_schreiben("schreiben-senken-zweite-person", "senken_zweite_person führt nur die Stelle (E7)",
               sw({"senken_zweite_person": False}), "einst.schluessel_unbekannt")
fall_schreiben("schreiben-regel-feld-fremd", "eine Regel mit einem fremden Feld", sw({"regeln": [regel(raum="r-team")]}),
               "einst.schluessel_unbekannt")
fall_schreiben("orte-feld-fremd", "ein Ort mit einem fremden Feld", sw(orte=[ort(kennzeichen="k")]), "einst.schluessel_unbekannt")
# Stufe 5
fall_schreiben("schreiben-regel-ohne-ordner", "eine Regel ohne ordner", sw({"regeln": [ohne(regel(), "ordner")]}), "einst.schluessel_fehlt")
fall_schreiben("schreiben-regel-ohne-klasse", "eine Regel ohne klasse", sw({"regeln": [ohne(regel(), "klasse")]}), "einst.schluessel_fehlt")
fall_schreiben("orte-ohne-raum", "ein Ort ohne raum", sw(orte=[ohne(ort(), "raum")]), "einst.schluessel_fehlt")
fall_schreiben("orte-ohne-klasse", "ein Ort ohne klasse", sw(orte=[ohne(ort(), "klasse")]), "einst.schluessel_fehlt")
# Stufe 6
fall_schreiben("schreiben-null", "schreiben null", f3(lambda o: o.update(schreiben=None)),
               "einst.typ_falsch")
fall_schreiben("schreiben-vorbelegung-null", "vorbelegung_mensch null", sw({"vorbelegung_mensch": None}), "einst.typ_falsch")
fall_schreiben("schreiben-regeln-objekt", "regeln als Objekt", sw({"regeln": {}}), "einst.typ_falsch")
fall_schreiben("schreiben-kennzeichen-null", "kennzeichen null statt fehlend", sw({"regeln": [regel(kennzeichen=None)]}),
               "einst.typ_falsch")
fall_schreiben("schreiben-ordner-liste", "ordner als Liste", sw({"regeln": [regel(ordner=["kunden", "o"])]}), "einst.typ_falsch")
fall_schreiben("orte-objekt", "orte als Objekt", sw(orte={}), "einst.typ_falsch")
fall_schreiben("orte-ordner-null", "ordner null statt fehlend", sw(orte=[ort(ordner=None)]), "einst.typ_falsch")
fall_schreiben("orte-eintrag-text", "ein Eintrag als Text", sw(orte=["r-team"]), "einst.typ_falsch")
# Stufe 8
fall_schreiben("schreiben-1025-regeln", "1025 Regeln", knapp(sw({"regeln": [{"schluessel": f"r{i}", "ordner": "a", "klasse": "intern"}
                                                                           for i in range(1025)]})), "einst.anzahl")
fall_schreiben("orte-1025", "1025 Orte", knapp(sw(orte=[{"schluessel": f"o{i}", "raum": f"r{i}", "klasse": "intern"}
                                                     for i in range(1025)])), "einst.anzahl")
# Stufe 9
fall_schreiben("schreiben-schluessel-gross", "Schlüssel einer Regel mit Großbuchstaben", sw({"regeln": [regel(schluessel="R")]}),
               "einst.kennung_form")
fall_schreiben("schreiben-kennzeichen-form", "kennzeichen ohne Kennungsform", sw({"regeln": [regel(kennzeichen="K Markt")]}),
               "einst.kennung_form")
fall_schreiben("orte-raum-form", "raum ohne Kennungsform", sw(orte=[ort(raum="Team/A")]), "einst.kennung_form")
# Stufe 10
fall_schreiben("schreiben-regel-doppelt", "derselbe Schlüssel zweimal in regeln",
               sw({"regeln": [regel(), regel(ordner="b")]}), "einst.kennung_doppelt")
fall_schreiben("orte-schluessel-doppelt", "derselbe Schlüssel zweimal in orte",
               sw(orte=[ort(), ort(raum="r-zwei")]), "einst.kennung_doppelt")
fall_schreiben("orte-raum-ordner-doppelt", "dasselbe Paar raum und ordner zweimal, auch mit anderer Klasse",
               sw(orte=[ort(ordner="a"), ort(schluessel="o-2", ordner="a", klasse="kundendaten")]), "einst.kennung_doppelt")
fall_schreiben("orte-raum-ohne-ordner-doppelt", "zweimal der ganze Raum",
               sw(orte=[ort(), ort(schluessel="o-2")]), "einst.kennung_doppelt")
# Stufe 12
fall_schreiben("schreiben-klasse-unbekannt", "eine Regel mit einer Klasse außerhalb von klassen",
               sw({"regeln": [regel(klasse="geheim")]}), "einst.klasse_unbekannt")
fall_schreiben("orte-klasse-unbekannt", "ein Ort mit einer Klasse außerhalb von klassen (byte-genau)",
               sw(orte=[ort(klasse="intern.")]), "einst.klasse_unbekannt")
# Stufe 46
fall_schreiben("schreiben-vorbelegung-unbekannt", "vorbelegung_mensch weder auto noch keine",
               sw({"vorbelegung_mensch": "immer"}), "einst.vorbelegung_unbekannt")
fall_schreiben("schreiben-vorbelegung-gross", "vorbelegung_mensch Auto statt auto", sw({"vorbelegung_mensch": "Auto"}),
               "einst.vorbelegung_unbekannt")
# Stufe 47
for kurz, wert, warum in [("leer", "", "leer"), ("schraeg-anfang", "/kunden", "/ am Anfang"), ("schraeg-ende", "kunden/", "/ am Ende"),
                          ("doppelt-schraeg", "kunden//o", "//"), ("punkt-punkt", "kunden/../o", "Segment .."),
                          ("steuerzeichen", "kunden\u0007o", "Steuerzeichen")]:
    fall_schreiben(f"schreiben-ordner-{kurz}", f"Ordner einer Regel: {warum}", sw({"regeln": [regel(ordner=wert)]}), "einst.ordner_form")
fall_schreiben("orte-ordner-punkt-punkt", "Ordner eines Orts: Segment ..", sw(orte=[ort(ordner="..")]), "einst.ordner_form")
fall_schreiben("orte-ordner-del", "Ordner eines Orts mit U+007F", sw(orte=[ort(ordner="a\u007f")]), "einst.ordner_form")
# Reihenfolge der Stufen
fall_schreiben("schreiben-typ-vor-ordner", "ein falscher Typ in einer Regel geht der Form des Ordners in einer anderen vor (6 vor 47)",
               sw({"regeln": [regel(ordner="/a"), regel(schluessel="r-2", klasse=1)]}), "einst.typ_falsch")
fall_schreiben("schreiben-klasse-vor-vorbelegung", "eine unbekannte Klasse geht der Vorbelegung vor (12 vor 46)",
               sw({"vorbelegung_mensch": "immer", "regeln": [regel(klasse="geheim")]}), "einst.klasse_unbekannt")
fall_schreiben("schreiben-vorbelegung-vor-ordner", "die Vorbelegung geht der Form des Ordners vor (46 vor 47)",
               sw({"vorbelegung_mensch": "immer"}, [ort(ordner="/a")]), "einst.vorbelegung_unbekannt")

# Feld strenge_klassen (Fassung 3, Nachtrag 18.12.2026, getrennte höchste Klasse): Klassen, die eine Einheit nur auf eine Route genau
# dieser Klasse lassen (Regel D17 des Datentors). Stufen 3, 6, 8, 9, 10, 12 und 49.
def strenge_code(datei):
    """Referenz der Stufen für strenge_klassen; die übrige Datei ist in diesen Fällen gültig."""
    fz = datei.get("fassung")
    drei = type(fz) is int and fz == 3
    if "strenge_klassen" not in datei:
        return fassung3_code(datei)
    sk = datei["strenge_klassen"]
    if not drei:
        return "einst.schluessel_unbekannt"                                            # Stufe 3
    if not isinstance(sk, list) or any(not isinstance(k, str) for k in sk):
        return "einst.typ_falsch"                                                      # Stufe 6 (auch null)
    if len(sk) > 16:
        return "einst.anzahl"                                                          # Stufe 8
    if any(not KENNUNG_E.match(k) for k in sk):
        return "einst.kennung_form"                                                    # Stufe 9
    if len(sk) != len(set(sk)):
        return "einst.kennung_doppelt"                                                 # Stufe 10
    if any(k not in datei["klassen"] for k in sk):
        return "einst.klasse_unbekannt"                                                # Stufe 12
    for r in datei["routen"]:
        if r["klasse"] not in sk:
            continue
        host = r.get("ziel", "").split("://", 1)[-1].split("/", 1)[0].rsplit(":", 1)[0].lower()
        teile = host.split(".")
        schleife = len(teile) == 4 and all(x.isdigit() and int(x) <= 255 for x in teile) and int(teile[0]) == 127
        if r["art"] != "lokal" or "ziel" not in r or schleife or host == "localhost" or host.endswith(".localhost"):
            return "einst.strenge_route"                                               # Stufe 49
    return fassung3_code(datei)


def fall_strenge(name, beschreibung, wert, soll, fassung=3, lokal_ziel="https://ki.firma.example:443/v1"):
    """Datei mit dem Feld strenge_klassen; die lokale Route zeigt auf lokal_ziel (None lässt ihr Ziel wie in f2)."""
    def aendern(o):
        if lokal_ziel is not None:
            o["routen"][1]["ziel"] = lokal_ziel
        o["strenge_klassen"] = wert
    obj = json.loads(text((f3 if fassung == 3 else f2)(aendern)))
    if strenge_code(obj) != soll:
        raise SystemExit(f"FEHLER {name}: Referenz {strenge_code(obj)!r}, Tabelle {soll!r}")
    FAELLE.append((name, {"beschreibung": beschreibung, "text": text(obj)},
                   {"gueltig": True} if soll is None else {"gueltig": False, "code": soll}))


fall_strenge("gueltig-strenge-klassen", "Fassung 3 mit strenger Klasse kundendaten auf einer Route unter Firmenkontrolle",
             ["kundendaten"], None)
fall_strenge("gueltig-strenge-leer", "Fassung 3 mit leerer Liste strenge_klassen: wie ohne das Feld", [], None)
fall_strenge("gueltig-strenge-ohne-route", "strenge Klasse ohne eigene Route: gültig, die Klasse geht dann auf keine Route",
             ["oeffentlich"], None)
fall_strenge("gueltig-strenge-privat", "strenge Route mit privater Adresse über https", ["kundendaten"], None,
             lokal_ziel="https://10.0.0.5:443/v1")
fall_strenge("strenge-fassung-2", "strenge_klassen gibt es erst in Fassung 3", ["kundendaten"], "einst.schluessel_unbekannt",
             fassung=2)
fall_strenge("strenge-null", "strenge_klassen null", None, "einst.typ_falsch")
fall_strenge("strenge-text", "strenge_klassen als Text statt Liste", "kundendaten", "einst.typ_falsch")
fall_strenge("strenge-zahl", "eine Zahl in strenge_klassen", [1], "einst.typ_falsch")
fall_strenge("strenge-zu-viele", "17 Klassen in strenge_klassen (Stufe 8 vor Stufe 12)", [f"k{i}" for i in range(17)],
             "einst.anzahl")
fall_strenge("strenge-kennung-form", "Großbuchstabe in strenge_klassen", ["Kundendaten"], "einst.kennung_form")
fall_strenge("strenge-doppelt", "dieselbe Klasse zweimal", ["kundendaten", "kundendaten"], "einst.kennung_doppelt")
fall_strenge("strenge-klasse-unbekannt", "eine Klasse, die klassen nicht nennt", ["geheim"], "einst.klasse_unbekannt")
fall_strenge("strenge-route-cloud", "die Cloud-Route trägt die strenge Klasse", ["intern"], "einst.strenge_route")
fall_strenge("strenge-route-arbeitsplatz", "die strenge Route zeigt auf den Arbeitsplatz (http://127.0.0.1)", ["kundendaten"],
             "einst.strenge_route", lokal_ziel=None)
fall_strenge("strenge-route-localhost", "die strenge Route zeigt auf localhost", ["kundendaten"], "einst.strenge_route",
             lokal_ziel="https://localhost:8443/v1")
fall_strenge("strenge-route-schleife", "die strenge Route zeigt auf 127.0.0.2 über https", ["kundendaten"],
             "einst.strenge_route", lokal_ziel="https://127.0.0.2:443/v1")


def main():
    for teil in ("faelle-ausstehend", "erwartet-ausstehend"):
        for alt in (HIER / teil).glob("*.json"):
            alt.unlink()
        if (HIER / teil).exists():
            (HIER / teil).rmdir()
    for teil in ("faelle", "erwartet") + (("faelle-ausstehend", "erwartet-ausstehend") if AUSSTEHEND else ()):
        ordner = HIER / teil
        ordner.mkdir(exist_ok=True)
        for alt in ordner.glob("*.json"):
            alt.unlink()
    for name, eintrag, erwartet in FAELLE:
        (HIER / "faelle" / f"{name}.json").write_text(text(eintrag), encoding="utf-8")
        (HIER / "erwartet" / f"{name}.json").write_text(text(erwartet), encoding="utf-8")
    for name, eintrag, erwartet in AUSSTEHEND:
        (HIER / "faelle-ausstehend" / f"{name}.json").write_text(text(eintrag), encoding="utf-8")
        (HIER / "erwartet-ausstehend" / f"{name}.json").write_text(text(erwartet), encoding="utf-8")
    (HIER / "vorfuehrung.json").write_text(text(VORFUEHRDATEI_MIT_WERKZEUGEN), encoding="utf-8")
    (HIER / "erststart.json").write_text(text(ERSTSTARTDATEI), encoding="utf-8")
    print(f"{len(FAELLE)} Fälle und {len(AUSSTEHEND)} ausstehende Fälle geschrieben")


if __name__ == "__main__":
    main()
