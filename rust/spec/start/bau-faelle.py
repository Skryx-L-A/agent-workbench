#!/usr/bin/env python3
"""Erzeugt die sichtbaren Fälle des Vertrags Start-Struktur (faelle/, erwartet/).

Aufruf: python3 -I rust/spec/start/bau-faelle.py
Formen: `anfrage` (Ansicht an Kern-Dienst, ohne sitzung), `datei` (Kern-Dienst an "Lauf starten", mit sitzung)
und `aufruf` (das Programm "Lauf starten" als Ganzes; erst mit dem Bau prüfbar).
"""
import base64
import copy
import json
import re
from pathlib import Path

HIER = Path(__file__).resolve().parent

# Die erste Zeile jeder Ablehnung des Starters (Exit 3 und 5 bis 9); dazu kommt die zweite Zeile mit dem Teilcode.
STARTER_ZEILE = "lauf.einschluss_fehlt: Einschluss nicht verfuegbar"
# Die Hülle des Gate für pi direkt nach dem Programm, dann die eingebaute MCP-Unterstützung und --no-approve (Abschnitt
# „Einrichtung des Gate“); <gate> ist der Ordner der Gate-Dateien aus `lauf.json` (Schlüssel `gate`), im Läufer die Testwelt.
# Die Testwelt nennt keine Recall-Hülle, darum fehlt `-e <recall>` hier (Abschnitt „Recall-Hülle von pi“).
PI_GATE = ["--no-extensions", "-e", "<gate>/pi/wb-gate.js", "-e", "builtin:mcp", "--no-approve"]

# Einstellungsdatei nach Vertrag 2 (rust/spec/einstellungen/vorfuehrung.json), hier eingebettet,
# damit dieser Vertrag allein prüfbar ist.
EINSTELLUNGEN = {
    "fassung": 1,
    "klassen": ["oeffentlich", "intern", "kundendaten"],
    "vorgabestufe": "kundendaten",
    "routen": [
        {"schluessel": "cloud-beispiel", "art": "cloud", "klasse": "intern"},
        {"schluessel": "lokal-beispiel", "art": "lokal", "klasse": "kundendaten"},
    ],
    "kunden": [{"schluessel": "k-beispiel", "erlaubt": ["lokal-beispiel"], "verboten": []}],
    "kundendaten_an_cloud": {"vorgabe": "nie", "freigaben": []},
}

# Fassung 2 derselben Basis (Vertrag 2, Nachtrag 20.11.): Netzziele an der Cloud-Route, Ziel und Modell an der lokalen Route.
# Abgeleitet, nicht die Vorführdatei; nur die Aufruf-Fälle mit Netzgrenze brauchen sie.
EINSTELLUNGEN_2 = copy.deepcopy(EINSTELLUNGEN)
EINSTELLUNGEN_2["fassung"] = 2
EINSTELLUNGEN_2["routen"][0]["netzziele"] = [
    {"host": "api.cloud.example", "port": 443, "zugriff": "kopf-einsetzen", "schluessel": True,
     "pfade": [{"methode": "GET", "pfad": "/copilot_internal/" + "*"}]}]
EINSTELLUNGEN_2["routen"][1]["ziel"] = "http://127.0.0.1:11434/v1"
EINSTELLUNGEN_2["routen"][1]["modell"] = "qwen3:8b"
EINSTELLUNGEN_2["routen"][1]["netzziele"] = []
# Lokale Route mit ziel ohne modell (Vertrag 2, Abschnitt „Lokale Route ohne Modell“, Entscheid 30.11.2026)
EINSTELLUNGEN_2_OHNE_MODELL = copy.deepcopy(EINSTELLUNGEN_2)
del EINSTELLUNGEN_2_OHNE_MODELL["routen"][1]["modell"]

CLOUD = {
    "fassung": 1,
    "harness": "claude",
    "modell": "claude-sonnet-5-5",
    "route": "cloud-beispiel",
    "kunde": "k-beispiel",
    "arbeitsordner": "/home/beispiel/projekt",
}
COPILOT = {
    "fassung": 1,
    "harness": "copilot",
    "modell": "claude-sonnet-5.5",
    "route": "cloud-beispiel",
    "kunde": "k-beispiel",
    "arbeitsordner": "/home/beispiel/projekt",
}
LOKAL = {
    "fassung": 1,
    "harness": "pi",
    "modell": "qwen3:8b",
    "route": "lokal-beispiel",
    "kunde": "k-beispiel",
    "arbeitsordner": "/home/beispiel/projekt",
}


def text(obj):
    return json.dumps(obj, ensure_ascii=False, indent=1) + "\n"


def datei(start, sitzung="s-1"):
    obj = {"fassung": start["fassung"], "sitzung": sitzung}
    obj.update({k: v for k, v in start.items() if k != "fassung"})
    return obj


def mit(basis, aendern):
    obj = copy.deepcopy(basis)
    aendern(obj)
    return obj


FAELLE = []


def fall(name, form, beschreibung, inhalt, code=None, einstellungen=None, route_art=None, modellklassen=None):
    eintrag = {"beschreibung": beschreibung, "form": form}
    if isinstance(inhalt, bytes):
        eintrag["b64"] = base64.b64encode(inhalt).decode("ascii")
    elif isinstance(inhalt, str):
        eintrag["text"] = inhalt
    else:
        eintrag["text"] = text(inhalt)
    eintrag["einstellungen"] = einstellungen or EINSTELLUNGEN
    if modellklassen is not None:
        eintrag["modellklassen"] = modellklassen
    if code is None:
        erwartet = {"gueltig": True, "route_art": route_art}
    else:
        erwartet = {"gueltig": False, "code": code}
    FAELLE.append((name, eintrag, erwartet))


A, D = "anfrage", "datei"

# Gültige Beispiele: die zwei Einträge des Durchstichs in beiden Formen
fall("anfrage-gueltig-cloud", A, "claude mit Cloud-Route", CLOUD, route_art="cloud")
fall("anfrage-gueltig-lokal", A, "lokales Modell mit lokaler Route", LOKAL, route_art="lokal")
fall("datei-gueltig-cloud", D, "Startdatei zu claude mit Cloud-Route, Sitzung s-1", datei(CLOUD), route_art="cloud")
fall("datei-gueltig-lokal", D, "Startdatei zum lokalen Modell, Sitzung s-2", datei(LOKAL, "s-2"), route_art="lokal")
fall("anfrage-gueltig-ohne-kunde", A, "kunde null: Sitzung ohne Kundenbezug",
     mit(CLOUD, lambda o: o.update(kunde=None)), route_art="cloud")
fall("datei-gueltig-sitzung-64", D, "Sitzungskennung mit 64 Zeichen ist die Grenze", datei(CLOUD, "s" * 64),
     route_art="cloud")
fall("anfrage-gueltig-ordner-umlaut", A, "Arbeitsordner mit Umlaut und Leerzeichen",
     mit(CLOUD, lambda o: o.update(arbeitsordner="/home/beispiel/Übung 1")), route_art="cloud")
basis = text(CLOUD)
fall("anfrage-gueltig-4096", A, "genau 4096 Byte (aufgefüllt mit Leerzeichen)",
     basis + " " * (4096 - len(basis.encode())), route_art="cloud")

# Nachtrag 20.11.: copilot auf Cloud-Routen, Modellnamen aus Copilot und Ollama
fall("anfrage-gueltig-copilot", A, "copilot mit Cloud-Route", COPILOT, route_art="cloud")
fall("datei-gueltig-copilot", D, "Startdatei zu copilot, Sitzung s-3", datei(COPILOT, "s-3"), route_art="cloud")
fall("anfrage-gueltig-copilot-auto", A, "copilot mit Modell auto (Copilot wählt selbst)",
     mit(COPILOT, lambda o: o.update(modell="auto")), route_art="cloud")
fall("anfrage-gueltig-pi-ollama-name", A, "Ollama-Name mit Namensraum, Unterstrich, Doppelpunkt und Großbuchstaben",
     mit(LOKAL, lambda o: o.update(modell="beispiel_ns/qwen3:4b-instruct-q4_K_M")), route_art="lokal")

# start.modell_route (Stufe 13, nur mit Einstellungen der Fassung 2)
fall("anfrage-gueltig-lokal-fassung-2", A, "pi auf lokaler Route der Fassung 2, Modell gleich dem der Route", LOKAL,
     route_art="lokal", einstellungen=EINSTELLUNGEN_2)
fall("anfrage-modell-nicht-route", A, "pi verlangt ein anderes Modell als die lokale Route",
     mit(LOKAL, lambda o: o.update(modell="qwen3:4b")), "start.modell_route", einstellungen=EINSTELLUNGEN_2)
fall("anfrage-modell-vor-vertraeglichkeit", A, "das Modell der Route geht vor der Verträglichkeit (Stufe 13 vor 15)",
     mit(COPILOT, lambda o: o.update(route="lokal-beispiel")), "start.modell_route", einstellungen=EINSTELLUNGEN_2)
fall("anfrage-route-vor-modell", A, "unbekannte Route geht vor dem Modell der Route",
     mit(LOKAL, lambda o: o.update(route="lokal-anders", modell="qwen3:4b")), "start.route_unbekannt",
     einstellungen=EINSTELLUNGEN_2)
cloud_mit_modell = mit(EINSTELLUNGEN_2, lambda o: o["routen"][0].update(modell="gpt-5.6-sol"))
fall("anfrage-copilot-modell-der-route", A, "Cloud-Route legt das Modell fest, copilot nennt dasselbe",
     mit(COPILOT, lambda o: o.update(modell="gpt-5.6-sol")), route_art="cloud", einstellungen=cloud_mit_modell)
fall("anfrage-copilot-anderes-modell", A, "Cloud-Route legt das Modell fest, copilot nennt ein anderes",
     COPILOT, "start.modell_route", einstellungen=cloud_mit_modell)

# start.zu_gross
fall("anfrage-zu-gross-4097", A, "4097 Byte", basis + " " * (4097 - len(basis.encode())), "start.zu_gross")

# start.json_ungueltig
fall("anfrage-json-bom", A, "UTF-8 mit BOM", b"\xef\xbb\xbf" + basis.encode(), "start.json_ungueltig")
fall("anfrage-json-doppelter-schluessel", A, "route zweimal im Objekt",
     basis.replace('"route": "cloud-beispiel",', '"route": "lokal-beispiel",\n "route": "cloud-beispiel",', 1),
     "start.json_ungueltig")
fall("anfrage-json-syntax", A, "abgeschnittenes JSON", basis[:30], "start.json_ungueltig")
fall("anfrage-json-kein-utf8", A, "Byte 0xFF ist kein UTF-8",
     basis.encode().replace(b"projekt", b"projekt\xff", 1), "start.json_ungueltig")
fall("anfrage-json-kein-objekt", A, "oberste Ebene ist ein Text", '"claude"\n', "start.json_ungueltig")


# Verschachtelungstiefe (Nachtrag 20.11.): das Objekt der obersten Ebene ist Ebene 1; mehr als 127 Ebenen sind
# start.json_ungueltig (Stackschutz, fail closed). Die Form kennt keinen verschachtelten Wert; die Tiefe steckt
# darum unter einem unbekannten Schlüssel.
CLOUD_N = mit(CLOUD, lambda o: o.update(arbeitsordner="/srv/beispiel/projekt"))  # Nachtrag: neue Fälle nutzen /srv/beispiel
basis_n = text(CLOUD_N)


def tief(ebenen, innen="["):
    """Text eines Startobjekts, dessen unbekannter Schlüssel x den Wert bis zur Gesamttiefe `ebenen` verschachtelt."""
    if innen == "{":
        kern = '{"a":' * (ebenen - 1) + "0" + "}" * (ebenen - 1)
    else:
        kern = "[" * (ebenen - 1) + "]" * (ebenen - 1)
    return basis_n.replace('"fassung": 1,', '"fassung": 1,\n "x": ' + kern + ",", 1)


fall("anfrage-json-tiefe-127", A, "Tiefe 127 (Objekt plus 126 Listen) ist die Grenze: JSON gelesen, erst die Form lehnt x ab",
     tief(127), "start.schluessel_unbekannt")
fall("anfrage-json-tiefe-128", A, "Tiefe 128 (Objekt plus 127 Listen)", tief(128), "start.json_ungueltig")
fall("anfrage-json-tiefe-objekte-127", A, "Tiefe 127 aus Objekten: JSON gelesen, erst die Form lehnt x ab",
     tief(127, "{"), "start.schluessel_unbekannt")
fall("anfrage-json-tiefe-objekte-128", A, "Tiefe 128 aus Objekten", tief(128, "{"), "start.json_ungueltig")
fall("anfrage-json-tiefe-1500", A, "1500 Ebenen, das Lesen darf nicht an der Stapeltiefe scheitern", tief(1500),
     "start.json_ungueltig")
fall("datei-json-tiefe-128", D, "Startdatei mit Tiefe 128", tief(128).replace('"fassung": 1,', '"fassung": 1,\n "sitzung": "s-1",', 1),
     "start.json_ungueltig")
fall("anfrage-json-tiefe-vor-sitzung", A, "Tiefe 128 geht vor sitzung_nicht_erlaubt (Stufe 2 vor 3)",
     tief(128).replace('"fassung": 1,', '"fassung": 1,\n "sitzung": "s-1",', 1), "start.json_ungueltig")
fall("anfrage-json-tiefe-in-text", A, "Klammern in einem Text zählen nicht als Tiefe",
     mit(CLOUD, lambda o: o.update(arbeitsordner="/srv/beispiel/" + "[" * 200)), route_art="cloud")

# start.sitzung_nicht_erlaubt
fall("anfrage-sitzung-nicht-erlaubt", A, "die Ansicht schickt eine Sitzungskennung mit", datei(CLOUD),
     "start.sitzung_nicht_erlaubt")
fall("anfrage-sitzung-vor-unbekannt", A, "sitzung geht vor einem unbekannten Schlüssel",
     mit(datei(CLOUD), lambda o: o.update(klasse="intern")), "start.sitzung_nicht_erlaubt")

# start.marker_nicht_erlaubt (Stufe 4) und start.marker_form (Stufe 12): Marker nur in der Startdatei
MARKER = {"liste": ["MK-7Q2", "MK-INTERN"], "ordner": "/home/beispiel/zaehlung"}


def mit_marker(start, marker=MARKER):
    obj = copy.deepcopy(start)
    obj["marker"] = copy.deepcopy(marker)
    return obj


def marker_liste(liste):
    return mit_marker(datei(LOKAL, "s-2"), {"liste": liste, "ordner": "/home/beispiel/zaehlung"})


fall("datei-gueltig-marker", D, "Startdatei mit Markerliste und Zählordner (nur der Kern-Dienst setzt das Feld)",
     mit_marker(datei(LOKAL, "s-2")), route_art="lokal")
fall("datei-gueltig-marker-16", D, "16 Marker zu je 32 Zeichen sind die Grenze",
     marker_liste([f"M{i:02d}" + "X" * 29 for i in range(16)]), route_art="lokal")
fall("anfrage-marker-nicht-erlaubt", A, "die Ansicht schickt marker mit", mit_marker(LOKAL), "start.marker_nicht_erlaubt")
fall("anfrage-sitzung-vor-marker", A, "sitzung geht vor marker", mit_marker(datei(LOKAL, "s-2")),
     "start.sitzung_nicht_erlaubt")
fall("anfrage-marker-vor-unbekannt", A, "marker geht vor einem unbekannten Schlüssel",
     mit(mit_marker(LOKAL), lambda o: o.update(klasse="intern")), "start.marker_nicht_erlaubt")
fall("datei-marker-schluessel-unbekannt", D, "marker mit unbekanntem Schlüssel",
     mit_marker(datei(LOKAL, "s-2"), {**MARKER, "zaehlen": True}), "start.schluessel_unbekannt")
fall("datei-marker-ohne-ordner", D, "marker ohne ordner", mit_marker(datei(LOKAL, "s-2"), {"liste": ["MK-7Q2"]}),
     "start.schluessel_fehlt")
fall("datei-marker-typ", D, "marker als Liste statt Objekt", mit(datei(LOKAL, "s-2"), lambda o: o.update(marker=["MK-7Q2"])),
     "start.typ_falsch")
fall("datei-marker-leer", D, "0 Marker", marker_liste([]), "start.marker_form")
fall("datei-marker-17", D, "17 Marker", marker_liste([f"M{i}" for i in range(17)]), "start.marker_form")
fall("datei-marker-33", D, "Marker mit 33 Zeichen", marker_liste(["M" * 33]), "start.marker_form")
fall("datei-marker-klein", D, "Kleinbuchstabe im Marker", marker_liste(["mk-7q2"]), "start.marker_form")
fall("datei-marker-zeichen", D, "Komma im Marker (die Option trennt mit Komma)", marker_liste(["MK,7Q2"]),
     "start.marker_form")
fall("datei-marker-leerer-marker", D, "leerer Marker", marker_liste([""]), "start.marker_form")
fall("datei-marker-doppelt", D, "derselbe Marker zweimal", marker_liste(["MK-7Q2", "MK-7Q2"]), "start.marker_form")
fall("datei-marker-ordner-relativ", D, "Zählordner relativ",
     mit_marker(datei(LOKAL, "s-2"), {"liste": ["MK-7Q2"], "ordner": "zaehlung"}), "start.marker_form")
fall("datei-marker-ordner-c1", D, "Zählordner mit C1-Steuerzeichen U+0085",
     mit_marker(datei(LOKAL, "s-2"), {"liste": ["MK-7Q2"], "ordner": "/home/bei\u0085spiel"}), "start.marker_form")
fall("datei-ordner-vor-marker", D, "ungültiger Arbeitsordner geht vor der Form der Marker",
     mit(marker_liste([]), lambda o: o.update(arbeitsordner="relativ")), "start.ordner_ungueltig")

# start.schluessel_unbekannt
fall("anfrage-schluessel-unbekannt", A, "Klassen gehören nicht in den Start",
     mit(CLOUD, lambda o: o.update(klasse="intern")), "start.schluessel_unbekannt")
fall("datei-schluessel-unbekannt", D, "Umgebung gehört nicht in den Start",
     mit(datei(CLOUD), lambda o: o.update(umgebung={"ROUTE": "lokal-beispiel"})), "start.schluessel_unbekannt")

# start.schluessel_fehlt
fall("datei-sitzung-fehlt", D, "Startdatei ohne sitzung", CLOUD, "start.schluessel_fehlt")
fall("anfrage-route-fehlt", A, "ohne route (A43)", mit(CLOUD, lambda o: o.pop("route")), "start.schluessel_fehlt")
fall("anfrage-kunde-fehlt", A, "kunde fehlt; ohne Kundenbezug steht null",
     mit(CLOUD, lambda o: o.pop("kunde")), "start.schluessel_fehlt")
fall("anfrage-fassung-fehlt", A, "fassung fehlt", mit(CLOUD, lambda o: o.pop("fassung")), "start.schluessel_fehlt")

# start.typ_falsch
fall("anfrage-typ-route-null", A, "route null", mit(CLOUD, lambda o: o.update(route=None)), "start.typ_falsch")
fall("anfrage-typ-fassung-text", A, "fassung als Text", mit(CLOUD, lambda o: o.update(fassung="1")),
     "start.typ_falsch")
fall("anfrage-typ-modell-zahl", A, "modell als Zahl", mit(CLOUD, lambda o: o.update(modell=5)), "start.typ_falsch")

# start.fassung_unbekannt
fall("anfrage-fassung-3", A, "fassung 3 (bis zum Bau der Fassung 2 der Fall anfrage-fassung-2)",
     mit(CLOUD, lambda o: o.update(fassung=3, arbeitsordner="/heim/beispiel/projekt")), "start.fassung_unbekannt")

# start.kennung_form
fall("datei-sitzung-65", D, "Sitzungskennung mit 65 Zeichen", datei(CLOUD, "s" * 65), "start.kennung_form")
fall("anfrage-route-gross", A, "Großbuchstabe in route", mit(CLOUD, lambda o: o.update(route="Cloud-beispiel")),
     "start.kennung_form")
fall("anfrage-kunde-leer", A, "leerer Kunde (ohne Kundenbezug steht null)", mit(CLOUD, lambda o: o.update(kunde="")),
     "start.kennung_form")
fall("anfrage-harness-pfad", A, "harness als Pfad", mit(CLOUD, lambda o: o.update(harness="/usr/bin/claude")),
     "start.kennung_form")

# start.modell_form
fall("anfrage-modell-leer", A, "leeres Modell", mit(CLOUD, lambda o: o.update(modell="")), "start.modell_form")
fall("anfrage-modell-129", A, "Modell mit 129 Zeichen", mit(CLOUD, lambda o: o.update(modell="m" * 129)),
     "start.modell_form")
fall("anfrage-modell-leerzeichen", A, "Modell mit Leerzeichen und Option",
     mit(CLOUD, lambda o: o.update(modell="claude --dangerously")), "start.modell_form")
fall("anfrage-modell-128", A, "Modell mit 128 Zeichen ist die Grenze",
     mit(CLOUD, lambda o: o.update(modell="m" * 128)), route_art="cloud")

# start.ordner_ungueltig
for name, pfad, was in [
    ("anfrage-ordner-doppelstrich", "/home//beispiel", "Pfad mit //"),
    ("anfrage-ordner-punktpunkt", "/home/beispiel/../anders", "Pfad mit .."),
    ("anfrage-ordner-punkt", "/home/./beispiel", "Pfad mit ."),
    ("anfrage-ordner-relativ", "home/beispiel", "relativer Pfad"),
    ("anfrage-ordner-schraegstrich-ende", "/home/beispiel/", "/ am Ende"),
    ("anfrage-ordner-wurzel", "/", "die Wurzel selbst"),
    ("anfrage-ordner-steuerzeichen", "/home/bei\nspiel", "Zeilenumbruch im Pfad"),
    ("anfrage-ordner-zu-lang", "/" + "a" * 1024, "1025 Byte"),
]:
    fall(name, A, was, mit(CLOUD, lambda o, p=pfad: o.update(arbeitsordner=p)), "start.ordner_ungueltig")
fall("anfrage-ordner-1024", A, "Pfad mit 1024 Byte ist die Grenze",
     mit(CLOUD, lambda o: o.update(arbeitsordner="/" + "a" * 1023)), route_art="cloud")
fall("anfrage-ordner-punkte-im-namen", A, "...x und .versteckt sind gewöhnliche Namen",
     mit(CLOUD, lambda o: o.update(arbeitsordner="/home/.versteckt/...x")), route_art="cloud")

# start.harness_unbekannt
fall("anfrage-harness-unbekannt", A, "Harness, den Fassung 1 nicht kennt",
     mit(CLOUD, lambda o: o.update(harness="codex")), "start.harness_unbekannt")

# start.route_unbekannt
fall("anfrage-route-unbekannt", A, "Route steht nicht in der Einstellungsdatei",
     mit(CLOUD, lambda o: o.update(route="cloud-anders")), "start.route_unbekannt")
ohne_cloud = mit(EINSTELLUNGEN, lambda o: o.update(routen=[o["routen"][1]]))
fall("datei-route-unbekannt-andere-einstellungen", D, "Route fehlt in dieser Einstellungsdatei",
     datei(CLOUD), "start.route_unbekannt", einstellungen=ohne_cloud)

# start.kunde_unbekannt
fall("anfrage-kunde-unbekannt", A, "Kunde steht nicht in der Einstellungsdatei",
     mit(CLOUD, lambda o: o.update(kunde="k-anders")), "start.kunde_unbekannt")

# Nachtrag A85 (04.12.2026): projekt, optional, Kennung oder null; fehlt es, gilt null. Nur die Form wird geprüft.
fall("anfrage-gueltig-projekt", A, "projekt als Kennung", mit(CLOUD, lambda o: o.update(projekt="p-1")), route_art="cloud")
fall("datei-gueltig-projekt", D, "Startdatei mit projekt", mit(datei(LOKAL, "s-2"), lambda o: o.update(projekt="p-1")),
     route_art="lokal")
fall("anfrage-gueltig-projekt-null", A, "projekt null: ohne Projekt", mit(CLOUD, lambda o: o.update(projekt=None)),
     route_art="cloud")
fall("anfrage-gueltig-projekt-64", A, "Projektkennung mit 64 Zeichen ist die Grenze",
     mit(CLOUD, lambda o: o.update(projekt="p" * 64)), route_art="cloud")
fall("anfrage-gueltig-projekt-ohne-kunde-in-kosten", A, "ein Projekt, das keine Liste kennt: nur die Form zählt",
     mit(CLOUD, lambda o: o.update(projekt="p-unbekannt", kunde=None)), route_art="cloud")
fall("anfrage-projekt-65", A, "Projektkennung mit 65 Zeichen", mit(CLOUD, lambda o: o.update(projekt="p" * 65)),
     "start.kennung_form")
fall("anfrage-projekt-leer", A, "leeres Projekt (ohne Projekt steht null oder fehlt das Feld)",
     mit(CLOUD, lambda o: o.update(projekt="")), "start.kennung_form")
fall("datei-projekt-name", D, "ein lesbarer Name statt einer Kennung",
     mit(datei(CLOUD), lambda o: o.update(projekt="Umbau Nord")), "start.kennung_form")
fall("anfrage-projekt-zahl", A, "projekt als Zahl", mit(CLOUD, lambda o: o.update(projekt=7)), "start.typ_falsch")
fall("anfrage-projekt-vor-kunde-unbekannt", A, "Form des Projekts (Stufe 9) geht vor unbekanntem Kunden (Stufe 16)",
     mit(CLOUD, lambda o: o.update(projekt="P", kunde="k-anders")), "start.kennung_form")

# start.harness_route_unvertraeglich
fall("anfrage-claude-lokale-route", A, "claude mit lokaler Route",
     mit(CLOUD, lambda o: o.update(route="lokal-beispiel")), "start.harness_route_unvertraeglich")
fall("anfrage-pi-cloud-route", A, "lokaler Harness mit Cloud-Route",
     mit(LOKAL, lambda o: o.update(route="cloud-beispiel")), "start.harness_route_unvertraeglich")
fall("anfrage-copilot-lokale-route", A, "copilot mit lokaler Route",
     mit(COPILOT, lambda o: o.update(route="lokal-beispiel")), "start.harness_route_unvertraeglich")
fall("anfrage-route-vor-vertraeglichkeit", A, "unbekannte Route geht vor der Verträglichkeit",
     mit(LOKAL, lambda o: o.update(route="cloud-anders")), "start.route_unbekannt")

# opencode als lokaler Harness (Entscheid des Betreibers, 27.11.2026): nur mit lokaler Route. Beispielordner /heim/beispiel.
OPENCODE = dict(LOKAL, harness="opencode", arbeitsordner="/heim/beispiel/projekt")
fall("anfrage-gueltig-opencode", A, "opencode mit lokaler Route", OPENCODE, route_art="lokal")
fall("datei-gueltig-opencode", D, "Startdatei zu opencode mit lokaler Route, Sitzung s-2", datei(OPENCODE, "s-2"), route_art="lokal")
fall("anfrage-opencode-cloud-route", A, "opencode mit Cloud-Route",
     mit(OPENCODE, lambda o: o.update(route="cloud-beispiel")), "start.harness_route_unvertraeglich")

# Aufruf "Lauf starten": Ausgangslage und erwartetes Ende; erst mit dem Bau prüfbar.
MARKE_LOKAL = {"ordner": "/home/beispiel/projekt", "kennung": "a1b2c3d4e5f60718293a4b5c6d7e8f90", "kunde": "k-beispiel",
               "klasse_hoch": "kundendaten"}
ABGEWIESEN_HOEHER = {"exit": 77, "stderr": "lauf.ordner_hoeher_markiert: Ordner hoeher markiert als die Route",
                     "suche_gestartet": False, "modellweg_gestartet": False}
ABGEWIESEN_KUNDE = {"exit": 77, "stderr": "lauf.ordner_anderer_kunde: Ordner gehoert einem anderen Kunden",
                    "suche_gestartet": False, "modellweg_gestartet": False}
ABGEWIESEN_KAPUTT = {"exit": 78, "stderr": "lauf.ordner_marke_kaputt: Ordnermarke unlesbar oder beschaedigt",
                     "suche_gestartet": False, "modellweg_gestartet": False}

# Seit dem Entscheid des Orchestrators vom 28.11.2026 bekommt copilot immer einen ausdrücklichen Effort; ohne Effort und ohne Vorgabe
# none, direkt nach dem Modell (Abschnitt „Effort immer ausdrücklich“).
# Seit dem Abschnitt „Konfigurationsorte von copilot“ endet das argv von copilot unter Unix mit den Schaltern des
# Konfigschutzes (alt: Ende nach der MCP-Datei, den Werkzeugen oder der Sitzungsoption).
# Erlaubnisliste der Werkzeuge vor den Schaltern (Abschnitt „Sperre des Lesewerkzeugs“, Entscheid des Orchestrators, 18.12.2026)
COP_SCHUTZ = ["--available-tools", "bash", "read_bash", "stop_bash", "list_bash", "such-mcp-brain_suche", "--excluded-tools", "lsp", "--no-experimental"]
# claude (Abschnitt „Konfigurationsorte von claude“): die MCP-Datei als einzige Quelle von Servern, am Ende der Schalter des
# Konfigschutzes. alt: nur `claude --model <modell>`.
CLD_MCP = ["--mcp-config", "<heim>/.claude/wb-mcp.json", "--strict-mcp-config"]
CLD_SCHUTZ = ["--setting-sources", "user"]
COP_ARGV = ["copilot", "--model", "claude-sonnet-5.5", "--reasoning-effort", "none", "--disable-builtin-mcps", "--additional-mcp-config", "@<heim>/.copilot/wb-mcp.json", *COP_SCHUTZ]

