#!/usr/bin/env python3
"""Recipe for the collected licence text of the Rust crates in the delivered program rg.exe (ripgrep 16.0.0; contract rust/spec/paket,
"Geliefertes Suchprogramm ripgrep (Windows)").

Like bun-vorrat.py, whose functions it uses, it writes:
  ripgrep-crates-lizenzen.txt   the licence files of the Rust crates of the Cargo.lock of ripgrep 16.0.0 (one section per crate, sorted)
  fremd-crates.txt              the records `C | ripgrep | ...` (name, version, SPDX expression, sha256 of the .crate file), each followed
                                by a record `N | ripgrep | <crate> | <version>` when the archive holds no licence file
The other licence texts of rg.exe (ripgrep, PCRE2, the Rust standard library) are single files at a fixed address; the register
fremd-verzeichnis.txt names them.

Usage: python3 -I rg-vorrat.py <Cargo.lock of ripgrep 16.0.0> <empty output folder>
It downloads each crate from static.crates.io, compares its sha256 with the lock, and reads the archive in memory (nothing is
extracted to disk, nothing is run). It needs network access and is no part of the package or of the gates. The sha256 of the
collected file is what the positive list pins (`fremd:ripgrep-crates-lizenzen:...`): the build takes the file from the store of the
build host and compares; it does not run this script. Exit codes: 0 done, 64 wrong call, 65 a checksum differs.
"""
import hashlib
import importlib.util
import os
import sys
import time

PROGRAMM = "ripgrep"


def bun_vorrat():
    """The functions of bun-vorrat.py (same folder): crate_lesen, lock_lesen, holen."""
    pfad = os.path.join(os.path.dirname(os.path.abspath(__file__)), "bun-vorrat.py")
    spec = importlib.util.spec_from_file_location("bun_vorrat", pfad)
    modul = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(modul)
    return modul


def sammeln(crates, laden, crate_lesen):
    """(collected text, records) of a list of (name, version, sha256); `laden(name, version)` gives the bytes of the .crate archive.
    ValueError if a checksum differs from the lock."""
    texte, zeilen = [], []
    for n, v, c in crates:
        roh = laden(n, v)
        if hashlib.sha256(roh).hexdigest() != c:
            raise ValueError(f"checksum of {n} {v} differs from the lock")
        lizenz, dateien = crate_lesen(roh)
        zeilen.append(f"C | {PROGRAMM} | {n} | {v} | {lizenz} | {c}\n")
        texte.append(f"=== {n} {v} ({lizenz}) ===\n")
        if not dateien:
            texte.append("(no licence file in the crate archive; the licence is the expression above)\n")
            zeilen.append(f"N | {PROGRAMM} | {n} | {v}\n")
        for name, inhalt in dateien:
            texte.append(f"--- {name} ---\n")
            t = inhalt.decode("utf-8", "replace").replace("\r\n", "\n")
            texte.append(t if t.endswith("\n") else t + "\n")
    return "".join(texte), "".join(zeilen)


def main(argv):
    if len(argv) != 3:
        sys.stderr.write("usage: rg-vorrat.py <Cargo.lock> <empty output folder>\n")
        return 64
    v = bun_vorrat()
    with open(argv[1], encoding="utf-8") as f:
        crates = v.lock_lesen(f.read())

    def laden(n, fassung):
        roh = v.holen(f"https://static.crates.io/crates/{n}/{n}-{fassung}.crate")
        time.sleep(0.15)
        return roh

    try:
        text, zeilen = sammeln(crates, laden, v.crate_lesen)
    except ValueError as e:
        sys.stderr.write(f"{e}\n")
        return 65
    os.makedirs(argv[2], exist_ok=True)
    for name, inhalt in (("ripgrep-crates-lizenzen.txt", text), ("fremd-crates.txt", zeilen)):
        with open(os.path.join(argv[2], name), "w", encoding="utf-8", newline="\n") as f:
            f.write(inhalt)
        print(hashlib.sha256(inhalt.encode("utf-8")).hexdigest(), name)
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv))
