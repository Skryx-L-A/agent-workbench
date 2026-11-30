"""selbsttest_pfadform.py: checks `pfadform.py` on any system, without Windows (contract `dienst` section 21 point 18).

  python3 -I -B selbsttest_pfadform.py

Checked: the Windows form of single texts (also at the limit of 1024 bytes), the POSIX form of the cases of GEGENFORM, the new wrap
of a line START in a picture and its cursor, the refusal of a picture that does not come back from the model, the refusal of an
expectation that keeps a POSIX path, the folder under `ordner` of a session, and the real sets of `dienst` and `bruecke`: no start
of a mapped case keeps a POSIX folder, the case of GEGENFORM has only POSIX folders.

Counter-check: each mutant of the text of `pfadform.py` below must turn at least one check red; a mutant that stays green is a
finding. Exit 0 all green and every mutant caught, 1 otherwise.
"""
from __future__ import annotations

import importlib.util
import json
import sys
import tempfile
from pathlib import Path

HIER = Path(__file__).resolve().parent
sys.path.insert(0, str(HIER))
import winpaket  # noqa: E402

RUST = HIER.parent.parent.parent
SAETZE = {"dienst": (RUST / "crates" / "dienst" / "tests", True),
          "bruecke": (RUST / "crates" / "bruecke" / "tests" / "aussen" / "aussentests", False)}

MUTANTEN = [
    ("ohne Laufwerk", 'LAUFWERK = "C:"', 'LAUFWERK = ""'),
    ("ohne Kuerzen an der Grenze", "if len(roh) + len(LAUFWERK) > ORDNER_MAX:", "if len(roh) > 10 ** 9:"),
    ("relativ ohne Backslash", '        return p.replace("/", "\\\\")\n    roh', "        return p\n    roh"),
    ("kein neuer Umbruch", "        neu_reihen += _umbrechen(neu, breite)", "        neu_reihen += _umbrechen(ganz, breite)"),
    ("Cursor bleibt", "return neu_bild, (None if cursor is None else [neu_r, *cursor[1:]])", "return neu_bild, cursor"),
    ("keine Selbstpruefung des Bildes", "    if alt_bild != zeilen or alt_r != r:", "    if False:"),
    ("keine Restsuche", "    if rest:", "    if False:"),
    ("Gegenform vergessen", "posix_form if name in GEGENFORM else windows_form", "windows_form"),
    ("Cursor im Kern bleibt", 'sitzung["cursor"] = [sitzung["cursor"][0] + n, *sitzung["cursor"][1:]]', 'sitzung["cursor"] = list(sitzung["cursor"])'),
    ("ordner der Sitzung bleibt", '(in_sitzungen and k == "ordner")', "False"),
]


def laden(text: str, ordner: Path):
    p = ordner / "pfadform_probe.py"
    p.write_text(text, encoding="utf-8")
    spec = importlib.util.spec_from_file_location("pfadform_probe", p)
    m = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(m)
    return m


def wirft(f) -> bool:
    try:
        f()
    except winpaket.Passt:
        return True
    return False


