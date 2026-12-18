#!/usr/bin/env python3
"""The delivered foreign runtimes of the package (contract rust/spec/fremdlaufzeit).

Part A checks whether a release of Node carries libuv 1.53.0 or newer, offline, against a stored evidence file whose sha256 stands in
rust/paket/fremdlaufzeit/belege.txt. Part B checks that a new release of a delivered runtime (kind `geliefert` in laufzeiten.txt) is
taken in consistently: rust/paket/fremdlaufzeit/aufnahmen.txt carries only what the other lists do not (input, previous release,
evidence, decision, date); version, sha256, licence and origin are read from laufzeiten.txt and the positive list and compared.

Usage:
  python3 -I -B fremdlaufzeit.py libuv --fassung <a.b.c> --quelle kopf|index|alle [--rust <dir>]
  python3 -I -B fremdlaufzeit.py belege [--rust <dir>]
  python3 -I -B fremdlaufzeit.py holen --netz --fassung <a.b.c> --form kopf|index --ausgabe <dir>
  python3 -I -B fremdlaufzeit.py aufnahme [--rust <dir>]
Only `holen` opens a connection, and only with `--netz`; a human or an admin calls it, never a gate or a test.
Exit: 0 green, 64 wrong call, 65 a finding, 69 `holen` could not fetch. Every finding is a line `fremdlaufzeit.<code>: <reason>` on stderr.

The form of the field `uv` and the limit come from node-libuv.py (function uv_zahlen, constant MINDEST_UV); the checks of the runtime list
and of the foreign files come from bau.py (laufzeiten_pruefen, fremd_pruefen). Both modules are loaded from the folder of this file and
are not changed. Standard library only.
"""
import datetime
import hashlib
import importlib.util
import io
import json
import os
import re
import stat
import sys
import tarfile
import urllib.request

HIER = os.path.dirname(os.path.abspath(__file__))
FORMEN = ("kopf", "index")
FASSUNG = re.compile(r"(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)")
HEX = re.compile(r"[0-9a-f]{64}")
DATUM = re.compile(r"([0-9]{2})\.([0-9]{2})\.([0-9]{4})")
DATEINAME = re.compile(r"[a-z0-9._-]{1,100}")
NAME = re.compile(r"[a-z0-9][a-z0-9-]*")
KOPF_MAX = 64 << 10
INDEX_MAX = 16 << 20
MAKROS = ("UV_VERSION_MAJOR", "UV_VERSION_MINOR", "UV_VERSION_PATCH", "UV_VERSION_IS_RELEASE")
DEFINE_NAME = re.compile(r"[ \t]*#[ \t]*define[ \t]+([A-Za-z_][A-Za-z0-9_]*)")
DEFINE_ZAHL = re.compile(r"[ \t]*#[ \t]*define[ \t]+([A-Z_]+)[ \t]+([0-9]+)[ \t]*(/\*.*?\*/|//.*)?[ \t]*")
KENNUNG = re.compile(r"GHSA(-[23456789cfghjmpqrvwx]{4}){3}|CVE-[0-9]{4}-[0-9]{4,}")
ENTSCHEID = re.compile(r"Entscheid des Orchestrators ([0-9]{2}\.[0-9]{2}\.[0-9]{4})")
WEITERE = 20


class Befund(Exception):
    def __init__(self, code, grund, exit_code=65):
        super().__init__(f"{code}: {grund}")
        self.code, self.grund, self.exit_code = code, grund, exit_code


def modul(name, datei):
    """Loads a module of this folder by its file (the folder is not on sys.path under -I)."""
    spec = importlib.util.spec_from_file_location(name, os.path.join(HIER, datei))
    m = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(m)
    return m


_MODULE = {}


def node_libuv():
    if "nl" not in _MODULE:
        _MODULE["nl"] = modul("fremdlaufzeit_node_libuv", "node-libuv.py")
    return _MODULE["nl"]


def bau():
    if "bau" not in _MODULE:
        _MODULE["bau"] = modul("fremdlaufzeit_bau", "bau.py")
    return _MODULE["bau"]


def datum_gueltig(text):
    m = DATUM.fullmatch(text)
    if not m:
        return False
    try:
        datetime.date(int(m.group(3)), int(m.group(2)), int(m.group(1)))
    except ValueError:
        return False
    return True


