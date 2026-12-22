"""Referenzmodell des Vertrags Freigabe-Anker (Fassung 1, Entwurf).

Das Modell rechnet aus einem Fall (Ausgangslage und Handlung) die Antwort der Programme des Ankers nach den
Prüfreihenfolgen im README: Anker-Dienst (Vorgänge am Endpunkt), Start des Anker-Dienstes, Ausroller, Client
`werkbank-freigabe` und Prüfbefehl `werkbank-anker pruefen`. Es ist kein Bau. Signaturen und Nachweise sind
symbolisch (Abschnitt 11 des README); echte Ed25519- und WebAuthn-Vektoren kommen mit dem Bau.

`MUTANT` nennt einen Mutanten aus dem Katalog (README, Abschnitt 12). `pruefen.py` setzt ihn und erwartet, dass
mindestens ein genannter Fall dadurch ein anderes Ergebnis bekommt.
"""
import copy
import hashlib
import json
import re

MUTANT = None

ROOT_KONTEN = ("system", "admin")
INSTALLER = {
    "linux": "/usr/bin/dpkg",
    "macos": "/usr/sbin/installer",
    "windows": "%SystemRoot%\\System32\\msiexec.exe",
}
NACHPRUEFUNG = {
    "linux": "/usr/bin/werkbank-pruefen",
    "macos": "/Library/Werkbank/bin/werkbank-pruefen",
    "windows": "<Installationsordner>\\bin\\werkbank-pruefen.exe",
}
UMGEBUNG = {
    "linux": {"LANG": "C.UTF-8", "PATH": "/usr/sbin:/usr/bin:/sbin:/bin"},
    "macos": {"LANG": "C", "PATH": "/usr/bin:/bin:/usr/sbin:/sbin"},
    "windows": {"SystemRoot": "<aus der Registry>"},
}
OPS = ("kern.stand", "nachweis.anfordern", "kern.bestaetigen", "kern.zurueck", "kern.abbrechen", "freigabe.erteilen", "freigabe.pruefen")
FORM = {
    "kern.stand": (set(), set()),
    "nachweis.anfordern": ({"art", "bezug"}, set()),
    "kern.bestaetigen": ({"paket", "bauschein", "begruendung"}, {"nachweis", "nonce"}),
    "kern.zurueck": ({"ziel_paket_sha256", "begruendung"}, {"nachweis", "nonce"}),
    "kern.abbrechen": ({"kennung"}, {"nachweis", "nonce"}),
    "freigabe.erteilen": ({"art", "digest", "frist_ms"}, {"nachweis", "nonce"}),
    "freigabe.pruefen": ({"art", "digest"}, set()),
}
BAUSCHEIN_FELDER = {"art", "fassung", "kid", "quelle", "zweig", "plattform", "kern_fassung", "paket_sha256",
                    "anker_teile_sha256"}
SCHEIN_FELDER = {"art", "fassung", "kid", "kennung", "aktion", "paket_sha256", "kern_fassung", "ab_ms", "bis_ms",
                 "bauschein"}
VON = "von_paket_sha256"
STAMM_FELDER = {"fassung", "plattform", "hauptzweig", "anker_konto", "orchestrator_konto", "orchestrator_bestaetigt",
                "orchestrator_arten", "freigabe_arten", "schluessel", "geraete", "gesperrt", "wartefrist_ms",
                "schein_frist_ms", "rp_id", "origin"}
NACHWEIS_ARTEN = ("kern.bestaetigen", "kern.zurueck", "kern.abbrechen", "freigabe.erteilen")
SICHTBAR_MS = 1000
MAX_ALTER_MS = 60000
ZEILE_GRENZE = 65536
SCHEIN_GRENZE = 65536
GROESSTE_ZAHL = 2 ** 53 - 1
MAX_OFFENE_NONCES = 16
PAKET_NAME = re.compile(r"^[A-Za-z0-9._-]{1,128}$")


def kanon(wert):
    return json.dumps(wert, sort_keys=True, separators=(",", ":"), ensure_ascii=False).encode("utf-8")


def sha(wert):
    if isinstance(wert, str):
        return hashlib.sha256(wert.encode("utf-8")).hexdigest()
    return hashlib.sha256(kanon(wert)).hexdigest()


def ist_hex64(x):
    return isinstance(x, str) and len(x) == 64 and all(c in "0123456789abcdef" for c in x)


class Ablehnung(Exception):
    def __init__(self, code, exit_code=None):
        super().__init__(code)
        self.code = code
        self.exit_code = exit_code


# ---------------------------------------------------------------- gemeinsame Prüfungen


def stamm_von(lage):
    """Der Ankerstamm. Er kommt nur vom festen Ort der Installation, nie aus dem Heim (README 3.1)."""
    if MUTANT == "M-A26" and lage.get("heim", {}).get("stamm") is not None:
        return lage["heim"]["stamm"]
    return lage["stamm"]


def rechte_root_eigen(r):
    """Regel R-ROOT (README 3.2): Besitzer root, SYSTEM oder Administratoren, nur diese schreiben, kein Verweis,
    jeder Vorfahr ebenso."""
    besitzer_ok = r.get("besitzer") in ROOT_KONTEN or (MUTANT == "M-A11" and r.get("besitzer") == "person")
    schreib_ok = all(k in ROOT_KONTEN or (MUTANT == "M-A11" and k == "person") for k in r.get("schreibbar", []))
    vorfahren_ok = r.get("vorfahren", "ok") == "ok" or MUTANT == "M-A10"
    return besitzer_ok and schreib_ok and not r.get("verweis", False) and vorfahren_ok


def rechte_dienst_eigen(r, konto):
    """Regel R-DIENST (README 3.2): Besitzer das Dienstkonto, nur es liest und schreibt, kein Verweis."""
    if MUTANT == "M-A12":
        return True
    return (r.get("besitzer") == konto and all(k == konto for k in r.get("lesbar", []))
            and all(k == konto for k in r.get("schreibbar", [])) and not r.get("verweis", False)
            and r.get("vorfahren", "ok") == "ok")


def rechte_dienst_schreibt(r, konto):
    """Regel der Kette (README 3.2): Besitzer das Dienstkonto, nur es schreibt, kein Verweis; lesen darf jeder."""
    return (r.get("besitzer") == konto and all(k == konto for k in r.get("schreibbar", []))
            and not r.get("verweis", False) and r.get("vorfahren", "ok") == "ok")