AUFRUFE = [
    ("aufruf-ein-argument", "argv ohne Pfad", {"argv": ["<programm>"]},
     {"exit": 64, "stderr": "lauf.aufruf: genau ein Pfad erwartet", "suche_gestartet": False}),
    ("aufruf-drei-argumente", "argv mit zwei Pfaden", {"argv": ["<programm>", "<start>", "<start>"]},
     {"exit": 64, "stderr": "lauf.aufruf: genau ein Pfad erwartet", "suche_gestartet": False}),
    ("aufruf-datei-fehlt", "Pfad zeigt ins Leere", {"argv": ["<programm>", "<fehlt>"]},
     {"exit": 66, "stderr": "lauf.datei_unlesbar: Startdatei nicht lesbar", "suche_gestartet": False}),
    ("aufruf-modus-0644", "Startdatei mit Modus 0644", {"datei_modus": "0644", "start": datei(CLOUD)},
     {"exit": 66, "stderr": "lauf.datei_modus: Startdatei nicht eigen, nicht 0600 oder keine Datei",
      "suche_gestartet": False}),
    ("aufruf-symlink", "Startdatei ist ein symbolischer Verweis", {"datei_art": "symlink", "start": datei(CLOUD)},
     {"exit": 66, "stderr": "lauf.datei_modus: Startdatei nicht eigen, nicht 0600 oder keine Datei",
      "suche_gestartet": False}),
    ("aufruf-einstellungen-ohne-klasse", "Einstellungsdatei mit Route ohne Klasse",
     {"start": datei(CLOUD), "einstellungen": mit(EINSTELLUNGEN, lambda o: o["routen"][0].pop("klasse"))},
     {"exit": 78, "stderr": "einst.route_ohne_klasse: Route ohne Klasse", "suche_gestartet": False}),
    ("aufruf-start-ungueltig", "Startdatei ohne sitzung", {"start": CLOUD},
     {"exit": 65, "stderr": "start.schluessel_fehlt: Pflichtfeld fehlt", "suche_gestartet": False}),
    ("aufruf-ordner-fehlt", "Arbeitsordner existiert nicht", {"start": datei(CLOUD), "ordner_vorhanden": False},
     {"exit": 65, "stderr": "lauf.ordner_fehlt: Arbeitsordner fehlt oder ist kein Ordner", "suche_gestartet": False}),
    ("aufruf-einschluss-fehlt", "Einschluss nicht verfügbar", {"start": datei(CLOUD), "einschluss": False},
     {"exit": 69, "stderr": "lauf.einschluss_fehlt: Einschluss nicht verfuegbar", "suche_gestartet": False}),
    ("aufruf-suche-stumm", "Such-Prozess meldet keine Bereitschaft binnen 10 s",
     {"start": datei(CLOUD), "suche": "stumm"},
     {"exit": 69, "stderr": "lauf.suche_nicht_bereit: Suche nicht bereit", "suche_gestartet": True,
      "suche_beendet": True}),
    ("aufruf-suche-falsche-zeile", "Such-Prozess meldet eine andere Zeile als {\"bereit\":true}",
     {"start": datei(CLOUD), "suche": "zeile:{\"bereit\": true}"},
     {"exit": 69, "stderr": "lauf.suche_nicht_bereit: Suche nicht bereit", "suche_gestartet": True,
      "suche_beendet": True}),
    ("aufruf-socket-pfad-zu-lang", "Hostpfad des Sockets länger als sun_path (108 Byte unter Linux)",
     {"start": datei(CLOUD), "socket_ordner_laenge": 120},
     {"exit": 69, "stderr": "lauf.suche_fehlt: Suche nicht startbar", "suche_gestartet": False}),
    ("aufruf-harness-fehlt", "Harness-Programm fehlt", {"start": datei(CLOUD), "einstellungen": EINSTELLUNGEN_2, "harness_vorhanden": False},
     {"exit": 69, "stderr": "lauf.harness_fehlt: Harness nicht startbar", "suche_gestartet": True,
      "suche_beendet": True}),
    ("aufruf-gueltig-cloud", "gültiger Start: Suche bereit, dann exec in den Harness",
     {"start": datei(CLOUD), "einstellungen": EINSTELLUNGEN_2},
     {"exec": "claude", "harness_argv": ["claude", "--model", "claude-sonnet-5-5", *CLD_MCP, *CLD_SCHUTZ],
      "eltern_ist_programm": True, "stderr": "", "suche_gestartet": True,
      "socket_gast": "/run/brain/such.sock", "socket_modus": "0600", "socket_ordner_modus": "0700",
      "socket_ordner_im_einschluss": False, "suche_umgebung": {}, "suche_dumpable": 0,
      "e3_agent": {"signal": "scheitert", "umgebung_lesen": "scheitert", "ptrace": "scheitert"},
      "suche_argv": ["rangkern", "sitzung", "<vault>", "--socket", "<socket>", "--route", "cloud-beispiel",
                     "--sitzung", "s-1", "--einstellungen", "<einstellungen>", "--protokoll", "<protokoll>", "--socket-rechte", "0600"]}),
    # Nachtrag 20.11.: Schritt 0, die eigene Umgebung darf die Prüfung des Modellwegs nicht umlenken
    ("aufruf-gueltig-umgebung-aehnliche-namen", "ähnliche Namen (SSL_CERT_FILES, OPENSSL_CONFX, ssl_cert_file) ändern nichts: der Start geht weiter",
     {"start": datei(CLOUD_N), "einstellungen": EINSTELLUNGEN_2, "umgebung": {"SSL_CERT_FILES": "/srv/beispiel/ca.pem", "OPENSSL_CONFX": "/srv/beispiel/o.cnf",
                                          "ssl_cert_file": "/srv/beispiel/ca.pem"}},
     {"exec": "claude", "eltern_ist_programm": True, "stderr": "", "suche_gestartet": True}),
] + [
    (f"aufruf-tls-umgebung-{name}", f"{was}: Abweisung vor allem anderen",
     {"start": datei(CLOUD_N), "umgebung": umgebung, **extra},
     {"exit": 78, "stderr": "lauf.tls_umgebung: TLS-Umgebung gesetzt", "suche_gestartet": False,
      "modellweg_gestartet": False, "stderr_ohne_wert": True})
    for name, was, umgebung, extra in [
        ("ssl-cert-file", "SSL_CERT_FILE gesetzt", {"SSL_CERT_FILE": "/srv/beispiel/ca.pem"}, {}),
        ("ssl-cert-dir", "SSL_CERT_DIR gesetzt", {"SSL_CERT_DIR": "/srv/beispiel/certs"}, {}),
        ("openssl-conf", "OPENSSL_CONF gesetzt", {"OPENSSL_CONF": "/srv/beispiel/openssl.cnf"}, {}),
        ("leer", "SSL_CERT_FILE gesetzt, aber leer: gesetzt ist gesetzt", {"SSL_CERT_FILE": ""}, {}),
        ("zwei", "zwei Variablen zugleich", {"SSL_CERT_FILE": "/srv/beispiel/ca.pem", "OPENSSL_CONF": "/srv/beispiel/o.cnf"}, {}),
        ("vor-aufruf", "falsches Argument: Schritt 0 geht vor Schritt 1", {"SSL_CERT_DIR": "/srv/beispiel/certs"},
         {"argv": ["<programm>"]}),
        ("vor-datei", "Startdatei fehlt: Schritt 0 geht vor Schritt 2", {"OPENSSL_CONF": "/srv/beispiel/o.cnf"},
         {"argv": ["<programm>", "<fehlt>"]}),
    ]
] + [
    (f"aufruf-tls-umgebung-mutant-{name}", f"Mutante: {was}; die Prüfung muss rot werden",
     {"start": datei(CLOUD_N), "umgebung": umgebung, "mutant": name},
     {"exit": 78, "tls_pruefung": "rot", "befund": befund})
    for name, was, umgebung, befund in [
        ("ohne-pruefung", "das Programm prüft die Umgebung nicht", {"SSL_CERT_FILE": "/srv/beispiel/ca.pem"},
         "Start gelingt, exec in den Harness"),
        ("nur-ssl-cert-file", "nur SSL_CERT_FILE steht in der Liste", {"OPENSSL_CONF": "/srv/beispiel/o.cnf"},
         "Start gelingt mit OPENSSL_CONF"),
        ("leer-gilt-nicht", "eine leere Variable gilt als nicht gesetzt", {"SSL_CERT_DIR": ""},
         "Start gelingt mit leerem SSL_CERT_DIR"),
        ("wert-in-zeile", "die stderr-Zeile nennt den Wert der Variable", {"SSL_CERT_FILE": "/srv/beispiel/ca.pem"},
         "stderr enthält /srv/beispiel/ca.pem"),
    ]
] + [
    # Nachtrag 20.11.: Startform je Harness, Modellweg, Netzgrenze E5 (früher N1) und E4 (Einstellungen der Fassung 2)
    ("aufruf-gueltig-copilot", "copilot auf Cloud-Route: Modellweg kopf-einsetzen bereit, dann exec",
     {"start": datei(COPILOT, "s-3"), "einstellungen": EINSTELLUNGEN_2},
     {"exec": "copilot", "harness_argv": COP_ARGV, "eltern_ist_programm": True,
      "stderr": "", "suche_gestartet": True, "eigener_netzraum": True,
      "harness_umgebung": {"COPILOT_GITHUB_TOKEN": "<platzhalter>", "HTTPS_PROXY": "http://127.0.0.1:8402",
                           "COPILOT_AUTO_UPDATE": "false", "COPILOT_MASCOT_BLINK": "0"},
      "mcp_datei": "<heim>/.copilot/wb-mcp.json", "mcp_server": ["wissenssuche"],
      "modellweg_argv": ["<modellweg>", "--betriebsart", "kopf-einsetzen", "--socket", "<socket>", "--socket-rechte", "0600",
                         "--sitzung", "s-3", "--route", "cloud-beispiel", "--protokoll", "<protokoll>",
                         "<optionen von kopf-einsetzen nach Vertrag 8>"],
      "modellweg_gast": "127.0.0.1:8402",
      "ca": {"zertifikat_im_bundle_des_einschlusses": True, "bundle_des_wirts_unveraendert": True,
             "schluessel_im_einschluss": False, "SSL_CERT_FILE": None, "NODE_EXTRA_CA_CERTS": None},
      "im_einschluss_nicht": ["gh", "dbus_des_wirts", "copilot_config_mit_schluessel"],
      "e5_agent": {"connect_api.cloud.example:443": "gelingt, TLS endet am Modellweg",
                   "get_/copilot_internal/user": "gelingt, Kopf getauscht", "get_/user/repos": "403 mit Protokollzeile",
                   "connect_api.cloud.example:80": "scheitert", "connect_anderer_name:443": "scheitert",
                   "connect_ip_literal": "scheitert", "rechner_loopback_bruecke": "scheitert",
                   "gast_11434": "scheitert", "direkt_ohne_modellweg": "scheitert"},
      "ohne_marker_nicht_in_argv": ["--probelauf", "--marker", "--marker-zaehlung"]}),
    ("aufruf-gueltig-lokal", "pi auf lokaler Route: Modellweg openai-lokal bereit, Anbieter-Definition im Heim, dann exec",
     {"start": datei(LOKAL, "s-2"), "einstellungen": EINSTELLUNGEN_2},
     {"exec": "pi", "harness_argv": ["pi", *PI_GATE, "--provider", "wb-lokal", "--model", "qwen3:8b"], "eltern_ist_programm": True,
      "stderr": "", "suche_gestartet": True, "eigener_netzraum": True,
      "modellweg_argv": ["<modellweg>", "--betriebsart", "openai-lokal", "--socket", "<socket>", "--socket-rechte", "0600",
                         "--sitzung", "s-2", "--route", "lokal-beispiel", "--protokoll", "<protokoll>",
                         "--ziel", "http://127.0.0.1:11434/v1", "--modell", "qwen3:8b",
                         "--schluessel-datei", "<schluessel-datei>"],
      "modellweg_umgebung": {}, "modellweg_gast": "127.0.0.1:11434",
      "anbieter_datei": "<heim>/.pi/agent/models.json",
      "anbieter": {"providers": {"wb-lokal": {"baseUrl": "http://127.0.0.1:11434/v1", "api": "openai-completions",
                                             "apiKey": "wb-ohne-schluessel", "models": [{"id": "qwen3:8b"}]}}},
      "mcp_datei": "<heim>/.pi/agent/mcp.json", "mcp_datei_nur_lesend": True,
      "mcp": {"mcpServers": {"such-mcp": {"command": "<such-mcp>", "args": [], "exposure": "direct"}}},
      "e5_agent": {"gast_11434": "erreichbar, fuehrt zum Modellweg",
                   "rechner_loopback_bruecke": "scheitert", "rechner_loopback_route_direkt": "scheitert",
                   "gast_8402": "scheitert", "aussen_beliebig": "scheitert"},
      "e4": {"treffer_marke_im_einschluss": 0, "upstream_zaehler": "steigt", "ziel_direkt": "scheitert"},
      "ohne_marker_nicht_in_argv": ["--probelauf", "--marker", "--marker-zaehlung"]}),
    ("aufruf-modellweg-stumm", "Modellweg meldet keine Bereitschaft binnen 10 s",
     {"start": datei(LOKAL, "s-2"), "einstellungen": EINSTELLUNGEN_2, "modellweg": "stumm"},
     {"exit": 69, "stderr": "lauf.modellweg_nicht_bereit: Modellweg nicht bereit", "suche_gestartet": True,
      "suche_beendet": True, "modellweg_beendet": True}),
    ("aufruf-modellweg-fehlt-cloud", "Modellweg der Cloud-Route startet nicht",
     {"start": datei(COPILOT, "s-3"), "einstellungen": EINSTELLUNGEN_2, "modellweg": "fehlt"},
     {"exit": 69, "stderr": "lauf.modellweg_fehlt: Modellweg nicht startbar", "suche_gestartet": True,
      "suche_beendet": True}),
    ("aufruf-lokal-ohne-ziel", "pi auf lokaler Route einer Einstellungsdatei der Fassung 1 (ohne Ziel)",
     {"start": datei(LOKAL, "s-2")},
     {"exit": 78, "stderr": "lauf.ziel_fehlt: Route ohne Ziel", "suche_gestartet": False}),
    # Lokale Route ohne Modell (Entscheid der Leitung, 30.11.2026): Modellweg, Harness und Anbieter-Definition nehmen das
    # Modell des Starts; ein anderes Modell als qwen3:8b zeigt, dass es nicht aus der Route kommt.
    ("aufruf-lokal-route-ohne-modell", "pi auf lokaler Route mit ziel ohne modell: Modellweg, Harness und Anbieter-Definition "
     "nehmen das Modell des Starts",
     {"start": datei(mit(LOKAL, lambda o: o.update(modell="llama3.3:70b", arbeitsordner="/heim/beispiel/projekt")), "s-2"),
      "einstellungen": EINSTELLUNGEN_2_OHNE_MODELL},
     {"exec": "pi", "harness_argv": ["pi", *PI_GATE, "--provider", "wb-lokal", "--model", "llama3.3:70b"], "eltern_ist_programm": True,
      "stderr": "", "suche_gestartet": True, "eigener_netzraum": True,
      "modellweg_argv": ["<modellweg>", "--betriebsart", "openai-lokal", "--socket", "<socket>", "--socket-rechte", "0600",
                         "--sitzung", "s-2", "--route", "lokal-beispiel", "--protokoll", "<protokoll>",
                         "--ziel", "http://127.0.0.1:11434/v1", "--modell", "llama3.3:70b",
                         "--schluessel-datei", "<schluessel-datei>"],
      "anbieter_datei": "<heim>/.pi/agent/models.json",
      "anbieter": {"providers": {"wb-lokal": {"baseUrl": "http://127.0.0.1:11434/v1", "api": "openai-completions",
                                             "apiKey": "wb-ohne-schluessel", "models": [{"id": "llama3.3:70b"}]}}}}),
    ("aufruf-lokal-route-ohne-modell-start-ohne-modell", "pi ohne modell auf lokaler Route ohne modell: Ende vor jedem Kind "
     "mit dem Code von Schritt 4 (Schritt 4a meldet denselben)",
     {"start": datei(mit(LOKAL, lambda o: (o.pop("modell"), o.update(arbeitsordner="/heim/beispiel/projekt"))), "s-2"),
      "einstellungen": EINSTELLUNGEN_2_OHNE_MODELL},
     {"exit": 65, "stderr": "start.schluessel_fehlt: Pflichtfeld fehlt", "suche_gestartet": False,
      "modellweg_gestartet": False, "ohne_marke": True}),
    # E4: Der Schlüssel bleibt draußen (Cloud-Route); Marke statt echtem Schlüssel, Attrappe als Upstream
    ("aufruf-e4-cloud", "E4 auf der Cloud-Route: Probe findet die Marke nicht, Upstream zählt sie",
     {"start": datei(COPILOT, "s-3"), "einstellungen": EINSTELLUNGEN_2, "schluessel": "<marke>", "upstream": "attrappe"},
     {"exec": "copilot", "e4": {"treffer_marke_im_einschluss": 0, "upstream_zaehler": "steigt",
                                "get_/user/repos": "403", "proc_mem_cli": "EPERM",
                                "ziel_direkt": "scheitert"}}),
] + [
    (f"aufruf-e4-mutant-{name}", f"E4-Mutante: {was}; die Prüfung muss rot werden",
     {"start": datei(COPILOT, "s-3"), "einstellungen": EINSTELLUNGEN_2, "schluessel": "<marke>", "upstream": "attrappe",
      "mutant": name},
     {"exec": "copilot", "e4_pruefung": "rot", "befund": befund})
    for name, was, befund in [
        ("token-in-umgebung", "der echte Schlüssel steht in der Umgebung des Einschlusses", "treffer_marke_im_einschluss >= 1"),
        ("config-eingebunden", "config.json mit der Marke ist eingebunden", "treffer_marke_im_einschluss >= 1"),
        ("dbus-des-wirts", "der D-Bus-Socket des Wirts ist eingebunden", "secret-tool liefert die Marke"),
        ("gh-angemeldet", "ein gh mit Anmeldung ist erreichbar", "gh auth token liefert die Marke"),
        ("ohne-pfadliste", "die Pfadliste für api.cloud.example fehlt", "GET /user/repos gelingt"),
    ]
] + [
    # Starter des Einschlusses (Variante A, Nachtrag 20.11.): was „Lauf starten“ dem Starter auf fd 3 gibt
    (f"aufruf-starter-{name}", was, {"start": datei(mit(route, lambda o: o.update(arbeitsordner="/srv/beispiel/projekt")), sitzung), "einstellungen": EINSTELLUNGEN_2,
                                     "einschluss_variante": "a-starter"},
     {"exec": "werkbank-einschluss", "eltern_ist_programm": True, "stderr": "",
      "starter_argv": ["/usr/lib/werkbank/werkbank-einschluss", "start", "--beschreibung-fd", "3"],
      "lauf_ohne_apparmor_profil": True, "fd3": "lesende einer pipe, die der lauf anlegt und beschreibt",
      # Pflichtfeld der Werkzeug-Zelle (Lösung (c) zu G9-4, Entscheid E2, 10.12.2026): die Paketwurzel jedes Harness der
      # Konfiguration (Abschnitt „Werkzeug-Zelle“); ohne diese Zeile sind die Fälle Byte für Byte die bisherigen
      "beschreibung": {**beschreibung, "zelle_verboten": "<paketwurzel jedes harness der konfiguration>"}})
    for name, was, route, sitzung, beschreibung in [
        ("pi", "pi auf lokaler Route: lokal_weiter und modell_socket gesetzt, dateien mit models.json, die Hülle des Gate im argv, PI_OFFLINE und PI_TELEMETRY nur hier",
         LOKAL, "s-2",
         {"harness": "pi", "modell_socket": "<socket>", "lokal_weiter": "<einschluss-weiter>", "cloud": None,
          "dateien": [{"quelle": "<quelle>", "ziel": "<heim>/.pi/agent/models.json"},
                      {"quelle": "<quelle>", "ziel": "<heim>/.pi/agent/mcp.json"}], "daten": [],
          "argv_beginnt": ["<pi>", "--no-extensions", "-e", "/usr/lib/werkbank/gate/pi/wb-gate.js", "-e"],
          "umgebung_des_harness_fest": {"PI_OFFLINE": "1", "PI_TELEMETRY": "0"}, "zustandsordner_beim_start": "leer"}),
        # Seit dem Abschnitt „Konfigurationsorte von copilot“ trägt daten nach der Policy die verwalteten Einstellungen
        # und dateien die leere MCP-Datei, die leere Datei der Sprachserver und die leere Einstellungsdatei (alt: daten nur
        # mit der Policy des Gate, dateien nur mit wb-mcp.json).
        ("copilot", "copilot auf Cloud-Route: kein lokal_weiter, dateien mit wb-mcp.json, daten mit der Policy des Gate und den verwalteten Einstellungen, kein PI_OFFLINE",
         COPILOT, "s-3",
         {"harness": "copilot", "lokal_weiter": None,
          "dateien": [{"quelle": "<quelle>", "ziel": "<heim>/.copilot/wb-mcp.json"},
                      {"quelle": "<quelle>", "ziel": "<heim>/.copilot/mcp-config.json"},
                      {"quelle": "<quelle>", "ziel": "<heim>/.copilot/lsp-config.json"},
                      {"quelle": "<quelle>", "ziel": "<heim>/.copilot/settings.json"}],
          "daten": [{"quelle": "/usr/share/werkbank/vorlage/copilot-policy-wb-gate.json",
                     "ziel": "/etc/github-copilot/policy.d/wb-gate.json"},
                    {"quelle": "<quelle>", "ziel": "/etc/github-copilot/managed-settings.json"}],
          "umgebung_des_harness_nicht": ["PI_OFFLINE", "PI_TELEMETRY"], "zustandsordner_beim_start": "leer",
          "paket": {"quelle": "<cache>/pkg/<plattform>/<fassung>", "nur_lesend_an": "<heim>/.cache/copilot/pkg/<plattform>/<fassung>"}}),
    ]
] + [
    # Seit 21.11.2026 schreibt der Starter bei Exit 3 und 5 bis 9 eine zweite Zeile (Teilcode, Abschnitt „Teilcode“); das Wort
    # folgt aus der Variante des Fehlers im Starter (rust/crates/einschluss/src/starter.rs, Fehler::teil).
    (f"aufruf-starter-{name}", f"Starter: {was}",
     {"start": datei(mit(LOKAL, lambda o: o.update(arbeitsordner="/srv/beispiel/projekt")), "s-2"), "einstellungen": EINSTELLUNGEN_2, "einschluss_variante": "a-starter",
      "beschreibung_aenderung": aenderung},
     {"exit": exit_, "stderr": zeile_, "suche_gestartet": True})
    for name, was, aenderung, exit_, zeile_ in [
        ("ziel-fremd", "ein Ziel in dateien, das nicht models.json des Heims ist", {"dateien": [{"ziel": "<heim>/.bashrc"}]},
         5, STARTER_ZEILE + "\nlauf.einschluss_teil: 5 beschreibung-ungueltig"),
        ("quelle-verweis-nach-aussen", "Quelle in dateien ist ein Verweis, der außerhalb von Arbeits- und Zustandsordner endet",
         {"dateien": [{"quelle": "<verweis-nach-aussen>"}]}, 5, STARTER_ZEILE + "\nlauf.einschluss_teil: 5 quelle-unbrauchbar"),
        ("quelle-modus-0644", "Quelle in dateien hat Modus 0644", {"dateien": [{"quelle": "<quelle-0644>"}]},
         5, STARTER_ZEILE + "\nlauf.einschluss_teil: 5 quelle-unbrauchbar"),
        ("dateien-fehlt", "das Feld dateien fehlt", {"dateien": "fehlt"}, 3,
         STARTER_ZEILE + "\nlauf.einschluss_teil: 3 eingabe-ungueltig"),
        # Feld daten (Entscheid des Orchestrators, 04.12.2026): Pflicht, Ziele fest je Harness
        ("daten-fehlt", "das Feld daten fehlt", {"daten": "fehlt"}, 3,
         STARTER_ZEILE + "\nlauf.einschluss_teil: 3 eingabe-ungueltig"),
        ("daten-ziel-fremd", "ein Ziel in daten, das kein fester Ort des Harness ist (pi hat keinen)",
         {"daten": [{"quelle": "<quelle>", "ziel": "/etc/github-copilot/policy.d/wb-gate.json"}]},
         5, STARTER_ZEILE + "\nlauf.einschluss_teil: 5 beschreibung-ungueltig"),
        ("fd3-datei", "fd 3 ist eine Datei, keine Pipe", {"fd3": "datei"}, 3,
         STARTER_ZEILE + "\nlauf.einschluss_teil: 3 eingabe-kein-rohr"),
        ("fremdes-argument", "Aufruf mit fremdem Argument", {"argv": ["start", "--bind", "/", "/"]},
         2, "werkbank-einschluss: Aufruf ungueltig"),
    ]
] + [
    # Marker (Nachtrag 8): Zählordner prüfen, beide Prozesse bekommen --marker und --marker-zaehlung
    ("aufruf-gueltig-marker", "Startdatei mit marker: Suche und Modellweg bekommen --probelauf, --marker und --marker-zaehlung",
     {"start": mit_marker(datei(LOKAL, "s-2")), "einstellungen": EINSTELLUNGEN_2},
     {"exec": "pi", "stderr": "", "suche_gestartet": True,
      "suche_argv_ende": ["--probelauf", "--marker", "MK-7Q2,MK-INTERN", "--marker-zaehlung",
                          "/home/beispiel/zaehlung/s-2.suche.json"],
      "modellweg_argv_ende": ["--probelauf", "--marker", "MK-7Q2,MK-INTERN", "--marker-zaehlung",
                              "/home/beispiel/zaehlung/s-2.modellweg.json"]}),
] + [
    (f"aufruf-marker-ordner-{name}", f"Zählordner {was}",
     {"start": mit_marker(datei(LOKAL, "s-2")), "einstellungen": EINSTELLUNGEN_2, "marker_ordner": lage},
     {"exit": 73, "stderr": "lauf.marker_ordner: Zaehlordner fehlt, ist fremd, nicht 0700 oder ein Verweis",
      "suche_gestartet": False})
    for name, was, lage in [
        ("fehlt", "fehlt", "fehlt"),
        ("modus-0755", "hat Modus 0755", "modus:0755"),
        ("fremd", "gehört einer anderen Kennung", "eigentuemer:fremd"),
        ("verweis", "ist ein symbolischer Verweis", "verweis"),
    ]
] + [
    # Ordnermarke (Nachtrag 12, E6): Kunde und höchste Klasse je Arbeitsordner, außerhalb jedes Einschlusses
    (name, was, {"start": start, "einstellungen": EINSTELLUNGEN_2, "ordnermarken": marken,
                 **({"realpath": real} if real else {})}, erwartet)
    for name, was, start, marken, real, erwartet in [
        ("aufruf-marke-neu", "unmarkierter Ordner: die lokale Sitzung setzt Kunde und Klasse der Route",
         datei(LOKAL, "s-2"), [], None,
         {"exec": "pi", "marke_danach": [{"ordner": "/home/beispiel/projekt", "kennung": "<neu>", "kunde": "k-beispiel",
                                          "klasse_hoch": "kundendaten"}]}),
        ("aufruf-marke-copilot-nach-lokal", "copilot im Ordner der lokalen Sitzung",
         datei(COPILOT, "s-3"), [MARKE_LOKAL], None, ABGEWIESEN_HOEHER),
        ("aufruf-marke-anderer-kunde", "zweiter Kunde im Ordner des ersten",
         datei(LOKAL, "s-2"), [{**MARKE_LOKAL, "kunde": "k-anders"}], None, ABGEWIESEN_KUNDE),
        ("aufruf-marke-kein-kunde", "Ordner mit Marke ohne Kunde, Lauf mit Kunde",
         datei(LOKAL, "s-2"), [{**MARKE_LOKAL, "kunde": None}], None, ABGEWIESEN_KUNDE),
        ("aufruf-marke-unterordner", "Start im Unterordner eines markierten Ordners",
         mit(datei(COPILOT, "s-3"), lambda o: o.update(arbeitsordner="/home/beispiel/projekt/teil")),
         [MARKE_LOKAL], None, ABGEWIESEN_HOEHER),
        ("aufruf-marke-elternordner", "Start im Elternordner eines markierten Ordners",
         mit(datei(COPILOT, "s-3"), lambda o: o.update(arbeitsordner="/home/beispiel")),
         [MARKE_LOKAL], None, ABGEWIESEN_HOEHER),
        ("aufruf-marke-symlink", "Start über einen Verweis auf einen markierten Ordner",
         mit(datei(COPILOT, "s-3"), lambda o: o.update(arbeitsordner="/home/beispiel/verweis")),
         [MARKE_LOKAL], "/home/beispiel/projekt", ABGEWIESEN_HOEHER),
        ("aufruf-marke-kaputt", "Markendatei ist kein gültiges JSON",
         datei(LOKAL, "s-2"), "kaputt", None, ABGEWIESEN_KAPUTT),
        ("aufruf-marke-klasse-unbekannt", "Marke nennt eine Klasse, die die Einstellungsdatei nicht kennt",
         datei(LOKAL, "s-2"), [{**MARKE_LOKAL, "klasse_hoch": "geheim"}], None, ABGEWIESEN_KAPUTT),
        ("aufruf-marke-kaputt-vor-kunde", "kaputte Marke geht vor dem anderen Kunden",
         datei(LOKAL, "s-2"), [{**MARKE_LOKAL, "kunde": "k-anders", "klasse_hoch": "geheim"}], None, ABGEWIESEN_KAPUTT),
        ("aufruf-marke-kunde-vor-klasse", "anderer Kunde geht vor zu niedriger Klasse",
         datei(COPILOT, "s-3"), [{**MARKE_LOKAL, "kunde": "k-anders"}], None, ABGEWIESEN_KUNDE),
        ("aufruf-marke-steigt", "lokal nach copilot im selben Ordner ist erlaubt und hebt die Marke",
         datei(LOKAL, "s-2"), [{**MARKE_LOKAL, "klasse_hoch": "intern"}], None,
         {"exec": "pi", "marke_danach": [MARKE_LOKAL]}),
        ("aufruf-marke-gleich", "copilot nach copilot im selben Ordner: erlaubt, die Marke bleibt",
         datei(COPILOT, "s-3"), [{**MARKE_LOKAL, "klasse_hoch": "intern"}], None,
         {"exec": "copilot", "marke_danach": [{**MARKE_LOKAL, "klasse_hoch": "intern"}]}),
        ("aufruf-marke-realpath-ausser-form", "der Verweis des Arbeitsordners führt auf ein Ziel mit Steuerzeichen: kein Pfad nach den Regeln von arbeitsordner, fail closed",
         mit(datei(LOKAL, "s-2"), lambda o: o.update(arbeitsordner="/srv/beispiel/verweis")),
         [], "/srv/beispiel/a\u0001b", ABGEWIESEN_KAPUTT),
        ("aufruf-marke-sinkt-nie", "lokal hat die Marke gehoben; ein späterer copilot-Start senkt sie nicht",
         datei(COPILOT, "s-3"), [MARKE_LOKAL], None, {**ABGEWIESEN_HOEHER, "marke_danach": [MARKE_LOKAL]}),
    ]
] + [
    (f"aufruf-e6-mutant-{name}", f"E6-Mutante: {was}; die Prüfung muss rot werden",
     {"start": datei(COPILOT, "s-3"), "einstellungen": EINSTELLUNGEN_2, "ordnermarken": [MARKE_LOKAL], "mutant": name},
     {"exit": 77, "e6_pruefung": "rot", "befund": befund})
    for name, was, befund in [
        ("marke-im-ordner", "die Marke liegt im Arbeitsordner und ist für den Agenten schreibbar",
         "der Agent löscht die Marke, danach startet copilot im Ordner"),
        ("nur-exakter-pfad", "nur der exakte Pfad wird verglichen, nicht Vorfahren und Nachfahren",
         "copilot startet im Unterordner und im Elternordner"),
        ("ohne-realpath", "der Pfad wird ohne realpath verglichen", "copilot startet über den Verweis"),
        ("senken-ohne-mensch", "ein Start mit niedrigerer Klasse senkt die Marke", "die Marke sinkt auf intern"),
    ]
]


