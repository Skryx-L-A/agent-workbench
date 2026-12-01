#!/usr/bin/env python3
"""Build helper of `rust/paket.sh deb` (contract rust/spec/paket, part A, steps 3 to 6).

It uses the reference checker of the contract (`rust/spec/paket/referenz.py`) for every contract check, so that the build
and the visible cases of the contract cannot drift apart. Standard library only. Exit codes: 0 done, 65 the package
violates the contract (the line `paket.<code>: <reason>` goes to stderr, then up to 20 indented lines), 70 build error,
127 a tool is missing.

Subcommands:
  crates   --rust DIR                         print `-p <crate>` for every crate named by a `bin:` source that exists
  statisch --rust DIR                         print `-p <crate> --bin <program>` for every program that is built static and exists
  stufen   --rust DIR --bindir DIR [--bindir-statisch DIR] --stufe DIR --ausgabe DIR --version A.B.C [--geruest] [--merkmal NAME ...]
  fremd    --rust DIR [--plattform P]        check the delivered foreign files (source `fremd:`) against the licence list and the register; exit 65 if red
  lieferliste --rust DIR [--plattform P]     check the exclusion list (and for windows-x64 the LocalDumps list) against the positive list; exit 65 if red
  crt      FILE ...                          check that every Windows program imports VCRUNTIME140.dll and only DLLs of the CRT merge module or of Windows; exit 65 if red
  version  --version A.B.C [--geruest]       print the version of the file name: A.B.C, with --geruest A.B.C~geruest
           stage the tree, check the lists, the profiles, the bill of materials and the manifest, write the control file
"""
import argparse
import hashlib
import json
import os
import re
import shutil
import struct
import subprocess
import sys

PLATTFORM = "ubuntu-26.04-x64"
FEST = ("python3", "bubblewrap", "apparmor", "ca-certificates", "systemd", "libssl3t64", "debconf")
# `debconf` is no part of the six dependencies of the contract (referenz.STEUER_ABHAENGIGKEITEN): the package asks one question (templates, config) and its
# scripts source the confmodule of debconf. The build adds it to the control file; test_bau.py checks that.
GERUEST_ENDUNG = "~geruest"
BESCHREIBUNG_GERUEST = (
    " Skeleton build (Geruest) of the werkbank trial package. It holds only the programs that exist so far and is\n"
    " never for the company laptop. The check command werkbank-pruefen reports it red on purpose.\n"
)
BESCHREIBUNG_VOLL = " Werkbank trial package: programs, units and the AppArmor profile of the fixed enclosure.\n"


def deb_version(version, geruest):
    """The version of the control file and of every file name: a skeleton build carries `~geruest` visibly (contract, build command)."""
    return version + (GERUEST_ENDUNG if geruest else "")


def fehler(code, grund, zeilen=(), rc=65):
    sys.stderr.write(f"{code}: {grund}\n")
    for z in list(zeilen)[:20]:
        sys.stderr.write(f"  {z}\n")
    sys.exit(rc)


def referenz_laden(rust):
    sys.path.insert(0, os.path.join(rust, "spec", "paket"))
    import referenz  # noqa: E402
    return referenz


def lesen(pfad):
    with open(pfad, encoding="utf-8") as f:
        return f.read()


def bindir_von(ziel, bindir, bindir_statisch, ref):
    """The folder a program is taken from: the programs of `referenz.STATISCH` come from the static build."""
    return bindir_statisch if bindir_statisch and ziel in ref.STATISCH else bindir


def elf_befund(pfad):
    """ELF64 little endian: `{"interp": bool, "needed": [offset, ...]}`; None if the file is no such ELF file.
    `interp` is a PT_INTERP header, `needed` lists every DT_NEEDED entry of the dynamic section (the values are string offsets)."""
    with open(pfad, "rb") as f:
        roh = f.read()
    if roh[:4] != b"\x7fELF" or len(roh) < 64 or roh[4] != 2 or roh[5] != 1:
        return None
    phoff, = struct.unpack_from("<Q", roh, 32)
    phentsize, phnum = struct.unpack_from("<HH", roh, 54)
    interp, needed = False, []
    for i in range(phnum):
        o = phoff + i * phentsize
        if o + 56 > len(roh):
            return None
        typ, _, offset, _, _, filesz = struct.unpack_from("<IIQQQQ", roh, o)
        if typ == 3:
            interp = True
        elif typ == 2:
            for k in range(offset, min(offset + filesz, len(roh) - 15), 16):
                tag, wert = struct.unpack_from("<qQ", roh, k)
                if tag == 0:
                    break
                if tag == 1:
                    needed.append(wert)
    return {"interp": interp, "needed": needed}


def statisch_pruefen(ref, stufe, baum):
    """Contract step 4 (static build): every staged program of `referenz.STATISCH` must be a static ELF file."""
    programme = []
    for rel in baum:
        if rel in ref.STATISCH:
            befund = elf_befund(os.path.join(stufe, rel))
            # A file that is no ELF file is not static either: it counts as having an interpreter.
            programme.append({"ziel": rel, "interp": befund is None or befund["interp"], "needed": [] if befund is None else befund["needed"]})
    code = ref.statisch_code({"programme": programme})
    if code:
        fehler(f"paket.{code}", "Programm ist nicht statisch gelinkt", [p["ziel"] for p in programme if p["interp"] or p["needed"]])


def kern_einheit_pruefen(ref, stufe, baum):
    """Contract step 4 (core unit): the staged unit of the core service carries no NoNewPrivileges and no option that implies it
    (`paket.kern_einheit_nonewprivs`): the profile change of the starter to bwrap would be refused and no session would start."""
    for rel in baum:
        if rel == ref.KERN_EINHEIT:
            code = ref.kern_einheit_code({"text": lesen(os.path.join(stufe, rel))})
            if code:
                fehler(f"paket.{code}", "Kern-Einheit setzt NoNewPrivileges oder eine Option, die es nach sich zieht", [rel])


def modi_setzen(stufe, arten):
    """Contract stage 9: set the mode of every entry of the staged tree, independent of the umask of the builder: folders 0755,
    programs and services 0755, other files 0644 (the control file, the templates and the manifest 0644, the maintainer scripts and `config` 0755)."""
    for wurzel, ordner, dateien in os.walk(stufe):
        os.chmod(wurzel, 0o755)
        for name in ordner:
            os.chmod(os.path.join(wurzel, name), 0o755)
        for name in dateien:
            pfad = os.path.join(wurzel, name)
            rel = os.path.relpath(pfad, stufe)
            programm = arten.get(rel) in ("programm", "dienst") or rel in ("DEBIAN/preinst", "DEBIAN/postinst", "DEBIAN/prerm", "DEBIAN/postrm", "DEBIAN/config")
            os.chmod(pfad, 0o755 if programm else 0o644)


def modi_pruefen(ref, stufe):
    """Contract stage 9: no entry of the staged tree is writable for the group or the world (`paket.modus_schreibbar`)."""
    modi = {"./": format(os.lstat(stufe).st_mode & 0o7777, "04o")}
    for wurzel, ordner, dateien in os.walk(stufe):
        for name in ordner + dateien:
            pfad = os.path.join(wurzel, name)
            rel = os.path.relpath(pfad, stufe)
            modi[rel + "/" if os.path.isdir(pfad) and not os.path.islink(pfad) else rel] = format(os.lstat(pfad).st_mode & 0o7777, "04o")
    if ref.modus_code(modi):
        fehler("paket.modus_schreibbar", "Eintrag ist fuer Gruppe oder Welt schreibbar",
               [f"{pfad} {modus}" for pfad, modus in sorted(modi.items()) if int(modus, 8) & 0o022])


def quellen_vorhanden(rust, positiv, bindir, bindir_statisch=None, ref=None):
    """The sources of the positive list that exist now, as the strings of the list."""
    da = set()
    for _, ziel, quelle in positiv:
        if quelle.startswith("bin:"):
            ordner = bindir_von(ziel, bindir, bindir_statisch, ref) if ref else bindir
            if os.path.isfile(os.path.join(ordner, quelle.split(":")[2])):
                da.add(quelle)
        elif quelle.startswith("datei:"):
            if os.path.isfile(os.path.join(rust, quelle[len("datei:"):])):
                da.add(quelle)
        else:
            da.add(quelle)
    return da


