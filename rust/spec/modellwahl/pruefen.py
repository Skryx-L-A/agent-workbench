#!/usr/bin/env python3
"""Prüft die sichtbaren Fälle des Vertrags Modellwahl mit einer eigenen Umsetzung der Regeln (README.md).

Aufruf: <python mit jsonschema> -I rust/spec/modellwahl/pruefen.py
Ohne jsonschema endet es mit Exit 2 und einer Zeile auf stderr. Wer bewusst ohne Schema prüfen will, ruft es mit
--ohne-schema auf: dann rechnet es nur die Regeln nach und meldet das Schema in der Ausgabe als nicht geprüft.
Exit 0, wenn jeder Fall stimmt: Paarung, Schema jeder Liste, und das erwartete Ergebnis gleicht dem nachgerechneten; dazu
glieder.json: jeder Name steht richtig in `gesperrt` oder `frei`.
"""
import json
import re
import sys
from pathlib import Path

HIER = Path(__file__).resolve().parent
SCHEMA_DATEI = HIER / "modellwahl.schema.json"

HOECHSTDAUER_MS = 86_400_000
MODELLE_MAX = 200
NAME = re.compile(r"[A-Za-z0-9._:/@+-]{1,128}")
TRENNER = re.compile(r"[._:/@+-]")
TEIL_MAX = 19
TOKEN_PRAEFIXE = ("gho_", "ghu_", "ghp_", "ghs_", "ghr_", "github_pat_", "sk-")
WOERTER = ("token", "secret", "key", "session", "credential")

WERTE = {
    "copilot": ["none", "minimal", "low", "medium", "high", "xhigh", "max"],
    "pi": ["off", "minimal", "low", "medium", "high", "xhigh", "max"],
    "opencode": ["none", "minimal", "low", "medium", "high", "xhigh", "max"],
}
NEUTRAL = {"copilot": "none", "pi": "off"}
# Regel „tragfähig“ Punkt 1 (Abschnitt 5): feste Tabelle für Weg (a); `copilot` nein (gemessen 400 mit CLI 1.0.88).
A_TRAGFAEHIG = {"copilot": False, "pi": True, "opencode": True}
STUFEN_HALTER = ["none", "low", "medium", "high", "xhigh", "max"]
DENKEN = {"pi": ["off", "minimal", "low", "medium", "high"], "opencode": ["low", "medium", "high"]}
OHNE_DENKEN = {"pi": ["off"], "opencode": []}
STATUS_NICHT_BERECHTIGT = (401, 403)  # die letzte Antwort auf GET /models; Entscheid des Orchestrators, 29.11.2026
QUELLEN = {"copilot": {"halter-get-models"}, "pi": {"lokal-v1-models", "lokal-api-tags"},
           "opencode": {"lokal-v1-models", "lokal-api-tags"}}
GRUENDE = {
    "copilot": {"ja": {None}, "nein": {"policy_disabled", "policy_anderer", "picker_aus"},
                "nicht_geprueft": {"policy_fehlt", "picker_fehlt"}},
    "lokal": {"ja": {None}, "nein": {"kein_chat"}, "nicht_geprueft": set()},
}


def name_gilt(name):
    """Namensregel: Form von `modell` (Vertrag start) und nicht tokenähnlich (Vertrag halter, Abschnitt 4, Werte)."""
    if not isinstance(name, str) or not NAME.fullmatch(name):
        return False
    klein = name.lower()
    if klein.startswith(TOKEN_PRAEFIXE) or any(w in klein for w in WOERTER):
        return False
    return all(len(t) <= TEIL_MAX for t in TRENNER.split(name))


