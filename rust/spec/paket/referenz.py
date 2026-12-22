#!/usr/bin/env python3
"""Referenzprüfer des Vertrags Paketbau und Prüfbefehl (Python, nur für die sichtbaren Fälle).

Er legt die Reihenfolge der Stufen so fest, wie README.md sie beschreibt. Die Umsetzung in Rust muss mit ihm
übereinstimmen; die verdeckten Fälle des Baus prüfen beide gegeneinander. Er braucht nur die Standardbibliothek.
"""
import base64
import json
import re

# ---------------------------------------------------------------------------------------------------- Manifest

MANIFEST_GRENZE = 1048576
KENNUNG = re.compile(r"^[a-z0-9][a-z0-9._-]{0,63}$")
PFAD = re.compile(r"^[a-z0-9._-]+(/[a-z0-9._-]+)*$")
PFAD_MAC = re.compile(r"^[A-Za-z0-9._-]+(/[A-Za-z0-9._-]+)*$")
# Ubuntu: zusätzlich `@`, weil der Name einer systemd-Vorlageneinheit es trägt (`werkbank-nutzer@.service`, Abschnitt „Verteilung ohne Handarbeit“).
PFAD_LINUX = re.compile(r"^[a-z0-9._@-]+(/[a-z0-9._@-]+)*$")
VERSION = re.compile(r"^(0|[1-9][0-9]{0,2})\.(0|[1-9][0-9]{0,2})\.(0|[1-9][0-9]{0,4})$")
SHA = re.compile(r"^[0-9a-f]{64}$")
RESERVIERT = {"con", "prn", "aux", "nul"} | {f"com{i}" for i in range(1, 10)} | {f"lpt{i}" for i in range(1, 10)}
ARTEN = ("programm", "dienst", "daten", "lizenz")
PLATTFORMEN = ("windows-x64", "ubuntu-26.04-x64", "macos-arm64")
# Das AppArmor-Profil gibt es in zwei Formen (Entscheidung vom 20.11.2026, Nachtrag zur Folge 1); auf 26.04.1 gemessen und entschieden: Form A, Fassung V1.
# Form A (Entscheidung V1, 20.11.): Allein der feste Starter `/usr/lib/werkbank/werkbank-einschluss` trägt das Elternprofil mit dem Übergang
# `/usr/bin/bwrap Px -> werkbank-einschluss-bwrap` in ein Kindprofil; `werkbank-lauf` hat kein Profil. Form A besteht aus der Profildatei
# und dem Starter.
# Form B: eine eigene Kopie `/usr/lib/werkbank/bwrap` (vom Skript `postinst` aus `/usr/bin/bwrap` kopiert, nicht im Paket) mit Anhang auf genau diesen Pfad.
# Mindestens eine Form muss vollständig im Manifest stehen. Die Dateinamen sind Annahme, bis das Ergebnis vorliegt.
PROFIL_FORMEN = {
    "ubuntu-26.04-x64": (
        (("etc/apparmor.d/usr.lib.werkbank.werkbank-einschluss", "daten"), ("usr/lib/werkbank/werkbank-einschluss", "programm")),
        (("etc/apparmor.d/usr.lib.werkbank.bwrap", "daten"),),
    ),
}
MANIFEST_ORT = {"windows-x64": "manifest.json", "ubuntu-26.04-x64": "usr/share/werkbank/manifest.json",
                "macos-arm64": "Library/Werkbank/manifest.json"}
BAUARTEN = ("auslieferung", "test")
# Stufe 16 (Entscheid des Orchestrators, 01.12.2026, Fund K3): eine Positivliste der Merkmale im Auslieferungsbau je Plattform.
# Kein Programm des Workspace braucht heute ein Merkmal im Auslieferungsbau; jede Liste ist leer. Unabhängig von der Liste sind
# die Merkmale aus MERKMALE_VERBOTEN und jedes Merkmal mit dem Anfang `test` verboten; eine Liste darf keines davon nennen.
MERKMALE_AUSLIEFERUNG = {"ubuntu-26.04-x64": (), "windows-x64": (), "macos-arm64": ()}
MERKMALE_VERBOTEN = ("attrappe", "pruefbau", "ohne_filter", "geruest")


def merkmal_verboten(plattform, merkmal):
    """Wahr, wenn das Merkmal im Auslieferungsbau der Plattform nicht erlaubt ist (Stufe 16)."""
    return (merkmal in MERKMALE_VERBOTEN or merkmal.startswith("test")
            or merkmal not in MERKMALE_AUSLIEFERUNG.get(plattform, ()))


TOP_PFLICHT = ("fassung", "paket", "version", "plattform", "bau", "merkmale", "dateien", "bibliotheken")
DATEI_PFLICHT = ("pfad", "groesse", "sha256", "art")
MODULE_DREHBUCHLIB = ("ablauf", "bericht", "bruecke", "fremd", "konfig", "lauf", "messen", "modell", "probelauf", "schritte", "seite", "weiterreicher", "ziel")
DREHBUCHLIB = tuple((f"usr/lib/werkbank/probelauf/drehbuchlib/{m}.py", "programm") for m in MODULE_DREHBUCHLIB)
PFLICHTDATEIEN = {
    # Nachtrag W10 (Entscheid des Orchestrators, 01.12.2026): der Halter liegt unter lib/, nicht unter bin/ (alt: bin/wb-halter.exe).
    "windows-x64": (("bin/wb.exe", "programm"), ("lib/wb-halter.exe", "dienst"),
                    ("bin/wb-plattform.exe", "dienst"), ("lizenzen/sbom.cdx.json", "daten")),
    "macos-arm64": (
        ("Library/Werkbank/bin/werkbank-einrichten", "programm"), ("Library/Werkbank/bin/werkbank-pruefen", "programm"),
        ("Library/Werkbank/lib/werkbank-halter", "dienst"), ("Library/Werkbank/lib/werkbank-lauf", "programm"),
        ("Library/LaunchDaemons/werkbank.halter.plist", "daten"), ("Library/Werkbank/sbom.cdx.json", "daten"),
    ),
    "ubuntu-26.04-x64": (
        ("usr/bin/werkbank-probelauf", "programm"), ("usr/bin/werkbank-pruefen", "programm"), ("usr/bin/werkbank-ordnermarke", "programm"), ("usr/bin/werkbank-ca-zulassung", "programm"),
        ("usr/bin/werkbank-gateway", "programm"),
        ("usr/lib/werkbank/werkbank-lauf", "programm"), ("usr/lib/werkbank/werkbank-lauf-kind", "programm"), ("usr/lib/werkbank/werkbank-kern", "dienst"), ("usr/lib/werkbank/werkbank-bruecke", "dienst"),
        ("usr/lib/werkbank/werkbank-modellweg", "dienst"), ("usr/lib/werkbank/werkbank-halter", "dienst"), ("usr/lib/werkbank/rangkern", "programm"),
        ("usr/lib/werkbank/kette", "programm"), ("usr/lib/werkbank/such-mcp", "programm"), ("usr/lib/werkbank/probelauf/drehbuch.py", "programm"),
        *DREHBUCHLIB,
        ("usr/share/werkbank/probelauf/einstellungen.json", "daten"), ("usr/share/werkbank/probelauf/konfig.json", "daten"),
        ("usr/lib/systemd/user/werkbank-kern.service", "daten"),
        ("usr/lib/systemd/user/werkbank-bruecke.service", "daten"), ("usr/lib/systemd/user/wb-halter.service", "daten"),
        ("usr/share/werkbank/sbom.cdx.json", "daten"),
    ),
}


def streng_lesen(roh):
    """Liest Bytes als ein JSON-Objekt; wirft ValueError bei BOM, Nicht-UTF-8, Syntaxfehler, Doppel, Nachlauf."""
    if roh.startswith(b"\xef\xbb\xbf"):
        raise ValueError("BOM")
    text = roh.decode("utf-8")

    def paare(liste):
        obj = {}
        for k, v in liste:
            if k in obj:
                raise ValueError("doppelter Schlüssel")
            obj[k] = v
        return obj

    obj = json.loads(text, object_pairs_hook=paare)
    if not isinstance(obj, dict):
        raise ValueError("kein Objekt")
    return obj


def ist_ganz(x):
    return isinstance(x, int) and not isinstance(x, bool)


def pfad_gut(p, plattform=None):
    eigener = (MANIFEST_ORT[plattform],) if plattform in MANIFEST_ORT else tuple(MANIFEST_ORT.values())
    muster = PFAD_MAC if plattform == "macos-arm64" else PFAD_LINUX if plattform == "ubuntu-26.04-x64" else PFAD
    if len(p) > 200 or not muster.match(p) or p in eigener:
        return False
    for seg in p.split("/"):
        if seg in (".", "..") or seg.endswith("."):
            return False
        if seg.split(".")[0] in RESERVIERT:
            return False
    return True


def manifest_code(roh):
    """Gibt den Code der ersten verletzten Stufe (ohne Präfix `paket.`) oder None zurück."""
    if len(roh) > MANIFEST_GRENZE:
        return "zu_gross"
    try:
        m = streng_lesen(roh)
    except (ValueError, UnicodeDecodeError):
        return "json_ungueltig"
    dateien = m.get("dateien")
    liste = dateien if isinstance(dateien, list) else []
    dicts = [d for d in liste if isinstance(d, dict)]
    # 3 unbekannte Schlüssel
    if set(m) - set(TOP_PFLICHT) or any(set(d) - set(DATEI_PFLICHT) for d in dicts):
        return "schluessel_unbekannt"
    # 4 fehlende Pflichtschlüssel
    if any(k not in m for k in TOP_PFLICHT) or any(k not in d for d in dicts for k in DATEI_PFLICHT):
        return "schluessel_fehlt"
    # 5 Typen
    ok = (ist_ganz(m["fassung"]) and all(isinstance(m[k], str) for k in ("paket", "version", "plattform", "bau"))
          and isinstance(m["merkmale"], list) and all(isinstance(x, str) for x in m["merkmale"])
          and isinstance(dateien, list) and all(isinstance(d, dict) for d in dateien)
          and ist_ganz(m["bibliotheken"]))
    if ok:
        ok = all(isinstance(d["pfad"], str) and ist_ganz(d["groesse"]) and isinstance(d["sha256"], str)
                 and isinstance(d["art"], str) for d in dateien)
    if not ok:
        return "typ_falsch"
    # 6 Fassung
    if m["fassung"] != 1:
        return "fassung_unbekannt"
    # 7 Anzahl
    if not 1 <= len(dateien) <= 2000 or len(m["merkmale"]) > 16 or not 1 <= m["bibliotheken"] <= 100000:
        return "anzahl"
    # 8 Version
    v = VERSION.match(m["version"])
    if not v or int(v.group(1)) > 255 or int(v.group(2)) > 255 or int(v.group(3)) > 65535:
        return "version_form"
    # 9 Werte
    if (m["paket"] != "werkbank" or m["plattform"] not in PLATTFORMEN or m["bau"] not in BAUARTEN
            or any(d["art"] not in ARTEN for d in dateien)):
        return "wert_unbekannt"
    # 10 Kennung der Merkmale
    if any(not KENNUNG.match(x) for x in m["merkmale"]):
        return "kennung_form"
    # 11 Pfade
    if any(not pfad_gut(d["pfad"], m["plattform"]) for d in dateien):
        return "pfad_form"
    # 12 Prüfsumme
    if any(not SHA.match(d["sha256"]) for d in dateien):
        return "pruefsumme_form"
    # 13 Größe
    if any(not 0 <= d["groesse"] <= 2147483647 for d in dateien):
        return "groesse_bereich"
    # 14 doppelte Pfade
    pfade = [d["pfad"].lower() for d in dateien]
    if len(set(pfade)) != len(pfade):
        return "pfad_doppelt"
    # 15 doppelte Merkmale
    if len(set(m["merkmale"])) != len(m["merkmale"]):
        return "merkmal_doppelt"
    # 16 Merkmale im Auslieferungsbau: nur die der Positivliste der Plattform
    if m["bau"] == "auslieferung" and any(merkmal_verboten(m["plattform"], x) for x in m["merkmale"]):
        return "merkmal_verboten"
    # 17 Pflichtdateien
    vorhanden = {(d["pfad"], d["art"]) for d in dateien}
    if any(p not in vorhanden for p in PFLICHTDATEIEN[m["plattform"]]):
        return "pflichtdatei_fehlt"
    formen = PROFIL_FORMEN.get(m["plattform"])
    if formen and not any(all(p in vorhanden for p in form) for form in formen):
        return "pflichtdatei_fehlt"
    return None


# ---------------------------------------------------------------------------------------------------- Listen

GRUND_MIN = 12
SBOM_ZIELE = ("lizenzen/sbom.cdx.json", "usr/share/werkbank/sbom.cdx.json")
VORFUEHR_ZIEL = "usr/share/werkbank/probelauf/einstellungen.json"
VORFUEHR_QUELLE = "datei:spec/einstellungen/vorfuehrung.json"
LISTE_ARTEN = ("programm", "dienst", "daten", "lizenz")
QUELLE_BIN = re.compile(r"^bin:([a-z0-9][a-z0-9._-]{0,63}):([a-z0-9][a-z0-9._-]{0,63})$")
QUELLE_DATEI = re.compile(r"^datei:([A-Za-z0-9._-]+(/[A-Za-z0-9._-]+)*)$")
QUELLE_ERZEUGT = re.compile(r"^erzeugt:(sbom)$")
# Eigene Datei des Projekts, die das Paket unverändert ausliefert (Vertrag gate, E2: die Hüllen von pi und opencode): Herkunft ist der Pfad
# im Arbeitsbaum, dazu die sha256 der Datei. Abschnitt „Quellenform `eigen:`“.
QUELLE_EIGEN = re.compile(r"^eigen:([A-Za-z0-9._-]+(/[A-Za-z0-9._-]+)*):([0-9a-f]{64})$")
MUSTER_ENDUNG = re.compile(r"^\*\.[a-z0-9]{1,16}$")
MUSTER_ORDNER = re.compile(r"^[a-z0-9._-]+(/[a-z0-9._-]+)*/$")
MUSTER_CRATE = re.compile(r"^crate:([a-z0-9][a-z0-9._-]{0,63})$")


def zeilen_ohne_kommentar(text):
    for z in text.split("\n"):
        if z.strip() == "" or z.startswith("#"):
            continue
        yield z


def liste_lesen(text, plattform=None):
    """Positivliste -> Liste von (art, ziel, quelle); wirft ValueError bei einer Formverletzung."""
    ergebnis = []
    for z in zeilen_ohne_kommentar(text):
        teile = z.split()
        if len(teile) != 3:
            raise ValueError(z)
        art, ziel, quelle = teile
        if art not in LISTE_ARTEN or not pfad_gut(ziel, plattform):
            raise ValueError(z)
        if not (QUELLE_BIN.match(quelle) or QUELLE_ERZEUGT.match(quelle)):
            d = QUELLE_DATEI.match(quelle) or QUELLE_EIGEN.match(quelle)
            if not d or any(s in (".", "..") for s in d.group(1).split("/")):
                raise ValueError(z)
        if QUELLE_ERZEUGT.match(quelle) and ziel not in SBOM_ZIELE:
            raise ValueError(z)
        ergebnis.append((art, ziel, quelle))
    return ergebnis


def ausschluss_lesen(text):
    """Ausschlussliste -> Liste von Mustern; wirft ValueError bei Formverletzung oder Grund unter 12 Zeichen.
    Eine Ausnahme `!<pfad>` (genau eine Datei) steht als `!<pfad>` in der Liste; die Ausnahme `!<ordner>/` kennt die Referenz nicht (OPEN 35 a)."""
    muster = []
    for z in zeilen_ohne_kommentar(text):
        if "  # " not in z:
            raise ValueError(z)
        m, grund = z.split("  # ", 1)
        if m != m.strip() or len(grund.strip()) < GRUND_MIN or " " in m:
            raise ValueError(z)
        if m.startswith("!"):
            if not PFAD.match(m[1:]):
                raise ValueError(z)
        elif not (PFAD.match(m) or MUSTER_ENDUNG.match(m) or MUSTER_ORDNER.match(m) or MUSTER_CRATE.match(m)):
            raise ValueError(z)
        muster.append(m)
    return muster


def ausnahmen_von(ausschluss):
    """Die Pfade der Ausnahmen `!<pfad>` einer gelesenen Ausschlussliste."""
    return {m[1:] for m in ausschluss if m.startswith("!")}


def trifft_mit_ausnahmen(muster, pfad, ausnahmen):
    """Wie `trifft`; eine Ausnahme `!<pfad>` hebt für genau diesen Pfad die Endungsmuster `*.<endung>` auf und sonst nichts."""
    return trifft(muster, pfad) and not (pfad in ausnahmen and muster.startswith("*."))


def trifft(muster, pfad):
    if muster.startswith("crate:") or muster.startswith("!"):
        return False
    if muster.startswith("*."):
        return pfad.rsplit("/", 1)[-1].endswith(muster[1:])
    if muster.endswith("/"):
        return pfad.startswith(muster)
    return pfad == muster


def modus_code(modi):
    """Stufe 9 der Gegenprobe: `modi` bildet jeden Eintrag des gestuften Baums (Datei, Ordner mit `/` am Ende) auf seinen Modus als
    Oktaltext ab. Gibt `modus_schreibbar` zurück, wenn einer für die Gruppe oder die Welt schreibbar ist, sonst None."""
    return "modus_schreibbar" if any(int(m, 8) & 0o022 for m in modi.values()) else None


def liste_code(fall):
    """Fall der Form `liste`; gibt den Code (ohne Präfix) oder None zurück."""
    try:
        positiv = liste_lesen(fall["liste"], fall.get("plattform"))
    except ValueError:
        return "liste_form"
    try:
        ausschluss = ausschluss_lesen(fall["ausschluss"])
    except ValueError:
        return "ausschluss_form"
    ziele = [z for _, z, _ in positiv]
    if len(set(ziele)) != len(ziele):
        return "liste_doppelt"
    if any(q not in fall["quellen"] for _, _, q in positiv):
        return "quelle_fehlt"
    if any(z == VORFUEHR_ZIEL and q != VORFUEHR_QUELLE for _, z, q in positiv):
        return "vorfuehrung_einstellung"
    # Stufe 5a: jede Ausnahme `!<pfad>` nennt genau das Ziel einer Zeile mit der Quelle `eigen:` (Vertrag gate, E2).
    ausnahmen = ausnahmen_von(ausschluss)
    if any(a not in {z for _, z, q in positiv if QUELLE_EIGEN.match(q)} for a in ausnahmen):
        return "ausnahme_ohne_eigen"
    manifest_orte = set(MANIFEST_ORT.values())
    baum = [p.lower() for p in fall["baum"] if p.lower() not in manifest_orte]
    gesperrte_crates = {m[len("crate:"):] for m in ausschluss if m.startswith("crate:")}
    for _, z, q in positiv:
        b = QUELLE_BIN.match(q)
        if b and b.group(1) in gesperrte_crates:
            return "ausschluss_getroffen"
    if any(trifft_mit_ausnahmen(m, p, ausnahmen) for m in ausschluss for p in set(ziele) | set(baum)):
        return "ausschluss_getroffen"
    if any(p not in set(ziele) for p in baum):
        return "ungelistet"
    if any(z not in set(baum) for z in ziele):
        return "fehlt_im_baum"
    # Stufe 9: `modi` ist optional (Pfad oder `<ordner>/` mit Modus als Oktaltext); ein Eintrag mit Schreibrecht für Gruppe oder Welt ist verboten.
    if fall.get("schritt") == 2:
        return modus_code(fall.get("modi", {})) or setgid_code(fall.get("modi", {}), fall.get("gruppen", {}))
    return modus_code(fall.get("modi", {}))


# Schritt II (Systemnutzer wb-halter): die feste setgid-Liste der Rollenprogramme. Pfad im Baum -> Rollengruppe.
# Annahme bis Zug 3 (Halter 2.3 Fassung 2): nur die Rolle `bruecke` hat heute ein Rollenprogramm unter Linux (Halter 2.3,
# `werkbank-modellweg`); die Programme der Rollen `hub` und `oberflaeche` trägt erst Zug 3 nach.
SETGID_LISTE = {"usr/lib/werkbank/werkbank-modellweg": "wb-bruecke", "usr/lib/werkbank/werkbank-mcp-hub": "wb-hub"}
ROLLENGRUPPEN = ("wb-hub", "wb-bruecke", "wb-oberflaeche")


def setgid_code(modi, gruppen):
    """Stufe 9 in Schritt II, zweiter Teil: setuid und sticky nie; setgid nur an Pfaden der festen Liste, dort genau 2755 mit der
    Rollengruppe der Liste; ein Pfad der Liste im Baum ohne setgid ist ebenso falsch. Gibt `modus_setgid` oder None zurück."""
    for pfad, m in modi.items():
        wert = int(m, 8)
        if wert & 0o5000:
            return "modus_setgid"
        if wert & 0o2000 and (pfad not in SETGID_LISTE or m != "2755" or gruppen.get(pfad) != SETGID_LISTE[pfad]):
            return "modus_setgid"
        if pfad in SETGID_LISTE and not wert & 0o2000:
            return "modus_setgid"
    return None