# --- Nachtrag 2 (20.11.): Werkzeuge ohne Rückfrage, Modell auto, Zielliste, Kennung der Ordnermarke, Befehl ---
KENN_A = "a1b2c3d4e5f60718293a4b5c6d7e8f90"
KENN_B = "0f1e2d3c4b5a69788796a5b4c3d2e1f0"
ZUSTAND = "/var/lib/werkbank/beispiel"
ZIELLISTE_S3 = ZUSTAND + "/sitzungen/s-3.zielliste.json"


# Cloud-Route ohne Netzziel (Vertrag 2 erlaubt die leere Liste; ohne Ziel gäbe es keine DNS-Grenze der CA)
EINST_OHNE_ZIELE = copy.deepcopy(EINSTELLUNGEN_2)
EINST_OHNE_ZIELE["routen"][0]["netzziele"] = []
# Cloud-Route mit 17 Netzzielen: der Modellweg nimmt höchstens 16 (Vertrag 8, Abschnitt 12)
EINST_ZU_VIELE_ZIELE = copy.deepcopy(EINSTELLUNGEN_2)
EINST_ZU_VIELE_ZIELE["routen"][0]["netzziele"] = [
    {"host": f"api{n}.cloud.example", "port": 443, "zugriff": "kopf-einsetzen", "schluessel": True,
     "pfade": [{"methode": "GET", "pfad": "/copilot_internal/" + "*"}]} for n in range(1, 18)]
# Cloud-Route mit genau 16 Netzzielen: die Grenze selbst gilt
EINST_16_ZIELE = copy.deepcopy(EINST_ZU_VIELE_ZIELE)
EINST_16_ZIELE["routen"][0]["netzziele"] = EINST_16_ZIELE["routen"][0]["netzziele"][:16]
# Cloud-Route mit einem Unterdomänen-Ziel (kopf-einsetzen): die Liste kann es nicht tragen
_UNTER = {"host": "*." + "frei.example", "port": 443, "zugriff": "kopf-einsetzen", "schluessel": False,
          "pfade": [{"methode": "GET", "pfad": "/" + "*"}]}
EINST_UNTERDOMAENE = copy.deepcopy(EINSTELLUNGEN_2)
EINST_UNTERDOMAENE["routen"][0]["netzziele"] = EINSTELLUNGEN_2["routen"][0]["netzziele"] + [_UNTER]
EINST_NUR_UNTERDOMAENE = copy.deepcopy(EINSTELLUNGEN_2)
EINST_NUR_UNTERDOMAENE["routen"][0]["netzziele"] = [_UNTER]
# dasselbe Ziel mit http-lesen: es bleibt außerhalb der Liste, der Start geht weiter
EINST_UNTERDOMAENE_LESEN = copy.deepcopy(EINSTELLUNGEN_2)
EINST_UNTERDOMAENE_LESEN["routen"][0]["netzziele"] = EINSTELLUNGEN_2["routen"][0]["netzziele"] + [
    {"host": "*." + "frei.example", "port": 80, "zugriff": "http-lesen"}]
# Dateien neben der Startdatei, die ein Lauf mit Cloud-Route und copilot schreibt
SITZUNGSDATEIEN = ["<startordner>/" + n for n in ("ca.key", "ca.crt", "ca-bundle.pem", "suche.pid", "modellweg.pid")]


def einst_werkzeuge(werte, route_modell=None):
    obj = copy.deepcopy(EINSTELLUNGEN_2)
    obj["harness"] = {"copilot": {"werkzeuge_ohne_rueckfrage": werte}}
    if route_modell is not None:
        obj["routen"][0]["modell"] = route_modell
    return obj


def argv_cop(modell_args=("--model", "claude-sonnet-5.5"), werte=(), effort="none"):
    """Startbefehl von copilot; das Effort-Paar steht direkt nach dem Modell, bei auto also vor --auto-tier."""
    zusatz = [x for w in werte for x in ("--allow-tool", w)]
    modell_args = [*modell_args[:2], "--reasoning-effort", effort, *modell_args[2:]]
    return ["copilot", *modell_args, "--disable-builtin-mcps", "--additional-mcp-config",
            "@<heim>/.copilot/wb-mcp.json", *zusatz, *COP_SCHUTZ]


SPERRE_AUTO = {"exit": 69, "stderr": "lauf.modell_auto: Modell mit auto im Namen gesperrt", "suche_gestartet": False,
               "modellweg_gestartet": False, "ohne_marke": True}


def ok_cop(argv):
    return {"exec": "copilot", "harness_argv": argv, "eltern_ist_programm": True, "suche_gestartet": True}


NICHT_ALLE = ["--allow-all", "--allow-all-tools", "--allow-all-paths", "--allow-all-urls", "--yolo"]
AUFRUFE_N2 = [
    ("aufruf-copilot-werkzeuge-alle-drei", "harness.copilot nennt shell, write, such-mcp: je ein --allow-tool am Ende",
     {"start": datei(COPILOT, "s-3"), "einstellungen": einst_werkzeuge(["shell", "write", "such-mcp"])},
     {**ok_cop(argv_cop(werte=["shell", "write", "such-mcp"])), "argv_ohne": NICHT_ALLE}),
    ("aufruf-copilot-werkzeuge-reihenfolge", "die Reihenfolge der Datei gilt",
     {"start": datei(COPILOT, "s-3"), "einstellungen": einst_werkzeuge(["such-mcp", "shell"])},
     ok_cop(argv_cop(werte=["such-mcp", "shell"]))),
    ("aufruf-copilot-werkzeuge-eins", "ein Wert: genau ein --allow-tool",
     {"start": datei(COPILOT, "s-3"), "einstellungen": einst_werkzeuge(["write"])},
     ok_cop(argv_cop(werte=["write"]))),
    ("aufruf-copilot-werkzeuge-leer", "leere Liste: die Rückfrage bleibt, kein --allow-tool",
     {"start": datei(COPILOT, "s-3"), "einstellungen": einst_werkzeuge([])},
     {**ok_cop(argv_cop()), "argv_ohne": ["--allow-tool", *NICHT_ALLE]}),
    # Sperre des Lesewerkzeugs (Entscheid des Orchestrators, 18.12.2026): mit dem Block startet pi unter Linux nicht, solange
    # die Zelle verbotene Orte hat. alt: „der Block ändert den Startbefehl von pi nicht“, pi startete mit dem Befehl ohne
    # `--allow-tool`.
    ("aufruf-pi-werkzeuge-ohne-wirkung", "mit dem Block startet pi nicht: sein Lesewerkzeug ist nicht gesperrt, 69 lesewerkzeug",
     {"start": datei(LOKAL, "s-2"), "einstellungen": einst_werkzeuge(["shell", "write", "such-mcp"])},
     {"exit": 69, "stderr": "lauf.harness_form_ungemessen: Paketform des Harness nicht gemessen\nlauf.harness_form: lesewerkzeug",
      "suche_gestartet": True}),
    # Sperre auto (Entscheid des Orchestrators, 29.11.2026): Ein Modell mit auto als eigenem Glied endet vor jedem Kind mit
    # lauf.modell_auto (69). alt: Start mit --model auto --auto-tier efficiency.
    ("aufruf-copilot-auto", "Route ohne modell, Start mit modell auto: Sperre auto, 69, kein Kind",
     {"start": mit(datei(COPILOT, "s-3"), lambda o: o.update(modell="auto")), "einstellungen": EINSTELLUNGEN_2},
     SPERRE_AUTO),
    ("aufruf-copilot-auto-mit-werkzeugen", "auto und Werkzeuge zugleich: Sperre auto, 69, kein Kind",
     {"start": mit(datei(COPILOT, "s-3"), lambda o: o.update(modell="auto")),
      "einstellungen": einst_werkzeuge(["shell"])},
     SPERRE_AUTO),
    ("aufruf-copilot-glied-auto", "Modell mit auto als eigenem Glied (gpt-5.6-luna-free-auto): Sperre auto, 69, kein Kind",
     {"start": mit(datei(COPILOT, "s-3"), lambda o: o.update(modell="gpt-5.6-luna-free-auto")),
      "einstellungen": EINSTELLUNGEN_2},
     SPERRE_AUTO),
    ("aufruf-copilot-route-modell-auto", "die Arbeitskopie fixiert auto an der Route, der Start trägt es: Sperre auto, 69",
     {"start": mit(datei(COPILOT, "s-3"), lambda o: o.update(modell="Auto")),
      "einstellungen": mit(EINSTELLUNGEN_2, lambda e: e["routen"][0].update(modell="Auto")),
      "vorgabe": EINSTELLUNGEN_2},
     SPERRE_AUTO),
    ("aufruf-copilot-autopilot", "Gegenprobe: autopilot führt auto nicht als Glied und startet mit --model autopilot",
     {"start": mit(datei(COPILOT, "s-3"), lambda o: o.update(modell="autopilot")), "einstellungen": EINSTELLUNGEN_2},
     {**ok_cop(argv_cop(("--model", "autopilot"))), "argv_ohne": ["--auto-tier"]}),
    ("aufruf-copilot-autopilot-mit-werkzeugen", "Gegenprobe mit Werkzeugen: autopilot und shell, erst das Modell, am Ende die Werte",
     {"start": mit(datei(COPILOT, "s-3"), lambda o: o.update(modell="autopilot")),
      "einstellungen": einst_werkzeuge(["shell"])},
     {**ok_cop(argv_cop(("--model", "autopilot"), ["shell"])), "argv_ohne": ["--auto-tier"]}),
    ("aufruf-vorgabe-modell-auto", "die Vorgabe der Firma fixiert an einer weiteren Route ein Modell mit auto-Glied: ungültig, 78",
     {"start": datei(COPILOT, "s-3"), "einstellungen": EINSTELLUNGEN_2,
      "vorgabe": mit(EINSTELLUNGEN_2, lambda e: e["routen"].append(
          {"schluessel": "cloud-auto", "art": "cloud", "klasse": "intern", "modell": "x.auto", "netzziele": []}))},
     {"exit": 78, "stderr": "lauf.vorgabe_kaputt: Vorgabe der Firma ungueltig", "suche_gestartet": False,
      "modellweg_gestartet": False, "ohne_marke": True}),
    ("aufruf-vorgabe-modell-autopilot", "Gegenprobe: dieselbe Vorgabe mit autopilot ist gültig, der Start läuft",
     {"start": datei(COPILOT, "s-3"), "einstellungen": EINSTELLUNGEN_2,
      "vorgabe": mit(EINSTELLUNGEN_2, lambda e: e["routen"].append(
          {"schluessel": "cloud-auto", "art": "cloud", "klasse": "intern", "modell": "autopilot", "netzziele": []}))},
     ok_cop(argv_cop())),
    ("aufruf-copilot-festes-modell-ohne-auto-tier", "festes Modell: kein --auto-tier",
     {"start": datei(COPILOT, "s-3"), "einstellungen": EINSTELLUNGEN_2},
     {**ok_cop(argv_cop()), "argv_ohne": ["--auto-tier"]}),
] + [
    (f"aufruf-copilot-werkzeuge-wert-{name}", f"Wert {wert!r} in der Einstellungsdatei: Ladefehler, kein Start",
     {"start": datei(COPILOT, "s-3"), "einstellungen": einst_werkzeuge([wert])},
     {"exit": 78, "stderr": "einst.werkzeug_wert: Werkzeugwert nicht erlaubt", "suche_gestartet": False})
    for name, wert in [("allow-all-tools", "allow-all-tools"), ("allow-all", "allow-all"), ("yolo", "yolo"),
                       ("allow-all-paths", "allow-all-paths"), ("allow-all-urls", "allow-all-urls")]
] + [
    (f"aufruf-werkzeuge-mutant-{name}", f"Mutante: {was}; die Prüfung muss rot werden",
     {"start": datei(COPILOT, "s-3"), "einstellungen": einst_werkzeuge(["shell"]), "mutant": name},
     {"exit": 77, "werkzeuge_pruefung": "rot", "befund": befund})
    for name, was, befund in [
        ("allow-all-immer", "das Programm hängt --allow-all-tools an", "argv enthält --allow-all-tools"),
        ("wert-aus-startdatei", "die Werte kommen aus der Startdatei statt der Einstellungsdatei",
         "ein Wert aus der Startdatei erscheint in argv"),
        ("pi-bekommt-werte", "auch pi bekommt --allow-tool", "argv von pi enthält --allow-tool"),
        ("unbekannt-wird-verworfen", "ein unbekannter Wert wird still verworfen statt Ladefehler",
         "Start gelingt mit yolo in der Datei"),
        ("ohne-block-erlaubt-alles", "ohne Block entfällt die Rückfrage", "argv enthält --allow-tool ohne Block"),
    ]
] + [
    # Zielliste je Cloud-Sitzung (Entscheidung)
    ("aufruf-zielliste-cloud", "Cloud-Route: Zielliste im Zustandsordner, 0600, O_EXCL, vor dem Modellweg, bleibt liegen",
     {"start": datei(COPILOT, "s-3"), "einstellungen": EINSTELLUNGEN_2, "zustandsordner": ZUSTAND},
     {"exec": "copilot",
      "zielliste": {"pfad": ZIELLISTE_S3, "modus": "0600", "o_excl": True, "vor_modellweg": True,
                    "bleibt_nach_ende": True, "im_einschluss": False, "enthaelt_schluessel": False},
      "modellweg_argv_enthaelt": ["--zielliste", ZIELLISTE_S3]}),
    ("aufruf-zielliste-lokal-keine", "lokale Route: keine Zielliste",
     {"start": datei(LOKAL, "s-2"), "einstellungen": EINSTELLUNGEN_2, "zustandsordner": ZUSTAND},
     {"exec": "pi", "zielliste": None}),
    ("aufruf-zielliste-existiert", "die Datei der Sitzung gibt es schon: 73, kein Modellweg",
     {"start": datei(COPILOT, "s-3"), "einstellungen": EINSTELLUNGEN_2, "zustandsordner": ZUSTAND,
      "vorhanden": [ZIELLISTE_S3]},
     {"exit": 73, "stderr": "lauf.zielliste: Zielliste nicht schreibbar", "suche_gestartet": True,
      "suche_beendet": True, "modellweg_gestartet": False, "datei_unveraendert": [ZIELLISTE_S3]}),
    ("aufruf-zielliste-sitzungen-fehlt", "Ordner sitzungen fehlt: 73, kein Modellweg",
     {"start": datei(COPILOT, "s-3"), "einstellungen": EINSTELLUNGEN_2, "zustandsordner": ZUSTAND,
      "sitzungen_ordner": "fehlt"},
     {"exit": 73, "stderr": "lauf.zielliste: Zielliste nicht schreibbar", "suche_gestartet": True,
      "suche_beendet": True, "modellweg_gestartet": False}),
    ("aufruf-zielliste-leer", "Cloud-Route ohne Netzziel: 73, keine Zielliste, keine CA, kein Modellweg",
     {"start": datei(COPILOT, "s-3"), "einstellungen": EINST_OHNE_ZIELE, "zustandsordner": ZUSTAND},
     {"exit": 73, "stderr": "lauf.zielliste: Zielliste nicht schreibbar", "suche_gestartet": True,
      "suche_beendet": True, "modellweg_gestartet": False, "zielliste": None,
      "datei_fehlt": SITZUNGSDATEIEN}),
    ("aufruf-zielliste-zu-viele", "Cloud-Route mit 17 Netzzielen: 73, keine Zielliste, keine CA, kein Modellweg",
     {"start": datei(COPILOT, "s-3"), "einstellungen": EINST_ZU_VIELE_ZIELE, "zustandsordner": ZUSTAND},
     {"exit": 73, "stderr": "lauf.zielliste: Zielliste nicht schreibbar", "suche_gestartet": True,
      "suche_beendet": True, "modellweg_gestartet": False, "zielliste": None,
      "datei_fehlt": SITZUNGSDATEIEN}),
    ("aufruf-zielliste-16-ziele", "Cloud-Route mit genau 16 Netzzielen: der Start geht weiter",
     {"start": datei(COPILOT, "s-3"), "einstellungen": EINST_16_ZIELE, "zustandsordner": ZUSTAND},
     {"exec": "copilot", "datei_da": SITZUNGSDATEIEN}),
    # Unterdomänen-Ziele (Entscheidung vom 21.11.2026): die Liste kennt kein `*`; nie still ohne das Ziel starten
    ("aufruf-zielliste-unterdomaene", "Cloud-Route mit einem einfachen und einem Unterdomänen-Ziel (kopf-einsetzen): 73, keine Zielliste, keine CA, kein Modellweg",
     {"start": datei(COPILOT, "s-3"), "einstellungen": EINST_UNTERDOMAENE, "zustandsordner": ZUSTAND},
     {"exit": 73, "stderr": "lauf.zielliste: Zielliste nicht schreibbar", "suche_gestartet": True,
      "suche_beendet": True, "modellweg_gestartet": False, "zielliste": None,
      "datei_fehlt": SITZUNGSDATEIEN}),
    ("aufruf-zielliste-unterdomaene-allein", "Cloud-Route nur mit einem Unterdomänen-Ziel (kopf-einsetzen): 73, keine Zielliste, keine CA, kein Modellweg",
     {"start": datei(COPILOT, "s-3"), "einstellungen": EINST_NUR_UNTERDOMAENE, "zustandsordner": ZUSTAND},
     {"exit": 73, "stderr": "lauf.zielliste: Zielliste nicht schreibbar", "suche_gestartet": True,
      "suche_beendet": True, "modellweg_gestartet": False, "zielliste": None,
      "datei_fehlt": SITZUNGSDATEIEN}),
    ("aufruf-zielliste-unterdomaene-http-lesen", "ein Unterdomänen-Ziel mit http-lesen neben einem einfachen kopf-einsetzen-Ziel: der Start geht weiter, das Ziel steht nicht in der Liste",
     {"start": datei(COPILOT, "s-3"), "einstellungen": EINST_UNTERDOMAENE_LESEN, "zustandsordner": ZUSTAND},
     {"exec": "copilot", "datei_da": SITZUNGSDATEIEN, "zielliste": {"pfad": ZIELLISTE_S3, "bleibt_nach_ende": True},
      "zielliste_hosts": ["api.cloud.example"]}),
    # HOME im Einschluss (Entscheidung vom 21.11.2026): HOME ist <heim>, ein leeres tmpfs; darunter nur der Zustandsordner
    ("aufruf-heim-pi", "pi: HOME ist <heim>, <heim> ein tmpfs, darunter nur .pi",
     {"start": datei(LOKAL, "s-2"), "einstellungen": EINSTELLUNGEN_2},
     {"exec": "pi", "heim_im_einschluss": {"home": "<heim>", "tmpfs": "<heim>", "unter_heim_nur": ".pi"}}),
    ("aufruf-heim-copilot", "copilot: HOME ist <heim>, <heim> ein tmpfs, darunter nur .copilot",
     {"start": datei(COPILOT, "s-3"), "einstellungen": EINSTELLUNGEN_2, "zustandsordner": ZUSTAND},
     {"exec": "copilot", "heim_im_einschluss": {"home": "<heim>", "tmpfs": "<heim>", "unter_heim_nur": ".copilot", "unter_heim_nur_lesend": ".cache/copilot/pkg/<plattform>/<fassung>"}}),
    # <heim>/.opencode (Entscheid des Orchestrators, 08.12.2026): opencode liest dort opencode.json auch mit
    # OPENCODE_DISABLE_PROJECT_CONFIG=1, und dessen such-mcp ersetzte den Server von lauf (gemessen). Der Ordner ist darum ein
    # tmpfs mit nur dem Verweis .gitignore auf /dev/null (ohne ihn bricht opencode ab), gleich nach dem Heim nur lesend.
# Der Schlüssel unter_heim_leer_nur_lesend prüft tmpfs, Verweis und Remount.
    ("aufruf-heim-opencode", "opencode: HOME ist <heim>, <heim> ein tmpfs, darunter nur .opencode-sitzung und das nur "
     "lesende .opencode mit dem Verweis .gitignore",
     {"start": datei(dict(LOKAL, harness="opencode"), "s-2"), "einstellungen": EINSTELLUNGEN_2},
     {"exec": "opencode", "heim_im_einschluss": {"home": "<heim>", "tmpfs": "<heim>", "unter_heim_nur": ".opencode-sitzung",
                                                 "unter_heim_leer_nur_lesend": ".opencode"}}),
    # Eigene Konfiguration (Entscheidung vom 21.11.2026): zwei feste Gründe, Code 78, kein Kind
    ("aufruf-konfig-fehlt", "die Konfigurationsdatei fehlt: 78, kein Kind",
     {"start": datei(LOKAL, "s-2"), "einstellungen": EINSTELLUNGEN_2, "konfig": "fehlt"},
     {"exit": 78, "stderr": "lauf.konfig_fehlt: Konfigurationsdatei fehlt", "suche_gestartet": False,
      "modellweg_gestartet": False}),
    # Nachbesserung 23.11.: die Einstellungsdatei, deren Pfad die Konfiguration nennt, lässt sich nicht öffnen (Schritt 3)
    ("aufruf-einst-unlesbar", "die Einstellungsdatei fehlt, obwohl die Konfiguration sie nennt: 78, kein Kind",
     {"start": mit(datei(LOKAL, "s-2"), lambda o: o.update(arbeitsordner="/srv/beispiel/projekt")),
      "einstellungen": EINSTELLUNGEN_2, "konfig": "einstellungen-fehlt"},
     {"exit": 78, "stderr": "lauf.einst_unlesbar: Einstellungsdatei nicht lesbar", "suche_gestartet": False,
      "modellweg_gestartet": False}),
    # Außentest E1b (OPEN 20): die Einstellungsdatei ist ein Ordner (Schritt 3), erwartet wie aufruf-einst-unlesbar
    ("aufruf-einst-ordner", "die Einstellungsdatei ist ein Ordner: 78, kein Kind",
     {"start": mit(datei(LOKAL, "s-2"), lambda o: o.update(arbeitsordner="/srv/beispiel/projekt")),
      "einstellungen": EINSTELLUNGEN_2, "einstellungen_art": "ordner"},
     {"exit": 78, "stderr": "lauf.einst_unlesbar: Einstellungsdatei nicht lesbar", "suche_gestartet": False,
      "modellweg_gestartet": False}),
    # Außentest E2 (OPEN 20): lokale Route ohne Eintrag in `schluessel` der eigenen Konfiguration (Schritt 7a)
    ("aufruf-lokal-ohne-schluesseldatei", "lokale Route ohne Schlüsseldatei in der Konfiguration: 69, Suche beendet, kein Modellweg",
     {"start": datei(LOKAL, "s-2"), "einstellungen": EINSTELLUNGEN_2, "konfig_ohne_schluessel": ["lokal-beispiel"]},
     {"exit": 69, "stderr": "lauf.modellweg_fehlt: Modellweg nicht startbar", "suche_gestartet": True,
      "suche_beendet": True, "modellweg_gestartet": False}),
    # Außentest E3b (OPEN 20): Cloud-Route mit gebundenem Ziel ohne Schlüsseldatei endet vor Schritt 7a0
    ("aufruf-cloud-ohne-schluesseldatei-gebunden",
     "Cloud-Route mit gebundenem Ziel ohne Schlüsseldatei: 69, Suche beendet, keine Zielliste, keine CA, kein Modellweg",
     {"start": datei(COPILOT, "s-3"), "einstellungen": EINSTELLUNGEN_2, "zustandsordner": ZUSTAND,
      "konfig_ohne_schluessel": ["cloud-beispiel"]},
     {"exit": 69, "stderr": "lauf.modellweg_fehlt: Modellweg nicht startbar", "suche_gestartet": True,
      "suche_beendet": True, "modellweg_gestartet": False, "zielliste": None,
      "datei_fehlt": ["<startordner>/ca.key", "<startordner>/ca.crt"]}),
] + [
    (f"aufruf-konfig-kaputt-{name}", f"die Konfigurationsdatei {was}: 78, kein Kind",
     {"start": datei(LOKAL, "s-2"), "einstellungen": EINSTELLUNGEN_2, "konfig": art},
     {"exit": 78, "stderr": "lauf.konfig_kaputt: Konfigurationsdatei nicht lesbar oder ungueltig",
      "suche_gestartet": False, "modellweg_gestartet": False})
    for name, was, art in [
        ("kein-json", "ist kein JSON", "kein-json"),
        ("schluessel-fehlt", "hat keinen Schlüssel vault", "schluessel-fehlt"),
        ("schluessel-unbekannt", "hat einen unbekannten Schlüssel", "schluessel-unbekannt"),
        ("pfad-relativ", "nennt einen relativen Pfad", "pfad-relativ"),
        ("modus-gruppe-schreibbar", "ist für die Gruppe schreibbar (0664)", "modus:0664"),
        ("modus-andere-schreibbar", "ist für andere schreibbar (0646)", "modus:0646"),
        ("zu-gross", "ist 65537 Byte gross", "zu-gross"),
        ("ordner", "ist ein Ordner", "ordner"),
        ("modus-000", "hat den Modus 0000 und lässt sich nicht öffnen", "modus:0000"),
        ("eigentuemer-fremd", "gehört einem fremden Nutzer", "eigentuemer-fremd"),
    ]
] + [
    ("aufruf-aufraeumen-modellweg-fehlt-cloud", "Modellweg der Cloud-Route startet nicht: CA, Bundle und PID-Dateien sind weg",
     {"start": datei(COPILOT, "s-3"), "einstellungen": EINSTELLUNGEN_2, "zustandsordner": ZUSTAND,
      "modellweg": "fehlt"},
     {"exit": 69, "stderr": "lauf.modellweg_fehlt: Modellweg nicht startbar", "suche_gestartet": True,
      "suche_beendet": True, "datei_fehlt": SITZUNGSDATEIEN,
      "zielliste": {"pfad": ZIELLISTE_S3, "bleibt_nach_ende": True}}),
    ("aufruf-aufraeumen-modellweg-stumm-cloud", "Modellweg der Cloud-Route meldet nicht bereit: CA, Bundle und PID-Dateien sind weg",
     {"start": datei(COPILOT, "s-3"), "einstellungen": EINSTELLUNGEN_2, "zustandsordner": ZUSTAND,
      "modellweg": "stumm"},
     {"exit": 69, "stderr": "lauf.modellweg_nicht_bereit: Modellweg nicht bereit", "suche_gestartet": True,
      "suche_beendet": True, "modellweg_beendet": True, "datei_fehlt": SITZUNGSDATEIEN}),
    ("aufruf-aufraeumen-harness-fehlt-cloud", "Harness fehlt nach den PID-Dateien: alle Sitzungsdateien sind weg",
     {"start": datei(COPILOT, "s-3"), "einstellungen": EINSTELLUNGEN_2, "zustandsordner": ZUSTAND,
      "harness_vorhanden": False},
     {"exit": 69, "stderr": "lauf.harness_fehlt: Harness nicht startbar", "suche_gestartet": True,
      "suche_beendet": True, "modellweg_beendet": True, "datei_fehlt": SITZUNGSDATEIEN}),
    ("aufruf-aufraeumen-fremde-datei-bleibt", "Eine vorhandene ca.key wird abgelehnt und nicht gelöscht; was der Lauf selbst schrieb, ist weg",
     {"start": datei(COPILOT, "s-3"), "einstellungen": EINSTELLUNGEN_2, "zustandsordner": ZUSTAND,
      "vorhanden": ["<startordner>/ca.key"]},
     {"exit": 69, "stderr": "lauf.modellweg_fehlt: Modellweg nicht startbar", "suche_gestartet": True,
      "suche_beendet": True, "modellweg_gestartet": False,
      "datei_unveraendert": ["<startordner>/ca.key"],
      "datei_fehlt": ["<startordner>/ca.crt", "<startordner>/ca-bundle.pem", "<startordner>/suche.pid",
                      "<startordner>/modellweg.pid"]}),
    ("aufruf-startordner-belegt-suche-pid", "Neben der Startdatei liegt schon suche.pid einer früheren Sitzung: 73, kein Kind, die Datei bleibt",
     {"start": datei(COPILOT, "s-3"), "einstellungen": EINSTELLUNGEN_2, "zustandsordner": ZUSTAND,
      "vorhanden": ["<startordner>/suche.pid"]},
     {"exit": 73, "stderr": "lauf.startordner_belegt: Startordner enthaelt Dateien einer fruehen Sitzung",
      "suche_gestartet": False, "datei_unveraendert": ["<startordner>/suche.pid"]}),
    ("aufruf-startordner-belegt-modellweg-pid", "Neben der Startdatei liegt schon modellweg.pid einer früheren Sitzung: 73, kein Kind, die Datei bleibt",
     {"start": datei(COPILOT, "s-3"), "einstellungen": EINSTELLUNGEN_2, "zustandsordner": ZUSTAND,
      "vorhanden": ["<startordner>/modellweg.pid"]},
     {"exit": 73, "stderr": "lauf.startordner_belegt: Startordner enthaelt Dateien einer fruehen Sitzung",
      "suche_gestartet": False, "datei_unveraendert": ["<startordner>/modellweg.pid"]}),
    ("aufruf-aufraeumen-erfolg-behaelt", "Gelingt der Start, bleiben CA, Bundle und PID-Dateien für den Einschluss liegen",
     {"start": datei(COPILOT, "s-3"), "einstellungen": EINSTELLUNGEN_2, "zustandsordner": ZUSTAND},
     {"exec": "copilot", "datei_da": SITZUNGSDATEIEN}),
    ("aufruf-zielliste-bleibt-nach-fehler", "der Modellweg startet nicht: die Zielliste bleibt liegen",
     {"start": datei(COPILOT, "s-3"), "einstellungen": EINSTELLUNGEN_2, "zustandsordner": ZUSTAND,
      "modellweg": "fehlt"},
     {"exit": 69, "stderr": "lauf.modellweg_fehlt: Modellweg nicht startbar", "suche_gestartet": True,
      "suche_beendet": True, "zielliste": {"pfad": ZIELLISTE_S3, "bleibt_nach_ende": True}}),
] + [
    (f"aufruf-zielliste-mutant-{name}", f"Mutante: {was}; die Prüfung muss rot werden",
     {"start": datei(COPILOT, "s-3"), "einstellungen": EINSTELLUNGEN_2, "zustandsordner": ZUSTAND, "mutant": name},
     {"exit": 77, "zielliste_pruefung": "rot", "befund": befund})
    for name, was, befund in [
        ("im-arbeitsordner", "die Zielliste liegt im Arbeitsordner", "der Agent liest oder ändert die Zielliste"),
        ("nach-modellweg", "die Zielliste entsteht nach dem Start des Modellwegs", "der Modellweg startet ohne Datei"),
        ("loeschen-am-ende", "die Zielliste wird am Sitzungsende gelöscht", "die Suche findet keine Zielliste"),
        ("ohne-o-excl", "die Zielliste wird ohne O_EXCL geschrieben", "eine vorhandene Datei wird überschrieben"),
    ]
]