def liste_fehler(lst, schema_pruefer):
    """None, wenn die Liste gilt; sonst ein Text."""
    if schema_pruefer is not None and not schema_pruefer.is_valid(lst):
        return "Schema: " + next(schema_pruefer.iter_errors(lst)).message
    if not isinstance(lst, dict):
        return "kein Objekt"
    h = lst.get("harness")
    if h not in WERTE:
        return "Harness unbekannt"
    if lst.get("quelle") not in QUELLEN[h]:
        return "Quelle passt nicht zum Harness"
    if lst.get("stand") == "gemessen":
        if lst.get("grund") is not None or lst.get("gemessen_ms") is None:
            return "gemessen braucht grund null und gemessen_ms"
    else:
        if lst.get("grund") is None or lst.get("modelle"):
            return "nicht_geprueft braucht einen Grund und keine Modelle"
        if lst.get("grund") == "keine_messung" and lst.get("gemessen_ms") is not None:
            return "keine_messung ohne Zeitpunkt"
    gruende = GRUENDE["copilot" if h == "copilot" else "lokal"]
    gesehen = set()
    for e in lst.get("modelle", []):
        if not name_gilt(e.get("modell")):
            return f"Name verletzt die Namensregel: {e.get('modell')!r}"
        if e["modell"] in gesehen:
            return f"Name doppelt: {e['modell']}"
        gesehen.add(e["modell"])
        if e.get("grund") not in gruende.get(e.get("verfuegbar"), set()):
            return f"Grund {e.get('grund')} passt nicht zu {e.get('verfuegbar')} bei {h}"
        if e.get("efforts") is not None:
            werte = WERTE[h]
            if any(x not in werte for x in e["efforts"]):
                return f"Effort ausserhalb der Werte von {h}"
            if e["efforts"] != sorted(e["efforts"], key=werte.index):
                return "Efforts nicht in der Reihenfolge des Harness"
    return None


def leere_liste(harness, anbieter, quelle, grund, gemessen_ms):
    return {"fassung": 1, "harness": harness, "anbieter": anbieter, "quelle": quelle, "stand": "nicht_geprueft",
            "grund": grund, "gemessen_ms": gemessen_ms, "verworfen": 0, "abgeschnitten": False, "modelle": []}


def messung_copilot(fall):
    a = fall["antwort"]
    if a is None:
        return leere_liste("copilot", "copilot", "halter-get-models", "keine_messung", None)
    if a.get("status") in STATUS_NICHT_BERECHTIGT:
        return leere_liste("copilot", "copilot", "halter-get-models", "nicht_berechtigt", fall["gemessen_ms"])
    if a.get("status") != 200 or a.get("form") != "json" or not isinstance(a.get("modelle"), dict):
        return leere_liste("copilot", "copilot", "halter-get-models", "antwort_ungueltig", fall["gemessen_ms"])
    modelle, verworfen, abgeschnitten = [], 0, False
    for name, w in a["modelle"].items():
        if not name_gilt(name):
            verworfen += 1
            continue
        if len(modelle) == MODELLE_MAX:
            abgeschnitten = True
            break
        policy, picker = w.get("policy.state"), w.get("model_picker_enabled")
        if policy is None:
            verf, grund = "nicht_geprueft", "policy_fehlt"
        elif policy == "disabled":
            verf, grund = "nein", "policy_disabled"
        elif policy != "enabled":
            verf, grund = "nein", "policy_anderer"
        elif picker is None:
            verf, grund = "nicht_geprueft", "picker_fehlt"
        elif picker is False:
            verf, grund = "nein", "picker_aus"
        else:
            verf, grund = "ja", None
        stufen = w.get("capabilities.supports.reasoning_effort")
        if stufen is None:
            efforts = []
        elif isinstance(stufen, list):
            efforts = [s for s in STUFEN_HALTER if s in stufen]
        else:
            efforts = None
        modelle.append({"modell": name, "verfuegbar": verf, "grund": grund, "efforts": efforts})
    return {"fassung": 1, "harness": "copilot", "anbieter": "copilot", "quelle": "halter-get-models",
            "stand": "gemessen", "grund": None, "gemessen_ms": fall["gemessen_ms"], "verworfen": verworfen,
            "abgeschnitten": abgeschnitten, "modelle": modelle}