# Die gid, die der Bau für jede setgid-Datei in den tar-Kopf schreibt. Sie zählt nur, wenn die Gruppe beim Entpacken fehlt; dann setzt
# `dpkg` still diese gid mit 2755 (gemessen, L-8). 65533 gehört in Debian Policy 9.2.2 zum reservierten Bereich 65000 bis 65533 und liegt
# außerhalb der Bereiche, die `adduser` (100 bis 999, 1000 bis 59999) und systemd (`DynamicUser` 61184 bis 65519) vergeben (hergeleitet).
# gid 0 hieße im Fehlerfall setgid root, 65534 die Gruppe `nogroup` anderer Dienste (Entscheid offen beim Orchestrator).
SETGID_GID_ARCHIV = 65533


def deb_setgid_code(eintraege, schritt):
    """Tor nach `dpkg-deb` (Schritt 7b): die Einträge des `data.tar` im fertigen deb, je `pfad` (ohne `./` und ohne `/` am Ende),
    `modus` (Oktaltext der Rechte samt setuid, setgid und Sticky), `uid`, `gid`, `uname`, `gname` und `datei` (reguläre Datei).
    Jeder Eintrag ohne setgid gehört `root/root` (uid 0, gid 0, beide Namen `root`). setuid und Sticky nie. In Schritt I trägt kein
    Eintrag setgid (das Rollenprogramm bekommt es über `dpkg-statoverride`). In Schritt II trägt genau jeder Pfad der setgid-Liste
    im deb setgid, als reguläre Datei mit Modus 2755, uid 0, Name `root`, der Gruppe der Liste und der gid `SETGID_GID_ARCHIV`.
    Gibt `deb_setgid` oder None zurück."""
    if not eintraege:
        return "deb_setgid"
    for e in eintraege:
        wert = int(e["modus"], 8)
        if wert & 0o5000:
            return "deb_setgid"
        if not wert & 0o2000:
            if (e["uid"], e["gid"], e["uname"], e["gname"]) != (0, 0, "root", "root"):
                return "deb_setgid"
            if schritt == 2 and e["pfad"] in SETGID_LISTE:
                return "deb_setgid"
            continue
        if schritt != 2 or e["pfad"] not in SETGID_LISTE or not e["datei"] or wert != 0o2755:
            return "deb_setgid"
        if (e["uid"], e["uname"], e["gname"], e["gid"]) != (0, "root", SETGID_LISTE[e["pfad"]], SETGID_GID_ARCHIV):
            return "deb_setgid"
    return None


# ---------------------------------------------------------------------------------------------------- Stückliste

# Kein festes CA-Bündel im Produkt: Der System-Truststore gilt immer (Firma 20.11.).
VERBOTENE_BIBLIOTHEKEN = ("webpki-roots", "webpki-root-certs")
SL_NAME = re.compile(r"^[A-Za-z0-9_.-]{1,64}$")
SL_VERSION = re.compile(r"^[0-9A-Za-z.+-]{1,64}$")
SL_LIZENZ = re.compile(r"^[A-Za-z0-9.+() -]{1,128}$")
# Eine gelieferte Fremddatei (Herkunft `geliefert`, Nachtrag 18.12.2026): der Ausdruck verbindet die Teile eines Programms mit AND.
SL_LIZENZ_GELIEFERT = re.compile(r"^[A-Za-z0-9.+() -]{1,4096}$")


def stueckliste_code(fall):
    """Fall der Form `stueckliste`: Ausgabe von `wb lizenzen` und die Bibliotheken im Paket."""
    roh = fall["text"].encode("utf-8")
    if (not roh or not roh.endswith(b"\n") or b"\r" in roh or any(b < 0x20 and b not in (0x09, 0x0A) for b in roh)
            or any(b > 0x7E for b in roh)):
        return "stueckliste_form"
    zeilen = roh.decode("ascii")[:-1].split("\n")
    felder = [z.split("\t") for z in zeilen]
    if any(len(f) != 4 or any(x == "" for x in f) for f in felder):
        return "stueckliste_leer_feld"
    if any(not (SL_NAME.match(n) and SL_VERSION.match(v)
                and (SL_LIZENZ_GELIEFERT if h == "geliefert" else SL_LIZENZ).match(li)) for n, v, li, h in felder):
        return "stueckliste_feld_form"
    if any(not (h in ("crates.io", "geliefert") or (h == "ubuntu-archiv" and n == "bubblewrap")) for n, _, _, h in felder):
        return "stueckliste_herkunft"
    if any(n in VERBOTENE_BIBLIOTHEKEN for n, _, _, _ in felder):
        return "stueckliste_verboten"
    schluessel = [(n, v) for n, v, _, _ in felder]
    if len(set(schluessel)) != len(schluessel):
        return "stueckliste_doppelt"
    if schluessel != sorted(schluessel):
        return "stueckliste_reihenfolge"
    if any((b["name"], b["version"]) not in set(schluessel) for b in fall["im_paket"]):
        return "stueckliste_fehlt"
    return None


# ---------------------------------------------------------------------------------------------------- Steuerdatei (deb)

STEUER_PFLICHT = ("Package", "Version", "Architecture", "Depends", "Description")
STEUER_ABHAENGIGKEITEN = ("python3", "bubblewrap", "apparmor", "ca-certificates", "systemd", "libssl3t64")
STEUER_FELD = re.compile(r"^[A-Za-z][A-Za-z0-9-]*$")


def steuer_lesen(text):
    """Liest die Steuerdatei (`control`) als Feld -> Wert; wirft ValueError bei Formverletzung."""
    if not text.endswith("\n") or any(ord(c) > 0x7E or (ord(c) < 0x20 and c != "\n") for c in text):
        raise ValueError("Zeichen oder Zeilenende")
    felder, aktuell = {}, None
    for z in text[:-1].split("\n"):
        if z.startswith((" ", "\t")):
            if aktuell is None:
                raise ValueError("Fortsetzung ohne Feld")
            felder[aktuell] += "\n" + z.strip()
            continue
        name, doppelpunkt, wert = z.partition(":")
        if not doppelpunkt or not STEUER_FELD.match(name) or name in felder:
            raise ValueError(z)
        felder[name] = wert.strip()
        aktuell = name
    return felder


def steuer_code(fall):
    """Fall der Form `steuerdatei`: Text der Steuerdatei, `manifest_version` und `geruest` (Gerüstbau, Vorgabe: nein)."""
    try:
        f = steuer_lesen(fall["text"])
    except ValueError:
        return "steuer_form"
    if any(not f.get(k) for k in STEUER_PFLICHT):
        return "steuer_feld_fehlt"
    if f["Package"] != "werkbank" or f["Architecture"] != "amd64" or f["Version"] != fall["manifest_version"] + ("~geruest" if fall.get("geruest") else ""):
        return "steuer_wert"
    namen = {d.split("(")[0].split("|")[0].strip() for d in f["Depends"].split(",")}
    if any(n not in namen for n in STEUER_ABHAENGIGKEITEN):
        return "steuer_abhaengigkeit"
    return None


# ---------------------------------------------------------------------------------------------------- AppArmor-Profil

PROFIL_KOPF = re.compile(r"^\s*profile\s+(\S+)(?:\s+(/\S+))?(?:\s+flags=\(([^)]*)\))?\s*\{\s*$")
BWRAP = "/usr/bin/bwrap"
BWRAP_KOPIE = "/usr/lib/werkbank/bwrap"


def glob_trifft(muster, pfad):
    """Grobes Gegenstück zu AppArmor-Anhängen: `*` bleibt im Segment, `**` geht über Segmente."""
    ausdruck = re.escape(muster).replace(r"\*\*", "\0").replace(r"\*", "[^/]*").replace("\0", ".*").replace(r"\{", "(?:").replace(r"\}", ")").replace(",", "|")
    return re.fullmatch(ausdruck, pfad) is not None


def profil_code(fall):
    """Fall der Form `profil`: Text einer Profildatei des Pakets. Gibt den Code ohne Präfix oder None zurück."""
    text = fall["text"]
    if (not text.strip() or not text.endswith("\n") or any(ord(c) > 0x7E or (ord(c) < 0x20 and c not in "\n\t") for c in text)
            or text.count("{") != text.count("}")):
        return "profil_form"
    profile, aktuell = [], None
    for zeile in text.split("\n"):
        z = zeile.split("#")[0].rstrip()
        k = PROFIL_KOPF.match(z)
        if k:
            name, anhang = k.group(1), k.group(2)
            if anhang is None and name.startswith("/"):
                anhang = name
            aktuell = {"name": name, "anhang": anhang, "userns": False,
                       "unconfined": "unconfined" in re.split(r"[\s,]+", k.group(3) or "")}
            profile.append(aktuell)
        elif re.match(r"^\s*(/\S*\s+)?\{\s*$", z):
            return "profil_form"
        elif aktuell is not None and re.match(r"^\s*(allow\s+)?userns\s*,", z):
            aktuell["userns"] = True
    if not profile:
        return "profil_form"
    if any(p["anhang"] and glob_trifft(p["anhang"], BWRAP) for p in profile):
        return "profil_system_bwrap"
    if any(p["userns"] and p["anhang"] not in (None, BWRAP_KOPIE) for p in profile):
        return "profil_userns_unbegrenzt"
    if any(p["unconfined"] for p in profile):
        return "profil_unconfined"
    return None


# ---------------------------------------------------------------------------------------------------- Statischer Bau

# Programme des deb für Ubuntu, die statisch gelinkt sein müssen (`-C target-feature=+crt-static`): Quelle `bin:<crate>:<programm>` und Ziel.
# Nur, was im Einschluss oder unter dem Profil des Starters läuft (Entscheidung vom 21.11.2026). `werkbank-lauf`, `werkbank-lauf-kind` und
# `werkbank-ordnermarke` laufen außerhalb des Einschlusses und ohne Profil: dynamisch, gegen das OpenSSL der Distribution (`libssl3t64` aus `dpkg-shlibdeps`).
STATISCH = {"usr/lib/werkbank/werkbank-einschluss": ("einschluss", "werkbank-einschluss"),
            "usr/lib/werkbank/einschluss-weiter": ("einschluss", "einschluss-weiter"),
            "usr/lib/werkbank/werkbank-zelle": ("einschluss", "werkbank-zelle")}

# such-mcp läuft im Einschluss mit der Umgebung des Agenten; statisch, damit `LD_PRELOAD`, `LD_LIBRARY_PATH` und Verwandte nichts laden
# (Entscheid des Orchestrators, 10.12.2026, R1 (a); Vertrag, „Statischer Bau“).
STATISCH["usr/lib/werkbank/such-mcp"] = ("such-mcp", "such-mcp")
# werkbank-mcp-shim (second program of the crate mcp-hub) runs in the enclosure with the environment of the agent like such-mcp: static for the same reason
# (Entscheid des Orchestrators, 18.12.2026). The hub itself, `werkbank-mcp-hub`, runs outside the enclosure and stays dynamic.
STATISCH["usr/lib/werkbank/werkbank-mcp-shim"] = ("mcp-hub", "werkbank-mcp-shim")
# werkbank-gate läuft als Hook des Agenten (Policy von copilot, Hüllen von pi und opencode); statisch, damit `LD_PRELOAD` und Verwandte aus
# der Umgebung des Agenten nichts in das Gate laden (Entscheid des Orchestrators, 10.12.2026; Vertrag, „Statischer Bau“).
STATISCH["usr/lib/werkbank/werkbank-gate"] = ("gate", "wb-gate")

def statisch_code(fall):
    """Fall der Form `statisch`: die gestuften Programme mit ihrem ELF-Befund (`interp`: hat einen Programminterpreter; `needed`: Liste der
    DT_NEEDED). Statisch heißt: kein Interpreter und keine Liste. Gibt den Code ohne Präfix oder None zurück."""
    for p in fall["programme"]:
        if p["ziel"] in STATISCH and (p["interp"] or p["needed"]):
            return "programm_nicht_statisch"
    return None



# ---------------------------------------------------------------------------------------------------- Keine privaten Vorgaben (A163)

# Die Prüfung liest dieselben zwei Quellen wie das Export-Tor (publish/baue-repo.sh, Tore 2, 3 und 27) und sucht in jeder Datei und jedem Pfad
# des gestuften Baums (Text nach Zeile, Programme nach Byte-Versatz, einfach und als UTF-16LE). Die Muster stehen nie in dieser Datei:
#   * Regeltabelle: die Suchmuster leitet `vorgaben_nadeln` so ab wie die awk-Zeile, die in baue-repo.sh NADEL baut; `vorgaben_keep` liest
#     den Abschnitt [keep] wie depersonalize.py (Text, den der Übersetzer mit Absicht stehen lässt, zählt nicht);
#   * Ausschlussliste des Rechners: eine feste Zeichenfolge je Zeile, ohne Beachtung der Groß- und Kleinschreibung; sie muss da sein, darf
#     nicht leer sein und keine Leerzeile haben (die Vorbedingung des Exports für den Umfang produkt).
# Fehlt eine Quelle oder ist sie leer, ist das Ergebnis `vorgaben_quelle` (fail closed), nie grün. Ein Fund ist `vorgaben_fund`; die Meldung
# nennt Datei, Zeile oder Versatz und die Art des Musters, nie den gefundenen Wert.
VORGABEN_MASKE = "<muster>"
VORGABEN_JE_DATEI = 3


def vorgaben_nadeln(text):
    """Die Suchmuster der Regeltabelle, wie die awk-Zeile in baue-repo.sh sie ableitet: jede Zeile, die nicht mit `#` oder `[` beginnt und einen
    Tabulator hat, ihr erstes Feld ohne `\\b`, `\\B`, Rückstriche und die Zeichen `[](){}?*+^$|`, behalten bei mehr als 3 Zeichen. Gibt
    `[(Zeilennummer, Muster)]` zurück, ein Eintrag je Muster (die erste Zeile, die es trägt)."""
    erste = {}
    for nr, zeile in enumerate(text.split("\n"), 1):
        if not zeile or zeile[0] in "#[" or "\t" not in zeile:
            continue
        feld = zeile.split("\t", 1)[0]
        feld = re.sub(r"\\[bB]", "", feld).replace("\\", "")
        feld = re.sub(r"[\]\[(){}?*+^$|]", "", feld)
        if len(feld) > 3:
            erste.setdefault(feld, nr)
    return sorted((nr, n) for n, nr in erste.items())


def vorgaben_keep(text):
    """Die regulären Ausdrücke des Abschnitts [keep] der Tabelle (einer je Zeile, ohne Tabulator), wie depersonalize.py sie liest."""
    keep, abschnitt = [], "rules"
    for zeile in text.split("\n"):
        marke = zeile.strip()
        if not marke or marke.startswith("#"):
            continue
        if marke.startswith("[") and marke.endswith("]"):
            abschnitt = marke[1:-1]
        elif abschnitt == "keep":
            keep.append(re.compile(marke))
    return keep


def vorgaben_lage(tabelle, sperrliste):
    """Die Muster aus dem Text der Tabelle und der Liste (`None`: die Quelle fehlt oder ist nicht lesbar). Wirft `ValueError("<Quelle>: <Grund>")`,
    wenn eine Quelle fehlt, leer oder unbrauchbar ist. Gibt `{"muster": [...], "keep": [...]}` zurück; je Muster: Art, Ausdruck für Text, für die
    UTF-8-Bytes und für die UTF-16LE-Bytes eines Programms."""
    if tabelle is None:
        raise ValueError("replacement table: missing or unreadable")
    nadeln = vorgaben_nadeln(tabelle)
    if not nadeln:
        raise ValueError("replacement table: no pattern")
    muster = [(f"tabelle:Z{nr}", n, n.encode("utf-8"), n.encode("utf-16-le")) for nr, n in nadeln]
    try:
        keep = vorgaben_keep(tabelle)
        for _, *formen in muster:
            for form in formen:
                re.compile(form)
    except re.error:
        raise ValueError("replacement table: a line is no regular expression") from None
    if sperrliste is None:
        raise ValueError("exclusion list of the machine: missing or unreadable")
    zeilen = sperrliste.split("\n")
    if zeilen and zeilen[-1] == "":
        zeilen.pop()
    if not zeilen or any(not z.strip() for z in zeilen):
        raise ValueError("exclusion list of the machine: empty or with a blank line")
    muster += [(f"sperrliste:Z{nr}", re.escape(z), re.escape(z.encode("utf-8")), re.escape(z.encode("utf-16-le")))
               for nr, z in enumerate(zeilen, 1)]
    return {"muster": muster, "keep": keep}


def vorgaben_regex(lage):
    """Die übersetzten Formen jedes Musters: Text (ohne Beachtung der Schreibung), Programm (UTF-8-Bytes) und Programm (UTF-16LE-Bytes)."""
    muster = lage["muster"]
    je = [(art, re.compile(t, re.IGNORECASE), re.compile(b8, re.IGNORECASE), re.compile(b16, re.IGNORECASE)) for art, t, b8, b16 in muster]
    return {"alle": re.compile("|".join(f"(?:{t})" for _, t, _, _ in muster), re.IGNORECASE),
            "alle_b": re.compile(b"|".join(b"(?:" + b8 + b")" for _, _, b8, _ in muster), re.IGNORECASE),
            "alle_w": re.compile(b"|".join(b"(?:" + b16 + b")" for _, _, _, b16 in muster), re.IGNORECASE),
            "je": je, "keep": lage["keep"]}


def vorgaben_pfad_zeigen(pfad, rx):
    """Der Pfad für die Meldung: jeder Treffer ist durch `<muster>` ersetzt."""
    return rx["alle"].sub(VORGABEN_MASKE, pfad)


def vorgaben_text_funde(text, rx):
    """`[(Zeile, Art)]` eines Textes; ein Treffer, der ganz in einem [keep]-Treffer liegt, zählt nicht (der Export schneidet diese aus)."""
    if not rx["alle"].search(text):
        return []
    sperre = [m.span() for k in rx["keep"] for m in k.finditer(text)]
    funde = []
    for art, r_text, _, _ in rx["je"]:
        for m in r_text.finditer(text):
            if any(a <= m.start() and m.end() <= b for a, b in sperre):
                continue
            funde.append((text.count("\n", 0, m.start()) + 1, art))
            break
    return funde


def vorgaben_programm_funde(roh, rx):
    """`[(Versatz, Art)]` der Bytes eines Programms: die Zeichenketten einfach und als UTF-16LE (Windows-Programme)."""
    funde = []
    if rx["alle_b"].search(roh) or rx["alle_w"].search(roh):
        for art, _, r_b, r_w in rx["je"]:
            orte = [m.start() for r in (r_b, r_w) for m in [r.search(roh)] if m]
            if orte:
                funde.append((min(orte), art))
    return funde


def vorgaben_datei_funde(roh, rx):
    """`[(Ort, Art)]` einer Datei: Text nach Zeile (`"3"`), alles andere nach Versatz (`"+17"`); höchstens `VORGABEN_JE_DATEI`."""
    try:
        if b"\0" in roh[:8192]:
            raise UnicodeError
        text = roh.decode("utf-8")
    except UnicodeError:
        funde = [(f"+{o}", art) for o, art in vorgaben_programm_funde(roh, rx)]
    else:
        funde = [(str(z), art) for z, art in vorgaben_text_funde(text, rx)]
    return funde[:VORGABEN_JE_DATEI]


def vorgaben_probleme(eintraege, lage):
    """Prüft Pfade und Dateien: `eintraege` ist eine Folge von `(Pfad im Paket, Bytes)`, für einen Ordner mit `None`. Gibt
    `[(gezeigter Pfad, Ort, Art)]` zurück, leer wenn nichts trifft; nie einen gefundenen Wert."""
    rx = vorgaben_regex(lage)
    probleme = []
    for rel, roh in eintraege:
        zeigen = vorgaben_pfad_zeigen(rel, rx)
        probleme += [(zeigen, "pfad", art) for art, r_text, _, _ in rx["je"] if r_text.search(rel)]
        if roh is not None:
            probleme += [(zeigen, ort, art) for ort, art in vorgaben_datei_funde(roh, rx)]
    return probleme


def vorgaben_code(fall):
    """Fall der Form `vorgaben`: `tabelle` und `sperrliste` (Text oder `null`: die Quelle fehlt) und `baum` (je Datei `pfad` und `text` oder
    `b64`). Gibt den Code ohne Präfix oder None zurück: `vorgaben_quelle` (eine Quelle fehlt oder ist leer), `vorgaben_fund`."""
    try:
        lage = vorgaben_lage(fall["tabelle"], fall["sperrliste"])
    except ValueError:
        return "vorgaben_quelle"
    eintraege, ordner = [], set()
    for d in fall["baum"]:
        teile = d["pfad"].split("/")
        for i in range(1, len(teile)):
            ordner.add("/".join(teile[:i]))
        roh = base64.b64decode(d["b64"]) if "b64" in d else d["text"].encode("utf-8")
        eintraege.append((d["pfad"], roh))
    return "vorgaben_fund" if vorgaben_probleme([(o, None) for o in sorted(ordner)] + eintraege, lage) else None

# ---------------------------------------------------------------------------------------------------- lauf.json (postinst)

