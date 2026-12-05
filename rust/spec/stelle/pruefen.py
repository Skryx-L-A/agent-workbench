#!/usr/bin/env python3
"""Prüft die Fälle der Hülle unter Windows (Vertrag 6, Abschnitt 16.9) gegen ein eigenes kleines Modell.

Aufruf: python3 -I -B pruefen.py (aus dem Ordner dieses Vertrags; das Tor vertraege ruft es mit uv)
Exit 0, wenn jeder Fall stimmt und jede Gegenprobe mindestens einen Fall rot macht.

Die Fälle stehen in faelle-windows/konfig.json (Installationskonfiguration in Windows-Form, 16.4) und
faelle-windows/rechte.json (Prüfung der Zugriffslisten, 16.5). Jeder Fall trägt seine Erwartung von Hand; das Modell
rechnet sie nach. Die Fälle laufen auf jedem System, weil sie nur Text und eine Beschreibung der Liste lesen. Den Bau
prüfen sie erst, wenn ein Rust-Test sie liest (16.9); bis dahin sind sie für den Bau rot.

Das Modell folgt den Regeln von `winpfad::ist_windows_pfad` und von `winsys` (`eigen_pruefen`, `verwaltet_pruefen`,
`eltern_pruefen`); die Regel `kette_datei` ist neu in 16.5. Weicht der Vertragstext vom Modell ab, gilt der Vertragstext.
"""
import hashlib
import json
import re
import struct
import sys
from pathlib import Path

HIER = Path(__file__).resolve().parent
ORDNER = HIER / "faelle-windows"

# --- Kennungen ---------------------------------------------------------------------------------------------------------

ADMINISTRATOREN = "S-1-5-32-544"
SYSTEM = "S-1-5-18"
TEIL = r"(0|[1-9][0-9]{0,9})"
PERSON = re.compile(rf"^S-1-(5-21|12-1)-{TEIL}-{TEIL}-{TEIL}-{TEIL}$")
DIENST = re.compile(rf"^S-1-5-80-{TEIL}-{TEIL}-{TEIL}-{TEIL}-{TEIL}$")


def teile_gut(sid):
    """Keine Teilzahl über 4294967295 (die Form prüft der Ausdruck)."""
    return all(int(t) <= 4294967295 for t in sid.split("-")[3:])


def ist_person(sid):
    return isinstance(sid, str) and PERSON.match(sid) is not None and teile_gut(sid)


def ist_dienst(sid):
    return isinstance(sid, str) and DIENST.match(sid) is not None and teile_gut(sid)


def dienst_sid(name):
    """`Sid::dienst` aus Vertrag peerkanal: SHA-1 über den Namen in Großbuchstaben als UTF-16LE, fünf Zahlen little-endian."""
    h = hashlib.sha1(name.upper().encode("utf-16-le")).digest()
    return "S-1-5-80-" + "-".join(str(z) for z in struct.unpack("<5I", h))


# --- Pfadform (winpfad::ist_windows_pfad) --------------------------------------------------------------------------------

def ist_verboten(c):
    o = ord(c)
    return c in '<>:"/|?*' or o <= 0x1F or 0x7F <= o <= 0x9F


def ist_geraet(segment):
    name = segment.split(".")[0].rstrip(" ")
    if name.upper() in ("CONIN$", "CONOUT$"):
        return True
    vorsatz = "".join(c.upper() if c.isascii() else c for c in name[:3])
    rest = name[3:]
    if vorsatz in ("CON", "PRN", "AUX", "NUL") and rest == "":
        return True
    if vorsatz in ("COM", "LPT") and len(rest) == 1:
        return rest.isascii() and rest.isdigit() or rest in ("¹", "²", "³")
    return False


def ist_segment(s):
    return s != "" and not s.endswith((".", " ")) and not any(ist_verboten(c) for c in s) and not ist_geraet(s)


def ist_windows_pfad(text):
    if not isinstance(text, str) or len(text.encode("utf-8")) > 1024 or len(text) < 3:
        return False
    if not (text[0].isascii() and text[0].isalpha() and text[1] == ":" and text[2] == "\\"):
        return False
    return all(ist_segment(s) for s in text[3:].split("\\"))


def pfad_gleich(a, b):
    """`winpfad::pfad_gleich`: gleich nach der einfachen Groß- oder der einfachen Kleinschreibung je Zeichen."""
    def je(t, f):
        return [f(c) if len(f(c)) == 1 else c for c in t]
    return je(a, str.upper) == je(b, str.upper) or je(a, str.lower) == je(b, str.lower)


# --- Strenges Lesen (form::objekt_lesen) ---------------------------------------------------------------------------------

class Doppelt(Exception):
    pass


