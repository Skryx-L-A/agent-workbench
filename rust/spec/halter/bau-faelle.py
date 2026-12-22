#!/usr/bin/env python3
"""Erzeugt die sichtbaren Fälle des Halter-Vertrags: faelle/<name>.json und erwartet/<name>.json.

Aufruf: python3 -I rust/spec/halter/bau-faelle.py
Die Signaturen der Scheine entstehen aus zwei festen Beispielsamen (unten). Sie sind Testschlüssel ohne
Wert außerhalb dieser Fälle; kein echter Schlüssel der Stelle steht im Repo.
"""
import base64
import copy
import hashlib
import json
import shutil
import sys
from pathlib import Path

HIER = Path(__file__).resolve().parent
sys.dont_write_bytecode = True
sys.path.insert(0, str(HIER))
import werkzeug as w  # noqa: E402

STELLE = hashlib.sha256(b"halter-vertrag-beispiel-stelle").digest()
FREMD = hashlib.sha256(b"halter-vertrag-beispiel-fremd").digest()
KID = "stelle-mcp-1"
SID_A = "S-1-5-21-1000-1000-1000-1001"
SID_B = "S-1-5-21-1000-1000-1000-1002"
PERSON_A = "ps_" + "a1" * 16
PERSON_B = "ps_" + "b2" * 16
LAUF = "l-beispiel"
JETZT = 1795000000000
START = JETZT - 3600000
VORSCHAU = "c3" * 32

LAGE = {
    "aufrufer": {"rolle": "hub", "konto": SID_A, "vertreter": False},
    "jetzt_ms": JETZT,
    "start_ms": START,
    "kids": {KID: base64.b64encode(w.oeffentlich(STELLE)).decode()},
    "benutzt": [],
    "nachweis_gueltig": True,
    "konfig": {
        "ziele": {"cloud-beispiel": {"pfade": ["POST /v1/messages"], "schluessel": "modell.cloud-beispiel"}},
        "server": {"tickets": {"schluessel": "mcp.tickets", "freigabe": True,
                               "werkzeuge": {"update": "schreibend", "get": "lesend"}},
                   "notizen": {"schluessel": "mcp.notizen", "freigabe": False,
                               "werkzeuge": {"anlegen": "schreibend"}}},
    },
    "geheimnisse": [
        {"name": "modell.cloud-beispiel", "konto": None, "person": None},
        {"name": "mcp.tickets", "konto": SID_A, "person": PERSON_A},
        {"name": "mcp.notizen", "konto": SID_A, "person": PERSON_A},
        {"name": "mcp.wiki", "konto": SID_B, "person": PERSON_B},
    ],
}
LAGE["konfig"]["server"]["wiki"] = {"schluessel": "mcp.wiki", "freigabe": True, "werkzeuge": {"seite": "lesend"}}

FAELLE = {}
# Fälle für Teile, die noch nicht gebaut sind (Nachtrag Halter unter Windows): faelle-ausstehend/ und erwartet-ausstehend/
AUSSTEHEND = {}


def lage_klassen():
    """Lage mit den drei Klassen des Nachtrags 18.12.2026 (Abschnitt 15.2) am Server tickets."""
    l = lage()
    l["konfig"]["server"]["tickets"]["werkzeuge"] = {"update": "unumkehrbar", "get": "lesen", "neu": "umkehrbar"}
    return l


def lage(rolle="hub", **aenderung):
    l = copy.deepcopy(LAGE)
    l["aufrufer"]["rolle"] = rolle
    for k, v in aenderung.items():
        l[k] = v
    return l


KONTO_ZIEL = "konto-beispiel"
KONTO_PFADE = ["GET /copilot_internal/*", "GET /responses", "POST /chat/completions"]


def lage_konto(rolle="bruecke", konto=SID_A, strom=None):
    """Lage mit einem Modellziel, dessen Geheimnis eine Anmeldung der Person ist (Nachtrag B05)."""
    l = lage(rolle)
    l["aufrufer"]["konto"] = konto
    l["konfig"]["ziele"][KONTO_ZIEL] = {"pfade": KONTO_PFADE, "schluessel": "anmeldung." + KONTO_ZIEL}
    l["geheimnisse"].append({"name": "anmeldung." + KONTO_ZIEL, "konto": SID_A, "person": None})
    if strom is not None:
        l["strom"] = strom
    return l


def zeile(obj):
    return w.kanonisch(obj)


def fall(name, beschreibung, text=None, *, roh=None, code=None, lage_=None, form="anfrage", erzeugt=None, sammlung=None):
    f = {"beschreibung": beschreibung, "form": form}
    if erzeugt is not None:
        f["erzeugt"] = erzeugt
    elif roh is not None:
        f["b64"] = base64.b64encode(roh).decode()
    else:
        f["text"] = text
    if form == "anfrage":
        f["lage"] = lage_ if lage_ is not None else lage()
    erw = {"gueltig": code is None}
    if code is not None:
        erw["code"] = code
    ziel = FAELLE if sammlung is None else sammlung
    assert name not in FAELLE and name not in AUSSTEHEND, name
    ziel[name] = (f, erw)


def schein(daten_aend=None, *, schluessel=STELLE, nach_signatur=None, argumente=None, vorschau=VORSCHAU,
           person=PERSON_A, werkzeug="update", server="tickets"):
    argumente = {"id": "t-1", "status": "erledigt"} if argumente is None else argumente
    daten = {"ablauf": JETZT + 30000, "anfrage": "mf-1794999000000-7", "art": "mcp-schein",
             "ausgestellt": JETZT - 10000,
             "digest": w.digest(server, werkzeug, argumente, person, vorschau),
             "einmal": "5e" * 16, "fassung": 1, "kid": KID, "lauf": LAUF}
    daten.update(daten_aend or {})
    sig = w.signieren(schluessel, w.kanonisch_bytes(daten))
    daten = dict(daten, **(nach_signatur or {}))
    return {"daten": daten, "signatur": base64.b64encode(sig).decode()}


# ---- Nachtrag 18.12.2026 (Vertrag 6, Abschnitt 20): der Schein, wie die Stelle ihn beim Einlösen ausstellt ----
# Die Stelle lädt 10 min vor JETZT, die Anfrage mf-<laden>-1 der Sitzung s-1 wird 10 s vor JETZT erteilt, die
# Einlösefrist ist 30000 ms. Das Salz des Starts ist im Test fest (32 Byte 0x07). Der Test
# `der_schein_der_stelle_ist_der_fall_des_halters` der Stelle stellt mit denselben Werten genau diesen Schein aus.
STELLE_LADEN = JETZT - 600000
STELLE_SALZ = bytes([7]) * 32
STELLE_ANFRAGE = "mf-%d-1" % STELLE_LADEN
STELLE_LAUF = "s-1"
STELLE_ARGUMENTE = {"id": "t-1", "status": "erledigt"}
STELLE_VORSCHAU = "tickets update " + w.kanonisch(STELLE_ARGUMENTE)
STELLE_VORSCHAU_SHA256 = hashlib.sha256(STELLE_VORSCHAU.encode()).hexdigest()
STELLE_KID = "stelle-mcp-" + hashlib.sha256(w.oeffentlich(STELLE)).hexdigest()[:16]


def schein_der_stelle(*, schluessel=STELLE):
    daten = {"ablauf": JETZT + 20000, "anfrage": STELLE_ANFRAGE, "art": "mcp-schein", "ausgestellt": JETZT - 10000,
             "digest": w.digest("tickets", "update", STELLE_ARGUMENTE, PERSON_A, STELLE_VORSCHAU_SHA256),
             "einmal": hashlib.sha256(STELLE_SALZ + STELLE_ANFRAGE.encode()).hexdigest()[:32],
             "fassung": 1, "kid": STELLE_KID, "lauf": STELLE_LAUF}
    sig = w.signieren(schluessel, w.kanonisch_bytes(daten))
    return {"daten": daten, "signatur": base64.b64encode(sig).decode()}


def lage_stelle(**aenderung):
    """Lage mit der kid der Stelle aus ihrem Schlüssel (Abschnitt 20 der Stelle)."""
    l = lage(**aenderung)
    l["kids"][STELLE_KID] = base64.b64encode(w.oeffentlich(STELLE)).decode()
    return l


def mcp_stelle(argumente=None, schein_=None):
    return mcp(argumente=STELLE_ARGUMENTE if argumente is None else argumente,
               schein_=schein_der_stelle() if schein_ is None else schein_,
               vorschau=STELLE_VORSCHAU_SHA256, lauf=STELLE_LAUF)


def mcp(werkzeug="update", argumente=None, schein_=..., server="tickets", person=PERSON_A, vorschau=VORSCHAU,
        lauf=LAUF, **zusatz):
    a = {"argumente": {"id": "t-1", "status": "erledigt"} if argumente is None else argumente,
         "fassung": 1, "id": 7, "lauf": lauf, "op": "mcp.aufruf", "person": person, "server": server,
         "vorschau_sha256": vorschau, "werkzeug": werkzeug}
    if schein_ is ...:
        schein_ = schein() if werkzeug == "update" else None
    if schein_ is not None:
        a["schein"] = schein_
    a.update(zusatz)
    return a


def vorhanden(**zusatz):
    a = {"fassung": 1, "id": "q-1", "name": "mcp.tickets", "op": "schluessel.vorhanden"}
    a.update(zusatz)
    return a


