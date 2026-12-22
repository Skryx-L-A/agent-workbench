"""The copied lints of a crate never differ silently from the lints of the workspace.

A crate that needs `unsafe` cannot take `[lints] workspace = true`: the workspace forbids `unsafe_code`, and a `forbid`
cannot be lowered by an `allow` in one module. Such a crate carries its own copy of `[lints.rust]` and `[lints.clippy]`.
This test compares every entry of the copy with `[workspace.lints.*]` of rust/Cargo.toml (decision of the orchestrator,
02.12.2026). The one allowed difference is `unsafe_code = "deny"`. Every other difference is red with the crate, the
entry, the value in the crate and the value in the workspace: a missing entry, an extra entry, another level, another
priority, another tool table.

KOPIE_PFLICHT names the crates checked here: every crate of the tree with an own copy (decision of the orchestrator,
02.12.2026), and a copy in the tree that the list does not name is red too. alt: only winsys; the other crates with a
copy were measured by hand (`python3 -I -B tools/test_lints_abgleich.py messen`, it only reports).

FORBID_PFLICHT names the files that must carry `#![forbid(unsafe_code)]` because a contract says so, each with the
place in the contract. For the crates of KOPIE_PFLICHT no contract asks for it: winsys holds the Win32 calls of the
starter, its `unsafe` stands in src/sys/windows.rs (contract windows-einschluss, rust/spec/windows-einschluss/README.md,
addendum of 01.12.2026 "Frist der Steuer-Pipe, exklusiver TCP-Hörer, Fensterstation und Desktop", point 4 "`unsafe` in
winsys"), so its src/lib.rs carries `#![deny(unsafe_code)]`. The contracts of bruecke and dienst
(rust/spec/bruecke/VERTRAG.md and rust/spec/dienst/VERTRAG.md, point 1 "`unsafe` nur in `src/sys/windows.rs`") say the
same of their crates: the lints of the workspace with `unsafe_code = "deny"` instead of `forbid`.
The list is empty; the check runs for every entry it gets.

The manifests are read by a small reader of the subset that lint tables use (`name = "level"` and
`name = { level = "...", priority = <n> }`); any other line in a lint table is red, never guessed. Python 3.9 and later,
standard library only. Run as `python3 -I -B test_lints_abgleich.py` (the gate `vertraege`, third step).
"""

import os
import re
import shutil
import sys
import tempfile
import unittest

RUST = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))

KOPIE_PFLICHT = (
    "bruecke",
    "dienst",
    "dienstrahmen",
    "dllsuche",
    "einschluss",
    "peerkanal",
    "plattform",
    "plattform-helfer",
    "winsys",
)
# (crate, file below the crate folder, place in the contract)
FORBID_PFLICHT = ()
ERLAUBT = {("rust", "unsafe_code"): {"level": "deny", "priority": 0}}
FORBID_ZEILE = "#![forbid(unsafe_code)]"

_KOPF = re.compile(r"^\[([A-Za-z0-9_.-]+)\]$")
_SCHLUESSEL = re.compile(r"^([A-Za-z0-9_-]+)\s*=\s*(.+)$")
_TEXT = re.compile(r'^"([^"\\]*)"$')
_ZAHL = re.compile(r"^[+-]?[0-9]+$")


class Lesefehler(Exception):
    pass


def _ohne_kommentar(zeile):
    drin = False
    for i, z in enumerate(zeile):
        if z == '"':
            drin = not drin
        elif z == "#" and not drin:
            return zeile[:i]
    return zeile


def _wert(text, wo):
    text = text.strip()
    m = _TEXT.match(text)
    if m:
        return {"level": m.group(1), "priority": 0}
    if text.startswith("{") and text.endswith("}"):
        tabelle = {}
        innen = text[1:-1].strip()
        for teil in [t.strip() for t in innen.split(",")] if innen else []:
            m = _SCHLUESSEL.match(teil)
            if not m:
                raise Lesefehler("%s: cannot read %r" % (wo, text))
            k, v = m.group(1), m.group(2).strip()
            if k in tabelle:
                raise Lesefehler("%s: %s twice in %r" % (wo, k, text))
            if _TEXT.match(v):
                tabelle[k] = _TEXT.match(v).group(1)
            elif _ZAHL.match(v):
                tabelle[k] = int(v)
            else:
                raise Lesefehler("%s: cannot read %r" % (wo, text))
        if "level" not in tabelle or set(tabelle) - {"level", "priority"}:
            raise Lesefehler("%s: a lint table needs level and knows only level and priority: %r" % (wo, text))
        tabelle.setdefault("priority", 0)
        return tabelle
    raise Lesefehler("%s: cannot read %r" % (wo, text))


