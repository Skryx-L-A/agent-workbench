#!/usr/bin/env python3
"""Builds the macOS package (pkg) of step II from finished programs.

Contract: rust/spec/paket/macos/README.md (part C2), requirements A146 (unsigned, no network, no input), A147, A149.

    python3 -I rust/paket/macos/bau_macos.py bauen --programme <folder> --sbom <file> [--version a.b.c] [--ausgabe <folder>] [--test]
    python3 -I rust/paket/macos/bau_macos.py pruefen <pkg>

`bauen` takes the finished programs from a folder (names fixed below), signs each one ad hoc with the hardened runtime, stages the tree
of the positive list, writes the list of cdhashes per role, the manifest and the bill of materials, builds the component with
`pkgbuild`, the product with `productbuild` (no signing option anywhere) and then checks the result with the reference of the contract
(`pkgutil --expand-full`, `lsbom`, PackageInfo, Distribution). A red check is an abort (exit 65) and no package is left in the output.
`pruefen` runs only that check on a package. Nothing is installed and nothing touches the network.

Exit codes like paket.sh: 0 built and checked; 64 usage error; 65 the package violates the contract (a `paket.*` code on stderr);
70 build error; 127 a tool is missing.

AppleDouble entries (`._*`): on a host where every new file carries `com.apple.provenance`, pkgbuild writes one `._` entry per file into the
payload (contract, OPEN P1). The build then rewrites the payload and the bill of materials of the component without those entries and
keeps everything else of the component pkgbuild wrote (PackageInfo, scripts). On a clean host that step is not needed and does not run.
"""
import argparse
import gzip
import hashlib
import importlib.util
import json
import os
import re
import shutil
import struct
import subprocess
import sys
import tempfile

HIER = os.path.dirname(os.path.abspath(__file__))
RUST = os.path.dirname(os.path.dirname(HIER))
SPEC = os.path.join(RUST, "spec", "paket")
PLATTFORM = "macos-arm64"
KENNUNG = "werkbank.paket"
KOMPONENTE = "werkbank-komponente.pkg"
VERSION_FORM = re.compile(r"^(0|[1-9][0-9]{0,2})\.(0|[1-9][0-9]{0,2})\.(0|[1-9][0-9]{0,4})$")
EXTRA_NAME = re.compile(r"^[a-z0-9][a-z0-9._-]*$")

# The programs the build takes (name -> folder below /Library/Werkbank, manifest kind). The kind `dienst` marks a launchd service.
PFLICHT_PROGRAMME = {
    "werkbank-halter": ("lib", "dienst"),
    "werkbank-lauf": ("lib", "programm"),
    "wb-dienst": ("lib", "dienst"),
    "werkbank-einrichten": ("bin", "programm"),
    "werkbank-pruefen": ("bin", "programm"),
    "werkbank-anmelden": ("bin", "programm"),
}
# The role of a program (contract part C2, decision 8; derived from the role programs of the Linux package and the login command,
# whose contract names the role `oberflaeche`). Programs of a role that are not delivered leave the list of that role empty.
ROLLEN = {
    "halter": ("werkbank-halter",),
    "hub": ("werkbank-mcp-hub",),
    "bruecke": ("werkbank-modellweg",),
    "oberflaeche": ("werkbank-anmelden",),
}
WEITERE_NAMEN_LIB = {"werkbank-mcp-hub", "werkbank-modellweg"}

# Files of the repository that go into the payload: (source below this folder, target below the root of the volume, mode, kind).
FESTE_DATEIEN = (
    ("werkbank.halter.plist", "Library/LaunchDaemons/werkbank.halter.plist", 0o644, "daten"),
    ("werkbank.dienst.plist.vorlage", "Library/Werkbank/share/werkbank.dienst.plist.vorlage", 0o644, "daten"),
    ("werkbank.dienst.start.vorlage", "Library/Werkbank/share/werkbank.dienst.start.vorlage", 0o644, "daten"),
    ("paths.d-werkbank", "private/etc/paths.d/werkbank", 0o644, "daten"),
    ("werkbank-entfernen", "Library/Werkbank/bin/werkbank-entfernen", 0o755, "programm"),
)
ORDNER = ("Library", "Library/LaunchDaemons", "Library/Werkbank", "Library/Werkbank/bin", "Library/Werkbank/lib",
          "Library/Werkbank/share", "private", "private/etc", "private/etc/paths.d")
