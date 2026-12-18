"""Referenz des Vertrags `uebergang` (README.md) für die Formen klassendatei, ist-stand, rechnen und pruefen.

Nur Standardbibliothek. Reine Funktionen ohne Datei, Uhr, Zufall und Umgebung. Der Fallbauer (bau-faelle.py) schreibt mit
ihr die Erwartungen, die Prüfung (pruefen.py) rechnet jede Erwartung mit ihr nach. Die Formen aufruf und ablauf brauchen das
gebaute Programm; für sie rechnet diese Datei nichts.
"""
import hashlib
import json
import re

SCHLUESSEL = re.compile(r"^[a-z0-9][a-z0-9._-]{0,63}$")
ALTKLASSEN = ("PUBLIC", "INTERNAL", "CONFIDENTIAL", "CUSTOMER")
GESPERRT = ("90-secrets", ".git", ".obsidian", "_meta")
STEUER = re.compile(r"[\x00-\x1f\x7f-\x9f]")
BLOCKIERT = {"niedriger-als-heute"}


class Ungueltig(Exception):
    """Eine Eingabe hat gültiges JSON, aber unzulässigen Inhalt; die Nachricht ist der Grund."""


class Unlesbar(Exception):
    """Eine Eingabe hat nicht die Form (Exit 3)."""


# ---- Kanonische Form (RFC 8785 für Text, ganze Zahlen, Wahrheitswerte, null, Listen, Objekte) --------------------------
def kanonisch(obj):
    if isinstance(obj, dict):
        teile = sorted(obj.items(), key=lambda kv: kv[0].encode("utf-16-be"))
        return "{" + ",".join(json.dumps(k, ensure_ascii=False) + ":" + kanonisch(v) for k, v in teile) + "}"
    if isinstance(obj, list):
        return "[" + ",".join(kanonisch(v) for v in obj) + "]"
    if isinstance(obj, float):
        raise ValueError("keine Bruchzahl in den Dateien des Vertrags")
    return json.dumps(obj, ensure_ascii=False)


def datei_bytes(obj):
    return (kanonisch(obj) + "\n").encode("utf-8")


def sha256(roh):
    return hashlib.sha256(roh).hexdigest()


# ---- Vorgabe (nur die Teile, die der Übergang liest; die volle Prüfung ist Vertrag 3) ---------------------------------
def vorgabe_lesen(v):
    if not isinstance(v, dict) or not isinstance(v.get("klassen"), list) or not v["klassen"]:
        raise Unlesbar("vorgabe")
    klassen = v["klassen"]
    if any(not isinstance(k, str) or not SCHLUESSEL.match(k) for k in klassen) or len(set(klassen)) != len(klassen):
        raise Unlesbar("vorgabe")
    stufe = v.get("vorgabestufe", klassen[-1])
    if stufe not in klassen:
        raise Unlesbar("vorgabe")
    kunden = {k["schluessel"] for k in v.get("kunden", []) if isinstance(k, dict) and isinstance(k.get("schluessel"), str)}
    return {"klassen": klassen, "stufe": stufe, "kunden": kunden}


def rang(vg, klasse):
    return vg["klassen"].index(klasse)


def hoechste(vg):
    return vg["klassen"][-1]


# ---- Pfade ---------------------------------------------------------------------------------------------------------
def pfad_form(p):
    if not isinstance(p, str) or p == "" or p.startswith("/") or p.endswith("/") or STEUER.search(p) or "\\" in p:
        return False
    return all(t not in ("", ".", "..") for t in p.split("/"))


def pfad_gesperrt(p):
    return any(t.casefold() in GESPERRT or t.startswith(".") for t in p.split("/"))


def ordner_von(rel):
    return rel.rsplit("/", 1)[0] if "/" in rel else ""


def deckt(eintrag, ordner):
    return ordner == eintrag or ordner.startswith(eintrag + "/")


def naechster(eintraege, ordner):
    treffer = [k for k in eintraege if deckt(k, ordner)]
    return max(treffer, key=lambda k: k.count("/")) if treffer else None


# ---- Klassendatei der Admins -----------------------------------------------------------------------------------------
OBEN = {"fassung", "altklassen", "altkunden", "vorgabe", "ordner"}
EINTRAG = {"klasse", "kunden", "senken"}