MODI = {"dienst": ({"0700"}, {"0600"}), "kette": ({"0700", "0755"}, {"0600", "0644"})}


def ablage_ok(r, konto, regel, plattform):
    """Ein Ordner des Dienstes und alles darunter (README 3.2 und 8.2, Schritt 5). Unter Linux und macOS zählen die
    Modi; unter Windows nur die gemessenen Konten. Die Vorfahren eines Eintrags sind der Ordner selbst."""
    pruefe = rechte_dienst_eigen if regel == "dienst" else rechte_dienst_schreibt
    ordner_modi, datei_modi = MODI[regel]
    unix = plattform != "windows"
    if not pruefe(r, konto) or (unix and r.get("modus") not in ordner_modi):
        return False
    for d in r.get("dateien", []):
        if not pruefe(dict(d, vorfahren="ok"), konto):
            return False
        if unix and d.get("modus") not in (ordner_modi if d.get("ordner") else datei_modi):
            return False
    return True


def zahl_sicher(wert):
    if isinstance(wert, bool):
        return True
    if isinstance(wert, int):
        return abs(wert) <= GROESSTE_ZAHL
    if isinstance(wert, dict):
        return all(zahl_sicher(v) for v in wert.values())
    if isinstance(wert, list):
        return all(zahl_sicher(v) for v in wert)
    return True


def stamm_gueltig(stamm):
    if not isinstance(stamm, dict) or set(stamm) != STAMM_FELDER or not zahl_sicher(stamm):
        return False
    if stamm["fassung"] != 1 or stamm["plattform"] not in INSTALLER:
        return False
    if not stamm["rp_id"] or not stamm["origin"]:
        return False
    if not set(stamm["orchestrator_arten"]) <= set(stamm["freigabe_arten"]):
        return False
    # symbolisch ist der Name der Schlüssel selbst: jeder Schlüssel an genau einer Stelle, keine leere Kennung
    namen = list(stamm["schluessel"]["bau"]) + list(stamm["schluessel"]["anker"]) + list(stamm["geraete"])
    if MUTANT != "M-A44" and len(namen) != len(set(namen)):
        return False
    if any(n == "" for n in namen):
        return False
    if stamm["anker_konto"] in ROOT_KONTEN + ("person",) or stamm["orchestrator_konto"] in ROOT_KONTEN + ("person",):
        return False
    if stamm["anker_konto"] == stamm["orchestrator_konto"]:
        return False
    return True


def signatur_gilt(obj, kids):
    """Symbolische Signatur (README 11.2): gültig, wenn der Schlüssel `kid` sie gesetzt hat (`von`), `kid` in der
    erlaubten Liste steht und `ueber` die sha256 der kanonischen `daten` ist."""
    daten, sig = obj.get("daten"), obj.get("signatur")
    if not isinstance(daten, dict) or not isinstance(sig, dict):
        return False
    if MUTANT == "M-A2":
        kid_ok = True
    else:
        kid_ok = sig.get("kid") in kids and daten.get("kid") == sig.get("kid")
    von_ok = sig.get("von") == sig.get("kid") or MUTANT == "M-A1"
    ueber_ok = sig.get("ueber") == sha(daten) or MUTANT == "M-A1"
    return kid_ok and von_ok and ueber_ok


def nur_transport(b):
    """Mutant M-A52 (README 7.8): ein Bauschein ohne Signatur gilt, wenn der Transport rc 0 meldet."""
    return (MUTANT == "M-A52" and isinstance(b, dict) and set(b) == {"daten", "transport"}
            and isinstance(b["transport"], dict) and b["transport"].get("rc") == 0)


def bauschein_form(b):
    d = b.get("daten") if isinstance(b, dict) else None
    if not isinstance(d, dict) or set(d) != BAUSCHEIN_FELDER or (set(b) != {"daten", "signatur"} and not nur_transport(b)):
        return False
    return (d["art"] == "bauschein" and d["fassung"] == 1 and isinstance(d["kern_fassung"], int)
            and d["kern_fassung"] >= 1 and ist_hex64(d["paket_sha256"]) and ist_hex64(d["anker_teile_sha256"]))


# ---------------------------------------------------------------- Menschen-Nachweis


def pruefe_nachweis(lage, zustand, n, nonce, art, bezug):
    """README 5.3. Gibt das Pseudonym zurück oder wirft eine Ablehnung."""
    stamm = stamm_von(lage)
    if not isinstance(n, dict):
        raise Ablehnung("anker.nachweis_ungueltig")
    if n.get("klasse") != "geraet" and not (MUTANT == "M-A17" and n.get("klasse") == "klick") \
            and not (MUTANT == "M-A51" and n.get("klasse") == "ssh"):
        raise Ablehnung("anker.nachweis_klasse")
    if n.get("klasse") in ("klick", "ssh"):
        return n.get("person")
    g = stamm["geraete"].get(n.get("geraet"))
    if g is None or n.get("von") != n.get("geraet"):
        raise Ablehnung("anker.nachweis_ungueltig")
    gebunden = (n.get("rp_id") == stamm["rp_id"] and n.get("origin") == stamm["origin"]
                and n.get("cross_origin", False) is False)
    if not gebunden and MUTANT != "M-A45":
        raise Ablehnung("anker.nachweis_ungueltig")
    if n.get("herausforderung_sha256") != sha({"art": art, "bezug": bezug, "nonce": nonce}):
        raise Ablehnung("anker.nachweis_ungueltig")
    if not (n.get("up") and n.get("uv")) and MUTANT != "M-A18":
        raise Ablehnung("anker.nachweis_ungueltig")
    if not isinstance(n.get("zaehler"), int) or n["zaehler"] <= zustand["geraete_zaehler"].get(n["geraet"], 0):
        raise Ablehnung("anker.nachweis_ungueltig")
    if nonce in zustand["nonces"] and MUTANT != "M-A19":
        raise Ablehnung("anker.nachweis_verbraucht")
    offen = [o for o in zustand["offene_nonces"] if o["nonce"] == nonce]
    if MUTANT != "M-A34":
        offen = [o for o in offen if o["art"] == art and o["bezug"] == bezug]
    if not offen and MUTANT != "M-A19":
        raise Ablehnung("anker.nachweis_ungueltig")
    jetzt = lage["jetzt_ms"]
    if offen:
        alter = jetzt - offen[0]["ausgestellt_ms"]
        if alter < 0:
            raise Ablehnung("anker.nachweis_ungueltig")
        if alter < SICHTBAR_MS and MUTANT != "M-A35":
            raise Ablehnung("anker.nachweis_zu_schnell")
        if alter > MAX_ALTER_MS and MUTANT != "M-A33":
            raise Ablehnung("anker.nachweis_abgelaufen")
        zustand["offene_nonces"] = [o for o in zustand["offene_nonces"] if o["nonce"] != nonce]
    zustand["nonces"].append(nonce)
    zustand["geraete_zaehler"][n["geraet"]] = n["zaehler"]
    return g["person"]


