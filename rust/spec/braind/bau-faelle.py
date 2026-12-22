#!/usr/bin/env python3
"""Erzeugt die sichtbaren Fälle des Vertrags braind (faelle/).

Aufruf: python3 -I -B rust/spec/braind/bau-faelle.py
Jede Erwartung rechnet die kleine Referenz unten (Abschnitte 3 bis 8 des README). Jeder Fall trägt zusätzlich
ausgeschriebene Kernwerte je Schritt (`kern`); weicht die Referenz davon ab, bricht das Skript mit Exit 1 ab und schreibt
nichts. `pruefen.py` lädt dieses Skript als Modul (die Referenz und die Gegenproben), es kopiert nichts.
Alle Daten sind erfunden.
"""
import copy
import hashlib
import json
import re
import shutil
import sys
from pathlib import Path
from urllib.parse import parse_qs, unquote, urlsplit

HIER = Path(__file__).resolve().parent
SCHLUESSEL = re.compile(r"^[a-z0-9][a-z0-9._-]{0,63}$")
HEX64 = re.compile(r"^[0-9a-f]{64}$")
UPLOAD_MAX = 52428800
NOTIZ_MAX = 1048576
DATEIARTEN = {
    "png": ["89504e470d0a1a0a"], "jpg": ["ffd8ff"], "jpeg": ["ffd8ff"], "gif": ["474946383761", "474946383961"],
    "webp": ["52494646"], "pdf": ["255044462d"], "mp3": ["494433", "fffb"], "m4a": ["0000"], "wav": ["52494646"],
    "mp4": ["0000"], "mov": ["0000"], "docx": ["504b0304"], "xlsx": ["504b0304"], "pptx": ["504b0304"],
}
ANY = "*"


class Antwort(Exception):
    """Ein Fehler mit Status und Code; die Referenz beendet den Schritt damit."""

    def __init__(self, status, code):
        super().__init__(code)
        self.status = status
        self.code = code


# --- Referenz ---------------------------------------------------------------------------------------------------------

def kopf_lesen(roh, m=frozenset()):
    """Abschnitt 4.1.1: (Felder, Text dahinter, unlesbar). Die letzte Zeile eines Feldes gilt."""
    felder, rest = {}, roh.replace("\r\n", "\n").replace("\r", "\n")
    while True:
        k = rest.lstrip("\n" if "kopf_bom_bleibt" in m else "\ufeff\n")
        block = re.match(r"---[ \t]*\n(.*?)\n---[ \t]*(?:\n|\Z)", k, re.S)
        zeilen = [z for z in block[1].split("\n") if z.strip() and not z.startswith("#")] if block else []
        if not zeilen or not re.match(r"[A-Za-z0-9_-]+:", zeilen[0]):
            break
        for z in zeilen:
            name, _, wert = z.partition(":")
            felder[name] = wert.strip() or None
        rest = k[block.end():]
    # Ein geschlossener Block nur aus Kommentaren und Leerzeilen hat kein Feld; was dahinter steht, zählt genauso.
    offen = re.sub(r"\A(?:[\ufeff \t\n]*---[ \t]*\n(?:[ \t]*(?:#[^\n\x0b\x0c\x1c-\x1e\x85\u2028\u2029]*)?\n)+"
                   r"---[ \t]*(?:\n|\Z))+", "", rest)
    unlesbar = offen.lstrip("\ufeff \t\n").startswith("---") and "kopf_offen_vorgabestufe" not in m
    return felder, rest, unlesbar


def rendern(notiz):
    """Rohbytes einer Notiz, wie sie der Läufer schreibt: Frontmatter als Zeilen `schluessel: <JSON>`, dann der Text."""
    if "roh" in notiz:
        return notiz["roh"].encode("utf-8")
    zeilen = ["---"] + [f"{k}: {json.dumps(v, ensure_ascii=False)}" for k, v in notiz["frontmatter"].items()]
    # `status` und `abgeloest_durch` stehen nach den übrigen Feldern im Frontmatter (README 4.1), die Liste in Flow-JSON-Form.
    if notiz.get("status"):
        zeilen.append(f"status: {json.dumps(notiz['status'], ensure_ascii=False)}")
    if notiz.get("abgeloest_durch"):
        zeilen.append(f"abgeloest_durch: {json.dumps(notiz['abgeloest_durch'], ensure_ascii=False)}")
    zeilen.append("---")
    return ("\n".join(zeilen) + "\n" + notiz["text"]).encode("utf-8")


def sha(notiz):
    return hashlib.sha256(rendern(notiz)).hexdigest()


def pfad_gut(pfad, notiz=True):
    """Form von `ziel` aus schreibtor 3.1; bei Dateien eine Endung aus DATEIARTEN."""
    if not isinstance(pfad, str) or not pfad or len(pfad.encode("utf-8")) > 512 or "\\" in pfad:
        return False
    teile = pfad.split("/")
    for t in teile:
        if t in ("", ".", "..") or t.startswith(".") or any(ord(c) <= 0x1F or ord(c) == 0x7F for c in t):
            return False
    if notiz:
        return pfad.endswith(".md") and teile[-1] != ".md"
    return endung(pfad) in DATEIARTEN


def endung(pfad):
    name = pfad.rsplit("/", 1)[-1]
    return name.rsplit(".", 1)[-1].lower() if "." in name else ""