def pruefen(pf) -> list[str]:
    rot = []
    z = __import__("collections").Counter()
    # single texts
    for alt, neu in (("/home/beispiel/pröjekt", "C:\\home\\beispiel\\pröjekt"), ("relativ/x", "relativ\\x"), ("", ""),
                     ("/", "C:\\"), ("rel", "rel"), (3, 3)):
        if pf.windows_form(alt) != neu:
            rot.append("windows_form(%r) = %r statt %r" % (alt, pf.windows_form(alt), neu))
    for laenge in (1024, 1025):
        alt = ("/a" * 600)[:laenge - 3] + "abc"
        neu = pf.windows_form(alt)
        if len(neu.encode()) != laenge or not neu.startswith("C:\\a\\"):
            rot.append("Grenze %d: %d Byte" % (laenge, len(neu.encode())))
    oe = "/" + "ö" * 511 + "x"
    if len(pf.windows_form(oe).encode()) != 1024:
        rot.append("Grenze mit zwei Byte je Zeichen")
    if pf.posix_form("D:\\a\\b") != "/a/b" or not wirft(lambda: pf.posix_form("/a")):
        rot.append("posix_form")
    # a picture of width 20: BEREIT, a line START over two rows (37 characters; 41 in Windows form, three rows), ENDE, cursor below
    karte = {"/a/bc": "C:\\a\\bc"}
    start = 'START={"arbeitsordner":"/a/bc","x":1}'
    zeilen = ["BEREIT", start[:20], start[20:], "ENDE", "", ""]
    neu_start = 'START={"arbeitsordner":"C:\\\\a\\\\bc","x":1}'
    soll = ["BEREIT", neu_start[:20], neu_start[20:40], neu_start[40:], "ENDE", ""]
    try:
        bild, cursor = pf.bild_abbilden(zeilen, 20, [4, 0, True], karte, z)
        if bild != soll or cursor != [5, 0, True]:
            rot.append("Bild: %r, Cursor %r" % (bild, cursor))
    except winpaket.Passt as e:
        rot.append("Bild: Passt %s" % e)
    # the same picture scrolled by one row: BEREIT is gone, the cursor stays in the last row
    try:
        bild, cursor = pf.bild_abbilden(["BEREIT", start[:20], start[20:], "ENDE", ""], 20, [4, 0, True], karte, z)
        if bild != [neu_start[:20], neu_start[20:40], neu_start[40:], "ENDE", ""] or cursor != [4, 0, True]:
            rot.append("Bild mit Rollen: %r, Cursor %r" % (bild, cursor))
    except winpaket.Passt as e:
        rot.append("Bild mit Rollen: Passt %s" % e)
    # the cursor of the session in the state of the core follows the rows of its carrier
    e = {"ausgabe": {"ergebnisse": [{"abbild": {"groesse": [20, 6], "zeilen": zeilen, "cursor": [4, 0, True]},
                                     "antwort": {"dienst": {"traeger_zeilen": {"s-1": zeilen}},
                                                 "kern": {"sitzungen": [{"id": "s-1", "cursor": [4, 0, True]}]}}}]}}
    try:
        neu = pf.erwartung_abbilden("x", e, karte, z)["ausgabe"]["ergebnisse"][0]
        if neu["antwort"]["kern"]["sitzungen"][0]["cursor"] != [5, 0, True] or neu["antwort"]["dienst"]["traeger_zeilen"]["s-1"] != soll:
            rot.append("Cursor im Kern: %r" % neu["antwort"]["kern"]["sitzungen"][0]["cursor"])
    except winpaket.Passt as ex:
        rot.append("Cursor im Kern: Passt %s" % ex)
    if not wirft(lambda: pf.bild_abbilden(["BEREIT", start[:19], start[19:], "ENDE", "", ""], 20, [4, 0, True], karte, z)):
        rot.append("ein falscher alter Umbruch gilt")
    # a picture that scrolled so far that the start of the line START is hidden; the visible rows begin inside the folder
    lang = "/" + "x" * 50
    voll = 'START={"arbeitsordner":"%s","x":1}' % lang
    reihen = [voll[i:i + 20] for i in range(0, len(voll), 20)]
    karte_l = {lang: pf.windows_form(lang)}
    neu_voll = 'START={"arbeitsordner":%s,"x":1}' % json.dumps(pf.windows_form(lang))
    neu_reihen = [neu_voll[i:i + 20] for i in range(0, len(neu_voll), 20)]
    sicht = reihen[1:] + ["ENDE", ""]
    try:
        bild, cursor = pf.bild_abbilden(sicht, 20, [len(sicht) - 1, 0, True], karte_l, z)
        soll_l = (neu_reihen + ["ENDE", ""])[-len(sicht):]
        if bild != soll_l or cursor != [len(sicht) - 1, 0, True]:
            rot.append("verdeckter Anfang: %r" % bild)
    except winpaket.Passt as e:
        rot.append("verdeckter Anfang: Passt %s" % e)
    # the same rows shifted by one character do not come from any line START: refused
    schief = "".join(reihen)[21:]
    schief = [schief[i:i + 20] for i in range(0, len(schief), 20)] + ["ENDE", ""]
    if not wirft(lambda: pf.bild_abbilden(schief, 20, [len(schief) - 1, 0, True], karte_l, z)):
        rot.append("ein verschobener verdeckter Anfang gilt")
    # an expectation: ordner of a session is mapped, a POSIX path under another key is refused
    erw = {"ausgabe": {"ergebnisse": [{"nachrichten": [{"sitzungen": [{"ordner": "/a/b"}]}]}]}}
    try:
        neu = pf.erwartung_abbilden("x", erw, {"/a/b/c": "C:\\a\\b\\c", "/a/b": "C:\\a\\b"}, z)
        if neu["ausgabe"]["ergebnisse"][0]["nachrichten"][0]["sitzungen"][0]["ordner"] != "C:\\a\\b":
            rot.append("ordner der Sitzung")
    except winpaket.Passt as e:
        rot.append("ordner der Sitzung: Passt %s" % e)
    if not wirft(lambda: pf.erwartung_abbilden("x", {"ausgabe": {"pfad": "/home/beispiel/x"}}, {"/home/beispiel/x": "C:\\home\\beispiel\\x"}, z)):
        rot.append("ein POSIX-Pfad bleibt in der Erwartung")
    # the real sets
    for name, (basis, gegenform) in SAETZE.items():
        try:
            pf.satz_abbilden(basis, None, gegenform)
        except winpaket.Passt as e:
            rot.append("%s: Passt %s" % (name, e))
            continue
        for f in sorted((basis / "faelle").glob("*.json")):
            neu, _ = pf.fall_abbilden(f.stem, json.loads(f.read_text(encoding="utf-8")), z)
            texte = []
            pf._texte(neu, texte)
            posix = [t for t in texte if t.startswith("/")]
            if f.stem in pf.GEGENFORM and (not texte or len(posix) != len(texte)):
                rot.append("%s: %s nicht in POSIX-Form" % (name, f.stem))
            elif f.stem not in pf.GEGENFORM and posix:
                rot.append("%s: %s behaelt %r" % (name, f.stem, posix[0][:30]))
    return rot


def main() -> int:
    text = (HIER / "pfadform.py").read_text(encoding="utf-8")
    fehler = 0
    with tempfile.TemporaryDirectory() as t:
        ordner = Path(t)
        befund = pruefen(laden(text, ordner))
        print("pfadform: %s" % ("gruen" if not befund else "ROT " + "; ".join(befund)))
        fehler += bool(befund)
        for name, a, b in MUTANTEN:
            if text.count(a) != 1:
                print("Mutant %r: Stelle %d mal statt 1" % (name, text.count(a)))
                fehler += 1
                continue
            befund = pruefen(laden(text.replace(a, b), ordner))
            if befund:
                print("Mutant %r: rot (%s)" % (name, befund[0][:160]))
            else:
                print("Mutant %r: UEBERLEBT" % name)
                fehler += 1
    print("selbsttest_pfadform: %s" % ("gruen" if not fehler else "%d Befunde" % fehler))
    return 1 if fehler else 0


if __name__ == "__main__":
    sys.exit(main())