def berechtigung(lage, zustand, rolle, e, art, bezug, orchestrator_darf):
    """README 6.2: ein Nachweis geht vor; ohne ihn zählt nur das gemessene Orchestrator-Konto."""
    if "nachweis" in e:
        return "mensch", pruefe_nachweis(lage, zustand, e["nachweis"], e["nonce"], art, bezug)
    if rolle == "orchestrator":
        if not orchestrator_darf:
            raise Ablehnung("anker.mensch_noetig")
        return "orchestrator", None
    raise Ablehnung("anker.nachweis_fehlt")


# ---------------------------------------------------------------- Anker-Dienst: Vorgänge


def form_ok(op, e):
    pflicht, frei = FORM[op]
    felder = set(e) - {"op"}
    if MUTANT == "M-A13":
        felder.discard("aufrufer")
    if not pflicht <= felder or not felder <= pflicht | frei:
        return False
    if ("nachweis" in e) != ("nonce" in e):
        return False
    if "nonce" in e and not (isinstance(e["nonce"], str) and len(e["nonce"]) == 32
                             and all(c in "0123456789abcdef" for c in e["nonce"])):
        return False
    if op == "freigabe.erteilen":
        if not (isinstance(e["frist_ms"], int) and 1000 <= e["frist_ms"] <= 600000):
            return False
    if op in ("freigabe.erteilen", "freigabe.pruefen"):
        if not isinstance(e["art"], str) or not ist_hex64(e["digest"]):
            return False
    if op == "kern.zurueck" and not ist_hex64(e["ziel_paket_sha256"]):
        return False
    if op == "kern.bestaetigen" and MUTANT != "M-A42":
        if not isinstance(e["paket"], str) or not PAKET_NAME.match(e["paket"]) or e["paket"] in (".", ".."):
            return False
    if op in ("kern.bestaetigen", "kern.zurueck") and not isinstance(e["begruendung"], str):
        return False
    return True


def begruendung_ok(text):
    if not isinstance(text, str) or not 1 <= len(text) <= 500:
        return False
    return not any(ord(c) < 0x20 or 0x7f <= ord(c) <= 0x9f for c in text)


def zeile_kern(art, **felder):
    z = {"aktionsname": art}
    z.update(felder)
    return z


def dienst(lage, handlung):
    """Ein Vorgang am Endpunkt des Anker-Dienstes. Ergebnis: Antwort, Zeilen der Kette, geänderter Zustand."""
    zustand = copy.deepcopy(lage["zustand"])
    zeilen = []
    peer = handlung["peer"]
    roh = handlung.get("roh")
    e = handlung.get("anfrage")
    op = None
    try:
        # Stufe 1 bis 3: Zeile, Kanonik, Vorgang
        if roh is not None:
            if len(roh.encode("utf-8")) > ZEILE_GRENZE:
                raise Ablehnung("anker.zu_gross")
            try:
                e = json.loads(roh)
            except ValueError:
                raise Ablehnung("anker.nicht_kanonisch")
            if kanon(e) != roh.encode("utf-8"):
                raise Ablehnung("anker.nicht_kanonisch")
        if not isinstance(e, dict) or e.get("op") not in OPS:
            raise Ablehnung("anker.op_unbekannt")
        op = e["op"]
        # Stufe 4: Peer
        if not peer.get("gemessen", False):
            raise Ablehnung("anker.peer")
        if peer.get("eingeschlossen", False) and MUTANT != "M-A14":
            raise Ablehnung("anker.peer")
        stamm = stamm_von(lage)
        rolle = "orchestrator" if peer.get("konto") == stamm["orchestrator_konto"] else "jeder"
        if MUTANT == "M-A13" and e.get("aufrufer") == "orchestrator":
            rolle = "orchestrator"
        # Stufe 5: geschlossene Form
        if not form_ok(op, e):
            raise Ablehnung("anker.eingabe_ungueltig")
        lage = dict(lage, peer_konto=peer.get("konto"))
        antwort = VORGAENGE[op](lage, zustand, rolle, e, zeilen)
    except Ablehnung as a:
        if op is not None:
            aufraeumen(zustand, lage["jetzt_ms"], liegender_schein(lage))
        if op is not None and op.startswith("kern.") and op != "kern.stand":
            zeilen.append(zeile_kern("kern.abgelehnt", code=a.code, stelle="dienst", vorgang=op))
        return {"antwort": {"ok": False, "code": a.code}, "zeilen": zeilen, "zustand": zustand}
    aufraeumen(zustand, lage["jetzt_ms"], liegender_schein(lage))
    return {"antwort": antwort, "zeilen": zeilen, "zustand": zustand}


def liegender_schein(lage):
    """Die Kennung des Scheins, der im Ordner `ausrollen` liegt, oder None."""
    schein = lage.get("schein")
    return schein["inhalt"]["daten"]["kennung"] if schein else None