LAUF_JSON = "etc/werkbank/lauf.json"
LAUF_DATEN = "/var/lib/werkbank"
# The data area of the agents (postinst step 2, third part): outside LAUF_DATEN, because the enclosure protects LAUF_DATEN.
LAUF_AGENTEN = "/var/lib/werkbank-agenten"
LAUF_PFAD_ZEICHEN = re.compile(r"^[A-Za-z0-9._/+@-]+$")
LAUF_HARNESS = ("copilot", "pi", "opencode")  # opencode: Entscheid des Betreibers, 27.11.2026
LAUF_PATH_FEST = "/usr/local/bin:/usr/bin:/bin"
# Where the enclosure sees a folder without a bind: everything below /usr (the system part is bound whole).
SOCKET_ENDE = "/modell.sock"
SITZUNG_MAX = 64


def lauf_ordner_form(p):
    """The form `ordner_form` of crate lauf: absolute, no trailing slash, no `//`, no `.` or `..` segment, at most 1024 bytes."""
    return (isinstance(p, str) and 1 < len(p) <= 1024 and p.startswith("/") and not p.endswith("/") and "//" not in p
            and all(t not in (".", "..") for t in p.split("/")[1:]) and LAUF_PFAD_ZEICHEN.match(p) is not None)


def lauf_paketwurzel(programm):
    """The program folder of one harness: the root of its npm package, `<prefix>/lib/node_modules/<package>` (two levels for `@scope/package`), never the
    prefix (a prefix such as `<home>/.local` holds the login store `.local/share/keyrings`); for a program that is no file of such a package, the folder it lies in."""
    ordner = programm.rsplit("/", 1)[0]
    if "/lib/node_modules/" not in programm:
        return ordner
    prefix, rest = programm.split("/lib/node_modules/", 1)
    teile = rest.split("/")
    n = 2 if teile[0].startswith("@") else 1
    if len(teile) <= n:
        return ordner
    return prefix + "/lib/node_modules/" + "/".join(teile[:n])


def lauf_programmordner(harness):
    """The folders the harnesses need: the package root of each harness (`lauf_paketwurzel`) and the folder of its node (the folder the file lies in);
    nothing at or below /usr; doubles and folders inside another folder of the list collapse; order by first use."""
    kandidaten = []
    for name in LAUF_HARNESS:
        h = harness.get(name)
        if not h:
            continue
        kandidaten.append(lauf_paketwurzel(h["programm"]))
        if h.get("node"):
            kandidaten.append(h["node"].rsplit("/", 1)[0])
    aus = []
    for k in kandidaten:
        if k == "/usr" or k.startswith("/usr/") or k in aus:
            continue
        aus.append(k)
    return [k for k in aus if not any(o != k and k.startswith(o + "/") for o in aus)]


def lauf_harness_ordner(h):
    """The folders one harness needs (package root, folder of its node), nothing at or below /usr: what postinst asks the check for, in this order."""
    aus = [lauf_paketwurzel(h["programm"])]
    if h.get("node"):
        aus.append(h["node"].rsplit("/", 1)[0])
    return [k for k in aus if not (k == "/usr" or k.startswith("/usr/"))]


def lauf_abgelehnt(fall):
    """The harnesses that postinst does not enter: `(harness, folder)` in the order copilot, pi; the folder is the first one of the harness that the check
    refuses (`pruefer_verboten` of the case). The pair is one line of the state file `/var/lib/werkbank/programmordner-abgelehnt` (`<harness> <folder>`)."""
    aus = []
    for name in LAUF_HARNESS:
        h = fall.get("harness", {}).get(name)
        if not h:
            continue
        for d in lauf_harness_ordner(h):
            if d in fall.get("pruefer_verboten", []):
                aus.append((name, d))
                break
    return aus


def lauf_path(harness):
    """PATH of the harness: the bin folder of a node outside /usr first, then the fixed system folders."""
    for name in LAUF_HARNESS:
        h = harness.get(name)
        if h and h.get("node"):
            ordner = h["node"].rsplit("/", 1)[0]
            if not (ordner == "/usr" or ordner.startswith("/usr/")):
                return ordner + ":" + LAUF_PATH_FEST
    return LAUF_PATH_FEST


def laufkonfig(fall):
    """Fall der Form `laufkonfig`: the content of /etc/werkbank/lauf.json that postinst writes, or None when it writes no file (no user, or a
    value that is no folder form). `vorher` is the value of `ca_zulassung` of an earlier file or None; only `zugelassen` and `abgelehnt` stay. `antwort` (optional) is the answer of debconf that waits."""
    nutzer, uid, heim = fall.get("nutzer"), fall.get("uid"), fall.get("heim")
    if not nutzer or not isinstance(uid, int) or not lauf_ordner_form(heim):
        return None
    harness = fall.get("harness", {})
    if any(not lauf_ordner_form(h["programm"]) or (h.get("node") and not lauf_ordner_form(h["node"])) for h in harness.values()):
        return None
    # `pruefer_verboten` (optional): the program folders that the rule of the enclosure refuses (answer of `werkbank-pruefen --programmordner`; the Rust test
    # `tests/programmordner_faelle.rs` holds the real rule to this list). A harness with such a folder is not entered (`lauf_abgelehnt`): neither its
    # `harness.<name>` nor its folders reach the file, and nothing stops postinst.
    verweigert = {n for n, _ in lauf_abgelehnt(fall)}
    harness = {n: h for n, h in harness.items() if n not in verweigert}
    o = f"{LAUF_DATEN}/{nutzer}"
    ca = fall.get("vorher") if fall.get("vorher") in ("zugelassen", "abgelehnt") else "offen"
    # `vorher_form` (optional): the earlier file was rewritten by another tool. White space around ":" and line breaks do not matter; a doubled key or a value
    # that is none of the three (also with a blank inside) is invalid and gives `offen`.
    if fall.get("vorher_form") in ("doppelt", "als-wert", "leerzeichen-im-wert"):
        ca = "offen"
    # An answer of debconf that waits (flag `seen` true; the question of `dpkg-reconfigure` or `debconf-set-selections`) is the explicit step of an administrator and counts
    # before the file: one of the three values. Any other answer is ignored.
    if fall.get("antwort") in ("zugelassen", "offen", "abgelehnt"):
        ca = fall["antwort"]
    return {"fassung": 1, "einstellungen": f"{o}/einstellungen.json", "vault": f"{o}/vorfuehr-vault", "protokoll": f"{o}/protokoll", "zustand": o,
            "laufzeit": f"{LAUF_DATEN}/l/{uid}", "sitzungen": f"{LAUF_DATEN}/s/{uid}", "gespraeche": f"{o}/gespraeche", "heim": heim, "path": lauf_path(harness),
            "programme": {"rangkern": "/usr/lib/werkbank/rangkern", "modellweg": "/usr/lib/werkbank/werkbank-modellweg", "kind": "/usr/lib/werkbank/werkbank-lauf-kind",
                          "such_mcp": "/usr/lib/werkbank/such-mcp", "weiter": "/usr/lib/werkbank/einschluss-weiter"},
            "harness": {n: harness[n]["programm"] for n in LAUF_HARNESS if n in harness},
            "programmordner": lauf_programmordner(harness),
            "schluessel": {"copilot": f"{o}/copilot.schluessel", "lokal": f"{o}/modellweg.schluessel"},
            "ca_zulassung": ca}


KERN_JSON, BRUECKE_JSON = "etc/werkbank/kern.json", "etc/werkbank/bruecke.json"
LOKAL_KANAL = "fenster"  # `lokal.kanal` of kern.json (contract dienst, DI-L11; Entscheid des Orchestrators, 16.12.2026)
LOKAL_KANAL_FORM = re.compile(r"^[a-z0-9][a-z0-9._-]{0,63}$")  # the form of a channel name of `peerkanal`
SOCKET_PFAD_MAX = 100  # `dienst`: der Socket-Pfad, und `bruecke`: `dienst.socket` (absoluter Pfad, höchstens 100 Byte)


def _dk_zahl(text, lo, hi):
    """A decimal number of at most 5 digits without a leading zero in the range (the rule of `dk_zahl` in postinst)."""
    return bool(re.fullmatch(r"[0-9]{1,5}", text)) and (text == "0" or text[0] != "0") and lo <= int(text) <= hi


def dienst_admin(fall):
    """The admin fields of kern.json (`lauf.groesse`) and bruecke.json (`port`) that an update keeps (contract "Welche Felder der Admin setzt").
    `vorher_kern` and `vorher_bruecke` (optional) are the texts of the old files. The old text is read as JSON text: tab, CR and LF count as blanks; the key must
    stand exactly once and the value must have the valid form (columns 20 to 1000, rows 5 to 1000; port 0 to 65535), else the default and one fixed journal line.
    Returns (groesse, port, journal lines)."""
    groesse, port, journal = [120, 40], 0, []
    kern = fall.get("vorher_kern")
    if kern is not None and '"groesse"' in kern:
        t = re.sub(r"[\n\r\t]", " ", kern)
        m = re.findall(r'"groesse" *: *\[ *([0-9]+) *, *([0-9]+) *\]', t)
        if t.count('"groesse"') == 1 and len(m) == 1 and _dk_zahl(m[0][0], 20, 1000) and _dk_zahl(m[0][1], 5, 1000):
            groesse = [int(m[0][0]), int(m[0][1])]
        else:
            journal.append("werkbank: kern.json: groesse ungueltig, die Vorgabe gilt")
    bruecke = fall.get("vorher_bruecke")
    if bruecke is not None and '"port"' in bruecke:
        t = re.sub(r"[\n\r\t]", " ", bruecke)
        m = re.findall(r'"port" *: *([0-9]+) *[,}]', t)
        if t.count('"port"') == 1 and len(m) == 1 and _dk_zahl(m[0], 0, 65535):
            port = int(m[0])
        else:
            journal.append("werkbank: bruecke.json: port ungueltig, die Vorgabe gilt")
    return groesse, port, journal


def dienstkonfig(fall):
    """Fall der Form `dienstkonfig`: the content of /etc/werkbank/kern.json and bruecke.json that postinst writes for the user `nutzer` (uid `uid`),
    or None when it writes no file (no user, no number). `<run>` is /run/user/<uid>. The environment of the sessions is exactly TERM (contract 1,
    "Aufruf Lauf starten"). `lauf.sitzungen` of kern.json is the same value as `sitzungen` of lauf.json (`laufkonfig`): the core service hands out no
    session id whose folder still exists there (a missing field is an error of the package). `lauf.marker_datei` is `<run>/werkbank-probelauf/marker.json` (the file of the
    trial run, only for it) and `lauf.marker_ordner` is `/var/lib/werkbank/z/<uid>` (the count folder, created by postinst); both fields belong to the package. `lauf.ziellisten` is the folder of the target lists of the sessions, `<zustand>/sitzungen` of lauf.json (`/var/lib/werkbank/<nutzer>/sitzungen`): the core service skips every session number whose `<ziellisten>/s-<n>.zielliste.json` exists. `lauf.laufzeit` is `laufzeit` of lauf.json (`/var/lib/werkbank/l/<uid>`). `lauf.bestand` is `/var/lib/werkbank/<nutzer>/dienst/bestand.json` (by the name like `lauf.einstellungen`; the folder `dienst` is made by postinst, the file only by the core service). `lauf.gespraeche` is `/var/lib/werkbank/<nutzer>/gespraeche` (by the name like `lauf.ziellisten`) and exactly `gespraeche` of lauf.json (`laufkonfig`): the core service counts `<gespraeche>/s-<n>` as taken; the folder is made by postinst, what lies in it only by werkbank-lauf. Both files carry `deflate` true: the bridge sends the value of the service as X-Deflate (contract bruecke, BR1).
    The state of protection (decision of the orchestrator, 27.11.2026) comes from `schutz` of the case (see `dienst_schutz`): up to three optional keys of `lauf`.
    kern.json carries the fixed key `lokal` = {"kanal": "fenster"} (contract dienst, DI-L11; Entscheid des Orchestrators, 16.12.2026): the local way of
    the app window, the socket `<run>/werkbank/fenster.sock` next to `dienst.sock`; no admin field."""
    nutzer, uid = fall.get("nutzer"), fall.get("uid")
    if not nutzer or not isinstance(uid, int) or uid < 0:
        return None
    run = f"/run/user/{uid}"
    groesse, port, _ = dienst_admin(fall)
    d = {
        "kern": {"socket": {"ordner": f"{run}/werkbank", "name": "dienst.sock"},
                 "betrachter": {"person": nutzer, "raum": "werkbank", "ansicht": "browser"}, "deflate": True,
                 "lokal": {"kanal": LOKAL_KANAL},
                 "lauf": {"programm": "/usr/lib/werkbank/werkbank-lauf", "env": {"TERM": "xterm-256color"}, "groesse": groesse,
                          "einstellungen": f"{LAUF_DATEN}/{nutzer}/einstellungen.json", "sitzungen": f"{LAUF_DATEN}/s/{uid}",
                          "marker_datei": f"{run}/werkbank-probelauf/marker.json", "marker_ordner": f"{LAUF_DATEN}/z/{uid}",
                          "ziellisten": f"{LAUF_DATEN}/{nutzer}/sitzungen", "laufzeit": f"{LAUF_DATEN}/l/{uid}",
                          "bestand": f"{LAUF_DATEN}/{nutzer}/dienst/bestand.json", "gespraeche": f"{LAUF_DATEN}/{nutzer}/gespraeche",
                          "agenten": f"{LAUF_AGENTEN}/{nutzer}",
                          # The company default, the socket of its write helper (contract dienst, DI-E1 point 2) and the folder of the chain, exactly
                          # `protokoll` of lauf.json (DI-P3 point 6). Fixed values, no admin fields.
                          "firmenvorgabe": "/etc/werkbank/vorgabe/firmenvorgabe.json", "vorgabe_helfer": "/run/werkbank-vorgabe/vorgabe.sock",
                          "protokoll": f"{LAUF_DATEN}/{nutzer}/protokoll"},
                 "anfang": {"personen": {nutzer: {"art": "mensch", "rolle": "nutzer"}}, "sitzungen": []}},
        "bruecke": {"dienst": {"socket": f"{run}/werkbank/dienst.sock"}, "port": port, "token_datei": f"{run}/werkbank/bruecke.token",
                    "port_datei": f"{run}/werkbank/bruecke.port", "deflate": True},
    }
    d["kern"]["lauf"].update(dienst_schutz(fall))
    heim, _ = dienst_modellwahl(fall)
    if heim is not None:
        d["kern"]["lauf"]["modellwahl"] = {"heim": heim}
        # `lauf.mcp_hub` (contract dienst, "Nachtrag 18.12.2026: MCP-Hub je Sitzung"; Entscheid des Orchestrators, 18.12.2026): only with a valid home, as `modellwahl`.
        d["kern"]["lauf"]["mcp_hub"] = {"ordner": f"{run}/werkbank/hub", "stand": f"{heim}/.local/state/werkbank/hub-stand",
                                        "halter": "/etc/werkbank/halter.json"}
        if fall.get("stelle"):
            # `lauf.stelle` (contract dienst, section "Stelle"; contract stelle, section 22; Entscheid des Orchestrators, 19.12.2026): only when the decision point is set up
            # (its install configuration exists, which needs the valid home). The folder is its own runtime folder, `erwartet` the account of the person, `nachweis` the key h1
            # of the person with the form `eigenes` of the accounts (contract stelle, section 22.2).
            d["kern"]["lauf"]["stelle"] = {"ordner": f"{run}/werkbank-stelle", "erwartet": {"uid": uid},
                                           "nachweis": {"schluessel": f"{heim}/.local/state/werkbank/stelle/h1.schluessel", "konten": "eigenes"}}
            d["stelle"] = stelle_konfig(nutzer, uid, heim)
    return d


def stelle_konfig(nutzer, uid, heim):
    """The install configuration /etc/werkbank/stelle/<uid>.json of the decision point of the person (contract stelle, section 22; Entscheid des Orchestrators,
    19.12.2026): the closed form of the program. One entry of each channel (the uid of the person), the settings file of the person (`lauf.einstellungen` of
    kern.json), the keys, the store and the persons below `<home>/.local/state/werkbank/stelle`, the admin file `vorgabe` (never written by the package) and
    the default of the firm. No `brain_mensch`, `konsole`, `schluessel_h1_bm`: the program starts without them."""
    s = f"{heim}/.local/state/werkbank/stelle"
    return {"fassung": 1, "ordner": f"/run/user/{uid}/werkbank-stelle",
            "erlaubt": {"kern": [{"uid": uid}], "hub": [{"uid": uid}], "mensch": [{"uid": uid}]},
            "einstellungen": f"{LAUF_DATEN}/{nutzer}/einstellungen.json",
            "schluessel_h1": f"{s}/h1.schluessel", "schluessel_schein": f"{s}/schein.schluessel",
            "protokoll": f"{s}/protokoll", "personenbezug": f"{s}/personen",
            "vorgabe": "/etc/werkbank/stelle/vorgabe.json", "firmenvorgabe": "/etc/werkbank/vorgabe/firmenvorgabe.json"}


MODELLWAHL_ZEILE = "werkbank: kern.json: kein gueltiges Heim in lauf.json, lauf.modellwahl fehlt"
MODELLWAHL_ORDNER = ("ordner", "verweis", "datei", "fehlt")


def dienst_heim_wert(text):
    """The value of the key "heim" in the text of lauf.json, read like `ca_zulassung` (tab, CR and LF count as blanks): the key exactly once
    with a text value; None otherwise (also for a missing file, `text` None)."""
    if not isinstance(text, str):
        return None
    t = re.sub(r"[\n\r\t]", " ", text)
    werte = re.findall(r'"heim" *: *"([^"]*)"', t)
    return werte[0] if t.count('"heim"') == 1 and len(werte) == 1 else None


def dienst_modellwahl(fall):
    """`lauf.modellwahl` of kern.json (Entscheid des Orchestrators, 29.11.2026; contract dienst, Nachtrag "Modellwahl beim Start", point 3): exactly
    {"heim": <home>}, the home of `heim` of lauf.json. Returns (home or None, journal lines). `modellwahl` of the case: `lauf_json` (the text of
    /etc/werkbank/lauf.json after step 2a, None when the file is missing), `passwd_heim` (the home of the user in passwd, None without an entry),
    `ordner` (what lies at the home of lauf.json, or at the home of passwd when lauf.json has none: `ordner`, `verweis` (a symlink), `datei`, `fehlt`) and `eigner` (the uid of its owner). The home is taken
    only when all hold: the text of lauf.json read like `ca_zulassung` (tab, CR and LF count as blanks) holds the key "heim" exactly once with a
    text value; the value has the form of the program folders (`lauf_ordner_form`); it equals the home in passwd; a folder, no symlink, owned by
    the uid of the user. Otherwise the key is missing (no fallback for any start, fail safe) and one fixed journal line, also when step 3a writes
    the file once more. A case without `modellwahl` checks only the writing of the files (no key, no line)."""
    m = fall.get("modellwahl")
    if m is None:
        return None, []
    heim = dienst_heim_wert(m.get("lauf_json"))
    gut = (heim is not None and lauf_ordner_form(heim) and heim == m.get("passwd_heim") and m.get("ordner") == "ordner"
           and m.get("eigner") == fall.get("uid"))
    return (heim, []) if gut else (None, [MODELLWAHL_ZEILE])


FIRMENDATEI = "/etc/werkbank/vorgabe.json"
DATUM_FORM = re.compile(r"^[0-9]{4}-[0-1][0-9]-[0-3][0-9]$")


def dienst_schutz(fall):
    """The keys of the state of protection in `lauf` of kern.json (decision of the orchestrator, 27.11.2026); each is only there when its own step measured it.
    `schutz` of the case: `datum` (the day in UTC, YYYY-MM-DD), `halter_json` (step 2c wrote halter.json), `halter_einheit` (wb-halter.service lies in
    the package), `vorgabe_datei` (/etc/werkbank/vorgabe.json exists after step 2d) and `probelauf` (step 3: `gruen`, `geruest` without starter, or
    `scheitert`). Without `schutz` the file is the one of step 2b, without the keys. `lauf.halter_eingerichtet` = the date when halter.json and the unit;
    `lauf.firmendatei` = the fixed path when the file exists; `lauf.einschluss_probelauf` = the date of the green trial run. Postinst writes them in step
    3a, after step 3: a failed trial run (`scheitert`, code 16) ends the installation before, and kern.json keeps the form of step 2b."""
    s = fall.get("schutz")
    if not s or s.get("probelauf") == "scheitert":
        return {}
    datum = s.get("datum", "")
    gut = isinstance(datum, str) and DATUM_FORM.match(datum) is not None
    aus = {}
    if s.get("probelauf") == "gruen" and gut:
        aus["einschluss_probelauf"] = datum
    if s.get("halter_json") and s.get("halter_einheit") and gut:
        aus["halter_eingerichtet"] = datum
    if s.get("vorgabe_datei"):
        aus["firmendatei"] = FIRMENDATEI
    return aus


# Keys of a unit that make systemd set NoNewPrivileges for a user manager (seccomp-based options of systemd.exec); a core unit with one of them is refused as well.
KERN_EINHEIT_NNP_SCHLUESSEL = ("NoNewPrivileges", "SystemCallFilter", "SystemCallArchitectures", "RestrictAddressFamilies", "RestrictNamespaces",
                               "RestrictRealtime", "RestrictSUIDSGID", "MemoryDenyWriteExecute", "LockPersonality")
