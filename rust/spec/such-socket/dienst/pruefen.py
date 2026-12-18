#!/usr/bin/env python3
"""Prüft den Nachtrag „Anfrage des Dienstes“: Schema, Fälle gegen Schema, Neubau gegen die Platte, Gegenproben.

Aufruf: <python mit jsonschema> -I -B rust/spec/such-socket/dienst/pruefen.py
Ohne jsonschema endet es mit Exit 2 und einer Zeile auf stderr. Mit --ohne-schema prüft es bewusst ohne Schema; die
Ausgabe sagt dann, dass das Schema NICHT geprüft ist.

Die Referenz und die Gegenproben stehen in bau_faelle.py; dieses Skript lädt es als Modul. Jede Gegenprobe G1 bis G8
muss mindestens eine Erwartung ändern, sonst ist sie blind und die Prüfung rot. `darf` in bau_faelle.py muss Zeichen für
Zeichen der Funktion `darf` in ../bauen.py (Vertrag 4) gleichen. Zusätzlich baut es aus jeder Soll-Antwort
der Betriebsart Dienst eine Antwort, wie braind sie bekäme, und prüft sie gegen `antwort_dienst`; dazu das Beispiel aus
README.md, Abschnitt 6, und Gegenbeispiele, die das Schema ablehnen muss.
"""
import importlib.util
import json
import re
import sys
from pathlib import Path

HIER = Path(__file__).resolve().parent
GEGENPROBEN = ["G1", "G2", "G3", "G4", "G5", "G6", "G7", "G8"]


def bau_laden():
    spec = importlib.util.spec_from_file_location("dienst_bau", HIER / "bau_faelle.py")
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


def antwort_aus_soll(soll, id_):
    """Eine Antwort an braind, wie sie zu einer Soll-Antwort der Betriebsart Dienst passt."""
    hits = []
    for rel in soll["rels_menge"]:
        f = soll["felder"][rel]
        hits.append({"rel": rel, "score": 1.0, **f})
    return {"fallback": soll["fallback"], "gesperrt": soll["gesperrt"], "hits": hits, "id": id_}


def quelle_darf(text):
    m = re.search(r"^def darf\(.*?(?=^\S)", text, re.S | re.M)
    return m.group(0).rstrip() if m else None


def readme_beispiel():
    text = (HIER / "README.md").read_text(encoding="utf-8")
    m = re.search(r"\*\*Antwort auf `search` an den Peer `braind`:\*\*\n\n```\n(.*?)\n```", text, re.S)
    return json.loads(m.group(1)) if m else None


def main():
    ohne = "--ohne-schema" in sys.argv[1:]
    pruefer = None
    try:
        import jsonschema
        schema = json.loads((HIER / "dienst.schema.json").read_text(encoding="utf-8"))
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
    for teil in ("faelle", "erwartet"):
        for datei in sorted((HIER / teil).glob("*.json")):
            try:
                platte[f"{teil}/{datei.name}"] = streng(datei.read_text(encoding="utf-8"))
            except ValueError as e:
                fehler.append(f"{teil}/{datei.name}: {e}")

    neu_fehler, neu = bau.bauen()
    fehler += [f"Neubau: {f}" for f in neu_fehler]
    for name in sorted(set(neu) ^ set(platte)):
        fehler.append(f"{name}: steht nur im Neubau oder nur auf der Platte")
    for name in sorted(set(neu) & set(platte)):
        if json.dumps(neu[name], sort_keys=True) != json.dumps(platte[name], sort_keys=True):
            fehler.append(f"{name}: weicht vom Neubau ab")
        elif (HIER / name).read_text(encoding="utf-8") != bau.text_json(neu[name]):
            fehler.append(f"{name}: Bytes weichen vom Neubau ab")

    antworten = 0
    if pruefer:
        p_fall, p_erw, p_antwort = pruefer("fall"), pruefer("erwartet"), pruefer("antwort_dienst")
        for name, obj in sorted(platte.items()):
            p = p_fall if name.startswith("faelle/") else p_erw
            for f in p.iter_errors(obj):
                fehler.append(f"{name}: Schema: {f.message}")
            if name.startswith("erwartet/"):
                for i, soll in enumerate(obj.get("responses", [])):
                    if "felder" in soll:
                        antworten += 1
                        for f in p_antwort.iter_errors(antwort_aus_soll(soll, i + 1)):
                            fehler.append(f"{name}: Antwort {i + 1} gegen antwort_dienst: {f.message}")
        beispiel = readme_beispiel()
        if beispiel is None:
            fehler.append("README.md: Beispiel der Antwort an braind nicht gefunden")
        else:
            for f in p_antwort.iter_errors(beispiel):
                fehler.append(f"README.md, Beispiel: {f.message}")
            # Gegenbeispiele: jedes muss das Schema ablehnen.
            h = beispiel["hits"][0]
            gegen = {
                "Antwort ohne gesperrt": {k: v for k, v in beispiel.items() if k != "gesperrt"},
                "Treffer ohne klasse": {**beispiel, "hits": [{k: v for k, v in h.items() if k != "klasse"}]},
                "Treffer ohne space": {**beispiel, "hits": [{k: v for k, v in h.items() if k != "space"}]},
                "abgeloest_durch als Text": {**beispiel, "hits": [{**h, "abgeloest_durch": [h["abgeloest_durch"][0]["rel"]]}]},
                "Nachfolger ohne klasse": {**beispiel, "hits": [{**h, "abgeloest_durch": [
                    {k: v for k, v in h["abgeloest_durch"][0].items() if k != "klasse"}]}]},
                "Nachfolger mit Titel": {**beispiel, "hits": [{**h, "abgeloest_durch": [
                    {**h["abgeloest_durch"][0], "title": "x"}]}]},
                "Treffer mit grund": {**beispiel, "hits": [{**h, "grund": "klasse-ueber-route"}]},
                "kunde als Anzeigename": {**beispiel, "hits": [{**h, "kunde": "Beispiel GmbH"}]},
            }
            for was, obj in gegen.items():
                if p_antwort.is_valid(obj):
                    fehler.append(f"Schema nimmt ein Gegenbeispiel an: {was}")

    eigen = quelle_darf((HIER / "bau_faelle.py").read_text(encoding="utf-8"))
    vier = quelle_darf((HIER.parent / "bauen.py").read_text(encoding="utf-8"))
    if eigen is None or vier is None or eigen != vier:
        fehler.append("darf in bau_faelle.py gleicht nicht darf in ../bauen.py")

    for g in GEGENPROBEN:
        _, mut = bau.bauen(mutant=g)
        geaendert = [n for n in neu if json.dumps(mut.get(n), sort_keys=True) != json.dumps(neu[n], sort_keys=True)]
        if not geaendert:
            fehler.append(f"Gegenprobe {g} ändert keine Erwartung (blind)")

    faelle = sum(1 for n in neu if n.startswith("faelle/"))
    if fehler:
        for f in fehler:
            print(f"pruefen.py: {f}", file=sys.stderr)
        print(f"pruefen.py: {len(fehler)} Fehler")
        return 1
    stand = "Schema geprüft" if pruefer else "Schema NICHT geprüft"
    print(f"pruefen.py: {faelle} Fälle, {antworten} Antworten an braind, {len(GEGENPROBEN)} Gegenproben, 0 Fehler, {stand}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
