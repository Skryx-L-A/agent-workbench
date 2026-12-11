#!/usr/bin/env python3
"""Prüft die sichtbaren Fälle des Vertrags Einschluss unter Windows.

Aufruf: <python mit jsonschema> -I rust/spec/windows-einschluss/pruefen.py
Geprüft wird: Paarung faelle/erwartet, Pflichtfelder je Form, Größe und JSON-Lesen, das Schema gegen die Fälle
der Formen konfig und steuer, die Helferzeilen gegen eine Referenz der Stufen 2 bis 5, die Zugriffsliste der Pipe des
Helfers (Form dacl: 0x4 nur bei SY, mindestens ein Fall und eine Gegenprobe) und je Eigenschaft W1 bis
W17 ein Fall und eine Gegenprobe. Erst mit dem Bau prüfbar: Stufen, die Dateisystem, Person, Dienst oder Lage
brauchen, sowie alle Fälle der Formen aufruf und vm. Ohne jsonschema endet es mit Exit 2 und einer Zeile auf stderr; mit --ohne-schema meldet es das Schema in der Ausgabe als nicht geprüft.
Exit 0, wenn jeder prüfbare Punkt stimmt.
"""
import base64
import hashlib
import json
import re
import sys
from pathlib import Path

HIER = Path(__file__).resolve().parent
GRENZE = 4096
EIGENSCHAFTEN = [f"W{i}" for i in range(1, 18)]
# Codes, die das Schema allein erkennt; die übrigen prüft erst die Umsetzung.
SCHEMA_CODES = {
    "konfig": {"schluessel_unbekannt", "schluessel_fehlt", "typ_falsch", "fassung_unbekannt", "liste_grenze",
               "pfad_form", "shell_unbekannt"},
    "steuer": {"op_unbekannt", "schluessel_unbekannt", "schluessel_fehlt", "typ_falsch", "form", "grenze"},
}
PRAEFIX = {"konfig": "einschluss.", "steuer": "dienst."}
# Fälle, die das Schema nicht trennen kann (4242.0 gilt dem Schema als Ganzzahl).
SCHEMA_BLIND = {"steuer-typ-pid-bruch.json"}
SID_TEIL = r"(?:0|[1-9][0-9]{0,9})"
SID_RE = re.compile(r"S-1-15-2(?:-" + SID_TEIL + r"){7}")


def groesse_stufe_1(form, roh):
    """Die Bytes, die Stufe 1 zählt: bei konfig die ganze Datei, bei steuer die Bytes vor dem ersten LF (ohne LF alle)."""
    if form == "steuer" and b"\n" in roh:
        return roh.index(b"\n")
    return len(roh)


def streng_lesen(roh):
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


def helfer_referenz(roh):
    """Stufen 2 bis 5 des Helfers; None heißt: Zeile ist wohlgeformt, Antwort hängt an der Lage."""
    if b"\n" not in roh[:512]:
        return "ABGELEHNT zu_lang" if len(roh) >= 512 else "keine Antwort"
    zeile, _, rest = roh.partition(b"\n")
    if rest:
        return "ABGELEHNT anfrage_form"
    if any(not (0x41 <= b <= 0x5A or 0x30 <= b <= 0x39 or b in b"- ") for b in zeile):
        return "ABGELEHNT anfrage_form"
    for verb in (b"SETZE ", b"ENTFERNE "):
        if zeile.startswith(verb):
            sid = zeile[len(verb):].decode("ascii")
            if not SID_RE.fullmatch(sid) or any(int(t) > 4294967295 for t in sid.split("-")[3:]):
                return "ABGELEHNT sid_form"
            return None
    return "ABGELEHNT anfrage_unbekannt"


