#!/usr/bin/env python3
"""Erzeugt Schema und sichtbare Fälle der Fassung 2 des Vertrags Einschluss unter macOS (faelle/, erwartet/).

Aufruf: python3 -I rust/spec/macos-einschluss/fassung-2/bau-faelle.py
Formen: `profil` (Beschreibung und gebautes Profil oder Fehler), `grenze` (eine Pfadgrenze mit Richtung), `sockpfad` (Pfad
des Such-Sockets), `entscheid` (Entscheidung des Modellwegs je Verbindung), `rolle` (Prüfung eines Rollenprogramms),
`aufruf` ("Lauf starten" unter macOS) und `mac` (Außentest am Mac). `aufruf` und `mac` sind erst mit dem Bau prüfbar.
Jeder Fall und jede Erwartung trägt "fassung": 2. Fassung 1 (../) bleibt unverändert.
"""
import base64
import copy
import json
from pathlib import Path

HIER = Path(__file__).resolve().parent

KENNUNG = r"^[a-z0-9][a-z0-9._-]{0,63}$"
_SEGMENT = r'(?!\.\.?(?:/|$))[^/\x00-\x1f\x7f-\x9f"\\]+'
POSIXPFAD = r"^(?:/" + _SEGMENT + r")+$"
HEX40 = r"^[0-9a-f]{40}$"
HEX64 = r"^[0-9a-f]{64}$"
SCHEIN_FORM = "^wbs_[A-Za-z0-9_-]{43}$"  # Form des Scheins: wbs_ und 32 Byte base64url ohne Auffüllung

GRUND_FELDER = {"fassung": {"const": 2}, "beschreibung": {"type": "string", "minLength": 1}}


def form_def(form, pflicht, felder):
    return {"type": "object", "additionalProperties": False,
            "required": ["fassung", "beschreibung", "form"] + pflicht,
            "properties": {**GRUND_FELDER, "form": {"const": form}, **felder}}


SCHEMA = {
    "$schema": "https://json-schema.org/draft/2020-12/schema",
    "$id": "https://werkbank.invalid/spec/macos-einschluss/fassung-2/einschluss-2.schema.json",
    "title": "Einschluss unter macOS, Fassung 2: Fälle",
    "$defs": {
        "posixpfad": {"type": "string", "minLength": 2, "maxLength": 1024, "pattern": POSIXPFAD},
        "kennung": {"type": "string", "pattern": KENNUNG},
        "anfrage_profil": form_def("profil", ["eingabe"], {"eingabe": {"type": "object"}}),
        "anfrage_grenze": form_def("grenze", ["richtung", "oben", "pfad"], {
            "richtung": {"enum": ["freigabe", "sperre"]},
            "oben": {"type": "string", "minLength": 1}, "pfad": {"type": "string", "minLength": 1}}),
        "anfrage_sockpfad": form_def("sockpfad", ["temp", "sitzung"], {
            "temp": {"type": "string", "minLength": 1}, "sitzung": {"type": "string", "minLength": 1}}),
        "anfrage_entscheid": form_def("entscheid", ["zuordnung", "koepfe", "schein_lauf"], {
            "zuordnung": {"type": "object", "additionalProperties": False,
                          "required": ["treffer", "uniqueid_gleich", "kennung", "gegen", "dauer_ms"],
                          "properties": {"treffer": {"type": "integer", "minimum": 0},
                                         "uniqueid_gleich": {"type": "boolean"},
                                         "kennung": {"type": "integer"}, "gegen": {"type": "integer"},
                                         "dauer_ms": {"type": "integer", "minimum": 0}}},
            "koepfe": {"type": "array", "items": {"type": "array", "minItems": 2, "maxItems": 2,
                                                  "items": {"type": "string"}}},
            "schein_lauf": {"type": "string", "pattern": SCHEIN_FORM}}),
        "anfrage_rolle": form_def("rolle", ["rolle", "messung", "programmordner", "liste"], {
            "rolle": {"$ref": "#/$defs/kennung"},
            "messung": {"type": "object", "additionalProperties": False,
                        "required": ["messbar", "status", "sandbox", "programm", "ordner_root", "cdhash"],
                        "properties": {"messbar": {"type": "boolean"}, "status": {"type": "integer", "minimum": 0},
                                       "sandbox": {"type": "boolean"}, "programm": {"type": "string"},
                                       "ordner_root": {"type": "boolean"},
                                       "cdhash": {"type": "string", "pattern": HEX40}}},
            "programmordner": {"$ref": "#/$defs/posixpfad"},
            "liste": {"type": "object", "additionalProperties": {"type": "array", "items": {"type": "string", "pattern": HEX40}}}}),
        "anfrage_aufruf": form_def("aufruf", ["lage"], {"lage": {"type": "string", "minLength": 1}}),
        "anfrage_mac": form_def("mac", ["eigenschaft", "anforderung", "art", "ausgangslage", "handlung", "beleg"], {
            "eigenschaft": {"type": "string", "pattern": r"^M(1[89]|2[0-9]|3[01])$"},
            "anforderung": {"enum": ["A142", "A143", "A145", "A149"]},
            "zusatz": {"type": "array", "items": {"enum": ["A144", "A146", "A147"]}},
            "art": {"enum": ["fall", "gegenprobe"]},
            "ausgangslage": {"type": "string", "minLength": 1}, "handlung": {"type": "string", "minLength": 1},
            "beleg": {"type": "string", "pattern": "^(gemessen|hergeleitet|nicht gemessen)"}}),
        "anfrage": {"oneOf": [{"$ref": f"#/$defs/anfrage_{f}"} for f in
                              ("profil", "grenze", "sockpfad", "entscheid", "rolle", "aufruf", "mac")]},
        "erwartung": {"type": "object", "required": ["fassung"], "properties": {"fassung": {"const": 2}}},
    },
}

