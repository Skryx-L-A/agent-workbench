#!/usr/bin/env python3
"""Fallbauer des Nachtrags „Pseudonym zu einer Kennung für brain_mensch“ (README.md in diesem Ordner). Nur Standardbibliothek.

Aufruf: python3 -I -B rust/spec/stelle/fassung2/pseudonym/bau_faelle.py
Schreibt faelle/<name>.json. Eine kleine Referenz rechnet Kern, Hülle und Speicher nach: Stufen 0, 2, 3 und 4, die Grenze je
Fenster, die Vorsilbe `bm-`, das Pseudonym nach Vertrag 9, Abschnitt 3, und die Zeilen `vorgang.abgelehnt` in RFC 8785 mit
Kette. Jeder Schritt trägt seine Absicht von Hand (Pseudonym oder Code); weicht die Referenz ab, schreibt das Skript nichts und
endet mit 1. Bei gleichem Stand ist die Ausgabe Byte für Byte gleich. Alle Kennungen, Schlüssel und Geheimnisse sind erfunden.

Gegenproben: bauen(mutant="G1") .. "G10" rechnet mit einem Fehler der Referenz (README, Abschnitt 6).

Der Fall p-admins-zwei-wege trägt dazu den Block `admins` (README, Abschnitt 5a): Die Liste `admins` der Firmenvorgabe nennt
Konten. Jeder Nutzer der Liste bildet beim Laden aus jedem Namen über uid oder SID die Kennung und fragt die Stelle nach
person(kennung), der Dienst mit der Art kern, braind mit der Art brain_mensch. Ein Name ohne Konto ergibt keine Anfrage und
keinen Admin.
"""
from __future__ import annotations

import hashlib
import hmac
import json
import re
import sys
from datetime import datetime, timezone
from pathlib import Path

HIER = Path(__file__).resolve().parent
NULL64 = "0" * 64
GRENZE = 64
LADEN = 1795179540000  # wie die Ladezeit der Fälle von Vertrag 6
FENSTER = 60000
T0 = LADEN + 60000
SCHLUESSEL_HEX = "5c" * 32
FORM_MENSCH = re.compile(r"^[a-z0-9][a-z0-9._-]{0,60}$")
FORM_KERN = re.compile(r"^[a-z0-9][a-z0-9._-]{0,63}$")
VORSILBEN = ("ps_", "ft_", "eh_")
ARTEN = ["kern", "hub", "brain", "brain_mensch", "mensch", "hersteller", "takt", "agent", "unbekannt"]
GRUENDE = {
    "stelle.aufrufer_nicht_erlaubt": "Aufrufer nicht erlaubt",
    "stelle.eingabe_ungueltig": "Eingabe ungueltig",
    "stelle.pseudonym_grenze": "Zu viele Pseudonymanfragen",
}


def jcs(obj) -> str:
    """RFC 8785 für die Werte dieser Fälle: Objekte, ASCII-Texte, Ganzzahlen, null."""
    text = json.dumps(obj, sort_keys=True, separators=(",", ":"), ensure_ascii=True)
    if "\\u" in text:
        raise ValueError("nur ASCII ohne Steuerzeichen")
    return text


def zeit(ms: int) -> str:
    d = datetime.fromtimestamp(ms / 1000, tz=timezone.utc)
    return d.strftime("%Y-%m-%dT%H:%M:%S.") + f"{ms % 1000:03d}Z"


def pseudonym(schluessel_hex: str, geheimnis_hex: str) -> str:
    mac = hmac.new(bytes.fromhex(schluessel_hex), b"wb-person-pseudonym\n" + bytes.fromhex(geheimnis_hex), hashlib.sha256)
    return "ps_" + mac.hexdigest()[:32]


def form_ok(art: str, eingabe, mutant: str | None) -> bool:
    if not isinstance(eingabe, dict) or set(eingabe) != {"kennung"} or not isinstance(eingabe["kennung"], str):
        return False
    k = eingabe["kennung"]
    if art == "brain_mensch":
        vorsilben = VORSILBEN[1:] if mutant == "G6" else VORSILBEN
        return bool(FORM_MENSCH.match(k)) and not k.startswith(vorsilben)
    verboten = ("ps_", "ft_") if mutant == "G8" else ("ps_", "ft_", "bm-")
    return bool(FORM_KERN.match(k)) and not k.startswith(verboten)


