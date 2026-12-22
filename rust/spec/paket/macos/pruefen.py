#!/usr/bin/env python3
"""Prueft die Faelle des Paket-Teils C2 (macOS, Schritt II) gegen die Referenz in dieser Datei.

Prueft: Paarung faelle/ und erwartet/, strenges JSON-Lesen, Form, das Ergebnis jedes Falls und die Deckung der Codes
(jeder Code steht in README.md und in mindestens einem Fall).
Aufruf: python3 -I rust/spec/paket/macos/pruefen.py   (Exit 0 bei 0 Fehlern, sonst 1)
"""
import json
import os
import re
import sys
import xml.etree.ElementTree as ET

HIER = os.path.dirname(os.path.abspath(__file__))
CODES = {
    "paket.nutzlast_form", "paket.nutzlast_appledouble", "paket.nutzlast_verweisweg", "paket.nutzlast_ausserhalb",
    "paket.nutzlast_eigentuemer", "paket.nutzlast_modus", "paket.nutzlast_fehlt",
    "paket.paketinfo_form", "paket.paketinfo_ort", "paket.paketinfo_architektur", "paket.paketinfo_eingabe",
    "paket.paketinfo_skript", "paket.paketinfo_netz",
    "paket.systemnutzer_form", "paket.konto_fremd", "paket.konto_fehlt", "paket.konto_form", "paket.nutzergruppe_mitglieder",
    "paket.konto_verloren",
    "paket.entfernen_rest", "paket.entfernen_beleg", "paket.entfernen_ablage_verloren", "paket.remove_konto_verloren",
    "paket.entfernen_ablage_rest", "paket.konto_rest_geloescht", "paket.konto_bleibt",
}
FORMEN = {"nutzlast", "paketinfo", "konto", "entfernen"}


def streng(text):
    def paare(p):
        d = {}
        for k, v in p:
            if k in d:
                raise ValueError("doppelter Schluessel " + k)
            d[k] = v
        return d
    return json.loads(text, object_pairs_hook=paare)


# ---------------------------------------------------------------- nutzlast
ORDNER = {".", "./library", "./library/launchdaemons", "./library/werkbank", "./library/werkbank/bin", "./library/werkbank/lib",
          "./library/werkbank/share", "./private", "./private/etc", "./private/etc/paths.d"}
FEST = {
    "./library/launchdaemons/werkbank.halter.plist": "100644",
    "./library/werkbank/share/werkbank.dienst.plist.vorlage": "100644",
    "./library/werkbank/share/rollen-cdhash.json": "100644",
    "./library/werkbank/manifest.json": "100644",
    "./library/werkbank/sbom.cdx.json": "100644",
    "./private/etc/paths.d/werkbank": "100644",
}
PROGRAMME = {"./library/werkbank/lib/werkbank-halter", "./library/werkbank/lib/werkbank-lauf", "./library/werkbank/lib/wb-dienst",
             "./library/werkbank/bin/werkbank-einrichten", "./library/werkbank/bin/werkbank-pruefen",
             "./library/werkbank/bin/werkbank-entfernen", "./library/werkbank/bin/werkbank-anmelden"}
PFLICHT = (ORDNER - {"./library/werkbank/share"}) | set(FEST) | PROGRAMME


def soll_modus(pfad_orig, modus):
    """Erwarteter Modus nach der Positivliste, oder None, wenn der Pfad nicht in der Liste steht."""
    pfad = pfad_orig.lower()
    if pfad in ORDNER:
        return "40755"
    if pfad in FEST:
        return FEST[pfad]
    for vorn in ("./library/werkbank/bin/", "./library/werkbank/lib/"):
        if pfad.startswith(vorn):
            name = pfad_orig[len(vorn):]
            if re.fullmatch(r"[a-z0-9][a-z0-9._-]*", name):
                return "100755"
            return None
    if pfad.startswith("./library/werkbank/share/"):
        return "40755" if modus.startswith("4") and not modus.startswith("10") else "100644"
    return None


def nutzlast(f):
    zeilen = f["bom"].split("\n")
    if zeilen and zeilen[-1] == "":
        zeilen.pop()
    eintraege = []
    gesehen = set()
    for z in zeilen:
        teile = z.split("\t")
        if len(teile) not in (3, 5) or not teile[0].startswith("."):
            return "paket.nutzlast_form"
        if not re.fullmatch(r"[0-7]{5,6}", teile[1]) or not re.fullmatch(r"[0-9]+/[0-9]+", teile[2]):
            return "paket.nutzlast_form"
        if teile[0].lower() in gesehen:
            return "paket.nutzlast_form"
        gesehen.add(teile[0].lower())
        eintraege.append(teile)
    for t in eintraege:
        if any(n.startswith("._") for n in t[0].split("/")):
            return "paket.nutzlast_appledouble"
    for t in eintraege:
        teile = t[0].split("/")
        if len(teile) > 1 and teile[1].lower() in ("etc", "var", "tmp"):
            return "paket.nutzlast_verweisweg"
    for t in eintraege:
        if soll_modus(t[0], t[1]) is None:
            return "paket.nutzlast_ausserhalb"
    for t in eintraege:
        if t[2] != "0/0":
            return "paket.nutzlast_eigentuemer"
    for t in eintraege:
        if t[1] != soll_modus(t[0], t[1]):
            return "paket.nutzlast_modus"
    if not PFLICHT <= gesehen:
        return "paket.nutzlast_fehlt"
    return None