def herkunft_soll(fassung, form):
    if form == "kopf":
        return f"https://nodejs.org/dist/v{fassung}/node-v{fassung}.tar.gz"
    return "https://nodejs.org/dist/index.json"


def roh_lesen(pfad):
    """Bytes of a list file, or None if it is missing."""
    if not os.path.isfile(pfad):
        return None
    with open(pfad, "rb") as f:
        return f.read()


# ---------------------------------------------------------------------------------------------------- part A: evidence list

def belege_lesen(rust):
    """rust/paket/fremdlaufzeit/belege.txt -> ([dict per line], [(code, reason)]). Codes beleg_form, beleg_doppelt."""
    roh = roh_lesen(os.path.join(rust, "paket", "fremdlaufzeit", "belege.txt"))
    if roh is None:
        return [], [("beleg_form", "Belegliste paket/fremdlaufzeit/belege.txt fehlt")]
    probleme, zeilen, gesehen = [], [], set()
    if b"\r" in roh or not roh.isascii():
        probleme.append(("beleg_form", "Belegliste hat ein CR oder ein Zeichen ausserhalb von ASCII"))
    for nr, z in enumerate(roh.decode("ascii", errors="replace").split("\n"), 1):
        if not z.strip() or z.lstrip().startswith("#"):
            continue
        f = [x.strip() for x in z.split("|")]
        if len(f) != 8 or f[0] != "B" or "" in f:
            probleme.append(("beleg_form", f"Zeile {nr}: nicht acht Felder mit B vorn, oder ein Feld ist leer"))
            continue
        _, fassung, form, datei, sha, herkunft, archiv, abgerufen = f
        fehler = None
        if not FASSUNG.fullmatch(fassung):
            fehler = "Fassung hat nicht die Form a.b.c"
        elif form not in FORMEN:
            fehler = "Form ist nicht kopf oder index"
        elif not DATEINAME.fullmatch(datei) or datei in (".", ".."):
            fehler = "Dateiname hat falsche Form"
        elif not HEX.fullmatch(sha):
            fehler = "sha256 hat nicht 64 kleine Hexziffern"
        elif (form == "kopf" and not HEX.fullmatch(archiv)) or (form == "index" and archiv != "-"):
            fehler = "sha256 des Archivs: bei kopf 64 kleine Hexziffern, bei index das Zeichen -"
        elif not datum_gueltig(abgerufen):
            fehler = "Datum hat nicht die Form TT.MM.JJJJ"
        if fehler:
            probleme.append(("beleg_form", f"Zeile {nr}: {fehler}"))
            continue
        if (fassung, form) in gesehen:
            probleme.append(("beleg_doppelt", f"Zeile {nr}: Fassung {fassung} mit Form {form} steht doppelt"))
            continue
        gesehen.add((fassung, form))
        zeilen.append({"nr": nr, "fassung": fassung, "form": form, "datei": datei, "sha": sha, "herkunft": herkunft})
    return zeilen, probleme


def kopf_auswerten(roh, fassung):
    """uv/version.h -> libuv text a.b.c. Raises Befund (quelle_form, libuv_vorab)."""
    if len(roh) > KOPF_MAX or not roh.isascii():
        raise Befund("quelle_form", f"node {fassung}, kopf: Datei groesser als 64 KiB oder nicht ASCII")
    werte = {}
    for z in roh.decode("ascii").splitlines():
        m = DEFINE_NAME.match(z)
        if not m or m.group(1) not in MAKROS:
            continue
        m2 = DEFINE_ZAHL.fullmatch(z)
        if not m2 or m2.group(1) != m.group(1) or m.group(1) in werte:
            raise Befund("quelle_form", f"node {fassung}, kopf: {m.group(1)} steht nicht genau einmal als #define mit einer Zahl")
        werte[m.group(1)] = int(m2.group(2))
    fehlt = [n for n in MAKROS if n not in werte]
    if fehlt:
        raise Befund("quelle_form", f"node {fassung}, kopf: es fehlt {', '.join(fehlt)}")
    if werte["UV_VERSION_IS_RELEASE"] not in (0, 1):
        raise Befund("quelle_form", f"node {fassung}, kopf: UV_VERSION_IS_RELEASE ist weder 0 noch 1")
    if werte["UV_VERSION_IS_RELEASE"] == 0:
        raise Befund("libuv_vorab", f"node {fassung}, kopf: libuv ist keine Veroeffentlichung (UV_VERSION_IS_RELEASE 0)")
    return f"{werte['UV_VERSION_MAJOR']}.{werte['UV_VERSION_MINOR']}.{werte['UV_VERSION_PATCH']}"


