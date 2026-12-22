#!/usr/bin/env python3
"""Tests of the macOS package build (contract rust/spec/paket/macos, part C2).

    python3 -I -m pytest rust/paket/macos/test_bau_macos.py        (or: python3 -I -m unittest discover -s rust/paket/macos)

What is checked, all without installing anything on this Mac:
  * the build from stand-in programs (arm64 Mach-O made with `cc` in a temporary folder, no real key, no real account) gives an unsigned pkg,
    and the content passes the reference of the cases (`spec/paket/macos/pruefen.py`) and the reference of the manifest;
  * the role list, the signatures (hardened runtime, ad hoc), the plists (reference of `spec/dienst/macos/pruefen.py`);
  * preinstall and postinstall against the cases `macos-konto-*` (the script runs on the state `vorher` of a case and its result
    goes through the reference), against stand-ins for dscl, dseditgroup, chown, launchctl, stat and pkgutil;
  * werkbank-entfernen against the file list of the built package and the reference of the cases `macos-entfernen-*`.
The scripts honour the stand-ins only when they do not run as root (test mode in the scripts); the tests never run them as root.
macOS only: the tests need pkgbuild, productbuild, codesign, lsbom, mkbom and pkgutil and are skipped elsewhere.
"""
import json
import os
import re
import shutil
import stat
import subprocess
import sys
import tempfile
import unittest

HIER = os.path.dirname(os.path.abspath(__file__))
RUST = os.path.dirname(os.path.dirname(HIER))
SPEC = os.path.join(RUST, "spec")
SKRIPTE = os.path.join(HIER, "skripte")
STUB = os.path.join(HIER, "testhilfe", "stub.py")
WERKZEUGE = ("pkgbuild", "productbuild", "codesign", "lsbom", "mkbom", "pkgutil", "cc")


def modul(name, pfad):
    import importlib.util
    spec = importlib.util.spec_from_file_location(name, pfad)
    m = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(m)
    return m


BAU = modul("bau_macos_unter_test", os.path.join(HIER, "bau_macos.py"))
PRUEFEN = modul("pruefen_macos_unter_test", os.path.join(SPEC, "paket", "macos", "pruefen.py"))
DIENST = modul("pruefen_dienst_macos_unter_test", os.path.join(SPEC, "dienst", "macos", "pruefen.py"))
REFERENZ = modul("referenz_paket_unter_test", os.path.join(SPEC, "paket", "referenz.py"))
FAELLE = os.path.join(SPEC, "paket", "macos", "faelle")
ERWARTET = os.path.join(SPEC, "paket", "macos", "erwartet")

WRAPPER_NAMEN = ("dscl", "dseditgroup", "chown", "launchctl", "logger", "stat", "pgrep", "pkgutil")
MITTE = {}  # built once: tmp, pkg, ausgabe, payload tree


def lauf(argv, **kw):
    return subprocess.run(argv, capture_output=True, text=True, **kw)


def attrappen(ziel):
    os.makedirs(ziel)
    namen = list(BAU.PFLICHT_PROGRAMME) + ["such-mcp", "werkbank-modellweg"]
    for i, n in enumerate(namen, 1):
        quelle = os.path.join(ziel, n + ".c")
        with open(quelle, "w") as f:
            f.write(f"int main(void){{return {i};}}\n")
        r = lauf(["cc", "-arch", "arm64", "-o", os.path.join(ziel, n), quelle])
        assert r.returncode == 0, r.stderr
        os.remove(quelle)


def setUpModule():
    if sys.platform != "darwin":
        raise unittest.SkipTest("macOS only")
    fehlt = [w for w in WERKZEUGE if not shutil.which(w)]
    if fehlt:
        raise unittest.SkipTest("tools missing: " + ", ".join(fehlt))
    if os.getuid() == 0:
        raise unittest.SkipTest("the scripts honour stand-ins only when not root; run as a normal user")
    tmp = tempfile.mkdtemp(prefix="wb-pkgtest-")
    MITTE["tmp"] = tmp
    programme = os.path.join(tmp, "programme")
    attrappen(programme)
    ausgabe = os.path.join(tmp, "ausgabe")
    rc = BAU.main(["bauen", "--programme", programme, "--test", "--ausgabe", ausgabe])
    assert rc == 0, "build failed"
    MITTE["programme"] = programme
    MITTE["ausgabe"] = ausgabe
    MITTE["pkg"] = os.path.join(ausgabe, "werkbank-0.1.0-macos-arm64-test.pkg")
    voll = os.path.join(tmp, "voll")
    assert lauf(["pkgutil", "--expand-full", MITTE["pkg"], voll]).returncode == 0
    MITTE["nutzlast"] = os.path.join(voll, "werkbank-komponente.pkg", "Payload")
    exp = os.path.join(tmp, "exp")
    assert lauf(["pkgutil", "--expand", MITTE["pkg"], exp]).returncode == 0
    MITTE["bom"] = lauf(["lsbom", os.path.join(exp, "werkbank-komponente.pkg", "Bom")]).stdout


