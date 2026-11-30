"""pfadform.py: the working folder of a start in Windows form, for the Windows packages of `dienst` and `bruecke`.

Contract `dienst`, section 21 point 18: under Windows `arbeitsordner` is a Windows path (`C:\\...`, any drive), and a POSIX path is
`start.ordner_ungueltig`. The cases in the repo stay byte for byte as they are; they name POSIX paths, as under Linux and macOS. The
package builder maps them in its copies to the Windows form of the same folder, so that every case checks the same under Windows:

- `windows_form`: `/a/b` becomes `C:\\a\\b`; a relative text keeps its form with `\\` for `/` (`relativ/x` becomes `relativ\\x`), the
  empty text stays empty. A POSIX text of more than 1022 bytes loses the two bytes after its first `/` before that, so that the Windows
  form has the same number of bytes (the cases at the limit of 1024 bytes keep their limit; `C:` adds two bytes).
- In a case: every text under the key `arbeitsordner`, and `ordner` of the sessions of a Bestand written before the start
  (`bestand.vorher.sitzungen[].ordner`, the working folder of an earlier start).
- In an expectation: every text of the map of the case under `arbeitsordner` and under `ordner` of a session (`sitzungen[]`), and the line `START=<start file>` of the
  fixed child in a picture (`zeilen`) or in the lines of the carrier (`traeger_zeilen`): the start file is read back, the folder
  replaced and the line wrapped again at the width of the picture; the cursor of the picture and of the session in the state of the
  core (`antwort.kern.sitzungen[].cursor`) moves with the rows.
- A case of `GEGENFORM` names the folder in the form of the other system (a Windows path; under Linux and macOS it is
  `start.ordner_ungueltig`). Under Windows it gets the POSIX form of that folder, which is `start.ordner_ungueltig` there.

Every mapping checks itself: the old picture must come back from the old start file with the same wrap, and no POSIX text of a start
of the case may stay in its expectation. Otherwise `Passt` (exit 1 of the builder). Standard library only.
"""
from __future__ import annotations

import collections
import json
from pathlib import Path

from winpaket import Passt

LAUFWERK = "C:"
ORDNER_MAX = 1024
# the cases whose folder is in the form of the other system (contract dienst, section 21 point 18)
GEGENFORM = {"di12_starten_ordner_fremde_form"}


def windows_form(p):
    """The Windows form of the POSIX text `p` (see the head); anything that is no text stays as it is."""
    if not isinstance(p, str):
        return p
    if not p.startswith("/"):
        return p.replace("/", "\\")
    roh = p.encode("utf-8")
    if len(roh) + len(LAUFWERK) > ORDNER_MAX:
        roh = roh[:1] + roh[3:]
        try:
            p = roh.decode("utf-8")
        except UnicodeDecodeError as e:
            raise Passt("kuerzen trennt ein Zeichen: %r" % p[:40]) from e
    return LAUFWERK + p.replace("/", "\\")


def posix_form(p):
    """The POSIX form of a Windows text `C:\\a\\b` (for the cases of GEGENFORM)."""
    if not (isinstance(p, str) and len(p) > 2 and p[1] == ":" and p[2] == "\\"):
        raise Passt("kein Windows-Pfad: %r" % (p,))
    return p[2:].replace("\\", "/")


def _kanon(x) -> str:
    """The canonical JSON of the service (`starten::kanon`): compact, keys sorted, no `\\u` escape outside ASCII."""
    return json.dumps(x, ensure_ascii=False, sort_keys=True, separators=(",", ":"))


def _texte(x, aus):
    """Collects the texts under the key `arbeitsordner`."""
    if isinstance(x, dict):
        for k, v in x.items():
            if isinstance(v, str) and k == "arbeitsordner":
                aus.append(v)
            _texte(v, aus)
    elif isinstance(x, list):
        for v in x:
            _texte(v, aus)


