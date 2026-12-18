#!/usr/bin/env python3
"""Prüft die sichtbaren Fälle des Vertrags `uebergang`.

Aufruf: <python mit jsonschema> -I -B rust/spec/uebergang/pruefen.py
Ohne jsonschema endet es mit Exit 2 und einer Zeile auf stderr; mit --ohne-schema prüft es bewusst ohne Schema, meldet das
Schema als nicht geprüft und endet mit Exit 0 nur bei 0 Fehlern.

Geprüft wird: Paarung faelle/erwartet, jeder Fall gegen das Schema `fall`, jede Erwartung der Formen klassendatei, ist-stand,
rechnen und pruefen gegen die Referenz (referenz.py) neu gerechnet, Regeldatei, Klassenstand, Befunde und Ordnerzeilen jeder
Erwartung gegen das Schema, das Schema der Klassendatei gegen die Referenz (gültig heißt vom Schema angenommen, ein Grund der
Form heißt vom Schema abgelehnt), die Bytes der Regeldatei gegen ihren Hash, und jede Regel U1 bis U13 hat mindestens einen
Fall. Die Formen aufruf und ablauf tragen `gebaut: true`; für sie prüft es nur die Form der Schritte (sie laufen in crates/uebergang/tests/ablauf.rs).
Exit 0, wenn jeder prüfbare Punkt stimmt.
"""
import json
import sys
from pathlib import Path

HIER = Path(__file__).resolve().parent
sys.path.insert(0, str(HIER))
import referenz as R  # noqa: E402

REGELN = [f"U{i}" for i in range(1, 14)]
# Gründe, die schon das Schema erkennt; die übrigen brauchen die Einstellungen (Klassen, Kunden, Rang).
SCHEMA_GRUENDE = {"form", "fassung", "altklassen-unvollstaendig", "pfad-form", "pfad-gesperrt"}
ZUSTAENDE = {"wie-vorher", "wie-am-start", "fehlt", "geaendert"} | {f"wie-nach-{i}" for i in range(1, 10)}
VORHER = {"sperre-anlegen", "regeln-aendern", "notiz-aendern", "notiz-loeschen", "kaputt-anlegen", "leserecht-entziehen"}


def streng(text):
    def paare(liste):
        obj = {}
        for k, v in liste:
            if k in obj:
                raise ValueError(f"doppelter Schlüssel {k}")
            obj[k] = v
        return obj
    return json.loads(text, object_pairs_hook=paare)


def neu_rechnen(f):
    """Dieselbe Rechnung wie der Fallbauer, unabhängig von dessen Datei."""
    vg = R.vorgabe_lesen(f["vorgabe"])
    form = f["form"]
    if form == "klassendatei":
        try:
            obj = streng(f["text"]) if "text" in f else f["klassendatei"]
            R.klassendatei_pruefen(obj, vg)
            return {"exit": 0, "gueltig": True, "grund": None}
        except (ValueError, R.Unlesbar):
            return {"exit": 3, "gueltig": False, "grund": "unlesbar"}
        except R.Ungueltig as x:
            return {"exit": 5, "gueltig": False, "grund": str(x)}
    if form == "ist-stand":
        k = R.klassendatei_pruefen(f["klassendatei"], vg)
        try:
            return {"exit": 0, "gelesen": R.ist_lesen(f["ist"], vg, k)}
        except R.Unlesbar:
            return {"exit": 3, "gelesen": None}
    if form == "rechnen":
        k = R.klassendatei_pruefen(f["klassendatei"], vg)
        ist = R.ist_lesen(f["ist"], vg, k) if f["ist"] is not None else None
        r = R.rechnen(vg, k, ist, f["einheiten"])
        return {"exit": 5 if r["blockiert"] else 0, **r}
    if form == "pruefen":
        r = R.pruefen(vg, f["alt"], f["jetzt"], f["regeldatei"], f["klassenstand"], f.get("ist"))
        return {"exit": 0 if r["ok"] else 7, **r}
    return {"gebaut": True, "schritte": f["schritte"]}