# Form dacl (Punkt 19, Nachtrag 10.12.2026): Der Besitzer-Beweis trägt nur, solange FILE_CREATE_PIPE_INSTANCE (0x4)
# allein bei SY liegt. Zwei Buchstaben je Recht nach der SDDL-Grammatik; die mit 0x4 auf einer Pipe stehen in MIT_0X4
# (GA und GW über die generische Abbildung einer Datei: FILE_ALL_ACCESS und FILE_GENERIC_WRITE enthalten FILE_APPEND_DATA).
RECHTE_OHNE_0X4 = {"GR", "GX", "FR", "FX", "CC", "DC", "SW", "RP", "WP", "DT", "LO", "CR", "SD", "RC", "WD", "WO",
                   "KR", "KX"}
MIT_0X4 = {"GA", "GW", "FA", "FW", "LC", "KA", "KW"}
ERLAUBEN = {"A", "OA", "XA", "ZA"}
VERWEHREN = {"D", "OD", "XD"}
SYSTEM = {"SY", "S-1-5-18"}
ACE_RE = re.compile(r"\(([^;()]*);([^;()]*);([^;()]*);([^;()]*);([^;()]*);([^;()]*)\)")


def dacl_fehler(sddl):
    """Regel der Form dacl; leere Liste, wenn 0x4 nur bei SY liegt und die Liste geschützt ist, sonst die Gründe."""
    teil = re.search(r"D:([A-Z]*)((?:\([^()]*\))*)", sddl)
    if not teil:
        return ["keine DACL"]
    fehler = [] if "P" in teil.group(1) else ["nicht geschützt"]
    roh = teil.group(2)
    if ACE_RE.sub("", roh):
        return fehler + ["Eintrag nicht lesbar"]
    for art, _flags, rechte, _obj, _erbe, wer in ACE_RE.findall(roh):
        if art in VERWEHREN:
            continue
        if art not in ERLAUBEN:
            fehler.append(f"Eintragsart {art} unbekannt")
            continue
        if re.fullmatch(r"0[xX][0-9a-fA-F]+", rechte):
            mit = int(rechte, 16) & 0x4 != 0
        elif rechte and len(rechte) % 2 == 0:
            teile = [rechte[i:i + 2] for i in range(0, len(rechte), 2)]
            fremd = [t for t in teile if t not in MIT_0X4 | RECHTE_OHNE_0X4]
            if fremd:
                fehler.append(f"Recht {''.join(fremd)} unbekannt")
                continue
            mit = any(t in MIT_0X4 for t in teile)
        else:
            fehler.append(f"Rechte {rechte!r} nicht lesbar")
            continue
        if mit and wer not in SYSTEM:
            fehler.append(f"0x4 bei {wer}")
    return fehler


FALLREGEL = "fallregel.txt"
UNZULAESSIG = set('<>:"/\\|?*')
# Gerätenamen nach Microsoft, „Naming Files, Paths, and Namespaces“: COM und LPT auch mit den hochgestellten Ziffern
# ¹ ² ³ (U+00B9, U+00B2, U+00B3; Nachtrag 30.11.2026 „eine Stelle der Pfadregel“).
GERAETE = re.compile("(?:CON|PRN|AUX|NUL|CONIN\\$|CONOUT\\$|COM[0-9\u00b9\u00b2\u00b3]|LPT[0-9\u00b9\u00b2\u00b3])")
SCHLUESSEL_RE = re.compile(r"[0-9a-f]{64}")


def pfad_form_fehler(pfad):
    """Regel „Windows-Pfad“ des Vertrags; None, wenn der Pfad sie erfüllt, sonst der Grund."""
    try:
        if len(pfad.encode("utf-8")) > 1024:
            return "mehr als 1024 Byte"
    except UnicodeEncodeError:
        return "kein gültiges Unicode-Zeichen"
    if len(pfad) < 4 or not ("A" <= pfad[0] <= "Z" or "a" <= pfad[0] <= "z") or pfad[1:3] != ":\\":
        return "kein Laufwerk, Doppelpunkt und Segment"
    for seg in pfad[3:].split("\\"):
        if not seg:
            return "leeres Segment"
        if any(z in UNZULAESSIG for z in seg):
            return "unzulässiges Zeichen im Segment"
        if any(ord(z) < 0x20 or 0x7F <= ord(z) <= 0x9F for z in seg):
            return "Steuerzeichen im Segment"
        if seg[-1] in ". ":
            return "Segment endet auf Punkt oder Leerzeichen"
        stamm = seg.split(".")[0].rstrip(" ")
        stamm = "".join(chr(ord(z) - 32) if "a" <= z <= "z" else z for z in stamm)
        if GERAETE.fullmatch(stamm):
            return "Gerätename"
    return None