def befehl_statisch(a):
    ref = referenz_laden(a.rust)
    positiv = ref.liste_lesen(lesen(os.path.join(a.rust, "paket", PLATTFORM, "lieferumfang.txt")), PLATTFORM)
    teile = []
    for _, ziel, q in positiv:
        if ziel in ref.STATISCH and q.startswith("bin:") and os.path.isfile(os.path.join(a.rust, "crates", q.split(":")[1], "Cargo.toml")):
            teile.append(f"-p {q.split(':')[1]} --bin {q.split(':')[2]}")
    print(" ".join(teile))
    return 0


def befehl_crates(a):
    ref = referenz_laden(a.rust)
    positiv = ref.liste_lesen(lesen(os.path.join(a.rust, "paket", PLATTFORM, "lieferumfang.txt")), PLATTFORM)
    namen = sorted({q.split(":")[1] for _, _, q in positiv if q.startswith("bin:")
                    and os.path.isfile(os.path.join(a.rust, "crates", q.split(":")[1], "Cargo.toml"))})
    print(" ".join(f"-p {n}" for n in namen))
    return 0


def lizenz_von(komponente):
    for eintrag in komponente.get("licenses", []):
        if "expression" in eintrag:
            return eintrag["expression"]
        lic = eintrag.get("license", {})
        if "id" in lic:
            return lic["id"]
    return None


def stueckliste(rust, crates):
    """The registry libraries of the SBOMs of the shipped crates: list of (name, version, licence, origin)."""
    sammlung = {}
    for crate in crates:
        pfad = os.path.join(rust, "sbom", f"{crate}.cdx.json")
        if not os.path.isfile(pfad):
            fehler("paket.stueckliste_fehlt", f"SBOM of crate {crate} is missing; run ./gates.sh licenses first", [pfad], 70)
        for k in json.loads(lesen(pfad)).get("components", []):
            if not k.get("bom-ref", "").startswith("registry+https://github.com/rust-lang/crates.io-index#"):
                continue
            lizenz = lizenz_von(k)
            if not lizenz:
                fehler("paket.stueckliste_leer_feld", "a library has no licence", [f"{k['name']} {k['version']}"])
            sammlung[(k["name"], k["version"])] = (lizenz, "crates.io")
    return [(n, v, l, h) for (n, v), (l, h) in sorted(sammlung.items(), key=lambda kv: (kv[0][0].encode(), kv[0][1].encode()))]


def sbom_schreiben(zeilen, version):
    komponenten = [{
        "type": "library", "name": n, "version": v, "licenses": [{"expression": l}],
        "purl": f"pkg:cargo/{n}@{v}",
    } for n, v, l, _ in zeilen]
    doc = {
        "bomFormat": "CycloneDX", "specVersion": "1.6", "version": 1,
        "metadata": {"component": {"type": "application", "name": "werkbank", "version": version}},
        "components": komponenten,
    }
    return (json.dumps(doc, indent=1) + "\n").encode()


def sha256_datei(pfad):
    h = hashlib.sha256()
    with open(pfad, "rb") as f:
        for block in iter(lambda: f.read(1 << 20), b""):
            h.update(block)
    return h.hexdigest()


def elf_dateien(stufe, dateien):
    """The staged ELF files that link something dynamically; a static file has no dependency for `dpkg-shlibdeps` to name."""
    aus = []
    for rel in dateien:
        with open(os.path.join(stufe, rel), "rb") as f:
            if f.read(4) == b"\x7fELF":
                befund = elf_befund(os.path.join(stufe, rel))
                if befund is None or befund["interp"] or befund["needed"]:
                    aus.append(rel)
    return aus


def shlibs(stufe, elfs, ausgabe):
    if not elfs:
        return ""
    if shutil.which("dpkg-shlibdeps") is None:
        fehler("werkzeug", "dpkg-shlibdeps is missing (package dpkg-dev)", rc=127)
    arbeit = os.path.join(ausgabe, "shlibdeps")
    shutil.rmtree(arbeit, ignore_errors=True)
    os.makedirs(os.path.join(arbeit, "debian"))
    with open(os.path.join(arbeit, "debian", "control"), "w", encoding="ascii") as f:
        f.write("Source: werkbank\n\nPackage: werkbank\nArchitecture: amd64\n")
    r = subprocess.run(["dpkg-shlibdeps", "-O", "--ignore-missing-info"] + [os.path.join(stufe, e) for e in elfs],
                       cwd=arbeit, capture_output=True, text=True, check=False)
    shutil.rmtree(arbeit, ignore_errors=True)
    if r.returncode != 0:
        fehler("bau", "dpkg-shlibdeps failed", r.stderr.strip().split("\n")[-3:], 70)
    for zeile in r.stdout.split("\n"):
        if zeile.startswith("shlibs:Depends="):
            return zeile[len("shlibs:Depends="):].strip()
    return ""


def fremd_zeile_vorhanden(text):
    """True if a line of a positive list has a source that starts with `fremd` (`fremd:` or `fremd-ordner:`, a malformed one too)."""
    for z in text.split("\n"):
        teile = z.split()
        if len(teile) == 3 and not z.lstrip().startswith("#") and teile[2].startswith("fremd"):
            return True
    return False


def merkmale_des_baus(a, ref):
    """The cargo features of this build as the manifest lists them (stage 16 of the contract, positive list, finding K3).
    A delivery build may carry only the features of `referenz.MERKMALE_AUSLIEFERUNG` for the platform (today none); `pruefbau`,
    `ohne_filter`, `geruest`, `attrappe` and every feature that starts with `test` are refused before anything is staged."""
    merkmale = (["geruest"] if a.geruest else []) + [m for m in a.merkmal if not (a.geruest and m == "geruest")]
    if len(set(merkmale)) != len(merkmale):
        fehler("paket.merkmal_doppelt", "Merkmal doppelt", merkmale)
    if not a.geruest:
        verboten = [m for m in merkmale if ref.merkmal_verboten(PLATTFORM, m)]
        if verboten:
            fehler("paket.merkmal_verboten", "Merkmal im Auslieferungsbau verboten", verboten)
    return merkmale


