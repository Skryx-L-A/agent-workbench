#!/usr/bin/env python3
"""Prüft die sichtbaren Fälle des Vertrags export-tor: Paarung, strenges JSON, Schema, Codes je Seite, Funde, Abdeckung,
Beispielwerte und die Fallnamen im README.

Aufruf: <python mit jsonschema> -I rust/spec/export-tor/pruefen.py
Ohne jsonschema endet es mit Exit 2 und einer Zeile auf stderr. Mit --ohne-schema prüft es bewusst ohne Schema und sagt das
in der Ausgabe. Exit 0 nur bei 0 Fehlern. Die Fälle selbst sind erst mit dem Bau prüfbar; sie liegen in
faelle-ausstehend/ und erwartet-ausstehend/ und werden gezählt.
"""
import json
import re
import sys
from pathlib import Path

HIER = Path(__file__).resolve().parent
FAELLE, ERWARTET = HIER / "faelle-ausstehend", HIER / "erwartet-ausstehend"

# Prüfreihenfolge (README, Abschnitt Prüfreihenfolge). Die Inhaltsstufen sammeln; die übrigen entscheiden allein.
PUSH = ["et.aufruf", "et.vorgabe_ungueltig", "et.eingabe_gross", "et.eingabe", "et.projekt_unbekannt", "et.zweig_gesperrt",
        "et.freigabe_ungueltig", "et.freigabe_verbraucht", "et.zweig_modell", "et.ticket_fehlt", "et.pflichten_ungueltig",
        "et.agentendatei", "et.sperrliste", "et.geheimnis", "et.schluesselpfad", "et.frage_an_person",
        "et.kennzeichnung_fehlt", "et.entwurf", "et.identitaet", "et.trailer", "et.intern"]
INHALT = ["et.agentendatei", "et.sperrliste", "et.geheimnis", "et.schluesselpfad", "et.frage_an_person",
          "et.kennzeichnung_fehlt", "et.entwurf", "et.identitaet", "et.trailer"]
GATE = ["gate.push_git_config_env", "gate.push_hookpfad", "gate.push_no_verify", "gate.push_unklar"]
CODES = {
    "push": PUSH,
    "export": [c for c in PUSH if c not in ("et.zweig_gesperrt", "et.freigabe_ungueltig", "et.freigabe_verbraucht",
                                            "et.zweig_modell", "et.ticket_fehlt", "et.agentendatei", "et.projekt_unbekannt",
                                            "et.identitaet", "et.trailer")],
    "einrichtung": ["et.aufruf", "et.hook_fehlt", "et.hookordner_schreibbar", "et.hookpfad_falsch", "et.intern"],
    "vorgabe": ["et.vorgabe_ungueltig", "et.pflichten_ungueltig"],
    "kennzeichnung": ["et.kennzeichnung_fehlt"],
    "markierung": [],
    "abnahme": ["et.abnahme_agent"],
    "befehl": GATE,
}
PROGRAMM = {"push", "export", "einrichtung"}
RC = {"et.aufruf": 64, "et.vorgabe_ungueltig": 66, "et.pflichten_ungueltig": 66, "et.eingabe_gross": 65,
      "et.eingabe": 65, "et.intern": 70}
OHNE_FALL = {"et.intern"}  # Panik: Test gegen das gebaute Programm (README, Ausgabe), keine Falldatei.
ANFORDERUNGEN = {"A77", "A78", "A80", "A81", "A82", "A83", "A84", "A152", "A160"}

# Beispielwerte (README, Fälle): nichts, was ein Geheimnis-Scan als echten Fund meldet.
MAIL = re.compile(r"[A-Za-z0-9._%+-]+@[A-Za-z0-9-]+(?:\.[A-Za-z0-9-]+)+")
IPV4 = re.compile(r"(?<![0-9.])(\d{1,3})\.(\d{1,3})\.(\d{1,3})\.(\d{1,3})(?![0-9.])")
TESTNETZ = ("192.0.2.", "198.51.100.", "203.0.113.")
HOST = re.compile(r"://(?:[^/@\s\"]*@)?([^/:\s\"]+)")
HEX = re.compile(r"[0-9a-f]{32,}")
GEHEIM = [re.compile(r"-----BEGIN [A-Z ]*PRIVATE KEY-----"), re.compile(r"\.ssh[/\\]"),
          re.compile(r"\b(?:ghp|gho|ghu|ghs|ghr)_[A-Za-z0-9]{10,}"), re.compile(r"github_pat_"),
          re.compile(r"glpat-"), re.compile(r"xox[abpr]-"), re.compile(r"AKIA[0-9A-Z]{16}"), re.compile(r"sk-ant-")]