def modell(**zusatz):
    a = {"abfrage": None, "fassung": 1, "id": "m-1",
         "koerper_b64": base64.b64encode(b'{"model":"claude-sonnet-5-5"}').decode(),
         "kopf": {"anthropic-version": "2023-06-01", "content-type": "application/json"},
         "methode": "POST", "op": "modell.aufruf", "pfad": "/v1/messages", "ziel": "cloud-beispiel"}
    a.update(zusatz)
    return a


def konto_modell(**zusatz):
    a = modell(ziel=KONTO_ZIEL, methode="GET", pfad="/copilot_internal/user", koerper_b64="",
               kopf={"accept": "application/json"})
    a.update(zusatz)
    return a


def strom(**zusatz):
    a = {"abfrage": None, "fassung": 1, "id": "m-2",
         "kopf": {"sec-websocket-key": "dGhlIHNhbXBsZSBub25jZQ==", "sec-websocket-version": "13"},
         "op": "modell.strom", "pfad": "/responses", "ziel": KONTO_ZIEL}
    a.update(zusatz)
    return a


def suche(**zusatz):
    a = {"fassung": 1, "id": "u-1", "op": "modell.suche", "pfade": ["/srv/beispiel/arbeit"], "ziel": KONTO_ZIEL}
    a.update(zusatz)
    return a


def setzen(**zusatz):
    a = {"fassung": 1, "id": "s-1", "nachweis": "nw-beispiel", "name": "mcp.tickets", "op": "schluessel.setzen",
         "wert_b64": base64.b64encode(b"beispielwert").decode()}
    a.update(zusatz)
    return a


def ohne(obj, feld):
    obj = dict(obj)
    del obj[feld]
    return obj