def tearDownModule():
    if MITTE.get("tmp"):
        shutil.rmtree(MITTE["tmp"], ignore_errors=True)


# ---------------------------------------------------------------- helpers for the scripts
class Umgebung:
    """A folder with stand-in tools, a state file and a copy of the payload as the root of a pretend volume."""

    def __init__(self, zustand):
        self.tmp = tempfile.mkdtemp(prefix="wb-skripttest-", dir=MITTE["tmp"])
        self.stubs = os.path.join(self.tmp, "stubs")
        os.makedirs(self.stubs)
        for n in WRAPPER_NAMEN:
            pfad = os.path.join(self.stubs, n)
            with open(pfad, "w") as f:
                f.write(f'#!/bin/sh\nexec "{sys.executable}" -I "{STUB}" {n} "$@"\n')
            os.chmod(pfad, 0o755)
        self.zustand_pfad = os.path.join(self.tmp, "zustand.json")
        self.root = os.path.join(self.tmp, "root")
        shutil.copytree(MITTE["nutzlast"], self.root, symlinks=True)
        self.zustand = {"users": {}, "groups": {}, "log": [], "konsole": 0, "prozess": False, "beleg": True,
                        "dateien": [z.split("\t")[0][2:] for z in MITTE["bom"].split("\n") if z.startswith("./") and z != "./"]}
        self.zustand.update(zustand)
        self.schreiben()

    def schreiben(self):
        with open(self.zustand_pfad, "w", encoding="utf-8") as f:
            json.dump(self.zustand, f)

    def lesen(self):
        with open(self.zustand_pfad, encoding="utf-8") as f:
            self.zustand = json.load(f)
        return self.zustand

    def start(self, skript, *args, ohne_wurzel=False):
        env = dict(os.environ)
        env.update({"WB_PRUEFPFAD": self.stubs, "WB_STUB_STATE": self.zustand_pfad, "TMPDIR": self.tmp})
        if not ohne_wurzel:
            env["WB_PRUEFWURZEL"] = self.root
        r = lauf(["/bin/sh", skript, *args], env=env, stdin=subprocess.DEVNULL)
        self.lesen()
        return r

    def pfade(self):
        """Every path of the pretend volume as an absolute path (files and folders), like the lists of the cases."""
        aus = []
        for w, ds, fs in os.walk(self.root):
            for n in ds + fs:
                aus.append("/" + os.path.relpath(os.path.join(w, n), self.root))
        return sorted(aus)


def stand_in_zustand(stand):
    users, groups = {}, {}
    for k in stand["konten"]:
        d = {"UniqueID": str(k["uid"]), "PrimaryGroupID": str(k["gid"]), "NFSHomeDirectory": k["heim"], "UserShell": k["shell"],
             "Password": "*" if k["passwort"] == "*" else "********"}
        if k["versteckt"]:
            d["IsHidden"] = "1"
        users[k["name"]] = d
    for g in stand["gruppen"]:
        groups[g["name"]] = {"PrimaryGroupID": str(g["gid"]), "GroupMembership": list(g["mitglieder"]), "Password": "*"}
    return {"users": users, "groups": groups}


def stand_aus_zustand(z):
    konten = [{"name": n, "uid": int(d["UniqueID"]), "gid": int(d["PrimaryGroupID"]), "heim": d["NFSHomeDirectory"],
               "shell": d["UserShell"], "versteckt": d.get("IsHidden") == "1", "passwort": "*" if d.get("Password") == "*" else "hash"}
              for n, d in z["users"].items()]
    gruppen = [{"name": n, "gid": int(d["PrimaryGroupID"]), "mitglieder": list(d.get("GroupMembership", []))}
               for n, d in z["groups"].items()]
    return {"konten": konten, "gruppen": gruppen}


def normal(stand):
    return {"konten": sorted(stand["konten"], key=lambda e: e["name"]),
            "gruppen": sorted(({**g, "mitglieder": sorted(g["mitglieder"])} for g in stand["gruppen"]), key=lambda e: e["name"])}