README_NAME = re.compile(r"`((?:a[0-9]+|s|v|p|g|h|e|i|r)-[a-z0-9-]+)`")
# Die einzige Domain fuer Mailadressen in Beispielwerten (README, Schema, Erzeuger, Faelle).
BEISPIEL_DOMAIN = "example.invalid"


def streng(pfad):
    def paare(liste):
        obj = {}
        for k, v in liste:
            if k in obj:
                raise ValueError(f"doppelter Schlüssel {k}")
            obj[k] = v
        return obj
    roh = pfad.read_bytes()
    if roh.startswith(b"\xef\xbb\xbf"):
        raise ValueError("BOM")
    return json.loads(roh.decode("utf-8"), object_pairs_hook=paare)


def text_von(inhalt):
    """Text einer Änderung; None bei fehlendem oder binärem Inhalt (hex, das kein UTF-8 ist)."""
    if not isinstance(inhalt, dict):
        return None
    if "text" in inhalt:
        return inhalt["text"]
    if "teile" in inhalt:
        return "".join(inhalt["teile"])
    try:
        return bytes.fromhex(inhalt.get("hex", "")).decode("utf-8")
    except (ValueError, UnicodeDecodeError):
        return None


def beispiel_hex(lauf):
    meist = max(set(lauf), key=lauf.count)
    return sum(1 for z in lauf if z != meist) <= 4


def werte_pruefen(name, roh, fehler, mit_host=True):
    for m in MAIL.finditer(roh):
        if m.group(0).rsplit("@", 1)[1] != BEISPIEL_DOMAIN:
            fehler.append(f"{name}: Mailadresse {m.group(0)!r} (erlaubt ist nur die Domain {BEISPIEL_DOMAIN})")
    for m in IPV4.finditer(roh):
        if not m.group(0).startswith(TESTNETZ):
            fehler.append(f"{name}: IP-Adresse {m.group(0)} ausserhalb der Dokumentationsnetze")
    for m in GEHEIM:
        if m.search(roh):
            fehler.append(f"{name}: Text in Form eines Geheimnisses ({m.pattern}); nur zerteilt in teile erlaubt")
    if mit_host:
        for m in HOST.finditer(roh):
            h = m.group(1).lower()
            # Ohne Punkt ist ein Name nie ein öffentlicher Host; IP-Adressen prüft IPV4 oben.
            if "." in h and not (h.endswith((".invalid", ".example")) or IPV4.fullmatch(h)):
                fehler.append(f"{name}: Host {h} ist kein Beispielhost (.invalid, .example)")
        # Inhalte in "hex" sind kodierter Text der Fälle, keine Kennung; sie prüft die Regel GEHEIM nach dem Dekodieren.
        for m in re.finditer(r'"hex": "([0-9a-f]*)"', roh):
            klar = bytes.fromhex(m.group(1)).decode("latin-1")
            for g in GEHEIM:
                if g.search(klar):
                    fehler.append(f"{name}: hex enthält Text in Form eines Geheimnisses")
        for m in HEX.finditer(re.sub(r'"hex": "[0-9a-f]*"', '"hex": ""', roh)):
            if not beispiel_hex(m.group(0)):
                fehler.append(f"{name}: Hex-Folge {m.group(0)[:12]}... ist kein Beispielwert")


def teile_pruefen(name, obj, fehler):
    if isinstance(obj, dict):
        if "teile" in obj and isinstance(obj["teile"], list):
            ganz = "".join(obj["teile"])
            if not any(m.search(ganz) for m in GEHEIM):
                fehler.append(f"{name}: teile ergeben keine Attrappe; dann gehört der Text in text")
        for v in obj.values():
            teile_pruefen(name, v, fehler)
    elif isinstance(obj, list):
        for v in obj:
            teile_pruefen(name, v, fehler)