KERN_EINHEIT = "usr/lib/systemd/user/werkbank-kern.service"
# The restart of the core unit (decision of the orchestrator, 18.12.2026): each key with exactly this value (the last assignment counts).
NEUSTART_BASIS = (("Restart", "on-failure"), ("RestartSec", "2"), ("StartLimitIntervalSec", "60"), ("StartLimitBurst", "3"))
# The core unit also upholds the bridge (decision of the orchestrator, 18.12.2026; measured as VL9): after a kill of the core the bridge, stopped by
# BindsTo with exit 0, starts again with the automatic restart of the core. alt: PartOf of the bridge alone.
KERN_EINHEIT_NEUSTART = NEUSTART_BASIS + (("Upholds", "werkbank-bruecke.service"),)
# The template unit of the MCP hub (decision of the orchestrator, 18.12.2026): no option of KERN_EINHEIT_NNP_SCHLUESSEL, so the setgid bit of the
# role program werkbank-mcp-hub (root:wb-hub 2755) works when the user manager starts it.
HUB_EINHEIT = "usr/lib/systemd/user/werkbank-mcp-hub@.service"
BRUECKE_EINHEIT = "usr/lib/systemd/user/werkbank-bruecke.service"
# The bridge follows the core (decision of the orchestrator, 18.12.2026): the same restart, and bound to the core with BindsTo and PartOf.
BRUECKE_EINHEIT_NEUSTART = NEUSTART_BASIS + (("BindsTo", "werkbank-kern.service"), ("PartOf", "werkbank-kern.service"))
# The three units of the person start only for an account that is set up (decision of the orchestrator, 18.12.2026): the mark of the setup must exist
# (`%U` is the uid of the user manager). An account without the mark skips the unit without a failure. alt: the units started for every account.
HALTER_EINHEIT = "usr/lib/systemd/user/wb-halter.service"
EINHEIT_BEDINGUNG = "/var/lib/werkbank/eingerichtet/%U"
SYSTEMD_WAHR = ("1", "yes", "true", "on")
SYSTEMD_FALSCH = ("", "0", "no", "false", "off")
# The user unit of the decision point (contract stelle, section 22; decision of the orchestrator, 19.12.2026). It runs under the account of the person and must see
# the uid of every peer: an option that needs a mount namespace makes systemd set PrivateUsers=yes, and the point would refuse every caller (measured by the
# author of the contract). Its unit carries none of these keys with a value that is not off (the last assignment counts; an empty value resets a key).
STELLE_EINHEIT = "usr/lib/systemd/user/werkbank-stelle.service"
STELLE_NAMENSRAUM_SCHLUESSEL = ("PrivateUsers", "ProtectSystem", "ProtectHome", "PrivateTmp", "PrivateDevices", "ProtectKernelTunables", "ProtectKernelModules",
                                "ProtectKernelLogs", "ProtectControlGroups", "ProtectClock", "ProtectHostname", "ReadOnlyPaths", "InaccessiblePaths",
                                "ReadWritePaths", "BindPaths", "BindReadOnlyPaths", "TemporaryFileSystem")
# The conditions of the unit of the point: the mark of the setup, its install configuration and the settings file of the person (`%u` is the account name).
STELLE_BEDINGUNGEN = (EINHEIT_BEDINGUNG, "/etc/werkbank/stelle/%U.json", "/var/lib/werkbank/%u/einstellungen.json")
# It restarts only after a crash: the exit codes 64 (call) and 78 (configuration, settings, key, store, chain) are errors of the situation.
STELLE_EINHEIT_NEUSTART_AUSNAHMEN = ("64", "78")


def kern_einheit_code(fall):
    """Fall der Form `kerneinheit`: the text of the unit file of the core service. The core service starts the sessions, and the profile change of the
    fixed starter to bwrap is refused under NoNewPrivileges (AppArmor: "no new privs"); the enclosure sets the flag itself for the harness. So the unit
    carries no NoNewPrivileges with a true value (the last assignment counts) and none of the keys that imply it (`KERN_EINHEIT_NNP_SCHLUESSEL`;
    an empty value resets a key). Then the unit restarts after a single crash and stays failed after a repeated one: every pair of
    `KERN_EINHEIT_NEUSTART` holds, else `kern_einheit_neustart`. With `"einheit": "bruecke"` the text is the unit of the bridge: it carries
    NoNewPrivileges on purpose, and every pair of `BRUECKE_EINHEIT_NEUSTART` holds, else `bruecke_einheit_neustart`. With `"einheit": "hub"` the text is the
    template unit of the MCP hub: no key of `KERN_EINHEIT_NNP_SCHLUESSEL` is active (as for the core unit, no restart rule), else
    `hub_einheit_nonewprivs`. The unit of the core, of the bridge and (`"einheit": "halter"`) of the holder carry the line
    `ConditionPathExists=/var/lib/werkbank/eingerichtet/%U` (`EINHEIT_BEDINGUNG`; an empty value resets the earlier lines), else `einheit_bedingung`
    (the check comes after the others). Gives the code without prefix or None."""
    aktiv = {}
    werte = {}
    bedingungen = []
    listen = {}
    for zeile in fall["text"].split("\n"):
        zeile = zeile.strip()
        if not zeile or zeile[0] in "#;" or "=" not in zeile:
            continue
        schluessel, _, wert = zeile.partition("=")
        schluessel, wert = schluessel.strip(), wert.strip().strip("\"'").lower()
        werte[schluessel] = wert
        if schluessel in ("Wants", "After"):
            wert_roh = zeile.partition("=")[2].strip()
            listen[schluessel] = [] if wert_roh == "" else listen.get(schluessel, []) + wert_roh.split()
        if schluessel in STELLE_NAMENSRAUM_SCHLUESSEL:
            aktiv.setdefault("namensraum", {})[schluessel] = wert not in SYSTEMD_FALSCH
        if schluessel == "ConditionPathExists":
            wert_roh = zeile.partition("=")[2].strip()
            bedingungen = [] if wert_roh == "" else bedingungen + [wert_roh]
        if schluessel == "NoNewPrivileges":
            aktiv[schluessel] = wert in SYSTEMD_WAHR
        elif schluessel in KERN_EINHEIT_NNP_SCHLUESSEL:
            aktiv[schluessel] = wert != ""
    namensraum = aktiv.pop("namensraum", {})
    if fall.get("einheit") == "hub":
        return "hub_einheit_nonewprivs" if any(aktiv.values()) else None
    if fall.get("einheit") == "stelle":
        if any(namensraum.values()):
            return "stelle_einheit_namensraum"
        if werte.get("Restart") != "on-failure" or not set(STELLE_EINHEIT_NEUSTART_AUSNAHMEN) <= set(werte.get("RestartPreventExitStatus", "").split()):
            return "stelle_einheit_neustart"
        return "einheit_bedingung" if any(b not in bedingungen for b in STELLE_BEDINGUNGEN) else None
    bedingung_fehlt = EINHEIT_BEDINGUNG not in bedingungen
    if fall.get("einheit") == "halter":
        return "einheit_bedingung" if bedingung_fehlt else None
    if fall.get("einheit") == "bruecke":
        if any(werte.get(k) != v.lower() for k, v in BRUECKE_EINHEIT_NEUSTART):
            return "bruecke_einheit_neustart"
        return "einheit_bedingung" if bedingung_fehlt else None
    if any(aktiv.values()):
        return "kern_einheit_nonewprivs"
    if any(werte.get(k) != v for k, v in KERN_EINHEIT_NEUSTART):
        return "kern_einheit_neustart"
    if bedingung_fehlt:
        return "einheit_bedingung"
    # the core wants the decision point and starts after it (decision of the orchestrator, 19.12.2026)
    if "werkbank-stelle.service" not in listen.get("Wants", []) or "werkbank-stelle.service" not in listen.get("After", []):
        return "kern_einheit_stelle"
    return None


def dienstkonfig_socket_laenge(uid):
    return len(f"/run/user/{uid}/werkbank/dienst.sock")


def dienstkonfig_lokal_laenge(uid):
    """The length of the socket of the local way (contract dienst, DI-L11 point 1: `<socket.ordner>/<kanal>.sock`, at most 100 bytes)."""
    return len(f"/run/user/{uid}/werkbank/{LOKAL_KANAL}.sock")


def laufzeit_socket_laenge(uid):
    """The longest socket path under `laufzeit` of a user: folder, a session name of 64 bytes, `/modell.sock`."""
    return len(f"{LAUF_DATEN}/l/{uid}") + 1 + SITZUNG_MAX + len(SOCKET_ENDE)


# ---------------------------------------------------------------------------------------------------- Entfernen (purge)

PURGE_SYSTEMDATEIEN = ("datei:/var/log/dpkg.log", "datei:/var/log/apt/", "datei:/var/log/journal/", "datei:/var/cache/apt/",
                       "datei:/var/lib/apt/")
EINTRAG = re.compile(r"^(datei|ordner):/[A-Za-z0-9._/@+-]{1,300}$|^profil:(/[A-Za-z0-9._/-]{1,200}|[a-z0-9][a-z0-9._-]{0,63})$|^(konto|gruppe|einheit|prozess):[a-z0-9][a-z0-9._-]{0,63}$")


def purge_freigestellt(eintrag, fall):
    """Ein Rückstand ist nur freigestellt, wenn er der Fall ausdrücklich nennt und die Regel ihn kennt."""
    art, _, wert = eintrag.partition(":")
    if art not in ("datei", "ordner"):
        return False
    if wert == fall["ergebnisdatei"]:
        return True
    heim = f"{fall['heimwurzel']}/{fall['nutzer']}/.copilot"
    if wert == heim or wert.startswith(heim + "/"):
        return True
    if purge_heimdaten(wert, fall):
        return True
    return any(eintrag == p or (p.endswith("/") and (eintrag.startswith(p) or eintrag == p[:-1])) for p in PURGE_SYSTEMDATEIEN)


# Ausnahme 4 (Entscheid des Orchestrators, 19.12.2026): die Daten der Person im Heim, die der Hub und die Stelle schreiben.
PURGE_HEIMDATEN = (".local/state/werkbank/hub-stand", ".local/state/werkbank/stelle")
PURGE_HEIMEBENEN = (".local", ".local/state", ".local/state/werkbank")


def purge_heimdaten(wert, fall):
    """Ausnahme 4: ein Pfad unter `hub-stand` oder `stelle` im Heim der Person bleibt; die Ebenen darüber nur, solange nach `purge`
    noch etwas unter `hub-stand` oder `stelle` liegt (sonst entfernt `purge` sie, wenn es sie angelegt hat)."""
    h = f"{fall['heimwurzel']}/{fall['nutzer']}"
    daten = tuple(f"{h}/{d}" for d in PURGE_HEIMDATEN)
    if any(wert == d or wert.startswith(d + "/") for d in daten):
        return True
    if wert in tuple(f"{h}/{e}" for e in PURGE_HEIMEBENEN):
        rest = (e.partition(":")[2] for e in fall["nachher"])
        return any(r == d or r.startswith(d + "/") for r in rest for d in daten)
    return False


def werkbank_profil(eintrag):
    """Ein geladenes Profil des Produkts (Label `werkbank-*` oder Pfad unter `/usr/lib/werkbank/`) darf nach `purge` nie mehr da sein."""
    art, _, wert = eintrag.partition(":")
    return art == "profil" and (wert.startswith("werkbank-") or wert.startswith("/usr/lib/werkbank/"))


def entfernen_code(fall, suche="einhaengepunkte"):
    """Fall der Form `entfernen`: Zustand `vorher` (vor der Installation) und `nachher` (nach `apt purge`).

    `suche` wählt die Regel der Suche nach Resten in Schritt II. `einhaengepunkte` ist die geltende (Teil A2, `purge` Schritt 3: jeder lokale
    Einhängepunkt, fail closed). `wurzel` ist die ersetzte Regel (`find / -xdev`) und nur Gegenprobe: sie kennt nur das Wurzel-Dateisystem."""
    vorher, nachher = set(fall["vorher"]), set(fall["nachher"])
    zwei = fall.get("schritt") == 2
    rest = fall.get("rest", {"dateien": [], "prozesse": []}) if zwei else {"dateien": [], "prozesse": []}
    punkte = fall.get("einhaengepunkte")
    if punkte is not None and not zwei:
        return "entfernen_form"
    if zwei and punkte is not None:
        if rest["dateien"] or not einhaengepunkte_form(punkte, fall.get("findmnt_fehler", False)):
            return "entfernen_form"
        if suche == "wurzel":
            vorher, nachher = ({e for e in menge if not unter_fremdem_punkt(e, punkte)} for menge in (vorher, nachher))
        gefunden, ungesucht = mount_rest(punkte, fall.get("findmnt_fehler", False), suche)
        rest = {"dateien": gefunden, "prozesse": rest["prozesse"]}
    else:
        ungesucht = False
    if any(not EINTRAG.match(e) for e in vorher | nachher | set(rest_eintraege(rest))):
        return "entfernen_form"
    frei = set()
    hat_rest = bool(rest["dateien"] or rest["prozesse"] or ungesucht)
    if zwei and hat_rest:
        # Weg a mit Rest: Konto und Gruppen bleiben, ebenso genau der gemeldete Rest außerhalb der Ablage.
        frei = set(SYSTEMNUTZER_EINTRAEGE) | {e for e in rest_eintraege(rest)
                                              if not e.startswith(("datei:" + HALTER_SYSTEM_ABLAGE + "/", "prozess:werkbank-"))}
    if any(e not in vorher and e not in frei and not purge_freigestellt(e, fall) for e in nachher):
        return "entfernen_rueckstand"
    if any(werkbank_profil(e) for e in nachher):
        return "entfernen_rueckstand"
    if any(e not in nachher for e in vorher):
        return "entfernen_verloren"
    if frei and any(e not in nachher for e in SYSTEMNUTZER_EINTRAEGE):
        return "entfernen_konto_trotz_rest"
    if frei and KONTO_RESTZEILE not in fall.get("journal", ""):
        return "entfernen_rest_ohne_meldung"
    return None


# Schritt II: Systemnutzer und Gruppen, die preinst anlegt (Entscheid des Betreibers, 23.11.2026), und der Ort ihrer Ablage.
SYSTEMNUTZER = "wb-halter"
SYSTEMNUTZER_EINTRAEGE = ("konto:wb-halter", "gruppe:wb-halter") + tuple("gruppe:" + g for g in ROLLENGRUPPEN)
HALTER_SYSTEM_ABLAGE = "/var/lib/wb-halter"
KONTO_RESTZEILE = "werkbank: Konto wb-halter und Rollengruppen bleiben, Code 23"


def rest_eintraege(rest):
    """Der Rest beim purge (Weg a): Dateien, die `find -uid`/`-gid` fand, und Prozesse des Nutzers, als Einträge der Form `entfernen`."""
    return ["datei:" + p for p in rest["dateien"]] + ["prozess:" + p for p in rest["prozesse"]]


# Suche nach Resten in Schritt II (Teil A2, `purge` Schritt 3): die Liste der Einhängepunkte kommt aus `findmnt`; je Punkt läuft `find -xdev`.
# Typen, die nie durchsucht werden: Kernel-Schnittstellen, Arbeitsspeicher, Netz, Abbilder. Jeder Typ steht in der README mit Grund.
MOUNT_AUSGENOMMEN = frozenset({
    "proc", "sysfs", "devtmpfs", "devpts", "tmpfs", "ramfs", "cgroup", "cgroup2", "securityfs", "debugfs", "tracefs", "configfs", "fusectl",
    "pstore", "bpf", "mqueue", "hugetlbfs", "binfmt_misc", "efivarfs", "autofs", "rpc_pipefs", "nsfs", "overlay",
    "fuse.gvfsd-fuse", "fuse.portal", "squashfs", "erofs", "iso9660", "udf",
    "nfs", "nfs4", "cifs", "smb3", "9p", "fuse.sshfs",
})
# Typen lokaler Datenträger, die durchsucht werden. Jeder andere Typ gilt als unbekannt und zählt als Rest (fail closed).
MOUNT_DURCHSUCHT = frozenset({"ext2", "ext3", "ext4", "xfs", "btrfs", "f2fs", "jfs", "zfs", "vfat", "exfat", "ntfs3", "fuseblk"})
MOUNT_PFAD = re.compile(r"^/([A-Za-z0-9._@+-]+(/[A-Za-z0-9._@+-]+)*)?$")
MOUNT_TYP = re.compile(r"^[a-z0-9][a-z0-9._-]{0,31}$")


def einhaengepunkte_form(punkte, findmnt_fehler):
    """Die Liste der Einhängepunkte hat Form: Pfade absolut und einmalig, Typ ein Dateisystemname, `lesbar` ein Wahrheitswert, `dateien` absolute Pfade
    unter dem Punkt und nur auf einem durchsuchten, lesbaren Punkt (andere kann `purge` nicht finden und der Fall darf sie nicht behaupten).
    Die Wurzel steht immer da, außer `findmnt` ist gescheitert (dann ist die Liste leer)."""
    if not isinstance(punkte, list) or not isinstance(findmnt_fehler, bool):
        return False
    pfade = [p.get("pfad") for p in punkte if isinstance(p, dict)]
    if len(pfade) != len(punkte) or len(set(pfade)) != len(pfade) or bool(punkte) == findmnt_fehler or (punkte and "/" not in pfade):
        return False
    for p in punkte:
        if set(p) != {"pfad", "typ", "lesbar", "dateien"}:
            return False
        if not isinstance(p["pfad"], str) or not MOUNT_PFAD.match(p["pfad"]) or not isinstance(p["typ"], str) or not MOUNT_TYP.match(p["typ"]):
            return False
        if not isinstance(p["lesbar"], bool) or not isinstance(p["dateien"], list):
            return False
        for d in p["dateien"]:
            if not isinstance(d, str) or not MOUNT_PFAD.match(d) or d == p["pfad"] or not (p["pfad"] == "/" or d.startswith(p["pfad"] + "/")):
                return False
        if p["dateien"] and (p["typ"] not in MOUNT_DURCHSUCHT or not p["lesbar"]):
            return False
    return True


def mount_rest(punkte, findmnt_fehler, suche="einhaengepunkte"):
    """Was die Suche nach Resten ergibt: (gefundene Dateien, ob etwas nicht durchsuchbar war). Nicht durchsuchbar (fail closed) sind: ein Fehler von
    `findmnt`, ein Punkt mit unbekanntem Typ, ein nicht lesbarer Punkt. Ausgenommene Typen zählen nie. Regel `wurzel`: nur der Punkt `/`, nie ein Fehler."""
    if suche == "wurzel":
        return [d for p in punkte if p["pfad"] == "/" for d in p["dateien"]], False
    gefunden, ungesucht = [], bool(findmnt_fehler)
    for p in punkte:
        if p["typ"] in MOUNT_AUSGENOMMEN:
            continue
        if p["typ"] not in MOUNT_DURCHSUCHT or not p["lesbar"]:
            ungesucht = True
            continue
        gefunden += p["dateien"]
    return gefunden, ungesucht


def unter_fremdem_punkt(eintrag, punkte):
    """Ein Eintrag `datei:`/`ordner:` liegt unter einem Einhängepunkt außer der Wurzel."""
    art, _, wert = eintrag.partition(":")
    if art not in ("datei", "ordner"):
        return False
    return any(p["pfad"] != "/" and (wert == p["pfad"] or wert.startswith(p["pfad"] + "/")) for p in punkte)


# ---------------------------------------------------------------------------------------------------- Entfernen mit `remove`

RESTZEILE = "pruef.schluessel_rest: Eine Schluesseldatei liegt noch da; apt purge loescht sie."
COPILOT_RESTZEILE = "pruef.copilot_rest: Eine Anmeldedatei der Copilot CLI liegt noch da; apt purge loescht sie."


ABLAGE_REL = ".local/state/agent-workbench/halter/geheim"  # the store of the holder below the home (halter README 2.3, Nachtrag Halter)


def remove_code(fall):
    """Fall der Form `remove`: Zustände nach der Installation und nach `apt remove`, dazu die Ausgabe des Entfernens.
    With `heimwurzel` (optional, Nachtrag Halter) the same two rules hold for `anmeldung.copilot` in the store of the holder."""
    paare = [(f"datei:/var/lib/werkbank/{fall['nutzer']}/modellweg.schluessel", RESTZEILE)]
    zwei = fall.get("schritt") == 2
    if zwei:
        # Schritt II: die Ablage liegt unter /var/lib/wb-halter; jede Datei dort ist Nutzerdaten und bleibt.
        paare.append((f"datei:{HALTER_SYSTEM_ABLAGE}/geheim/anmeldung.copilot", COPILOT_RESTZEILE))
        paare += [(e, None) for e in fall["nach_installation"]
                  if e.startswith((f"datei:{HALTER_SYSTEM_ABLAGE}/", f"ordner:{HALTER_SYSTEM_ABLAGE}/")) or e == f"ordner:{HALTER_SYSTEM_ABLAGE}"]
    elif "heimwurzel" in fall:
        paare.append((f"datei:{fall['heimwurzel']}/{fall['nutzer']}/{ABLAGE_REL}/anmeldung.copilot", COPILOT_RESTZEILE))
    for eintrag, _ in paare:
        if eintrag in fall["nach_installation"] and eintrag not in fall["nach_remove"]:
            return "remove_schluessel_verloren"
    for eintrag, zeile in paare:
        if zeile is not None and eintrag in fall["nach_remove"] and zeile not in fall["meldung"]:
            return "remove_hinweis_fehlt"
    if fall["marke"] in fall["meldung"] or fall["marke"] in fall["journal"]:
        return "remove_hinweis_inhalt"
    if zwei and any(e in fall["nach_installation"] and e not in fall["nach_remove"] for e in SYSTEMNUTZER_EINTRAEGE):
        return "remove_konto_verloren"
    return None