def lies(pfad):
    with open(pfad, encoding="utf-8") as f:
        return f.read()


def schreibe(pfad, text):
    with open(pfad, "w", encoding="utf-8") as f:
        f.write(text)


def fall_lesen(name):
    with open(os.path.join(FAELLE, name + ".json"), encoding="utf-8") as f:
        fall = PRUEFEN.streng(f.read())
    with open(os.path.join(ERWARTET, name + ".json"), encoding="utf-8") as f:
        erwartet = PRUEFEN.streng(f.read())
    return fall, erwartet


def halter_json_schreiben(root, uids):
    ordner = os.path.join(root, "Library/Werkbank/etc")
    os.makedirs(ordner, exist_ok=True)
    konten = ",\n".join(f'  "{u}": {{"person": null}}' for u in uids)
    with open(os.path.join(ordner, "halter.json"), "w") as f:
        f.write('{\n "fassung": 1,\n "konten": {\n' + konten + '\n },\n "rollen": {},\n "ziele": {},\n "server": {},\n "kids": {}\n}\n')


# ---------------------------------------------------------------- the build
class Bau(unittest.TestCase):
    def test_ergebnis_und_pruefsumme(self):
        pkg = MITTE["pkg"]
        self.assertTrue(os.path.isfile(pkg))
        with open(pkg + ".sha256") as f:
            summe, name = f.read().split()
        self.assertEqual(summe, BAU.sha256_datei(pkg))
        self.assertEqual(name, os.path.basename(pkg))
        with open(os.path.join(MITTE["ausgabe"], "werkbank-0.1.0-macos-arm64-test.manifest.json"), "rb") as f:
            self.assertIsNone(REFERENZ.manifest_code(f.read()))

    def test_pruefen_gruen_und_ohne_netz_ohne_signatur(self):
        self.assertEqual(BAU.main(["pruefen", MITTE["pkg"]]), 0)
        r = lauf(["pkgutil", "--check-signature", MITTE["pkg"]])
        self.assertNotEqual(r.returncode, 0)
        self.assertIn("no signature", r.stdout + r.stderr)
        quelle = lies(os.path.join(HIER, "bau_macos.py"))
        self.assertNotIn("--sign", quelle)
        self.assertIsNone(re.search(r"^\s*(import|from)\s+(urllib|socket|http|ssl|ftplib)", quelle, re.M), "no network module")

    def test_nutzlast_gegen_die_referenz_der_faelle(self):
        r = PRUEFEN.referenz({"form": "nutzlast", "bom": MITTE["bom"]})
        self.assertEqual(r, {"gueltig": True})
        self.assertNotIn("/._", MITTE["bom"])
        bom_zeilen = [z.split("\t") for z in MITTE["bom"].split("\n") if z]
        for pfad, modus, eigentuemer, *_ in bom_zeilen:
            self.assertEqual(eigentuemer, "0/0", pfad)

    def test_nutzlast_mit_attrappen_deckt_die_pflichtliste(self):
        pfade = {z.split("\t")[0].lower() for z in MITTE["bom"].split("\n") if z}
        self.assertTrue(PRUEFEN.PFLICHT <= pfade, sorted(PRUEFEN.PFLICHT - pfade))

    def test_signatur_und_rollenliste(self):
        wurzel = MITTE["nutzlast"]
        hashes = {}
        for ort in ("lib", "bin"):
            ordner = os.path.join(wurzel, "Library/Werkbank", ort)
            for n in os.listdir(ordner):
                if n == "werkbank-entfernen":
                    continue
                pfad = os.path.join(ordner, n)
                r = lauf(["codesign", "-d", "-vvv", pfad])
                text = r.stdout + r.stderr
                self.assertIn("(adhoc,runtime)", text, n)
                self.assertIn("TeamIdentifier=not set", text, n)
                self.assertEqual(lauf(["codesign", "--verify", "--strict", pfad]).returncode, 0, n)
                hashes[n] = re.search(r"^CDHash=([0-9a-f]{40})$", text, re.M).group(1)
        with open(os.path.join(wurzel, "Library/Werkbank/share/rollen-cdhash.json"), encoding="utf-8") as f:
            liste = PRUEFEN.streng(f.read())
        self.assertEqual(set(liste), {"fassung", "rollen"})
        self.assertEqual(liste["fassung"], 1)
        self.assertEqual(set(liste["rollen"]), {"halter", "hub", "bruecke", "oberflaeche"})
        alle = [h for hs in liste["rollen"].values() for h in hs]
        self.assertEqual(len(alle), len(set(alle)), "no cdhash in two roles")
        for h in alle:
            self.assertRegex(h, r"^[0-9a-f]{40}$")
        self.assertEqual(liste["rollen"]["halter"], [hashes["werkbank-halter"]])
        self.assertEqual(liste["rollen"]["oberflaeche"], [hashes["werkbank-anmelden"]])
        self.assertEqual(liste["rollen"]["bruecke"], [hashes["werkbank-modellweg"]])
        self.assertEqual(liste["rollen"]["hub"], [], "no program of the role hub was delivered")
        self.assertTrue(stat.S_IMODE(os.stat(os.path.join(wurzel, "Library/Werkbank/share/rollen-cdhash.json")).st_mode) == 0o644)

    def test_plists_gegen_die_referenz_des_dienstes(self):
        halter = lies(os.path.join(MITTE["nutzlast"], "Library/LaunchDaemons/werkbank.halter.plist"))
        f = {"inhalt": halter, "pfad": "/Library/LaunchDaemons/werkbank.halter.plist", "typ": "datei", "uid": 0, "gid": 0,
             "modus": "0644", "konten": {"p1": 501}}
        self.assertIsNone(DIENST.plist(f))
        self.assertEqual(lauf(["plutil", "-lint", os.path.join(MITTE["nutzlast"], "Library/LaunchDaemons/werkbank.halter.plist")]).returncode, 0)
        vorlage = lies(os.path.join(MITTE["nutzlast"], "Library/Werkbank/share/werkbank.dienst.plist.vorlage"))
        inhalt = vorlage.replace("@UID@", "501").replace("@NAME@", "p1")
        self.assertNotIn("@", inhalt)
        f = {"inhalt": inhalt, "pfad": "/Library/LaunchDaemons/werkbank.dienst.501.plist", "typ": "datei", "uid": 0, "gid": 0,
             "modus": "0644", "konten": {"p1": 501}}
        self.assertIsNone(DIENST.plist(f))
        self.assertNotIn("EnvironmentVariables", vorlage)

    def test_skripte_fragen_nicht(self):
        for n in ("preinstall", "postinstall"):
            roh = lies(os.path.join(SKRIPTE, n))
            for muster in BAU.SKRIPT_VERBOTEN:
                self.assertIsNone(re.search(muster, "\n".join(z for z in roh.split("\n") if not z.lstrip().startswith("#"))), (n, muster))
            self.assertTrue(os.access(os.path.join(SKRIPTE, n), os.X_OK), n)

    def test_fehler_des_bauwegs(self):
        tmp = tempfile.mkdtemp(dir=MITTE["tmp"])
        aus = os.path.join(tmp, "aus")

        def bauen(programme, *extra):
            return BAU.main(["bauen", "--programme", programme, "--ausgabe", aus, *extra])

        fehlt = os.path.join(tmp, "fehlt")
        shutil.copytree(MITTE["programme"], fehlt)
        os.remove(os.path.join(fehlt, "werkbank-halter"))
        self.assertEqual(bauen(fehlt, "--test"), 70)
        keine_macho = os.path.join(tmp, "keine-macho")
        shutil.copytree(MITTE["programme"], keine_macho)
        with open(os.path.join(keine_macho, "wb-dienst"), "w") as f:
            f.write("#!/bin/sh\n")
        self.assertEqual(bauen(keine_macho, "--test"), 65)
        gross = os.path.join(tmp, "gross")
        shutil.copytree(MITTE["programme"], gross)
        shutil.copyfile(os.path.join(gross, "such-mcp"), os.path.join(gross, "Fremd-Programm"))
        self.assertEqual(bauen(gross, "--test"), 65)
        eigener = os.path.join(tmp, "eigener-entferner")
        shutil.copytree(MITTE["programme"], eigener)
        shutil.copyfile(os.path.join(eigener, "such-mcp"), os.path.join(eigener, "werkbank-entfernen"))
        self.assertEqual(bauen(eigener, "--test"), 65, "werkbank-entfernen comes from the repository, not from the programs")
        self.assertEqual(bauen(MITTE["programme"], "--test", "--version", "1.2"), 64)
        self.assertEqual(bauen(MITTE["programme"]), 70, "a delivery build needs --sbom")
        self.assertFalse(os.path.exists(aus) and os.listdir(aus), "a failed build leaves no package")

    def test_gegenprobe_ist_rot_bei_veraendertem_paket(self):
        tmp = tempfile.mkdtemp(dir=MITTE["tmp"])
        exp = os.path.join(tmp, "exp")
        self.assertEqual(lauf(["pkgutil", "--expand", MITTE["pkg"], exp]).returncode, 0)
        # 1: a Distribution that allows both architectures
        pfad = os.path.join(exp, "Distribution")
        text = lies(pfad)
        schreibe(pfad, text.replace('hostArchitectures="arm64"', 'hostArchitectures="x86_64,arm64"'))
        neu = os.path.join(tmp, "arch.pkg")
        self.assertEqual(lauf(["pkgutil", "--flatten", exp, neu]).returncode, 0)
        with self.assertRaises(BAU.BauFehler) as k:
            BAU.gegenprobe(neu)
        self.assertEqual(k.exception.code, "paketinfo_architektur")
        schreibe(pfad, text)
        # 2: a script that opens a window
        skript = os.path.join(exp, "werkbank-komponente.pkg", "Scripts", "postinstall")
        roh = lies(skript)
        schreibe(skript, roh + '\nosascript -e "display dialog 1"\n')
        neu = os.path.join(tmp, "skript.pkg")
        self.assertEqual(lauf(["pkgutil", "--flatten", exp, neu]).returncode, 0)
        with self.assertRaises(BAU.BauFehler) as k:
            BAU.gegenprobe(neu)
        self.assertEqual(k.exception.code, "paketinfo_eingabe")