def _ersetzen(x, karte, schluessel, zaehler, in_sitzungen=False):
    if isinstance(x, dict):
        neu = {}
        for k, v in x.items():
            if isinstance(v, str) and v in karte and (k in schluessel or (in_sitzungen and k == "ordner")):
                neu[k] = karte[v]
                zaehler["werte"] += 1
            else:
                neu[k] = _ersetzen(v, karte, schluessel, zaehler, k == "sitzungen")
        return neu
    if isinstance(x, list):
        return [_ersetzen(v, karte, schluessel, zaehler, in_sitzungen) for v in x]
    return x


def karte_des_falls(name: str, fall) -> dict:
    """{old text: new text} for every folder of the case."""
    alt = []
    _texte(fall, alt)
    abbilden = posix_form if name in GEGENFORM else windows_form
    return {p: abbilden(p) for p in alt}


def fall_abbilden(name: str, fall, zaehler):
    """The case with every folder in Windows form, and its map."""
    karte = karte_des_falls(name, fall)
    return _ersetzen(fall, karte, {"arbeitsordner"}, zaehler), karte


# ---- the picture: the line START=<start file> of the fixed child, wrapped at the width of the picture ----

def _umbrechen(zeile: str, breite: int) -> list[str]:
    if not zeile:
        return [""]
    return [zeile[i:i + breite] for i in range(0, len(zeile), breite)]


def _logische_zeilen(zeilen: list[str], breite: int) -> list[tuple[int, int, str]]:
    """(first row, number of rows, text): a full row continues in the next one (the wrap of the terminal)."""
    aus, i = [], 0
    while i < len(zeilen):
        j = i
        while len(zeilen[j]) == breite and j + 1 < len(zeilen):
            j += 1
        aus.append((i, j - i + 1, "".join(zeilen[i:j + 1])))
        i = j + 1
    return aus


def _start_neu(text: str, karte: dict) -> str | None:
    """`START=<start file>` with the folder replaced; None when the text is no complete line of a start file."""
    if not text.startswith("START="):
        return None
    try:
        start = json.loads(text[len("START="):])
    except ValueError:
        return None
    if not isinstance(start, dict) or _kanon(start) != text[len("START="):]:
        return None
    if isinstance(start.get("arbeitsordner"), str) and start["arbeitsordner"] in karte:
        start["arbeitsordner"] = karte[start["arbeitsordner"]]
    return "START=" + _kanon(start)


def _verdeckter_anfang(text: str, karte: dict) -> str | None:
    """A picture that scrolled shows only the end of the line START: its start is `START={"arbeitsordner":"<folder>"`, and
    the visible text begins inside the folder. Returns the whole line, or None."""
    for alt in karte:
        kopf = 'START={"arbeitsordner":' + json.dumps(alt, ensure_ascii=False)
        j = text.find('",') + 1
        if j > 0 and kopf.endswith(text[:j]) and kopf != text[:j]:
            return kopf + text[j:]
    return None


def _cursorzeile(zeilen: list[str], cursor) -> int:
    """The row of the cursor; without a cursor (lines of the carrier) the row after the last row with text."""
    if cursor is not None:
        return cursor[0]
    belegt = [i for i, z in enumerate(zeilen) if z]
    return min(belegt[-1] + 1, len(zeilen) - 1) if belegt else 0


def _bild_aus(reihen: list[str], hoehe: int, verdeckt: bool) -> tuple[list[str], int]:
    """The picture of the rows up to the cursor row: the last `hoehe` rows, padded; and the row of the cursor."""
    if len(reihen) >= hoehe:
        return reihen[-hoehe:], hoehe - 1
    if verdeckt:
        raise Passt("der verdeckte Anfang wuerde sichtbar")
    return reihen + [""] * (hoehe - len(reihen)), len(reihen) - 1