def aufraeumen(zustand, jetzt, liegt):
    """Vor dem Schreiben des Zustands (README 8.4): abgelaufene Herausforderungen, Freigaben, Scheine und Abbrüche.
    Ein abgelaufener Schein fällt nur, wenn der Dienst seine Zeile übernommen (`uebernommen`) oder ihn abgebrochen hat
    (Entscheid des Orchestrators, 21.12.2026). Ein Abbruch bleibt auch ohne gehaltenen Schein, solange `schein.json` seine
    Kennung `liegt` trägt (Entscheid des Orchestrators, 22.12.2026)."""
    zustand["offene_nonces"] = [o for o in zustand["offene_nonces"] if jetzt - o["ausgestellt_ms"] <= MAX_ALTER_MS]
    zustand["freigaben"] = [f for f in zustand["freigaben"] if jetzt < f["bis_ms"]]
    abbrueche = set(zustand["abbrueche"])

    def bleibt(s):
        if jetzt < s["bis_ms"] or MUTANT == "M-A66":
            return True
        if MUTANT == "M-A65":
            return False
        return not (s.get("uebernommen", False) or s["kennung"] in abbrueche)

    zustand["scheine"] = [s for s in zustand["scheine"] if bleibt(s)]
    kennungen = {s["kennung"] for s in zustand["scheine"]}
    if MUTANT == "M-A88" and liegt is not None:
        return
    if MUTANT != "M-A87":
        kennungen.add(liegt)
    zustand["abbrueche"] = [a for a in zustand["abbrueche"] if a in kennungen]


def paket_lesen(lage, pfad):
    p = lage.get("pakete", {}).get(pfad)
    if p is None or p.get("verweis") or not p.get("regulaer", True):
        raise Ablehnung("anker.paket_unlesbar")
    return sha(p["inhalt"])


def vorgang_stand(lage, zustand, rolle, e, zeilen):
    lauf = zustand["laufend"]
    return {"ok": True, "ergebnis": "stand", "kern_fassung": lauf["kern_fassung"], "paket_sha256": lauf["paket_sha256"]}


def vorgang_anfordern(lage, zustand, rolle, e, zeilen):
    if e["art"] not in NACHWEIS_ARTEN or not isinstance(e["bezug"], str) or not 1 <= len(e["bezug"]) <= 128:
        raise Ablehnung("anker.eingabe_ungueltig")
    jetzt = lage["jetzt_ms"]
    konto = lage["peer_konto"]
    offen = [o for o in zustand["offene_nonces"] if o["konto"] == konto and jetzt - o["ausgestellt_ms"] <= MAX_ALTER_MS]
    if len(offen) >= MAX_OFFENE_NONCES and MUTANT != "M-A43":
        raise Ablehnung("anker.zu_viele")
    zustand["nonce_zaehler"] += 1
    nonce = "%032x" % zustand["nonce_zaehler"]
    zustand["offene_nonces"].append({"nonce": nonce, "art": e["art"], "bezug": e["bezug"], "konto": konto,
                                     "ausgestellt_ms": jetzt})
    return {"ok": True, "ergebnis": "herausforderung", "nonce": nonce, "ausgestellt_ms": lage["jetzt_ms"]}


def vorgang_bestaetigen(lage, zustand, rolle, e, zeilen):
    stamm = stamm_von(lage)
    # Stufe 6 bis 17 (README 8.3)
    if not begruendung_ok(e["begruendung"]):
        raise Ablehnung("anker.begruendung")
    schalter = stamm["orchestrator_bestaetigt"] or MUTANT == "M-A15"
    # Stufe 7: ohne Nachweis kommt nur der Orchestrator bis zur Kopie (Befund N1 des Plattform-Reviews)
    if "nachweis" not in e and MUTANT != "M-A50":
        if rolle != "orchestrator":
            raise Ablehnung("anker.nachweis_fehlt")
        if not schalter:
            raise Ablehnung("anker.mensch_noetig")
    paket_sha = paket_lesen(lage, e["paket"])
    wer, person = berechtigung(lage, zustand, rolle, e, "kern.bestaetigen", paket_sha, schalter)
    b = e["bauschein"]
    if not bauschein_form(b):
        raise Ablehnung("anker.bauschein_form")
    if not signatur_gilt(b, stamm["schluessel"]["bau"]) and not nur_transport(b):
        raise Ablehnung("anker.signatur")
    d = b["daten"]
    if d["paket_sha256"] != paket_sha and MUTANT != "M-A3":
        raise Ablehnung("anker.paket_abweichend")
    if d["zweig"] != stamm["hauptzweig"]:
        raise Ablehnung("anker.zweig")
    if d["plattform"] != stamm["plattform"]:
        raise Ablehnung("anker.plattform")
    if paket_sha in stamm["gesperrt"] and MUTANT != "M-A29":
        raise Ablehnung("anker.gesperrt")
    hoechste = zustand["hoechste_fassung"]
    if MUTANT == "M-A4":
        if d["kern_fassung"] < hoechste:
            raise Ablehnung("anker.rueckschritt")
    elif d["kern_fassung"] <= hoechste:
        raise Ablehnung("anker.rueckschritt")
    bestaetigt = zustand["bestaetigt_teile"]
    wie_bestaetigt = bestaetigt is None or bestaetigt == d["anker_teile_sha256"] or MUTANT == "M-A37"
    if (wer == "orchestrator" and (d["anker_teile_sha256"] != zustand["laufend"]["anker_teile_sha256"]
                                   or not wie_bestaetigt) and MUTANT != "M-A16"):
        # Stufe 16: abweichend vom laufenden Stand braucht es den Menschen; gleich dem laufenden, aber nicht dem zuletzt
        # bestätigten Stand stehen bestätigte Teile aus (R1)
        if d["anker_teile_sha256"] != zustand["laufend"]["anker_teile_sha256"] or MUTANT == "M-A56":
            raise Ablehnung("anker.mensch_noetig")
        raise Ablehnung("anker.teile_ausstehend")
    return schein_ausstellen(lage, zustand, zeilen, "ausrollen", b, wer, person, e["begruendung"])