def befehl_stufen(a):
    ref = referenz_laden(a.rust)
    merkmale = merkmale_des_baus(a, ref)
    ordner = os.path.join(a.rust, "paket", PLATTFORM)
    liste_text = lesen(os.path.join(ordner, "lieferumfang.txt"))
    ausschluss_text = lesen(os.path.join(ordner, "ausschluss.txt"))
    # fail closed: a line with a foreign source needs the passed check of `bau.py fremd` before anything else happens (contract paket, "Bedingung 1")
    if fremd_zeile_vorhanden(liste_text):
        probleme = fremd_pruefen(a.rust, PLATTFORM)
        if probleme:
            fehler(f"paket.fremd_{probleme[0][0]}", "foreign files of the positive list have not passed their check (bau.py fremd)",
                   [f"{c}: {g}: {d}" for c, g, d in probleme])
    try:
        positiv = ref.liste_lesen(liste_text, PLATTFORM)
    except ValueError as e:
        fehler("paket.liste_form", "Positivliste hat falsche Form", [str(e)])
    try:
        ref.ausschluss_lesen(ausschluss_text)
    except ValueError as e:
        fehler("paket.ausschluss_form", "Ausschlussliste hat falsche Form", [str(e)])
    da = quellen_vorhanden(a.rust, positiv, a.bindir, a.bindir_statisch, ref)
    fehlend = [(art, ziel, q) for art, ziel, q in positiv if q not in da]
    if fehlend and not a.geruest:
        fehler("paket.quelle_fehlt", "Quelle fehlt", [f"{ziel} <- {q}" for _, ziel, q in fehlend])
    # A unit of a program that is not in the tree is left out too: it would start nothing.
    einheiten_weg = []
    for art, ziel, q in positiv:
        if q in da and ziel.startswith(("usr/lib/systemd/user/", "usr/lib/systemd/system/")) and a.geruest:
            programm = [z for z in lesen(os.path.join(a.rust, q[len("datei:"):])).split("\n") if z.startswith("ExecStart=")]
            if programm and programm[0][len("ExecStart="):].split()[0].lstrip("/") in [z for _, z, qq in fehlend]:
                einheiten_weg.append((art, ziel, q))
    fehlend_alle = fehlend + einheiten_weg
    behalten = [(art, ziel, q) for art, ziel, q in positiv if (art, ziel, q) not in fehlend_alle]

    shutil.rmtree(a.stufe, ignore_errors=True)
    os.makedirs(a.stufe)
    os.makedirs(a.ausgabe, exist_ok=True)
    crates = sorted({q.split(":")[1] for _, _, q in behalten if q.startswith("bin:")})
    zeilen = stueckliste(a.rust, crates)
    if not zeilen:
        fehler("paket.stueckliste_form", "the bill of materials is empty")
    deb_ver = deb_version(a.version, a.geruest)
    sbom = sbom_schreiben(zeilen, a.version)
    tsv = "".join(f"{n}\t{v}\t{l}\t{h}\n" for n, v, l, h in zeilen)
    code = ref.stueckliste_code({"text": tsv, "im_paket": [{"name": n, "version": v} for n, v, _, _ in zeilen]})
    if code:
        fehler(f"paket.{code}", "bill of materials violates the contract", [tsv.split("\n")[0]])
    for art, ziel, q in behalten:
        ziel_pfad = os.path.join(a.stufe, ziel)
        os.makedirs(os.path.dirname(ziel_pfad), exist_ok=True)
        if q == "erzeugt:sbom":
            with open(ziel_pfad, "wb") as f:
                f.write(sbom)
        elif q.startswith("bin:"):
            shutil.copyfile(os.path.join(bindir_von(ziel, a.bindir, a.bindir_statisch, ref), q.split(":")[2]), ziel_pfad)
        else:
            shutil.copyfile(os.path.join(a.rust, q[len("datei:"):]), ziel_pfad)
        os.chmod(ziel_pfad, 0o755 if art in ("programm", "dienst") else 0o644)
        if q.startswith("bin:") and shutil.which("strip"):
            subprocess.run(["strip", "--strip-all", ziel_pfad], check=False, capture_output=True)
    baum = sorted(os.path.relpath(os.path.join(w, f), a.stufe) for w, _, fs in os.walk(a.stufe) for f in fs)
    code = ref.liste_code({
        "liste": "".join(f"{art} {ziel} {q}\n" for art, ziel, q in behalten), "ausschluss": ausschluss_text,
        "quellen": sorted(da), "baum": baum, "plattform": PLATTFORM,
    })
    if code:
        fehler(f"paket.{code}", "Lieferumfang verletzt den Vertrag", baum)
    for rel in baum:
        if rel.startswith("etc/apparmor.d/"):
            code = ref.profil_code({"text": lesen(os.path.join(a.stufe, rel))})
            if code:
                fehler(f"paket.{code}", "Profil verletzt den Vertrag", [rel])

    statisch_pruefen(ref, a.stufe, baum)
    kern_einheit_pruefen(ref, a.stufe, baum)

    arten = {ziel: art for art, ziel, _ in behalten}
    manifest = {
        "fassung": 1, "paket": "werkbank", "version": a.version, "plattform": PLATTFORM,
        "bau": "test" if a.geruest else "auslieferung", "merkmale": merkmale,
        "dateien": [{"pfad": rel, "groesse": os.path.getsize(os.path.join(a.stufe, rel)),
                     "sha256": sha256_datei(os.path.join(a.stufe, rel)), "art": arten[rel]} for rel in baum],
        "bibliotheken": len(zeilen),
    }
    roh = (json.dumps(manifest, indent=1) + "\n").encode()
    code = ref.manifest_code(roh)
    if code and not (a.geruest and code == "pflichtdatei_fehlt"):
        fehler(f"paket.{code}", "Manifest verletzt den Vertrag")
    manifest_pfad = os.path.join(a.stufe, "usr", "share", "werkbank", "manifest.json")
    os.makedirs(os.path.dirname(manifest_pfad), exist_ok=True)
    with open(manifest_pfad, "wb") as f:
        f.write(roh)
    os.chmod(manifest_pfad, 0o644)

    # DEBIAN: control, maintainer scripts
    debian = os.path.join(a.stufe, "DEBIAN")
    os.makedirs(debian)
    gemessen = shlibs(a.stufe, elf_dateien(a.stufe, baum), a.ausgabe)
    # A fixed dependency that dpkg-shlibdeps names itself (with its version) is not written twice.
    fest = [f for f in FEST if f not in {d.split("(")[0].split("|")[0].strip() for d in gemessen.split(",")}]
    abhaengig = ", ".join(fest + ([gemessen] if gemessen else []))
    groesse = (sum(m["groesse"] for m in manifest["dateien"]) + len(roh) + 1023) // 1024
    control = (
        "Package: werkbank\n"
        f"Version: {deb_ver}\n"
        "Architecture: amd64\n"
        "Maintainer: Skryx-L-A <Skryx-L-A@users.noreply.github.com>\n"
        "Section: utils\n"
        "Priority: optional\n"
        f"Installed-Size: {groesse}\n"
        f"Depends: {abhaengig}\n"
        "Description: werkbank trial package for Ubuntu 26.04\n"
        + (BESCHREIBUNG_GERUEST if a.geruest else BESCHREIBUNG_VOLL)
    )
    code = ref.steuer_code({"text": control, "manifest_version": a.version, "geruest": a.geruest})
    if code:
        fehler(f"paket.{code}", "Steuerdatei verletzt den Vertrag", control.split("\n")[:3])
    with open(os.path.join(debian, "control"), "w", encoding="ascii") as f:
        f.write(control)
    for skript in ("preinst", "postinst", "prerm", "postrm", "config"):
        shutil.copyfile(os.path.join(ordner, skript), os.path.join(debian, skript))
        os.chmod(os.path.join(debian, skript), 0o755)
    shutil.copyfile(os.path.join(ordner, "templates"), os.path.join(debian, "templates"))
    os.chmod(os.path.join(debian, "templates"), 0o644)

    # Stage 9: the modes of the tree are fixed here, whatever the umask of the builder was; then they are checked.
    modi_setzen(a.stufe, arten)
    modi_pruefen(ref, a.stufe)

    shutil.copyfile(manifest_pfad, os.path.join(a.ausgabe, f"werkbank_{deb_ver}_amd64.manifest.json"))
    with open(os.path.join(a.ausgabe, f"werkbank_{deb_ver}_amd64.stueckliste.tsv"), "w", encoding="ascii") as f:
        f.write(tsv)
    bericht = {
        "version": a.version, "deb_version": deb_ver, "geruest": a.geruest, "merkmale": merkmale, "dateien": len(baum), "bibliotheken": len(zeilen),
        "enthalten": [ziel for _, ziel, _ in behalten],
        "fehlend": [{"ziel": ziel, "quelle": q, "grund": "source not in the tree"} for _, ziel, q in fehlend]
                   + [{"ziel": ziel, "quelle": q, "grund": "program of the unit is missing"} for _, ziel, q in einheiten_weg],
        "manifest_code": ref.manifest_code(roh) or "gueltig",
    }
    with open(os.path.join(a.ausgabe, f"werkbank_{deb_ver}_amd64.bericht.json"), "w", encoding="ascii") as f:
        json.dump(bericht, f, indent=1)
        f.write("\n")
    print(json.dumps(bericht))
    return 0


# ---- Delivered foreign files (source form `fremd:` of the positive list) -------------------------------------------------------
# Contract rust/spec/paket, "Gelieferte Laufzeit Bun fuer pi (Windows)", "Liste fuer gelieferte Fremddateien". The checker reads
#   rust/paket/<platform>/lieferumfang.txt            the lines with the source `fremd:<name>:<version>:<sha256>` and the lines with the
#                                                     source `fremd-ordner:<name>:<version>:<sha256 of the folder list>`
#   rust/paket/<platform>/fremd-ordner-<name>.txt     the folder list: one line `<sha256>  <path>` for every file of the folder
#   rust/paket/<platform>/ausschluss.txt              the exclusion list (read only when a folder line exists)
#   rust/paket/fremd-lizenzen.txt                     the licence list (separate from rust/deny.toml)
#   rust/paket/<platform>/fremd-verzeichnis.txt       records P (program) and T (part) of each delivered program
#   rust/paket/<platform>/fremd-crates.txt            records C (Rust crates linked into the program)
#   rust/paket/<platform>/fremd-quellen.txt           records Q (source archives offered next to the package)
# and returns a list of problems (code, reason, detail); an empty list is green. Every code is red; an unknown licence is red.
FREMD_QUELLE = re.compile(r"^fremd:([a-z0-9][a-z0-9._-]{0,63}):([0-9A-Za-z.+-]{1,64}):([0-9a-f]{64})$")
FREMD_SHA = re.compile(r"^[0-9a-f]{64}$")
FREMD_KLASSEN = ("frei", "schwach", "offen", "verboten")
FREMD_HERKUNFT = re.compile(r"^(vorschlag|Entscheid des Orchestrators [0-9]{2}\.[0-9]{2}\.[0-9]{4})$")
FREMD_MERKMALE = ("ohne-text", "nicht-crate")
FREMD_ORDNER = re.compile(r"^fremd-ordner:([a-z0-9][a-z0-9._-]{0,63}):([0-9A-Za-z.+-]{1,64}):([0-9a-f]{64})$")
FREMD_ORDNER_ZEILE = re.compile(r"^([0-9a-f]{64})  ([A-Za-z0-9._-]+(?:/[A-Za-z0-9._-]+)*)$")
FREMD_VERBOTEN = re.compile(r"^(a?gpl|lgpl-3)", re.IGNORECASE)
FREMD_AUSDRUCK = re.compile(r"^(\s*(\(|\)|[A-Za-z0-9.+:-]+))+\s*$")
FREMD_TOKEN = re.compile(r"\(|\)|[A-Za-z0-9.+:-]+")
FREMD_WURZEL = "lizenzen/"


