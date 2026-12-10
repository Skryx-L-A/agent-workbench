"""werform.py: the answer `wer` of the viewers in Windows form, for the Windows package of `dienst`.

Contract `dienst`, DI-L11 point 4: the service reports `wer` as `{"system", "uid", "sid", "name"}`. Under Unix `uid` is the number and `sid`
is `null`; under Windows `uid` is `null` and `sid` is the SID of the account. The expectations in the repo name the Unix form with the
placeholders of the check client: `{"name": "@konto", "sid": null, "system": "@system", "uid": "@uid"}`. They stay byte for byte as they
are. The package builder maps them in its copies to

    {"name": "@konto", "sid": "@sid", "system": "@system", "uid": null}

The check is as strict as before: `uid` must be `null` (the service reports no uid under Windows), and `sid` must be the SID of the own
token, which the Windows check client (`win_anpassung.wer_ersetzen`) turns into `@sid` only when it is equal to it. No expectation is
loosened and no field is dropped.

The mapping checks itself: a block with the placeholder `@uid` or `@sid` in any other form is `Passt` (exit 1 of the builder), the keys of
a mapped block stay the same, and no `@uid` may stay anywhere in a mapped expectation. Standard library only.
"""
from __future__ import annotations

import collections
import json
from pathlib import Path

import pfadform
from winpaket import Passt

UID, SID = "@uid", "@sid"


def _unix_form(w) -> bool:
    return isinstance(w, dict) and w.get("uid") == UID and "sid" in w and w["sid"] is None


def _wer(w, name: str, zaehler):
    if _unix_form(w):
        neu = dict(w)
        neu["uid"], neu["sid"] = None, SID
        if set(neu) != set(w):
            raise Passt("%s: die Schluessel von wer aendern sich" % name)
        zaehler["bloecke"] += 1
        return neu
    if isinstance(w, dict) and (UID in w.values() or SID in w.values()):
        raise Passt("%s: wer mit Platzhalter in einer anderen Form: %r" % (name, w))
    return w


def _abbilden(x, name: str, zaehler):
    if isinstance(x, dict):
        return {k: (_wer(v, name, zaehler) if k == "wer" else _abbilden(v, name, zaehler)) for k, v in x.items()}
    if isinstance(x, list):
        return [_abbilden(v, name, zaehler) for v in x]
    return x


def _rest(x) -> bool:
    if isinstance(x, dict):
        return any(_rest(v) for v in x.values())
    if isinstance(x, list):
        return any(_rest(v) for v in x)
    return x == UID


def erwartung_abbilden(name: str, erwartung, zaehler):
    """The expectation with every block `wer` in Windows form (see the head)."""
    neu = _abbilden(erwartung, name, zaehler)
    if _rest(neu):
        raise Passt("%s: der Platzhalter %s bleibt in der Erwartung" % (name, UID))
    return neu


def satz_abbilden(basis: Path, ziel: Path | None) -> collections.Counter:
    """Maps every expectation. Without `ziel` it reads `basis/erwartet` and writes nothing (the check of the builder). With `ziel` it reads
    `ziel/erwartet` (the copy that `winpaket.kopieren` and `pfadform.satz_abbilden` made before, so both mappings add up) and writes each
    changed file back. Returns the counts."""
    zaehler = collections.Counter()
    ordner = (ziel if ziel is not None else basis) / "erwartet"
    for e in sorted(ordner.glob("*.json")):
        erw = json.loads(e.read_text(encoding="utf-8"))
        neu = erwartung_abbilden(e.stem, erw, zaehler)
        if neu != erw:
            zaehler["erwartungen"] += 1
            if ziel is not None:
                e.write_bytes(pfadform._json_text(neu))
    return zaehler


def zeile(z: collections.Counter) -> str:
    return "Wer-Form: %d Erwartungen, %d Bloecke wer" % (z["erwartungen"], z["bloecke"])
