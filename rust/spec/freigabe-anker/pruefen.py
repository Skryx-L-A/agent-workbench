#!/usr/bin/env python3
"""Prüft die sichtbaren Fälle des Vertrags Freigabe-Anker.

Aufruf: python3 -I rust/spec/freigabe-anker/pruefen.py
Geprüft wird:
- Paarung faelle/erwartet, Dateinamen, Pflichtfelder, `gebaut` ist false;
- jede Erwartung gegen das Referenzmodell (`referenz.py`), das die Prüfreihenfolgen des README nachrechnet;
- die Pflichtfälle des Auftrags (README, Abschnitt 11.3): je Marke mindestens ein Fall;
- die Codes: jeder Code der Tabelle in Abschnitt 10 kommt in einer Erwartung vor, und jede Erwartung nennt nur Codes der Tabelle;
- der Mutationskatalog (`mutanten.json`, Abschnitt 12): jede Kennung steht im README, jeder genannte Fall besteht, und jeder
  genannte Fall bekommt mit dem Mutanten im Referenzmodell ein anderes Ergebnis;
- die Außentests: Ausgangslage, Handlung, Beleg und Erwartung sind da;
- das Schema des Ankerstamms (`ankerstamm.schema.json`, OPEN 12): seine Felder sind die des Modells, und jedes Beispiel aus
  `ankerstamm-beispiele.json` bekommt vom Schema das Urteil, das dort steht. Geprüft mit einem kleinen Prüfer für genau die
  Schlüsselwörter, die das Schema benutzt; ein anderes Schlüsselwort ist ein Fehler.
Erst mit dem Bau prüfbar: alles am echten Programm; jeder Fall trägt darum `gebaut: false`.
Exit 0, wenn jeder Punkt stimmt, sonst 1.
"""
import json
import re
import sys
from pathlib import Path

HIER = Path(__file__).resolve().parent
sys.path.insert(0, str(HIER))
import referenz  # noqa: E402

PROGRAMME = {"dienst", "start", "ausroller", "client", "pruefbefehl", "aussen"}
PLATTFORMEN = {"linux", "windows", "macos", "alle"}
PFLICHT = {"N1", "N2", "PATH", "HEIM", "SIGNATUR", "RUECKSCHRITT", "BESITZER"}
NAME = re.compile(r"^[a-z0-9][a-z0-9-]{0,80}$")


def lesen(pfad):
    def paare(liste):
        obj = {}
        for k, v in liste:
            if k in obj:
                raise ValueError("doppelter Schlüssel " + k)
            obj[k] = v
        return obj

    return json.loads(pfad.read_text(encoding="utf-8"), object_pairs_hook=paare)


def codes_aus_readme(text):
    teil = text.split("## 10. Codes", 1)[1].split("\n## ", 1)[0]
    return set(re.findall(r"^\| `(anker\.[a-z_]+)` \|", teil, flags=re.M))


def codes_in(erw):
    if "codes" in erw:
        return set(erw["codes"])
    if "antwort" in erw:
        c = erw["antwort"].get("code")
        out = {c} if c else set()
        out |= {z.split(":", 1)[1] for z in erw["zeilen"] if ":" in z}
        return out
    c = erw.get("code")
    out = {c} if c else set()
    out |= {z.split(":", 1)[1] for z in erw.get("zeilen", []) if ":" in z}
    return out


SCHEMA_WOERTER = {"$schema", "$id", "$ref", "$defs", "title", "description", "type", "const", "enum", "required",
                  "properties", "additionalProperties", "propertyNames", "items", "minLength", "pattern", "minimum",
                  "maximum"}


