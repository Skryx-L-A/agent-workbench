#!/usr/bin/env python3
"""Prüft die sichtbaren Fälle des Vertrags `wissensquellen`.

Aufruf: <python mit jsonschema> -I -B rust/spec/wissensquellen/pruefen.py
Ohne jsonschema endet es mit Exit 2 und einer Zeile auf stderr; mit --ohne-schema prüft es bewusst ohne Schema, meldet das
Schema als nicht geprüft und endet mit Exit 0 nur bei 0 Fehlern.

Geprüft wird: Paarung faelle/erwartet, jeder Fall gegen das Schema `fall`, jede Erwartung mit der Referenz (referenz.py) neu
gerechnet, die Richtung jedes Falls gegen seine Erwartung (gut heißt Erfolg, schlecht heißt Ablehnung oder ein Status, der
nicht bereit oder nicht bewertet ist), das Schema der Quellendatei, des Treffers und der Bewertung gegen die Referenz
(gültig heißt vom Schema angenommen; ein Grund, den das Schema erkennt, heißt vom Schema abgelehnt), die Ausgaben gegen ihre
Schemas, und jede Regel Q1 bis Q24 hat mindestens einen guten und einen schlechten Fall. Exit 0, wenn jeder Punkt stimmt.
"""
import json
import sys
from pathlib import Path

HIER = Path(__file__).resolve().parent
sys.path.insert(0, str(HIER))
import referenz as R  # noqa: E402

REGELN = [f"Q{i}" for i in range(1, 25)]
# Gründe der Anmeldung, die schon das Schema erkennt; die übrigen brauchen Vorgabe, Pfadform oder den Vergleich der Quellen.
SCHEMA_GRUENDE = {"form", "fassung", "art-unbekannt", "zugangsdaten-im-ort", "bereiche-nicht-moeglich",
                  "regeldatei-nur-vault", "regeldatei-ausschliesslich", "schreiben-nicht-moeglich"}


def neu_rechnen(f):
    vg = R.vorgabe_lesen(f["vorgabe"])
    form = f["form"]
    if form == "anmeldung":
        return R.anmeldung(f["text"] if "text" in f else f["quellendatei"], vg, f.get("zustand"))
    if form == "verbindung":
        return R.verbindung(f["quellendatei"], vg, f["hub_server"], f["proben"], f.get("gesperrt", []))
    if form == "lesen":
        return R.lesen(vg, f["quellendatei"], f["ergebnisse"])
    if form == "ueberschrift":
        return R.ueberschrift(f["text"], f["versatz"])
    if form == "abgleich":
        return R.abgleich(vg, f["quellendatei"], f["regeldateien"], f["stuecke"], f.get("untergrenzen"))
    if form == "grenze":
        return R.grenze(vg, f["quellendatei"], f["quelle"], f.get("grenzen"))
    if form == "gitrepo":
        return R.gitrepo(vg, f["quellendatei"], f["quelle"], f["stand"], f.get("untergrenzen"), f.get("grenzen"))
    if form == "klon":
        return R.klon_pflege(vg, f["quellendatei"], f["quelle"], f["klon"], f["halter"])
    if form == "einstufen":
        return R.einstufen(vg, f["quellendatei"], f["regeldateien"], f["quelle"], f["anfrage"], f.get("untergrenzen"))
    if form == "dokument":
        return R.dokument(vg, f["quellendatei"], f["text"])
    if form == "bewertung":
        return R.bewertung(f["dokument_name"], f["dateien"])
    if form == "treffer":
        return R.treffer(vg, f["quellendatei"], f["regeldateien"], f["treffer"], f.get("untergrenzen"))
    if form == "vault":
        return R.vault(vg, f["quellendatei"], f["regeldateien"], f["quelle"], f["stand"], f.get("untergrenzen"))
    raise ValueError(f"Form {form} unbekannt")


def erfolg(form, e):
    if form == "anmeldung":
        return e["gueltig"]
    if form == "verbindung":
        return all(q["status"] == "bereit" for q in e["quellen"].values())
    if form == "bewertung":
        return e["status"] in R.BEWERTUNG_KLASSEN
    if form == "ueberschrift":
        return e["bereich"] is not None
    return e["ok"]


