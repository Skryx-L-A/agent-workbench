"""Stellt die Fälle von Vertrag dienst auf Stufe 16a von Vertrag 1 um (Entscheid des Orchestrators, 04.12.2026; Vorschlag A,
angenommen vom Inhaber von Vertrag dienst, 04.12.2026).

Stufe 16a fragt das Tor darf für jeden Start mit Kunde. Ohne Eintrag in modellklassen sperrt die sichere Vorgabe jeden
Cloud-Start mit Kunde; auf einer lokalen Route gelten die Klasse der Route und erlaubt/verboten des Kunden. Ein Fall mit einem
solchen Start bekommt kunde null statt des Kunden dieses Starts, in jedem Start und in den Feldern kunde, kunde_alt und
kunde_neu seiner Erwartung. Sonst ändert sich nichts. Ein Fall, der schon kunde null trägt, bleibt gleich; ein zweiter Lauf
ändert nichts. Die Einstellungen eines Falls sind sein Feld einstellungen_inhalt (sonst die Vorführdatei von Vertrag 2) und jeder Schritt Einstellungen;
ein Start gilt als gesperrt, wenn eine davon ihn sperrt (die Vorführdatei ist unten eingebettet).

Aufruf, ohne Repo und nur mit der Standardbibliothek:
  python3 -I kunde_16a.py <ordner> [--ziel <zielordner>] [--pruefen]
<ordner> enthält faelle/ und erwartet/ mit gleichnamigen JSON-Dateien. Ohne --ziel wird an Ort und Stelle umgestellt; mit
--ziel landen faelle/ und erwartet/ im Zielordner (alle Dateien, umgestellt oder nicht), die Quelle bleibt unverändert.
--pruefen ändert nichts und endet mit rc 1, wenn ein Fall umzustellen wäre. stdout: genau eine Zeile `umgestellt: <n>`
(mit --pruefen: die Zahl der Fälle, die umzustellen wären). Kein Fallinhalt, kein Kundenname und kein Pfad auf stdout oder
stderr. rc 2 bei einem Aufruf- oder Dateifehler.
"""
import json
import shutil
import sys
from pathlib import Path

# Die Vorführdatei von Vertrag 2 (Stand 04.12.2026), für Fälle ohne einstellungen_inhalt.
VORFUEHRUNG = {
    "fassung": 1,
    "klassen": ["oeffentlich", "intern", "kundendaten"],
    "vorgabestufe": "kundendaten",
    "routen": [
        {"schluessel": "cloud-beispiel", "art": "cloud", "klasse": "intern"},
        {"schluessel": "lokal-beispiel", "art": "lokal", "klasse": "kundendaten"},
    ],
    "kunden": [{"schluessel": "k-beispiel", "erlaubt": ["lokal-beispiel"], "verboten": []}],
    "kundendaten_an_cloud": {"vorgabe": "nie", "freigaben": []},
}
# Fälle, deren Zweck der Kunde ist; sie werden nach Name nie umgestellt. dil1_worker_pruefung prüft
# orchestrator_fremder_kunde: der Orchestrator startet ohne Kunden, der Worker nennt k-beispiel (die Prüfung des
# Orchestrators geht Stufe 16a vor); der Fall ist von Hand umgestellt.
EIGENE = ("di12_16a_", "dil1_worker_pruefung")
FELDER = ("kunde", "kunde_alt", "kunde_neu")


def text(obj):
    return json.dumps(obj, indent=1, ensure_ascii=False, sort_keys=True) + "\n"


def mit_pfad(obj, pfad=()):
    if isinstance(obj, dict):
        yield pfad, obj
        for k, v in obj.items():
            yield from mit_pfad(v, pfad + (k,))
    elif isinstance(obj, list):
        for i, v in enumerate(obj):
            yield from mit_pfad(v, pfad + (i,))