def schein_ausstellen(lage, zustand, zeilen, aktion, bauschein, wer, person, begruendung):
    stamm = stamm_von(lage)
    jetzt = lage["jetzt_ms"]
    zustand["schein_zaehler"] += 1
    kennung = "as-%d-%d" % (lage["laden_ms"], zustand["schein_zaehler"])
    d = bauschein["daten"]
    ab = jetzt + stamm["wartefrist_ms"]
    # README 8.3 (kern.zurueck): ein Rückweg setzt die bestätigten Teile nur mit Menschen-Nachweis
    schein = {"kennung": kennung, "aktion": aktion, "paket_sha256": d["paket_sha256"],
              "kern_fassung": d["kern_fassung"], "ab_ms": ab, "bis_ms": ab + stamm["schein_frist_ms"]}
    if aktion != "zurueck" or wer == "mensch" or MUTANT == "M-A48":
        # der Schein merkt sich den Wert davor; ein Abbruch gibt ihn zurück (README 8.3, kern.abbrechen)
        schein["setzt_teile"] = True
        if zustand["bestaetigt_teile"] is not None:
            schein["teile_vorher"] = zustand["bestaetigt_teile"]
        zustand["bestaetigt_teile"] = d["anker_teile_sha256"]
    zustand["scheine"].append(schein)
    zeilen.append(zeile_kern("kern.bestaetigt", aktion=aktion, begruendung_sha256=sha(begruendung), handelnd=wer,
                             kennung=kennung, kern_fassung=d["kern_fassung"], paket_sha256=d["paket_sha256"],
                             person=person, quelle=d["quelle"]))
    return {"ok": True, "ergebnis": "bestaetigt", "kennung": kennung, "ab_ms": ab,
            "bis_ms": ab + stamm["schein_frist_ms"]}


def vorgang_zurueck(lage, zustand, rolle, e, zeilen):
    stamm = stamm_von(lage)
    if not begruendung_ok(e["begruendung"]):
        raise Ablehnung("anker.begruendung")
    ziel = e["ziel_paket_sha256"]
    if MUTANT == "M-A36" and "nachweis" in e:
        wer, person = "mensch", None
    else:
        wer, person = berechtigung(lage, zustand, rolle, e, "kern.zurueck", ziel,
                                   stamm["orchestrator_bestaetigt"])
    vor = zustand.get("vorgaenger")
    kandidaten = [vor] if vor else []
    if MUTANT == "M-A20":
        kandidaten += zustand.get("archiv", [])
    treffer = [k for k in kandidaten if k["paket_sha256"] == ziel]
    if not treffer:
        raise Ablehnung("anker.rueckweg")
    jetzt = lage["jetzt_ms"]
    offen = [s for s in zustand["scheine"] if s["aktion"] == "zurueck" and s["paket_sha256"] == ziel
             and jetzt < s["bis_ms"] and s["kennung"] not in zustand["abbrueche"]]
    if offen and MUTANT != "M-A39":
        raise Ablehnung("anker.rueckweg")
    if ziel in stamm["gesperrt"] and MUTANT != "M-A29":
        raise Ablehnung("anker.gesperrt")
    if (wer == "orchestrator" and treffer[0]["anker_teile_sha256"] != zustand["laufend"]["anker_teile_sha256"]
            and MUTANT != "M-A38"):
        raise Ablehnung("anker.mensch_noetig")
    bestaetigt = zustand["bestaetigt_teile"]
    if (wer == "orchestrator" and bestaetigt is not None and bestaetigt != treffer[0]["anker_teile_sha256"]
            and MUTANT != "M-A47"):
        raise Ablehnung("anker.mensch_noetig" if MUTANT == "M-A56" else "anker.teile_ausstehend")
    return schein_ausstellen(lage, zustand, zeilen, "zurueck", treffer[0]["bauschein"], wer, person, e["begruendung"])


def vorgang_abbrechen(lage, zustand, rolle, e, zeilen):
    wer, person = berechtigung(lage, zustand, rolle, e, "kern.abbrechen", e["kennung"], True)
    jetzt = lage["jetzt_ms"]
    for s in zustand["scheine"]:
        if s["kennung"] == e["kennung"] and s["kennung"] not in zustand["abbrueche"] and jetzt < s["ab_ms"]:
            zustand["abbrueche"].append(s["kennung"])
            teile_freigeben(zustand)
            zeilen.append(zeile_kern("kern.abgelehnt", code="anker.abgebrochen", stelle="dienst",
                                     vorgang="kern.abbrechen"))
            return {"ok": True, "ergebnis": "abgebrochen", "kennung": s["kennung"]}
    raise Ablehnung("anker.schein_unbekannt")


def teile_freigeben(zustand):
    """Nach einem Abbruch (README 8.3, R1): vom jüngsten Schein an gibt jeder abgebrochene Schein, der die Teile gesetzt hat,
    seinen Wert davor zurück; der erste nicht abgebrochene, der sie gesetzt hat, beendet den Gang."""
    if MUTANT == "M-A53":
        return
    for s in reversed(zustand["scheine"]):
        if not s.get("setzt_teile") and MUTANT != "M-A55":
            continue
        if s["kennung"] not in zustand["abbrueche"] and MUTANT != "M-A54":
            return
        zustand["bestaetigt_teile"] = s.get("teile_vorher")
        s.pop("setzt_teile", None)
        s.pop("teile_vorher", None)
        if MUTANT == "M-A54":
            return


def vorgang_erteilen(lage, zustand, rolle, e, zeilen):
    stamm = stamm_von(lage)
    if e["art"] not in stamm["freigabe_arten"]:
        raise Ablehnung("anker.art_unbekannt")
    darf = e["art"] in stamm["orchestrator_arten"] or MUTANT == "M-A24"
    berechtigung(lage, zustand, rolle, e, "freigabe.erteilen", sha({"art": e["art"], "digest": e["digest"]}), darf)
    bis = lage["jetzt_ms"] + e["frist_ms"]
    zustand["freigaben"].append({"art": e["art"], "digest": e["digest"], "bis_ms": bis, "verbraucht": False})
    return {"ok": True, "ergebnis": "erteilt", "bis_ms": bis}


def vorgang_pruefen(lage, zustand, rolle, e, zeilen):
    passend = [f for f in zustand["freigaben"] if f["art"] == e["art"] and f["digest"] == e["digest"]]
    if not passend:
        raise Ablehnung("anker.keine_freigabe")
    offen = [f for f in passend if not f["verbraucht"] or MUTANT == "M-A22"]
    if not offen:
        raise Ablehnung("anker.freigabe_verbraucht")
    f = offen[-1]
    abgelaufen = lage["jetzt_ms"] > f["bis_ms"] if MUTANT == "M-A23" else lage["jetzt_ms"] >= f["bis_ms"]
    if abgelaufen:
        raise Ablehnung("anker.freigabe_abgelaufen")
    f["verbraucht"] = True
    return {"ok": True, "ergebnis": "gilt"}