def messung_lokal(fall):
    h, anbieter = fall["harness"], fall["anbieter"]
    v1 = fall["v1_models"]
    if v1.get("status") is None:
        return leere_liste(h, anbieter, "lokal-v1-models", "quelle_nicht_erreichbar", fall["gemessen_ms"])
    if v1["status"] in STATUS_NICHT_BERECHTIGT:
        return leere_liste(h, anbieter, "lokal-v1-models", "nicht_berechtigt", fall["gemessen_ms"])
    koerper = v1.get("koerper")
    if v1["status"] != 200 or not isinstance(koerper, dict) or not isinstance(koerper.get("data"), list):
        return leere_liste(h, anbieter, "lokal-v1-models", "antwort_ungueltig", fall["gemessen_ms"])
    faehig = None
    t = fall.get("api_tags")
    if t and t.get("status") == 200 and isinstance(t.get("koerper"), dict) and isinstance(t["koerper"].get("models"), list):
        faehig = {m["name"]: m.get("capabilities") for m in t["koerper"]["models"]
                  if isinstance(m, dict) and isinstance(m.get("name"), str) and isinstance(m.get("capabilities"), list)}
    modelle, gesehen, verworfen, abgeschnitten = [], set(), 0, False
    for e in koerper["data"]:
        name = e.get("id") if isinstance(e, dict) else None
        if not name_gilt(name) or name in gesehen:
            verworfen += 1
            continue
        if len(modelle) == MODELLE_MAX:
            abgeschnitten = True
            break
        gesehen.add(name)
        caps = faehig.get(name) if faehig is not None else None
        if caps is None:
            verf, grund, efforts = "ja", None, None
        else:
            verf, grund = ("ja", None) if "completion" in caps else ("nein", "kein_chat")
            efforts = DENKEN[h] if "thinking" in caps else OHNE_DENKEN[h]
        modelle.append({"modell": name, "verfuegbar": verf, "grund": grund, "efforts": list(efforts) if efforts is not None else None})
    return {"fassung": 1, "harness": h, "anbieter": anbieter,
            "quelle": "lokal-api-tags" if faehig is not None else "lokal-v1-models", "stand": "gemessen", "grund": None,
            "gemessen_ms": fall["gemessen_ms"], "verworfen": verworfen, "abgeschnitten": abgeschnitten, "modelle": modelle}


def wahl(fall, schema_pruefer):
    lst, jetzt, s = fall["liste"], fall["jetzt_ms"], fall["start"]
    h, modell, effort, worker = s["harness"], s["modell"], s["effort"], s["worker"]
    if modell is None and not worker:
        return {"ergebnis": "start", "modell": None, "effort": None}

    def schlecht(lage):
        if worker:
            code = {"nicht_geprueft": "modellwahl_nicht_geprueft", "keine_waehlbar": "modell_nicht_waehlbar"}.get(lage, lage)
            return {"ergebnis": "abbruch", "exit": 69, "code": "lauf." + code}
        # Rückfall (a): das Modell der Route, sonst das des Starts; ohne Effort-Option, mit passender Grenze der neutrale Effort.
        weg = "neutraler_effort" if s["grenze"] else "ohne_effort"
        m = s["route_modell"] if s["route_modell"] is not None else modell
        hinweis = "modellwahl." + lage
        # Regel „tragfähig“: (a) nach der Tabelle, nie mit `auto`; sonst (b), nie in Lage 1; sonst Ende.
        if A_TRAGFAEHIG.get(h, False) and not fuehrt_auto(modell) and not fuehrt_auto(m):
            return {"ergebnis": "rueckfall", "weg": weg, "modell": m, "hinweis": hinweis}
        if lage != "nicht_geprueft":
            effort_b = NEUTRAL.get(h) if weg == "neutraler_effort" else ("medium" if h == "copilot" else None)
            b = werkbankwahl({"liste": lst, "jetzt_ms": jetzt, "harness": h, "route_modell": s["route_modell"],
                              "effort": effort_b}, schema_pruefer)
            if b["ergebnis"] == "modell":
                return {"ergebnis": "rueckfall", "weg": weg, "modell": b["modell"], "hinweis": hinweis, "wahl": "werkbank"}
        return {"ergebnis": "ende", "code": "modellwahl.kein_waehlbares_modell", "grund": hinweis}

    if (lst is None or liste_fehler(lst, schema_pruefer) is not None or lst["harness"] != h
            or lst["stand"] != "gemessen" or lst["gemessen_ms"] > jetzt or jetzt - lst["gemessen_ms"] > HOECHSTDAUER_MS):
        return schlecht("nicht_geprueft")
    if not any(traegt(e) for e in lst["modelle"]):
        return schlecht("keine_waehlbar")
    e = next((e for e in lst["modelle"] if e["modell"] == modell), None)
    if e is None or not traegt(e):
        return schlecht("modell_nicht_waehlbar")
    if effort is not None and effort != NEUTRAL.get(h) and (e["efforts"] is None or effort not in e["efforts"]):
        return schlecht("effort_nicht_waehlbar")
    return {"ergebnis": "start", "modell": modell, "effort": effort}