def schluessel_von(pfad):
    return hashlib.sha256(pfad.encode("utf-16-le")).hexdigest()


def fallregel_zeilen_pruefen(roh):
    """Prüft den Inhalt von fallregel.txt; gibt die Liste der Fehler zurück (leer = in Ordnung)."""
    fehler = []
    if not roh.endswith(b"\n") or b"\r" in roh:
        fehler.append("Zeilenende: jede Zeile endet auf genau ein LF, kein CR")
    if any(b > 0x7E or (b < 0x20 and b != 0x0A) for b in roh):
        fehler.append("Zeichen außerhalb von ASCII (oder Steuerzeichen) stehen roh in der Datei; erlaubt ist nur \\uXXXX")
    pfade, schluessel_zu_pfad, abgelehnt = {}, {}, set()
    for nr, text in enumerate(roh.decode("ascii", errors="replace").split("\n")[:-1], 1):
        try:
            obj = streng_lesen(text.encode("ascii", errors="replace"))
        except ValueError as art:
            fehler.append(f"Zeile {nr}: JSON ungültig ({art})")
            continue
        if set(obj) not in ({"pfad", "erwartet"}, {"pfad", "schluessel"}):
            fehler.append(f"Zeile {nr}: Schlüssel {sorted(obj)}, erwartet pfad mit genau einem von erwartet und schluessel")
            continue
        pfad = obj["pfad"]
        if not isinstance(pfad, str):
            fehler.append(f"Zeile {nr}: pfad ist kein Text")
            continue
        if pfad in pfade:
            fehler.append(f"Zeile {nr}: pfad doppelt (Zeile {pfade[pfad]})")
        pfade[pfad] = nr
        grund = pfad_form_fehler(pfad)
        if "erwartet" in obj:
            if obj["erwartet"] != "abgelehnt":
                fehler.append(f"Zeile {nr}: erwartet ist {obj['erwartet']!r}, nur \"abgelehnt\" ist erlaubt")
            elif grund is None:
                fehler.append(f"Zeile {nr}: als abgelehnt eingestuft, die Pfadform ist aber in Ordnung")
            abgelehnt.add(pfad)
            continue
        if grund is not None:
            fehler.append(f"Zeile {nr}: Pfadform verletzt ({grund}), eingestuft ist ein Schlüssel statt abgelehnt")
            continue
        if not isinstance(obj["schluessel"], str) or not SCHLUESSEL_RE.fullmatch(obj["schluessel"]):
            fehler.append(f"Zeile {nr}: schluessel ist keine Folge von 64 kleinen Hex-Zeichen")
            continue
        if obj["schluessel"] != schluessel_von(pfad):
            fehler.append(f"Zeile {nr}: Schlüssel falsch, gerechnet {schluessel_von(pfad)}")
        if schluessel_zu_pfad.setdefault(obj["schluessel"], pfad) != pfad:
            fehler.append(f"Zeile {nr}: derselbe Schlüssel für zwei verschiedene Pfade")
    # Pflichtinhalt (Nachtrag, Absatz „Testvektor“): jede Forderung als Paar von Pfaden, die vorkommen müssen.
    pfad_k = "C:\\Users\\beispiel\\"
    pflicht_verschieden = [
        ("C:\\Users\\beispiel\\Projekt", "C:\\Users\\beispiel\\projekt"),
        (pfad_k + "k", pfad_k + "\u212a"),
        (pfad_k + "\U00010400", pfad_k + "\U00010428"),
    ]
    pflicht_vorhanden = [pfad_k + "Stra\u00dfe", pfad_k + "\u00dcbung", pfad_k + "\u9879\u76ee"]
    for a, b in pflicht_verschieden:
        for p in (a, b):
            if p not in pfade or p in abgelehnt:
                fehler.append(f"Pflichtfall fehlt oder ist abgelehnt: {p.encode('unicode_escape').decode()}")
        if a in pfade and b in pfade and a not in abgelehnt and b not in abgelehnt:
            if schluessel_von(a) == schluessel_von(b):
                fehler.append("Pflichtfall: zwei Schreibungen ergeben denselben Schlüssel")
    for p in pflicht_vorhanden:
        if p not in pfade or p in abgelehnt:
            fehler.append(f"Pflichtfall fehlt oder ist abgelehnt: {p.encode('unicode_escape').decode()}")
    if not any(":" in p[3:] for p in abgelehnt) or not any(p.startswith("\\\\?\\") for p in abgelehnt):
        fehler.append("Pflichtfall fehlt: abgelehnt mit Doppelpunkt im Segment und mit \\\\?\\")
    # Nachtrag „eine Stelle der Pfadregel“: Gerätenamen mit hochgestellter Ziffer, mit und ohne Endung, und die Wurzel allein
    # Nachtrag „Konsolengeräte“ (01.12.2026): CONIN$ und CONOUT$, mit und ohne Endung
    for p in (pfad_k + "COM\u00b9", pfad_k + "lpt\u00b3.txt", "C:\\", pfad_k + "CONIN$", pfad_k + "conout$.txt"):
        if p not in abgelehnt:
            fehler.append(f"Pflichtfall fehlt: abgelehnt {p.encode('unicode_escape').decode()}")
    return fehler