# ---------------------------------------------------------------- preinstall and postinstall against the cases
class Konto(unittest.TestCase):
    def test_nicht_als_root_ohne_pruefbetrieb_bricht_ab(self):
        for n in ("preinstall", "postinstall"):
            r = lauf(["/bin/sh", os.path.join(SKRIPTE, n)], env={"PATH": "/usr/bin:/bin"}, stdin=subprocess.DEVNULL)
            self.assertEqual(r.returncode, 1, n)
        r = lauf(["/bin/sh", os.path.join(MITTE["nutzlast"], "Library/Werkbank/bin/werkbank-entfernen"), "--purge"],
                 env={"PATH": "/usr/bin:/bin"}, stdin=subprocess.DEVNULL)
        self.assertEqual(r.returncode, 1)
        r = lauf(["/bin/sh", os.path.join(MITTE["nutzlast"], "Library/Werkbank/bin/werkbank-entfernen"), "--falsch"],
                 env={"PATH": "/usr/bin:/bin", "WB_PRUEFPFAD": "/nonexistent", "WB_PRUEFWURZEL": "/nonexistent"}, stdin=subprocess.DEVNULL)
        self.assertEqual(r.returncode, 64)

    def test_faelle_konto(self):
        namen = sorted(n[:-5] for n in os.listdir(FAELLE) if n.startswith("macos-konto-"))
        gelaufen = 0
        for name in namen:
            fall, erwartet = fall_lesen(name)
            with self.subTest(fall=name):
                if not PRUEFEN.stand_ok(fall["vorher"]):
                    self.assertEqual(erwartet, {"gueltig": False, "code": "paket.systemnutzer_form"})
                    continue
                gelaufen += 1
                kontonamen = {k["name"] for k in fall["vorher"]["konten"]}
                personen = [p for p in fall["personen"] if p in kontonamen]
                env = Umgebung(stand_in_zustand(fall["vorher"]))
                pre = env.start(os.path.join(SKRIPTE, "preinstall"))
                self.assertNotIn("-passwd", " ".join(env.zustand["log"]))
                if pre.returncode == 0:
                    uids = [k["uid"] for k in fall["vorher"]["konten"] if k["name"] in personen]
                    halter_json_schreiben(env.root, uids)
                    post = env.start(os.path.join(SKRIPTE, "postinstall"))
                    self.assertEqual(post.returncode, 0)
                nachher = stand_aus_zustand(env.zustand)
                f = {"form": "konto", "vorher": fall["vorher"], "nachher": nachher, "rc": pre.returncode, "personen": personen}
                # the script never produces a wrong outcome, whatever the case claims
                self.assertEqual(PRUEFEN.referenz(f), {"gueltig": True}, pre.stderr)
                if erwartet == {"gueltig": True}:
                    self.assertEqual(pre.returncode, fall["rc"])
                    self.assertEqual(normal(nachher), normal(fall["nachher"]))
                if pre.returncode == 24:
                    self.assertEqual(nachher, fall["vorher"], "code 24 changes nothing")
                    self.assertIn("Code 24", pre.stderr)
        self.assertGreaterEqual(gelaufen, 20)

    def test_postinstall_legt_dienst_und_ordner_an(self):
        fall, _ = fall_lesen("macos-konto-gut-neu")
        env = Umgebung(stand_in_zustand(fall["vorher"]))
        env.zustand["konsole"] = 501
        env.schreiben()
        self.assertEqual(env.start(os.path.join(SKRIPTE, "preinstall")).returncode, 0)
        r = env.start(os.path.join(SKRIPTE, "postinstall"))
        self.assertEqual(r.returncode, 0, r.stderr)
        self.assertEqual(r.stderr, "")
        z = env.zustand
        halter_uid = int(z["users"]["_wbhalter"]["UniqueID"])
        gruppe_nutzer = int(z["groups"]["_wbnutzer"]["PrimaryGroupID"])
        root = env.root
        # halter.json: strict JSON, closed form, the person at the console
        with open(os.path.join(root, "Library/Werkbank/etc/halter.json"), encoding="utf-8") as f:
            halter = PRUEFEN.streng(f.read())
        self.assertEqual(set(halter), {"fassung", "konten", "rollen", "ziele", "server", "kids"})
        self.assertEqual(halter["konten"], {"501": {"person": None}})
        # plist and start file of the service for the person
        plist = lies(os.path.join(root, "Library/LaunchDaemons/werkbank.dienst.501.plist"))
        f = {"inhalt": plist, "pfad": "/Library/LaunchDaemons/werkbank.dienst.501.plist", "typ": "datei", "uid": 0, "gid": 0,
             "modus": "0644", "konten": {"p1": 501}}
        self.assertIsNone(DIENST.plist(f))
        start = json.loads(lies(os.path.join(root, "Library/Werkbank/etc/dienst-501.json")))
        self.assertEqual(start["betrachter"]["person"], "p1")
        self.assertEqual(start["socket"]["ordner"], "/private/var/db/werkbank/dienst/501")
        # the folders of the contract table "Ordner" of the service part: owner from the log, mode from the file system
        log = z["log"]
        eigentuemer = {}
        for zeile in log:
            teile = zeile.split()
            if teile[0] == "chown":
                eigentuemer["/" + os.path.relpath(teile[2], root)] = teile[1]

        def zahl(wer):
            name, _, gruppe = wer.partition(":")
            uid = 0 if name == "root" else int(z["users"][name]["UniqueID"]) if name in z["users"] else int(name)
            gid = 0 if gruppe == "wheel" else int(z["groups"][gruppe]["PrimaryGroupID"]) if gruppe in z["groups"] else int(gruppe)
            return uid, gid

        eintraege = {}
        for pfad, wer in eigentuemer.items():
            uid, gid = zahl(wer)
            st = os.stat(root + pfad)
            eintraege[pfad] = {"typ": "ordner" if stat.S_ISDIR(st.st_mode) else "datei", "uid": uid, "gid": gid,
                               "modus": "%04o" % stat.S_IMODE(st.st_mode)}
        ordner_fall = {"form": "ordner", "halter_uid": halter_uid, "nutzer_gid": gruppe_nutzer,
                       "konten": {"p1": {"uid": 501, "gid": 20}}, "eintraege": eintraege}
        self.assertIsNone(DIENST.ordner(ordner_fall), eintraege)
        # launchd: the holder and the service, first taken out, then bootstrapped
        self.assertIn("launchctl bootstrap system " + os.path.join(root, "Library/LaunchDaemons/werkbank.halter.plist"), log)
        self.assertIn("launchctl bootstrap system " + os.path.join(root, "Library/LaunchDaemons/werkbank.dienst.501.plist"), log)
        self.assertIn("launchctl bootout system/werkbank.halter", log)
        self.assertEqual(z["groups"]["_wbnutzer"]["GroupMembership"], ["p1"])
        self.assertEqual(z["groups"]["_wbhalter"].get("GroupMembership", []), [])
        # a second run (update) keeps halter.json and adds nothing twice
        r = env.start(os.path.join(SKRIPTE, "postinstall"))
        self.assertEqual(r.returncode, 0)
        halter2 = json.loads(lies(os.path.join(root, "Library/Werkbank/etc/halter.json")))
        self.assertEqual(halter2["konten"], {"501": {"person": None}})
        self.assertEqual(env.zustand["groups"]["_wbnutzer"]["GroupMembership"], ["p1"])

    def test_postinstall_ohne_person_an_der_konsole(self):
        fall, _ = fall_lesen("macos-konto-gut-neu")
        env = Umgebung(stand_in_zustand(fall["vorher"]))
        env.zustand["konsole"] = 0
        env.schreiben()
        self.assertEqual(env.start(os.path.join(SKRIPTE, "preinstall")).returncode, 0)
        self.assertEqual(env.start(os.path.join(SKRIPTE, "postinstall")).returncode, 0)
        halter = json.loads(lies(os.path.join(env.root, "Library/Werkbank/etc/halter.json")))
        self.assertEqual(halter["konten"], {})
        self.assertFalse([p for p in env.pfade() if "werkbank.dienst." in p and p.endswith(".plist")])
        self.assertEqual(env.zustand["groups"]["_wbnutzer"].get("GroupMembership", []), [])

    def test_postinstall_ergaenzt_bestehende_halter_json(self):
        fall, _ = fall_lesen("macos-konto-gut-neu")
        env = Umgebung(stand_in_zustand(fall["vorher"]))
        env.zustand["konsole"] = 501
        env.schreiben()
        halter_json_schreiben(env.root, [777])
        self.assertEqual(env.start(os.path.join(SKRIPTE, "preinstall")).returncode, 0)
        self.assertEqual(env.start(os.path.join(SKRIPTE, "postinstall")).returncode, 0)
        halter = json.loads(lies(os.path.join(env.root, "Library/Werkbank/etc/halter.json")))
        self.assertEqual(sorted(halter["konten"]), ["501", "777"])

    def test_postinstall_nicht_auf_fremdem_volume(self):
        fall, _ = fall_lesen("macos-konto-gut-neu")
        env = Umgebung(stand_in_zustand(fall["vorher"]))
        r = env.start(os.path.join(SKRIPTE, "postinstall"), "/pkg", "/", "/Volumes/Fremd")
        self.assertEqual(r.returncode, 0)
        self.assertFalse(os.path.exists(os.path.join(env.root, "Library/Werkbank/etc")))
        self.assertFalse([z for z in env.zustand["log"] if z.startswith("launchctl")])