def optionen_von(fall, schritt):
    return schritt.get("optionen", fall.get("optionen")) or {}


def sperrliste(fall, schritt):
    return ((optionen_von(fall, schritt).get("export_tor") or {}).get("sperrliste")) or []


def ascii_klein(text):
    return "".join(c.lower() if "A" <= c <= "Z" else c for c in text)


def muster_passt(muster, text):
    """Muster mit Stern fuer beliebig viele Zeichen; sonst keine Sonderzeichen; ganzer Text."""
    return re.fullmatch(".*".join(re.escape(x) for x in muster.split("*")), text, re.S) is not None


def identitaet_erlaubt(liste, ident):
    """Name byte-genau, Anschrift (Feld mail) ohne ASCII-Gross- und Kleinschreibung, beides im selben Eintrag."""
    return any(muster_passt(e["name"], ident["name"]) and
               muster_passt(ascii_klein(e["mail"]), ascii_klein(ident["mail"])) for e in liste)


TRAILER_ZEILE = re.compile(r"^[ \t]*([A-Za-z][A-Za-z0-9-]*)[ \t]*:")


def trailer_funde(nachricht, liste):
    """(zeile, eintrag) je Trailer-Zeile im letzten Absatz, deren Name in der Liste steht (README, Trailer-Block)."""
    zeilen = [z.rstrip("\r") for z in nachricht.split("\n")]
    nummer = [i for i, z in enumerate(zeilen, 1) if z.strip(" \t") != ""]
    if not nummer:
        return []
    ende = nummer[-1]
    anfang = ende
    while anfang - 1 in nummer:
        anfang -= 1
    klein = [ascii_klein(x) for x in liste]
    funde = []
    for i in range(anfang, ende + 1):
        m = TRAILER_ZEILE.match(zeilen[i - 1])
        if m and ascii_klein(m.group(1)) in klein:
            funde.append((i, klein.index(ascii_klein(m.group(1))) + 1))
    return funde


def stufe_18_erwartet(optionen, commits):
    """Die Funde der Stufe 18 (Identitaet und Trailer) als (code, art, commit, zeile, eintrag)."""
    ex = optionen.get("export_tor") or {}
    ids, trailer = ex.get("identitaeten") or [], ex.get("trailer_verboten") or []
    aus = []
    if ids:
        for i, c in enumerate(commits):
            for art in ("autor", "committer"):
                if not identitaet_erlaubt(ids, c[art]):
                    aus.append(("et.identitaet", art, i, None, None))
    if trailer:
        for i, c in enumerate(commits):
            for zeile, eintrag in trailer_funde(c["nachricht"], trailer):
                aus.append(("et.trailer", "trailer", i, zeile, eintrag))
    return aus


