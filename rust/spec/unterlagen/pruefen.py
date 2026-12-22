#!/usr/bin/env python3
"""Checker of the contract `unterlagen` (rust/spec/VERTRAEGE.md in this folder).

Without arguments: builds every case of faelle/ in a temporary folder, runs `pruefe` on it and compares exit code and
output with erwartet/ (this is how gates.sh vertraege runs it). `pruefe`: checks the product documents of one state
against the results of the outside tests of that state. `alte-namen`: prints the command names of the old stack.
Standard library only; no clock, no randomness, no network.
"""

import json
import os
import re
import sys
import tempfile
from pathlib import Path

HIER = Path(__file__).resolve().parent
# Mutants of this checker, only for the counter probe (gegenprobe.sh): U1 misses statements without an identifier,
# U2 takes nicht_gelaufen as green, U3 does not check the commit of the rows, U4 finds no old name in code blocks,
# U5 takes no role group of the package as a product name (section 4, rule 5).
MUTANT = os.environ.get("UNTERLAGEN_MUTANT", "")

# The sources of the role groups of the package (section 4, rule 5): postinst and preinst of the Ubuntu package.
GRUPPEN_QUELLEN = ("rust/paket/ubuntu-26.04-x64/postinst", "rust/paket/ubuntu-26.04-x64/preinst")
GRUPPE_VORGABE = re.compile(r"^\s*ROLLENGRUPPE=\$\{1:-([A-Za-z0-9_-]+)\}", re.MULTILINE)
GRUPPE_AUFRUF = re.compile(r"^rollengruppe ([A-Za-z0-9_-]+) ", re.MULTILINE)
GRUPPE_LISTE = re.compile(r'^SN_ROLLEN="([^"]+)"', re.MULTILINE)

KENNUNG = re.compile(r"A[0-9]{2,3}")
LISTENMARKE = re.compile(r"(?:[-*+] |[0-9]+\. )")
MARKE = re.compile(r"\*\*Schutz")
MARKE_GUELTIG = re.compile(r"\*\*Schutz \[(A[0-9]{2,3}(?:, A[0-9]{2,3})*)\]:\*\*")
# Protection words (section 2): word starts and two whole words, case ignored. A letter before the match is not allowed.
SCHUTZWORT = re.compile(
    r"(?<![^\W\d_])(?:schütz|geschützt|schutz|verhinder|verschlüssel|(?:ge)?sperrt(?![^\W\d_]))",
    re.IGNORECASE,
)
WORTREST = re.compile(r"[^\W\d_]*")
STAND = re.compile(r"[0-9a-f]{40}")
LAUF = re.compile(r"[a-z0-9._-]{1,64}")
KOPF = ["kennung", "ergebnis", "lauf", "beleg", "commit"]
ERGEBNISSE = {"gruen", "rot", "nicht_gelaufen"}
ENDUNGEN = (".sh", ".py")
DIENSTE = re.compile(r"pub const DIENSTE: \[&str; [0-9]+\] = \[([^\]]*)\];")


class Eingabe(Exception):
    """An input that is not fit (exit 2); the argument is the reason of section 6."""


def lesen(pfad):
    try:
        return Path(pfad).read_bytes().decode("utf-8")
    except (OSError, UnicodeDecodeError) as e:
        raise Eingabe(f"lesen:{Path(pfad).name}") from e


