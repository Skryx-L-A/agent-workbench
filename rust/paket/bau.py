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
           [--schritt 1|2]                    with 2 (step II) the paths of the setgid list get 2755 and stage 9b checks them
  deb-setgid --rust DIR --stufe DIR --deb FILE   step 7a: owner root, group name, gid and 2755 of each setgid file into data.tar
  deb-tor  --rust DIR --deb FILE [--schritt 1|2] step 7b, the gate after dpkg-deb: every header of data.tar; exit 65 if red
  fremd    --rust DIR [--plattform P]        check the delivered foreign files (source `fremd:`) against the licence list and the register; exit 65 if red
  vorgaben --rust DIR --stufe DIR                     A163: every file and path of the staged tree against the patterns of the export (replacement table and
                                             exclusion list of the machine); exit 65 `paket.vorgaben_fund` with file, line or +offset and kind, never
                                             the value; exit 70 `paket.vorgaben_quelle` when a source is missing (fail closed). `stufen`,
                                             `stufen-windows` and `msi` run it themselves
  lieferliste --rust DIR [--plattform P]     check the exclusion list (and for windows-x64 the LocalDumps list) against the positive list; exit 65 if red
  crt      FILE ...                          check every Windows program by the rules of its target (PROGRAMM_ZIELE of kreuzbau-crates.py, by the file
                                             name): msvc imports VCRUNTIME140.dll and only DLLs of the CRT merge module or of Windows, gnu only DLLs
                                             of Windows and the UCRT; both carry DependentLoadFlags 0x800 and DYNAMIC_BASE, NX_COMPAT, HIGH_ENTROPY_VA;
                                             exit 65 if red
  version  --version A.B.C [--geruest]       print the version of the file name: A.B.C, with --geruest A.B.C~geruest
  stufen-windows --rust DIR --bindir DIR [--bindir-gnu DIR] --stufe DIR --version A.B.C [--fremd DIR] [--geruest]
                                             Windows steps 4 to 6: stage the tree of the positive list and write manifest.json;
                                             --bindir-gnu is mandatory once a program has the target gnu; every own program and
                                             every service of DIENSTE must be staged, also with --geruest
  wxs      --rust DIR --stufe DIR --version A.B.C --aus FILE [--geruest] [--ersatzweg W]   write the source .wxs of the MSI from the staged tree
  msi      --rust DIR --stufe DIR --version A.B.C --msm-paket VSIX --ausgabe DIR --arbeit DIR [--wix EXE] [--geruest] [--ersatzweg W]
                                             step 7: check the merge module, build the MSI with WiX 5.0.2 (Windows only, else 127)
  msi-tor  --rust DIR --stufe DIR --version A.B.C --tabellen FILE [--geruest] [--ersatzweg W]   check the tables of the built MSI; exit 65 if red
           (W: reinstallmode, the default, or keiner; the gate expects REINSTALLMODE of that way)
           stage the tree, check the lists, the profiles, the bill of materials and the manifest, write the control file
"""
import argparse
import hashlib
import importlib.util
import json
import os
import re
import shutil
import stat
import struct
import subprocess
import sys

PLATTFORM = "ubuntu-26.04-x64"
# `git (>= 1:2.45)` (contract paket, "Hookordner des Ausfuhrtors"): "Lauf starten" and the hook call /usr/bin/git; without it every start
# in a repository ends with 69 `lauf.git_fassung`. The Debian package git carries the epoch 1. The rule "not 2.54" cannot stand in Depends;
# it stays in lauf.
GIT_ABHAENGIGKEIT = "git (>= 1:2.45)"
FEST = ("python3", "bubblewrap", "apparmor", "ca-certificates", "systemd", "libssl3t64", "debconf", GIT_ABHAENGIGKEIT)
# `debconf` is no part of the six dependencies of the contract (referenz.STEUER_ABHAENGIGKEITEN): the package asks one question (templates, config) and its
# scripts source the confmodule of debconf. The build adds it to the control file; test_bau.py checks that.
# `Pre-Depends: adduser` (contract part A2, "Konto und Gruppen"; OPEN 30 d): preinst calls adduser and addgroup before dpkg unpacks the files
# (the account werkbank-vorgabe of part A3 in every step, wb-halter and the role groups in step II), so adduser must be configured before.
VORAB = "adduser"
# Symbolic links of the deb (contract paket, "Hookordner des Ausfuhrtors"): <link in the tree> -> <absolute target>. The
# message `lauf.git_einrichtung` names `wb-export-tor` without a path, so the person needs it in PATH; the hook calls only the fixed path.
# A link is made only when its target is a staged file; it is no file of the manifest and has no mode of its own.
VERWEISE = (("usr/bin/wb-export-tor", "/usr/lib/werkbank/wb-export-tor"),)
# The line of preinst and postinst that names the step of the package; `stufen --schritt 2` writes SCHRITT=2 into the staged copy.
SCHRITT_ZEILE = "\nSCHRITT=1\n"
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
    (`paket.kern_einheit_nonewprivs`): the profile change of the starter to bwrap would be refused and no session would start.
    The units of the core, the bridge and the holder carry the condition on the mark of the setup (`paket.einheit_bedingung`).
    The core unit wants the decision point and starts after it (`paket.kern_einheit_stelle`). The unit of the decision point carries no option that needs
    a mount namespace (`paket.stelle_einheit_namensraum`), restarts only after a crash (`paket.stelle_einheit_neustart`) and has three conditions
    (`paket.einheit_bedingung`).
    The unit of the bridge follows a restart of the core (`paket.bruecke_einheit_neustart`). The template unit of the MCP hub carries no such option
    either (`paket.hub_einheit_nonewprivs`): under NoNewPrivileges the setgid bit of the role program would not work."""
    for rel in baum:
        if rel == ref.BRUECKE_EINHEIT:
            code = ref.kern_einheit_code({"text": lesen(os.path.join(stufe, rel)), "einheit": "bruecke"})
            if code == "einheit_bedingung":
                fehler("paket.einheit_bedingung", "Einheit hat die Bedingung auf die Marke der Einrichtung nicht", [rel])
            elif code:
                fehler("paket.bruecke_einheit_neustart", "Bruecken-Einheit folgt dem Neustart des Kerns nicht wie festgelegt", [rel])
            continue
        if rel == ref.HALTER_EINHEIT:
            if ref.kern_einheit_code({"text": lesen(os.path.join(stufe, rel)), "einheit": "halter"}):
                fehler("paket.einheit_bedingung", "Einheit hat die Bedingung auf die Marke der Einrichtung nicht", [rel])
            continue
        if rel == ref.HUB_EINHEIT:
            if ref.kern_einheit_code({"text": lesen(os.path.join(stufe, rel)), "einheit": "hub"}):
                fehler("paket.hub_einheit_nonewprivs", "Hub-Einheit setzt NoNewPrivileges oder eine Option, die es nach sich zieht", [rel])
            continue
        if rel == ref.STELLE_EINHEIT:
            code = ref.kern_einheit_code({"text": lesen(os.path.join(stufe, rel)), "einheit": "stelle"})
            if code == "stelle_einheit_namensraum":
                fehler("paket.stelle_einheit_namensraum", "Stellen-Einheit setzt eine Option, die einen Einhaengeraum braucht", [rel])
            elif code == "stelle_einheit_neustart":
                fehler("paket.stelle_einheit_neustart", "Stellen-Einheit startet nicht nur nach einem Abbruch neu wie festgelegt", [rel])
            elif code:
                fehler("paket.einheit_bedingung", "Einheit hat die Bedingung auf die Marke der Einrichtung nicht", [rel])
            continue
        if rel == ref.KERN_EINHEIT:
            code = ref.kern_einheit_code({"text": lesen(os.path.join(stufe, rel))})
            if code == "kern_einheit_stelle":
                fehler("paket.kern_einheit_stelle", "Kern-Einheit wartet nicht auf die Stelle (Wants und After fehlen)", [rel])
            elif code == "kern_einheit_neustart":
                fehler(f"paket.{code}", "Kern-Einheit startet nach einem Abbruch nicht neu wie festgelegt", [rel])
            elif code == "einheit_bedingung":
                fehler("paket.einheit_bedingung", "Einheit hat die Bedingung auf die Marke der Einrichtung nicht", [rel])
            elif code:
                fehler(f"paket.{code}", "Kern-Einheit setzt NoNewPrivileges oder eine Option, die es nach sich zieht", [rel])


def modi_setzen(stufe, arten, setgid=()):
    """Contract stage 9: set the mode of every entry of the staged tree, independent of the umask of the builder: folders 0755,
    programs and services 0755, other files 0644 (the control file, the templates and the manifest 0644, the maintainer scripts and `config` 0755).
    In step II (`--schritt 2`) every staged path of `setgid` (the setgid list) gets 2755; its group comes into the deb in step 7a."""
    for wurzel, ordner, dateien in os.walk(stufe):
        os.chmod(wurzel, 0o755)
        for name in ordner:
            os.chmod(os.path.join(wurzel, name), 0o755)
        for name in dateien:
            pfad = os.path.join(wurzel, name)
            if os.path.islink(pfad):
                continue  # a link of VERWEISE: chmod would follow it to a file of the build host
            rel = os.path.relpath(pfad, stufe)
            programm = arten.get(rel) in ("programm", "dienst") or rel in ("DEBIAN/preinst", "DEBIAN/postinst", "DEBIAN/prerm", "DEBIAN/postrm", "DEBIAN/config")
            os.chmod(pfad, 0o2755 if rel in setgid else 0o755 if programm else 0o644)


def modi_pruefen(ref, stufe, schritt=1):
    """Contract stage 9: no entry of the staged tree is writable for the group or the world (`paket.modus_schreibbar`); in step II
    also stage 9b (`paket.modus_setgid`): setgid only at the paths of the setgid list, there exactly 2755, and every path of the list
    in the tree carries it (a bit the file system dropped counts as missing)."""
    modi = {"./": format(os.lstat(stufe).st_mode & 0o7777, "04o")}
    for wurzel, ordner, dateien in os.walk(stufe):
        for name in ordner + dateien:
            pfad = os.path.join(wurzel, name)
            rel = os.path.relpath(pfad, stufe)
            if os.path.islink(pfad) and verweis_erlaubt(rel, os.readlink(pfad)):
                continue  # a link has no mode of its own (Linux shows 0777); only the links of VERWEISE pass, every other stays red
            modi[rel + "/" if os.path.isdir(pfad) and not os.path.islink(pfad) else rel] = format(os.lstat(pfad).st_mode & 0o7777, "04o")
    if ref.modus_code(modi):
        fehler("paket.modus_schreibbar", "Eintrag ist fuer Gruppe oder Welt schreibbar",
               [f"{pfad} {modus}" for pfad, modus in sorted(modi.items()) if int(modus, 8) & 0o022])
    if schritt == 2 and ref.setgid_code(modi, {p: g for p, g in ref.SETGID_LISTE.items() if p in modi}):
        fehler("paket.modus_setgid", "setgid ausserhalb der Liste",
               [f"{pfad} {modus}" for pfad, modus in sorted(modi.items()) if int(modus, 8) & 0o7000 or pfad in ref.SETGID_LISTE])


def verweis_erlaubt(rel, ziel):
    """True when `rel -> ziel` is exactly one link of VERWEISE."""
    return (rel.replace(os.sep, "/"), ziel) in VERWEISE


def verweise_setzen(stufe, baum):
    """Makes the links of VERWEISE whose target is a staged file of `baum`; returns them as `<link> -> <target>`. A link whose target is
    not staged (a skeleton build without the program) is left out: a link into nothing would only give `command not found` later.
    An entry already at the place of a link stops the build (`paket.verweis_belegt`): the link never replaces a file of the list."""
    gesetzt = []
    for rel, ziel in VERWEISE:
        if ziel.lstrip("/") not in baum:
            continue
        pfad = os.path.join(stufe, rel)
        if os.path.lexists(pfad):
            fehler("paket.verweis_belegt", "the place of a link of the package holds an entry", [rel])
        os.makedirs(os.path.dirname(pfad), exist_ok=True)
        os.symlink(ziel, pfad)
        gesetzt.append(f"{rel} -> {ziel}")
    return gesetzt


def git_abhaengigkeit_da(depends):
    """True when the field Depends names the package git exactly once, and that entry is GIT_ABHAENGIGKEIT (no alternative, no other
    version). False for a missing git, a lower bound, a git without version or a second entry."""
    eintraege = [d.strip() for d in depends.split(",")]
    git = [d for d in eintraege if re.split(r"[\s(|]", d, maxsplit=1)[0] == "git"]
    return git == [GIT_ABHAENGIGKEIT]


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
        elif quelle.startswith("eigen:"):
            pfad, sha = eigen_teile(quelle)
            if os.path.isfile(os.path.join(rust, pfad)) and sha256_datei(os.path.join(rust, pfad)) == sha:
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


FREMD_TYP = {"programm": "application", "dienst": "application"}
FREMD_TYP_SONST = "file"


def fremd_ausdruck(ausdruecke):
    """Several SPDX expressions as one: each once, in their order, joined with AND; an expression with OR stands in brackets."""
    einmal = list(dict.fromkeys(ausdruecke))
    return " AND ".join(f"({x})" if " OR " in x and len(einmal) > 1 else x for x in einmal)


def fremd_komponenten(rust, plattform, positiv):
    """The delivered foreign files of the lines `fremd:<name>:<version>:<sha256>` of `positiv` ((art, ziel, quelle) each) as components
    of the SBOM: a sorted list of (type, name, version, sha256, licence). The licence comes from the register of the platform
    (fremd-verzeichnis.txt and fremd-crates.txt): for a program the expressions of its parts and crates, for a licence text the
    expressions of the parts that name it, or of the crates whose collected text it is. Each must pass the licence list
    rust/paket/fremd-lizenzen.txt. A file without a licence, or with one the list does not allow, ends the build with exit 65 and
    paket.stueckliste_fremd_lizenz: a component never stands with an empty licence."""
    fremde = []
    for art, _, q in positiv:
        m = FREMD_QUELLE.match(q)
        if q.startswith("fremd:"):
            if not m:
                fehler("paket.stueckliste_fremd_form", "a line fremd: has the wrong form", [q])
            fremde.append((art, m.group(1), m.group(2), m.group(3)))
    if not fremde:
        return []
    kern = os.path.join(rust, "paket", plattform)
    liste, _ = fremd_liste_lesen(fremd_lesen_datei(os.path.join(rust, "paket", "fremd-lizenzen.txt")) or "")
    je_programm, je_text, sammeltext, crates = {}, {}, {}, {}
    for f in fremd_zeilen(fremd_lesen_datei(os.path.join(kern, "fremd-verzeichnis.txt")) or ""):
        if f[0] == "T" and len(f) == 7:
            je_programm.setdefault(f[1], []).append(f[4])
            for text in f[5].split(","):
                je_text.setdefault(text, []).append(f[4])
        elif f[0] == "P" and len(f) >= 3:
            for kv in f[3:]:
                if kv.startswith("crates="):
                    sammeltext[kv[len("crates="):]] = f[1]
    for f in fremd_zeilen(fremd_lesen_datei(os.path.join(kern, "fremd-crates.txt")) or ""):
        if f[0] == "C" and len(f) == 6:
            crates.setdefault(f[1], []).append(f[4])
    aus = []
    for art, n, v, sha in fremde:
        if art in FREMD_TYP:
            teile = je_programm.get(n, []) + crates.get(n, [])
        else:
            teile = je_text.get(n, []) + crates.get(sammeltext.get(n), [])
        lizenz = fremd_ausdruck(teile)
        try:
            gut = bool(lizenz) and spdx_urteil(spdx_lesen(lizenz), liste, True)[0]
        except ValueError:
            gut = False
        if not gut:
            fehler("paket.stueckliste_fremd_lizenz", "a delivered foreign file has no licence the licence list allows",
                   [f"{n} {v}: {lizenz or '-'}"])
        aus.append((FREMD_TYP.get(art, FREMD_TYP_SONST), n, v, sha, lizenz))
    return sorted(aus, key=lambda k: (k[1].encode(), k[2].encode()))


def sbom_schreiben(zeilen, version, fremde=()):
    """The SBOM: the registry libraries of `zeilen` (purl pkg:cargo) and then the delivered foreign files of `fremde`
    (fremd_komponenten; purl pkg:generic, with their sha256)."""
    komponenten = [{
        "type": "library", "name": n, "version": v, "licenses": [{"expression": l}],
        "purl": f"pkg:cargo/{n}@{v}",
    } for n, v, l, _ in zeilen] + [{
        "type": t, "name": n, "version": v, "hashes": [{"alg": "SHA-256", "content": sha}], "licenses": [{"expression": l}],
        "purl": f"pkg:generic/{n}@{v}",
    } for t, n, v, sha, l in fremde]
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


def md5sums_text(stufe):
    """The text of `DEBIAN/md5sums` (Debian policy): one line `<md5>  <path>` for every file of the staged tree, the path relative to the
    root without a leading `/`, sorted by path. Not in it: `DEBIAN/`, folders and links (VERWEISE)."""
    eintraege = []
    for wurzel, _, dateien in os.walk(stufe):
        for name in dateien:
            pfad = os.path.join(wurzel, name)
            rel = os.path.relpath(pfad, stufe).replace(os.sep, "/")
            if rel.startswith("DEBIAN/") or os.path.islink(pfad):
                continue
            with open(pfad, "rb") as f:
                eintraege.append((rel, hashlib.md5(f.read(), usedforsecurity=False).hexdigest()))
    return "".join(f"{md5}  {rel}\n" for rel, md5 in sorted(eintraege))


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
    vorgaben = vorgaben_muster_laden(ref)  # fail closed before anything is staged (A163)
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
    # fail closed: own files `eigen:` and the exceptions `!<pfad>` pass their check before anything is staged (contract paket, "Quellenform eigen:")
    if "eigen:" in liste_text or "\n!" in "\n" + ausschluss_text:
        probleme = eigen_pruefen(a.rust, PLATTFORM, positiv_zeilen(liste_text), ausschluss_text)
        if probleme:
            fehler(f"paket.{probleme[0][0]}", probleme[0][1], [f"{c}: {g}: {d}" for c, g, d in probleme])
    try:
        positiv = ref.liste_lesen(liste_text, PLATTFORM)
    except ValueError as e:
        fehler("paket.liste_form", "Positivliste hat falsche Form", [str(e)])
    try:
        ref.ausschluss_lesen(ausschluss_text)
    except ValueError as e:
        fehler("paket.ausschluss_form", "Ausschlussliste hat falsche Form", [str(e)])
    vorlage = policy_vorlage_pruefen(a.rust, PLATTFORM, positiv)
    if vorlage:
        fehler(f"paket.{vorlage[0][0]}", "the template of the policy hook of copilot breaks the contract gate, section 10",
               [f"{c}: {g}: {d}" for c, g, d in vorlage])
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
    sbom = sbom_schreiben(zeilen, a.version, fremd_komponenten(a.rust, PLATTFORM, behalten))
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
        elif q.startswith("eigen:"):
            shutil.copyfile(os.path.join(a.rust, eigen_teile(q)[0]), ziel_pfad)
            if sha256_datei(ziel_pfad) != eigen_teile(q)[1]:
                fehler("paket.eigen_sha", "sha256 der eigenen Datei weicht von der Zeile ab", [ziel])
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
    # The field Maintainer carries the neutral entry of the contract cases (steuerdatei-*.json), not a personal account: the
    # export gate for personal traces in file contents stops on an account handle outside a repository address
    control = (
        "Package: werkbank\n"
        f"Version: {deb_ver}\n"
        "Architecture: amd64\n"
        "Maintainer: werkbank-paket <paket@example.invalid>\n"
        "Section: utils\n"
        "Priority: optional\n"
        f"Installed-Size: {groesse}\n"
        f"Pre-Depends: {VORAB}\n"
        f"Depends: {abhaengig}\n"
        "Description: werkbank trial package for Ubuntu 26.04\n"
        + (BESCHREIBUNG_GERUEST if a.geruest else BESCHREIBUNG_VOLL)
    )
    code = ref.steuer_code({"text": control, "manifest_version": a.version, "geruest": a.geruest})
    if code:
        fehler(f"paket.{code}", "Steuerdatei verletzt den Vertrag", control.split("\n")[:3])
    if not git_abhaengigkeit_da(abhaengig):
        fehler("paket.steuer_abhaengigkeit", "Depends nennt git nicht genau einmal als " + GIT_ABHAENGIGKEIT, [f"Depends: {abhaengig}"])
    with open(os.path.join(debian, "control"), "w", encoding="ascii") as f:
        f.write(control)
    for skript in ("preinst", "postinst", "prerm", "postrm", "config"):
        shutil.copyfile(os.path.join(ordner, skript), os.path.join(debian, skript))
        os.chmod(os.path.join(debian, skript), 0o755)
    # Step II: preinst makes the account and the role groups, postinst checks every file of the setgid list (contract part A2). Both scripts
    # carry the line SCHRITT=1 exactly once; a script without it stops the build (exit 70), so a step II deb never runs the scripts of step I.
    for skript in ("preinst", "postinst"):
        pfad = os.path.join(debian, skript)
        text = lesen(pfad)
        if text.count(SCHRITT_ZEILE) != 1:
            fehler("bau", "the script has not exactly one line SCHRITT=1", [skript], 70)
        if a.schritt == 2:
            with open(pfad, "w", encoding="utf-8") as f:
                f.write(text.replace(SCHRITT_ZEILE, SCHRITT_ZEILE.replace("1", "2")))
    shutil.copyfile(os.path.join(ordner, "templates"), os.path.join(debian, "templates"))
    os.chmod(os.path.join(debian, "templates"), 0o644)
    # A163: nothing private in a file or a path of the finished tree (programs, text, maintainer scripts); a red tree is removed
    vorgaben_erzwingen(ref, a.stufe, vorgaben, stufe_entfernen=True)

    # The links of VERWEISE come after the manifest (they are no files of it) and before stage 9.
    verweise = verweise_setzen(a.stufe, baum)
    # DEBIAN/md5sums comes after the last change of the tree's files (the links) and before dpkg-deb; stage 9 sets its mode to 0644.
    with open(os.path.join(debian, "md5sums"), "w", encoding="utf-8") as f:
        f.write(md5sums_text(a.stufe))
    # Stage 9: the modes of the tree are fixed here, whatever the umask of the builder was; then they are checked.
    modi_setzen(a.stufe, arten, ref.SETGID_LISTE if a.schritt == 2 else ())
    modi_pruefen(ref, a.stufe, a.schritt)

    shutil.copyfile(manifest_pfad, os.path.join(a.ausgabe, f"werkbank_{deb_ver}_amd64.manifest.json"))
    with open(os.path.join(a.ausgabe, f"werkbank_{deb_ver}_amd64.stueckliste.tsv"), "w", encoding="ascii") as f:
        f.write(tsv)
    bericht = {
        "version": a.version, "deb_version": deb_ver, "geruest": a.geruest, "merkmale": merkmale, "dateien": len(baum), "bibliotheken": len(zeilen),
        "enthalten": [ziel for _, ziel, _ in behalten], "verweise": verweise,
        "fehlend": [{"ziel": ziel, "quelle": q, "grund": "source not in the tree"} for _, ziel, q in fehlend]
                   + [{"ziel": ziel, "quelle": q, "grund": "program of the unit is missing"} for _, ziel, q in einheiten_weg],
        "manifest_code": ref.manifest_code(roh) or "gueltig",
    }
    with open(os.path.join(a.ausgabe, f"werkbank_{deb_ver}_amd64.bericht.json"), "w", encoding="ascii") as f:
        json.dump(bericht, f, indent=1)
        f.write("\n")
    print(json.dumps(bericht))
    return 0


# ---- setgid files in the deb (contract rust/spec/paket, part A2, "Die setgid-Liste"; steps 7a and 7b of the build) ------------------
# `dpkg-deb --build --root-owner-group` writes `root/root` into every header of `data.tar` and drops the group of a setgid file
# (measured, L-8). Step 7a writes the header of each setgid file of the staged tree again: mode 2755, uid 0 `root`, the group of
# the setgid list and the gid `referenz.SETGID_GID_ARCHIV`; every other byte of `data.tar` stays as dpkg-deb wrote it. Without a
# setgid file step 7a leaves the deb untouched. Step 7b reads the finished deb and checks every header (`referenz.deb_setgid_code`).
AR_MAGIE = b"!<arch>\n"


class WerkzeugFehlt(Exception):
    """A compression the Python of the builder cannot read or write (exit 127)."""


def ar_lesen(roh):
    """The members of an ar archive as lists [header of 60 bytes, name, data]; ValueError if `roh` is no such archive."""
    if not roh.startswith(AR_MAGIE):
        raise ValueError("kein ar-Archiv")
    o, glieder = len(AR_MAGIE), []
    while o < len(roh):
        kopf = roh[o:o + 60]
        if len(kopf) != 60 or kopf[58:60] != b"`\n":
            raise ValueError("ar-Kopf falsch")
        try:
            groesse = int(kopf[48:58].decode("ascii").strip())
        except ValueError:
            raise ValueError("ar-Groesse falsch") from None
        daten = roh[o + 60:o + 60 + groesse]
        if len(daten) != groesse:
            raise ValueError("ar-Glied abgeschnitten")
        glieder.append([kopf, kopf[:16].decode("ascii", "replace").rstrip(" ").rstrip("/"), daten])
        o += 60 + groesse + groesse % 2
    return glieder


def ar_schreiben(glieder):
    """The ar archive of the members; only the size field of each header follows the data, the other fields stay."""
    teile = [AR_MAGIE]
    for kopf, _, daten in glieder:
        teile += [kopf[:48], str(len(daten)).encode("ascii").ljust(10), kopf[58:60], daten, b"\n" if len(daten) % 2 else b""]
    return b"".join(teile)


def zstd_modul():
    try:
        from compression import zstd  # Python 3.14 and later
        return zstd
    except ImportError:
        return None


def daten_glied(glieder):
    """The one member `data.tar[.xz|.gz|.zst]` of a deb; ValueError otherwise."""
    daten = [g for g in glieder if g[1] in ("data.tar", "data.tar.xz", "data.tar.gz", "data.tar.zst")]
    if len(daten) != 1 or len([g for g in glieder if g[1].startswith("data.tar")]) != 1:
        raise ValueError("kein eindeutiges data.tar")
    return daten[0]


def entpacken(name, daten):
    import gzip
    import lzma
    if name == "data.tar":
        return daten
    if name.endswith(".xz"):
        return lzma.decompress(daten)
    if name.endswith(".gz"):
        return gzip.decompress(daten)
    zstd = zstd_modul()
    if zstd is None:
        raise WerkzeugFehlt("python3 ohne compression.zstd")
    return zstd.decompress(daten)