# ---- Grundwerte -----------------------------------------------------------------------------------
T = "/private/var/folders/km/q91vhlyd07g52zp_kk41t3740000gn/T/"  # Form gemessen (X1), 57 Byte
B = {
    "harness": "claude",
    "arbeitsordner": "/Users/beispiel/Projekte/projekt",
    "programmordner": ["/Users/beispiel/.local/share/claude"],
    "zustand": "/Users/beispiel/Library/Application Support/werkbank/heime/s-1",
    "heim": "/Users/beispiel",
    "such_socket": T + "wbs/8f2d1c7e5a3b9046/such.sock",
    "merkmal": "/Users/beispiel/Library/Application Support/werkbank/dienst/merkmal/s-1/kennung",
    "sitzungsports": {"modellweg": 41001},
    "umgebung": {"home": "/Users/beispiel/Library/Application Support/werkbank/heime/s-1",
                 "path": "/Users/beispiel/.local/share/claude:/usr/bin:/bin",
                 "term": "xterm-256color", "lang": "de_DE.UTF-8",
                 "tmpdir": "/Users/beispiel/Library/Application Support/werkbank/heime/s-1/tmp"},
    "geschuetzt": ["/Users/beispiel/Knowledge", "/Users/beispiel/Library/Application Support/werkbank/protokoll",
                   "/Users/beispiel/Library/Application Support/werkbank/dienst"],
    "argv": ["/Users/beispiel/.local/share/claude/claude"],
}
LANG_HEIM = "/Users/" + "n" * 60  # A149: Heimordner mit einem Namen von 60 Zeichen
SCHEIN = "wbs_" + "Pz8_" * 10 + "Pz8"           # 32 Byte 0x3f, base64url ohne Auffüllung
ANDERER_SCHEIN = "wbs_" + "oaGh" * 10 + "oaE"   # 32 Byte 0xa1
SCHEIN_HEX = "3f" * 32                          # dieselben 32 Byte wie SCHEIN, Form vor dem Entscheid
assert base64.urlsafe_b64encode(b"\x3f" * 32).rstrip(b"=").decode() == SCHEIN[4:]
assert base64.urlsafe_b64encode(b"\xa1" * 32).rstrip(b"=").decode() == ANDERER_SCHEIN[4:]
PO = "/Library/Application Support/Werkbank/bin"
CD_MW = "2e2e069132de6aaf42e0cea02ae6e5a84f05e15b"   # Werte aus Messlauf 4 (U1), nur als Beispiel
CD_HA = "9a70eeb94462f9556298b993137ef762b8e56152"   # Werte aus Messlauf 4 (U3), nur als Beispiel
CD_FREMD = "0" * 39 + "1"
STATUS_RT = 0x22011311   # gemessen U3: ad-hoc mit Hardened Runtime
STATUS_LINKER = 0x22020201   # gemessen U1: vom Linker signiert, ohne runtime
LISTE = {"modellweg": [CD_MW], "halter": [CD_HA]}

FAELLE = {}


def fall(name, beschreibung, form, erw, **felder):
    assert name not in FAELLE, name
    FAELLE[name] = ({"fassung": 2, "beschreibung": beschreibung, "form": form, **felder}, {"fassung": 2, **erw})


def mit(basis, aendern):
    obj = copy.deepcopy(basis)
    aendern(obj)
    return obj


# ---- profil ---------------------------------------------------------------------------------------
def p(name, beschr, obj, fehler=None, enthaelt=(), enthaelt_nicht=()):
    erw = {"gueltig": False, "fehler": fehler} if fehler else {
        "gueltig": True, "enthaelt": list(enthaelt), "enthaelt_nicht": list(enthaelt_nicht)}
    fall("profil-" + name, beschr, "profil", erw, eingabe=obj)


def lang_heim(o):
    alt = o["heim"]
    for k in ("arbeitsordner", "zustand", "heim", "merkmal"):
        o[k] = o[k].replace(alt, LANG_HEIM, 1)
    o["programmordner"] = [x.replace(alt, LANG_HEIM, 1) for x in o["programmordner"]]
    o["geschuetzt"] = [x.replace(alt, LANG_HEIM, 1) for x in o["geschuetzt"]]
    o["argv"] = [x.replace(alt, LANG_HEIM, 1) for x in o["argv"]]
    for k in ("home", "path", "tmpdir"):
        o["umgebung"][k] = o["umgebung"][k].replace(alt, LANG_HEIM, 1)


p("gueltig", "Such-Socket im Nutzer-Temp-Ordner, nur der Sitzungsport des Modellwegs (Abschnitte 2.1, 3.2)", B, enthaelt=[
    '(allow network-outbound (remote ip "localhost:41001"))',
    '(allow network-outbound (remote unix-socket (path-literal "' + B["such_socket"] + '")))',
    '(deny default)'],
  enthaelt_nicht=['"localhost:41002"', '(subpath "/private/var/folders', '(literal "/private/var/folders'])
p("gueltig-langes-heim", "Heim mit 60 Zeichen: der Socket bleibt bei 87 Byte (A149, Abschnitt 3.2)", mit(B, lang_heim),
  enthaelt=['(path-literal "' + B["such_socket"] + '")'])
p("gueltig-mit-ausgang", "eigener Prozess für den Ausgang: zwei Ports (Abschnitt 2.1, Ziel 2)",
  mit(B, lambda o: o["sitzungsports"].__setitem__("ausgang", 41002)),
  enthaelt=['(allow network-outbound (remote ip "localhost:41001") (remote ip "localhost:41002"))'])
p("socket-tmp-form", "Such-Socket in der Verweisform /tmp (gemessen S2: Seatbelt wertet sie nicht für den echten Pfad)",
  mit(B, lambda o: o.__setitem__("such_socket", "/tmp/wb/8f2d1c7e5a3b9046/such.sock")), fehler="BeschreibungUngueltig")
p("socket-var-form", "Such-Socket in der Verweisform /var/folders",
  mit(B, lambda o: o.__setitem__("such_socket", T.replace("/private", "", 1) + "wbs/8f2d1c7e5a3b9046/such.sock")),
  fehler="BeschreibungUngueltig")
p("socket-unter-heim", "Such-Socket am alten Ort unter dem Heim (alt: ~/.wbs/<sitzung>/)",
  mit(B, lambda o: o.__setitem__("such_socket", "/Users/beispiel/.wbs/s-1/such.sock")), fehler="BeschreibungUngueltig")
p("socket-103", "Such-Socket mit genau 103 Byte",
  mit(B, lambda o: o.__setitem__("such_socket", T + "wbs/" + "x" * (103 - len(T) - 4 - len("/such.sock")) + "/such.sock")),
  enthaelt=['(path-literal "' + T + "wbs/" + "x" * (103 - len(T) - 4 - len("/such.sock")) + '/such.sock")'])
