#!/usr/bin/env python3
"""Prüft den Nachtrag „Pseudonym zu einer Kennung für brain_mensch“: Schema, Fälle, Neubau, Kette, Bildung, Gegenproben.

Aufruf: <python mit jsonschema> -I -B rust/spec/stelle/fassung2/pseudonym/pruefen.py
Ohne jsonschema endet es mit Exit 2 und einer Zeile auf stderr. Mit --ohne-schema prüft es bewusst ohne Schema; die
Ausgabe sagt dann, dass das Schema NICHT geprüft ist.

Was es prüft:
1. Schema gültig, jeder Fall dagegen gültig, jede Zeile (gelesen aus `text`) gegen `zeile_abgelehnt`.
2. Neubau aus bau_faelle.py gleich der Platte, Wert und Bytes.
3. Kette je Fall: erste Zeile mit `vorher` 64 Nullen, jede `sha256` ist der Hash von `text`, `vorher` der nächsten Zeile
   ist dieser Hash, `text` ist RFC 8785, `ende` stimmt.
4. Die Bildung des Pseudonyms in bau_faelle.py gegen die Vektoren von Vertrag 9 (`../../../personenbezug/faelle/pseudonym.json`).
5. Jede Gegenprobe G1 bis G10 ändert mindestens einen Fall.
6. Ein Fall mit `admins` (Abschnitt 5a): jedes Pseudonym von `dienst` ist die Antwort eines Schritts der Art `kern`, jedes
   von `braind` die eines Schritts der Art `brain_mensch`; beide Wege haben je Konto genau einen Admin und kein gemeinsames
   Pseudonym; ein Name ohne Konto hat keinen Schritt.
"""
import hashlib
import importlib.util
import json
import sys
from pathlib import Path

HIER = Path(__file__).resolve().parent
GEGENPROBEN = ["G1", "G2", "G3", "G4", "G5", "G6", "G7", "G8", "G9", "G10"]
VEKTOREN = HIER.parent.parent.parent / "personenbezug" / "faelle" / "pseudonym.json"


def bau_laden():
    spec = importlib.util.spec_from_file_location("pseudonym_bau", HIER / "bau_faelle.py")
    modul = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(modul)
    return modul


class Doppelt(Exception):
    pass


def paare(liste):
    namen = [k for k, _ in liste]
    if len(set(namen)) != len(namen):
        raise Doppelt()
    return dict(liste)


def streng(text):
    try:
        return json.loads(text, object_pairs_hook=paare)
    except (ValueError, Doppelt) as e:
        raise ValueError(f"kein strenges JSON: {e}") from e


def admins_pruefen(name, fall):
    """Punkt 6: die Admins eines Falls gegen seine Schritte."""
    a, fehler = fall["admins"], []
    antworten = {"kern": [], "brain_mensch": []}
    gefragt = set()
    for s in fall.get("schritte", []):
        antwort = s.get("erwartet", {}).get("antwort", {})
        if s.get("aufrufer") in antworten and antwort.get("ok") is True:
            antworten[s["aufrufer"]].append(antwort["pseudonym"])
        if isinstance(s.get("eingabe"), dict):
            gefragt.add(s["eingabe"].get("kennung"))
    bekannt = [n for n in a["liste"] if n in a["konten"]]
    for nutzer, art in (("dienst", "kern"), ("braind", "brain_mensch")):
        if a[nutzer] != antworten[art]:
            fehler.append(f"{name}: admins {nutzer} ist nicht die Folge der Antworten an {art}")
        if len(a[nutzer]) != len(bekannt):
            fehler.append(f"{name}: admins {nutzer} hat nicht je Konto einen Admin")
    if set(a["dienst"]) & set(a["braind"]):
        fehler.append(f"{name}: admins mit demselben Pseudonym auf beiden Wegen")
    for n in a["liste"]:
        if n not in a["konten"] and n in gefragt:
            fehler.append(f"{name}: der Name {n} ohne Konto wurde gefragt")
    if set(gefragt) != {a["konten"][n] for n in bekannt}:
        fehler.append(f"{name}: die Schritte fragen andere Kennungen als die Konten der Liste")
    return fehler