def fallregel_pruefen(fehler):
    """Prüft fallregel.txt und die Gegenprobe; hängt Fehler an `fehler`; gibt (Zeilenzahl, Gegenproben) zurück."""
    pfad = HIER / FALLREGEL
    if not pfad.is_file():
        fehler.append(f"{FALLREGEL}: fehlt")
        return 0, 0
    roh = pfad.read_bytes()
    for f in fallregel_zeilen_pruefen(roh):
        fehler.append(f"{FALLREGEL}: {f}")
    zeilen = roh.decode("ascii", errors="replace").split("\n")[:-1]
    # Gegenprobe: eine falsche Einstufung und ein falscher Schlüssel müssen je mindestens einen Fehler ergeben.
    proben = 0
    k = next((i for i, z in enumerate(zeilen) if '"schluessel"' in z), None)
    a = next((i for i, z in enumerate(zeilen) if '"abgelehnt"' in z), None)
    muster = []
    if k is not None:
        alt = json.loads(zeilen[k])["schluessel"]
        falsch = ("0" if alt[0] != "0" else "1") + alt[1:]
        muster.append(("falscher Schlüssel", k, zeilen[k].replace(alt, falsch)))
        muster.append(("gültiger Pfad als abgelehnt", k, json.dumps({"pfad": json.loads(zeilen[k])["pfad"], "erwartet": "abgelehnt"})))
    if a is not None:
        p = json.loads(zeilen[a])["pfad"]
        muster.append(("verletzter Pfad mit Schlüssel", a, json.dumps({"pfad": p, "schluessel": schluessel_von(p)})))
    for name, i, neu in muster:
        probe = list(zeilen)
        probe[i] = neu
        if fallregel_zeilen_pruefen(("\n".join(probe) + "\n").encode("ascii", errors="replace")):
            proben += 1
        else:
            fehler.append(f"{FALLREGEL}: Gegenprobe '{name}' ergab keinen Fehler")
    if len(muster) != 3:
        fehler.append(f"{FALLREGEL}: Gegenprobe nicht möglich (braucht eine Zeile mit Schlüssel und eine abgelehnte)")
    return len(zeilen), proben