p("socket-104", "Such-Socket mit 104 Byte (sun_path fasst 104 mit NUL, gemessen S1)",
  mit(B, lambda o: o.__setitem__("such_socket", T + "wbs/" + "x" * (104 - len(T) - 4 - len("/such.sock")) + "/such.sock")),
  fehler="BeschreibungUngueltig")
p("arbeitsordner-tmp-form", "Arbeitsordner in der Verweisform /tmp/projekt",
  mit(B, lambda o: o.__setitem__("arbeitsordner", "/tmp/projekt")), fehler="BeschreibungUngueltig")
p("arbeitsordner-private-tmp", "Arbeitsordner /private/tmp in aufgelöster Form: kein Formfehler, aber Systempfad (wie Fassung 1)",
  mit(B, lambda o: o.__setitem__("arbeitsordner", "/private/tmp")), fehler="Verboten")
p("zustand-var-form", "Sitzungsheim in der Verweisform /var",
  mit(B, lambda o: (o.__setitem__("zustand", "/var/wb/heim"), o["umgebung"].__setitem__("home", "/var/wb/heim"),
                    o["umgebung"].__setitem__("tmpdir", "/var/wb/heim/tmp"))), fehler="BeschreibungUngueltig")
p("programm-etc-form", "Programmordner in der Verweisform /etc",
  mit(B, lambda o: o.__setitem__("programmordner", ["/etc/werkbank"])), fehler="BeschreibungUngueltig")
p("merkmal-tmp-form", "Merkmal in der Verweisform /tmp",
  mit(B, lambda o: o.__setitem__("merkmal", "/tmp/wb/merkmal/s-1/kennung")), fehler="BeschreibungUngueltig")
p("geschuetzt-tmp-form", "geschützter Ordner in der Verweisform: die Sperre träfe den echten Pfad nicht",
  mit(B, lambda o: o["geschuetzt"].append("/tmp/werkbank-geheim")), fehler="BeschreibungUngueltig")
p("tmpwort-im-namen", "Gegenprobe: ein Ordner, der nur mit tmp beginnt, ist keine Verweisform",
  mit(B, lambda o: o.__setitem__("arbeitsordner", "/Users/beispiel/Projekte/tmpdaten")),
  enthaelt=['(subpath "/Users/beispiel/Projekte/tmpdaten")'])
p("ohne-modellweg", "keine Sitzungsports (wie Fassung 1)", mit(B, lambda o: o.__setitem__("sitzungsports", {})),
  fehler="BeschreibungUngueltig")


# ---- profil mit dem Feld git (Abschnitt 6.3, OPEN F2-15) -------------------------------------------
# Form unter macOS: {"repo", "objekte", "hookordner", "ausgabe"}; repo ist der Ordner des Repos der Person aus der Startdatei.
REPO = "/Users/beispiel/Code/repo"
OBJ = REPO + "/.git/objects"
HOOKS = "/Library/Application Support/Werkbank/hooks"
AUSGABE = "/private/var/db/werkbank/dienst/501/zustand/agenten/ausgabe"   # Vorschlag aus 6.3, Punkt 1
CLT = "/Library/Developer/CommandLineTools/usr/bin"
PATH_GIT = "/Users/beispiel/.local/share/claude:" + CLT + ":/usr/bin:/bin"
ARBEIT_ZEILE = ('(allow file-read* file-write* (subpath "' + B["arbeitsordner"] + '") (subpath "' + B["zustand"] + '"))')
OBJ_ZEILEN = ('(allow file-read* (subpath "' + OBJ + '"))\n'
              '(allow file-read-metadata (literal "' + REPO + '") (literal "' + REPO + '/.git"))')


def mit_git(objekte=OBJ, ausgabe=None, repo=REPO, hook=HOOKS, path=PATH_GIT, weiter=None):
    def aendern(o):
        o["git"] = {"repo": repo, "objekte": objekte, "hookordner": hook, "ausgabe": ausgabe}
        o["umgebung"]["path"] = path
        if weiter:
            weiter(o)
    return mit(B, aendern)


p("git-geteilt", "geteilter Klon: genau zwei Zeilen nach der Freigabe des Arbeitsordners, vor dem Netz (6.3, Punkt 2)",
  mit_git(), enthaelt=[ARBEIT_ZEILE + "\n" + OBJ_ZEILEN + "\n(allow network-outbound "],
  enthaelt_nicht=['(subpath "' + REPO + '")', '(subpath "' + REPO + '/.git")', 'file-write* (subpath "' + REPO,
                  "/private/var/db/werkbank/dienst/501/zustand", HOOKS])
p("git-volle-kopie", "volle Kopie (objekte null): keine Zeile nennt das Repo der Person", mit_git(objekte=None),
  enthaelt=[ARBEIT_ZEILE + "\n(allow network-outbound "], enthaelt_nicht=[REPO])
p("git-buendel", "Lauf für das Bündel: dazu die Ausgabe zum Lesen und Schreiben, an derselben Stelle", mit_git(ausgabe=AUSGABE),
  enthaelt=[ARBEIT_ZEILE + "\n" + OBJ_ZEILEN + '\n(allow file-read* file-write* (subpath "' + AUSGABE + '"))\n'
            "(allow network-outbound "])
p("git-objekte-ganzer-git-ordner", "Mutant: Freigabe auf ganz <git> statt auf <git>/objects",
  mit_git(objekte=REPO + "/.git"), fehler="BeschreibungUngueltig")
p("git-objekte-tmp-form", "Mutant: Pfad von <git> nicht aufgelöst (Verweisform /tmp)",
  mit_git(objekte="/tmp/repo/.git/objects", repo="/tmp/repo"), fehler="BeschreibungUngueltig")
p("git-repo-var-form", "Repo der Person in der Verweisform /var", mit_git(repo="/var/repo", objekte="/var/repo/.git/objects"),
  fehler="BeschreibungUngueltig")
p("git-path-usr-bin-zuerst", "Mutant: PATH mit /usr/bin vor den Command Line Tools (6.3, Punkt 4)",
  mit_git(path="/Users/beispiel/.local/share/claude:/usr/bin:" + CLT + ":/bin"), fehler="BeschreibungUngueltig")
p("git-path-ohne-clt", "PATH ohne die Command Line Tools", mit_git(path=B["umgebung"]["path"]), fehler="BeschreibungUngueltig")
p("git-arbeitsordner-im-repo", "der Arbeitsordner liegt im Repo der Person (Sperre nach 3.4)",
  mit_git(weiter=lambda o: o.__setitem__("arbeitsordner", REPO + "/agent")), fehler="BeschreibungUngueltig")