# What a script of the package may not contain (it would ask, open a window, load from the network or set a password).
SKRIPT_VERBOTEN = (r"\bosascript\b", r"(?<![\w-])read(?![\w-])",r"/dev/tty", r"\bcurl\b", r"\bwget\b", r"\bnc\b", r"\bssh\b",
                   r"dscl\s+\S+\s+-passwd", r"\bsecurity\s+add-")


class BauFehler(Exception):
    def __init__(self, code, grund, zeilen=(), rc=65):
        super().__init__(grund)
        self.code, self.grund, self.zeilen, self.rc = code, grund, list(zeilen), rc


def lade(name, pfad):
    spec = importlib.util.spec_from_file_location(name, pfad)
    modul = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(modul)
    return modul


def referenzen():
    """The reference of the macOS cases and the reference of the manifest (both are read, never changed)."""
    return (lade("wb_macos_pruefen", os.path.join(SPEC, "macos", "pruefen.py")),
            lade("wb_paket_referenz", os.path.join(SPEC, "referenz.py")))


def werkzeug(name):
    pfad = shutil.which(name, path="/usr/bin:/bin:/usr/sbin:/sbin")
    if not pfad:
        raise BauFehler("werkzeug_fehlt", f"{name} fehlt (nur macOS)", rc=127)
    return pfad


def lauf(argv, **kw):
    r = subprocess.run(argv, capture_output=True, text=True, **kw)
    return r.returncode, r.stdout, r.stderr


def lauf_gut(argv, **kw):
    rc, aus, fehler = lauf(argv, **kw)
    if rc != 0:
        raise BauFehler("bau_werkzeug", f"{os.path.basename(argv[0])} endete mit {rc}", (fehler or aus).strip().splitlines()[-5:], 70)
    return aus


def sha256_datei(pfad):
    h = hashlib.sha256()
    with open(pfad, "rb") as f:
        for block in iter(lambda: f.read(1 << 20), b""):
            h.update(block)
    return h.hexdigest()


# ---------------------------------------------------------------- the programs
def macho_arm64(pfad):
    with open(pfad, "rb") as f:
        kopf = f.read(8)
    if len(kopf) < 8:
        return False
    magic, cpu = struct.unpack("<II", kopf)
    return magic == 0xFEEDFACF and cpu == 0x0100000C


def programme_lesen(ordner):
    """The programs of the folder: {name: path}. Missing, linked, foreign or non-arm64 programs stop the build."""
    if not os.path.isdir(ordner):
        raise BauFehler("programm_fehlt", "Ordner der Programme fehlt", [ordner], 70)
    da = {}
    for name in sorted(os.listdir(ordner)):
        pfad = os.path.join(ordner, name)
        if os.path.islink(pfad) or not os.path.isfile(pfad):
            raise BauFehler("nutzlast_ausserhalb", "Programm ist kein gewoehnliche Datei", [name])
        if name == "werkbank-entfernen" or (name not in PFLICHT_PROGRAMME and not EXTRA_NAME.match(name)):
            raise BauFehler("nutzlast_ausserhalb", "Name des Programms ausserhalb der Positivliste", [name])
        da[name] = pfad
    fehlt = [n for n in PFLICHT_PROGRAMME if n not in da]
    if fehlt:
        raise BauFehler("nutzlast_fehlt", "Pflichtprogramm fehlt", fehlt, 70)
    for name, pfad in da.items():
        if not macho_arm64(pfad):
            raise BauFehler("paketinfo_architektur", "Programm ist kein Mach-O fuer arm64", [name])
    return da


def signieren(pfad):
    """Ad hoc with the hardened runtime, no team identifier (contract decision 3)."""
    lauf_gut([werkzeug("codesign"), "-s", "-", "-o", "runtime", "--force", pfad])
    rc, _, fehler = lauf([werkzeug("codesign"), "--verify", "--strict", pfad])
    if rc != 0:
        raise BauFehler("bau_werkzeug", "codesign --verify scheitert", [fehler.strip()], 70)