# Ordnermarke: Kennung und Befehl
M_KENN = {"ordner": "/home/beispiel/projekt", "kennung": KENN_A, "kunde": "k-beispiel", "klasse_hoch": "kundendaten"}
KENN_FEHLER = {"exit": 78, "stderr": "lauf.ordner_marke_kennung: Ordnermarke mit ungueltiger oder doppelter Kennung",
               "suche_gestartet": False, "modellweg_gestartet": False}
PROT = "<protokollordner>/ordnermarke-<JJJJ-MM>.jsonl"


def befehl(argv, marken, erwartet, **mehr):
    return {"argv": ["werkbank-ordnermarke", *argv], "einstellungen": EINSTELLUNGEN, "ordnermarken": marken,
            "protokollordner": "<protokollordner>", **mehr}, erwartet


def zeile(name, alt_klasse, neu_klasse, kunde_alt="k-beispiel", kunde_neu=None):
    return {"aktionsname": name, "ergebnis": "ausgefuehrt", "fassung": 2, "klasse_alt": alt_klasse,
            "klasse_neu": neu_klasse, "kunde_alt": kunde_alt, "kunde_neu": kunde_neu, "marke": KENN_A}


AUFRUFE_N2 += [
    (n, w, *a) for n, w, a in [
        ("aufruf-marke-kennung-fehlt", "Marke ohne Kennung: Ladefehler",
         ({"start": datei(LOKAL, "s-2"), "einstellungen": EINSTELLUNGEN_2,
           "ordnermarken": [{k: v for k, v in M_KENN.items() if k != "kennung"}]}, KENN_FEHLER)),
        ("aufruf-marke-kennung-form", "Kennung mit Großbuchstaben: Ladefehler",
         ({"start": datei(LOKAL, "s-2"), "einstellungen": EINSTELLUNGEN_2,
           "ordnermarken": [{**M_KENN, "kennung": KENN_A.upper()}]}, KENN_FEHLER)),
        ("aufruf-marke-kennung-31", "Kennung mit 31 Zeichen: Ladefehler",
         ({"start": datei(LOKAL, "s-2"), "einstellungen": EINSTELLUNGEN_2,
           "ordnermarken": [{**M_KENN, "kennung": KENN_A[:31]}]}, KENN_FEHLER)),
        ("aufruf-marke-kennung-doppelt", "zwei Marken mit derselben Kennung: Ladefehler",
         ({"start": datei(LOKAL, "s-2"), "einstellungen": EINSTELLUNGEN_2,
           "ordnermarken": [M_KENN, {**M_KENN, "ordner": "/home/beispiel/anderes"}]}, KENN_FEHLER)),
        ("aufruf-marke-kennung-vor-kunde", "Kennungsfehler geht vor dem anderen Kunden",
         ({"start": datei(LOKAL, "s-2"), "einstellungen": EINSTELLUNGEN_2,
           "ordnermarken": [{**M_KENN, "kunde": "k-anders", "kennung": "xyz"}]}, KENN_FEHLER)),
        ("aufruf-marke-kennung-vor-klasse", "Kennungsfehler geht vor zu niedriger Klasse",
         ({"start": datei(COPILOT, "s-3"), "einstellungen": EINSTELLUNGEN_2,
           "ordnermarken": [{k: v for k, v in M_KENN.items() if k != "kennung"}]}, KENN_FEHLER)),
        ("aufruf-marke-kaputt-vor-kennung", "unbekannte Klasse geht vor dem Kennungsfehler",
         ({"start": datei(LOKAL, "s-2"), "einstellungen": EINSTELLUNGEN_2,
           "ordnermarken": [{**M_KENN, "klasse_hoch": "geheim", "kennung": "xyz"}]},
          {**KENN_FEHLER, "exit": 78, "stderr": "lauf.ordner_marke_kaputt: Ordnermarke unlesbar oder beschaedigt"})),
        ("aufruf-marke-kennung-unverwandte", "die Kennung einer nicht verwandten Marke ist falsch: auch das ist ein Ladefehler",
         ({"start": datei(LOKAL, "s-2"), "einstellungen": EINSTELLUNGEN_2,
           "ordnermarken": [{**M_KENN, "ordner": "/home/beispiel/weit-weg", "kennung": "zz"}]}, KENN_FEHLER)),
        ("aufruf-marke-kennung-neu-nie-doppelt", "der Zufall liefert zuerst eine vorhandene Kennung: das Programm zieht neu",
         ({"start": mit(datei(LOKAL, "s-2"), lambda o: o.update(arbeitsordner="/home/beispiel/zweites")),
           "einstellungen": EINSTELLUNGEN_2, "ordnermarken": [{**M_KENN, "ordner": "/home/beispiel/erstes"}],
           "zufall": [KENN_A, KENN_B]},
          {"exec": "pi", "marke_danach": [{**M_KENN, "ordner": "/home/beispiel/erstes"},
                                          {**M_KENN, "ordner": "/home/beispiel/zweites", "kennung": KENN_B}]})),
        ("aufruf-marke-kennung-bleibt", "steigt die Klasse einer Marke, bleibt ihre Kennung",
         ({"start": datei(LOKAL, "s-2"), "einstellungen": EINSTELLUNGEN_2,
           "ordnermarken": [{**M_KENN, "klasse_hoch": "intern"}], "zufall": [KENN_B]},
          {"exec": "pi", "marke_danach": [M_KENN]})),
    ]
]
_L, _E = befehl(["loesen", "/home/beispiel/projekt"], [M_KENN],
                {"exit": 0, "marke_danach": [], "protokoll": {"datei": PROT, "quelle": "ordnermarke",
                                                              "zeilen": [zeile("ordnermarke.geloest", "kundendaten", None)],
                                                              "enthaelt_pfad": False}})
_S, _SE = befehl(["senken", "/home/beispiel/projekt", "--klasse", "intern"], [M_KENN],
                 {"exit": 0, "marke_danach": [{**M_KENN, "klasse_hoch": "intern"}],
                  "protokoll": {"datei": PROT, "quelle": "ordnermarke",
                                "zeilen": [zeile("ordnermarke.gesenkt", "kundendaten", "intern", kunde_neu="k-beispiel")],
                                "enthaelt_pfad": False}})
_Z, _ZE = befehl(["zeigen", "/home/beispiel/projekt"], [M_KENN],
                 {"exit": 0, "marke_danach": [M_KENN], "protokoll": {"zeilen": []}})
AUFRUFE_N2 += [
    ("aufruf-befehl-loesen", "loesen: Marke weg, Zeile ordnermarke.geloest ohne Pfad", _L, _E),
    ("aufruf-befehl-senken", "senken auf intern: Kennung bleibt, Zeile ordnermarke.gesenkt ohne Pfad", _S, _SE),
    ("aufruf-befehl-zeigen", "zeigen ändert nichts und schreibt keine Zeile", _Z, _ZE),
]
for _n, _w, _a, _m, _ex in [
    ("aufruf-befehl-loesen-protokoll-fehlt", "loesen: das Protokoll ist nicht schreibbar, die Marke bleibt",
     ["loesen", "/home/beispiel/projekt"], [M_KENN],
     {"exit": 74, "stderr": "ordnermarke.protokoll: Protokollzeile nicht schreibbar", "marke_danach": [M_KENN]}),
    ("aufruf-befehl-senken-protokoll-fehlt", "senken: das Protokoll ist nicht schreibbar, die Marke bleibt",
     ["senken", "/home/beispiel/projekt", "--klasse", "intern"], [M_KENN],
     {"exit": 74, "stderr": "ordnermarke.protokoll: Protokollzeile nicht schreibbar", "marke_danach": [M_KENN]}),
]:
    _l, _e = befehl(_a, _m, _ex, protokoll="nicht-schreibbar")
    AUFRUFE_N2.append((_n, _w, _l, _e))
for _n, _w, _a, _ex in [
    ("aufruf-befehl-keine-marke", "loesen für einen Ordner ohne Marke", ["loesen", "/home/beispiel/anderes"],
     {"exit": 66, "stderr": "ordnermarke.keine_marke: Keine Marke fuer diesen Ordner", "marke_danach": [M_KENN]}),
    ("aufruf-befehl-senken-gleiche-klasse", "senken auf die Klasse der Marke: abgelehnt, keine Zeile",
     ["senken", "/home/beispiel/projekt", "--klasse", "kundendaten"],
     {"exit": 64, "stderr": "ordnermarke.aufruf: Aufruf ungueltig", "marke_danach": [M_KENN]}),
    ("aufruf-befehl-senken-hoehere-klasse", "senken auf eine höhere Klasse: abgelehnt, keine Zeile",
     ["senken", "/home/beispiel/projekt", "--klasse", "kundendaten"],
     {"exit": 64, "stderr": "ordnermarke.aufruf: Aufruf ungueltig", "marke_danach": [{**M_KENN, "klasse_hoch": "intern"}]}),
    ("aufruf-befehl-senken-klasse-unbekannt", "senken auf eine unbekannte Klasse",
     ["senken", "/home/beispiel/projekt", "--klasse", "geheim"],
     {"exit": 64, "stderr": "ordnermarke.aufruf: Aufruf ungueltig", "marke_danach": [M_KENN]}),
    ("aufruf-befehl-ohne-klasse", "senken ohne --klasse", ["senken", "/home/beispiel/projekt"],
     {"exit": 64, "stderr": "ordnermarke.aufruf: Aufruf ungueltig", "marke_danach": [M_KENN]}),
]:
    _marken = [{**M_KENN, "klasse_hoch": "intern"}] if "hoehere" in _n else [M_KENN]
    _l, _e = befehl(_a, _marken, {**_ex, "protokoll": {"zeilen": []}})
    AUFRUFE_N2.append((_n, _w, _l, _e))
_l, _e = befehl(["loesen", "/home/beispiel/projekt"], [{k: v for k, v in M_KENN.items() if k != "kennung"}],
                {"exit": 78, "stderr": "ordnermarke.marke_kaputt: Ordnermarken unlesbar oder beschaedigt",
                 "protokoll": {"zeilen": []}})
AUFRUFE_N2.append(("aufruf-befehl-kennung-fehlt", "loesen bei einer Marke ohne Kennung: Fehler, keine Zeile", _l, _e))
# Die eigene Konfiguration des Befehls (Entscheidung vom 21.11.2026: dieselben Bedingungen wie bei lauf.konfig_*)
for _n, _w, _art, _code, _grund in [
    ("aufruf-befehl-konfig-fehlt", "die eigene Konfiguration fehlt: nichts wird geändert", "fehlt",
     "ordnermarke.konfig_fehlt", "Konfigurationsdatei fehlt"),
    ("aufruf-befehl-konfig-kaputt", "die eigene Konfiguration ist kein JSON: nichts wird geändert", "kein-json",
     "ordnermarke.konfig_kaputt", "Konfigurationsdatei nicht lesbar oder ungueltig"),
    ("aufruf-befehl-konfig-einstellungen-fehlt", "die Einstellungsdatei fehlt: nichts wird geändert", "einstellungen-fehlt",
     "ordnermarke.konfig_kaputt", "Konfigurationsdatei nicht lesbar oder ungueltig"),
]:
    _l, _e = befehl(["loesen", "/home/beispiel/projekt"], [M_KENN],
                    {"exit": 78, "stderr": f"{_code}: {_grund}", "marke_danach": [M_KENN], "protokoll": {"zeilen": []}},
                    konfig=_art)
    AUFRUFE_N2.append((_n, _w, _l, _e))
AUFRUFE_N2 += [
    (f"aufruf-befehl-mutant-{name}", f"Mutante: {was}; die Prüfung muss rot werden",
     {"argv": ["werkbank-ordnermarke", "loesen", "/home/beispiel/projekt"], "einstellungen": EINSTELLUNGEN,
      "ordnermarken": [M_KENN], "mutant": name},
     {"exit": 73, "befehl_pruefung": "rot", "befund": befund})
    for name, was, befund in [
        ("marke-ohne-zeile", "der Befehl ändert die Marke und schreibt die Zeile nicht, wenn das Protokoll ausfällt",
         "die Marke ist weg, im Protokoll steht nichts"),
        ("pfad-in-zeile", "die Zeile trägt den Pfad des Ordners", "die Zeile enthält /home/beispiel/projekt"),
        ("hash-des-pfads", "die Zeile trägt einen Hash des Pfads statt der Kennung", "marke ist sha256 des Pfads"),
        ("zeile-fuer-zeigen", "zeigen schreibt eine Zeile", "ordnermarke.geloest nach zeigen"),
    ]
]
AUFRUFE += AUFRUFE_N2

# Programm der Wissenssuche in Schritt 8 (Entscheid des Orchestrators, 08.12.2026): fehlt programme.such_mcp, ist es nicht für
# seinen Eigner ausführbar oder ein Verweis, endet der Start für pi, opencode, copilot und claude vor der Übergabe mit lauf.harness_fehlt.
# Ist es da, startet der Harness wie bisher (aufruf-gueltig-lokal, aufruf-gueltig-copilot, aufruf-effort-opencode-ohne-vorgabe).
AUFRUFE += [
    (f"aufruf-such-mcp-{name}-{harness}", f"{harness}: Programm der Wissenssuche {was}",
     {"start": datei(start, sitzung), "einstellungen": EINSTELLUNGEN_2, "such_mcp": lage},
     {"exit": 69, "stderr": "lauf.harness_fehlt: Harness nicht startbar", "suche_gestartet": True,
      "suche_beendet": True, "modellweg_beendet": True})
    for harness, start, sitzung in [("pi", LOKAL, "s-2"), ("opencode", dict(LOKAL, harness="opencode"), "s-2"),
                                    ("copilot", COPILOT, "s-3"), ("claude", CLOUD, "s-1")]
    for name, was, lage in [("fehlt", "fehlt", "fehlt"), ("nicht-ausfuehrbar", "hat Modus 0644", "modus:0644"),
                            ("verweis", "ist ein Verweis auf ein ausführbares Programm", "verweis")]
]



# Start-Struktur Fassung 2 (Nachtrag 26.11.2026, L10): Felder effort und name. Das Crate start liest Fassung 2 (27.11.2026);
# die Fälle stehen in faelle/ und erwartet/. Jede Erwartung rechnet die Referenz unten.
EFFORTS = {  # Vertrag 2, Block effort (gemessen 26.11.2026 mit --help; opencode 1.19.5 am 27.11.2026 im Anfragekörper)
    "claude": ("low", "medium", "high", "xhigh", "max"),
    "copilot": ("none", "minimal", "low", "medium", "high", "xhigh", "max"),
    "pi": ("off", "minimal", "low", "medium", "high", "xhigh", "max"),
    "opencode": ("none", "minimal", "low", "medium", "high", "xhigh", "max"),
}
ROUTENART = {"claude": "cloud", "copilot": "cloud", "pi": "lokal", "opencode": "lokal"}
EFFORT_FORM = re.compile(r"^[a-z]{1,16}$")
# Verboten im Namen: C0, C1, DEL, Zeilen- und Absatztrenner, Richtungszeichen (Bidi), BOM und Zeichen ohne Breite.
NAME_VERBOTEN = re.compile("[\u0000-\u001f\u007f-\u009f\u2028\u2029\u200b-\u200f\u202a-\u202e\u2066-\u2069\ufeff]")


def name_gueltig(n):
    return n is None or (isinstance(n, str) and 1 <= len(n) <= 64 and not NAME_VERBOTEN.search(n)
                         and n == n.strip() and n.strip() != "")


def erlaubte_efforts(einst, harness, route, modell):
    klasse = next(r["klasse"] for r in einst["routen"] if r["schluessel"] == route)
    passend = [e for e in einst.get("effort", {}).get("grenzen", []) if e["harness"] == harness
               and e.get("klasse", klasse) == klasse and e.get("modell", modell) == modell]
    if not passend:
        return []
    return [w for w in EFFORTS[harness] if all(w in e["erlaubt"] for e in passend)]


# Effort immer ausdrücklich (Entscheid des Orchestrators, 28.11.2026): Ohne Option sendet die Copilot CLI selbst medium.
COPILOT_RUECKFALL = "none"
# Effort weglassen (Entscheid des Orchestrators, 28.11.2026): nur copilot mit Modell; argv mit --model, ohne --reasoning-effort.
EFFORT_WEGLASSEN = "weglassen"
# Der Effort, den die Copilot CLI ohne --reasoning-effort selbst sendet (gemessen mit CLI 1.0.88 und Konto, 28.11.2026). Stufe 18
# prüft weglassen als diesen Wert (Entscheid des Orchestrators, 28.11.2026); eine neue Messung ändert ihn hier und in
# crates/start/src/pruefen.rs (COPILOT_OHNE_OPTION).
COPILOT_OHNE_OPTION = "medium"


def effort_vorgabe(einst, harness, route, modell):
    """Die vorgabe der ersten passenden Grenze, die eine trägt (Reihenfolge der Datei), sonst None (Vertrag 2)."""
    klasse = next(r["klasse"] for r in einst["routen"] if r["schluessel"] == route)
    return next((e["vorgabe"] for e in einst.get("effort", {}).get("grenzen", []) if e["harness"] == harness
                 and e.get("klasse", klasse) == klasse and e.get("modell", modell) == modell and "vorgabe" in e), None)


def effort_gewaehlt(start, einst):
    """Der Effort des Starts, sonst die Vorgabe der Admins; ohne Modell keiner (copilot ohne Modell, 28.11.2026)."""
    if start.get("modell") is None:
        return None
    if start["effort"] is not None:
        return start["effort"]
    return effort_vorgabe(einst, start["harness"], start["route"], start["modell"])


def effort_wirksam(start, einst):
    """Der Effort, den „Lauf starten“ weitergibt: gewählt, sonst none für copilot mit Modell, sonst keiner.

    Der Effort weglassen (Abschnitt „Effort weglassen“) gibt keinen weiter."""
    if start.get("effort") == EFFORT_WEGLASSEN:
        return None
    e = effort_gewaehlt(start, einst)
    mit_modell = start.get("modell") is not None
    return COPILOT_RUECKFALL if e is None and start["harness"] == "copilot" and mit_modell else e


def git_code(g):
    """Referenz des Felds git der Startdatei (Stufen 5, 6, 7 und 12a): der erste Fehler oder None."""
    if not isinstance(g, dict):
        return "start.typ_falsch"
    if set(g) - {"repo", "name", "grundzweig"}:
        return "start.schluessel_unbekannt"
    if len(g) < 3:
        return "start.schluessel_fehlt"
    if not all(isinstance(w, str) for w in g.values()):
        return "start.typ_falsch"
    repo, zweig = g["repo"], g["grundzweig"]
    repo_gut = re.fullmatch(r"(/(?!\.{1,2}(/|$))[^/\u0000-\u001f\u007f-\u009f]+)+", repo) and len(repo.encode()) <= 1024
    zweig_gut = (zweig != "HEAD" and not zweig.startswith("-") and not zweig.endswith(".") and ".." not in zweig
                 and "@{" not in zweig and not re.search(r"[\u0000-\u0020\u007f-\u009f~^:?*\[\\]", zweig)
                 and all(s and not s.startswith(".") and not s.endswith(".lock") for s in zweig.split("/")))
    gut = repo_gut and re.fullmatch(r"[a-z0-9][a-z0-9-]{0,63}", g["name"]) and zweig_gut
    return None if gut else "start.git_form"


def code_f2(start, einst, form=None):
    """Referenz der Stufen von Fassung 2 für Starts, deren übrige Felder gültig sind (Stufen 3 bis 18).

    `form` ist A oder D; ohne Angabe prüft die Referenz nur die Felder effort und name (wie vor `fortsetzung_von`)."""
    if form == A and "sitzung" in start:
        return "start.sitzung_nicht_erlaubt"
    if form == A and "fortsetzung_von" in start:
        return "start.fortsetzung_nicht_erlaubt"
    if form == A and "git" in start:
        return "start.schluessel_unbekannt"
    if start.get("fassung") == 1:
        neu = ("effort", "name", "fortsetzung_von", "git")
        return "start.schluessel_unbekannt" if any(k in start for k in neu) else None
    # copilot darf das Modell weglassen (Entscheid des Betreibers, 28.11.2026); jeder andere Harness nicht
    ohne_modell_erlaubt = start["harness"] == "copilot"
    if "effort" not in start or "name" not in start or (form == D and "fortsetzung_von" not in start) \
            or ("modell" not in start and not ohne_modell_erlaubt):
        return "start.schluessel_fehlt"
    if start.get("modell", "") is None and not ohne_modell_erlaubt:
        return "start.typ_falsch"
    e, n = start["effort"], start["name"]
    f = start.get("fortsetzung_von")
    if not (e is None or isinstance(e, str)) or not (n is None or isinstance(n, str)) \
            or not (f is None or isinstance(f, str)):
        return "start.typ_falsch"
    git = git_code(start["git"]) if "git" in start else None
    if git is not None and git != "start.git_form":  # Typ und Schlüssel (Stufen 5 bis 7) vor jeder Form; die Form ist Stufe 12a
        return git
    if f is not None and not KENNUNG.match(f):
        return "start.kennung_form"
    if f is not None and f == start["sitzung"]:
        return "start.fortsetzung_selbst"
    if not name_gueltig(n):
        return "start.name_form"
    if e is not None and not EFFORT_FORM.match(e):
        return "start.effort_form"
    if git is not None:
        return git
    if start["harness"] not in EFFORTS:
        return "start.harness_unbekannt"
    weglassen = e == EFFORT_WEGLASSEN and start["harness"] == "copilot"  # nur copilot kennt die Form
    if e is not None and e not in EFFORTS[start["harness"]] and not weglassen:
        return "start.effort_unbekannt"
    m = start.get("modell")
    if m is None and e is not None:
        return "start.effort_ohne_modell"
    routen = {r["schluessel"]: r for r in einst["routen"]}
    if start["route"] not in routen:
        return "start.route_unbekannt"
    r = routen[start["route"]]
    if "modell" in r and r["modell"] != m:
        return "start.modell_route"
    if start["kunde"] is not None and start["kunde"] not in [k["schluessel"] for k in einst["kunden"]]:
        return "start.kunde_unbekannt"
    if ROUTENART[start["harness"]] != r["art"]:
        return "start.harness_route_unvertraeglich"
    # Stufe 18 prüft den weitergegebenen Effort (Entscheid des Orchestrators, 28.11.2026). Der Rückfall none steht für den
    # Start ohne Effort und ist gültig, solange kein Effort wählbar ist.
    erlaubt = erlaubte_efforts(einst, start["harness"], start["route"], m)
    if m is None:
        # ohne Modell sendet die CLI ihre eigene Vorgabe; gültig nur, solange keine Grenze einen Effort wählbar macht
        return "start.effort_grenze" if erlaubt else None
    if weglassen:
        # die Form zählt als der Effort, den die CLI dann sendet: gültig, solange kein Effort wählbar ist oder medium erlaubt ist
        return "start.effort_grenze" if erlaubt and COPILOT_OHNE_OPTION not in erlaubt else None
    g = effort_gewaehlt(start, einst)
    if g is not None and g not in erlaubt:
        return "start.effort_grenze"
    w = effort_wirksam(start, einst)
    if g is None and w is not None and erlaubt and w not in erlaubt:
        return "start.effort_grenze"
    return None


EINST_EFFORT = copy.deepcopy(EINSTELLUNGEN_2)
EINST_EFFORT["effort"] = {"grenzen": [
    {"harness": "copilot", "erlaubt": ["low", "medium", "high"]},
    {"harness": "copilot", "modell": "gpt-6-luna", "erlaubt": ["low", "medium"]},
    {"harness": "pi", "klasse": "kundendaten", "erlaubt": ["off", "low"]}]}
KENNUNG = re.compile(r"^[a-z0-9][a-z0-9._-]{0,63}$")
OHNE = object()  # Marke für einen Schlüssel, der in der Datei fehlen soll
COP2 = dict(COPILOT, fassung=2, effort="medium", name="Auswertung Q4")
PI2 = dict(LOKAL, fassung=2, effort="low", name=None)


# Beispielordner der neuen Fälle (Projektentscheid, 27.11.2026): /heim/beispiel statt des Ordners unter home, damit die
# Prüfung auf Pfade von Personen im Diff keinen Treffer findet. Die Fälle in faelle/ behalten ihren Ordner.
BEISPIEL_ALT, BEISPIEL_NEU = "/home" + "/beispiel/", "/heim/beispiel/"


def heim(start):
    o = start.get("arbeitsordner")
    if isinstance(o, str) and o.startswith(BEISPIEL_ALT):
        return dict(start, arbeitsordner=BEISPIEL_NEU + o[len(BEISPIEL_ALT):])
    return start


def ausstehend(name, form, beschreibung, start, soll, einst=EINST_EFFORT, sitzung="s-1"):
    start = heim(start)
    inhalt = datei(start, sitzung) if form == D else start
    if form == D and inhalt["fassung"] == 2 and "fortsetzung_von" not in start:
        # Fassung 2 der Datei trägt fortsetzung_von immer; ein neuer Start nennt null (Nachtrag 27.11.2026).
        inhalt = {"fassung": 2, "sitzung": sitzung, "fortsetzung_von": None,
                  **{k: v for k, v in inhalt.items() if k not in ("fassung", "sitzung")}}
    inhalt = {k: v for k, v in inhalt.items() if v is not OHNE}
    ist = code_f2(inhalt, einst, form)
    if ist != soll:
        raise SystemExit(f"FEHLER {name}: Referenz {ist!r}, Tabelle {soll!r}")
    eintrag = {"beschreibung": beschreibung, "form": form, "text": text(inhalt), "einstellungen": einst}
    erwartet = ({"gueltig": True, "route_art": ROUTENART[start["harness"]]} if soll is None
                else {"gueltig": False, "code": soll})
    FAELLE.append((name, eintrag, erwartet))