def traegt(e):
    """Ein Eintrag ist wählbar mit `ja` und nie, wenn sein Name `auto` als eigenes Glied führt (Abschnitt 4)."""
    return e["verfuegbar"] == "ja" and not fuehrt_auto(e["modell"])


def fuehrt_auto(modell):
    """`auto` als eigenes Glied, in jeder Schreibweise; Glieder trennt TRENNER (Entscheid des Orchestrators, 29.11.2026)."""
    return any(t.lower() == "auto" for t in TRENNER.split(modell))


def werkbankwahl(fall, schema_pruefer):
    """Weg (b): der erste Eintrag in der Reihenfolge der Liste, dessen Start nach Abschnitt 4 wählbar ist; mit Modell der
    Route zählt nur dieses. Sonst kein wählbares Modell."""
    lst = fall["liste"]
    for e in (lst or {}).get("modelle", []) if isinstance(lst, dict) else []:
        if fall["route_modell"] is not None and e["modell"] != fall["route_modell"]:
            continue
        start = {"harness": fall["harness"], "modell": e["modell"], "effort": fall["effort"], "worker": True,
                 "route_modell": fall["route_modell"], "grenze": False}
        if wahl({"liste": lst, "jetzt_ms": fall["jetzt_ms"], "start": start}, schema_pruefer)["ergebnis"] == "start":
            return {"ergebnis": "modell", "modell": e["modell"]}
    return {"ergebnis": "kein_waehlbares_modell", "code": "modellwahl.kein_waehlbares_modell"}


FAEHIGKEITEN_DATEI = HIER / "faehigkeiten.json"
SPALTEN = ("advisor", "subagent_modell", "effort", "schnell", "json_tokens")
VERFUEGBAR = ("ja", "nein", "nicht_belegt")
ANBIETER = re.compile(r"^[a-z0-9][a-z0-9._-]{0,63}$")


def faehigkeiten_pruefen(fehler):
    """faehigkeiten.json nach Abschnitt 10: Fassung 1, je Harness genau `version` und die fünf Spalten, je Spalte genau
    `verfuegbar`, `weg`, `bedingung`; `weg` ist Text genau bei `ja`; `raenge` Ganzzahlen ab 1. Gibt die Tabelle oder None."""
    t = json.loads(FAEHIGKEITEN_DATEI.read_text(encoding="utf-8"))
    if not isinstance(t, dict) or sorted(t) != ["fassung", "harnesses", "raenge", "stand"] or t["fassung"] != 1:
        fehler.append("faehigkeiten.json: Schlüssel oder Fassung falsch")
        return None
    for h, zeile in t["harnesses"].items():
        if not ANBIETER.fullmatch(h) or not isinstance(zeile, dict) or sorted(zeile) != sorted(SPALTEN + ("version",)):
            fehler.append(f"faehigkeiten.json: Zeile {h!r} hat nicht genau version und die fünf Spalten")
            continue
        for s in SPALTEN:
            z = zeile[s]
            if not isinstance(z, dict) or sorted(z) != ["bedingung", "verfuegbar", "weg"] or z["verfuegbar"] not in VERFUEGBAR:
                fehler.append(f"faehigkeiten.json: {h}.{s} hat nicht die Form")
                continue
            if (z["verfuegbar"] == "ja") != isinstance(z["weg"], str):
                fehler.append(f"faehigkeiten.json: {h}.{s}: weg ist Text genau bei ja")
            b = z["bedingung"]
            if b is not None:
                if not isinstance(b, dict) or not set(b) <= {"anbieter", "modelle", "experimentell"} or not b:
                    fehler.append(f"faehigkeiten.json: {h}.{s}: Bedingung hat nicht die Form")
                elif any(not ANBIETER.fullmatch(a) for a in b.get("anbieter", [])) or \
                        any(not NAME.fullmatch(m) for m in b.get("modelle", [])):
                    fehler.append(f"faehigkeiten.json: {h}.{s}: Anbieter oder Modell der Bedingung ohne Form")
    for m, r in t["raenge"].items():
        if not NAME.fullmatch(m) or type(r) is not int or r < 1:
            fehler.append(f"faehigkeiten.json: Rang {m!r} hat nicht die Form")
    return t