def cdhash(pfad):
    rc, aus, fehler = lauf([werkzeug("codesign"), "-d", "-vvv", pfad])
    m = re.search(r"^CDHash=([0-9a-f]{40})$", fehler + aus, re.M)
    if not m:
        raise BauFehler("bau_werkzeug", "kein CDHash im Programm", [os.path.basename(pfad)], 70)
    return m.group(1)


# ---------------------------------------------------------------- the staged tree
def schreiben(pfad, roh, modus):
    os.makedirs(os.path.dirname(pfad), exist_ok=True)
    with open(pfad, "wb") as f:
        f.write(roh)
    os.chmod(pfad, modus)


def sbom_lesen(pfad):
    with open(pfad, "rb") as f:
        roh = f.read()
    try:
        doc = json.loads(roh)
        n = len(doc["components"])
    except (ValueError, KeyError, TypeError):
        raise BauFehler("stueckliste_fehlt", "Stueckliste ist kein CycloneDX mit Bauteilen", [pfad], 70)
    if doc.get("bomFormat") != "CycloneDX" or n < 1:
        raise BauFehler("stueckliste_fehlt", "Stueckliste ist kein CycloneDX mit Bauteilen", [pfad], 70)
    return roh, n


def sbom_aus_programmen(programme, version):
    """Only for a test build: a bill of materials that lists the delivered programs."""
    komp = [{"type": "application", "name": n, "version": version,
             "hashes": [{"alg": "SHA-256", "content": sha256_datei(p)}], "purl": f"pkg:generic/{n}@{version}"}
            for n, p in sorted(programme.items())]
    doc = {"bomFormat": "CycloneDX", "specVersion": "1.6", "version": 1,
           "metadata": {"component": {"type": "application", "name": "werkbank", "version": version}}, "components": komp}
    return (json.dumps(doc, indent=1) + "\n").encode(), len(komp)


def stufen(programme, baum, version, sbom, test):
    """Stages the tree of the positive list in `baum` (signs a copy of every program). Returns (kinds, cdhashes per role)."""
    for o in ORDNER:
        os.makedirs(os.path.join(baum, o), exist_ok=True)
        os.chmod(os.path.join(baum, o), 0o755)
    os.chmod(baum, 0o755)
    arten = {}
    gestuft = {}
    for name, quelle in programme.items():
        ort, art = PFLICHT_PROGRAMME.get(name, ("lib", "programm"))
        rel = f"Library/Werkbank/{ort}/{name}"
        ziel = os.path.join(baum, rel)
        shutil.copyfile(quelle, ziel)
        os.chmod(ziel, 0o755)
        signieren(ziel)
        arten[rel] = art
        gestuft[name] = ziel
    for quelle, rel, modus, art in FESTE_DATEIEN:
        pfad = os.path.join(HIER, quelle)
        with open(pfad, "rb") as f:
            schreiben(os.path.join(baum, rel), f.read(), modus)
        arten[rel] = art
    # the list of cdhashes per role (decision 8): closed form, 40 lower-case hex digits, no cdhash in two roles
    rollen = {}
    gesehen = {}
    for rolle, namen in ROLLEN.items():
        liste = sorted({cdhash(gestuft[n]) for n in namen if n in gestuft})
        for h in liste:
            if h in gesehen:
                raise BauFehler("nutzlast_form", "ein cdhash steht in zwei Rollen", [h, gesehen[h], rolle])
            gesehen[h] = rolle
        rollen[rolle] = liste
    rel = "Library/Werkbank/share/rollen-cdhash.json"
    schreiben(os.path.join(baum, rel), (json.dumps({"fassung": 1, "rollen": rollen}, indent=1) + "\n").encode(), 0o644)
    arten[rel] = "daten"
    # the bill of materials and the manifest
    sbom_roh, n_bibliotheken = sbom
    rel = "Library/Werkbank/sbom.cdx.json"
    schreiben(os.path.join(baum, rel), sbom_roh, 0o644)
    arten[rel] = "daten"
    manifest_schreiben(baum, version, arten, n_bibliotheken, test)
    return arten, rollen