def index_auswerten(roh, fassung):
    """index.json -> the text of `uv` of the entry v<fassung>. Raises Befund (quelle_form, fassung_fehlt, libuv_fehlt)."""
    if len(roh) > INDEX_MAX:
        raise Befund("quelle_form", f"node {fassung}, index: Datei groesser als 16 MiB")
    try:
        daten = json.loads(roh.decode("utf-8"))
    except (UnicodeDecodeError, ValueError):
        raise Befund("quelle_form", f"node {fassung}, index: Datei ist kein JSON in UTF-8") from None
    if not isinstance(daten, list) or not all(isinstance(e, dict) for e in daten):
        raise Befund("quelle_form", f"node {fassung}, index: Datei ist keine Liste von Objekten")
    treffer = [e for e in daten if e.get("version") == f"v{fassung}"]
    if len(treffer) != 1:
        raise Befund("fassung_fehlt", f"node {fassung}, index: der Eintrag v{fassung} steht {len(treffer)}-mal darin, nicht genau einmal")
    uv = treffer[0].get("uv")
    if uv is None:
        raise Befund("libuv_fehlt", f"node {fassung}, index: der Eintrag hat kein Feld uv")
    if not isinstance(uv, str):
        raise Befund("quelle_form", f"node {fassung}, index: das Feld uv ist kein Text")
    return uv


def uv_lesen(text, fassung, form):
    """The libuv text -> (numbers, a.b.c) by the rule of node-libuv.py. Raises Befund quelle_form."""
    nl = node_libuv()
    try:
        zahlen = nl.uv_zahlen(text)
    except nl.Form:
        raise Befund("quelle_form", f"node {fassung}, {form}: libuv {text!r} hat falsche Form") from None
    return zahlen, ".".join(str(z) for z in zahlen)


def beleg_auswerten(rust, zeile):
    """One line of the evidence list -> (numbers, a.b.c). Steps 3 (origin) to 5 of the contract. Raises Befund."""
    fassung, form, datei = zeile["fassung"], zeile["form"], zeile["datei"]
    if zeile["herkunft"] != herkunft_soll(fassung, form):
        raise Befund("quelle_passt_nicht", f"node {fassung}, {form}: Herkunft ist nicht {herkunft_soll(fassung, form)}")
    pfad = os.path.join(rust, "paket", "fremdlaufzeit", "belege", datei)
    try:
        st = os.lstat(pfad)
    except OSError:
        raise Befund("quelle_fehlt", f"node {fassung}, {form}: Datei belege/{datei} fehlt") from None
    if not stat.S_ISREG(st.st_mode):
        raise Befund("quelle_fehlt", f"node {fassung}, {form}: belege/{datei} ist keine regulaere Datei (oder ein Verweis)")
    with open(pfad, "rb") as f:
        roh = f.read()
    if hashlib.sha256(roh).hexdigest() != zeile["sha"]:
        raise Befund("quelle_sha", f"node {fassung}, {form}: sha256 von belege/{datei} weicht von der Belegliste ab")
    text = kopf_auswerten(roh, fassung) if form == "kopf" else index_auswerten(roh, fassung)
    return uv_lesen(text, fassung, form)