def klassendatei_pruefen(kd, vg):
    """Gibt die gelesene Klassendatei zurück oder wirft Ungueltig(<grund>); die Gründe in der Reihenfolge des README."""
    if not isinstance(kd, dict):
        raise Unlesbar("klassendatei")
    if set(kd) - OBEN or not {"fassung", "altklassen", "ordner"} <= set(kd):
        raise Ungueltig("form")
    if not isinstance(kd["altklassen"], dict) or not isinstance(kd["ordner"], dict) \
            or not isinstance(kd.get("altkunden", {}), dict) or not isinstance(kd.get("vorgabe", ""), str):
        raise Ungueltig("form")
    if any(not isinstance(e, dict) or set(e) - EINTRAG or "klasse" not in e or not isinstance(e["klasse"], str)
           or not isinstance(e.get("kunden", []), list) or any(not isinstance(x, str) for x in e.get("kunden", []))
           or not isinstance(e.get("senken", False), bool) for e in kd["ordner"].values()):
        raise Ungueltig("form")
    if any(not isinstance(x, str) for x in list(kd["altklassen"].values()) + list(kd.get("altkunden", {}).values())):
        raise Ungueltig("form")
    if not isinstance(kd["fassung"], int) or isinstance(kd["fassung"], bool) or kd["fassung"] != 1:
        raise Ungueltig("fassung")
    alt = kd["altklassen"]
    if set(alt) != set(ALTKLASSEN):
        raise Ungueltig("altklassen-unvollstaendig")
    klassen = list(alt.values()) + [e["klasse"] for e in kd["ordner"].values()] + ([kd["vorgabe"]] if "vorgabe" in kd else [])
    if any(k not in vg["klassen"] for k in klassen):
        raise Ungueltig("klasse-unbekannt")
    raenge = [rang(vg, alt[a]) for a in ALTKLASSEN]
    if raenge != sorted(raenge):
        raise Ungueltig("altklassen-reihenfolge")
    if alt["CUSTOMER"] != hoechste(vg):
        raise Ungueltig("altklassen-kunde")
    for p in kd["ordner"]:
        if not pfad_form(p):
            raise Ungueltig("pfad-form")
    for p in kd["ordner"]:
        if pfad_gesperrt(p):
            raise Ungueltig("pfad-gesperrt")
    kunden = [x for e in kd["ordner"].values() for x in e.get("kunden", [])] + list(kd.get("altkunden", {}).values())
    if any(x not in vg["kunden"] for x in kunden) or any(k == "" for k in kd.get("altkunden", {})):
        raise Ungueltig("kunde-unbekannt")
    return {"roh": kd, "alt": alt, "altkunden": kd.get("altkunden", {}), "vorgabe": kd.get("vorgabe", vg["stufe"]),
            "ordner": {p: {"klasse": e["klasse"], "kunden": sorted(set(e.get("kunden", []))), "senken": e.get("senken", False)}
                       for p, e in kd["ordner"].items()}}


# ---- Ist-Stand aus dem alten Stack -------------------------------------------------------------------------------------
def altklasse(vg, alt, wert):
    """Klassenname des alten Stacks zur neuen Klasse; unbekannt heißt die höchste (wie CUSTOMER im alten Tor)."""
    if isinstance(wert, str) and wert.strip().upper() in ALTKLASSEN:
        return alt[wert.strip().upper()]
    return hoechste(vg)


def ist_lesen(ist, vg, kd):
    if not isinstance(ist, dict) or set(ist) != {"folders", "folder_default"}:
        raise Unlesbar("ist-stand")

    def eintrag(e):
        if not isinstance(e, dict) or not isinstance(e.get("class"), str) or set(e) - {"class", "customers"} \
                or not isinstance(e.get("customers", []), list) or any(not isinstance(x, str) for x in e.get("customers", [])):
            raise Unlesbar("ist-stand")
        kunden = sorted({kd["altkunden"].get(x, x) for x in e.get("customers", [])})
        return {"klasse": altklasse(vg, kd["alt"], e["class"]), "kunden": kunden}

    if not isinstance(ist["folders"], dict):
        raise Unlesbar("ist-stand")
    return {"ordner": {p: eintrag(e) for p, e in ist["folders"].items()}, "vorgabe": eintrag(ist["folder_default"])}