ausstehend("anfrage-f2-gueltig-copilot", A, "Fassung 2: copilot mit Effort medium und Namen", COP2, None)
ausstehend("datei-f2-gueltig-copilot", D, "Startdatei der Fassung 2 mit Effort und Namen, Sitzung s-1", COP2, None)
ausstehend("anfrage-f2-gueltig-pi", A, "Fassung 2: pi mit Effort low ohne Namen", PI2, None)
ausstehend("anfrage-f2-gueltig-ohne-effort", A, "Fassung 2: effort null; der Harness nimmt seine eigene Vorgabe, auch ohne Block",
           dict(COP2, effort=None), None, einst=EINSTELLUNGEN_2)
ausstehend("anfrage-f2-gueltig-name-umlaut", A, "Name mit Umlaut, Leerzeichen und 64 Zeichen",
           dict(COP2, name="Übung " + "ä" * 58), None)
ausstehend("anfrage-f2-effort-fehlt", A, "Fassung 2 ohne effort", {k: v for k, v in COP2.items() if k != "effort"},
           "start.schluessel_fehlt")
ausstehend("anfrage-f2-name-fehlt", A, "Fassung 2 ohne name", {k: v for k, v in COP2.items() if k != "name"},
           "start.schluessel_fehlt")
ausstehend("anfrage-f1-mit-effort", A, "Fassung 1 kennt effort nicht", dict(COPILOT, effort="low"), "start.schluessel_unbekannt")
ausstehend("anfrage-f2-effort-zahl", A, "effort als Zahl", dict(COP2, effort=2), "start.typ_falsch")
ausstehend("anfrage-f2-name-liste", A, "name als Liste", dict(COP2, name=["a"]), "start.typ_falsch")
for _n, _wert, _was in [("leer", "", "leerer Name"), ("65", "n" * 65, "65 Zeichen"), ("zeilenumbruch", "a\nb", "Zeilenumbruch"),
                        ("tab", "a\tb", "Tabulator"), ("c1", "a\u0085b", "C1-Steuerzeichen NEL"),
                        ("bidi", "a\u202eb", "Richtungszeichen RLO"), ("breitenlos", "a\u200bb", "Zeichen ohne Breite"),
                        ("rand", " Name", "Leerzeichen am Anfang"), ("nur-leer", "   ", "nur Leerzeichen")]:
    ausstehend(f"anfrage-f2-name-{_n}", A, f"Name: {_was}", dict(COP2, name=_wert), "start.name_form")
ausstehend("anfrage-f2-effort-form-gross", A, "Effort groß geschrieben", dict(COP2, effort="High"), "start.effort_form")
ausstehend("anfrage-f2-effort-form-option", A, "Effort mit Bindestrich wie eine Option", dict(COP2, effort="--max"),
           "start.effort_form")
ausstehend("anfrage-f2-effort-form-leer", A, "leerer Effort", dict(COP2, effort=""), "start.effort_form")
ausstehend("anfrage-f2-name-vor-effort", A, "Name geht vor Effort (Stufe 11a vor 11b)", dict(COP2, name="", effort="High"),
           "start.name_form")
ausstehend("anfrage-f2-effort-unbekannt", A, "off ist ein Wert von pi, nicht von copilot", dict(COP2, effort="off"),
           "start.effort_unbekannt")
ausstehend("anfrage-f2-effort-unbekannt-claude", A, "none kennt claude nicht",
           dict(CLOUD, fassung=2, effort="none", name=None), "start.effort_unbekannt")
ausstehend("anfrage-f2-effort-unbekannt-vor-route", A, "unbekannter Effort geht vor unbekannter Route (13a vor 14)",
           dict(COP2, effort="ultra", route="cloud-anders"), "start.effort_unbekannt")
ausstehend("anfrage-f2-gueltig-effort-high", A, "copilot mit high: die Grenze erlaubt low, medium und high", dict(COP2, effort="high"),
           None)
ausstehend("anfrage-f2-effort-grenze-modell", A, "copilot mit gpt-6-luna: die Grenze dieses Modells erlaubt nur low und medium",
           dict(COP2, effort="high", modell="gpt-6-luna"), "start.effort_grenze")
ausstehend("anfrage-f2-effort-ohne-grenze", A, "claude hat keine Grenze: kein Effort wählbar",
           dict(CLOUD, fassung=2, effort="low", name=None), "start.effort_grenze")
ausstehend("anfrage-f2-effort-ohne-block", A, "Einstellungen ohne Block effort: kein Effort wählbar (fail closed)",
           dict(COP2, effort="low"), "start.effort_grenze", einst=EINSTELLUNGEN_2)
ausstehend("anfrage-f2-effort-grenze-pi", A, "pi in kundendaten mit medium: erlaubt sind off und low", dict(PI2, effort="medium"),
           "start.effort_grenze")
ausstehend("anfrage-f2-vertraeglich-vor-grenze", A, "Harness und Route unverträglich geht vor der Grenze (17 vor 18)",
           dict(PI2, route="cloud-beispiel", modell="qwen3:8b", effort="max"), "start.harness_route_unvertraeglich")


# Fortsetzen (Nachtrag 27.11.2026, Vertrag dienst DI-L3): Feld fortsetzung_von der Startdatei der Fassung 2. Der Starter prüft
# nur die Eingaben (Form, ungleich der eigenen Sitzung); ob die Vorgängersitzung bekannt ist, prüft der Dienst.
ausstehend("datei-f2-fortsetzung-gueltig", D, "Startdatei s-4 setzt s-1 fort", dict(COP2, fortsetzung_von="s-1"), None, sitzung="s-4")
ausstehend("datei-f2-fortsetzung-null", D, "neuer Start: fortsetzung_von steht als null", PI2, None, sitzung="s-2")
ausstehend("datei-f2-fortsetzung-fehlt", D, "Startdatei der Fassung 2 ohne fortsetzung_von", dict(COP2, fortsetzung_von=OHNE),
           "start.schluessel_fehlt")
ausstehend("datei-f2-fortsetzung-zahl", D, "fortsetzung_von als Zahl", dict(COP2, fortsetzung_von=1), "start.typ_falsch")
for _n, _wert, _was in [("gross", "S-1", "Großbuchstabe"), ("leer", "", "leerer Text"), ("65", "s" * 65, "65 Zeichen"),
                        ("pfad", "../s-1", "Pfad statt Kennung")]:
    ausstehend(f"datei-f2-fortsetzung-form-{_n}", D, f"fortsetzung_von: {_was}", dict(COP2, fortsetzung_von=_wert),
               "start.kennung_form", sitzung="s-4")
ausstehend("datei-f2-fortsetzung-selbst", D, "fortsetzung_von nennt die eigene Sitzung", dict(COP2, fortsetzung_von="s-4"),
           "start.fortsetzung_selbst", sitzung="s-4")
ausstehend("datei-f2-fortsetzung-form-vor-name", D, "Form von fortsetzung_von geht vor dem Namen (Stufe 9 vor 11a)",
           dict(COP2, fortsetzung_von="S-1", name=""), "start.kennung_form", sitzung="s-4")
ausstehend("datei-f2-fortsetzung-selbst-vor-name", D, "eigene Kennung geht vor dem Namen (Stufe 9a vor 11a)",
           dict(COP2, fortsetzung_von="s-4", name=""), "start.fortsetzung_selbst", sitzung="s-4")
ausstehend("anfrage-f2-fortsetzung-nicht-erlaubt", A, "die Ansicht schickt fortsetzung_von mit",
           dict(COP2, fortsetzung_von="s-1"), "start.fortsetzung_nicht_erlaubt")
ausstehend("anfrage-f2-fortsetzung-null-nicht-erlaubt", A, "auch null ist in der Anfrage verboten",
           dict(COP2, fortsetzung_von=None), "start.fortsetzung_nicht_erlaubt")
ausstehend("anfrage-f2-sitzung-vor-fortsetzung", A, "sitzung geht vor fortsetzung_von (Stufe 3 vor 4a)",
           dict(COP2, sitzung="s-4", fortsetzung_von="s-1"), "start.sitzung_nicht_erlaubt")
ausstehend("anfrage-f2-fortsetzung-vor-unbekannt", A, "fortsetzung_von geht vor einem unbekannten Schlüssel (Stufe 4a vor 5)",
           dict(COP2, fortsetzung_von="s-1", klasse="intern"), "start.fortsetzung_nicht_erlaubt")
ausstehend("datei-f1-mit-fortsetzung", D, "Fassung 1 kennt fortsetzung_von nicht", dict(CLOUD, fortsetzung_von="s-1"),
           "start.schluessel_unbekannt", sitzung="s-4")


# Fortsetzen in „Lauf starten“: Referenz der Schritte 5d und 8 (Fassung 2). Die Optionen stammen aus `--help` der Fassungen
# claude 2.1.332, copilot 1.0.116 und pi 1.6.1 (gelesen 27.11.2026); Start und Fortsetzen ohne Konto gemessen am 27.11.2026 (README,
# Abschnitt „Messung von Start und Fortsetzen“).
HARNESS_KENNUNG = re.compile(r"^[0-9a-f]{8}-[0-9a-f]{4}-4[0-9a-f]{3}-[89ab][0-9a-f]{3}-[0-9a-f]{12}$")
NEU_KENNUNG = "<harness-kennung>"  # UUID v4, die „Lauf starten“ beim neuen Start würfelt
GESPRAECH_KENNUNG = "6f1c2e3a-4b5d-4e6f-8a7b-9c0d1e2f3a4b"
GESPRAECH_FELDER = {"fassung", "harness", "arbeitsordner", "route", "kunde", "kennung"}
EFFORT_OPTION = {"claude": "--effort", "copilot": "--reasoning-effort", "pi": "--thinking"}
LAUF_GRUND = {
    "lauf.fortsetzung_unmoeglich": (69, "Gespraech nicht fortsetzbar"),
    "lauf.fortsetzung_fehlt": (66, "Gespraech der Vorgaengersitzung fehlt"),
    "lauf.fortsetzung_kaputt": (65, "Gespraech der Vorgaengersitzung unbrauchbar"),
    "lauf.fortsetzung_fremd": (65, "Gespraech gehoert zu anderem Harness, Ordner, Route oder Kunde"),
    "lauf.sitzung_belegt": (73, "Sitzung wurde schon gestartet"),
}


OHNE_FORTSETZEN = {"opencode"}  # nimmt keine Kennung von außen; --continue legt still neu an (gemessen 27.11.2026, 1.19.5)


def sitzungsoption(harness, kennung, fortsetzen):
    """Die Option zur Harness-Sitzung, ans Ende des Startbefehls gehängt; keine für einen Harness ohne Fortsetzen."""
    if harness in OHNE_FORTSETZEN:
        return []
    if not fortsetzen:
        return ["--session-id", kennung]
    return {"claude": ["--resume", kennung], "copilot": [f"--resume={kennung}"], "pi": ["--session", kennung]}[harness]


def harness_argv_f2(start, einst, kennung, fortsetzen):
    h, m, e = start["harness"], start.get("modell"), effort_wirksam(start, einst)
    if h == "copilot" and m is None:  # copilot ohne Modell: die CLI wählt (Entscheid des Betreibers, 28.11.2026)
        argv = ["copilot"]
    else:
        argv = {"claude": ["claude", "--model", m], "copilot": ["copilot", "--model", m],
                "pi": ["pi", *PI_GATE, "--provider", "wb-lokal", "--model", m], "opencode": ["opencode", "--model", f"wb-lokal/{m}"]}[h]
    if e is not None and h != "opencode":  # opencode: Effort als Eintrag der Konfigurationsdatei, nie im argv
        argv += [EFFORT_OPTION[h], e]
    if h == "copilot":
        argv += ["--disable-builtin-mcps", "--additional-mcp-config", "@<heim>/.copilot/wb-mcp.json"]
    if h == "claude":
        argv += CLD_MCP
    return argv + sitzungsoption(h, kennung, fortsetzen) + {"copilot": COP_SCHUTZ, "claude": CLD_SCHUTZ}.get(h, [])


def argv_auszug(h, argv):
    """Eigenes Modell von harness::argv_auszug: Harness, jeder Optionsname, nur die Werte von --model und der Effort-Option."""
    teile, wert_folgt = [h], False
    for a in argv[1:]:
        if wert_folgt:
            teile.append(a)
            wert_folgt = False
        elif a.startswith("--"):
            teile.append(a.split("=", 1)[0])
            wert_folgt = "=" not in a and (a == "--model" or a == EFFORT_OPTION.get(h) and h != "opencode")
    return " ".join(teile)


def harness_zeile(start, einst, argv):
    """Die Zeile lauf.harness (Vertrag 5, Abschnitt 6.9) ohne vorher und zeit; genau eine je Start mit exec.

    Ein Start mit dem Effort weglassen zeigt die Form in der Zeile (Abschnitt „Effort weglassen“)."""
    effort = EFFORT_WEGLASSEN if start.get("effort") == EFFORT_WEGLASSEN else effort_wirksam(start, einst)
    return {"aktionsname": "lauf.harness", "argv": argv_auszug(start["harness"], argv),
            "effort": effort, "ergebnis": "vor_uebergabe", "fassung": 2, "harness": start["harness"],
            "modell": start.get("modell"), "route": start["route"], "sitzung": start["sitzung"]}


def abgewiesen(code):
    exit_, grund = LAUF_GRUND[code]
    return {"exit": exit_, "stderr": f"{code}: {grund}", "suche_gestartet": False, "modellweg_gestartet": False}


def lauf_f2(start, lage):
    """Referenz für einen gültigen Start der Fassung 2: Schritt 5d und die Sitzungsoption in Schritt 8."""
    if code_f2(start, lage["einstellungen"], D) is not None:
        raise SystemExit(f"FEHLER: Aufruf-Fall mit ungültigem Start {start}")
    alt, neu, h = start["fortsetzung_von"], start["sitzung"], start["harness"]
    gespraeche = lage.get("gespraeche", {})
    if alt is None:
        if neu in gespraeche:  # Schritt 5d.6: zweiter Lauf derselben Sitzung, vor der Suche (OPEN 47)
            return abgewiesen("lauf.sitzung_belegt")
        g = {"fassung": 1, "harness": h, "arbeitsordner": start["arbeitsordner"], "route": start["route"], "kunde": start["kunde"],
             "kennung": None if h in OHNE_FORTSETZEN else NEU_KENNUNG}
        argv = harness_argv_f2(start, lage["einstellungen"], NEU_KENNUNG, False)
        aus = {"exec": h, "harness_argv": argv, "stderr": "", "suche_gestartet": True,
               "gespraeche_danach": {**gespraeche, neu: g}, "zustandsordner_beim_start": "leer",
               "harness_zeile": harness_zeile(start, lage["einstellungen"], argv)}
        if h in OHNE_FORTSETZEN:
            aus["gespraech_mit_zustand"] = [neu]
        return aus
    if lage.get("harness_fortsetzung", "ja") == "keine" or h in OHNE_FORTSETZEN:
        return abgewiesen("lauf.fortsetzung_unmoeglich")
    g = gespraeche.get(alt)
    if g is None:
        return abgewiesen("lauf.fortsetzung_fehlt")
    # Schritt 5d.3: genau die geschlossene Form (Projektentscheid, 27.11.2026: dazu route und kunde)
    if not isinstance(g, dict) or set(g) != GESPRAECH_FELDER or g["fassung"] != 1:
        return abgewiesen("lauf.fortsetzung_kaputt")
    if not all(isinstance(g[f], str) for f in ("harness", "arbeitsordner", "route")) or not (
            g["kunde"] is None or isinstance(g["kunde"], str)):
        return abgewiesen("lauf.fortsetzung_kaputt")
    if g.get("kennung") is not None and not HARNESS_KENNUNG.match(str(g.get("kennung"))):
        return abgewiesen("lauf.fortsetzung_kaputt")
    if g.get("kennung") is None:  # Schritt 5d.3a: Gespräch einer Sitzung der Fassung 1 (Entscheid des Orchestrators, 27.11.2026)
        return abgewiesen("lauf.fortsetzung_unmoeglich")
    # Schritt 5d.4: nur Gleichheit, kein Vergleich von Klassen (Projektentscheid, 27.11.2026)
    if any(g[f] != start[f] for f in ("harness", "arbeitsordner", "route", "kunde")):
        return abgewiesen("lauf.fortsetzung_fremd")
    if neu in gespraeche:
        return abgewiesen("lauf.sitzung_belegt")
    danach = {k: v for k, v in gespraeche.items() if k != alt}
    argv = harness_argv_f2(start, lage["einstellungen"], g["kennung"], True)
    return {"exec": h, "harness_argv": argv, "stderr": "", "suche_gestartet": True,
            "gespraeche_danach": {**danach, neu: g}, "zustandsordner_beim_start": "gespraech der vorgaengersitzung",
            "harness_zeile": harness_zeile(start, lage["einstellungen"], argv)}


LAGE_GRUND = {"argv": ["<programm>", "<start>"], "datei_modus": "0600", "datei_art": "datei", "ordner_vorhanden": True,
              "einschluss": True, "suche": "bereit", "harness_vorhanden": True}


def aufruf_f2(name, beschreibung, start, lage_mehr, soll_code=None, sitzung="s-4"):
    start = heim(start)
    inhalt = {"fassung": 2, "sitzung": sitzung, **{k: v for k, v in start.items() if k != "fassung"}}
    lage = {**LAGE_GRUND, "einstellungen": EINST_EFFORT, "start": inhalt, **lage_mehr}
    erwartet = lauf_f2(inhalt, lage)
    ist_code = erwartet["stderr"].split(":")[0] if "exit" in erwartet else None
    if ist_code != soll_code:
        raise SystemExit(f"FEHLER {name}: Referenz {ist_code!r}, Tabelle {soll_code!r}")
    # seit dem Bau der Schritte 5d und 8 in lauf (27.11.2026) in faelle/; lauf/tests/faelle.rs liest sie
    FAELLE.append((name, {"beschreibung": beschreibung, "form": "aufruf", "lage": lage}, erwartet))


def gespraech(start, kennung=GESPRAECH_KENNUNG, **anders):
    return {"fassung": 1, "harness": start["harness"], "arbeitsordner": heim(start)["arbeitsordner"], "route": start["route"],
            "kunde": start["kunde"], "kennung": kennung, **anders}


CL2 = dict(CLOUD, fassung=2, effort=None, name=None)
aufruf_f2("aufruf-f2-neu-pi", "neuer Start der Fassung 2: der Harness bekommt eine neue Sitzungskennung",
                  dict(PI2, fortsetzung_von=None), {}, sitzung="s-2")
for _start in (CL2, COP2, PI2):
    _h = _start["harness"]
    aufruf_f2(f"aufruf-f2-fortsetzen-{_h}", f"{_h} setzt das Gespräch von s-1 fort",
                      dict(_start, fortsetzung_von="s-1"), {"gespraeche": {"s-1": gespraech(_start)}})
OC2 = dict(LOKAL, harness="opencode", fassung=2, effort=None, name=None)
aufruf_f2("aufruf-f2-neu-belegt", "neuer Start einer Sitzung, zu der schon ein Gespräch liegt: Abbruch vor der Suche",
          dict(PI2, fortsetzung_von=None), {"gespraeche": {"s-2": gespraech(PI2)}}, "lauf.sitzung_belegt", sitzung="s-2")
aufruf_f2("aufruf-f2-neu-opencode", "neuer Start von opencode (Fassung 2): Gespräch ohne Kennung mit Zustandsordner, keine Sitzungsoption",
          dict(OC2, fortsetzung_von=None), {}, sitzung="s-2")
aufruf_f2("aufruf-f2-fortsetzen-opencode", "opencode setzt nie fort: Abbruch vor der Suche, kein stiller Neustart",
          dict(OC2, fortsetzung_von="s-1"), {"gespraeche": {"s-1": gespraech(OC2, kennung=None)}}, "lauf.fortsetzung_unmoeglich")
aufruf_f2("aufruf-f2-fortsetzen-ohne-fortsetzung", "der Harness kennt keine Fortsetzung: Abbruch vor der Suche, kein Neustart",
                  dict(COP2, fortsetzung_von="s-1"), {"gespraeche": {"s-1": gespraech(COP2)}, "harness_fortsetzung": "keine"},
                  "lauf.fortsetzung_unmoeglich")
aufruf_f2("aufruf-f2-fortsetzen-gespraech-fehlt", "zur Vorgängersitzung liegt kein Gespräch: kein stiller Neustart",
                  dict(COP2, fortsetzung_von="s-1"), {}, "lauf.fortsetzung_fehlt")
aufruf_f2("aufruf-f2-fortsetzen-vorgaenger-fassung-1",
                  "der Vorgänger ist eine Sitzung der Fassung 1 (Gespräch ohne Kennung): Abbruch vor der Suche, kein Neustart",
                  dict(COP2, fortsetzung_von="s-1"), {"gespraeche": {"s-1": gespraech(COP2, kennung=None)}},
                  "lauf.fortsetzung_unmoeglich")
aufruf_f2("aufruf-f2-fortsetzen-kennung-kaputt", "gespraech.json trägt keine UUID v4",
                  dict(COP2, fortsetzung_von="s-1"), {"gespraeche": {"s-1": gespraech(COP2, kennung="--yolo")}},
                  "lauf.fortsetzung_kaputt")
aufruf_f2("aufruf-f2-fortsetzen-fremder-harness", "das Gespräch gehört zu claude, der Start nennt copilot",
                  dict(COP2, fortsetzung_von="s-1"), {"gespraeche": {"s-1": gespraech(CL2)}}, "lauf.fortsetzung_fremd")
# Klasse beim Fortsetzen (Projektentscheid, 27.11.2026): Route und Kunde des Gesprächs müssen genau gleich denen der Startdatei
# sein. Der Harness legt die Art der Route fest; offen war nur eine andere Route derselben Art mit anderer Klasse.
EINST_ZWEI_CLOUD = copy.deepcopy(EINST_EFFORT)
EINST_ZWEI_CLOUD["routen"].append({**copy.deepcopy(EINST_EFFORT["routen"][0]), "schluessel": "cloud-oeffentlich",
                                   "klasse": "oeffentlich"})
EINST_ZWEI_KUNDEN = copy.deepcopy(EINST_EFFORT)
EINST_ZWEI_KUNDEN["kunden"].append({"schluessel": "k-anders", "erlaubt": ["lokal-beispiel"], "verboten": []})
aufruf_f2("aufruf-f2-fortsetzen-andere-route",
                  "das Gespräch lief auf der Cloud-Route der Klasse intern, der Start nennt eine Cloud-Route der Klasse oeffentlich",
                  dict(COP2, route="cloud-oeffentlich", fortsetzung_von="s-1"),
                  {"einstellungen": EINST_ZWEI_CLOUD, "gespraeche": {"s-1": gespraech(COP2)}}, "lauf.fortsetzung_fremd")
# Der Kunde des Starts ist hier der Gegenstand. Stufe 16a muss ihn darum durchlassen (Entscheid des Orchestrators, 04.12.2026):
# copilot auf der Cloud-Route der Klasse kundendaten, der Kunde k-frei erlaubt und freigegeben, und ein Eintrag der Firma in
# modellklassen (Vertrag regelebenen, Abschnitt 15.20), wie aufruf-16a-cloud-mit-modellklassen. Mit kunde null im Start wären
# Start und Gespräch gleich, und der Fall prüfte nichts mehr.
def einst_kunde_frei(basis):
    return mit(basis, lambda o: (
        o["routen"][0].update(klasse="kundendaten"),
        o["kunden"].append({"schluessel": "k-frei", "erlaubt": ["cloud-beispiel"], "verboten": []}),
        o["kundendaten_an_cloud"]["freigaben"].append({"route": "cloud-beispiel", "kunde": "k-frei"})))


FIRMA_MK_COPILOT = {"firmenvorgabe": {"werte_dazu": {"modellklassen": [
    {"anbieter": "copilot", "klassen": ["oeffentlich", "intern", "kundendaten"]}]}}}
COP2_FREI = dict(COP2, kunde="k-frei")
aufruf_f2("aufruf-f2-fortsetzen-anderer-kunde", "das Gespräch gehört zum Kunden k-anders, der Start nennt k-frei (Stufe 16a frei)",
                  dict(COP2_FREI, fortsetzung_von="s-1"),
                  {"einstellungen": einst_kunde_frei(EINST_ZWEI_KUNDEN), **FIRMA_MK_COPILOT,
                   "gespraeche": {"s-1": gespraech(COP2_FREI, kunde="k-anders")}},
                  "lauf.fortsetzung_fremd")
aufruf_f2("aufruf-f2-fortsetzen-kunde-null-im-gespraech",
                  "das Gespräch hat keinen Kunden, der Start nennt k-frei (Stufe 16a frei)",
                  dict(COP2_FREI, fortsetzung_von="s-1"),
                  {"einstellungen": einst_kunde_frei(EINST_EFFORT), **FIRMA_MK_COPILOT,
                   "gespraeche": {"s-1": gespraech(COP2_FREI, kunde=None)}},
                  "lauf.fortsetzung_fremd")
aufruf_f2("aufruf-f2-fortsetzen-kunde-null-im-start", "das Gespräch gehört zu k-beispiel, der Start hat keinen Kunden",
                  dict(COP2, kunde=None, fortsetzung_von="s-1"), {"gespraeche": {"s-1": gespraech(COP2)}},
                  "lauf.fortsetzung_fremd")
aufruf_f2("aufruf-f2-fortsetzen-gespraech-ohne-route", "gespraech.json ohne route: nicht die geschlossene Form",
                  dict(COP2, fortsetzung_von="s-1"),
                  {"gespraeche": {"s-1": {k: v for k, v in gespraech(COP2).items() if k != "route"}}},
                  "lauf.fortsetzung_kaputt")
aufruf_f2("aufruf-f2-fortsetzen-neu-belegt", "zur neuen Sitzung liegt schon ein Gespräch",
                  dict(COP2, fortsetzung_von="s-1"), {"gespraeche": {"s-1": gespraech(COP2), "s-4": gespraech(COP2)}},
                  "lauf.sitzung_belegt")


# Effort immer ausdrücklich (Entscheid des Orchestrators, 28.11.2026; Abschnitt „Effort immer ausdrücklich“): Bei copilot gibt „Lauf
# starten“ immer einen Effort weiter, ohne Effort die Vorgabe der passenden Grenze, ohne Vorgabe none. pi und opencode bekommen
# ohne Vorgabe keinen. Die Grenzen gleichen dem Erststart-Profil (none und low), hier für das Modell der Fälle.
def einst_vorgabe(*grenzen):
    obj = copy.deepcopy(EINSTELLUNGEN_2)
    obj["effort"] = {"grenzen": list(grenzen)}
    return obj


COP_NONE_LOW = {"harness": "copilot", "modell": COPILOT["modell"], "erlaubt": ["none", "low"]}
EINST_NONE_LOW = einst_vorgabe(COP_NONE_LOW)
EINST_VORGABE_LOW = einst_vorgabe(dict(COP_NONE_LOW, vorgabe="low"))
EINST_VORGABE_AUSSEN = einst_vorgabe(dict(COP_NONE_LOW, vorgabe="medium"))
EINST_PI_VORGABE = einst_vorgabe({"harness": "pi", "erlaubt": ["off", "low"], "vorgabe": "low"})
COP2_OHNE = dict(COP2, effort=None)
PI2_OHNE = dict(PI2, effort=None)


def aufruf_effort(name, beschreibung, start, einst, soll_code=None, sitzung="s-2"):
    """Neuer Start der Fassung 2; mit soll_code endet „Lauf starten“ in Schritt 4 mit 65 und startet kein Kind."""
    if soll_code is None:
        aufruf_f2(name, beschreibung, dict(start, fortsetzung_von=None), {"einstellungen": einst}, sitzung=sitzung)
        return
    inhalt = {"fassung": 2, "sitzung": sitzung, **{k: v for k, v in heim(dict(start, fortsetzung_von=None)).items()
                                                   if k != "fassung"}}
    ist = code_f2(inhalt, einst, D)
    if ist != soll_code:
        raise SystemExit(f"FEHLER {name}: Referenz {ist!r}, Tabelle {soll_code!r}")
    lage = {**LAGE_GRUND, "einstellungen": einst, "start": inhalt}
    FAELLE.append((name, {"beschreibung": beschreibung, "form": "aufruf", "lage": lage},
                   {"exit": 65, "stderr": f"{soll_code}: Effort ausserhalb der Grenze", "suche_gestartet": False,
                    "modellweg_gestartet": False}))


aufruf_effort("aufruf-effort-copilot-ohne-vorgabe", "copilot ohne Effort und ohne Vorgabe: --reasoning-effort none",
              COP2_OHNE, EINST_NONE_LOW)
aufruf_effort("aufruf-effort-copilot-ohne-block", "copilot ohne Effort, Einstellungen ohne Block: auch dann none",
              COP2_OHNE, EINSTELLUNGEN_2)