def libuv_pruefen(rust, fassung, quelle):
    """Part A for one release. Returns (a.b.c, [(form, sha)]). Raises Befund."""
    if not FASSUNG.fullmatch(fassung):
        raise Befund("fassung_form", f"Fassung {fassung!r} hat nicht die Form a.b.c", 64)
    zeilen, probleme = belege_lesen(rust)
    if probleme:
        raise Befund(*probleme[0])
    formen = FORMEN if quelle == "alle" else (quelle,)
    passend = [z for f in formen for z in zeilen if z["fassung"] == fassung and z["form"] == f]
    if not passend or (quelle != "alle" and len(passend) != 1):
        raise Befund("quelle_fehlt", f"node {fassung}: keine Zeile der Belegliste mit Quelle {quelle}")
    for z in passend:
        if z["herkunft"] != herkunft_soll(fassung, z["form"]):
            raise Befund("quelle_passt_nicht", f"node {fassung}, {z['form']}: Herkunft ist nicht {herkunft_soll(fassung, z['form'])}")
    werte = [(z, beleg_auswerten(rust, z)) for z in passend]
    if len({w[1][0] for w in werte}) > 1:
        raise Befund("quelle_uneins", f"node {fassung}: " + ", ".join(f"{z['form']} nennt libuv {w[1]}" for z, w in werte))
    zahlen, text = werte[0][1]
    if zahlen < tuple(node_libuv().MINDEST_UV):
        grenze = ".".join(str(z) for z in node_libuv().MINDEST_UV)
        raise Befund("libuv_klein", f"node {fassung} traegt libuv {text}, unter {grenze}")
    return text, [(z["form"], z["sha"]) for z in passend]


def belege_pruefen(rust):
    """Every line of the evidence list, steps 2 to 6 without the limit. -> (number of lines, [(code, reason)])."""
    zeilen, probleme = belege_lesen(rust)
    je_fassung = {}
    for z in zeilen:
        try:
            je_fassung.setdefault(z["fassung"], []).append((z["form"], beleg_auswerten(rust, z)[1]))
        except Befund as b:
            probleme.append((b.code, b.grund))
    for fassung, werte in sorted(je_fassung.items()):
        if len({w for _, w in werte}) > 1:
            probleme.append(("quelle_uneins", f"node {fassung}: " + ", ".join(f"{f} nennt libuv {w}" for f, w in werte)))
    return len(zeilen), probleme


# ---------------------------------------------------------------------------------------------------- part A: fetching (network)

def netz_holen(url):
    """GET url -> bytes. The only network access of the tool; the tests replace it."""
    with urllib.request.urlopen(url, timeout=120) as antwort:
        if antwort.status != 200:
            raise Befund("holen_netz", f"{url}: HTTP-Status {antwort.status}", 69)
        return antwort.read()


def holen(fassung, form, ausgabe, heute=None):
    """Fetches one evidence file into `ausgabe` (which must not exist). Returns the lines to print. Raises Befund."""
    heute = heute or datetime.date.today()

    def laden(url):
        try:
            return netz_holen(url)
        except Befund:
            raise
        except (OSError, ValueError) as e:
            raise Befund("holen_netz", f"{url}: {type(e).__name__}", 69) from None

    if form == "kopf":
        archiv_name = f"node-v{fassung}.tar.gz"
        summen = laden(f"https://nodejs.org/dist/v{fassung}/SHASUMS256.txt").decode("utf-8", errors="replace")
        soll = [t[0] for t in (z.split() for z in summen.split("\n")) if len(t) == 2 and t[1] == archiv_name]
        if len(soll) != 1 or not HEX.fullmatch(soll[0]):
            raise Befund("holen_sha", f"SHASUMS256.txt nennt {archiv_name} nicht genau einmal mit einer sha256")
        archiv = laden(herkunft_soll(fassung, "kopf"))
        archiv_sha = hashlib.sha256(archiv).hexdigest()
        if archiv_sha != soll[0]:
            raise Befund("holen_sha", f"sha256 von {archiv_name} weicht von SHASUMS256.txt ab")
        ziel = f"node-v{fassung}/deps/uv/include/uv/version.h"
        try:
            with tarfile.open(fileobj=io.BytesIO(archiv), mode="r:gz") as tar:
                treffer = [m for m in tar.getmembers() if m.name == ziel]
                if len(treffer) != 1 or not treffer[0].isfile():
                    raise Befund("holen_form", f"{archiv_name} hat {ziel} nicht genau einmal als Datei")
                inhalt = tar.extractfile(treffer[0]).read()
        except (tarfile.TarError, OSError, EOFError):
            raise Befund("holen_form", f"{archiv_name} ist kein lesbares tar.gz") from None
        datei = f"node-v{fassung}-uv-version.h"
    else:
        inhalt = laden(herkunft_soll(fassung, "index"))
        archiv_sha = "-"
        datei = f"node-index-{heute.strftime('%Y%m%d')}.json"
    os.makedirs(ausgabe)
    with open(os.path.join(ausgabe, datei), "xb") as f:
        f.write(inhalt)
    sha = hashlib.sha256(inhalt).hexdigest()
    zeile = f"B | {fassung} | {form} | {datei} | {sha} | {herkunft_soll(fassung, form)} | {archiv_sha} | {heute.strftime('%d.%m.%Y')}"
    return [f"geschrieben: {datei}", f"sha256: {sha}", f"Zeile der Belegliste: {zeile}"]