def bauen():
    # ---- gültig ----
    fall("a-vorhanden-hub", "Hub fragt, ob sein Token vorhanden ist", zeile(vorhanden()))
    fall("a-vorhanden-oberflaeche", "Oberfläche fragt nach einem Schlüssel", zeile(vorhanden()), lage_=lage("oberflaeche"))
    fall("a-vorhanden-id-zahl", "id als ganze Zahl", zeile(vorhanden(id=9007199254740991)))
    # vorhanden nach ziel (Nachtrag 25.11.2026): genau eines von name und ziel, ziel nur für die Rolle bruecke
    def nach_ziel(ziel="cloud-beispiel"):
        return ohne(vorhanden(id="q-2", ziel=ziel), "name")

    ohne_geheimnis = lage("bruecke")
    ohne_geheimnis["konfig"]["ziele"]["leer-beispiel"] = {"pfade": ["POST /v1/messages"], "schluessel": "modell.leer-beispiel"}
    fall("a-vorhanden-ziel-bruecke", "Brücke fragt nach dem Geheimnis eines Ziels; der Halter löst den Namen über halter.json auf",
         zeile(nach_ziel()), lage_=lage("bruecke"))
    fall("a-vorhanden-ziel-anmeldung", "Brücke fragt nach dem Ziel, dessen Geheimnis die Anmeldung des eigenen Kontos ist",
         zeile(nach_ziel(KONTO_ZIEL)), lage_=lage_konto())
    fall("a-vorhanden-ziel-ohne-geheimnis", "bekanntes Ziel ohne Geheimnis: gültig, die Antwort ist vorhanden false (nicht ziel_unbekannt)",
         zeile(nach_ziel("leer-beispiel")), lage_=ohne_geheimnis)
    fall("s07-hub-vorhanden-ziel", "Gegenprobe zu a-vorhanden-ziel-bruecke: der Hub darf nicht nach ziel fragen", zeile(nach_ziel()),
         code="halter.rolle")
    fall("s07-oberflaeche-vorhanden-ziel", "die Oberfläche darf nicht nach ziel fragen", zeile(nach_ziel()), code="halter.rolle",
         lage_=lage("oberflaeche"))
    fall("s08-vorhanden-name-und-ziel", "vorhanden mit name und ziel zugleich", zeile(vorhanden(ziel="cloud-beispiel")),
         code="halter.schluessel_unbekannt", lage_=lage("bruecke"))
    fall("s09-vorhanden-ohne-name-und-ziel", "vorhanden ohne name und ohne ziel", zeile(ohne(vorhanden(), "name")),
         code="halter.schluessel_fehlt", lage_=lage("bruecke"))
    fall("s11-vorhanden-ziel-gross", "ziel mit Großbuchstaben ist keine Kennung", zeile(nach_ziel("Cloud-beispiel")),
         code="halter.wert_form", lage_=lage("bruecke"))
    fall("s14-vorhanden-ziel-unbekannt", "vorhanden nach einem Ziel, das nicht in halter.json steht: Fehler, nicht false",
         zeile(nach_ziel("cloud-fremd")), code="halter.ziel_unbekannt", lage_=lage("bruecke"))
    fall("a-modell-gueltig", "Brücke ruft das Modell über ein bekanntes Ziel", zeile(modell()), lage_=lage("bruecke"))
    fall("a-mcp-lesend", "lesender MCP-Aufruf ohne Schein", zeile(mcp("get", {"id": "t-1"}, None)))
    fall("a-mcp-schreibend", "schreibender Aufruf mit gültigem Schein", zeile(mcp()))
    fall("a-mcp-schein-letzte-ms", "Schein in der letzten Millisekunde vor dem Ablauf",
         zeile(mcp()), lage_=lage(jetzt_ms=JETZT + 29999))
    fall("a-mcp-schein-frist-24h", "Schein mit der längsten Einlösefrist von 86400000 ms",
         zeile(mcp(schein_=schein({"ablauf": JETZT - 10000 + 86400000}))))
    # Nachtrag 18.12.2026 (Vertrag 6, Abschnitt 21): kein Auto-Approve; auch mit der Option aus braucht ein Schreibaufruf den
    # Schein (alt: "Schreibaufruf ohne Schein", gültig)
    fall("a-mcp-freigabe-aus", "Server mit Option Freigabe aus: Schreibaufruf mit Schein",
         zeile(mcp("anlegen", {"titel": "x"}, schein(werkzeug="anlegen", argumente={"titel": "x"}, server="notizen"),
                   server="notizen")))
    fall("s18-freigabe-aus-ohne-schein", "Server mit Option Freigabe aus: Schreibaufruf ohne Schein",
         zeile(mcp("anlegen", {"titel": "x"}, None, server="notizen")), code="halter.schein_fehlt")
    fall("a-mcp-unicode-argument", "Argument mit Umlaut und Steuerzeichen in kanonischer Form",
         zeile(mcp("get", {"id": "t-1", "notiz": "Grüße\n\u0001"}, None)))
    fall("a-setzen", "Oberfläche übergibt einen Token mit Nachweis", zeile(setzen()), lage_=lage("oberflaeche"))
    fall("a-loeschen", "Oberfläche löscht einen Token mit Nachweis",
         zeile({"fassung": 1, "id": "s-2", "nachweis": "nw-beispiel", "name": "mcp.tickets", "op": "schluessel.loeschen"}),
         lage_=lage("oberflaeche"))

    # ---- Stufe 1 und 2 ----
    fall("s01-zu-gross", "Zeile ein Byte über 32 MiB", code="halter.zu_gross",
         erzeugt={"vorne": '{"a":"', "fuellbyte": "x", "hinten": '"}', "laenge": 33554433})
    fall("s01-genau-grenze-json", "Zeile genau 32 MiB, aber kein gültiges Objekt der Form (Grenze ist inklusiv)",
         code="halter.json_ungueltig",
         erzeugt={"vorne": '{"a":"', "fuellbyte": "x", "hinten": '"', "laenge": 33554432})
    fall("s02-peer", "Aufrufer ohne Rolle (Peer-Prüfung gescheitert)", zeile(vorhanden()), code="halter.peer",
         lage_=lage(None))
    # ---- Stufe 3 ----
    fall("s03-bom", "BOM vor dem Objekt", roh=b"\xef\xbb\xbf" + zeile(vorhanden()).encode(), code="halter.json_ungueltig")
    fall("s03-doppelt", "doppelter Schlüssel",
         '{"fassung":1,"id":"q-1","name":"mcp.tickets","name":"mcp.wiki","op":"schluessel.vorhanden"}',
         code="halter.json_ungueltig")
    fall("s03-liste", "oberste Ebene ist eine Liste", "[1]", code="halter.json_ungueltig")
    fall("s03-utf8", "ungültiges UTF-8", roh=b'{"a":"\xff"}', code="halter.json_ungueltig")
    fall("s03-nan", "NaN ist kein JSON", '{"a":NaN}', code="halter.json_ungueltig")
    # ---- Stufe 4 ----
    fall("s04-leerzeichen", "Leerzeichen nach dem Doppelpunkt",
         '{"fassung": 1,"id":"q-1","name":"mcp.tickets","op":"schluessel.vorhanden"}', code="halter.nicht_kanonisch")
    fall("s04-ordnung", "Schlüssel nicht sortiert",
         '{"id":"q-1","fassung":1,"name":"mcp.tickets","op":"schluessel.vorhanden"}', code="halter.nicht_kanonisch")
    fall("s04-eins-punkt-null", "fassung als 1.0",
         '{"fassung":1.0,"id":"q-1","name":"mcp.tickets","op":"schluessel.vorhanden"}', code="halter.nicht_kanonisch")
    fall("s04-escape", "unnötiges Escape \\u0061",
         '{"fassung":1,"id":"q-1","name":"mcp.tick\\u0065ts","op":"schluessel.vorhanden"}', code="halter.nicht_kanonisch")
    # ---- Stufe 5 bis 7 ----
    fall("s05-fassung-2", "fassung 2", zeile(vorhanden(fassung=2)), code="halter.fassung_unbekannt")
    fall("s05-fassung-fehlt", "fassung fehlt", zeile(ohne(vorhanden(), "fassung")), code="halter.fassung_unbekannt")
    fall("s05-fassung-text", "fassung als Text", zeile(vorhanden(fassung="1")), code="halter.fassung_unbekannt")
    fall("s06-op-quit", "op quit gibt es nicht", zeile(vorhanden(op="quit")), code="halter.op_unbekannt")
    fall("s06-op-fehlt", "op fehlt", zeile(ohne(vorhanden(), "op")), code="halter.op_unbekannt")
    fall("s06-op-schluessel-lesen", "eine Op zum Auslesen eines Schlüssels gibt es nicht",
         zeile(vorhanden(op="schluessel.lesen")), code="halter.op_unbekannt")
    fall("s07-hub-modell", "Hub darf kein Modell rufen", zeile(modell()), code="halter.rolle")
    fall("s07-bruecke-mcp", "Brücke darf kein MCP ausführen", zeile(mcp()), code="halter.rolle", lage_=lage("bruecke"))
    fall("s07-hub-setzen", "Hub darf keinen Token setzen", zeile(setzen()), code="halter.rolle")
    # ---- Stufe 8 bis 12 (Schema) ----
    fall("s08-vorhanden-wert", "Anfrage verlangt den Wert mit", zeile(vorhanden(wert=True)), code="halter.schluessel_unbekannt")
    fall("s08-mcp-digest", "Hub schickt einen eigenen digest mit", zeile(mcp(digest="00" * 32)),
         code="halter.schluessel_unbekannt")
    fall("s08-modell-url", "Brücke schickt eine Adresse mit", zeile(modell(url="https://beispiel.invalid/v1")),
         code="halter.schluessel_unbekannt", lage_=lage("bruecke"))
    fall("s08-schein-zusatz", "Schein mit weiterem Feld",
         zeile(mcp(schein_=dict(schein(), notiz="x"))), code="halter.schluessel_unbekannt")
    fall("s09-name-fehlt", "name fehlt", zeile(ohne(vorhanden(), "name")), code="halter.schluessel_fehlt")
    fall("s09-id-fehlt", "id fehlt", zeile(ohne(vorhanden(), "id")), code="halter.schluessel_fehlt")
    fall("s10-id-null", "id null", zeile(vorhanden(id=None)), code="halter.typ_falsch")
    fall("s10-argumente-liste", "argumente als Liste", zeile(mcp("get", [1], None)), code="halter.typ_falsch")
    fall("s11-name-ohne-art", "Schlüsselname ohne Art", zeile(vorhanden(name="tickets")), code="halter.wert_form")
    fall("s11-name-gross", "Schlüsselname mit Großbuchstaben", zeile(vorhanden(name="mcp.Tickets")), code="halter.wert_form")
    fall("s11-pfad-query", "Pfad mit Abfrageteil", zeile(modell(pfad="/v1/messages?beta=true")), code="halter.wert_form",
         lage_=lage("bruecke"))
    fall("s11-pfad-relativ", "Pfad ohne führenden Schrägstrich", zeile(modell(pfad="v1/messages")), code="halter.wert_form",
         lage_=lage("bruecke"))
    fall("s11-person", "Person nicht als Pseudonym", zeile(mcp("get", {"id": "t-1"}, None, person="person-x")),
         code="halter.wert_form")
    fall("s11-b64", "Körper kein Base64", zeile(modell(koerper_b64="nicht base64")), code="halter.wert_form",
         lage_=lage("bruecke"))
    fall("s11-kopf-crlf", "Kopfwert mit Zeilenumbruch",
         zeile(modell(kopf={"content-type": "application/json\r\nx-api-key: a"})), code="halter.wert_form",
         lage_=lage("bruecke"))
    fall("s12-kopf-authorization", "Brücke setzt Authorization selbst",
         zeile(modell(kopf={"authorization": "Bearer x", "content-type": "application/json"})),
         code="halter.kopf_verboten", lage_=lage("bruecke"))
    fall("s12-kopf-host", "Brücke setzt Host", zeile(modell(kopf={"host": "beispiel.invalid"})),
         code="halter.kopf_verboten", lage_=lage("bruecke"))
    # ---- Stufe 13 bis 18 ----
    fall("s13-setzen-modell", "Oberfläche setzt einen Maschinenschlüssel", zeile(setzen(name="modell.cloud-beispiel")),
         code="halter.bereich", lage_=lage("oberflaeche"))
    fall("s14-ziel-unbekannt", "unbekanntes Ziel", zeile(modell(ziel="cloud-fremd")), code="halter.ziel_unbekannt",
         lage_=lage("bruecke"))
    fall("s14-server-unbekannt", "unbekannter MCP-Server", zeile(mcp("get", {}, None, server="fremd")),
         code="halter.ziel_unbekannt")
    fall("s15-pfad-verboten", "Pfad nicht in der Liste des Ziels", zeile(modell(pfad="/v1/files")),
         code="halter.pfad_verboten", lage_=lage("bruecke"))
    fall("s15-methode-verboten", "Methode nicht in der Liste des Ziels",
         zeile(modell(methode="GET", koerper_b64="")), code="halter.pfad_verboten", lage_=lage("bruecke"))
    fall("s16-fremder-token", "Token gibt es nur für ein anderes Konto", zeile(mcp("seite", {}, None, server="wiki")),
         code="halter.kein_schluessel")
    fall("s16-kein-modell-schluessel", "Maschinenschlüssel fehlt",
         zeile(modell()), code="halter.kein_schluessel",
         lage_=lage("bruecke", geheimnisse=[g for g in LAGE["geheimnisse"] if g["konto"] is not None]))
    fall("s16-person-ohne-token", "für die genannte Person gibt es keinen Token dieses Servers",
         zeile(mcp(person=PERSON_B, schein_=schein(person=PERSON_B))), code="halter.kein_schluessel")
    fall("s17-person-falsch", "Hub einer Person nennt eine andere Person, deren Token es gibt",
         zeile(mcp("seite", {}, None, server="wiki", person=PERSON_B)), code="halter.person")
    vertreter = lage()
    vertreter["aufrufer"] = {"rolle": "hub", "konto": "S-1-5-80-1000-1000-1000-1000-1000", "vertreter": True}
    fall("a-mcp-vertreter", "Hub unter eigener Dienst-SID (Windows) handelt für die genannte Person",
         zeile(mcp("seite", {}, None, server="wiki", person=PERSON_B)), lage_=vertreter)
    fall("s18-schein-fehlt", "Schreibaufruf ohne Schein", zeile(mcp(schein_=None)), code="halter.schein_fehlt")
    fall("s18-werkzeug-ohne-klasse", "Werkzeug ohne Klasse gilt als schreibend",
         zeile(mcp("loeschen", {"id": "t-1"}, None)), code="halter.schein_fehlt")
    fall("s18-schein-unerwartet", "lesender Aufruf mit Schein", zeile(mcp("get", {"id": "t-1"}, schein())),
         code="halter.schein_unerwartet")
    # ---- Nachtrag 18.12.2026 (Abschnitt 15.2): drei Klassen; Schein nur fuer `unumkehrbar` ----
    fall("a-mcp-klasse-umkehrbar", "umkehrbares Werkzeug ohne Schein, obwohl freigabe an ist",
         zeile(mcp("neu", {"id": "t-1"}, None)), lage_=lage_klassen())
    fall("a-mcp-klasse-lesen", "Klasse lesen (neuer Name von lesend) ohne Schein",
         zeile(mcp("get", {"id": "t-1"}, None)), lage_=lage_klassen())
    fall("a-mcp-klasse-unumkehrbar", "Klasse unumkehrbar (neuer Name von schreibend) mit gueltigem Schein",
         zeile(mcp()), lage_=lage_klassen())
    fall("s18-klasse-umkehrbar-mit-schein", "umkehrbares Werkzeug mit Schein",
         zeile(mcp("neu", {"id": "t-1"}, schein(werkzeug="neu", argumente={"id": "t-1"}))),
         code="halter.schein_unerwartet", lage_=lage_klassen())
    fall("s18-klasse-unumkehrbar-ohne-schein", "unumkehrbares Werkzeug ohne Schein",
         zeile(mcp(schein_=None)), code="halter.schein_fehlt", lage_=lage_klassen())
    # ---- Schein, Stufen 19 bis 26 ----
    fall("s19-kid-unbekannt", "Schlüsselkennung unbekannt (etwa der Ticket-Schlüssel)",
         zeile(mcp(schein_=schein({"kid": "stelle-ticket-1"}))), code="halter.schein_kid")
    fall("s20-fremder-schluessel", "richtige kid, fremder Schlüssel",
         zeile(mcp(schein_=schein(schluessel=FREMD))), code="halter.schein_signatur")
    fall("s20-ablauf-verlaengert", "Ablauf nach der Signatur verlängert",
         zeile(mcp(schein_=schein(nach_signatur={"ablauf": JETZT + 60000}))), code="halter.schein_signatur")
    fall("s21-art-ticket", "gültig signiert, aber art ticket",
         zeile(mcp(schein_=schein({"art": "ticket"}))), code="halter.schein_art")
    fall("s21-fassung-2", "gültig signiert, aber fassung 2",
         zeile(mcp(schein_=schein({"fassung": 2}))), code="halter.schein_art")
    fall("s22-lauf-fremd", "Schein für einen anderen Lauf",
         zeile(mcp(schein_=schein({"lauf": "l-fremd"}))), code="halter.schein_lauf")
    fall("s23-argument-geaendert", "Hub ändert nach der Freigabe ein Argument",
         zeile(mcp(argumente={"id": "t-2", "status": "erledigt"})), code="halter.schein_digest")
    fall("s23-vorschau-geaendert", "andere Vorschau als freigegeben",
         zeile(mcp(vorschau="d4" * 32)), code="halter.schein_digest")
    fall("s23-werkzeug-getauscht", "anderes schreibendes Werkzeug mit dem Schein von update",
         zeile(mcp("anlegen", schein_=schein(), server="tickets")), code="halter.schein_digest")
    fall("s24-frist-zu-lang", "Ablauf mehr als 86400000 ms nach Ausstellung",
         zeile(mcp(schein_=schein({"ablauf": JETZT - 10000 + 86400001}))), code="halter.schein_zeit")
    fall("s24-zukunft", "ausgestellt mehr als 5 s in der Zukunft",
         zeile(mcp(schein_=schein({"ausgestellt": JETZT + 5001, "ablauf": JETZT + 35001}))), code="halter.schein_zeit")
    fall("s25-abgelaufen", "jetzt gleich Ablauf", zeile(mcp()), code="halter.schein_abgelaufen",
         lage_=lage(jetzt_ms=JETZT + 30000))
    fall("s25-vor-start", "ausgestellt vor dem Start des Halters", zeile(mcp()), code="halter.schein_abgelaufen",
         lage_=lage(start_ms=JETZT - 9999))
    fall("s26-benutzt", "dieselbe Einmal-Kennung schon eingelöst", zeile(mcp()), code="halter.schein_benutzt",
         lage_=lage(benutzt=["5e" * 16]))
    # ---- Schein der Stelle (Vertrag 6, Abschnitt 20) ----
    fall("a-mcp-schein-der-stelle", "der Schein, den die Stelle beim Einlösen ausstellt", zeile(mcp_stelle()),
         lage_=lage_stelle())
    fall("s20-schein-der-stelle-fremd-signiert", "Daten der Stelle, mit einem fremden Schlüssel signiert",
         zeile(mcp_stelle(schein_=schein_der_stelle(schluessel=FREMD))), code="halter.schein_signatur",
         lage_=lage_stelle())
    fall("s23-schein-der-stelle-anderes-argument", "Schein der Stelle zu einem anderen Argument",
         zeile(mcp_stelle(argumente={"id": "t-2", "status": "erledigt"})), code="halter.schein_digest",
         lage_=lage_stelle())
    fall("s25-schein-der-stelle-abgelaufen", "Schein der Stelle, Uhr des Halters am Ende der Einlösefrist",
         zeile(mcp_stelle()), code="halter.schein_abgelaufen", lage_=lage_stelle(jetzt_ms=JETZT + 20000))
    fall("s26-schein-der-stelle-zweimal", "derselbe Schein der Stelle ein zweites Mal",
         zeile(mcp_stelle()), code="halter.schein_benutzt",
         lage_=lage_stelle(benutzt=[schein_der_stelle()["daten"]["einmal"]]))
    fall("s27-nachweis", "Nachweis ungültig", zeile(setzen()), code="halter.nachweis",
         lage_=lage("oberflaeche", nachweis_gueltig=False))

    # ---- Nachtrag B05: Anmeldung, Abfrageteil, Teilbäume, Strom, Suche ----
    k = lage_konto()
    fall("a-modell-abfrage", "Abfrageteil im eigenen Feld", zeile(modell(abfrage="api-version=2025-01-01&x=%20a")),
         lage_=lage("bruecke"))
    fall("a-modell-anmeldung-teilbaum", "Anmeldung der Person, Pfad im Teilbaum /copilot_internal/*",
         zeile(konto_modell()), lage_=k)
    fall("a-modell-anmeldung-chat", "Anmeldung der Person, genauer Pfad POST /chat/completions",
         zeile(konto_modell(methode="POST", pfad="/chat/completions", koerper_b64=base64.b64encode(b"{}").decode())),
         lage_=k)
    fall("a-strom", "Upgrade auf WebSocket an GET /responses", zeile(strom()), lage_=k)
    fall("a-strom-teil", "Bytes des Harness im offenen Strom",
         zeile({"daten_b64": base64.b64encode(b"\x81\x85abcd").decode(), "fassung": 1, "id": "m-2", "op": "strom.teil"}),
         lage_=lage_konto(strom="m-2"))
    fall("a-strom-ende", "Brücke beendet den offenen Strom", zeile({"fassung": 1, "id": "m-2", "op": "strom.ende"}),
         lage_=lage_konto(strom="m-2"))
    fall("a-suche", "Suche nach dem Schlüssel eines Ziels nach dem Lauf", zeile(suche()), lage_=k)
    fall("a-setzen-anmeldung", "Oberfläche setzt eine Anmeldung (Bereich person)",
         zeile(setzen(name="anmeldung." + KONTO_ZIEL)), lage_=lage("oberflaeche"))
    fall("s07-hub-strom", "Hub darf keinen Strom öffnen", zeile(strom()), code="halter.rolle", lage_=lage_konto("hub"))
    fall("s07-hub-suche", "Hub darf nicht suchen", zeile(suche()), code="halter.rolle", lage_=lage_konto("hub"))
    fall("s07a-teil-ohne-strom", "strom.teil ohne offenen Strom",
         zeile({"daten_b64": "AAAA", "fassung": 1, "id": "m-2", "op": "strom.teil"}), code="halter.strom", lage_=k)
    fall("s07a-teil-fremde-id", "strom.teil mit der id eines anderen Stroms",
         zeile({"daten_b64": "AAAA", "fassung": 1, "id": "m-3", "op": "strom.teil"}), code="halter.strom",
         lage_=lage_konto(strom="m-2"))
    fall("s07a-aufruf-bei-offenem-strom", "andere Op, solange der Strom offen ist", zeile(konto_modell()),
         code="halter.strom", lage_=lage_konto(strom="m-2"))
    fall("s09-abfrage-fehlt", "modell.aufruf ohne Feld abfrage", zeile(ohne(modell(), "abfrage")),
         code="halter.schluessel_fehlt", lage_=lage("bruecke"))
    fall("s11-abfrage-leer", "leere Abfrage statt null", zeile(modell(abfrage="")), code="halter.wert_form",
         lage_=lage("bruecke"))
    fall("s11-abfrage-raute", "Abfrage mit Fragment", zeile(modell(abfrage="a=1#x")), code="halter.wert_form",
         lage_=lage("bruecke"))
    fall("s11-abfrage-zu-lang", "Abfrage mit 1025 Zeichen", zeile(modell(abfrage="a" * 1025)), code="halter.wert_form",
         lage_=lage("bruecke"))
    fall("s11-pfad-prozent", "Pfad mit kodiertem Punkt", zeile(konto_modell(pfad="/copilot_internal/%2e%2e/user")),
         code="halter.wert_form", lage_=k)
    fall("s11-suche-relativ", "Suchpfad nicht absolut", zeile(suche(pfade=["srv/beispiel"])), code="halter.wert_form",
         lage_=k)
    fall("s11-suche-punktpunkt", "Suchpfad mit Segment ..", zeile(suche(pfade=["/srv/beispiel/../x"])),
         code="halter.wert_form", lage_=k)
    fall("s11-suche-17", "17 Suchpfade", zeile(suche(pfade=["/srv/beispiel/%d" % i for i in range(17)])),
         code="halter.wert_form", lage_=k)
    fall("s11-name-anmeldung-gross", "Name der Art anmeldung mit Großbuchstaben",
         zeile(vorhanden(name="anmeldung.Konto")), code="halter.wert_form")
    fall("s08-suche-muster", "Suche mit eigenem Muster", zeile(suche(muster="marke-x")), code="halter.schluessel_unbekannt",
         lage_=k)
    fall("s08-strom-methode", "modell.strom mit Feld methode", zeile(strom(methode="GET")),
         code="halter.schluessel_unbekannt", lage_=k)
    fall("s12-kopf-accept-encoding", "Brücke setzt accept-encoding selbst",
         zeile(modell(kopf={"accept-encoding": "gzip"})), code="halter.kopf_verboten", lage_=lage("bruecke"))
    fall("s12-strom-erweiterung", "Upgrade mit Erweiterungskopf",
         zeile(strom(kopf={"sec-websocket-extensions": "permessage-deflate", "sec-websocket-version": "13"})),
         code="halter.kopf_verboten", lage_=k)
    # Nachtrag Method-Override (Sicherheitsprüfung, F6): Köpfe, mit denen ein Proxy vor dem Ziel Methode oder Pfad ersetzt
    for name in ("x-http-method-override", "x-http-method", "x-method-override", "x-original-method", "x-original-url",
                 "x-original-uri", "x-rewrite-url", "x-forwarded-uri", "x-forwarded-path", "x-forwarded-prefix",
                 "x-envoy-original-path"):
        wert = "DELETE" if name.endswith("method") or name.endswith("override") else "/user/repos"
        fall(f"s12-kopf-{name}", f"Brücke ersetzt Methode oder Pfad über {name}",
             zeile(modell(kopf={name: wert, "content-type": "application/json"})), code="halter.kopf_verboten",
             lage_=lage("bruecke"))
    fall("a-modell-kopf-gewoehnlich", "Gegenprobe zu den Method-Override-Köpfen: gewöhnliche Köpfe der CLI gehen durch",
         zeile(modell(kopf={"content-type": "application/json", "x-github-api-version": "2025-05-01",
                            "x-request-id": "r-1"})), lage_=lage("bruecke"))
    fall("s14-suche-ziel-unbekannt", "Suche für ein unbekanntes Ziel", zeile(suche(ziel="cloud-fremd")),
         code="halter.ziel_unbekannt", lage_=k)
    fall("s15-pfad-punktpunkt", "Teilbaum per .. verlassen", zeile(konto_modell(pfad="/copilot_internal/../user/repos")),
         code="halter.pfad_verboten", lage_=k)
    fall("s15-pfad-punkt", "Segment . im Teilbaum", zeile(konto_modell(pfad="/copilot_internal/./user")),
         code="halter.pfad_verboten", lage_=k)
    fall("s15-pfad-doppelstrich", "doppelter Schrägstrich im Teilbaum", zeile(konto_modell(pfad="/copilot_internal//user")),
         code="halter.pfad_verboten", lage_=k)
    fall("s15-teilbaum-praefix", "Präfix ohne Schrägstrich deckt der Teilbaum nicht",
         zeile(konto_modell(pfad="/copilot_internalx")), code="halter.pfad_verboten", lage_=k)
    fall("s15-genau-unterpfad", "genauer Pfad deckt keinen Unterpfad",
         zeile(konto_modell(methode="POST", pfad="/chat/completions/x")), code="halter.pfad_verboten", lage_=k)
    fall("s15-strom-nur-post", "Strom auf einem Pfad, der nur für POST erlaubt ist", zeile(strom(pfad="/chat/completions")),
         code="halter.pfad_verboten", lage_=k)
    # Entscheid der Leitung vom 25.11.2026 (Sicherheitsprüfung F1, A93): an api.github.com nur genaue Pfade, kein Teilbaum
    g = lage_konto()
    g["konfig"]["ziele"][KONTO_ZIEL]["pfade"] = ["GET /copilot_internal/user", "GET /copilot/mcp_registry"]
    fall("s15-abgeleitetes-token", "Pfad, der ein abgeleitetes Token ausgibt, steht in keiner Regel (A93)",
         zeile(konto_modell(pfad="/copilot_internal/v2/token")), code="halter.pfad_verboten", lage_=g)
    fall("a-modell-genauer-pfad-user", "Gegenprobe zu s15-abgeleitetes-token: der genaue Pfad /copilot_internal/user geht",
         zeile(konto_modell(pfad="/copilot_internal/user")), lage_=g)
    # Nachtrag N1 (Entscheid der Leitung, 25.11.2026): am Modell-Host nur die gemessenen genauen Pfade
    n1 = lage_konto()
    n1["konfig"]["ziele"][KONTO_ZIEL]["pfade"] = ["GET /models", "GET /responses", "POST /auto", "POST /models/session",
                                                 "POST /models/session/intent", "POST /chat/completions",
                                                 "POST /agents/sessions"]
    fall("s15-modell-host-ausserhalb", "Pfad außerhalb der genauen Liste des Modell-Hosts (N1)",
         zeile(konto_modell(methode="POST", pfad="/v1/fremd")), code="halter.pfad_verboten", lage_=n1)
    fall("s15-modell-host-unterpfad", "Unterpfad eines genauen Pfads des Modell-Hosts (N1)",
         zeile(konto_modell(pfad="/models/x")), code="halter.pfad_verboten", lage_=n1)
    fall("a-modell-host-chat", "Gegenprobe zu s15-modell-host-ausserhalb: POST /chat/completions steht in der Liste",
         zeile(konto_modell(methode="POST", pfad="/chat/completions")), lage_=n1)
    fall("a-modell-host-modelle", "Gegenprobe zu s15-modell-host-unterpfad: GET /models steht in der Liste",
         zeile(konto_modell(pfad="/models")), lage_=n1)
    fall("a-modell-genauer-pfad-mcp-registry", "Gegenprobe: der genaue Pfad /copilot/mcp_registry geht",
         zeile(konto_modell(pfad="/copilot/mcp_registry")), lage_=g)
    # Erststart-Profil (Entscheid der Leitung, 25.11.2026): am Modell-Host zuerst nur GET /models und POST /chat/completions;
    # die fünf übrigen gemessenen Pfade enden mit halter.pfad_verboten (und einer Kettenzeile, Abschnitt 9)
    e1 = lage_konto()
    e1["konfig"]["ziele"][KONTO_ZIEL]["pfade"] = ["GET /models", "POST /chat/completions"]
    fall("s15-erststart-responses", "Erststart: GET /responses (Strom) ist beim ersten Start nicht freigeschaltet",
         zeile(strom()), code="halter.pfad_verboten", lage_=e1)
    for _pfad in ("/auto", "/models/session", "/models/session/intent", "/agents/sessions"):
        fall("s15-erststart-" + _pfad.strip("/").replace("/", "-"),
             f"Erststart: POST {_pfad} ist beim ersten Start nicht freigeschaltet",
             zeile(konto_modell(methode="POST", pfad=_pfad)), code="halter.pfad_verboten", lage_=e1)
    fall("a-erststart-modelle", "Gegenprobe zum Erststart: GET /models ist freigeschaltet",
         zeile(konto_modell(pfad="/models")), lage_=e1)
    fall("a-erststart-chat", "Gegenprobe zum Erststart: POST /chat/completions ist freigeschaltet",
         zeile(konto_modell(methode="POST", pfad="/chat/completions")), lage_=e1)
    fall("s16-anmeldung-anderes-konto", "Anmeldung gehört einem anderen Konto als dem der Brücke", zeile(konto_modell()),
         code="halter.kein_schluessel", lage_=lage_konto(konto=SID_B))
    fall("s16-suche-ohne-anmeldung", "Suche ohne Anmeldung des eigenen Kontos", zeile(suche()),
         code="halter.kein_schluessel", lage_=lage_konto(konto=SID_B))

    # ---- Antworten: was herausgehen darf ----
    def antwort(name, beschreibung, obj, gueltig=True):
        fall(name, beschreibung, zeile(obj), form="antwort", code=None if gueltig else "antwort.form")

    antwort("o-vorhanden", "Antwort auf vorhanden", {"art": "antwort", "fassung": 1, "id": "q-1", "ok": True, "vorhanden": True})
    antwort("o-fehler", "Fehlerantwort mit festem Grund",
            {"art": "antwort", "code": "halter.schein_benutzt", "fassung": 1, "grund": "Schein schon benutzt", "id": 7, "ok": False})
    antwort("o-fehler-ohne-id", "Fehlerantwort auf unlesbare Zeile",
            {"art": "antwort", "code": "halter.json_ungueltig", "fassung": 1, "grund": "kein gueltiges JSON", "id": None, "ok": False})
    antwort("o-mcp-fehler", "Fehler des Firmensystems nur als Zahl",
            {"art": "antwort", "code": "halter.mcp_fehler", "fassung": 1, "grund": "MCP-Server meldet Fehler", "id": 7,
             "mcp_code": -32603, "ok": False})
    antwort("o-mcp-ergebnis", "Ergebnis eines MCP-Aufrufs",
            {"art": "antwort", "ergebnis": {"content": [{"text": "ok", "type": "text"}]}, "fassung": 1, "id": 7, "ok": True})
    antwort("o-beginn", "Beginn einer Modellantwort",
            {"art": "beginn", "fassung": 1, "id": "m-1", "kopf": {"content-type": "text/event-stream"}, "status": 200})
    antwort("o-teil", "Teil einer Modellantwort",
            {"art": "teil", "daten_b64": base64.b64encode(b"event: ping\n\n").decode(), "fassung": 1, "id": "m-1"})
    antwort("o-ende", "Ende einer Modellantwort", {"art": "ende", "fassung": 1, "id": "m-1", "ok": True})
    antwort("o-ende-leck", "Abbruch wegen Leck",
            {"art": "ende", "code": "halter.leck_gesperrt", "fassung": 1, "grund": "Antwort enthielt einen Schluessel",
             "id": "m-1", "ok": False})
    antwort("o-suche", "Ergebnis der Suche nur als Zahlen",
            {"art": "antwort", "fassung": 1, "id": "u-1", "ok": True,
             "suche": {"dateien": 12, "nicht_lesbar": 0, "treffer": 0, "uebersprungen": 1}})
    antwort("o-beginn-101", "Beginn eines Stroms mit Status 101",
            {"art": "beginn", "fassung": 1, "id": "m-2", "kopf": {"sec-websocket-accept": "s3pPLMBiTxaQ9kYGzzhZRbK+xOo="},
             "status": 101})
    antwort("o-ende-komprimiert", "Abbruch wegen komprimierter Antwort",
            {"art": "ende", "code": "halter.ziel_komprimiert", "fassung": 1, "grund": "Antwort komprimiert", "id": "m-1",
             "ok": False})
    antwort("o-suche-mit-pfad", "Suche nennt einen Pfad",
            {"art": "antwort", "fassung": 1, "id": "u-1", "ok": True,
             "suche": {"dateien": 1, "nicht_lesbar": 0, "pfad": "/srv/beispiel/a", "treffer": 1, "uebersprungen": 0}},
            False)
    antwort("o-beginn-upgrade", "Beginn reicht Upgrade weiter",
            {"art": "beginn", "fassung": 1, "id": "m-2", "kopf": {"upgrade": "websocket"}, "status": 101}, False)
    antwort("o-mit-wert", "Antwort mit dem Wert des Schlüssels",
            {"art": "antwort", "fassung": 1, "id": "q-1", "ok": True, "vorhanden": True, "wert": "beispielwert"}, False)
    antwort("o-fehler-meldung", "Fehler mit freiem Text des Firmensystems",
            {"art": "antwort", "code": "halter.mcp_fehler", "fassung": 1, "grund": "MCP-Server meldet Fehler", "id": 7,
             "meldung": "token abc ungueltig", "ok": False}, False)
    antwort("o-beginn-set-cookie", "Beginn reicht Set-Cookie weiter",
            {"art": "beginn", "fassung": 1, "id": "m-1", "kopf": {"set-cookie": "a=b"}, "status": 200}, False)
    antwort("o-fehler-grund-umbruch", "Grund mit Zeilenumbruch",
            {"art": "antwort", "code": "halter.intern", "fassung": 1, "grund": "a\nb", "id": 7, "ok": False}, False)