def paare(liste):
    namen = [k for k, _ in liste]
    if len(set(namen)) != len(namen):
        raise Doppelt()
    return dict(liste)


def konstante(_text):
    raise ValueError("keine Zahl")


def zahl(text):
    wert = float(text)
    if wert in (float("inf"), float("-inf")):
        raise ValueError("unendlich")
    return wert


def objekt_lesen(roh):
    if roh.startswith(b"\xef\xbb\xbf"):
        return None
    try:
        text = roh.decode("utf-8")
        wert = json.loads(text, object_pairs_hook=paare, parse_constant=konstante, parse_float=zahl)
    except (UnicodeDecodeError, ValueError, Doppelt):
        return None
    return wert if isinstance(wert, dict) else None


# --- Installationskonfiguration in Windows-Form (16.4) ------------------------------------------------------------------

SCHLUESSEL = {"fassung", "erlaubt", "einstellungen", "schluessel_h1", "protokoll", "personenbezug", "vorgabe"}
PFADE = ("einstellungen", "schluessel_h1", "protokoll", "personenbezug", "vorgabe")
ARTEN = ("kern", "hub", "mensch")
KANAL = {"kern": "stelle-kern", "hub": "stelle-hub", "mensch": "stelle-mensch"}
UNGUELTIG = {"fehler": "konfig_ungueltig"}


def konfig_lesen(roh, eigen, m=frozenset()):
    """Gibt die Erwartung eines Falls zurück: `{"fehler": …}` oder `{"startform", "kern", "hub", "mensch", "kanaele"}`."""
    o = objekt_lesen(roh)
    if o is None:
        return UNGUELTIG
    erlaubte = SCHLUESSEL | ({"ordner"} if "ordner_erlaubt" in m else set())
    if not SCHLUESSEL <= set(o) or not set(o) <= erlaubte:
        return UNGUELTIG
    if type(o["fassung"]) is not int or o["fassung"] != 1:
        return UNGUELTIG
    e = o["erlaubt"]
    if not isinstance(e, dict) or set(e) != set(ARTEN):
        return UNGUELTIG
    listen = {}
    for art in ARTEN:
        liste = e[art]
        if not isinstance(liste, list) or len(liste) > 64:
            return UNGUELTIG
        sids = []
        for eintrag in liste:
            if not isinstance(eintrag, dict) or set(eintrag) != {"sid", "appcontainer_sid"}:
                return UNGUELTIG
            if eintrag["appcontainer_sid"] is not None and "appcontainer_angenommen" not in m:
                return UNGUELTIG
            sid = eintrag["sid"]
            gut = ist_dienst(sid) or (ist_person(sid) and "hub_person" in m) if art == "hub" else ist_person(sid)
            if not gut:
                return UNGUELTIG
            if art == "hub" and sid == eigen and "eigene_sid_im_hub" not in m:
                return UNGUELTIG
            if sid in sids:
                return UNGUELTIG
            sids.append(sid)
        listen[art] = sids
    leer = [art for art in ARTEN if not listen[art]]
    startform = len(leer) == 3
    if not startform:
        if "startform_teilweise" not in m:
            if not listen["kern"] or not listen["mensch"]:
                return UNGUELTIG
        if "zwei_personen" not in m:
            if len(listen["kern"]) > 1 or len(listen["mensch"]) > 1 or listen["kern"] != listen["mensch"]:
                return UNGUELTIG
    for k in PFADE:
        wert = o[k]
        if "pfad_ohne_form" in m:
            if not (isinstance(wert, str) and re.match(r"^[A-Za-z]:\\.", wert)):
                return UNGUELTIG
        elif not ist_windows_pfad(wert):
            return UNGUELTIG
    for i, a in enumerate(PFADE):
        for b in PFADE[i + 1:]:
            if pfad_gleich(o[a], o[b]):
                return UNGUELTIG
    return {
        "startform": startform,
        "kern": listen["kern"],
        "hub": listen["hub"],
        "mensch": listen["mensch"],
        "kanaele": [KANAL[a] for a in ARTEN if listen[a]],
    }


# --- Zugriffslisten (16.5) -----------------------------------------------------------------------------------------------

ALLES = 0x001F01FF
LESEN_SCHREIBEN = 0x0012019F
FLAGS = {"oi", "ci", "nur_vererben", "geerbt"}
VERBOTEN_FUER_LESER = (0x0002 | 0x0010 | 0x0040 | 0x0100 | 0x00010000 | 0x00040000 | 0x00080000 | 0x01000000
                       | 0x02000000 | 0x10000000 | 0x40000000)
ANHAENGEN_UNTERORDNER = 0x0004
ELTERN_VERBOTEN = 0x00010000 | 0x0040 | 0x00040000 | 0x00080000 | 0x10000000 | 0x02000000