def einstellungen(fall):
    """Jede Einstellungsdatei, die der Fall dem Dienst gibt: einstellungen_inhalt (sonst die Vorführdatei) und der Inhalt
    jedes Schritts Einstellungen. Ein Start gilt als gesperrt, wenn eine davon ihn sperrt."""
    inhalt = fall.get("einstellungen_inhalt")
    alle = [inhalt if "einstellungen_inhalt" in fall else VORFUEHRUNG]
    for schritt in fall.get("schritte", []) if isinstance(fall.get("schritte"), list) else []:
        if isinstance(schritt, dict) and schritt.get("art") == "Einstellungen":
            alle.append(schritt.get("inhalt"))
    return [e for e in alle if isinstance(e, dict)]


def gesperrt_16a(start, einst):
    """True, wenn Stufe 16a den Start sperrt (Tor ohne Eintrag in modellklassen)."""
    kunde = start.get("kunde")
    if not isinstance(kunde, str):
        return False
    routen, kunden, klassen = einst.get("routen"), einst.get("kunden"), einst.get("klassen")
    if not (isinstance(routen, list) and isinstance(kunden, list) and isinstance(klassen, list) and klassen):
        return False
    route = {r.get("schluessel"): r for r in routen if isinstance(r, dict)}.get(start.get("route"))
    eintrag = {k.get("schluessel"): k for k in kunden if isinstance(k, dict)}.get(kunde)
    if route is None or eintrag is None:
        return False
    if route.get("art") == "cloud" or route.get("klasse") != klassen[-1]:
        return True
    schluessel = route.get("schluessel")
    return schluessel in eintrag.get("verboten", []) or schluessel not in eintrag.get("erlaubt", [])


def gesperrte_starts(name, fall):
    """Die Stellen der Starts im Fall, die Stufe 16a sperrt; leer für einen eigenen Fall."""
    if name.startswith(EIGENE):
        return []
    alle = einstellungen(fall)
    return [p for p, d in mit_pfad(fall)
            if "harness" in d and "route" in d and any(gesperrt_16a(d, e) for e in alle)]


def an(obj, pfad):
    for t in pfad:
        obj = obj[t]
    return obj


def start_zeilen(fall):
    """Die Zeilen START=..., die das Kind für einen Start des Falls zeigen kann: die Startdatei als kompaktes JSON mit
    sortierten Schlüsseln, dazu die Kennung s-1 bis s-255, die der Dienst einträgt."""
    starts = [d for _, d in mit_pfad(fall) if "harness" in d and "route" in d and "kunde" in d]
    return ["START=" + json.dumps(dict(s, sitzung=f"s-{n}"), sort_keys=True, separators=(",", ":"), ensure_ascii=False)
            for s in starts for n in range(1, 256)]


def zeilen_weg(zeilen, alt, ganze=()):
    """Zeilen eines Abbilds, in denen das Kind die Startdatei als kompaktes JSON zeigt (START=...): der Kunde wird dort
    null. Eine Zeile mit voller Breite setzt sich in der nächsten fort; der Block wird nach dem Ersetzen mit derselben
    Breite neu umbrochen. Wird er kürzer und steht er oben in einem gescrollten Abbild (sein Anfang ist hinausgescrollt),
    kommt die ganze Zeile aus ganze (start_zeilen des Falls vor dem Umstellen): sie muss mit dem Block enden; das Abbild
    zeigt dann die letzten Zeilen. Jede andere Änderung der Zahl der Zeilen endet mit einem Fehler."""
    muster = [json.dumps({"kunde": k}, separators=(",", ":"), ensure_ascii=False)[1:-1] for k in alt]
    neu, i = list(zeilen), 0
    breite = max(len(z) for z in neu)  # die längste Zeile ist eine volle Zeile des Abbilds

    def ersetzen(text):
        for m in muster:
            text = text.replace(m, '"kunde":null')
        return text

    def umbrechen(text):
        return [text[a:a + breite] for a in range(0, len(text), breite)]

    while i < len(neu):
        j = i
        while j + 1 < len(neu) and len(neu[j]) == breite:
            j += 1
        block = "".join(neu[i:j + 1])
        if any(m in block for m in muster):
            teile = umbrechen(ersetzen(block))
            if len(teile) != j + 1 - i:
                ganz = [g for g in ganze if g.endswith(block) and len(g) > len(block)]
                if i != 0 or block.startswith("START=") or len(set(ganz)) != 1:
                    raise ValueError("Umbruch ändert die Zahl der Zeilen")
                alle = umbrechen(ersetzen(ganz[0])) + neu[j + 1:]
                if len(alle) < len(neu):
                    raise ValueError("Umbruch ändert die Zahl der Zeilen")
                return alle[-len(neu):]
            neu[i:j + 1] = teile
        i = j + 1
    return neu