# ---------------------------------------------------------------------------------------------------- Einrichten (Schlüssel)

def einricht_code(fall):
    """Fall der Form `einrichten`: Beobachtungen beim ersten Aufruf von `werkbank-probelauf` mit der Marke als Schlüssel."""
    marke = fall["marke"]
    stellen = [fall["stdout"], fall["stderr"], fall["journal"], fall["argv"], fall["umgebung"], fall["ergebnisdatei"]] + list(fall["protokolle"])
    if any(marke in st for st in stellen):
        return "schluessel_in_ausgabe"
    if fall["echo"]:
        return "echo_an"
    d = fall["datei"]
    if d["modus"] != "0600":
        return "datei_modus"
    if d["eigentuemer"] != fall["nutzer"]:
        return "datei_eigentuemer"
    if d["inhalt"] != marke:
        return "datei_inhalt"
    return None


# ---------------------------------------------------------------------------------------------------- Prüfbefehl

MAX_DATEIZEILEN = 20
ART_REIHE = {"fehlt": 0, "abweichend": 1, "fremd": 2}
STELLE_SATZ = "Installation fertig, Stelle einrichten. Befehl: wb stelle einrichten"
# Unter Linux gibt es `wb stelle einrichten` nicht; der Admin stößt die Einrichtung der Person erneut an (Entscheid des Orchestrators, 21.12.2026).
STELLE_SATZ_LINUX = "Installation fertig, Stelle einrichten. Befehl: sudo dpkg-reconfigure werkbank"


def _windows_dienste(lage, befunde):
    h = lage["halter"]
    # `noch_nicht_anwendbar` (Startform vor dem ersten Projekt, kein Laufordner der Person) ist kein Befund, sondern ein Hinweis mit
    # rc 20 (Entscheid des Orchestrators, 18.12.2026); mit einem Laufordner ist die Startform `unkonfiguriert`, ein Befund.
    if h not in ("ok", "noch_nicht_anwendbar"):
        befunde.append({
            "unkonfiguriert": "pruef.halter_unkonfiguriert: Der Dienst wb-halter laeuft mit der Startkonfiguration und bedient niemanden.",
            "fehlt": "pruef.halter_fehlt: Der Dienst wb-halter ist nicht eingetragen.",
            "konto": "pruef.halter_konto: Der Dienst wb-halter laeuft nicht unter dem Konto NT SERVICE\\wb-halter.",
            "gestoppt": "pruef.halter_gestoppt: Der Dienst wb-halter ist nicht gestartet.",
            "nicht_pruefbar": "pruef.halter_nicht_pruefbar: Der Dienst wb-halter war nicht pruefbar.",
        }[h])

    w = lage["wfp"]
    # `noch_nicht_anwendbar` (vor dem ersten Projekt) ist kein Befund, sondern ein Hinweis mit rc 20 (Entscheid des Orchestrators, 18.12.2026).
    if w not in ("ok", "noch_nicht_anwendbar"):
        befunde.append({
            "dienst_fehlt": "pruef.wfp_dienst_fehlt: Der Filterdienst wb-plattform laeuft nicht.",
            "filter_fehlt": "pruef.wfp_filter_fehlt: Die Filtergruppe der Werkbank fehlt in der Filterplattform.",
            "sperre_fehlt": "pruef.wfp_sperre_fehlt: Fuer einen Agentencontainer fehlt die Sperre fuer 127.0.0.0/8 und ::1.",
            "nicht_pruefbar": "pruef.wfp_nicht_pruefbar: Die Filter der Werkbank waren nicht pruefbar.",
        }[w])


# Windows: sechs Prüfungen seit der Prüfung `laufzeit` (Entscheid des Orchestrators, 03.12.2026; alt: 5).
ANZAHL = {"windows": 6, "linux": 8, "macos": 6}
# Die Prüfung `laufzeit` unter Windows (Ladeprüfung der C-Laufzeit, Vertrag windows-einschluss): steht nach `paketstand`.
LAUFZEIT_SATZ = {
    "fremd": "pruef.laufzeit_fremd: Die C-Laufzeit wird nicht aus dem Systemverzeichnis geladen.",
    "fehlt": "pruef.laufzeit_fehlt: Die C-Laufzeit ist nicht geladen.",
    "nicht_pruefbar": "pruef.laufzeit_nicht_pruefbar: Die Ladepruefung der C-Laufzeit war nicht pruefbar.",
}
LAUNCHD_SATZ = {
    "fehlt": "pruef.launchd_fehlt: Der Dienst werkbank.halter ist nicht eingetragen.",
    "gestoppt": "pruef.launchd_gestoppt: Der Dienst werkbank.halter laeuft nicht.",
    "konto": "pruef.launchd_konto: Der Dienst werkbank.halter laeuft nicht unter seinem eigenen Konto.",
    "nicht_pruefbar": "pruef.launchd_nicht_pruefbar: Der Dienst werkbank.halter war nicht pruefbar.",
}
SCHLUESSELBUND_SATZ = {
    "fehlt": "pruef.schluesselbund_fehlt: Der Schluesselbund-Eintrag des Modellwegs fehlt.",
    "nicht_pruefbar": "pruef.schluesselbund_nicht_pruefbar: Der Schluesselbund-Eintrag war nicht pruefbar.",
}
EINSCHLUSS_SATZ = {
    "fehlt": "pruef.einschluss_fehlt: Der Einschluss ist nicht verfuegbar.",
    "probelauf": "pruef.einschluss_probelauf: Der Probelauf des Einschlusses scheitert.",
    "nicht_pruefbar": "pruef.einschluss_nicht_pruefbar: Der Einschluss war nicht pruefbar.",
}
DIENSTE_LINUX = ("werkbank-kern.service", "werkbank-bruecke.service", "wb-halter.service")  # the holder since the Nachtrag Halter, last
DIENST_SATZ = {
    "fehlt": "pruef.dienst_fehlt: Der Dienst {n} ist nicht eingetragen.",
    "inaktiv": "pruef.dienst_inaktiv: Der Dienst {n} ist nicht aktiv.",
    "fehlgeschlagen": "pruef.dienst_fehlgeschlagen: Der Dienst {n} ist fehlgeschlagen.",
        "nicht_pruefbar": "pruef.dienst_nicht_pruefbar: Der Dienst {n} war nicht pruefbar.",
}
APPARMOR_SATZ = {
    "bwrap_fehlt": "pruef.apparmor_bwrap_fehlt: Das Programm /usr/bin/bwrap fehlt.",
    "datei_fehlt": "pruef.apparmor_datei_fehlt: Die Datei des AppArmor-Profils fehlt.",
    "nicht_geladen": "pruef.apparmor_nicht_geladen: Das AppArmor-Profil ist nicht geladen.",
    "abweichend": "pruef.apparmor_abweichend: Das AppArmor-Profil weicht vom Paket ab.",
    "fremd": "pruef.apparmor_fremd: Ein anderes AppArmor-Profil gilt fuer /usr/bin/bwrap.",
    "probelauf": "pruef.apparmor_probelauf: Der Probelauf des Einschlusses scheitert.",
    "unconfined": "pruef.apparmor_unconfined: Ein Profil der Werkbank ist ohne Einschraenkung geladen.",
    "system_bwrap_frei": "pruef.apparmor_system_bwrap_frei: Das System-bwrap ist fuer jeden Nutzer freigegeben.",
    "kopie_abweichend": "pruef.apparmor_kopie_abweichend: Die bwrap-Kopie des Produkts weicht vom System-bwrap ab.",
    "nicht_pruefbar": "pruef.apparmor_nicht_pruefbar: Das AppArmor-Profil war nicht pruefbar.",
}
ORDNER_SATZ = {
    "fehlt": "pruef.nutzerordner_fehlt: Der Ordner des Nutzers unter /var/lib/werkbank fehlt.",
    "rechte": "pruef.nutzerordner_rechte: Der Ordner des Nutzers hat falsche Rechte oder einen falschen Eigentuemer.",
    "nicht_pruefbar": "pruef.nutzerordner_nicht_pruefbar: Der Ordner des Nutzers war nicht pruefbar.",
}
HINWEIS_SYSTEM_BWRAP_UBUNTU = ("pruef.hinweis_system_bwrap_ubuntu: Das System-bwrap ist durch das Ubuntu-Profil frei; "
                              "die Firma kann dieses Profil entfernen.")
HINWEIS_UBUNTU_PROFIL = {
    "geladen": "pruef.hinweis_ubuntu_profil_geladen: Das Ubuntu-Profil bwrap-userns-restrict ist geladen.",
    "entladen": "pruef.hinweis_ubuntu_profil_entladen: Das Ubuntu-Profil bwrap-userns-restrict ist nicht geladen.",
}
# The state of the approval of the local CA (`ca_zulassung` of /etc/werkbank/lauf.json), a note and no finding: `offen` and `abgelehnt` close the cloud route and are
# no error of the installation (rc stays 0). The field `ca_zulassung` of the `lage` is optional: absent, there is no line (the package wrote no file for it).
# `unbekannt`: the file is there but unreadable or without one of the three values.
HINWEIS_CA = {
    "zugelassen": "pruef.hinweis_ca_zugelassen: Die Zulassung der lokalen CA ist erteilt; die Cloud-Route ist nicht gesperrt.",
    "offen": "pruef.hinweis_ca_offen: Die Zulassung der lokalen CA ist offen; die Cloud-Route ist gesperrt. Das ist kein Fehler der Installation.",
    "abgelehnt": "pruef.hinweis_ca_abgelehnt: Die Zulassung der lokalen CA ist abgelehnt; die Cloud-Route ist gesperrt.",
    "unbekannt": "pruef.hinweis_ca_unbekannt: Die Zulassung der lokalen CA war nicht lesbar; die Cloud-Route ist gesperrt.",
    # `doppelt`: the key `ca_zulassung` stands more than once in lauf.json; the package reads that as `offen` (like `postinst`, `config` and the command).
    "doppelt": "pruef.hinweis_ca_doppelt: lauf.json nennt ca_zulassung mehr als einmal; das gilt als offen, die Cloud-Route ist gesperrt.",
}
# The program folders of lauf.json: a folder that the enclosure refuses (secret segment, login store) is a finding. The field `programmordner` of the `lage` is optional (absent: `ok`).
# A harness that postinst did not enter (`programmordner_abgelehnt` of the `lage`: a list of {harness, ordner}, from the state file of the package): one finding each, in the
# order copilot, pi; the folder stands last. The harness has no note "not entered" besides.
ABGELEHNT_SATZ = ("pruef.programmordner_verboten: Harness {n} nicht eingetragen. "
                  "Abhilfe: Harness unter einem anderen Praefix installieren, dann dpkg-reconfigure werkbank. Ordner: {o}")
PROGRAMMORDNER_SATZ = ("pruef.programmordner_verboten: Ein Programmordner in lauf.json beruehrt den Anmeldespeicher oder ein Geheimnis; "
                       "der Einschluss lehnt jede Sitzung ab (5 verboten).")
# A harness that lauf.json does not list: a note and no finding (a machine may have only one). `{n}` is `copilot` or `pi`; `~` stands for the home of the user.
HARNESS_HINWEIS = {
    "nicht_gefunden": "pruef.hinweis_harness_nicht_gefunden: {n} nicht gefunden in ~/.nvm/versions/node/v*/bin, ~/.local/bin, ~/.npm-global/bin, ~/.volta/bin, /usr/local/bin, /usr/bin; andere Orte werden nicht gesucht.",
    "ausserhalb": "pruef.hinweis_harness_ausserhalb: {n} liegt an einem gesuchten Ort, der echte Pfad aber nicht unter /usr, /opt, ~/.nvm, ~/.local, ~/.npm-global oder ~/.volta; er wird nicht genommen.",
    "nicht_eingetragen": "pruef.hinweis_harness_nicht_eingetragen: {n} liegt an einem gesuchten Ort, steht aber nicht in lauf.json; sudo dpkg-reconfigure werkbank.",
}
COPILOT_SATZ = {
    "ablage": "pruef.copilot_ablage: Die Ablage des Halters hat falsche Rechte, einen falschen Eigentuemer oder einen Verweis.",
    "fehlt": "pruef.copilot_fehlt: Die Anmeldedatei der Copilot CLI fehlt.",
    "art": "pruef.copilot_art: Die Anmeldedatei der Copilot CLI ist keine gewoehnliche Datei.",
    "eigentuemer": "pruef.copilot_eigentuemer: Die Anmeldedatei der Copilot CLI gehoert nicht dem Nutzer.",
    "modus": "pruef.copilot_modus: Die Anmeldedatei der Copilot CLI hat nicht den Modus 0600.",
    "leer": "pruef.copilot_leer: Die Anmeldedatei der Copilot CLI ist leer.",
    "form": "pruef.copilot_form: Die Anmeldedatei der Copilot CLI hat falsche Form.",
    "nicht_pruefbar": "pruef.copilot_nicht_pruefbar: Die Anmeldedatei der Copilot CLI war nicht pruefbar.",
}
# Nachtrag Halter: the file of the former target /var/lib/werkbank/<nutzer>/copilot.schluessel is still there (field `copilot_alt` of the `lage`).
COPILOT_ALTER_ORT = "pruef.copilot_alter_ort: Am frueheren Ort liegt noch eine Anmeldedatei der Copilot CLI; sie wird nicht mehr gelesen und muss weg."
# Nachtrag 1 zum Entscheid des Orchestrators, 28.11.2026: je Ebene über geheim, die für eine Gruppe schreibbar ist, die nicht die private Gruppe
# ist (Feld `copilot_gruppe` der `lage`), ein Hinweis mit der Abhilfe; der Pfad steht wie in `chmod_g_w` der Crates.
HINWEIS_COPILOT_GRUPPE = "pruef.hinweis_copilot_gruppe: Die Gruppe ist nicht als private Gruppe pruefbar. Abhilfe:"


def chmod_g_w(pfade):
    """Spiegel von `chmod_g_w` (Halter, anmelden, werkbank-pruefen): ein Pfad mit einem anderen Byte als Buchstabe, Ziffer oder
    `/._-` (oder leer) steht in einfachen Anführungszeichen."""
    teile = ["chmod g-w"]
    for p in pfade:
        sicher = p != "" and all(c.isascii() and (c.isalnum() or c in "/._-") for c in p)
        teile.append(p if sicher else "'" + p.replace("'", "'\\''") + "'")
    return " ".join(teile)


# Nachtrag Rolle aus der Gruppe (25.11.2026): die Rollengruppe wb-bruecke und das setgid-Rollenprogramm, Teil der Prüfung `dienste`. Beide
# Lagefelder sind optional (fehlt eines, gilt `ok`); ihre Zeilen stehen nach den Zeilen der Einheiten, die Gruppe zuerst.
ROLLENGRUPPE_SATZ = {
    "fehlt": "pruef.rollengruppe_fehlt: Die Rollengruppe wb-bruecke fehlt; der Modellweg bekommt beim Halter keine Rolle.",
    "mitglied": "pruef.rollengruppe_mitglied: Die Rollengruppe wb-bruecke hat ein Mitglied, ein Passwort oder eine falsche Form; "
                "ein Prozess eines Kontos koennte die Rolle bruecke annehmen.",
    "nicht_pruefbar": "pruef.rollengruppe_nicht_pruefbar: Die Rollengruppe wb-bruecke war nicht pruefbar.",
}
ROLLENPROGRAMM_SATZ = {
    "fehlt": "pruef.rollenprogramm_fehlt: Das Rollenprogramm /usr/lib/werkbank/werkbank-modellweg fehlt.",
    "modus": "pruef.rollenprogramm_modus: Das Rollenprogramm /usr/lib/werkbank/werkbank-modellweg hat nicht root:wb-bruecke mit Modus 2755.",
    "nicht_pruefbar": "pruef.rollenprogramm_nicht_pruefbar: Das Rollenprogramm war nicht pruefbar.",
}
# Entscheid des Orchestrators, 28.11.2026: die Kette des Halters nach dem Journal des jüngsten Aufrufs (InvocationID) von wb-halter.service.
# Lagefeld optional (fehlt es, gilt `ok`); die Zeile steht nach der des Rollenprogramms, noch in der Prüfung `dienste`.
HALTER_KETTE_SATZ = {
    "rechte": "pruef.halter_kette_rechte: Der Halter startete nicht, weil er seine Kette nicht schreiben kann (halter.kette_rechte); "
              "Ordner halter/protokoll pruefen.",
    "fehler": "pruef.halter_kette_fehler: Der Halter konnte Zeilen seiner Kette nicht schreiben (halter.kette_fehler im Journal); "
              "Ablehnungen fehlen in der Kette.",
    "nicht_pruefbar": "pruef.halter_kette_nicht_pruefbar: Das Journal des Halters war nicht pruefbar.",
}
# Entscheid des Orchestrators, 28.11.2026: „Neustart nötig“, nach der Kette des Halters, Teil der Prüfung `dienste`.
NEUSTART_SATZ = {
    "noetig": "pruef.neustart_noetig: Ein Dienst der Werkbank laeuft noch mit dem Programm von vor dem Upgrade; Neustart noetig.",
    "nicht_pruefbar": "pruef.neustart_nicht_pruefbar: Ob ein Dienst der Werkbank neu starten muss, war nicht pruefbar.",
}
SCHLUESSEL_SATZ = {
    "fehlt": "pruef.schluessel_fehlt: Die Schluesseldatei fehlt.",
    "art": "pruef.schluessel_art: Die Schluesseldatei ist keine gewoehnliche Datei.",
    "eigentuemer": "pruef.schluessel_eigentuemer: Die Schluesseldatei gehoert nicht dem Nutzer.",
    "modus": "pruef.schluessel_modus: Die Schluesseldatei hat nicht den Modus 0600.",
    "leer": "pruef.schluessel_leer: Die Schluesseldatei ist leer.",
    "nicht_pruefbar": "pruef.schluessel_nicht_pruefbar: Die Schluesseldatei war nicht pruefbar.",
}


# Windows: was die Pruefung `wfp` nicht sieht; Hinweis, kein Befund (Entscheid des Orchestrators, 16.12.2026).
WFP_GRENZE = "pruef.wfp_grenze: Ein einzelnes Projekt ohne jede Sperre erkennt diese Pruefung nicht."
# Windows: `wfp` vor dem ersten Projekt; Hinweis, kein Befund, ohne Befund rc 20, nie 0 (Entscheid des Orchestrators, 18.12.2026).
WFP_NOCH_NICHT_ANWENDBAR = "pruef.wfp_noch_nicht_anwendbar: Noch kein Agentencontainer; die Sperren prueft diese Pruefung ab dem ersten Projekt."
# Windows: `halter` (Startform), `einstellungen` und `vault` vor dem ersten Projekt (kein Laufordner der Person); Hinweise wie `wfp`.
HALTER_NOCH_NICHT_ANWENDBAR = "pruef.halter_noch_nicht_anwendbar: Noch kein Projekt; der Dienst wb-halter laeuft mit der Startkonfiguration."
EINST_NOCH_NICHT_ANWENDBAR = "pruef.einstellungen_noch_nicht_anwendbar: Noch kein Projekt; die Einstellungsdatei prueft diese Pruefung ab dem ersten Projekt."
VAULT_NOCH_NICHT_ANWENDBAR = "pruef.vault_noch_nicht_anwendbar: Noch kein Projekt; den Vault-Ordner prueft diese Pruefung ab dem ersten Projekt."
HINWEIS_SUDO = "pruef.hinweis_sudo: Ohne root waren nicht alle Pruefungen moeglich; fuer diese Pruefungen mit sudo aufrufen."


def _nicht_pruefbar(lage):
    """Ubuntu: meldet irgendeine der acht Prüfungen `nicht_pruefbar`?"""
    zustaende = [d["zustand"] for d in lage["dienste"]] + [lage.get("rollengruppe", "ok"), lage.get("rollenprogramm", "ok"), lage.get("halter_kette", "ok"), lage.get("neustart", "ok"), lage["apparmor"], lage["einstellungen"]["zustand"], lage["nutzerordner"],
                                                           lage["schluessel"], lage["copilot"], lage["vault"], lage["paketstand"]["manifest"]]
    return "nicht_pruefbar" in zustaende