# ---------- halter.json unter Linux (Abschnitt 2.3a, Nachtrag Rolle aus der Gruppe) ----------

K_UID = 1000
K_PASSWD = "root:x:0:0:root:/root:/bin/sh\nperson:x:1000:1000::/srv/beispiel/person:/bin/sh\nanders:x:1001:1001::/srv/beispiel/anders:/bin/sh\n"
K_GROUP = ("root:x:0:\nperson:x:1000:\nanders:x:1001:\nwb-hub:x:990:\nwb-bruecke:x:991:\nwb-oberflaeche:x:992:\n")
K_ZIEL = {"host": "api.githubcopilot.example", "port": 443, "tls": True, "praefix": "", "kopf": "authorization",
          "vorsatz": "Bearer ", "schluessel": "anmeldung.copilot",
          "pfade": ["GET /copilot_internal/*", "GET /responses", "POST /chat/completions", "GET /models"]}
K_SERVER = {"host": "mcp.example", "port": 443, "tls": True, "pfad": "/mcp", "kopf": "authorization", "vorsatz": "Bearer ",
            "schluessel": "mcp.tickets", "freigabe": True, "werkzeuge": {"update": "schreibend", "get": "lesend"},
            "lokal": False}


def k_wert(**aenderung):
    k = {"fassung": 1, "konten": {str(K_UID): {"person": None}}, "rollen": {"bruecke": "wb-bruecke"},
         "ziele": {"copilot": copy.deepcopy(K_ZIEL)}, "server": {}, "kids": {}}
    k.update(copy.deepcopy(aenderung))
    return k