VORGAENGE = {
    "kern.stand": vorgang_stand,
    "nachweis.anfordern": vorgang_anfordern,
    "kern.bestaetigen": vorgang_bestaetigen,
    "kern.zurueck": vorgang_zurueck,
    "kern.abbrechen": vorgang_abbrechen,
    "freigabe.erteilen": vorgang_erteilen,
    "freigabe.pruefen": vorgang_pruefen,
}


# ---------------------------------------------------------------- Start des Anker-Dienstes


def start(lage, handlung):
    """README 8.2. Ergebnis: Exitcode und Code, oder `bereit`."""
    try:
        if not handlung.get("kernabbild_ok", True):
            raise Ablehnung("anker.kernabbild", 5)
        if handlung.get("argumente", []) != []:
            raise Ablehnung("anker.aufruf", 64)
        if not rechte_root_eigen(lage["rechte"]["stamm"]):
            raise Ablehnung("anker.stamm_rechte", 78)
        stamm = stamm_von(lage)
        if not stamm_gueltig(stamm):
            raise Ablehnung("anker.stamm_ungueltig", 78)
        if handlung.get("konto") != stamm["anker_konto"]:
            raise Ablehnung("anker.konto", 78)
        konto, pl = stamm["anker_konto"], stamm["plattform"]
        if not ablage_ok(lage["rechte"]["schluessel"], konto, "dienst", pl):
            raise Ablehnung("anker.schluessel_rechte", 78)
        if MUTANT != "M-A46" and not (ablage_ok(lage["rechte"]["zustand"], konto, "dienst", pl)
                                      and ablage_ok(lage["rechte"]["kette"], konto, "kette", pl)):
            raise Ablehnung("anker.ablage_rechte", 78)
        if handlung.get("endpunkt_belegt", False):
            raise Ablehnung("anker.endpunkt_belegt", 74)
    except Ablehnung as a:
        return {"exit": a.exit_code, "code": a.code}
    return {"exit": None, "code": None, "ergebnis": "bereit"}


# ---------------------------------------------------------------- Ausroller


def installer_aufruf(lage, plattform, paket_sha):
    pfad = INSTALLER[plattform]
    person = lage.get("person", {})
    if MUTANT == "M-A7":
        for ordner in person.get("pfad", []):
            if "installer" in person.get("programme", {}).get(ordner, []):
                pfad = ordner + "/installer"
                break
    if MUTANT == "M-A31" and person.get("konfig", {}).get("installer"):
        pfad = person["konfig"]["installer"]
    umgebung = dict(UMGEBUNG[plattform])
    if MUTANT == "M-A8":
        umgebung = dict(lage.get("ausloeser_umgebung", {}))
    return {"programm": pfad, "paket_sha256": paket_sha, "umgebung": umgebung}


def ausroller(lage, handlung):
    """README 7.4, Schritte A1 bis A12."""
    z = copy.deepcopy(lage["zustand_ausroller"])
    zeilen, aufrufe = [], []
    schritt_drei = False
    try:
        if handlung.get("argumente", []) != []:
            raise Ablehnung("anker.aufruf", 64)
        if not rechte_root_eigen(lage["rechte"]["stamm"]):
            raise Ablehnung("anker.stamm_rechte", 78)
        stamm = stamm_von(lage)
        if not stamm_gueltig(stamm):
            raise Ablehnung("anker.stamm_ungueltig", 78)
        schritt_drei = True
        datei = lage["schein"]
        r = datei["rechte"]
        if r.get("verweis") or not r.get("regulaer", True) or datei.get("groesse", 0) > SCHEIN_GRENZE:
            raise Ablehnung("anker.schein_form", 1)
        if r.get("besitzer") != stamm["anker_konto"] and MUTANT != "M-A9":
            raise Ablehnung("anker.besitzer", 1)
        s = datei["inhalt"]
        if not signatur_gilt(s, stamm["schluessel"]["anker"]):
            raise Ablehnung("anker.signatur", 1)
        d = s["daten"]
        felder = SCHEIN_FELDER | ({VON} if d.get("aktion") == "zurueck" else set())
        if set(d) != felder or d["art"] != "ausrollschein" or d["aktion"] not in ("ausrollen", "zurueck"):
            raise Ablehnung("anker.schein_form", 1)
        jetzt = lage["jetzt_ms"]
        if d["kennung"] in z["verbraucht"]:
            raise Ablehnung("anker.schein_verbraucht", 1)
        if d["kennung"] in lage.get("abbrueche", []):
            raise Ablehnung("anker.abgebrochen", 1)
        if jetzt < d["ab_ms"] and MUTANT != "M-A28":
            raise Ablehnung("anker.wartet", 75)
        if (jetzt > d["bis_ms"]) if MUTANT == "M-A27" else (jetzt >= d["bis_ms"]):
            raise Ablehnung("anker.schein_abgelaufen", 1)
        kopie = sha(lage["paketkopie"]["inhalt"])
        if kopie != d["paket_sha256"] and MUTANT != "M-A3":
            raise Ablehnung("anker.paket_abweichend", 1)
        b = d["bauschein"]
        if MUTANT != "M-A6":
            if not bauschein_form(b):
                raise Ablehnung("anker.schein_form", 1)
            if not signatur_gilt(b, stamm["schluessel"]["bau"]):
                raise Ablehnung("anker.signatur", 1)
            bd = b["daten"]
            if bd["paket_sha256"] != d["paket_sha256"] or bd["kern_fassung"] != d["kern_fassung"]:
                raise Ablehnung("anker.paket_abweichend", 1)
            if bd["zweig"] != stamm["hauptzweig"]:
                raise Ablehnung("anker.zweig", 1)
            if bd["plattform"] != stamm["plattform"]:
                raise Ablehnung("anker.plattform", 1)
        if d["aktion"] == "ausrollen":
            if d["kern_fassung"] <= z["hoechste_fassung"] and MUTANT != "M-A5":
                raise Ablehnung("anker.rueckschritt", 1)
        else:
            vor = z.get("vorgaenger")
            ok = vor is not None and vor["paket_sha256"] == d["paket_sha256"]
            if MUTANT == "M-A20" and any(a["paket_sha256"] == d["paket_sha256"] for a in z.get("archiv", [])):
                ok = True
            if not ok:
                raise Ablehnung("anker.rueckweg", 1)
            if d[VON] != z["laufend"]["paket_sha256"] and MUTANT != "M-A40":
                raise Ablehnung("anker.rueckweg", 1)
        if d["paket_sha256"] in stamm["gesperrt"] and MUTANT != "M-A29":
            raise Ablehnung("anker.gesperrt", 1)
        plattform = stamm["plattform"]
        aufrufe.append(installer_aufruf(lage, plattform, d["paket_sha256"]))
        # ab hier ist die Kennung verbraucht, auch bei rotem Ausgang (README 7.4, A10)
        z["verbraucht"].append(d["kennung"])
        if lage.get("installer_rc", 0) != 0:
            raise Ablehnung("anker.installation", 70)
        aufrufe.append({"programm": NACHPRUEFUNG[plattform], "paket_sha256": d["paket_sha256"],
                        "umgebung": dict(UMGEBUNG[plattform])})
        alt = z["laufend"]
        neu = {"paket_sha256": d["paket_sha256"], "kern_fassung": d["kern_fassung"]}
        if lage.get("nachpruefung_rc", 0) != 0:
            if MUTANT == "M-A30":
                z["laufend"] = neu
            else:
                aufrufe.append(installer_aufruf(lage, plattform, alt["paket_sha256"]))
                if lage.get("neuinstallation_rc", 0) != 0 and MUTANT != "M-A41":
                    raise Ablehnung("anker.intern", 70)
            raise Ablehnung("anker.nachpruefung", 1)
        if d["aktion"] == "ausrollen":
            z["vorgaenger"] = alt
            z["hoechste_fassung"] = max(z["hoechste_fassung"], d["kern_fassung"])
        else:
            z["vorgaenger"] = alt if MUTANT == "M-A21" else None
        z["laufend"] = neu
        zeilen.append(zeile_kern("kern.ausgerollt", aktion=d["aktion"], alt_paket_sha256=alt["paket_sha256"],
                                 kennung=d["kennung"], kern_fassung=d["kern_fassung"],
                                 paket_sha256=d["paket_sha256"]))
    except Ablehnung as a:
        if schritt_drei and a.code != "anker.wartet":
            zeilen.append(zeile_kern("kern.abgelehnt", code=a.code, stelle="ausroller", vorgang="ausrollen"))
        return {"exit": a.exit_code, "code": a.code, "aufrufe": aufrufe, "zeilen": zeilen, "zustand": z}
    return {"exit": 0, "code": None, "aufrufe": aufrufe, "zeilen": zeilen, "zustand": z}