def manifest_schreiben(baum, version, arten, n_bibliotheken, test):
    _, ref = referenzen()
    dateien = []
    for rel in sorted(arten):
        pfad = os.path.join(baum, rel)
        dateien.append({"pfad": rel, "groesse": os.path.getsize(pfad), "sha256": sha256_datei(pfad), "art": arten[rel]})
    manifest = {"fassung": 1, "paket": "werkbank", "version": version, "plattform": PLATTFORM,
                "bau": "test" if test else "auslieferung", "merkmale": ["attrappe"] if test else [],
                "dateien": dateien, "bibliotheken": n_bibliotheken}
    roh = (json.dumps(manifest, indent=1) + "\n").encode()
    code = ref.manifest_code(roh)
    if code:
        raise BauFehler(f"{code}", "Manifest verletzt den Vertrag")
    schreiben(os.path.join(baum, "Library/Werkbank/manifest.json"), roh, 0o644)


# ---------------------------------------------------------------- the component without AppleDouble entries
def odc_lesen(roh):
    pos, eintraege = 0, []
    while True:
        kopf = roh[pos:pos + 76]
        if len(kopf) < 76 or kopf[:6] != b"070707":
            raise BauFehler("bau_werkzeug", "Payload ist kein cpio im Format odc", rc=70)
        namenlaenge = int(kopf[59:65], 8)
        groesse = int(kopf[65:76], 8)
        name = roh[pos + 76:pos + 76 + namenlaenge]
        daten = roh[pos + 76 + namenlaenge:pos + 76 + namenlaenge + groesse]
        eintraege.append((kopf, name, daten))
        pos += 76 + namenlaenge + groesse
        if name == b"TRAILER!!!\0":
            return eintraege


def appledouble(name):
    return any(teil.startswith("._") for teil in name.rstrip(b"\0").decode("utf-8", "replace").split("/"))


def lsbom(bom):
    return lauf_gut([werkzeug("lsbom"), bom])


def komponente_bereinigen(exp, baum):
    """Rewrites Payload and Bom of the expanded component `exp` without `._` entries. Returns the number of dropped entries."""
    bom_pfad = os.path.join(exp, "Bom")
    zeilen = [z for z in lsbom(bom_pfad).split("\n") if z]
    behalten = [z for z in zeilen if not appledouble(z.split("\t")[0].encode())]
    verworfen = len(zeilen) - len(behalten)
    if verworfen == 0:
        return 0
    with open(os.path.join(exp, "Payload"), "rb") as f:
        eintraege = odc_lesen(gzip.decompress(f.read()))
    sauber = [e for e in eintraege if not appledouble(e[1])]
    with open(os.path.join(exp, "Payload"), "wb") as f:
        f.write(gzip.compress(b"".join(k + n + d for k, n, d in sauber), mtime=0))
    liste = os.path.join(os.path.dirname(exp), "bom-liste.txt")
    with open(liste, "w") as f:
        f.write("\n".join(behalten) + "\n")
    os.remove(bom_pfad)
    lauf_gut([werkzeug("mkbom"), "-i", liste, bom_pfad], cwd=baum)
    info = os.path.join(exp, "PackageInfo")
    with open(info, encoding="utf-8") as f:
        text = f.read()
    text = re.sub(r'numberOfFiles="\d+"', f'numberOfFiles="{len(behalten)}"', text, count=1)
    with open(info, "w", encoding="utf-8") as f:
        f.write(text)
    scripts = os.path.join(exp, "Scripts")
    if os.path.isdir(scripts):
        for w, _, fs in os.walk(scripts):
            for n in fs:
                if n.startswith("._"):
                    os.remove(os.path.join(w, n))
    return verworfen


# ---------------------------------------------------------------- the check of the result
def skripte_pruefen(ordner):
    for name in ("preinstall", "postinstall"):
        pfad = os.path.join(ordner, name)
        if not os.path.isfile(pfad):
            raise BauFehler("nutzlast_fehlt", f"Skript {name} fehlt")
        with open(pfad, encoding="utf-8") as f:
            text = "\n".join(z for z in f.read().split("\n") if not z.lstrip().startswith("#"))
        for muster in SKRIPT_VERBOTEN:
            if re.search(muster, text):
                raise BauFehler("paketinfo_eingabe", f"Skript {name} fragt, oeffnet ein Fenster, greift ins Netz oder setzt ein Kennwort",
                                [muster])
    fremd = sorted(n for n in os.listdir(ordner) if n not in ("preinstall", "postinstall"))
    if fremd:
        raise BauFehler("paketinfo_skript", "weitere Skripte im Paket", fremd)