# ---- Kopf einer Notiz -------------------------------------------------------------------------------------------------
def kopf_lesen(kopf, vg, alt, altkunden, rel, befunde):
    """Klasse aus dem Kopf (oder None) und die Kunden aus dem Kopf."""
    if kopf == "unlesbar":
        befunde.append({"art": "kopf-unlesbar", "rel": rel})
        return hoechste(vg), []
    if kopf is None:
        return None, []
    klasse = None
    if "datenklasse" in kopf:
        w = kopf["datenklasse"]
        if isinstance(w, str) and w.strip().upper() in ALTKLASSEN:
            klasse = alt[w.strip().upper()]
        elif isinstance(w, str) and w.strip() in vg["klassen"]:
            klasse = w.strip()
        else:
            klasse = hoechste(vg)
            befunde.append({"art": "kopf-unbekannt", "rel": rel})
    roh = []
    if "kunde" in kopf:
        w = kopf["kunde"]
        if isinstance(w, str):
            roh = [] if w.strip() == "-" else [t.strip() for t in w.split(",") if t.strip()]
        elif isinstance(w, list):
            roh = [t.strip() if isinstance(t, str) else str(t) for t in w]
    kunden = set()
    for t in roh:
        neu = altkunden.get(t, t)
        if neu not in vg["kunden"]:
            befunde.append({"art": "kunde-unbekannt", "rel": rel})
        kunden.add(neu)
    return klasse, sorted(kunden)


# ---- Rechnung des Übergangs -----------------------------------------------------------------------------------------
def ordner_klasse(vg, regeln, vorgabe, ordner):
    """Klasse, Kunden und Eintrag eines Ordners nach dem nächsten Eintrag (U2)."""
    n = naechster(regeln, ordner)
    if n is None:
        return vorgabe, [], None
    return regeln[n]["klasse"], regeln[n]["kunden"], n


def rechnen(vg, kd, ist, einheiten):
    befunde = []
    ordner_mit = sorted({ordner_von(e["rel"]) for e in einheiten}, key=lambda o: (o.count("/") if o else -1, o))
    ergebnis = {}
    for o in ordner_mit:
        z, zk, n = ordner_klasse(vg, kd["ordner"], kd["vorgabe"], o)
        herkunft = "zuordnung" if n is not None else "vorgabe"
        klasse, kunden, alt = z, list(zk), None
        if ist is not None:
            i = ist["ordner"].get(o, ist["vorgabe"])
            alt = i["klasse"]
            senken = n is not None and kd["ordner"][n]["senken"]
            if not senken:
                if rang(vg, i["klasse"]) > rang(vg, z):
                    if n is not None:
                        befunde.append({"art": "niedriger-als-heute", "rel": o})
                    klasse, herkunft = i["klasse"], "ist-stand"
                if set(i["kunden"]) - set(kunden):
                    kunden, herkunft = sorted(set(kunden) | set(i["kunden"])), "ist-stand"
        if n is None:
            befunde.append({"art": "ohne-eintrag", "rel": o})
        ergebnis[o] = {"rel": o, "klasse": klasse, "kunden": kunden, "herkunft": herkunft, "ist": alt}
    # Regeldatei: alle Einträge der Klassendatei, dann die nötigen Zusatzeinträge (U5).
    regeln = {}
    for p, e in kd["ordner"].items():
        r = {"klasse": e["klasse"], "kunden": e["kunden"], "herkunft": "zuordnung"}
        if p in ergebnis:
            r = {"klasse": ergebnis[p]["klasse"], "kunden": ergebnis[p]["kunden"], "herkunft": "zuordnung"}
        if e["senken"]:
            r["senken"] = True
        regeln[p] = r
    for o in ordner_mit:
        k, kk, _ = ordner_klasse(vg, regeln, kd["vorgabe"], o)
        if (k, kk) != (ergebnis[o]["klasse"], ergebnis[o]["kunden"]):
            r = {"klasse": ergebnis[o]["klasse"], "kunden": ergebnis[o]["kunden"], "herkunft": "ist-stand"}
            n = naechster(kd["ordner"], o)
            if n is not None and kd["ordner"][n]["senken"]:
                r["senken"] = True
            regeln[o] = r
    for o in ordner_mit:
        n = naechster(regeln, o)
        ergebnis[o]["herkunft"] = regeln[n]["herkunft"] if n is not None else "vorgabe"
    regeldatei = {"fassung": 1, "klassen_sha256": sha256(datei_bytes(kd["roh"])), "vorgabe": kd["vorgabe"],
                  "altklassen": kd["alt"], "altkunden": kd["altkunden"], "ordner": regeln}
    stand = []
    for e in sorted(einheiten, key=lambda e: e["rel"].encode("utf-8")):
        stand.append(einheit_stempel(vg, regeldatei, e, befunde))
    befunde.sort(key=lambda b: (b["rel"].encode("utf-8"), b["art"]))
    dedup = []
    for b in befunde:
        if b not in dedup:
            dedup.append(b)
    rb = datei_bytes(regeldatei)
    klassenstand = {"fassung": 1, "regeln_sha256": sha256(rb), "einheiten": stand}
    return {"blockiert": any(b["art"] in BLOCKIERT for b in dedup),
            "ordner": [ergebnis[o] for o in sorted(ergebnis, key=lambda o: o.encode("utf-8"))],
            "befunde": dedup, "regeldatei": regeldatei, "regeln_sha256": sha256(rb),
            "klassenstand": klassenstand, "stand_sha256": sha256(datei_bytes(klassenstand))}