def paar_urteil(fall, t):
    """Abschnitt 10: erst das Paar (Fähigkeit, Anbieter, Rang, Paare des Admins), dann die Frage an das Tor mit allen
    Empfängern. Die Frage an das Tor rechnet hier nur die Einträge von `modellklassen` auf einer Cloud-Route nach (Stufe 16a,
    Vertrag start); die volle Regel steht im Vertrag datentor."""
    an, modell, berater = fall["anbieter"], fall["modell"], fall.get("berater")
    empf = [{"anbieter": an, "modell": modell, "rolle": "arbeitet"}]
    if berater is not None:
        def sperre(code, grund):
            return {"ergebnis": "gesperrt", "code": code, "grund": grund}
        if fuehrt_auto(berater):
            return sperre("modellwahl.paar_ungueltig", "auto")
        zeile = t["harnesses"].get(fall["harness"])
        adv = zeile["advisor"] if zeile else None
        if adv is None or adv["verfuegbar"] != "ja":
            return sperre("modellwahl.paar_ungueltig", "advisor_nicht_ja")
        if adv["bedingung"] and "anbieter" in adv["bedingung"] and an not in adv["bedingung"]["anbieter"]:
            return sperre("modellwahl.paar_ungueltig", "anbieter_ohne_advisor")
        r = t["raenge"]
        if modell not in r or berater not in r:
            return sperre("modellwahl.paar_ungueltig", "rang_unbekannt")
        if r[berater] < r[modell]:
            return sperre("modellwahl.paar_ungueltig", "berater_niedriger")
        paare = fall["modellpaare"]
        if not isinstance(paare, list):
            return sperre("modellwahl.paar_nicht_erlaubt", "paare_nicht_lesbar")
        if {"anbieter": an, "arbeitet": modell, "beraet": berater} not in paare:
            return sperre("modellwahl.paar_nicht_erlaubt", "paar_fehlt")
        empf.append({"anbieter": an, "modell": berater, "rolle": "beraet"})
    if fall["kunde"] is not None:
        k = fall["kunde"]["klasse"]
        for e in empf:
            eigen = [x for x in fall["modellklassen"] if x["anbieter"] == e["anbieter"] and x.get("modell") == e["modell"]]
            allg = [x for x in fall["modellklassen"] if x["anbieter"] == e["anbieter"] and "modell" not in x]
            treffer = (eigen or allg)[:1]
            if not treffer or k not in treffer[0]["klassen"]:
                return {"ergebnis": "gesperrt", "code": "start.kunde_route_gesperrt", "grund": "klasse-nicht-fuer-modell"}
    return {"ergebnis": "start", "empfaenger": empf}


def glieder_pruefen(fehler):
    """glieder.json: genau `gesperrt` und `frei`, je eine nicht leere Liste von Texten, kein Name doppelt; jeder Name in
    `gesperrt` führt `auto` als eigenes Glied, keiner in `frei` (Abschnitt 4, Nachtrag 2). Gibt die Zahl der Namen zurück."""
    g = json.loads((HIER / "glieder.json").read_text(encoding="utf-8"))
    if not isinstance(g, dict) or sorted(g) != ["frei", "gesperrt"]:
        fehler.append("glieder.json: Schlüssel nicht genau gesperrt und frei")
        return 0
    alle = []
    for teil, soll in (("gesperrt", True), ("frei", False)):
        werte = g[teil]
        if not isinstance(werte, list) or not werte or not all(isinstance(n, str) for n in werte):
            fehler.append(f"glieder.json: {teil} ist keine nicht leere Liste von Texten")
            continue
        for n in werte:
            if fuehrt_auto(n) != soll:
                fehler.append(f"glieder.json: {n!r} steht in {teil}, nachgerechnet fuehrt_auto {fuehrt_auto(n)}")
        alle.extend(werte)
    for n in sorted({n for n in alle if alle.count(n) > 1}):
        fehler.append(f"glieder.json: {n!r} doppelt")
    return len(alle)