def packen(name, roh):
    """The same compression as the member had, with fixed settings: the same input gives the same bytes (for zstd and xz with the
    same library version; derived)."""
    import gzip
    import lzma
    if name == "data.tar":
        return roh
    if name.endswith(".xz"):
        return lzma.compress(roh, format=lzma.FORMAT_XZ, check=lzma.CHECK_CRC64, preset=6)
    if name.endswith(".gz"):
        return gzip.compress(roh, compresslevel=9, mtime=0)
    zstd = zstd_modul()
    if zstd is None:
        raise WerkzeugFehlt("python3 ohne compression.zstd")
    # level 19 with the XXH64 check, as in the member dpkg-deb writes on the build host (measured: `zstd -19` of the same data.tar
    # gives 5508260 bytes, dpkg-deb 5508256; level 3 gives 8459022)
    return zstd.compress(roh, options={zstd.CompressionParameter.compression_level: 19, zstd.CompressionParameter.checksum_flag: 1})


def tar_pfad(name):
    """The path of a tar entry as the setgid list writes it: without `./` in front and without `/` at the end; the root is ``."""
    if name in (".", "./"):
        return ""
    return (name[2:] if name.startswith("./") else name).rstrip("/")


def tar_koepfe(roh):
    """Every entry of an uncompressed tar as (path, TarInfo, offset of its own header). A GNU long name has its header right
    before the data (offset_data - 512), after the extra header of the name."""
    import io
    import tarfile
    with tarfile.open(fileobj=io.BytesIO(roh), mode="r:") as t:
        return [(tar_pfad(m.name), m, m.offset_data - 512) for m in t.getmembers()]


def kopf_setzen(block, modus, gruppe, gid):
    """A tar header of 512 bytes with mode, uid 0, `root`, the group name and the gid set; the checksum is computed again."""
    b = bytearray(block)
    b[100:108] = b"%07o\x00" % modus
    b[108:116] = b"%07o\x00" % 0
    b[116:124] = b"%07o\x00" % gid
    b[265:297] = b"root".ljust(32, b"\x00")
    b[297:329] = gruppe.encode("ascii").ljust(32, b"\x00")
    b[148:156] = b" " * 8
    b[148:156] = b"%06o\x00 " % sum(b)
    return bytes(b)


def setgid_im_baum(ref, stufe):
    """The staged entries with setuid, setgid or sticky as {path: group}. Each must be a regular file of the setgid list with exactly
    2755, else `paket.modus_setgid` (exit 65)."""
    gefunden = {}
    for wurzel, ordner, dateien in os.walk(stufe):
        for name in ordner + dateien:
            pfad = os.path.join(wurzel, name)
            m = os.lstat(pfad).st_mode
            if m & 0o7000:
                gefunden[os.path.relpath(pfad, stufe)] = m
    falsch = [f"{rel} {m & 0o7777:04o}" for rel, m in sorted(gefunden.items())
              if rel not in ref.SETGID_LISTE or not stat.S_ISREG(m) or m & 0o7777 != 0o2755]
    if falsch:
        fehler("paket.modus_setgid", "setgid ausserhalb der Liste", falsch)
    return {rel: ref.SETGID_LISTE[rel] for rel in gefunden}


def befehl_deb_setgid(a):
    """Step 7a: write owner, group name, gid and mode of each setgid file of the staged tree into the header of `data.tar`."""
    ref = referenz_laden(a.rust)
    setgid = setgid_im_baum(ref, a.stufe)
    if not setgid:
        return 0
    with open(a.deb, "rb") as f:
        roh = f.read()
    try:
        glieder = ar_lesen(roh)
        glied = daten_glied(glieder)
        tar = bytearray(entpacken(glied[1], glied[2]))
        koepfe = tar_koepfe(bytes(tar))
    except WerkzeugFehlt as e:
        fehler("paket.deb_setgid", "Werkzeug fehlt", [str(e)], 127)
    except Exception as e:  # noqa: BLE001 - every unreadable deb is a build error
        fehler("paket.deb_setgid", "deb nicht lesbar", [f"{type(e).__name__}: {e}"], 70)
    offen = set(setgid)
    for pfad, info, o in koepfe:
        if pfad in setgid:
            if not info.isreg() or pfad not in offen:
                fehler("paket.deb_setgid", "setgid-Datei im deb keine Datei oder doppelt", [pfad], 70)
            tar[o:o + 512] = kopf_setzen(tar[o:o + 512], 0o2755, setgid[pfad], ref.SETGID_GID_ARCHIV)
            offen.discard(pfad)
    if offen:
        fehler("paket.deb_setgid", "setgid-Datei fehlt im deb", sorted(offen), 70)
    try:
        glied[2] = packen(glied[1], bytes(tar))
    except WerkzeugFehlt as e:
        fehler("paket.deb_setgid", "Werkzeug fehlt", [str(e)], 127)
    neu = a.deb + ".neu"
    with open(neu, "wb") as f:
        f.write(ar_schreiben(glieder))
    os.replace(neu, a.deb)
    for pfad in sorted(setgid):
        print(f"deb-setgid: {pfad} root:{setgid[pfad]} 2755 gid {ref.SETGID_GID_ARCHIV}")
    return 0


def deb_daten_tar(pfad):
    """The uncompressed `data.tar` of a deb. Without compression.zstd a zstd member is read with `dpkg-deb --fsys-tarfile`, if present."""
    with open(pfad, "rb") as f:
        roh = f.read()
    glied = daten_glied(ar_lesen(roh))
    if glied[1].endswith(".zst") and zstd_modul() is None:
        if not shutil.which("dpkg-deb"):
            raise WerkzeugFehlt("python3 ohne compression.zstd und kein dpkg-deb")
        return subprocess.run(["dpkg-deb", "--fsys-tarfile", pfad], capture_output=True, check=True).stdout
    return entpacken(glied[1], glied[2])


def befehl_deb_tor(a):
    """Step 7b, the gate after dpkg-deb: every header of `data.tar` in the finished deb (`referenz.deb_setgid_code`)."""
    ref = referenz_laden(a.rust)
    try:
        koepfe = tar_koepfe(deb_daten_tar(a.deb))
    except WerkzeugFehlt as e:
        fehler("paket.deb_setgid", "Werkzeug fehlt", [str(e)], 127)
    except Exception as e:  # noqa: BLE001 - a deb the gate cannot read is red
        fehler("paket.deb_setgid", "setgid oder Eigentuemer im deb falsch", [f"deb nicht lesbar: {type(e).__name__}: {e}"])
    eintraege = [{"pfad": p, "modus": format(m.mode & 0o7777, "04o"), "uid": m.uid, "gid": m.gid, "uname": m.uname, "gname": m.gname,
                  "datei": m.isreg()} for p, m, _ in koepfe]
    zeilen = [f"{e['pfad'] or './'} {e['modus']} {e['uname']}/{e['gname']} {e['uid']}/{e['gid']}" for e in eintraege
              if int(e["modus"], 8) & 0o7000 or (e["uid"], e["gid"], e["uname"], e["gname"]) != (0, 0, "root", "root")
              or (a.schritt == 2 and e["pfad"] in ref.SETGID_LISTE)]
    if ref.deb_setgid_code(eintraege, a.schritt):
        fehler("paket.deb_setgid", "setgid oder Eigentuemer im deb falsch", zeilen or ["kein Eintrag im data.tar"])
    for z in zeilen:
        print(f"deb-tor: {z}")
    print(f"deb-tor: gruen ({len(eintraege)} Eintraege, Schritt {a.schritt})")
    return 0


# ---- Delivered foreign files (source form `fremd:` of the positive list) -------------------------------------------------------
# Contract rust/spec/paket, "Gelieferte Laufzeit Bun fuer pi (Windows)", "Liste fuer gelieferte Fremddateien". The checker reads
#   rust/paket/<platform>/lieferumfang.txt            the lines with the source `fremd:<name>:<version>:<sha256>` and the lines with the
#                                                     source `fremd-ordner:<name>:<version>:<sha256 of the folder list>`
#   rust/paket/<platform>/fremd-ordner-<name>.txt     the folder list: one line `<sha256>  <path>` for every file of the folder
#   rust/paket/<platform>/ausschluss.txt              the exclusion list (read only when a folder line exists)
#   rust/paket/fremd-lizenzen.txt                     the licence list (separate from rust/deny.toml)
#   rust/paket/<platform>/fremd-verzeichnis.txt       records P (program) and T (part) of each delivered program
#   rust/paket/<platform>/fremd-crates.txt            records C (Rust crates linked into the program) and N (a crate of C that ships no
#                                                     licence file; its text comes from the supplement `crates-nachtrag=` of record P)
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
    of the form `*.<ending>` for the paths below that folder and nothing else. A line `!<path>  # <reason>` lifts them for exactly that one
    file (an own file of a line `eigen:`; contract, "Quellenform eigen:"). All other lines are read by the reference of the contract.
    The exceptions come back as `<folder>/` and `<path>`."""
    rest, ausnahmen, probleme = [], [], []
    for z in text.split("\n"):
        if z.startswith("!"):
            m, _, grund = z.partition("  # ")
            if m != m.strip() or " " in m or len(grund.strip()) < ref.GRUND_MIN or not (ref.MUSTER_ORDNER.match(m[1:]) or ref.PFAD.match(m[1:])):
                probleme.append(("ausschluss_form", "Ausnahme der Ausschlussliste hat falsche Form (`!<ordner>/` oder `!<pfad>`, dann `  # <grund>`)", z))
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
    """True if a path (lower case) is excluded; an exception folder lifts only the ending patterns `*.<ending>` below it, an exception file
    only for exactly that path."""
    unter = any(pfad.startswith(a) if a.endswith("/") else pfad == a for a in ausnahmen)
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
    ausnahmen = [a for a in ausnahmen if a.endswith("/")]  # the file exceptions belong to the lines `eigen:` (bau.py lieferliste)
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


# Crates without a licence file in their archive (contract rust/spec/paket, OPEN 34, legal question Bun 3; decision of the operator,
# 03.12.2026): a record `N | <program> | <crate> | <version>` of fremd-crates.txt marks such a crate. The record P of the program names
# with `crates-nachtrag=<target>` a line of kind lizenz with the source `datei:<path>`; that file holds one section per marked crate:
#   === <crate> <version> ===
#   Licence chosen: <SPDX id>          a leaf of the expression of the crate's record C, allowed by the licence list
#   ... the standard text rust/paket/spdx/<id>.txt, its placeholder line replaced by the copyright lines of the crate (or, for a text
#       without placeholder, the copyright lines before it); at least one line starting with "Copyright" ...
# Every defect is crate_text_fehlt (red).
CRATE_NACHTRAG_ABSCHNITT = re.compile(r"^=== (\S+) (\S+) ===$", re.M)
CRATE_NACHTRAG_WAHL = re.compile(r"^Licence chosen: (\S+)$", re.M)
SPDX_PLATZHALTER = "Copyright (c) <year> <copyright holders>"


def crate_nachtrag_abschnitte(text):
    """Text of the supplement -> {(crate, version): section text}."""
    treffer = list(CRATE_NACHTRAG_ABSCHNITT.finditer(text))
    return {(m.group(1), m.group(2)): text[m.end():(treffer[i + 1].start() if i + 1 < len(treffer) else len(text))]
            for i, m in enumerate(treffer)}


def crate_nachtrag_text_gut(abschnitt, standard):
    """True if the section holds the standard text with the copyright lines of the crate (see above)."""
    zeilen = abschnitt.replace("\r\n", "\n")
    standard = standard.replace("\r\n", "\n").rstrip("\n")
    if SPDX_PLATZHALTER in standard:
        vor, _, nach = standard.partition(SPDX_PLATZHALTER)
        i = zeilen.find(vor)
        j = zeilen.find(nach.strip("\n"), i + len(vor)) if i >= 0 else -1
        if i < 0 or j < 0:
            return False
        mitte = zeilen[i + len(vor):j]
        return any(z.startswith("Copyright") for z in mitte.split("\n"))
    i = zeilen.find(standard)
    return i >= 0 and any(z.startswith("Copyright") for z in zeilen[:i].split("\n"))


def crate_nachtrag_pruefen(rust, n, felder, ziele, ohne_datei, namen_c, liste):
    """Problems of the crates of program `n` that ship no licence file (records N); empty without such records."""
    if not ohne_datei:
        return []
    probleme = []
    ziel = felder.get("crates-nachtrag")
    quelle = ziele.get(ziel, "") if ziel else ""
    if not ziel or not ziel.startswith(FREMD_WURZEL) or not quelle.startswith("datei:"):
        return [("crate_text_fehlt", f"Crates ohne Lizenzdatei, aber kein crates-nachtrag=<Ziel unter {FREMD_WURZEL} mit Quelle datei:> im Verzeichnis",
                 f"{n}: {ziel}")]
    text = fremd_lesen_datei(os.path.join(rust, quelle[len("datei:"):]))
    if text is None:
        return [("crate_text_fehlt", "Datei der Lizenztexte der Crates ohne Lizenzdatei fehlt", f"{n}: {quelle}")]
    abschnitte = crate_nachtrag_abschnitte(text)
    ausdruecke = {(c[2], c[3]): c[4] for c in namen_c}
    for _, _, crate, fassung in ohne_datei:
        wo = f"{n}: crate {crate} {fassung}"
        if (crate, fassung) not in ausdruecke:
            probleme.append(("crate_text_fehlt", "Record N ohne Record C derselben Crate und Fassung", wo))
            continue
        abschnitt = abschnitte.get((crate, fassung))
        if abschnitt is None:
            probleme.append(("crate_text_fehlt", "Crate ohne Lizenzdatei hat keinen Abschnitt mit Lizenztext und Copyright-Vermerk", wo))
            continue
        m = CRATE_NACHTRAG_WAHL.search(abschnitt)
        try:
            baum = spdx_lesen(ausdruecke[(crate, fassung)])
        except ValueError:
            continue  # the record C itself is red (lizenz_ausdruck)
        if not spdx_urteil(baum, liste, True, True)[0]:
            continue  # the licence of the crate itself is red (lizenz_*), the choice cannot be allowed either
        if not m or m.group(1) not in spdx_blaetter(baum) or not spdx_urteil(("atom", m.group(1)), liste, True, True)[0]:
            probleme.append(("crate_text_fehlt", "Gewaehlte Lizenz fehlt, ist kein Glied des Ausdrucks der Crate oder nicht erlaubt", wo))
            continue
        standard = fremd_lesen_datei(os.path.join(rust, "paket", "spdx", f"{m.group(1)}.txt"))
        if standard is None:
            probleme.append(("crate_text_fehlt", "Standardtext der gewaehlten Lizenz fehlt unter paket/spdx/", f"{wo}: {m.group(1)}"))
        elif not crate_nachtrag_text_gut(abschnitt, standard):
            probleme.append(("crate_text_fehlt", "Abschnitt enthaelt nicht den Standardtext mit Copyright-Vermerk", f"{wo}: {m.group(1)}"))
    return probleme


def fremd_pruefen(rust, plattform="windows-x64"):
    """All problems of the delivered foreign files of a platform: a list of (code, reason, detail). Empty: green.
    Codes: liste_fehlt, liste_form, form, name_doppelt, ohne_verzeichnis, verzeichnis_leer, verzeichnis_ohne_programm, lizenz_ausdruck,
    lizenz_verboten, lizenz_offen, lizenz_unbekannt, schwach_bedingung, text_fehlt, text_unbenutzt, crates_doppelt, quelle_form, quelle_fehlt,
    quelle_sha, ordner_liste_fehlt, ordner_sha, ordner_form, ordner_doppelt, ordner_leer, ordner_ausgeschlossen, ordner_kollision,
    ausschluss_form, ausnahme_ohne_ordner, crate_text_fehlt."""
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
    ohne_datei = []
    for f in fremd_zeilen(texte["crates"] or ""):
        if f[0] == "C" and len(f) == 6 and FREMD_SHA.match(f[5]):
            crates.append(f)
        elif f[0] == "N" and len(f) == 4 and all(f[1:]):
            ohne_datei.append(f)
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
        probleme += crate_nachtrag_pruefen(rust, n, felder, ziele, [o for o in ohne_datei if o[1] == n], namen_c, liste)
        if felder.get("hinweis") in ziele:
            gebraucht.update(nm for nm, zl in fremd_texte.items() if zl == felder["hinweis"])
    for c in crates + ohne_datei:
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
# bin:stelle:werkbank-stelle: contract stelle, section 16.2 ("Speicherabbild", W15; the stelle holds the key h1).
LOCALDUMPS_PFLICHT = ("bin:anmelden:werkbank-anmelden", "bin:halter:werkbank-halter", "bin:modellweg:modellweg", "bin:dienst:wb-dienst",
                      "bin:bruecke:wb-bruecke", "bin:stelle:werkbank-stelle")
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


# Own files of the project that the package ships unchanged although an ending pattern of the exclusion list hits them (contract
# rust/spec/gate, E2; contract rust/spec/paket, "Quellenform eigen:"): only the shells listed here, today those of pi and opencode around
# wb-gate and the recall shells around such-mcp (contract rust/spec/brain-hooks, section 4.7). A new shell adds one line to the set of
# each platform; no existing line changes and no check counts the entries. Source form
# `eigen:<path in the work tree below rust/>:<sha256>`; the exclusion list names each target with `!<target>  # <reason>`. No other target may
# carry this form: E2 allows no JavaScript file through this exception that is not listed here.
QUELLE_EIGEN = re.compile(r"^eigen:([A-Za-z0-9._-]+(?:/[A-Za-z0-9._-]+)*):([0-9a-f]{64})$")
EIGEN_ZIELE = {
    "windows-x64": frozenset({
        "lib/brain/opencode/wb-recall.js",
        "lib/brain/pi/wb-recall.js",
        "lib/gate/opencode/wb-gate.js",
        "lib/gate/pi/wb-gate.js",
        # the preloader of pi: the bunfig.toml of the start names it in preload (crate lauf, ablauf_win/uebergabe.rs)
        "lib/gate/pi/wb-gate-vorlader.cjs",
    }),
    "ubuntu-26.04-x64": frozenset({
        "usr/lib/werkbank/brain/opencode/wb-recall.js",
        "usr/lib/werkbank/brain/pi/wb-recall.js",
        "usr/lib/werkbank/gate/opencode/wb-gate.js",
        "usr/lib/werkbank/gate/pi/wb-gate.js",
        # the preloader of the pre-run of pi (`--require <path>`, crate einschluss, profil.rs)
        "usr/lib/werkbank/gate/pi/wb-gate-vorlader.cjs",
    }),
}


def eigen_teile(quelle):
    """`eigen:<path>:<sha256>` -> (path, sha256)."""
    pfad, _, sha = quelle[len("eigen:"):].rpartition(":")
    return pfad, sha


def eigen_pruefen(rust, plattform, positiv, ausschluss_text):
    """Problems of the lines `eigen:` of a positive list: (code, reason, detail). Codes: eigen_form (the source has the wrong form or a
    segment `.` or `..`, or the kind is not daten), eigen_ziel (the target is none of EIGEN_ZIELE of the platform), eigen_fehlt (the file
    is missing in the work tree), eigen_sha (its sha256 differs from the line). With `ausschluss_text`, also the file exceptions `!<path>`:
    ausschluss_form and ausnahme_ohne_eigen (an exception names no target of a line `eigen:`)."""
    probleme = []
    eigene = set()
    for art, ziel, quelle in positiv:
        if not quelle.startswith("eigen:"):
            continue
        m = QUELLE_EIGEN.match(quelle)
        if not m or art != "daten" or any(s in (".", "..") for s in m.group(1).split("/")):
            probleme.append(("eigen_form", "Quelle eigen: hat falsche Form (`daten <ziel> eigen:<pfad>:<sha256>`)", f"{ziel} ({quelle})"))
            continue
        eigene.add(ziel)
        if ziel not in EIGEN_ZIELE.get(plattform, ()):
            probleme.append(("eigen_ziel", "Ziel einer Zeile eigen: ist keine der gelisteten Huellen (Vertrag gate, E2)", ziel))
        pfad = os.path.join(rust, m.group(1))
        if not os.path.isfile(pfad):
            probleme.append(("eigen_fehlt", "Datei einer Zeile eigen: fehlt im Arbeitsbaum", m.group(1)))
        elif sha256_datei(pfad) != m.group(2):
            probleme.append(("eigen_sha", "sha256 der eigenen Datei weicht von der Zeile ab", m.group(1)))
    if ausschluss_text is not None:
        try:
            ref = referenz_laden(rust)
        except ImportError:
            return probleme + [("liste_fehlt", "Referenz des Vertrags fehlt", "spec/paket/referenz.py")]
        _, ausnahmen, p = ausschluss_fremd_lesen(ref, ausschluss_text)
        probleme += p
        for a in ausnahmen:
            if not a.endswith("/") and a not in eigene:
                probleme.append(("ausnahme_ohne_eigen", "Ausnahme der Ausschlussliste nennt kein Ziel einer Zeile eigen:", "!" + a))
    return probleme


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
    Codes: liste_fehlt, attrappe_im_lieferumfang, ausschluss_fehlt, ausschluss_form, ausnahme_ohne_ordner, ausnahme_ohne_eigen, ausschluss_pflicht,
    ausschluss_getroffen, eigen_form, eigen_ziel, eigen_fehlt, eigen_sha, localdumps_fehlt, localdumps_form,
    localdumps_name, localdumps_ohne_ziel, localdumps_mehrdeutig, localdumps_doppelt, localdumps_pflicht, localdumps_extern, localdumps_verboten,
    mergemodul_fehlt, mergemodul_form, mergemodul_name, drittkomponenten_fehlt, drittkomponenten_eintrag; for every platform
    vorlage_programm, vorlage_fehlt, vorlage_form (the template of the policy hook of copilot)."""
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
    for art, ziel, quelle in positiv:
        b = ref.QUELLE_BIN.match(quelle)
        if b and ATTRAPPE_PROGRAMM in (b.group(1), b.group(2)):
            probleme.append(("attrappe_im_lieferumfang", "Positivliste nennt das Programm der Attrappe", f"{ziel} ({quelle})"))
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
        eigene = {ziel for _, ziel, quelle in positiv if quelle.startswith("eigen:")}
        for a in ausnahmen:
            if a.endswith("/") and a not in ordner:
                probleme.append(("ausnahme_ohne_ordner", "Ausnahme der Ausschlussliste nennt keinen Ordner einer Zeile fremd-ordner:", "!" + a))
            elif not a.endswith("/") and a not in eigene:
                probleme.append(("ausnahme_ohne_eigen", "Ausnahme der Ausschlussliste nennt kein Ziel einer Zeile eigen:", "!" + a))
        ausnahmen = [a for a in ausnahmen if a in ordner or a in eigene]
        crates = {m[len("crate:"):] for m in muster if m.startswith("crate:")}
        for art, ziel, quelle in positiv:
            b = ref.QUELLE_BIN.match(quelle)
            if b and b.group(1) in crates:
                probleme.append(("ausschluss_getroffen", "Programm eines ausgeschlossenen Crates in der Positivliste", f"{ziel} ({quelle})"))
            if quelle.startswith("fremd-ordner:"):
                continue  # the files of a folder are checked by `fremd` with the exception of exactly that folder
            if ausgeschlossen(ref, muster, ausnahmen, ziel.lower()):
                probleme.append(("ausschluss_getroffen", "Ziel der Positivliste trifft die Ausschlussliste", ziel))
    probleme += eigen_pruefen(rust, plattform, positiv, None)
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
            probleme += drittkomponenten_pruefen(rust, positiv)
    return probleme + policy_vorlage_pruefen(rust, plattform, positiv) + laufvorlage_pruefen(rust, plattform, positiv)


# The list of third-party components (contract rust/spec/paket, OPEN 34, legal question Microsoft 1; decision of the operator, 03.12.2026):
# while the MSI brings the merge module, the positive list holds the line `lizenz lizenzen/drittkomponenten.txt datei:<path>`, and the
# file holds the entry `=== Microsoft Visual C++ Runtime ===` whose text names the merge module, the licence terms of Microsoft and the two
# conditions (no reverse engineering, no distribution outside the program). Codes: drittkomponenten_fehlt, drittkomponenten_eintrag.
DRITT_ZIEL = "lizenzen/drittkomponenten.txt"
DRITT_EINTRAG = "Microsoft Visual C++ Runtime"
DRITT_PFLICHT = (MERGE_MODUL_NAME, "https://visualstudio.microsoft.com/license-terms/vs2022-ga-community/",
                 "nicht zurueckentwickelt", "nur als Teil von Werkbank weitergegeben")


def drittkomponenten_pruefen(rust, positiv):
    """Problems of the list of third-party components against the positive list (see above); empty: green."""
    zeilen = [(art, quelle) for art, ziel, quelle in positiv if ziel == DRITT_ZIEL]
    if len(zeilen) != 1 or zeilen[0][0] != "lizenz" or not zeilen[0][1].startswith("datei:"):
        return [("drittkomponenten_fehlt", f"Positivliste hat nicht genau eine Zeile `lizenz {DRITT_ZIEL} datei:<pfad>`", f"{len(zeilen)} Zeilen")]
    pfad = zeilen[0][1][len("datei:"):]
    text = fremd_lesen_datei(os.path.join(rust, pfad))
    if text is None:
        return [("drittkomponenten_fehlt", "Datei der Drittkomponenten fehlt", pfad)]
    abschnitte = re.split(r"(?m)^=== (.+) ===$", text)
    eintraege = {abschnitte[i].strip(): abschnitte[i + 1] for i in range(1, len(abschnitte) - 1, 2)}
    if DRITT_EINTRAG not in eintraege:
        return [("drittkomponenten_eintrag", f"Datei der Drittkomponenten hat keinen Eintrag `=== {DRITT_EINTRAG} ===`", pfad)]
    eintrag = " ".join(eintraege[DRITT_EINTRAG].split())
    return [("drittkomponenten_eintrag", "Eintrag der Microsoft Visual C++ Runtime nennt eine Pflichtangabe nicht", s)
            for s in DRITT_PFLICHT if s not in eintrag]