def lints_lesen(pfad, vorsilbe):
    """The lint tables of one manifest: ({tool: {lint: value}}, workspace flag of [lints]).

    vorsilbe is "workspace.lints" for the root manifest and "lints" for a crate."""
    werkzeuge, erbt, abschnitt = {}, None, None
    with open(pfad, encoding="utf-8") as f:
        zeilen = f.read().splitlines()
    for nr, roh in enumerate(zeilen, 1):
        zeile = _ohne_kommentar(roh).strip()
        if not zeile:
            continue
        wo = "%s:%d" % (pfad, nr)
        if zeile.startswith("["):
            m = _KOPF.match(zeile)
            name = m.group(1) if m else zeile
            if name == vorsilbe:
                abschnitt = ("", None)
            elif name.startswith(vorsilbe + "."):
                werkzeug = name[len(vorsilbe) + 1:]
                if not m or "." in werkzeug:
                    raise Lesefehler("%s: cannot read the table %s" % (wo, zeile))
                if werkzeug in werkzeuge:
                    raise Lesefehler("%s: the table %s comes twice" % (wo, zeile))
                werkzeuge[werkzeug] = {}
                abschnitt = (werkzeug, werkzeuge[werkzeug])
            else:
                abschnitt = None
            continue
        if abschnitt is None:
            continue
        m = _SCHLUESSEL.match(zeile)
        if not m:
            raise Lesefehler("%s: cannot read %r" % (wo, zeile))
        name, wert = m.group(1), m.group(2).strip()
        if abschnitt[1] is None:
            if vorsilbe == "lints" and name == "workspace" and wert in ("true", "false"):
                erbt = wert == "true"
                continue
            raise Lesefehler("%s: cannot read %r in [%s]" % (wo, zeile, vorsilbe))
        if name in abschnitt[1]:
            raise Lesefehler("%s: %s twice in [%s.%s]" % (wo, name, vorsilbe, abschnitt[0]))
        abschnitt[1][name] = _wert(wert, wo)
    return werkzeuge, erbt


def zeigen(wert):
    if wert is None:
        return "(missing)"
    if wert["priority"] == 0:
        return '"%s"' % wert["level"]
    return '{ level = "%s", priority = %d }' % (wert["level"], wert["priority"])


def abweichungen(rust, crate):
    """Every difference of the copy of one crate as a line: crate, entry, value in the crate, value in the workspace."""
    ws, _ = lints_lesen(os.path.join(rust, "Cargo.toml"), "workspace.lints")
    manifest = os.path.join(rust, "crates", crate, "Cargo.toml")
    eigen, erbt = lints_lesen(manifest, "lints")
    if erbt:
        return ["%s: has [lints] workspace = true and no own copy" % crate]
    if not eigen:
        return ["%s: has no [lints.*] table" % crate]
    zeilen = []
    for werkzeug in sorted(set(ws) | set(eigen)):
        w, e = ws.get(werkzeug), eigen.get(werkzeug)
        if w is None or e is None:
            zeilen.append("%s: [lints.%s]: %s in the crate, %s in the workspace" % (
                crate, werkzeug, "missing" if e is None else "present", "missing" if w is None else "present"))
        for name in sorted(set(w or {}) | set(e or {})):
            wv, ev = (w or {}).get(name), (e or {}).get(name)
            if ev == wv:
                continue
            if ERLAUBT.get((werkzeug, name)) is not None and ev == ERLAUBT[(werkzeug, name)]:
                continue
            zeilen.append("%s: [lints.%s] %s: crate %s, workspace %s" % (crate, werkzeug, name, zeigen(ev), zeigen(wv)))
    return zeilen


def forbid_fehlt(rust, liste):
    zeilen = []
    for crate, datei, stelle in liste:
        pfad = os.path.join(rust, "crates", crate, datei)
        try:
            with open(pfad, encoding="utf-8") as f:
                da = any(z.strip() == FORBID_ZEILE for z in f.read().splitlines())
        except OSError as fehler:
            zeilen.append("%s: %s cannot be read (%s); %s says it carries %s" % (crate, datei, fehler.strerror, stelle, FORBID_ZEILE))
            continue
        if not da:
            zeilen.append("%s: %s lacks the line %s (%s)" % (crate, datei, FORBID_ZEILE, stelle))
    return zeilen