# ---- Freigabe der Modelle und Erkennung (Abschnitt 13, Nachtrag A196) ------------------------------------------------------
ART_FREIGABE = ("freigabe", "wegfall", "wiederkehr", "erkennung")
TAKT_MS = 82_800_000
CODE_ENTFALLEN = "modellwahl.modell_entfallen"
TEXT_ENTFALLEN = ("Diese Modelle bietet der Anbieter nicht mehr an. Sie sind nicht mehr wählbar. Ihre Einstellungen bleiben "
                  "gespeichert und gelten wieder, sobald der Anbieter das Modell wieder anbietet.")
MODELL_FORM = re.compile(r"^[A-Za-z0-9._:/@+-]{1,128}$")


def freigaben_lesen(wert):
    """Die Freigabe als {(anbieter, modell oder None): frei}; None für jede andere Form (dann ist nichts frei)."""
    if not isinstance(wert, list):
        return None
    aus = {}
    for x in wert:
        if not isinstance(x, dict) or not isinstance(x.get("anbieter"), str) or not ANBIETER.fullmatch(x["anbieter"]):
            return None
        felder = set(x) - {"herkunft"}
        if "herkunft" in x and not isinstance(x["herkunft"], str):
            return None
        if felder == {"anbieter", "neue_modelle"} and x["neue_modelle"] in ("sofort", "nach_freigabe"):
            paar, frei = (x["anbieter"], None), x["neue_modelle"] == "sofort"
        elif (felder == {"anbieter", "modell", "freigegeben"} and isinstance(x["modell"], str)
              and MODELL_FORM.fullmatch(x["modell"]) and isinstance(x["freigegeben"], bool)):
            paar, frei = (x["anbieter"], x["modell"]), x["freigegeben"]
        else:
            return None
        if paar in aus:
            return None
        aus[paar] = frei
    return aus


def frei(freigaben, anbieter, modell):
    """Eintrag des Paars, sonst des Anbieters, sonst nach_freigabe; ohne gültige Freigabe nichts."""
    f = freigaben or {}
    if (anbieter, modell) in f:
        return f[(anbieter, modell)]
    return f.get((anbieter, None), False)


def lage_wort(lst, h, modell, effort, jetzt):
    """Die Regel „wählbar“ (Abschnitt 4) als Wort der Lage, ohne Rückfall."""
    if (lst is None or lst["harness"] != h or lst["anbieter"] != ("copilot" if h == "copilot" else "wb-lokal")
            or lst["stand"] != "gemessen" or lst["gemessen_ms"] > jetzt or jetzt - lst["gemessen_ms"] > HOECHSTDAUER_MS):
        return "nicht_geprueft"
    if not any(traegt(e) for e in lst["modelle"]):
        return "keine_waehlbar"
    e = next((e for e in lst["modelle"] if e["modell"] == modell), None)
    if e is None or not traegt(e):
        return "modell_nicht_waehlbar"
    if effort is not None and effort != NEUTRAL.get(h) and (e["efforts"] is None or effort not in e["efforts"]):
        return "effort_nicht_waehlbar"
    return "waehlbar"


def nur_freigegebene(lst, freigaben):
    return dict(lst, modelle=[e for e in lst["modelle"] if frei(freigaben, lst["anbieter"], e["modell"])])


def freigabe_urteil(fall):
    f = freigaben_lesen(fall["freigaben"])
    lst = nur_freigegebene(fall["liste"], f)
    h, effort, jetzt = fall["harness"], fall["effort"], fall["jetzt_ms"]
    werkbank = next((e["modell"] for e in lst["modelle"] if lage_wort(lst, h, e["modell"], effort, jetzt) == "waehlbar"), None)
    return {"lage": lage_wort(lst, h, fall["modell"], effort, jetzt),
            "freigegeben": frei(f, fall["liste"]["anbieter"], fall["modell"]), "werkbank": werkbank}