def pruefbefehl(aufruf, lage):
    """Gibt (rc, strom, zeilen) zurück. `aufruf` ist die Liste der Argumente nach `wb pruefen`."""
    plattform = lage.get("plattform", "windows")
    if aufruf == ["--vor-entfernen"] and plattform == "linux":
        # Nur `prerm` ruft so auf. Der Befehl gibt eine Information und scheitert nie (rc 0), damit das Entfernen nicht scheitert.
        zeilen = []
        for z, tabelle, rest in ((lage["schluessel"], SCHLUESSEL_SATZ, RESTZEILE), (lage["copilot"], COPILOT_SATZ, COPILOT_RESTZEILE)):
            if z == "nicht_pruefbar":
                zeilen.append(tabelle["nicht_pruefbar"])
            elif z != "fehlt":
                zeilen.append(rest)
        return 0, "stdout", zeilen
    if aufruf:
        return 64, "stderr", ["pruef.aufruf: Der Pruefbefehl kennt dieses Argument nicht."]
    linux = plattform == "linux"
    befunde = []

    if plattform == "windows":
        _windows_dienste(lage, befunde)
    elif plattform == "macos":
        for schluessel, tabelle in (("launchd", LAUNCHD_SATZ), ("schluesselbund", SCHLUESSELBUND_SATZ), ("einschluss", EINSCHLUSS_SATZ)):
            if lage[schluessel] != "ok":
                befunde.append(tabelle[lage[schluessel]])
    else:
        dienste = {d["name"]: d["zustand"] for d in lage["dienste"]}
        for n in DIENSTE_LINUX:
            z = dienste.get(n, "ok")
            if z == "ok":
                continue
            befunde.append(DIENST_SATZ[z].format(n=n))
        for feld, tabelle in (("rollengruppe", ROLLENGRUPPE_SATZ), ("rollenprogramm", ROLLENPROGRAMM_SATZ), ("halter_kette", HALTER_KETTE_SATZ), ("neustart", NEUSTART_SATZ)):
            if lage.get(feld, "ok") != "ok":
                befunde.append(tabelle[lage[feld]])
        if lage["apparmor"] != "ok":
            befunde.append(APPARMOR_SATZ[lage["apparmor"]])

    e = lage["einstellungen"]
    # `noch_nicht_anwendbar` (kein Laufordner der Person, vor dem ersten Projekt): Hinweis, kein Befund (Entscheid des Orchestrators, 18.12.2026).
    if e["zustand"] == "fehlt":
        befunde.append("pruef.einstellungen_fehlt: Die Einstellungsdatei fehlt oder ist nicht lesbar.")
    elif e["zustand"] == "ungueltig":
        befunde.append(f"pruef.einstellungen_ungueltig: Die Einstellungsdatei ist ungueltig ({e['code']}).")
    elif e["zustand"] == "nicht_pruefbar":
        befunde.append("pruef.einstellungen_nicht_pruefbar: Die Einstellungsdatei war nicht pruefbar.")

    if linux and lage["nutzerordner"] != "ok":
        befunde.append(ORDNER_SATZ[lage["nutzerordner"]])
    if linux and lage.get("programmordner", "ok") == "verboten":
        befunde.append(PROGRAMMORDNER_SATZ)
    if linux:
        for a in sorted(lage.get("programmordner_abgelehnt", []), key=lambda e: LAUF_HARNESS.index(e["harness"])):
            befunde.append(ABGELEHNT_SATZ.format(n=a["harness"], o=a["ordner"]))
    if linux and lage["schluessel"] != "ok":
        befunde.append(SCHLUESSEL_SATZ[lage["schluessel"]])
    if linux and lage["copilot"] != "ok":
        befunde.append(COPILOT_SATZ[lage["copilot"]])
    if linux and lage.get("copilot_alt", False):
        befunde.append(COPILOT_ALTER_ORT)

    v = lage["vault"]
    # `noch_nicht_anwendbar`: wie bei `einstellungen`.
    if v not in ("ok", "noch_nicht_anwendbar"):
        befunde.append({
            "fehlt": "pruef.vault_fehlt: Der Vault-Ordner fehlt.",
            "kein_ordner": "pruef.vault_kein_ordner: Der Vault-Pfad ist kein Ordner.",
            "rechte": "pruef.vault_rechte: Der Vault-Ordner hat falsche Rechte.",
            "nicht_pruefbar": "pruef.vault_nicht_pruefbar: Der Vault-Ordner war nicht pruefbar.",
        }[v])

    p = lage["paketstand"]
    if p["manifest"] != "ok":
        befunde.append({
            "fehlt": "pruef.paketstand_manifest_fehlt: Das Manifest des Pakets fehlt.",
            "ungueltig": "pruef.paketstand_manifest_ungueltig: Das Manifest des Pakets ist ungueltig.",
            "nicht_pruefbar": "pruef.paketstand_nicht_pruefbar: Der Paketstand war nicht pruefbar.",
        }[p["manifest"]])
    else:
        if p["bau"] == "test":
            befunde.append("pruef.paketstand_testbau: Das Paket ist ein Testbau.")
        if p["version"] == "abweichend":
            befunde.append("pruef.paketstand_version: Die installierte Version weicht vom Manifest ab.")
        dateien = sorted(p["dateien"], key=lambda d: (d["pfad"].encode("ascii"), ART_REIHE[d["art"]]))
        for d in dateien[:MAX_DATEIZEILEN]:
            befunde.append({
                "fehlt": f"pruef.paketstand_datei_fehlt: Die Datei {d['pfad']} fehlt.",
                "abweichend": f"pruef.paketstand_datei_abweichend: Die Datei {d['pfad']} weicht vom Manifest ab.",
                "fremd": f"pruef.paketstand_datei_fremd: Die Datei {d['pfad']} steht nicht im Manifest.",
            }[d["art"]])
        if len(dateien) > MAX_DATEIZEILEN:
            befunde.append(f"pruef.paketstand_weitere: {len(dateien) - MAX_DATEIZEILEN} weitere Dateien weichen ab.")

    if plattform == "windows" and lage["laufzeit"] != "ok":
        befunde.append(LAUFZEIT_SATZ[lage["laufzeit"]])

    # Der Hinweis ist kein Befund: er färbt nichts rot und zählt nicht in `pruef.rot`.
    hinweis = []
    if linux:
        for pfad in lage.get("copilot_gruppe", []):
            hinweis.append(HINWEIS_COPILOT_GRUPPE + " " + chmod_g_w([pfad]))
    if linux and lage.get("ubuntu_profil") in HINWEIS_UBUNTU_PROFIL:
        hinweis.append(HINWEIS_UBUNTU_PROFIL[lage["ubuntu_profil"]])
    if linux and lage.get("system_bwrap", "gesperrt") == "ubuntu":
        hinweis.append(HINWEIS_SYSTEM_BWRAP_UBUNTU)
    if linux and lage.get("ca_zulassung") in HINWEIS_CA:
        hinweis.append(HINWEIS_CA[lage["ca_zulassung"]])
    if linux:
        for n in ("copilot", "pi"):
            if n in lage.get("harness", {}) and n not in [a["harness"] for a in lage.get("programmordner_abgelehnt", [])]:
                hinweis.append(HARNESS_HINWEIS[lage["harness"][n]].format(n=n))
    if linux and lage.get("ohne_root") and _nicht_pruefbar(lage):
        hinweis.append(HINWEIS_SUDO)
    if plattform == "windows" and lage["wfp"] == "ok":
        hinweis.append(WFP_GRENZE)
    # Reihenfolge der Hinweise: die der Prüfungen `halter`, `wfp`, `einstellungen`, `vault` (nach den Befunden).
    noch_nicht = False
    if plattform == "windows":
        for zustand, satz in ((lage["halter"], HALTER_NOCH_NICHT_ANWENDBAR), (lage["wfp"], WFP_NOCH_NICHT_ANWENDBAR),
                              (lage["einstellungen"]["zustand"], EINST_NOCH_NICHT_ANWENDBAR), (lage["vault"], VAULT_NOCH_NICHT_ANWENDBAR)):
            if zustand == "noch_nicht_anwendbar":
                noch_nicht = True
                hinweis.append(satz)
    if befunde:
        return 1, "stdout", befunde + hinweis + [f"pruef.rot: {len(befunde)} Befunde."]
    if lage["stelle"] == "fehlt" and lage["konten"] >= 2:
        satz = STELLE_SATZ_LINUX if linux else STELLE_SATZ
        return 20, "stdout", hinweis + ["pruef.stelle_einrichten: " + satz]
    if noch_nicht:
        return 20, "stdout", hinweis
    return 0, "stdout", hinweis + [f"pruef.ok: Alle {ANZAHL[plattform]} Pruefungen bestanden."]


# ---------------------------------------------------------------------------------------------------- Bauwerkzeuge

BAUWERKZEUG_NAME = re.compile(r"^[a-z0-9][a-z0-9.+-]{0,63}$")
BAUWERKZEUG_FASSUNG = re.compile(r"^[0-9A-Za-z.+~:-]{1,64}$")
BAUWERKZEUG_LIZENZ = re.compile(r"^[A-Za-z0-9.+() -]{1,128}$")
BAUWERKZEUG_SUMME = re.compile(r"^sha256:[0-9a-f]{64}$")
# Windows: WiX, dazu der Kreuzbau für x86_64-pc-windows-msvc (Entscheid des Orchestrators, 01.12.2026): cargo-xwin, xwin, die C-Laufzeit
# (msvc-crt), das Windows SDK (windows-sdk) und clang (C-Code von Bibliotheken). alt: nur ("wix",).
BAUWERKZEUG_PFLICHT = {"windows-x64": ("wix", "cargo-xwin", "xwin", "msvc-crt", "windows-sdk", "clang"),"ubuntu-26.04-x64": ("dpkg-dev", "build-essential"), "macos-arm64": ()}


def bauwerkzeuge_code(fall):
    """Fall der Form `bauwerkzeuge`: Text der Liste und `plattform`."""
    text = fall["text"]
    if not text.endswith("\n") or "\r" in text or any(ord(c) > 0x7E or (ord(c) < 0x20 and c not in "\n\t") for c in text):
        return "bauwerkzeuge_form"
    zeilen = [z.split("\t") for z in text[:-1].split("\n")]
    for f in zeilen:
        if len(f) != 5 or not BAUWERKZEUG_NAME.match(f[0]) or not BAUWERKZEUG_FASSUNG.match(f[1]) \
                or not BAUWERKZEUG_LIZENZ.match(f[2]) or not BAUWERKZEUG_SUMME.match(f[3]) or not f[4]:
            return "bauwerkzeuge_form"
    namen = [f[0] for f in zeilen]
    if len(set(namen)) != len(namen):
        return "bauwerkzeug_doppelt"
    if any(f[4] != "nein" for f in zeilen):
        return "bauwerkzeug_ausgeliefert"
    if any(n not in namen for n in BAUWERKZEUG_PFLICHT[fall["plattform"]]):
        return "bauwerkzeug_fehlt"
    return None


# ---------------------------------------------------------------------------------------------------- Schritt II: Systemnutzer (preinst)

SYS_UID_MIN, SYS_UID_MAX = 100, 999  # Bereich der Systemkonten nach adduser (FIRST_SYSTEM_UID, LAST_SYSTEM_UID); Annahme bis AL-15
SYSTEMNUTZER_HEIM = "/nonexistent"
SYSTEMNUTZER_SHELL = "/usr/sbin/nologin"
SYSTEMGRUPPEN = ("wb-halter",) + ROLLENGRUPPEN
PREINST_FREMD = 24


def _konto_gut(k):
    return (SYS_UID_MIN <= k["uid"] <= SYS_UID_MAX and k["gruppe"] == SYSTEMNUTZER and k["heim"] == SYSTEMNUTZER_HEIM
            and k["shell"] == SYSTEMNUTZER_SHELL)


def _gruppe_gut(g):
    return SYS_UID_MIN <= g["gid"] <= SYS_UID_MAX and g["mitglieder"] == []


def _systemnutzer_form(stand):
    if not isinstance(stand, dict) or set(stand) != {"konten", "gruppen"}:
        return False
    for k in stand["konten"]:
        if not isinstance(k, dict) or set(k) != {"name", "uid", "gruppe", "heim", "shell"} or not ist_ganz(k["uid"]):
            return False
    for g in stand["gruppen"]:
        if not isinstance(g, dict) or set(g) != {"name", "gid", "mitglieder"} or not ist_ganz(g["gid"]) \
                or not isinstance(g["mitglieder"], list):
            return False
    namen_k = [k["name"] for k in stand["konten"]]
    namen_g = [g["name"] for g in stand["gruppen"]]
    return len(set(namen_k)) == len(namen_k) and len(set(namen_g)) == len(namen_g)


def _hauptgruppe_fremd(stand):
    """Wahr, wenn ein Konto eine der vier Gruppen als Hauptgruppe trägt, außer `wb-halter` mit der Gruppe `wb-halter`."""
    return any(k["gruppe"] in SYSTEMGRUPPEN and not (k["name"] == SYSTEMNUTZER and k["gruppe"] == SYSTEMNUTZER) for k in stand["konten"])


def systemnutzer_code(fall):
    """Fall der Form `systemnutzer`: Konten und Gruppen vor und nach `preinst install|upgrade` und dessen Rückgabe."""
    vorher, nachher = fall["vorher"], fall["nachher"]
    if not _systemnutzer_form(vorher) or not _systemnutzer_form(nachher) or not ist_ganz(fall["preinst_rc"]):
        return "systemnutzer_form"
    vk = {k["name"]: k for k in vorher["konten"]}
    vg = {g["name"]: g for g in vorher["gruppen"]}
    nk = {k["name"]: k for k in nachher["konten"]}
    ng = {g["name"]: g for g in nachher["gruppen"]}
    # Ein Konto mit einer der vier Gruppen als Hauptgruppe hielte sie in jedem Prozess (wie ein Mitglied); erlaubt ist nur `wb-halter` mit der
    # Gruppe `wb-halter`. Ein Konto `wb-halter` ohne seine Gruppe ist ebenso eine fremde Form.
    fremd = (SYSTEMNUTZER in vk and not _konto_gut(vk[SYSTEMNUTZER])) or any(n in vg and not _gruppe_gut(vg[n]) for n in SYSTEMGRUPPEN) \
        or _hauptgruppe_fremd(vorher) or (SYSTEMNUTZER in vk and SYSTEMNUTZER not in vg)
    if fremd:
        # fail closed: ein fremdes Konto oder eine fremde Gruppe dieses Namens wird nie übernommen und nie geändert
        return None if (fall["preinst_rc"] == PREINST_FREMD and nachher == vorher) else "konto_fremd"
    if fall["preinst_rc"] != 0 or SYSTEMNUTZER not in nk or any(n not in ng for n in SYSTEMGRUPPEN):
        return "konto_fehlt"
    if not _konto_gut(nk[SYSTEMNUTZER]) or any(not SYS_UID_MIN <= ng[n]["gid"] <= SYS_UID_MAX for n in SYSTEMGRUPPEN):
        return "konto_form"
    if any(ng[n]["mitglieder"] for n in SYSTEMGRUPPEN) or _hauptgruppe_fremd(nachher):
        return "rollengruppe_mitglied"
    if any(nk.get(n) != k for n, k in vk.items()) or any(ng.get(n) != g for n, g in vg.items()):
        return "konto_verloren"
    return None


# ---------------------------------------------------------------------------------------------------- Schritt II: Umzug der Ablage (postinst, Update)

UMZUG_ZEILE = "werkbank: Umzug der Ablage gescheitert, Code 21"
UMZUG_FORM_SCHLUESSEL = {"name", "sha256", "modus", "eigentuemer"}


def _ablage_form(liste):
    if not isinstance(liste, list):
        return False
    for d in liste:
        if not isinstance(d, dict) or set(d) != UMZUG_FORM_SCHLUESSEL or not KENNUNG.match(d["name"]) or not SHA.match(d["sha256"]):
            return False
    namen = [d["name"] for d in liste]
    return len(set(namen)) == len(namen)


def umzug_code(fall):
    """Fall der Form `umzug`: die Ablage der Person (Schritt I) und die Ablage unter /var/lib/wb-halter vor und nach `postinst configure`
    beim Update auf Schritt II, dazu Journal und Rückgabe."""
    teile = ("quelle_vorher", "quelle_nachher", "ziel_vorher", "ziel_nachher")
    if any(not _ablage_form(fall[t]) for t in teile) or not ist_ganz(fall["postinst_rc"]) or not isinstance(fall["journal"], str):
        return "umzug_form"
    if fall["postinst_rc"] != 0:
        return "umzug_abbruch"  # Entscheidung 7: ein gescheiterter Umzug bricht die Installation nicht ab
    qv = {d["name"]: d for d in fall["quelle_vorher"]}
    zv = {d["name"]: d for d in fall["ziel_vorher"]}
    zn = {d["name"]: d for d in fall["ziel_nachher"]}
    sortiert = lambda l: sorted(l, key=lambda d: d["name"])  # noqa: E731
    unberuehrt = sortiert(fall["quelle_nachher"]) == sortiert(fall["quelle_vorher"]) and sortiert(fall["ziel_nachher"]) == sortiert(fall["ziel_vorher"])
    # Ein Name, der im Ziel schon mit anderem Inhalt liegt, ist ein Konflikt: dann bleibt alles, wie es war.
    konflikt = any(n in zv and zv[n]["sha256"] != d["sha256"] for n, d in qv.items())
    erwartet = dict(zv)
    for n, d in qv.items():
        erwartet[n] = {"name": n, "sha256": d["sha256"], "modus": "0600", "eigentuemer": SYSTEMNUTZER}
    fertig = not konflikt and zn == erwartet
    if konflikt and not unberuehrt:
        return "umzug_konflikt"
    for n, d in qv.items():
        z = zn.get(n)
        if z is not None and n not in zv and (z["sha256"] != d["sha256"] or z["modus"] != "0600" or z["eigentuemer"] != SYSTEMNUTZER):
            return "umzug_inhalt"
    if not fertig and not unberuehrt:
        return "umzug_halb"
    if fertig and fall["quelle_nachher"]:
        return "umzug_quelle_bleibt"
    gescheitert = unberuehrt and bool(qv) and not fertig
    if gescheitert and UMZUG_ZEILE not in fall["journal"]:
        return "umzug_code_fehlt"
    if not gescheitert and UMZUG_ZEILE in fall["journal"]:
        return "umzug_code_falsch"
    return None


# ---------------------------------------------------------------------------------------------------- Schritt II: Rollenprogramme (postinst, Schritt 1c)

ROLLENPROGRAMM_ZEILE = "werkbank: Rollenprogramm in fremder Form, setgid entfernt, Code 22"
ROLLENPROGRAMM_ARTEN = ("datei", "verweis", "fehlt")
ROLLENPROGRAMM_SCHLUESSEL = {"pfad", "art", "eigentuemer", "gruppe", "modus"}


def _rollenprogramm_form(liste):
    if not isinstance(liste, list):
        return False
    for e in liste:
        if not isinstance(e, dict) or set(e) != ROLLENPROGRAMM_SCHLUESSEL or e["art"] not in ROLLENPROGRAMM_ARTEN \
                or not all(isinstance(e[k], str) for k in ("pfad", "eigentuemer", "gruppe", "modus")):
            return False
        if e["art"] == "fehlt":
            if (e["eigentuemer"], e["gruppe"], e["modus"]) != ("", "", ""):
                return False
        elif not re.fullmatch(r"[0-7]{4}", e["modus"]) or not e["eigentuemer"] or not e["gruppe"]:
            return False
    pfade = [e["pfad"] for e in liste]
    return len(set(pfade)) == len(pfade) and set(pfade) == set(SETGID_LISTE)


def rollenprogramm_code(fall):
    """Fall der Form `rollenprogramm` (Schritt II, `postinst` Schritt 1c): je Pfad der setgid-Liste der Stand nach dem Entpacken (`vorher`) und
    nach `postinst configure` (`nachher`), dazu Journal und Rückgabe. In Form ist eine reguläre Datei `root:<Gruppe der Liste>` mit 2755. Jede
    andere Lage ist ein Fehler mit Code 22: eine Datei verliert setgid (Modus 0755, Eigentümer und Gruppe bleiben), ein Verweis oder eine
    fehlende Datei bleibt, wie sie ist. Eine Datei in Form bleibt unverändert."""
    if not _rollenprogramm_form(fall["vorher"]) or not _rollenprogramm_form(fall["nachher"]) or not ist_ganz(fall["postinst_rc"]) \
            or not isinstance(fall["journal"], str):
        return "rollenprogramm_form"
    if fall["postinst_rc"] != 0:
        return "rollenprogramm_abbruch"  # Entscheidung 7: die Prüfung bricht die Installation nicht ab
    nachher = {e["pfad"]: e for e in fall["nachher"]}
    fremd = False
    for e in fall["vorher"]:
        gut = e["art"] == "datei" and (e["eigentuemer"], e["gruppe"], e["modus"]) == ("root", SETGID_LISTE[e["pfad"]], "2755")
        erwartet = dict(e) if gut or e["art"] != "datei" else dict(e, modus="0755")
        fremd = fremd or not gut
        if nachher[e["pfad"]] != erwartet:
            return "rollenprogramm_stand"
    if fremd and ROLLENPROGRAMM_ZEILE not in fall["journal"].split("\n"):
        return "rollenprogramm_code_fehlt"
    if not fremd and ROLLENPROGRAMM_ZEILE in fall["journal"].split("\n"):
        return "rollenprogramm_code_falsch"
    return None


# ---------------------------------------------------------------------------------------------------- Nachtrag Rolle aus der Gruppe: halter.json