class Stelle:
    """Kern und Hülle für diesen einen Vorgang, mit dem Speicher von Vertrag 9."""

    def __init__(self, fall: dict, mutant: str | None):
        self.mutant = mutant
        self.schluessel = fall["speicher"]["schluessel"]
        self.personen = dict(fall["speicher"]["personen"])
        self.laden = fall["laden_ms"]
        self.fenster_ms = fall["fenster_ms"]
        self.zaehler = {}
        self.vorher = NULL64
        self.zeilen = 0

    def zeile(self, obj: dict) -> dict:
        text = jcs({**obj, "fassung": 2, "vorher": self.vorher})
        h = hashlib.sha256(text.encode()).hexdigest()
        self.vorher, self.zeilen = h, self.zeilen + 1
        return {"text": text, "sha256": h}

    def ablehnen(self, art: str, code: str, jetzt: int) -> dict:
        z = self.zeile({"aktionsname": "vorgang.abgelehnt", "anfrage": None, "aufrufer": art, "ergebnis": "abgelehnt",
                        "grund": code, "vorgang": "person.pseudonym", "zeit": zeit(jetzt)})
        return {"antwort": {"ok": False, "code": code, "grund": GRUENDE[code]}, "zeilen": [z]}

    def schritt(self, s: dict) -> dict:
        art, jetzt, eingabe = s["aufrufer"], s["jetzt_ms"], s["eingabe"]
        erlaubt = {"kern", "brain_mensch"} | ({"brain"} if self.mutant == "G4" else set())
        if art not in erlaubt:
            return self.ablehnen(art, "stelle.aufrufer_nicht_erlaubt", jetzt)
        if not form_ok(art, eingabe, self.mutant):
            return self.ablehnen(art, "stelle.eingabe_ungueltig", jetzt)
        if art != "kern":
            fenster = 0 if self.mutant == "G7" else (jetzt - self.laden) // self.fenster_ms
            grenze = GRENZE + 1 if self.mutant == "G3" else GRENZE
            if self.mutant != "G2" and self.zaehler.get(fenster, 0) >= grenze:
                return self.ablehnen(art, "stelle.pseudonym_grenze", jetzt)
            self.zaehler[fenster] = self.zaehler.get(fenster, 0) + 1
        kennung = eingabe["kennung"]
        ablage = kennung if art == "kern" or self.mutant == "G1" else "bm-" + kennung
        if ablage not in self.personen:
            if "zufall" not in s and self.mutant is None:
                raise ValueError("neue Person ohne zufall im Schritt")
            # Nur eine Gegenprobe legt eine Person an, die der Fall nicht als neu vorsieht.
            self.personen[ablage] = s.get("zufall") or hashlib.sha256(ablage.encode()).hexdigest()
        antwort = {"ok": True, "ergebnis": "pseudonym", "pseudonym": pseudonym(self.schluessel, self.personen[ablage])}
        if self.mutant == "G5":
            antwort["kennung"] = kennung
        return {"antwort": antwort, "zeilen": []}


# --- Fälle ---

def hexzahl(n: int) -> str:
    return f"{n:064x}"


ANNA, BEN = hexzahl(0xA1), hexzahl(0xB2)
LOKAL = hexzahl(0xC3)


def speicher(**personen):
    return {"schluessel": SCHLUESSEL_HEX, "personen": dict(sorted(personen.items()))}


def bm(kennung, t, zufall=None, absicht="ps"):
    s = {"aufrufer": "brain_mensch", "jetzt_ms": t, "eingabe": {"kennung": kennung}}
    if zufall:
        s["zufall"] = zufall
    return s, absicht


def roh(aufrufer, eingabe, t, absicht, zufall=None):
    s = {"aufrufer": aufrufer, "jetzt_ms": t, "eingabe": eingabe}
    if zufall:
        s["zufall"] = zufall
    return s, absicht


ADMINS_LISTE = ["anna", "ben", "zoe"]
ADMINS_KONTEN = {"anna": "uid-1001", "ben": "sid-s-1-5-21-1000-2000-3000-1104"}
# Die Nutzer der Liste und die Art, mit der jeder bei der Stelle fragt (README, Abschnitt 5a).
NUTZER = (("dienst", "kern"), ("braind", "brain_mensch"))


def admins_schritte(t: int, mutant: str | None):
    """Die Anfragen beim Laden der Liste `admins`, je Nutzer in der Reihenfolge der Liste.

    Gibt [(schritt, absicht, nutzer)]. Ein Name ohne Konto ergibt keine Anfrage (fail closed). G9 fragt statt dessen mit
    dem Namen als Kennung; G10 lässt braind mit der Art kern fragen.
    """
    aus = []
    for nutzer, art in NUTZER:
        if mutant == "G10":
            art = "kern"
        for name in ADMINS_LISTE:
            kennung = ADMINS_KONTEN.get(name)
            if kennung is None:
                if mutant != "G9":
                    continue
                kennung = name
            s = {"aufrufer": art, "jetzt_ms": t, "eingabe": {"kennung": kennung}, "zufall": hexzahl(0x300 + len(aus))}
            aus.append((s, "ps", nutzer))
            t += 1
    return aus