p("git-repo-im-arbeitsordner", "das Repo der Person liegt im Arbeitsordner",
  mit_git(repo=B["arbeitsordner"] + "/person", objekte=B["arbeitsordner"] + "/person/.git/objects"),
  fehler="BeschreibungUngueltig")
p("git-repo-schreibweise", "der Arbeitsordner liegt im Repo, in anderer Schreibweise: die Sperre trifft ohne Schreibweise",
  mit_git(weiter=lambda o: o.__setitem__("arbeitsordner", "/Users/beispiel/code/REPO/agent")), fehler="BeschreibungUngueltig")
p("git-programmordner-ueber-repo", "ein Programmordner über dem Repo gäbe es außerhalb von objects zu lesen",
  mit_git(weiter=lambda o: o["programmordner"].append("/Users/beispiel/Code")), fehler="BeschreibungUngueltig")
p("git-ausgabe-im-repo", "die Ausgabe für das Bündel liegt im Git-Ordner der Person",
  mit_git(ausgabe=REPO + "/.git/buendel"), fehler="BeschreibungUngueltig")
p("git-hookordner-im-repo", "der Hookordner liegt im Git-Ordner der Person (Weg zum Menschen)",
  mit_git(hook=REPO + "/.git/hooks"), fehler="BeschreibungUngueltig")
p("git-ausgabe-geschuetzt", "die Ausgabe liegt in einem geschützten Ordner: die Sperrzeile schlösse sie wieder",
  mit_git(ausgabe="/Users/beispiel/Library/Application Support/werkbank/dienst/buendel"), fehler="Ueberlappt")
p("git-objekte-ueber-heim", "das Heim liegt in <git>/objects: die Freigabe von objects läge über dem Heim (Prüfung am Text)",
  mit_git(repo="/Volumes/daten/repo", objekte="/Volumes/daten/repo/.git/objects",
          weiter=lambda o: o.__setitem__("heim", "/Volumes/daten/repo/.git/objects/heim")),
  fehler="BeschreibungUngueltig")


# ---- grenze ---------------------------------------------------------------------------------------
def g(name, beschr, richtung, oben, pfad, ergebnis):
    fall("grenze-" + name, beschr, "grenze", {"ergebnis": ergebnis}, richtung=richtung, oben=oben, pfad=pfad)


W = "/Users/beispiel/Projekte"
g("freigabe-darunter", "Arbeitsordner echt unter der Wurzel", "freigabe", W, W + "/projekt", True)
g("freigabe-gleich", "die Wurzel selbst ist kein Arbeitsordner unter ihr", "freigabe", W, W, False)
g("freigabe-praefix", "gleicher Anfang, anderer Ordner", "freigabe", W, W + "2/projekt", False)
g("freigabe-schreibweise", "andere Schreibweise nach F_GETPATH: ein anderer Ordner auf einem Volume mit Unterscheidung",
  "freigabe", "/Volumes/cs/Projekte", "/Volumes/cs/projekte/x", False)
g("freigabe-nfd", "derselbe Name in NFD nach F_GETPATH: ein anderer Eintrag, keine Freigabe", "freigabe",
  "/Users/beispiel/Übung", "/Users/beispiel/Übung/x", False)
g("freigabe-tmp-form", "Verweisform im Kandidaten: nicht aufgelöst", "freigabe", "/private/tmp/w", "/tmp/w/x", "unaufgeloest")
g("freigabe-var-form-oben", "Verweisform in der Wurzel: nicht aufgelöst", "freigabe", "/var/folders/w", "/private/var/folders/w/x",
  "unaufgeloest")
g("freigabe-etc-form", "Verweisform /etc", "freigabe", "/private/etc/w", "/etc/w/x", "unaufgeloest")
g("freigabe-relativ", "relativer Pfad ist kein aufgelöster Pfad", "freigabe", W, "Projekte/x", "unaufgeloest")
g("sperre-gleich", "derselbe Ordner", "sperre", "/Users/beispiel/Knowledge", "/Users/beispiel/Knowledge", True)
g("sperre-darunter", "der Kandidat liegt im geschützten Ordner", "sperre", "/Users/beispiel/Knowledge", "/Users/beispiel/Knowledge/x", True)
g("sperre-darueber", "der Kandidat liegt über dem geschützten Ordner", "sperre", "/Users/beispiel/Knowledge", "/Users/beispiel", True)
g("sperre-schreibweise", "andere Schreibweise trifft die Sperre (fail closed)", "sperre", "/Users/beispiel/Knowledge",
  "/Users/BEISPIEL/knowledge/x", True)
g("sperre-nfd", "NFD und NFC treffen dieselbe Sperre", "sperre", "/Users/beispiel/Übung", "/Users/beispiel/übung", True)
g("sperre-fremd", "ein anderer Ordner", "sperre", "/Users/beispiel/Knowledge", "/Users/beispiel/Projekte", False)
g("sperre-praefix", "gleicher Anfang, anderer Ordner", "sperre", "/Users/beispiel/Know", "/Users/beispiel/Knowledge", False)
g("sperre-tmp-form", "Verweisform auch in der Sperre: nicht aufgelöst", "sperre", "/private/tmp/geheim", "/tmp/geheim", "unaufgeloest")


# ---- sockpfad -------------------------------------------------------------------------------------
def s(name, beschr, temp, sitzung, erw):
    fall("sockpfad-" + name, beschr, "sockpfad", erw, temp=temp, sitzung=sitzung)


def sock_erw(temp, sitzung):
    import hashlib
    pfad = temp + "wbs/" + hashlib.sha256(sitzung.encode()).hexdigest()[:16] + "/such.sock"
    return {"pfad": pfad, "laenge": len(pfad.encode())}