# ---------------------------------------------------------------------------------------------------- part B: aufnahme

def eingang_gueltig(text):
    if text in ("erstaufnahme", "pflege"):
        return True
    if text.startswith("befund:"):
        return bool(text[len("befund:"):].strip())
    if text.startswith("advisory:"):
        teile = text[len("advisory:"):].split(",")
        return all(KENNUNG.fullmatch(t.strip()) for t in teile)
    return False


def beleg_feld_gueltig(text):
    return text == "libuv:kopf" or (text.startswith("satz:") and bool(text[len("satz:"):].strip()))


def aufnahmen_lesen(rust, plattformen):
    """rust/paket/fremdlaufzeit/aufnahmen.txt -> ([dict per line], [(code, reason)]). Codes aufnahme_form, aufnahme_doppelt."""
    roh = roh_lesen(os.path.join(rust, "paket", "fremdlaufzeit", "aufnahmen.txt"))
    if roh is None:
        return [], [("aufnahme_form", "Aufnahmeliste paket/fremdlaufzeit/aufnahmen.txt fehlt")]
    probleme, zeilen, gesehen = [], [], set()
    if b"\r" in roh or not roh.isascii():
        probleme.append(("aufnahme_form", "Aufnahmeliste hat ein CR oder ein Zeichen ausserhalb von ASCII"))
    for nr, z in enumerate(roh.decode("ascii", errors="replace").split("\n"), 1):
        if not z.strip() or z.lstrip().startswith("#"):
            continue
        f = [x.strip() for x in z.split("|")]
        if len(f) != 9 or f[0] != "A" or "" in f:
            probleme.append(("aufnahme_form", f"Zeile {nr}: nicht neun Felder mit A vorn, oder ein Feld ist leer"))
            continue
        _, name, plattform, von, nach, eingang, beleg, entscheid, datum = f
        fehler = None
        m = ENTSCHEID.fullmatch(entscheid)
        if not NAME.fullmatch(name):
            fehler = "Name hat falsche Form"
        elif plattform not in plattformen:
            fehler = "unbekannte Plattform"
        elif von != "-" and not FASSUNG.fullmatch(von):
            fehler = "vorige Fassung ist weder - noch a.b.c"
        elif not FASSUNG.fullmatch(nach):
            fehler = "Fassung hat nicht die Form a.b.c"
        elif not eingang_gueltig(eingang):
            fehler = "Eingang ist nicht erstaufnahme, pflege, befund:<Satz> oder advisory:<Kennung>"
        elif not beleg_feld_gueltig(beleg):
            fehler = "Beleg ist nicht libuv:kopf oder satz:<Satz>"
        elif not m or not datum_gueltig(m.group(1)):
            fehler = "Entscheid hat nicht die Form 'Entscheid des Orchestrators TT.MM.JJJJ'"
        elif not datum_gueltig(datum):
            fehler = "Datum hat nicht die Form TT.MM.JJJJ"
        if fehler:
            probleme.append(("aufnahme_form", f"Zeile {nr}: {fehler}"))
            continue
        schluessel = (name, plattform, nach)
        if schluessel in gesehen:
            probleme.append(("aufnahme_doppelt", f"Zeile {nr}: {name} {plattform} {nach} steht doppelt"))
            continue
        gesehen.add(schluessel)
        zeilen.append({"nr": nr, "name": name, "plattform": plattform, "von": von, "nach": nach, "eingang": eingang, "beleg": beleg})
    return zeilen, probleme