def schema_gilt(wert, schema, wurzel):
    """True, wenn `wert` das Schema erfüllt (JSON Schema 2020-12, nur die Wörter aus SCHEMA_WOERTER)."""
    unbekannt = set(schema) - SCHEMA_WOERTER
    if unbekannt:
        raise ValueError("Schlüsselwort nicht unterstützt: " + ", ".join(sorted(unbekannt)))
    if "$ref" in schema:
        ziel = wurzel
        for teil in schema["$ref"].removeprefix("#/").split("/"):
            ziel = ziel[teil]
        if not schema_gilt(wert, ziel, wurzel):
            return False
    typen = {"object": dict, "array": list, "string": str, "boolean": bool}
    t = schema.get("type")
    if t == "integer":
        if isinstance(wert, bool) or not isinstance(wert, int):
            return False
    elif t is not None and (not isinstance(wert, typen[t]) or (t != "boolean" and isinstance(wert, bool))):
        return False
    if "const" in schema and (wert != schema["const"] or type(wert) is not type(schema["const"])):
        return False
    if "enum" in schema and wert not in schema["enum"]:
        return False
    if isinstance(wert, str):
        if len(wert) < schema.get("minLength", 0):
            return False
        if "pattern" in schema and not re.search(schema["pattern"], wert):
            return False
    if isinstance(wert, int) and not isinstance(wert, bool):
        if wert < schema.get("minimum", wert) or wert > schema.get("maximum", wert):
            return False
    if isinstance(wert, list) and "items" in schema:
        if not all(schema_gilt(v, schema["items"], wurzel) for v in wert):
            return False
    if isinstance(wert, dict):
        if not set(schema.get("required", [])) <= set(wert):
            return False
        props = schema.get("properties", {})
        for k, v in wert.items():
            if "propertyNames" in schema and not schema_gilt(k, schema["propertyNames"], wurzel):
                return False
            if k in props:
                if not schema_gilt(v, props[k], wurzel):
                    return False
                continue
            zusatz = schema.get("additionalProperties", True)
            if zusatz is False or (isinstance(zusatz, dict) and not schema_gilt(v, zusatz, wurzel)):
                return False
    return True


def schema_pruefen(fehler):
    """OPEN 12: das Schema gegen die Felder des Modells und gegen jedes Beispiel. Die Zahl der Beispiele."""
    schema = lesen(HIER / "ankerstamm.schema.json")
    if set(schema["properties"]) != referenz.STAMM_FELDER or set(schema["required"]) != referenz.STAMM_FELDER:
        fehler.append("Schema: Felder weichen von den Feldern des Ankerstamms ab")
    beispiele = lesen(HIER / "ankerstamm-beispiele.json")["beispiele"]
    namen = [b["name"] for b in beispiele]
    if len(namen) != len(set(namen)):
        fehler.append("Schema: Name eines Beispiels doppelt")
    for b in beispiele:
        if b["gueltig"] and not b["schema"]:
            fehler.append("Schema: Beispiel %s ist gültig, das Schema soll es aber ablehnen" % b["name"])
        try:
            urteil = schema_gilt(b["stamm"], schema, schema)
        except (ValueError, KeyError) as x:
            fehler.append("Schema: %s (%s)" % (b["name"], x))
            continue
        if urteil != b["schema"]:
            fehler.append("Schema: Beispiel %s bekommt %s, erwartet %s" % (b["name"], urteil, b["schema"]))
    for art in (True, False):
        if not any(b["schema"] is art and b["gueltig"] is art for b in beispiele):
            fehler.append("Schema: kein Beispiel, das Code und Schema gleich %s nennen" % art)
    if not any(b["schema"] and not b["gueltig"] for b in beispiele):
        fehler.append("Schema: kein Beispiel für eine Regel über die Form hinaus")
    return len(beispiele)