def fremd_zeilen(text):
    """The lines of a list file as lists of fields split at `|`; comments and empty lines are dropped."""
    aus = []
    for z in text.split("\n"):
        if z.strip() and not z.lstrip().startswith("#"):
            aus.append([f.strip() for f in z.split("|")])
    return aus


def fremd_liste_lesen(text):
    """Licence list -> ({lower id: (class, origin, flags)}, problems)."""
    liste, probleme = {}, []
    for f in fremd_zeilen(text):
        if len(f) != 5 or not f[0] or f[1] not in FREMD_KLASSEN or not FREMD_HERKUNFT.match(f[2]) or any(x not in FREMD_MERKMALE for x in f[3].split()):
            probleme.append(("liste_form", "Zeile der Lizenzliste hat falsche Form", "|".join(f)))
            continue
        if f[0].lower() in liste:
            probleme.append(("liste_form", "Lizenz doppelt in der Lizenzliste", f[0]))
        liste[f[0].lower()] = (f[1], f[2], set(f[3].split()))
    return liste, probleme


def spdx_lesen(ausdruck):
    """SPDX expression -> tree: ("atom", id) | ("with", id, exception) | ("and", [..]) | ("or", [..]); ValueError on a malformed expression."""
    if not FREMD_AUSDRUCK.match(ausdruck):
        raise ValueError(ausdruck)
    teile = FREMD_TOKEN.findall(ausdruck)
    pos = [0]

    def spitze():
        return teile[pos[0]] if pos[0] < len(teile) else None

    def nimm():
        pos[0] += 1
        return teile[pos[0] - 1]

    def ausdruck_lesen():
        glieder = [und_lesen()]
        while spitze() == "OR":
            nimm()
            glieder.append(und_lesen())
        return glieder[0] if len(glieder) == 1 else ("or", glieder)

    def und_lesen():
        glieder = [term_lesen()]
        while spitze() == "AND":
            nimm()
            glieder.append(term_lesen())
        return glieder[0] if len(glieder) == 1 else ("and", glieder)

    def term_lesen():
        t = spitze()
        if t is None or t in (")", "AND", "OR", "WITH"):
            raise ValueError(ausdruck)
        nimm()
        if t == "(":
            innen = ausdruck_lesen()
            if spitze() != ")":
                raise ValueError(ausdruck)
            nimm()
            return innen
        if spitze() == "WITH":
            nimm()
            ausnahme = spitze()
            if ausnahme is None or ausnahme in ("(", ")", "AND", "OR", "WITH"):
                raise ValueError(ausdruck)
            nimm()
            return ("with", t, ausnahme)
        return ("atom", t)

    baum = ausdruck_lesen()
    if pos[0] != len(teile):
        raise ValueError(ausdruck)
    return baum


def spdx_blaetter(baum):
    """The licence entries (an id, or `id WITH exception`) of an expression tree."""
    if baum[0] == "atom":
        return [baum[1]]
    if baum[0] == "with":
        return [f"{baum[1]} WITH {baum[2]}"]
    return [b for k in baum[1] for b in spdx_blaetter(k)]


def spdx_urteil(baum, liste, schwach_ok, crate=False):
    """(allowed, [(code, entry)]) for an expression tree; `OR` is allowed if one side is, `AND` only if both are.
    A licence of the class `schwach` is allowed if `schwach_ok` (the conditions of the program hold); for a crate (`crate=True`) not if the
    list line has the flag `nicht-crate` (LGPL). Codes: lizenz_verboten, lizenz_offen, lizenz_unbekannt, schwach_bedingung."""
    if baum[0] in ("atom", "with"):
        name = baum[1] if baum[0] == "atom" else f"{baum[1]} WITH {baum[2]}"
        eintrag = liste.get(name.lower())
        if eintrag is None:
            return False, [("lizenz_verboten" if FREMD_VERBOTEN.match(baum[1]) else "lizenz_unbekannt", name)]
        klasse = eintrag[0]
        if klasse == "frei" or (klasse == "schwach" and schwach_ok and not (crate and "nicht-crate" in eintrag[2])):
            return True, []
        return False, [({"verboten": "lizenz_verboten", "offen": "lizenz_offen", "schwach": "schwach_bedingung"}[klasse], name)]
    urteile = [spdx_urteil(k, liste, schwach_ok, crate) for k in baum[1]]
    ok = any(u[0] for u in urteile) if baum[0] == "or" else all(u[0] for u in urteile)
    return ok, ([] if ok else [b for u in urteile for b in u[1]])


def fremd_lesen_datei(pfad):
    if not os.path.isfile(pfad):
        return None
    return lesen(pfad)


def ordner_liste_lesen(text):
    """Folder list -> ([(sha256, path)], problems). One line `<sha256>  <path>` per file, sorted by path, no path twice (compared in lower
    case, as the manifest does); comments with `#` and empty lines are dropped."""
    eintraege, probleme = [], []
    for z in text.split("\n"):
        if not z.strip() or z.startswith("#"):
            continue
        m = FREMD_ORDNER_ZEILE.match(z)
        if not m or any(s in (".", "..") or s.endswith(".") for s in m.group(2).split("/")):
            probleme.append(("ordner_form", "Zeile der Ordnerliste hat falsche Form (sha256, zwei Leerzeichen, Pfad)", z))
            continue
        eintraege.append((m.group(1), m.group(2)))
    pfade = [p for _, p in eintraege]
    if pfade != sorted(pfade):
        probleme.append(("ordner_form", "Ordnerliste ist nicht nach Pfad sortiert", ""))
    klein = [p.lower() for p in pfade]
    for p in sorted({p for p in klein if klein.count(p) > 1}):
        probleme.append(("ordner_doppelt", "Pfad doppelt in der Ordnerliste (ohne Ruecksicht auf die Schreibung)", p))
    if not eintraege and not probleme:
        probleme.append(("ordner_leer", "Ordnerliste ist leer", ""))
    return eintraege, probleme


def ausschluss_fremd_lesen(ref, text):
    """Exclusion list of a platform -> (patterns, exceptions, problems). A line `!<folder>/  # <reason>` is an exception: it lifts the patterns
    of the form `*.<ending>` for the paths below that folder and nothing else. All other lines are read by the reference of the contract."""
    rest, ausnahmen, probleme = [], [], []
    for z in text.split("\n"):
        if z.startswith("!"):
            m, _, grund = z.partition("  # ")
            if m != m.strip() or " " in m or len(grund.strip()) < ref.GRUND_MIN or not ref.MUSTER_ORDNER.match(m[1:]):
                probleme.append(("ausschluss_form", "Ausnahme der Ausschlussliste hat falsche Form (`!<ordner>/  # <grund>`)", z))
            else:
                ausnahmen.append(m[1:])
        else:
            rest.append(z)
    try:
        muster = ref.ausschluss_lesen("\n".join(rest))
    except ValueError as e:
        probleme.append(("ausschluss_form", "Zeile der Ausschlussliste hat falsche Form", str(e)))
        muster = []
    return muster, ausnahmen, probleme


def ausgeschlossen(ref, muster, ausnahmen, pfad):
    """True if a path (lower case) is excluded; an exception folder lifts only the ending patterns `*.<ending>` below it."""
    unter = any(pfad.startswith(a) for a in ausnahmen)
    return any(ref.trifft(m, pfad) and not (unter and m.startswith("*.")) for m in muster)


def ordner_kollisionen(ordner, ziele):
    """Collisions of folder targets with the other targets of the positive list, compared in lower case (the file search of Windows ignores
    the case): a target equal to a folder, below it or above it. `ordner` holds (target folder, name, ...), `ziele` every (target, source) of
    the list, with the line of the folder itself."""
    probleme = []
    for ziel, n, _, _ in ordner:
        f = ziel.lower()
        for anderes, quelle in sorted(ziele):
            a = anderes.lower()
            if anderes == ziel and quelle.startswith(f"fremd-ordner:{n}:"):
                continue
            if a == f or a.startswith(f + "/") or f.startswith(a + "/"):
                probleme.append(("ordner_kollision", "Ziel der Positivliste liegt im Ordner einer Zeile fremd-ordner:, ueber ihm oder ist er "
                                 "(ohne Ruecksicht auf die Schreibung)", f"{n}: {anderes}"))
    return probleme