def bild_abbilden(zeilen: list[str], breite: int, cursor, karte: dict, zaehler):
    """The rows of a picture with every line START of the case wrapped again; returns (rows, cursor). The terminal writes the lines
    from the top, wraps a line at `breite` and scrolls when the cursor row would leave the picture. The old picture must come back
    from the same model, otherwise Passt."""
    hoehe = len(zeilen)
    r = _cursorzeile(zeilen, cursor)
    if any(zeilen[r + 1:]):
        raise Passt("Text unter dem Cursor")
    logisch = _logische_zeilen(zeilen[:r + 1], breite)
    alt_reihen, neu_reihen, verdeckt, treffer = [], [], False, False
    for k, (i, n, text) in enumerate(logisch):
        neu = _start_neu(text, karte)
        ganz = text
        if neu is None and k == 0:
            g = _verdeckter_anfang(text, karte)
            if g is not None:
                ganz, neu, verdeckt = g, _start_neu(g, karte), True
        if neu is None:
            if "START=" in text:
                raise Passt("Zeile START ist keine Startdatei: %r" % text[:80])
            alt_reihen += zeilen[i:i + n]
            neu_reihen += zeilen[i:i + n]
            continue
        treffer = True
        alt_reihen += _umbrechen(ganz, breite)
        neu_reihen += _umbrechen(neu, breite)
    if not treffer:
        return zeilen, cursor
    alt_bild, alt_r = _bild_aus(alt_reihen, hoehe, verdeckt)
    if alt_bild != zeilen or alt_r != r:
        raise Passt("das alte Bild kommt aus dem Modell nicht wieder")
    neu_bild, neu_r = _bild_aus(neu_reihen, hoehe, verdeckt)
    zaehler["bilder"] += 1
    return neu_bild, (None if cursor is None else [neu_r, *cursor[1:]])


def _breite_von(x):
    gefunden = set()

    def g(y):
        if isinstance(y, dict):
            if isinstance(y.get("groesse"), list) and "zeilen" in y:
                gefunden.add(y["groesse"][0])
            for v in y.values():
                g(v)
        elif isinstance(y, list):
            for v in y:
                g(v)
    g(x)
    return gefunden


def _bilder(x, karte, zaehler, breite=None, schub=None):
    if isinstance(x, dict):
        x = dict(x)
        if isinstance(x.get("zeilen"), list) and isinstance(x.get("groesse"), list):
            x["zeilen"], c = bild_abbilden(x["zeilen"], x["groesse"][0], x.get("cursor"), karte, zaehler)
            if "cursor" in x:
                x["cursor"] = c
        if isinstance(x.get("traeger_zeilen"), dict):
            if breite is None and any(any(karte_text in z for karte_text in ("START=", "arbeitsordner")) for zz in x["traeger_zeilen"].values()
                                      for z in zz):
                raise Passt("traeger_zeilen mit START ohne Breite eines Bildes")
            if breite is not None:
                neu = {s: bild_abbilden(z, breite, None, karte, zaehler)[0] for s, z in x["traeger_zeilen"].items()}
                for s, z in neu.items():
                    if schub is not None and z != x["traeger_zeilen"][s]:
                        # the cursor row of the session moves with the rows of its carrier (kern.sitzungen[].cursor)
                        schub[s] = _cursorzeile(z, None) - _cursorzeile(x["traeger_zeilen"][s], None)
                x["traeger_zeilen"] = neu
        for k, v in x.items():
            if k not in ("zeilen", "traeger_zeilen"):
                x[k] = _bilder(v, karte, zaehler, breite, schub)
        return x
    if isinstance(x, list):
        return [_bilder(v, karte, zaehler, breite, schub) for v in x]
    return x


def _kern_cursor(e, schub: dict, zaehler):
    """The cursor of a session in the state of the core (`antwort.kern.sitzungen[]`, by `id`) moves like the rows of its carrier."""
    kern = ((e.get("antwort") or {}).get("kern") or {}) if isinstance(e, dict) else {}
    for sitzung in kern.get("sitzungen") or []:
        n = schub.get(sitzung.get("id")) if isinstance(sitzung, dict) else None
        if n and isinstance(sitzung.get("cursor"), list):
            sitzung["cursor"] = [sitzung["cursor"][0] + n, *sitzung["cursor"][1:]]
            zaehler["kerncursor"] += 1
    return e