def konfig(name, beschreibung, wert=None, *, text=None, group=K_GROUP, passwd=K_PASSWD, uid=K_UID, gueltig=True):
    f = {"beschreibung": beschreibung, "form": "konfig",
         "text": text if text is not None else json.dumps(wert, ensure_ascii=False, indent=1),
         "umgebung": {"uid": uid, "group": group, "passwd": passwd}}
    erw = {"gueltig": True} if gueltig else {"gueltig": False, "code": "halter.konfig"}
    assert name not in FAELLE, name
    FAELLE[name] = (f, erw)


def konfig_faelle():
    konfig("k-gut-schritt-i", "Schritt I: ein Konto, Rolle bruecke an der Gruppe wb-bruecke, ein Copilot-Ziel", k_wert())
    konfig("k-gut-rollen-leer", "keine Rolle: niemand bekommt eine Rolle, der Start gelingt", k_wert(rollen={}))
    konfig("k-gut-drei-rollen", "drei Rollen an drei Gruppen",
           k_wert(rollen={"hub": "wb-hub", "bruecke": "wb-bruecke", "oberflaeche": "wb-oberflaeche"}))
    konfig("k-gut-gruppe-passwort-gesperrt", "Passwortfeld der Gruppe ist gesperrt (!)", k_wert(),
           group=K_GROUP.replace("wb-bruecke:x:991:", "wb-bruecke:!:991:"))
    konfig("k-gut-hauptgruppe-fremdes-konto", "Hauptgruppe eines Kontos ausserhalb von konten: kein Konto aus konten",
           k_wert(), passwd=K_PASSWD + "dienst:x:1002:991::/srv/beispiel/dienst:/usr/sbin/nologin\n")
    konfig("k-gut-mit-server-und-kid", "ein entfernter MCP-Server und ein Schluessel der Stelle",
           k_wert(server={"tickets": K_SERVER}, kids={"stelle-mcp-1": base64.b64encode(w.oeffentlich(STELLE)).decode()},
                  konten={str(K_UID): {"person": PERSON_A}}))
    konfig("k-gut-nicht-kanonisch", "Leerraum und Reihenfolge beliebig, die Datei muss nicht kanonisch sein",
           text='{ "kids":{}, "server":{}, "fassung":1, "ziele":{}, "rollen":{"bruecke":"wb-bruecke"},\n "konten":{"1000":{"person":null}} }\n')

    konfig("k-rollen-als-pfade", "alte Form: Rolle an einer Liste von Rollenprogrammen",
           k_wert(rollen={"bruecke": ["/usr/lib/werkbank/werkbank-modellweg"]}), gueltig=False)
    konfig("k-rolle-unbekannt", "Rolle ausserhalb von hub, bruecke, oberflaeche", k_wert(rollen={"agent": "wb-bruecke"}),
           gueltig=False)
    konfig("k-gruppe-form", "Gruppenname mit Grossbuchstaben", k_wert(rollen={"bruecke": "WB-bruecke"}), gueltig=False)
    konfig("k-gruppe-zwei-rollen", "zwei Rollen an derselben Gruppe",
           k_wert(rollen={"hub": "wb-bruecke", "bruecke": "wb-bruecke"}), gueltig=False)
    konfig("k-gruppe-fehlt", "Gruppe steht nicht in /etc/group", k_wert(),
           group=K_GROUP.replace("wb-bruecke:x:991:\n", ""), gueltig=False)
    konfig("k-gruppe-zweimal", "Gruppe steht zweimal in /etc/group", k_wert(),
           group=K_GROUP + "wb-bruecke:x:993:\n", gueltig=False)
    konfig("k-gruppe-gid-null", "Rollengruppe mit gid 0", k_wert(), group=K_GROUP.replace("wb-bruecke:x:991:", "wb-bruecke:x:0:"),
           gueltig=False)
    konfig("k-gruppe-gid-keine-zahl", "gid der Rollengruppe ist keine Zahl", k_wert(),
           group=K_GROUP.replace("wb-bruecke:x:991:", "wb-bruecke:x:99a:"), gueltig=False)
    konfig("k-gruppe-gleiche-gid", "zwei Rollengruppen mit derselben gid",
           k_wert(rollen={"hub": "wb-hub", "bruecke": "wb-bruecke"}),
           group=K_GROUP.replace("wb-hub:x:990:", "wb-hub:x:991:"), gueltig=False)
    konfig("k-gruppe-mitglied", "die Person ist Mitglied der Rollengruppe", k_wert(),
           group=K_GROUP.replace("wb-bruecke:x:991:", "wb-bruecke:x:991:person"), gueltig=False)
    konfig("k-gruppe-mitglied-fremd", "ein anderes Konto ist Mitglied der Rollengruppe", k_wert(),
           group=K_GROUP.replace("wb-bruecke:x:991:", "wb-bruecke:x:991:anders"), gueltig=False)
    konfig("k-gruppe-passwort", "die Rollengruppe hat ein Passwort in /etc/group", k_wert(),
           group=K_GROUP.replace("wb-bruecke:x:991:", "wb-bruecke:$6$beispiel$abc:991:"), gueltig=False)
    konfig("k-hauptgruppe-konto", "die Rollengruppe ist die Hauptgruppe eines Kontos aus konten", k_wert(),
           passwd=K_PASSWD.replace("person:x:1000:1000:", "person:x:1000:991:"), gueltig=False)
    konfig("k-eigene-uid-fehlt", "die eigene uid des Halters steht nicht in konten",
           k_wert(konten={"1001": {"person": None}}), gueltig=False)
    konfig("k-konto-fuehrende-null", "uid mit fuehrender Null", k_wert(konten={"01000": {"person": None}}), gueltig=False)
    konfig("k-lokaler-server", "lokaler MCP-Server mit Token (Linux: verboten)",
           k_wert(server={"tickets": dict(K_SERVER, host="127.0.0.1", tls=False, lokal=True)}), gueltig=False)
    konfig("k-tls-aus-ohne-loopback", "tls false an einem entfernten Ziel", k_wert(ziele={"copilot": dict(K_ZIEL, tls=False)}),
           gueltig=False)
    konfig("k-regel-punktsegment", "Pfadregel mit Segment ..",
           k_wert(ziele={"copilot": dict(K_ZIEL, pfade=["GET /copilot_internal/../user"])}), gueltig=False)
    konfig("k-kid-kurz", "Schluessel der Stelle nicht 32 Byte", k_wert(kids={"stelle-mcp-1": "AAAA"}), gueltig=False)
    konfig("k-zusatzfeld", "Feld ausserhalb der geschlossenen Form", k_wert(zusatz=1), gueltig=False)
    konfig("k-fassung-2", "Fassung 2", k_wert(fassung=2), gueltig=False)
    # Schalter des Erststarts (Abschnitt 4, Antwortform im Erststart): optional am Ziel, genaue Regeln aus pfade
    konfig("k-gut-erststart-antwortform", "Schalter des Erststarts: Antwortform fuer GET /models und einen Pfad im Teilbaum",
           k_wert(ziele={"copilot": dict(K_ZIEL, erststart_antwortform=["GET /models", "GET /copilot_internal/user"])}))
    konfig("k-erststart-antwortform-ungedeckt", "Schalter nennt einen Pfad, den pfade nicht erlaubt (der Schalter oeffnet nie)",
           k_wert(ziele={"copilot": dict(K_ZIEL, erststart_antwortform=["POST /auto"])}), gueltig=False)
    konfig("k-erststart-antwortform-teilbaum", "Schalter mit einem Teilbaum statt eines genauen Pfads",
           k_wert(ziele={"copilot": dict(K_ZIEL, erststart_antwortform=["GET /copilot_internal/*"])}), gueltig=False)
    konfig("k-erststart-antwortform-leer", "Schalter mit leerer Liste (ohne Schalter fehlt das Feld)",
           k_wert(ziele={"copilot": dict(K_ZIEL, erststart_antwortform=[])}), gueltig=False)
    konfig("k-erststart-antwortform-doppelt", "Schalter nennt dieselbe Regel zweimal",
           k_wert(ziele={"copilot": dict(K_ZIEL, erststart_antwortform=["GET /models", "GET /models"])}), gueltig=False)
    konfig("k-erststart-antwortform-neun", "Schalter mit neun Regeln (hoechstens acht)",
           k_wert(ziele={"copilot": dict(K_ZIEL, pfade=["GET /*"],
                                         erststart_antwortform=[f"GET /p{i}" for i in range(9)])}), gueltig=False)
    konfig("k-erststart-antwortform-server", "Schalter an einem MCP-Server (nur an einem Modellziel)",
           k_wert(server={"tickets": dict(K_SERVER, erststart_antwortform=["GET /mcp"])}), gueltig=False)
    konfig("k-doppelter-schluessel", "doppelter Schluessel rollen",
           text='{"fassung":1,"konten":{"1000":{"person":null}},"rollen":{},"rollen":{"bruecke":"wb-bruecke"},'
                '"ziele":{},"server":{},"kids":{}}', gueltig=False)