def main():
    fehler = []
    faelle = {p.name: p for p in (HIER / "faelle").glob("*.json")}
    erwartet = {p.name: p for p in (HIER / "erwartet").glob("*.json")}
    for n in sorted(set(faelle) ^ set(erwartet)):
        fehler.append(f"{n}: ohne Gegenstück")
    # faelle-ausstehend/ und erwartet-ausstehend/: Fälle, deren Bau ein späterer Schritt liefert; sie gelten für die Referenz,
    # das Schema und die Abdeckung der Regeln wie die übrigen, laufen aber nicht in den Tests des Crates.
    aus_faelle = {p.name: p for p in (HIER / "faelle-ausstehend").glob("*.json")}
    aus_erwartet = {p.name: p for p in (HIER / "erwartet-ausstehend").glob("*.json")}
    for n in sorted(set(aus_faelle) ^ set(aus_erwartet)):
        fehler.append(f"{n}: ausstehend ohne Gegenstück")
    for n in sorted(set(aus_faelle) & set(faelle)):
        fehler.append(f"{n}: liegt in faelle/ und in faelle-ausstehend/")
    ausstehend = set(aus_faelle)
    faelle.update(aus_faelle)
    erwartet.update(aus_erwartet)
    schema = json.loads((HIER / "wissensquellen.schema.json").read_text(encoding="utf-8"))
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
    abdeckung = {r: {"gut": 0, "schlecht": 0} for r in REGELN}
    zahl = {}
    for name in sorted(set(faelle) & set(erwartet)):
        try:
            f = R.streng(faelle[name].read_text(encoding="utf-8"))
            e = R.streng(erwartet[name].read_text(encoding="utf-8"))
        except R.Unlesbar as x:
            fehler.append(f"{name}: kein JSON ({x})")
            continue
        form = f.get("form")
        zahl[form] = zahl.get(form, 0) + 1
        richtung = f.get("richtung")
        for r in f.get("regel", []):
            if r in abdeckung and richtung in ("gut", "schlecht"):
                abdeckung[r][richtung] += 1
            else:
                fehler.append(f"{name}: Regel {r} oder Richtung {richtung!r} unbekannt")
        if gilt and not gilt(f, "fall"):
            fehler.append(f"{name}: Fall verletzt das Schema fall")
        try:
            soll = neu_rechnen(f)
        except (R.Ungueltig, R.Unlesbar, KeyError, ValueError, TypeError) as x:
            fehler.append(f"{name}: Referenz scheitert ({type(x).__name__}: {x})")
            continue
        if soll != e:
            fehler.append(f"{name}: Erwartung weicht von der Referenz ab")
        if erfolg(form, e) != (richtung == "gut"):
            fehler.append(f"{name}: Richtung {richtung} passt nicht zur Erwartung")
        if not gilt:
            continue
        if form == "anmeldung" and "quellendatei" in f:
            angenommen = gilt(f["quellendatei"], "quellendatei")
            if e["gueltig"] and not angenommen:
                fehler.append(f"{name}: Schema lehnt eine gültige Quellendatei ab")
            if e["grund"] in SCHEMA_GRUENDE and angenommen:
                fehler.append(f"{name}: Schema nimmt eine Quellendatei mit Grund {e['grund']} an")
        elif form != "anmeldung" and "quellendatei" in f and not gilt(f["quellendatei"], "quellendatei"):
            fehler.append(f"{name}: Quellendatei des Falls verletzt das Schema")
        if form == "treffer":
            if not gilt(e, "treffer_ergebnis"):
                fehler.append(f"{name}: Ergebnis verletzt das Schema treffer_ergebnis")
            if e["ok"] and not gilt(f["treffer"], "treffer"):
                fehler.append(f"{name}: Schema lehnt einen angenommenen Treffer ab")
        if form == "einstufen" and e["ok"] and not gilt(e["einheit"], "einheit"):
            fehler.append(f"{name}: Einheit verletzt das Schema")
        if form == "vault" and e["ok"]:
            for d in e["dokumente"]:
                if not gilt(d, "vault_dokument"):
                    fehler.append(f"{name}: Dokument {d['herkunft']['pfad']} verletzt das Schema")
        for form_name, teil in (("lesen", "lesen_ergebnis"), ("abgleich", "abgleich_ergebnis"), ("grenze", "grenze_ergebnis"),
                                ("klon", "klon_ergebnis")):
            if form == form_name and not gilt(e, teil):
                fehler.append(f"{name}: Ausgabe verletzt das Schema {teil}")
        if form == "ueberschrift" and not gilt(e, "ueberschrift_ergebnis"):
            fehler.append(f"{name}: Ausgabe verletzt das Schema ueberschrift_ergebnis")
        if form == "gitrepo" and e["ok"]:
            for d in e["dokumente"]:
                if not gilt(d, "gitrepo_dokument"):
                    fehler.append(f"{name}: Dokument {d['herkunft']['pfad']} verletzt das Schema")
        if form in ("grenze", "gitrepo") and f.get("grenzen") is not None and e.get("grund") not in ("grenzen-form", "grenzen-wert"):
            if not gilt(f["grenzen"], "grenzen"):
                fehler.append(f"{name}: Schema lehnt gültige Grenzen ab")
        if form == "grenze" and e.get("grund") in ("grenzen-form", "grenzen-wert") and gilt(f["grenzen"], "grenzen") and e["grund"] == "grenzen-wert":
            fehler.append(f"{name}: Schema nimmt Grenzen mit Grund grenzen-wert an")
        if form == "verbindung" and not gilt(e, "verbindung_ausgabe"):
            fehler.append(f"{name}: Ausgabe verletzt das Schema verbindung_ausgabe")
        if form == "dokument" and e["ok"]:
            for k in R.KOPF_ZEIT:
                if e["kopf"].get(k) is not None and not gilt(e["kopf"][k], "zeitpunkt"):
                    fehler.append(f"{name}: Zeitpunkt {k} verletzt das Schema")
        if form == "bewertung":
            datei = f["dateien"].get(R.bewertung_name(f["dokument_name"]))
            try:
                obj = R.streng(datei) if datei is not None else None
            except R.Unlesbar:
                obj = None
            if obj is not None:
                angenommen = gilt(obj, "bewertung")
                if e["status"] in R.BEWERTUNG_KLASSEN and not angenommen:
                    fehler.append(f"{name}: Schema lehnt eine gültige Bewertung ab")
                if e["grund"] in ("kennung-unbekannt", "qualitaetsklasse-unbekannt") and angenommen:
                    fehler.append(f"{name}: Schema nimmt eine Bewertung mit Grund {e['grund']} an")
    for r, n in abdeckung.items():
        for richtung in ("gut", "schlecht"):
            if n[richtung] == 0:
                fehler.append(f"{r}: kein {richtung}er Fall")
    print(f"Fälle: {sum(zahl.values())} davon ausstehend {len(ausstehend)} ({', '.join(f'{k} {v}' for k, v in sorted(zahl.items()))}); "
          f"Schema: {schema_stand}")
    for x in fehler:
        print("FEHLER", x)
    print(f"{len(fehler)} Fehler")
    return 1 if fehler else 0


if __name__ == "__main__":
    sys.exit(main())