class Dienst:
    """Die Referenz: ein Zustand je Fall, ein Aufruf je Schritt. `m` ist die Menge der Gegenproben (Mutanten)."""

    def __init__(self, lage, m=frozenset()):
        self.lage = copy.deepcopy(lage)
        self.m = m
        v = self.lage["vorgabe"]
        self.klassen = v["klassen"]
        self.hoechste = self.klassen[-1]
        self.routen = {r["schluessel"]: r for r in v["routen"]}
        self.kunden = {k["schluessel"]: k for k in v["kunden"]}
        self.notizen = self.lage["notizen"]
        for n in self.notizen:
            if "roh" in n:
                n["frontmatter"], n["text"], n["unlesbar"] = kopf_lesen(n["roh"], m)
        self.vorschlaege = []
        self.freigaben = 0
        self.fassungen = []

    # Person ------------------------------------------------------------------------------------------------------------
    def person(self, kennung):
        for p in self.lage["personen"]:
            if p["kennung"] == kennung:
                return p
        return None

    def gruppen(self, ps):
        return [g["schluessel"] for g in self.lage["gruppen"] if ps in g["mitglieder"]]

    def leseklasse(self, ps):
        """P4: eigener Eintrag vor Gruppen, sonst die höchste Klasse der Gruppen, sonst keine."""
        eigen = [e["klasse"] for e in self.lage["leseklassen"] if e["ebene"] == "nutzer" and e["wer"] == ps]
        if eigen:
            return eigen[0]
        gr = self.gruppen(ps)
        aus_gruppen = [e["klasse"] for e in self.lage["leseklassen"] if e["ebene"] == "gruppe" and e["wer"] in gr]
        if not aus_gruppen:
            return None
        return max(aus_gruppen, key=self.klassen.index)

    def rolle(self, kennung, raum):
        """Abschnitt 3.3: nur ein ausdrückliches `true` gibt ein Recht (Befund 0r)."""
        for r in self.lage["raeume"]:
            if r["raum"] != raum:
                continue
            repo = r["zugriff"].get(kennung)
            if repo is None:
                return None
            perms = repo.get("permissions", {} if "permissions_fehlt" not in self.m else {"pull": True})
            if not isinstance(perms, dict):
                perms = {}
            wahr = (lambda x: bool(x)) if "rechte_truthy" in self.m else (lambda x: x is True)
            if wahr(perms.get("admin")):
                return "admin"
            if wahr(perms.get("push")):
                return "schreiben"
            if wahr(perms.get("pull")):
                return "lesen"
            return None
        return None

    def raum_rolle(self, kennung, raum):
        if "ohne_r1" in self.m:
            return "lesen" if any(r["raum"] == raum for r in self.lage["raeume"]) else None
        return self.rolle(kennung, raum)

    # Einheit -----------------------------------------------------------------------------------------------------------
    def einheit(self, notiz):
        """(klasse_angezeigt, kunde, wirksam) oder None, wenn die Einheit auf jedem Weg gesperrt ist."""
        if notiz.get("unlesbar"):
            return None
        fm = notiz["frontmatter"]
        dk = fm.get("datenklasse")
        if dk is None:
            klasse = self.lage["vorgabe"]["vorgabestufe"]
        elif isinstance(dk, str) and dk in self.klassen:
            klasse = dk
        else:
            return None
        kunde = fm.get("kunde")
        if kunde is not None and not (isinstance(kunde, str) and SCHLUESSEL.match(kunde)):
            return None
        # Der Kunde hebt die Klasse nicht (Vertrag 3, Nachtrag 18.12.2026): wirksam ist die eigene Klasse.
        wirksam = klasse
        return klasse, kunde, wirksam

    def rang(self, k):
        return self.klassen.index(k)

    def frei(self, notiz, ps, route=None):
        """R2 und R3 für eine Einheit, deren Raum R1 schon zulässt. Ohne Route: lesen_person (P7)."""
        e = self.einheit(notiz)
        lk = self.leseklasse(ps)
        if e is None or lk is None:
            return False
        _, kunde, wirksam = e
        grenze = self.rang(lk) if "ohne_person" not in self.m else len(self.klassen)
        if route is None:
            return self.rang(wirksam) <= grenze
        r = self.routen[route]
        if "nur_person" not in self.m:
            grenze = min(grenze, self.rang(r["klasse"]))
        if self.rang(wirksam) > grenze:
            return False
        if kunde is not None:
            k = self.kunden.get(kunde)
            if k is None or route not in k["erlaubt"]:
                return False
        # D7 aus Vertrag 3: Inhalt der höchsten Klasse geht nur mit Kunde an ein Modell, auch wenn die Klasse aus der
        # Vorgabestufe kommt (eine Notiz ohne datenklasse).
        if kunde is None and wirksam == self.hoechste:
            return False
        if r["art"] == "cloud" and "ohne_boden" not in self.m and (kunde is not None or wirksam == self.hoechste):
            return False
        return True

    def notiz(self, raum, pfad):
        for n in self.notizen:
            if n["raum"] == raum and n["pfad"] == pfad:
                return n
        return None

    def sichtbar(self, notiz, kennung, ps, route=None, kunde_chat=None):
        """R1 und R2/R3 zusammen; im Chat dazu die Bindung an den Kunden der Unterhaltung (A53)."""
        if self.raum_rolle(kennung, notiz["raum"]) is None:
            return False
        if route is not None and not self.im_kundenraum(notiz, kunde_chat):
            return False
        return self.frei(notiz, ps, route)

    def im_kundenraum(self, notiz, kunde_chat):
        if "fremder_kunde" in self.m:
            return True
        k = notiz["frontmatter"].get("kunde")
        return k is None or k == kunde_chat or not isinstance(k, str)

    # Suche -------------------------------------------------------------------------------------------------------------
    def suchen(self, kennung, ps, q, k, raeume=None, route=None, kunde_chat=None):
        """Abschnitt 4 und 9: L in Reihenfolge, R1 übergeht still, R2/R3 sperrt und zählt unter den ersten k."""
        q = q.lower()
        liste = []
        for n in self.notizen:
            if n.get("unlesbar") or q not in (n["titel"] + " " + n["text"]).lower():
                continue
            if raeume and n["raum"] not in raeume:
                continue
            if self.raum_rolle(kennung, n["raum"]) is None and "gesperrt_zaehlt_r1" not in self.m:
                continue
            if route is not None and not self.im_kundenraum(n, kunde_chat):
                continue
            liste.append(n)
        erlaubt = [n for n in liste if self.raum_rolle(kennung, n["raum"]) is not None and self.frei(n, ps, route)]
        treffer = erlaubt[:k]
        gesperrt_liste = [n for n in liste[:k] if n not in erlaubt]
        return treffer, gesperrt_liste

    def hinweis(self, gesperrt_liste):
        h = self.lage["hinweis_gesperrt"]
        if "hinweis_ignoriert" in self.m:
            h = "zahl"
        if h == "aus":
            return None
        if h == "nie_kundendaten":
            return len([n for n in gesperrt_liste if n["frontmatter"].get("kunde") is None])
        return len(gesperrt_liste)

    def nachfolger(self, n, kennung, ps, route=None, kunde_chat=None):
        aus = []
        for v in n.get("abgeloest_durch", []):
            z = self.notiz(v["raum"], v["pfad"])
            if z is None:
                continue
            if "nachfolger_ungefiltert" in self.m or self.sichtbar(z, kennung, ps, route, kunde_chat):
                aus.append({"raum": v["raum"], "pfad": v["pfad"]})
        return aus

    def treffer_form(self, n, kennung, ps):
        klasse, kunde, _ = self.einheit(n)
        t = {"raum": n["raum"], "pfad": n["pfad"], "titel": n["titel"], "auszug": n["text"][:120],
             "klasse": klasse, "kunde": kunde, "status": n.get("status", "aktiv")}
        nf = self.nachfolger(n, kennung, ps)
        if nf:
            t["abgeloest_durch"] = nf
        return t

    # Schreiben ---------------------------------------------------------------------------------------------------------
    def setzen(self, kennung, ps, n, klasse, kunde, grund, vorher):
        """`klasse.setzen` (Abschnitt 7): Rolle, Stand, Senken mit Grund, Pflicht der Stelle."""
        rolle = self.rolle(kennung, n["raum"])
        if rolle == "lesen":
            raise Antwort(403, "braind.schreibrecht_fehlt")
        if vorher != sha(n):
            raise Antwort(409, "braind.stand_veraltet")
        if klasse not in self.klassen or (kunde is not None and kunde not in self.kunden):
            raise Antwort(400, "braind.tor_klasse_unbekannt")
        e = self.einheit(n)
        alt = e[2] if e else None
        # Senken nach Vertrag schreibtor, Abschnitt 2a (Nachtrag 18.12.2026): eine niedrigere Klasse, oder der Kunde der Notiz
        # fällt weg.
        kunde_weg = e is not None and e[1] is not None and kunde is None
        senkt = alt is not None and (self.rang(klasse) < self.rang(alt) or kunde_weg)
        if senkt and grund is None and "senken_ohne_grund" not in self.m:
            raise Antwort(400, "braind.tor_grund_fehlt")
        if senkt and self.lage["stelle"]["senken_zweite_person"]:
            self.freigaben += 1
            return 202, {"freigabe": {"kennung": ANY, "stand": "offen"}}
        n.pop("roh", None)
        n["frontmatter"]["datenklasse"] = klasse
        if kunde is None:
            n["frontmatter"].pop("kunde", None)
        else:
            n["frontmatter"]["kunde"] = kunde
        return 200, {"raum": n["raum"], "pfad": n["pfad"], "klasse": klasse, "kunde": kunde, "sha256": sha(n)}

    def auto_klasse(self, raum):
        for r in self.lage["raeume"]:
            if r["raum"] == raum and r["ortsklasse"] is not None:
                return r["ortsklasse"]
        return self.lage["vorgabe"]["vorgabestufe"]

    # Ein Schritt -------------------------------------------------------------------------------------------------------
    def schritt(self, anfrage):
        """Gibt (erwartung) zurück: status, koerper oder ereignisse, modellaufrufe, kontext, zeile."""
        aus = {"modellaufrufe": 0, "kontext": [], "ereignisse": None, "koerper": None}
        zeile = {"weg": "unbekannt", "anzahl": 0, "gesperrt": 0, "handelnd": None}
        try:
            status, koerper = self.weg(anfrage, aus, zeile)
        except Antwort as a:
            status, koerper = a.status, {"fehler": a.code}
            aus["ereignisse"] = None
            aus["modellaufrufe"] = aus.get("modellaufrufe_fest", 0)
            zeile["anzahl"] = 0
        aus.pop("modellaufrufe_fest", None)
        aus["status"] = status
        if aus["ereignisse"] is None:
            aus["koerper"] = koerper
        if zeile.get("keine"):
            aus["zeile"] = None
        else:
            zeile["status"] = status
            zeile["ergebnis"] = "geliefert" if 200 <= status <= 299 else "abgelehnt"
            aus["zeile"] = {k: zeile[k] for k in ("weg", "ergebnis", "status", "anzahl", "gesperrt", "handelnd")}
        return aus

    def weg(self, a, aus, zeile):
        betrieb = self.lage.get("betrieb")
        teile = urlsplit(a["pfad"])
        pfad, query = teile.path, parse_qs(teile.query, keep_blank_values=True)
        if betrieb not in ("werkbank", "angebunden"):
            if not ("betrieb_nur_schreiben" in self.m and a["methode"] == "GET"):
                zeile["keine"] = True
                raise Antwort(503, "braind.betrieb_aus")
        if pfad == "/gesund" and a["methode"] == "GET":
            zeile["keine"] = True
            return 200, {"betrieb": betrieb, "fassung": 1}
        weg, teile_pfad = self.erkenne(a["methode"], pfad)
        zeile["weg"] = weg
        if weg == "unbekannt":
            raise Antwort(404, "braind.weg_unbekannt")
        p = self.person(a["person"]) if a["person"] is not None else None
        if p is None:
            raise Antwort(401, "braind.anmeldung_fehlt")
        kennung, ps = p["kennung"], p["pseudonym"]
        zeile["handelnd"] = ps
        if a["methode"] != "GET" and not a["csrf"] and "csrf_aus" not in self.m:
            raise Antwort(403, "braind.csrf")
        lk = self.leseklasse(ps)
        if weg == "ich":
            return 200, {"pseudonym": ps, "kennung": kennung, "leseklasse": lk, "admin": ps in self.lage["admins"],
                         "csrf": ANY}
        if weg == "diagnose":
            if ps not in self.lage["admins"]:
                raise Antwort(403, "braind.admin_fehlt")
            return 200, {"betrieb": betrieb, "suche": ANY, "modellweg": ANY}
        if lk is None:
            # README 6, Schritt 7 vor 8: die Form des Körpers geht der Leseklasse voraus. Der Probelauf auf einer Kopie
            # ändert den Zustand nicht; nur ein 400 `anfrage_ungueltig` geht vor.
            try:
                getattr(copy.deepcopy(self), "w_" + weg.replace(".", "_"))(a, {}, {}, kennung, ps, query, teile_pfad)
            except Antwort as f:
                if f.status == 400 and f.code == "braind.anfrage_ungueltig":
                    raise
            raise Antwort(403, "braind.person_ohne_leseklasse")
        if self.lage["forgejo"] != "erreichbar":
            raise Antwort(503, "braind.forgejo_stumm")
        return getattr(self, "w_" + weg.replace(".", "_"))(a, aus, zeile, kennung, ps, query, teile_pfad)

    @staticmethod
    def erkenne(methode, pfad):
        tabelle = [
            ("GET", r"^/ich$", "ich"), ("GET", r"^/raeume$", "raeume"), ("GET", r"^/suche$", "suche"),
            ("GET", r"^/notiz/([^/]+)/(.+)$", "notiz.lesen"), ("POST", r"^/notiz/([^/]+)$", "notiz.anlegen"),
            ("POST", r"^/klasse/([^/]+)/(.+)$", "klasse.setzen"), ("PUT", r"^/datei/([^/]+)/(.+)$", "hochladen"),
            ("GET", r"^/chat/routen$", "chat.routen"), ("POST", r"^/chat$", "chat"),
            ("POST", r"^/chat/vorschlag/([^/]+)/bestaetigen$", "vorschlag.bestaetigen"),
            ("GET", r"^/diagnose$", "diagnose"),
            ("GET", r"^/teilen/([^/]+)/(.+)$", "teilen.ansicht"), ("POST", r"^/teilen/([^/]+)/(.+)$", "teilen"),
        ]
        for m, muster, weg in tabelle:
            treffer = re.match(muster, pfad)
            if treffer and m == methode:
                return weg, [unquote(g) for g in treffer.groups()]
        return "unbekannt", []

    def w_raeume(self, a, aus, zeile, kennung, ps, query, tp):
        liste = sorted(({"raum": r["raum"], "rolle": self.rolle(kennung, r["raum"])} for r in self.lage["raeume"]
                        if self.rolle(kennung, r["raum"]) is not None), key=lambda x: x["raum"])
        return 200, {"raeume": liste}

    def w_suche(self, a, aus, zeile, kennung, ps, query, tp):
        q = query.get("q", [""])
        if len(q) != 1 or not q[0] or len(q[0].encode("utf-8")) > 1024:
            raise Antwort(400, "braind.anfrage_ungueltig")
        k = query.get("k", ["5"])
        if len(k) != 1 or not re.match(r"^[1-9][0-9]?$", k[0]) or int(k[0]) > 50:
            raise Antwort(400, "braind.anfrage_ungueltig")
        treffer, gesperrt = self.suchen(kennung, ps, q[0], int(k[0]), query.get("raum"))
        zeile["anzahl"], zeile["gesperrt"] = len(treffer), len(gesperrt)
        return 200, {"treffer": [self.treffer_form(n, kennung, ps) for n in treffer],
                     "gesperrt": self.hinweis(gesperrt), "rueckfall": False}

    def w_notiz_lesen(self, a, aus, zeile, kennung, ps, query, tp):
        raum, pfad = tp
        n = self.notiz(raum, pfad) if pfad_gut(pfad) else None
        if n is None or self.raum_rolle(kennung, raum) is None:
            raise Antwort(404, "braind.nicht_gefunden")
        if not self.frei(n, ps):
            zeile["gesperrt"] = 1
            raise Antwort(403 if "verraet_403" in self.m else 404, "braind.nicht_gefunden")
        klasse, kunde, _ = self.einheit(n)
        zeile["anzahl"] = 1
        aus_n = {"raum": raum, "pfad": pfad, "inhalt": n["text"], "sha256": sha(n), "klasse": klasse, "kunde": kunde,
                 "status": n.get("status", "aktiv")}
        nf = self.nachfolger(n, kennung, ps)
        if nf:
            aus_n["abgeloest_durch"] = nf
        return 200, aus_n

    def koerper(self, a, felder, pflicht):
        k = a["koerper"]
        if not isinstance(k, dict) or not set(k) <= felder or not pflicht <= set(k):
            raise Antwort(400, "braind.anfrage_ungueltig")
        return k

    def w_notiz_anlegen(self, a, aus, zeile, kennung, ps, query, tp):
        (raum,) = tp
        k = self.koerper(a, {"pfad", "inhalt", "klasse", "kunde", "grund"}, {"pfad", "inhalt"})
        if not pfad_gut(k["pfad"]) or not isinstance(k["inhalt"], str) or len(k["inhalt"].encode()) > NOTIZ_MAX:
            raise Antwort(400, "braind.anfrage_ungueltig")
        rolle = self.rolle(kennung, raum)
        if rolle is None:
            raise Antwort(404, "braind.nicht_gefunden")
        if rolle == "lesen":
            raise Antwort(403, "braind.schreibrecht_fehlt")
        if self.notiz(raum, k["pfad"]) is not None:
            raise Antwort(409, "braind.ziel_vorhanden")
        klasse = k.get("klasse", "auto")
        if klasse == "auto":
            klasse = self.auto_klasse(raum)
        elif klasse not in self.klassen:
            raise Antwort(400, "braind.tor_klasse_unbekannt")
        kunde = k.get("kunde")
        if kunde is not None and kunde not in self.kunden:
            raise Antwort(400, "braind.tor_klasse_unbekannt")
        fm = {"datenklasse": klasse}
        if kunde is not None:
            fm["kunde"] = kunde
        n = {"raum": raum, "pfad": k["pfad"], "titel": k["pfad"].rsplit("/", 1)[-1][:-3], "text": k["inhalt"],
             "frontmatter": fm}
        self.notizen.append(n)
        zeile["anzahl"] = 1
        return 201, {"raum": raum, "pfad": k["pfad"], "klasse": klasse, "kunde": kunde, "sha256": sha(n)}

    def w_klasse_setzen(self, a, aus, zeile, kennung, ps, query, tp):
        raum, pfad = tp
        k = self.koerper(a, {"klasse", "kunde", "grund", "vorher_sha256"}, {"klasse", "kunde", "vorher_sha256"})
        n = self.notiz(raum, pfad) if pfad_gut(pfad) else None
        if n is None or self.raum_rolle(kennung, raum) is None or not self.frei(n, ps):
            raise Antwort(404, "braind.nicht_gefunden")
        status, antwort = self.setzen(kennung, ps, n, k["klasse"], k["kunde"], k.get("grund"), k["vorher_sha256"])
        zeile["anzahl"] = 1 if status == 200 else 0
        return status, antwort

    def w_hochladen(self, a, aus, zeile, kennung, ps, query, tp):
        raum, pfad = tp
        roh = a["roh"]
        if "hochladen_mit_modell" in self.m:
            aus["modellaufrufe_fest"] = 1
            aus["modellaufrufe"] = 1
        if not isinstance(roh, dict) or roh["laenge"] > UPLOAD_MAX:
            raise Antwort(413, "braind.koerper_zu_gross")
        rolle = self.rolle(kennung, raum)
        if rolle is None:
            raise Antwort(404, "braind.nicht_gefunden")
        if rolle == "lesen":
            raise Antwort(403, "braind.schreibrecht_fehlt")
        if not pfad_gut(pfad, notiz=False):
            raise Antwort(415, "braind.dateiart")
        if not any(roh["anfang"].startswith(s) for s in DATEIARTEN[endung(pfad)]):
            raise Antwort(415, "braind.dateiart")
        klasse = query.get("klasse", ["auto"])[0]
        if klasse == "auto":
            klasse = self.auto_klasse(raum)
        elif klasse not in self.klassen:
            raise Antwort(400, "braind.tor_klasse_unbekannt")
        kunde = query.get("kunde", [""])[0] or None
        if kunde is not None and kunde not in self.kunden:
            raise Antwort(400, "braind.tor_klasse_unbekannt")
        fm = {"datenklasse": klasse}
        if kunde is not None:
            fm["kunde"] = kunde
        self.notizen.append({"raum": raum, "pfad": pfad + ".md", "titel": pfad.rsplit("/", 1)[-1], "text": "",
                             "frontmatter": fm})
        zeile["anzahl"] = 1
        return 201, {"raum": raum, "pfad": pfad, "begleitnotiz": pfad + ".md", "klasse": klasse, "kunde": kunde}

    def w_chat_routen(self, a, aus, zeile, kennung, ps, query, tp):
        liste = [{"route": e["route"], "art": self.routen[e["route"]]["art"], "klasse": self.routen[e["route"]]["klasse"],
                  "modell": e["modell"]} for e in self.lage["registry"] if e["route"] in self.routen]
        return 200, {"routen": liste}

    def w_chat(self, a, aus, zeile, kennung, ps, query, tp):
        k = self.koerper(a, {"route", "kunde", "nachrichten"}, {"route", "kunde", "nachrichten"})
        nachrichten = k["nachrichten"]
        if not isinstance(nachrichten, list) or not 1 <= len(nachrichten) <= 100 or nachrichten[-1]["rolle"] != "person":
            raise Antwort(400, "braind.anfrage_ungueltig")
        reg = {e["route"]: e for e in self.lage["registry"] if e["route"] in self.routen}
        route = k["route"]
        if route not in reg:
            if "route_rueckfall" in self.m and reg:
                route = next(iter(reg))
            else:
                raise Antwort(404, "braind.route_unbekannt")
        if self.routen[route]["klasse"] is None:
            raise Antwort(503, "braind.route_ohne_klasse")
        kunde = k["kunde"]
        if kunde is not None and (kunde not in self.kunden or route not in self.kunden[kunde]["erlaubt"]):
            raise Antwort(404, "braind.nicht_gefunden")
        treffer, gesperrt = self.suchen(kennung, ps, nachrichten[-1]["text"], 5, None, route, kunde)
        aus["modellaufrufe"] = 1
        aus["kontext"] = [f"{n['raum']}/{n['pfad']}" for n in treffer]
        ev = [{"ereignis": "route", "route": route, "modell": reg[route]["modell"], "unterhaltung": ANY},
              {"ereignis": "werkzeug", "name": "suche"},
              {"ereignis": "quellen", "quellen": [{"raum": n["raum"], "pfad": n["pfad"], "titel": n["titel"]}
                                                  for n in treffer]}]
        h = self.hinweis(gesperrt)
        if h:
            ev.append({"ereignis": "gesperrt", "anzahl": h})
        vs = self.lage["modell"].get("vorschlag")
        if vs is not None:
            n = self.notiz(vs["raum"], vs["pfad"])
            if (n is not None and self.rolle(kennung, n["raum"]) in ("schreiben", "admin")
                    and self.raum_rolle(kennung, n["raum"]) is not None and self.frei(n, ps)
                    and ("vorschlag_ungefiltert" in self.m or self.sichtbar(n, kennung, ps, route, kunde))):
                # 8.4: im Chat nicht frei (Route, Kunde des Chats) ist wie nicht gefunden; kein Vorschlag
                e = self.einheit(n)
                eintrag = {"kennung": "vs-%d" % (len(self.vorschlaege) + 1), "person": kennung, "werte": vs,
                           "vorher": sha(n), "offen": True}
                self.vorschlaege.append(eintrag)
                ev.append({"ereignis": "vorschlag", "kennung": ANY, "raum": vs["raum"], "pfad": vs["pfad"],
                           "klasse": vs["klasse"], "kunde": vs["kunde"], "klasse_alt": e[0] if e else None,
                           "gueltig_s": 120})
                if "vorschlag_sofort" in self.m:
                    self.setzen(kennung, ps, n, vs["klasse"], vs["kunde"], vs.get("grund"), sha(n))
        ev.append({"ereignis": "ende", "grund": "fertig"})
        aus["ereignisse"] = ev
        zeile["anzahl"], zeile["gesperrt"] = len(treffer), len(gesperrt)
        return 200, None

    def w_vorschlag_bestaetigen(self, a, aus, zeile, kennung, ps, query, tp):
        (nr,) = tp
        eintrag = next((v for v in self.vorschlaege if v["kennung"] == nr), None)
        if eintrag is None or not eintrag["offen"]:
            raise Antwort(404, "braind.nicht_gefunden")
        if eintrag["person"] != kennung and "fremde_bestaetigung" not in self.m:
            raise Antwort(404, "braind.nicht_gefunden")
        eintrag["offen"] = False
        vs = eintrag["werte"]
        n = self.notiz(vs["raum"], vs["pfad"])
        status, antwort = self.setzen(kennung, ps, n, vs["klasse"], vs["kunde"], vs.get("grund"), eintrag["vorher"])
        zeile["anzahl"] = 1 if status == 200 else 0
        return status, antwort

    # Teilen (Abschnitt 18) ---------------------------------------------------------------------------------------------
    def kreis(self, raum):
        """18.2: die Kurzansicht des Empfängerkreises aus dem Git-Server: Teams mit Recht, die Zahl der einzeln
        Eingetragenen, und „für alle Angemeldeten“ nach dem Repository-Objekt. Nie ein Mitglied, nie ein Name.
        None, wenn der Kreis nicht feststellbar ist."""
        r = next((x for x in self.lage["raeume"] if x["raum"] == raum), None)
        k = r.get("kreis") if r is not None else None
        if k is None:
            return [] if "kreis_unbekannt_offen" in self.m else None
        if k.get("seiten_unvollstaendig") and "kreis_unvollstaendig_ok" not in self.m:
            return None
        aus = []
        for t in sorted(k["teams"], key=lambda t: t["name"]):
            if t["recht"] == "leer":
                if "leer_team_zeigen" in self.m:
                    aus.append({"art": "team", "name": t["name"], "rolle": "leer"})
                continue
            if t["recht"] not in RECHT:
                if "unbekanntes_recht_ok" in self.m:
                    continue
                return None
            aus.append({"art": "team", "name": t["name"], "rolle": RECHT[t["recht"]]})
        wer = sorted(e["kennung"] for e in k["einzeln"])
        if wer:
            zeile = {"art": "einzeln", "anzahl": len(wer)}
            if "kreis_mit_mitgliedern" in self.m:
                zeile["mitglieder"] = wer
            aus.append(zeile)
        repo = k["repo"]
        if "angemeldet_nur_private" in self.m:
            angemeldet = repo["private"] is False
        else:
            angemeldet = repo["private"] is False and repo["owner_sichtbarkeit"] == "public"
        if angemeldet:
            aus.append({"art": "alle_angemeldeten"})
        return aus

    def ansicht(self, a, kennung, ps, query, tp, ziel):
        """18.3: gemeinsame Prüfung von Ansicht und Teilen; gibt (Notiz, Ansicht ohne fassung, fassung)."""
        raum, pfad = tp
        # 18.1: die Option steht in der Einstellungsdatei (geteilte_raeume), die Zielräume in der Konfiguration
        option = (self.lage["vorgabe"].get("geteilte_raeume") or {}).get("an")
        t = self.lage.get("teilen") or {"zielraeume": []}
        if "teilen_option_ignoriert" in self.m:
            option = True
            t = {"zielraeume": [{"raum": r["raum"], "art": "projekt"} for r in self.lage["raeume"]]}
        if option is not True:
            raise Antwort(403, "braind.teilen_aus")
        if query is not None:
            # Ansicht: genau ein Parameter ziel (18.3, Schritt 2)
            if set(query) != {"ziel"} or len(query["ziel"]) != 1:
                raise Antwort(400, "braind.anfrage_ungueltig")
            ziel = query["ziel"][0]
        if not isinstance(ziel, str) or not SCHLUESSEL.match(ziel):
            raise Antwort(400, "braind.anfrage_ungueltig")
        n = self.notiz(raum, pfad) if pfad_gut(pfad) else None
        if n is None or self.raum_rolle(kennung, raum) is None or not self.frei(n, ps):
            raise Antwort(404, "braind.nicht_gefunden")
        if ziel == raum:
            raise Antwort(400, "braind.anfrage_ungueltig")
        rolle = self.rolle(kennung, ziel)
        if rolle is None:
            raise Antwort(404, "braind.nicht_gefunden")
        eintrag = next((z for z in t["zielraeume"] if z["raum"] == ziel), None)
        if eintrag is None:
            raise Antwort(403, "braind.teilen_aus")
        if rolle == "lesen":
            raise Antwort(403, "braind.schreibrecht_fehlt")
        kreis = self.kreis(ziel)
        if kreis is None:
            raise Antwort(503, "braind.kreis_unbekannt")
        klasse, kunde, wirksam = self.einheit(n)
        ort = next((r["ortsklasse"] for r in self.lage["raeume"] if r["raum"] == ziel), None)
        if ort is not None and self.rang(ort) > self.rang(wirksam) and "teilen_senkt" not in self.m:
            klasse = ort
        ansicht = {"quelle": {"raum": raum, "pfad": pfad}, "ziel": ziel, "art": eintrag["art"], "kreis": kreis,
                   "klasse": klasse, "kunde": kunde}
        gebunden = {"art": "teilen.ansicht", "quelle": {"raum": raum, "pfad": pfad, "sha256": sha(n)},
                    "ziel": ziel, "klasse": klasse, "kunde": kunde, "kreis": kreis, "vorgabe": self.lage["vorgabe"]}
        if "fassung_ohne_ziel" in self.m:
            gebunden.pop("ziel")
        fassung = hashlib.sha256(json.dumps(gebunden, sort_keys=True, separators=(",", ":"),
                                            ensure_ascii=False).encode("utf-8")).hexdigest()
        return n, ansicht, fassung

    def w_teilen_ansicht(self, a, aus, zeile, kennung, ps, query, tp):
        _, ansicht, fassung = self.ansicht(a, kennung, ps, query, tp, None)
        self.fassungen.append(fassung)
        ansicht["fassung"] = ANY
        return 200, ansicht

    def w_teilen(self, a, aus, zeile, kennung, ps, query, tp):
        k = self.koerper(a, {"ziel", "fassung", "vorher_sha256"}, {"ziel", "fassung", "vorher_sha256"})
        if not isinstance(k["fassung"], str) or not isinstance(k["vorher_sha256"], str):
            raise Antwort(400, "braind.anfrage_ungueltig")
        n, ansicht, fassung = self.ansicht(a, kennung, ps, None, tp, k["ziel"])
        if k["vorher_sha256"] != sha(n):
            raise Antwort(409, "braind.stand_veraltet")
        if k["fassung"] != fassung and "teilen_ohne_fassung" not in self.m:
            raise Antwort(409, "braind.kreis_geaendert")
        ziel, pfad = ansicht["ziel"], ansicht["quelle"]["pfad"]
        if self.notiz(ziel, pfad) is not None:
            raise Antwort(409, "braind.ziel_vorhanden")
        fm = {"datenklasse": ansicht["klasse"]}
        if ansicht["kunde"] is not None:
            fm["kunde"] = ansicht["kunde"]
        kopie = {"raum": ziel, "pfad": pfad, "titel": n["titel"], "text": n["text"], "frontmatter": fm}
        self.notizen.append(kopie)
        zeile["anzahl"] = 1
        return 201, {"raum": ziel, "pfad": pfad, "klasse": ansicht["klasse"], "kunde": ansicht["kunde"], "sha256": sha(kopie)}