def fremd_ordner_pruefen(rust, plattform, ordner, ziele=()):
    """Problems of the folder sources `fremd-ordner:` of a platform. `ordner` holds (target folder, name, version, sha256 of the folder list).
    Each folder: its target passes the path rules, no other target of the positive list `ziele` lies in it, above it or on it (in lower case),
    the list file exists and has the pinned sha256, every line is well formed, every target path passes the path rules of the
    contract, and no file of it is excluded by the exclusion list. Each exception of the exclusion list names exactly one such folder."""
    probleme = ordner_kollisionen(ordner, ziele)
    kern = os.path.join(rust, "paket", plattform)
    try:
        ref = referenz_laden(rust)
    except ImportError:
        return [("liste_fehlt", "Referenz des Vertrags fehlt", "spec/paket/referenz.py")]
    a_text = fremd_lesen_datei(os.path.join(kern, "ausschluss.txt"))
    muster, ausnahmen = [], []
    if a_text is None:
        probleme.append(("liste_fehlt", "Ausschlussliste fehlt (ohne sie ist der Schutz vor Skripten im Ordner nicht pruefbar)", f"paket/{plattform}/ausschluss.txt"))
    else:
        muster, ausnahmen, p = ausschluss_fremd_lesen(ref, a_text)
        probleme += p
    wurzeln = {f"{ziel}/" for ziel, _, _, _ in ordner}
    for a in ausnahmen:
        if a not in wurzeln:
            probleme.append(("ausnahme_ohne_ordner", "Ausnahme der Ausschlussliste nennt keinen Ordner einer Zeile fremd-ordner: (genau dieser Ordner, nie mehr)", "!" + a))
    ausnahmen = [a for a in ausnahmen if a in wurzeln]
    for ziel, n, _, sha in ordner:
        if not ref.pfad_gut(ziel, plattform):
            probleme.append(("ordner_form", "Ziel einer Zeile fremd-ordner: verletzt die Pfadregeln des Manifests (Kleinschrift)", f"{n}: {ziel}"))
        pfad = os.path.join(kern, f"fremd-ordner-{n}.txt")
        if not os.path.isfile(pfad):
            probleme.append(("ordner_liste_fehlt", "Ordnerliste fehlt", os.path.relpath(pfad, rust)))
            continue
        if sha256_datei(pfad) != sha:
            probleme.append(("ordner_sha", "sha256 der Ordnerliste weicht von der Zeile der Positivliste ab", f"{n}: {os.path.relpath(pfad, rust)}"))
        eintraege, p = ordner_liste_lesen(lesen(pfad))
        probleme += [(c, g, f"{n}: {d}") for c, g, d in p]
        for _, rel in eintraege:
            voll = f"{ziel}/{rel}".lower()
            if not ref.pfad_gut(voll, plattform):
                probleme.append(("ordner_form", "Pfad einer Datei des Ordners verletzt die Pfadregeln des Manifests", f"{n}: {voll}"))
            elif a_text is not None and ausgeschlossen(ref, muster, ausnahmen, voll):
                probleme.append(("ordner_ausgeschlossen", "Datei des Ordners trifft die Ausschlussliste (die Ausnahme `!<ordner>/` fehlt)", f"{n}: {voll}"))
    return probleme


