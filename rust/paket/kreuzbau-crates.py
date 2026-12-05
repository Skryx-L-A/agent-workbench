#!/usr/bin/env python3
"""The crates of the cross-build gate of a platform (contract rust/spec/paket, "Lieferumfang Windows und Kreuzbau-Tor").

    python3 -I rust/paket/kreuzbau-crates.py windows-x64

Reads `rust/paket/<platform>/lieferumfang.txt` and prints one crate per line, sorted: the crates of the `bin:<crate>:<program>`
sources and every workspace crate they depend on for the target of the platform (`cargo metadata --offline --locked
--filter-platform <target>`; for windows-x64 the target is x86_64-pc-windows-msvc, the target of the binding gate). A crate that only a dev-dependency needs is not part of it, as the package never holds it. The gate
runs `cargo clippy --target <target> -p <crate> ...` for every line; the list has one source, the positive list. A source
`fremd:<name>:<version>:<sha256>` (a delivered foreign file such as the runtime Bun) or `fremd-ordner:<name>:<version>:<sha256>` (a delivered
foreign folder such as the bundle of pi) adds no crate; only its form is checked. The same holds for a source
`eigen:<path>:<sha256>` (an own file shipped unchanged, the shells of pi and opencode).

The gate is red on every exit code other than 0 and on an empty output. Nothing goes to standard output unless the exit code is 0.
Exit codes: 0 done; 64 usage; 65 the list is missing, empty, malformed, or names a crate or a program the workspace does not have;
70 `cargo metadata` failed; 127 `cargo` is missing. Standard library only.
"""
import json
import os
import re
import subprocess
import sys

RUST = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
ZIELE = {"windows-x64": "x86_64-pc-windows-msvc"}
QUELLE_BIN = re.compile(r"^bin:([a-z0-9][a-z0-9_-]*):([a-z0-9][a-z0-9_-]*)$")
QUELLE_ANDERE = re.compile(r"^(datei:[A-Za-z0-9._/-]+|erzeugt:sbom)$")
# a delivered foreign file (contract rust/spec/paket, "Gelieferte Laufzeit Bun fuer pi (Windows)"): name, version and the sha256 of
# the file as it is delivered. It is no crate, so the reader skips it; its form is still checked.
QUELLE_FREMD = re.compile(r"^fremd(-ordner)?:[a-z0-9][a-z0-9._-]{0,63}:[0-9A-Za-z.+-]{1,64}:[0-9a-f]{64}$")
# an own file of the project shipped unchanged (contract rust/spec/paket, "Quellenform eigen:"; the shells of pi and opencode): no crate either
QUELLE_EIGEN = re.compile(r"^eigen:[A-Za-z0-9._-]+(/[A-Za-z0-9._-]+)*:[0-9a-f]{64}$")


class Abbruch(Exception):
    def __init__(self, code, grund):
        super().__init__(grund)
        self.code = code
        self.grund = grund


def quellen_lesen(pfad):
    """The `bin:` sources of the positive list as (crate, program); every other line must still have the form of the contract."""
    try:
        with open(pfad, encoding="utf-8") as f:
            text = f.read()
    except OSError as e:
        raise Abbruch(65, f"Lieferumfang nicht lesbar: {pfad}: {e.strerror}") from e
    bins = []
    for nr, zeile in enumerate(text.splitlines(), 1):
        zeile = zeile.strip()
        if not zeile or zeile.startswith("#"):
            continue
        teile = zeile.split()
        if len(teile) != 3:
            raise Abbruch(65, f"Zeile {nr} hat nicht drei Felder: {zeile}")
        quelle = teile[2]
        m = QUELLE_BIN.match(quelle)
        if m:
            bins.append((m.group(1), m.group(2)))
        elif not (QUELLE_ANDERE.match(quelle) or QUELLE_FREMD.match(quelle) or QUELLE_EIGEN.match(quelle)):
            raise Abbruch(65, f"Zeile {nr} hat eine Quelle ohne bekannte Form: {quelle}")
    if not bins:
        raise Abbruch(65, "Lieferumfang nennt kein Programm mit der Quelle bin:")
    return bins


def metadaten(ziel):
    try:
        lauf = subprocess.run(
            ["cargo", "metadata", "--format-version", "1", "--offline", "--locked", "--filter-platform", ziel],
            cwd=RUST, capture_output=True, check=False)
    except OSError as e:
        raise Abbruch(127, f"cargo nicht startbar: {e.strerror}") from e
    if lauf.returncode != 0:
        zeilen = lauf.stderr.decode("utf-8", "replace").strip().splitlines()
        raise Abbruch(70, "cargo metadata scheitert: " + (zeilen[-1] if zeilen else f"Exit {lauf.returncode}"))
    try:
        return json.loads(lauf.stdout)
    except ValueError as e:
        raise Abbruch(70, "cargo metadata liefert kein JSON") from e


def crates(plattform):
    ziel = ZIELE.get(plattform)
    if ziel is None:
        raise Abbruch(64, f"Plattform unbekannt: {plattform}")
    bins = quellen_lesen(os.path.join(RUST, "paket", plattform, "lieferumfang.txt"))
    meta = metadaten(ziel)
    mitglieder = set(meta["workspace_members"])
    paket_von = {p["id"]: p for p in meta["packages"]}
    id_von = {paket_von[i]["name"]: i for i in mitglieder if i in paket_von}
    start = set()
    for crate, programm in bins:
        if crate not in id_von:
            raise Abbruch(65, f"Crate {crate} (Quelle bin:{crate}:{programm}) ist kein Mitglied des Workspace")
        ziele = {t["name"] for t in paket_von[id_von[crate]]["targets"] if "bin" in t["kind"]}
        if programm not in ziele:
            raise Abbruch(65, f"Crate {crate} hat kein Programm {programm}")
        start.add(id_von[crate])
    knoten = {n["id"]: n for n in (meta.get("resolve") or {}).get("nodes", [])}
    if not knoten:
        raise Abbruch(70, "cargo metadata liefert keinen Abhaengigkeitsgraphen")
    gesehen = set()
    offen = sorted(start)
    while offen:
        i = offen.pop()
        if i in gesehen:
            continue
        gesehen.add(i)
        for dep in knoten.get(i, {}).get("deps", []):
            # a dependency of kind `dev` is never part of the package; normal (null) and build count
            if dep["pkg"] in mitglieder and any(k.get("kind") in (None, "build") for k in dep["dep_kinds"]):
                offen.append(dep["pkg"])
    ergebnis = sorted(paket_von[i]["name"] for i in gesehen)
    if not ergebnis:
        raise Abbruch(65, "keine Crate")
    return ergebnis


def main(argv):
    if len(argv) != 2:
        sys.stderr.write("usage: kreuzbau-crates.py <plattform>\n")
        return 64
    try:
        liste = crates(argv[1])
    except Abbruch as a:
        sys.stderr.write(f"kreuzbau-crates: {a.grund}\n")
        return a.code
    sys.stdout.write("".join(name + "\n" for name in liste))
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv))
