#!/usr/bin/env python3
"""Auswertung der Messung des Suchziels (A132): Top 1, Top 5 und Top 10 mit Intervall, je Einstellung der LLM-Sortierung.

Aufruf (nur Standardbibliothek):

    python3 -I auswerten.py --lauf <ausgabe des Läufers> --fragen <fragen.json> --urteile <urteile.json> \
        [--haelfte test] [--ungeurteilt <datei>] [--json <datei>]

- `--lauf`: die Ausgabe von `laeufer.rs` (`{"k", "einstellungen": {"an"|"aus": {"fragen": [{"id", "treffer": [...]}]}}}`).
- `--fragen`: eine JSON-Liste von `{"id", "split", "expected": [pfad, ...]}`; `expected` ist optional.
- `--urteile`: ein JSON-Objekt `{"<id>": {"<pfad>": grad}}` mit den Graden 0, 1 und 2; je Paar gilt der höchste Grad.
- `--haelfte`: nur die Fragen dieser Hälfte (`split`), etwa `test`; ohne die Option alle Fragen des Laufs.
- `--ungeurteilt`: schreibt die ungeurteilten Top-10-Paare je Frage dorthin (Modus 0600). Die Datei enthält Pfade und
  gehört neben den Satz, nie in ein Repo oder ein Log.

Rechnung wie `graded.score_query` der bisherigen Messung des Blindsatzes: Ein Treffer zählt ab Grad 2; ein `expected`-Ziel zählt als Grad 2. Ein
Pfad der ersten zehn ohne Urteil und ohne `expected` ist ungeurteilt und zählt als 0. Die Kennzahlen gelten über die
beantwortbaren Fragen (mindestens ein Pfad mit Grad 2 oder ein `expected`-Ziel); die Zahl der übrigen steht daneben.
Intervall: 95 % aus dem Bootstrap über Fragen, 5000 Ziehungen, Seed 7, die drei Kennzahlen nacheinander aus einem
Zufallsstrom je Einstellung (Messpolicy des Blindsatzes). Dazu der gepaarte Bootstrap „an minus aus“ wie `bootstrap_diff`.

Auf die Standardausgabe gehen nur Frage-ids und Zahlen, nie eine Frage oder ein Pfad.
"""
import argparse
import json
import os
import random
import sys

TIEFE = 10
KENNZAHLEN = ("top1", "top5", "top10")
ZIEHUNGEN = 5000
SEED = 7


def bewerte(rangliste, grade, expected):
    """Kennzahlen einer Frage aus ihrer Rangliste (Pfade, bester zuerst)."""
    grade = dict(grade)
    for pfad in expected:
        grade[pfad] = 2
    positiv = {p for p, g in grade.items() if g >= 2}
    kopf = rangliste[:TIEFE]
    rang = next((i for i, p in enumerate(kopf, 1) if p in positiv), None)
    return {
        "top1": 1.0 if rang == 1 else 0.0,
        "top5": 1.0 if rang is not None and rang <= 5 else 0.0,
        "top10": 1.0 if rang is not None else 0.0,
        "rang": rang,
        "beantwortbar": bool(positiv),
        "paare": len(kopf),
        "ungeurteilt": [p for p in kopf if p not in grade],
    }


def intervall(werte, rnd, n=ZIEHUNGEN):
    """95-%-Intervall des Mittels aus dem Bootstrap über die Werte; `rnd` ist der Zufallsstrom."""
    boots = sorted(sum(rnd.choice(werte) for _ in werte) / len(werte) for _ in range(n))
    return [boots[int(0.025 * n)], boots[int(0.975 * n) - 1]]


def zusammenfassen(zeilen, seed=SEED, n=ZIEHUNGEN):
    """Kennzahlen über die beantwortbaren Fragen mit Intervall, dazu die Zählungen."""
    beantwortbar = [z for z in zeilen if z["beantwortbar"]]
    aus = {
        "fragen": len(zeilen),
        "beantwortbar": len(beantwortbar),
        "top10_paare": sum(z["paare"] for z in zeilen),
        "ungeurteilt": sum(len(z["ungeurteilt"]) for z in zeilen),
    }
    rnd = random.Random(seed)
    for m in KENNZAHLEN:
        werte = [z[m] for z in beantwortbar]
        if not werte:
            aus[m] = {"wert": None, "ci95": None}
            continue
        aus[m] = {"wert": sum(werte) / len(werte), "ci95": intervall(werte, rnd, n)}
    return aus