def main():
    fehler = []
    readme = (HIER / "README.md").read_text(encoding="utf-8")
    faelle = {p.stem: p for p in sorted((HIER / "faelle").glob("*.json"))}
    erwartet = {p.stem: p for p in sorted((HIER / "erwartet").glob("*.json"))}
    for n in sorted(set(faelle) ^ set(erwartet)):
        fehler.append(n + ": Fall oder Erwartung fehlt")
    gelesen = {}
    marken = {}
    benutzt = set()
    zahl = {}
    for name in sorted(set(faelle) & set(erwartet)):
        if not NAME.match(name):
            fehler.append(name + ": Dateiname verletzt die Form")
        try:
            f, e = lesen(faelle[name]), lesen(erwartet[name])
        except ValueError as x:
            fehler.append("%s: nicht lesbar (%s)" % (name, x))
            continue
        gelesen[name] = (f, e)
        if f.get("gebaut") is not False:
            fehler.append(name + ": gebaut muss false sein")
        if not f.get("beschreibung"):
            fehler.append(name + ": beschreibung fehlt")
        p = f.get("programm")
        zahl[p] = zahl.get(p, 0) + 1
        if p not in PROGRAMME:
            fehler.append("%s: Programm %r unbekannt" % (name, p))
            continue
        if f.get("plattform") not in PLATTFORMEN:
            fehler.append(name + ": plattform unbekannt")
        for m in f.get("pflicht", []):
            if m not in PFLICHT:
                fehler.append("%s: Pflichtmarke %s unbekannt" % (name, m))
            marken.setdefault(m, []).append(name)
        if p == "aussen":
            for feld in ("ausgangslage", "handlung", "beleg"):
                if not f.get(feld):
                    fehler.append("%s: %s fehlt" % (name, feld))
            if not str(f.get("beleg", "")).startswith(("gemessen", "hergeleitet", "nicht gemessen")):
                fehler.append(name + ": Beleg ohne Stand")
            if not e.get("erwartet") or not e.get("messwerte"):
                fehler.append(name + ": erwartet oder messwerte fehlt")
            continue
        if f.get("plattform") != f["lage"]["stamm"]["plattform"]:
            fehler.append(name + ": plattform passt nicht zum Ankerstamm")
        benutzt |= codes_in(e)
        try:
            ist = referenz.kurz(f, referenz.rechne(f))
        except Exception as x:  # noqa: BLE001 - jeder Absturz des Modells ist ein Befund
            fehler.append("%s: Referenzmodell bricht ab (%s: %s)" % (name, type(x).__name__, x))
            continue
        if ist != e:
            fehler.append("%s: Erwartung %s, Referenzmodell %s" % (name, json.dumps(e, ensure_ascii=False),
                                                                 json.dumps(ist, ensure_ascii=False)))
    for m in sorted(PFLICHT - set(marken)):
        fehler.append("Pflichtfall %s fehlt" % m)
    tabelle = codes_aus_readme(readme)
    for c in sorted(tabelle - benutzt):
        fehler.append("Code %s aus Abschnitt 10 kommt in keinem Fall vor" % c)
    # anker.intern hat keine Zeile der Tabelle (Abschnitt 10, Satz davor), darf aber in einer Erwartung stehen
    for c in sorted(benutzt - tabelle - {"anker.intern"}):
        fehler.append("Code %s steht nicht in Abschnitt 10" % c)
    katalog = lesen(HIER / "mutanten.json")
    gefangen = 0
    for eintrag in katalog["mutanten"]:
        mid = eintrag["id"]
        if "| %s |" % mid not in readme:
            fehler.append(mid + ": fehlt in der Tabelle des README (Abschnitt 12)")
        if not eintrag["faengt"]:
            fehler.append(mid + ": nennt keinen Fall")
        alle_rot = True
        for name in eintrag["faengt"]:
            if name not in gelesen:
                fehler.append("%s: Fall %s fehlt" % (mid, name))
                alle_rot = False
                continue
            f, e = gelesen[name]
            try:
                ist = referenz.kurz(f, referenz.rechne(f, mid))
            except Exception:  # noqa: BLE001 - ein Absturz unter dem Mutanten zählt als gefangen
                continue
            if ist == e:
                fehler.append("%s: Fall %s bleibt unter dem Mutanten gleich" % (mid, name))
                alle_rot = False
        gefangen += 1 if alle_rot else 0
    ids = [m["id"] for m in katalog["mutanten"]]
    for mid in sorted(set(re.findall(r"^\| (M-A[0-9]+) \|", readme, flags=re.M)) - set(ids)):
        fehler.append(mid + ": steht im README, aber nicht in mutanten.json")
    beispiele = schema_pruefen(fehler)
    print("Fälle: %d (%s); Pflichtmarken: %d von %d; Codes: %d; Mutanten gefangen: %d von %d; Beispiele des Schemas: %d" % (
        sum(zahl.values()), ", ".join("%s %d" % (k, v) for k, v in sorted(zahl.items())), len(set(marken) & PFLICHT),
        len(PFLICHT), len(tabelle), gefangen, len(ids), beispiele))
    for x in fehler:
        print("FEHLER", x)
    print("%d Fehler" % len(fehler))
    return 1 if fehler else 0


if __name__ == "__main__":
    sys.exit(main())