def ergebnisse_lesen(pfad, stand):
    """The rows of aussentests.tsv (section 3) as {identifier: result}."""
    zeilen = lesen(pfad).split("\n")
    if zeilen and zeilen[-1] == "":
        zeilen.pop()
    if not zeilen or zeilen[0].split("\t") != KOPF:
        raise Eingabe("ergebnis_kopf")
    tabelle = {}
    for n, zeile in enumerate(zeilen[1:], start=2):
        felder = zeile.split("\t")
        if len(felder) != 5:
            raise Eingabe(f"ergebnis_zeile:{n}")
        kennung, ergebnis, lauf, beleg, commit = felder
        if not (
            KENNUNG.fullmatch(kennung)
            and ergebnis in ERGEBNISSE
            and LAUF.fullmatch(lauf)
            and 1 <= len(beleg) <= 200
            and STAND.fullmatch(commit)
        ):
            raise Eingabe(f"ergebnis_zeile:{n}")
        if kennung in tabelle:
            raise Eingabe(f"ergebnis_doppelt:{kennung}")
        if MUTANT != "U3" and commit != stand:
            raise Eingabe(f"ergebnis_anderer_stand:{n}")
        tabelle[kennung] = ergebnis
    if not tabelle:
        raise Eingabe("ergebnis_leer")
    return tabelle


def namen_lesen(pfad):
    return [z.strip() for z in lesen(pfad).split("\n") if z.strip()]


def bloecke(text):
    """The paragraphs and list items of a text, outside code blocks and headings: [(line, column of the text, text)].
    Every table row is a paragraph of its own."""
    aus = []
    offen = None
    im_code = False
    for nr, zeile in enumerate(text.split("\n"), start=1):
        if zeile.lstrip().startswith("```"):
            im_code = not im_code
            offen = None
            continue
        if im_code:
            continue
        roh = zeile.strip()
        if not roh or roh.startswith("#"):
            offen = None
            continue
        einzug = len(zeile) - len(zeile.lstrip())
        marke = LISTENMARKE.match(roh)
        if roh.startswith("|"):
            aus.append([nr, einzug + 1, roh])
            offen = None
        elif marke:
            offen = [nr, einzug + marke.end() + 1, roh[marke.end():]]
            aus.append(offen)
        elif offen is None:
            offen = [nr, einzug + 1, roh]
            aus.append(offen)
        else:
            offen[2] += " " + roh
    return aus


def code_zeilen(text):
    """The line numbers that lie in code blocks, the fence lines included."""
    drin = set()
    im_code = False
    for nr, zeile in enumerate(text.split("\n"), start=1):
        if zeile.lstrip().startswith("```"):
            drin.add(nr)
            im_code = not im_code
        elif im_code:
            drin.add(nr)
    return drin


def name_muster(name):
    return re.compile(r"(?<![A-Za-z0-9_./-])" + re.escape(name) + r"(?![A-Za-z0-9_-])(?!\.[A-Za-z0-9])")


def datei_pruefen(name, text, tabelle, alte):
    """The findings of one document: [(line, column, code, value)]."""
    funde = []
    for nr, spalte, inhalt in bloecke(text):
        if MARKE.match(inhalt):
            gueltig = MARKE_GUELTIG.match(inhalt)
            if gueltig is None:
                if MUTANT != "U1":
                    funde.append((nr, spalte, "unterlagen.aussage_ohne_kennung", "**Schutz"))
                continue
            start = spalte + gueltig.start(1)
            for treffer in KENNUNG.finditer(gueltig.group(1)):
                kennung = treffer.group(0)
                ort = start + treffer.start()
                if kennung not in tabelle:
                    funde.append((nr, ort, "unterlagen.kennung_ohne_zeile", kennung))
                elif tabelle[kennung] != "gruen" and not (MUTANT == "U2" and tabelle[kennung] == "nicht_gelaufen"):
                    funde.append((nr, ort, "unterlagen.kennung_nicht_gruen", kennung))
            continue
        wort = SCHUTZWORT.search(inhalt)
        if wort is not None and MUTANT != "U1":
            ganz = WORTREST.match(inhalt, wort.end())
            funde.append((nr, spalte + wort.start(), "unterlagen.aussage_ohne_kennung", wort.group(0) + ganz.group(0)))
    im_code = code_zeilen(text)
    muster = [(n, name_muster(n)) for n in alte]
    for nr, zeile in enumerate(text.split("\n"), start=1):
        if MUTANT == "U4" and nr in im_code:
            continue
        for n, m in muster:
            for treffer in m.finditer(zeile):
                funde.append((nr, treffer.start() + 1, "unterlagen.alter_name", n))
    funde.sort()
    return [f"{code} {name}:{nr} {wert}" for nr, _, code, wert in funde]