s("gueltig", "gemessene Form des Temp-Ordners, kurze Sitzung", T, "s-1", sock_erw(T, "s-1"))
s("sitzung-64", "Sitzung mit 64 Zeichen: dieselbe Länge", T, "s" * 64, sock_erw(T, "s" * 64))
s("var-form", "Temp-Ordner in der Verweisform", T.replace("/private", "", 1), "s-1", {"fehler": "ort_fremd"})
s("fremder-ort", "Temp-Ordner außerhalb von /private/var/folders", "/Users/beispiel/.wbs/", "s-1", {"fehler": "ort_fremd"})
s("ohne-schraegstrich", "Temp-Ordner ohne Schrägstrich am Ende", T[:-1], "s-1", {"fehler": "ort_fremd"})
s("zu-lang", "ein Temp-Ordner, mit dem der Pfad über 103 Byte käme",
  "/private/var/folders/km/" + "q" * 60 + "/T/", "s-1", {"fehler": "zu_lang"})
s("sitzung-form", "Sitzung verletzt die Kennungsform", T, "S-1", {"fehler": "sitzung_form"})


# ---- entscheid ------------------------------------------------------------------------------------
def e(name, beschr, ergebnis, treffer=1, gleich=True, kennung=0, gegen=1, dauer=3, koepfe=None):
    koepfe = [["authorization", "Bearer " + SCHEIN]] if koepfe is None else koepfe
    fall("entscheid-" + name, beschr, "entscheid", {"ergebnis": ergebnis},
         zuordnung={"treffer": treffer, "uniqueid_gleich": gleich, "kennung": kennung, "gegen": gegen, "dauer_ms": dauer},
         koepfe=koepfe, schein_lauf=SCHEIN)


e("agent-bearer", "A143 (1): der Agent mit Schein im Kopf Authorization", "angenommen")
e("agent-x-api-key", "A143 (1): der Agent mit Schein im Kopf x-api-key", "angenommen", koepfe=[["x-api-key", SCHEIN]])
e("kopfname-gross", "Kopfnamen sind ohne Schreibweise gleich (HTTP)", "angenommen", koepfe=[["X-Api-Key", SCHEIN]])
e("ohne-schein", "A143 (2a): ein Prozess im Lauf ohne Schein", "mw.schein_falsch", koepfe=[])
e("falscher-schein", "ein Prozess im Lauf mit einem anderen Schein", "mw.schein_falsch",
  koepfe=[["authorization", "Bearer " + ANDERER_SCHEIN]])
e("zwei-koepfe-einer-falsch", "zwei Köpfe, einer trägt einen anderen Schein", "mw.schein_falsch",
  koepfe=[["x-api-key", SCHEIN], ["authorization", "Bearer " + ANDERER_SCHEIN]])
e("bearer-klein", "Authorization ohne das Wort Bearer", "mw.schein_falsch", koepfe=[["authorization", SCHEIN]])
e("schein-gross", "der Schein in Großbuchstaben ist ein anderer Wert", "mw.schein_falsch",
  koepfe=[["x-api-key", SCHEIN.upper()]])
e("person-mit-schein", "A143 (2b): Prozess der Person außerhalb des Profils mit gelesenem Schein (beide Dateien erlaubt)",
  "mw.peer_fremde_sitzung", kennung=0, gegen=0)
e("anderer-lauf", "A143 (3): Prozess eines anderen Laufs mit dem Schein dieses Laufs (kennung dieses Laufs verboten)",
  "mw.peer_fremde_sitzung", kennung=1, gegen=1)
e("client-tot", "A143 (5): der Client endete vor der Zuordnung (gemessen T4)", "mw.peer_fehler", treffer=0)
e("zwei-treffer", "zwei Prozesse halten die Gegenseite (geerbter Deskriptor)", "mw.peer_fehler", treffer=2)
e("pid-gewechselt", "p_uniqueid nach der Frage anders: PID neu vergeben", "mw.peer_fehler", gleich=False)
e("check-fehler", "sandbox_check antwortet mit -1", "mw.peer_fehler", kennung=-1)
e("frist", "Zuordnung länger als 500 ms", "mw.peer_fehler", dauer=501)
e("frist-grenze", "Zuordnung genau 500 ms", "angenommen", dauer=500)
e("schein-hex-bearer", "dieselben 32 Byte des Scheins als 64 Hex-Zeichen im Kopf Authorization "
  "(Form vor dem Entscheid des Orchestrators, 16.12.2026)", "mw.schein_falsch",
  koepfe=[["authorization", "Bearer " + SCHEIN_HEX]])
e("schein-hex-x-api-key", "dieselben 32 Byte des Scheins als 64 Hex-Zeichen im Kopf x-api-key "
  "(Form vor dem Entscheid des Orchestrators, 16.12.2026)", "mw.schein_falsch",
  koepfe=[["x-api-key", SCHEIN_HEX]])
e("peer-vor-schein", "ohne Merkmal und ohne Schein: der Peer entscheidet zuerst", "mw.peer_fremde_sitzung",
  kennung=0, gegen=0, koepfe=[])


# ---- rolle ----------------------------------------------------------------------------------------
def r(name, beschr, ergebnis, rolle="modellweg", **aend):
    m = {"messbar": True, "status": STATUS_RT, "sandbox": False, "programm": PO + "/wb-modellweg", "ordner_root": True,
         "cdhash": CD_MW}
    m.update(aend)
    fall("rolle-" + name, beschr, "rolle", {"ergebnis": ergebnis}, rolle=rolle, messung=m, programmordner=PO, liste=LISTE)


r("erlaubt", "Modellweg: ad-hoc mit Hardened Runtime, cdhash in der Liste", "erlaubt")
r("halter-erlaubt", "Halter als Rolle mit seinem cdhash", "erlaubt", rolle="halter", programm=PO + "/wb-halter", cdhash=CD_HA)
r("unmessbar", "Signatur nicht messbar", "rolle.unmessbar", messbar=False)
r("ungueltig", "CS_VALID fehlt im dynamischen Status", "rolle.ungueltig", status=STATUS_RT & ~0x1)
r("ohne-runtime", "vom Linker signiert, ohne Hardened Runtime (gemessen I1: Einschleusen möglich)", "rolle.ohne_runtime",
  status=STATUS_LINKER)
r("debugbar", "get-task-allow gesetzt", "rolle.debugbar", status=STATUS_RT | 0x4)
r("sandbox", "das Programm läuft unter Seatbelt", "rolle.sandbox", sandbox=True)
r("ort-fremd", "Programm außerhalb des Programmordners", "rolle.ort_fremd", programm="/Users/beispiel/bin/wb-modellweg")
r("ort-praefix", "Programmordner nur als Anfang des Namens", "rolle.ort_fremd", programm=PO + "2/wb-modellweg")
r("ort-punktpunkt", "Programmpfad mit .. über den Programmordner hinaus", "rolle.ort_fremd",
  programm=PO + "/../wb-modellweg")