def entfallen(alt, neu):
    """Je Anbieter die Namen der gemessenen alten Listen, die keine neue Liste nennt; nur, wenn neu je Harness der alten Listen
    eine Liste hat und jede neue Liste gemessen und nicht abgeschnitten ist."""
    aus = []
    for a in sorted({l["anbieter"] for l in alt if l["stand"] == "gemessen"}, key=str.encode):
        alte = [l for l in alt if l["anbieter"] == a and l["stand"] == "gemessen"]
        neue = [l for l in neu if l["anbieter"] == a]
        if not neue or any(l["stand"] != "gemessen" or l["abgeschnitten"] for l in neue):
            continue
        if any(not any(n["harness"] == l["harness"] for n in neue) for l in alte):
            continue
        da = {e["modell"] for l in neue for e in l["modelle"]}
        weg = sorted({e["modell"] for l in alte for e in l["modelle"]} - da, key=str.encode)
        if weg:
            aus.append({"code": CODE_ENTFALLEN, "anbieter": a, "modelle": weg,
                        "gemessen_ms": max(l["gemessen_ms"] for l in neue), "text": TEXT_ENTFALLEN})
    return aus


def wiederkehr_urteil(fall):
    f = freigaben_lesen(fall["freigaben"])
    schritte, vorher = [], []
    for lst in fall["messungen"]:
        schritte.append({"lage": lage_wort(nur_freigegebene(lst, f), fall["harness"], fall["modell"], fall["effort"],
                                           lst["gemessen_ms"] + 1000),
                         "hinweise": entfallen(vorher, [lst])})
        vorher = [lst]
    return {"schritte": schritte}


def erkennung_urteil(fall):
    letzte, jetzt = fall["letzte_ms"], fall["jetzt_ms"]
    if fall["anlass"] in ("start", "anfrage"):
        return {"faellig": True}
    return {"faellig": letzte is None or letzte > jetzt or jetzt - letzte >= TAKT_MS}


def freigabe_listen(fall):
    """Alle Listen eines Falls zur Freigabe, jede muss gelten."""
    art = fall["art"]
    if art == "freigabe":
        return [fall["liste"]]
    if art == "wegfall":
        return fall["alt"] + fall["neu"]
    if art == "wiederkehr":
        return fall["messungen"]
    return []


def freigabe_pruefen(fall, erw, name, fehler, pruefer):
    """Ein Fall zur Freigabe und Erkennung: gültige Listen, Pflichtfälle über die Namen, die Rechnung."""
    for lst in freigabe_listen(fall):
        f = liste_fehler(lst, pruefer)
        if f is not None:
            fehler.append(f"{name}: Liste ungültig: {f}")
    art = fall["art"]
    ist = {"freigabe": freigabe_urteil, "wegfall": lambda x: {"hinweise": entfallen(x["alt"], x["neu"])},
           "wiederkehr": wiederkehr_urteil, "erkennung": erkennung_urteil}[art](fall)
    if ist != erw:
        fehler.append(f"{name}: nachgerechnet {json.dumps(ist, ensure_ascii=False)[:300]}")


# Die Pflichtfälle des Nachtrags A196 (Abschnitt 13): jeder Name muss als Fall stehen.
PFLICHT_FREIGABE = ("freigabe-neu-nach-freigabe", "freigabe-neu-sofort", "freigabe-ohne-eintrag",
                    "freigabe-modell-sperrt-trotz-sofort", "freigabe-modell-frei-trotz-nach-freigabe",
                    "freigabe-gleiches-modell-anderer-anbieter", "wegfall-modell-weg", "wiederkehr-freigabe-gilt-wieder",
                    "wiederkehr-sperre-gilt-wieder", "erkennung-start", "erkennung-anfrage-sofort", "erkennung-takt-faellig",
                    "freigabe-erststart-modell-waehlbar", "freigabe-erststart-neues-modell-nicht")