def gegenprobe(pkg):
    """Checks a pkg against the contract. Returns {"dateien": n, "bom": text}. Raises BauFehler."""
    pruefen, ref = referenzen()
    with tempfile.TemporaryDirectory(prefix="wb-pkg-") as tmp:
        exp = os.path.join(tmp, "exp")
        voll = os.path.join(tmp, "voll")
        lauf_gut([werkzeug("pkgutil"), "--expand", pkg, exp])
        lauf_gut([werkzeug("pkgutil"), "--expand-full", pkg, voll])
        komponenten = [d for d in os.listdir(exp) if d.endswith(".pkg") and os.path.isdir(os.path.join(exp, d))]
        if len(komponenten) != 1:
            raise BauFehler("paketinfo_form", "das Produkt hat nicht genau eine Komponente", komponenten)
        k = os.path.join(exp, komponenten[0])
        bom = lsbom(os.path.join(k, "Bom"))
        with open(os.path.join(k, "PackageInfo"), encoding="utf-8") as f:
            info = f.read()
        with open(os.path.join(exp, "Distribution"), encoding="utf-8") as f:
            dist = f.read()
        for form, eingabe in (("nutzlast", {"form": "nutzlast", "bom": bom}),
                              ("paketinfo", {"form": "paketinfo", "packageinfo": info, "distribution": dist})):
            ergebnis = pruefen.referenz(eingabe)
            if not ergebnis["gueltig"]:
                code = ergebnis["code"]
                raise BauFehler(code.split(".", 1)[1], f"Gegenprobe {form} rot", bom.split("\n")[:40] if form == "nutzlast" else ())
        skripte_pruefen(os.path.join(k, "Scripts"))
        rc, aus, fehler = lauf([werkzeug("pkgutil"), "--check-signature", pkg])
        if rc == 0 or "no signature" not in (aus + fehler):
            raise BauFehler("paketinfo_form", "das Paket ist signiert, A146 verlangt ein unsigniertes", [aus.strip()])
        # the files of the manifest against the files of the payload (AM-5: count of differing files is 0)
        wurzel = None
        for kandidat in (os.path.join(voll, komponenten[0], "Payload"), os.path.join(voll, komponenten[0])):
            if os.path.isfile(os.path.join(kandidat, "Library/Werkbank/manifest.json")):
                wurzel = kandidat
                break
        if wurzel is None:
            raise BauFehler("manifest_fehlt", "manifest.json fehlt in der Nutzlast")
        with open(os.path.join(wurzel, "Library/Werkbank/manifest.json"), "rb") as f:
            manifest_roh = f.read()
        code = ref.manifest_code(manifest_roh)
        if code:
            raise BauFehler(code, "Manifest verletzt den Vertrag")
        manifest = json.loads(manifest_roh)
        im_manifest = {d["pfad"]: d for d in manifest["dateien"]}
        in_nutzlast = set()
        for w, _, fs in os.walk(wurzel):
            for n in fs:
                rel = os.path.relpath(os.path.join(w, n), wurzel)
                if rel != "Library/Werkbank/manifest.json":
                    in_nutzlast.add(rel)
        abweichend = sorted(in_nutzlast ^ set(im_manifest))
        for rel in sorted(in_nutzlast & set(im_manifest)):
            p = os.path.join(wurzel, rel)
            if os.path.getsize(p) != im_manifest[rel]["groesse"] or sha256_datei(p) != im_manifest[rel]["sha256"]:
                abweichend.append(rel)
        if abweichend:
            raise BauFehler("manifest_abweichung", "Dateien weichen vom Manifest ab", abweichend)
        n = len([z for z in bom.split("\n") if z.split("\t")[0:1] and len(z.split("\t")) == 5])
    return {"dateien": n, "bom": bom}


