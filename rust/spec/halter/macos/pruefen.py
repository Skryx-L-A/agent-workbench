#!/usr/bin/env python3
"""Prueft die Faelle des Halter-Teils macOS Schritt II (README.md, Abschnitt 8) gegen die Referenz in dieser Datei.

Prueft: Paarung faelle/ und erwartet/, strenges JSON-Lesen (doppelter Schluessel ist ein Fehler), Form, das Ergebnis jedes
Falls und die Deckung der Codes (jeder Code steht in README.md und in mindestens einem Fall).
Aufruf: python3 -I rust/spec/halter/macos/pruefen.py   (Exit 0 bei 0 Fehlern, sonst 1)
"""
import json
import os
import re
import sys

HIER = os.path.dirname(os.path.abspath(__file__))
B = "/private/var/db/werkbank"
CODES = {"halter.konto", "halter.ablage_rechte", "halter.pipe_belegt", "halter.peer"}
FORMEN = {"start", "ablage", "socket", "peer"}
ADMIN, WHEEL = 80, 0
SOCKET_MAX = 103


def streng(text):
    def paare(p):
        d = {}
        for k, v in p:
            if k in d:
                raise ValueError("doppelter Schluessel " + k)
            d[k] = v
        return d
    return json.loads(text, object_pairs_hook=paare)


def modus(e):
    return int(e["modus"], 8)


# ---------------------------------------------------------------- start (Schritt 0a)
def ein_wert(konto, schluessel):
    w = konto.get(schluessel)
    if not isinstance(w, list) or len(w) != 1:
        return None
    return w[0]


def start(f):
    k = f["konto"]
    if k is None:
        return "halter.konto"
    if k.get("RecordName") != ["_wbhalter"]:
        return "halter.konto"
    uid_text = ein_wert(k, "UniqueID")
    if uid_text is None or not re.fullmatch(r"[1-9][0-9]*", uid_text):
        return "halter.konto"
    uid = int(uid_text)
    if not 400 <= uid <= 499:
        return "halter.konto"
    if ein_wert(k, "PrimaryGroupID") != uid_text:
        return "halter.konto"
    if ein_wert(k, "NFSHomeDirectory") != "/var/empty" or ein_wert(k, "UserShell") != "/usr/bin/false":
        return "halter.konto"
    if ein_wert(k, "IsHidden") != "1" or ein_wert(k, "Password") != "*":
        return "halter.konto"
    if "ShadowHashData" in k or "AuthenticationAuthority" in k:
        return "halter.konto"
    if uid in f["andere_uids"] or uid in f["konten"]:
        return "halter.konto"
    gruppen = f["gruppen"]
    eigene = gruppen.get("_wbhalter")
    if eigene is None or eigene["gid"] != uid or eigene["mitglieder"]:
        return "halter.konto"
    if any("_wbhalter" in g["mitglieder"] for g in gruppen.values()):
        return "halter.konto"
    p = f["prozess"]
    if p["euid"] != uid or p["ruid"] != uid or p["egid"] != uid:
        return "halter.konto"
    verboten = {ADMIN, WHEEL}
    if "_wbnutzer" in gruppen:
        verboten.add(gruppen["_wbnutzer"]["gid"])
    if any(g in verboten for g in p["gruppen"]):
        return "halter.konto"
    return None


# ---------------------------------------------------------------- ablage (Schritt 3)
def ordner_root(e):
    return e is not None and e["typ"] == "ordner" and e["uid"] == 0 and modus(e) & 0o022 == 0


def eigen(e, h, typ, m):
    return e is not None and e["typ"] == typ and e["uid"] == h and modus(e) == m


def ablage(f):
    ein = f["eintraege"]
    h = f["halter_uid"]
    if not ordner_root(ein.get("/private/var/db")) or not ordner_root(ein.get(B)):
        return "halter.ablage_rechte"
    wurzel = B + "/halter"
    if not eigen(ein.get(wurzel), h, "ordner", 0o700):
        return "halter.ablage_rechte"
    for pfad, e in sorted(ein.items()):
        if not pfad.startswith(wurzel + "/"):
            continue
        teile = pfad[len(wurzel) + 1:].split("/")
        if teile == ["geheim"] or teile == ["protokoll"]:
            if not eigen(e, h, "ordner", 0o700):
                return "halter.ablage_rechte"
        elif teile[0] == "protokoll":
            continue  # Inhalt der Kette regelt Abschnitt 2.1 des Halter-Vertrags
        elif teile[0] == "geheim" and len(teile) == 2:
            if not re.fullmatch(r"[1-9][0-9]*", teile[1]) or not eigen(e, h, "ordner", 0o700):
                return "halter.ablage_rechte"
        elif teile[0] == "geheim" and len(teile) == 3:
            if teile[2].startswith("."):
                continue
            if not eigen(e, h, "datei", 0o600):
                return "halter.ablage_rechte"
        else:
            return "halter.ablage_rechte"
    return None


# ---------------------------------------------------------------- socket (Schritt 4)
def socket(f):
    if len(f["pfad"].encode("utf-8")) > SOCKET_MAX:
        return "halter.pipe_belegt", "nichts_veraendert"
    o = f["ordner"]
    if not (o["typ"] == "ordner" and o["uid"] == f["halter_uid"] and o["gid"] == f["nutzer_gid"]
            and modus(o) == 0o750):
        return "halter.pipe_belegt", "nichts_veraendert"
    aktion = "angelegt"
    if f["vorher"] == "toter_socket":
        aktion = "toten_entfernt_und_angelegt"
    elif f["vorher"] != "nichts":
        return "halter.pipe_belegt", "nichts_veraendert"
    s = f["nach_bind"]
    if not (s["typ"] == "socket" and s["uid"] == f["halter_uid"] and s["gid"] == f["nutzer_gid"]
            and modus(s) == 0o660):
        return "halter.pipe_belegt", "neuen_entfernt"
    return None, aktion


# ---------------------------------------------------------------- peer
def peer(f):
    if f["sandbox"] or f["uid"] in (0, f["halter_uid"]) or f["uid"] not in f["konten"]:
        return "halter.peer"
    return None


def referenz(f):
    form = f["form"]
    if form == "socket":
        code, aktion = socket(f)
        e = {"gueltig": code is None, "aktion": aktion}
    else:
        code = {"start": start, "ablage": ablage, "peer": peer}[form](f)
        e = {"gueltig": code is None}
    if code is not None:
        e["code"] = code
    return e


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
        if not n.startswith("macos-" + f.get("form", "") + "-") or f.get("form") not in FORMEN:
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