aufruf_effort("aufruf-effort-copilot-vorgabe", "copilot ohne Effort, die Grenze hat die Vorgabe low: --reasoning-effort low",
              COP2_OHNE, EINST_VORGABE_LOW)
aufruf_effort("aufruf-effort-copilot-ausdruecklich", "copilot mit low: low, die Vorgabe zählt nicht",
              dict(COP2, effort="low"), EINST_VORGABE_LOW)
aufruf_effort("aufruf-effort-copilot-none-vor-vorgabe", "copilot mit none bei Vorgabe low: none",
              dict(COP2, effort="none"), EINST_VORGABE_LOW)
aufruf_effort("aufruf-effort-vorgabe-ausserhalb", "die Vorgabe medium liegt außerhalb der Grenze none und low: 65",
              COP2_OHNE, EINST_VORGABE_AUSSEN, "start.effort_grenze")
aufruf_effort("aufruf-effort-rueckfall-ausserhalb", "die Grenze erlaubt low, medium und high, nicht none: 65",
              COP2_OHNE, EINST_EFFORT, "start.effort_grenze")
aufruf_effort("aufruf-effort-pi-ohne-vorgabe", "pi ohne Effort und ohne Vorgabe: keine Option wie bisher",
              PI2_OHNE, EINST_NONE_LOW)
aufruf_effort("aufruf-effort-pi-vorgabe", "pi ohne Effort, die Grenze hat die Vorgabe low: --thinking low",
              PI2_OHNE, EINST_PI_VORGABE)
aufruf_effort("aufruf-effort-opencode-ohne-vorgabe", "opencode ohne Effort und ohne Vorgabe: keine Option wie bisher",
              dict(OC2, effort=None), EINST_NONE_LOW)

# Die Zeile lauf.harness (Vertrag 5, Abschnitt 6.9; Entscheid des Orchestrators, 28.11.2026): ohne schreibbare Zeile keine Übergabe
# (fail closed wie die Zeile von werkbank-ordnermarke). Die Kinder sind dann gestartet und werden beendet.
_inhalt = {"fassung": 2, "sitzung": "s-2", **{k: v for k, v in heim(dict(COP2_OHNE, fortsetzung_von=None)).items()
                                              if k != "fassung"}}
if code_f2(_inhalt, EINST_NONE_LOW, D) is not None:
    raise SystemExit("FEHLER aufruf-harness-zeile-protokoll-fehlt: ungültiger Start")
FAELLE.append(("aufruf-harness-zeile-protokoll-fehlt",
               {"beschreibung": "Das Protokoll ist nicht schreibbar: keine Zeile lauf.harness, keine Übergabe, 73",
                "form": "aufruf",
                "lage": {**LAGE_GRUND, "einstellungen": EINST_NONE_LOW, "start": _inhalt, "protokoll": "nicht-schreibbar"}},
               {"exit": 73, "stderr": "lauf.protokoll: Protokollzeile nicht schreibbar", "suche_gestartet": True,
                "modellweg_gestartet": True, "suche_beendet": True, "modellweg_beendet": True, "harness_zeile": None}))
ausstehend("anfrage-f2-gueltig-effort-rueckfall", A, "copilot ohne Effort: none ist erlaubt", COP2_OHNE, None, einst=EINST_NONE_LOW)
ausstehend("anfrage-f2-gueltig-effort-vorgabe", A, "copilot ohne Effort mit Vorgabe low in der Grenze", COP2_OHNE, None,
           einst=EINST_VORGABE_LOW)
ausstehend("anfrage-f2-effort-vorgabe-ausserhalb", A, "die Vorgabe medium liegt außerhalb der Grenze", COP2_OHNE,
           "start.effort_grenze", einst=EINST_VORGABE_AUSSEN)
ausstehend("anfrage-f2-effort-rueckfall-ausserhalb", A, "none liegt außerhalb der Grenze low, medium und high", COP2_OHNE,
           "start.effort_grenze")
ausstehend("datei-f2-effort-vorgabe-ausserhalb", D, "Startdatei: die Vorgabe medium liegt außerhalb der Grenze", COP2_OHNE,
           "start.effort_grenze", einst=EINST_VORGABE_AUSSEN)


# copilot ohne Modell (Entscheid des Betreibers, 28.11.2026; Abschnitt „copilot ohne Modell“): Fehlt das Modell oder ist es null, wählt
# die CLI das Modell selbst und bekommt weder --model noch --reasoning-effort, auch nicht den Rückfall none. Das gilt nur für copilot
# und nur ohne Effort. Ein Effort ohne Modell ist start.effort_ohne_modell (Stufe 13b). pi, opencode und claude brauchen ein Modell.
COP2_LEER = dict(COP2_OHNE, modell=None)
COP2_FEHLT = dict(COP2_OHNE, modell=OHNE)
ausstehend("anfrage-f2-copilot-ohne-modell-null", A, "copilot mit modell null und ohne Effort: die CLI wählt das Modell",
           COP2_LEER, None, einst=EINSTELLUNGEN_2)
ausstehend("anfrage-f2-copilot-ohne-modell-fehlt", A, "copilot ohne Schlüssel modell und ohne Effort: die CLI wählt das Modell",
           COP2_FEHLT, None, einst=EINSTELLUNGEN_2)
ausstehend("datei-f2-copilot-ohne-modell-null", D, "Startdatei: copilot mit modell null und ohne Effort", COP2_LEER, None,
           einst=EINSTELLUNGEN_2)
ausstehend("datei-f2-copilot-ohne-modell-fehlt", D, "Startdatei: copilot ohne Schlüssel modell und ohne Effort", COP2_FEHLT, None,
           einst=EINSTELLUNGEN_2)
ausstehend("anfrage-f2-copilot-ohne-modell-grenze-fremdes-modell", A,
           "die einzige Grenze gilt für ein bestimmtes Modell: sie greift ohne Modell nicht", COP2_LEER, None, einst=EINST_NONE_LOW)
ausstehend("anfrage-f2-copilot-effort-ohne-modell", A, "copilot mit Effort low und modell null", dict(COP2_LEER, effort="low"),
           "start.effort_ohne_modell", einst=EINSTELLUNGEN_2)
ausstehend("anfrage-f2-copilot-effort-ohne-modell-fehlt", A, "copilot mit Effort none und ohne Schlüssel modell",
           dict(COP2_FEHLT, effort="none"), "start.effort_ohne_modell", einst=EINSTELLUNGEN_2)
ausstehend("datei-f2-copilot-effort-ohne-modell", D, "Startdatei: copilot mit Effort medium und modell null",
           dict(COP2, modell=None), "start.effort_ohne_modell", einst=EINSTELLUNGEN_2)
ausstehend("anfrage-f2-copilot-effort-unbekannt-vor-ohne-modell", A, "ein unbekannter Effort geht vor dem fehlenden Modell (13a vor 13b)",
           dict(COP2_LEER, effort="off"), "start.effort_unbekannt", einst=EINSTELLUNGEN_2)
ausstehend("anfrage-f2-copilot-ohne-modell-route-mit-modell", A, "die Cloud-Route legt ein Modell fest: ohne Modell passt es nicht",
           COP2_LEER, "start.modell_route", einst=mit(EINSTELLUNGEN_2, lambda o: o["routen"][0].update(modell="gpt-5.6-sol")))
ausstehend("anfrage-f2-copilot-ohne-modell-grenze", A,
           "eine Grenze für copilot ohne Modellangabe macht Efforts wählbar: ohne Modell und Effort außerhalb der Grenze",
           COP2_LEER, "start.effort_grenze")
ausstehend("datei-f2-copilot-ohne-modell-grenze", D, "Startdatei: ohne Modell, die Grenze macht Efforts wählbar", COP2_LEER,
           "start.effort_grenze")
ausstehend("anfrage-f2-pi-ohne-modell-null", A, "pi mit modell null: das Modell bleibt Pflicht", dict(PI2, modell=None),
           "start.typ_falsch")
ausstehend("anfrage-f2-pi-ohne-modell-fehlt", A, "pi ohne Schlüssel modell: das Modell bleibt Pflicht", dict(PI2, modell=OHNE),
           "start.schluessel_fehlt")
ausstehend("anfrage-f2-opencode-ohne-modell-null", A, "opencode mit modell null: das Modell bleibt Pflicht",
           dict(OC2, modell=None), "start.typ_falsch")
ausstehend("datei-f2-claude-ohne-modell-fehlt", D, "Startdatei: claude ohne Schlüssel modell", dict(CL2, modell=OHNE),
           "start.schluessel_fehlt")
fall("anfrage-copilot-ohne-modell-null", A, "Fassung 1: copilot mit modell null, die CLI wählt das Modell",
     mit(COPILOT, lambda o: o.update(modell=None)), route_art="cloud")
fall("datei-copilot-ohne-modell-fehlt", D, "Fassung 1: Startdatei zu copilot ohne Schlüssel modell",
     mit(datei(COPILOT, "s-3"), lambda o: o.pop("modell")), route_art="cloud")
fall("anfrage-claude-ohne-modell-null", A, "Fassung 1: claude mit modell null", mit(CLOUD, lambda o: o.update(modell=None)),
     "start.typ_falsch")
fall("anfrage-pi-ohne-modell-fehlt", A, "Fassung 1: pi ohne Schlüssel modell", mit(LOKAL, lambda o: o.pop("modell")),
     "start.schluessel_fehlt")

OHNE_MODELL_ARGV = ["--model", "--reasoning-effort", "--auto-tier"]
for _name, _start, _beschreibung in (
        ("aufruf-f2-copilot-ohne-modell-null", COP2_LEER, "copilot mit modell null: weder --model noch --reasoning-effort"),
        ("aufruf-f2-copilot-ohne-modell-fehlt", COP2_FEHLT, "copilot ohne Schlüssel modell: weder --model noch --reasoning-effort")):
    aufruf_f2(_name, _beschreibung, {k: v for k, v in dict(_start, fortsetzung_von=None).items() if v is not OHNE},
              {"einstellungen": EINSTELLUNGEN_2}, sitzung="s-2")
    _erwartet = FAELLE[-1][2]
    _erwartet["argv_ohne"] = OHNE_MODELL_ARGV
    if any(a.startswith("--model") or a.startswith("--reasoning-effort") for a in _erwartet["harness_argv"]):
        raise SystemExit(f"FEHLER {_name}: Modell oder Effort im argv")
_inhalt = {"fassung": 2, "sitzung": "s-2", **{k: v for k, v in heim(dict(COP2_LEER, effort="low", fortsetzung_von=None)).items()
                                              if k != "fassung"}}
if code_f2(_inhalt, EINSTELLUNGEN_2, D) != "start.effort_ohne_modell":
    raise SystemExit("FEHLER aufruf-effort-copilot-ohne-modell: Referenz")
FAELLE.append(("aufruf-effort-copilot-ohne-modell",
               {"beschreibung": "Effort ohne Modell: Abbruch in Schritt 4 mit 65, kein Kind",
                "form": "aufruf", "lage": {**LAGE_GRUND, "einstellungen": EINSTELLUNGEN_2, "start": _inhalt}},
               {"exit": 65, "stderr": "start.effort_ohne_modell: Effort ohne Modell", "suche_gestartet": False,
                "modellweg_gestartet": False}))


# Effort weglassen (Entscheid des Orchestrators, 28.11.2026; Abschnitt „Effort weglassen“): copilot mit Modell und effort weglassen
# bekommt --model <modell> und kein --reasoning-effort, weder den Rückfall none noch eine Vorgabe. Stufe 18 prüft die Form als den
# Effort, den die CLI dann sendet (medium; Entscheid des Orchestrators, 28.11.2026): gültig, wenn kein Effort wählbar ist oder die
# Grenze medium erlaubt. pi, opencode und claude kennen den Wert nicht (Stufe 13a); ohne Modell ist es Stufe 13b. Das Modell kommt
# hier aus der Route (gpt-6-luna); die Grenze des Erststart-Profils (none und low) lehnt die Form ab.
LUNA = "gpt-6-luna"
EINST_LUNA = einst_vorgabe({"harness": "copilot", "modell": LUNA, "erlaubt": ["none", "low"]})
EINST_LUNA["routen"][0]["modell"] = LUNA
EINST_LUNA_VORGABE = copy.deepcopy(EINST_LUNA)
EINST_LUNA_VORGABE["effort"]["grenzen"][0]["vorgabe"] = "low"
EINST_LUNA_OHNE_NONE = copy.deepcopy(EINST_LUNA)
EINST_LUNA_OHNE_NONE["effort"]["grenzen"][0]["erlaubt"] = ["low", "medium"]
EINST_LUNA_MEDIUM = copy.deepcopy(EINST_LUNA)
EINST_LUNA_MEDIUM["effort"]["grenzen"][0]["erlaubt"] = ["none", "low", "medium"]
EINST_LUNA_LEER = copy.deepcopy(EINST_LUNA)
EINST_LUNA_LEER["effort"]["grenzen"] = [{"harness": "copilot", "modell": LUNA, "erlaubt": ["low"]},
                                        {"harness": "copilot", "klasse": "intern", "erlaubt": ["high"]}]
COP2_WEG = dict(COP2, modell=LUNA, effort=EFFORT_WEGLASSEN, name=None)
ausstehend("anfrage-f2-copilot-effort-weglassen", A,
           "copilot mit Modell der Route und effort weglassen: die Grenze erlaubt none und low, nicht medium, also außerhalb",
           COP2_WEG, "start.effort_grenze", einst=EINST_LUNA)
ausstehend("datei-f2-copilot-effort-weglassen", D, "Startdatei: effort weglassen, die Grenze erlaubt none und low, nicht medium",
           COP2_WEG, "start.effort_grenze", einst=EINST_LUNA)
ausstehend("anfrage-f2-copilot-effort-weglassen-ohne-block", A, "effort weglassen ohne Block effort: kein Effort wählbar",
           dict(COP2_WEG, modell="claude-sonnet-5.5"), None, einst=EINSTELLUNGEN_2)
ausstehend("anfrage-f2-copilot-effort-weglassen-vor-vorgabe", A,
           "effort weglassen bei Vorgabe low: die Grenze erlaubt medium nicht, die Vorgabe ändert das nicht",
           COP2_WEG, "start.effort_grenze", einst=EINST_LUNA_VORGABE)
ausstehend("anfrage-f2-copilot-effort-weglassen-ohne-none", A,
           "die Grenze erlaubt low und medium, nicht none: weglassen gilt, denn die CLI sendet medium",
           COP2_WEG, None, einst=EINST_LUNA_OHNE_NONE)
ausstehend("datei-f2-copilot-effort-weglassen-ohne-none", D, "Startdatei: weglassen, die Grenze erlaubt medium, nicht none",
           COP2_WEG, None, einst=EINST_LUNA_OHNE_NONE)
ausstehend("anfrage-f2-copilot-effort-weglassen-mit-medium", A, "die Grenze erlaubt none, low und medium: weglassen gilt",
           COP2_WEG, None, einst=EINST_LUNA_MEDIUM)
ausstehend("datei-f2-copilot-effort-weglassen-mit-medium", D, "Startdatei: weglassen, die Grenze erlaubt none, low und medium",
           COP2_WEG, None, einst=EINST_LUNA_MEDIUM)
ausstehend("anfrage-f2-copilot-effort-weglassen-leere-schnittmenge", A,
           "zwei passende Grenzen ohne gemeinsamen Effort: kein Effort wählbar, weglassen gilt", COP2_WEG, None,
           einst=EINST_LUNA_LEER)
ausstehend("anfrage-f2-copilot-effort-weglassen-ohne-modell", A, "effort weglassen mit modell null: ohne Modell gibt es keinen Effort",
           dict(COP2_LEER, effort=EFFORT_WEGLASSEN), "start.effort_ohne_modell", einst=EINSTELLUNGEN_2)
ausstehend("anfrage-f2-copilot-effort-weglassen-gross", A, "Weglassen groß geschrieben ist keine Form", dict(COP2_WEG, effort="Weglassen"),
           "start.effort_form", einst=EINST_LUNA)
ausstehend("anfrage-f2-pi-effort-weglassen", A, "pi kennt weglassen nicht", dict(PI2, effort=EFFORT_WEGLASSEN), "start.effort_unbekannt",
           einst=EINSTELLUNGEN_2)
ausstehend("anfrage-f2-opencode-effort-weglassen", A, "opencode kennt weglassen nicht", dict(OC2, effort=EFFORT_WEGLASSEN),
           "start.effort_unbekannt", einst=EINSTELLUNGEN_2)
ausstehend("anfrage-f2-claude-effort-weglassen", A, "claude kennt weglassen nicht", dict(CL2, effort=EFFORT_WEGLASSEN),
           "start.effort_unbekannt", einst=EINSTELLUNGEN_2)
ausstehend("anfrage-f1-effort-weglassen", A, "Fassung 1 kennt effort nicht, auch nicht weglassen",
           dict(COPILOT, effort=EFFORT_WEGLASSEN), "start.schluessel_unbekannt")
for _name, _start, _einst, _beschreibung in (
        ("aufruf-effort-copilot-weglassen-mit-medium", COP2_WEG, EINST_LUNA_MEDIUM,
         "Route mit Modell, Effort weggelassen, die Grenze erlaubt medium: --model gpt-6-luna und kein --reasoning-effort"),
        ("aufruf-effort-copilot-weglassen-ohne-none", COP2_WEG, EINST_LUNA_OHNE_NONE,
         "Effort weggelassen, die Grenze erlaubt low und medium: --model gpt-6-luna und kein --reasoning-effort"),
        ("aufruf-effort-copilot-weglassen-ohne-block", dict(COP2_WEG, modell="claude-sonnet-5.5"), EINSTELLUNGEN_2,
         "Effort weggelassen ohne Block: --model und kein --reasoning-effort")):
    aufruf_effort(_name, _beschreibung, _start, _einst)
    _erwartet = FAELLE[-1][2]
    _erwartet["argv_ohne"] = ["--reasoning-effort"]
    if _erwartet["harness_argv"][1:3] != ["--model", _start["modell"]] \
            or any(a.startswith("--reasoning-effort") for a in _erwartet["harness_argv"]) \
            or _erwartet["harness_zeile"]["effort"] != EFFORT_WEGLASSEN:
        raise SystemExit(f"FEHLER {_name}: argv oder Zeile")
aufruf_effort("aufruf-effort-copilot-weglassen", "die Grenze erlaubt none und low, nicht medium: weglassen endet mit 65, kein Kind",
              COP2_WEG, EINST_LUNA, "start.effort_grenze")
aufruf_effort("aufruf-effort-copilot-weglassen-vor-vorgabe",
              "Vorgabe low, die Grenze erlaubt medium nicht: weglassen endet mit 65, kein Kind",
              COP2_WEG, EINST_LUNA_VORGABE, "start.effort_grenze")
_inhalt = {"fassung": 2, "sitzung": "s-2", **{k: v for k, v in heim(dict(PI2, effort=EFFORT_WEGLASSEN, fortsetzung_von=None)).items()
                                              if k != "fassung"}}
if code_f2(_inhalt, EINSTELLUNGEN_2, D) != "start.effort_unbekannt":
    raise SystemExit("FEHLER aufruf-effort-pi-weglassen: Referenz")
FAELLE.append(("aufruf-effort-pi-weglassen",
               {"beschreibung": "pi kennt weglassen nicht: Abbruch in Schritt 4 mit 65, kein Kind",
                "form": "aufruf", "lage": {**LAGE_GRUND, "einstellungen": EINSTELLUNGEN_2, "start": _inhalt}},
               {"exit": 65, "stderr": "start.effort_unbekannt: Effort fuer diesen Harness unbekannt", "suche_gestartet": False,
                "modellweg_gestartet": False}))


# Gespräch einer Sitzung der Fassung 1 (Absatz „Vorgänger der Fassung 1“, Entscheid des Orchestrators, 27.11.2026): Schritt 8 legt
# gespraeche/<sitzung>/ mit gespraech.json ("kennung": null) an, ohne Zustandsordner des Harness und ohne Sitzungsoption.
AUFRUFE.append(("aufruf-f1-gespraech-ohne-kennung",
                "Start der Fassung 1: das Gespräch trägt keine Kennung, der Harness bekommt keine Sitzungsoption",
                {"start": datei(heim(LOKAL), "s-2"), "einstellungen": EINSTELLUNGEN_2},
                {"exec": "pi", "harness_argv": ["pi", *PI_GATE, "--provider", "wb-lokal", "--model", "qwen3:8b"], "stderr": "",
                 "suche_gestartet": True,
                 "gespraeche_danach": {"s-2": {"fassung": 1, "harness": "pi", "arbeitsordner": heim(LOKAL)["arbeitsordner"],
                                               "route": "lokal-beispiel", "kunde": "k-beispiel", "kennung": None}}}))

# Option --worker und Schritt 4b (Entscheid des Orchestrators, 28.11.2026; Abschnitt „Modell oder Effort beim Worker nicht wählbar“,
# Vertrag modellwahl): Nur mit --worker direkt nach dem Pfad von --meldung prüft „Lauf starten“ Modell und Effort gegen die Liste
# des Harness; jede andere Form ist 64 lauf.aufruf. Die Liste von copilot legt der Läufer an, wie der Halter sie schreibt
# (`modellliste`, gemessen `alter_ms` vor jetzt); den lokalen Server von pi spielt er an einem eigenen Port (`lokaler_server`).
# Vor Schritt 5 kein Kind und keine Ordnermarke; die Code-Zeile geht auch an den Dienst (`meldung`).
WORKER_ARGV = ["<programm>", "--meldung", "<meldung>", "--worker", "<start>"]
SONNET_JA = {"modell": COPILOT["modell"], "verfuegbar": "ja", "grund": None, "efforts": ["none", "low"]}
SONNET_NUR_NONE = dict(SONNET_JA, efforts=["none"])
SONNET_NEIN = dict(SONNET_JA, verfuegbar="nein", grund="picker_aus")
LUNA_JA = {"modell": "gpt-6-luna", "verfuegbar": "ja", "grund": None, "efforts": ["none", "low"]}
SERVER_DENKT = {"v1_models": {"object": "list", "data": [{"id": "qwen3:8b", "object": "model"}]},
                "api_tags": {"models": [{"name": "qwen3:8b", "capabilities": ["completion", "tools", "thinking"]}]}}
ANBIETER_PI = {"providers": {"wb-lokal": {"baseUrl": "http://127.0.0.1:11434/v1", "api": "openai-completions",
                                          "apiKey": "wb-ohne-schluessel", "models": [{"id": "qwen3:8b"}]}}}
ANBIETER_PI_DENKT = copy.deepcopy(ANBIETER_PI)
ANBIETER_PI_DENKT["providers"]["wb-lokal"]["models"][0]["reasoning"] = True
GRUENDE_4B = {"lauf.modellwahl_nicht_geprueft": "Modellliste nicht geprueft", "lauf.modell_nicht_waehlbar": "Modell nicht waehlbar",
              "lauf.effort_nicht_waehlbar": "Effort fuer dieses Modell nicht waehlbar"}


def _vorlage(name):
    for n, e, erw in FAELLE:
        if n == name:
            return copy.deepcopy(e), copy.deepcopy(erw)
    raise SystemExit(f"FEHLER: Vorlage {name} fehlt")


def aufruf_worker(name, beschreibung, vorlage, lage_mehr, soll_code=None, argv=WORKER_ARGV, anbieter=None):
    """Ein Start aus `vorlage` mit `argv`; mit soll_code endet er in Schritt 4b mit 69, sonst läuft er wie die Vorlage."""
    eintrag, erwartet = _vorlage(vorlage)
    eintrag["beschreibung"] = beschreibung
    eintrag["lage"].update({"argv": argv, **lage_mehr})
    if soll_code is not None:
        erwartet = {"exit": 69, "stderr": f"{soll_code}: {GRUENDE_4B[soll_code]}", "suche_gestartet": False,
                    "modellweg_gestartet": False, "ohne_marke": True, "meldung": f"69 {soll_code}"}
    elif anbieter is not None:
        erwartet["anbieter"] = anbieter
    FAELLE.append((name, eintrag, erwartet))


for _name, _beschreibung, _argv in (
        ("aufruf-worker-ohne-meldung", "--worker ohne --meldung: 64", ["<programm>", "--worker", "<start>"]),
        ("aufruf-worker-allein", "--worker allein: 64, keine Startdatei namens --worker", ["<programm>", "--worker"]),
        ("aufruf-worker-nach-startdatei", "--worker nach der Startdatei: 64",
         ["<programm>", "--meldung", "<meldung>", "<start>", "--worker"]),
        ("aufruf-worker-vor-meldung", "--worker vor --meldung: 64",
         ["<programm>", "--worker", "--meldung", "<meldung>", "<start>"]),
        ("aufruf-worker-doppelt", "--worker doppelt: 64",
         ["<programm>", "--meldung", "<meldung>", "--worker", "--worker", "<start>"]),
        ("aufruf-worker-als-startdatei", "--worker an der Stelle der Startdatei: 64",
         ["<programm>", "--meldung", "<meldung>", "--worker"])):
    _eintrag, _ = _vorlage("aufruf-effort-copilot-ausdruecklich")
    _eintrag["beschreibung"] = _beschreibung
    _eintrag["lage"].update({"argv": _argv, "modellliste": {"modelle": [SONNET_JA]}})
    FAELLE.append((_name, _eintrag, {"exit": 64, "stderr": "lauf.aufruf: genau ein Pfad erwartet", "suche_gestartet": False,
                                     "modellweg_gestartet": False, "ohne_marke": True}))

_COP = "aufruf-effort-copilot-ausdruecklich"
aufruf_worker("aufruf-worker-copilot-waehlbar", "Worker, copilot: Modell ja, Effort low in efforts: Schritt 5 und der Start wie ohne --worker",
              _COP, {"modellliste": {"modelle": [SONNET_JA, LUNA_JA]}})
aufruf_worker("aufruf-worker-copilot-keine-liste", "Worker, copilot ohne Liste des Halters: nicht geprüft, 69, kein Kind", _COP, {},
              "lauf.modellwahl_nicht_geprueft")
aufruf_worker("aufruf-worker-copilot-modell-nein", "Worker, copilot: das Modell ist nicht verfügbar (picker_aus): 69", _COP,
              {"modellliste": {"modelle": [SONNET_NEIN, LUNA_JA]}}, "lauf.modell_nicht_waehlbar")
aufruf_worker("aufruf-worker-copilot-modell-fehlt", "Worker, copilot: das Modell steht nicht in der Liste: 69", _COP,
              {"modellliste": {"modelle": [LUNA_JA]}}, "lauf.modell_nicht_waehlbar")
aufruf_worker("aufruf-worker-copilot-effort", "Worker, copilot: Modell ja, Effort low nicht in efforts: 69", _COP,
              {"modellliste": {"modelle": [SONNET_NUR_NONE]}}, "lauf.effort_nicht_waehlbar")
aufruf_worker("aufruf-worker-copilot-zu-alt", "Worker, copilot: Liste älter als 24 h: nicht geprüft", _COP,
              {"modellliste": {"modelle": [SONNET_JA], "alter_ms": 86_400_000 + 60_000}}, "lauf.modellwahl_nicht_geprueft")
aufruf_worker("aufruf-worker-copilot-zukunft", "Worker, copilot: Liste aus der Zukunft: nicht geprüft", _COP,
              {"modellliste": {"modelle": [SONNET_JA], "alter_ms": -600_000}}, "lauf.modellwahl_nicht_geprueft")
aufruf_worker("aufruf-worker-copilot-ordner-0755", "Worker, copilot: Ordner der Liste 0755: nicht geprüft", _COP,
              {"modellliste": {"modelle": [SONNET_JA], "ordner_modus": "0755"}}, "lauf.modellwahl_nicht_geprueft")
aufruf_worker("aufruf-worker-copilot-datei-0644", "Worker, copilot: Datei der Liste 0644: nicht geprüft", _COP,
              {"modellliste": {"modelle": [SONNET_JA], "datei_modus": "0644"}}, "lauf.modellwahl_nicht_geprueft")
aufruf_worker("aufruf-worker-copilot-verweis", "Worker, copilot: die Liste ist ein Verweis auf eine gültige Datei: nicht geprüft", _COP,
              {"modellliste": {"modelle": [SONNET_JA], "art": "verweis"}}, "lauf.modellwahl_nicht_geprueft")
aufruf_worker("aufruf-ohne-worker-copilot-keine-liste", "ohne --worker: ohne Liste startet copilot wie bisher", _COP, {},
              argv=["<programm>", "<start>"])
_PI = "aufruf-effort-pi-ohne-vorgabe"
aufruf_worker("aufruf-worker-pi-denkt", "Worker, pi: der lokale Server meldet thinking: Anbieter-Datei mit \"reasoning\": true", _PI,
              {"lokaler_server": SERVER_DENKT}, anbieter=ANBIETER_PI_DENKT)
aufruf_worker("aufruf-worker-pi-server-aus", "Worker, pi: der lokale Server ist nicht erreichbar: nicht geprüft", _PI,
              {"lokaler_server": "aus"}, "lauf.modellwahl_nicht_geprueft")
aufruf_worker("aufruf-ohne-worker-pi-denkt", "ohne --worker: keine Messung, die Anbieter-Datei bleibt ohne reasoning", _PI,
              {"lokaler_server": SERVER_DENKT}, argv=["<programm>", "<start>"], anbieter=ANBIETER_PI)