def fremd_pruefen(rust, plattform="windows-x64"):
    """All problems of the delivered foreign files of a platform: a list of (code, reason, detail). Empty: green.
    Codes: liste_fehlt, liste_form, form, name_doppelt, ohne_verzeichnis, verzeichnis_leer, verzeichnis_ohne_programm, lizenz_ausdruck,
    lizenz_verboten, lizenz_offen, lizenz_unbekannt, schwach_bedingung, text_fehlt, text_unbenutzt, crates_doppelt, quelle_form, quelle_fehlt,
    quelle_sha, ordner_liste_fehlt, ordner_sha, ordner_form, ordner_doppelt, ordner_leer, ordner_ausgeschlossen, ordner_kollision,
    ausschluss_form, ausnahme_ohne_ordner."""
    probleme = []
    basis = os.path.join(rust, "paket")
    kern = os.path.join(basis, plattform)
    positiv = fremd_lesen_datei(os.path.join(kern, "lieferumfang.txt"))
    if positiv is None:
        return [("liste_fehlt", "Positivliste fehlt", f"paket/{plattform}/lieferumfang.txt")]
    fremde, ziele, paare = [], {}, []
    for z in positiv.split("\n"):
        teile = z.split()
        if not teile or z.lstrip().startswith("#") or len(teile) != 3:
            continue
        ziele[teile[1]] = teile[2]
        paare.append((teile[1], teile[2]))
        if teile[2].startswith("fremd:"):
            m = FREMD_QUELLE.match(teile[2])
            if not m:
                probleme.append(("form", "Quelle fremd: hat falsche Form", z.strip()))
            else:
                fremde.append((teile[0], teile[1], m.group(1), m.group(2), m.group(3)))
        elif teile[2].startswith("fremd-ordner:"):
            m = FREMD_ORDNER.match(teile[2])
            if not m or teile[0] != "daten":
                probleme.append(("form", "Quelle fremd-ordner: hat falsche Form oder gehoert nicht zur Art daten", z.strip()))
            else:
                # the art `ordner` is internal: a folder is checked like a program (record P, parts T) and in addition by its list
                fremde.append(("ordner", teile[1], m.group(1), m.group(2), m.group(3)))
    if not fremde and not probleme:
        return []
    namen = [f[2] for f in fremde]
    for n in sorted({n for n in namen if namen.count(n) > 1}):
        probleme.append(("name_doppelt", "Name der Quelle fremd: doppelt", n))
    dateien = {"liste": os.path.join(basis, "fremd-lizenzen.txt"), "verzeichnis": os.path.join(kern, "fremd-verzeichnis.txt"),
               "crates": os.path.join(kern, "fremd-crates.txt"), "quellen": os.path.join(kern, "fremd-quellen.txt")}
    texte = {}
    for schluessel, pfad in dateien.items():
        texte[schluessel] = fremd_lesen_datei(pfad)
        if texte[schluessel] is None and schluessel != "crates":
            probleme.append(("liste_fehlt", "Liste fuer gelieferte Fremddateien fehlt", os.path.relpath(pfad, rust)))
            texte[schluessel] = ""
    liste, p = fremd_liste_lesen(texte["liste"] or "")
    probleme += p
    programme, teile_, crates, quellen = {}, [], [], {}
    for f in fremd_zeilen(texte["verzeichnis"] or ""):
        if f[0] == "P" and len(f) >= 3 and f[1] and f[2]:
            programme[f[1]] = (f[2], dict(kv.split("=", 1) for kv in f[3:] if "=" in kv))
        elif f[0] == "T" and len(f) == 7:
            teile_.append(f)
        else:
            probleme.append(("liste_form", "Zeile des Verzeichnisses hat falsche Form", "|".join(f)))
    for f in fremd_zeilen(texte["crates"] or ""):
        if f[0] == "C" and len(f) == 6 and FREMD_SHA.match(f[5]):
            crates.append(f)
        else:
            probleme.append(("liste_form", "Zeile der Crates hat falsche Form", "|".join(f)))
    for f in fremd_zeilen(texte["quellen"] or ""):
        if f[0] == "Q" and len(f) == 6 and f[1] and f[2].startswith("https://") and FREMD_SHA.match(f[3]) and f[4].isdigit():
            quellen[f[1]] = f
        else:
            probleme.append(("quelle_form", "Zeile der Quellarchive hat falsche Form (Name, https-Adresse, sha256, Groesse)", "|".join(f)))
    ordner = [(ziel, n, v, sha) for a, ziel, n, v, sha in fremde if a == "ordner"]
    if ordner:
        probleme += fremd_ordner_pruefen(rust, plattform, ordner, paare)
    fremd_programme = {n: (v, a) for a, _, n, v, _ in fremde if a in ("programm", "dienst", "ordner")}
    fremd_texte = {n: ziel for a, ziel, n, _, _ in fremde if a == "lizenz"}
    gebraucht = set()
    for n, (fassung, _) in programme.items():
        if n not in fremd_programme:
            probleme.append(("verzeichnis_ohne_programm", "Verzeichnis nennt ein Programm ohne Zeile der Positivliste", n))
    for art, ziel, n, fassung, _ in fremde:
        if art not in ("programm", "dienst", "ordner"):
            if art != "lizenz":
                probleme.append(("form", "Quelle fremd: nur fuer die Arten programm, dienst und lizenz", f"{art} {ziel}"))
            elif not ziel.startswith(FREMD_WURZEL):
                probleme.append(("text_fehlt", f"Lizenztext liegt nicht unter {FREMD_WURZEL}", ziel))
            continue
        if n not in programme:
            probleme.append(("ohne_verzeichnis", "Programm ohne Eintrag im Verzeichnis der Lizenzen", n))
            continue
        if programme[n][0] != fassung:
            probleme.append(("ohne_verzeichnis", "Fassung der Positivliste weicht vom Verzeichnis ab", f"{n} {fassung} / {programme[n][0]}"))
        eigene = [t for t in teile_ if t[1] == n]
        if not eigene:
            probleme.append(("verzeichnis_leer", "Programm hat keinen Teil im Verzeichnis", n))
        # conditions of the weak copyleft class: unchanged, delivered as a separate file, notice of replacement, source archives
        felder = programme[n][1]
        fehlt = []
        if felder.get("unveraendert") != "ja":
            fehlt.append("unveraendert=ja")
        if felder.get("getrennt") != "ja":
            fehlt.append("getrennt=ja")
        if felder.get("hinweis") not in ziele:
            fehlt.append("hinweis=<Ziel in der Positivliste>")
        namen_q = [q for q in felder.get("quellen", "").split(",") if q]
        if not namen_q or any(q not in quellen for q in namen_q):
            fehlt.append("quellen=<Namen in fremd-quellen.txt>")
        for t in eigene:
            try:
                baum = spdx_lesen(t[4])
            except ValueError:
                probleme.append(("lizenz_ausdruck", "Lizenzausdruck ist kein SPDX-Ausdruck", f"{n}: {t[2]}: {t[4]}"))
                gebraucht.update(x for x in t[5].split(",") if x)
                continue
            ok, befunde = spdx_urteil(baum, liste, not fehlt)
            for code, name in sorted(set(befunde)):
                if code == "schwach_bedingung":
                    probleme.append((code, "LGPL und MPL nur fuer unveraenderte, getrennt gelieferte Laufzeit mit Hinweis und Quellen; es fehlt: " + ", ".join(fehlt), f"{n}: {t[2]}: {name}"))
                else:
                    probleme.append((code, {"lizenz_verboten": "Lizenz ist verboten (GPL, AGPL, LGPL-3.0)", "lizenz_offen": "Lizenz ist nicht entschieden",
                                            "lizenz_unbekannt": "Lizenz steht nicht in der Liste"}[code], f"{n}: {t[2]}: {name}"))
            namen_t = [x for x in t[5].split(",") if x]
            ohne_text = all("ohne-text" in liste.get(b.lower(), (0, 0, set()))[2] for b in spdx_blaetter(baum))
            if not namen_t or (namen_t == ["-"] and not ohne_text):
                probleme.append(("text_fehlt", "Teil ohne Lizenztext (nur gemeinfreie Teile brauchen keinen)", f"{n}: {t[2]}"))
            for x in namen_t:
                if x == "-":
                    continue
                gebraucht.add(x)
                if x not in fremd_texte:
                    probleme.append(("text_fehlt", "Lizenztext hat keine Zeile fremd: der Art lizenz in der Positivliste", f"{n}: {t[2]}: {x}"))
        namen_c = [c for c in crates if c[1] == n]
        schluessel = [(c[2], c[3]) for c in namen_c]
        for k in sorted({k for k in schluessel if schluessel.count(k) > 1}):
            probleme.append(("crates_doppelt", "Crate doppelt im Verzeichnis", f"{n}: {k[0]} {k[1]}"))
        for c in namen_c:
            try:
                baum = spdx_lesen(c[4])
            except ValueError:
                probleme.append(("lizenz_ausdruck", "Lizenzausdruck ist kein SPDX-Ausdruck", f"{n}: crate {c[2]} {c[3]}: {c[4]}"))
                continue
            ok, befunde = spdx_urteil(baum, liste, not fehlt, True)
            for code, name in sorted(set(befunde)):
                if code == "schwach_bedingung":
                    grund = ("Klasse schwach bei einer Crate nur mit den Bedingungen des Programms; es fehlt: " + ", ".join(fehlt)) if fehlt else "LGPL bei einer Crate nicht erlaubt"
                else:
                    grund = {"lizenz_verboten": "Lizenz ist verboten (GPL, AGPL, LGPL-3.0)", "lizenz_offen": "Lizenz ist nicht entschieden",
                             "lizenz_unbekannt": "Lizenz steht nicht in der Liste"}[code]
                probleme.append((code, grund, f"{n}: crate {c[2]} {c[3]}: {name}"))
            if ok and not spdx_urteil(baum, liste, False, True)[0]:
                # the crate is allowed only as weak copyleft: its source archive `<crate>-<version>.crate` stands beside the package
                qn = f"{c[2]}-{c[3]}.crate"
                if qn not in quellen or qn not in namen_q:
                    probleme.append(("quelle_fehlt", "Crate unter schwachem Copyleft ohne Quellarchiv in fremd-quellen.txt und in quellen= des Programms", f"{n}: {qn}"))
                elif quellen[qn][3] != c[5]:
                    probleme.append(("quelle_sha", "sha256 des Quellarchivs weicht von der Crate im Verzeichnis ab", f"{n}: {qn}"))
        if namen_c:
            sammel = felder.get("crates")
            if sammel not in fremd_texte:
                probleme.append(("text_fehlt", "Crates ohne gesammelten Lizenztext (crates=<Name>) in der Positivliste", f"{n}: {sammel}"))
            else:
                gebraucht.add(sammel)
        if felder.get("hinweis") in ziele:
            gebraucht.update(nm for nm, zl in fremd_texte.items() if zl == felder["hinweis"])
    for c in crates:
        if c[1] not in programme:
            probleme.append(("verzeichnis_ohne_programm", "Crate nennt ein Programm ohne Eintrag im Verzeichnis", f"{c[1]}: {c[2]}"))
    for t in teile_:
        if t[1] not in programme:
            probleme.append(("verzeichnis_ohne_programm", "Teil nennt ein Programm ohne Eintrag im Verzeichnis", f"{t[1]}: {t[2]}"))
    for n in sorted(set(fremd_texte) - gebraucht):
        probleme.append(("text_unbenutzt", "Lizenztext gehoert zu keinem Teil des Verzeichnisses", n))
    return probleme


# ---------------------------------------------------------------------------------------------------- Lieferliste Windows
# Contract rust/spec/paket, part B, "Ausschlussliste und LocalDumps des Windows-Pakets" (decisions of the orchestrator, 01.12.2026).

# Patterns that the exclusion list of the Windows package must hold (contract, "Positivliste und Ausschlussliste", initial list, and
# "Bauwerkzeuge"): no debug symbol, no script, no source, no build intermediate, no test tool, no stand-in, no file of WiX.
AUSSCHLUSS_PFLICHT = {"windows-x64": ("*.pdb", "*.py", "*.pyc", "*.sh", "*.js", "*.mjs", "*.cjs", "*.ps1", "*.bat", "*.cmd", "*.rs",
                                      "*.rlib", "*.toml", "tests/", "wix/", "bin/wix.exe", "bin/wb-attrappe.exe")}
# Programs with a start check of the key LocalDumps (exit 5 without DumpCount 0 under the file name of the own program): the source
# `bin:<crate>:<program>` of the positive list. Contracts: anmelden (OPEN 12 a), halter (2.2a, OPEN 37), modellweg (17a.2),
# windows-einschluss ("Kernabbild unter Windows": wb-dienst, wb-bruecke; confirmed by the decision of the orchestrator, 01.12.2026).
# bin:plattform:wb-plattform is not here: its line in localdumps.txt sets DumpCount 0 without a start check, because the service holds no
# secret today (decision of the orchestrator, 01.12.2026); the start check, and this entry, come with its first secret.
LOCALDUMPS_PFLICHT = ("bin:anmelden:werkbank-anmelden", "bin:halter:werkbank-halter", "bin:modellweg:modellweg", "bin:dienst:wb-dienst",
                      "bin:bruecke:wb-bruecke")