def ketten_bilden(zeilen):
    """Lines -> ({(name, platform): [lines in file order]}, [(code, reason)]). Code aufnahme_kette."""
    ketten, probleme = {}, []
    for z in zeilen:
        ketten.setdefault((z["name"], z["plattform"]), []).append(z)
    for (name, plattform), kette in sorted(ketten.items()):
        erste = [z for z in kette if z["von"] == "-"]
        if len(erste) != 1 or kette[0]["von"] != "-":
            probleme.append(("aufnahme_kette", f"{name} {plattform}: nicht genau eine Erstaufnahme (vorige Fassung -) als erste Zeile"))
            continue
        for vorige, z in zip(kette, kette[1:]):
            if z["von"] != vorige["nach"]:
                probleme.append(("aufnahme_kette", f"{name} {plattform}: Zeile {z['nr']} nennt als vorige Fassung {z['von']}, nicht {vorige['nach']}"))
    return ketten, probleme


def fassung_genannt(text, fassung, vorsatz=""):
    """True if `vorsatz + fassung` stands in text with no digit or dot-digit right after the version, and, without a prefix, no digit
    or dot right before it."""
    davor = "" if vorsatz else r"(?<![0-9.])"
    return re.search(davor + re.escape(vorsatz + fassung) + r"(?![0-9]|\.[0-9])", text) is not None


def node_schritt(rust, letzte):
    """Step 10 for one runtime `node`: the last line of its chain. -> [(code, reason)]."""
    if letzte["beleg"] != "libuv:kopf":
        return [("aufnahme_libuv", f"node {letzte['plattform']} {letzte['nach']}: Beleg ist nicht libuv:kopf")]
    try:
        libuv_pruefen(rust, letzte["nach"], "kopf")
    except Befund as b:
        return [("aufnahme_libuv", f"node {letzte['plattform']} {letzte['nach']}: fremdlaufzeit.{b.code}: {b.grund}")]
    return []