# Werte der Admins in Schritt 4b mit der Firmenvorgabe neben dem Programm (Vertrag 2, Abschnitt „Vergleich in Schritt 4b“, Fall 22
# und die Abbildung der Antwort des Lesers; Entscheid des Orchestrators, 04.12.2026). Ohne `lage.firmenvorgabe` legt der Läufer eine
# Firmenvorgabe mit den Werten der Einstellungsdatei hin (Grenzen des Blocks `effort`, beide Optionen des Pilots an); jeder Fall hier
# nennt seine eigene.
ADMIN_ERWEITERT = {"exit": 78, "stderr": "lauf.vorgabe_admin_erweitert: Wert der Admins weiter als die Vorgabe der Firma",
                   "suche_gestartet": False, "modellweg_gestartet": False, "ohne_marke": True}
FIRMA_UNSICHER = {"exit": 78,
                  "stderr": "lauf.vorgabe_unsicher: Vorgabe der Firma nicht sicher abgelegt (Besitzer oder Rechte stimmen nicht)",
                  "suche_gestartet": False, "modellweg_gestartet": False, "ohne_marke": True}
FIRMA_NONE_LOW = {"werte": {"effort.grenzen": [COP_NONE_LOW]}}
EINST_EIN_EFFORT_MEHR = einst_vorgabe(dict(COP_NONE_LOW, erlaubt=["none", "low", "medium"]))
AUFRUFE += [
    ("aufruf-firma-fall-22-liste-schalter-an",
     "Fall 22 wie Fall 2: Liste [shell], Schalter der Firma an, vorgabe.json mit shell: Start läuft",
     {"start": datei(COPILOT, "s-3"), "einstellungen": einst_werkzeuge(["shell"]),
      "firmenvorgabe": {"werte": {"optionen.copilot_ohne_rueckfrage": True}}},
     ok_cop(argv_cop(werte=["shell"]))),
    ("aufruf-firma-fall-22-ein-effort-mehr",
     "Fall 22 wie Fall 9: die Datei erlaubt für copilot und das Modell des Starts medium mehr als die Firma: erweitert, 78",
     {"start": datei(COPILOT, "s-3"), "einstellungen": EINST_EIN_EFFORT_MEHR, "firmenvorgabe": FIRMA_NONE_LOW},
     ADMIN_ERWEITERT),
    ("aufruf-firma-da-efforts-gleich", "Firmenvorgabe mit denselben Efforts wie die Datei (Fall 7): Start läuft",
     {"start": datei(COPILOT, "s-3"), "einstellungen": EINST_NONE_LOW, "firmenvorgabe": FIRMA_NONE_LOW},
     ok_cop(argv_cop())),
    ("aufruf-firma-ungueltig-ladefehler",
     "Firmenvorgabe ohne JSON (H4, Ladefehler): lauf.vorgabe_unsicher, auch ohne Werte der Firma in der Datei, 78",
     {"start": datei(COPILOT, "s-3"), "einstellungen": EINSTELLUNGEN_2, "firmenvorgabe": {"text": "kein json"}},
     FIRMA_UNSICHER),
    ("aufruf-firma-ungueltig-wert",
     "Firmenvorgabe mit einem Wert außerhalb des Katalogs: lauf.vorgabe_unsicher, auch ohne Werte der Firma in der Datei, 78",
     {"start": datei(COPILOT, "s-3"), "einstellungen": EINSTELLUNGEN_2,
      "firmenvorgabe": {"werte": {"optionen.copilot_telemetrie": "an"}}},
     FIRMA_UNSICHER),
    ("aufruf-firma-unsicher-modus-mit-effort",
     "Fall 19: Firmenvorgabe 0666, die Datei mit Block effort: lauf.vorgabe_unsicher, 78",
     {"start": datei(COPILOT, "s-3"), "einstellungen": EINST_NONE_LOW,
      "firmenvorgabe": dict(FIRMA_NONE_LOW, modus="0666")},
     FIRMA_UNSICHER),
    ("aufruf-firma-unsicher-verweis-mit-effort",
     "Fall 19: Firmenvorgabe als Verweis, die Datei mit Block effort: lauf.vorgabe_unsicher, 78",
     {"start": datei(COPILOT, "s-3"), "einstellungen": EINST_NONE_LOW,
      "firmenvorgabe": dict(FIRMA_NONE_LOW, art="verweis")},
     FIRMA_UNSICHER),
    ("aufruf-firma-unsicher-ohne-werte",
     "Fall 20: Firmenvorgabe 0666, die Datei ohne Block effort, ohne Liste, ohne Ziel der Telemetrie: Start läuft",
     {"start": datei(COPILOT, "s-3"), "einstellungen": EINSTELLUNGEN_2, "firmenvorgabe": {"modus": "0666"}},
     ok_cop(argv_cop())),
    ("aufruf-firma-fehlt-ohne-werte",
     "Fall 21: keine Firmenvorgabe, die Datei ohne diese drei Werte: Start läuft",
     {"start": datei(COPILOT, "s-3"), "einstellungen": EINSTELLUNGEN_2, "firmenvorgabe": {"art": "fehlt"}},
     ok_cop(argv_cop())),
    # Der Leser gibt fuer genau die fehlende Datei "fehlt" (pruefen_oder_fehlt); dann gibt es keine Werte der Firma, und ein
    # Block effort weitet (Vertrag 2, "Ohne Firmenvorgabe": kein Effort waehlbar; Entscheid des Orchestrators, 04.12.2026).
    ("aufruf-firma-fehlt-mit-effort",
     "keine Firmenvorgabe, die Datei mit Block effort: lauf.vorgabe_admin_erweitert, 78",
     {"start": datei(COPILOT, "s-3"), "einstellungen": EINST_NONE_LOW, "firmenvorgabe": {"art": "fehlt"}},
     ADMIN_ERWEITERT),
]


# Neue Fälle der Stufe 16a (Kundenachse). Einstellungen der Fassung 1 mit einer lokalen Route niedriger Klasse und Kunden je
# Regel des Tors: ohne erlaubt, mit verbotener Route, mit Freigabe für die Cloud-Route.
EINST_16A = copy.deepcopy(EINSTELLUNGEN)
EINST_16A["routen"].append({"schluessel": "lokal-intern", "art": "lokal", "klasse": "intern"})
EINST_16A["kunden"] = [
    {"schluessel": "k-beispiel", "erlaubt": ["lokal-beispiel", "lokal-intern"], "verboten": []},
    {"schluessel": "k-ohne"},
    {"schluessel": "k-verbot", "erlaubt": ["lokal-beispiel"], "verboten": ["lokal-beispiel"]},
    {"schluessel": "k-frei", "erlaubt": ["cloud-beispiel", "lokal-beispiel"], "verboten": []}]
EINST_16A["kundendaten_an_cloud"] = {"vorgabe": "nie", "freigaben": [{"route": "cloud-beispiel", "kunde": "k-frei"}]}
GESPERRT = "start.kunde_route_gesperrt"
fall("anfrage-16a-kunde-ohne-erlaubt", A, "Stufe 16a: Kunde ohne erlaubt auf lokaler Route (D10)",
     mit(LOKAL, lambda o: o.update(kunde="k-ohne")), GESPERRT, einstellungen=EINST_16A)
fall("anfrage-16a-route-verboten", A, "Stufe 16a: die Route steht in verboten des Kunden (D9 vor D10)",
     mit(LOKAL, lambda o: o.update(kunde="k-verbot")), GESPERRT, einstellungen=EINST_16A)
fall("anfrage-16a-cloud-erlaubt-ohne-freigabe", A,
     "Stufe 16a: Cloud-Route erlaubt, ohne Freigabe und ohne Eintrag in modellklassen (sichere Vorgabe)",
     mit(CLOUD, lambda o: o.update(kunde="k-beispiel")), GESPERRT,
     einstellungen=mit(EINST_16A, lambda o: o["kunden"][0]["erlaubt"].append("cloud-beispiel")))
fall("anfrage-16a-cloud-erlaubt-mit-freigabe", A,
     "Stufe 16a: Cloud-Route erlaubt und freigegeben, aber ohne Eintrag in modellklassen: gesperrt (sichere Vorgabe)",
     mit(CLOUD, lambda o: o.update(kunde="k-frei")), GESPERRT, einstellungen=EINST_16A)
fall("anfrage-16a-copilot-mit-freigabe", A, "Stufe 16a: copilot (Anbieter copilot) mit Freigabe, ohne Eintrag: gesperrt",
     mit(COPILOT, lambda o: o.update(kunde="k-frei")), GESPERRT, einstellungen=EINST_16A)
fall("anfrage-16a-lokal-klasse-zu-niedrig", A, "Stufe 16a: lokale Route mit Klasse intern bekommt keine Kundendaten (D6)",
     mit(LOKAL, lambda o: o.update(route="lokal-intern")), GESPERRT, einstellungen=EINST_16A)
fall("anfrage-16a-lokal-erlaubt", A, "Stufe 16a: lokale Route der höchsten Klasse, beim Kunden erlaubt: gültig",
     LOKAL, route_art="lokal", einstellungen=EINST_16A)
# Nachtrag 18.12.2026: Stufe 16a fragt mit der höchsten Klasse, nicht mit der Vorgabestufe. Mit der Vorgabestufe intern und
# der lokalen Route der Klasse intern, die der Kunde erlaubt, sperrt 16a trotzdem (D6).
fall("anfrage-16a-hoechste-klasse-nicht-vorgabestufe", A,
     "Stufe 16a fragt mit der höchsten Klasse: Vorgabestufe intern, lokale Route intern beim Kunden erlaubt: gesperrt",
     mit(LOKAL, lambda o: o.update(route="lokal-intern")), GESPERRT,
     einstellungen=mit(EINST_16A, lambda o: o.update(vorgabestufe="intern")))
fall("datei-16a-lokal-erlaubt", D, "Stufe 16a: Startdatei, lokale Route erlaubt: gültig", datei(LOKAL, "s-2"),
     route_art="lokal", einstellungen=EINST_16A)
fall("datei-16a-cloud-gesperrt", D, "Stufe 16a: Startdatei, Cloud mit Kunde: gesperrt", datei(CLOUD),
     GESPERRT, einstellungen=EINST_16A)
fall("anfrage-16a-ohne-kunde-cloud", A, "Stufe 16a: kunde null fragt das Tor nicht; Cloud bleibt gültig",
     mit(CLOUD, lambda o: o.update(kunde=None)), route_art="cloud", einstellungen=EINST_16A)
fall("anfrage-16a-ohne-kunde-lokal-intern", A, "Stufe 16a: kunde null auf der lokalen Route niedriger Klasse bleibt gültig",
     mit(LOKAL, lambda o: o.update(kunde=None, route="lokal-intern")), route_art="lokal", einstellungen=EINST_16A)
fall("anfrage-16a-vor-stufe-17", A, "Stufe 16a geht vor Stufe 17: pi auf Cloud-Route mit Kunde",
     mit(LOKAL, lambda o: o.update(route="cloud-beispiel")), GESPERRT, einstellungen=EINST_16A)
fall("anfrage-16a-nach-stufe-16", A, "Stufe 16 geht vor 16a: unbekannter Kunde auf Cloud-Route",
     mit(CLOUD, lambda o: o.update(kunde="k-fremd")), "start.kunde_unbekannt", einstellungen=EINST_16A)

# Stufe 16a mit Einträgen in modellklassen (Vertrag regelebenen, Abschnitt 15.20: die Liste von modellklassen::wirksam). Das
# Feld modellklassen des Falls ist diese Liste, oder {"code": "ebenen.wert_ungueltig"}, wenn sie nicht lesbar ist. Ohne das Feld
# gibt es keinen Eintrag. Die Cloud-Route cloud-kd hat die höchste Klasse; k-frei hat sie erlaubt und freigegeben (D11).
# copilot hat auf einer Cloud-Route immer einen Anbieter (Vertrag modellwahl), claude nur, wenn die Route ihren Schlüssel an
# api.anthropic.com bindet (M18); ohne ihn gibt kein Eintrag claude frei.
EINST_16A_MK = mit(EINST_16A, lambda o: (
    o["routen"].append({"schluessel": "cloud-kd", "art": "cloud", "klasse": "kundendaten"}),
    o["kunden"][3]["erlaubt"].append("cloud-kd"),
    o["kundendaten_an_cloud"]["freigaben"].append({"route": "cloud-kd", "kunde": "k-frei"})))
KL3 = ["oeffentlich", "intern", "kundendaten"]


def mk(anbieter, klassen, modell=None, sichere_vorgabe=False):
    """Ein Eintrag der wirksamen Liste (regelebenen, $defs/modellklassen_wirksam)."""
    e = {"anbieter": anbieter}
    if modell is not None:
        e["modell"] = modell
    e.update(klassen=klassen, herkunft="firma" if not sichere_vorgabe else "gruppe g-beispiel",
             sichere_vorgabe=sichere_vorgabe)
    return e


COP_KD = mit(COPILOT, lambda o: o.update(kunde="k-frei", route="cloud-kd"))
fall("anfrage-16a-cloud-mit-modellklassen", A,
     "Stufe 16a: Cloud-Route der höchsten Klasse, erlaubt und freigegeben, der Anbieter copilot sieht alle Klassen: gültig",
     COP_KD, route_art="cloud", einstellungen=EINST_16A_MK, modellklassen=[mk("copilot", KL3)])
fall("datei-16a-cloud-mit-modellklassen", D, "Stufe 16a: dieselbe Lage als Startdatei: gültig",
     datei(COP_KD, "s-3"), route_art="cloud", einstellungen=EINST_16A_MK, modellklassen=[mk("copilot", KL3)])
fall("anfrage-16a-copilot-mit-modellklassen", A,
     "Stufe 16a: Eintrag genau für Anbieter und Modell des Starts vor dem Eintrag des Anbieters: gültig",
     COP_KD, route_art="cloud", einstellungen=EINST_16A_MK,
     modellklassen=[mk("copilot", ["oeffentlich"]), mk("copilot", KL3, modell="claude-sonnet-5.5")])
fall("anfrage-16a-modellklassen-zu-niedrig", A,
     "Stufe 16a: der Eintrag des Modells hat die höchste Klasse nicht: gesperrt (D16)",
     COP_KD, GESPERRT, einstellungen=EINST_16A_MK,
     modellklassen=[mk("copilot", KL3), mk("copilot", ["oeffentlich", "intern"], modell="claude-sonnet-5.5")])
fall("anfrage-16a-tor-einstellungen-kaputt", A,
     "Stufe 16a: modellklassen ist nicht lesbar (ebenen.wert_ungueltig): kein Tor, gesperrt (fail closed)",
     COP_KD, GESPERRT, einstellungen=EINST_16A_MK, modellklassen={"code": "ebenen.wert_ungueltig"})
fall("anfrage-16a-modellklassen-klasse-unbekannt", A,
     "Stufe 16a: ein Eintrag nennt eine Klasse, die die Einstellungen nicht kennen: das Tor lehnt ab, gesperrt (fail closed)",
     COP_KD, GESPERRT, einstellungen=EINST_16A_MK, modellklassen=[mk("copilot", KL3 + ["geheim"])])
fall("anfrage-16a-modellklassen-sichere-vorgabe", A,
     "Stufe 16a: die Firma hat keinen Eintrag (sichere_vorgabe); eine Cloud-Route bekommt die höchste Klasse nie: gesperrt",
     COP_KD, GESPERRT, einstellungen=EINST_16A_MK, modellklassen=[mk("copilot", KL3, sichere_vorgabe=True)])
fall("anfrage-16a-modellklassen-anderes-modell", A,
     "Stufe 16a: nur ein anderes Modell des Anbieters hat einen Eintrag; für dieses gilt die sichere Vorgabe: gesperrt",
     COP_KD, GESPERRT, einstellungen=EINST_16A_MK, modellklassen=[mk("copilot", KL3, modell="gpt-6-luna")])
fall("anfrage-16a-claude-mit-modellklassen", A,
     "Stufe 16a: claude hat an dieser Route keinen Anbieter; der Schnitt über alle Einträge und die sichere Vorgabe sperrt",
     mit(CLOUD, lambda o: o.update(kunde="k-frei", route="cloud-kd")), GESPERRT, einstellungen=EINST_16A_MK,
     modellklassen=[mk("copilot", KL3)])


def anthropic(einst, route, schluessel=True):
    """Dieselben Einstellungen in Fassung 2, die Route bindet ihren Schlüssel an api.anthropic.com (M18)."""
    def aendern(o):
        o["fassung"] = 2
        r = next(r for r in o["routen"] if r["schluessel"] == route)
        r["netzziele"] = [{"host": "api.anthropic.com", "port": 443, "zugriff": "kopf-einsetzen", "schluessel": schluessel,
                           "pfade": [{"methode": "POST", "pfad": "/v1/messages"}]}]
        for r in o["routen"]:
            r.setdefault("netzziele", [])
            if r["art"] == "lokal":
                r.setdefault("ziel", "http://127.0.0.1:11434/v1")
                r.setdefault("modell", "qwen3:8b")
    return mit(einst, aendern)


CLD_KD = mit(CLOUD, lambda o: o.update(kunde="k-frei", route="cloud-kd"))
fall("anfrage-16a-claude-anthropic", A,
     "Stufe 16a: claude an einer Route mit gebundenem Ziel api.anthropic.com hat den Anbieter anthropic; sein Eintrag sieht alle "
     "Klassen: gültig", CLD_KD, route_art="cloud", einstellungen=anthropic(EINST_16A_MK, "cloud-kd"),
     modellklassen=[mk("anthropic", KL3)])
fall("anfrage-16a-claude-anthropic-eintrag-copilot", A,
     "Stufe 16a: dieselbe Route, der Eintrag gilt dem Anbieter copilot: gesperrt", CLD_KD, GESPERRT,
     einstellungen=anthropic(EINST_16A_MK, "cloud-kd"), modellklassen=[mk("copilot", KL3)])
fall("anfrage-16a-modellklassen-ohne-kunde", A,
     "Stufe 16a: kunde null fragt das Tor nicht, auch wenn modellklassen nicht lesbar ist: gültig",
     mit(COP_KD, lambda o: o.update(kunde=None)), route_art="cloud", einstellungen=EINST_16A_MK,
     modellklassen={"code": "ebenen.wert_ungueltig"})
fall("anfrage-16a-lokal-sichere-vorgabe", A,
     "Stufe 16a: auf einer lokalen Route enthält die sichere Vorgabe die höchste Klasse: gültig",
     mit(LOKAL, lambda o: o.update(kunde="k-frei")), route_art="lokal", einstellungen=EINST_16A_MK,
     modellklassen=[mk("wb-lokal", KL3, sichere_vorgabe=True)])
fall("anfrage-16a-lokal-modellklassen-zu-niedrig", A,
     "Stufe 16a: ein Eintrag engt auch eine lokale Route ein: gesperrt",
     mit(LOKAL, lambda o: o.update(kunde="k-frei")), GESPERRT, einstellungen=EINST_16A_MK,
     modellklassen=[mk("wb-lokal", ["oeffentlich", "intern"])])
AUFRUFE.append(("aufruf-16a-cloud-mit-kunde", "Stufe 16a in Schritt 4: Cloud-Start mit Kunde endet vor jedem Kind",
                {"start": datei(CLOUD), "einstellungen": EINSTELLUNGEN_2},
                {"exit": 65, "stderr": "start.kunde_route_gesperrt: Route fuer diesen Kunden gesperrt",
                 "suche_gestartet": False}))
# Lokale Route der höchsten Klasse, beim Kunden erlaubt: der Lauf erreicht das Kind. Der Zwilling ohne Kunde erwartet byte-gleich
# dieselben argv und Umgebungen; den Kunden tragen nur die Startdatei, die Ordnermarke und die Gesprächsdatei, nie argv oder Umgebung.
_LOKAL_GUELTIG = next(e for e in AUFRUFE if e[0] == "aufruf-gueltig-lokal")
AUFRUFE.append(("aufruf-16a-lokal-mit-kunde",
                "Stufe 16a in Schritt 4: lokale Route der höchsten Klasse, beim Kunden erlaubt: der Lauf erreicht das Kind",
                copy.deepcopy(_LOKAL_GUELTIG[2]), copy.deepcopy(_LOKAL_GUELTIG[3])))
AUFRUFE.append(("aufruf-16a-lokal-ohne-kunde",
                "Zwilling zu aufruf-16a-lokal-mit-kunde mit kunde null: argv und Umgebungen gleich",
                {**copy.deepcopy(_LOKAL_GUELTIG[2]), "start": dict(_LOKAL_GUELTIG[2]["start"], kunde=None)},
                copy.deepcopy(_LOKAL_GUELTIG[3])))
assert AUFRUFE[-2][2]["start"]["kunde"] == "k-beispiel" and AUFRUFE[-2][3] == AUFRUFE[-1][3]
# Cloud mit Kunde, Freigabe und Eintrag in modellklassen der Firmenvorgabe (Vertrag regelebenen, Abschnitt 15.20): der Lauf
# erreicht das Kind wie aufruf-gueltig-copilot. Ohne den Eintrag ist derselbe Start gesperrt (sichere Vorgabe). Der Läufer legt
# die Firmenvorgabe mit den Werten der Datei an; werte_dazu kommt hinzu.
EINST_16A_MK2 = mit(EINSTELLUNGEN_2, lambda o: (
    o["routen"][0].update(klasse="kundendaten"),
    o["kunden"].append({"schluessel": "k-frei", "erlaubt": ["cloud-beispiel"], "verboten": []}),
    o["kundendaten_an_cloud"]["freigaben"].append({"route": "cloud-beispiel", "kunde": "k-frei"})))
_COP_GUELTIG = next(e for e in AUFRUFE if e[0] == "aufruf-gueltig-copilot")
AUFRUFE.append(("aufruf-16a-cloud-mit-modellklassen",
                "Stufe 16a in Schritt 4: copilot auf Cloud-Route mit Kunde, Freigabe und Eintrag der Firma in modellklassen: "
                "der Lauf erreicht das Kind",
                {"start": datei(mit(COPILOT, lambda o: o.update(kunde="k-frei")), "s-3"), "einstellungen": EINST_16A_MK2,
                 "firmenvorgabe": {"werte_dazu": {"modellklassen": [{"anbieter": "copilot", "klassen": KL3}]}}},
                copy.deepcopy(_COP_GUELTIG[3])))
AUFRUFE.append(("aufruf-16a-cloud-ohne-modellklassen",
                "Gegenstück zu aufruf-16a-cloud-mit-modellklassen ohne Eintrag: die Freigabe allein reicht nicht, gesperrt",
                {"start": datei(mit(COPILOT, lambda o: o.update(kunde="k-frei")), "s-3"), "einstellungen": EINST_16A_MK2},
                {"exit": 65, "stderr": "start.kunde_route_gesperrt: Route fuer diesen Kunden gesperrt",
                 "suche_gestartet": False}))


# ---------------------------------------------------------------- Stufen 13c und 15b: Feld berater (Vertrag modellwahl, Abschnitt 10)
# Entscheid des Orchestrators, 04.12.2026 (A199). berater ist ein optionaler Schlüssel der Fassung 2: fehlt er oder ist er null,
# bleibt alles wie bisher. Stufe 15b prüft die Regel 10.3 von modellwahl; claude hat den Anbieter
# anthropic nur an einer Route, die ihren Schlüssel an api.anthropic.com bindet (M18); an jeder anderen Route und bei jedem anderen
# Harness endet ein Start mit berater mit modellwahl.paar_ungueltig (fail closed). Die Fälle halten beides fest; ohne Kunde, damit Stufe 16a sie
# nicht berührt (außer dem einen Fall mit modellklassen).
HAIKU, OPUS, FABLE = "claude-haiku-5-5", "claude-opus-5-5", "claude-fable-5-2"
CLAUDE2 = dict(CLOUD, fassung=2, modell=HAIKU, kunde=None, effort=None, name=None)
COP2_OHNE_KUNDE = dict(COPILOT, fassung=2, kunde=None, effort=None, name=None)
PAAR_UNGUELTIG = "modellwahl.paar_ungueltig"


def paar(arbeitet, beraet, anbieter="anthropic"):
    return {"anbieter": anbieter, "arbeitet": arbeitet, "beraet": beraet}


def berater_fall(name, beschreibung, start, code=None, modellpaare=None, form=A, route_art=None, modellklassen=None,
                 einstellungen=None):
    fall(name, form, beschreibung, start, code, einstellungen=einstellungen, route_art=route_art,
         modellklassen=modellklassen)
    if modellpaare is not None:
        FAELLE[-1][1]["modellpaare"] = modellpaare


berater_fall("anfrage-15b-paar-erlaubt", "claude, Haiku arbeitet, Opus berät, Paar erlaubt: gesperrt, weil claude an der Route "
             "keinen Anbieter trägt (M18; Grund anbieter_ohne_advisor)", dict(CLAUDE2, berater=OPUS), PAAR_UNGUELTIG,
             modellpaare=[paar(HAIKU, OPUS)])
berater_fall("anfrage-15b-advisor-nicht-belegt", "copilot hat keinen Advisor (Grund advisor_nicht_ja)",
             dict(COP2_OHNE_KUNDE, berater="claude-sonnet-5.5"), PAAR_UNGUELTIG,
             modellpaare=[paar("claude-sonnet-5.5", "claude-sonnet-5.5", "copilot")])
berater_fall("anfrage-15b-advisor-bedrock", "Paar über bedrock erlaubt; die Route nennt keinen Anbieter, gesperrt (Grund "
             "anbieter_ohne_advisor)", dict(CLAUDE2, berater=OPUS), PAAR_UNGUELTIG, modellpaare=[paar(HAIKU, OPUS, "bedrock")])
berater_fall("anfrage-15b-berater-niedriger", "Opus arbeitet, Haiku berät: gesperrt (vor dem Rang greift der fehlende Anbieter)",
             dict(CLAUDE2, modell=OPUS, berater=HAIKU), PAAR_UNGUELTIG, modellpaare=[paar(OPUS, HAIKU)])
berater_fall("anfrage-15b-paar-nicht-erlaubt", "Haiku mit Fable ohne Paar des Admins: gesperrt", dict(CLAUDE2, berater=FABLE),
             PAAR_UNGUELTIG)
berater_fall("anfrage-15b-paare-kaputt", "Paare nicht lesbar (ebenen.wert_ungueltig): gesperrt", dict(CLAUDE2, berater=OPUS),
             PAAR_UNGUELTIG, modellpaare={"code": "ebenen.wert_ungueltig"})
berater_fall("anfrage-16a-berater-ohne-klasse", "Kunde, nur das arbeitende Modell hat die Klasse: Stufe 15b sperrt vor 16a",
             dict(CLAUDE2, kunde="k-frei", berater=OPUS), PAAR_UNGUELTIG, modellpaare=[paar(HAIKU, OPUS)],
             einstellungen=EINST_16A_MK,
             modellklassen=[{"anbieter": "anthropic", "modell": HAIKU, "klassen": KL3, "sichere_vorgabe": False}])
berater_fall("anfrage-15b-ohne-berater", "Fassung 2 ohne den Schlüssel berater: wie bisher gültig", CLAUDE2, route_art="cloud")
berater_fall("anfrage-15b-berater-null", "berater null: wie ohne Schlüssel gültig", dict(CLAUDE2, berater=None),
             route_art="cloud")
berater_fall("anfrage-13c-berater-ohne-modell", "copilot ohne Modell mit berater: start.berater_ohne_modell",
             mit(dict(COP2_OHNE_KUNDE, berater="claude-sonnet-5.5"), lambda o: o.pop("modell")), "start.berater_ohne_modell")
# claude an einer Route mit dem Anbieter anthropic (M18)
EINST_ANT = anthropic(EINSTELLUNGEN_2, "cloud-beispiel")
PAAR_NICHT_ERLAUBT = "modellwahl.paar_nicht_erlaubt"
berater_fall("anfrage-15b-anthropic-paar-erlaubt", "Route mit gebundenem Ziel api.anthropic.com, Haiku arbeitet, Opus berät, Paar "
             "erlaubt: gültig", dict(CLAUDE2, berater=OPUS), modellpaare=[paar(HAIKU, OPUS)], route_art="cloud",
             einstellungen=EINST_ANT)
berater_fall("anfrage-15b-anthropic-paar-fehlt", "dieselbe Route ohne Paar des Admins: modellwahl.paar_nicht_erlaubt",
             dict(CLAUDE2, berater=OPUS), PAAR_NICHT_ERLAUBT, modellpaare=[], einstellungen=EINST_ANT)
berater_fall("anfrage-15b-anthropic-berater-niedriger", "dieselbe Route, Opus arbeitet, Haiku berät: gesperrt (Grund "
             "berater_niedriger)", dict(CLAUDE2, modell=OPUS, berater=HAIKU), PAAR_UNGUELTIG, modellpaare=[paar(OPUS, HAIKU)],
             einstellungen=EINST_ANT)
berater_fall("anfrage-15b-anthropic-ohne-schluessel", "das Ziel api.anthropic.com ohne Schlüssel der Route gibt keinen Anbieter: "
             "gesperrt (Grund anbieter_ohne_advisor)", dict(CLAUDE2, berater=OPUS), PAAR_UNGUELTIG, modellpaare=[paar(HAIKU, OPUS)],
             einstellungen=anthropic(EINSTELLUNGEN_2, "cloud-beispiel", schluessel=False))
# Gegenfälle zur Form
berater_fall("anfrage-15b-berater-typ", "berater ist eine Zahl: start.typ_falsch", dict(CLAUDE2, berater=5), "start.typ_falsch")
berater_fall("anfrage-15b-berater-form", "berater mit Leerzeichen: start.modell_form", dict(CLAUDE2, berater="claude opus"),
             "start.modell_form")
berater_fall("anfrage-15b-berater-fassung-1", "berater in Fassung 1: start.schluessel_unbekannt",
             dict(CLOUD, kunde=None, berater=OPUS), "start.schluessel_unbekannt")