def gepaart(a, b, seed=SEED, n=ZIEHUNGEN):
    """Gepaarter Bootstrap der Differenz b minus a über dieselben beantwortbaren Fragen, je Kennzahl."""
    paare = [(x, y) for x, y in zip(a, b) if x["beantwortbar"]]
    rnd = random.Random(seed)
    aus = {}
    for m in KENNZAHLEN:
        diffs = [y[m] - x[m] for x, y in paare]
        if not diffs:
            aus[m] = {"diff": None, "ci95": None}
            continue
        aus[m] = {"diff": sum(diffs) / len(diffs), "ci95": intervall(diffs, rnd, n)}
    return aus


def auswerten(lauf, fragen, urteile, haelfte=None, seed=SEED, n=ZIEHUNGEN):
    """Je Einstellung die Zeilen, die Zusammenfassung und, wenn beide da sind, der gepaarte Vergleich."""
    nach_id = {f["id"]: f for f in fragen}
    zeilen = {}
    for name, teil in lauf["einstellungen"].items():
        liste = []
        for item in teil["fragen"]:
            f = nach_id.get(item["id"])
            if f is None:
                raise ValueError(f"Frage {item['id']} steht nicht im Satz")
            if haelfte is not None and f.get("split") != haelfte:
                continue
            z = bewerte(item["treffer"], urteile.get(item["id"], {}), f.get("expected", []))
            z["id"] = item["id"]
            liste.append(z)
        zeilen[name] = liste
    ergebnis = {"einstellungen": {name: zusammenfassen(z, seed, n) for name, z in zeilen.items()}}
    if "an" in zeilen and "aus" in zeilen:
        if [z["id"] for z in zeilen["an"]] != [z["id"] for z in zeilen["aus"]]:
            raise ValueError("an und aus haben nicht dieselben Fragen")
        ergebnis["an_minus_aus"] = gepaart(zeilen["aus"], zeilen["an"], seed, n)
    return ergebnis, zeilen


def zahl(x):
    return "–" if x is None else f"{x:.4f}".replace(".", ",")


def tabelle(ergebnis):
    """Die Tabelle für die Ergebnisdatei: nur Zahlen."""
    zeilen = ["| Einstellung | Fragen | beantwortbar | Top 1 [95 %] | Top 5 [95 %] | Top 10 [95 %] | ungeurteilt / Paare |",
              "|---|---:|---:|---|---|---|---:|"]
    for name, e in ergebnis["einstellungen"].items():
        zellen = []
        for m in KENNZAHLEN:
            w = e[m]
            zellen.append("–" if w["wert"] is None else
                          f"{zahl(w['wert'])} [{zahl(w['ci95'][0])}; {zahl(w['ci95'][1])}]")
        zeilen.append(f"| {name} | {e['fragen']} | {e['beantwortbar']} | " + " | ".join(zellen)
                      + f" | {e['ungeurteilt']} / {e['top10_paare']} |")
    if "an_minus_aus" in ergebnis:
        d = ergebnis["an_minus_aus"]
        zellen = ["–" if d[m]["diff"] is None else
                  f"{zahl(d[m]['diff'])} [{zahl(d[m]['ci95'][0])}; {zahl(d[m]['ci95'][1])}]" for m in KENNZAHLEN]
        zeilen.append("| an minus aus (gepaart) | | | " + " | ".join(zellen) + " | |")
    return "\n".join(zeilen)


def lesen(pfad):
    with open(pfad, encoding="utf-8") as f:
        return json.load(f)


def geschuetzt_schreiben(pfad, text):
    fd = os.open(pfad, os.O_WRONLY | os.O_CREAT | os.O_EXCL, 0o600)
    with os.fdopen(fd, "w", encoding="utf-8") as f:
        f.write(text)


def main(argv=None):
    p = argparse.ArgumentParser(description="Auswertung der Messung des Suchziels (A132)")
    p.add_argument("--lauf", required=True)
    p.add_argument("--fragen", required=True)
    p.add_argument("--urteile", required=True)
    p.add_argument("--haelfte")
    p.add_argument("--ungeurteilt")
    p.add_argument("--json")
    a = p.parse_args(argv)
    ergebnis, zeilen = auswerten(lesen(a.lauf), lesen(a.fragen), lesen(a.urteile), a.haelfte)
    print(tabelle(ergebnis))
    for name, liste in zeilen.items():
        ids = [z["id"] for z in liste if z["ungeurteilt"]]
        print(f"{name}: Fragen mit ungeurteilten Top-10-Paaren: {len(ids)} ({', '.join(ids) if ids else 'keine'})")
    if a.ungeurteilt:
        paare = {name: {z["id"]: z["ungeurteilt"] for z in liste if z["ungeurteilt"]} for name, liste in zeilen.items()}
        geschuetzt_schreiben(a.ungeurteilt, json.dumps(paare, ensure_ascii=False, indent=1) + "\n")
    if a.json:
        geschuetzt_schreiben(a.json, json.dumps(ergebnis, ensure_ascii=False, indent=1) + "\n")
    return 0


if __name__ == "__main__":
    sys.exit(main())