def pruefen(rust, kopien=KOPIE_PFLICHT, forbid=FORBID_PFLICHT):
    zeilen = []
    for crate in kopien:
        try:
            zeilen += abweichungen(rust, crate)
        except (OSError, Lesefehler) as fehler:
            zeilen.append("%s: %s" % (crate, fehler))
    return zeilen + forbid_fehlt(rust, forbid)


def kopien_im_baum(rust):
    crates = os.path.join(rust, "crates")
    namen = []
    for name in sorted(os.listdir(crates)):
        manifest = os.path.join(crates, name, "Cargo.toml")
        if os.path.isfile(manifest):
            eigen, erbt = lints_lesen(manifest, "lints")
            if eigen and not erbt:
                namen.append(name)
    return namen


class Baum:
    """A throwaway rust/ with the real root manifest and the real manifests of the given crates."""

    def __init__(self, crates):
        self.ort = tempfile.mkdtemp(prefix="lints-abgleich.")
        self.rust = os.path.join(self.ort, "rust")
        os.makedirs(os.path.join(self.rust, "crates"))
        shutil.copyfile(os.path.join(RUST, "Cargo.toml"), os.path.join(self.rust, "Cargo.toml"))
        for crate in crates:
            os.makedirs(os.path.join(self.rust, "crates", crate, "src"))
            shutil.copyfile(os.path.join(RUST, "crates", crate, "Cargo.toml"), self.datei(crate))

    def datei(self, crate=None, rel="Cargo.toml"):
        if crate is None:
            return os.path.join(self.rust, rel)
        return os.path.join(self.rust, "crates", crate, rel)

    def ersetzen(self, pfad, alt, neu):
        with open(pfad, encoding="utf-8") as f:
            text = f.read()
        if text.count(alt) != 1:
            raise AssertionError("%r is not once in %s" % (alt, pfad))
        with open(pfad, "w", encoding="utf-8") as f:
            f.write(text.replace(alt, neu))

    def schreiben(self, pfad, text):
        with open(pfad, "w", encoding="utf-8") as f:
            f.write(text)

    def weg(self):
        shutil.rmtree(self.ort)


class EchterBaum(unittest.TestCase):
    def test_kopien_gleich_dem_workspace(self):
        zeilen = pruefen(RUST)
        self.assertEqual(zeilen, [], "the copied lints differ from [workspace.lints]:\n" + "\n".join(zeilen))

    def test_jede_pflicht_hat_eine_kopie(self):
        im_baum = kopien_im_baum(RUST)
        for crate in KOPIE_PFLICHT:
            self.assertIn(crate, im_baum)

    def test_jede_kopie_ist_pflicht(self):
        fehlt = sorted(set(kopien_im_baum(RUST)) - set(KOPIE_PFLICHT))
        self.assertEqual(fehlt, [], "crates with an own lint copy that KOPIE_PFLICHT does not name: " + ", ".join(fehlt))