# ---------- Nachtrag Halter unter Windows (Abschnitte 2.1, 2.2a und 4; die Form konfig ist gebaut, der Rest steht noch aus) ----------

def dienst_sid(name):
    """SID eines virtuellen Dienstkontos aus dem Dienstnamen: S-1-5-80- und die fünf Teilzahlen des SHA-1 über den Namen in
    Großbuchstaben (UTF-16LE). Hergeleitet aus der Bauweise von Windows; nur Beispielwerte der Fälle, der Halter fragt das System."""
    h = hashlib.sha1(name.upper().encode("utf-16-le")).digest()
    return "S-1-5-80-" + "-".join(str(int.from_bytes(h[i:i + 4], "little")) for i in range(0, 20, 4))


KW_DIENSTE = {f"NT SERVICE\\{n}": dienst_sid(n) for n in ("wb-halter", "wb-hub", "wb-modellweg")}
SID_C = "S-1-5-21-1000-1000-1000-1003"
SID_ENTRA = "S-1-12-1-1000-1000-1000-1004"


def kw_wert(**aenderung):
    k = {"fassung": 1, "konten": {SID_A: {"person": None}},
         "rollen": {"hub": "NT SERVICE\\wb-hub", "bruecke": "NT SERVICE\\wb-modellweg"},
         "ziele": {"copilot": copy.deepcopy(K_ZIEL)}, "server": {}, "kids": {}}
    k.update(copy.deepcopy(aenderung))
    return k