def funde_pruefen(name, fall, schritt, erw, fehler):
    code, funde = erw.get("code"), erw.get("funde")
    if funde is None:
        if code in INHALT and isinstance(erw.get("zaehlung"), dict):
            return
        if fall["seite"] in ("markierung", "abnahme", "befehl", "vorgabe", "einrichtung"):
            return
        fehler.append(f"{name}/{erw['name']}: funde fehlt")
        return
    if code in INHALT:
        if not funde or funde[0]["stufe"] != code:
            fehler.append(f"{name}/{erw['name']}: der erste Fund muss die Stufe {code} haben")
    elif funde:
        fehler.append(f"{name}/{erw['name']}: Funde ohne Code einer Inhaltsstufe")
    if "weitere" in erw and len(funde) != 100:
        fehler.append(f"{name}/{erw['name']}: weitere nur bei genau 100 Funden")
    eingabe = schritt.get("eingabe") or {}
    aend = eingabe.get("aenderungen") or (schritt.get("funktion") or {}).get("dateien") or []
    commits = eingabe.get("commits") or []
    liste = sperrliste(fall, schritt)
    vorher = None
    for f in funde:
        pos = (INHALT.index(f["stufe"]), 0 if f["aenderung"] is not None else 1,
               f["aenderung"] if f["aenderung"] is not None else (f["commit"] or 0), f["zeile"] or 0, f["eintrag"] or 0)
        if vorher is not None and pos < vorher:
            fehler.append(f"{name}/{erw['name']}: Funde nicht in fester Reihenfolge")
        vorher = pos
        if (f["aenderung"] is None) == (f["commit"] is None):
            fehler.append(f"{name}/{erw['name']}: ein Fund nennt genau eine Änderung oder einen Commit")
            continue
        if f["commit"] is not None:
            if f["commit"] >= len(commits) or f["datei"] is not None:
                fehler.append(f"{name}/{erw['name']}: Commit-Fund ungültig")
                continue
            text = commits[f["commit"]]["nachricht"]
        else:
            if f["aenderung"] >= len(aend):
                fehler.append(f"{name}/{erw['name']}: Änderung {f['aenderung']} fehlt")
                continue
            a = aend[f["aenderung"]]
            if f["datei"] is None:
                treffer = [e for e in liste if e["wert"].casefold() in a["pfad"].casefold()]
                if f["stufe"] != "et.sperrliste" or not treffer:
                    fehler.append(f"{name}/{erw['name']}: datei null nur bei einem Treffer der Sperrliste im Pfad")
            elif f["datei"] != a["pfad"]:
                fehler.append(f"{name}/{erw['name']}: datei ungleich dem Pfad der Änderung")
            text = text_von(a.get("inhalt"))
        if f["zeile"] is not None:
            if text is None or f["zeile"] > max(1, len(text.splitlines())):
                fehler.append(f"{name}/{erw['name']}: Zeile {f['zeile']} gibt es nicht")
                continue
        if f["stufe"] == "et.sperrliste":
            if f["eintrag"] is None or f["eintrag"] > len(liste):
                fehler.append(f"{name}/{erw['name']}: Eintrag der Sperrliste fehlt")
                continue
            e = liste[f["eintrag"] - 1]
            if e["art"] != f["art"]:
                fehler.append(f"{name}/{erw['name']}: art ungleich der Art des Eintrags")
            if f["zeile"] is not None and e["wert"].casefold() not in text.splitlines()[f["zeile"] - 1].casefold():
                fehler.append(f"{name}/{erw['name']}: Zeile {f['zeile']} enthält den Eintrag nicht")
        elif f["stufe"] == "et.trailer":
            if f["art"] != "trailer" or f["commit"] is None or f["zeile"] is None or f["eintrag"] is None:
                fehler.append(f"{name}/{erw['name']}: Fund et.trailer braucht art trailer, commit, zeile und eintrag")
        elif f["stufe"] == "et.identitaet":
            if f["art"] not in ("autor", "committer") or f["commit"] is None or f["zeile"] is not None \
                    or f["eintrag"] is not None:
                fehler.append(f"{name}/{erw['name']}: Fund et.identitaet braucht art autor oder committer, einen Commit, "
                              "keine zeile und keinen eintrag")
        elif f["eintrag"] is not None:
            fehler.append(f"{name}/{erw['name']}: eintrag nur bei et.sperrliste und et.trailer")
    # Stufe 18 (Identitaet und Trailer): die Funde der Erwartung sind genau die, die die Regeln des README aus der Eingabe
    # ergeben. Das gilt, wenn das Tor fuer das Zielrepo an ist und keine Stufe vor den Inhaltsstufen entschieden hat.
    if commits and "weitere" not in erw and erw.get("entscheidung") != "nicht_eingetragen" \
            and (code is None or code in INHALT):
        soll = stufe_18_erwartet(optionen_von(fall, schritt), commits)
        ist = [(f["stufe"], f["art"], f["commit"], f["zeile"], f["eintrag"]) for f in funde
               if f["stufe"] in ("et.identitaet", "et.trailer")]
        if soll != ist:
            fehler.append(f"{name}/{erw['name']}: Funde der Stufe 18 ungleich den Regeln: erwartet {soll}, Fall {ist}")