def pruefe(stand, ordner, ergebnis_pfad, namen_pfad):
    """The check of section 5: (exit code, output lines)."""
    try:
        if not STAND.fullmatch(stand):
            raise Eingabe("stand_form")
        tabelle = ergebnisse_lesen(ergebnis_pfad, stand)
        dateien = sorted(p for p in Path(ordner).glob("*.md") if p.is_file()) if Path(ordner).is_dir() else []
        if not dateien:
            raise Eingabe("unterlagen_leer")
        texte = [(p.name, lesen(p)) for p in dateien]
        alte = namen_lesen(namen_pfad)
    except Eingabe as e:
        return 2, [f"unterlagen.eingabe {e.args[0]}"]
    zeilen = []
    for name, text in texte:
        zeilen += datei_pruefen(name, text, tabelle, alte)
    ohne = sum(z.startswith("unterlagen.aussage_ohne_kennung ") for z in zeilen)
    nicht = sum(z.startswith(("unterlagen.kennung_ohne_zeile ", "unterlagen.kennung_nicht_gruen ")) for z in zeilen)
    alt = sum(z.startswith("unterlagen.alter_name ") for z in zeilen)
    zeilen.append(f"aussagen_ohne_kennung={ohne} kennungen_ohne_gruen={nicht} alte_namen={alt}")
    return (0 if ohne == nicht == alt == 0 else 1), zeilen


def produktnamen(wurzel):
    """The names of the packages and programs of the product (`rust/crates/*/Cargo.toml`). Imports tomllib (Python 3.11 or
    later) only when a crate exists, so that the check of the documents and the cases also run on an older Python."""
    namen = set()
    tomls = sorted((wurzel / "rust" / "crates").glob("*/Cargo.toml"))
    if tomls:
        import tomllib
    for toml in tomls:
        daten = tomllib.loads(toml.read_text(encoding="utf-8"))
        name = daten.get("package", {}).get("name")
        if isinstance(name, str):
            namen.add(name)
        for b in daten.get("bin", []):
            if isinstance(b.get("name"), str):
                namen.add(b["name"])
    # The Windows services of the product: the constant DIENSTE of the platform layer (section 4, rule 4).
    einrichten = wurzel / "rust" / "crates" / "plattform" / "src" / "einrichten.rs"
    if einrichten.is_file():
        liste = DIENSTE.search(einrichten.read_text(encoding="utf-8"))
        if liste is not None:
            namen.update(re.findall(r'"([^"]+)"', liste.group(1)))
    # The role groups of the package: the names that postinst and preinst create (section 4, rule 5). Read from the
    # sources, as the services are; the mutant U5 leaves them out.
    if MUTANT != "U5":
        for quelle in GRUPPEN_QUELLEN:
            datei = wurzel / quelle
            if datei.is_file():
                text = datei.read_text(encoding="utf-8")
                namen.update(GRUPPE_VORGABE.findall(text))
                namen.update(GRUPPE_AUFRUF.findall(text))
                for liste in GRUPPE_LISTE.findall(text):
                    namen.update(liste.split())
    return namen


def alte_namen(wurzel, stapel="shell"):
    """The command names of the old stack (section 4), sorted. `stapel` is the folder of its programs; only a case sets
    another one (section 7), the command `alte-namen` always reads the default."""
    wurzel = Path(wurzel)
    namen = set()
    shell = wurzel / stapel
    if shell.is_dir():
        for p in sorted(shell.iterdir()):
            if not p.is_file():
                continue
            if p.name.endswith(ENDUNGEN):
                namen.add(p.name)
                namen.add(p.name.rsplit(".", 1)[0])
            elif os.access(p, os.X_OK):
                namen.add(p.name)
    paket = wurzel / "app" / "package.json"
    if paket.is_file():
        daten = json.loads(paket.read_text(encoding="utf-8"))
        b = daten.get("bin")
        if isinstance(b, dict):
            namen.update(k for k in b if isinstance(k, str))
        elif isinstance(b, str) and isinstance(daten.get("name"), str):
            namen.add(daten["name"])
    namen = {n for n in namen if "-" in n or "_" in n}
    return sorted(namen - produktnamen(wurzel))