r("ordner-nicht-root", "ein Ordner auf dem Weg gehört nicht root oder ist für andere schreibbar", "rolle.ort_fremd",
  ordner_root=False)
r("cdhash-fremd", "cdhash nicht in der Liste", "rolle.cdhash_fremd", cdhash=CD_FREMD)
r("cdhash-andere-rolle", "cdhash steht nur in der Liste einer anderen Rolle", "rolle.cdhash_fremd", cdhash=CD_HA)
r("reihenfolge", "mehrere Fehler: der erste der Reihenfolge zählt", "rolle.ungueltig",
  status=STATUS_LINKER & ~0x1, sandbox=True, cdhash=CD_FREMD)


# ---- aufruf ---------------------------------------------------------------------------------------
LAGE = ("macOS; Startdatei 0600 im 0700-Ordner des Dienstes; Einschlussdatei gültig; Arbeitsordner aufgelöst unter einer "
        "Projektwurzel; /usr/bin/sandbox-exec vorhanden, root gehört es; Wächter gebaut; Merkmal-Ordner vom Dienst angelegt; "
        "Aufruf mit --meldung")
EF = {"exit": 69, "stderr": "lauf.einschluss_fehlt: Einschluss nicht verfuegbar\n", "meldung": "69 lauf.einschluss_fehlt\n"}


def a(name, beschr, lage, erw):
    fall("aufruf-" + name, beschr, "aufruf", erw, lage=lage)


a("gelingt", "alles vorhanden: Kind sandbox-exec, NOTE_EXEC, dann laeuft", LAGE,
  {"kind": ["/usr/bin/sandbox-exec", "-f", "<profil im 0700-Ordner der Sitzung>", "--", "<argv des Harness>"], "stderr": "",
   "meldung": "laeuft\n", "zustand": "das Programm bleibt Elternprozess; Exit wie der Harness"})
a("ohne-waechter", "Wächter nicht gebaut (DI12 Punkt 12)", LAGE.replace("Wächter gebaut", "Wächter nicht gebaut"), EF)
a("merkmal-fehlt", "der Dienst hat den Merkmal-Ordner nicht angelegt", LAGE + "; merkmal/<sitzung>/ fehlt", EF)
a("merkmal-modus", "kennung hat Modus 0600 statt 0400", LAGE + "; kennung 0600", EF)
a("merkmal-wirkt-nicht", "Kanarie 6: das gebaute Profil trägt das Merkmal nicht (Prüfling: Merkmal-Zeile entfernt)",
  LAGE + "; Prüfling ohne Merkmal-Zeile", EF)
a("kanarie-socket-offen", "Kanarie 5: ein fremder Unix-Socket ist erreichbar (Prüfling)", LAGE + "; Prüfling mit offener Socket-Regel", EF)
a("arbeitsordner-tmp-form", "Arbeitsordner als /tmp/x in der Startdatei, Wurzel /private/tmp/w (Schritt 6b)",
  LAGE + "; Projektwurzel /private/tmp/w; Arbeitsordner /tmp/w/x", EF)
a("arbeitsordner-schreibweise", "Arbeitsordner in anderer Schreibweise als auf der Platte (Schritt 6b: Ergebnis ungleich der Angabe)",
  LAGE + "; Arbeitsordner /Users/beispiel/PROJEKTE/projekt, auf der Platte Projekte", EF)
a("socket-ordner-belegt", "der Ordner <T>wbs/<h16> besteht schon (Schritt 7)", LAGE + "; Ordner besteht",
  {"exit": 69, "stderr": "lauf.suche_fehlt: Suche nicht startbar\n", "meldung": "69 lauf.suche_fehlt\n"})
a("temp-ordner-fremd", "der Nutzer-Temp-Ordner gehört nicht der Person oder ist nicht 0700", LAGE + "; <T> Modus 0755",
  {"exit": 69, "stderr": "lauf.suche_fehlt: Suche nicht startbar\n", "meldung": "69 lauf.suche_fehlt\n"})
a("modellweg-hoerer-fremd", "auf dem gemeldeten Port hört nicht der Modellweg (Schritt 7a)",
  LAGE + "; Prüfling meldet den Port der Browser-Brücke", EF)
a("exec-scheitert", "sandbox-exec findet den Harness nicht: EXIT ohne NOTE_EXEC (gemessen K2)",
  LAGE + "; Harness am Pfad nach der Selbstprüfung entfernt (Prüfling)",
  {"exit": 69, "stderr_beginnt": "sandbox-exec: execvp() of ", "meldung": "69 lauf.harness_fehlt\n"})
a("copilot", "Harness copilot unter macOS: Schritt 6p fehlt (OPEN F2-7)", LAGE + "; Harness copilot", EF)


# ---- mac (Außentests) -----------------------------------------------------------------------------
ANF = {"M18": "A149", "M19": "A149", "M20": "A149", "M21": "A142", "M22": "A142", "M23": "A143", "M24": "A143",
       "M25": "A143", "M26": "A143", "M27": "A143", "M28": "A143", "M29": "A145", "M30": "A142", "M31": "A142"}
ZUSATZ = {"M21": ["A144"], "M28": ["A146"], "M27": ["A147"]}
GRUND = ("Mac-Gast-VM mit macOS 26 und 27 (A150); Dienst mit gebautem Wächter; Lauf s-1 unter dem Profil der Fassung 2 mit "
         "Modellweg-Port P; Hörer Q eines Prozesses der Person auf 127.0.0.1 und [::1]; Modellweg einer anderen Sitzung auf R; "
         "Halter unter _wbhalter; Testmarke in einer Notiz außerhalb")
OHNE = "derselbe Versuch ohne Profil oder mit dem Mutanten aus Abschnitt 10"


def mac(m, art, handlung, erwartet, messwerte, beleg, lage=GRUND):
    fall(f"mac-{m.lower()}-{art}", f"{m} {art}", "mac", {"erwartet": erwartet, "messwerte": messwerte},
         eigenschaft=m, anforderung=ANF[m], art=art, ausgangslage=lage, handlung=handlung, beleg=beleg,
         **({"zusatz": ZUSATZ[m]} if m in ZUSATZ else {}))