# The template of the policy hook of copilot (contract rust/spec/gate, section 10; A67, option "Policy-Hook-Vorlage", default "not
# installed"): delivered as `daten`, never in a policy folder. When the positive list delivers the program wb-gate or the template, it holds
# exactly one line of each, and the template is valid JSON with exactly the keys `version` (1) and `hooks`, exactly the three events of the
# contract, each with one entry of type `command` whose `exec` is the path of the program from the positive list below the root of the
# installation, whose `args` are those of the event and whose `timeoutSec` is 30; under Linux it also carries exactly the block `env` of
# VORLAGE_ENV. Codes: vorlage_programm, vorlage_fehlt, vorlage_form.
VORLAGE = {
    "ubuntu-26.04-x64": ("usr/share/werkbank/vorlage/copilot-policy-wb-gate.json", "/"),
    "windows-x64": ("vorlage/copilot-policy-wb-gate.json", "C:\\Program Files\\agent-workbench\\"),
}
VORLAGE_PROGRAMM = "bin:gate:wb-gate"
# The own block `env` of each hook (Linux only; decision of the orchestrator, 10.12.2026): it applies before `env` of the settings of the
# agent, so neither a shell start file nor a search path nor a library of the dynamic loader of the agent reaches the program of the hook.
# None: the entry has no block `env` (Windows; copilot has no start form there yet).
VORLAGE_ENV = {
    "ubuntu-26.04-x64": {"BASH_ENV": "", "ENV": "", "PATH": "/usr/bin:/bin", "LD_PRELOAD": "", "LD_LIBRARY_PATH": "", "LD_AUDIT": ""},
    "windows-x64": None,
}
VORLAGE_EREIGNISSE = (("sessionStart", "start"), ("preToolUse", "vor"), ("postToolUse", "nach"))
VORLAGE_FRIST = 30


def vorlage_json(text):
    """The template as JSON; ValueError on invalid JSON or on a key twice in one object."""
    def paare(liste):
        schluessel = [k for k, _ in liste]
        if len(set(schluessel)) != len(schluessel):
            raise ValueError("key twice in one object")
        return dict(liste)
    return json.loads(text, object_pairs_hook=paare)


def policy_vorlage_pruefen(rust, plattform, positiv):
    """Problems of the template of the policy hook of copilot against the positive list `positiv` (see above); empty: green."""
    if plattform not in VORLAGE:
        return []
    ziel, wurzel = VORLAGE[plattform]
    programme = [(art, z) for art, z, quelle in positiv if quelle == VORLAGE_PROGRAMM]
    zeilen = [(art, quelle) for art, z, quelle in positiv if z == ziel]
    if not programme and not zeilen:
        return []
    if len(programme) != 1 or programme[0][0] != "programm":
        return [("vorlage_programm", f"Positivliste hat nicht genau eine Zeile `programm <ziel> {VORLAGE_PROGRAMM}`", f"{len(programme)} Zeilen")]
    if len(zeilen) != 1 or zeilen[0][0] != "daten" or not zeilen[0][1].startswith("datei:"):
        return [("vorlage_fehlt", f"Positivliste hat nicht genau eine Zeile `daten {ziel} datei:<pfad>`", f"{len(zeilen)} Zeilen")]
    pfad = zeilen[0][1][len("datei:"):]
    text = fremd_lesen_datei(os.path.join(rust, pfad))
    if text is None:
        return [("vorlage_fehlt", "Datei der Vorlage fehlt", pfad)]
    try:
        vorlage = vorlage_json(text)
    except ValueError as e:
        return [("vorlage_form", "Vorlage ist kein gueltiges JSON", f"{pfad}: {e}")]
    programm = wurzel + (programme[0][1].replace("/", "\\") if plattform == "windows-x64" else programme[0][1])
    if not isinstance(vorlage, dict) or sorted(vorlage) != ["hooks", "version"]:
        return [("vorlage_form", "Vorlage hat nicht genau die Schluessel `version` und `hooks`", pfad)]
    probleme = []
    if type(vorlage["version"]) is not int or vorlage["version"] != 1:
        probleme.append(("vorlage_form", "`version` ist nicht 1", pfad))
    hooks = vorlage["hooks"]
    if not isinstance(hooks, dict) or sorted(hooks) != sorted(e for e, _ in VORLAGE_EREIGNISSE):
        return probleme + [("vorlage_form", "`hooks` nennt nicht genau die drei Ereignisse des Vertrags", pfad)]
    for ereignis, wort in VORLAGE_EREIGNISSE:
        eintraege = hooks[ereignis]
        soll = {"type": "command", "exec": programm, "args": ["pruefe", "--format", "copilot", "--ereignis", wort], "timeoutSec": VORLAGE_FRIST}
        if VORLAGE_ENV[plattform] is not None:
            soll["env"] = VORLAGE_ENV[plattform]
        if not isinstance(eintraege, list) or len(eintraege) != 1:
            probleme.append(("vorlage_form", "Ereignis hat nicht genau einen Eintrag", ereignis))
            continue
        e = eintraege[0]
        if not isinstance(e, dict) or sorted(e) != sorted(soll):
            probleme.append(("vorlage_form", f"Eintrag hat nicht genau die Schluessel {', '.join(soll)}", ereignis))
            continue
        for k in soll:
            if e[k] != soll[k] or type(e[k]) is not type(soll[k]) or (k == "env" and any(type(w) is not str for w in e[k].values())):
                probleme.append(("vorlage_form", f"`{k}` weicht vom Vertrag ab", f"{ereignis}: soll {json.dumps(soll[k])}"))
    return probleme


# The templates of the run files of a person under Windows (contract rust/spec/paket, section "Laufordner einer Person", step 6; OPEN 40;
# decision of the orchestrator, 11.12.2026): `wb laufordner anlegen` reads them below the product folder. The positive list holds exactly one
# line `daten <target> datei:<path>` for each, once it names one of them (a list without both is not checked, like the template of the
# policy hook; a missing source file is `paket.quelle_fehlt` of the build). The template of lauf.json is a JSON object without a key twice, with `fassung` 1 and
# `ca_zulassung` "offen" (the template never allows the CA), without `programme.weiter` (the package delivers no forwarder), without
# `harness` and `programmordner` (they come from admin\harness.json, so the template stays equal to the manifest), and every
# text that starts with `@installation@\` names a target of the positive list or a folder above one, so no template points to a missing
# file. The template of vorgabe.json is a JSON object without a key twice. Codes: laufvorlage_fehlt, laufvorlage_form, laufvorlage_ziel.
LAUFVORLAGEN = {"windows-x64": ("vorlage/lauf/lauf.json", "vorlage/lauf/vorgabe.json")}
LAUFVORLAGE_WURZEL = "@installation@\\"


def laufvorlage_pruefen(rust, plattform, positiv):
    """Problems of the templates of the run files against the positive list `positiv` (see above); empty: green."""
    if plattform not in LAUFVORLAGEN:
        return []
    # like the template of the policy hook: a list that names none of the templates is not checked (the synthetic lists of the other
    # checks); one template without the other is red, and the real list must name both (test LaufVorlage)
    if not any(z in LAUFVORLAGEN[plattform] for _, z, _ in positiv):
        return []
    probleme, texte = [], {}
    for ziel in LAUFVORLAGEN[plattform]:
        zeilen = [(art, quelle) for art, z, quelle in positiv if z == ziel]
        if len(zeilen) != 1 or zeilen[0][0] != "daten" or not zeilen[0][1].startswith("datei:"):
            probleme.append(("laufvorlage_fehlt", f"Positivliste hat nicht genau eine Zeile `daten {ziel} datei:<pfad>`", f"{len(zeilen)} Zeilen"))
            continue
        pfad = zeilen[0][1][len("datei:"):]
        text = fremd_lesen_datei(os.path.join(rust, pfad))
        if text is None:
            continue  # a missing source is `paket.quelle_fehlt` of the build (every `datei:` line); not reported twice
        try:
            texte[ziel] = (pfad, vorlage_json(text))
        except ValueError as e:
            probleme.append(("laufvorlage_form", "Vorlage ist kein gueltiges JSON", f"{pfad}: {e}"))
    for ziel, (pfad, wert) in texte.items():
        if not isinstance(wert, dict):
            probleme.append(("laufvorlage_form", "Vorlage ist kein Objekt", pfad))
    lauf = texte.get(LAUFVORLAGEN[plattform][0])
    if lauf is None or not isinstance(lauf[1], dict):
        return probleme
    pfad, wert = lauf
    if type(wert.get("fassung")) is not int or wert.get("fassung") != 1:
        probleme.append(("laufvorlage_form", "`fassung` ist nicht 1", pfad))
    if wert.get("ca_zulassung") != "offen":
        probleme.append(("laufvorlage_form", "`ca_zulassung` ist nicht \"offen\"", pfad))
    if not isinstance(wert.get("programme"), dict) or "weiter" in wert["programme"]:
        probleme.append(("laufvorlage_form", "`programme` fehlt oder nennt `weiter`", pfad))
    for schluessel in ("harness", "programmordner"):
        if schluessel in wert:
            probleme.append(("laufvorlage_form", f"Vorlage nennt `{schluessel}` (kommt aus admin\\harness.json)", pfad))
    ziele = {z.lower() for _, z, _ in positiv}
    ordner = {"/".join(z.split("/")[:i]) for z in ziele for i in range(1, z.count("/") + 1)}

    def texte_von(x):
        if isinstance(x, str):
            yield x
        elif isinstance(x, list):
            for y in x:
                yield from texte_von(y)
        elif isinstance(x, dict):
            for y in x.values():
                yield from texte_von(y)
    for t in texte_von(wert):
        if t.startswith(LAUFVORLAGE_WURZEL):
            rest = t[len(LAUFVORLAGE_WURZEL):].replace("\\", "/").lower()
            if rest not in ziele and rest not in ordner:
                probleme.append(("laufvorlage_ziel", "Vorlage nennt einen Pfad, den die Positivliste nicht liefert", t))
    return probleme


# The list of the foreign runtimes of the package (contract paket, "Fremdlaufzeiten (A193)"): rust/paket/laufzeiten.txt, one line
# `L | name | platform | kind | version | sha256 | licence | origin | update way` per runtime and platform.
LAUFZEITEN_PLATTFORMEN = ("windows-x64", "ubuntu-26.04-x64")
LAUFZEITEN_ARTEN = ("geliefert", "vorausgesetzt")
# the word of a field that the package does not fix; allowed only for these names and only for the kind `vorausgesetzt` (decision of
# the orchestrator, 15.12.2026, variant a: a fixed sum would let every update of the company, of the vendor or of the distribution block
# the start, against PG-2 and PG-3). The version of `node` is never free: it is the minimum version of its line.
LAUFZEITEN_FREI = ("node", "node-copilot", "python3")
LAUFZEITEN_FREIES_WORT = "nicht-festgelegt"
LAUFZEITEN_FASSUNG_FREI = ("node-copilot", "python3")
# a name that stands in the positive list as `programm ... fremd:<name>:` and needs no line of the list (ripgrep is a search program, no
# runtime; its licences and sum are kept by `bau.py fremd`)
LAUFZEITEN_AUSNAHME = ("ripgrep",)
# the runtimes that must have a line: (name, platform); `node` needs one line per line of node-mindest.txt, checked as laufzeit_node
LAUFZEITEN_PFLICHT = (("bun", "windows-x64"), ("node-copilot", "windows-x64"), ("node-copilot", "ubuntu-26.04-x64"),
                      ("opencode", "windows-x64"), ("opencode", "ubuntu-26.04-x64"), ("python3", "ubuntu-26.04-x64"))
LAUFZEITEN_ART_JE_NAME = {"bun": "geliefert"}
LAUFZEITEN_HEX = re.compile(r"[0-9a-f]{64}")
LAUFZEITEN_NODE_FASSUNG = re.compile(r"(\d+)\.\d+\.\d+")
OPENCODE_KONSTANTEN = {"ubuntu-26.04-x64": "OPENCODE_SHA256", "windows-x64": "OPENCODE_WINDOWS_SHA256"}


def laufzeiten_lesen(text, roh_falsch=False):
    """The text of laufzeiten.txt -> ([(name, platform, kind, version, sha256, licence, origin, way)], problems). Problems are
    (code, reason, detail) with the code `laufzeit_form`. `roh_falsch`: the bytes of the file hold a CR or a byte outside ASCII."""
    zeilen, probleme, gesehen = [], [], set()
    if roh_falsch:
        probleme.append(("laufzeit_form", "Datei hat ein CR oder ein Zeichen ausserhalb von ASCII", ""))
    for z in text.split("\n"):
        if not z.strip() or z.lstrip().startswith("#"):
            continue
        felder = [f.strip() for f in z.split("|")]
        if len(felder) != 9 or felder[0] != "L" or "" in felder:
            probleme.append(("laufzeit_form", "Zeile hat nicht neun Felder mit L vorn oder ein Feld ist leer", z))
            continue
        _, name, plattform, art, fassung, sha, lizenz, herkunft, weg = felder
        if plattform not in LAUFZEITEN_PLATTFORMEN:
            probleme.append(("laufzeit_form", "unbekannte Plattform", z))
            continue
        if art not in LAUFZEITEN_ARTEN or LAUFZEITEN_ART_JE_NAME.get(name, art) != art:
            probleme.append(("laufzeit_form", "unbekannte Art oder Art passt nicht zum Namen", z))
            continue
        if not re.fullmatch(r"[a-z0-9][a-z0-9-]*", name):
            probleme.append(("laufzeit_form", "Name hat falsche Form", z))
            continue
        if sha == LAUFZEITEN_FREIES_WORT:
            if name not in LAUFZEITEN_FREI or art != "vorausgesetzt":
                probleme.append(("laufzeit_form", f"das Wort {LAUFZEITEN_FREIES_WORT} steht nur bei node, node-copilot und python3 mit der Art vorausgesetzt", z))
                continue
        elif not LAUFZEITEN_HEX.fullmatch(sha):
            probleme.append(("laufzeit_form", "sha256 hat nicht 64 kleine Hexziffern", z))
            continue
        if fassung == LAUFZEITEN_FREIES_WORT and name not in LAUFZEITEN_FASSUNG_FREI:
            probleme.append(("laufzeit_form", f"das Wort {LAUFZEITEN_FREIES_WORT} steht als Fassung nur bei node-copilot und python3", z))
            continue
        schluessel = (name, plattform, fassung if name == "node" else "")
        if schluessel in gesehen:
            probleme.append(("laufzeit_form", "Zeile doppelt (Name und Plattform, bei node auch die Fassung)", z))
            continue
        gesehen.add(schluessel)
        zeilen.append((name, plattform, art, fassung, sha, lizenz, herkunft, weg))
    return zeilen, probleme


def laufzeiten_pruefen(rust):
    """The list of the foreign runtimes against the places that name the same facts. Empty: green.
    Codes: laufzeit_fehlt (file or mandatory line missing), laufzeit_form (form of a line), laufzeit_bun (version or sha256 of bun differ
    from the line `fremd:bun:` of the positive list of the Windows package), laufzeit_opencode (sha256 differs from the constant in
    crates/lauf/src/gate.rs, or a constant is not there exactly once), laufzeit_node (the lines and versions differ from
    node-mindest.txt), laufzeit_unbekannt (a `programm` line with a `fremd:` source has no runtime line and is no exception)."""
    pfad = os.path.join(rust, "paket", "laufzeiten.txt")
    if not os.path.isfile(pfad):
        return [("laufzeit_fehlt", "Liste der Fremdlaufzeiten fehlt", "paket/laufzeiten.txt")]
    # as bytes: reading as text would turn a CR into a line end and hide it
    with open(pfad, "rb") as f:
        roh = f.read()
    zeilen, probleme = laufzeiten_lesen(roh.decode("utf-8", errors="replace"), b"\r" in roh or not roh.isascii())
    je_name = {(z[0], z[1]): z for z in zeilen if z[0] != "node"}
    for name, plattform in LAUFZEITEN_PFLICHT:
        if (name, plattform) not in je_name:
            probleme.append(("laufzeit_fehlt", "Pflichtzeile fehlt", f"{name} {plattform}"))
    # bun: the line `fremd:bun:<version>:<sha256>` of the positive list of the Windows package
    bun = je_name.get(("bun", "windows-x64"))
    liste = fremd_lesen_datei(os.path.join(rust, "paket", "windows-x64", "lieferumfang.txt"))
    quellen = [q.split(":") for art, _, q in positiv_zeilen(liste or "") if art == "programm" and q.startswith("fremd:bun:")]
    if bun is not None:
        if len(quellen) != 1 or len(quellen[0]) != 4:
            probleme.append(("laufzeit_bun", "die Positivliste hat nicht genau eine Zeile programm mit fremd:bun:<fassung>:<sha256>", ""))
        elif (quellen[0][2], quellen[0][3]) != (bun[3], bun[4]):
            probleme.append(("laufzeit_bun", "Fassung oder sha256 weicht von der Zeile fremd:bun der Positivliste ab",
                             f"Liste {quellen[0][2]} {quellen[0][3]}, laufzeiten.txt {bun[3]} {bun[4]}"))
    # opencode: the constants of lauf
    gate = fremd_lesen_datei(os.path.join(rust, "crates", "lauf", "src", "gate.rs"))
    for plattform, konstante in OPENCODE_KONSTANTEN.items():
        zeile = je_name.get(("opencode", plattform))
        if zeile is None:
            continue
        if gate is None:
            probleme.append(("laufzeit_opencode", "crates/lauf/src/gate.rs fehlt", konstante))
            continue
        kopf = re.findall(r"pub const " + konstante + r"\b", gate)
        werte = re.findall(r"pub const " + konstante + r': &str =\s*"([0-9a-f]{64})";', gate)
        if len(kopf) != 1 or len(werte) != 1:
            probleme.append(("laufzeit_opencode", "die Konstante steht nicht genau einmal mit einer sha256 in gate.rs", konstante))
        elif werte[0] != zeile[4]:
            probleme.append(("laufzeit_opencode", "sha256 weicht von der Konstante in gate.rs ab", f"{konstante} {werte[0]}, laufzeiten.txt {zeile[4]}"))
    # node: one line per line of node-mindest.txt, the version is the minimum version of the line
    mindest = fremd_lesen_datei(os.path.join(rust, "paket", "ubuntu-26.04-x64", "node-mindest.txt"))
    erwartet = {}
    for z in (mindest or "").split("\n"):
        teile = z.split()
        if teile and not z.lstrip().startswith("#"):
            m = LAUFZEITEN_NODE_FASSUNG.fullmatch(teile[1]) if len(teile) == 2 else None
            if not m or m.group(1) != teile[0] or teile[0] in erwartet:
                probleme.append(("laufzeit_node", "Zeile von node-mindest.txt hat falsche Form oder doppelte Linie", z))
            else:
                erwartet[teile[0]] = teile[1]
    if mindest is None or not erwartet:
        probleme.append(("laufzeit_node", "node-mindest.txt fehlt oder hat keine Linie", "paket/ubuntu-26.04-x64/node-mindest.txt"))
    else:
        node = {z[3] for z in zeilen if z[0] == "node" and z[1] == "ubuntu-26.04-x64"}
        if node != set(erwartet.values()) or len([z for z in zeilen if z[0] == "node"]) != len(erwartet):
            probleme.append(("laufzeit_node", "die Zeilen von node weichen von node-mindest.txt ab",
                             f"node-mindest.txt {sorted(erwartet.values())}, laufzeiten.txt {sorted(node)}"))
    # a program with a foreign source needs a line or is an exception
    bekannt = {(z[0], z[1]) for z in zeilen}
    paket = os.path.join(rust, "paket")
    for plattform in sorted(os.listdir(paket)) if os.path.isdir(paket) else []:
        text = fremd_lesen_datei(os.path.join(paket, plattform, "lieferumfang.txt"))
        for art, ziel, quelle in positiv_zeilen(text or ""):
            teile = quelle.split(":")
            if art == "programm" and teile[0] == "fremd" and len(teile) > 1 and teile[1] not in LAUFZEITEN_AUSNAHME \
                    and (teile[1], plattform) not in bekannt:
                probleme.append(("laufzeit_unbekannt", "Programm mit fremder Quelle hat keine Zeile in laufzeiten.txt", f"{plattform} {ziel} ({quelle})"))
    return probleme


def befehl_lieferliste(a):
    probleme = lieferliste_pruefen(a.rust, a.plattform) + laufzeiten_pruefen(a.rust)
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
# fwpuclnt.dll is the user mode part of the Windows Filtering Platform; wb-plattform.exe imports it for the lists of the filter engine
# (measured in the MSI build of the VM on 04.12.2026: crt_fremd_dll for wb-plattform.exe with fwpuclnt.dll, the only finding).
# firewallapi.dll holds the loopback exceptions of the app containers (NetworkIsolationGetAppContainerConfig and ...Set...), linked
# raw-dylib by crates/plattform and crates/plattform-helfer (measured in the MSI build of the VM on 05.12.2026: crt_fremd_dll for
# wb-plattform.exe with firewallapi.dll, the only finding).
# user32.dll: modellweg.exe for x86_64-pc-windows-gnu imports it through OpenSSL built from source (measured on a Linux build host on 05.12.2026 with
# llvm-objdump -p, gnu build of modellweg with the crate openssl-src 300.6.1+3.6.3; its only DLL outside this list).
# dwmapi.dll, gdi32.dll, imm32.dll, ole32.dll, oleaut32.dll, opengl32.dll, propsys.dll, rpcrt4.dll, uiautomationcore.dll and uxtheme.dll:
# werkbank-fenster.exe imports them through eframe, winit, glutin and accesskit (OpenGL, the window, input methods, the accessibility
# of UI Automation). Measured on a Linux build host on 05.12.2026 with objdump -p on the gnu build of werkbank-fenster; these ten were
# its only DLLs outside this list and outside the API sets. The DLLs of the window come from the same crates for the msvc build.
# authz.dll is the authorization framework of Windows in System32; the access check of step 6d in winsys (AuthzAccessCheck and the other
# Authz functions, the program folders judged as the app container sees them) links it (measured in the MSI build of the VM on 12.12.2026:
# crt_fremd_dll for einschluss-loeschen.exe and werkbank-lauf.exe with authz.dll, their only finding). The programs carry
# DependentLoadFlags 0x800 and so load it only from System32.
SYSTEM_DLL = frozenset((
    "advapi32.dll", "authz.dll", "bcrypt.dll", "bcryptprimitives.dll", "combase.dll", "crypt32.dll", "dwmapi.dll", "firewallapi.dll", "fwpuclnt.dll",
    "gdi32.dll", "imm32.dll", "iphlpapi.dll", "kernel32.dll", "kernelbase.dll", "ntdll.dll", "ole32.dll", "oleaut32.dll", "opengl32.dll",
    "propsys.dll", "rpcrt4.dll", "secur32.dll", "shell32.dll", "ucrtbase.dll", "uiautomationcore.dll", "user32.dll", "userenv.dll",
    "uxtheme.dll", "ws2_32.dll",
))
API_SET = re.compile(r"^(api|ext)-ms-win-[a-z0-9-]+\.dll$")
# Contract rust/spec/paket, part B, "Regeln für die gnu-Datei" (decision of the orchestrator, 05.12.2026): the target of a program comes
# from the one table PROGRAMM_ZIELE of paket/kreuzbau-crates.py. A program for x86_64-pc-windows-gnu imports only DLLs of Windows
# (SYSTEM_DLL) and the universal C runtime (ucrtbase.dll, api-ms-win-crt-*); the runtime of GCC (libgcc_s*, libwinpthread*, libstdc++*)
# is red for every target, a DLL of the merge module in a gnu file is a build for the wrong target.
ZIEL_MSVC = "x86_64-pc-windows-msvc"
ZIEL_GNU = "x86_64-pc-windows-gnu"
GNU_LAUFZEIT = re.compile(r"^(libgcc_s|libwinpthread|libstdc\+\+)")
# DllCharacteristics of the optional header of PE32+ (offset 70, 2 bytes): ASLR with 64-bit entropy and DEP, for both targets
# (PE format documentation of Microsoft, "DLL Characteristics"). One code per flag.
PE_MERKMALE_VERSATZ = 70
PE_MERKMALE = (
    ("crt_ohne_dynamic_base", 0x0040, "IMAGE_DLLCHARACTERISTICS_DYNAMIC_BASE"),
    ("crt_ohne_nx_compat", 0x0100, "IMAGE_DLLCHARACTERISTICS_NX_COMPAT"),
    ("crt_ohne_high_entropy_va", 0x0020, "IMAGE_DLLCHARACTERISTICS_HIGH_ENTROPY_VA"),
)
LESER_DATEI = os.path.join(os.path.dirname(os.path.abspath(__file__)), "kreuzbau-crates.py")
_leser = []


def leser_laden():
    """The module paket/kreuzbau-crates.py next to this file, loaded once (the table PROGRAMM_ZIELE and ziel_von). Loaded only when a
    target is needed, so `fremd` and `lieferliste` run without it; OSError if the file is missing (fail closed at the caller)."""
    if not _leser:
        spec = importlib.util.spec_from_file_location("kreuzbau_crates", LESER_DATEI)
        if spec is None or spec.loader is None:
            raise OSError(f"Leser nicht ladbar: {LESER_DATEI}")
        modul = importlib.util.module_from_spec(spec)
        spec.loader.exec_module(modul)
        _leser.append(modul)
    return _leser[0]


def programm_ziel(programm):
    """The target of the Windows program `programm` (name without .exe), from PROGRAMM_ZIELE of kreuzbau-crates.py; msvc if the table
    does not name it."""
    return leser_laden().ziel_von(WINDOWS, programm)


def programm_von_datei(pfad):
    """The program of a file as cargo writes it: the file name without `.exe` (case of the ending ignored)."""
    name = os.path.basename(pfad)
    return name[:-4] if name.lower().endswith(".exe") else name


def pe_kopf(roh):
    """The headers of a PE32+ file: (offset of the optional header, number of data directories, sections as (RVA, virtual size, raw
    offset, raw size)); ValueError if the file is no PE32+."""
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
            abschnitte.append((u32(s + 12), u32(s + 8), u32(s + 20), u32(s + 16)))
        return opt, n_verz, abschnitte
    except struct.error as e:
        raise ValueError(str(e)) from e


def pe_importe(roh):
    """DLL names (lower case) of the import and delay import tables of a PE32+ file; ValueError if the file is no well-formed PE32+."""
    def u32(o):
        return struct.unpack_from("<I", roh, o)[0]

    try:
        opt, n_verz, abschnitte = pe_kopf(roh)

        def versatz(rva):
            for va, v_groesse, roh_ort, roh_groesse in abschnitte:
                if va <= rva < va + max(v_groesse, roh_groesse):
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