def verwaltung(sid):
    return sid in (ADMINISTRATOREN, SYSTEM)


def eintraege(sd):
    return [(e["typ"], e["sid"], int(e["maske"], 16), set(e["flags"])) for e in sd["liste"]]


def eigen_pruefen(sd, eigen, art, m=frozenset()):
    """`winsys` `eigen_pruefen`: Besitzer eigen, Liste geschützt, nichts geerbt, erlaubt nur eigen und SYSTEM, eigen hat das Recht der Art."""
    if sd["besitzer"] != eigen:
        return "fremd"
    if sd["liste"] is None or not sd["geschuetzt"]:
        return "offen"
    noetig = LESEN_SCHREIBEN if art == "datei" else ALLES
    jeder_gut = all(
        ("geerbt" not in f or "geerbt_erlaubt" in m)
        and (t == "verboten" or (t == "erlaubt" and (s in (eigen, SYSTEM) or "schluessel_fuer_person_lesbar" in m)))
        for t, s, _, f in eintraege(sd))
    eigen_darf = any(t == "erlaubt" and "nur_vererben" not in f and s == eigen and mk & noetig == noetig
                     for t, s, mk, f in eintraege(sd))
    return "ok" if jeder_gut and eigen_darf else "offen"


def kette_datei(sd, eigen, m=frozenset()):
    """Neu (16.5): Datei der Kette. Wie `eigen_pruefen` für eine Datei, aber die Liste darf vom eigenen Ordner geerbt sein."""
    if sd["besitzer"] != eigen:
        return "fremd"
    if sd["liste"] is None:
        return "offen"
    jeder_gut = all(t == "verboten" or (t == "erlaubt" and (s in (eigen, SYSTEM) or "kette_fremder_schreiber" in m))
                    for t, s, _, _ in eintraege(sd))
    eigen_darf = any(t == "erlaubt" and "nur_vererben" not in f and s == eigen and mk & LESEN_SCHREIBEN == LESEN_SCHREIBEN
                     for t, s, mk, f in eintraege(sd))
    return "ok" if jeder_gut and eigen_darf else "offen"


def verwaltet_pruefen(sd, leser, art, m=frozenset()):
    """`winsys` `verwaltet_pruefen`: Besitzer Administratoren oder SYSTEM, geschützt, nichts geerbt, der Leser ohne Schreibrecht."""
    if not verwaltung(sd["besitzer"]) and "besitzer_ungeprueft" not in m:
        return "fremd"
    if sd["liste"] is None or not sd["geschuetzt"]:
        return "offen"
    verboten = VERBOTEN_FUER_LESER | (ANHAENGEN_UNTERORDNER if art == "datei" else 0)
    if "leser_schreibt" in m:
        verboten = 0
    for t, s, mk, f in eintraege(sd):
        if "geerbt" in f:
            return "offen"
        if t == "verboten":
            continue
        if t != "erlaubt":
            return "offen"
        if s == leser:
            if mk & verboten:
                return "offen"
        elif not verwaltung(s):
            return "offen"
    return "ok"


def eltern_pruefen(sd, m=frozenset()):
    """`winsys` `eltern_pruefen`: Besitzer Administratoren oder SYSTEM; kein anderes Konto darf löschen, umbenennen oder die Liste ändern."""
    if not verwaltung(sd["besitzer"]):
        return "fremd"
    if sd["liste"] is None:
        return "offen"
    for t, s, mk, f in eintraege(sd):
        if "nur_vererben" in f or t == "verboten":
            continue
        if t != "erlaubt" or not (verwaltung(s) or mk & ELTERN_VERBOTEN == 0):
            return "offen"
    return "ok"


def rechte(fall, eigen, m=frozenset()):
    sd, regel = fall["sd"], fall["regel"]
    if regel == "eigen_datei":
        return eigen_pruefen(sd, eigen, "datei", m)
    if regel == "eigen_ordner":
        return eigen_pruefen(sd, eigen, "ordner", m)
    if regel == "kette_datei":
        return kette_datei(sd, eigen, m)
    if regel == "verwaltet_datei":
        return verwaltet_pruefen(sd, eigen, "datei", m)
    if regel == "verwaltet_ordner":
        return verwaltet_pruefen(sd, eigen, "ordner", m)
    if regel == "eltern":
        return eltern_pruefen(sd, m)
    raise ValueError(f"unbekannte Regel {regel}")


# --- Lauf ----------------------------------------------------------------------------------------------------------------