def main():
    try:
        import jsonschema
        schema = json.loads((HIER / "einschluss.schema.json").read_text(encoding="utf-8"))
        jsonschema.Draft202012Validator.check_schema(schema)
        pruefer = {form: jsonschema.Draft202012Validator(dict(schema, **{"$ref": f"#/$defs/{form}"}))
                   for form in ("konfig", "steuer")}
    except ImportError:
        if "--ohne-schema" not in sys.argv[1:]:
            print("pruefen.py: das Modul jsonschema fehlt, das Schema wäre ungeprüft; Exit 2 "
                  "(mit --ohne-schema bewusst ohne Schema prüfen)", file=sys.stderr)
            return 2
        pruefer = None
    fehler, nur_bau, zahl = [], [], 0
    dacl_arten = {"fall": 0, "gegenprobe": 0}
    gesehen = {(w, art): [] for w in EIGENSCHAFTEN for art in ("fall", "gegenprobe")}
    faelle = {p.name for p in (HIER / "faelle").glob("*.json")}
    erwartet = {p.name for p in (HIER / "erwartet").glob("*.json")}
    for name in sorted(faelle ^ erwartet):
        fehler.append(f"{name}: ohne Gegenstück")
    for name in sorted(faelle & erwartet):
        zahl += 1
        fall = json.loads((HIER / "faelle" / name).read_text(encoding="utf-8"))
        erw = json.loads((HIER / "erwartet" / name).read_text(encoding="utf-8"))
        form = fall.get("form")
        if not name.startswith(f"{form}-"):
            fehler.append(f"{name}: Name passt nicht zur Form {form}")
        if not fall.get("beschreibung"):
            fehler.append(f"{name}: ohne beschreibung")
        if form == "vm":
            for feld in ("eigenschaft", "art", "ausgangslage", "handlung", "beleg"):
                if not fall.get(feld):
                    fehler.append(f"{name}: vm ohne {feld}")
            if not erw.get("erwartet") or not erw.get("messwerte"):
                fehler.append(f"{name}: vm ohne erwartet oder messwerte")
            if not (fall.get("beleg", "").startswith("gemessen") or fall.get("beleg", "").startswith("nicht gemessen")):
                fehler.append(f"{name}: beleg beginnt nicht mit 'gemessen' oder 'nicht gemessen'")
            key = (fall.get("eigenschaft"), fall.get("art"))
            if key in gesehen:
                gesehen[key].append(name)
            else:
                fehler.append(f"{name}: Eigenschaft oder Art unbekannt {key}")
            nur_bau.append(f"{name} (Außentest VM)")
            continue
        if form == "dacl":
            if not isinstance(fall.get("sddl"), str) or not isinstance(erw.get("gueltig"), bool):
                fehler.append(f"{name}: dacl ohne sddl oder gueltig")
                continue
            gruende = dacl_fehler(fall["sddl"])
            if erw["gueltig"]:
                dacl_arten["fall"] += 1
                if gruende:
                    fehler.append(f"{name}: gültig erwartet, Regel meldet {'; '.join(gruende)}")
            else:
                dacl_arten["gegenprobe"] += 1
                if erw.get("grund") not in gruende:
                    fehler.append(f"{name}: erwartet Grund {erw.get('grund')!r}, Regel meldet {gruende or 'nichts'}")
            continue
        if form == "aufruf":
            if "exit" not in erw and "agent" not in erw:
                fehler.append(f"{name}: Aufruf ohne exit oder agent")
            nur_bau.append(f"{name} (Aufruf)")
            continue
        roh = fall["text"].encode("utf-8") if "text" in fall else base64.b64decode(fall["b64"])
        if form == "helfer":
            if "antwort" not in erw:
                fehler.append(f"{name}: helfer ohne antwort")
                continue
            if "aufrufer" in fall.get("lage", {}):
                nur_bau.append(f"{name} (Aufrufer)")
                continue
            ref = helfer_referenz(roh)
            if ref == "keine Antwort":
                if erw["antwort"] is not None:
                    fehler.append(f"{name}: ohne Zeilenende erwartet keine Antwort, steht {erw['antwort']}")
            elif ref is None:
                if not (str(erw["antwort"]).startswith("OK ") or erw["antwort"] in {"ABGELEHNT ohne_sperre", "ABGELEHNT intern"}):
                    fehler.append(f"{name}: wohlgeformte Zeile, erwartet aber {erw['antwort']}")
                nur_bau.append(f"{name} ({erw['antwort']}, hängt an der Lage)")
            elif ref != erw["antwort"]:
                fehler.append(f"{name}: Referenz {ref}, erwartet {erw['antwort']}")
            continue
        if form not in PRAEFIX:
            fehler.append(f"{name}: Form {form} unbekannt")
            continue
        pre = PRAEFIX[form]
        code = None if erw["gueltig"] else erw["code"]
        if code is not None and not code.startswith(pre):
            fehler.append(f"{name}: Code ohne Präfix {pre}")
            continue
        code = code.removeprefix(pre) if code else None
        groesse = groesse_stufe_1(form, roh)
        if groesse > GRENZE:
            if code != "zu_gross":
                fehler.append(f"{name}: {groesse} Byte, erwartet aber {erw}")
            continue
        if code == "zu_gross":
            fehler.append(f"{name}: erwartet zu_gross bei {groesse} Byte")
            continue
        try:
            obj = streng_lesen(roh)
        except (ValueError, UnicodeDecodeError) as art:
            if code != "json_ungueltig":
                fehler.append(f"{name}: JSON ungültig ({art}), erwartet {erw}")
            continue
        if code == "json_ungueltig":
            fehler.append(f"{name}: JSON lesbar, erwartet aber json_ungueltig")
            continue
        if form == "steuer" and code is None and "lage" not in fall and fall["text"].count("\n") != 1:
            fehler.append(f"{name}: Steuerzeile ohne genau ein LF am Ende")
        if pruefer is None:
            continue
        nimmt_an = pruefer[form].is_valid(obj)
        if code is None and not nimmt_an:
            fehler.append(f"{name}: gültiger Fall, Schema lehnt ab: {next(pruefer[form].iter_errors(obj)).message}")
        elif code in SCHEMA_CODES[form] and nimmt_an and name not in SCHEMA_BLIND:
            fehler.append(f"{name}: Schema nimmt an, erwartet {erw['code']}")
        elif code is not None and (code not in SCHEMA_CODES[form] or name in SCHEMA_BLIND):
            if code not in SCHEMA_CODES[form] and not nimmt_an:
                fehler.append(f"{name}: Schema lehnt ab, obwohl {erw['code']} erst eine spätere Stufe ist")
            nur_bau.append(f"{name} ({erw['code']}, Schema {'nimmt an' if nimmt_an else 'lehnt ab'})")
    for (w, art), namen in gesehen.items():
        if len(namen) != 1:
            fehler.append(f"{w}: {len(namen)} Fälle der Art {art}, erwartet genau 1")
    if dacl_arten["fall"] < 1 or dacl_arten["gegenprobe"] < 1:
        fehler.append(f"dacl: {dacl_arten['fall']} Fälle und {dacl_arten['gegenprobe']} Gegenproben, erwartet je mindestens 1")
    fall_zeilen, fall_proben = fallregel_pruefen(fehler)
    print(f"{zahl} Fälle, {len(fehler)} Fehler, Schema {'geprüft' if pruefer else 'NICHT geprüft (--ohne-schema, jsonschema fehlt)'}")
    print(f"  {FALLREGEL}: {fall_zeilen} Zeilen, Gegenprobe {fall_proben} von 3")
    print(f"  dacl: {dacl_arten['fall']} Fälle, {dacl_arten['gegenprobe']} Gegenproben (0x4 nur bei SY)")
    for zeile in nur_bau:
        print(f"  erst mit dem Bau prüfbar: {zeile}")
    for zeile in fehler:
        print(f"  FEHLER {zeile}")
    return 1 if fehler else 0


if __name__ == "__main__":
    sys.exit(main())