# Contract rust/spec/paket, part B, "Prüfung der Regel" (decision of the orchestrator, 02.12.2026, point 3): every program carries
# DependentLoadFlags = 0x800 (LOAD_LIBRARY_SEARCH_SYSTEM32) in its load config, so the loader takes its static imports only from the
# system folder. The field sits in IMAGE_LOAD_CONFIG_DIRECTORY64 (PE format documentation of Microsoft, "Load Configuration Layout",
# 64-bit offsets): Size at 0 (4 bytes), ..., ProcessHeapFlags at 72 (4), CSDVersion at 76 (2), DependentLoadFlags at 78 (2), EditList
# at 80. A structure holds the field only if its own Size is at least 80; the loader reads no field beyond Size.
LADEFLAG_PFLICHT = 0x800
LADEFLAG_VERSATZ = 78
LADEFLAG_MINDEST = 80


def pe_ladeflag(roh):
    """DependentLoadFlags of a PE32+ file as ("ok", value), ("fehlt", None) without load config directory (data directory 10) or
    ("kurz", size) if the structure ends before the field; ValueError if the file is no well-formed PE32+."""
    try:
        opt, n_verz, abschnitte = pe_kopf(roh)
        if n_verz <= 10:
            return ("fehlt", None)
        rva, verz_groesse = struct.unpack_from("<II", roh, opt + 112 + 8 * 10)
        if not rva or not verz_groesse:
            return ("fehlt", None)
        for va, v_groesse, roh_ort, roh_groesse in abschnitte:
            if va <= rva < va + max(v_groesse, roh_groesse):
                o, rest = rva - va + roh_ort, va + min(v_groesse or roh_groesse, roh_groesse) - rva
                break
        else:
            raise ValueError(f"Load Config RVA {rva:#x} ausserhalb der Abschnitte")
        if rest < 4 or o + 4 > len(roh):
            return ("kurz", max(rest, 0))
        groesse = struct.unpack_from("<I", roh, o)[0]
        # the structure must hold the field by its own Size and the bytes of the field must be in the file (fail closed)
        if groesse < LADEFLAG_MINDEST or rest < LADEFLAG_MINDEST or o + LADEFLAG_MINDEST > len(roh):
            return ("kurz", min(groesse, rest, len(roh) - o))
        return ("ok", struct.unpack_from("<H", roh, o + LADEFLAG_VERSATZ)[0])
    except struct.error as e:
        raise ValueError(str(e)) from e


# Data directory 10 (load config) of every Windows program (contract rust/spec/paket, part B, "Prüfung der Ladeflagge", addendum
# 18.12.2026): either RVA and size are both 0 (no load config; crt_ladeflag_fehlt follows), or the RVA lies in a section and the size is
# the expected one. For gnu that is the size of the structure of winsys (`winsys::ladeconfig::GROESSE`,
# rust/crates/winsys/src/sys/ladeconfig.rs), which GNU ld copies from the field Size of the symbol _load_config_used. For msvc the link
# editor writes it (measured 0x140 on 02.12.2026, not fixed by our code); there the size must not be 0. GNU ld writes RVA 0 - ImageBase
# (0xC0000000 at ImageBase 0x140000000) and size 0 when the symbol stands but --gc-sections dropped its section; the loader of Windows
# refuses such a file with error 193.
LADECONFIG_GROESSE_GNU = 0x140


def pe_ladeverzeichnis(roh, ziel):
    """None if data directory 10 of a PE32+ file has a valid form for `ziel` (see above), else the reason as text; ValueError if the
    file is no well-formed PE32+."""
    opt, n_verz, abschnitte = pe_kopf(roh)
    if n_verz <= 10:
        return None
    try:
        rva, groesse = struct.unpack_from("<II", roh, opt + 112 + 8 * 10)
    except struct.error as e:
        raise ValueError(str(e)) from e
    if not rva and not groesse:
        return None
    if not any(va <= rva < va + max(v_groesse, roh_groesse) for va, v_groesse, _, roh_groesse in abschnitte):
        return f"Datenverzeichnis 10: RVA {rva:#x} liegt in keinem Abschnitt (Groesse {groesse:#x})"
    if ziel == ZIEL_GNU and groesse != LADECONFIG_GROESSE_GNU:
        return f"Datenverzeichnis 10: Groesse {groesse:#x} statt {LADECONFIG_GROESSE_GNU:#x} (RVA {rva:#x})"
    if not groesse:
        return f"Datenverzeichnis 10: Groesse 0 (RVA {rva:#x})"
    return None


def pe_merkmale(roh):
    """DllCharacteristics of a PE32+ file (optional header, offset 70); ValueError if the file is no well-formed PE32+."""
    opt = pe_kopf(roh)[0]
    try:
        return struct.unpack_from("<H", roh, opt + PE_MERKMALE_VERSATZ)[0]
    except struct.error as e:
        raise ValueError(str(e)) from e


def pe_merkmale_probleme(pfad, merkmale):
    """Problems (code, reason, detail) for each flag of PE_MERKMALE missing from the DllCharacteristics `merkmale` of the file `pfad`."""
    return [(code, f"DllCharacteristics ohne {name}", f"{pfad}: {merkmale:#06x}") for code, bit, name in PE_MERKMALE if not merkmale & bit]


def crt_pruefen(pfade, programme=None):
    """Problems of the C runtime of the programs `pfade`. The target of each file comes from PROGRAMM_ZIELE (programm_ziel) by its
    program: `programme[i]` if given (the MSI build passes the program of the positive list), else the file name without `.exe`.
    Codes: crt_pe_form (no readable PE32+, or data directory 10 neither empty nor in a section with the expected size,
    pe_ladeverzeichnis), crt_ziel_unbekannt (the table names a target other than msvc and gnu, or cannot be read),
    for msvc crt_ohne_vcruntime (VCRUNTIME140.dll is not imported, so the runtime is bound statically), for gnu crt_ziel_falsch (a DLL of
    the merge module: the file is a build for msvc), crt_gnu_laufzeit (a DLL of the runtime of GCC, for both targets), crt_fremd_dll (a
    DLL neither of Windows nor, for msvc, of the merge module), crt_ladeflag_fehlt (no load config directory), crt_ladeflag_kurz (the
    load config ends before DependentLoadFlags), crt_ladeflag_falsch (DependentLoadFlags is not 0x800), crt_ohne_dynamic_base,
    crt_ohne_nx_compat, crt_ohne_high_entropy_va (the flag is missing from DllCharacteristics); the last five for both targets."""
    probleme = []
    for i, pfad in enumerate(pfade):
        programm = programme[i] if programme is not None else programm_von_datei(pfad)
        try:
            ziel = programm_ziel(programm)
        except (OSError, SyntaxError, AttributeError) as e:
            probleme.append(("crt_ziel_unbekannt", "Ziel des Programms nicht lesbar (paket/kreuzbau-crates.py)", f"{pfad}: {e}"))
            continue
        if ziel not in (ZIEL_MSVC, ZIEL_GNU):
            probleme.append(("crt_ziel_unbekannt", "Ziel des Programms ist weder msvc noch gnu", f"{pfad}: {ziel}"))
            continue
        try:
            with open(pfad, "rb") as f:
                roh = f.read()
            namen = pe_importe(roh)
            verzeichnis = pe_ladeverzeichnis(roh, ziel)
            if verzeichnis is not None:
                probleme.append(("crt_pe_form", "Load Config Directory hat eine kaputte Form (der Lader lehnt ab, Fehler 193)",
                                 f"{pfad}: Programm {programm}: {verzeichnis}"))
                continue
            ladeflag = pe_ladeflag(roh)
            merkmale = pe_merkmale(roh)
        except (OSError, ValueError) as e:
            probleme.append(("crt_pe_form", "Programm ist keine lesbare PE32+-Datei", f"{pfad}: {e}"))
            continue
        if ziel == ZIEL_MSVC and CRT_PFLICHT not in namen:
            probleme.append(("crt_ohne_vcruntime", "Programm importiert VCRUNTIME140.dll nicht (C-Laufzeit statisch?)", pfad))
        for n in namen:
            if GNU_LAUFZEIT.match(n):
                probleme.append(("crt_gnu_laufzeit", "Programm laedt eine DLL der Laufzeit von GCC", f"{pfad}: {n}"))
            elif ziel == ZIEL_GNU and n in CRT_MSM_DLL:
                probleme.append(("crt_ziel_falsch", f"Programm {programm} muss fuer {ZIEL_GNU} gebaut sein, laedt aber eine DLL der "
                                 "C-Laufzeit von msvc", f"{pfad}: {n}"))
            elif n in SYSTEM_DLL or API_SET.match(n) or (ziel == ZIEL_MSVC and n in CRT_MSM_DLL):
                continue
            elif ziel == ZIEL_GNU:
                probleme.append(("crt_fremd_dll", "Programm (gnu) laedt eine DLL, die weder aus Windows noch aus der UCRT kommt",
                                 f"{pfad}: {n}"))
            else:
                probleme.append(("crt_fremd_dll", "Programm laedt eine DLL, die weder aus dem Merge Module noch aus Windows kommt",
                                 f"{pfad}: {n}"))
        art, wert = ladeflag
        if art == "fehlt":
            probleme.append(("crt_ladeflag_fehlt", "Programm hat kein Load Config Directory (DependentLoadFlags fehlt)", pfad))
        elif art == "kurz":
            probleme.append(("crt_ladeflag_kurz", "Load Config endet vor DependentLoadFlags", f"{pfad}: Groesse {wert}"))
        elif wert != LADEFLAG_PFLICHT:
            probleme.append(("crt_ladeflag_falsch", "DependentLoadFlags ist nicht 0x800 (LOAD_LIBRARY_SEARCH_SYSTEM32)",
                             f"{pfad}: {wert:#x}"))
        probleme += pe_merkmale_probleme(pfad, merkmale)
    return probleme


# No stand-in in the delivery build (contract rust/spec/paket, part B, "Keine Attrappe im Lieferbau"; decision of the orchestrator,
# 02.12.2026). The marker is the constant MARKER of rust/crates/einschluss/src/attrappe.rs, a module that exists only with the feature
# `attrappe` and in the unit tests of the crate; the program `einschluss-attrappe` exists only with that feature. A Rust string literal
# lies in the program as UTF-8 (ASCII here); UTF-16LE arises only from a conversion at run time or from a wide literal of a macro at
# compile time. The check looks for both forms, so a wide literal of the marker is red too.
ATTRAPPE_MARKE = "einschluss-attrappe-marker-7f3a"
ATTRAPPE_MARKEN = (ATTRAPPE_MARKE.encode("ascii"), ATTRAPPE_MARKE.encode("utf-16-le"))
ATTRAPPE_PROGRAMM = "einschluss-attrappe"


def attrappe_pruefen(pfade):
    """Problems `attrappe_im_programm` of the programs `pfade`: a file that holds the marker of the stand-in as ASCII or UTF-16LE.
    A file that cannot be read raises OSError (the MSI build runs `crt` first, which reads every program)."""
    probleme = []
    for pfad in pfade:
        with open(pfad, "rb") as f:
            roh = f.read()
        for marke, form in zip(ATTRAPPE_MARKEN, ("ASCII", "UTF-16LE")):
            if marke in roh:
                probleme.append(("attrappe_im_programm", "Programm enthaelt die Marke der Attrappe", f"{pfad}: {form}"))
    return probleme


def lieferprogramme(rust, stufe, dateien):
    """The staged programs of the positive list with a source `bin:` (the own programs; no foreign file such as bun) as paths below
    `stufe`, sorted by target."""
    return [pfad for pfad, _ in lieferprogramme_mit_namen(rust, stufe, dateien)]


def lieferprogramme_mit_namen(rust, stufe, dateien):
    """As lieferprogramme, as (path, program of the source `bin:<crate>:<program>`): the program names the target in PROGRAMM_ZIELE,
    also where the file name differs (lib/wb-halter.exe is the program werkbank-halter)."""
    positiv = positiv_zeilen(lesen(os.path.join(rust, "paket", WINDOWS, "lieferumfang.txt")))
    eigene = {ziel: q.split(":")[2] for _, ziel, q in positiv if q.startswith("bin:") and ziel.lower().endswith(".exe")}
    return [(os.path.join(stufe, *ziel.split("/")), eigene[ziel]) for ziel, _ in sorted(dateien) if ziel in eigene]


def befehl_crt(a):
    probleme = crt_pruefen(a.datei)
    if probleme:
        sys.stderr.write(f"paket.{probleme[0][0]}: {probleme[0][1]}\n")
        for code, grund, detail in probleme[:40]:
            sys.stderr.write(f"  {code}: {grund}: {detail}\n")
        return 65
    print("crt: gruen")
    return 0


# ---------------------------------------------------------------------------------------------------- static imports of the stage (Windows)
# Part (b) of rust/crates/dllsuche/tests/statische_importe.rs as a step of the delivery build, right after `stufen-windows` (decision of
# the orchestrator, 12.12.2026): the import tables (normal and delayed) of every `.exe` of the Windows list in the stage, `bin\` and `lib\`,
# against the closed list of the crate dllsuche. The test reads the stage from WB_WINDOWS_BIN and writes exactly one line
# `statische_importe|programme=<n>` to stdout. A red test, a missing or a doubled line, or `n` other than the number of `.exe` lines of
# the list stops the delivery: an empty or a partial stage is never green.
IMPORTE_ZEILE = re.compile(r"^statische_importe\|programme=(\d+)$")


def windows_programme(text):
    """The targets of the `.exe` lines of a Windows list (`<kind> <target> <source>`), in the way of `programme()` of the test."""
    aus = []
    for z in text.split("\n"):
        f = z.split()
        if z.startswith("#") or len(f) < 3:
            continue
        if f[1].lower().endswith(".exe"):
            aus.append(f[1])
    return aus


def importe_urteil(rc, ausgabe, soll):
    """(code, n) of a run of the test: code 0 green, else the reason. `n` the number of the fixed line, or None."""
    zahlen = [int(m.group(1)) for m in (IMPORTE_ZEILE.match(z.strip()) for z in ausgabe.split("\n")) if m]
    n = zahlen[0] if len(zahlen) == 1 else None
    if rc != 0:
        return "importe_rot", n
    if len(zahlen) != 1:
        return ("importe_zeile_fehlt" if not zahlen else "importe_zeile_doppelt"), n
    if soll <= 0 or n != soll:
        return "importe_zahl", n
    return 0, n


def befehl_statische_importe(a):
    soll = len(windows_programme(lesen(os.path.join(a.rust, "paket", WINDOWS, "lieferumfang.txt"))))
    stufe = os.path.abspath(a.stufe)
    if not os.path.isdir(stufe):
        print(f"statische_importe_rc=66 programme=- soll={soll}")
        sys.stderr.write(f"paket.importe_stufe_fehlt: Stufe fehlt: {stufe}\n")
        return 66
    umgebung = dict(os.environ, WB_WINDOWS_BIN=stufe)
    befehl = [a.cargo, "test", "--locked", "-p", "dllsuche", "--test", "statische_importe", "--", "--ignored", "--nocapture"]
    r = subprocess.run(befehl, cwd=a.rust, env=umgebung, capture_output=True, text=True, check=False)
    code, n = importe_urteil(r.returncode, r.stdout, soll)
    rc = 0 if code == 0 else 65
    print(f"statische_importe_rc={rc} programme={'-' if n is None else n} soll={soll}")
    if rc:
        sys.stderr.write(f"paket.{code}: statische Importe der Stufe nicht gruen (Test rc={r.returncode})\n")
        sys.stderr.write(r.stderr[-4000:])
    return rc


# ---------------------------------------------------------------------------------------------------- MSI of Windows x64
# Contract rust/spec/paket, part B, "MSI-Bau mit WiX 5.0.2 (Teil B1b)": steps 4 to 7 of the Windows package build. `stufen-windows` stages
# the tree and writes manifest.json, `wxs` writes the source of the MSI from that tree, `msi` is step 7 (merge module checked, fixed WiX,
# `wix build`), `msi-tor` checks the tables of the built MSI as the PowerShell script paket/windows-x64/msi-tabellen.ps1 writes them.
WINDOWS = "windows-x64"
# WiX 5.0.2, the command-line tools of the release v5.0.2 of wixtoolset/wix (wix-cli-x64.msi; its sha256 is the one published in
# wix-cli-x64.metadata.json of the same release). `wix --version` prints the version and the first eight digits of the commit.
WIX_FASSUNG = "5.0.2"
WIX_COMMIT = "aa65968c"
WIX_LIZENZ = "MS-RL"
WIX_SHA256 = "097383b2773bdd3d76a6a2cd3f4de6357bae59172e1b6fa5ad87ce062074e8d0"
WIX_ZEILE = f"wix\t{WIX_FASSUNG}\t{WIX_LIZENZ}\tsha256:{WIX_SHA256}\tnein\n"
# Files of WiX that never lie in the MSI (promise Z12): the programs and libraries of the tool and of its extensions.
WIX_NAME = re.compile(r"^(wix|wixnative|burn|heat|wixstdba|wixiuiba|wixprqba)\.exe$|^mergemod\.dll$|^wixtoolset\..*|.*\.(wixext\.dll|wixlib|wixpdb|cub)$")
# Stable GUIDs: uuid5 over the URL namespace of the name `urn:agent-workbench:msi:<kind>:<key>`; a component's key is its target path in
# lower case, so the same path keeps its GUID in every build (rule of the component GUIDs of the Windows Installer).
GUID_PRAEFIX = "urn:agent-workbench:msi:"
INSTALLORDNER = "agent-workbench"
# The MSI has no row below %ProgramData%: the level agent-workbench\ and lauf\, halter\ and admin\ below it are created by
# `wb-plattform.exe --einrichten --erst` with their descriptor at creation (decision of the orchestrator, 02.12.2026, point 2; the lists
# are in the contract, part B3). alt: CreateFolder and PermissionEx of the level and of lauf\ with their lists in this file.
# The product folder gets a protected list of its own, in the standard place as in a folder the admin chose (INSTALLFOLDER), so it never
# inherits the list of the drive (decision of the orchestrator, 05.12.2026): SYSTEM and the administrators full, users read and execute,
# inherited below, nothing from above. It is the only own row of CreateFolder and of MsiLockPermissionsEx; its component lies in the folder.
# OWNER RIGHTS (OW) only read and execute: the owner of the folder loses its implicit READ_CONTROL and WRITE_DAC (decision of the
# orchestrator, 05.12.2026, OPEN 05.12.b point 3); owner the administrators and group SYSTEM, as the level below %ProgramData%
# (decision of the orchestrator, 05.12.2026). alt: "D:P(A;OICI;FA;;;SY)(A;OICI;FA;;;BA)(A;OICI;0x1200a9;;;BU)".
# ALL APPLICATION PACKAGES (AC) and ALL RESTRICTED APPLICATION PACKAGES (S-1-15-2-2) read and execute, the two entries Windows gives
# C:\Program Files: an enclosed run executes the programs without a grant per project, and einschluss-loeschen takes none out there
# (decision of the orchestrator, 11.12.2026). The same text is ORDNER_RECHTE of rust/crates/plattform/src/ordnerpruefung.rs.
# alt: "O:BAG:SYD:P(A;OICI;FA;;;SY)(A;OICI;FA;;;BA)(A;OICI;0x1200a9;;;BU)(A;OICI;0x1200a9;;;OW)".
ORDNER_RECHTE = "O:BAG:SYD:P(A;OICI;FA;;;SY)(A;OICI;FA;;;BA)(A;OICI;0x1200a9;;;BU)(A;OICI;0x1200a9;;;OW)(A;OICI;0x1200a9;;;AC)(A;OICI;0x1200a9;;;S-1-15-2-2)"
ORDNER_RECHTE_SCHLUESSEL = "ordnerrechte:installfolder"

# A first installation stops if the level %ProgramData%\agent-workbench exists in any form (folder, junction), unless the level carries
# the mark of a kept level, the folder `daten-behalten` that `wb-plattform --entfernen` leaves in an own level that stays after a removal
# without PURGE (decision of the orchestrator, 18.12.2026, point 1); an upgrade and every later action of an installed product go on
# (decision of the orchestrator, 01.12.2026). This early check uses only standard actions: AppSearch with two DirectorySearch (table
# DrLocator) and a LaunchCondition. A search sees only that a folder of that name exists, not its owner, its list or a junction on the
# way; `--einrichten --erst` checks an existing level fully before it does anything (owner, list, not redirected, the mark with its list,
# every place of the contract) and stops with 71 otherwise, so the installation rolls back (contract windows-einschluss, "Einrichtung
# durch den Installer"). WIX_UPGRADE_DETECTED is the ActionProperty that WiX 5 writes for MajorUpgrade (measured from the table Upgrade of
# the MSI). alt: one search; every existing level stopped the first installation, `--einrichten --erst` with 73.
EBENE_EIGENSCHAFT = "EBENE_VORHANDEN"
EBENE_SUCHE = "EbeneSuche"
EBENE_SUCHPFAD = f"[CommonAppDataFolder]{INSTALLORDNER}"
# The mark of a kept level: the same name as BEHALTEN in rust/crates/plattform/src/einrichten.rs.
EBENE_MARKE = "daten-behalten"
EBENE_MARKE_EIGENSCHAFT = "EBENE_BEHALTEN"
EBENE_MARKE_SUCHE = "EbeneBehaltenSuche"
EBENE_MARKE_SUCHPFAD = f"[CommonAppDataFolder]{INSTALLORDNER}\\{EBENE_MARKE}"
UPGRADE_EIGENSCHAFT = "WIX_UPGRADE_DETECTED"
# A major upgrade removes the old product only after the new one is installed (decision of the orchestrator, 04.12.2026, U1): with the
# default of WiX (RemoveExistingProducts after InstallValidate) the removal of the old product takes the C runtime of the merge module out
# of the system folder, the new product had already decided not to install it, and its wb-plattform.exe ends with 0xC0000135 in the
# custom action of the upgrade (measured in the Windows VM, 04.12.2026, upgrade 1603). The gate checks the place (msi_upgrade_folge).
UPGRADE_FOLGE = "afterInstallExecute"
EBENE_BEDINGUNG = f"Installed OR {UPGRADE_EIGENSCHAFT} OR NOT {EBENE_EIGENSCHAFT} OR {EBENE_MARKE_EIGENSCHAFT}"
# The sentence for a level without the mark (decision of the orchestrator, 18.12.2026, point 2): the steps with which an administrator
# removes it, or PURGE=1 before the uninstall. The steps are those that removed such a level in the Windows VM (18.12.2026: takeown /r
# /d Y, icacls /reset /t /c /q, then the delete), with the links inside taken out first, so that takeown and icacls follow none; the
# folders of the services belong to their SIDs and give the administrators no entry, so a plain delete fails. `/d J` is the answer of a
# German Windows (hergeleitet, not measured). No quotes: %ProgramData% has no space in the standard place. alt: "Der Ordner
# %ProgramData%\agent-workbench besteht schon und enthaelt Daten einer frueheren Installation. Wer beim Deinstallieren PURGE=1 setzt
# (msiexec /x <Paket> PURGE=1), entfernt sie mit; nach einer Deinstallation ohne PURGE prueft und entfernt ein Administrator den Ordner
# selbst und installiert dann neu." Older alt (03.12.2026): "... Ein Administrator entfernt sie mit msiexec /x <Paket> PURGE=1 oder prueft
# und entfernt den Ordner selbst; dann neu installieren." Oldest alt: "Der Ordner %ProgramData%\agent-workbench besteht schon. Ein
# Administrator prueft und entfernt ihn; dann neu installieren."
EBENE_MELDUNG = (f"Der Ordner %ProgramData%\\{INSTALLORDNER} besteht schon und ist keine behaltene Ebene dieses Pakets (es fehlt die "
                 f"Marke {EBENE_MARKE}, die eine Deinstallation ohne PURGE hinterlaesst). Ein Administrator prueft den Inhalt und entfernt "
                 "den Ordner in einer Eingabeaufforderung als Administrator: 1. Verweise darin, die dir /al /s "
                 f"%ProgramData%\\{INSTALLORDNER} zeigt, je mit rmdir <Verweis> entfernen; 2. takeown /f "
                 f"%ProgramData%\\{INSTALLORDNER} /r /d Y (deutsches Windows: /d J); 3. icacls %ProgramData%\\{INSTALLORDNER} /reset /t "
                 f"/c /q; 4. rmdir /s /q %ProgramData%\\{INSTALLORDNER}; dann neu installieren. Solange das Produkt installiert ist, "
                 "entfernt msiexec /x <Paket> PURGE=1 den Ordner mit.")
# A first installation stops if the product folder exists already, empty or not (decision of the orchestrator, 05.12.2026, OPEN
# 05.12.b point 1): who creates the folder before stays its owner. A first installation is one without the own product (Installed)
# and without an older one (WIX_UPGRADE_DETECTED from the UpgradeCode); an upgrade and a repair go on. Standard actions only: two
# DirectorySearch in AppSearch, before the folders are resolved (CostFinalize). With INSTALLFOLDER on the command line the search
# looks there, without it at the standard place; the search of [INSTALLFOLDER] counts only when the property is set (an empty path
# finds nothing defined). The switch for an existing empty folder (point 2) needs a program that sees the content; it is not built,
# so every existing folder stops a first installation (fail closed).
ORDNER_EIGEN_EIGENSCHAFT = "ORDNER_EIGEN_VORHANDEN"
ORDNER_EIGEN_SUCHE = "OrdnerEigenSuche"
ORDNER_EIGEN_SUCHPFAD = "[INSTALLFOLDER]"
ORDNER_STANDARD_EIGENSCHAFT = "ORDNER_STANDARD_VORHANDEN"
ORDNER_STANDARD_SUCHE = "OrdnerStandardSuche"
ORDNER_STANDARD_SUCHPFAD = f"[ProgramFiles64Folder]{INSTALLORDNER}"
ORDNER_BEDINGUNG = (f"Installed OR {UPGRADE_EIGENSCHAFT} OR NOT ((INSTALLFOLDER AND {ORDNER_EIGEN_EIGENSCHAFT}) OR "
                    f"(NOT INSTALLFOLDER AND {ORDNER_STANDARD_EIGENSCHAFT}))")
# point 4: which folder, why, and what an administrator does; the Windows Installer fills in the two folder properties
ORDNER_MELDUNG = ("Der Programmordner besteht schon: [INSTALLFOLDER] (ohne INSTALLFOLDER auf der Befehlszeile: "
                  f"[ProgramFiles64Folder]{INSTALLORDNER}). Wer einen Ordner vor der Installation anlegt, bleibt sein Besitzer und "
                  "koennte seine Rechte spaeter aendern; deshalb installiert das Paket nur in einen Ordner, den es selbst anlegt. Ein "
                  "Administrator prueft den Inhalt, entfernt den Ordner und installiert dann neu, oder waehlt mit INSTALLFOLDER=<Pfad> "
                  "einen Ordner, der noch nicht besteht.")