GEGENPROBEN = {
    # 16.10: jede muss mindestens einen Fall rot machen
    "appcontainer_angenommen": "konfig",
    "hub_person": "konfig",
    "eigene_sid_im_hub": "konfig",
    "zwei_personen": "konfig",
    "startform_teilweise": "konfig",
    "ordner_erlaubt": "konfig",
    "pfad_ohne_form": "konfig",
    "schluessel_fuer_person_lesbar": "rechte",
    "geerbt_erlaubt": "rechte",
    "kette_fremder_schreiber": "rechte",
    "leser_schreibt": "rechte",
    "besitzer_ungeprueft": "rechte",
}
REGELN = {"eigen_datei", "eigen_ordner", "kette_datei", "verwaltet_datei", "verwaltet_ordner", "eltern"}
NAME = re.compile(r"^[a-z0-9][a-z0-9-]{0,63}$")


def form_pruefen(fehler, k, r):
    for datei, inhalt, felder in (("konfig.json", k, {"beschreibung", "eigen_dienst", "eigen_sid", "faelle"}),
                                  ("rechte.json", r, {"beschreibung", "eigen_dienst", "eigen_sid", "faelle"})):
        if set(inhalt) != felder:
            fehler.append(f"{datei}: Felder {sorted(inhalt)} statt {sorted(felder)}")
    namen = set()
    for f in k["faelle"]:
        if set(f) != {"name", "beschreibung", "text", "erwartet"} or not NAME.match(f["name"]) or not f["name"].startswith("k-"):
            fehler.append(f"konfig.json: Fall {f.get('name')} hat nicht die Form")
        namen.add(f.get("name"))
    for f in r["faelle"]:
        if set(f) != {"name", "beschreibung", "regel", "sd", "erwartet"} or not NAME.match(f["name"]) or not f["name"].startswith("r-"):
            fehler.append(f"rechte.json: Fall {f.get('name')} hat nicht die Form")
        elif f["regel"] not in REGELN or f["erwartet"] not in ("ok", "fremd", "offen"):
            fehler.append(f"rechte.json: Fall {f['name']}: Regel oder Erwartung unbekannt")
        elif set(f["sd"]) != {"besitzer", "geschuetzt", "liste"}:
            fehler.append(f"rechte.json: Fall {f['name']}: sd hat nicht die Form")
        elif f["sd"]["liste"] is not None:
            for e in f["sd"]["liste"]:
                if (set(e) != {"typ", "sid", "maske", "flags"} or e["typ"] not in ("erlaubt", "verboten")
                        or not re.match(r"^0x[0-9a-f]{1,8}$", e["maske"]) or not set(e["flags"]) <= FLAGS):
                    fehler.append(f"rechte.json: Fall {f['name']}: Eintrag {e} hat nicht die Form")
        namen.add(f.get("name"))
    if len(namen) != len(k["faelle"]) + len(r["faelle"]):
        fehler.append("ein Fallname steht doppelt")


def main():
    k = json.loads((ORDNER / "konfig.json").read_text(encoding="utf-8"))
    r = json.loads((ORDNER / "rechte.json").read_text(encoding="utf-8"))
    fehler = []
    form_pruefen(fehler, k, r)
    for inhalt, datei in ((k, "konfig.json"), (r, "rechte.json")):
        if inhalt["eigen_sid"] != dienst_sid(inhalt["eigen_dienst"]):
            fehler.append(f"{datei}: eigen_sid ist nicht Sid::dienst({inhalt['eigen_dienst']!r})")
    if fehler:
        print("\n".join(fehler))
        return 1
    eigen = k["eigen_sid"]

    def lauf(m=frozenset()):
        rot = []
        for f in k["faelle"]:
            if konfig_lesen(f["text"].encode("utf-8"), eigen, m) != f["erwartet"]:
                rot.append(f["name"])
        for f in r["faelle"]:
            if rechte(f, r["eigen_sid"], m) != f["erwartet"]:
                rot.append(f["name"])
        return rot

    rot = lauf()
    for name in rot:
        fehler.append(f"Fall {name}: das Modell rechnet etwas anderes als die Erwartung")
    for g in GEGENPROBEN:
        if not lauf(frozenset({g})):
            fehler.append(f"Gegenprobe {g} macht keinen Fall rot")
    # Jede Regel und beide Ergebnisse jeder Art kommen vor.
    for regel in REGELN:
        if not any(f["regel"] == regel and f["erwartet"] == "ok" for f in r["faelle"]):
            fehler.append(f"rechte.json: kein gültiger Fall der Regel {regel}")
        if not any(f["regel"] == regel and f["erwartet"] != "ok" for f in r["faelle"]):
            fehler.append(f"rechte.json: keine Ablehnung der Regel {regel}")
    if fehler:
        print("\n".join(fehler))
        return 1
    print(f"stelle faelle-windows: {len(k['faelle'])} Fälle der Konfiguration, {len(r['faelle'])} Fälle der Rechte, "
          f"{len(GEGENPROBEN)} Gegenproben je rot, ok")
    return 0


if __name__ == "__main__":
    sys.exit(main())