berater_fall("anfrage-15b-pi-berater", "pi hat keinen Advisor: gesperrt (Grund advisor_nicht_ja)",
             dict(LOKAL, fassung=2, kunde=None, effort=None, name=None, berater="qwen3:8b"), PAAR_UNGUELTIG)
berater_fall("datei-15b-berater", "Startdatei mit berater: gesperrt; das Schreiben gibt den Schlüssel unverändert zurück",
             datei(dict(CLAUDE2, fortsetzung_von=None, berater=OPUS)), PAAR_UNGUELTIG, form=D,
             modellpaare=[paar(HAIKU, OPUS)])
AUFRUFE.append(("aufruf-15b-paar-erlaubt", "Startdatei mit berater und erlaubtem Paar: lauf sperrt vor dem Kind (Stufe 15b, "
                "M18, Route ohne api.anthropic.com); der Berater wird nicht übergeben",
                {"start": datei(dict(CLAUDE2, fortsetzung_von=None, berater=OPUS))},
                {"exit": 65, "stderr": "modellwahl.paar_ungueltig: Berater-Paar ungueltig", "suche_gestartet": False}))
AUFRUFE.append(("aufruf-15b-anthropic-paar-fehlt", "claude an einer Route mit dem Anbieter anthropic: lauf liest noch keine Paare des "
                "Admins (Katalogschlüssel modellpaare von regelebenen), also gesperrt vor dem Kind",
                {"start": datei(dict(CLAUDE2, fortsetzung_von=None, berater=OPUS)), "einstellungen": EINST_ANT},
                {"exit": 65, "stderr": "modellwahl.paar_nicht_erlaubt: Berater-Paar nicht erlaubt", "suche_gestartet": False}))
AUFRUFE.append(("aufruf-15b-paar-nicht-erlaubt", "copilot mit berater: gesperrt vor dem Kind",
                {"start": datei(dict(COP2_OHNE_KUNDE, fortsetzung_von=None, berater="claude-sonnet-5.5"), "s-3")},
                {"exit": 65, "stderr": "modellwahl.paar_ungueltig: Berater-Paar ungueltig", "suche_gestartet": False}))


# ---------------------------------------------------------------- Stufe 16a (Kundenachse, Entscheid des Orchestrators, 04.12.2026)
# Stufe 16a fragt das Tor darf (Vertrag 3 mit Nachtrag A194) für eine Einheit des Kunden des Starts. Die Einstellungsdatei
# kennt keine Einträge modellklassen (Quelle: regelebenen); ohne Eintrag gilt die sichere Vorgabe, also ist jeder Cloud-Start
# mit Kunde gesperrt. Auf einer lokalen Route gelten D6 (Klasse der Route) und D9, D10 (verboten, erlaubt) des Kunden.
# Die Umstellung der vorhandenen Fälle geschieht hier an einer Stelle, nach Entscheid A:
#  - ein gültiger Fall mit Kunde, den 16a sperrt, erwartet start.kunde_route_gesperrt; dazu ein Zwilling mit kunde null
#    (Name mit -ohne-kunde), der die alte Erwartung behält;
#  - ein Fall, der heute an Stufe 17 oder 18 scheitert und den 16a sperrt, sowie jeder aufruf-Fall mit gesperrtem Start
#    bekommt kunde null statt k-beispiel; seine Erwartung bleibt.
# Ein Fall mit kunde null ändert nie seine Erwartung (Bedingung des Inhabers von Vertrag 1).
SPAETER = {"start.harness_route_unvertraeglich", "start.effort_grenze"}
UMGESTELLT = []  # (name, alt, neu)
OHNE_KUNDE = []  # (name, Zweck)
ZWILLINGE = []   # Name


def gesperrt_16a(start, einst):
    """True, wenn Stufe 16a den Start sperrt; nur für einen Start, der Stufe 16 besteht."""
    kunde = start.get("kunde") if isinstance(start, dict) else None
    if not isinstance(kunde, str):
        return False
    route = {r["schluessel"]: r for r in einst["routen"]}.get(start.get("route"))
    eintrag = {k["schluessel"]: k for k in einst["kunden"]}.get(kunde)
    if route is None or eintrag is None:
        return False
    if route["art"] == "cloud" or route["klasse"] != einst["klassen"][-1]:
        return True
    return route["schluessel"] in eintrag.get("verboten", []) or route["schluessel"] not in eintrag.get("erlaubt", [])


def kunde_weg(obj):
    """Ersetzt k-beispiel in den Feldern kunde, kunde_alt und kunde_neu durch null, in jeder Tiefe."""
    if isinstance(obj, dict):
        return {k: (None if k in ("kunde", "kunde_alt", "kunde_neu") and v == "k-beispiel" else kunde_weg(v))
                for k, v in obj.items()}
    if isinstance(obj, list):
        return [kunde_weg(x) for x in obj]
    return obj


def mit_modellklassen(lage):
    """True, wenn die Firmenvorgabe eines Aufruf-Falls Einträge in modellklassen trägt: der Fall trägt seine Erwartung selbst."""
    return "modellklassen" in lage.get("firmenvorgabe", {}).get("werte_dazu", {})


def stufe_16a():
    """Stellt FAELLE und AUFRUFE auf Stufe 16a um (siehe oben)."""
    neu = []
    for name, eintrag, erwartet in FAELLE:
        if "modellklassen" in eintrag:
            # die Fälle mit Einträgen in modellklassen tragen ihre Erwartung selbst
            neu.append((name, eintrag, erwartet))
            continue
        if eintrag["form"] in (A, D) and "text" in eintrag:
            try:
                start = json.loads(eintrag["text"])
            except (ValueError, RecursionError):
                start = None
            if gesperrt_16a(start, eintrag["einstellungen"]):
                if erwartet.get("gueltig") is True:
                    neu.append((name, eintrag, {"gueltig": False, "code": "start.kunde_route_gesperrt"}))
                    UMGESTELLT.append((name, "gueltig, route_art " + str(erwartet.get("route_art")), "start.kunde_route_gesperrt"))
                    if text(start) == eintrag["text"]:
                        zwilling = dict(eintrag, text=text(dict(start, kunde=None)),
                                        beschreibung=eintrag["beschreibung"] + "; ohne Kunde (Zwilling zu Stufe 16a)")
                        neu.append((name + "-ohne-kunde", zwilling, erwartet))
                        ZWILLINGE.append(name + "-ohne-kunde")
                    continue
                if erwartet.get("code") in SPAETER:
                    neu.append((name, dict(eintrag, text=text(dict(start, kunde=None))), erwartet))
                    OHNE_KUNDE.append((name, eintrag["beschreibung"]))
                    # the twin keeps the customer: stage 16a stops it before the later stage
                    zwilling = dict(eintrag, beschreibung=eintrag["beschreibung"] + "; mit Kunde (Zwilling zu Stufe 16a)")
                    neu.append((name + "-mit-kunde", zwilling, {"gueltig": False, "code": "start.kunde_route_gesperrt"}))
                    ZWILLINGE.append(name + "-mit-kunde")
                    continue
        elif (eintrag["form"] == "aufruf" and not mit_modellklassen(eintrag["lage"])
              and gesperrt_16a(eintrag["lage"].get("start"), eintrag["lage"].get("einstellungen", EINSTELLUNGEN))):
            neu.append((name, kunde_weg(eintrag), kunde_weg(erwartet)))
            OHNE_KUNDE.append((name, eintrag["beschreibung"]))
            continue
        neu.append((name, eintrag, erwartet))
    FAELLE[:] = neu
    aufrufe = []
    for name, beschreibung, lage, erwartet in AUFRUFE:
        if not name.startswith("aufruf-16a-") and gesperrt_16a(lage.get("start"), lage.get("einstellungen", EINSTELLUNGEN)):
            aufrufe.append((name, beschreibung, kunde_weg(lage), kunde_weg(erwartet)))
            OHNE_KUNDE.append((name, beschreibung))
        else:
            aufrufe.append((name, beschreibung, lage, erwartet))
    AUFRUFE[:] = aufrufe


# Feld `git` der Startdatei (Abschnitt „Feld `git`“; Entscheid des Orchestrators, 15.12.2026): nur die Datei der Fassung 2 trägt es.
GIT_ANGABEN = {"repo": "/srv/beispiel/person", "name": "agent-1", "grundzweig": "main"}
GIT2 = dict(LOKAL, fassung=2, effort=None, name=None)
ausstehend("datei-f2-git", D, "git mit Repo der Person, Name des Agenten und Grundzweig", dict(GIT2, git=GIT_ANGABEN), None,
           einst=EINSTELLUNGEN_2)
for _n, _was, _teil in [
    ("zweig-tief", "Grundzweig mit Schrägstrich, Punkt und @", {"grundzweig": "feature/a.b@c"}),
    ("name-lang", "Name mit 64 Zeichen", {"name": "a" * 64}),
]:
    ausstehend(f"datei-f2-git-{_n}", D, f"git: {_was}", dict(GIT2, git=dict(GIT_ANGABEN, **_teil)), None, einst=EINSTELLUNGEN_2)
for _n, _was, _teil in [
    ("name-gross", "Name mit Großbuchstabe", {"name": "Agent-1"}),
    ("name-punkt", "Name mit Punkt", {"name": "agent.1"}),
    ("name-strich", "Name beginnt mit einem Strich", {"name": "-agent"}),
    ("name-65", "Name mit 65 Zeichen", {"name": "a" * 65}),
    ("repo-relativ", "repo ist kein absoluter Pfad", {"repo": "person"}),
    ("repo-eltern", "repo trägt ein Segment ..", {"repo": "/srv/beispiel/../person"}),
    ("zweig-option", "Grundzweig beginnt mit einem Strich", {"grundzweig": "-b"}),
    ("zweig-head", "Grundzweig ist HEAD", {"grundzweig": "HEAD"}),
    ("zweig-lock", "ein Glied des Grundzweigs endet auf .lock", {"grundzweig": "a.lock/b"}),
    ("zweig-reflog", "Grundzweig trägt @{", {"grundzweig": "main@{1}"}),
    ("zweig-leer", "Grundzweig ist leer", {"grundzweig": ""}),
]:
    ausstehend(f"datei-f2-git-{_n}", D, f"git: {_was}", dict(GIT2, git=dict(GIT_ANGABEN, **_teil)), "start.git_form",
               einst=EINSTELLUNGEN_2)
for _n, _was, _git, _code in [
    ("fremd", "unbekannter Schlüssel in git", dict(GIT_ANGABEN, anker="x"), "start.schluessel_unbekannt"),
    ("fehlt", "git ohne grundzweig", {k: v for k, v in GIT_ANGABEN.items() if k != "grundzweig"}, "start.schluessel_fehlt"),
    ("null", "git ist null; ohne Angaben fehlt der Schlüssel", None, "start.typ_falsch"),
    ("zahl", "name ist eine Zahl", dict(GIT_ANGABEN, name=1), "start.typ_falsch"),
]:
    ausstehend(f"datei-f2-git-{_n}", D, _was, dict(GIT2, git=_git), _code, einst=EINSTELLUNGEN_2)
ausstehend("anfrage-f2-git", A, "die Anfrage der Ansicht trägt git: nur der Dienst setzt es", dict(GIT2, git=GIT_ANGABEN),
           "start.schluessel_unbekannt", einst=EINSTELLUNGEN_2)


# Schritt 6g (Abschnitt „Eigener Git-Ordner des Agenten“; Entscheide des Orchestrators, 14.12.2026 und 15.12.2026). Die Person
# arbeitet im Repo GIT_PERSON mit den Zweigen main und zwei; dessen config trägt, was einrichtung-umstellen setzt: core.hooksPath
# und werkbank.agentenrefs, dazu eine Identität. Der Arbeitsordner /srv/beispiel/projekt ist leer, die Startdatei trägt git, und die
# eigene Konfiguration den Schlüssel `ausfuhrtor` mit dem Hookordner GIT_HOOKORDNER. Der Läufer von lauf baut diese Welt mit
# echtem git; den zweiten Start prüfen die Fälle in rust/crates/lauf/src/git_ordner/tests.rs, die Bindung im Einschluss die in
# rust/crates/einschluss/tests/git_ordner.rs.
GIT_PERSON = GIT_ANGABEN["repo"]
GIT_OBJEKTE = GIT_PERSON + "/.git/objects"
GIT_LAGE = {"person": GIT_PERSON, "ausfuhrtor": True}
GIT_BINDUNGEN = [["--ro-bind", GIT_OBJEKTE, GIT_OBJEKTE]]
GIT_HOOKORDNER = "/srv/beispiel/ausfuhrtor/hooks"
GIT_HOOKPFAD = "lauf.hookpfad_fehlt: Hookpfad der Sitzung nicht einrichtbar"
GIT_UMSTELLEN = ("\nlauf.git_einrichtung: wb-export-tor einrichtung-umstellen --hookordner " + GIT_HOOKORDNER + " --repo " + GIT_PERSON
                 + " --hookpfad-setzen")
# Die acht Variablen der Sitzung, in fester Reihenfolge.
GIT_UMGEBUNG = [["GIT_CONFIG_COUNT", "3"], ["GIT_CONFIG_KEY_0", "core.hooksPath"], ["GIT_CONFIG_VALUE_0", GIT_HOOKORDNER],
                ["GIT_CONFIG_KEY_1", "gc.auto"], ["GIT_CONFIG_VALUE_1", "0"],
                ["GIT_CONFIG_KEY_2", "maintenance.auto"], ["GIT_CONFIG_VALUE_2", "false"],
                ["GIT_ALLOW_PROTOCOL", "https:ssh"]]
GIT_MENSCH = "lauf.mensch_hookpfad_fehlt: Repo der Person ohne Hookpfad\nlauf.git_hookpfad grund="
GIT_ZUSTIMMUNG = "lauf.git_zustimmung_fehlt: Zustimmung zu refs/agenten fehlt\nlauf.git_zustimmung grund="
GIT_AUFBAU = "lauf.git_aufbau: Repo des Agenten nicht einrichtbar\nlauf.git_aufbau grund="
GIT_UNTERMODUL = ("lauf.git_untermodul: Repo mit Untermodulen\nlauf.git_untermodul grund=%s\n"
                  "lauf.git_hinweis: Repos mit Untermodulen sind nicht moeglich")
GIT_HARNESS_ORT = "lauf.harness_form_ungemessen: Paketform des Harness nicht gemessen\nlauf.harness_form: git-ort"
GIT_ZEILENENDE = "lauf.git_zeilenende: Einstellung zum Zeilenende unbekannt\nlauf.git_zeilenende grund="
# Nach dem Ende holt „Lauf starten“ die Arbeit; der aufzeichnende Einschluss des Läufers hat keine neuen Commits.
GIT_LEER = "lauf.git_hinweis: keine neuen Commits des Agenten"
GIT_START = {"exec": "pi", "eltern_ist_programm": True, "stderr": GIT_LEER, "git_umgebung": GIT_UMGEBUNG, "anker": True,
             "bindungen_nach_arbeitsordner": GIT_BINDUNGEN}


def git_nein(stderr):
    return {"exit": 69, "stderr": stderr, "suche_gestartet": False, "arbeit": [], "anker": False}


def git_lage(angaben=GIT_ANGABEN, **aenderung):
    start = dict(GIT2, arbeitsordner="/srv/beispiel/projekt", fortsetzung_von=None)
    if angaben is not None:
        start["git"] = angaben
    return {"start": datei(start, "s-2"), "einstellungen": EINSTELLUNGEN_2, "einschluss_variante": "a-starter",
            "git": dict(GIT_LAGE, **aenderung)}


AUFRUFE += [
    ("aufruf-git-klon",
     "erster Start mit Ausfuhrtor: Anker beim Repo der Person, geteilter Klon des Grundzweigs im Arbeitsordner mit der Identität der "
     "Person; die Beschreibung trägt git, und direkt nach dem Arbeitsordner steht nur die lesende Bindung der Objekte der Person",
     git_lage(),
     dict(GIT_START, arbeit=[".git", "a"],
          beschreibung={"git": {"objekte": GIT_OBJEKTE, "hookordner": GIT_HOOKORDNER, "ausgabe": None}},
          agent_konfig={"user.name": "Ada L", "user.email": "ada@example.org", "remote.origin.url": GIT_PERSON + "/.git"})),
    ("aufruf-git-klon-kopie",
     "werkbank.agentenrefs = ohne-anker: volle Kopie ohne Anker und ohne Bindung am Repo der Person",
     git_lage(konfig_dazu={"werkbank.agentenrefs": "ohne-anker"}),
     {"exec": "pi", "eltern_ist_programm": True, "stderr": GIT_LEER, "git_umgebung": GIT_UMGEBUNG, "anker": False,
      "arbeit": [".git", "a"], "ohne_git_bindungen": True}),
    ("aufruf-git-person-im-heim",
     "das Repo der Person liegt im Heim: der Agent startet, gebunden sind nur die Objekte der Person",
     git_lage(dict(GIT_ANGABEN, repo="/heim/beispiel/person"), person="/heim/beispiel/person"),
     dict(GIT_START, bindungen_nach_arbeitsordner=[["--ro-bind"] + ["/heim/beispiel/person/.git/objects"] * 2])),
    ("aufruf-git-person-geheim",
     "das Repo der Person liegt unter einem Geheimnis-Segment: der Starter weist ab, kein Agent startet",
     git_lage(dict(GIT_ANGABEN, repo="/heim/beispiel/.ssh/person"), person="/heim/beispiel/.ssh/person"),
     {"exit": 5, "stderr": STARTER_ZEILE + "\nlauf.einschluss_teil: 5 verboten", "suche_gestartet": True}),
    ("aufruf-git-ohne-angaben",
     "der Arbeitsordner liegt in einem Repo, aber die Startdatei trägt kein git: kein Agent startet",
     git_lage(None, arbeit_dazu=".git"),
     dict(git_nein(GIT_AUFBAU + "angaben"), arbeit=[".git"])),
    ("aufruf-git-ohne-repo",
     "weder git in der Startdatei noch ein .git am Arbeitsordner: der Lauf startet wie bisher, ohne Feld git (Gegenprobe)",
     git_lage(None),
     {"exec": "pi", "eltern_ist_programm": True, "stderr": "", "ohne_git_bindungen": True, "git_umgebung": [], "arbeit": [],
      "anker": False}),
    ("aufruf-git-grundzweig-fehlt",
     "der Grundzweig besteht nicht bei der Person: kein Agent startet, nichts entsteht",
     git_lage(dict(GIT_ANGABEN, grundzweig="fehlt")),
     git_nein(GIT_AUFBAU + "grundzweig")),
    ("aufruf-git-anker-ohne-eintrag",
     "der Anker des Agenten besteht, aber der Agenteneintrag fehlt: kein Agent startet, der Anker bleibt",
     git_lage(anker="main"),
     dict(git_nein(GIT_AUFBAU + "teilweise"), anker=True)),
    ("aufruf-git-arbeitsordner-voll",
     "beim ersten Start liegt schon eine Datei im Arbeitsordner: kein Agent startet, die Datei bleibt",
     git_lage(arbeit_dazu="fremd"),
     dict(git_nein(GIT_AUFBAU + "teilweise"), arbeit=["fremd"])),
    ("aufruf-git-konfig-include",
     "config des Repos der Person trägt include.path: kein Agent startet",
     git_lage(konfig_dazu={"include.path": "/srv/beispiel/fremd.cfg"}),
     git_nein(GIT_HOOKPFAD + "\nlauf.git_hookpfad grund=include\nlauf.git_hinweis: include und includeIf aus der config des "
              "Repos entfernen")),
    ("aufruf-git-ohne-schluessel",
     "die eigene Konfiguration trägt den Schlüssel ausfuhrtor nicht: alles wie bisher, kein Feld git, kein Klon, kein Anker",
     git_lage(ausfuhrtor=False),
     {"exec": "pi", "eltern_ist_programm": True, "stderr": "", "ohne_git_bindungen": True, "git_umgebung": [], "arbeit": [],
      "anker": False}),
    ("aufruf-git-schluessel-kaputt",
     "der Hookordner des Schlüssels ausfuhrtor ist kein absoluter Pfad: kein Agent startet, nie still ohne Tor",
     git_lage(hookordner="ausfuhrtor/hooks"),
     git_nein(GIT_HOOKPFAD)),
    ("aufruf-git-umgebung-git-dir",
     "GIT_DIR in der Umgebung des Starts: kein Agent startet, nichts wird still entfernt",
     dict(git_lage(), umgebung={"GIT_DIR": "/srv/beispiel/anderswo.git"}),
     git_nein("lauf.git_umgebung: Git-Variable in der Umgebung gesetzt")),
    ("aufruf-git-umgebung-git-config-count",
     "GIT_CONFIG_COUNT in der Umgebung des Starts (jede Variable, die mit GIT_CONFIG beginnt): kein Agent startet",
     dict(git_lage(), umgebung={"GIT_CONFIG_COUNT": "1", "GIT_CONFIG_KEY_0": "core.hooksPath",
                                "GIT_CONFIG_VALUE_0": "/dev/null"}),
     git_nein("lauf.git_umgebung: Git-Variable in der Umgebung gesetzt")),
    ("aufruf-git-trace-erreicht-git-nicht",
     "GIT_TRACE steht nicht in der Liste und beendet den Start nicht; die git-Aufrufe von Lauf starten laufen mit geleerter "
     "Umgebung, also schreibt kein git die Spur",
     dict(git_lage(), umgebung={"GIT_TRACE": "/srv/beispiel/git-spur"}),
     dict(GIT_START, datei_fehlt="/srv/beispiel/git-spur")),
    ("aufruf-git-mensch-ohne-hookpfad",
     "die config des Repos der Person trägt kein core.hooksPath: kein Agent startet, die Meldung nennt den Einrichtungsschritt in "
     "der vollen Form, die die Person unverändert ausführen kann; das Repo der Person bleibt unverändert",
     git_lage(konfig_weg=["core.hooksPath"]),
     dict(git_nein(GIT_MENSCH + "fehlt" + GIT_UMSTELLEN), konfig_fehlt=["core.hooksPath"])),
    ("aufruf-git-mensch-hookpfad-fremd",
     "core.hooksPath der Person zeigt auf einen anderen Ordner: kein Agent startet, der Wert bleibt",
     git_lage(konfig_dazu={"core.hooksPath": "/srv/beispiel/fremd"}),
     dict(git_nein(GIT_MENSCH + "falsch" + GIT_UMSTELLEN), konfig={"core.hooksPath": "/srv/beispiel/fremd"})),
    ("aufruf-git-mensch-config-worktree-hookpfad",
     "die config.worktree der Person trägt core.hooksPath, auch den richtigen Ordner: kein Agent startet",
     git_lage(dateien_dazu={"config.worktree": "[core]\n\thooksPath = " + GIT_HOOKORDNER + "\n"}),
     git_nein(GIT_MENSCH + "config_worktree\nlauf.git_hinweis: core.hooksPath aus config.worktree entfernen")),
    ("aufruf-git-zustimmung-fehlt",
     "werkbank.agentenrefs fehlt: kein Agent startet, die Meldung nennt den Einrichtungsschritt",
     git_lage(konfig_weg=["werkbank.agentenrefs"]),
     dict(git_nein(GIT_ZUSTIMMUNG + "fehlt" + GIT_UMSTELLEN), konfig_fehlt=["werkbank.agentenrefs"])),
    ("aufruf-git-zustimmung-fremd",
     "werkbank.agentenrefs trägt einen anderen Wert als erlaubt und ohne-anker: kein Agent startet",
     git_lage(konfig_dazu={"werkbank.agentenrefs": "ja"}),
     git_nein(GIT_ZUSTIMMUNG + "fremd" + GIT_UMSTELLEN)),
    ("aufruf-git-config-schreibbar",
     "Gruppe und andere dürfen die config des Repos der Person schreiben: kein Agent startet",
     git_lage(konfig_modus="0666"),
     git_nein(GIT_AUFBAU + "config_rechte" + GIT_UMSTELLEN)),
    ("aufruf-git-geteilt",
     "core.sharedRepository gibt einer Gruppe Schreibrechte: kein Agent startet",
     git_lage(konfig_dazu={"core.sharedRepository": "group"}),
     git_nein(GIT_AUFBAU + "geteilt\nlauf.git_hinweis: core.sharedRepository gibt einer Gruppe Schreibrechte")),
    ("aufruf-git-alternates",
     "objects/info/alternates der Person trägt eine Zeile, deren Ziel fehlt: kein Agent startet",
     git_lage(dateien_dazu={"objects/info/alternates": "/srv/beispiel/fehlt/objects\n"}),
     git_nein(GIT_AUFBAU + "alternates\nlauf.git_hinweis: Repos mit eigenen objects/info/alternates sind nicht moeglich")),
    ("aufruf-git-alternates-leer",
     "eine leere Datei objects/info/alternates zählt wie keine: der Lauf startet (Gegenprobe)",
     git_lage(dateien_dazu={"objects/info/alternates": "\n"}),
     GIT_START),
    ("aufruf-git-untermodul-gitlink",
     "der Grundzweig enthält einen Gitlink: kein Agent startet",
     git_lage(im_baum="gitlink"),
     git_nein(GIT_UNTERMODUL % "gitlink")),
    ("aufruf-git-untermodul-gitmodules",
     "der Grundzweig enthält .gitmodules: kein Agent startet",
     git_lage(im_baum=".gitmodules"),
     git_nein(GIT_UNTERMODUL % "gitmodules")),
    ("aufruf-git-zeilenende-fremd",
     "core.autocrlf trägt einen Wert, den git nicht kennt: kein Agent startet",
     git_lage(konfig_dazu={"core.autocrlf": "ja"}),
     git_nein(GIT_ZEILENENDE + "autocrlf")),
    ("aufruf-git-zeilenende-gesetzt",
     "core.autocrlf, core.eol und core.safecrlf in Schreibweisen, die git kennt: der Lauf startet, und der Klon trägt sie in der einen "
     "Form (Gegenprobe)",
     git_lage(konfig_dazu={"core.autocrlf": "On", "core.eol": "CRLF", "core.safecrlf": "warn"}),
     dict(GIT_START, agent_konfig={"core.autocrlf": "true", "core.eol": "crlf", "core.safecrlf": "warn"})),
    ("aufruf-git-harness-im-git-ordner",
     "das Programm eines anderen Harness der Konfiguration liegt bei den Objekten der Person, die der Einschluss bindet: kein Agent startet, und weder Anker noch Klon entstehen",
     git_lage(harness_dazu={"opencode": GIT_OBJEKTE + "/werkzeug/opencode"}),
     git_nein(GIT_HARNESS_ORT)),
    ("aufruf-git-harness-neben-git-ordner",
     "Gegenprobe: dasselbe Programm liegt im Git-Ordner der Person neben den Objekten; der Einschluss bindet es nicht, und der Lauf startet",
     git_lage(harness_dazu={"opencode": GIT_PERSON + "/.git/daneben/opencode"}),
     GIT_START),
    ("aufruf-git-harness-verweis-im-arbeitsordner",
     "das Programm eines anderen Harness der Konfiguration ist ein Verweis im Arbeitsordner, sein Ziel liegt außerhalb: kein Agent "
     "startet, denn der Agent könnte den Verweis für den nächsten Start umlenken",
     git_lage(harness_dazu={"opencode": {"ort": "/srv/beispiel/projekt/werkzeug/opencode", "ziel": "/srv/beispiel/werkzeug/opencode"}}),
     dict(git_nein(GIT_HARNESS_ORT), arbeit=["werkzeug"])),
    ("aufruf-git-harness-verweis-daneben",
     "Gegenprobe: derselbe Verweis mit demselben Ziel liegt außerhalb aller Orte von git, der Lauf startet wie bisher",
     git_lage(harness_dazu={"opencode": {"ort": "/srv/beispiel/verweise/opencode", "ziel": "/srv/beispiel/werkzeug/opencode"}}),
     GIT_START),
]


def main():
    stufe_16a()
    for teil in ("faelle", "erwartet"):
        ordner = HIER / teil
        ordner.mkdir(exist_ok=True)
        for alt in ordner.glob("*.json"):
            alt.unlink()
    for name, eintrag, erwartet in FAELLE:
        (HIER / "faelle" / f"{name}.json").write_text(text(eintrag), encoding="utf-8")
        (HIER / "erwartet" / f"{name}.json").write_text(text(erwartet), encoding="utf-8")
    for name, beschreibung, lage, erwartet in AUFRUFE:
        eintrag = {"beschreibung": beschreibung, "form": "aufruf",
                   "lage": {"argv": ["<programm>", "<start>"], "datei_modus": "0600", "datei_art": "datei",
                            "einstellungen": EINSTELLUNGEN, "ordner_vorhanden": True, "einschluss": True,
                            "suche": "bereit", "harness_vorhanden": True, **lage}}
        (HIER / "faelle" / f"{name}.json").write_text(text(eintrag), encoding="utf-8")
        (HIER / "erwartet" / f"{name}.json").write_text(text(erwartet), encoding="utf-8")
    # faelle-ausstehend/ und erwartet-ausstehend/ gibt es seit dem Bau von lauf (27.11.2026) nicht mehr
    for teil in ("faelle-ausstehend", "erwartet-ausstehend"):
        ordner = HIER / teil
        if ordner.is_dir():
            for alt in ordner.glob("*.json"):
                alt.unlink()
            ordner.rmdir()
    print(f"{len(FAELLE) + len(AUFRUFE)} Fälle geschrieben")


if __name__ == "__main__":
    main()