def main():
    ohne = "--ohne-schema" in sys.argv[1:]
    pruefer = None
    try:
        import jsonschema
        schema = json.loads((HIER / "pseudonym.schema.json").read_text(encoding="utf-8"))
        jsonschema.Draft202012Validator.check_schema(schema)
        defs = schema["$defs"]

        def pruefer(ref):
            return jsonschema.Draft202012Validator({"$ref": "#/$defs/" + ref, "$defs": defs})
    except ImportError:
        if not ohne:
            print("pruefen.py: das Modul jsonschema fehlt, das Schema wäre ungeprüft; Exit 2 "
                  "(mit --ohne-schema bewusst ohne Schema prüfen)", file=sys.stderr)
            return 2

    bau = bau_laden()
    fehler = []
    platte = {}
    for datei in sorted((HIER / "faelle").glob("*.json")):
        try:
            platte[f"faelle/{datei.name}"] = streng(datei.read_text(encoding="utf-8"))
        except ValueError as e:
            fehler.append(f"faelle/{datei.name}: {e}")

    neu_fehler, neu = bau.bauen()
    fehler += [f"Neubau: {f}" for f in neu_fehler]
    for name in sorted(set(neu) ^ set(platte)):
        fehler.append(f"{name}: steht nur im Neubau oder nur auf der Platte")
    for name in sorted(set(neu) & set(platte)):
        if json.dumps(neu[name], sort_keys=True) != json.dumps(platte[name], sort_keys=True):
            fehler.append(f"{name}: weicht vom Neubau ab")
        elif (HIER / name).read_text(encoding="utf-8") != bau.text_json(neu[name]):
            fehler.append(f"{name}: Bytes weichen vom Neubau ab")

    schritte = zeilen = 0
    p_fall = pruefer("fall") if pruefer else None
    p_zeile = pruefer("zeile_abgelehnt") if pruefer else None
    for name, fall in sorted(platte.items()):
        if p_fall:
            for f in p_fall.iter_errors(fall):
                fehler.append(f"{name}: Schema: {f.message}")
        vorher, n = "0" * 64, 0
        for i, s in enumerate(fall.get("schritte", [])):
            schritte += 1
            for z in s.get("erwartet", {}).get("zeilen", []):
                zeilen += 1
                try:
                    obj = streng(z["text"])
                except ValueError as e:
                    fehler.append(f"{name} Schritt {i + 1}: {e}")
                    continue
                if bau.jcs(obj) != z["text"]:
                    fehler.append(f"{name} Schritt {i + 1}: Zeile nicht in RFC 8785")
                if obj.get("vorher") != vorher:
                    fehler.append(f"{name} Schritt {i + 1}: vorher bricht die Kette")
                if hashlib.sha256(z["text"].encode()).hexdigest() != z["sha256"]:
                    fehler.append(f"{name} Schritt {i + 1}: sha256 passt nicht zur Zeile")
                if p_zeile:
                    for f in p_zeile.iter_errors(obj):
                        fehler.append(f"{name} Schritt {i + 1}: Zeile: {f.message}")
                vorher, n = z["sha256"], n + 1
        ende = fall.get("ende", {})
        if ende.get("zeilen") != n or ende.get("letzte") != (vorher if n else None):
            fehler.append(f"{name}: ende passt nicht zur Kette")
        if "admins" in fall:
            fehler += admins_pruefen(name, fall)

    vektoren = json.loads(VEKTOREN.read_text(encoding="utf-8"))["vektoren"]
    for v in vektoren:
        if bau.pseudonym(v["schluessel"], v["geheimnis"]) != v["pseudonym"]:
            fehler.append(f"Bildung weicht von Vertrag 9 ab ({v.get('herkunft')})")

    for g in GEGENPROBEN:
        _, mut = bau.bauen(mutant=g)
        if all(json.dumps(mut.get(n), sort_keys=True) == json.dumps(neu[n], sort_keys=True) for n in neu):
            fehler.append(f"Gegenprobe {g} ändert keinen Fall (blind)")

    if fehler:
        for f in fehler:
            print(f"pruefen.py: {f}", file=sys.stderr)
        print(f"pruefen.py: {len(fehler)} Fehler")
        return 1
    stand = "Schema geprüft" if pruefer else "Schema NICHT geprüft"
    print(f"pruefen.py: {len(neu)} Fälle, {schritte} Schritte, {zeilen} Zeilen, {len(vektoren)} Vektoren aus Vertrag 9, "
          f"{len(GEGENPROBEN)} Gegenproben, 0 Fehler, {stand}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