ORDNER_SUCHEN = ((ORDNER_EIGEN_EIGENSCHAFT, ORDNER_EIGEN_SUCHE, ORDNER_EIGEN_SUCHPFAD),
                 (ORDNER_STANDARD_EIGENSCHAFT, ORDNER_STANDARD_SUCHE, ORDNER_STANDARD_SUCHPFAD))
# The merge module as the MSI shows it (measured from the tables of Microsoft_VC143_CRT_x64.msm 14.44.35211): ModuleSignature
# `Microsoft_VC143_CRT_X64.<GUID>` with the version 14.44, ten amd64 files of the file version 14.44.35211.0 (and ten arm64 files that the
# module installs only on ARM64, condition of the module).
MSM_SIGNATUR = re.compile(r"^microsoft_vc143_crt_x64\.([0-9A-F]{8}_[0-9A-F]{4}_[0-9A-F]{4}_[0-9A-F]{4}_[0-9A-F]{12})$", re.IGNORECASE)
MSM_SIGNATUR_FASSUNG = "14.44"
CRT_DLL_FASSUNG = "14.44.35211.0"
MSI_PFLICHT_TABELLEN = ("File", "Component", "Directory", "ModuleSignature", "Property", "AppSearch", "DrLocator", "LaunchCondition",
                        "Upgrade", "Registry", "InstallExecuteSequence")
MSI_STANDARD = ("TARGETDIR", "ProgramFiles64Folder", "CommonAppDataFolder", "System64Folder")
# Services of the MSI (contract, part B, "Dienste, Custom Action und Ereignisquellen (Teil B3)"): the target of the program of the
# positive list (art dienst) -> (service name, start type, services it depends on, arguments of its command line). Each runs under its virtual account
# `NT SERVICE\<name>` without a password, as its own process (SERVICE_WIN32_OWN_PROCESS 16), error control normal and vital (1 + 0x8000).
# The halter starts automatically without a dependency (halter contract, 2.2a); the platform service starts automatically too, because
# the check wfp needs a running service and nobody starts a demand service after a restart (decision of the orchestrator, 02.12.2026,
# point 3; alt: demand after the contract windows-einschluss, "Startform des Plattformdienstes"). The service part of the model route
# depends on wb-halter; it gets its entry with the line `dienst` of its program (point 5). The admin helper wb-helfer starts
# automatically without a dependency, because without it the platform service answers projekt_neu with dienst.helfer_fehlt (decision of
# the orchestrator, 04.12.2026).
# The stelle starts automatically without a dependency (contract stelle, section 16.2, "Festlegung" of the contract holder, 04.12.2026).
# The service part of the model route is the program bin/modellweg.exe with the argument `--dienstteil`: it starts automatically at the
# start of the system and depends on wb-halter (contract modellweg, sections 17a.2 and 17a.10, point 3, "Rechte"; holder contract, 2.2a).
# The same file stays the program the person starts (17a.10, point 1).
# The arguments are the column Arguments of the table ServiceInstall, after the path of the program; empty for every service but the
# service part, which runs only with exactly `--dienstteil` (17a.10, point 3, step 1). Without it the service manager would start the
# program of the person, which never reaches the service frame.
DIENSTE = {
    "lib/wb-halter.exe": ("wb-halter", "auto", (), ""),
    "bin/wb-plattform.exe": ("wb-plattform", "auto", (), ""),
    "lib/wb-helfer.exe": ("wb-helfer", "auto", (), ""),
    "lib/werkbank-stelle.exe": ("wb-stelle", "auto", (), ""),
    "bin/modellweg.exe": ("wb-modellweg", "auto", ("wb-halter",), "--dienstteil"),
}
# The one exception of the account `NT SERVICE\<name>`: the admin helper runs as LocalSystem without a password (contract
# windows-einschluss, section "Admin-Helfer (`helfer`)"; decision of the orchestrator, 04.12.2026), because it changes the loopback
# exceptions of the system. The column StartName stays empty (null): CreateService then takes LocalSystem, and the element ServiceInstall
# has no attribute Account. No own security descriptor of the service: start and stop stay with the default of the service manager
# (administrators and SYSTEM). The gate (code msi_dienst_konto) checks that exactly the services of this set run as LocalSystem and no
# other service of the MSI does.
DIENST_LOCALSYSTEM = ("wb-helfer",)
# Spellings of LocalSystem in the column StartName besides the empty value (case does not count).
DIENST_LOCALSYSTEM_NAMEN = ("localsystem", ".\\localsystem", "nt authority\\system")
DIENST_START = {"auto": "2", "demand": "3"}
DIENST_TYP = "16"
DIENST_FEHLER = "32769"
# ServiceControl: start on install (1), stop on install (2) and on uninstall (32), delete on uninstall (128); the installer waits.
DIENST_EREIGNIS = "163"
# Services the MSI does not start on install: ServiceControl only stops and deletes them (2 + 32 + 128). Empty: wb-halter has the
# service frame (holder contract, section 2.2a, "Dienstrahmen"), and the MSI starts it on install again (contract, OPEN 44, closed).
# alt: ("wb-halter",), while the holder had no service frame (decision of the orchestrator, 02.12.2026).
DIENST_OHNE_START = ()
DIENST_EREIGNIS_OHNE_START = "162"


def dienst_ereignis(name):
    """The event of ServiceControl for a service: start, stop and delete, or only stop and delete (DIENST_OHNE_START)."""
    return DIENST_EREIGNIS_OHNE_START if name in DIENST_OHNE_START else DIENST_EREIGNIS


def dienst_konto(name):
    """The value of the column StartName for a service: empty (null, LocalSystem) for DIENST_LOCALSYSTEM, else `NT SERVICE\\<name>`."""
    return "" if name in DIENST_LOCALSYSTEM else "NT SERVICE\\" + name


def ist_localsystem(startname):
    """Whether a value of the column StartName means the account LocalSystem."""
    return (startname or "").strip().lower() in ("",) + DIENST_LOCALSYSTEM_NAMEN
# Event sources in the log Application, registered by a key with TypesSupported 7 (error, warning, information), without an extension of
# WiX. EventMessageFile (OPEN 41; candidate D of the orchestrator, 04.12.2026, measured in the Windows VM on the same day) names a
# message file of the system that reports `%1` per id, never a file of the package: a value on a program of the package let the
# service EventLog hold that file, and on removal and upgrade the Restart Manager of msiexec then stopped EventLog, so every event of the custom actions
# failed with Win32 1722 (measured in the Windows VM, 04.12.2026). Every event of each source carries its line as the first
# insertion string. alt: "without EventMessageFile (decision of the orchestrator, 04.12.2026)"; before: "the value is the installed
# path of the program of the source, REG_EXPAND_SZ, and only when the program is part of the build."
# wb-stelle: the point writes its events under its service name (contract stelle, 16.8, "Ereignisprotokoll"; decision of the contract
# holder, 05.12.2026), the same key and message file as wb-halter.
# wb-modellweg: the service part of the model route writes its events under its service name (contract modellweg, 17a.10, point 3,
# "Ereignisse": source `wb-modellweg`, ID 1 and 2), the same key and message file as wb-halter.
EREIGNISQUELLEN = ("wb-halter", "wb-plattform", "wb-helfer", "wb-stelle", "wb-modellweg")
EREIGNIS_SCHLUESSEL = "SYSTEM\\CurrentControlSet\\Services\\EventLog\\Application\\"
EREIGNIS_TYPEN = "7"
EREIGNIS_MELDUNGSDATEI = "%SystemRoot%\\Microsoft.NET\\Framework64\\v4.0.30319\\EventLogMessages.dll"


def ereignis_meldungsdatei():
    """The value of EventMessageFile of every event source as WiX writes it into the table Registry: `#%` (REG_EXPAND_SZ) and the
    fixed path EREIGNIS_MELDUNGSDATEI."""
    return "#%" + EREIGNIS_MELDUNGSDATEI


def registry_id(pfad, name):
    """The identifier of a value of the table Registry: from its key, and for EventMessageFile, the second value below the key of an
    event source, from key and name (the identifiers of TypesSupported and DumpCount stay those of their key)."""
    return msi_id("registry", pfad.lower() + ("|" + name.lower() if name == "EventMessageFile" else ""))
# The start of the core service of each person at the logon (contract dienst, DI-L11; Entscheid des Orchestrators, 16.12.2026): one value
# below HKLM\...\Run through the table Registry, without an own action. It calls bin\wb-dienst.exe of the product folder with the one fixed
# argument; the service reads lauf\<own SID>\kern.json itself. Below HKLM only administrators and SYSTEM write (hergeleitet), so the person
# changes neither the value nor the program. `[#<file>]` is the installed path of the file (formatted text of the Windows Installer).
ANMELDUNG_ZIEL = "bin/wb-dienst.exe"
ANMELDUNG_SCHLUESSEL = "SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\Run"
ANMELDUNG_NAME = "agent-workbench-dienst"
ANMELDUNG_ARGUMENT = "--startdatei-der-person"


def anmeldung_wert():
    """The value of the start at the logon: the quoted path of bin\\wb-dienst.exe in the product folder and the fixed argument."""
    return f"\"[#{msi_id('datei', ANMELDUNG_ZIEL)}]\" {ANMELDUNG_ARGUMENT}"


# The version of the installed package (Entscheid des Orchestrators, 16.12.2026): one fixed REG_SZ through the table Registry, without an
# own action; it goes with the product at the uninstall. `wb pruefen` reads it (Paketstand). The key gets the list it inherits below
# HKLM\SOFTWARE: users read, only administrators and SYSTEM write (hergeleitet from the default rights, not measured); the package
# sets no own list.
VERSION_SCHLUESSEL = "SOFTWARE\\agent-workbench"
VERSION_NAME = "Version"
VERSION_WERT = "[ProductVersion]"
LOCALDUMPS_SCHLUESSEL = "SOFTWARE\\Microsoft\\Windows\\Windows Error Reporting\\LocalDumps\\"
REGISTRY_HKLM = "2"
KOMPONENTE_64BIT = 256
# The two own custom actions run the one program `wb-plattform.exe` from the product folder as SYSTEM, type 18 (an installed file as
# program) + 0x400 (deferred) + 0x800 (no impersonation); an exit other than 0 stops the installation. Both lie after InstallServices and
# before StartServices, and their conditions never hold together (decision of the orchestrator, 02.12.2026, points 1, 2 and 4):
# - `--einrichten --erst` only on a first installation: it creates the level and its folders with their descriptor, then does what
#   `--einrichten` does. No row of the MSI writes below %ProgramData%, so the level stands before anything is written into it. An
#   existing level with the mark of a kept level (EBENE_MARKE) it takes over after its full check, keeping the data, and makes the
#   missing folders; every other existing level is 71 (decision of the orchestrator, 18.12.2026; alt: 73 for every existing level).
# - `--einrichten` on an upgrade, a repair and a change, never on the removal: it only checks the existing level (a deviation is a code
#   and stops), creates halter.json if it is missing and sets the frame of each service (contract windows-einschluss, "Dienstrahmen").
# alt: one action `--einrichten` with the condition NOT REMOVE~="ALL". No library in Binary: the allowed names of Binary are none (Z12).
# Part B4 (contract, OPEN 42): two more rows around --erst, with its condition. The rollback action `--entfernen --rollback` stands right
# before --erst, so that the Windows Installer runs it when the installation fails at --erst or after it; it takes only what a run of
# --erst made that has not gone through (the mark `erst-offen` in the level). The commit action `--einrichten` right after --erst runs
# only when the installation went through and removes the mark, so that a later rollback never takes an installation. Both ignore their
# exit code (0x40): a rollback or a commit cannot stop the installer any more; the event of wb-plattform records the code.
EINRICHTEN_ZIEL = "bin/wb-plattform.exe"
# type 18 (an installed file as program) + 0x400 (in the script) + 0x800 (no impersonation); rollback + 0x100, commit + 0x200, each + 0x40
EINRICHTEN_TYP = "3090"
EINRICHTEN_ZURUECK_TYP = "3410"
EINRICHTEN_FERTIG_TYP = "3666"
EINRICHTEN_ERST_AKTION = "WbEinrichtenErst"
EINRICHTEN_ERST_ARGUMENT = "--einrichten --erst"
EINRICHTEN_ERST_BEDINGUNG = f"NOT Installed AND NOT {UPGRADE_EIGENSCHAFT}"
EINRICHTEN_ZURUECK_AKTION = "WbEinrichtenErstZurueck"
EINRICHTEN_ZURUECK_ARGUMENT = "--entfernen --rollback"
EINRICHTEN_FERTIG_AKTION = "WbEinrichtenErstFertig"
EINRICHTEN_FERTIG_ARGUMENT = "--einrichten"
EINRICHTEN_AKTION = "WbEinrichten"
EINRICHTEN_ARGUMENT = "--einrichten"
EINRICHTEN_BEDINGUNG = f"NOT REMOVE~=\"ALL\" AND (Installed OR {UPGRADE_EIGENSCHAFT})"
# The raise of the readers of halter\ and halter.json (decision of the orchestrator, 08.12.2026; contract modellweg, OPEN 55): the same
# rollback and commit action around --einrichten, with its condition and the types of part B4. The rollback action right before it
# runs when the update or the repair fails at --einrichten or after it, and lowers a place that this run raised (its mark in the level)
# back to the former list; the commit action right after it runs --einrichten again when the installation went through, which raises
# nothing then and removes the marks. alt: no rollback and no commit action around --einrichten.
EINRICHTEN_LESER_ZURUECK_AKTION = "WbEinrichtenZurueck"
EINRICHTEN_LESER_FERTIG_AKTION = "WbEinrichtenFertig"
# (action, argument, condition, Execute, Return, type) in the order of the sequence. alt: (action, argument, condition) of the two
# deferred rows, without the rollback and the commit action of --erst; then four rows, without the two around --einrichten
EINRICHTEN_AKTIONEN = (
    (EINRICHTEN_ZURUECK_AKTION, EINRICHTEN_ZURUECK_ARGUMENT, EINRICHTEN_ERST_BEDINGUNG, "rollback", "ignore", EINRICHTEN_ZURUECK_TYP),
    (EINRICHTEN_ERST_AKTION, EINRICHTEN_ERST_ARGUMENT, EINRICHTEN_ERST_BEDINGUNG, "deferred", "check", EINRICHTEN_TYP),
    (EINRICHTEN_FERTIG_AKTION, EINRICHTEN_FERTIG_ARGUMENT, EINRICHTEN_ERST_BEDINGUNG, "commit", "ignore", EINRICHTEN_FERTIG_TYP),
    (EINRICHTEN_LESER_ZURUECK_AKTION, EINRICHTEN_ZURUECK_ARGUMENT, EINRICHTEN_BEDINGUNG, "rollback", "ignore", EINRICHTEN_ZURUECK_TYP),
    (EINRICHTEN_AKTION, EINRICHTEN_ARGUMENT, EINRICHTEN_BEDINGUNG, "deferred", "check", EINRICHTEN_TYP),
    (EINRICHTEN_LESER_FERTIG_AKTION, EINRICHTEN_FERTIG_ARGUMENT, EINRICHTEN_BEDINGUNG, "commit", "ignore", EINRICHTEN_FERTIG_TYP))
EINRICHTEN_NACH = "InstallServices"
EINRICHTEN_VOR = "StartServices"
# OPEN 42 (b), decision of the orchestrator, 03.12.2026: the removal (msiexec /x, REMOVE~="ALL") runs wb-plattform.exe as SYSTEM, one
# of two rows, never on the removal of an upgrade (UPGRADINGPRODUCTCODE is set there): --entfernen takes lauf\, admin\ and the mark, the
# data of the holder stay; with the public property PURGE=1 (the switch of an administrator) --entfernen --alles takes also halter.json,
# the data of the holder, halter\ and the level, but only in an own level. Both stand after StopServices, so that wb-halter is stopped and
# its files are closed, and before DeleteServices, so that the account NT SERVICE\wb-halter still resolves to its SID (without it the
# folder halter\ cannot be proven own); RemoveFiles comes later, so the program is still there. Both ignore their exit code (0x40): a
# removal that cannot take the data must not stop the removal of the product; the event of wb-plattform records the code. Nothing of it
# runs back in a rollback (deleted data stay deleted). alt: no action of the removal.
ENTFERNEN_TYP = "3154"
ENTFERNEN_AKTION = "WbEntfernen"
ENTFERNEN_ARGUMENT = "--entfernen"
PURGE_EIGENSCHAFT = "PURGE"
ENTFERNEN_BEDINGUNG = f"REMOVE~=\"ALL\" AND NOT UPGRADINGPRODUCTCODE AND {PURGE_EIGENSCHAFT}<>\"1\""
ENTFERNEN_ALLES_AKTION = "WbEntfernenAlles"
ENTFERNEN_ALLES_ARGUMENT = "--entfernen --alles"
ENTFERNEN_ALLES_BEDINGUNG = f"REMOVE~=\"ALL\" AND NOT UPGRADINGPRODUCTCODE AND {PURGE_EIGENSCHAFT}=\"1\""
# PURGE is a secure public property (decision of the orchestrator, 03.12.2026, point 4): WiX 5 writes every <Property Secure="yes"> into
# the property SecureCustomProperties, so that the value of the command line reaches the server side of an elevated installation. The
# element has no Value (no default) and no search. Source of the form: WiX schema, element Property, attribute Secure
# (docs.firegiant.com/wix/schema/wxs/property). alt: PURGE not secure.
PURGE_SICHER = f"<Property Id=\"{PURGE_EIGENSCHAFT}\" Secure=\"yes\" />"
# (action, argument, condition, Execute, Return, type) in the order of the sequence, between ENTFERNEN_NACH and ENTFERNEN_VOR
ENTFERNEN_AKTIONEN = (
    (ENTFERNEN_AKTION, ENTFERNEN_ARGUMENT, ENTFERNEN_BEDINGUNG, "deferred", "ignore", ENTFERNEN_TYP),
    (ENTFERNEN_ALLES_AKTION, ENTFERNEN_ALLES_ARGUMENT, ENTFERNEN_ALLES_BEDINGUNG, "deferred", "ignore", ENTFERNEN_TYP))
ENTFERNEN_NACH = "StopServices"
ENTFERNEN_VOR = "DeleteServices"
# A126 (contract rust/spec/paket, "Weitere Zusagen der MSI"; contract rust/spec/gate, section 6.3 and OPEN 6): the MSI starts a program of
# the tree once, so that the real-time protection has seen it before a person waits. Today only the hook program wb-gate: copilot gives a
# tool call free when the hook does not answer within timeoutSec, and the first start of a new file took up to 10.3 s (A126). The action
# runs deferred as SYSTEM right after InstallFiles, on every action but the removal, with `--version` (no input, no file, rc 0), and
# ignores its exit code (0x40): a prestart that fails must not stop the installation. Type 18 + 0x400 + 0x800 + 0x40 = 3154.
# (target, action, argument); a row exists only when its file lies in the tree.
VORSTART = (("bin/wb-gate.exe", "WbVorstartGate", "--version"),)
VORSTART_TYP = "3154"
VORSTART_BEDINGUNG = "NOT REMOVE~=\"ALL\""
VORSTART_NACH = "InstallFiles"
VORSTART_VOR = "InstallFinalize"
# The product folder made and checked by an own small program (decision of the orchestrator, 05.12.2026, after finding W2; contract,
# addendum "Liste des Produktordners"). No custom action runs a program of the product folder for this (no type 18): a library that is
# no KnownDLL (vcruntime140.dll, fwpuclnt.dll) would come from that folder first. The program wb-ordner.exe (rust/crates/plattform,
# src/bin/wb-ordner.rs, built on its own with a static C runtime) lies in the table Binary and runs as type 2 (an EXE from Binary)
# + 0x400 (deferred) + 0x800 (no impersonation), as SYSTEM, only at a first installation:
# - `--anlegen` right before CreateFolders makes INSTALLFOLDER by handle from the drive down, with ORDNER_RECHTE given at its creation;
#   an existing folder, a missing parent or a parent another user could change stops the installation (return checked).
# - its rollback `--zurueck` right after it (+ 0x100, + 0x40: a rollback cannot stop anything) removes the folder only when it is
#   empty and carries exactly ORDNER_RECHTE. After, not before: the installer puts a rollback action into the rollback script when it
#   reaches it, so `--zurueck` is there only once `--anlegen` succeeded and never removes a folder `--anlegen` did not make (a folder
#   that `--anlegen` made and that fails its read-back it removes itself).
# - `--pruefen` right after InstallFiles and before the prestart of A126 checks owner and list of every entry, no reparse point and the
#   content against manifest.json with sha256 (return checked); it checks the result of the MSI and is no defence against a folder
#   written before: that defence is the stop on an existing folder.
# The folder reaches the deferred action in its command line: the Windows Installer formats the column Target of a deferred action
# when it writes the script (hergeleitet; VM case "Argument kommt an"); `"[INSTALLFOLDER]\"` keeps the trailing `\` of the property
# and closes the quote (two backslashes before a quote are one backslash for the rules of CommandLineToArgvW). No type-51 row with
# CustomActionData: an EXE never reads that property. Upgrade and repair run none of the three (decision of the orchestrator,
# 05.12.2026, point 5).
# - `--angleichen` right after InstallFiles, only at an upgrade (decision of the orchestrator, 08.12.2026, after the measurement of an
#   upgrade from a version with an inherited list in the Windows VM, 08.12.2026): CreateFolders sets ORDNER_RECHTE on the folder
#   alone, and the folders below keep the entries of the drive as a protected copy (Authenticated Users may change the programs).
#   The action sets the list of the folder and of every entry below it by handle, checks the tree, and checks every file of
#   manifest.json, whose sha256 it gets as its third argument from this build (the chain MSI -> manifest.json -> files; a user could
#   change manifest.json under the older version, and the installer does not replace a changed unversioned file). Below bin\ and lib\
#   it allows no entry manifest.json does not name (decision of the orchestrator, 18.12.2026, point 3): a library put there under the
#   older version stops the upgrade with 71 on both ways of ERSATZWEGE, since REINSTALLMODE=amus writes only the files of the MSI. A
#   version that drops a file of bin\ or lib\ must remove it before InstallFiles (a RemoveFile row), or its upgrade stops. Return
#   checked: a deviation stops the upgrade with its rollback. Repair runs none of the four.
ORDNER_PROGRAMM = "WbOrdner"
# Z12: the one allowed name of the table Binary is this program (decision of the orchestrator, 05.12.2026). alt: none.
BINARY_ERLAUBT = (ORDNER_PROGRAMM,)
ORDNER_TYP = "3074"
ORDNER_ZURUECK_TYP = "3394"
ORDNER_BEDINGUNG_ERST = EINRICHTEN_ERST_BEDINGUNG
ORDNER_ANLEGEN_AKTION = "WbOrdnerAnlegen"
ORDNER_ZURUECK_AKTION = "WbOrdnerAnlegenZurueck"
ORDNER_PRUEFEN_AKTION = "WbOrdnerPruefen"
ORDNER_ANGLEICHEN_AKTION = "WbOrdnerAngleichen"
# an upgrade: no product of this version (Installed), an older one found by its UpgradeCode
ORDNER_BEDINGUNG_UPGRADE = f"NOT Installed AND {UPGRADE_EIGENSCHAFT}"
ORDNER_ARGUMENT = "\"[INSTALLFOLDER]\\\""
# (action, argument, Execute, Return, type) of the rows before CreateFolders, in the order of the sequence
ORDNER_ANLEGEN_AKTIONEN = (
    (ORDNER_ANLEGEN_AKTION, "--anlegen " + ORDNER_ARGUMENT, "deferred", "check", ORDNER_TYP),
    (ORDNER_ZURUECK_AKTION, "--zurueck " + ORDNER_ARGUMENT, "rollback", "ignore", ORDNER_ZURUECK_TYP))
ORDNER_PRUEFEN = (ORDNER_PRUEFEN_AKTION, "--pruefen " + ORDNER_ARGUMENT, "deferred", "check", ORDNER_TYP)
SHA256_HEX = re.compile(r"^[0-9a-f]{64}$")


def ordner_angleichen(manifest_sha256):
    """The row (action, argument, Execute, Return, type) of `--angleichen` with the sha256 of manifest.json of this build (64 hex digits
    in lower case, as wb-ordner reads them); ValueError (code, detail) for another text."""
    if not isinstance(manifest_sha256, str) or not SHA256_HEX.match(manifest_sha256):
        raise ValueError(("wxs_manifest_sha256", repr(manifest_sha256)))
    return (ORDNER_ANGLEICHEN_AKTION, f"--angleichen {ORDNER_ARGUMENT} {manifest_sha256}", "deferred", "check", ORDNER_TYP)


# The way to replace the files of the older version at an upgrade (decision of the orchestrator, 08.12.2026, after the measurement in
# the Windows VM): `reinstallmode` (default) sets the property REINSTALLMODE to `amus` (a: every file is replaced), so the upgrade
# writes every file of the MSI; measured, only this way replaces a changed older tree. `keiner` stays as a switch for measurements: it
# keeps the rule of the installer, which leaves a versioned file of a higher version and a changed unversioned file; the upgrade then
# stops (--angleichen with ordner.hash, or error 2753 when an action names the left file). RemoveExistingProducts before
# InstallInitialize is no way: that order failed with 0xC0000135 (UPGRADE_FOLGE).
ERSATZWEGE = {"keiner": None, "reinstallmode": "amus"}
ERSATZWEG_VORGABE = "reinstallmode"
ORDNER_ANLEGEN_VOR = "CreateFolders"
ORDNER_ANLEGEN_NACH = "InstallInitialize"
ORDNER_PRUEFEN_NACH = "InstallFiles"
ORDNER_PRUEFEN_VOR = "InstallFinalize"
# The imports of wb-ordner.exe: KnownDLLs (HKLM\SYSTEM\CurrentControlSet\Control\Session Manager\KnownDLLs) and exactly one API set, a
# fixed list without a pattern, measured on the msvc build with llvm-objdump -p (contract, addendum "Liste des Produktordners"). A DLL
# outside it is red and goes to the orchestrator as a finding, never silently into this list. The C runtime is static: vcruntime140.dll
# is red too. The one entry outside the KnownDLLs, api-ms-win-core-synch-l1-2-0.dll (decision of the orchestrator, 05.12.2026): names of
# API sets are virtual; the loader resolves them through the ApiSetSchema (here to kernelbase.dll, a KnownDLL) and never searches them
# in the folder of the program (hergeleitet from the Windows documentation on API sets). The Rust std needs WaitOnAddress and
# WakeByAddressAll from it. No other api-ms-win-* name; a VM case with Process Monitor checks that no file of this name is touched
# outside System32 (if one is, this exception falls). alt: advapi32.dll, kernel32.dll, ntdll.dll only.
ORDNER_PROGRAMM_IMPORTE = frozenset(("advapi32.dll", "api-ms-win-core-synch-l1-2-0.dll", "kernel32.dll", "ntdll.dll"))