HALTER_ROLLEN = {"bruecke": "wb-bruecke", "hub": "wb-hub"}
HALTER_KENNUNG = KENNUNG
# Nachtrag Erststart (Entscheid der Leitung, 25.11.2026): Vorlage von Schritt 2c ist das Erststart-Profil, nie die Vorführdatei.
HALTER_VORLAGE = "/usr/share/werkbank/probelauf/erststart.json"
# Der Schalter `erststart_antwortform` (Halter-Vertrag 2.3a und 4) an den Modell-Hosts der Pläne individual und Business (Nachtrag
# Business), genau diese Regeln, soweit `pfade` sie deckt.
ANTWORTFORM_HOSTS = ("api.individual.githubcopilot.com", "api.business.githubcopilot.com")
ANTWORTFORM_REGELN = ("GET /models", "POST /chat/completions")
# Admin-Schalter `eingeschraenktes_token` einer Route (Vertrag 2, Nachtrag Business): true nennt am Ziel das Geheimnis mit dieser Endung,
# das eingeschränkte Token der Admins, statt `anmeldung.<route>`, des Tokens der Geräte-Anmeldung. Ein Wert, der kein Wahrheitswert ist,
# lässt die Ziele der Route weg (je eine Zählung): nie ein Rückfall auf das Token der Geräte-Anmeldung.
EINGESCHRAENKT_ENDUNG = ".eingeschraenkt"


def halter_geheimnis(route):
    """Der Name des Geheimnisses an den Zielen der Route, oder None, wenn der Schalter kein Wahrheitswert ist."""
    schalter = route.get("eingeschraenktes_token", False)
    if type(schalter) is not bool:
        return None
    return "anmeldung." + route["schluessel"] + (EINGESCHRAENKT_ENDUNG if schalter else "")


GATEWAY_GEHEIMNIS = "anmeldung.gateway"
GATEWAY_PFADE = ["GET /v1/models", "POST /v1/chat/completions"]
GATEWAY_ZIEL = re.compile(r"^https://([^:/]+):([1-9][0-9]{0,4})((?:/[A-Za-z0-9._~-]+)*)/v1$")


def halter_gateway(vorgabe, belegt):
    """Das Ziel des Gateways der Firma für `halter.json` (Nachtrag Gateway-Schlüssel im Halter, Entscheid des Orchestrators, 18.12.2026):
    aus dem `ziel` der Route `lokal` der Vorgabe (`vorgabe`, der gelesene Inhalt von `/etc/werkbank/vorgabe.json`, oder None) mit `https`.
    Gibt (name, ziel, weggelassen) zurück: ohne Vorgabe oder ohne `https`-Ziel (name None, 0); mit einem Host, der keine Kennung ist, mit
    einem Namen aus `belegt` (den schon ein Cloud-Ziel trägt), einem Port über 65535 oder einem Pfadteil `.` oder `..` ohne Ziel (None, 1)."""
    routen = vorgabe.get("routen") if isinstance(vorgabe, dict) else None
    lokal = [r for r in routen if isinstance(r, dict) and r.get("schluessel") == "lokal"] if isinstance(routen, list) else []
    text = lokal[0].get("ziel") if lokal else None
    treffer = GATEWAY_ZIEL.match(text) if isinstance(text, str) else None
    if not treffer:
        return None, None, 0
    host, port, praefix = treffer.group(1), int(treffer.group(2)), treffer.group(3)
    if not HALTER_KENNUNG.match(host) or host in belegt or port > 65535 or any(t in (".", "..") for t in praefix.split("/")):
        return None, None, 1
    return host, {"host": host, "port": port, "tls": True, "praefix": praefix, "kopf": "authorization", "vorsatz": "Bearer ",
                  "schluessel": GATEWAY_GEHEIMNIS, "pfade": list(GATEWAY_PFADE)}, 0


def halter_konfig(vorlage, uid, vorgabe=None):
    """Der Inhalt von /etc/werkbank/halter.json, den `postinst` Schritt 2c für die uid schreibt (Abschnitt „halter.json“): ein Ziel je Netzziel
    mit `schluessel: true` einer Route der Art `cloud`, Name = Host (nur in Kennungsform), Regeln nur GET und POST. Die Vorlage ist das
    Erststart-Profil (`HALTER_VORLAGE`); an jedem Modell-Host aus `ANTWORTFORM_HOSTS` trägt das Ziel den Schalter `erststart_antwortform` mit
    den Regeln aus `ANTWORTFORM_REGELN`, die `pfade` genau enthält (keine: kein Feld). Das Geheimnis des Ziels nennt `halter_geheimnis`.
    Gibt (wert, weggelassen) zurück; `weggelassen` zählt die Netzziele ohne Kennungsform, ohne Regel oder an einer Route mit einem
    Schalter, der kein Wahrheitswert ist (je eine Journalzeile). Mit `vorgabe` (Inhalt von `/etc/werkbank/vorgabe.json`) kommt das Ziel
    des Gateways der Firma dazu (`halter_gateway`); ohne sie, wie beim ersten Einrichten, nicht."""
    ziele, weg = {}, 0
    for route in vorlage.get("routen", []):
        if route.get("art") != "cloud":
            continue
        for nz in route.get("netzziele", []):
            if nz.get("schluessel") is not True:
                continue
            regeln = [f"{r['methode']} {r['pfad']}" for r in nz.get("pfade", []) if r.get("methode") in ("GET", "POST")]
            host = nz.get("host", "")
            geheimnis = halter_geheimnis(route)
            if not HALTER_KENNUNG.match(host) or not regeln or host in ziele or geheimnis is None:
                weg += 1
                continue
            ziele[host] = {"host": host, "port": nz["port"], "tls": True, "praefix": "", "kopf": "authorization", "vorsatz": "Bearer ",
                           "schluessel": geheimnis, "pfade": regeln}
            schalter = [r for r in ANTWORTFORM_REGELN if r in regeln] if host in ANTWORTFORM_HOSTS else []
            if schalter:
                ziele[host]["erststart_antwortform"] = schalter
    name, gateway, ausgelassen = halter_gateway(vorgabe, ziele)
    if gateway is not None:
        ziele[name] = gateway
    weg += ausgelassen
    wert = {"fassung": 1, "konten": {str(uid): {"person": None}}, "rollen": dict(HALTER_ROLLEN), "ziele": ziele, "server": {}, "kids": {}}
    return wert, weg


# ---------------------------------------------------------------------------------------------------- Teil A3: Schreibhelfer der Firmenvorgabe
# Konto `werkbank-vorgabe` (`preinst`), Einheiten, Erstausstattung mit dem ersten Admin (`postinst` Schritt 2e) und `purge` (`postrm`).
# Die Prüfpunkte V-1 bis V-17 der README prüft `rust/paket/test_bau.py` gegen diese Referenz.

VORGABE_KONTO = "werkbank-vorgabe"
VORGABE_ORDNER = "etc/werkbank/vorgabe"
VORGABE_NAME = "firmenvorgabe.json"
# Die Vorlage gibt genau die festen Paare des Erststart-Profils frei, kein Anbieter steht auf sofort (Entscheid des Orchestrators,
# 18.12.2026; README, Teil A3, „Ebene firma“). alt: {"admins": [], "leseklassen": []}.
VORGABE_VORLAGE = {"admins": [], "leseklassen": [], "werte": {"modellfreigabe": [{"anbieter": "wb-lokal", "freigegeben": True, "modell": "qwen3:8b"}]}}
# Anbieter einer Liste der Modellwahl je Art der Route (Vertrag modellwahl, Abschnitt 1): copilot für das Ziel des Halters, wb-lokal für
# den lokalen Server der Route.
ERSTSTART_ANBIETER = {"cloud": "copilot", "lokal": "wb-lokal"}


def erststart_feste_paare(profil):
    """Die festen Paare (Anbieter, Modell) des Erststart-Profils: je Route mit dem Feld modell der Anbieter ihrer Art und dieses Modell,
    sortiert und je einmal. Eine Route ohne modell (copilot seit dem Entscheid vom 29.11.2026) hat kein festes Paar."""
    return sorted({(ERSTSTART_ANBIETER[r["art"]], r["modell"]) for r in profil["routen"] if isinstance(r.get("modell"), str)})


def modellfreigabe_frei(eintraege, anbieter, modell):
    """Die Regel von regelebenen 15.25 für einen Wert einer Ebene: der Eintrag des Paars, sonst der Eintrag des Anbieters (sofort ist
    frei), sonst nicht frei (nach_freigabe)."""
    for e in eintraege:
        if e["anbieter"] == anbieter and e.get("modell") == modell and "freigegeben" in e:
            return e["freigegeben"]
    for e in eintraege:
        if e["anbieter"] == anbieter and "neue_modelle" in e:
            return e["neue_modelle"] == "sofort"
    return False
VORGABE_KONTOFORM = re.compile(r"^[a-z_][a-z0-9._-]{0,63}(@[a-z0-9.-]{1,190})?\Z")
VORGABE_ZEILE_25 = "werkbank: Konto werkbank-vorgabe besteht in fremder Form, Code 25"
VORGABE_ZEILE_26 = "werkbank: Ordner der Firmenvorgabe in fremder Form, Code 26"
VORGABE_ZEILE_27 = "werkbank: Konto werkbank-vorgabe bleibt, Code 27"
VORGABE_ZEILE_28 = "werkbank: Firmenvorgabe nicht angelegt, kein Konto aus sudo, Code 28, Ausweg: sudo dpkg-reconfigure werkbank oder Preseed-Zeile werkbank/admin"
# Entscheid des Orchestrators, 19.12.2026: die Antwort `werkbank/admin` ist kein Konto dieses Rechners (Form, nicht in passwd, root oder uid 0).
VORGABE_ZEILE_32 = "werkbank: Firmenvorgabe nicht angelegt, Antwort werkbank/admin ist kein Konto dieses Rechners, Code 32"
VORGABE_SOCKET = (
    "[Unit]", "Description=Werkbank: Schreibhelfer der Firmenvorgabe (Socket)", "", "[Socket]",
    "ListenStream=/run/werkbank-vorgabe/vorgabe.sock", "SocketUser=root", "SocketGroup=root", "SocketMode=0666", "DirectoryMode=0755",
    "Accept=no", "Backlog=8", "RemoveOnStop=yes", "", "[Install]", "WantedBy=sockets.target",
)
# Schlüssel der Dienst-Einheit mit genau diesem Wert (V-4); dazu kein `[Install]`, kein `SupplementaryGroups=`, kein `Environment*`.
VORGABE_DIENST_PFLICHT = {
    "ExecStart": "/usr/lib/werkbank/werkbank-vorgabe", "User": VORGABE_KONTO, "Group": VORGABE_KONTO, "UMask": "0077",
    "ReadWritePaths": "/etc/werkbank/vorgabe", "PrivateNetwork": "yes", "RestrictAddressFamilies": "AF_UNIX",
    "CapabilityBoundingSet": "", "AmbientCapabilities": "", "NoNewPrivileges": "yes", "ProtectSystem": "strict", "IPAddressDeny": "any",
}
VORGABE_DIENST_VERBOTEN = ("SupplementaryGroups", "Environment", "EnvironmentFile", "PassEnvironment", "ProtectProc", "BindPaths",
                           "BindReadOnlyPaths", "AmbientCapabilities=CAP")


def vorgabe_konto_code(passwd, group):
    """V-1 und V-2: `None` für ein Konto in der Form von Teil A3, `"fehlt"` ohne Konto und Gruppe, `"fremd"` (Code 25) für jede andere Lage.
    `passwd` und `group` sind die Texte der beiden Dateien."""
    p = [z for z in passwd.splitlines() if z.split(":")[0] == VORGABE_KONTO]
    g = [z for z in group.splitlines() if z.split(":")[0] == VORGABE_KONTO]
    if not p and not g:
        return "fehlt"
    if len(p) != 1 or len(g) != 1:
        return "fremd"
    pf, gf = p[0].split(":"), g[0].split(":")
    if len(pf) != 7 or len(gf) != 4:
        return "fremd"
    def zahl(t):
        return t.isdigit() and not t.startswith("0") and 100 <= int(t) <= 999
    if not (zahl(pf[2]) and zahl(gf[2]) and pf[3] == gf[2] and pf[5] == "/nonexistent" and pf[6] == "/usr/sbin/nologin" and gf[3] == ""):
        return "fremd"
    return None


def vorgabe_einheit_code(socket_text, dienst_text):
    """V-3 und V-4: `None`, wenn beide Einheiten die Form von Teil A3 haben; sonst der Name der ersten Abweichung."""
    if tuple(socket_text.splitlines()) != VORGABE_SOCKET:
        return "socket"
    zeilen = dienst_text.splitlines()
    if "[Install]" in zeilen:
        return "install"
    werte = {}
    for z in zeilen:
        if "=" in z and not z.startswith("#"):
            k, _, v = z.partition("=")
            if k in werte and k not in ("SystemCallFilter",):
                return "doppelt:" + k
            werte[k] = v
    for k, v in VORGABE_DIENST_PFLICHT.items():
        if werte.get(k) != v:
            return "pflicht:" + k
    for k in VORGABE_DIENST_VERBOTEN:
        if any(z.startswith(k) for z in zeilen):
            return "verboten:" + k
    return None


def vorgabe_inhalt(konto):
    """Die Bytes der Firmenvorgabe mit dem ersten Admin: JSON mit sortierten Schlüsseln, Einzug 1 und einem Zeilenende."""
    return (json.dumps(dict(VORGABE_VORLAGE, admins=[konto]), ensure_ascii=False, indent=1, sort_keys=True) + "\n").encode("utf-8")


def vorgabe_erstausstattung(fall):
    """`postinst` Schritt 2e (Teil A3, „Erstausstattung“ und „Erster Admin“). `fall` nennt:
    `ordner` (`None`: fehlt; sonst `{"art": "ordner"|"verweis", "eigner_helfer": bool, "modus": int}`), `eintrag` (`None` oder die Art des
    vorhandenen Eintrags unter dem Namen: `datei`, `verweis` usw.), `sudo_user`, `antwort` (die debconf-Antwort `werkbank/admin`, leer wenn keine;
    Entscheid des Orchestrators, 19.12.2026), `uid_von` (Name zu uid, wie `id -u`), `name_von` (uid zu
    Name, wie `getent passwd`), `vorlage` (der gelesene Inhalt) und `erscheint` (zwischen `lstat` und dem Verlinken erscheint eine Datei).
    Gibt `{"datei": <bytes oder "unveraendert" oder None>, "journal": [...]}` zurück; ein Konto steht nie im Journal."""
    o = fall.get("ordner")
    if o is not None and not (o["art"] == "ordner" and o["eigner_helfer"] and o["modus"] == 0o755):
        return {"datei": "unveraendert" if fall.get("eintrag") else None, "journal": [VORGABE_ZEILE_26]}
    if fall.get("eintrag") is not None:
        return {"datei": "unveraendert", "journal": []}
    konto = None
    su = fall.get("sudo_user") or ""
    antwort = fall.get("antwort") or ""
    if antwort:
        # die Antwort der IT geht vor `SUDO_USER`; eine unbrauchbare Antwort fällt nicht auf `SUDO_USER` zurück
        uid = fall.get("uid_von", {}).get(antwort)
        if not (isinstance(uid, int) and uid != 0 and antwort != "root" and VORGABE_KONTOFORM.match(antwort)):
            return {"datei": None, "journal": [VORGABE_ZEILE_32]}
        konto = antwort
    else:
        uid = fall.get("uid_von", {}).get(su) if su else None
        if isinstance(uid, int) and uid != 0:
            name = fall.get("name_von", {}).get(uid)
            if isinstance(name, str) and VORGABE_KONTOFORM.match(name):
                konto = name
    if konto is None:
        return {"datei": None, "journal": [VORGABE_ZEILE_28]}
    if fall.get("vorlage") != VORGABE_VORLAGE:
        return {"datei": None, "journal": [VORGABE_ZEILE_26]}
    if fall.get("erscheint"):
        return {"datei": "unveraendert", "journal": [VORGABE_ZEILE_26]}
    return {"datei": vorgabe_inhalt(konto), "journal": []}


def vorgabe_erstadmin(fall):
    """Form `erstadmin` (Entscheid des Orchestrators, 19.12.2026): der erste Admin der Firmenvorgabe aus `werkbank/admin` und `SUDO_USER`.
    `fall` nennt `antwort`, `sudo_user`, `eintrag` (`None` oder `datei`) und `konten` (Name zu uid; die Namen stehen in `passwd`).
    Gibt `{"admin": <Konto oder None>, "datei": "neu"|"unveraendert"|"keine", "journal": [...]}` zurück."""
    konten = fall.get("konten", {})
    r = vorgabe_erstausstattung({"ordner": None, "eintrag": fall.get("eintrag"), "sudo_user": fall.get("sudo_user"), "antwort": fall.get("antwort"),
                                 "uid_von": konten, "name_von": {u: n for n, u in konten.items()}, "vorlage": VORGABE_VORLAGE})
    if r["datei"] == "unveraendert":
        return {"admin": None, "datei": "unveraendert", "journal": r["journal"]}
    if r["datei"] is None:
        return {"admin": None, "datei": "keine", "journal": r["journal"]}
    return {"admin": json.loads(r["datei"])["admins"][0], "datei": "neu", "journal": r["journal"]}


def vorgabe_purge(fall):
    """`postrm purge` Teil A3, Schritt 3 und 4 (Weg a): `fall` mit `findmnt_fehler`, `punkte` (je `{"typ", "treffer": bool, "find_fehler": bool}`)
    und `prozesse` (bool). Gibt `{"konto_bleibt": bool, "journal": [...]}` zurück."""
    rest = bool(fall.get("findmnt_fehler")) or bool(fall.get("prozesse"))
    for p in fall.get("punkte", []):
        if p["typ"] in MOUNT_AUSGENOMMEN:
            continue
        if p["typ"] not in MOUNT_DURCHSUCHT or p.get("treffer") or p.get("find_fehler"):
            rest = True
    return {"konto_bleibt": rest, "journal": [VORGABE_ZEILE_27] if rest else []}


def vorgabe_block_code(text):
    """V-17: der Block `# --- firmenvorgabe begin/end` von `postinst`. `None`, wenn er kein `rename`/`os.replace`/`mv` nutzt, nicht ohne
    Schutz vor dem Überschreiben verlinkt (`os.link` mit `O_EXCL` der Temp-Datei), `firmenvorgabe.json` nie öffnet oder liest und das Konto nur
    aus `id -u` und `getent passwd` holt; sonst der Name des Verstoßes."""
    if re.search(r"\brename|os\.replace|\bmv\b|\bln\b", text):
        return "ueberschreiben"
    if "os.link(" not in text or "os.O_EXCL" not in text or "follow_symlinks=False" not in text:
        return "verlinken"
    if re.search(r"(open|cat|head|read|json\.load)\([^)]*firmenvorgabe\.json|(cat|head|grep|sed)\s+[^\n]*firmenvorgabe\.json", text):
        return "lesen"
    if re.search(r"open\(\s*name|os\.open\(\s*name", text):
        return "lesen"
    if 'id -u "$SUDO_USER"' not in text or 'getent passwd "$vg_kuid"' not in text or "$SUDO_USER" in text.replace('id -u "$SUDO_USER"', "").replace('"${SUDO_USER:-}"', ""):
        return "konto"
    # Entscheid des Orchestrators, 19.12.2026: die Antwort `werkbank/admin` kommt nur über `VG_ANTWORT` und wird gegen `passwd` geprüft
    if 'getent passwd "$vg_k"' not in text or "VG_ANTWORT" not in text:
        return "antwort"
    return None


# ---------------------------------------------------------------------------------------------------- Upgrade und laufende Dienste
# Entscheid des Betreibers, 28.11.2026 (README, „Upgrade und laufende Dienste“): `prerm` und `postinst` nehmen jeden Nutzer mit laufendem
# Nutzer-Manager aus `loginctl`; nach einem Upgrade nur `try-restart`; ein Fehlschlag wird genannt, `postinst` endet mit 0.
# Entscheid des Orchestrators, 28.11.2026: vor dem Neustart je Nutzer `daemon-reload` des Nutzer-Managers (Aufruf `<nutzer> daemon-reload`).
# Entscheid des Orchestrators, 28.11.2026: Einheiten im Zustand failed (Feld `gescheitert`) bekommen `reset-failed` und `start`.

EINHEITEN_START = ("werkbank-stelle.service", "werkbank-kern.service", "werkbank-bruecke.service", "wb-halter.service")
EINHEITEN_STOPP = ("wb-halter.service", "werkbank-bruecke.service", "werkbank-kern.service", "werkbank-stelle.service")
HALTER = "wb-halter.service"
ZAEHLUNG_LOESCHEN = "werkbank-kern.service werkbank-bruecke.service"
# The name of the person and of every user of the list: `^[a-z_][a-z0-9._-]{0,63}(@[a-z0-9.-]{1,190})?$` (Entscheid des Orchestrators, 18.12.2026; an account of a
# directory service is `vorname.nachname`, possibly with the domain). `\Z` instead of `$`: a line end is no part of the name.
NUTZERNAME = re.compile(r"^[a-z_][a-z0-9._-]{0,63}(@[a-z0-9.-]{1,190})?\Z")