class Faelle(unittest.TestCase):
    """Case and counter-test: each change of a copy in a throwaway tree is red; the unchanged copy is green."""

    def setUp(self):
        self.b = Baum(["winsys"])
        self.addCleanup(self.b.weg)

    def rot(self, *teile):
        zeilen = pruefen(self.b.rust, ("winsys",), ())
        self.assertTrue(zeilen, "no difference found")
        text = "\n".join(zeilen)
        for t in teile:
            self.assertIn(t, text)
        return zeilen

    def test_gegenprobe_unveraendert_gruen(self):
        self.assertEqual(pruefen(self.b.rust, ("winsys",), ()), [])

    def test_gegenprobe_gleiche_form_anders_geschrieben(self):
        self.b.ersetzen(self.b.datei("winsys"), 'todo = "warn"', 'todo = { level = "warn", priority = 0 }  # same value')
        self.assertEqual(pruefen(self.b.rust, ("winsys",), ()), [])

    def test_andere_prioritaet(self):
        self.b.ersetzen(self.b.datei("winsys"), 'pedantic = { level = "warn", priority = -1 }', 'pedantic = "warn"')
        self.rot('winsys: [lints.clippy] pedantic: crate "warn", workspace { level = "warn", priority = -1 }')

    def test_anderer_wert(self):
        self.b.ersetzen(self.b.datei("winsys"), 'missing_docs = "warn"', 'missing_docs = "allow"')
        self.rot('winsys: [lints.rust] missing_docs: crate "allow", workspace "warn"')

    def test_fehlender_eintrag(self):
        self.b.ersetzen(self.b.datei("winsys"), 'todo = "warn"\n', "")
        self.rot('winsys: [lints.clippy] todo: crate (missing), workspace "warn"')

    def test_zusaetzlicher_eintrag(self):
        self.b.ersetzen(self.b.datei("winsys"), 'todo = "warn"\n', 'todo = "warn"\nexpect_used = "allow"\n')
        self.rot('winsys: [lints.clippy] expect_used: crate "allow", workspace (missing)')

    def test_neuer_eintrag_im_workspace(self):
        self.b.ersetzen(self.b.datei(), 'todo = "warn"\n', 'todo = "warn"\nexpect_used = "warn"\n')
        self.rot('winsys: [lints.clippy] expect_used: crate (missing), workspace "warn"')

    def test_unsafe_code_nur_deny(self):
        self.b.ersetzen(self.b.datei("winsys"), 'unsafe_code = "deny"', 'unsafe_code = "allow"')
        self.rot('winsys: [lints.rust] unsafe_code: crate "allow", workspace "forbid"')

    def test_unsafe_code_deny_mit_prioritaet(self):
        self.b.ersetzen(self.b.datei("winsys"), 'unsafe_code = "deny"', 'unsafe_code = { level = "deny", priority = 1 }')
        self.rot('winsys: [lints.rust] unsafe_code: crate { level = "deny", priority = 1 }, workspace "forbid"')

    def test_unsafe_code_fehlt(self):
        self.b.ersetzen(self.b.datei("winsys"), 'unsafe_code = "deny"\n', "")
        self.rot('winsys: [lints.rust] unsafe_code: crate (missing), workspace "forbid"')

    def test_fehlende_tabelle(self):
        pfad = self.b.datei("winsys")
        with open(pfad, encoding="utf-8") as f:
            text = f.read()
        self.b.schreiben(pfad, text[:text.index("[lints.clippy]")])
        self.rot("winsys: [lints.clippy]: missing in the crate, present in the workspace",
                 'winsys: [lints.clippy] pedantic: crate (missing), workspace { level = "warn", priority = -1 }')

    def test_zusaetzliche_tabelle(self):
        pfad = self.b.datei("winsys")
        with open(pfad, encoding="utf-8") as f:
            text = f.read()
        self.b.schreiben(pfad, text + '\n[lints.rustdoc]\nbroken_intra_doc_links = "deny"\n')
        self.rot("winsys: [lints.rustdoc]: present in the crate, missing in the workspace",
                 'winsys: [lints.rustdoc] broken_intra_doc_links: crate "deny", workspace (missing)')

    def test_unlesbare_zeile_ist_rot(self):
        self.b.ersetzen(self.b.datei("winsys"), 'todo = "warn"', "todo.level = 'warn'")
        self.rot("winsys: ", "cannot read")

    def test_erbt_statt_kopie(self):
        pfad = self.b.datei("winsys")
        with open(pfad, encoding="utf-8") as f:
            text = f.read()
        self.b.schreiben(pfad, text[:text.index("[lints.rust]")] + "[lints]\nworkspace = true\n")
        self.rot("winsys: has [lints] workspace = true and no own copy")

    def test_forbid_pflicht(self):
        liste = (("winsys", "src/lib.rs", "contract X, point 1"),)
        lib = self.b.datei("winsys", "src/lib.rs")
        self.b.schreiben(lib, "//! #![forbid(unsafe_code)] only in a comment\n#![deny(unsafe_code)]\n")
        zeilen = pruefen(self.b.rust, ("winsys",), liste)
        self.assertEqual(zeilen, ["winsys: src/lib.rs lacks the line #![forbid(unsafe_code)] (contract X, point 1)"])
        self.b.schreiben(lib, "//! Doc.\n\n#![forbid(unsafe_code)]\n")
        self.assertEqual(pruefen(self.b.rust, ("winsys",), liste), [])
        zeilen = pruefen(self.b.rust, ("winsys",), (("winsys", "src/main.rs", "contract X, point 2"),))
        self.assertEqual(len(zeilen), 1)
        self.assertIn("winsys: src/main.rs cannot be read", zeilen[0])


def messen():
    """Report of every crate with an own copy; never red."""
    for crate in kopien_im_baum(RUST):
        try:
            zeilen = abweichungen(RUST, crate)
        except (OSError, Lesefehler) as fehler:
            zeilen = ["%s: %s" % (crate, fehler)]
        art = "checked" if crate in KOPIE_PFLICHT else "measured"
        print("%s (%s): %s" % (crate, art, "no difference besides the allowed unsafe_code = \"deny\"" if not zeilen else "differs"))
        for z in zeilen:
            print("  " + z)
    return 0


if __name__ == "__main__":
    if sys.argv[1:] == ["messen"]:
        raise SystemExit(messen())
    unittest.main()