def erwartung_abbilden(name: str, erwartung, karte: dict, zaehler):
    """The expectation with every folder of the case in Windows form (see the head)."""
    if not karte:
        return erwartung
    neu = _ersetzen(erwartung, karte, {"arbeitsordner"}, zaehler)
    if isinstance(neu.get("ausgabe"), dict):
        ergebnisse = []
        alle = _breite_von(neu)
        alle = alle if len(alle) == 1 else set()
        for e in neu["ausgabe"].get("ergebnisse") or []:
            breiten = _breite_von(e)
            # lines of the carrier take the width of the picture of the same result; with pictures of several widths there is none
            breiten = breiten if len(breiten) == 1 else set()
            schub = {}
            neu_e = _bilder(e, karte, zaehler, next(iter(breiten or alle), None), schub)
            ergebnisse.append(_kern_cursor(neu_e, schub, zaehler))
        if "ergebnisse" in neu["ausgabe"]:
            neu["ausgabe"]["ergebnisse"] = ergebnisse
    rest = []
    _rest_suchen(neu, {p for p in karte if p != karte[p] and len(p) > 3}, rest)
    if rest:
        raise Passt("%s: POSIX-Pfad bleibt in der Erwartung: %r" % (name, rest[0][:80]))
    return neu


def _rest_suchen(x, alt, aus):
    if isinstance(x, dict):
        for v in x.values():
            _rest_suchen(v, alt, aus)
    elif isinstance(x, list):
        for v in x:
            _rest_suchen(v, alt, aus)
    elif isinstance(x, str):
        if x in alt or any(json.dumps(a, ensure_ascii=False)[1:-1] in x for a in alt if len(a) > 8):
            aus.append(x)


def _json_text(x) -> bytes:
    return (json.dumps(x, ensure_ascii=False, indent=1, sort_keys=True) + "\n").encode("utf-8")


def satz_abbilden(basis: Path, ziel: Path | None, gegenform: bool) -> collections.Counter:
    """Maps every case of `basis/faelle` and its expectation in `basis/erwartet`. With `ziel`, writes each changed file over its
    byte copy in `ziel/faelle` and `ziel/erwartet` (made before by `winpaket.kopieren`); an unchanged file keeps its bytes. With
    `gegenform`, every case of GEGENFORM must be in the set. Returns the counts."""
    zaehler = collections.Counter()
    namen = {p.stem for p in (basis / "faelle").glob("*.json")}
    if gegenform and not GEGENFORM <= namen:
        raise Passt("Fall der Gegenform fehlt: %s" % sorted(GEGENFORM - namen))
    for f in sorted((basis / "faelle").glob("*.json")):
        fall = json.loads(f.read_text(encoding="utf-8"))
        neu, karte = fall_abbilden(f.stem, fall, zaehler)
        e = basis / "erwartet" / f.name
        erw = json.loads(e.read_text(encoding="utf-8")) if e.exists() else None
        eneu = erwartung_abbilden(f.stem, erw, karte, zaehler) if erw is not None else None
        if neu != fall:
            zaehler["faelle"] += 1
            if ziel is not None:
                (ziel / "faelle" / f.name).write_bytes(_json_text(neu))
        if eneu != erw:
            zaehler["erwartungen"] += 1
            if ziel is not None:
                (ziel / "erwartet" / f.name).write_bytes(_json_text(eneu))
    return zaehler


def zeile(z: collections.Counter) -> str:
    return "Windows-Form: %d Faelle und %d Erwartungen, %d Werte, %d Bilder neu umbrochen, %d Cursor im Kern" % (
        z["faelle"], z["erwartungen"], z["werte"], z["bilder"], z["kerncursor"])