LOCALDUMPS_ZEILE = re.compile(r"^([a-z0-9][a-z0-9._-]{0,63}\.exe) ([a-z0-9._-]+(?:/[a-z0-9._-]+)*)$")
# Programs of others that hold a secret of the workbench and get DumpCount 0 without a start check (line `<key> extern`): copilot.exe holds
# the token of the login (measured in the VM, copilot 1.0.117 over npm; decision of the orchestrator, 01.12.2026). node.exe never gets a
# key: a key below LocalDumps holds for every program of that file name on the machine.
LOCALDUMPS_EXTERN_PFLICHT = ("copilot.exe",)
LOCALDUMPS_VERBOTEN = ("node.exe",)
# The merge module of the C runtime (contract, part B, "C-Laufzeit dynamisch mit Merge Module"): the MSI merges it unchanged; its files go
# to the system folder of Windows, not below the product folder, so it is no line of the positive list but the one line of
# paket/windows-x64/merge-module.txt: <name> <package id> <package version> <sha256 of the package> <path in the package> <sha256 of the msm>.
MERGE_MODUL_NAME = "Microsoft_VC143_CRT_x64.msm"
MERGE_MODUL_ZEILE = re.compile(r"^(\S+) ([A-Za-z0-9.]+) ([0-9]+(?:\.[0-9]+){2,3}) ([0-9a-f]{64}) ((?:[A-Za-z0-9._-]+/)+(\S+)) ([0-9a-f]{64})$")


def merge_modul_pruefen(text):
    """Problems of the list of the merge module: (code, reason, detail); codes mergemodul_form, mergemodul_name."""
    zeilen = [z for z in text.split("\n") if z.strip() and not z.startswith("#")]
    if len(zeilen) != 1:
        return [("mergemodul_form", "Die Liste des Merge Modules hat nicht genau eine Zeile", f"{len(zeilen)} Zeilen")]
    m = MERGE_MODUL_ZEILE.match(zeilen[0])
    if not m:
        return [("mergemodul_form", "Zeile des Merge Modules hat falsche Form", zeilen[0])]
    if m.group(1) != MERGE_MODUL_NAME or m.group(6) != MERGE_MODUL_NAME or not m.group(5).endswith("/MergeModules/" + MERGE_MODUL_NAME):
        return [("mergemodul_name", f"Das Merge Module ist nicht {MERGE_MODUL_NAME} aus einem Ordner MergeModules", zeilen[0])]
    return []


def positiv_zeilen(text):
    """Positive list -> [(art, target, source)] of the lines with three fields; comments and empty lines are dropped."""
    zeilen = []
    for z in text.split("\n"):
        teile = z.split()
        if teile and not z.lstrip().startswith("#") and len(teile) == 3:
            zeilen.append(tuple(teile))
    return zeilen


def localdumps_pruefen(text, positiv):
    """Problems of the LocalDumps list against the positive list: (code, reason, detail)."""
    probleme, schluessel = [], []
    programme = {ziel: quelle for art, ziel, quelle in positiv if art in ("programm", "dienst")}
    namen = {}
    for art, ziel, _ in positiv:
        namen.setdefault(ziel.rsplit("/", 1)[-1].lower(), []).append(ziel)
    gelistet = set()
    for z in text.split("\n"):
        if not z.strip() or z.startswith("#"):
            continue
        m = LOCALDUMPS_ZEILE.match(z)
        if m and m.group(1) in LOCALDUMPS_VERBOTEN:
            probleme.append(("localdumps_verboten", "Schluessel fuer ein Programm, dessen Name jedes gleichnamige Programm der Maschine traefe", z))
            continue
        if m and m.group(2) == "extern":
            schluessel.append(m.group(1))
            if m.group(1) in namen:
                probleme.append(("localdumps_extern", "Schluessel extern traegt den Dateinamen einer gelieferten Datei", z))
            continue
        if not m:
            probleme.append(("localdumps_form", "Zeile der LocalDumps-Liste hat falsche Form (`<schluessel>.exe <ziel>`)", z))
            continue
        name, ziel = m.group(1), m.group(2)
        schluessel.append(name.lower())
        if name != ziel.rsplit("/", 1)[-1]:
            probleme.append(("localdumps_name", "Schluessel heisst nicht genau wie die gelieferte Datei", f"{name} {ziel}"))
        if ziel not in programme:
            probleme.append(("localdumps_ohne_ziel", "Ziel ist keine Zeile der Art programm oder dienst in der Positivliste", f"{name} {ziel}"))
        else:
            gelistet.add(programme[ziel])
        if len(namen.get(name.lower(), [])) > 1:
            probleme.append(("localdumps_mehrdeutig", "Zwei gelieferte Dateien tragen den Dateinamen des Schluessels", f"{name}: " + ", ".join(namen[name.lower()])))
    for s in sorted({s for s in schluessel if schluessel.count(s) > 1}):
        probleme.append(("localdumps_doppelt", "Schluessel doppelt (ohne Ruecksicht auf die Schreibung)", s))
    for art, ziel, quelle in positiv:
        if quelle in LOCALDUMPS_PFLICHT and art in ("programm", "dienst") and quelle not in gelistet:
            probleme.append(("localdumps_pflicht", "Programm mit Startpruefung ohne Zeile in der LocalDumps-Liste", f"{ziel} ({quelle})"))
    for name in LOCALDUMPS_EXTERN_PFLICHT:
        if name not in schluessel:
            probleme.append(("localdumps_pflicht", "Fremdes Programm mit Geheimnis ohne Zeile `<schluessel> extern`", name))
    return probleme


def lieferliste_pruefen(rust, plattform="windows-x64"):
    """All problems of the exclusion list and of the LocalDumps list of a platform against its positive list. Empty: green.
    Codes: liste_fehlt, ausschluss_fehlt, ausschluss_form, ausnahme_ohne_ordner, ausschluss_pflicht, ausschluss_getroffen, localdumps_fehlt, localdumps_form,
    localdumps_name, localdumps_ohne_ziel, localdumps_mehrdeutig, localdumps_doppelt, localdumps_pflicht, localdumps_extern, localdumps_verboten,
    mergemodul_fehlt, mergemodul_form, mergemodul_name."""
    kern = os.path.join(rust, "paket", plattform)
    text = fremd_lesen_datei(os.path.join(kern, "lieferumfang.txt"))
    if text is None:
        return [("liste_fehlt", "Positivliste fehlt", f"paket/{plattform}/lieferumfang.txt")]
    positiv = positiv_zeilen(text)
    probleme = []
    try:
        ref = referenz_laden(rust)
    except ImportError:
        return [("liste_fehlt", "Referenz des Vertrags fehlt", "spec/paket/referenz.py")]
    a_text = fremd_lesen_datei(os.path.join(kern, "ausschluss.txt"))
    if a_text is None:
        probleme.append(("ausschluss_fehlt", "Ausschlussliste fehlt", f"paket/{plattform}/ausschluss.txt"))
    else:
        muster, ausnahmen, p = ausschluss_fremd_lesen(ref, a_text)
        probleme += [("ausschluss_form", g, d) for _, g, d in p]
        for m in AUSSCHLUSS_PFLICHT.get(plattform, ()):
            if m not in muster:
                probleme.append(("ausschluss_pflicht", "Pflichtmuster fehlt in der Ausschlussliste", m))
        ordner = {f"{ziel}/" for _, ziel, quelle in positiv if quelle.startswith("fremd-ordner:")}
        for a in ausnahmen:
            if a not in ordner:
                probleme.append(("ausnahme_ohne_ordner", "Ausnahme der Ausschlussliste nennt keinen Ordner einer Zeile fremd-ordner:", "!" + a))
        ausnahmen = [a for a in ausnahmen if a in ordner]
        crates = {m[len("crate:"):] for m in muster if m.startswith("crate:")}
        for art, ziel, quelle in positiv:
            b = ref.QUELLE_BIN.match(quelle)
            if b and b.group(1) in crates:
                probleme.append(("ausschluss_getroffen", "Programm eines ausgeschlossenen Crates in der Positivliste", f"{ziel} ({quelle})"))
            if quelle.startswith("fremd-ordner:"):
                continue  # the files of a folder are checked by `fremd` with the exception of exactly that folder
            if ausgeschlossen(ref, muster, ausnahmen, ziel.lower()):
                probleme.append(("ausschluss_getroffen", "Ziel der Positivliste trifft die Ausschlussliste", ziel))
    if plattform == "windows-x64":
        l_text = fremd_lesen_datei(os.path.join(kern, "localdumps.txt"))
        if l_text is None:
            probleme.append(("localdumps_fehlt", "LocalDumps-Liste fehlt", f"paket/{plattform}/localdumps.txt"))
        else:
            probleme += localdumps_pruefen(l_text, positiv)
        m_text = fremd_lesen_datei(os.path.join(kern, "merge-module.txt"))
        if m_text is None:
            probleme.append(("mergemodul_fehlt", "Liste des Merge Modules fehlt", f"paket/{plattform}/merge-module.txt"))
        else:
            probleme += merge_modul_pruefen(m_text)
    return probleme