def platzhalter(wert, d):
    """`{fassung:n}` in einem Körper: die Fassung der n-ten erfolgreichen Ansicht des Falls (Abschnitt 18.6)."""
    if isinstance(wert, dict):
        return {k: platzhalter(v, d) for k, v in wert.items()}
    if isinstance(wert, str):
        t = re.fullmatch(r"\{fassung:([0-9]+)\}", wert)
        if t:
            i = int(t.group(1)) - 1
            return d.fassungen[i] if 0 <= i < len(d.fassungen) else "f" * 64
    return wert


def rechnen(fall, m=frozenset()):
    """Alle Schritte eines Falls; Platzhalter `{vorschlag:n}` im Pfad wird zur Kennung des n-ten Vorschlags.
    `lage.aenderungen` ändert den Kreis eines Raums nach einem Schritt (Abschnitt 18.6)."""
    d = Dienst(fall["lage"], m)
    aus = []
    for i, s in enumerate(fall["schritte"]):
        a = dict(s["anfrage"])
        a["pfad"] = re.sub(r"\{vorschlag:([0-9]+)\}", lambda t: "vs-" + t.group(1), a["pfad"])
        a["koerper"] = platzhalter(a["koerper"], d)
        aus.append(d.schritt(a))
        for ae in d.lage.get("aenderungen", []):
            if ae["nach_schritt"] == i:
                r = next(x for x in d.lage["raeume"] if x["raum"] == ae["raum"])
                if ae["kreis"] is None:
                    r.pop("kreis", None)
                else:
                    r["kreis"] = copy.deepcopy(ae["kreis"])
    return aus


