#!/usr/bin/env python3
"""Recipe for the two collected licence texts of the delivered runtime Bun (contract rust/spec/paket, "Gelieferte Laufzeit Bun fuer pi (Windows)").

The package holds one text file per native part of Bun and two collected files that this script writes:
  bun-crates-lizenzen.txt   the licence files of the Rust crates that Bun links (one section per crate, sorted)
  webkit-bsd-kopf.txt       the licence header of a WebKit file (Apple BSD-2-Clause text; WebKit has no separate file for it)
and the records `C | bun | ...` of `fremd-crates.txt` (one per crate: name, version, SPDX expression, sha256 of the .crate file), each
followed by a record `N | bun | <crate> | <version>` when the archive holds no licence file.

Usage: python3 -I bun-vorrat.py <Cargo.lock of Bun 1.4.4> <empty output folder>
It downloads each crate from static.crates.io, compares its sha256 with the lock, and reads the archive in memory (nothing is
extracted to disk, nothing is run). It needs network access and is no part of the package or of the gates. The sha256 of the two
collected files is what the positive list pins (`fremd:bun-crates-lizenzen:...`, `fremd:webkit-bsd-kopf:...`): the build takes the
files from the store of the build host and compares; it does not run this script. Exit codes: 0 done, 64 wrong call, 65 a checksum differs.
"""
import hashlib
import io
import os
import re
import sys
import tarfile
import time
import urllib.request

WEBKIT = "d6375c72affe0f70222cdcb45012b10f0bf3a9d5"
WEBKIT_KOPF = f"https://raw.githubusercontent.com/oven-sh/WebKit/{WEBKIT}/Source/WTF/wtf/Assertions.h"
LIZENZDATEI = re.compile(r"^(licen[sc]e|copying|unlicense|notice|copyright)", re.IGNORECASE)


def lizenz_normieren(ausdruck):
    """Cargo writes `MIT/Apache-2.0` and `Apache-2.0 / MIT`; SPDX writes `MIT OR Apache-2.0`."""
    return re.sub(r"\s+", " ", ausdruck.replace("/", " OR ")).strip()


def crate_lesen(roh):
    """(licence expression, [(path in the crate, bytes)]) of a .crate archive, read in memory."""
    lizenz, dateien, toml = "?", [], None
    with tarfile.open(fileobj=io.BytesIO(roh), mode="r:gz") as tf:
        for m in tf.getmembers():
            teile = m.name.split("/")
            if not m.isfile() or len(teile) < 2:
                continue
            if len(teile) == 2 and teile[1] == "Cargo.toml":
                toml = tf.extractfile(m).read().decode("utf-8", "replace")
            elif LIZENZDATEI.match(teile[-1]) and len(teile) <= 3 and not teile[-1].lower().endswith((".rs", ".py")):
                dateien.append((m.name.split("/", 1)[1], tf.extractfile(m).read()))
    if toml:
        mm = re.search(r'^license\s*=\s*"(.*?)"', toml, re.M)
        mf = re.search(r'^license-file\s*=\s*"(.*?)"', toml, re.M)
        lizenz = mm.group(1) if mm else ("license-file:" + mf.group(1) if mf else "?")
    return lizenz_normieren(lizenz), sorted(dateien)


def lock_lesen(text):
    """The registry crates of a Cargo.lock: sorted list of (name, version, sha256)."""
    aus = []
    for p in text.split("[[package]]")[1:]:
        n = re.search(r'^name = "(.*?)"', p, re.M)
        v = re.search(r'^version = "(.*?)"', p, re.M)
        s = re.search(r'^source = "registry', p, re.M)
        c = re.search(r'^checksum = "(.*?)"', p, re.M)
        if n and v and s and c:
            aus.append((n.group(1), v.group(1), c.group(1)))
    return sorted(aus)


def kopf_lesen(text):
    """The first comment block of a source file (up to and including the first line that holds `*/`)."""
    zeilen = []
    for z in text.replace("\r\n", "\n").split("\n"):
        zeilen.append(z.rstrip())
        if "*/" in z:
            break
    return "\n".join(zeilen) + "\n"


def holen(url):
    for versuch in range(3):
        try:
            anfrage = urllib.request.Request(url, headers={"User-Agent": "licence-collection (public download)"})
            return urllib.request.urlopen(anfrage, timeout=60).read()
        except OSError:
            if versuch == 2:
                raise
            time.sleep(2)


def main(argv):
    if len(argv) != 3:
        sys.stderr.write("usage: bun-vorrat.py <Cargo.lock> <empty output folder>\n")
        return 64
    with open(argv[1], encoding="utf-8") as f:
        crates = lock_lesen(f.read())
    os.makedirs(argv[2], exist_ok=True)
    texte, zeilen = [], []
    for n, v, c in crates:
        roh = holen(f"https://static.crates.io/crates/{n}/{n}-{v}.crate")
        if hashlib.sha256(roh).hexdigest() != c:
            sys.stderr.write(f"checksum of {n} {v} differs from the lock\n")
            return 65
        lizenz, dateien = crate_lesen(roh)
        zeilen.append(f"C | bun | {n} | {v} | {lizenz} | {c}\n")
        texte.append(f"=== {n} {v} ({lizenz}) ===\n")
        if not dateien:
            texte.append("(no licence file in the crate archive; the licence is the expression above)\n")
            # record N: the package carries the standard text with the copyright notice in bun-crates-ohne-lizenzdatei.txt (bau.py fremd)
            zeilen.append(f"N | bun | {n} | {v}\n")
        for name, inhalt in dateien:
            texte.append(f"--- {name} ---\n")
            t = inhalt.decode("utf-8", "replace").replace("\r\n", "\n")
            texte.append(t if t.endswith("\n") else t + "\n")
        time.sleep(0.15)
    kopf = f"=== Source/WTF/wtf/Assertions.h (WebKit {WEBKIT}), licence header (BSD-2-Clause) ===\n" + kopf_lesen(holen(WEBKIT_KOPF).decode("utf-8", "replace"))
    for name, inhalt in (("bun-crates-lizenzen.txt", "".join(texte)), ("webkit-bsd-kopf.txt", kopf), ("fremd-crates.txt", "".join(zeilen))):
        with open(os.path.join(argv[2], name), "w", encoding="utf-8", newline="\n") as f:
            f.write(inhalt)
        print(hashlib.sha256(inhalt.encode("utf-8")).hexdigest(), name)
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv))