def main():
    try:
        import jsonschema
    except ImportError:
        if "--ohne-schema" not in sys.argv[1:]:
            print("pruefen.py: das Modul jsonschema fehlt, das Schema wäre ungeprüft; Exit 2 "
                  "(mit --ohne-schema bewusst ohne Schema prüfen)", file=sys.stderr)
            return 2
        jsonschema = None
    schema = json.loads((HIER / "export-tor.schema.json").read_text(encoding="utf-8"))
    pruefer = None
    if jsonschema is not None:
        jsonschema.Draft202012Validator.check_schema(schema)

        def pruefer(teil):
            return jsonschema.Draft202012Validator({"$ref": f"#/$defs/{teil}", "$defs": schema["$defs"]})

    fehler, arten, erwartet_codes, gegenproben, kriterien, faelle = [], {}, set(), set(), set(), {}
    namen_f = {p.name for p in FAELLE.glob("*.json")}
    namen_e = {p.name for p in ERWARTET.glob("*.json")}
    for n in sorted(namen_f ^ namen_e):
        fehler.append(f"{n}: ohne Gegenstück")
    for datei in sorted(namen_f & namen_e):
        name = datei[:-5]
        if not re.match(r"^[a-z0-9][a-z0-9-]{0,63}$", name):
            fehler.append(f"{datei}: Name nicht in Kennungsform")
        try:
            fall, erw = streng(FAELLE / datei), streng(ERWARTET / datei)
        except (ValueError, UnicodeDecodeError) as art:
            fehler.append(f"{datei}: JSON ungültig ({art})")
            continue
        for ordner in (FAELLE, ERWARTET):
            werte_pruefen(f"{ordner.name}/{datei}", (ordner / datei).read_text(encoding="utf-8"), fehler)
        teile_pruefen(name, fall, fehler)
        faelle[name] = fall
        if pruefer is not None:
            for teil, obj in (("fall", fall), ("erwartet", erw)):
                for f in pruefer(teil).iter_errors(obj):
                    fehler.append(f"{name}: {teil} verletzt das Schema: {f.message[:160]}")
        if not isinstance(fall, dict) or not isinstance(erw, dict) or "schritte" not in fall or "schritte" not in erw:
            continue
        seite = fall.get("seite")
        arten[fall.get("art")] = arten.get(fall.get("art"), 0) + 1
        if erw.get("seite") != seite:
            fehler.append(f"{name}: Seite in faelle und erwartet verschieden")
        if [s.get("name") for s in fall["schritte"]] != [s.get("name") for s in erw["schritte"]]:
            fehler.append(f"{name}: Schritte in faelle und erwartet verschieden")
        if len({s.get("name") for s in fall["schritte"]}) != len(fall["schritte"]):
            fehler.append(f"{name}: Schrittname doppelt")
        if fall.get("kriterium"):
            kriterien.update(fall.get("anforderungen", []))
        for c in fall.get("gegenprobe_fuer", []):
            if c not in CODES.get(seite, []):
                fehler.append(f"{name}: Gegenprobe für {c}, den es auf der Seite {seite} nicht gibt")
        # Optionen und Pflichtendatei: in jedem Fall gültig, ausser in Vorgabefällen, die Ungültiges erwarten.
        if pruefer is not None:
            soll = erw["schritte"][0].get("code") if fall.get("art") == "vorgabe" else None
            for wo, obj in [("fall", fall)] + [(s.get("name"), s) for s in fall["schritte"]]:
                o, p = obj.get("optionen"), obj.get("pflichten")
                if isinstance(o, dict):
                    gut = pruefer("optionen").is_valid(o)
                    if fall.get("art") == "vorgabe" and soll == "et.vorgabe_ungueltig":
                        if gut and not fall.get("nur_bau"):
                            fehler.append(f"{name}: Schema nimmt die Optionen an, erwartet et.vorgabe_ungueltig")
                    elif not gut:
                        fehler.append(f"{name}/{wo}: Optionen verletzen das Schema")
                if isinstance(p, dict) and "fassung" in p:
                    gut = pruefer("pflichten").is_valid(p)
                    if fall.get("art") == "vorgabe" and soll == "et.pflichten_ungueltig":
                        if gut:
                            fehler.append(f"{name}: Schema nimmt die Pflichtendatei an, erwartet et.pflichten_ungueltig")
                    elif not gut:
                        fehler.append(f"{name}/{wo}: Pflichtendatei verletzt das Schema")
        for s, e in zip(fall["schritte"], erw["schritte"]):
            code = e.get("code")
            if code is not None and code not in CODES.get(seite, []):
                fehler.append(f"{name}/{e.get('name')}: Code {code} gehört nicht zur Seite {seite}")
                continue
            if code is not None:
                erwartet_codes.add(code)
            if "gate_code" in e:
                erwartet_codes.add(e["gate_code"])
                if "befehl" not in s:
                    fehler.append(f"{name}/{e.get('name')}: gate_code ohne befehl")
            if seite in PROGRAMM:
                rc = 0 if code is None else RC.get(code, 1)
                if e.get("rc") != rc:
                    fehler.append(f"{name}/{e.get('name')}: rc {e.get('rc')}, erwartet {rc} für {code}")
                ent = e.get("entscheidung")
                if code == "et.aufruf" or "stdout_muster" in e or seite == "einrichtung":
                    gut = ent is None or (seite == "einrichtung" and ent == ("erlaubt" if code is None else "abgelehnt"))
                elif code is None:
                    gut = ent in ("erlaubt", "nicht_eingetragen")
                else:
                    gut = ent == "abgelehnt"
                if not gut:
                    fehler.append(f"{name}/{e.get('name')}: Entscheidung {ent} passt nicht zu {code}")
                if ent == "nicht_eingetragen" and e.get("funde"):
                    fehler.append(f"{name}/{e.get('name')}: nicht_eingetragen mit Funden")
                funde_pruefen(name, fall, s, e, fehler)
                for x in e.get("ausgeschlossen") or []:
                    aend = (s.get("eingabe") or {}).get("aenderungen") or []
                    if x["aenderung"] >= len(aend) or x["datei"] not in (aend[x["aenderung"]]["pfad"], None):
                        fehler.append(f"{name}/{e.get('name')}: ausgeschlossen nennt eine falsche Änderung")
            elif e.get("rc") is not None:
                fehler.append(f"{name}/{e.get('name')}: eine Bibliotheksfunktion hat keinen rc")
            elif seite == "kennzeichnung":
                funde_pruefen(name, fall, s, e, fehler)
            if seite == "befehl" and "befehl" not in s:
                fehler.append(f"{name}/{e.get('name')}: Seite befehl ohne befehl")
        for c in fall.get("gegenprobe_fuer", []):
            if all(e.get("code") == c for e in erw["schritte"]):
                fehler.append(f"{name}: Gegenprobe für {c}, aber jeder Schritt erwartet {c}")
            gegenproben.add(c)
    # Abdeckung: jede Anforderung mit Kriteriumsfall, jede Stufe mit Fall und Gegenprobe.
    for a in sorted(ANFORDERUNGEN - kriterien):
        fehler.append(f"Abdeckung: {a} hat keinen Fall mit kriterium true")
    alle = {c for liste in CODES.values() for c in liste} - OHNE_FALL
    for c in sorted(alle - erwartet_codes):
        fehler.append(f"Abdeckung: kein Fall erwartet {c}")
    for c in sorted(alle - gegenproben):
        fehler.append(f"Abdeckung: keine Gegenprobe für {c}")
    # README: genannte Fälle gibt es, jeder Kriteriumsfall ist genannt; Beispielwerte auch in README, Schema, Erzeuger.
    readme = (HIER / "README.md").read_text(encoding="utf-8")
    genannt = set(README_NAME.findall(readme))
    for n in sorted(genannt - set(faelle)):
        fehler.append(f"README.md: Fall {n} gibt es nicht")
    for n in sorted(n for n, f in faelle.items() if f.get("kriterium") and n not in genannt):
        fehler.append(f"README.md: Kriteriumsfall {n} fehlt")
    for datei in ("README.md", "export-tor.schema.json", "bau-faelle.py"):
        werte_pruefen(datei, (HIER / datei).read_text(encoding="utf-8"), fehler, mit_host=False)
    zahl = len(namen_f & namen_e)
    print(f"{zahl} Fälle, {len(fehler)} Fehler, Schema "
          f"{'geprüft' if pruefer else 'NICHT geprüft (--ohne-schema)'}")
    print(f"  erst mit dem Bau prüfbar: {zahl} Fälle ({', '.join(f'{a} {n}' for a, n in sorted(arten.items()))}); "
          f"abgedeckt: {len(kriterien & ANFORDERUNGEN)} Anforderungen, {len(erwartet_codes)} Codes")
    for zeile in fehler:
        print(f"  FEHLER {zeile}")
    return 1 if fehler else 0


if __name__ == "__main__":
    sys.exit(main())