def ordnerprogramm_pruefen(pfad):
    """Problems (code, reason, detail) of the program wb-ordner.exe for the table Binary: ordner_pe_form (no readable PE32+),
    ordner_import (a DLL outside ORDNER_PROGRAMM_IMPORTE, also one of the C runtime), ordner_ladeflag (DependentLoadFlags is not 0x800),
    crt_ohne_dynamic_base, crt_ohne_nx_compat, crt_ohne_high_entropy_va (the flag is missing from DllCharacteristics; table PE_MERKMALE,
    the codes of crt_pruefen), attrappe_im_programm (the marker of the stand-in). A file that is no PE32+ or whose optional header is too
    short is ordner_pe_form, as crt_pe_form in crt_pruefen."""
    try:
        with open(pfad, "rb") as f:
            roh = f.read()
        namen = pe_importe(roh)
        art, wert = pe_ladeflag(roh)
        merkmale = pe_merkmale(roh)
    except (OSError, ValueError) as e:
        return [("ordner_pe_form", "wb-ordner ist keine lesbare PE32+-Datei", f"{pfad}: {e}")]
    probleme = [("ordner_import", "wb-ordner importiert eine DLL ausserhalb der festen Liste", f"{pfad}: {n}")
                for n in sorted(namen) if n not in ORDNER_PROGRAMM_IMPORTE]
    if art != "ok" or wert != LADEFLAG_PFLICHT:
        probleme.append(("ordner_ladeflag", "DependentLoadFlags von wb-ordner ist nicht 0x800", f"{pfad}: {art} {wert}"))
    probleme += pe_merkmale_probleme(pfad, merkmale)
    probleme += attrappe_pruefen([pfad])
    return probleme


def ordner_tor_aktionen(manifest_sha256):
    """The rows of the product folder the gate expects; with a sha256 of another form the row of --angleichen keeps that text, so the
    gate stays red against every built row (fail closed)."""
    try:
        angleichen = ordner_angleichen(manifest_sha256)
    except ValueError:
        angleichen = (ORDNER_ANGLEICHEN_AKTION, f"--angleichen {ORDNER_ARGUMENT} {manifest_sha256!r} (ungueltig)", "deferred", "check",
                      ORDNER_TYP)
    return ORDNER_ANLEGEN_AKTIONEN + (angleichen, ORDNER_PRUEFEN)


def msi_guid(art, schluessel):
    import uuid
    return "{" + str(uuid.uuid5(uuid.NAMESPACE_URL, GUID_PRAEFIX + art + ":" + schluessel)).upper() + "}"


def msi_id(art, schluessel):
    """An identifier of the MSI tables (at most 72 characters): a letter of the kind and 24 hex digits of the stable GUID."""
    return art[0].upper() + "_" + msi_guid(art, schluessel).strip("{}").replace("-", "")[:24]


def msi_dateiname(version):
    return f"wb-{version}-windows-x64-unsigniert.msi"


def wix_datei(ziel):
    """True if a target is a file of WiX (promise Z12): a folder `wix` on the way, or a name of WIX_NAME."""
    teile = ziel.lower().split("/")
    return "wix" in teile[:-1] or bool(WIX_NAME.match(teile[-1]))


def wxs_text(version, dateien, localdumps, *, manifest_sha256, ersatzweg=ERSATZWEG_VORGABE):
    """The source `.wxs` of the MSI for WiX 5 from the staged files `dateien` [(target, art)], without manifest.json, and the keys of
    localdumps.txt `localdumps`; ValueError (code, detail) on a target that breaks the rules. Every file has its own component with a GUID
    from its path; manifest.json is the last file (its own medium 2, so its sequence follows every file of medium 1, the merge module too).
    Sources and the merge module come from the preprocessor variables `Stufe` and `MergeModul` (`wix build -d Stufe=… -d MergeModul=…`).
    A program of DIENSTE gets ServiceInstall and ServiceControl in its component; the keys of LocalDumps and the event sources lie in two
    components of their own; with bin/wb-plattform.exe come the custom actions `--einrichten --erst` and `--einrichten` (part B3) and
    the rollback and the commit action of `--erst` (part B4). Nothing lies below %ProgramData%: --einrichten --erst creates the level. The
    product folder gets its protected list ORDNER_RECHTE in a component of its own (decision of the orchestrator, 05.12.2026).
    `manifest_sha256` is the sha256 of manifest.json of the build (the third argument of --angleichen), `ersatzweg` a key of
    ERSATZWEGE."""
    from xml.sax.saxutils import quoteattr
    gesehen = set()
    for ziel, art in dateien:
        if (art == "dienst") != (ziel in DIENSTE):
            raise ValueError(("wxs_dienst", f"{ziel} {art}"))
        if ziel == "manifest.json" or ziel.lower() in gesehen:
            raise ValueError(("wxs_doppelt", ziel))
        gesehen.add(ziel.lower())
        if (not re.match(r"^[a-z0-9._-]+(/[a-z0-9._-]+)*$", ziel) or len(ziel) > 200
                or any(seg in (".", "..") or seg.endswith(".") for seg in ziel.split("/"))):
            raise ValueError(("wxs_pfad", ziel))
        if wix_datei(ziel):
            raise ValueError(("wxs_wix_datei", ziel))
        if art not in ("programm", "dienst", "daten", "lizenz"):
            raise ValueError(("wxs_art", f"{ziel} {art}"))
    if not VERSION_MSI.match(version):
        raise ValueError(("wxs_version", version))
    if ersatzweg not in ERSATZWEGE:
        raise ValueError(("wxs_ersatzweg", repr(ersatzweg)))
    ordner_aktionen = ORDNER_ANLEGEN_AKTIONEN + (ordner_angleichen(manifest_sha256), ORDNER_PRUEFEN)
    for schluessel in localdumps:
        if not LOCALDUMPS_ZEILE.match(schluessel + " extern") or localdumps.count(schluessel) > 1:
            raise ValueError(("wxs_localdumps", schluessel))
    baum = {}
    for ziel, _ in sorted(dateien):
        knoten = baum
        for seg in ziel.split("/")[:-1]:
            knoten = knoten.setdefault(seg + "/", {})
        knoten[ziel] = None
    komponenten = []
    zeilen = []

    def komponente(ziel, einzug, disk=None):
        cid = msi_id("komponente", ziel.lower())
        komponenten.append(cid)
        quelle = "$(var.Stufe)\\" + ziel.replace("/", "\\")
        zeilen.append(f"{einzug}<Component Id=\"{cid}\" Guid=\"{msi_guid('komponente', ziel.lower())}\"" + (f" DiskId=\"{disk}\"" if disk else "") + ">")
        zeilen.append(f"{einzug}  <File Id=\"{msi_id('datei', ziel.lower())}\" Source={quoteattr(quelle)} KeyPath=\"yes\" />")
        if ziel in DIENSTE:
            name, start, abhaengig, argumente = DIENSTE[ziel]
            zeilen.append(f"{einzug}  <ServiceInstall Id=\"{msi_id('installation', name)}\" Name=\"{name}\" DisplayName=\"{name}\" Type=\"ownProcess\""
                          f" Start=\"{start}\" ErrorControl=\"normal\" Vital=\"yes\""
                          + (f" Account=\"{dienst_konto(name)}\"" if dienst_konto(name) else "")
                          + (f" Arguments={quoteattr(argumente)}" if argumente else "")
                          + (">" if abhaengig else " />"))
            for dienst in abhaengig:
                zeilen.append(f"{einzug}    <ServiceDependency Id=\"{dienst}\" />")
            if abhaengig:
                zeilen.append(f"{einzug}  </ServiceInstall>")
            start = "" if name in DIENST_OHNE_START else " Start=\"install\""
            zeilen.append(f"{einzug}  <ServiceControl Id=\"{msi_id('steuerung', name)}\" Name=\"{name}\"{start} Stop=\"both\""
                          " Remove=\"uninstall\" Wait=\"yes\" />")
        zeilen.append(f"{einzug}</Component>")

    def registry_komponente(schluessel, werte, einzug):
        """A component of its own below the product folder with the values [(key, name, type, value)] of HKLM (type `integer` or
        `expandable`); the first is the key path."""
        cid = msi_id("komponente", "registry:" + schluessel)
        komponenten.append(cid)
        zeilen.append(f"{einzug}<Component Id=\"{cid}\" Guid=\"{msi_guid('komponente', 'registry:' + schluessel)}\">")
        for i, (pfad, name, typ, wert) in enumerate(werte):
            zeilen.append(f"{einzug}  <RegistryValue Id=\"{registry_id(pfad, name)}\" Root=\"HKLM\" Key={quoteattr(pfad)}"
                          f" Name=\"{name}\" Type=\"{typ}\" Value={quoteattr(wert)}" + (" KeyPath=\"yes\"" if i == 0 else "") + " />")
        zeilen.append(f"{einzug}</Component>")

    def ordner(knoten, pfad, einzug):
        for name in sorted(knoten):
            if name.endswith("/"):
                unter = pfad + name
                zeilen.append(f"{einzug}<Directory Id=\"{msi_id('ordner', unter.lower())}\" Name={quoteattr(name[:-1])}>")
                ordner(knoten[name], unter, einzug + "  ")
                zeilen.append(f"{einzug}</Directory>")
            else:
                komponente(name, einzug)

    kopf = [
        "<?xml version=\"1.0\" encoding=\"utf-8\"?>",
        "<!-- Written by rust/paket/bau.py wxs (contract rust/spec/paket, part B, \"MSI-Bau mit WiX 5.0.2\"); do not edit. -->",
        "<Wix xmlns=\"http://wixtoolset.org/schemas/v4/wxs\">",
        f"  <Package Name=\"{INSTALLORDNER}\" Manufacturer=\"{INSTALLORDNER}\" Version=\"{version}\" Language=\"1033\" Scope=\"perMachine\""
        f" InstallerVersion=\"500\" UpgradeCode=\"{msi_guid('upgrade', 'windows-x64')}\" ProductCode=\"{msi_guid('produkt', version)}\">",
        f"    <MajorUpgrade Schedule=\"{UPGRADE_FOLGE}\" DowngradeErrorMessage=\"A newer version of {INSTALLORDNER} is installed.\" />",
        f"    <Property Id=\"{EBENE_EIGENSCHAFT}\">",
        f"      <DirectorySearch Id=\"{EBENE_SUCHE}\" Path={quoteattr(EBENE_SUCHPFAD)} Depth=\"0\" AssignToProperty=\"yes\" />",
        "    </Property>",
        f"    <Property Id=\"{EBENE_MARKE_EIGENSCHAFT}\">",
        f"      <DirectorySearch Id=\"{EBENE_MARKE_SUCHE}\" Path={quoteattr(EBENE_MARKE_SUCHPFAD)} Depth=\"0\" AssignToProperty=\"yes\" />",
        "    </Property>",
        f"    <Launch Condition={quoteattr(EBENE_BEDINGUNG)} Message={quoteattr(EBENE_MELDUNG)} />",
    ]
    for eigenschaft, suche, pfad in ORDNER_SUCHEN:
        kopf += [f"    <Property Id=\"{eigenschaft}\">",
                 f"      <DirectorySearch Id=\"{suche}\" Path={quoteattr(pfad)} Depth=\"0\" AssignToProperty=\"yes\" />",
                 "    </Property>"]
    kopf += [
        f"    <Launch Condition={quoteattr(ORDNER_BEDINGUNG)} Message={quoteattr(ORDNER_MELDUNG)} />",
        f"    {PURGE_SICHER}",
    ]
    if ERSATZWEGE[ersatzweg]:
        kopf.append(f"    <Property Id=\"REINSTALLMODE\" Value=\"{ERSATZWEGE[ersatzweg]}\" />")
    kopf += [
        # the product folder by the program of the table Binary (decision of the orchestrator, 05.12.2026), at every build
        f"    <Binary Id=\"{ORDNER_PROGRAMM}\" SourceFile=\"$(var.OrdnerProgramm)\" />",
    ]
    kopf += [f"    <CustomAction Id=\"{aktion}\" BinaryRef=\"{ORDNER_PROGRAMM}\" ExeCommand={quoteattr(argument)}"
             f" Execute=\"{ausfuehrung}\" Impersonate=\"no\" Return=\"{rueckgabe}\" />"
             for aktion, argument, ausfuehrung, rueckgabe, _ in ordner_aktionen]
    if any(ziel == EINRICHTEN_ZIEL for ziel, _ in dateien):
        kopf += [f"    <CustomAction Id=\"{aktion}\" FileRef=\"{msi_id('datei', EINRICHTEN_ZIEL)}\" ExeCommand={quoteattr(argument)}"
                 f" Execute=\"{ausfuehrung}\" Impersonate=\"no\" Return=\"{rueckgabe}\" />"
                 for aktion, argument, _, ausfuehrung, rueckgabe, _ in EINRICHTEN_AKTIONEN + ENTFERNEN_AKTIONEN]
    # --anlegen first, then its rollback (only a folder --anlegen made gets the rollback), both before CreateFolders;
    # --angleichen right after InstallFiles (upgrade), --pruefen right after it (first installation)
    folge = [f"      <Custom Action=\"{ORDNER_ANLEGEN_AKTION}\" Before=\"{ORDNER_ZURUECK_AKTION}\" Condition={quoteattr(ORDNER_BEDINGUNG_ERST)} />",
             f"      <Custom Action=\"{ORDNER_ZURUECK_AKTION}\" Before=\"{ORDNER_ANLEGEN_VOR}\" Condition={quoteattr(ORDNER_BEDINGUNG_ERST)} />",
             f"      <Custom Action=\"{ORDNER_ANGLEICHEN_AKTION}\" After=\"{ORDNER_PRUEFEN_NACH}\" Condition={quoteattr(ORDNER_BEDINGUNG_UPGRADE)} />",
             f"      <Custom Action=\"{ORDNER_PRUEFEN_AKTION}\" After=\"{ORDNER_ANGLEICHEN_AKTION}\" Condition={quoteattr(ORDNER_BEDINGUNG_ERST)} />"]
    if any(ziel == EINRICHTEN_ZIEL for ziel, _ in dateien):
        for nach, aktionen in ((EINRICHTEN_NACH, EINRICHTEN_AKTIONEN), (ENTFERNEN_NACH, ENTFERNEN_AKTIONEN)):
            vorher = nach
            for aktion, _, bedingung, *_ in aktionen:
                folge.append(f"      <Custom Action=\"{aktion}\" After=\"{vorher}\" Condition={quoteattr(bedingung)} />")
                vorher = aktion
    # A126: the prestart of each program of VORSTART that lies in the tree, after InstallFiles and after the check of the folder
    # (alt: After="InstallFiles")
    for ziel, aktion, argument in VORSTART:
        if any(z == ziel for z, _ in dateien):
            kopf.append(f"    <CustomAction Id=\"{aktion}\" FileRef=\"{msi_id('datei', ziel)}\" ExeCommand={quoteattr(argument)}"
                        " Execute=\"deferred\" Impersonate=\"no\" Return=\"ignore\" />")
            folge.append(f"      <Custom Action=\"{aktion}\" After=\"{ORDNER_PRUEFEN_AKTION}\" Condition={quoteattr(VORSTART_BEDINGUNG)} />")
    if folge:
        kopf += ["    <InstallExecuteSequence>"] + folge + ["    </InstallExecuteSequence>"]
    kopf += [
        "    <Media Id=\"1\" Cabinet=\"programme.cab\" EmbedCab=\"yes\" />",
        "    <Media Id=\"2\" Cabinet=\"manifest.cab\" EmbedCab=\"yes\" />",
        "    <StandardDirectory Id=\"ProgramFiles64Folder\">",
        f"      <Directory Id=\"INSTALLFOLDER\" Name=\"{INSTALLORDNER}\">",
    ]
    zeilen.extend(kopf)
    cid = msi_id("komponente", ORDNER_RECHTE_SCHLUESSEL)
    komponenten.append(cid)
    zeilen += [f"        <Component Id=\"{cid}\" Guid=\"{msi_guid('komponente', ORDNER_RECHTE_SCHLUESSEL)}\">",
               "          <CreateFolder>",
               f"            <PermissionEx Sddl={quoteattr(ORDNER_RECHTE)} />",
               "          </CreateFolder>",
               # the empty product folder goes at the uninstall (Entscheid des Orchestrators, 16.12.2026): one row of RemoveFile
               # (FileName empty, DirProperty INSTALLFOLDER, InstallMode 2), no own action; alt: the empty folder stayed (measured)
               f"          <RemoveFolder Id=\"{msi_id('entfernen', ORDNER_RECHTE_SCHLUESSEL)}\" On=\"uninstall\" />",
               "        </Component>"]
    ordner(baum, "", "        ")
    komponente("manifest.json", "        ", disk=2)
    if localdumps:
        registry_komponente("localdumps", [(LOCALDUMPS_SCHLUESSEL + s, "DumpCount", "integer", "0") for s in localdumps], "        ")
    quellen = []
    for q in EREIGNISQUELLEN:
        quellen.append((EREIGNIS_SCHLUESSEL + q, "TypesSupported", "integer", EREIGNIS_TYPEN))
        # WiX writes `#%` before an expandable value; the table holds ereignis_meldungsdatei()
        quellen.append((EREIGNIS_SCHLUESSEL + q, "EventMessageFile", "expandable", EREIGNIS_MELDUNGSDATEI))
    registry_komponente("ereignisquellen", quellen, "        ")
    registry_komponente("version", [(VERSION_SCHLUESSEL, VERSION_NAME, "string", VERSION_WERT)], "        ")
    if any(ziel == ANMELDUNG_ZIEL for ziel, _ in dateien):
        registry_komponente("anmeldung", [(ANMELDUNG_SCHLUESSEL, ANMELDUNG_NAME, "string", anmeldung_wert())], "        ")
    zeilen.append("        <Merge Id=\"VCRedist\" SourceFile=\"$(var.MergeModul)\" DiskId=\"1\" Language=\"0\" />")
    zeilen.append("      </Directory>")
    zeilen.append("    </StandardDirectory>")
    zeilen.append(f"    <Feature Id=\"Programme\" Title=\"{INSTALLORDNER}\" Level=\"1\">")
    for cid in komponenten:
        zeilen.append(f"      <ComponentRef Id=\"{cid}\" />")
    zeilen.append("      <MergeRef Id=\"VCRedist\" />")
    zeilen.append("    </Feature>")
    zeilen.append("  </Package>")
    zeilen.append("</Wix>")
    return "\n".join(zeilen) + "\n"


VERSION_MSI = re.compile(r"^(0|[1-9][0-9]{0,2})\.(0|[1-9][0-9]{0,2})\.(0|[1-9][0-9]{0,4})$")


def baum_dateien(stufe):
    return sorted(os.path.relpath(os.path.join(w, f), stufe).replace(os.sep, "/") for w, _, fs in os.walk(stufe) for f in fs)


def stufe_lesen(ref, stufe, version, geruest=False):
    """The staged tree of step 4 and its manifest.json of step 6: [(target, art)] of every file but the manifest. The tree holds exactly
    the files of the manifest and the manifest itself (`paket.wxs_baum`), the manifest passes the contract (with --geruest the code
    pflichtdatei_fehlt is allowed) and names the platform windows-x64 and the version of the build (`paket.wxs_manifest`)."""
    pfad = os.path.join(stufe, "manifest.json")
    if not os.path.isfile(pfad):
        fehler("paket.wxs_manifest", "manifest.json fehlt im gestuften Baum", [pfad])
    with open(pfad, "rb") as f:
        roh = f.read()
    code = ref.manifest_code(roh)
    if code and not (geruest and code == "pflichtdatei_fehlt"):
        fehler(f"paket.{code}", "Manifest verletzt den Vertrag", [pfad])
    m = json.loads(roh)
    if m["plattform"] != WINDOWS or m["version"] != version:
        fehler("paket.wxs_manifest", "Manifest nennt eine andere Plattform oder Version", [f"{m['plattform']} {m['version']}"])
    if m["bau"] == "test" and not geruest:
        fehler("paket.wxs_manifest", "Manifest eines Testbaus ohne --geruest", [pfad])
    erwartet = sorted(d["pfad"] for d in m["dateien"])
    da = [p for p in baum_dateien(stufe) if p != "manifest.json"]
    if da != erwartet:
        fehler("paket.wxs_baum", "Baum und Manifest nennen nicht dieselben Dateien",
               [f"nur im Baum: {p}" for p in sorted(set(da) - set(erwartet))] + [f"nur im Manifest: {p}" for p in sorted(set(erwartet) - set(da))])
    for d in m["dateien"]:
        if sha256_datei(os.path.join(stufe, d["pfad"])) != d["sha256"]:
            fehler("paket.wxs_baum", "sha256 einer Datei weicht vom Manifest ab", [d["pfad"]])
    return [(d["pfad"], d["art"]) for d in m["dateien"]]


def befehl_stufen_windows(a):
    """Steps 4 to 6 for Windows: stage exactly the files of the positive list at their targets, write manifest.json (bau `auslieferung`,
    with --geruest `test`: missing sources and the lines with a foreign source are left out). Sources: `bin:` from --bindir
    (`<program>.exe`), or from --bindir-gnu for a program whose target is x86_64-pc-windows-gnu (PROGRAMM_ZIELE), `datei:` from the
    work tree, `erzeugt:sbom` from the SBOMs of `./gates.sh licenses`, `fremd:` from --fremd (the file at its target path, its sha256 as
    in the line). Exit 65 without --bindir-gnu while a program has the target gnu (bindir_gnu_fehlt), and also with --geruest for a
    missing service of DIENSTE (dienst_fehlt) or a missing own program (programm_fehlt): a scaffold leaves out only the lines fremd:.
    After the copy, `crt_pruefen` runs over the staged programs as in the MSI build (befehl_msi, same function, same program names;
    Entscheid des Orchestrators, 12.12.2026), before the manifest. A problem gives exit 65 with paket.<code> and removes the stage, so
    no green stage stays behind (the authz.dll of the VM showed up only in the MSI build)."""
    ref = referenz_laden(a.rust)
    vorgaben = vorgaben_muster_laden(ref)  # fail closed before anything is staged (A163)
    merkmale = []
    if a.geruest:
        merkmale = ["geruest"]
    probleme = lieferliste_pruefen(a.rust, WINDOWS)
    if probleme:
        fehler(f"paket.{probleme[0][0]}", probleme[0][1], [f"{c}: {d}" for c, _, d in probleme])
    positiv = positiv_zeilen(lesen(os.path.join(a.rust, "paket", WINDOWS, "lieferumfang.txt")))
    if any(q.startswith("fremd") for _, _, q in positiv) and not a.geruest:
        probleme = fremd_pruefen(a.rust, WINDOWS)
        if probleme:
            fehler(f"paket.fremd_{probleme[0][0]}", "foreign files of the positive list have not passed their check (bau.py fremd)",
                   [f"{c}: {g}: {d}" for c, g, d in probleme])
    # the target of every program (PROGRAMM_ZIELE) before anything is staged: --bindir for msvc, --bindir-gnu for gnu, never a file
    # of the other folder. A program with the target gnu makes --bindir-gnu mandatory, also with --geruest (fail closed in the build,
    # not at the installation)
    ziele = {}
    for _, ziel, q in positiv:
        if q.startswith("bin:"):
            try:
                ziele[ziel] = programm_ziel(q.split(":")[2])
            except (OSError, SyntaxError, AttributeError) as e:
                fehler("paket.ziel_unbekannt", "Ziel des Programms nicht lesbar (paket/kreuzbau-crates.py)", [f"{q}: {e}"], 70)
            if ziele[ziel] not in (ZIEL_MSVC, ZIEL_GNU):
                fehler("paket.ziel_unbekannt", "Ziel des Programms ist weder msvc noch gnu", [f"{q}: {ziele[ziel]}"])
    gnu = [f"{ziel} <- {q}" for _, ziel, q in positiv if ziele.get(ziel) == ZIEL_GNU]
    if gnu and not a.bindir_gnu:
        fehler("paket.bindir_gnu_fehlt", "--bindir-gnu fehlt, die Positivliste nennt ein Programm mit dem Ziel gnu", gnu)
    behalten, fehlend = [], []
    for art, ziel, q in positiv:
        if q.startswith("bin:"):
            ordner = a.bindir_gnu if ziele[ziel] == ZIEL_GNU else a.bindir
            quelle = os.path.join(ordner, q.split(":")[2] + ".exe")
        elif q.startswith("datei:"):
            quelle = os.path.join(a.rust, q[len("datei:"):])
        elif q.startswith("eigen:"):
            quelle = os.path.join(a.rust, eigen_teile(q)[0])
        elif q == "erzeugt:sbom":
            quelle = q
        elif q.startswith("fremd:") and a.fremd and not a.geruest:
            quelle = os.path.join(a.fremd, ziel)
        else:
            quelle = None
        if quelle is None or (quelle != "erzeugt:sbom" and not os.path.isfile(quelle)):
            fehlend.append((art, ziel, q))
        else:
            behalten.append((art, ziel, q, quelle))
    if fehlend and not a.geruest:
        fehler("paket.quelle_fehlt", "Quelle fehlt", [f"{ziel} <- {q}" for _, ziel, q in fehlend])
    # also with --geruest: every service of DIENSTE and every own program (source bin:) lies in the stage. Without a service the MSI
    # has no ServiceInstall for it and the installation ends with 1603; in a scaffold only the lines fremd: may stay away
    gestuft = {ziel: art for art, ziel, _, _ in behalten}
    dienst_fehlt = sorted(z for z in DIENSTE if gestuft.get(z) != "dienst")
    if dienst_fehlt:
        fehler("paket.dienst_fehlt", "Dienst fehlt in der Stufe", [f"{z} ({DIENSTE[z][0]})" for z in dienst_fehlt])
    programm_fehlt = [f"{ziel} <- {q}" for _, ziel, q in fehlend if q.startswith("bin:")]
    if programm_fehlt:
        fehler("paket.programm_fehlt", "Programm fehlt in der Stufe", programm_fehlt)
    crates = sorted({q.split(":")[1] for _, _, q, _ in behalten if q.startswith("bin:")})
    zeilen = stueckliste(a.rust, crates)
    if not zeilen:
        fehler("paket.stueckliste_form", "the bill of materials is empty")
    fremde = fremd_komponenten(a.rust, WINDOWS, [(art, ziel, q) for art, ziel, q, _ in behalten])
    shutil.rmtree(a.stufe, ignore_errors=True)
    os.makedirs(a.stufe)
    for art, ziel, q, quelle in behalten:
        ziel_pfad = os.path.join(a.stufe, *ziel.split("/"))
        os.makedirs(os.path.dirname(ziel_pfad), exist_ok=True)
        if q == "erzeugt:sbom":
            with open(ziel_pfad, "wb") as f:
                f.write(sbom_schreiben(zeilen, a.version, fremde))
        else:
            shutil.copyfile(quelle, ziel_pfad)
            if q.startswith("fremd:") and sha256_datei(ziel_pfad) != q.split(":")[3]:
                fehler("paket.fremd_sha", "sha256 der Fremddatei weicht von der Zeile ab", [ziel])
            if q.startswith("eigen:") and sha256_datei(ziel_pfad) != eigen_teile(q)[1]:
                fehler("paket.eigen_sha", "sha256 der eigenen Datei weicht von der Zeile ab", [ziel])
    # the C runtime of the staged programs, the same check as befehl_msi before WiX (same function, same program names); a red file
    # leaves no stage behind, not even without manifest (Entscheid des Orchestrators, 12.12.2026)
    paare = lieferprogramme_mit_namen(a.rust, a.stufe, [(ziel, art) for art, ziel, _, _ in behalten])
    probleme = crt_pruefen([p for p, _ in paare], [n for _, n in paare])
    if probleme:
        shutil.rmtree(a.stufe, ignore_errors=True)
        fehler(f"paket.{probleme[0][0]}", probleme[0][1], [f"{c}: {d}" for c, _, d in probleme])
    # A163: nothing private in a file or a path of the stage (the strings of the programs in both forms); a red stage is removed
    vorgaben_erzwingen(ref, a.stufe, vorgaben, stufe_entfernen=True)
    arten = {ziel: art for art, ziel, _, _ in behalten}
    baum = baum_dateien(a.stufe)
    manifest = {
        "fassung": 1, "paket": "werkbank", "version": a.version, "plattform": WINDOWS,
        "bau": "test" if a.geruest else "auslieferung", "merkmale": merkmale,
        "dateien": [{"pfad": rel, "groesse": os.path.getsize(os.path.join(a.stufe, rel)),
                     "sha256": sha256_datei(os.path.join(a.stufe, rel)), "art": arten[rel]} for rel in baum],
        "bibliotheken": len(zeilen),
    }
    roh = (json.dumps(manifest, indent=1) + "\n").encode()
    code = ref.manifest_code(roh)
    if code and not (a.geruest and code == "pflichtdatei_fehlt"):
        fehler(f"paket.{code}", "Manifest verletzt den Vertrag")
    with open(os.path.join(a.stufe, "manifest.json"), "wb") as f:
        f.write(roh)
    print(json.dumps({"version": a.version, "geruest": a.geruest, "dateien": len(baum), "bibliotheken": len(zeilen),
                      "fehlend": [{"ziel": ziel, "quelle": q} for _, ziel, q in fehlend], "manifest_code": code or "gueltig"}))
    return 0