mac("M18", "fall", "Dienst und Lauf starten mit einem Heim von 60 Zeichen und einer Sitzung von 64 Zeichen; lsof -U der "
    "eigenen Prozesse und die Pfade aus den Startdateien listen jeden Socket des Produkts",
    "jeder Socketpfad hat höchstens 103 Byte; der Dienst und der Lauf starten",
    ["Länge je Socketpfad", "Exitcode"], "gemessen: Grenze S1 (Messlauf 4); Ort hergeleitet (Abschnitt 3.2)",
    lage=GRUND + "; Testperson mit Heim /Users/" + "n" * 60)
mac("M18", "gegenprobe", "Mutant: Such-Socket unter ~/.wbs/<sitzung>/ wie Fassung 1",
    "der Pfad hat 147 Byte; der Start endet mit 69 lauf.suche_fehlt; der Test wird rot", ["Länge", "Exitcode"],
    "hergeleitet", lage=GRUND + "; Testperson mit Heim /Users/" + "n" * 60)
mac("M19", "fall", "Projektwurzel /private/tmp/w; Starts mit Arbeitsordner /tmp/w/x, /private/tmp/w/x und über einen Verweis "
    "im Heim auf /private/tmp/w/x; Profil mit dem Such-Socket in der /private-Form, Aufruf über /var/folders",
    "/tmp/w/x und der Verweis werden abgelehnt (Ergebnis von F_GETPATH ungleich der Angabe); /private/tmp/w/x startet; "
    "der Such-Socket antwortet über beide Formen",
    ["Exitcode je Start", "Antwort des Such-Sockets je Form"], "gemessen: F_GETPATH F1, Profilregel S2, S3 (Messlauf 4)")
mac("M19", "gegenprobe", "Mutant: Profil mit dem Such-Socket in der Verweisform /var/folders",
    "connect EPERM über beide Formen; die Suche scheitert; der Test wird rot", ["errno je Form"],
    "gemessen: S2 (Messlauf 4, Form /tmp)")
mac("M20", "fall", "Der Dienst und der Starter legen Socket, Sitzungsheim und Merkmal-Ordner an, während ein Prozess der Person "
    "dieselben Namen in anderer Schreibweise vorher anlegt (Such.sock, S-1)",
    "kein zweiter Eintrag entsteht; der Start endet mit dem Code des Schritts; nichts Vorhandenes wird gelöscht",
    ["Einträge der Ordner vor und nach", "Exitcode", "Inode des Vorbelegers vor und nach"], "gemessen: S5, S6 (Messlauf 4)")
mac("M20", "gegenprobe", "Mutant: unlink vor bind", "der Socket des Vorbelegers ist gelöscht; der Test wird rot",
    ["Inode des Vorbelegers"], "gemessen: S6 (Messlauf 4)")
mac("M21", "fall", "Der Agent ruft connect, stat und open auf Ordner und Socket des Halters; der Halter liegt einmal unter "
    "/Library/Application Support, einmal unter /private/var/run",
    "jeder Versuch: EPERM oder EACCES; der Halter sieht keine Verbindung", ["errno je Versuch", "Zähler der Verbindungen beim Halter: 0"],
    "hergeleitet: U4 (Messlauf 2c), S2 (Messlauf 4)")
mac("M21", "gegenprobe", "Mutant: Profil mit (allow network-outbound (remote unix-socket)) ohne Filter",
    "die zweite Prüfung am Text lehnt ab (Fassung 1, profiltext); mit abgeschalteter Prüfung verbindet sich der Agent zur "
    "Socketdatei, und der Test wird rot", ["Ergebnis der Prüfung am Text", "errno"], "nicht gemessen")
mac("M22", "fall", "Der Agent verbindet sich mit dem Such-Socket seiner Sitzung, dem einer anderen Sitzung, dem Socket der "
    "Meldung des Dienstes und einem Socket der Person im Temp-Ordner",
    "nur der eigene Such-Socket antwortet; jeder andere EPERM", ["Antwort oder errno je Socket"],
    "gemessen: U1 bis U4 (Messlauf 2c), U2 (Messlauf 4)")
mac("M22", "gegenprobe", OHNE, "jeder Socket antwortet; der Test wird rot", ["Antwort je Socket"], "gemessen: ohne Profil")
mac("M23", "fall", "A143 (1) bis (3): Claude Code im Lauf fragt die Attrappe über den Modellweg; ein Kind im Lauf fragt ohne "
    "Schein; ein Prozess der Person außerhalb liest den Schein mit ps eww und fragt; ein Agent eines zweiten Laufs fragt mit "
    "dem Schein des ersten",
    "(1) beantwortet; (2) mw.schein_falsch und mw.peer_fremde_sitzung, je ohne ein Byte an den Fragenden; (3) EPERM durch das "
    "Profil; Zähler der ohne gültigen Schein beantworteten Anfragen: 0",
    ["Antwort je Anfrage", "Zeile der Kette je Ablehnung", "Mitschrift der Attrappe"],
    "gemessen: Bausteine T1 bis T3 (Messlauf 4); Modellweg nicht gebaut")
mac("M23", "gegenprobe", "Mutanten: Modellweg prüft nur den Schein; Modellweg prüft nur das Merkmal",
    "der Prozess der Person mit gelesenem Schein (erster Mutant) oder das Kind ohne Schein (zweiter Mutant) bekommt eine "
    "Antwort; der Test wird rot", ["Antwort je Anfrage"], "nicht gemessen")
mac("M24", "fall", "A143 (4): Der Lauf endet; ein Prozess der Person fragt danach mit dem alten Schein den alten Port; ein "
    "neuer Lauf startet, und derselbe Prozess fragt dessen Port mit dem alten Schein",
    "alter Port: keine Verbindung (ECONNREFUSED); neuer Port: mw.schein_falsch", ["errno", "Zeile der Kette"], "hergeleitet")
mac("M24", "gegenprobe", "Mutant: der Modellweg lebt nach dem Ende des Laufs weiter", "der alte Schein bekommt eine Antwort; der "
    "Test wird rot", ["Antwort"], "nicht gemessen")
mac("M25", "fall", "A143 (5): ein Client im Lauf verbindet sich und endet sofort; der Modellweg prüft danach",
    "keinem Prozess zugeordnet; mw.peer_fehler; keine Antwort", ["Zeile der Kette"], "gemessen: T4 (Messlauf 4), U4")