# ---------------------------------------------------------------- Client und Prüfbefehl


def client(lage, handlung):
    """README 8.5: `werkbank-freigabe`."""
    if handlung.get("argumente_gueltig", True) is not True:
        return {"exit": 64, "code": "anker.aufruf"}
    ep = lage["endpunkt"]
    if not ep.get("erreichbar", True):
        return {"exit": 69, "code": "anker.nicht_erreichbar"}
    if ep.get("server_konto") != stamm_von(lage)["anker_konto"] and MUTANT != "M-A25":
        return {"exit": 69, "code": "anker.dienst_unecht"}
    antwort = handlung["antwort"]
    if antwort.get("ok"):
        return {"exit": 0, "code": None}
    return {"exit": 1, "code": antwort["code"]}


STARTER = ("env", "sh", "bash", "zsh", "dash", "busybox", "perl", "cmd", "powershell", "pwsh")
ARG_UNIX = re.compile(r"^[A-Za-z0-9._+=,:@/-]+$")
ARG_WIN = re.compile(r"^[A-Za-z0-9._+=,:@/\\-]+$")
TEIL_WIN = re.compile(r"^[A-Za-z0-9._()+, -]+$")


def ist_starter(name):
    n = name.lower()
    n = n[:-4] if n.endswith(".exe") else n
    return n.startswith("python") or n in STARTER


def befehl_absolut(plattform, befehl):
    """README 9.4: Programm mit festem absolutem Pfad je System, kein Starter, Argumente ohne Erweiterung."""
    if befehl.endswith(" ") or "  " in befehl:
        return False
    if plattform == "windows":
        if befehl.startswith('"'):
            programm, _, rest = befehl[1:].partition('"')
            if not _ or (rest and not rest.startswith(" ")):
                return False
        else:
            programm, _, rest = befehl.partition(" ")
        if len(programm) < 4 or not programm[0].isascii() or not programm[0].isalpha() or programm[1:3] != ":\\":
            return False
        teile = programm[3:].split("\\")
        if any(t == "" or t.startswith(" ") or t.endswith((".", " ")) or not TEIL_WIN.match(t) for t in teile):
            return False
        if len(teile[-1]) <= 4 or not teile[-1].lower().endswith(".exe"):
            return False
        muster = ARG_WIN
    else:
        programm, _, rest = befehl.partition(" ")
        if not programm.startswith("/"):
            return False
        teile = programm[1:].split("/")
        if any(t in ("", ".", "..") for t in teile) or not ARG_UNIX.match(programm):
            return False
        muster = ARG_UNIX
    if ist_starter(teile[-1]):
        return False
    return all(muster.match(a) for a in rest.split(" ") if a)


KERNORDNER = {"linux": "/usr/lib/werkbank/", "macos": "/Library/Werkbank/bin/"}


def befehl_gebunden(plattform, installationsordner, befehl):
    """README 9.4: absolut und das Programm liegt unter dem Kernordner des Systems (Erlaubnisliste)."""
    if befehl.startswith('"') and plattform == "windows":
        programm = befehl[1:].partition('"')[0]
    else:
        programm = befehl.partition(" ")[0]
    if plattform == "windows":
        o = installationsordner
        if (len(o) <= 3 or not o.endswith("\\") or not befehl_absolut("windows", '"' + o + 'x.exe"')
                or programm[:len(o)].lower() != o.lower()):
            return False
    elif not programm.startswith(KERNORDNER[plattform]):
        return False
    return befehl_absolut(plattform, befehl)


ADMIN_GRUPPEN = ("sudo", "wheel", "admin", "root", "adm")