def nutzer_liste(fall):
    """(gut, aus): die Namen der Nutzer mit laufendem Nutzer-Manager, die die Prüfung bestehen (je einmal, Reihenfolge von `loginctl`),
    und je ein Wort für einen, der sie nicht besteht (die uid, `-` bei einer uid, die keine Zahl ist). Die uid 0 zählt nie und wird nicht genannt."""
    gut, aus = [], []
    if fall.get("loginctl") is None:
        return gut, aus
    for uid, name in fall["loginctl"]:
        if not uid.isdigit() or not uid.isascii():
            aus.append("-")
            continue
        if uid not in fall.get("manager", []):
            continue
        if uid == "0":
            continue
        if not NUTZERNAME.match(name) or name == "root" or fall.get("passwd", {}).get(name) != int(uid):
            aus.append(uid)
            continue
        if name not in gut:
            gut.append(name)
    return gut, aus


HUB_STEHEN = "werkbank-mcp-hub@*.socket werkbank-mcp-hub@*.service"


def neustart_ablauf(fall):
    """Fall der Form `neustart`: die Aufrufe von `systemctl --user` (`<nutzer> <aktion> <einheiten>`), die Zeilen der Ausgabe und der Code."""
    skript, argumente, umgebung = fall["skript"], fall["argumente"], fall.get("umgebung", {})
    aufrufe, zeilen = [], []
    aktion = argumente[0] if argumente else ""
    reconfigure = umgebung.get("DEBCONF_RECONFIGURE") == "1"
    # Entscheid des Orchestrators, 18.12.2026: nur ein Konto mit Marke (`marken`: die uids der Marken unter /var/lib/werkbank/eingerichtet) wird angefasst;
    # `marke_neu`: die Marke der Person (`person`) wurde in diesem Lauf neu geschrieben
    marken = fall.get("marken", [])
    marke_neu = bool(fall.get("marke_neu"))
    person = fall.get("person")
    if skript == "prerm":
        if aktion in ("remove", "deconfigure"):
            gut, _ = nutzer_liste(fall)
            for n in gut:
                aufrufe += [f"{n} stop {e}" for e in EINHEITEN_STOPP]
                # Entscheid des Orchestrators, 21.12.2026: danach die Hub-Einheiten der Sitzungen (alt: nicht angehalten)
                aufrufe.append(f"{n} stop {HUB_STEHEN}")
        return {"aufrufe": aufrufe, "ausgabe": zeilen, "rc": 0}
    einrichtung = umgebung.get("WERKBANK_EINRICHTUNG") == "1" and bool(person)
    if aktion not in ("configure", "reconfigure") or (aktion == "reconfigure" and not (einrichtung or marke_neu)) or (reconfigure and not (einrichtung or marke_neu)):
        return {"aufrufe": aufrufe, "ausgabe": zeilen, "rc": 0}
    gut, aus = nutzer_liste(fall)
    for u in aus:
        if u == "-":
            zeilen.append("werkbank: ein Nutzer uebersprungen, seine uid ist keine Zahl; seine Dienste starten nicht neu")
        else:
            zeilen.append(f"werkbank: Nutzer mit uid {u} uebersprungen, der Name ist nicht gueltig; seine Dienste starten nicht neu")
    notiz = (fall.get("notiz") or "").split()
    frist = 20  # Schritte zu 0,5 s für den ganzen Lauf, Entscheid des Orchestrators, 21.12.2026
    for n in gut:
        if fall.get("passwd", {}).get(n) not in marken or (reconfigure and n != person):
            continue
        # Entscheid des Orchestrators, 28.11.2026: je Nutzer zuerst daemon-reload; scheitert es, steht der Nutzer mit uid in einer Zeile
        aufrufe.append(f"{n} daemon-reload")
        if "daemon-reload" in fall.get("scheitert", {}).get(n, []):
            zeilen.append(f"werkbank: daemon-reload fuer Nutzer {n} (uid {fall['passwd'][n]}) gescheitert; ein Neustart nutzt die alte Definition "
                          "der Einheiten; systemctl --user daemon-reload")
        if notiz and notiz[0] == n:
            art, liste = "start", [e for e in EINHEITEN_START if e in notiz[1:]]
        else:
            art, liste = "try-restart", [e for e in EINHEITEN_START if e in fall.get("aktiv", {}).get(n, [])]
        # Entscheid des Orchestrators, 28.11.2026: eine Einheit im Zustand failed, die in keiner Liste steht, bekommt reset-failed und einen start;
        # eine Einheit im Zustand inactive bleibt aus
        kaputt = [e for e in EINHEITEN_START if e not in liste and e in fall.get("gescheitert", {}).get(n, [])]
        # Projektentscheid, 29.11.2026: nach einer Erstinstallation (kein zweites Argument) startet der Halter des Nutzers von halter.json
        # (`halter_fuer`) einmal, wenn er weder läuft noch failed ist; nach einem Upgrade bleibt eine gestoppte Einheit aus
        erst = ([HALTER] if (not (argumente[1:] and argumente[1]) or (einrichtung and n == person)) and fall.get("halter_fuer") == n
                and HALTER not in liste + kaputt else [])
        if liste:
            zeilen.append(f"werkbank: Neustart der Dienste von {n}: {' '.join(liste)}; laufende Sitzungen enden, wartende und erteilte Freigaben verfallen")
            # Entscheid des Orchestrators, 21.12.2026 (alt: kein Aufruf): vor `try-restart` (auf dem Weg der Notiz vor `start`) löscht `reset-failed` die Zählung der
            # Startgrenze von Kern und Brücke; der Neustart ist ein Start, und nach drei Abstürzen binnen 60 s wäre er der vierte. Beide Einheiten stehen im Aufruf:
            # die Brücke behält sonst ihre eigene Zählung.
            aufrufe.append(f"{n} reset-failed {ZAEHLUNG_LOESCHEN}")
            aufrufe.append(f"{n} --no-block {art} {' '.join(liste)}")
        if kaputt:
            zeilen.append(f"werkbank: Start der gescheiterten Dienste von {n}: {' '.join(kaputt)}")
            aufrufe += [f"{n} reset-failed {' '.join(kaputt)}", f"{n} --no-block start {' '.join(kaputt)}"]
        # Entscheid des Orchestrators, 18.12.2026: ist die Marke der Person neu, waren die drei Einheiten durch ihre Bedingung übersprungen: jede, die in
        # keiner Liste steht, startet in der Reihenfolge von `EINHEITEN_START`
        # Entscheid des Orchestrators, 21.12.2026 (alt: nur bei neuer Marke): ebenso bei einem Lauf ohne frühere Version, auch wenn die Marke schon steht
        # (ein früherer Lauf endete nach der Marke und vor diesem Schritt, `dpkg --configure -a` läuft ihn noch einmal)
        erstlauf = not (argumente[1:] and argumente[1]) or einrichtung
        einr = [e for e in EINHEITEN_START if e not in liste + kaputt + erst] if (marke_neu or erstlauf) and n == person else []
        if erst:
            zeilen.append(f"werkbank: Start des Halters von {n} nach der Erstinstallation: {HALTER}")
            aufrufe.append(f"{n} --no-block start {HALTER}")
        if einr:
            zeilen.append(f"werkbank: Start der Dienste von {n} nach der Einrichtung: {' '.join(einr)}")
            aufrufe.append(f"{n} --no-block start {' '.join(einr)}")
        genannt = []
        for e in liste + kaputt + erst + einr:
            # Entscheid des Orchestrators, 21.12.2026 (alt: jeder Start wartete auf seinen Auftrag, die Prüfung fragte einmal): die Starts sind `--no-block`, die Prüfung
            # fragt alle 0,5 s, bis die Einheit `active` ist; die Frist von 10 s (20 Schritte) gilt je Lauf von Schritt 4b für alle Einheiten aller Nutzer zusammen.
            # `scheitert`: nie active; `langsam`: so viele Abfragen lang noch `activating`, dann active (Standard 0)
            fehlt = None if e not in fall.get("scheitert", {}).get(n, []) else 10 ** 9
            if fehlt is None:
                fehlt = fall.get("langsam", {}).get(n, {}).get(e, 0)
            # Entscheid des Orchestrators, 22.12.2026 (alt: jedes `active` zählte): `altprozess`: so viele Abfragen lang antwortet nach `try-restart` noch der alte
            # Prozess mit `active`; er zählt an seiner MainPID als nicht fertig
            if e in liste and art == "try-restart":
                fehlt += fall.get("altprozess", {}).get(n, {}).get(e, 0)
            verbraucht = min(fehlt, frist)
            frist -= verbraucht
            if fehlt > verbraucht:
                zeilen.append(f"werkbank: Einheit {e} von {n} laeuft nach dem Neustart nicht (Startgrenze oder Fehler); systemctl --user status {e}")
                genannt.append(e)
        # Entscheid des Orchestrators, 22.12.2026 (alt: keine zweite Abfrage): nach dem Warten fragt die Prüfung jede noch nicht genannte Einheit einmal; `stirbt`: die Einheit
        # antwortet nach ihrem Start einmal `active` und endet dann
        for e in liste + kaputt + erst + einr:
            if e not in genannt and e in fall.get("stirbt", {}).get(n, []):
                zeilen.append(f"werkbank: Einheit {e} von {n} laeuft nach dem Neustart nicht (Startgrenze oder Fehler); systemctl --user status {e}")
    return {"aufrufe": aufrufe, "ausgabe": zeilen, "rc": 0}


# ---------------------------------------------------------------------------------------------------- Sammeln: Neustart nötig, Kette

AUFRUF_KENNUNG = re.compile(r"^[0-9a-f]{32}$")


def sammeln_zustand(fall):
    """Fall der Form `sammeln`: der Zustand, den der Prüfbefehl aus den Antworten des Rechners liest (`teil` `neustart` oder `kette`)."""
    if fall["teil"] == "kette":
        kennung = fall.get("invocation")
        if not kennung or not AUFRUF_KENNUNG.match(kennung) or fall.get("journal_rc", 0) != 0:
            return "nicht_pruefbar"
        text = fall.get("journal", {}).get(kennung, "")
        zeilen = text.split("\n")
        if any(z.startswith("halter.kette_rechte:") for z in zeilen):
            return "rechte"
        if any(z.startswith("halter.kette_fehler:") for z in zeilen):
            return "fehler"
        return "ok"
    zustaende = []
    for e in fall["einheiten"]:
        if not e["zeigen"]:
            zustaende.append("nicht_pruefbar")
        elif not e["aktiv"]:
            continue
        elif not e["datei"]:
            zustaende.append("nicht_pruefbar")
        elif fall["root"]:
            zustaende.append({"gleich": "neu", "geloescht": "alt", "andere": "alt", "unlesbar": "nicht_pruefbar"}[e["exe"]])
        else:
            zustaende.append({"vor": "alt", "gleich": "neu", "nach": "neu", "fehlt": "nicht_pruefbar"}[e["start"]])
    if "alt" in zustaende:
        return "noetig"
    if "nicht_pruefbar" in zustaende:
        return "nicht_pruefbar"
    return "ok"


# ---------------------------------------------------------------------------------------------------- Mindestfassung von Node (postinst)
# Nachtrag 10.12.2026 (Entscheid des Orchestrators): das Paket liefert unter Linux keine Node (Z3); postinst warnt, wenn die Node von pi unter der
# Mindestfassung ihrer Linie liegt, und sperrt nie. Die Liste ist Datei, nicht Code: `/usr/share/werkbank/node-mindest.txt`.

NODE_MINDEST = "usr/share/werkbank/node-mindest.txt"
_NM_ZAHL = r"(0|[1-9][0-9]{0,3})"
_NM_ZEILE = re.compile(rf"{_NM_ZAHL} {_NM_ZAHL}\.{_NM_ZAHL}\.{_NM_ZAHL}")


def node_mindest_lesen(text):
    """Die Liste `{linie: (minor, patch)}` aus der Datei, oder None, wenn sie fehlt (None) oder kaputt ist: eine Zeile, die weder Kommentar
    (`#` vorn) noch leer noch genau `<linie> <linie>.<minor>.<patch>` ist (Zahlen ohne führende Null, höchstens vier Ziffern; die Linie
    gleich der Hauptversion), oder eine Linie zweimal. Eine Datei ohne Eintrag ist gültig und leer."""
    if text is None:
        return None
    liste = {}
    for z in text.split("\n"):
        if z == "" or z.startswith("#"):
            continue
        m = _NM_ZEILE.fullmatch(z)
        if m is None or m.group(1) != m.group(2) or int(m.group(1)) in liste:
            return None
        liste[int(m.group(1))] = (int(m.group(3)), int(m.group(4)))
    return liste


NM_GROESSE = 65536


def node_fassung(node):
    """Die Fassung `(a, b, c)` der Node von pi, nur aus Dateien gelesen (postinst führt nie eine Node aus), oder None. `node`: `{"pfad": <echter
    Pfad von node>, "kopf": None | {"text": <Inhalt von <prefix>/include/node/node_version.h>, "verweis": bool, "gross": bool, "fifo": bool, "eigner": "root" | "nutzer",
    "schreibbar": None | "andere" | "gruppe"}, "dpkg": None |
    <Ausgabe von dpkg-query -W -f=${Version} nodejs>}`; `prefix` ist der Ordner über `bin`. Reihenfolge: (1) die Kopfdatei, nur ohne Verweis
    (`verweis`: die Datei ist ein Verweis nach außen), höchstens NM_GROESSE Byte (`gross`: eine Zeile mehr) und mit
    `NODE_VERSION_IS_RELEASE 1`, und nur, wenn die Datei eine echte Datei ist (`fifo`: nein) und sie und jeder Ordner darüber root gehören
    (`eigner`) und für Gruppe und andere nicht schreibbar sind (`schreibbar`: ein Ordner darüber ist es); (2) der Versionsordner von nvm (`.../versions/node/v<a>.<b>.<c>/bin/node`) oder mise
    (`.../installs/node/<a>.<b>.<c>/bin/node`); (3) nur für `/usr/bin/node` die Fassung des Pakets nodejs ohne Epoche und Debian-Zusatz."""
    def form(s):
        m = re.fullmatch(rf"{_NM_ZAHL}\.{_NM_ZAHL}\.{_NM_ZAHL}", s or "")
        return tuple(int(m.group(i)) for i in (1, 2, 3)) if m else None
    pfad = node["pfad"]
    kopf = node.get("kopf")
    sicher = kopf and not kopf.get("fifo") and kopf.get("eigner", "root") == "root" and not kopf.get("schreibbar")
    if sicher and not kopf.get("verweis") and not kopf.get("gross") and len(kopf["text"].encode()) <= NM_GROESSE:
        def wert(n):
            m = re.search(rf"^#define NODE_{n} ([0-9]+)$", kopf["text"], re.M)
            return m.group(1) if m else ""
        if wert("VERSION_IS_RELEASE") == "1":
            f = form(f"{wert('MAJOR_VERSION')}.{wert('MINOR_VERSION')}.{wert('PATCH_VERSION')}")
            if f:
                return f
    m = re.fullmatch(r".*/versions/node/v([^/]*)/bin/node|.*/installs/node/([^/]*)/bin/node", pfad)
    if m:
        f = form(m.group(1) if m.group(1) is not None else m.group(2))
        if f:
            return f
    if pfad == "/usr/bin/node" and node.get("dpkg") is not None:
        d = node["dpkg"].split(":", 1)[1] if ":" in node["dpkg"] else node["dpkg"]
        m = re.fullmatch(r"([0-9]+\.[0-9]+\.[0-9]+)([^0-9.].*)?", d)
        if m:
            return form(m.group(1))
    return None


def node_mindest_zeilen(fall):
    """Die Zeilen von postinst (Journal und Standardfehler, je dieselbe) für die Node von pi. `fall["node"]`: None (kein pi gefunden, keine
    Zeile, die Datei wird nicht gelesen) oder die Lage für `node_fassung`; `fall["datei"]`: Text der Datei oder None (fehlt)."""
    if fall.get("node") is None:
        return []
    liste = node_mindest_lesen(fall.get("datei"))
    if liste is None:
        return ["werkbank: Warnung: Mindestfassungen von Node nicht lesbar, Node von pi nicht geprueft"]
    f = node_fassung(fall["node"])
    if f is None:
        return ["werkbank: Fassung der Node von pi nicht ermittelt"]
    a, b, c = f
    if a not in liste:
        return [f"werkbank: Node {a}.{b}.{c} von pi: Linie {a} unbekannt, keine Mindestfassung"]
    mb, mc = liste[a]
    if (b, c) < (mb, mc):
        return [f"werkbank: Warnung: Node {a}.{b}.{c} von pi liegt unter der Mindestfassung {a}.{mb}.{mc} der Linie {a}; bitte Node aktualisieren"]
    return []


# Verteilung ohne Handarbeit (Entscheid des Orchestrators, 18.12.2026): Form `verteilung`. Die Referenz des Entscheids von `postinst` (Schritt 1) und von
# `werkbank-nutzer-einrichten`. Eingabe: `ort` (`postinst`, `skript` oder `stand`), `antwort` (die debconf-Antwort `werkbank/nutzer`, leer wenn keine),
# `konten` (Name zu {uid, heim}; `heim` ist wahr, wenn der Heimordner da ist), `anmeldung` (die uid der Anmeldung, nur `skript`), `marke` (die Marke
# der zugeordneten uid liegt da), `nachholen` (neben der Marke liegt der Vermerk eines `postinst`, der die Person ausließ; fehlt das Feld, liegt keiner da), `spuren` (Spuren der Person ohne Marke: `lauf.json` oder der Ordner der Person), `sperre` und `dpkg` (`frei` oder
# `belegt`, bis zum Ende der Wartezeit), `sudo_user` (steht in der Umgebung, hat nie Wirkung).
VERTEILUNG_PRAEFIX = "werkbank: nutzer-einrichten: "
VERTEILUNG_NAME = NUTZERNAME


def verteilung_zuordnung(fall):
    """(Stand, Name, uid): `keine-zuordnung`, `wartet` oder `bereit`."""
    name = fall.get("antwort", "")
    if not VERTEILUNG_NAME.match(name) or name == "root":
        return "keine-zuordnung", None, None
    konto = fall.get("konten", {}).get(name)
    if konto is None:
        return "wartet", None, None
    if konto["uid"] == 0:
        return "keine-zuordnung", None, None
    if not konto["heim"]:
        return "wartet", None, None
    return "bereit", name, konto["uid"]


def verteilung_ablauf(fall):
    """Gibt {"zeilen": [...], "rc": n, "aktion": "einrichten"|"nichts"} zurück, für `stand` {"zeilen": [Stand], "rc": 0, "aktion": "nichts"}."""
    stand, name, uid = verteilung_zuordnung(fall)
    ort = fall["ort"]
    p = VERTEILUNG_PRAEFIX
    if ort == "stand":
        if fall.get("debconf") == "belegt":
            return {"zeilen": ["wartet"], "rc": 0, "aktion": "nichts"}
        if stand == "bereit":
            fertig = fall.get("marke") and not fall.get("nachholen")
            z = "eingerichtet" if fertig else "teilweise" if fall.get("marke") or fall.get("spuren") else "wartet"
        else:
            z = stand
        return {"zeilen": [z], "rc": 0, "aktion": "nichts"}
    if ort == "postinst":
        if stand == "wartet":
            return {"zeilen": ["werkbank: wartet auf das zugeordnete Konto"], "rc": 0, "aktion": "nichts"}
        if stand == "keine-zuordnung":
            return {"zeilen": ["werkbank: keine Zuordnung"], "rc": 0, "aktion": "nichts"}
        if fall.get("sperre") == "belegt":
            return {"zeilen": ["werkbank: Sperre der Einrichtung belegt, naechste Anmeldung"], "rc": 0, "aktion": "nichts"}
        return {"zeilen": [], "rc": 0, "aktion": "einrichten"}
    anmeldung = fall["anmeldung"]
    # Entscheid des Orchestrators, 22.12.2026: Zuordnung und Marke entscheiden schon vor der Sperre, ohne die Datenbank von debconf zu sperren (alt: erst danach)
    if stand == "keine-zuordnung":
        return {"zeilen": [p + "keine Zuordnung"], "rc": 0, "aktion": "nichts"}
    if stand == "wartet":
        return {"zeilen": [p + "wartet auf das zugeordnete Konto"], "rc": 0, "aktion": "nichts"}
    if anmeldung != uid:
        return {"zeilen": [p + "anderes Konto"], "rc": 0, "aktion": "nichts"}
    if fall.get("marke") and not fall.get("nachholen"):
        return {"zeilen": [p + "Person steht schon fest"], "rc": 0, "aktion": "nichts"}
    # Entscheid des Orchestrators, 21.12.2026: die Sperre der Einrichtung kommt vor debconf-communicate (alt: danach)
    if fall.get("sperre") == "belegt":
        return {"zeilen": [p + "Sperre belegt, wartet", p + "Sperre belegt, naechste Anmeldung"], "rc": 75, "aktion": "nichts"}
    if fall.get("debconf") == "belegt":
        return {"zeilen": [p + "debconf belegt, naechste Anmeldung"], "rc": 75, "aktion": "nichts"}
    if fall.get("dpkg") == "belegt":
        return {"zeilen": [p + f"{uid} wird eingerichtet", p + "dpkg belegt, naechste Anmeldung"], "rc": 75, "aktion": "nichts"}
    return {"zeilen": [p + f"{uid} wird eingerichtet", p + f"{uid} eingerichtet"], "rc": 0, "aktion": "einrichten"}