# ---------------------------------------------------------------- werkbank-entfernen against the file list of the build
class Entfernen(unittest.TestCase):
    def aufbauen(self):
        """A pretend volume after an installation: payload, postinstall for p1, secrets in the store, foreign files."""
        fall, _ = fall_lesen("macos-konto-gut-neu")
        env = Umgebung(stand_in_zustand(fall["vorher"]))
        env.zustand["konsole"] = 501
        env.schreiben()
        self.assertEqual(env.start(os.path.join(SKRIPTE, "preinstall")).returncode, 0)
        self.assertEqual(env.start(os.path.join(SKRIPTE, "postinstall")).returncode, 0)
        geheim = os.path.join(env.root, "private/var/db/werkbank/halter/geheim/501")
        os.makedirs(geheim)
        with open(os.path.join(geheim, "anmeldung.copilot"), "w") as f:
            f.write("synthetic-value-not-a-secret")
        for rel in ("Library/LaunchDaemons/com.beispiel.plist", "Users/p1/Dokumente/notiz.txt"):
            os.makedirs(os.path.dirname(os.path.join(env.root, rel)), exist_ok=True)
            with open(os.path.join(env.root, rel), "w") as f:
                f.write("x")
        return env

    def payload_dateien(self):
        return {"/" + z.split("\t")[0][2:] for z in MITTE["bom"].split("\n") if z and len(z.split("\t")) == 5}

    def fall(self, art, env, vorher, rest):
        return {"form": "entfernen", "art": art, "vorher": vorher, "nachher": env.pfade(),
                "konto_nachher": "_wbhalter" in env.zustand["users"], "rest_der_uid": rest, "beleg_nachher": env.zustand["beleg"]}

    def gemeinsam(self, env, vorher):
        nachher = set(env.pfade())
        # every file of the built package is gone, and so are the per-person plist, /Library/Werkbank and the store of etc
        for pfad in self.payload_dateien():
            self.assertNotIn(pfad, nachher, pfad)
        for pfad in ("/Library/Werkbank", "/Library/LaunchDaemons/werkbank.dienst.501.plist", "/Library/Werkbank/etc"):
            self.assertNotIn(pfad, nachher, pfad)
        # the system folders of the package stay, the foreign files stay
        for pfad in ("/Library", "/Library/LaunchDaemons", "/private", "/private/etc", "/private/etc/paths.d",
                     "/Library/LaunchDaemons/com.beispiel.plist", "/Users/p1/Dokumente/notiz.txt"):
            self.assertIn(pfad, nachher, pfad)
        log = env.zustand["log"]
        self.assertIn("launchctl bootout system/werkbank.halter", log)
        self.assertIn("launchctl bootout system/werkbank.dienst.501", log)
        self.assertIn("pkgutil --forget werkbank.paket", log)

    def test_liste_des_pakets_gegen_das_entfernen(self):
        env = self.aufbauen()
        vorher = env.pfade()
        for pfad in self.payload_dateien():
            self.assertIn(pfad, vorher, pfad)
        r = env.start(os.path.join(env.root, "Library/Werkbank/bin/werkbank-entfernen"))
        self.assertEqual(r.returncode, 0, r.stderr)
        self.gemeinsam(env, vorher)
        f = self.fall("entfernen", env, vorher, False)
        self.assertEqual(PRUEFEN.referenz(f), {"gueltig": True})
        self.assertTrue(f["konto_nachher"])
        self.assertIn("/private/var/db/werkbank/halter/geheim/501/anmeldung.copilot", env.pfade())

    def test_purge_ohne_rest_loescht_alles(self):
        env = self.aufbauen()
        vorher = env.pfade()
        r = env.start(os.path.join(env.root, "Library/Werkbank/bin/werkbank-entfernen"), "--purge")
        self.assertEqual(r.returncode, 0, r.stderr)
        self.gemeinsam(env, vorher)
        f = self.fall("purge", env, vorher, False)
        self.assertEqual(PRUEFEN.referenz(f), {"gueltig": True})
        self.assertFalse(f["konto_nachher"])
        self.assertFalse([p for p in env.pfade() if p.startswith("/private/var/db/werkbank")])
        for name in ("_wbhalter",):
            self.assertNotIn(name, env.zustand["users"])
        for name in ("_wbhalter", "_wbnutzer"):
            self.assertNotIn(name, env.zustand["groups"])
        self.assertIn("p1", env.zustand["users"])

    def test_purge_mit_rest_der_uid_laesst_konto_stehen(self):
        env = self.aufbauen()
        env.zustand["users"]["_wbhalter"]["UniqueID"] = str(os.getuid())
        env.schreiben()
        vorher = env.pfade()
        r = env.start(os.path.join(env.root, "Library/Werkbank/bin/werkbank-entfernen"), "--purge")
        self.assertEqual(r.returncode, 0, r.stderr)
        self.assertIn("werkbank: Konto _wbhalter und Gruppen bleiben, Code 23", r.stderr)
        f = self.fall("purge", env, vorher, True)
        self.assertEqual(PRUEFEN.referenz(f), {"gueltig": True})
        self.assertTrue(f["konto_nachher"])
        self.assertIn("_wbnutzer", env.zustand["groups"])

    def test_purge_mit_laufendem_prozess_laesst_konto_stehen(self):
        env = self.aufbauen()
        env.zustand["prozess"] = True
        env.schreiben()
        vorher = env.pfade()
        r = env.start(os.path.join(env.root, "Library/Werkbank/bin/werkbank-entfernen"), "--purge")
        self.assertEqual(r.returncode, 0, r.stderr)
        self.assertIn("Code 23", r.stderr)
        self.assertEqual(PRUEFEN.referenz(self.fall("purge", env, vorher, True)), {"gueltig": True})
        self.assertIn("_wbhalter", env.zustand["users"])

    def test_pfade_ausserhalb_des_lieferumfangs_im_beleg_werden_nie_geloescht(self):
        env = self.aufbauen()
        env.zustand["dateien"] += ["Library/Werkbank/../../Users/p1/Dokumente/notiz.txt", "Users/p1/Dokumente/notiz.txt",
                                   "/Users/p1/Dokumente/notiz.txt"]
        env.schreiben()
        r = env.start(os.path.join(env.root, "Library/Werkbank/bin/werkbank-entfernen"))
        self.assertEqual(r.returncode, 0, r.stderr)
        self.assertTrue(os.path.isfile(os.path.join(env.root, "Users/p1/Dokumente/notiz.txt")))

    def test_fremde_datei_in_library_werkbank_bleibt_und_wird_gemeldet(self):
        env = self.aufbauen()
        eigene = os.path.join(env.root, "Library/Werkbank/share/eigene-notiz.txt")
        with open(eigene, "w") as f:
            f.write("x")
        r = env.start(os.path.join(env.root, "Library/Werkbank/bin/werkbank-entfernen"))
        self.assertEqual(r.returncode, 0, r.stderr)
        self.assertTrue(os.path.isfile(eigene))
        self.assertIn("enthaelt noch Dateien", r.stderr)


if __name__ == "__main__":
    unittest.main()