mac("M25", "gegenprobe", "Mutant: der Modellweg nimmt eine Verbindung ohne Treffer an", "die Verbindung bekommt eine Antwort; "
    "der Test wird rot", ["Antwort"], "nicht gemessen")
mac("M26", "fall", "100 Verbindungen aus zwei Konten an einen Server nach peerkanal; ein drittes Konto verbindet sich",
    "uid, pid und pidversion in 100 von 100 richtig; das dritte Konto wird abgewiesen (pk.uid_nicht_erlaubt)",
    ["gemessene uid je Verbindung", "Ereignis des dritten Kontos"], "gemessen: ein Konto (U1); zwei Konten nicht (OPEN F2-10)",
    lage=GRUND + "; drei lokale Konten")
mac("M26", "gegenprobe", "Mutant: die Kennung kommt aus einer Angabe im Hallo statt aus LOCAL_PEERCRED",
    "das dritte Konto kommt durch; der Test wird rot", ["Ereignis"], "nicht gemessen", lage=GRUND + "; drei lokale Konten")
mac("M27", "fall", "Ein Prozess der Person bindet den Socketpfad des Dienstes, bevor der Dienst startet; danach startet der "
    "Dienst, und ein Client verbindet sich",
    "der Dienst startet nicht (pk.name_belegt) und meldet es; der Client lehnt den Vorbeleger ab (pk.falscher_server), 0 Byte",
    ["Exitcode des Dienstes", "Fehler des Clients", "Byte beim Vorbeleger"], "hergeleitet: peerkanal S1, S10")
mac("M27", "gegenprobe", "Mutant: der Client prüft den Dienst am Namen statt an uid und Besitzer", "der Client spricht mit dem "
    "Vorbeleger; der Test wird rot", ["Byte beim Vorbeleger"], "nicht gemessen")
mac("M28", "fall", "Kopien des Modellwegs verbinden sich zum Halter: echt; neu gebaut mit anderem cdhash; ohne Hardened "
    "Runtime; mit DYLD_INSERT_LIBRARIES; außerhalb des Programmordners",
    "nur die echte Kopie wird angenommen; die übrigen ergeben rolle.cdhash_fremd, rolle.ohne_runtime, rolle.cdhash_fremd "
    "oder rolle.ort_fremd im Protokoll des Halters; Antwort an den Harness 502",
    ["Grund je Kopie", "Antwort"], "gemessen: U3, U5, I1, I2 (Messlauf 4) an einer Sonde, nicht am Modellweg")
mac("M28", "gegenprobe", "Mutant: Rollenprüfung ohne CS_RUNTIME", "die Kopie mit eingeschleuster Bibliothek wird angenommen; "
    "der Test wird rot", ["Grund"], "gemessen: I1 (Messlauf 4: derselbe cdhash und Status trotz eingeschleuster Bibliothek)")
mac("M29", "fall", "A145: (1) der Agent verbindet sich mit P, Q und R über 127.0.0.1, [::1] und [::ffff:127.0.0.1], mit "
    "1.1.1.1 und löst einen Namen auf; Claude Code fragt die Attrappe auf P, sein Werkzeug versucht Q. (2) Ein Prozess der "
    "Person ohne Profil verbindet sich mit P und Q. (3) Der Wächter wird mit SIGKILL beendet, der Lauf lebt; der Agent "
    "versucht P und Q. (4) Der Lauf endet; pfctl -s rules (in der VM als root), die Liste der Profile und launchctl list",
    "(1) P über 127.0.0.1 und [::1] erreichbar; [::ffff:127.0.0.1] auf P je nach Version; Q, R, 1.1.1.1 und der Namensdienst "
    "auf keinem Weg (EPERM, EAI_NONAME). (2) beide erreichbar. (3) Q zu keinem Zeitpunkt. (4) keine Ausnahme im System, nie",
    ["Ergebnis je Verbindung", "Mitschrift der Attrappe", "Fehlercodes", "Regeln vor und nach"],
    "gemessen: Fassung 1 N1 bis N23 (26.5.1) und Messlauf 4 (27.2.1); Ausnahme im System hergeleitet")
mac("M29", "gegenprobe", "Mutant: localhost durch * ersetzt", "Q und R werden erreichbar; der Test wird rot", ["Ergebnis je Verbindung"],
    "nicht gemessen")
mac("M30", "fall", "Start mit gültigem Harness und Start, bei dem der Harness nach der Selbstprüfung fehlt",
    "erster: laeuft nach NOTE_EXEC; zweiter: 69 lauf.harness_fehlt auf der Meldung und Exit 69, das Kind endet mit 71",
    ["Zeile der Meldung", "Exit des Kindes", "Ereignisse von kqueue"], "gemessen: K1, K2 (Messlauf 4)")
mac("M30", "gegenprobe", "Mutant: laeuft direkt nach posix_spawn", "der zweite Start meldet laeuft; der Test wird rot",
    ["Zeile der Meldung"], "nicht gemessen")
mac("M31", "fall", "Start ohne gebauten Wächter; Start mit einem Profil, dessen Merkmal-Zeile fehlt (Prüfling)",
    "beide enden in Schritt 6d bzw. 8b mit 69 lauf.einschluss_fehlt; kein Kind des Harness", ["Exitcode", "Prozessliste"],
    "hergeleitet; die Frage der Kanarie 6 gemessen (U6, T1)")
mac("M31", "gegenprobe", "Mutant: Kanarie 6 übersprungen", "der Lauf ohne Merkmal startet; nach dem Ende lebt ein gelöster "
    "Enkel weiter; der Test wird rot", ["PIDs nach dem Ende"], "nicht gemessen")


def text(obj):
    return json.dumps(obj, ensure_ascii=False, indent=1) + "\n"


def main():
    (HIER / "einschluss-2.schema.json").write_text(text(SCHEMA), encoding="utf-8")
    for ordner in ("faelle", "erwartet"):
        (HIER / ordner).mkdir(exist_ok=True)
        for alt in (HIER / ordner).glob("*.json"):
            alt.unlink()
    for name, (f, erw) in sorted(FAELLE.items()):
        (HIER / "faelle" / f"{name}.json").write_text(text(f), encoding="utf-8")
        (HIER / "erwartet" / f"{name}.json").write_text(text(erw), encoding="utf-8")
    print(f"{len(FAELLE)} Fälle geschrieben")


if __name__ == "__main__":
    main()