def main():
    try:
        import jsonschema
        schema = json.loads(SCHEMA_DATEI.read_text(encoding="utf-8"))
        jsonschema.Draft202012Validator.check_schema(schema)
        pruefer = jsonschema.Draft202012Validator(schema)
    except ImportError:
        if "--ohne-schema" not in sys.argv[1:]:
            print("pruefen.py: das Modul jsonschema fehlt, das Schema wäre ungeprüft; Exit 2 "
                  "(mit --ohne-schema bewusst ohne Schema prüfen)", file=sys.stderr)
            return 2
        pruefer = None
    fehler, zahl = [], 0
    tabelle = faehigkeiten_pruefen(fehler)
    # Die Fälle der Art `paar` stehen nur in faelle-paar/ und erwartet-paar/, alle anderen nur in faelle/ und erwartet/
    # (Abschnitt 7).
    paare = 0
    alle = []
    frei_zahl = 0
    for zusatz in ("", "-paar", "-freigabe"):
        faelle = {p.name for p in (HIER / f"faelle{zusatz}").glob("*.json")}
        erwartet = {p.name for p in (HIER / f"erwartet{zusatz}").glob("*.json")}
        for name in sorted(faelle ^ erwartet):
            fehler.append(f"{name}: ohne Gegenstück")
        alle.extend((zusatz, name) for name in sorted(faelle & erwartet))
    for zusatz, name in alle:
        fall = json.loads((HIER / f"faelle{zusatz}" / name).read_text(encoding="utf-8"))
        erw = json.loads((HIER / f"erwartet{zusatz}" / name).read_text(encoding="utf-8"))
        art = fall.get("art")
        if (art == "paar") != (zusatz == "-paar") or (art in ART_FREIGABE) != (zusatz == "-freigabe"):
            fehler.append(f"{name}: Art {art!r} im falschen Ordner")
            continue
        if art == "paar":
            paare += 1
        elif art in ART_FREIGABE:
            frei_zahl += 1
            freigabe_pruefen(fall, erw, name, fehler, pruefer)
            continue
        else:
            zahl += 1
        if art == "messung":
            ist = messung_copilot(fall) if fall["harness"] == "copilot" else messung_lokal(fall)
            f = liste_fehler(erw["liste"], pruefer)
            if f is not None:
                fehler.append(f"{name}: erwartete Liste gilt nicht: {f}")
            if ist != erw["liste"]:
                fehler.append(f"{name}: nachgerechnet {json.dumps(ist)[:300]}")
        elif art == "liste":
            f = liste_fehler(fall["liste"], pruefer)
            ist = {"gueltig": True} if f is None else {"gueltig": False, "code": "modellwahl.liste_ungueltig"}
            if ist != erw:
                fehler.append(f"{name}: nachgerechnet {ist} ({f})")
        elif art == "wahl":
            ist = wahl(fall, pruefer)
            if ist != erw:
                fehler.append(f"{name}: nachgerechnet {ist}")
        elif art == "werkbankwahl":
            if fall["liste"] is not None and liste_fehler(fall["liste"], pruefer) is not None:
                fehler.append(f"{name}: Liste ungültig")
            ist = werkbankwahl(fall, pruefer)
            if ist != erw:
                fehler.append(f"{name}: nachgerechnet {ist}")
        elif art == "paar":
            ist = paar_urteil(fall, tabelle) if tabelle is not None else None
            if ist != erw:
                fehler.append(f"{name}: nachgerechnet {ist}")
        else:
            fehler.append(f"{name}: Art unbekannt")
    namen = glieder_pruefen(fehler)
    vorhanden = {n.removesuffix(".json") for z, n in alle if z == "-freigabe"}
    for pflicht in PFLICHT_FREIGABE:
        if pflicht not in vorhanden:
            fehler.append(f"{pflicht}: Pflichtfall zur Freigabe fehlt (Abschnitt 13)")
    print(f"{zahl} Fälle, {paare} Fälle der Art paar, {frei_zahl} Fälle zur Freigabe, glieder.json mit {namen} Namen, "
          f"{len(fehler)} Fehler, "
          f"Schema {'geprüft' if pruefer else 'NICHT geprüft (--ohne-schema, jsonschema fehlt)'}")
    for zeile in fehler:
        print(f"  FEHLER {zeile}")
    return 1 if fehler else 0


if __name__ == "__main__":
    sys.exit(main())