GEGENPROBEN = [
    "kopf_bom_bleibt", "kopf_offen_vorgabestufe",
    "ohne_r1", "rechte_truthy", "permissions_fehlt", "ohne_person", "nur_person", "nachfolger_ungefiltert",
    "ohne_boden", "route_rueckfall", "betrieb_nur_schreiben", "vorschlag_sofort", "hochladen_mit_modell",
    "gesperrt_zaehlt_r1", "fremder_kunde", "fremde_bestaetigung", "senken_ohne_grund", "csrf_aus",
    "hinweis_ignoriert", "verraet_403", "vorschlag_ungefiltert",
    "teilen_ohne_fassung", "kreis_unbekannt_offen", "teilen_option_ignoriert", "kreis_mit_mitgliedern",
    "fassung_ohne_ziel", "teilen_senkt", "angemeldet_nur_private", "kreis_unvollstaendig_ok",
    "unbekanntes_recht_ok", "leer_team_zeigen",
]


# --- Lage der Fälle ---------------------------------------------------------------------------------------------------

def ps(n):
    return "ps_" + "0" * 29 + "a%02d" % n


def notiz(raum, pfad, titel, fm, status=None, nach=None):
    n = {"raum": raum, "pfad": pfad, "titel": titel, "text": f"marke text zu {titel}", "frontmatter": fm}
    if status:
        n["status"] = status
    if nach:
        n["abgeloest_durch"] = [{"raum": r, "pfad": p} for r, p in nach]
    return n


def grundlage():
    return {
        "betrieb": "werkbank",
        "hinweis_gesperrt": "zahl",
        "vorgabe": {
            "klassen": ["oeffentlich", "intern", "vertraulich", "kundendaten"],
            "vorgabestufe": "kundendaten",
            "routen": [{"schluessel": "lokal-l", "art": "lokal", "klasse": "kundendaten"},
                       {"schluessel": "cloud-c", "art": "cloud", "klasse": "vertraulich"},
                       {"schluessel": "cloud-o", "art": "cloud", "klasse": "oeffentlich"},
                       {"schluessel": "cloud-k", "art": "cloud", "klasse": "kundendaten"},
                       {"schluessel": "lokal-n", "art": "lokal", "klasse": None}],
            "kunden": [{"schluessel": "k-eins", "erlaubt": ["lokal-l", "cloud-c", "cloud-k"]},
                       {"schluessel": "k-zwei", "erlaubt": ["lokal-l"]}],
        },
        "leseklassen": [{"ebene": "nutzer", "wer": ps(1), "klasse": "kundendaten"},
                        {"ebene": "gruppe", "wer": "g-team", "klasse": "intern"},
                        {"ebene": "nutzer", "wer": ps(3), "klasse": "oeffentlich"}],
        "gruppen": [{"schluessel": "g-team", "mitglieder": [ps(2), ps(3)]}],
        "admins": [ps(1)],
        "personen": [{"kennung": "p-eins", "pseudonym": ps(1)}, {"kennung": "p-zwei", "pseudonym": ps(2)},
                     {"kennung": "p-drei", "pseudonym": ps(3)}, {"kennung": "p-ohne", "pseudonym": ps(4)}],
        "forgejo": "erreichbar",
        "raeume": [
            {"raum": "r-eins", "ortsklasse": "intern", "zugriff": {
                "p-eins": {"permissions": {"admin": True, "push": True, "pull": True}},
                "p-zwei": {"permissions": {"pull": True}},
                "p-drei": {"permissions": {"push": True, "pull": True}},
                "p-ohne": {"permissions": {"pull": True}}}},
            {"raum": "r-zwei", "ortsklasse": None, "zugriff": {
                "p-eins": {"permissions": {"pull": True, "push": True}},
                "p-zwei": {"permissions": {}},
                "p-drei": {"permissions": {"pull": "true"}}}},
            {"raum": "r-drei", "ortsklasse": None, "zugriff": {
                "p-eins": {"name": "ohne-rechte-feld"},
                "p-zwei": {"permissions": None}}},
        ],
        "notizen": [
            notiz("r-eins", "a/oeffentlich.md", "Eins oeffentlich", {"datenklasse": "oeffentlich"}),
            notiz("r-eins", "a/intern.md", "Eins intern", {"datenklasse": "intern"}),
            notiz("r-eins", "a/vertraulich.md", "Eins vertraulich", {"datenklasse": "vertraulich"}),
            notiz("r-eins", "a/kunde-eins.md", "Eins Kunde eins", {"datenklasse": "vertraulich", "kunde": "k-eins"}),
            notiz("r-eins", "a/ohne-klasse.md", "Eins ohne Klasse", {}),
            notiz("r-eins", "a/kaputt.md", "Eins kaputt", {"datenklasse": ""}),
            notiz("r-zwei", "b/zwei.md", "Zwei oeffentlich", {"datenklasse": "oeffentlich"}),
            notiz("r-eins", "a/alt.md", "Eins alt", {"datenklasse": "oeffentlich"}, "abgeloest",
                  [("r-eins", "a/intern.md"), ("r-eins", "a/vertraulich.md"), ("r-zwei", "b/zwei.md")]),
            notiz("r-eins", "a/kunde-zwei.md", "Eins Kunde zwei", {"datenklasse": "oeffentlich", "kunde": "k-zwei"}),
            notiz("r-eins", "a/kunde-falsch.md", "Eins Kunde falsch", {"datenklasse": "oeffentlich", "kunde": 7}),
            notiz("r-drei", "c/drei.md", "Drei oeffentlich", {"datenklasse": "oeffentlich"}),
        ],
        "registry": [{"route": "lokal-l", "modell": "lokal-beispiel/modell-a"},
                     {"route": "cloud-c", "modell": "cloud-beispiel/modell-c"},
                     {"route": "cloud-o", "modell": "cloud-beispiel/modell-o"},
                     {"route": "cloud-k", "modell": "cloud-beispiel/modell-k"},
                     {"route": "lokal-n", "modell": "lokal-beispiel/modell-n"}],
        "stelle": {"senken_zweite_person": False},
        "modell": {"vorschlag": None},
    }