# ---------------------------------------------------------------- paketinfo
def paketinfo(f):
    try:
        pi = ET.fromstring(f["packageinfo"])
        di = ET.fromstring(f["distribution"])
    except ET.ParseError:
        return "paket.paketinfo_form"
    if pi.tag != "pkg-info" or di.tag != "installer-gui-script":
        return "paket.paketinfo_form"
    mit_inhalt = [r for r in di.iter("pkg-ref") if (r.text or "").strip()]
    if len(mit_inhalt) != 1:
        return "paket.paketinfo_form"
    soll = {"identifier": "werkbank.paket", "install-location": "/", "relocatable": "false", "auth": "root",
            "overwrite-permissions": "true"}
    if any(pi.get(k) != v for k, v in soll.items()):
        return "paket.paketinfo_ort"
    optionen = di.find("options")
    if optionen is None or optionen.get("hostArchitectures") != "arm64":
        return "paket.paketinfo_architektur"
    if optionen.get("customize") != "never" or di.find("license") is not None:
        return "paket.paketinfo_eingabe"
    if any(d.get("enable_currentUserHome") == "true" for d in di.iter("domains")):
        return "paket.paketinfo_eingabe"
    if any(di.find(t) is not None for t in ("script", "installation-check", "volume-check")):
        return "paket.paketinfo_skript"
    if optionen.get("allow-external-scripts") is not None:
        return "paket.paketinfo_skript"
    if not mit_inhalt[0].text.strip().startswith("#"):
        return "paket.paketinfo_netz"
    for wurzel in (pi, di):
        for e in wurzel.iter():
            if any(("http://" in v or "https://" in v) for v in e.attrib.values()):
                return "paket.paketinfo_netz"
    return None


# ---------------------------------------------------------------- konto
KONTO_FELDER = {"name": str, "uid": int, "gid": int, "heim": str, "shell": str, "versteckt": bool, "passwort": str}
GRUPPE_FELDER = {"name": str, "gid": int, "mitglieder": list}
EIGENE = ("_wbhalter", "_wbnutzer")


def ganz(x, typ):
    if typ is int:
        return isinstance(x, int) and not isinstance(x, bool)
    return isinstance(x, typ)


def stand_ok(s):
    if not isinstance(s, dict) or set(s) != {"konten", "gruppen"}:
        return False
    for liste, felder in ((s["konten"], KONTO_FELDER), (s["gruppen"], GRUPPE_FELDER)):
        namen = set()
        for e in liste:
            if set(e) != set(felder) or not all(ganz(e[k], t) for k, t in felder.items()):
                return False
            if e["name"] in namen:
                return False
            namen.add(e["name"])
    return True


def nach_name(liste):
    return {e["name"]: e for e in liste}


def konto_form(k):
    return (400 <= k["uid"] <= 499 and k["gid"] == k["uid"] and k["heim"] == "/var/empty" and k["shell"] == "/usr/bin/false"
            and k["versteckt"] is True and k["passwort"] == "*")


def halter_gruppe_form(g, konto):
    return 400 <= g["gid"] <= 499 and not g["mitglieder"] and (konto is None or g["gid"] == konto["uid"])


def nutzer_gruppe_form(g, halter_gid):
    return 400 <= g["gid"] <= 499 and g["gid"] != halter_gid


def belegt(stand):
    return {k["uid"] for k in stand["konten"]} | {k["gid"] for k in stand["konten"]} | {g["gid"] for g in stand["gruppen"]}