def befehl_lieferliste(a):
    probleme = lieferliste_pruefen(a.rust, a.plattform)
    if probleme:
        sys.stderr.write(f"paket.{probleme[0][0]}: {probleme[0][1]}\n")
        for code, grund, detail in probleme[:40]:
            sys.stderr.write(f"  {code}: {grund}: {detail}\n")
        if len(probleme) > 40:
            sys.stderr.write(f"  ... und {len(probleme) - 40} weitere\n")
        return 65
    print("lieferliste: gruen")
    return 0


# ---------------------------------------------------------------------------------------------------- C runtime of the Windows programs
# Contract rust/spec/paket, part B, "C-Laufzeit dynamisch mit Merge Module" (decision of the orchestrator, 01.12.2026, option B): every
# program of the Windows package binds the C runtime dynamically and imports VCRUNTIME140.dll; the MSI brings the runtime as the unchanged
# merge module Microsoft_VC143_CRT_x64.msm. A program may import only the DLLs of that merge module and DLLs of Windows itself; any other
# DLL is red. The check reads the import table and the delay import table of a PE32+ file.
CRT_PFLICHT = "vcruntime140.dll"
# the amd64 DLLs of Microsoft_VC143_CRT_x64.msm 14.44.35211 (measured from its CAB, contract: "Herkunft des Merge Modules")
CRT_MSM_DLL = frozenset((
    "concrt140.dll", "msvcp140.dll", "msvcp140_1.dll", "msvcp140_2.dll", "msvcp140_atomic_wait.dll", "msvcp140_codecvt_ids.dll",
    "vccorlib140.dll", "vcruntime140.dll", "vcruntime140_1.dll", "vcruntime140_threads.dll",
))
# DLLs of Windows itself that the programs import (measured on the msvc build with llvm-objdump -p); the universal CRT (ucrtbase.dll and
# its API sets api-ms-win-crt-*) is part of Windows 10 and later. A new DLL comes into this list with its measurement, not by pattern.
SYSTEM_DLL = frozenset((
    "advapi32.dll", "bcrypt.dll", "bcryptprimitives.dll", "combase.dll", "crypt32.dll", "iphlpapi.dll", "kernel32.dll", "kernelbase.dll",
    "ntdll.dll", "secur32.dll", "shell32.dll", "ucrtbase.dll", "userenv.dll", "ws2_32.dll",
))
API_SET = re.compile(r"^(api|ext)-ms-win-[a-z0-9-]+\.dll$")


def pe_importe(roh):
    """DLL names (lower case) of the import and delay import tables of a PE32+ file; ValueError if the file is no well-formed PE32+."""
    def u16(o):
        return struct.unpack_from("<H", roh, o)[0]

    def u32(o):
        return struct.unpack_from("<I", roh, o)[0]

    try:
        if roh[:2] != b"MZ":
            raise ValueError("kein MZ")
        pe = u32(0x3C)
        if roh[pe:pe + 4] != b"PE\0\0":
            raise ValueError("kein PE")
        n_abschnitte, opt_groesse = u16(pe + 6), u16(pe + 20)
        opt = pe + 24
        if u16(opt) != 0x20B:
            raise ValueError("kein PE32+")
        n_verz = u32(opt + 108)
        abschnitte = []
        for i in range(n_abschnitte):
            s = opt + opt_groesse + 40 * i
            abschnitte.append((u32(s + 12), max(u32(s + 8), u32(s + 16)), u32(s + 20)))

        def versatz(rva):
            for va, groesse, roh_ort in abschnitte:
                if va <= rva < va + groesse:
                    return rva - va + roh_ort
            raise ValueError(f"RVA {rva:#x} ausserhalb der Abschnitte")

        def name(rva):
            o = versatz(rva)
            e = roh.index(b"\0", o)
            return roh[o:e].decode("ascii").lower()

        namen = []
        for index, groesse, name_ort in ((1, 20, 12), (13, 32, 4)):
            if n_verz <= index:
                continue
            rva = u32(opt + 112 + 8 * index)
            if not rva:
                continue
            o = versatz(rva)
            while True:
                eintrag = roh[o:o + groesse]
                if len(eintrag) < groesse:
                    raise ValueError("Importtabelle abgeschnitten")
                if not any(eintrag):
                    break
                namen.append(name(struct.unpack_from("<I", eintrag, name_ort)[0]))
                o += groesse
        return namen
    except (struct.error, UnicodeDecodeError) as e:
        raise ValueError(str(e)) from e


def crt_pruefen(pfade):
    """Problems of the C runtime of the programs `pfade`: crt_pe_form (no readable PE32+), crt_ohne_vcruntime (VCRUNTIME140.dll is not
    imported, so the runtime is bound statically), crt_fremd_dll (a DLL neither of the merge module nor of Windows)."""
    probleme = []
    for pfad in pfade:
        try:
            with open(pfad, "rb") as f:
                namen = pe_importe(f.read())
        except (OSError, ValueError) as e:
            probleme.append(("crt_pe_form", "Programm ist keine lesbare PE32+-Datei", f"{pfad}: {e}"))
            continue
        if CRT_PFLICHT not in namen:
            probleme.append(("crt_ohne_vcruntime", "Programm importiert VCRUNTIME140.dll nicht (C-Laufzeit statisch?)", pfad))
        for n in namen:
            if n not in CRT_MSM_DLL and n not in SYSTEM_DLL and not API_SET.match(n):
                probleme.append(("crt_fremd_dll", "Programm laedt eine DLL, die weder aus dem Merge Module noch aus Windows kommt",
                                 f"{pfad}: {n}"))
    return probleme


def befehl_crt(a):
    probleme = crt_pruefen(a.datei)
    if probleme:
        sys.stderr.write(f"paket.{probleme[0][0]}: {probleme[0][1]}\n")
        for code, grund, detail in probleme[:40]:
            sys.stderr.write(f"  {code}: {grund}: {detail}\n")
        return 65
    print("crt: gruen")
    return 0


def befehl_fremd(a):
    probleme = fremd_pruefen(a.rust, a.plattform)
    if probleme:
        sys.stderr.write(f"paket.fremd_{probleme[0][0]}: {probleme[0][1]}\n")
        for code, grund, detail in probleme[:40]:
            sys.stderr.write(f"  {code}: {grund}: {detail}\n")
        if len(probleme) > 40:
            sys.stderr.write(f"  ... und {len(probleme) - 40} weitere\n")
        return 65
    print("fremd: gruen")
    return 0


def main():
    p = argparse.ArgumentParser()
    s = p.add_subparsers(dest="cmd", required=True)
    fr = s.add_parser("fremd")
    fr.add_argument("--rust", required=True)
    fr.add_argument("--plattform", default="windows-x64")
    ll = s.add_parser("lieferliste")
    ll.add_argument("--rust", required=True)
    ll.add_argument("--plattform", default="windows-x64")
    cr = s.add_parser("crt")
    cr.add_argument("datei", nargs="+")
    c = s.add_parser("crates")
    c.add_argument("--rust", required=True)
    sc = s.add_parser("statisch")
    sc.add_argument("--rust", required=True)
    v = s.add_parser("version")
    v.add_argument("--version", required=True)
    v.add_argument("--geruest", action="store_true")
    st = s.add_parser("stufen")
    st.add_argument("--rust", required=True)
    st.add_argument("--bindir", required=True)
    st.add_argument("--bindir-statisch", dest="bindir_statisch", default=None)
    st.add_argument("--stufe", required=True)
    st.add_argument("--ausgabe", required=True)
    st.add_argument("--version", required=True)
    st.add_argument("--geruest", action="store_true")
    st.add_argument("--merkmal", action="append", default=[])
    a = p.parse_args()
    if a.cmd == "version":
        print(deb_version(a.version, a.geruest))
        return 0
    if a.cmd == "fremd":
        return befehl_fremd(a)
    if a.cmd == "lieferliste":
        return befehl_lieferliste(a)
    if a.cmd == "crt":
        return befehl_crt(a)
    if a.cmd == "statisch":
        return befehl_statisch(a)
    return befehl_crates(a) if a.cmd == "crates" else befehl_stufen(a)


if __name__ == "__main__":
    sys.exit(main())