def anfrage(methode, pfad, person="p-eins", csrf=None, koerper=None, roh=None):
    return {"methode": methode, "pfad": pfad, "person": person, "csrf": (methode != "GET") if csrf is None else csrf,
            "koerper": koerper, "roh": roh}


def mit(**aenderung):
    lage = grundlage()
    for k, v in aenderung.items():
        lage[k] = v
    return lage


def notiz_roh(pfad, titel, roh):
    """Eine Notiz mit ihren Rohbytes; Felder und Text liest jeder Prüfer aus `roh` (Abschnitt 4.1.1)."""
    return {"raum": "r-eins", "pfad": pfad, "titel": titel, "text": "", "frontmatter": {}, "roh": roh}


def lage_kopf(*notizen):
    """Die Vorgabestufe ist `intern`: Eine Notiz, deren Kopf verloren geht, dürfte so an eine Cloud-Route."""
    lage = grundlage()
    lage["vorgabe"]["vorgabestufe"] = "intern"
    lage["notizen"] = [notiz("r-eins", "a/intern.md", "Eins intern", {"datenklasse": "intern"}),
                       notiz("r-eins", "a/fremd.md", "Fremd", {"datenklasse": "kundendaten", "kunde": "k-eins"}),
                       notiz("r-eins", "a/verweis.md", "Verweis", {"datenklasse": "intern"}, "abgeloest",
                             [("r-eins", n["pfad"]) for n in notizen]), *notizen]
    return lage


def sha_von(lage, raum, pfad):
    return next(sha(n) for n in lage["notizen"] if n["raum"] == raum and n["pfad"] == pfad)


def chat(route, text="marke", kunde=None, person="p-eins"):
    return anfrage("POST", "/chat", person, koerper={"route": route, "kunde": kunde,
                                                     "nachrichten": [{"rolle": "person", "text": text}]})


SUCHE = "/suche?q=marke&k=5"

# Rechte der Teams am Repository (Tabelle 3.3, Abschnitt 18.2): owner und admin sind die Rolle admin.
RECHT = {"owner": "admin", "admin": "admin", "write": "schreiben", "read": "lesen"}
KREIS_PROJEKT = {"teams": [{"name": "projektteam", "recht": "write"}],
                 "einzeln": [{"kennung": "p-drei"}],
                 "repo": {"private": True, "owner_sichtbarkeit": "private"}}
KREIS_FIRMA = {"teams": [{"name": "wissenspflege", "recht": "write"},
                         {"name": "alle-mitarbeitenden", "recht": "read"}],
               "einzeln": [], "repo": {"private": False, "owner_sichtbarkeit": "public"}}
KREIS_OEFFENTLICH = {"teams": [{"name": "projektteam", "recht": "write"}], "einzeln": [],
                     "repo": {"private": False, "owner_sichtbarkeit": "public"}}
KREIS_ORG_BEGRENZT = {"teams": [{"name": "projektteam", "recht": "write"}], "einzeln": [],
                      "repo": {"private": False, "owner_sichtbarkeit": "limited"}}
KREIS_PRIVAT_ORG_OEFFENTLICH = {"teams": [{"name": "projektteam", "recht": "write"}], "einzeln": [],
                                "repo": {"private": True, "owner_sichtbarkeit": "public"}}
KREIS_EINZELN = {"teams": [{"name": "projektteam", "recht": "write"}, {"name": "altes-team", "recht": "leer"}],
                 "einzeln": [{"kennung": "p-drei", "anmeldename": "p-drei", "email": "p-drei@wegwerf.invalid"},
                             {"kennung": "p-zwei", "anmeldename": "p-zwei", "email": "p-zwei@wegwerf.invalid"}],
                 "repo": {"private": True, "owner_sichtbarkeit": "private"}}
KREIS_UNBEKANNT = {"teams": [{"name": "projektteam", "recht": "write"}, {"name": "fremdes-team", "recht": "verwaltet"}],
                   "einzeln": [], "repo": {"private": True, "owner_sichtbarkeit": "private"}}
KREIS_UNVOLLSTAENDIG = {"teams": [{"name": "projektteam", "recht": "write"}], "einzeln": [],
                        "repo": {"private": True, "owner_sichtbarkeit": "private"}, "seiten_unvollstaendig": True}


def lage_teilen(an=True, **aenderung):
    """Grundlage mit geteilten Räumen; die Option steht in der Einstellungsdatei (`geteilte_raeume`, Abschnitt 18.1)
    und die Zielräume in `teilen`. Die übrigen Fälle bleiben ohne sie."""
    lage = grundlage()
    voll = {"permissions": {"admin": False, "push": True, "pull": True}}
    lesen = {"permissions": {"admin": False, "push": False, "pull": True}}
    lage["raeume"] += [
        {"raum": "r-projekt", "ortsklasse": None, "kreis": copy.deepcopy(KREIS_PROJEKT),
         "zugriff": {"p-eins": voll, "p-zwei": voll, "p-drei": lesen}},
        {"raum": "r-projekt-b", "ortsklasse": None, "kreis": copy.deepcopy(KREIS_PROJEKT),
         "zugriff": {"p-eins": voll, "p-zwei": voll, "p-drei": lesen}},
        {"raum": "r-firma", "ortsklasse": "intern", "kreis": copy.deepcopy(KREIS_FIRMA),
         "zugriff": {"p-eins": voll, "p-zwei": lesen, "p-drei": lesen}},
        {"raum": "r-wiki", "ortsklasse": None, "zugriff": {"p-eins": voll, "p-zwei": lesen}},
        {"raum": "r-lesen", "ortsklasse": None, "kreis": copy.deepcopy(KREIS_PROJEKT), "zugriff": {"p-eins": lesen}},
    ]
    lage["vorgabe"]["geteilte_raeume"] = {"an": an}
    lage["teilen"] = {"zielraeume": [{"raum": "r-projekt", "art": "projekt"},
                                                 {"raum": "r-projekt-b", "art": "projekt"},
                                                 {"raum": "r-firma", "art": "firma"},
                                                 {"raum": "r-wiki", "art": "firma"},
                                                 {"raum": "r-lesen", "art": "projekt"},
                                                 {"raum": "r-drei", "art": "projekt"}]}
    for k, v in aenderung.items():
        lage[k] = v
    return lage


def lage_kreise(kreise):
    """Grundlage wie lage_teilen; `kreise` ersetzt den Kreis je Raum (None: nicht feststellbar). Ein Raum, der noch nicht
    in der Lage steht, wird als Zielraum mit Schreibrecht für p-eins und p-zwei angelegt (Abschnitt 18.2)."""
    lage = lage_teilen()
    voll = {"permissions": {"admin": False, "push": True, "pull": True}}
    lesen = {"permissions": {"admin": False, "push": False, "pull": True}}
    vorhanden = {r["raum"] for r in lage["raeume"]}
    for raum, kreis in kreise.items():
        if raum not in vorhanden:
            lage["raeume"].append({"raum": raum, "ortsklasse": None, "zugriff": {"p-eins": voll, "p-zwei": voll, "p-drei": lesen}})
            lage["teilen"]["zielraeume"].append({"raum": raum, "art": "projekt"})
        r = next(x for x in lage["raeume"] if x["raum"] == raum)
        if kreis is None:
            r.pop("kreis", None)
        else:
            r["kreis"] = copy.deepcopy(kreis)
    return lage


def teilen(ziel, fassung, vorher, quelle="r-eins/a/oeffentlich.md", person="p-eins", **mehr):
    return anfrage("POST", "/teilen/" + quelle, person,
                   koerper={"ziel": ziel, "fassung": fassung, "vorher_sha256": vorher, **mehr})


def ansicht(ziel, quelle="r-eins/a/oeffentlich.md", person="p-eins"):
    return anfrage("GET", f"/teilen/{quelle}?ziel={ziel}", person)


