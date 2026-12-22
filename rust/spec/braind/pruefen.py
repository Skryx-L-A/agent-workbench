#!/usr/bin/env python3
"""Prüft den Vertrag braind: Schema, Fälle gegen Schema, Fälle gegen die Referenz, Gegenproben.

Aufruf: <python mit jsonschema> -I -B rust/spec/braind/pruefen.py
Ohne jsonschema endet es mit Exit 2 und einer Zeile auf stderr. Wer bewusst ohne Schema prüfen will, ruft es mit
--ohne-schema auf; die Ausgabe sagt dann, dass das Schema NICHT geprüft ist.

Die Referenz und die Gegenproben stehen in bau-faelle.py; dieses Skript lädt es als Modul und kopiert nichts.
Jede Gegenprobe (ein Mutant der Referenz) muss mindestens einen Fall rot machen.
"""
import importlib.util
import json
import sys
from pathlib import Path

HIER = Path(__file__).resolve().parent
SCHEMA = HIER / "braind.schema.json"


def bau_laden():
    spec = importlib.util.spec_from_file_location("braind_bau", HIER / "bau-faelle.py")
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


def main():
    ohne = "--ohne-schema" in sys.argv[1:]
    try:
        import jsonschema
        schema = json.loads(SCHEMA.read_text(encoding="utf-8"))
        jsonschema.Draft202012Validator.check_schema(schema)
        defs = schema["$defs"]

        def pruefer(ref):
            return jsonschema.Draft202012Validator({"$ref": "#/$defs/" + ref, "$defs": defs})
    except ImportError:
        if not ohne:
            print("pruefen.py: das Modul jsonschema fehlt, das Schema wäre ungeprüft; Exit 2 "
                  "(mit --ohne-schema bewusst ohne Schema prüfen)", file=sys.stderr)
            return 2
        defs, pruefer = None, None

    bau = bau_laden()
    fehler = []
    faelle = {}
    # faelle/ und faelle-ausstehend/ (Abschnitt 18.9) werden gleich geprüft; welche Fälle ausstehen, bestimmt bau-faelle.py.
    ausstehend = set()
    for teil in ("faelle", "faelle-ausstehend"):
        for datei in sorted((HIER / teil).glob("*.json")):
            if datei.name in faelle:
                fehler.append(f"{teil}/{datei.name}: doppelt in den Ordnern faelle und faelle-ausstehend")
                continue
            if (teil == "faelle-ausstehend") != (datei.stem in bau.AUSSTEHEND):
                fehler.append(f"{teil}/{datei.name}: liegt im falschen Ordner (ausstehend {datei.stem in bau.AUSSTEHEND})")
            if teil == "faelle-ausstehend":
                ausstehend.add(datei.name)
            try:
                faelle[datei.name] = streng(datei.read_text(encoding="utf-8"))
            except ValueError as e:
                fehler.append(f"{teil}/{datei.name}: {e}")

    # Neubau: dieselben Fälle, Byte für Byte (das Tor vertraege prüft es zusätzlich mit diff -r).
    neu_fehler, neu = bau.bauen()
    fehler += [f"Neubau: {f}" for f in neu_fehler]
    for name in sorted(set(neu) ^ set(faelle)):
        fehler.append(f"{name}: steht nur im Neubau oder nur in faelle/")
    for name in sorted(set(neu) & set(faelle)):
        if neu[name] != faelle[name]:
            fehler.append(f"{name}: weicht vom Neubau ab")

    p_fall = pruefer("fall") if pruefer else None
    p_fehler = pruefer("fehler") if pruefer else None
    p_konfig = pruefer("konfig") if pruefer else None
    p_zeile = pruefer("zugriff_zeile") if pruefer else None
    schritte = 0
    for name, fall in faelle.items():
        if p_fall is not None:
            for f in p_fall.iter_errors(fall):
                fehler.append(f"{name}: Schema des Falls: {f.message} bei {list(f.absolute_path)}")
        for i, s in enumerate(fall["schritte"]):
            schritte += 1
            e, a = s["erwartung"], s["anfrage"]
            weg = "gesund" if a["pfad"].startswith("/gesund") else (e["zeile"] or {}).get("weg")
            if pruefer is None:
                continue
            if e["koerper"] is not None and e["status"] >= 400:
                if not p_fehler.is_valid(e["koerper"]):
                    fehler.append(f"{name} Schritt {i}: Fehlerkörper nicht nach $defs.fehler")
            elif e["koerper"] is not None and weg in defs and "antwort" in defs[weg]:
                for f in pruefer(weg + "/antwort").iter_errors(e["koerper"]):
                    fehler.append(f"{name} Schritt {i}: Antwort {weg}: {f.message}")
            if a["koerper"] is not None and weg in defs and "anfrage" in defs[weg]:
                gueltig = pruefer(weg + "/anfrage").is_valid(a["koerper"])
                ungueltig_erwartet = e["status"] == 400 and (e["koerper"] or {}).get("fehler") == "braind.anfrage_ungueltig"
                if ungueltig_erwartet and gueltig:
                    fehler.append(f"{name} Schritt {i}: Schema nimmt die Anfrage an, erwartet ist anfrage_ungueltig")
                if not ungueltig_erwartet and not gueltig:
                    fehler.append(f"{name} Schritt {i}: Schema lehnt eine Anfrage ab, die der Fall als gültig führt")

    # Abschnitt 18.2: Die Kurzansicht nennt kein Mitglied. Keine Kennung und kein Pseudonym der Lage steht in einer Antwort von
    # teilen.ansicht, auch nicht als Teil eines Werts; das gilt unabhängig vom Schema.
    ansichten = 0
    for name, fall in faelle.items():
        namen = {p["kennung"] for p in fall["lage"]["personen"]} | {p["pseudonym"] for p in fall["lage"]["personen"]}
        for i, s in enumerate(fall["schritte"]):
            e = s["erwartung"]
            if (e["zeile"] or {}).get("weg") != "teilen.ansicht" or e["status"] != 200:
                continue
            ansichten += 1
            text = json.dumps(e["koerper"], ensure_ascii=False)
            for n in sorted(namen):
                if n in text:
                    fehler.append(f"{name} Schritt {i}: die Kurzansicht nennt {n}")
            if "mitglieder" in text:
                fehler.append(f"{name} Schritt {i}: die Kurzansicht trägt eine Mitgliederliste")
    if ansichten == 0:
        fehler.append("kein Fall zeigt eine Kurzansicht (Abschnitt 18.2)")

    # Referenz: jede Erwartung nachrechnen.
    for name, fall in faelle.items():
        try:
            erw = bau.rechnen(fall)
        except Exception as e:  # noqa: BLE001 - ein Absturz der Referenz ist ein Fehler des Falls
            fehler.append(f"{name}: Referenz bricht ab: {type(e).__name__}: {e}")
            continue
        for i, (s, r) in enumerate(zip(fall["schritte"], erw)):
            if s["erwartung"] != r:
                fehler.append(f"{name} Schritt {i}: Erwartung weicht von der Referenz ab")

    # Beispiele der Konfiguration und der Zeile: eine gültige Form und je eine Gegenform.
    if pruefer is not None:
        konfig = {"fassung": 1, "betrieb": "werkbank", "ursprung": "https://brain.beispiel.test",
                  "forgejo": {"basis": "http://127.0.0.1:3000", "oeffentlich": "https://git.beispiel.test",
                              "client_id": "braind",
                              "client_geheimnis_datei": "/etc/braind/client", "ereignis_geheimnis_datei": "/etc/braind/ereignis"},
                  "stelle": {"kanal": "/run/werkbank/stelle-bm/stelle-brain-mensch.sock", "uid": 990,
                             "schluessel_h1_bm": "/etc/braind/h1-bm.key"},
                  "chat": {"routen": [{"route": "lokal-l", "modell": "lokal-beispiel/modell-a"}]},
                  "suche": {"rangkern": "/usr/lib/werkbank/rangkern", "stufen_ordner": "/var/lib/braind/stufen"},
                  "socket_ordner": "/run/braind",
                  "modellweg": {"programm": "/usr/lib/werkbank/modellweg", "ziele": []},
                  "firmenvorgabe": "/etc/werkbank/firmenvorgabe.json",
                  "hinweis_gesperrt": "zahl", "geschuetzt": ["00-quellen/*"],
                  "teilen": {"zielraeume": [{"raum": "r-projekt", "art": "projekt"}]}}
        zeile = {"aktionsname": "braind.zugriff", "anzahl": 3, "ergebnis": "geliefert", "fassung": 2, "gesperrt": 1,
                 "handelnd": "ps_0123456789abcdef0123456789abcdef", "status": 200, "vorher": "0" * 64, "weg": "suche",
                 "zeit": "2026-12-16T00:00:00.000Z"}
        if not p_konfig.is_valid(konfig):
            fehler.append("Beispielkonfiguration verletzt $defs.konfig")
        if not p_zeile.is_valid(zeile):
            fehler.append("Beispielzeile verletzt $defs.zugriff_zeile")
        gegen_konfig = [("forgejo", "basis", "https://forgejo.beispiel.test"), ("betrieb", None, "wartung"),
                        ("ursprung", None, "http://brain.beispiel.test"), ("stelle", "uid", 4294967295),
                        ("stelle", "uid", "990"), ("stelle", "schluessel_h1_bm", "h1.key")]
        # Abschnitt 18.1: die Option steht in der Einstellungsdatei, ein Schlüssel an hier ist ungültig; nur die Arten projekt und firma
        gegen_konfig += [("teilen", "an", True), ("teilen", "zielraeume", [{"raum": "r-projekt", "art": "alle"}]),
                         ("teilen", "zielraeume", [{"raum": "r-projekt", "art": "projekt", "mitglieder": ["p-eins"]}])]
        for feld, unter, wert in gegen_konfig:
            k = json.loads(json.dumps(konfig))
            if unter:
                k[feld][unter] = wert
            else:
                k[feld] = wert
            if p_konfig.is_valid(k):
                fehler.append(f"Gegenform der Konfiguration angenommen: {feld} {wert}")
        # Nachtrag 17.12.2026: ohne die uid der Stelle gilt die Konfiguration nicht
        k = json.loads(json.dumps(konfig))
        del k["stelle"]["uid"]
        if p_konfig.is_valid(k):
            fehler.append("Gegenform der Konfiguration angenommen: stelle ohne uid")
        for feld, wert in [("raum", "r-eins"), ("handelnd", "p-eins"), ("pfad", "a/b.md")]:
            z = dict(zeile)
            z[feld] = wert
            if p_zeile.is_valid(z):
                fehler.append(f"Gegenform der Zeile angenommen: {feld}")

    # Gegenproben: jeder Mutant macht mindestens einen Fall rot.
    stumm = []
    for g in bau.GEGENPROBEN:
        rot = 0
        for fall in faelle.values():
            try:
                erw = bau.rechnen(fall, frozenset([g]))
            except Exception:  # noqa: BLE001 - ein Absturz zählt als rot
                rot += 1
                continue
            if any(s["erwartung"] != r for s, r in zip(fall["schritte"], erw)):
                rot += 1
        if rot == 0:
            stumm.append(g)
    for g in stumm:
        fehler.append(f"Gegenprobe {g} macht keinen Fall rot")

    print(f"{len(faelle)} Fälle ({len(ausstehend)} ausstehend), {schritte} Schritte, {len(bau.GEGENPROBEN)} Gegenproben, {len(fehler)} Fehler, "
          f"Schema {'geprüft' if pruefer else 'NICHT geprüft (--ohne-schema, jsonschema fehlt)'}")
    for zeile_f in fehler:
        print(f"  FEHLER {zeile_f}")
    return 1 if fehler else 0


if __name__ == "__main__":
    sys.exit(main())
