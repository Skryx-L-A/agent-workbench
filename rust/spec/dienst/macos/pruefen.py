#!/usr/bin/env python3
"""Prueft die Faelle des Dienst-Teils macOS (README.md) gegen die Referenz in dieser Datei.

Prueft: Paarung faelle/ und erwartet/, strenges JSON-Lesen, Form, das Ergebnis jedes Falls und die Deckung der Codes
(jeder Code steht in README.md und in mindestens einem Fall).
Aufruf: python3 -I rust/spec/dienst/macos/pruefen.py   (Exit 0 bei 0 Fehlern, sonst 1)
"""
import json
import os
import plistlib
import re
import sys

HIER = os.path.dirname(os.path.abspath(__file__))
CODES = {"dienst.plist_form", "dienst.plist_ort", "dienst.plist_rechte", "dienst.plist_schluessel", "dienst.plist_konto",
         "dienst.plist_programm", "dienst.plist_start", "dienst.ordner_fehlt", "dienst.ordner_rechte"}
FORMEN = {"plist", "ordner"}
TYPEN = {"Label": str, "UserName": str, "GroupName": str, "InitGroups": bool, "ProgramArguments": list, "RunAtLoad": bool,
         "KeepAlive": (bool, dict), "ThrottleInterval": int, "ExitTimeOut": int, "Umask": int, "ProcessType": str}
RX_DIENST = re.compile(r"werkbank\.dienst\.([1-9][0-9]*)")


def streng(text):
    def paare(p):
        d = {}
        for k, v in p:
            if k in d:
                raise ValueError("doppelter Schluessel " + k)
            d[k] = v
        return d
    return json.loads(text, object_pairs_hook=paare)


def typ_ok(wert, typ):
    if typ is int:
        return isinstance(wert, int) and not isinstance(wert, bool)
    return isinstance(wert, typ)


def plist(f):
    try:
        d = plistlib.loads(f["inhalt"].encode("utf-8"), fmt=plistlib.FMT_XML)
    except Exception:  # jede Lesefehlerart ist Stufe 1
        return "dienst.plist_form"
    if not isinstance(d, dict) or "Label" not in d:
        return "dienst.plist_form"
    for k, t in TYPEN.items():
        if k in d and not typ_ok(d[k], t):
            return "dienst.plist_form"
    if "ProgramArguments" in d and not all(isinstance(a, str) for a in d["ProgramArguments"]):
        return "dienst.plist_form"
    label = d["Label"]
    m = RX_DIENST.fullmatch(label)
    halter = label == "werkbank.halter"
    if not halter and (m is None or int(m.group(1)) < 501):
        return "dienst.plist_ort"
    if f["pfad"] != "/Library/LaunchDaemons/" + label + ".plist":
        return "dienst.plist_ort"
    if f["typ"] != "datei" or f["uid"] != 0 or f["gid"] != 0 or f["modus"] != "0644":
        return "dienst.plist_rechte"
    if set(d) - set(TYPEN):
        return "dienst.plist_schluessel"
    if halter:
        if d.get("UserName") != "_wbhalter" or d.get("GroupName") != "_wbhalter" or d.get("InitGroups") is not False:
            return "dienst.plist_konto"
        if d.get("ProgramArguments") != ["/Library/Werkbank/lib/werkbank-halter"]:
            return "dienst.plist_programm"
        start = {"ExitTimeOut": 10, "ProcessType": "Standard"}
    else:
        uid = int(m.group(1))
        name = d.get("UserName")
        if f["konten"].get(name) != uid or "GroupName" in d or d.get("InitGroups", True) is not True:
            return "dienst.plist_konto"
        if d.get("ProgramArguments") != ["/Library/Werkbank/lib/wb-dienst", f"/Library/Werkbank/etc/dienst-{uid}.json"]:
            return "dienst.plist_programm"
        start = {"ExitTimeOut": 15, "ProcessType": "Interactive"}
    start.update({"RunAtLoad": True, "KeepAlive": True, "ThrottleInterval": 5, "Umask": 63})
    for k, v in start.items():
        if k not in d or d[k] != v or type(d[k]) is not type(v):
            return "dienst.plist_start"
    return None


def ordner(f):
    h, n = f["halter_uid"], f["nutzer_gid"]
    soll = {
        "/Library/Werkbank/etc": ("ordner", 0, 0, "0755"),
        "/Library/Werkbank/etc/halter.json": ("datei", 0, 0, "0644"),
        "/private/var/db/werkbank": ("ordner", 0, 0, "0755"),
        "/private/var/db/werkbank/halter": ("ordner", h, h, "0700"),
        "/private/var/db/werkbank/halter-socket": ("ordner", h, n, "0750"),
        "/private/var/db/werkbank/dienst": ("ordner", 0, 0, "0755"),
    }
    for k in f["konten"].values():
        soll[f"/Library/Werkbank/etc/dienst-{k['uid']}.json"] = ("datei", 0, 0, "0644")
        soll[f"/private/var/db/werkbank/dienst/{k['uid']}"] = ("ordner", k["uid"], k["gid"], "0700")
    ein = f["eintraege"]
    if any(p not in ein for p in soll):
        return "dienst.ordner_fehlt"
    for p, (typ, uid, gid, modus) in soll.items():
        x = ein[p]
        if (x["typ"], x["uid"], x["gid"], x["modus"]) != (typ, uid, gid, modus):
            return "dienst.ordner_rechte"
    return None


def referenz(f):
    c = {"plist": plist, "ordner": ordner}[f["form"]](f)
    return {"gueltig": True} if c is None else {"gueltig": False, "code": c}


def main():
    fehler = []
    fd, ed = os.path.join(HIER, "faelle"), os.path.join(HIER, "erwartet")
    namen_f = {x[:-5] for x in os.listdir(fd) if x.endswith(".json")}
    namen_e = {x[:-5] for x in os.listdir(ed) if x.endswith(".json")}
    for x in sorted(namen_f ^ namen_e):
        fehler.append(f"{x}: ohne Gegenstueck")
    gesehen = set()
    for x in sorted(namen_f & namen_e):
        try:
            with open(os.path.join(fd, x + ".json"), encoding="utf-8") as h:
                f = streng(h.read())
            with open(os.path.join(ed, x + ".json"), encoding="utf-8") as h:
                e = streng(h.read())
        except ValueError as fehl:
            fehler.append(f"{x}: {fehl}")
            continue
        if f.get("form") not in FORMEN or not x.startswith("macos-" + f["form"] + "-"):
            fehler.append(f"{x}: Name oder Form falsch")
            continue
        if not f.get("beschreibung"):
            fehler.append(f"{x}: ohne beschreibung")
        r = referenz(f)
        if r != e:
            fehler.append(f"{x}: erwartet {e}, Referenz {r}")
        if "code" in e:
            if e["code"] not in CODES:
                fehler.append(f"{x}: unbekannter Code {e['code']}")
            gesehen.add(e["code"])
    with open(os.path.join(HIER, "README.md"), encoding="utf-8") as h:
        text = h.read()
    for c in sorted(CODES):
        if c not in gesehen:
            fehler.append(f"Code {c} in keinem Fall")
        if "`" + c + "`" not in text:
            fehler.append(f"Code {c} nicht in README.md")
    for y in fehler:
        print("FEHLER", y)
    print(f"{len(namen_f)} Faelle, {len(fehler)} Fehler, {len(gesehen)} Codes")
    return 1 if fehler else 0


if __name__ == "__main__":
    sys.exit(main())