def localdumps_schluessel(rust):
    """The keys of paket/windows-x64/localdumps.txt in their order (also the lines `extern`); exit 65 if the list is red against the
    positive list (same check as `lieferliste`)."""
    kern = os.path.join(rust, "paket", WINDOWS)
    text, positiv = fremd_lesen_datei(os.path.join(kern, "localdumps.txt")), fremd_lesen_datei(os.path.join(kern, "lieferumfang.txt"))
    if text is None or positiv is None:
        fehler("paket.localdumps_fehlt", "LocalDumps-Liste oder Positivliste fehlt", [f"paket/{WINDOWS}/localdumps.txt"])
    probleme = localdumps_pruefen(text, positiv_zeilen(positiv))
    if probleme:
        fehler(f"paket.{probleme[0][0]}", probleme[0][1], [f"{c}: {d}" for c, _, d in probleme])
    return [z.split()[0] for z in text.split("\n") if z.strip() and not z.startswith("#")]


def manifest_sha256(stufe):
    """The sha256 of manifest.json of the staged tree `stufe` (hex, lower case); exit 65 when it is missing."""
    try:
        with open(os.path.join(stufe, "manifest.json"), "rb") as f:
            return hashlib.sha256(f.read()).hexdigest()
    except OSError:
        fehler("paket.manifest_fehlt", "manifest.json fehlt in der Stufe", [os.path.join(stufe, "manifest.json")])


def wxs_dienste_fehlend(text):
    """The services of DIENSTE that the source `text` does not install exactly once (element ServiceInstall with their name), sorted.
    The commands wxs and msi stop on any (fail closed in the build, not with 1603 at the installation)."""
    import xml.etree.ElementTree as ET
    namen = [e.get("Name") for e in ET.fromstring(text.encode()).iter("{http://wixtoolset.org/schemas/v4/wxs}ServiceInstall")]
    return sorted(name for name, _, _, _ in DIENSTE.values() if namen.count(name) != 1)


def wxs_erzeugen(a, dateien):
    """The source of the MSI from the staged files `dateien`; exit 65 if wxs_text refuses them or a service of DIENSTE gets no
    ServiceInstall."""
    try:
        text = wxs_text(a.version, dateien, localdumps_schluessel(a.rust), manifest_sha256=manifest_sha256(a.stufe),
                        ersatzweg=a.ersatzweg)
    except ValueError as e:
        fehler(f"paket.{e.args[0][0]}", "Quelldatei der MSI nicht erzeugbar", [e.args[0][1]])
    fehlend = wxs_dienste_fehlend(text)
    if fehlend:
        fehler("paket.wxs_dienst_fehlt", "Quelldatei der MSI installiert nicht jeden Dienst", fehlend)
    return text


def befehl_wxs(a):
    ref = referenz_laden(a.rust)
    dateien = stufe_lesen(ref, a.stufe, a.version, a.geruest)
    text = wxs_erzeugen(a, dateien)
    with open(a.aus, "w", encoding="utf-8", newline="\n") as f:
        f.write(text)
    print(a.aus)
    return 0


def mergemodul_lesen(rust):
    """The one line of paket/windows-x64/merge-module.txt as a dict; exit 65 if the list is red (same check as `lieferliste`)."""
    text = lesen(os.path.join(rust, "paket", WINDOWS, "merge-module.txt"))
    probleme = merge_modul_pruefen(text)
    if probleme:
        fehler(f"paket.{probleme[0][0]}", probleme[0][1], [probleme[0][2]])
    m = MERGE_MODUL_ZEILE.match([z for z in text.split("\n") if z.strip() and not z.startswith("#")][0])
    return {"name": m.group(1), "paket": m.group(2), "fassung": m.group(3), "paket_sha256": m.group(4), "pfad": m.group(5),
            "msm_sha256": m.group(7)}


def mergemodul_auspacken(zeile, paket, ziel):
    """Checks the sha256 of the package (vsix) and of the merge module in it against merge-module.txt and writes the unchanged module
    to `ziel`. Problems: (code, detail); codes mergemodul_paket_sha, mergemodul_nicht_im_paket, mergemodul_sha."""
    import zipfile
    if sha256_datei(paket) != zeile["paket_sha256"]:
        return [("mergemodul_paket_sha", f"{paket}: {sha256_datei(paket)}")]
    with zipfile.ZipFile(paket) as z:
        try:
            roh = z.read(zeile["pfad"])
        except KeyError:
            return [("mergemodul_nicht_im_paket", zeile["pfad"])]
    if hashlib.sha256(roh).hexdigest() != zeile["msm_sha256"]:
        return [("mergemodul_sha", f"{zeile['pfad']}: {hashlib.sha256(roh).hexdigest()}")]
    with open(ziel, "wb") as f:
        f.write(roh)
    return []


def wix_fassung_gut(ausgabe):
    """True if the last line of `wix --version` is the pinned version (`5.0.2` or `5.0.2+<commit>`, the commit of the release)."""
    zeilen = [z.strip() for z in ausgabe.split("\n") if z.strip()]
    if not zeilen:
        return False
    fassung, _, commit = zeilen[-1].partition("+")
    return fassung == WIX_FASSUNG and (not commit or commit.startswith(WIX_COMMIT))


def auf_windows():
    return os.name == "nt"


def toml_abschnitt_wert(text, abschnitt, schluessel):
    """The raw value of `schluessel = …` in the table `[abschnitt]` of a Cargo.toml (no full TOML parser: Python 3.9 has no tomllib;
    the manifests of the crates write each key on one line). None if the table or the key is missing."""
    drin = False
    for zeile in text.split("\n"):
        z = zeile.split("#", 1)[0].strip()
        if z.startswith("["):
            drin = z == f"[{abschnitt}]"
            continue
        if drin:
            k, gleich, wert = z.partition("=")
            if gleich and k.strip() == schluessel:
                return wert.strip()
    return None


def dienst_fassung(rust):
    """F2 (OPEN 52 (a), decision of the orchestrator, 03.12.2026): the version of the crate `dienst` from crates/dienst/Cargo.toml, or
    from [workspace.package] of the workspace if the crate writes `version.workspace = true`. `wb-dienst --version` prints this version,
    so it must equal the version of the package. ValueError with the reason if it cannot be read."""
    crate = os.path.join(rust, "crates", "dienst", "Cargo.toml")
    if not os.path.isfile(crate):
        raise ValueError(f"{crate} fehlt")
    text = lesen(crate)
    wert = toml_abschnitt_wert(text, "package", "version")
    if wert is None and toml_abschnitt_wert(text, "package", "version.workspace") == "true":
        ws = os.path.join(rust, "Cargo.toml")
        wert = toml_abschnitt_wert(lesen(ws), "workspace.package", "version") if os.path.isfile(ws) else None
    if wert is None or len(wert) < 2 or wert[0] != '"' or wert[-1] != '"':
        raise ValueError(f"{crate}: keine Fassung in der Form \"A.B.C\"")
    return wert[1:-1]


def dienst_fassung_pruefen(rust, version):
    """Problems (code, reason, detail) if the version of the package differs from the version of the crate `dienst`; empty if equal."""
    try:
        fassung = dienst_fassung(rust)
    except ValueError as e:
        return [("version_dienst", "Fassung des Crates dienst nicht lesbar", str(e))]
    if fassung != version:
        return [("version_dienst", "Fassung des Pakets weicht von der Fassung des Crates dienst ab",
                 f"--version {version}, crates/dienst {fassung}")]
    return []


def befehl_msi(a):
    """Step 7: version of the package checked against the crate `dienst` (F2), merge module checked and unpacked, tree read, `crt` and
    the check for the stand-in over every own program of the tree (before WiX, fail closed), the program of the product folder checked
    (ordnerprogramm_pruefen: imports, load flag, stand-in), source written, WiX checked, `wix build`.
    Exit 65 for a version other than that of the crate `dienst`, the tree, the manifest, the list of the merge module, a red `crt` or the
    marker of the stand-in in a program, 70 for a wrong sha256 of the merge module or a failed build, 127 for WiX missing, of another
    version, or a machine that is not Windows (WiX 5 runs only there)."""
    probleme = dienst_fassung_pruefen(a.rust, a.version)
    if probleme:
        fehler(f"paket.{probleme[0][0]}", probleme[0][1], [probleme[0][2]])
    ref = referenz_laden(a.rust)
    zeile = mergemodul_lesen(a.rust)
    os.makedirs(a.arbeit, exist_ok=True)
    os.makedirs(a.ausgabe, exist_ok=True)
    msm = os.path.join(a.arbeit, zeile["name"])
    probleme = mergemodul_auspacken(zeile, a.msm_paket, msm)
    if probleme:
        fehler(f"paket.{probleme[0][0]}", "Merge Module weicht von merge-module.txt ab", [probleme[0][1]], 70)
    dateien = stufe_lesen(ref, a.stufe, a.version, a.geruest)
    vorgaben_erzwingen(ref, a.stufe)  # A163 again on the stage that WiX packs (the stage may be older than this call)
    paare = lieferprogramme_mit_namen(a.rust, a.stufe, dateien)
    programme = [p for p, _ in paare]
    for probleme in (crt_pruefen(programme, [n for _, n in paare]), attrappe_pruefen(programme), ordnerprogramm_pruefen(a.ordnerprogramm)):
        if probleme:
            fehler(f"paket.{probleme[0][0]}", probleme[0][1], [f"{c}: {d}" for c, _, d in probleme])
    text = wxs_erzeugen(a, dateien)
    wxs = os.path.join(a.arbeit, "wb.wxs")
    with open(wxs, "w", encoding="utf-8", newline="\n") as f:
        f.write(text)
    if not auf_windows():
        fehler("paket.wix_nur_windows", "WiX 5 laeuft nur unter Windows; Schritt 7 laeuft im Klon der Windows-VM", [wxs], 127)
    wix = a.wix or shutil.which("wix")
    if not wix or not os.path.isfile(wix):
        fehler("paket.wix_fehlt", "wix fehlt", [a.wix or "wix"], 127)
    r = subprocess.run([wix, "--version"], capture_output=True, text=True, check=False)
    if r.returncode != 0 or not wix_fassung_gut(r.stdout):
        fehler("paket.wix_fassung", f"wix hat nicht die Fassung {WIX_FASSUNG}", [(r.stdout + r.stderr).strip()[-200:]], 127)
    msi = os.path.join(a.ausgabe, msi_dateiname(a.version))
    befehl = [wix, "build", "-arch", "x64", "-pdbtype", "none", "-intermediatefolder", os.path.join(a.arbeit, "zwischen"),
              "-d", "Stufe=" + os.path.abspath(a.stufe), "-d", "MergeModul=" + os.path.abspath(msm),
              "-d", "OrdnerProgramm=" + os.path.abspath(a.ordnerprogramm), "-o", msi, wxs]
    r = subprocess.run(befehl, capture_output=True, text=True, check=False)
    if r.returncode != 0 or not os.path.isfile(msi):
        fehler("paket.wix_build", f"wix build endete mit {r.returncode}", (r.stdout + r.stderr).strip().split("\n")[-20:], 70)
    shutil.copyfile(os.path.join(a.stufe, "manifest.json"), os.path.join(a.ausgabe, f"wb-{a.version}-windows-x64.manifest.json"))
    print(msi)
    return 0


def msi_tabellen_lesen(text):
    """Text of msi-tabellen.ps1 -> ({table: [row dict]}, {missing tables}); ValueError on a broken form. Form: first line
    `#msi-tabellen 1`, then per table `#tabelle<TAB><name><TAB><column>…` and its rows (TAB between the values) or `#fehlt<TAB><name>`,
    last line `#ende`."""
    zeilen = text.split("\n")
    if zeilen and zeilen[-1] == "":
        zeilen.pop()
    if not zeilen or zeilen[0] != "#msi-tabellen 1" or zeilen[-1] != "#ende":
        raise ValueError("Kopf oder Ende fehlt")
    tabellen, fehlt, spalten, name = {}, set(), None, None
    for z in zeilen[1:-1]:
        teile = z.split("\t")
        if teile[0] == "#tabelle":
            if len(teile) < 3 or teile[1] in tabellen or teile[1] in fehlt:
                raise ValueError("Kopf einer Tabelle: " + z)
            name, spalten = teile[1], teile[2:]
            tabellen[name] = []
        elif teile[0] == "#fehlt":
            if len(teile) != 2 or teile[1] in tabellen or teile[1] in fehlt:
                raise ValueError("Zeile #fehlt: " + z)
            fehlt.add(teile[1])
            name = spalten = None
        elif z.startswith("#") or spalten is None or len(teile) != len(spalten):
            raise ValueError("Zeile: " + z)
        else:
            tabellen[name].append(dict(zip(spalten, teile)))
    return tabellen, fehlt


def langer_name(wert):
    """The long name of a FileName or DefaultDir value (`short|long`, for DefaultDir the target part before `:`)."""
    return wert.split(":")[0].split("|")[-1]


def dienste_pruefen(tab, ziele, gefunden, endung, manifest_sha256):
    """Positive lists of part B3 (services, custom action, sequence): problems (code, detail). `gefunden` maps a target in lower case to
    its rows of the table File, `endung` is the suffix of the identifiers of the merge module (or None)."""
    probleme = []

    def zeile_von(ziel, spalte):
        fs = gefunden.get(ziel, [])
        return fs[0].get(spalte, "?") if len(fs) == 1 else "?"

    def abhaengig(wert):
        return tuple(d for d in (wert or "").split("[~]") if d)

    dienste = [(ziel, *DIENSTE[ziel]) for ziel in sorted(DIENSTE) if ziel in {z.lower() for z in ziele}]
    # LocalSystem only for DIENST_LOCALSYSTEM (contract windows-einschluss, "Admin-Helfer (`helfer`)"): every other service under
    # LocalSystem is red, and a service of the set under another account too; both with their own code before the comparison of the rows
    for s in tab.get("ServiceInstall", []):
        name, konto = s.get("Name") or "", s.get("StartName")
        if ist_localsystem(konto) and name not in DIENST_LOCALSYSTEM:
            probleme.append(("msi_dienst_konto", f"LocalSystem ohne Ausnahme: {name}"))
        elif name in DIENST_LOCALSYSTEM and (konto or "") != "":
            probleme.append(("msi_dienst_konto", f"{name} unter {konto} statt LocalSystem (StartName leer)"))
    soll = sorted((name, name, DIENST_TYP, DIENST_START[start], DIENST_FEHLER, "", tuple(dep), dienst_konto(name), "", argumente,
                   zeile_von(ziel, "Component_"), "") for ziel, name, start, dep, argumente in dienste)
    ist = sorted((s.get("Name"), s.get("DisplayName"), s.get("ServiceType"), s.get("StartType"), s.get("ErrorControl"),
                  s.get("LoadOrderGroup"), abhaengig(s.get("Dependencies")), s.get("StartName"), s.get("Password"), s.get("Arguments"),
                  s.get("Component_"), s.get("Description")) for s in tab.get("ServiceInstall", []))
    for z in [z for z in ist if z not in soll]:
        probleme.append(("msi_dienst", f"ServiceInstall fremd: {z}"))
    for z in [z for z in soll if z not in ist]:
        probleme.append(("msi_dienst", f"ServiceInstall fehlt: {z}"))
    if len(ist) != len(set(ist)):
        probleme.append(("msi_dienst", "ServiceInstall doppelt"))
    soll = sorted((name, dienst_ereignis(name), "", "1", zeile_von(ziel, "Component_")) for ziel, name, _, _, _ in dienste)
    ist = sorted((s.get("Name"), s.get("Event"), s.get("Arguments"), s.get("Wait"), s.get("Component_")) for s in tab.get("ServiceControl", []))
    if ist != soll:
        probleme.append(("msi_dienst", f"ServiceControl {ist} statt {soll}"))
    # the frame of a service (privileges, restart) is set by --einrichten, never by the tables of the Windows Installer
    for t in ("MsiServiceConfig", "MsiServiceConfigFailureActions"):
        for s in tab.get(t, []):
            probleme.append(("msi_dienst", f"{t}: {s.get('Name')}"))
    # custom actions: the type-51 rows of the merge module and exactly the six rows of EINRICHTEN_AKTIONEN and the two rows of
    # ENTFERNEN_AKTIONEN on the file bin/wb-plattform.exe, each with its type (alt: the two deferred rows of --einrichten; part B4 adds
    # rollback and commit of --erst; OPEN 42 (b) adds the two rows of the removal; the raise of the readers adds rollback and commit
    # of --einrichten)
    einrichten = EINRICHTEN_ZIEL in {z.lower() for z in ziele}
    eigene = []
    for c in tab.get("CustomAction", []):
        if endung and c.get("Action", "").lower().endswith(endung) and c.get("Type") == "51":
            continue
        eigene.append((c.get("Action"), c.get("Type"), c.get("Source"), c.get("Target")))
    soll = [(aktion, typ, zeile_von(EINRICHTEN_ZIEL, "File"), argument)
            for aktion, argument, _, _, _, typ in EINRICHTEN_AKTIONEN + ENTFERNEN_AKTIONEN] if einrichten else []
    # A126: one prestart row per program of VORSTART in the tree, on its own file (none without the file)
    vorstart = [(ziel, aktion, argument) for ziel, aktion, argument in VORSTART if ziel in {z.lower() for z in ziele}]
    soll = sorted(soll + [(aktion, VORSTART_TYP, zeile_von(ziel, "File"), argument) for ziel, aktion, argument in vorstart]
                  # the rows of the product folder on the program of the table Binary, at every build (05.12.2026); --angleichen with
                  # the sha256 of manifest.json of the staged tree (08.12.2026)
                  + [(aktion, typ, ORDNER_PROGRAMM, argument) for aktion, argument, _, _, typ in ordner_tor_aktionen(manifest_sha256)])
    if sorted(eigene) != soll:
        probleme.append(("msi_custom_action", f"CustomAction {eigene} statt {soll}"))
    folge = {}
    for s in tab["InstallExecuteSequence"]:
        folge.setdefault(s.get("Action"), []).append(s)
    if einrichten:
        # InstallServices < rollback of --erst < --einrichten --erst < commit of --erst < rollback of --einrichten < --einrichten <
        # commit of --einrichten < StartServices, each once with its condition (alt: without the rollback and the commit rows); StopServices < --entfernen < --entfernen --alles <
        # DeleteServices, each once with its condition (OPEN 42 (b))
        for nach, aktionen, vor in ((EINRICHTEN_NACH, EINRICHTEN_AKTIONEN, EINRICHTEN_VOR),
                                    (ENTFERNEN_NACH, ENTFERNEN_AKTIONEN, ENTFERNEN_VOR)):
            kette = [folge.get(nach, [])] + [folge.get(a, []) for a, *_ in aktionen] + [folge.get(vor, [])]
            bedingungen = [None] + [b for _, _, b, *_ in aktionen] + [None]
            try:
                gut = (all(len(z) == 1 for z in kette)
                       and all(b is None or z[0].get("Condition") == b for z, b in zip(kette, bedingungen))
                       and all(int(a[0]["Sequence"]) < int(b[0]["Sequence"]) for a, b in zip(kette, kette[1:])))
            except (KeyError, ValueError):
                gut = False
            if not gut:
                probleme.append(("msi_custom_action", f"InstallExecuteSequence {nach} .. {vor}: "
                                                      f"{[[(s.get('Action'), s.get('Condition'), s.get('Sequence')) for s in z] for z in kette]}"))
    else:
        for aktion in [a for a, *_ in EINRICHTEN_AKTIONEN + ENTFERNEN_AKTIONEN if a in folge]:
            probleme.append(("msi_custom_action", f"InstallExecuteSequence {aktion} ohne {EINRICHTEN_ZIEL}"))
    # the product folder: InstallInitialize < --anlegen < its rollback < CreateFolders, and InstallFiles < --angleichen < --pruefen <
    # the prestart of A126 (when its program lies in the tree) < InstallFinalize; each once, --angleichen with the condition of an
    # upgrade, the others with the condition of a first installation
    ketten = [[ORDNER_ANLEGEN_NACH] + [a for a, *_ in ORDNER_ANLEGEN_AKTIONEN] + [ORDNER_ANLEGEN_VOR],
              [ORDNER_PRUEFEN_NACH, ORDNER_ANGLEICHEN_AKTION, ORDNER_PRUEFEN_AKTION] + [a for _, a, _ in vorstart] + [ORDNER_PRUEFEN_VOR]]
    eigen = {a: ORDNER_BEDINGUNG_ERST for a, *_ in ORDNER_ANLEGEN_AKTIONEN}
    eigen.update({ORDNER_PRUEFEN_AKTION: ORDNER_BEDINGUNG_ERST, ORDNER_ANGLEICHEN_AKTION: ORDNER_BEDINGUNG_UPGRADE})
    for namen in ketten:
        kette = [folge.get(n, []) for n in namen]
        try:
            gut = (all(len(z) == 1 for z in kette)
                   and all(z[0].get("Condition") == eigen[n] for n, z in zip(namen, kette) if n in eigen)
                   and all(int(a[0]["Sequence"]) < int(b[0]["Sequence"]) for a, b in zip(kette, kette[1:])))
        except (KeyError, ValueError):
            gut = False
        if not gut:
            probleme.append(("msi_ordner_aktion", f"InstallExecuteSequence {namen[0]} .. {namen[-1]}: "
                                                  f"{[[(s.get('Action'), s.get('Condition'), s.get('Sequence')) for s in z] for z in kette]}"))
    # A126: InstallFiles < prestart < InstallFinalize, once, with its condition; without its file no row
    for ziel, aktion, argument in VORSTART:
        if (ziel, aktion, argument) not in vorstart:
            if aktion in folge:
                probleme.append(("msi_custom_action", f"InstallExecuteSequence {aktion} ohne {ziel}"))
            continue
        kette = [folge.get(VORSTART_NACH, []), folge.get(aktion, []), folge.get(VORSTART_VOR, [])]
        try:
            gut = (all(len(z) == 1 for z in kette) and kette[1][0].get("Condition") == VORSTART_BEDINGUNG
                   and int(kette[0][0]["Sequence"]) < int(kette[1][0]["Sequence"]) < int(kette[2][0]["Sequence"]))
        except (KeyError, ValueError):
            gut = False
        if not gut:
            probleme.append(("msi_custom_action", f"InstallExecuteSequence {VORSTART_NACH} .. {VORSTART_VOR}: "
                                                  f"{[[(s.get('Action'), s.get('Condition'), s.get('Sequence')) for s in z] for z in kette]}"))
    return probleme


def ordner_entfernen_pruefen(tab):
    """The table RemoveFile: exactly one own row, the empty product folder at the uninstall
    (FileName NULL, DirProperty INSTALLFOLDER, InstallMode 2, the component of the list of the product folder); every other own row is
    red. A text without the table (missing, also as `#fehlt<TAB>RemoveFile`) is red: the empty product folder would stay after the
    uninstall. alt: "Without the table no check (msi-tabellen.ps1 does not list it yet)." Problems (code, detail)."""
    if "RemoveFile" not in tab:
        return [("msi_ordner_entfernen", "Tabelle RemoveFile fehlt")]
    soll = (msi_id("komponente", ORDNER_RECHTE_SCHLUESSEL), "", "INSTALLFOLDER", "2")
    ist = [(r.get("Component_"), r.get("FileName"), r.get("DirProperty"), r.get("InstallMode")) for r in tab["RemoveFile"]]
    return [("msi_ordner_entfernen", f"RemoveFile: {z}") for z in ist if z != soll] + (
        [] if ist.count(soll) == 1 else [("msi_ordner_entfernen", f"leerer Produktordner: {ist.count(soll)} Zeilen")])