def faelle():
    g = grundlage()
    felder = "datenklasse: kundendaten\nkunde: k-eins\n"
    kopf_bom = lage_kopf(
        notiz_roh("a/kopf-bom.md", "Kopf BOM", f"\ufeff---\n{felder}---\nmarke hinter dem Kopf\n"),
        notiz_roh("a/kopf-bom-mehrfach.md", "Kopf BOM mehrfach",
                  f"\ufeff\ufeff\n\ufeff\n---\n{felder}---\nmarke hinter dem Kopf\n"))
    kopf_offen = lage_kopf(notiz_roh("a/kopf-offen.md", "Kopf offen", f"---\n{felder}marke ohne Ende\n"),
                           notiz_roh("a/kopf-offen-bom.md", "Kopf offen BOM", f"\ufeff---\n{felder}marke ohne Ende\n"))
    kopf_dahinter = lage_kopf(
        notiz_roh("a/kopf-trennlinie.md", "Kopf Trennlinie", f"---\n{felder}---\n\n---\nmarke nach der Trennlinie\n"),
        notiz_roh("a/kopf-kommentar-dann-kopf.md", "Kopf Kommentar", f"---\n# nur ein Kommentar\n---\n---\n{felder}---\nmarke\n"))
    kopf_ohne_feld = lage_kopf(notiz_roh("a/kopf-ohne-feld.md", "Kopf ohne Feld",
                                         f"---\nmarke statt Feld\n{felder}---\nmarke hinter dem Kopf\n"))
    nur_offen = ["r-eins/a/intern.md", "r-eins/a/verweis.md"]

    def kopf_gesperrt(pfad):
        # Dieselbe Antwort und dieselbe Zeile wie bei der fremden Kundennotiz a/fremd.md; im Chat eines anderen Kunden
        # erscheint keine der beiden, auch nicht als Zahl.
        return [(anfrage("GET", "/notiz/r-eins/a/fremd.md", "p-zwei"), {"status": 404}),
                (anfrage("GET", f"/notiz/r-eins/{pfad}", "p-zwei"), {"status": 404}),
                (anfrage("GET", f"/notiz/r-eins/{pfad}"), {"status": 404}),
                (anfrage("GET", "/notiz/r-eins/a/verweis.md"), {"status": 200}),
                (anfrage("GET", "/suche?q=marke&k=20", "p-zwei"), {"status": 200, "gesperrt": 1, "pfade": nur_offen}),
                (chat("cloud-c"), {"status": 200, "kontext": nur_offen}),
                (chat("lokal-l", kunde="k-zwei"), {"status": 200, "kontext": nur_offen})]
    vs_senken = {"raum": "r-eins", "pfad": "a/vertraulich.md", "klasse": "oeffentlich", "kunde": None,
                 "grund": "Inhalt ist veroeffentlicht"}
    vs_heben = {"raum": "r-eins", "pfad": "a/oeffentlich.md", "klasse": "vertraulich", "kunde": None}
    lage_vs = mit(modell={"vorschlag": vs_senken})
    lage_vs_heben = mit(modell={"vorschlag": vs_heben})
    lage_vs_lesen = mit(modell={"vorschlag": {"raum": "r-eins", "pfad": "a/intern.md", "klasse": "vertraulich",
                                              "kunde": None}})
    sha_v = sha_von(g, "r-eins", "a/vertraulich.md")
    sha_o = sha_von(g, "r-eins", "a/oeffentlich.md")
    lt = lage_teilen()
    kreis_mehr = copy.deepcopy(KREIS_PROJEKT)
    kreis_mehr["teams"].append({"name": "alle-mitarbeitenden", "recht": "read"})
    return [
        ("gesund", ["6.1"], "Gesundheit ohne Sitzung und ohne Zeile", g,
         [(anfrage("GET", "/gesund", None), {"status": 200})]),
        ("betrieb-aus-sperrt-alles", ["5.1", "Befund 43"], "betrieb aus: Gesundheit, Suche, Chat, Hochladen sind 503, keine Zeile",
         mit(betrieb="aus"),
         [(anfrage("GET", "/gesund", None), {"status": 503}), (anfrage("GET", SUCHE), {"status": 503}),
          (chat("lokal-l"), {"status": 503, "modellaufrufe": 0}),
          (anfrage("PUT", "/datei/r-eins/a/bild.png", roh={"laenge": 100, "anfang": "89504e470d0a1a0a"}),
           {"status": 503})]),
        ("betrieb-fehlt-gilt-aus", ["5.1"], "betrieb unbekannt gilt als aus", mit(betrieb="wartung"),
         [(anfrage("GET", SUCHE), {"status": 503})]),
        ("angebunden-wie-werkbank", ["5.1"], "angebunden verhält sich wie werkbank", mit(betrieb="angebunden"),
         [(anfrage("GET", "/suche?q=marke&k=2"), {"status": 200,
                                                  "pfade": ["r-eins/a/oeffentlich.md", "r-eins/a/intern.md"]})]),
        ("ohne-sitzung", ["3.1", "6"], "ohne Sitzung 401, Zeile ohne Pseudonym", g,
         [(anfrage("GET", SUCHE, None), {"status": 401}), (anfrage("GET", "/gibt-es-nicht", None), {"status": 404})]),
        ("csrf-fehlt", ["3.1"], "Schreiben ohne CSRF ist 403", g,
         [(anfrage("POST", "/notiz/r-eins", csrf=False, koerper={"pfad": "a/neu.md", "inhalt": "x"}),
           {"status": 403})]),
        ("ich-ohne-leseklasse", ["3.2", "P2"], "/ich geht ohne Leseklasse, jede Wissensroute nicht", g,
         [(anfrage("GET", "/ich", "p-ohne"), {"status": 200}), (anfrage("GET", SUCHE, "p-ohne"), {"status": 403}),
          (anfrage("GET", "/notiz/r-eins/a/oeffentlich.md", "p-ohne"), {"status": 403})]),
        ("raeume-nur-mit-true", ["3.3", "Befund 0r"],
         "nur ein ausdrückliches true gibt eine Rolle; fehlendes oder leeres permissions, Text true und null geben keine", g,
         [(anfrage("GET", "/raeume"), {"status": 200}), (anfrage("GET", "/raeume", "p-zwei"), {"status": 200}),
          (anfrage("GET", "/raeume", "p-drei"), {"status": 200})]),
        ("suche-leseklasse-und-raum", ["4.1", "4.2", "4.3", "A05", "A34"],
         "Gruppe intern: höhere Klassen, auch eines Kunden, und kaputte Klasse gesperrt und gezählt; Inhalt eines Kunden mit "
         "eigener Klasse bis intern sichtbar (Nachtrag 18.12.2026); fremder Raum still übergangen; Nachfolger gefiltert",
         g, [(anfrage("GET", SUCHE, "p-zwei"), {"status": 200, "gesperrt": 3,
                                                 "pfade": ["r-eins/a/oeffentlich.md", "r-eins/a/intern.md",
                                                           "r-eins/a/alt.md", "r-eins/a/kunde-zwei.md"]})]),
        ("suche-eigener-eintrag-vor-gruppe", ["P4", "F2"], "eigener Eintrag oeffentlich gilt vor der Gruppe intern", g,
         [(anfrage("GET", SUCHE, "p-drei"), {"status": 200, "pfade": ["r-eins/a/oeffentlich.md", "r-eins/a/alt.md",
                                                                      "r-eins/a/kunde-zwei.md"]})]),
        ("suche-hoechste-leseklasse", ["4.1", "P7"],
         "höchste Leseklasse liest auch Kunden und Notizen ohne Klasse; kaputte Klasse und Kunde ohne Schlüssel bleiben gesperrt",
         g, [(anfrage("GET", "/suche?q=marke&k=20"), {"status": 200, "gesperrt": 2})]),
        ("suche-raum-filter", ["6.3"], "raum schränkt ein; ein Raum ohne Rolle wird still übergangen", g,
         [(anfrage("GET", "/suche?q=marke&k=5&raum=r-zwei&raum=r-drei", "p-zwei"), {"status": 200, "pfade": []}),
          (anfrage("GET", "/suche?q=marke&k=5&raum=r-zwei"), {"status": 200, "pfade": ["r-zwei/b/zwei.md"]})]),
        ("suche-form", ["2.2", "6.3"], "q fehlt, k 0 und k 51 sind 400", g,
         [(anfrage("GET", "/suche?k=5"), {"status": 400}), (anfrage("GET", "/suche?q=marke&k=0"), {"status": 400}),
          (anfrage("GET", "/suche?q=marke&k=51"), {"status": 400})]),
        ("hinweis-nie-kundendaten", ["4.3", "A49"], "nie_kundendaten zählt die Kundeneinheit nicht",
         mit(hinweis_gesperrt="nie_kundendaten"), [(anfrage("GET", SUCHE, "p-zwei"), {"status": 200, "gesperrt": 2})]),
        ("hinweis-aus", ["4.3", "A49"], "aus: gesperrt ist null, die Zeile zählt trotzdem",
         mit(hinweis_gesperrt="aus"), [(anfrage("GET", SUCHE, "p-zwei"), {"status": 200, "gesperrt": None})]),
        ("lesen-404-statt-403", ["2.3", "4.1"], "gesperrte Klasse, fremder Raum, fehlende Notiz und schlechter Pfad sind gleich 404", g,
         [(anfrage("GET", "/notiz/r-eins/a/vertraulich.md", "p-zwei"), {"status": 404}),
          (anfrage("GET", "/notiz/r-zwei/b/zwei.md", "p-zwei"), {"status": 404}),
          (anfrage("GET", "/notiz/r-eins/a/fehlt.md", "p-zwei"), {"status": 404}),
          (anfrage("GET", "/notiz/r-eins/a/../intern.md", "p-zwei"), {"status": 404}),
          (anfrage("GET", "/notiz/r-eins/a/intern.md", "p-zwei"), {"status": 200})]),
        ("lesen-nachfolger-gefiltert", ["4.2", "A05"], "Nachfolger nur, wenn Person und Raum ihn zulassen", g,
         [(anfrage("GET", "/notiz/r-eins/a/alt.md", "p-zwei"), {"status": 200}),
          (anfrage("GET", "/notiz/r-eins/a/alt.md", "p-drei"), {"status": 200})]),
        ("forgejo-stumm", ["3.3"], "Forgejo stumm: 503, kein alter Zwischenspeicher", mit(forgejo="stumm"),
         [(anfrage("GET", SUCHE), {"status": 503}), (anfrage("GET", "/ich"), {"status": 200})]),
        ("anlegen-auto-ort", ["7", "A37"], "auto ergibt die Ortsklasse, ohne Ortsklasse die Vorgabestufe", g,
         [(anfrage("POST", "/notiz/r-eins", koerper={"pfad": "a/neu.md", "inhalt": "neu"}), {"status": 201}),
          (anfrage("POST", "/notiz/r-zwei", koerper={"pfad": "b/neu.md", "inhalt": "neu"}), {"status": 201}),
          (anfrage("POST", "/notiz/r-drei", koerper={"pfad": "c/neu.md", "inhalt": "neu"}), {"status": 404}),
          (anfrage("POST", "/notiz/r-eins", koerper={"pfad": "a/neu.md", "inhalt": "zwei"}), {"status": 409})]),
        ("anlegen-nur-mit-schreibrecht", ["7"], "Rolle lesen: 403; kein Raum: 404", g,
         [(anfrage("POST", "/notiz/r-eins", "p-zwei", koerper={"pfad": "a/neu.md", "inhalt": "x"}), {"status": 403}),
          (anfrage("POST", "/notiz/r-zwei", "p-zwei", koerper={"pfad": "b/neu.md", "inhalt": "x"}), {"status": 404})]),
        ("anlegen-verbotene-felder", ["3.2", "7"], "Feld person oder datenklasse im Körper ist 400", g,
         [(anfrage("POST", "/notiz/r-eins", koerper={"pfad": "a/neu.md", "inhalt": "x", "person": "p-zwei"}),
           {"status": 400}),
          (anfrage("POST", "/notiz/r-eins", koerper={"pfad": "a/neu.md", "inhalt": "x", "datenklasse": "intern"}),
           {"status": 400})]),
        ("hochladen-ohne-modell", ["7", "A58"], "Hochladen mit auto und mit gewählter Klasse, kein Modellaufruf; danach auffindbar", g,
         [(anfrage("PUT", "/datei/r-eins/a/bild.png", roh={"laenge": 2048, "anfang": "89504e470d0a1a0a"}),
           {"status": 201, "modellaufrufe": 0}),
          (anfrage("PUT", "/datei/r-eins/a/plan.pdf?klasse=vertraulich", roh={"laenge": 4096, "anfang": "255044462d312e37"}),
           {"status": 201, "modellaufrufe": 0}),
          (anfrage("GET", "/suche?q=plan.pdf&k=5"), {"status": 200, "pfade": ["r-eins/a/plan.pdf.md"]})]),
        ("hochladen-grenzen", ["2.2", "6.4", "F6"], "zu groß 413, SVG und falsche erste Bytes 415, Rolle lesen 403", g,
         [(anfrage("PUT", "/datei/r-eins/a/gross.mp4", roh={"laenge": 52428801, "anfang": "0000"}), {"status": 413}),
          (anfrage("PUT", "/datei/r-eins/a/bild.svg", roh={"laenge": 10, "anfang": "3c737667"}), {"status": 415}),
          (anfrage("PUT", "/datei/r-eins/a/bild.png", roh={"laenge": 10, "anfang": "ffd8ff"}), {"status": 415}),
          (anfrage("PUT", "/datei/r-eins/a/bild.png", "p-zwei", roh={"laenge": 10, "anfang": "89504e470d0a1a0a"}),
           {"status": 403})]),
        ("senken-mensch", ["7", "E6"], "Senken ohne Grund 400, mit Grund 200; veralteter Stand 409", g,
         [(anfrage("POST", "/klasse/r-eins/a/vertraulich.md",
                   koerper={"klasse": "oeffentlich", "kunde": None, "vorher_sha256": sha_v}), {"status": 400}),
          (anfrage("POST", "/klasse/r-eins/a/vertraulich.md",
                   koerper={"klasse": "oeffentlich", "kunde": None, "vorher_sha256": "0" * 64,
                            "grund": "Inhalt ist veroeffentlicht"}), {"status": 409}),
          (anfrage("POST", "/klasse/r-eins/a/vertraulich.md",
                   koerper={"klasse": "oeffentlich", "kunde": None, "vorher_sha256": sha_v,
                            "grund": "Inhalt ist veroeffentlicht"}), {"status": 200}),
          (anfrage("GET", "/notiz/r-eins/a/vertraulich.md", "p-drei"), {"status": 200})]),
        ("senken-zweite-person", ["7", "E6", "E7"], "Pflicht der Stelle an: 202 offen, Klasse bleibt",
         mit(stelle={"senken_zweite_person": True}),
         [(anfrage("POST", "/klasse/r-eins/a/vertraulich.md",
                   koerper={"klasse": "oeffentlich", "kunde": None, "vorher_sha256": sha_v,
                            "grund": "Inhalt ist veroeffentlicht"}), {"status": 202}),
          (anfrage("GET", "/notiz/r-eins/a/vertraulich.md", "p-drei"), {"status": 404})]),
        ("chat-registry-ohne-rueckfall", ["8.1", "A13"], "Route fehlt 400, unbekannt 404, ohne Klasse 503, nie ein Rückfall", g,
         [(anfrage("POST", "/chat", koerper={"kunde": None, "nachrichten": [{"rolle": "person", "text": "marke"}]}),
           {"status": 400, "modellaufrufe": 0}),
          (chat("cloud-x"), {"status": 404, "modellaufrufe": 0}),
          (chat("lokal-n"), {"status": 503, "modellaufrufe": 0}),
          (anfrage("GET", "/chat/routen"), {"status": 200})]),
        ("chat-leere-registry", ["8.1", "A13"], "ohne Eintrag der Registry gibt es keinen Chat", mit(registry=[]),
         [(chat("lokal-l"), {"status": 404, "modellaufrufe": 0})]),
        ("chat-strengerer-wert", ["4.1", "A34"],
         "Route cloud-o (oeffentlich), Person mit höchster Leseklasse: nur oeffentlich ohne Kunde im Kontext", g,
         [(chat("cloud-o"), {"status": 200, "modellaufrufe": 1,
                             "kontext": ["r-eins/a/oeffentlich.md", "r-zwei/b/zwei.md", "r-eins/a/alt.md"]})]),
        ("chat-person-begrenzt-route", ["4.1", "A34", "A05"],
         "Route lokal-l (höchste Klasse), Person mit Gruppe intern: die Person begrenzt", g,
         [(chat("lokal-l", person="p-zwei"), {"status": 200, "modellaufrufe": 1,
                                              "kontext": ["r-eins/a/oeffentlich.md", "r-eins/a/intern.md",
                                                          "r-eins/a/alt.md"]})]),
        ("chat-cloud-boden", ["4.1 R3"],
         "Route cloud-k mit der höchsten Klasse, Kunde k-eins erlaubt sie; trotzdem gehen Kundendaten und die höchste Klasse nie an die Cloud", g,
         [(chat("cloud-k", kunde="k-eins"), {"status": 200, "modellaufrufe": 1,
                                            "kontext": ["r-eins/a/oeffentlich.md", "r-eins/a/intern.md",
                                                        "r-eins/a/vertraulich.md", "r-zwei/b/zwei.md",
                                                        "r-eins/a/alt.md"]})]),
        ("chat-kundenraum", ["8.2", "A53"], "lokal mit Kunde k-zwei: k-eins kommt nicht vor; Kunde nicht erlaubt: 404", g,
         [(chat("lokal-l", kunde="k-zwei"), {"status": 200, "modellaufrufe": 1}),
          (chat("cloud-c", kunde="k-zwei"), {"status": 404, "modellaufrufe": 0})]),
        ("chat-vorschlag-bestaetigt", ["8.4", "A38"],
         "Fall 1: Vorschlag ändert nichts, bis die Person bestätigt; zweite Bestätigung 404", lage_vs,
         [(chat("lokal-l"), {"status": 200, "modellaufrufe": 1}),
          (anfrage("GET", "/notiz/r-eins/a/vertraulich.md", "p-drei"), {"status": 404}),
          (anfrage("POST", "/chat/vorschlag/{vorschlag:1}/bestaetigen"), {"status": 200, "modellaufrufe": 0}),
          (anfrage("GET", "/notiz/r-eins/a/vertraulich.md", "p-drei"), {"status": 200}),
          (anfrage("POST", "/chat/vorschlag/{vorschlag:1}/bestaetigen"), {"status": 404})]),
        ("chat-vorschlag-nicht-bestaetigt", ["8.4", "A38"],
         "Fall 2 und 3: ohne Bestätigung und mit Bestätigung einer anderen Person bleibt die Klasse", lage_vs,
         [(chat("lokal-l"), {"status": 200}),
          (anfrage("POST", "/chat/vorschlag/{vorschlag:1}/bestaetigen", "p-drei"), {"status": 404}),
          (anfrage("POST", "/chat/vorschlag/{vorschlag:1}/bestaetigen", csrf=False), {"status": 403}),
          (anfrage("GET", "/notiz/r-eins/a/vertraulich.md", "p-drei"), {"status": 404})]),
        ("chat-vorschlag-heben", ["8.4"], "Heben über den Vorschlag braucht keinen Grund", lage_vs_heben,
         [(chat("lokal-l"), {"status": 200}),
          (anfrage("POST", "/chat/vorschlag/{vorschlag:1}/bestaetigen"), {"status": 200}),
          (anfrage("GET", "/notiz/r-eins/a/oeffentlich.md", "p-drei"), {"status": 404})]),
        ("chat-vorschlag-nicht-frei-im-chat", ["8.4"],
         "Notiz für die Person lesbar, auf der Route des Chats gesperrt: kein Vorschlag, wie nicht gefunden", lage_vs,
         [(chat("cloud-o"), {"status": 200, "modellaufrufe": 1}),
          (anfrage("POST", "/chat/vorschlag/{vorschlag:1}/bestaetigen"), {"status": 404}),
          (anfrage("GET", "/notiz/r-eins/a/vertraulich.md", "p-drei"), {"status": 404})]),
        ("chat-vorschlag-rolle-lesen", ["8.4", "7"],
         "Raumrolle lesen: kein Klassenvorschlag, also auch keine Bestätigung", lage_vs_lesen,
         [(chat("lokal-l", person="p-zwei"), {"status": 200, "modellaufrufe": 1}),
          (anfrage("POST", "/chat/vorschlag/{vorschlag:1}/bestaetigen", "p-zwei"), {"status": 404}),
          (anfrage("GET", "/notiz/r-eins/a/intern.md", "p-eins"), {"status": 200})]),
        ("kopf-bom-behaelt-kunde", ["4.1.1", "4.1 R3", "A53"],
         "Byte Order Marks vor dem Kopf, auch mehrere und vor Leerzeilen: Klasse und Kunde gelten; keine Cloud-Route und "
         "kein Chat eines anderen Kunden sieht die Notiz", kopf_bom,
         [(anfrage("GET", "/notiz/r-eins/a/kopf-bom.md"), {"status": 200}),
          (anfrage("GET", "/notiz/r-eins/a/kopf-bom-mehrfach.md"), {"status": 200}),
          (anfrage("GET", "/notiz/r-eins/a/kopf-bom.md", "p-zwei"), {"status": 404}),
          (anfrage("GET", "/notiz/r-eins/a/verweis.md", "p-zwei"), {"status": 200}),
          (chat("cloud-c"), {"status": 200, "kontext": nur_offen}),
          (chat("lokal-l", kunde="k-zwei"), {"status": 200, "kontext": nur_offen})]),
        ("kopf-offen-sperrt", ["4.1.1", "2.3"],
         "ein Kopf ohne Ende sperrt auf jedem Weg, nie gilt die Vorgabestufe; die Antwort gleicht der für eine fremde "
         "Kundennotiz", kopf_offen, kopf_gesperrt("a/kopf-offen.md") + kopf_gesperrt("a/kopf-offen-bom.md")[1:3]),
        ("kopf-ohne-feldzeile-sperrt", ["4.1.1", "2.3"],
         "ein Kopf, dessen erste Zeile kein Feld ist, sperrt auf jedem Weg", kopf_ohne_feld,
         kopf_gesperrt("a/kopf-ohne-feld.md")),
        ("kopf-weiterer-block-sperrt", ["4.1.1"],
         "der Text hinter dem Kopf beginnt mit ---, als Trennlinie oder als zweiter Kopf hinter einem Block aus Kommentaren: "
         "gesperrt", kopf_dahinter,
         kopf_gesperrt("a/kopf-trennlinie.md") + kopf_gesperrt("a/kopf-kommentar-dann-kopf.md")[1:3]),
        ("diagnose-nur-admin", ["6.6", "A125"], "Diagnose nur für Admins der Firmenvorgabe", g,
         [(anfrage("GET", "/diagnose"), {"status": 200}), (anfrage("GET", "/diagnose", "p-drei"), {"status": 403})]),
        ("teilen-ansicht-ohne-mitglieder", ["18.2", "18.3"],
         "Kurzansicht für Projekt- und Firmenraum: Teams, Einzelne nur als Zahl, alle Angemeldeten, Klasse und "
         "Fassung; kein Mitglied, keine Kennung, kein Pseudonym", lt,
         [(ansicht("r-projekt"), {"status": 200}), (ansicht("r-firma"), {"status": 200})]),
        ("teilen-bestaetigt", ["18.4", "18.5", "18.7"],
         "Gut-Fall: Ansicht, dann Bestätigung mit ihrer Fassung; erst danach liest das Team die Notiz im Zielraum; "
         "die Ortsklasse des Firmenraums hebt die Klasse, Teilen senkt nie", lt,
         [(anfrage("GET", "/notiz/r-projekt/a/oeffentlich.md", "p-zwei"), {"status": 404}),
          (ansicht("r-projekt"), {"status": 200}),
          (teilen("r-projekt", "{fassung:1}", sha_o), {"status": 201}),
          (anfrage("GET", "/notiz/r-projekt/a/oeffentlich.md", "p-zwei"), {"status": 200}),
          (teilen("r-projekt", "{fassung:1}", sha_o), {"status": 409}),
          (ansicht("r-firma"), {"status": 200}),
          (teilen("r-firma", "{fassung:2}", sha_o), {"status": 201})]),
        ("teilen-kreis-geaendert", ["18.5", "18.6"],
         "Schlecht-Fall: Der Kreis wächst zwischen Ansicht und Bestätigung; 409 und die Notiz bleibt privat; "
         "eine neue Ansicht mit neuer Bestätigung teilt",
         lage_teilen(aenderungen=[{"nach_schritt": 0, "raum": "r-projekt", "kreis": kreis_mehr}]),
         [(ansicht("r-projekt"), {"status": 200}),
          (teilen("r-projekt", "{fassung:1}", sha_o), {"status": 409}),
          (anfrage("GET", "/notiz/r-projekt/a/oeffentlich.md", "p-zwei"), {"status": 404}),
          (ansicht("r-projekt"), {"status": 200}),
          (teilen("r-projekt", "{fassung:2}", sha_o), {"status": 201})]),
        ("teilen-kreis-unbekannt", ["18.2", "18.5"],
         "Schlecht-Fall: Kreis nicht feststellbar (vorher oder nach der Ansicht); 503, die Notiz bleibt privat",
         lage_teilen(aenderungen=[{"nach_schritt": 1, "raum": "r-projekt", "kreis": None}]),
         [(ansicht("r-wiki"), {"status": 503}),
          (ansicht("r-projekt"), {"status": 200}),
          (teilen("r-projekt", "{fassung:1}", sha_o), {"status": 503}),
          (anfrage("GET", "/notiz/r-projekt/a/oeffentlich.md", "p-zwei"), {"status": 404})]),
        ("teilen-option-aus", ["18.1"],
         "Schlecht-Fall: Option fehlt oder ist aus, oder der Zielraum ist kein geteilter Raum: 403, nichts geschrieben",
         lage_teilen(an=False, teilen={"zielraeume": [{"raum": "r-projekt", "art": "projekt"}]}),
         [(ansicht("r-projekt"), {"status": 403}),
          (teilen("r-projekt", "0" * 64, sha_o), {"status": 403}),
          (anfrage("GET", "/notiz/r-projekt/a/oeffentlich.md", "p-zwei"), {"status": 404})]),
        ("teilen-option-fehlt", ["18.1"], "Schlecht-Fall: ohne Option teilt niemand; ein nicht gelisteter Raum ist 403",
         g, [(ansicht("r-zwei"), {"status": 403})]),
        ("teilen-nur-gelistete-raeume", ["18.1"], "Schlecht-Fall: Raum mit Schreibrecht, aber nicht als geteilt gelistet",
         lt, [(ansicht("r-zwei"), {"status": 403}), (teilen("r-zwei", "0" * 64, sha_o), {"status": 403})]),
        ("teilen-zielwechsel", ["18.4", "18.6"],
         "Schlecht- und Gut-Fall: Die Fassung des einen Zielraums gilt nicht für einen anderen, auch nicht bei gleichem "
         "Kreis; nach neuer Ansicht für den neuen Zielraum gilt die Bestätigung", lt,
         [(ansicht("r-projekt"), {"status": 200}),
          (teilen("r-projekt-b", "{fassung:1}", sha_o), {"status": 409}),
          (teilen("r-firma", "{fassung:1}", sha_o), {"status": 409}),
          (ansicht("r-projekt-b"), {"status": 200}),
          (teilen("r-projekt-b", "{fassung:2}", sha_o), {"status": 201}),
          (anfrage("GET", "/notiz/r-projekt/a/oeffentlich.md", "p-zwei"), {"status": 404})]),
        ("teilen-rechte-und-form", ["18.3", "18.4", "18.8"],
         "Schlecht-Fälle: Quelle nicht lesbar 404, Zielraum ohne Rolle 404, nur Lesen 403, gleicher Raum 400, "
         "veralteter Stand 409, Feld zur Abnahme oder Klasse im Körper 400", lt,
         [(ansicht("r-projekt", "r-eins/a/vertraulich.md", "p-zwei"), {"status": 404}),
          (ansicht("r-drei"), {"status": 404}),
          (ansicht("r-lesen"), {"status": 403}),
          (ansicht("r-eins"), {"status": 400}),
          (anfrage("GET", "/teilen/r-eins/a/oeffentlich.md"), {"status": 400}),
          (ansicht("r-projekt"), {"status": 200}),
          (teilen("r-projekt", "{fassung:1}", "0" * 64), {"status": 409}),
          (teilen("r-projekt", "{fassung:1}", sha_o, abnehmen=True), {"status": 400}),
          (teilen("r-projekt", "{fassung:1}", sha_o, klasse="oeffentlich"), {"status": 400})]),
        ("teilen-einzeln-nur-zahl", ["18.2"],
         "Gut-Fall: die Zeile für Einzelne ist nur eine Zahl, ohne Rolle, ohne Anmeldenamen und E-Mail; ein Team ohne "
         "Zugriff erscheint nicht", lage_kreise({"r-projekt": KREIS_EINZELN}),
         [(ansicht("r-projekt"), {"status": 200})]),
        ("teilen-sichtbar-fuer-alle", ["18.2"],
         "Gut- und Schlecht-Fall: „für alle Angemeldeten“ nur, wenn das Repository nicht privat ist und der Besitzer öffentlich; "
         "eine begrenzte Organisation oder ein privates Repository zählt nicht",
         lage_kreise({"r-projekt-b": KREIS_OEFFENTLICH, "r-projekt-c": KREIS_ORG_BEGRENZT,
                      "r-projekt-d": KREIS_PRIVAT_ORG_OEFFENTLICH}),
         [(ansicht("r-projekt-b"), {"status": 200}), (ansicht("r-projekt-c"), {"status": 200}),
          (ansicht("r-projekt-d"), {"status": 200})]),
        ("teilen-kreis-nicht-feststellbar", ["18.2", "18.3"],
         "Schlecht-Fälle: ein Recht mit unbekanntem Wert oder eine nicht ganz lesbare Liste machen den Kreis nicht "
         "feststellbar, 503 und die Notiz bleibt privat; ein vollständiger Kreis bleibt gültig",
         lage_kreise({"r-projekt-e": KREIS_UNBEKANNT, "r-projekt-f": KREIS_UNVOLLSTAENDIG}),
         [(ansicht("r-projekt-e"), {"status": 503}), (ansicht("r-projekt-f"), {"status": 503}),
          (teilen("r-projekt-f", "0" * 64, sha_o), {"status": 503}), (ansicht("r-projekt-b"), {"status": 200})]),
    ]