def konto(f):
    v, n = f["vorher"], f["nachher"]
    if not stand_ok(v) or not stand_ok(n) or not ganz(f["rc"], int):
        return "paket.systemnutzer_form"
    vk, vg = nach_name(v["konten"]), nach_name(v["gruppen"])
    nk, ng = nach_name(n["konten"]), nach_name(n["gruppen"])
    hk = vk.get("_wbhalter")
    fremd = ((hk is not None and not konto_form(hk))
             or ("_wbhalter" in vg and not halter_gruppe_form(vg["_wbhalter"], hk))
             or ("_wbnutzer" in vg and not nutzer_gruppe_form(vg["_wbnutzer"], hk["gid"] if hk else None)))
    if fremd:
        return None if (f["rc"] == 24 and n == v) else "paket.konto_fremd"
    if f["rc"] != 0 or "_wbhalter" not in nk or any(g not in ng for g in EIGENE):
        return "paket.konto_fehlt"
    k = nk["_wbhalter"]
    if not konto_form(k) or not halter_gruppe_form(ng["_wbhalter"], k) or not nutzer_gruppe_form(ng["_wbnutzer"], k["gid"]):
        return "paket.konto_form"
    frei = [z for z in range(499, 399, -1) if z not in belegt(v)]
    if hk is None and (not frei or k["uid"] != frei[0]):
        return "paket.konto_form"
    if "_wbnutzer" not in vg:
        rest = [z for z in frei if z != k["uid"]]
        if not rest or ng["_wbnutzer"]["gid"] != rest[0]:
            return "paket.konto_form"
    m = ng["_wbnutzer"]["mitglieder"]
    if sorted(m) != sorted(set(f["personen"])) or len(m) != len(set(m)):
        return "paket.nutzergruppe_mitglieder"
    andere_v = {x: e for x, e in vk.items() if x != "_wbhalter"}
    andere_n = {x: e for x, e in nk.items() if x != "_wbhalter"}
    gruppen_v = {x: e for x, e in vg.items() if x not in EIGENE}
    gruppen_n = {x: e for x, e in ng.items() if x not in EIGENE}
    if andere_v != andere_n or gruppen_v != gruppen_n:
        return "paket.konto_verloren"
    return None


# ---------------------------------------------------------------- entfernen
def lieferumfang(p):
    return (p.startswith("/Library/Werkbank/") or re.fullmatch(r"/Library/LaunchDaemons/werkbank\.[^/]*\.plist", p) is not None
            or p == "/private/etc/paths.d/werkbank")


def ablage(p):
    return p == "/private/var/db/werkbank" or p.startswith("/private/var/db/werkbank/")


def entfernen(f):
    nachher = set(f["nachher"])
    if any(lieferumfang(p) for p in nachher):
        return "paket.entfernen_rest"
    if f["beleg_nachher"]:
        return "paket.entfernen_beleg"
    if f["art"] == "entfernen":
        if any(ablage(p) and p not in nachher for p in f["vorher"]):
            return "paket.entfernen_ablage_verloren"
        if not f["konto_nachher"]:
            return "paket.remove_konto_verloren"
        return None
    if any(ablage(p) for p in nachher):
        return "paket.entfernen_ablage_rest"
    if f["rest_der_uid"] and not f["konto_nachher"]:
        return "paket.konto_rest_geloescht"
    if not f["rest_der_uid"] and f["konto_nachher"]:
        return "paket.konto_bleibt"
    return None


def referenz(f):
    c = {"nutzlast": nutzlast, "paketinfo": paketinfo, "konto": konto, "entfernen": entfernen}[f["form"]](f)
    return {"gueltig": True} if c is None else {"gueltig": False, "code": c}


def main():
    fehler = []
    fd, ed = os.path.join(HIER, "faelle"), os.path.join(HIER, "erwartet")
    namen_f = {n[:-5] for n in os.listdir(fd) if n.endswith(".json")}
    namen_e = {n[:-5] for n in os.listdir(ed) if n.endswith(".json")}
    for n in sorted(namen_f ^ namen_e):
        fehler.append(f"{n}: ohne Gegenstueck")
    gesehen = set()
    for n in sorted(namen_f & namen_e):
        try:
            with open(os.path.join(fd, n + ".json"), encoding="utf-8") as h:
                f = streng(h.read())
            with open(os.path.join(ed, n + ".json"), encoding="utf-8") as h:
                e = streng(h.read())
        except ValueError as x:
            fehler.append(f"{n}: {x}")
            continue
        if f.get("form") not in FORMEN or not n.startswith("macos-" + f["form"] + "-"):
            fehler.append(f"{n}: Name oder Form falsch")
            continue
        if not f.get("beschreibung"):
            fehler.append(f"{n}: ohne beschreibung")
        r = referenz(f)
        if r != e:
            fehler.append(f"{n}: erwartet {e}, Referenz {r}")
        if "code" in e:
            if e["code"] not in CODES:
                fehler.append(f"{n}: unbekannter Code {e['code']}")
            gesehen.add(e["code"])
    with open(os.path.join(HIER, "README.md"), encoding="utf-8") as h:
        text = h.read()
    for c in sorted(CODES):
        if c not in gesehen:
            fehler.append(f"Code {c} in keinem Fall")
        if "`" + c + "`" not in text:
            fehler.append(f"Code {c} nicht in README.md")
    for x in fehler:
        print("FEHLER", x)
    print(f"{len(namen_f)} Faelle, {len(fehler)} Fehler, {len(gesehen)} Codes")
    return 1 if fehler else 0


if __name__ == "__main__":
    sys.exit(main())