def konfig_windows(name, beschreibung, wert, *, dienste=None, gueltig=True):
    f = {"beschreibung": beschreibung, "form": "konfig",
         "text": json.dumps(wert, ensure_ascii=False, indent=1),
         "umgebung": {"plattform": "windows", "dienste": dict(KW_DIENSTE if dienste is None else dienste)}}
    erw = {"gueltig": True} if gueltig else {"gueltig": False, "code": "halter.konfig"}
    assert name not in FAELLE and name not in AUSSTEHEND, name
    # gebaut (Start unter Windows, Schritt 2): die Fälle stehen in faelle/ und erwartet/
    FAELLE[name] = (f, erw)


def konfig_windows_faelle():
    konfig_windows("kw-gut-eine-person", "Windows: eine Person, Hub und Modellweg als Dienste, ein Copilot-Ziel", kw_wert())
    konfig_windows("kw-gut-entra-und-lokal", "Windows: ein lokales Konto und ein Konto aus Entra ID, nur die Bruecke, ein lokaler "
                   "MCP-Server (unter Windows erlaubt)",
                   kw_wert(konten={SID_A: {"person": PERSON_A}, SID_ENTRA: {"person": None}},
                           rollen={"bruecke": "NT SERVICE\\wb-modellweg"},
                           server={"tickets": dict(K_SERVER, host="127.0.0.1", tls=False, lokal=True)}))
    konfig_windows("kw-konten-leer", "Windows: kein Konto (ein Halter ohne Konto bedient niemanden; Exit 78)",
                   kw_wert(konten={}, rollen={}), gueltig=False)
    # Startform (Abschnitt 2.2a, Startkonfiguration): fassung 1 und alle fuenf Objekte leer; kw-konten-leer ist die Startform mit
    # einem Ziel
    startform = {"fassung": 1, "konten": {}, "rollen": {}, "ziele": {}, "server": {}, "kids": {}}
    konfig_windows("kw-gut-startform", "Windows: Startform, alle fuenf Objekte leer (keine Pipe, bedient niemanden)", startform)
    konfig_windows("kw-startform-mit-rolle", "Windows: Startform mit einer Rolle (kein Konto, Exit 78)",
                   dict(startform, rollen={"hub": "NT SERVICE\\wb-hub"}), gueltig=False)
    konfig_windows("kw-startform-mit-server", "Windows: Startform mit einem MCP-Server (kein Konto, Exit 78)",
                   dict(startform, server={"tickets": K_SERVER}), gueltig=False)
    konfig_windows("kw-startform-mit-kid", "Windows: Startform mit einem Schluessel der Stelle (kein Konto, Exit 78)",
                   dict(startform, kids={"stelle-mcp-1": base64.b64encode(w.oeffentlich(STELLE)).decode()}), gueltig=False)
    konfig_windows("kw-konten-leer-mit-rest", "Windows: kein Konto, aber Rollen und ein Ziel (Exit 78)", kw_wert(konten={}),
                   gueltig=False)
    konfig_windows("kw-gut-62-konten", "62 Konten und zwei Rollen (64 Erlaubnisse an der Pipe)",
                   kw_wert(konten={f"S-1-5-21-1000-1000-1000-{2000 + i}": {"person": None} for i in range(62)}))
    konfig_windows("kw-sid-form", "Konto ist keine SID einer Person (Gruppe der Administratoren)",
                   kw_wert(konten={"S-1-5-32-544": {"person": None}}), gueltig=False)
    konfig_windows("kw-sid-fuehrende-null", "Teilzahl der SID mit fuehrender Null",
                   kw_wert(konten={"S-1-5-21-01000-1000-1000-1001": {"person": None}}), gueltig=False)
    konfig_windows("kw-sid-teilzahl-gross", "Teilzahl der SID ueber 4294967295",
                   kw_wert(konten={"S-1-5-21-4294967296-1000-1000-1001": {"person": None}}), gueltig=False)
    konfig_windows("kw-dienst-fehlt", "der Dienst der Bruecke ist nicht eingetragen (Name nicht aufloesbar)", kw_wert(),
                   dienste={k: v for k, v in KW_DIENSTE.items() if k != "NT SERVICE\\wb-modellweg"}, gueltig=False)
    konfig_windows("kw-dienst-kein-virtuelles-konto", "der Name des Hubs loest zu einem Konto ausserhalb von S-1-5-80- auf",
                   kw_wert(), dienste=dict(KW_DIENSTE, **{"NT SERVICE\\wb-hub": "S-1-5-19"}), gueltig=False)
    konfig_windows("kw-zwei-rollen-ein-dienst", "Hub und Bruecke am selben Dienst",
                   kw_wert(rollen={"hub": "NT SERVICE\\wb-modellweg", "bruecke": "NT SERVICE\\wb-modellweg"}), gueltig=False)
    konfig_windows("kw-rolle-eigenes-konto", "die Bruecke ist das eigene Dienstkonto des Halters",
                   kw_wert(rollen={"bruecke": "NT SERVICE\\wb-halter"}), gueltig=False)
    konfig_windows("kw-rolle-oberflaeche", "Schluessel oberflaeche in rollen (sie folgt unter Windows aus konten)",
                   kw_wert(rollen={"oberflaeche": "NT SERVICE\\wb-hub"}), gueltig=False)
    konfig_windows("kw-rolle-gruppenname", "Linux-Form: Rolle an einer Gruppe statt an einem Dienstnamen",
                   kw_wert(rollen={"bruecke": "wb-bruecke"}), gueltig=False)
    konfig_windows("kw-linux-konto", "Linux-Form: uid statt SID in konten", kw_wert(konten={"1000": {"person": None}}),
                   gueltig=False)
    konfig_windows("kw-zu-viele-konten", "63 Konten (hoechstens 62: je Konto eine Erlaubnis an der Pipe, zwei fuer die Dienste)",
                   kw_wert(konten={f"S-1-5-21-1000-1000-1000-{2000 + i}": {"person": None} for i in range(63)}), gueltig=False)


def uebergeben(**zusatz):
    a = {"fassung": 1, "id": "g-1", "name": "anmeldung.copilot", "op": "anmeldung.uebergeben",
         "wert_b64": base64.b64encode(b"beispielanmeldung").decode()}
    a.update(zusatz)
    return a