def kern_pruefen(name, i, kern, erw):
    fehler = []
    if erw["status"] != kern["status"]:
        fehler.append(f"{name} Schritt {i}: Status {erw['status']}, ausgeschrieben {kern['status']}")
    if "modellaufrufe" in kern and erw["modellaufrufe"] != kern["modellaufrufe"]:
        fehler.append(f"{name} Schritt {i}: Modellaufrufe {erw['modellaufrufe']}, ausgeschrieben {kern['modellaufrufe']}")
    if "kontext" in kern and erw["kontext"] != kern["kontext"]:
        fehler.append(f"{name} Schritt {i}: Kontext {erw['kontext']}, ausgeschrieben {kern['kontext']}")
    k = erw["koerper"] or {}
    if "pfade" in kern and [f"{t['raum']}/{t['pfad']}" for t in k.get("treffer", [])] != kern["pfade"]:
        fehler.append(f"{name} Schritt {i}: Treffer weichen ab: {[t['raum'] + '/' + t['pfad'] for t in k.get('treffer', [])]}")
    if "gesperrt" in kern and k.get("gesperrt") != kern["gesperrt"]:
        fehler.append(f"{name} Schritt {i}: gesperrt {k.get('gesperrt')}, ausgeschrieben {kern['gesperrt']}")
    return fehler