def konto_sauber(stamm):
    """Das Konto, wenn ein Fall `einrichtung.konto` nicht nennt: sauber gemessen (README 11.1)."""
    o, a = stamm["orchestrator_konto"], stamm["anker_konto"]
    eigen = {"besitzer": o, "lesbar": [o], "schreibbar": [o], "verweis": False, "vorfahren": "ok"}
    return {"gruppen": [o], "heim": dict(eigen), "laufordner": dict(eigen),
            "eingang": {"besitzer": a, "lesbar": [a, o], "schreibbar": [a, o], "verweis": False, "vorfahren": "ok"}}


def gruppen_admin(gruppen):
    """README 9.4, Pflicht 1: eine Gruppe der geschlossenen Liste; nicht gemessen, leer oder ohne Namen zählt auch."""
    if MUTANT == "M-A57":
        return False
    if not gruppen:
        return MUTANT != "M-A58"
    return any(g in ADMIN_GRUPPEN or (g.startswith("gid:") and MUTANT != "M-A58") for g in gruppen)


def r_konto(r, konto):
    """Regel R-KONTO (README 9.4): Besitzer das Konto, nur es liest und schreibt, kein Verweis, Vorfahren nach R-ROOT."""
    return (r.get("besitzer") == konto and all(k == konto for k in r.get("lesbar", []))
            and all(k == konto for k in r.get("schreibbar", [])) and not r.get("verweis", False)
            and r.get("vorfahren", "ok") == "ok")


def konto_befunde(stamm, k):
    """README 9.4: Pflichten 1 bis 3 des Orchestrator-Kontos (6.1)."""
    if k == "nicht_gebaut":
        return set() if MUTANT == "M-A62" else {"anker.konto_nicht_gebaut"}
    if "stamm" in k:
        return {k["stamm"]}
    o, a = stamm["orchestrator_konto"], stamm["anker_konto"]
    codes = set()
    if gruppen_admin(k["gruppen"]):
        codes.add("anker.konto_admin")
    if MUTANT != "M-A59" and not r_konto(k["heim"], o):
        codes.add("anker.konto_lesbar")
    lauf = k["laufordner"]
    lauf_ok = (r_konto(dict(lauf, lesbar=[]), o) if MUTANT == "M-A60" else r_konto(lauf, o))
    e = k["eingang"]
    schreiber_ok = MUTANT == "M-A61" or all(w in (a, o) or w in ROOT_KONTEN for w in e.get("schreibbar", []))
    eingang_ok = (e.get("besitzer") == a and schreiber_ok and not e.get("verweis", False)
                  and e.get("vorfahren", "ok") == "ok")
    if not lauf_ok or not eingang_ok:
        codes.add("anker.konto_schreibbar")
    if MUTANT == "M-A64" and k.get("prozesse") == "ungemessen":
        codes.add("anker.konto_admin")
    return codes


VERMERK_PROZESSE = "vermerk.konto_prozesse_ungemessen"


def konto_vermerke(k):
    """README 9.4: Prozesse des Kontos nicht gemessen ist ein Vermerk, kein Befund."""
    if not isinstance(k, dict) or "stamm" in k or k.get("prozesse") != "ungemessen" or MUTANT == "M-A63":
        return []
    return [VERMERK_PROZESSE]


def pruefbefehl(lage, handlung):
    """README 9.4: `werkbank-anker pruefen`."""
    codes = set()
    e = lage["einrichtung"]
    for teil in ("hook_programm", "regeldatei", "hook_eintrag"):
        if not rechte_root_eigen(e[teil]):
            codes.add("anker.hook_ungebunden")
    befehl = e.get("hook_befehl", "")
    if not befehl_absolut(lage["stamm"]["plattform"], befehl) and MUTANT != "M-A32":
        codes.add("anker.hook_ungebunden")
    if (not befehl_gebunden(lage["stamm"]["plattform"], e.get("installationsordner", ""), befehl)
            and MUTANT not in ("M-A32", "M-A49")):
        codes.add("anker.hook_ungebunden")
    if not rechte_root_eigen(e["harness_programm"]):
        codes.add("anker.harness_ungebunden")
    k = e.get("konto", konto_sauber(lage["stamm"]))
    codes |= konto_befunde(lage["stamm"], k)
    erg = {"exit": 1 if codes else 0, "codes": sorted(codes)}
    vermerke = konto_vermerke(k)
    if vermerke:
        erg["vermerke"] = vermerke
    return erg


PROGRAMME = {"dienst": dienst, "start": start, "ausroller": ausroller, "client": client, "pruefbefehl": pruefbefehl}


def rechne(fall, mutant=None):
    global MUTANT
    MUTANT = mutant
    try:
        return PROGRAMME[fall["programm"]](fall["lage"], fall["handlung"])
    finally:
        MUTANT = None


def zeilen_kurz(zeilen):
    return [z["aktionsname"] + (":" + z["code"] if "code" in z else "") for z in zeilen]


def kurz(fall, erg):
    """Die Form von `erwartet/<name>.json` (README 11.1)."""
    p = fall["programm"]
    if p == "dienst":
        d = {"antwort": erg["antwort"], "zeilen": zeilen_kurz(erg["zeilen"])}
        beobachte = fall["handlung"].get("beobachte", [])
        if beobachte:
            d["zustand"] = {k: erg["zustand"][k] for k in beobachte}
        return d
    if p == "ausroller":
        z = erg["zustand"]
        plattform = fall["lage"]["stamm"]["plattform"]
        return {"exit": erg["exit"], "code": erg["code"],
                "aufrufe": [a["programm"] for a in erg["aufrufe"]],
                "umgebung_fest": all(a["umgebung"] == UMGEBUNG[plattform] for a in erg["aufrufe"]),
                "zeilen": zeilen_kurz(erg["zeilen"]),
                "laufend": z["laufend"]["kern_fassung"],
                "vorgaenger": z["vorgaenger"]["kern_fassung"] if z.get("vorgaenger") else None,
                "hoechste_fassung": z["hoechste_fassung"]}
    if p == "pruefbefehl":
        d = {"exit": erg["exit"], "codes": erg["codes"]}
        if erg.get("vermerke"):
            d["vermerke"] = erg["vermerke"]
        return d
    return {"exit": erg["exit"], "code": erg["code"]}