def uebergeben_faelle():
    aus = FAELLE  # gebaut mit dem Server unter Windows (Plan, H-W4); alt: AUSSTEHEND
    ober = lage("oberflaeche")
    fall("a-uebergeben-eigenes-konto", "die Person uebergibt ihre eigene Anmeldung (W2)", zeile(uebergeben()), lage_=ober,
         sammlung=aus)
    schon = lage("oberflaeche")
    schon["geheimnisse"].append({"name": "anmeldung.copilot", "konto": SID_A, "person": None})
    fall("a-uebergeben-ersetzt", "eine Anmeldung desselben Kontos liegt schon; sie wird ersetzt", zeile(uebergeben()), lage_=schon,
         sammlung=aus)
    fall("s02-uebergeben-fremdes-konto", "die SID des Aufrufers steht nicht in konten: keine Rolle", zeile(uebergeben()),
         code="halter.peer", lage_=lage(None), sammlung=aus)
    fall("s07-uebergeben-konto-genannt", "die Anfrage nennt das Konto einer anderen Person", zeile(uebergeben(konto=SID_B)),
         code="halter.rolle", lage_=ober, sammlung=aus)
    fall("s13-uebergeben-anderer-name-mcp", "Uebergabe eines Namens der Art mcp", zeile(uebergeben(name="mcp.tickets")),
         code="halter.bereich", lage_=ober, sammlung=aus)
    fall("s13-uebergeben-anderer-name-modell", "Uebergabe eines Namens der Art modell (Bereich maschine)",
         zeile(uebergeben(name="modell.cloud-beispiel")), code="halter.bereich", lage_=ober, sammlung=aus)
    fall("s07-uebergeben-bruecke", "die Bruecke darf nicht uebergeben, auch nicht als Vertreter", zeile(uebergeben()),
         code="halter.rolle", lage_=lage_vertreter(), sammlung=aus)
    fall("s07-uebergeben-hub", "der Hub darf nicht uebergeben", zeile(uebergeben()), code="halter.rolle", sammlung=aus)
    fall("s11-uebergeben-wert-leerzeichen", "der dekodierte Wert hat ein Leerzeichen (keine Form einer Datei der Ablage)",
         zeile(uebergeben(wert_b64=base64.b64encode(b"beispiel wert").decode())), code="halter.wert_form", lage_=ober,
         sammlung=aus)
    fall("s08-uebergeben-nachweis", "Uebergabe mit einem Nachweis (das Feld gibt es dort nicht)",
         zeile(uebergeben(nachweis="nw-beispiel")), code="halter.schluessel_unbekannt", lage_=ober, sammlung=aus)


MODELLWEG_SID = dienst_sid("wb-modellweg")


def lage_vertreter(vertreter=True):
    """Lage der Bruecke als Vertreter unter Windows (Abschnitt 2.1): Dienst-SID des Modellwegs, konten mit SID_A und SID_B;
    die Anmeldung gehoert SID_A."""
    l = lage_konto(konto=MODELLWEG_SID)
    l["aufrufer"]["vertreter"] = vertreter
    l["konfig"]["konten"] = [SID_A, SID_B]
    return l


def vertreter_faelle():
    aus = FAELLE  # gebaut mit dem Server unter Windows (Plan, H-W4); alt: AUSSTEHEND

    def vorhanden_ziel(**zusatz):
        return ohne(vorhanden(id="v-3", ziel=KONTO_ZIEL, **zusatz), "name")

    fall("v-a-aufruf-konto-mit-anmeldung", "der Vertreter nennt das Konto, dem die Anmeldung gehoert",
         zeile(konto_modell(konto=SID_A)), lage_=lage_vertreter(), sammlung=aus)
    fall("v-a-vorhanden-ziel-konto", "der Vertreter fragt nach dem Ziel fuer das genannte Konto",
         zeile(vorhanden_ziel(konto=SID_A)), lage_=lage_vertreter(), sammlung=aus)
    fall("v-a-maschine-mit-konto", "ein Ziel mit modell.* (Bereich maschine): konto muss stehen und aendert nichts",
         zeile(modell(konto=SID_A)), lage_=lage_vertreter(), sammlung=aus)
    fall("v-s15a-ohne-konto", "der Vertreter nennt kein Konto", zeile(konto_modell()), code="halter.vertreter",
         lage_=lage_vertreter(), sammlung=aus)
    fall("v-s15a-konto-fremd", "der Vertreter nennt ein Konto ausserhalb von konten", zeile(konto_modell(konto=SID_C)),
         code="halter.vertreter", lage_=lage_vertreter(), sammlung=aus)
    fall("v-s16-konto-ohne-anmeldung", "das genannte Konto steht in konten, hat aber keine Anmeldung",
         zeile(konto_modell(konto=SID_B)), code="halter.kein_schluessel", lage_=lage_vertreter(), sammlung=aus)
    fall("v-s07-konto-ohne-vertreter", "eine Bruecke ohne Vertreter (Linux) sendet konto", zeile(konto_modell(konto=SID_A)),
         code="halter.rolle", lage_=lage_vertreter(vertreter=False), sammlung=aus)
    fall("v-s07-hub-mit-konto", "der Hub sendet konto", zeile(vorhanden(konto=SID_A)), code="halter.rolle", sammlung=aus)
    fall("v-s11-konto-form", "konto ist keine SID einer Person (Dienst-SID)", zeile(konto_modell(konto=MODELLWEG_SID)),
         code="halter.wert_form", lage_=lage_vertreter(), sammlung=aus)


def liste(server="tickets", person=PERSON_A, **zusatz):
    a = {"fassung": 1, "id": 8, "lauf": LAUF, "op": "mcp.liste", "person": person, "server": server}
    a.update(zusatz)
    return a


def liste_faelle():
    """Nachtrag 18.12.2026 (Abschnitt 15.4): Op mcp.liste nur fuer die Rolle hub; Stufen 14, 16 und 17, nie ein Schein."""
    fall("a-mcp-liste", "Hub liest die Liste der Werkzeuge eines Servers", zeile(liste()))
    vertreter = lage()
    vertreter["aufrufer"] = {"rolle": "hub", "konto": "S-1-5-80-1000-1000-1000-1000-1000", "vertreter": True}
    fall("a-mcp-liste-vertreter", "Hub unter eigener Dienst-SID (Windows) liest die Liste fuer die genannte Person",
         zeile(liste(server="wiki", person=PERSON_B)), lage_=vertreter)
    fall("s07-bruecke-mcp-liste", "Bruecke darf die Liste nicht lesen", zeile(liste()), code="halter.rolle",
         lage_=lage("bruecke"))
    fall("s07-oberflaeche-mcp-liste", "Oberflaeche darf die Liste nicht lesen", zeile(liste()), code="halter.rolle",
         lage_=lage("oberflaeche"))
    fall("s08-mcp-liste-schein", "mcp.liste mit Schein (nie ein Schein)", zeile(liste(schein=schein())),
         code="halter.schluessel_unbekannt")
    fall("s08-mcp-liste-werkzeug", "mcp.liste mit einem Werkzeug", zeile(liste(werkzeug="get")),
         code="halter.schluessel_unbekannt")
    fall("s09-mcp-liste-ohne-person", "mcp.liste ohne person", zeile(ohne(liste(), "person")),
         code="halter.schluessel_fehlt")
    fall("s09-mcp-liste-ohne-lauf", "mcp.liste ohne lauf", zeile(ohne(liste(), "lauf")), code="halter.schluessel_fehlt")
    fall("s11-mcp-liste-person", "Person nicht als Pseudonym", zeile(liste(person="person-x")), code="halter.wert_form")
    fall("s14-mcp-liste-server-unbekannt", "Liste eines unbekannten Servers", zeile(liste(server="fremd")),
         code="halter.ziel_unbekannt")
    fall("s16-mcp-liste-fremder-token", "Token des Servers gibt es nur fuer ein anderes Konto",
         zeile(liste(server="wiki")), code="halter.kein_schluessel")
    fall("s17-mcp-liste-person-falsch", "Hub einer Person nennt eine andere Person, deren Token es gibt",
         zeile(liste(server="wiki", person=PERSON_B)), code="halter.person")
    fall("o-mcp-liste", "Liste der Werkzeuge unveraendert aus tools/list",
         zeile({"art": "antwort", "fassung": 1, "id": 8, "ok": True,
                "werkzeuge": [{"inputSchema": {"type": "object"}, "name": "get"}]}), form="antwort")
    fall("o-mcp-liste-kein-objekt", "Liste mit einem Eintrag, der kein Objekt ist",
         zeile({"art": "antwort", "fassung": 1, "id": 8, "ok": True, "werkzeuge": ["get"]}), form="antwort",
         code="antwort.form")


def schreiben(sammlung, f_ordner, e_ordner):
    for ordner in (f_ordner, e_ordner):
        ziel = HIER / ordner
        if ziel.exists():
            shutil.rmtree(ziel)  # frei herstellbar aus diesem Skript
        if sammlung:  # Git fuehrt keine leeren Ordner; eine leere Sammlung hat keinen Ordner
            ziel.mkdir()
    for name, (f, erw) in sorted(sammlung.items()):
        (HIER / f_ordner / f"{name}.json").write_text(json.dumps(f, ensure_ascii=False, indent=1) + "\n", encoding="utf-8")
        (HIER / e_ordner / f"{name}.json").write_text(json.dumps(erw, ensure_ascii=False) + "\n", encoding="utf-8")


def main():
    bauen()
    konfig_faelle()
    konfig_windows_faelle()
    uebergeben_faelle()
    vertreter_faelle()
    liste_faelle()
    schreiben(FAELLE, "faelle", "erwartet")
    schreiben(AUSSTEHEND, "faelle-ausstehend", "erwartet-ausstehend")
    print(f"{len(FAELLE)} Fälle und {len(AUSSTEHEND)} ausstehende Fälle geschrieben")


if __name__ == "__main__":
    main()