def faelle(mutant: str | None = None):
    t = []
    t.append(("p-mensch-bekannt-und-neu", "Eine bekannte Person bekommt ihr Pseudonym, eine neue wird angelegt; dieselbe Kennung "
              "ergibt dasselbe Pseudonym; keine Antwort mit Pseudonym schreibt eine Zeile",
              speicher(**{"bm-anna": ANNA}),
              [bm("anna", T0), bm("ben", T0 + 1, BEN), bm("ben", T0 + 2, hexzahl(0xEE)), bm("anna", T0 + 3)]))
    t.append(("p-getrennt-vom-kern", "Dieselbe Kennung uid-1000 auf dem lokalen Weg und von braind ergibt zwei Pseudonyme; "
              "eine Kennung des Kerns mit bm- ist ungueltig",
              speicher(**{"uid-1000": LOKAL}),
              [roh("kern", {"kennung": "uid-1000"}, T0, "ps"), bm("uid-1000", T0 + 1, hexzahl(0xD4)),
               roh("kern", {"kennung": "bm-uid-1000"}, T0 + 2, "stelle.eingabe_ungueltig"),
               roh("kern", {"kennung": "bm-anna"}, T0 + 3, "stelle.eingabe_ungueltig")]))
    t.append(("p-nur-kern-und-mensch", "Nur kern und brain_mensch fragen; jede andere Art wird vor der Form abgelehnt, mit Zeile",
              speicher(**{"bm-anna": ANNA}),
              [roh(a, {"kennung": "anna"}, T0 + i, "stelle.aufrufer_nicht_erlaubt")
               for i, a in enumerate(["brain", "hub", "mensch", "hersteller", "takt", "agent", "unbekannt"])]
              + [roh("brain", {"x": 1}, T0 + 9, "stelle.aufrufer_nicht_erlaubt")]))
    lang61, lang62 = "a" * 61, "a" * 62
    falsch = [{"kennung": "Anna"}, {"kennung": ""}, {"kennung": lang62}, {"kennung": "ps_anna"}, {"kennung": "ft_anna"},
              {"kennung": "eh_anna"}, {"kennung": "-anna"}, {"kennung": "an na"}, {"kennung": "anna", "raum": "kern"}, {},
              {"kennung": 7}, {"kennung": None}, []]
    t.append(("p-form", "Form der Kennung von brain_mensch: 61 Zeichen gelten, jede andere Form ist ungueltig und schreibt eine Zeile",
              speicher(),
              [roh("brain_mensch", e, T0 + i, "stelle.eingabe_ungueltig") for i, e in enumerate(falsch)]
              + [bm(lang61, T0 + 20, hexzahl(0xF6)), bm("a.b_c-9", T0 + 21, hexzahl(0xF7))]))
    grenze = [bm(f"p{i:02d}", T0 + i, hexzahl(0x100 + i)) for i in range(GRENZE - 2)]
    grenze.append(roh("brain_mensch", {"kennung": "Gross"}, T0 + 100, "stelle.eingabe_ungueltig"))
    grenze += [bm("anna", T0 + 101), bm("anna", T0 + 102)]
    grenze.append(bm("anna", T0 + 103, absicht="stelle.pseudonym_grenze"))
    grenze.append(bm("neu-im-fenster", T0 + 104, hexzahl(0x200), absicht="stelle.pseudonym_grenze"))
    grenze.append(roh("kern", {"kennung": "uid-1000"}, T0 + 105, "ps", hexzahl(0x201)))
    grenze.append(bm("anna", T0 + FENSTER - 1, absicht="stelle.pseudonym_grenze"))
    grenze.append(bm("anna", T0 + FENSTER))
    grenze.append(bm("neu-im-fenster", T0 + FENSTER + 1, hexzahl(0x202)))
    t.append(("p-grenze", "64 Antworten mit Pseudonym je Fenster fuer brain_mensch, die 65. Anfrage wird abgelehnt; eine "
              "ungueltige zaehlt nicht; kern hat keine Grenze; im naechsten Fenster wieder frei",
              speicher(**{"bm-anna": ANNA}), grenze))
    t.append(("p-antwort-ohne-kennung", "Keine Antwort nennt die Kennung, keine Zeile die Kennung oder ein Pseudonym",
              speicher(**{"bm-qkx-anna": ANNA}),
              [bm("qkx-anna", T0), roh("hub", {"kennung": "qkx-anna"}, T0 + 1, "stelle.aufrufer_nicht_erlaubt"),
               bm("qkx-ben", T0 + 2, BEN), roh("brain_mensch", {"kennung": "qkx-anna", "qkx": "x"}, T0 + 3,
                                               "stelle.eingabe_ungueltig")]))
    t.append(("p-admins-zwei-wege", "Die Liste admins nennt Konten: der Dienst (kern) und braind (brain_mensch) bilden je "
              "Konto ein eigenes Pseudonym; ein Name ohne Konto ergibt keine Anfrage und keinen Admin",
              speicher(), admins_schritte(T0, mutant)))
    return t