def aufnahme_pruefen(rust):
    """Part B. -> (list of the delivered runtimes as text, [(code, reason)])."""
    b = bau()
    plattformen = tuple(b.LAUFZEITEN_PLATTFORMEN)
    probleme = []
    # 1 and 2: the list and its chains
    zeilen, p = aufnahmen_lesen(rust, plattformen)
    probleme += p
    ketten, p = ketten_bilden(zeilen)
    probleme += p
    # 3: the list of the foreign runtimes against its places (bau.py)
    for code, grund, detail in b.laufzeiten_pruefen(rust):
        probleme.append(("aufnahme_laufzeit", f"paket.{code}: {grund}" + (f": {detail}" if detail else "")))
    roh = roh_lesen(os.path.join(rust, "paket", "laufzeiten.txt"))
    laufzeiten = b.laufzeiten_lesen(roh.decode("utf-8", errors="replace"))[0] if roh is not None else []
    geliefert = [z for z in laufzeiten if z[2] == "geliefert"]
    texte = {pl: b.fremd_lesen_datei(os.path.join(rust, "paket", pl, "lieferumfang.txt")) or "" for pl in plattformen}
    positiv = {pl: b.positiv_zeilen(texte[pl]) for pl in plattformen}
    # 4: the line fremd:<name> of the positive list
    for name, plattform, _, fassung, sha, *_ in geliefert:
        quellen = [q.split(":") for art, _, q in positiv[plattform] if art == "programm" and q.startswith(f"fremd:{name}:")]
        if len(quellen) != 1 or len(quellen[0]) != 4:
            probleme.append(("aufnahme_paket", f"{name} {plattform}: die Positivliste hat nicht genau eine Zeile programm mit fremd:{name}:<fassung>:<sha256>"))
        elif (quellen[0][2], quellen[0][3]) != (fassung, sha):
            probleme.append(("aufnahme_paket", f"{name} {plattform}: Fassung oder sha256 der Positivliste weicht von laufzeiten.txt ab"))
    # 5: every delivered runtime has a chain that ends at its version, every chain has a delivered runtime
    schluessel = {(z[0], z[1]) for z in geliefert}
    for name, plattform, _, fassung, *_ in geliefert:
        kette = ketten.get((name, plattform))
        if not kette:
            probleme.append(("aufnahme_fehlt", f"{name} {plattform}: keine Zeile in der Aufnahmeliste"))
        elif kette[-1]["nach"] != fassung:
            probleme.append(("aufnahme_fehlt", f"{name} {plattform}: laufzeiten.txt traegt {fassung}, die letzte Aufnahme ist {kette[-1]['nach']}"))
    for name, plattform in sorted(set(ketten) - schluessel):
        probleme.append(("aufnahme_ohne_laufzeit", f"{name} {plattform}: die Aufnahmeliste hat eine Kette, laufzeiten.txt keine Zeile mit der Art geliefert"))
    # 6: origin names the version
    for name, plattform, _, fassung, _, _, herkunft, _ in geliefert:
        if not fassung_genannt(herkunft, fassung):
            probleme.append(("aufnahme_herkunft", f"{name} {plattform}: die Herkunft in laufzeiten.txt nennt die Fassung {fassung} nicht"))
    # 7 to 9: register of the foreign licences, source archives and notice of the platform
    verzeichnis, q_namen = {}, {}
    for pl in plattformen:
        text = b.fremd_lesen_datei(os.path.join(rust, "paket", pl, "fremd-verzeichnis.txt")) or ""
        verzeichnis[pl] = b.fremd_zeilen(text)
        q_text = b.fremd_lesen_datei(os.path.join(rust, "paket", pl, "fremd-quellen.txt")) or ""
        q_namen[pl] = {f[1] for f in b.fremd_zeilen(q_text) if f and f[0] == "Q" and len(f) > 1}
    for name, plattform, _, fassung, _, lizenz, _, _ in geliefert:
        teile = [f for f in verzeichnis[plattform] if len(f) == 7 and f[0] == "T" and f[1] == name]
        if not teile:
            probleme.append(("aufnahme_lizenz", f"{name} {plattform}: das Programm hat keinen Teil T im Verzeichnis der Fremdlizenzen"))
        elif not (lizenz == teile[0][4] or lizenz.startswith(teile[0][4] + ",")):
            probleme.append(("aufnahme_lizenz", f"{name} {plattform}: die Lizenz in laufzeiten.txt beginnt nicht mit {teile[0][4]}"))
    for name, plattform, _, fassung, *_ in geliefert:
        p_zeilen = [f for f in verzeichnis[plattform] if len(f) >= 3 and f[0] == "P" and f[1] == name]
        if not p_zeilen:
            continue  # fremd_pruefen reports ohne_verzeichnis
        felder = dict(kv.split("=", 1) for kv in p_zeilen[0][3:] if "=" in kv)
        if "quellen" in felder:
            namen = [q for q in felder["quellen"].split(",") if q]
            if not any(q.startswith(f"{name}-{fassung}-") and q in q_namen[plattform] for q in namen):
                probleme.append(("aufnahme_quellen", f"{name} {plattform}: kein Quellarchiv {name}-{fassung}-... in quellen= und in fremd-quellen.txt"))
        if "hinweis" in felder:
            quelle = [q for art, ziel, q in positiv[plattform] if ziel == felder["hinweis"] and q.startswith("datei:")]
            text = b.fremd_lesen_datei(os.path.join(rust, quelle[0][len("datei:"):])) if len(quelle) == 1 else None
            gross = name[:1].upper() + name[1:]
            kette = ketten.get((name, plattform), [])
            alte = {z["von"] for z in kette if z["von"] != "-"} | {z["nach"] for z in kette[:-1]}
            alte.discard(fassung)
            if text is None:
                probleme.append(("aufnahme_hinweis", f"{name} {plattform}: der Hinweis {felder['hinweis']} hat keine lesbare Quelle datei:"))
            elif not fassung_genannt(text, fassung, gross + " "):
                probleme.append(("aufnahme_hinweis", f"{name} {plattform}: der Hinweis nennt '{gross} {fassung}' nicht"))
            else:
                for alt in sorted(alte):
                    if fassung_genannt(text, alt, gross + " "):
                        probleme.append(("aufnahme_hinweis", f"{name} {plattform}: der Hinweis nennt noch '{gross} {alt}'"))
    # 10: node needs part A
    for name, plattform, *_ in geliefert:
        kette = ketten.get((name, plattform))
        if name == "node" and kette:
            probleme += node_schritt(rust, kette[-1])
    # 11: the foreign files of every platform with a foreign source (bau.py)
    for pl in plattformen:
        if re.search(r"\bfremd(-ordner)?:", texte[pl]):
            for code, grund, detail in b.fremd_pruefen(rust, pl):
                probleme.append(("aufnahme_fremd", f"paket.fremd_{code}: {grund}" + (f": {detail}" if detail else "")))
    liste = ", ".join(f"{z[0]} {z[1]} {z[3]}" for z in geliefert) or "keine"
    return liste, probleme