def main():
    fehler = []
    faelle = {p.name: p for p in (HIER / "faelle").glob("*.json")}
    erwartet = {p.name: p for p in (HIER / "erwartet").glob("*.json")}
    for n in sorted(set(faelle) ^ set(erwartet)):
        fehler.append(f"{n}: ohne Gegenstück")
    schema = json.loads((HIER / "uebergang.schema.json").read_text(encoding="utf-8"))
    try:
        import jsonschema
        jsonschema.Draft202012Validator.check_schema(schema)

        def gilt(obj, teil):
            return jsonschema.Draft202012Validator({**schema, "$ref": f"#/$defs/{teil}"}).is_valid(obj)
        schema_stand = "geprüft"
    except ImportError:
        if "--ohne-schema" not in sys.argv[1:]:
            print("pruefen.py: das Modul jsonschema fehlt, das Schema wäre ungeprüft; Exit 2 "
                  "(mit --ohne-schema bewusst ohne Schema prüfen)", file=sys.stderr)
            return 2
        gilt = None
        schema_stand = "NICHT geprüft (--ohne-schema, jsonschema fehlt)"
    abdeckung = {r: 0 for r in REGELN}
    zahl = {}
    for name in sorted(set(faelle) & set(erwartet)):
        try:
            f = streng(faelle[name].read_text(encoding="utf-8"))
            e = streng(erwartet[name].read_text(encoding="utf-8"))
        except ValueError as x:
            fehler.append(f"{name}: kein JSON ({x})")
            continue
        form = f.get("form")
        zahl[form] = zahl.get(form, 0) + 1
        for r in f.get("regel", []):
            if r in abdeckung:
                abdeckung[r] += 1
            else:
                fehler.append(f"{name}: Regel {r} unbekannt")
        if gilt and not gilt(f, "fall"):
            fehler.append(f"{name}: Fall verletzt das Schema fall")
        try:
            soll = neu_rechnen(f)
        except (R.Ungueltig, R.Unlesbar, KeyError, ValueError) as x:
            fehler.append(f"{name}: Referenz scheitert ({type(x).__name__}: {x})")
            continue
        if soll != e:
            fehler.append(f"{name}: Erwartung weicht von der Referenz ab")
        if form in ("aufruf", "ablauf"):
            if f.get("gebaut") is not True:
                fehler.append(f"{name}: Form {form} braucht gebaut: true")
            for i, s in enumerate(f.get("schritte", []), 1):
                if not isinstance(s.get("aufruf"), list) or s.get("exit") not in (0, 2, 3, 5, 6, 7):
                    fehler.append(f"{name}: Schritt {i} ohne aufruf oder mit unbekanntem Exit")
                if s.get("vorher") is not None and s["vorher"] not in VORHER:
                    fehler.append(f"{name}: Schritt {i}: vorher {s['vorher']!r} unbekannt")
                for k, v in s.get("zustand", {}).items():
                    if v not in ZUSTAENDE:
                        fehler.append(f"{name}: Schritt {i}: Zustand {k}={v!r} unbekannt")
            continue
        if not gilt:
            continue
        if form == "klassendatei" and "klassendatei" in f:
            angenommen = gilt(f["klassendatei"], "klassendatei")
            if e["gueltig"] and not angenommen:
                fehler.append(f"{name}: Schema lehnt eine gültige Klassendatei ab")
            if e["grund"] in SCHEMA_GRUENDE and angenommen:
                fehler.append(f"{name}: Schema nimmt eine Klassendatei mit Grund {e['grund']} an")
        if form == "ist-stand" and gilt(f["ist"], "ist_stand") != (e["exit"] == 0):
            fehler.append(f"{name}: Schema des Ist-Stands widerspricht der Referenz")
        if form == "rechnen":
            for teil, obj in (("regeldatei", e["regeldatei"]), ("klassenstand", e["klassenstand"])):
                if not gilt(obj, teil):
                    fehler.append(f"{name}: {teil} verletzt das Schema")
            if not gilt(f["klassendatei"], "klassendatei"):
                fehler.append(f"{name}: Klassendatei des Falls verletzt das Schema")
            for b in e["befunde"]:
                if not gilt(b, "befund"):
                    fehler.append(f"{name}: Befund verletzt das Schema")
            for o in e["ordner"]:
                if not gilt(o, "ordnerzeile"):
                    fehler.append(f"{name}: Ordnerzeile verletzt das Schema")
            if e["regeln_sha256"] != R.sha256(R.datei_bytes(e["regeldatei"])):
                fehler.append(f"{name}: regeln_sha256 passt nicht zu den Bytes der Regeldatei")
            if e["klassenstand"]["regeln_sha256"] != e["regeln_sha256"]:
                fehler.append(f"{name}: Klassenstand nennt eine andere Regeldatei")
        if form == "pruefen":
            if f.get("ist") is not None and not gilt(f["ist"], "ist_stand"):
                fehler.append(f"{name}: Ist-Stand verletzt das Schema ist_stand")
            teil = {k: e[k] for k in ("ok", "stand_passt", "fehlend", "zusaetzlich", "geaendert", "klasse_abweichend", "unter_ist")}
            if not gilt({**teil, "journal": "fertig"}, "check_ausgabe"):
                fehler.append(f"{name}: Ausgabe des Prüfbefehls verletzt das Schema")
    for r, n in abdeckung.items():
        if n == 0:
            fehler.append(f"{r}: kein Fall")
    print(f"Fälle: {sum(zahl.values())} ({', '.join(f'{k} {v}' for k, v in sorted(zahl.items()))}); Schema: {schema_stand}")
    for x in fehler:
        print("FEHLER", x)
    print(f"{len(fehler)} Fehler")
    return 1 if fehler else 0


if __name__ == "__main__":
    sys.exit(main())