def fall_pruefen(pfad, erwartet_pfad):
    """One case of section 7: None when equal, else the difference as text."""
    fall = json.loads(pfad.read_text(encoding="utf-8"))
    soll = json.loads(erwartet_pfad.read_text(encoding="utf-8"))
    with tempfile.TemporaryDirectory(prefix="unterlagen-fall-") as tmp:
        t = Path(tmp)
        ordner = t / "unterlagen"
        ordner.mkdir()
        for name, text in fall.get("unterlagen", {}).items():
            (ordner / name).write_text(text, encoding="utf-8")
        tsv = t / "aussentests.tsv"
        if fall.get("aussentests") is not None:
            tsv.write_text(fall["aussentests"], encoding="utf-8")
        namen = t / "alte-namen.txt"
        if "wurzel" in fall:
            # A made-up tree (section 7): its old names come from the same reading as `alte-namen <wurzel>`.
            wurzel = t / "wurzel"
            wurzel.mkdir()
            stapel = fall.get("stapel", "shell")
            for rel, text in fall["wurzel"].items():
                datei = wurzel / rel
                datei.parent.mkdir(parents=True, exist_ok=True)
                datei.write_text(text, encoding="utf-8")
                if rel.startswith(stapel + "/"):
                    datei.chmod(0o755)
            alte = alte_namen(wurzel, stapel)
        else:
            alte = fall.get("alte_namen", [])
        namen.write_text("".join(n + "\n" for n in alte), encoding="utf-8")
        rc, zeilen = pruefe(fall["stand"], ordner, tsv, namen)
    if rc != soll["exit"] or zeilen != soll["ausgabe"]:
        return f"exit {rc} (soll {soll['exit']}), Ausgabe {zeilen} (soll {soll['ausgabe']})"
    return None


def faelle():
    fdir, edir = HIER / "faelle", HIER / "erwartet"
    namen = sorted(p.name for p in fdir.glob("*.json"))
    soll = sorted(p.name for p in edir.glob("*.json"))
    fehler = 0
    for n in sorted(set(namen) ^ set(soll)):
        print(f"unterlagen: {n} hat kein Gegenstueck in {'erwartet' if n in namen else 'faelle'}/")
        fehler += 1
    for n in namen:
        if n not in soll:
            continue
        unterschied = fall_pruefen(fdir / n, edir / n)
        if unterschied is None:
            print(f"ok {n}")
        else:
            print(f"ABWEICHUNG {n}: {unterschied}")
            fehler += 1
    print(f"unterlagen: {len(namen)} Faelle, {fehler} Abweichungen")
    return 0 if fehler == 0 and namen else 1


AUFRUF = (
    "Aufruf: pruefen.py | pruefen.py pruefe --stand <commit> --unterlagen <ordner> --aussentests <tsv> "
    "--alte-namen <datei> | pruefen.py alte-namen <wurzel>"
)


def main(argv):
    if not argv:
        return faelle()
    if argv[0] == "alte-namen" and len(argv) == 2:
        for n in alte_namen(argv[1]):
            print(n)
        return 0
    if argv[0] == "pruefe" and len(argv) == 9:
        werte = dict(zip(argv[1::2], argv[2::2]))
        if set(werte) == {"--stand", "--unterlagen", "--aussentests", "--alte-namen"}:
            rc, zeilen = pruefe(werte["--stand"], werte["--unterlagen"], werte["--aussentests"], werte["--alte-namen"])
            for z in zeilen:
                print(z)
            return rc
    print(AUFRUF, file=sys.stderr)
    return 64


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