# ---------------------------------------------------------------------------------------------------- command line

def optionen(argv, erlaubt, schalter=()):
    """--name value pairs and switches -> dict. Raises Befund aufruf (64)."""
    werte, i = {}, 0
    while i < len(argv):
        a = argv[i]
        if a in schalter and a not in werte:
            werte[a] = True
            i += 1
        elif a in erlaubt and a not in werte and i + 1 < len(argv):
            werte[a] = argv[i + 1]
            i += 2
        else:
            raise Befund("aufruf", f"unbekannte, doppelte oder unvollstaendige Option {a!r}", 64)
    return werte


def melden(probleme):
    for code, grund in probleme[:1 + WEITERE]:
        sys.stderr.write(f"fremdlaufzeit.{code}: {grund}\n")
    if len(probleme) > 1 + WEITERE:
        sys.stderr.write(f"fremdlaufzeit: ... und {len(probleme) - 1 - WEITERE} weitere\n")


def main(argv):
    standard_rust = os.path.dirname(HIER)
    try:
        if len(argv) < 2:
            raise Befund("aufruf", "Befehl fehlt: libuv, belege, holen oder aufnahme", 64)
        befehl, rest = argv[1], argv[2:]
        if befehl == "libuv":
            o = optionen(rest, ("--fassung", "--quelle", "--rust"))
            if "--fassung" not in o or "--quelle" not in o:
                raise Befund("aufruf", "libuv braucht --fassung und --quelle", 64)
            if o["--quelle"] not in FORMEN + ("alle",):
                raise Befund("aufruf", f"--quelle {o['--quelle']!r} ist nicht kopf, index oder alle", 64)
            text, belege = libuv_pruefen(o.get("--rust", standard_rust), o["--fassung"], o["--quelle"])
            print(f"fremdlaufzeit: node {o['--fassung']} traegt libuv {text} (Quelle {','.join(f for f, _ in belege)}, "
                  f"sha256 {','.join(s[:12] for _, s in belege)})")
            return 0
        if befehl == "belege":
            o = optionen(rest, ("--rust",))
            anzahl, probleme = belege_pruefen(o.get("--rust", standard_rust))
            if probleme:
                melden(probleme)
                return 65
            print(f"fremdlaufzeit: belege gruen ({anzahl} Zeilen)")
            return 0
        if befehl == "holen":
            o = optionen(rest, ("--fassung", "--form", "--ausgabe"), ("--netz",))
            if "--netz" not in o:
                raise Befund("netz_fehlt", "holen oeffnet eine Verbindung nur mit --netz (ein Mensch oder Admin ruft es ausdruecklich)", 64)
            if not all(k in o for k in ("--fassung", "--form", "--ausgabe")):
                raise Befund("aufruf", "holen braucht --fassung, --form und --ausgabe", 64)
            if o["--form"] not in FORMEN:
                raise Befund("aufruf", f"--form {o['--form']!r} ist nicht kopf oder index", 64)
            if not FASSUNG.fullmatch(o["--fassung"]):
                raise Befund("fassung_form", f"Fassung {o['--fassung']!r} hat nicht die Form a.b.c", 64)
            if os.path.lexists(o["--ausgabe"]):
                raise Befund("aufruf", "--ausgabe besteht schon", 64)
            for z in holen(o["--fassung"], o["--form"], o["--ausgabe"]):
                print(z)
            return 0
        if befehl == "aufnahme":
            o = optionen(rest, ("--rust",))
            liste, probleme = aufnahme_pruefen(o.get("--rust", standard_rust))
            if probleme:
                melden(probleme)
                return 65
            print(f"fremdlaufzeit: aufnahme gruen ({liste})")
            return 0
        raise Befund("aufruf", f"unbekannter Befehl {befehl!r}", 64)
    except Befund as b:
        melden([(b.code, b.grund)])
        return b.exit_code


if __name__ == "__main__":
    sys.exit(main(sys.argv))