# ---------------------------------------------------------------- the build
def bauen(a):
    if not VERSION_FORM.match(a.version):
        raise BauFehler("version_form", "Version ist nicht a.b.c", [a.version], 64)
    programme = programme_lesen(a.programme)
    if a.sbom:
        sbom = sbom_lesen(a.sbom)
    elif a.test:
        sbom = sbom_aus_programmen(programme, a.version)
    else:
        raise BauFehler("stueckliste_fehlt", "ein Lieferbau braucht --sbom (CycloneDX der gelieferten Bibliotheken)", rc=70)
    os.umask(0o022)
    ausgabe = os.path.abspath(a.ausgabe)
    os.makedirs(ausgabe, exist_ok=True)
    name = f"werkbank-{a.version}-{PLATTFORM}{'-test' if a.test else ''}"
    with tempfile.TemporaryDirectory(prefix="wb-pkg-bau-") as tmp:
        baum = os.path.join(tmp, "baum")
        skripte = os.path.join(tmp, "skripte")
        os.makedirs(baum)
        os.makedirs(skripte)
        arten, rollen = stufen(programme, baum, a.version, sbom, a.test)
        for n in ("preinstall", "postinstall"):
            shutil.copyfile(os.path.join(HIER, "skripte", n), os.path.join(skripte, n))
            os.chmod(os.path.join(skripte, n), 0o755)
        komp = os.path.join(tmp, KOMPONENTE)
        lauf_gut([werkzeug("pkgbuild"), "--root", baum, "--identifier", KENNUNG, "--version", a.version, "--install-location", "/",
                  "--ownership", "recommended", "--scripts", skripte, komp])
        paketordner = os.path.join(tmp, "pakete")
        os.makedirs(paketordner)
        exp = os.path.join(tmp, "exp")
        lauf_gut([werkzeug("pkgutil"), "--expand", komp, exp])
        verworfen = komponente_bereinigen(exp, baum)
        if verworfen:
            lauf_gut([werkzeug("pkgutil"), "--flatten", exp, os.path.join(paketordner, KOMPONENTE)])
        else:
            shutil.copyfile(komp, os.path.join(paketordner, KOMPONENTE))
        with open(os.path.join(HIER, "Distribution.xml"), encoding="utf-8") as f:
            dist = f.read().replace("@VERSION@", a.version)
        dist_pfad = os.path.join(tmp, "Distribution")
        with open(dist_pfad, "w", encoding="utf-8") as f:
            f.write(dist)
        pkg = os.path.join(tmp, name + ".pkg")
        lauf_gut([werkzeug("productbuild"), "--distribution", dist_pfad, "--package-path", paketordner, "--version", a.version, pkg])
        ergebnis = gegenprobe(pkg)
        for datei in os.listdir(ausgabe):
            if datei.startswith(name + "."):
                os.remove(os.path.join(ausgabe, datei))
        ziel = os.path.join(ausgabe, name + ".pkg")
        shutil.copyfile(pkg, ziel)
        with open(ziel + ".sha256", "w") as f:
            f.write(f"{sha256_datei(ziel)}  {name}.pkg\n")
        shutil.copyfile(os.path.join(baum, "Library/Werkbank/manifest.json"), os.path.join(ausgabe, name + ".manifest.json"))
    print(f"bau: {ziel} ({ergebnis['dateien']} Dateien in der Nutzlast, {verworfen} AppleDouble-Eintraege entfernt)")
    return 0


def main(argv=None):
    p = argparse.ArgumentParser(prog="bau_macos.py")
    sub = p.add_subparsers(dest="befehl", required=True)
    b = sub.add_parser("bauen")
    b.add_argument("--programme", required=True, help="folder with the finished programs")
    b.add_argument("--sbom", help="CycloneDX file of the delivered libraries (required unless --test)")
    b.add_argument("--version", default="0.1.0")
    b.add_argument("--ausgabe", default=os.path.join(RUST, "target", "paket-ausgabe"))
    b.add_argument("--test", action="store_true", help="test build: manifest `bau` is `test`, a bill of materials is made from the programs")
    c = sub.add_parser("pruefen")
    c.add_argument("pkg")
    try:
        a = p.parse_args(argv)
    except SystemExit as e:
        return 64 if e.code else 0
    try:
        if a.befehl == "bauen":
            return bauen(a)
        r = gegenprobe(os.path.abspath(a.pkg))
        print(f"pruefen: gruen ({r['dateien']} Dateien in der Nutzlast)")
        return 0
    except BauFehler as e:
        print(f"paket.{e.code}: {e.grund}", file=sys.stderr)
        for z in e.zeilen:
            print(f"  {z}", file=sys.stderr)
        return e.rc


if __name__ == "__main__":
    sys.exit(main())