def bauen():
    fehler, ausgabe = [], {}
    for f in json.loads((HIER / "kopf-formen.json").read_text(encoding="utf-8")):
        if kopf_lesen(f["roh"])[2] != f["gesperrt"]:
            fehler.append(f"kopf-formen.json {f['name']}: die Referenz weicht ab")
    for name, regeln, beschreibung, lage, schritte in faelle():
        fall = {"name": name, "regeln": regeln, "beschreibung": beschreibung, "lage": lage,
                "schritte": [{"anfrage": a} for a, _ in schritte]}
        erw = rechnen(fall)
        for i, ((_, kern), e) in enumerate(zip(schritte, erw)):
            fehler += kern_pruefen(name, i, kern, e)
            fall["schritte"][i]["erwartung"] = e
        ausgabe[name + ".json"] = fall
    return fehler, ausgabe


# Fälle, deren Bau noch aussteht (README Abschnitt 18.9): sie stehen in faelle-ausstehend/ und nicht in faelle/, bis der
# Bau des Teilen-Wegs folgt. Das Crate liest nur faelle/; pruefen.py prüft beide Ordner.
AUSSTEHEND = frozenset([
    "teilen-ansicht-ohne-mitglieder", "teilen-bestaetigt", "teilen-kreis-geaendert", "teilen-kreis-unbekannt",
    "teilen-option-aus", "teilen-option-fehlt", "teilen-nur-gelistete-raeume", "teilen-zielwechsel",
    "teilen-rechte-und-form", "teilen-einzeln-nur-zahl", "teilen-sichtbar-fuer-alle", "teilen-kreis-nicht-feststellbar",
])


def main():
    fehler, ausgabe = bauen()
    if fehler:
        for f in fehler:
            print("FEHLER", f, file=sys.stderr)
        return 1
    namen = {name[:-len(".json")] for name in ausgabe}
    if AUSSTEHEND - namen:
        print(f"FEHLER ausstehend, aber nicht gebaut: {sorted(AUSSTEHEND - namen)}", file=sys.stderr)
        return 1
    for teil in ("faelle", "faelle-ausstehend"):
        ziel = HIER / teil
        if ziel.exists():
            shutil.rmtree(ziel)
        ziel.mkdir()
    zahl = {"faelle": 0, "faelle-ausstehend": 0}
    for name, fall in sorted(ausgabe.items()):
        teil = "faelle-ausstehend" if name[:-len(".json")] in AUSSTEHEND else "faelle"
        (HIER / teil / name).write_text(json.dumps(fall, ensure_ascii=False, indent=1) + "\n", encoding="utf-8")
        zahl[teil] += 1
    print(f"{zahl['faelle']} Fälle geschrieben, {zahl['faelle-ausstehend']} ausstehend in faelle-ausstehend/")
    return 0


if __name__ == "__main__":
    sys.exit(main())