def kunde_weg(obj, alt, eintrag=False, ganze=()):
    """Ersetzt den Kunden aus alt. Ein Eintrag der Nachricht Sitzungsliste (Vertrag dienst, DI12 Punkt 5) und eines
    Bestands (Nachtrag DI-L5; ein Objekt mit gestartet und sitzungen, im Fall wie in der Erwartung) führt den Kunden als
    Text: ohne Kunden steht dort "", nie null; der Dienst liest einen Bestand mit null als ungültig. Der Start in einem
    Eintrag behält null. Zeilen eines Abbilds folgen zeilen_weg."""
    if isinstance(obj, dict):
        liste = obj.get("art") == "Sitzungsliste" or "gestartet" in obj
        neu = {}
        for k, v in obj.items():
            if k in FELDER and v in alt:
                neu[k] = "" if eintrag else None
            elif k == "sitzungen" and isinstance(v, list) and liste:
                neu[k] = [kunde_weg(x, alt, eintrag=True, ganze=ganze) for x in v]
            elif isinstance(v, list) and v and all(isinstance(x, str) for x in v):
                neu[k] = zeilen_weg(v, alt, ganze)
            else:
                neu[k] = kunde_weg(v, alt, ganze=ganze)
        return neu
    if isinstance(obj, list):
        return [kunde_weg(x, alt, ganze=ganze) for x in obj]
    return obj


def umstellen(name, fall, erwartet):
    """(Fall, Erwartung) nach Stufe 16a, oder None, wenn nichts umzustellen ist."""
    stellen = gesperrte_starts(name, fall)
    if not stellen:
        return None
    alt = {an(fall, p)["kunde"] for p in stellen}
    return kunde_weg(fall, alt), kunde_weg(erwartet, alt, ganze=start_zeilen(fall))


def lesen(pfad):
    return json.loads(pfad.read_text(encoding="utf-8"))


def main(argv):
    args = list(argv)
    pruefen = "--pruefen" in args
    if pruefen:
        args.remove("--pruefen")
    ziel = None
    if "--ziel" in args:
        i = args.index("--ziel")
        if i + 1 >= len(args):
            print("Aufruf: kunde_16a.py <ordner> [--ziel <zielordner>] [--pruefen]", file=sys.stderr)
            return 2
        ziel = Path(args[i + 1])
        del args[i:i + 2]
    if len(args) != 1 or (pruefen and ziel is not None):
        print("Aufruf: kunde_16a.py <ordner> [--ziel <zielordner>] [--pruefen]", file=sys.stderr)
        return 2
    quelle = Path(args[0])
    if not (quelle / "faelle").is_dir() or not (quelle / "erwartet").is_dir():
        print("Ordner ohne faelle/ oder erwartet/", file=sys.stderr)
        return 2
    try:
        if ziel is not None:
            for teil in ("faelle", "erwartet"):
                (ziel / teil).mkdir(parents=True, exist_ok=True)
                for datei in sorted((quelle / teil).glob("*.json")):
                    shutil.copyfile(datei, ziel / teil / datei.name)
        ort = ziel if ziel is not None else quelle
        zahl = 0
        for pfad in sorted((ort / "faelle").glob("*.json")):
            erw_pfad = ort / "erwartet" / pfad.name
            neu = umstellen(pfad.stem, lesen(pfad), lesen(erw_pfad))
            if neu is None:
                continue
            zahl += 1
            if not pruefen:
                pfad.write_text(text(neu[0]), encoding="utf-8")
                erw_pfad.write_text(text(neu[1]), encoding="utf-8")
    except (OSError, ValueError, KeyError, IndexError, TypeError):
        print("Fehler beim Lesen oder Schreiben eines Falls", file=sys.stderr)
        return 2
    print(f"umgestellt: {zahl}")
    return 1 if pruefen and zahl else 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