def einheit_stempel(vg, regeldatei, e, befunde):
    """Der Stempel einer Einheit aus Regeldatei und Kopf (U3, U4); dieselbe Rechnung nutzt der Prüfbefehl."""
    regeln = {p: r for p, r in regeldatei["ordner"].items()}
    geerbt, okunden, n = ordner_klasse(vg, regeln, regeldatei["vorgabe"], ordner_von(e["rel"]))
    herkunft = regeln[n]["herkunft"] if n is not None else "vorgabe"
    k, kkunden = kopf_lesen(e.get("kopf"), vg, regeldatei["altklassen"], regeldatei["altkunden"], e["rel"], befunde)
    klasse = None
    if k is not None and rang(vg, k) > rang(vg, geerbt):
        klasse = k
    elif k is not None and rang(vg, k) < rang(vg, geerbt):
        befunde.append({"art": "kopf-niedriger", "rel": e["rel"]})
    return {"rel": e["rel"], "sha256": e["sha256"], "geerbt": geerbt, "klasse": klasse,
            "kunden": sorted(set(okunden) | set(kkunden)), "herkunft": herkunft}


# ---- Prüfbefehl (A55) -------------------------------------------------------------------------------------------------
def unter_ist_berechnen(vg, regeldatei, jetzt, ist_roh):
    """Ordner mit Einheiten, deren Klasse heute unter dem Ist-Stand liegt oder denen ein Kunde des Ist-Stands fehlt, ohne senken."""
    ist = ist_lesen(ist_roh, vg, {"alt": regeldatei["altklassen"], "altkunden": regeldatei["altkunden"]})
    regeln = regeldatei["ordner"]
    treffer = []
    for o in sorted({ordner_von(e["rel"]) for e in jetzt}, key=lambda o: o.encode("utf-8")):
        n = naechster(regeln, o)
        klasse, kunden = (regeln[n]["klasse"], regeln[n]["kunden"]) if n is not None else (regeldatei["vorgabe"], [])
        i = ist["ordner"].get(o, ist["vorgabe"])
        senken = n is not None and regeln[n].get("senken", False)
        if not senken and (rang(vg, i["klasse"]) > rang(vg, klasse) or set(i["kunden"]) - set(kunden)):
            treffer.append(o)
    return treffer


def pruefen(vg, alt, jetzt, regeldatei, klassenstand, ist=None):
    """alt: Einheiten laut Journal {rel: sha256}; jetzt: Einheiten heute [{rel, sha256, kopf}]; ist: Export des alten Stacks oder None."""
    v = {e["rel"]: e for e in jetzt}
    s = {e["rel"]: e for e in klassenstand["einheiten"]}
    fehlend = sorted({r for r in alt if r not in v or r not in s}, key=str.encode)
    zusaetzlich = sorted({r for r in list(v) + list(s) if r not in alt}, key=str.encode)
    geaendert = sorted({r for r in alt if r in v and v[r]["sha256"] != alt[r]}, key=str.encode)
    abweichend = []
    for r in sorted(set(v) & set(s), key=str.encode):
        soll = einheit_stempel(vg, regeldatei, v[r], [])
        ist_stempel = s[r]
        if ist_stempel["sha256"] != alt.get(r, ist_stempel["sha256"]) or \
                any(ist_stempel[f] != soll[f] for f in ("geerbt", "klasse", "kunden", "herkunft")):
            abweichend.append(r)
    stand_passt = klassenstand["regeln_sha256"] == sha256(datei_bytes(regeldatei))
    unter_ist = unter_ist_berechnen(vg, regeldatei, jetzt, ist) if ist is not None else []
    ok = stand_passt and not (fehlend or zusaetzlich or geaendert or abweichend or unter_ist)
    return {"ok": ok, "stand_passt": stand_passt, "fehlend": fehlend, "zusaetzlich": zusaetzlich,
            "geaendert": geaendert, "klasse_abweichend": abweichend, "unter_ist": unter_ist}