def bauen(mutant: str | None = None):
    """Gibt (fehler, {"faelle/<name>.json": obj})."""
    fehler, aus = [], {}
    for name, beschreibung, sp, schritte in faelle(mutant):
        fall = {"beschreibung": beschreibung, "laden_ms": LADEN, "fenster_ms": FENSTER, "speicher": sp, "schritte": []}
        st = Stelle(fall, mutant)
        admins = {"liste": ADMINS_LISTE, "konten": ADMINS_KONTEN, "dienst": [], "braind": []}
        for i, (s, absicht, *nutzer) in enumerate(schritte):
            erw = st.schritt(s)
            if nutzer and erw["antwort"]["ok"]:
                admins[nutzer[0]].append(erw["antwort"]["pseudonym"])
            if mutant is None:
                ist = "ps" if erw["antwort"]["ok"] else erw["antwort"]["code"]
                if ist != absicht:
                    fehler.append(f"{name} Schritt {i + 1}: Referenz {ist}, Absicht {absicht}")
                if "kennung" in s["eingabe"] if isinstance(s["eingabe"], dict) else False:
                    k = s["eingabe"]["kennung"]
                    if isinstance(k, str) and len(k) >= 3 and (k in jcs(erw["antwort"]) or
                                                               any(k in z["text"] for z in erw["zeilen"])):
                        fehler.append(f"{name} Schritt {i + 1}: Kennung in Antwort oder Zeile")
                if any("ps_" in z["text"] for z in erw["zeilen"]):
                    fehler.append(f"{name} Schritt {i + 1}: Pseudonym in einer Zeile")
            fall["schritte"].append({**s, "erwartet": erw})
        if name == "p-admins-zwei-wege":
            fall["admins"] = admins
            if mutant is None:
                fehler += admins_pruefen(name, admins)
        fall["ende"] = {"personen": sorted(st.personen), "zeilen": st.zeilen,
                        "letzte": None if st.zeilen == 0 else st.vorher}
        aus[f"faelle/{name}.json"] = fall
    return fehler, aus


def admins_pruefen(name: str, admins: dict) -> list[str]:
    """Die Absicht des Falls p-admins-zwei-wege: je Konto ein Admin auf jedem Weg, zwei verschiedene Pseudonyme, kein Admin
    für einen Namen ohne Konto."""
    bekannt = [n for n in admins["liste"] if n in admins["konten"]]
    fehler = []
    for nutzer in ("dienst", "braind"):
        if len(admins[nutzer]) != len(bekannt) or len(set(admins[nutzer])) != len(bekannt):
            fehler.append(f"{name}: {nutzer} hat {len(admins[nutzer])} Admins, Absicht {len(bekannt)}")
    if set(admins["dienst"]) & set(admins["braind"]):
        fehler.append(f"{name}: dasselbe Pseudonym im Dienst und in braind")
    if len(bekannt) == len(admins["liste"]):
        fehler.append(f"{name}: die Liste braucht einen Namen ohne Konto")
    return fehler


def text_json(wert) -> str:
    return json.dumps(wert, ensure_ascii=False, indent=1) + "\n"


def main() -> int:
    fehler, aus = bauen()
    if fehler:
        for f in fehler:
            print(f"bau_faelle.py: {f}", file=sys.stderr)
        return 1
    ordner = HIER / "faelle"
    ordner.mkdir(exist_ok=True)
    for alt in ordner.glob("*.json"):
        if f"faelle/{alt.name}" not in aus:
            alt.unlink()
    for pfad, obj in sorted(aus.items()):
        (HIER / pfad).write_text(text_json(obj), encoding="utf-8")
    print(f"bau_faelle.py: {len(aus)} Fälle geschrieben")
    return 0


if __name__ == "__main__":
    sys.exit(main())
