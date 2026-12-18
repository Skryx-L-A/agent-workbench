#!/usr/bin/env python3
"""Names, per line of Node, the first release whose libuv is at least 1.53.0 (contract rust/spec/paket, "Fremdlaufzeiten (A193)").

Why: libuv 1.53.0 creates the pipes of a child process under `\\\\.\\pipe\\LOCAL\\uv\\` inside an app container; older libuv hangs there
(contract windows-einschluss, OPEN 9). The tools of copilot run on the Node of its own package; this script tells when a Node release
could lift that block. It is no part of the gate and no part of the package. Standard library only; it loads nothing and starts nothing.

Usage: python3 -I node-libuv.py <index.json>
  <index.json> is a saved copy of https://nodejs.org/dist/index.json: a list of releases, each with `version` (`v<a>.<b>.<c>`, a
  pre-release carries a suffix after a dash) and, from the old releases on, `uv` (`<a>.<b>` or `<a>.<b>.<c>`). A release without `uv`
  has no libuv value and is skipped. A pre-release (alpha) is skipped as well.
Output: one line per line of Node, ascending: `<line>: <first release> (libuv <uv>)` or `<line>: none`.
Exit: 0 at least one release has libuv 1.53.0 or newer; 1 none has; 64 wrong call; 65 wrong form of the file (not readable, not JSON,
not a list, an entry without a valid `version`, a `uv` of wrong form, or no entry with `uv` at all).
Versions are compared as numbers, not as text.
"""
import json
import os
import re
import sys

MINDEST_UV = (1, 53, 0)
GROESSE_MAX = 16 << 20
VERSION = re.compile(r"v(\d+)\.(\d+)\.(\d+)(-[0-9A-Za-z.+-]+)?")
UV = re.compile(r"(\d+)\.(\d+)(?:\.(\d+))?")


class Form(Exception):
    pass


def uv_zahlen(text):
    """`1.53` -> (1, 53, 0); `1.52.1` -> (1, 52, 1)."""
    m = UV.fullmatch(text)
    if not m:
        raise Form(f"uv of wrong form: {text!r}")
    return (int(m.group(1)), int(m.group(2)), int(m.group(3) or 0))


def auswerten(eintraege):
    """The entries of the index -> (list of (line, first release, uv) per line, ascending by line). Raises Form."""
    if not isinstance(eintraege, list) or not eintraege:
        raise Form("the file is no non-empty list")
    je_linie = {}
    mit_uv = 0
    for e in eintraege:
        if not isinstance(e, dict) or not isinstance(e.get("version"), str):
            raise Form("an entry without a version")
        m = VERSION.fullmatch(e["version"])
        if not m:
            raise Form(f"version of wrong form: {e['version']!r}")
        uv = e.get("uv")
        if uv is not None:
            if not isinstance(uv, str):
                raise Form(f"uv of wrong type at {e['version']}")
            zahlen = uv_zahlen(uv)
            mit_uv += 1
        if m.group(4) is not None or uv is None:
            je_linie.setdefault(int(m.group(1)), None)
            continue
        fassung = (int(m.group(1)), int(m.group(2)), int(m.group(3)))
        linie = fassung[0]
        je_linie.setdefault(linie, None)
        if zahlen >= MINDEST_UV and (je_linie[linie] is None or fassung < je_linie[linie][0]):
            je_linie[linie] = (fassung, uv)
    if mit_uv == 0:
        raise Form("no entry has a uv")
    return [(linie, je_linie[linie]) for linie in sorted(je_linie)]


def main(argv):
    if len(argv) != 2 or argv[1] in ("-h", "--help"):
        sys.stderr.write("usage: node-libuv.py <index.json>\n")
        return 64
    try:
        if os.path.getsize(argv[1]) > GROESSE_MAX:
            raise Form("the file is larger than 16 MiB")
        with open(argv[1], "rb") as f:
            eintraege = json.loads(f.read().decode("utf-8"))
        linien = auswerten(eintraege)
    except (OSError, ValueError, Form) as e:
        sys.stderr.write(f"node-libuv: wrong form: {e}\n")
        return 65
    gefunden = False
    for linie, treffer in linien:
        if treffer is None:
            print(f"{linie}: none")
        else:
            gefunden = True
            fassung, uv = treffer
            print(f"{linie}: {'.'.join(str(z) for z in fassung)} (libuv {uv})")
    return 0 if gefunden else 1


if __name__ == "__main__":
    sys.exit(main(sys.argv))