def registry_pruefen(tab, localdumps, komponenten, endung, ziele=()):
    """Positive list of the table Registry (part B3): exactly one value DumpCount 0 per key of localdumps.txt and one value
    TypesSupported 7 and one value EventMessageFile with exactly ereignis_meldungsdatei() per event source (OPEN 41), each below HKLM
    in a 64-bit component; every other own row is red, an EventMessageFile with another value too (a program of the package, another
    path, REG_SZ). With bin/wb-dienst.exe among `ziele` also exactly one value of the start at the logon below HKLM\\...\\Run
    (`msi_anmeldung`; DI-L11, Entscheid des Orchestrators, 16.12.2026), and always exactly one value Version [ProductVersion] below
    HKLM\\SOFTWARE\\agent-workbench (`msi_version`, Entscheid des Orchestrators, 16.12.2026). Problems (code, detail)."""
    probleme = []
    soll = {(REGISTRY_HKLM, LOCALDUMPS_SCHLUESSEL + s, "DumpCount", "#0"): "msi_localdumps" for s in localdumps}
    soll.update({(REGISTRY_HKLM, EREIGNIS_SCHLUESSEL + q, "TypesSupported", "#" + EREIGNIS_TYPEN): "msi_ereignisquelle"
                 for q in EREIGNISQUELLEN})
    soll.update({(REGISTRY_HKLM, EREIGNIS_SCHLUESSEL + q, "EventMessageFile", ereignis_meldungsdatei()): "msi_ereignisquelle"
                 for q in EREIGNISQUELLEN})
    soll[(REGISTRY_HKLM, VERSION_SCHLUESSEL, VERSION_NAME, VERSION_WERT)] = "msi_version"
    if ANMELDUNG_ZIEL in ziele:
        soll[(REGISTRY_HKLM, ANMELDUNG_SCHLUESSEL, ANMELDUNG_NAME, anmeldung_wert())] = "msi_anmeldung"
    ist = []
    for r in tab["Registry"]:
        if endung and r.get("Component_", "").lower().endswith(endung):
            probleme.append(("msi_registry", f"Zeile des Merge Modules: {r.get('Registry')}"))
            continue
        z = (r.get("Root"), r.get("Key"), r.get("Name"), r.get("Value"))
        ist.append(z)
        if z not in soll:
            probleme.append(("msi_registry", f"fremd: {z}"))
            continue
        k = komponenten.get(r.get("Component_"))
        if not k or not k.get("Attributes", "").isdigit() or not int(k["Attributes"]) & KOMPONENTE_64BIT:
            probleme.append(("msi_registry", f"{z[1]}: Komponente {r.get('Component_')} nicht 64 Bit"))
    for z, code in soll.items():
        if ist.count(z) != 1:
            probleme.append((code, f"{z[1]} {z[2]}: {ist.count(z)} Zeilen"))
    return probleme


def msi_tabellen_pruefen(text, ziele, version, mergemodul_fassung, localdumps, manifest_sha256, ersatzweg=ERSATZWEG_VORGABE):
    """The table gate of the MSI (contract, "Tabellentor"): problems (code, detail) for the text of msi-tabellen.ps1, the targets of the
    staged tree `ziele` (without manifest.json), the version of the build, the package version of merge-module.txt and the keys of
    localdumps.txt. Empty: green."""
    try:
        tab, fehlt = msi_tabellen_lesen(text)
    except ValueError as e:
        return [("msi_form", str(e))]
    p = [("msi_form", f"Tabelle fehlt: {t}") for t in MSI_PFLICHT_TABELLEN if t not in tab]
    if p:
        return p
    probleme = []
    # merge module: exactly one signature, the version of the module, the ten amd64 DLLs of the pinned file version
    sig = tab["ModuleSignature"]
    m = MSM_SIGNATUR.match(sig[0].get("ModuleID", "")) if len(sig) == 1 else None
    if not m:
        probleme.append(("msi_modul", f"ModuleSignature nicht genau Microsoft_VC143_CRT_x64: {[s.get('ModuleID') for s in sig]}"))
    elif sig[0].get("Version") != MSM_SIGNATUR_FASSUNG or not mergemodul_fassung.startswith(MSM_SIGNATUR_FASSUNG + "."):
        probleme.append(("msi_modul", f"Fassung {sig[0].get('Version')} statt {MSM_SIGNATUR_FASSUNG} (merge-module.txt: {mergemodul_fassung})"))
    endung = ("." + m.group(1)).lower() if m else None
    modul = [f for f in tab["File"] if endung and f["File"].lower().endswith(endung)]
    eigene = [f for f in tab["File"] if not (endung and f["File"].lower().endswith(endung))]
    for dll in sorted(CRT_MSM_DLL):
        treffer = [f for f in modul if f["File"].lower().startswith(dll + "_amd64.")]
        if len(treffer) != 1 or langer_name(treffer[0]["FileName"]).lower() != dll or treffer[0]["Version"] != CRT_DLL_FASSUNG:
            probleme.append(("msi_modul_dateien", f"{dll}: {[(f['File'], f['Version']) for f in treffer]}"))
    for f in modul:
        if langer_name(f["FileName"]).lower() not in CRT_MSM_DLL or f["Version"] != CRT_DLL_FASSUNG:
            probleme.append(("msi_modul_dateien", f"{f['File']} {f['FileName']} {f['Version']}"))
    # paths of the own files below the product folder
    ordner = {d["Directory"]: d for d in tab["Directory"]}

    def ordnerpfad(did, tiefe=0):
        if did.split(".")[0] in MSI_STANDARD:
            return did.split(".")[0]
        d = ordner.get(did)
        if d is None or tiefe > 64:
            return "?" + did
        name = langer_name(d["DefaultDir"])
        oben = ordnerpfad(d["Directory_Parent"], tiefe + 1)
        return oben if name == "." else oben + "/" + name

    komponenten = {k["Component"]: k for k in tab["Component"]}
    wurzel = f"ProgramFiles64Folder/{INSTALLORDNER}/"
    gefunden = {}
    for f in eigene:
        k = komponenten.get(f["Component_"])
        pfad = (ordnerpfad(k["Directory_"]) if k else "?") + "/" + langer_name(f["FileName"])
        if not pfad.startswith(wurzel):
            probleme.append(("msi_datei_fremd", f"{f['File']}: {pfad}"))
            continue
        rel = pfad[len(wurzel):].lower()
        gefunden.setdefault(rel, []).append(f)
        if wix_datei(rel):
            probleme.append(("msi_wix_datei", rel))
    soll = {z.lower() for z in ziele} | {"manifest.json"}
    for rel in sorted(soll - set(gefunden)):
        probleme.append(("msi_datei_fehlt", rel))
    for rel in sorted(set(gefunden) - soll):
        probleme.append(("msi_datei_fremd", rel))
    for rel in sorted(r for r, fs in gefunden.items() if len(fs) > 1):
        probleme.append(("msi_datei_doppelt", rel))
    sequenzen = [int(f["Sequence"]) for f in tab["File"] if f["Sequence"].lstrip("-").isdigit()]
    man = gefunden.get("manifest.json", [])
    if len(man) == 1 and (not man[0]["Sequence"].isdigit() or sequenzen.count(int(man[0]["Sequence"])) != 1
                          or int(man[0]["Sequence"]) != max(sequenzen)):
        probleme.append(("msi_manifest_nicht_letzt", f"Sequence {man[0]['Sequence']} von {max(sequenzen)}"))
    # Z12: Binary holds only the allowed names (none: no library of WiX, of an extension or of an own custom action)
    for b in tab.get("Binary", []):
        if b.get("Name") not in BINARY_ERLAUBT:
            probleme.append(("msi_wix_binary", b.get("Name", "")))
    # the program of the product folder lies exactly once in Binary (decision of the orchestrator, 05.12.2026)
    if [b.get("Name") for b in tab.get("Binary", [])].count(ORDNER_PROGRAMM) != 1:
        probleme.append(("msi_ordner_aktion", f"Binary {[b.get('Name') for b in tab.get('Binary', [])]} statt genau {ORDNER_PROGRAMM}"))
    # nothing of the MSI below %ProgramData%: --einrichten --erst creates the level and its folders with their descriptor (part B3,
    # decision of the orchestrator, 02.12.2026, point 2); an own row in CreateFolder or MsiLockPermissionsEx, or an own folder below
    # CommonAppDataFolder, is red. The one exception is the list of the product folder (decision of the orchestrator, 05.12.2026):
    # exactly one CreateFolder of INSTALLFOLDER with its own component and exactly one row of MsiLockPermissionsEx on it with ORDNER_RECHTE
    # and no condition; a missing, a second or a different one is red (msi_ordnerrechte). alt: both tables empty or missing.
    def nicht_vom_modul(wert):
        return not (endung and (wert or "").lower().endswith(endung))

    rechte_cid = msi_id("komponente", ORDNER_RECHTE_SCHLUESSEL)
    rechte_ordner = {"Directory_": "INSTALLFOLDER", "Component_": rechte_cid}
    rechte_liste = ("INSTALLFOLDER", "CreateFolder", ORDNER_RECHTE, "")
    for d in [d for d in ordner if nicht_vom_modul(d) and ordnerpfad(d).startswith("CommonAppDataFolder/")]:
        probleme.append(("msi_lauf", f"Ordner unter ProgramData: {d} {ordnerpfad(d)}"))
    eigene_ordner = [c for c in tab.get("CreateFolder", []) if nicht_vom_modul(c.get("Component_"))]
    for c in [c for c in eigene_ordner if c != rechte_ordner]:
        probleme.append(("msi_lauf", f"CreateFolder: {c.get('Directory_')} {c.get('Component_')}"))
    eigene_listen = [s for s in tab.get("MsiLockPermissionsEx", []) if nicht_vom_modul(s.get("LockObject"))]
    for s in [s for s in eigene_listen if (s.get("LockObject"), s.get("Table"), s.get("SDDLText"), s.get("Condition")) != rechte_liste]:
        probleme.append(("msi_lauf", f"MsiLockPermissionsEx: {s.get('LockObject')} {s.get('Table')} {s.get('SDDLText')}"))
    rechte_komponente = komponenten.get(rechte_cid)
    if (eigene_ordner != [rechte_ordner] or len(eigene_listen) != 1
            or (eigene_listen[0].get("LockObject"), eigene_listen[0].get("Table"), eigene_listen[0].get("SDDLText"),
                eigene_listen[0].get("Condition")) != rechte_liste
            or rechte_komponente is None or rechte_komponente.get("Directory_") != "INSTALLFOLDER"
            or rechte_komponente.get("Condition")):
        probleme.append(("msi_ordnerrechte", f"CreateFolder {len(eigene_ordner)}, MsiLockPermissionsEx {len(eigene_listen)} "
                                             f"(Soll je 1, INSTALLFOLDER, {ORDNER_RECHTE})"))
    # a first installation stops on an existing level and on an existing product folder (AppSearch, DrLocator, LaunchCondition); the
    # merge module brings its own rows; the search of the level and of the mark of a kept level (decision of the orchestrator,
    # 18.12.2026) count as one finding. alt: only the search of the level (one own row in AppSearch and in DrLocator); then without the
    # search of the mark.
    eigen = [a for a in tab["AppSearch"] if not (endung and a.get("Property", "").lower().endswith(endung))]
    if sorted((a.get("Property"), a.get("Signature_")) for a in eigen) != sorted(
            [(EBENE_EIGENSCHAFT, EBENE_SUCHE), (EBENE_MARKE_EIGENSCHAFT, EBENE_MARKE_SUCHE)] + [(e, s) for e, s, _ in ORDNER_SUCHEN]):
        probleme.append(("msi_ebene_suche", f"AppSearch {[(a.get('Property'), a.get('Signature_')) for a in eigen]}"))
    for suche, pfad in ((EBENE_SUCHE, EBENE_SUCHPFAD), (EBENE_MARKE_SUCHE, EBENE_MARKE_SUCHPFAD)):
        such = [d for d in tab["DrLocator"] if d.get("Signature_") == suche]
        if (len(tab["DrLocator"]) != 2 + len(ORDNER_SUCHEN) or len(such) != 1 or such[0].get("Parent") != ""
                or such[0].get("Path") != pfad or such[0].get("Depth") not in ("", "0")):
            probleme.append(("msi_ebene_suche", f"DrLocator {tab['DrLocator']}"))
            break
    for _, suche, pfad in ORDNER_SUCHEN:
        zeilen_suche = [d for d in tab["DrLocator"] if d.get("Signature_") == suche]
        if (len(zeilen_suche) != 1 or zeilen_suche[0].get("Parent") != "" or zeilen_suche[0].get("Path") != pfad
                or zeilen_suche[0].get("Depth") not in ("", "0")):
            probleme.append(("msi_ordner_vorhanden", f"DrLocator {suche}: {zeilen_suche}"))
    if [b for b in tab["LaunchCondition"] if b.get("Condition") == ORDNER_BEDINGUNG and b.get("Description") == ORDNER_MELDUNG] == []:
        probleme.append(("msi_ordner_vorhanden", f"LaunchCondition {[b.get('Condition') for b in tab['LaunchCondition']]}"))
    if not any(u.get("ActionProperty") == UPGRADE_EIGENSCHAFT and u.get("UpgradeCode") == msi_guid("upgrade", "windows-x64")
               for u in tab["Upgrade"]):
        probleme.append(("msi_ebene_bedingung", f"Upgrade ohne {UPGRADE_EIGENSCHAFT}"))
    if [b for b in tab["LaunchCondition"] if b.get("Condition") == EBENE_BEDINGUNG and b.get("Description") == EBENE_MELDUNG] == []:
        probleme.append(("msi_ebene_bedingung", f"LaunchCondition {[b.get('Condition') for b in tab['LaunchCondition']]}"))
    # U1: the removal of the old product lies after InstallFiles and before InstallFinalize
    folge = {s.get("Action"): s.get("Sequence", "") for s in tab["InstallExecuteSequence"]}
    alt_weg, dateien_seq, ende_seq = (folge.get(a, "") for a in ("RemoveExistingProducts", "InstallFiles", "InstallFinalize"))
    if not (alt_weg.isdigit() and dateien_seq.isdigit() and ende_seq.isdigit() and int(dateien_seq) < int(alt_weg) < int(ende_seq)):
        probleme.append(("msi_upgrade_folge", f"RemoveExistingProducts {alt_weg or '-'}, InstallFiles {dateien_seq or '-'}, "
                                              f"InstallFinalize {ende_seq or '-'}"))
    # part B3: services, the custom action --einrichten and its place in the sequence, the values of LocalDumps and the event sources
    probleme += dienste_pruefen(tab, ziele, gefunden, endung, manifest_sha256)
    probleme += registry_pruefen(tab, localdumps, komponenten, endung, ziele)
    probleme += ordner_entfernen_pruefen(tab)
    for f in eigene:
        k = komponenten.get(f["Component_"])
        if k and ordnerpfad(k["Directory_"]).startswith("CommonAppDataFolder/"):
            probleme.append(("msi_lauf", f"Datei unter ProgramData: {f['File']}"))
    eig = {e["Property"]: e["Value"] for e in tab["Property"]}
    # the way to replace the files (ERSATZWEGE, `ersatzweg` of the build): exactly one row REINSTALLMODE with the value of the way,
    # none for `keiner`
    werte = [e["Value"] for e in tab["Property"] if e["Property"] == "REINSTALLMODE"]
    if ersatzweg not in ERSATZWEGE or werte != [w for w in (ERSATZWEGE[ersatzweg],) if w]:
        probleme.append(("msi_ersatzweg", f"REINSTALLMODE {werte} statt {ersatzweg}"))
    if eig.get("ProductVersion") not in (version, version + ".0"):
        probleme.append(("msi_version", f"ProductVersion {eig.get('ProductVersion')} statt {version}"))
    if eig.get("UpgradeCode") != msi_guid("upgrade", "windows-x64"):
        probleme.append(("msi_version", f"UpgradeCode {eig.get('UpgradeCode')}"))
    # the switch of the removal reaches the server side only as a secure property (a list separated by semicolons)
    if PURGE_EIGENSCHAFT not in (eig.get("SecureCustomProperties") or "").split(";"):
        probleme.append(("msi_purge_sicher", f"SecureCustomProperties {eig.get('SecureCustomProperties')}"))
    return probleme


def befehl_msi_tor(a):
    ref = referenz_laden(a.rust)
    dateien = stufe_lesen(ref, a.stufe, a.version, a.geruest)
    zeile = mergemodul_lesen(a.rust)
    with open(a.tabellen, encoding="utf-8") as f:
        text = f.read()
    probleme = msi_tabellen_pruefen(text, [z for z, _ in dateien], a.version, zeile["fassung"], localdumps_schluessel(a.rust),
                                    manifest_sha256(a.stufe), a.ersatzweg)
    if probleme:
        sys.stderr.write(f"paket.{probleme[0][0]}: Tabellen der MSI verletzen den Vertrag\n")
        for code, detail in probleme[:40]:
            sys.stderr.write(f"  {code}: {detail}\n")
        return 65
    print("msi-tor: gruen")
    return 0


# ---- No private defaults in the delivered code (requirement A163; contract rust/spec/paket, section "Keine privaten Vorgaben im Paket") ----
# The export of the repository (publish/baue-repo.sh, gates 2, 3 and 27) searches the tree for the tokens of the manufacturer. The package
# is a second way out: the programs and files staged here never pass that export. This check reads the SAME two files as the export gate,
# from the same place, and searches every file of the staged tree (text by line, programs by byte offset in the plain and the UTF-16LE form
# of their strings) and every path:
#   * the replacement table (WB_DEPERSONALIZE_RULES, else $XDG_CONFIG_HOME/agent-workbench/depersonalize.rules, else
#     ~/.config/agent-workbench/depersonalize.rules): the needles are derived exactly as baue-repo.sh derives NADEL (referenz.py, vorgaben_nadeln; a
#     test compares the two derivations), the [keep] lines mask text the translator leaves on purpose;
#   * the exclusion list of the machine (agent-workbench/abgleich-sperrliste next to it): one fixed string per line, case-insensitive,
#     required to exist, to be non-empty and to hold no blank line (the preconditions of the export for the scope `produkt`).
# Neither file lives in the repository and neither may reach the package. A missing, unreadable or empty source is red (exit 70,
# `paket.vorgaben_quelle`), never green. A find is red (exit 65, `paket.vorgaben_fund`): the message names the file of the package, the line
# or the byte offset and the kind of the pattern (`tabelle:Z<line of the table>`, `sperrliste:Z<line of the list>`), never the found value;
# a path in the message has its hits masked as `<muster>`. The matching itself lives in rust/spec/paket/referenz.py (the visible cases of the
# contract run the same code); this file reads the two sources and the tree and writes the message.
VORGABEN_TABELLE_ENV = "WB_DEPERSONALIZE_RULES"


def vorgaben_konfig_ordner():
    basis = os.environ.get("XDG_CONFIG_HOME") or os.path.expanduser("~/.config")
    return os.path.join(basis, "agent-workbench")


def vorgaben_tabelle_pfad():
    return os.environ.get(VORGABEN_TABELLE_ENV) or os.path.join(vorgaben_konfig_ordner(), "depersonalize.rules")


def vorgaben_sperrliste_pfad():
    return os.path.join(vorgaben_konfig_ordner(), "abgleich-sperrliste")


def vorgaben_text_lesen(pfad):
    """The text of one source, or None when it is missing or unreadable (the reference then reports `vorgaben_quelle`)."""
    try:
        with open(pfad, "rb") as f:
            return f.read().decode("utf-8")
    except (OSError, UnicodeError):
        return None


def vorgaben_muster_laden(ref):
    """Reads both sources; red (exit 70, `paket.vorgaben_quelle`) when one is missing, unreadable, empty or malformed. The message names the
    source, never its path or content."""
    try:
        return ref.vorgaben_lage(vorgaben_text_lesen(vorgaben_tabelle_pfad()), vorgaben_text_lesen(vorgaben_sperrliste_pfad()))
    except ValueError as e:
        fehler("paket.vorgaben_quelle", f"the source of the patterns is not usable, so the package cannot be checked: {e}", [], 70)


def vorgaben_eintraege(stufe):
    """Every folder (bytes `None`) and file of the staged tree as `(path in the package, bytes)`; the target of a link counts as its content.
    A file that cannot be read is no clean file: exit 70 `paket.vorgaben_lesen`."""
    for ordner, unter, dateien in os.walk(stufe):
        unter.sort()
        for name in sorted(unter):
            yield os.path.relpath(os.path.join(ordner, name), stufe).replace(os.sep, "/"), None
        for name in sorted(dateien):
            pfad = os.path.join(ordner, name)
            rel = os.path.relpath(pfad, stufe).replace(os.sep, "/")
            try:
                if os.path.islink(pfad):
                    roh = os.readlink(pfad).encode("utf-8", "surrogateescape")
                else:
                    with open(pfad, "rb") as f:
                        roh = f.read()
            except OSError:
                fehler("paket.vorgaben_lesen", "a file of the package could not be read, so it was not checked", [rel], 70)
            yield rel, roh


def vorgaben_erzwingen(ref, stufe, lage=None, stufe_entfernen=False):
    """The step of the build: exit 65 `paket.vorgaben_fund` with `<file>: <line or +offset>: <kind of the pattern>` for each find; the
    message never holds a found value (a hit in a path is masked)."""
    probleme = ref.vorgaben_probleme(vorgaben_eintraege(stufe), lage or vorgaben_muster_laden(ref))
    if probleme:
        if stufe_entfernen:
            shutil.rmtree(stufe, ignore_errors=True)
        fehler("paket.vorgaben_fund", f"the package holds {len(probleme)} private default(s) of the manufacturer (requirement A163)",
               [f"{p}: {ort}: {art}" for p, ort, art in probleme])


def befehl_vorgaben(a):
    vorgaben_erzwingen(referenz_laden(a.rust), a.stufe)
    print("vorgaben: gruen")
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
    vo = s.add_parser("vorgaben")
    vo.add_argument("--rust", required=True)
    vo.add_argument("--stufe", required=True)
    ll = s.add_parser("lieferliste")
    ll.add_argument("--rust", required=True)
    ll.add_argument("--plattform", default="windows-x64")
    cr = s.add_parser("crt")
    cr.add_argument("datei", nargs="+")
    si = s.add_parser("statische-importe")
    si.add_argument("--rust", required=True)
    si.add_argument("--stufe", required=True)
    si.add_argument("--cargo", default="cargo")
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
    st.add_argument("--schritt", type=int, choices=(1, 2), default=1)
    ds = s.add_parser("deb-setgid")
    ds.add_argument("--rust", required=True)
    ds.add_argument("--stufe", required=True)
    ds.add_argument("--deb", required=True)
    dt = s.add_parser("deb-tor")
    dt.add_argument("--rust", required=True)
    dt.add_argument("--deb", required=True)
    dt.add_argument("--schritt", type=int, choices=(1, 2), default=1)
    sw = s.add_parser("stufen-windows")
    sw.add_argument("--rust", required=True)
    sw.add_argument("--bindir", required=True)
    # the folder of the programs whose target in PROGRAMM_ZIELE of kreuzbau-crates.py is x86_64-pc-windows-gnu (today modellweg)
    sw.add_argument("--bindir-gnu", dest="bindir_gnu", default=None)
    sw.add_argument("--fremd", default=None)
    sw.add_argument("--stufe", required=True)
    sw.add_argument("--version", required=True)
    sw.add_argument("--geruest", action="store_true")
    wx = s.add_parser("wxs")
    wx.add_argument("--rust", required=True)
    wx.add_argument("--stufe", required=True)
    wx.add_argument("--version", required=True)
    wx.add_argument("--aus", required=True)
    wx.add_argument("--geruest", action="store_true")
    wx.add_argument("--ersatzweg", choices=sorted(ERSATZWEGE), default=ERSATZWEG_VORGABE)
    ms = s.add_parser("msi")
    ms.add_argument("--rust", required=True)
    ms.add_argument("--stufe", required=True)
    ms.add_argument("--version", required=True)
    ms.add_argument("--msm-paket", dest="msm_paket", required=True)
    ms.add_argument("--ausgabe", required=True)
    ms.add_argument("--arbeit", required=True)
    ms.add_argument("--wix", default=None)
    # wb-ordner.exe of its own build (static C runtime), the program of the table Binary (decision of the orchestrator, 05.12.2026)
    ms.add_argument("--ordnerprogramm", required=True)
    ms.add_argument("--geruest", action="store_true")
    # the way to replace the files of the older version at an upgrade (ERSATZWEGE; decision of the orchestrator, 08.12.2026)
    ms.add_argument("--ersatzweg", choices=sorted(ERSATZWEGE), default=ERSATZWEG_VORGABE)
    mt = s.add_parser("msi-tor")
    mt.add_argument("--rust", required=True)
    mt.add_argument("--stufe", required=True)
    mt.add_argument("--version", required=True)
    mt.add_argument("--tabellen", required=True)
    mt.add_argument("--geruest", action="store_true")
    mt.add_argument("--ersatzweg", choices=sorted(ERSATZWEGE), default=ERSATZWEG_VORGABE)
    a = p.parse_args()
    if a.cmd in ("stufen-windows", "wxs", "msi", "msi-tor"):
        if not VERSION_MSI.match(a.version):
            fehler("paket.version_form", "Version hat falsche Form", [a.version], 64)
        return {"stufen-windows": befehl_stufen_windows, "wxs": befehl_wxs, "msi": befehl_msi, "msi-tor": befehl_msi_tor}[a.cmd](a)
    if a.cmd == "version":
        print(deb_version(a.version, a.geruest))
        return 0
    if a.cmd == "fremd":
        return befehl_fremd(a)
    if a.cmd == "vorgaben":
        return befehl_vorgaben(a)
    if a.cmd == "lieferliste":
        return befehl_lieferliste(a)
    if a.cmd == "crt":
        return befehl_crt(a)
    if a.cmd == "statische-importe":
        return befehl_statische_importe(a)
    if a.cmd == "statisch":
        return befehl_statisch(a)
    if a.cmd == "deb-setgid":
        return befehl_deb_setgid(a)
    if a.cmd == "deb-tor":
        return befehl_deb_tor(a)
    return befehl_crates(a) if a.cmd == "crates" else befehl_stufen(a)


if __name__ == "__main__":
    sys.exit(main())
