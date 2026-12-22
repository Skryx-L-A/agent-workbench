"""Referenz des Vertrags `wissensquellen` (README.md) für die Formen anmeldung, verbindung, einstufen, dokument, bewertung,
treffer und vault.

Nur Standardbibliothek. Reine Funktionen ohne Datei, Uhr, Zufall, Netz und Umgebung. Der Fallbauer (bau-faelle.py) schreibt
mit ihr die Erwartungen, die Prüfung (pruefen.py) rechnet jede Erwartung mit ihr nach.
"""
import hashlib
import json
import re
import unicodedata

SCHLUESSEL = re.compile(r"^[a-z0-9][a-z0-9._-]{0,63}\Z")
STEUER = re.compile(r"[\x00-\x1f\x7f-\x9f]")
KENNUNG = re.compile(r"^[^\x00-\x1f\x7f-\x9f\s](?:[^\x00-\x1f\x7f-\x9f]{0,198}[^\x00-\x1f\x7f-\x9f\s])?\Z")
ZWEIG = re.compile(r"^[A-Za-z0-9_][A-Za-z0-9._/-]{0,199}\Z")
ADRESSE = re.compile(r"^https://[A-Za-z0-9.-]+(?::[0-9]{1,5})?(?:/[^\s?#\x00-\x1f\x7f-\x9f]*)?\Z")
URL = re.compile(r"^https://([A-Za-z0-9-]+(?:\.[A-Za-z0-9-]+)*)(?::([1-9][0-9]{0,4}))?(?:/(.*))?\Z", re.DOTALL)
PFADZEICHEN = frozenset("ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-._~!$&'()*+,;=:@")
COMMIT = re.compile(r"^[0-9a-f]{40}(?:[0-9a-f]{24})?\Z")
SHA = re.compile(r"^[0-9a-f]{64}\Z")
ZEIT = re.compile(r"^[0-9]{4}-[0-9]{2}-[0-9]{2}T[0-9]{2}:[0-9]{2}(?::[0-9]{2}(?:\.[0-9]+)?)?(?:Z|[+-][0-9]{2}:[0-9]{2})\Z")
GESPERRT = ("90-secrets", ".git", ".obsidian", "_meta")

# art -> (zugang, bereichsart, schreiben möglich)
ARTEN = {
    "markdown-vault": ("git", "pfad", True),
    "git-repo": ("git", "pfad", True),
    "dokumentablage": ("versionsverwaltung", "pfad", True),
    "wiki": ("mcp", "kennung", True),
    "tickets": ("mcp", "kennung", True),
    "planung": ("mcp", "kennung", True),
    "vektorindex": ("index", "kennung", False),
    "fachportal": ("mcp", None, False),
}
ORT_FELDER = {"git": {"repo", "zweig"}, "mcp": {"server"}, "versionsverwaltung": {"server", "wurzel"}, "index": {"server"}}
QUELLE_FELDER = {"art", "ort", "datenklasse", "kunde", "bereiche", "nur", "regeldatei", "schreiben", "an"}

BEWERTUNG_KENNUNG = "wb-bewertung/1"
# Qualitaetsklassen der Bewertung (README 7.2). Reihenfolge = Priorität absteigend: die Hauptklasse ist die erste Klasse
# der Befunde in dieser Reihenfolge. Die Qualitaet ist nie die Datenklasse (README 7.5).
BEWERTUNG_KLASSEN = ("duplikat", "veraltet", "konflikt", "konvertierung_schlecht", "unklar", "generiert", "ok")
BEWERTUNG_AKTIONEN = ("keine", "loeschen", "zusammenfuehren", "abwerten", "neu_konvertieren", "mensch")

KOPF_PFLICHT = ("source_key", "source_system", "source_id", "source_revision", "converter")
KOPF_TEXT = ("source_key", "source_system", "source_id", "source_revision", "converter", "converter_version", "source",
             "format", "source_system", "source_url", "source_title", "source_path", "source_area", "source_author",
             "source_creator", "source_editor", "source_owner", "generator", "conversion_status", "conversion_grade",
             "language")
KOPF_ZEIT = ("source_modified", "converted_at", "source_changed_at", "source_created_at", "source_data_modified")
KOPF_VERBOTEN = ("klasse", "datenklasse", "data_class", "classification", "kunde", "customer")

FUNDSTELLE = {
    "markdown-vault": ({"repo", "pfad", "commit"}, {"zeilen"}),
    "git-repo": ({"repo", "pfad", "commit"}, {"zeilen"}),
    "dokumentablage": ({"pfad", "revision"}, set()),
    "wiki": ({"seite", "revision"}, set()),
    "tickets": ({"ticket"}, {"kommentar"}),
    "planung": ({"element"}, set()),
    "vektorindex": ({"sammlung", "punkt", "dokument"}, set()),
    "fachportal": ({"url", "stand"}, set()),
}
TREFFER_FELDER = {"quelle", "art", "bereich", "datenklasse", "kunde", "fundstelle", "text", "qualitaet"}
BEWERTUNG_STATUS = BEWERTUNG_KLASSEN + ("fehlt", "ungueltig", "nicht-passend")


class Ungueltig(Exception):
    """Gültiges JSON mit unzulässigem Inhalt; args: (grund, betroffene Quellen)."""

    def __init__(self, grund, quellen=()):
        super().__init__(grund)
        self.grund = grund
        self.quellen = sorted(set(quellen))


class Unlesbar(Exception):
    """Kein JSON, doppelter Schlüssel oder kein Objekt (Exit 3)."""


def streng(text):
    def paare(liste):
        obj = {}
        for k, v in liste:
            if k in obj:
                raise Unlesbar(f"doppelter Schlüssel {k}")
            obj[k] = v
        return obj
    try:
        return json.loads(text, object_pairs_hook=paare)
    except ValueError as x:
        raise Unlesbar(str(x)) from None


def sha256(roh):
    return hashlib.sha256(roh).hexdigest()


# ---- Vorgabe (nur die Teile, die dieser Vertrag liest; die volle Prüfung ist Vertrag 3) -------------------------------
def vorgabe_lesen(v):
    if not isinstance(v, dict) or not isinstance(v.get("klassen"), list) or not v["klassen"]:
        raise Unlesbar("vorgabe")
    klassen = v["klassen"]
    if any(not isinstance(k, str) or not SCHLUESSEL.match(k) for k in klassen) or len(set(klassen)) != len(klassen):
        raise Unlesbar("vorgabe")
    stufe = v.get("vorgabestufe", klassen[-1])
    if stufe not in klassen:
        raise Unlesbar("vorgabe")
    kunden = {k["schluessel"] for k in v.get("kunden", []) if isinstance(k, dict) and isinstance(k.get("schluessel"), str)}
    return {"klassen": klassen, "stufe": stufe, "kunden": kunden}


def rang(vg, klasse):
    return vg["klassen"].index(klasse)


def hoechste(vg):
    return vg["klassen"][-1]


# ---- Pfade und Orte ------------------------------------------------------------------------------------------------
def pfad_form(p):
    if not isinstance(p, str) or p == "" or p.startswith("/") or p.endswith("/") or STEUER.search(p) or "\\" in p:
        return False
    return all(t not in ("", ".", "..") for t in p.split("/"))


def pfad_gesperrt(p):
    return any(t.casefold() in GESPERRT or t.startswith(".") for t in p.split("/"))


def ordner_von(rel):
    return rel.rsplit("/", 1)[0] if "/" in rel else ""


def deckt(oben, unten):
    """`oben` deckt `unten` nach ganzen Teilen; "" deckt alles."""
    return oben == "" or unten == oben or unten.startswith(oben + "/")


def hat_zugangsdaten(text):
    if not isinstance(text, str) or "://" not in text:
        return False
    autoritaet = text.split("://", 1)[1].split("/", 1)[0]
    return "@" in autoritaet


def _url_teil(teil):
    """Ein Teil des Pfads einer URL, entschlüsselt; None, wenn er nicht in seiner einen Schreibweise steht (README 4.2)."""
    roh, i = bytearray(), 0
    while i < len(teil):
        if teil[i] == "%":
            if not re.match(r"[0-9A-F]{2}\Z", teil[i + 1:i + 3]):
                return None
            wert = int(teil[i + 1:i + 3], 16)
            if chr(wert) in PFADZEICHEN or wert == 0x2F:
                return None
            roh.append(wert)
            i += 3
        elif teil[i] in PFADZEICHEN:
            roh.append(ord(teil[i]))
            i += 1
        else:
            return None
    try:
        text = roh.decode("utf-8")
    except UnicodeDecodeError:
        return None
    return text if pfad_form(text) else None


def url_teile(text):
    """(https://host[:port], entschlüsselter Pfad) einer kanonischen URL, sonst None. Umgerechnet wird nur: Host klein, `:443` weg,
    ein `/` am Ende weg."""
    m = URL.match(text) if isinstance(text, str) else None
    if not m or int(m.group(2) or 1) > 65535:
        return None
    kopf = "https://" + m.group(1).lower() + ("" if m.group(2) in (None, "443") else ":" + m.group(2))
    pfad = m.group(3) or ""
    if pfad.startswith("/"):
        return None
    pfad = pfad[:-1] if pfad.endswith("/") else pfad
    teile = [_url_teil(t) for t in pfad.split("/")] if pfad else []
    return None if None in teile else (kopf, "/".join(teile))


def url_form(text):
    return url_teile(text) is not None


def adresse_form(text):
    """Adresse einer Seite eines Fachportals in einer Fundstelle: sie wird gezeigt und nie verglichen."""
    return isinstance(text, str) and bool(ADRESSE.match(text))


def _verbinden(oben, unten):
    return "/".join(t for t in (oben, unten) if t)


def ablage_ort(server, wurzel):
    """Der Ort einer Dokumentablage als ein Pfad: `server` und `wurzel` zusammen (README 4.4)."""
    kopf, pfad = url_teile(server)
    return kopf, _verbinden(pfad, wurzel)


def absolut_form(text):
    return isinstance(text, str) and text.startswith("/") and (text == "/" or pfad_form(text[1:].rstrip("/") or "x"))


def zweig_form(z):
    return (isinstance(z, str) and bool(ZWEIG.match(z)) and ".." not in z and "//" not in z and not z.endswith("/")
            and not z.endswith(".lock"))


def ort_norm(text):
    """Kennung eines Orts für doppelt und überlappend: Schema und Host klein, Standardport `:443` weg, `/` und `.git` am Ende weg."""
    if text.startswith("https://"):
        rest = text[len("https://"):]
        host, _, pfad = rest.partition("/")
        host = host.lower()
        if host.endswith(":443"):
            host = host[:-len(":443")]
        text = "https://" + host + ("/" + pfad if pfad else "")
    text = text.rstrip("/")
    if text.endswith(".git"):
        text = text[:-4].rstrip("/")
    return text or "/"


def kennung_form(k):
    return isinstance(k, str) and bool(KENNUNG.match(k))


# ---- Q1 bis Q7: Quellendatei ---------------------------------------------------------------------------------------
def _quelle_form_gut(s, q):
    """Form einer einzelnen Quelle (README 4.3, Stufe 1); der Schlüssel muss Schlüsselform haben."""
    if not SCHLUESSEL.match(s) or not isinstance(q, dict):
        return False
    if not set(q) <= QUELLE_FELDER or "art" not in q or "ort" not in q:
        return False
    typen = {"art": str, "ort": dict, "datenklasse": str, "kunde": str, "bereiche": dict, "nur": list, "regeldatei": str,
             "schreiben": bool, "an": bool}
    for k, t in typen.items():
        if k in q and not isinstance(q[k], t):
            return False
    if any(not isinstance(v, str) for v in q["ort"].values()):
        return False
    for b in q.get("bereiche", {}).values():
        if not isinstance(b, dict) or not set(b) <= {"datenklasse", "kunde"} or not isinstance(b.get("datenklasse"), str):
            return False
        if "kunde" in b and not isinstance(b["kunde"], str):
            return False
    nur = q.get("nur")
    return nur is None or (bool(nur) and all(isinstance(x, str) for x in nur) and len(set(nur)) == len(nur))


def _form(qd):
    """Stufe 1: ein Verstoß der ganzen Datei nennt keine Quelle, sonst alle betroffenen Quellen."""
    if not isinstance(qd, dict) or set(qd) != {"fassung", "quellen"}:
        raise Ungueltig("form")
    if type(qd["fassung"]) is not int or not isinstance(qd["quellen"], dict):
        raise Ungueltig("form")
    schlecht = [s for s, q in qd["quellen"].items() if not _quelle_form_gut(s, q)]
    if schlecht:
        raise Ungueltig("form", schlecht)


def _zugangsdaten(q):
    return any(hat_zugangsdaten(v) for v in q["ort"].values())


def _ort_form_gut(q):
    zugang = ARTEN[q["art"]][0]
    ort = q["ort"]
    if set(ort) != ORT_FELDER[zugang]:
        return False
    gut = {
        "git": lambda: (url_form(ort["repo"]) or absolut_form(ort["repo"])) and zweig_form(ort["zweig"]),
        "mcp": lambda: bool(SCHLUESSEL.match(ort["server"])),
        "versionsverwaltung": lambda: url_form(ort["server"]) and (ort["wurzel"] == "" or pfad_form(ort["wurzel"])),
        "index": lambda: url_form(ort["server"]),
    }[zugang]()
    return bool(gut) and ("regeldatei" not in q or absolut_form(q["regeldatei"]))


def _abdeckung(q):
    """(Ortskennung, Liste der Spannen oder None für alles, Bereichsart)."""
    zugang, bart, _ = ARTEN[q["art"]]
    ort = q["ort"]
    if zugang == "git":
        kennung = ("git", ort_norm(ort["repo"]))
    elif zugang == "versionsverwaltung":
        kennung = None
    elif zugang == "index":
        kennung = ("index", ort_norm(ort["server"]))
    else:
        kennung = ("mcp", ort["server"])
    if bart == "pfad":
        wurzel = ""
        if zugang == "versionsverwaltung":
            kopf, wurzel = ablage_ort(ort["server"], ort["wurzel"])
            kennung = (zugang, kopf)
        spannen = [_verbinden(wurzel, n) for n in q.get("nur", [""])]
        return kennung, sorted(spannen), "pfad"
    nur = q.get("nur")
    return kennung, (sorted(nur) if nur is not None else None), "kennung"


def _vergleich(q):
    """Schlüssel, unter dem Quellen verglichen werden (README 4.4): der Ort, bei Kennungsbereichen und beim Fachportal auch die Art."""
    kennung = _abdeckung(q)[0]
    return kennung if ARTEN[q["art"]][1] == "pfad" else kennung + (q["art"],)


def _ueberlappt(a, b):
    if a[2] == "pfad" and b[2] == "pfad":
        return any(deckt(x, y) or deckt(y, x) for x in a[1] for y in b[1])
    if a[1] is None or b[1] is None:
        return True
    return bool(set(a[1]) & set(b[1]))


def _betroffene(namen, quellen, bedingung, grund):
    """Prüft eine Bedingung über alle Quellen; trifft sie zu, nennt der Befund alle betroffenen Quellen (sortiert)."""
    betroffen = [s for s in namen if bedingung(quellen[s])]
    if betroffen:
        raise Ungueltig(grund, betroffen)


def anmeldung_pruefen(qd, vg):
    """Gibt die Quellendatei mit Vorgaben zurück oder wirft Ungueltig (Q1 bis Q7, Reihenfolge nach README 4.3).

    Jede Bedingung gilt für alle Quellen; der erste Grund gilt, und `quellen` nennt alle von ihm betroffenen Quellen.
    """
    _form(qd)
    if qd["fassung"] != 1:
        raise Ungueltig("fassung")
    quellen = qd["quellen"]
    namen = sorted(quellen, key=lambda s: s.encode("utf-8"))
    _betroffene(namen, quellen, lambda q: q["art"] not in ARTEN, "art-unbekannt")
    _betroffene(namen, quellen, _zugangsdaten, "zugangsdaten-im-ort")
    _betroffene(namen, quellen, lambda q: not _ort_form_gut(q), "ort-form")

    def klassen_falsch(q):
        klassen = [q["datenklasse"]] if "datenklasse" in q else []
        klassen += [b["datenklasse"] for b in q.get("bereiche", {}).values()]
        return any(k not in vg["klassen"] for k in klassen)

    def kunden_falsch(q):
        kunden = [q["kunde"]] if "kunde" in q else []
        kunden += [b["kunde"] for b in q.get("bereiche", {}).values() if "kunde" in b]
        return any(k not in vg["kunden"] for k in kunden)

    def bereich_falsch(q):
        bart = ARTEN[q["art"]][1]
        alle = list(q.get("bereiche", {})) + list(q.get("nur", []))
        if bart == "pfad":
            return any(not pfad_form(b) or pfad_gesperrt(b) for b in alle)
        return bart == "kennung" and any(not kennung_form(b) for b in alle)

    _betroffene(namen, quellen, klassen_falsch, "datenklasse-unbekannt")
    _betroffene(namen, quellen, kunden_falsch, "kunde-unbekannt")
    _betroffene(namen, quellen, lambda q: ARTEN[q["art"]][1] is None and ("bereiche" in q or "nur" in q),
                "bereiche-nicht-moeglich")
    _betroffene(namen, quellen, bereich_falsch, "bereich-form")
    _betroffene(namen, quellen, lambda q: "regeldatei" in q and q["art"] != "markdown-vault", "regeldatei-nur-vault")
    _betroffene(namen, quellen, lambda q: "regeldatei" in q and ("datenklasse" in q or "bereiche" in q),
                "regeldatei-ausschliesslich")
    _betroffene(namen, quellen,
                lambda q: "kunde" in q and any(b.get("kunde", q["kunde"]) != q["kunde"] for b in q.get("bereiche", {}).values()),
                "kunde-widerspruch")
    _betroffene(namen, quellen, lambda q: q.get("schreiben") is True and not ARTEN[q["art"]][2], "schreiben-nicht-moeglich")
    abd = {s: _abdeckung(quellen[s]) for s in namen}
    vgl = {s: _vergleich(quellen[s]) for s in namen}
    paare = []
    for i, a in enumerate(namen):
        for b in namen[i + 1:]:
            if vgl[a] == vgl[b] and _ueberlappt(abd[a], abd[b]):
                paare.append((a, b, "doppelt" if abd[a][1] == abd[b][1] else "ueberlappend"))
    if paare:
        # Der Grund ist der des ersten Paares; genannt werden alle Quellen, die in einem Paar mit diesem Grund stehen.
        grund = paare[0][2]
        raise Ungueltig(grund, [x for a, b, g in paare if g == grund for x in (a, b)])
    return {s: {**quellen[s], "schreiben": quellen[s].get("schreiben", False), "an": quellen[s].get("an", True)}
            for s in namen}


def anmeldung(qd_oder_text, vg, zustand=None):
    try:
        qd = streng(qd_oder_text) if isinstance(qd_oder_text, str) else qd_oder_text
        anmeldung_pruefen(qd, vg)
        _zustand_pruefen(zustand)
        return {"exit": 0, "gueltig": True, "grund": None, "quellen": []}
    except Unlesbar:
        return {"exit": 3, "gueltig": False, "grund": "unlesbar", "quellen": []}
    except Ungueltig as x:
        return {"exit": 5, "gueltig": False, "grund": x.grund, "quellen": x.quellen}


# ---- Q13, Q20, Q21: Verbindung -------------------------------------------------------------------------------------
def _ursprung(p):
    """Die sortierte Menge der Wurzel-Commits aus der Probe; nicht bestimmbar (fehlt, leer, falsche Form) heißt None."""
    u = p.get("ursprung")
    if not isinstance(u, list) or not u or any(not isinstance(c, str) or not COMMIT.match(c) for c in u):
        return None
    return tuple(sorted(set(u)))


def verbindung(qd, vg, hub_server, proben, gesperrt=()):
    """Status je Quelle aus der Probe des Adapters; eine Quelle fällt allein aus, die anderen bleiben.

    `gesperrt`: Schlüssel der Quellen, deren Werkzeug der Hub sperrt. Zwei Quellen mit gleichem Ursprung und überlappender
    Abdeckung: die mit dem später sortierten Schlüssel ist `doppelter-ursprung` (README 5).
    """
    quellen = anmeldung_pruefen(qd, vg)
    namen = sorted(quellen, key=lambda s: s.encode("utf-8"))
    status, doppelt = {}, {}
    for s in namen:
        q = quellen[s]
        p = proben.get(s, {})
        if not q["an"]:
            st = "aus"
        elif ARTEN[q["art"]][0] == "mcp" and q["ort"]["server"] not in hub_server:
            st = "server-unbekannt"
        elif ARTEN[q["art"]][0] == "mcp" and s in gesperrt:
            st = "werkzeug-gesperrt"
        elif p.get("erreichbar") is not True:
            st = "nicht-erreichbar"
        elif p.get("lesbar") is not True:
            st = "keine-leserechte"
        else:
            st = "bereit"
        status[s] = st
    behalten = []
    for s in namen:
        q = quellen[s]
        u = _ursprung(proben.get(s, {}))
        if status[s] != "bereit" or ARTEN[q["art"]][0] != "git" or u is None:
            continue
        erste = next((t for t in behalten if _ursprung(proben.get(t, {})) == u
                      and _ueberlappt(_abdeckung(quellen[t]), _abdeckung(q))), None)
        if erste is None:
            behalten.append(s)
        else:
            status[s], doppelt[s] = "doppelter-ursprung", erste
    aus = {}
    for s in namen:
        p = proben.get(s, {})
        aus[s] = {"status": status[s], "schreiben": status[s] == "bereit" and quellen[s]["schreiben"] and p.get("schreibbar") is True}
        if s in doppelt:
            aus[s]["doppelt_von"] = doppelt[s]
    return {"quellen": aus, "bereit": [s for s in namen if status[s] == "bereit"]}


# ---- Q21: Lese-Ergebnis einer Quelle (README 6.2) -------------------------------------------------------------------
LESE_GRUENDE = ("abbruch", "frist", "ratenbegrenzung", "grenze", "werkzeug-gesperrt", "liste-veraendert")
GANZ_MAX = 2 ** 63 - 1


def lesen(vg, qd, ergebnisse):
    """Prüft die Lese-Ergebnisse der Quellen und nennt die unvollständig gelesenen (sortiert nach den Bytes des Schlüssels)."""
    quellen = anmeldung_pruefen(qd, vg)
    if not isinstance(ergebnisse, dict):
        return {"ok": False, "grund": "ergebnis-form"}
    unvollstaendig = []
    for s in sorted(ergebnisse, key=lambda x: x.encode("utf-8")):
        e = ergebnisse[s]
        if s not in quellen:
            return {"ok": False, "grund": "quelle-unbekannt"}
        if not quellen[s]["an"]:
            return {"ok": False, "grund": "quelle-aus"}
        if (not isinstance(e, dict) or set(e) != {"vollstaendig", "gelesen", "grund"} or not isinstance(e["vollstaendig"], bool)
                or type(e["gelesen"]) is not int or not 0 <= e["gelesen"] <= GANZ_MAX
                or not (e["grund"] is None or isinstance(e["grund"], str))):
            return {"ok": False, "grund": "ergebnis-form"}
        if e["vollstaendig"]:
            if e["grund"] is not None:
                return {"ok": False, "grund": "grund-unerwartet"}
            continue
        if e["grund"] is None:
            return {"ok": False, "grund": "grund-fehlt"}
        if e["grund"] not in LESE_GRUENDE:
            return {"ok": False, "grund": "grund-unbekannt"}
        unvollstaendig.append({"quelle": s, "gelesen": e["gelesen"], "grund": e["grund"]})
    return {"ok": True, "unvollstaendig": unvollstaendig}


# ---- Regeldatei aus `uebergang` (3.4), nur gelesen -----------------------------------------------------------------
HERKUENFTE = ("zuordnung", "ist-stand")
ALTKLASSEN = ("PUBLIC", "INTERNAL", "CONFIDENTIAL", "CUSTOMER")


def _text_liste_gut(x):
    return isinstance(x, list) and all(isinstance(k, str) and k != "" for k in x) and len(set(x)) == len(x)


def regeldatei_lesen(rd, vg):
    """Liest die Regeldatei wie `uebergang` 3.4: genau seine Felder, jede Abweichung ist `regeldatei-ungueltig`."""
    schlecht = Ungueltig("regeldatei-ungueltig")
    pflicht = {"fassung", "klassen_sha256", "vorgabe", "altklassen", "altkunden", "ordner"}
    if not isinstance(rd, dict) or set(rd) != pflicht or type(rd["fassung"]) is not int or rd["fassung"] != 1:
        raise schlecht
    if not isinstance(rd["klassen_sha256"], str) or not SHA.match(rd["klassen_sha256"]):
        raise schlecht
    if rd["vorgabe"] not in vg["klassen"] or not isinstance(rd["vorgabe"], str):
        raise schlecht
    alt, altkunden = rd["altklassen"], rd["altkunden"]
    if not isinstance(alt, dict) or set(alt) != set(ALTKLASSEN) or any(v not in vg["klassen"] for v in alt.values()):
        raise schlecht
    if not isinstance(altkunden, dict) or any(not isinstance(v, str) for v in altkunden.values()):
        raise schlecht
    if not isinstance(rd["ordner"], dict):
        raise schlecht
    for p, e in rd["ordner"].items():
        if p != "" and (not pfad_form(p) or pfad_gesperrt(p)):
            raise schlecht
        if not isinstance(e, dict) or not {"klasse", "kunden", "herkunft"} <= set(e) <= {"klasse", "kunden", "herkunft", "senken"}:
            raise schlecht
        if e["herkunft"] not in HERKUENFTE or not isinstance(e["klasse"], str) or e["klasse"] not in vg["klassen"]:
            raise schlecht
        if not _text_liste_gut(e["kunden"]) or ("senken" in e and e["senken"] is not True):
            raise schlecht
    return rd


def _regel_eintrag(rd, ordner):
    if ordner == "" and "" in rd["ordner"]:
        return ""
    treffer = [p for p in rd["ordner"] if p != "" and deckt(p, ordner)]
    return max(treffer, key=len) if treffer else None


def _kunde_aus(menge):
    menge = {k for k in menge if k is not None}
    if not menge:
        return None
    return next(iter(menge)) if len(menge) == 1 else ""


# ---- Untergrenze je Art und je Ort (README 4.5; Eingabe aus den Regelebenen, 15.26) ---------------------------------
def _grenzort_gut(zugang, ort):
    """Der Ort einer Untergrenze hat die Form aus README 4.2; eine andere Schreibweise träfe nie eine Quelle."""
    if zugang == "mcp":
        return bool(SCHLUESSEL.match(ort))
    return url_form(ort) or (zugang == "git" and absolut_form(ort))


def _grenzort_kennung(zugang, ort):
    if zugang == "mcp":
        return zugang, ort
    return (zugang, ablage_ort(ort, "")) if zugang == "versionsverwaltung" else (zugang, ort_norm(ort))


def untergrenzen_lesen(vg, ug):
    """Gibt {"arten": {art: klasse}, "orte": [(zugang, ort, klasse)]} oder wirft Ungueltig. None heißt: keine Untergrenze."""
    if ug is None:
        return {"arten": {}, "orte": []}
    if not isinstance(ug, dict) or not set(ug) <= {"arten", "orte"}:
        raise Ungueltig("untergrenze-form")
    arten, orte = ug.get("arten", {}), ug.get("orte", [])
    if not isinstance(arten, dict) or not isinstance(orte, list):
        raise Ungueltig("untergrenze-form")
    for a in sorted(arten, key=lambda x: x.encode("utf-8")):
        k = arten[a]
        if a not in ARTEN:
            raise Ungueltig("untergrenze-form")
        if not isinstance(k, str) or k not in vg["klassen"]:
            raise Ungueltig("untergrenze-datenklasse-unbekannt")
    gesehen, liste = set(), []
    for e in orte:
        if not isinstance(e, dict) or set(e) != {"zugang", "ort", "datenklasse"} or e["zugang"] not in ORT_FELDER:
            raise Ungueltig("untergrenze-form")
        if not isinstance(e["ort"], str) or not isinstance(e["datenklasse"], str):
            raise Ungueltig("untergrenze-form")
        if not _grenzort_gut(e["zugang"], e["ort"]):
            raise Ungueltig("untergrenze-form")
        if e["datenklasse"] not in vg["klassen"]:
            raise Ungueltig("untergrenze-datenklasse-unbekannt")
        schluessel = _grenzort_kennung(e["zugang"], e["ort"])
        if schluessel in gesehen:
            raise Ungueltig("untergrenze-form")
        gesehen.add(schluessel)
        liste.append((e["zugang"], e["ort"], e["datenklasse"]))
    return {"arten": dict(arten), "orte": liste}


def _gefaltet(url):
    """Eine URL für den Vergleich mit einer Untergrenze: Kopf und gefalteter Pfad ohne `.git`; None für einen lokalen Pfad."""
    teile = url_teile(url)
    if teile is None:
        return None
    pfad = _falte(teile[1])
    return teile[0], (pfad[:-4] if pfad.endswith(".git") else pfad).rstrip("/")


def _ortsgrenzen(q, orte, pfad):
    """Die Datenklassen der Untergrenzen der Orte, die für ein Stück der Quelle gelten (README 4.5)."""
    zugang, ort = ARTEN[q["art"]][0], q["ort"]
    gleiche = [(o, k) for z, o, k in orte if z == zugang]
    if zugang == "versionsverwaltung":
        kopf, wurzel = ablage_ort(ort["server"], ort["wurzel"])
        stueck = _falte(_verbinden(wurzel, pfad))
        return [k for o, k in gleiche if ablage_ort(o, "")[0] == kopf and deckt(_falte(ablage_ort(o, "")[1]), stueck)]
    if zugang == "git" and ort["repo"].startswith("/"):
        genau = [k for o, k in gleiche if o.rstrip("/") == ort["repo"].rstrip("/")]
        return genau or [k for _, k in gleiche]
    if zugang == "mcp":
        return [k for o, k in gleiche if o == ort["server"]]
    ziel = _gefaltet(ort["repo"] if zugang == "git" else ort["server"])
    return [k for o, k in gleiche if _gefaltet(o) == ziel]


def _untergrenze(vg, q, ug, pfad, datenklasse, herkunft):
    """Hebt die Datenklasse auf die Untergrenze der Art oder des Ortes; gilt die höhere (README 4.5). Der Kunde bleibt."""
    stufen = _ortsgrenzen(q, ug["orte"], pfad)
    if q["art"] in ug["arten"]:
        stufen.append(ug["arten"][q["art"]])
    if not stufen:
        return datenklasse, herkunft
    hoch = max(stufen, key=lambda k: rang(vg, k))
    if rang(vg, hoch) > rang(vg, datenklasse):
        return hoch, "untergrenze"
    return datenklasse, herkunft


# ---- Zustand der Quellendatei (README 4.3, Stufen 15 und 16) -------------------------------------------------------
def _zustand_pruefen(zustand):
    """Ohne Angaben ist nichts prüfbar; eine Angabe nur dort, wo sie gesetzt ist (falls prüfbar)."""
    if zustand is None:
        return
    if (not isinstance(zustand, dict) or set(zustand) != {"ort", "ort_soll", "person", "geaendert_von"}
            or not isinstance(zustand["person"], str)
            or any(v is not None and not isinstance(v, str) for v in zustand.values())):
        raise Ungueltig("form")
    if zustand["ort"] is not None and zustand["ort_soll"] is not None and zustand["ort"] != zustand["ort_soll"]:
        raise Ungueltig("ort-fremd")
    if zustand["geaendert_von"] is not None and zustand["geaendert_von"] != zustand["person"]:
        raise Ungueltig("fremde-aenderung")


# ---- Q3, Q4, Q7, Q8: Einstufen -------------------------------------------------------------------------------------
def einstufen_rechnen(vg, quellen, regeldateien, quelle, anfrage, untergrenzen=None):
    """Gibt (einheit, herkunft, bereich, befunde, schreiben) oder wirft Ungueltig mit dem Grund."""
    ug = untergrenzen_lesen(vg, untergrenzen)
    if quelle not in quellen:
        raise Ungueltig("quelle-unbekannt")
    q = quellen[quelle]
    if not q["an"]:
        raise Ungueltig("quelle-aus")
    art = q["art"]
    bart = ARTEN[art][1]
    if not isinstance(anfrage, dict) or not set(anfrage) <= {"pfad", "bereich", "kopf"}:
        raise Ungueltig("anfrage-form")
    if "kopf" in anfrage and art != "markdown-vault":
        raise Ungueltig("anfrage-form")
    befunde = []
    kunden = {q.get("kunde")}
    bereich = None
    if bart == "pfad":
        if set(anfrage) - {"kopf"} != {"pfad"} or not pfad_form(anfrage["pfad"]):
            raise Ungueltig("anfrage-form")
        pfad = anfrage["pfad"]
        if pfad_gesperrt(pfad):
            raise Ungueltig("pfad-gesperrt")
        if "nur" in q and not any(deckt(n, pfad) for n in q["nur"]):
            raise Ungueltig("ausserhalb-auswahl")
        ordner = ordner_von(pfad)
        if "regeldatei" in q:
            if quelle not in regeldateien or regeldateien[quelle] is None:
                raise Ungueltig("regeldatei-fehlt")
            rd = regeldatei_lesen(regeldateien[quelle], vg)
            e = _regel_eintrag(rd, ordner)
            if e is None:
                klasse, herkunft = rd["vorgabe"], "regeldatei"
            else:
                klasse, herkunft, bereich = rd["ordner"][e]["klasse"], "regeldatei", e
                kunden |= set(rd["ordner"][e].get("kunden", []))
        else:
            rd = None
            treffer = [b for b in q.get("bereiche", {}) if deckt(b, ordner)]
            if treffer:
                bereich = max(treffer, key=len)
                klasse, herkunft = q["bereiche"][bereich]["datenklasse"], "bereich"
                kunden.add(q["bereiche"][bereich].get("kunde"))
            elif "datenklasse" in q:
                klasse, herkunft = q["datenklasse"], "quelle"
            else:
                klasse, herkunft = vg["stufe"], "vorgabestufe"
        if "kopf" in anfrage:
            klasse, herkunft, kunden = _kopf(vg, rd, anfrage["kopf"], klasse, herkunft, kunden, befunde)
    else:
        if bart is None:
            if set(anfrage) != set():
                raise Ungueltig("anfrage-form")
            b = None
        else:
            if set(anfrage) != {"bereich"} or not (anfrage["bereich"] is None or kennung_form(anfrage["bereich"])):
                raise Ungueltig("anfrage-form")
            b = anfrage["bereich"]
        if "nur" in q and b not in q["nur"]:
            raise Ungueltig("ausserhalb-auswahl")
        if b is not None and b in q.get("bereiche", {}):
            bereich = b
            klasse, herkunft = q["bereiche"][b]["datenklasse"], "bereich"
            kunden.add(q["bereiche"][b].get("kunde"))
        elif "datenklasse" in q:
            klasse, herkunft = q["datenklasse"], "quelle"
        else:
            klasse, herkunft = vg["stufe"], "vorgabestufe"
    klasse, herkunft = _untergrenze(vg, q, ug, anfrage.get("pfad"), klasse, herkunft)
    return {"datenklasse": klasse, "kunde": _kunde_aus(kunden)}, herkunft, bereich, befunde, q["schreiben"]


def _falte(text):
    """Faltung der Altklassen wie der Ausschlussschlüssel von `notiz-kern`: NFKC, Casefold, NFKC."""
    return unicodedata.normalize("NFKC", unicodedata.normalize("NFKC", text).casefold())


def _kopf(vg, rd, kopf, klasse, herkunft, kunden, befunde):
    if kopf is None:
        return klasse, herkunft, kunden
    if kopf == "unlesbar":
        befunde.append("kopf-unlesbar")
        return hoechste(vg), "kopf", kunden | {""} if kunden - {None} else kunden
    if not isinstance(kopf, dict):
        raise Ungueltig("anfrage-form")
    alt = {_falte(k): v for k, v in (rd or {}).get("altklassen", {}).items()}
    altkunden = (rd or {}).get("altkunden", {})
    if "datenklasse" in kopf:
        w = kopf["datenklasse"]
        w = w.strip() if isinstance(w, str) else None
        if w is not None and _falte(w) in alt:
            k = alt[_falte(w)]
        elif w is not None and w in vg["klassen"]:
            k = w
        else:
            k = hoechste(vg)
            befunde.append("kopf-unbekannt")
        if rang(vg, k) > rang(vg, klasse):
            klasse, herkunft = k, "kopf"
        elif rang(vg, k) < rang(vg, klasse):
            befunde.append("kopf-niedriger")
    if "kunde" in kopf:
        w = kopf["kunde"]
        teile = [t.strip() for t in w.split(",")] if isinstance(w, str) else None
        if teile is None:
            kunden = kunden | {""}
        elif teile != ["-"]:
            kunden = kunden | {altkunden.get(t, t) for t in teile if t}
    return klasse, herkunft, kunden


def einstufen(vg, qd, regeldateien, quelle, anfrage, untergrenzen=None):
    quellen = anmeldung_pruefen(qd, vg)
    try:
        einheit, herkunft, bereich, befunde, schreiben = einstufen_rechnen(vg, quellen, regeldateien, quelle, anfrage,
                                                                           untergrenzen)
    except Ungueltig as x:
        return {"ok": False, "grund": x.grund}
    return {"ok": True, "einheit": einheit, "herkunft": herkunft, "bereich": bereich, "befunde": sorted(befunde),
            "schreiben": schreiben}


# ---- Q9: aufbereitetes Dokument ------------------------------------------------------------------------------------
ZAHL = re.compile(r"^-?(?:0|[1-9][0-9]*)\Z")
BRUCH = re.compile(r"^-?(?:0|[1-9][0-9]*)\.[0-9]+\Z")
ZEILE = re.compile(r"^([A-Za-z_][A-Za-z0-9_]*):(?: (.*))?\Z")


def _skalar(roh):
    roh = roh.strip()
    if roh in ("", "null", "~"):
        return None
    if roh in ("true", "false"):
        return roh == "true"
    if ZAHL.match(roh):
        zahl = int(roh)
        if not -(2 ** 63) <= zahl < 2 ** 63:
            raise Ungueltig("nicht-flach")
        return zahl
    if BRUCH.match(roh):
        return float(roh)
    if roh.startswith('"'):
        if len(roh) < 2 or not roh.endswith('"'):
            raise Ungueltig("nicht-flach")
        try:
            return json.loads(roh)
        except ValueError:
            raise Ungueltig("nicht-flach") from None
    if roh.startswith("'"):
        if len(roh) < 2 or not roh.endswith("'"):
            raise Ungueltig("nicht-flach")
        return roh[1:-1].replace("''", "'")
    if roh[0] in "[{|>&*!-" or ": " in roh:
        raise Ungueltig("nicht-flach")
    return roh


def kopf_lesen(text):
    """Front Matter -> (felder, inhalt). Wirft Ungueltig mit kein-kopf, nicht-flach oder doppelt."""
    if text.startswith("\ufeff"):
        text = text[1:]
    zeilen = text.split("\n")
    if not zeilen or zeilen[0].rstrip("\r") != "---":
        raise Ungueltig("kein-kopf")
    felder = {}
    for i in range(1, len(zeilen)):
        z = zeilen[i].rstrip("\r")
        if z == "---":
            inhalt = "\n".join(zeilen[i + 1:]).lstrip("\r\n")
            return felder, inhalt
        if z.strip() == "" or z.startswith("#"):
            continue
        m = ZEILE.match(z)
        if not m:
            raise Ungueltig("nicht-flach")
        if m.group(1) in felder:
            raise Ungueltig("doppelt")
        felder[m.group(1)] = _skalar(m.group(2) or "")
    raise Ungueltig("kein-kopf")


def dokument(vg, qd, text):
    quellen = anmeldung_pruefen(qd, vg)
    try:
        felder, inhalt = kopf_lesen(text)
        if any(k in felder for k in KOPF_VERBOTEN):
            raise Ungueltig("datenklasse-im-dokument")
        if any(felder.get(k) is None for k in KOPF_PFLICHT):
            raise Ungueltig("pflicht-fehlt")
        for k in set(KOPF_TEXT) | set(KOPF_ZEIT):
            if felder.get(k) is not None and not isinstance(felder[k], str):
                raise Ungueltig("typ")
        if felder.get("source_revision_number") is not None and type(felder["source_revision_number"]) is not int:
            raise Ungueltig("typ")
        if felder.get("is_generated") is not None and not isinstance(felder["is_generated"], bool):
            raise Ungueltig("typ")
        c = felder.get("conversion_confidence")
        if c is not None and (isinstance(c, bool) or not isinstance(c, (int, float)) or not 0 <= c <= 1):
            raise Ungueltig("typ")
        if any(felder.get(k) is not None and not ZEIT.match(felder[k]) for k in KOPF_ZEIT):
            raise Ungueltig("datum-form")
        if felder["source_key"] not in quellen:
            raise Ungueltig("quelle-unbekannt")
        if felder["source_system"] != quellen[felder["source_key"]]["art"]:
            raise Ungueltig("quelle-abweichend")
    except Ungueltig as x:
        return {"ok": False, "grund": x.grund}
    return {"ok": True, "kopf": felder, "roh_sha256": sha256(text.encode("utf-8")),
            "inhalt_sha256": sha256(inhalt.encode("utf-8"))}


# ---- Q10: Bewertung ------------------------------------------------------------------------------------------------
def bewertung_name(dokument_name):
    return dokument_name[:-3] + ".bewertung.json"


def bewertung(dokument_name, dateien):
    if not dokument_name.endswith(".md") or dokument_name not in dateien:
        raise Ungueltig("anfrage-form")
    name = bewertung_name(dokument_name)
    if name not in dateien:
        return {"status": "fehlt", "grund": "fehlt"}
    try:
        b = streng(dateien[name])
    except Unlesbar:
        return {"status": "ungueltig", "grund": "unlesbar"}
    if not isinstance(b, dict):
        return {"status": "ungueltig", "grund": "unlesbar"}
    if b.get("schema") != BEWERTUNG_KENNUNG or not isinstance(b.get("schema"), str):
        return {"status": "ungueltig", "grund": "kennung-unbekannt"}
    dok = b.get("dokument")
    roh = dok.get("roh_sha256") if isinstance(dok, dict) else None
    if roh != sha256(dateien[dokument_name].encode("utf-8")):
        return {"status": "nicht-passend", "grund": "bindung"}
    try:
        _qualitaet_pruefen(b.get("dokumentbewertung"), {"klasse", "befunde", "aktion"}, _generiert_kennzeichen(dateien[dokument_name]))
        einheiten = b.get("einheiten", [])
        if not isinstance(einheiten, list):
            raise Ungueltig("form")
        bereiche = []
        for e in einheiten:
            if not isinstance(e, dict) or not isinstance(e.get("bereich"), str) or not kennung_form(e["bereich"]):
                raise Ungueltig("bereich-form")
            if e["bereich"] in bereiche:
                raise Ungueltig("doppelt")
            bereiche.append(e["bereich"])
            _qualitaet_pruefen(e, {"bereich", "klasse", "befunde", "aktion"}, None)
    except Ungueltig as x:
        return {"status": "ungueltig", "grund": x.grund}
    return {"status": b["dokumentbewertung"]["klasse"], "grund": None}


def hauptklasse(befunde):
    """Die Hauptklasse ist die Qualitaetsklasse der Befunde, die in der Prioritätsreihenfolge zuerst steht (README 7.2)."""
    return min(befunde, key=BEWERTUNG_KLASSEN.index)


def _generiert_kennzeichen(text):
    """Front Matter `is_generated` ist wahr (nur dieser Wert zählt; leer, null, ~ oder fehlend heißt nein)."""
    try:
        felder, _ = kopf_lesen(text)
    except Ungueltig:
        return False
    return felder.get("is_generated") is True


def _qualitaet_pruefen(e, schluessel, kennzeichen):
    """Prüft einen Eintrag der Qualitaet. kennzeichen: True/False an der Dokumentbewertung, None an einer Einheit.

    Wirft Ungueltig mit dem Grund (README 7.2). Die Reihenfolge der Prüfung ist fest.
    """
    if not isinstance(e, dict) or set(e) != schluessel:
        raise Ungueltig("form")
    befunde = e["befunde"]
    if (not isinstance(befunde, list) or not befunde or any(not isinstance(k, str) for k in befunde)
            or len(set(befunde)) != len(befunde)):
        raise Ungueltig("befunde-form")
    if any(k not in BEWERTUNG_KLASSEN for k in befunde) or e["klasse"] not in BEWERTUNG_KLASSEN:
        raise Ungueltig("qualitaetsklasse-unbekannt")
    if e["klasse"] != hauptklasse(befunde):
        raise Ungueltig("hauptklasse-falsch")
    if e["aktion"] not in BEWERTUNG_AKTIONEN:
        raise Ungueltig("aktion-unbekannt")
    if kennzeichen == "frei":
        return
    if "generiert" in befunde:
        if kennzeichen is None:
            raise Ungueltig("generiert-nur-dokument")
        if not kennzeichen:
            raise Ungueltig("generiert-ohne-kennzeichen")
    elif kennzeichen:
        raise Ungueltig("generiert-ohne-befund")


# ---- Q11: Treffer --------------------------------------------------------------------------------------------------
def _fundstelle_gut(art, f):
    pflicht, wahl = FUNDSTELLE[art]
    if not isinstance(f, dict) or not pflicht <= set(f) or not set(f) <= pflicht | wahl:
        return False
    for k, v in f.items():
        if k == "zeilen":
            if (not isinstance(v, list) or len(v) != 2 or any(type(x) is not int or not -(2 ** 63) <= x < 2 ** 63 for x in v) or not 1 <= v[0] <= v[1]):
                return False
        elif not isinstance(v, str) or v == "" or STEUER.search(v):
            return False
    if "pfad" in f and not pfad_form(f["pfad"]):
        return False
    if "commit" in f and not COMMIT.match(f["commit"]):
        return False
    if "url" in f and not adresse_form(f["url"]):
        return False
    if "stand" in f and not ZEIT.match(f["stand"]):
        return False
    return True


def _qualitaet_treffer(q):
    """Die Qualitaet eines Treffers: null oder {"klasse", "befunde"} mit Hauptklasse (README 7.3). Keine Datenklasse."""
    if q is None:
        return None
    if not isinstance(q, dict) or set(q) != {"klasse", "befunde"}:
        raise Ungueltig("qualitaet-form")
    _qualitaet_pruefen({**q, "aktion": "keine"}, {"klasse", "befunde", "aktion"}, "frei")
    return {"klasse": q["klasse"], "befunde": list(q["befunde"])}


def treffer(vg, qd, regeldateien, t, untergrenzen=None):
    quellen = anmeldung_pruefen(qd, vg)
    try:
        if not isinstance(t, dict) or set(t) != TREFFER_FELDER:
            raise Ungueltig("form")
        if not isinstance(t["quelle"], str) or not isinstance(t["art"], str) or not isinstance(t["text"], str):
            raise Ungueltig("form")
        for k in ("bereich", "kunde", "datenklasse"):
            if t[k] is not None and not isinstance(t[k], str):
                raise Ungueltig("form")
        qualitaet = _qualitaet_treffer(t["qualitaet"])
        if t["quelle"] not in quellen:
            raise Ungueltig("quelle-unbekannt")
        q = quellen[t["quelle"]]
        if t["art"] != q["art"]:
            raise Ungueltig("art-abweichend")
        f = t["fundstelle"]
        if not _fundstelle_gut(q["art"], f):
            raise Ungueltig("fundstelle-form")
        if q["art"] == "vektorindex" and t["bereich"] != f["sammlung"]:
            raise Ungueltig("fundstelle-form")
        if ARTEN[q["art"]][0] == "git" and ort_norm(f["repo"]) != ort_norm(q["ort"]["repo"]):
            raise Ungueltig("fundstelle-fremd")
        bart = ARTEN[q["art"]][1]
        anfrage = {"pfad": f["pfad"]} if bart == "pfad" else ({"bereich": t["bereich"]} if bart else {})
        einheit, _, bereich, _, _ = einstufen_rechnen(vg, quellen, regeldateien, t["quelle"], anfrage, untergrenzen)
        # Der Torentscheid nimmt allein die Datenklasse; die Qualitaet geht nie in diesen Vergleich ein (README 7.5).
        if t["datenklasse"] not in vg["klassen"]:
            raise Ungueltig("datenklasse-unbekannt")
        if rang(vg, t["datenklasse"]) < rang(vg, einheit["datenklasse"]):
            raise Ungueltig("datenklasse-zu-niedrig")
        if einheit["kunde"] is not None and t["kunde"] != einheit["kunde"]:
            raise Ungueltig("kunde-abweichend")
    except Ungueltig as x:
        return {"ok": False, "grund": x.grund}
    return {"ok": True,
            "einheit": {"datenklasse": t["datenklasse"],
                        "kunde": t["kunde"] if einheit["kunde"] is None else einheit["kunde"]},
            "herkunft": {"quelle": t["quelle"], "art": q["art"], "bereich": bereich if bart == "pfad" else t["bereich"],
                         "fundstelle": f},
            "qualitaet": qualitaet}


# ---- Q12: der Kopf einer Notiz (README 8.1) -------------------------------------------------------------------------
KOPFZEILE = re.compile(r"([A-Za-z0-9_-]+):(.*)\Z", re.DOTALL)
KOPFBLOCK = re.compile(r"---[ \t]*\n(.*?)\n---[ \t]*(?:\n|\Z)", re.DOTALL)


def _kopfzeilen(block):
    return [z for z in block.splitlines() if z.strip() != "" and not z.strip().startswith("#")]


def _verfehlt(zeile):
    """Die Zeile meint `datenklasse` oder `kunde`, der Leser nimmt sie aber nicht als dieses Feld (README 8.1)."""
    name, trenner, _ = zeile.partition(":")
    gemeint = name.strip().strip("\"'").rstrip().lower()
    return trenner != "" and gemeint in ("datenklasse", "kunde") and name != gemeint


def notiz_kopf(text):
    """Der Kopf einer Notiz aus ihrem Text: None ohne Kopf, "unlesbar" oder die Felder `datenklasse` und `kunde` (Fälle nutzen nur
    einfache Texte und Listen in eckigen Klammern; die volle Form der Werte ist die von `notiz-kern`)."""
    rest = text.replace("\r\n", "\n").replace("\r", "\n").lstrip("\ufeff")
    felder, gefunden = {}, []
    while True:
        m = KOPFBLOCK.match(rest.lstrip("\n"))
        zeilen = _kopfzeilen(m.group(1)) if m else []
        if not zeilen or not KOPFZEILE.match(zeilen[0]):
            break
        if any(_verfehlt(z) for z in m.group(1).splitlines()):
            return "unlesbar"
        gefunden += [z.partition(":")[0] for z in m.group(1).splitlines() if ":" in z]
        for z in zeilen:
            k = KOPFZEILE.match(z)
            if k and k.group(1) in ("datenklasse", "kunde"):
                wert = re.split(r"\s{2,}#", k.group(2))[0].strip()
                liste = wert == "" or (wert.startswith("[") and wert.endswith("]"))
                felder[k.group(1)] = None if liste else wert.strip("\"'").strip()
        rest = rest.lstrip("\n")[m.end():]
    if re.match(r"[\s\ufeff]*---", rest) or max(gefunden.count("datenklasse"), gefunden.count("kunde")) > 1:
        return "unlesbar"
    return felder if gefunden else None


# ---- Q12: erster Adapter, Markdown-Vault in Git --------------------------------------------------------------------
def vault(vg, qd, regeldateien, quelle, stand, untergrenzen=None):
    quellen = anmeldung_pruefen(qd, vg)
    if quelle not in quellen:
        return {"ok": False, "grund": "quelle-unbekannt"}
    q = quellen[quelle]
    if q["art"] != "markdown-vault":
        return {"ok": False, "grund": "nicht-vault"}
    if not q["an"]:
        return {"ok": False, "grund": "quelle-aus"}
    if not isinstance(stand.get("commit"), str) or not COMMIT.match(stand["commit"]):
        return {"ok": False, "grund": "commit-form"}
    if "regeldatei" in q:
        if regeldateien.get(quelle) is None:
            return {"ok": False, "grund": "regeldatei-fehlt"}
        try:
            regeldatei_lesen(regeldateien[quelle], vg)
        except Ungueltig as x:
            return {"ok": False, "grund": x.grund}
    dokumente, ausgelassen = [], {}
    for d in sorted(stand["dateien"], key=lambda d: d["rel"].encode("utf-8")):
        rel = d["rel"]
        grund = None
        if not pfad_form(rel) or pfad_gesperrt(rel):
            grund = "gesperrt"
        elif d.get("link") is True:
            grund = "link"
        elif d.get("committet") is False:
            grund = "nicht-committet"
        elif not rel.endswith(".md"):
            grund = "kein-markdown"
        elif "nur" in q and not any(deckt(n, rel) for n in q["nur"]):
            grund = "ausserhalb-auswahl"
        if grund:
            ausgelassen[grund] = ausgelassen.get(grund, 0) + 1
            continue
        anfrage = {"pfad": rel}
        if "kopf" in d:
            anfrage["kopf"] = d["kopf"]
        if "text" in d:
            anfrage["kopf"] = notiz_kopf(d["text"])
        einheit, herkunft, bereich, befunde, _ = einstufen_rechnen(vg, quellen, regeldateien, quelle, anfrage,
                                                                   untergrenzen)
        dokumente.append({"herkunft": {"quelle": quelle, "repo": ort_norm(q["ort"]["repo"]), "pfad": rel,
                                       "commit": stand["commit"]},
                          "einheit": einheit, "datenklasse_herkunft": herkunft, "bereich": bereich,
                          "befunde": sorted(befunde)})
    return {"ok": True, "dokumente": dokumente, "ausgelassen": dict(sorted(ausgelassen.items()))}


# ---- Q18: gleicher Inhalt in zwei Quellen (README 7.6) ---------------------------------------------------------------
def abgleich(vg, qd, regeldateien, stuecke, untergrenzen=None):
    """Meldet gleichen `inhalt_sha256` in zwei Quellen als `duplikat`; Datenklasse und Kunde bleiben, wie sie sind."""
    quellen = anmeldung_pruefen(qd, vg)
    if not isinstance(stuecke, list):
        return {"ok": False, "grund": "stueck-form"}
    einheiten = []
    for st in stuecke:
        if (not isinstance(st, dict) or set(st) != {"quelle", "anfrage", "inhalt_sha256"} or not isinstance(st["quelle"], str)
                or not isinstance(st["inhalt_sha256"], str) or not SHA.match(st["inhalt_sha256"])):
            return {"ok": False, "grund": "stueck-form"}
        try:
            einheit = einstufen_rechnen(vg, quellen, regeldateien, st["quelle"], st["anfrage"], untergrenzen)[0]
        except Ungueltig as x:
            return {"ok": False, "grund": x.grund}
        einheiten.append(einheit)
    gruppen = {}
    for i, st in enumerate(stuecke):
        gruppen.setdefault(st["inhalt_sha256"], []).append(i)
    duplikate, hinweise = set(), []
    for h in sorted(gruppen):
        idx = gruppen[h]
        zugehoerig = sorted({stuecke[i]["quelle"] for i in idx}, key=lambda x: x.encode("utf-8"))
        if len(zugehoerig) < 2:
            continue
        duplikate |= {i for i in idx if stuecke[i]["quelle"] != zugehoerig[0]}
        alle = sorted(idx, key=lambda i: (stuecke[i]["quelle"].encode("utf-8"), i))
        hinweise.append({"hinweis": "duplikat", "inhalt_sha256": h,
                         "stuecke": [{"stueck": i, "quelle": stuecke[i]["quelle"], "datenklasse": einheiten[i]["datenklasse"]} for i in alle]})
    return {"ok": True,
            "stuecke": [{"stueck": i, "quelle": st["quelle"], "einheit": einheiten[i],
                         "qualitaet": {"klasse": "duplikat", "befunde": ["duplikat"]} if i in duplikate else None,
                         "aktion": "abwerten" if i in duplikate else None} for i, st in enumerate(stuecke)],
            "hinweise": hinweise}


# ---- Q23: Grenze je Datei und der Adapter git-repo (README 4.7 und 8.2) -----------------------------------------------
DATEI_MAX_VORGABE = 1048576
DATEI_MAX_UNTEN = 1024
DATEI_MAX_OBEN = 16 * 1048576
TEXT_ENDUNGEN_DOKU = ("md", "txt", "rst", "adoc", "org", "json", "yaml", "yml", "toml", "csv")
TEXT_ENDUNGEN_QUELLTEXT = ("rs", "py", "js", "mjs", "cjs", "ts", "tsx", "jsx", "java", "kt", "kts", "scala", "go", "c", "h",
                           "cc", "cpp", "cxx", "hpp", "cs", "swift", "dart", "rb", "php", "pl", "pm", "lua", "r", "sh", "bash",
                           "zsh", "ps1", "sql", "html", "htm", "css", "scss", "xml", "vue", "svelte", "gradle", "ini", "cfg",
                           "tex")
TEXT_NAMEN = ("readme", "license", "copying", "changelog", "notice", "authors", "makefile", "dockerfile")
NUL_FENSTER = 8192


def grenzen_lesen(g):
    """Gibt {"arten": {art: n}, "orte": {(zugang, ort): n}} oder wirft Ungueltig. None heißt: keine Angabe, es gilt die Vorgabe."""
    if g is None:
        return {"arten": {}, "orte": {}}

    def zahl(x):
        if type(x) is not int or not -(2 ** 63) <= x < 2 ** 63:
            raise Ungueltig("grenzen-form")
        if not DATEI_MAX_UNTEN <= x <= DATEI_MAX_OBEN:
            raise Ungueltig("grenzen-wert")
        return x
    if not isinstance(g, dict) or not set(g) <= {"arten", "orte"}:
        raise Ungueltig("grenzen-form")
    arten, orte = g.get("arten", {}), g.get("orte", [])
    if not isinstance(arten, dict) or not isinstance(orte, list):
        raise Ungueltig("grenzen-form")
    for a in sorted(arten, key=lambda x: x.encode("utf-8")):
        if a not in ARTEN or not isinstance(arten[a], dict) or set(arten[a]) != {"datei_max"}:
            raise Ungueltig("grenzen-form")
        zahl(arten[a]["datei_max"])
    ort_map = {}
    for e in orte:
        if not isinstance(e, dict) or set(e) != {"zugang", "ort", "datei_max"} or e["zugang"] not in ORT_FELDER or not isinstance(e["ort"], str):
            raise Ungueltig("grenzen-form")
        n = zahl(e["datei_max"])
        schluessel = (e["zugang"], e["ort"] if e["zugang"] == "mcp" else ort_norm(e["ort"]))
        if schluessel in ort_map:
            raise Ungueltig("grenzen-form")
        ort_map[schluessel] = n
    return {"arten": {a: arten[a]["datei_max"] for a in arten}, "orte": ort_map}


def datei_max(q, gr):
    """Die wirksame Grenze je Datei einer Quelle: der Ort vor der Art vor der Vorgabe (README 4.7)."""
    zugang = ARTEN[q["art"]][0]
    schluessel = (zugang, ort_norm(q["ort"]["server"])) if zugang == "versionsverwaltung" else _abdeckung(q)[0]
    if schluessel in gr["orte"]:
        return gr["orte"][schluessel]
    return gr["arten"].get(q["art"], DATEI_MAX_VORGABE)


def grenze(vg, qd, quelle, grenzen=None):
    quellen = anmeldung_pruefen(qd, vg)
    if quelle not in quellen:
        return {"ok": False, "grund": "quelle-unbekannt"}
    try:
        gr = grenzen_lesen(grenzen)
    except Ungueltig as x:
        return {"ok": False, "grund": x.grund}
    return {"ok": True, "datei_max": datei_max(quellen[quelle], gr)}


def _ascii_klein(text):
    return "".join(c.lower() if c.isascii() else c for c in text)


def text_art(rel):
    """Ob der Name der Datei eine Textart nach README 8.2 ist: Endung aus den Listen oder ein Name ohne Endung aus der Liste."""
    name = _ascii_klein(rel.rsplit("/", 1)[-1])
    if "." in name:
        return name.rsplit(".", 1)[1] in TEXT_ENDUNGEN_DOKU + TEXT_ENDUNGEN_QUELLTEXT
    return name in TEXT_NAMEN


def gitrepo(vg, qd, quelle, stand, untergrenzen=None, grenzen=None):
    """Der Adapter git-repo (README 8.2): welche Dateien eines Commits gelesen werden, mit Herkunft und Einheit."""
    quellen = anmeldung_pruefen(qd, vg)
    if quelle not in quellen:
        return {"ok": False, "grund": "quelle-unbekannt"}
    q = quellen[quelle]
    if q["art"] != "git-repo":
        return {"ok": False, "grund": "nicht-git-repo"}
    if not q["an"]:
        return {"ok": False, "grund": "quelle-aus"}
    if not isinstance(stand.get("commit"), str) or not COMMIT.match(stand["commit"]):
        return {"ok": False, "grund": "commit-form"}
    try:
        untergrenzen_lesen(vg, untergrenzen)
        grenze_je_datei = datei_max(q, grenzen_lesen(grenzen))
    except Ungueltig as x:
        return {"ok": False, "grund": x.grund}
    if any("kopf" in d for d in stand["dateien"]):
        return {"ok": False, "grund": "anfrage-form"}
    dokumente, ausgelassen = [], {}
    for d in sorted(stand["dateien"], key=lambda d: d["rel"].encode("utf-8")):
        rel = d["rel"]
        grund = None
        if not pfad_form(rel) or pfad_gesperrt(rel):
            grund = "gesperrt"
        elif d.get("link") is True:
            grund = "link"
        elif d.get("committet") is False:
            grund = "nicht-committet"
        elif not text_art(rel):
            grund = "kein-text"
        elif "nur" in q and not any(deckt(n, rel) for n in q["nur"]):
            grund = "ausserhalb-auswahl"
        elif d["groesse"] > grenze_je_datei:
            grund = "zu-gross"
        elif d.get("nul") is not None and d["nul"] < NUL_FENSTER:
            grund = "binaer"
        if grund:
            ausgelassen[grund] = ausgelassen.get(grund, 0) + 1
            continue
        einheit, herkunft, bereich, befunde, _ = einstufen_rechnen(vg, quellen, {}, quelle, {"pfad": rel}, untergrenzen)
        h = {"quelle": quelle, "repo": ort_norm(q["ort"]["repo"]), "pfad": rel, "commit": stand["commit"]}
        if d.get("zeilen") is not None:
            h["zeilen"] = [1, d["zeilen"]]
        dokumente.append({"herkunft": h, "einheit": einheit, "datenklasse_herkunft": herkunft, "bereich": bereich,
                          "befunde": sorted(befunde)})
    return {"ok": True, "dokumente": dokumente, "ausgelassen": dict(sorted(ausgelassen.items()))}


# ---- Q22: Klon-Pflege einer git-Quelle mit URL (README 8.3) -----------------------------------------------------------
def klon_pflege(vg, qd, quelle, klon, halter):
    """Was der Dienst für eine git-Quelle tut. `halter` ordnet jeder Quelle die Kennung ihres Schlüssels zu (nie den Schlüssel selbst)."""
    quellen = anmeldung_pruefen(qd, vg)
    if quelle not in quellen:
        return {"ok": False, "grund": "quelle-unbekannt"}
    q = quellen[quelle]
    if not q["an"]:
        return {"ok": False, "grund": "quelle-aus"}
    if ARTEN[q["art"]][0] != "git":
        return {"ok": False, "grund": "nicht-git"}
    if q["ort"]["repo"].startswith("/"):
        return {"ok": True, "aktion": "keine", "grund": "lokal"}
    kennung = halter.get(quelle)
    if kennung is None:
        return {"ok": False, "grund": "kein-schluessel"}
    if any(k == kennung for s, k in halter.items() if s != quelle):
        return {"ok": False, "grund": "schluessel-geteilt"}
    return {"ok": True, "aktion": "aktualisieren" if klon["vorhanden"] else "klonen", "grund": None, "modus": "lesend",
            "zweig": q["ort"]["zweig"], "schluessel_bei": "halter"}


# ---- Q24: Bereich einer Einheit einer Bewertung: der Überschriftenpfad (README 7.2) ------------------------------------
PFAD_TRENNER = " > "


def _leerraum_oder_steuer(c):
    return c.isspace() or unicodedata.category(c) == "Cc"


def _ohne_einrueckung(z):
    """Höchstens drei Leerzeichen Einrückung weg (das längste Präfix zuerst)."""
    for p in ("   ", "  ", " "):
        if z.startswith(p):
            return z[len(p):]
    return z


def _ueberschrift(zeile):
    """Stufe und bereinigter Text einer Überschrift mit `#` (ATX); sonst None. Setext-Überschriften zählen nicht."""
    z = _ohne_einrueckung(zeile.rstrip("\n\r"))
    stufe = len(z) - len(z.lstrip("#"))
    rest = z[stufe:]
    if not 1 <= stufe <= 6 or not (rest == "" or rest[0] in " \t"):
        return None
    rest = rest.strip(" \t")
    ohne = rest.rstrip("#")
    text = ohne if (ohne == "" or ohne[-1] in " \t") else rest
    worte, wort = [], ""
    for c in text:
        if _leerraum_oder_steuer(c):
            if wort:
                worte.append(wort)
            wort = ""
        else:
            wort += c
    if wort:
        worte.append(wort)
    return stufe, " ".join(worte)


def _zaun(zeile):
    """Zeichen, Länge und Rest einer Zeile, die einen Codezaun beginnt oder beendet (mindestens drei ` oder ~); sonst None."""
    z = _ohne_einrueckung(zeile.rstrip("\n\r"))
    if not z or z[0] not in "`~":
        return None
    laenge = len(z) - len(z.lstrip(z[0]))
    return (z[0], laenge, z[laenge:]) if laenge >= 3 else None


def _abschnitte(text):
    """Je Überschrift außerhalb von Codeblöcken (Zeichenversatz ihrer Zeile, Pfad); der erste Eintrag ist (0, None)."""
    zeilen = [z + "\n" for z in text.split("\n")]
    if not text.endswith("\n"):
        zeilen[-1] = zeilen[-1][:-1]
    elif zeilen:
        zeilen.pop()
    aus, stapel, offen, versatz = [(0, None)], [], None, 0
    for zeile in zeilen:
        anfang = versatz
        versatz += len(zeile)
        z = _zaun(zeile)
        if offen is not None:
            if z is not None and z[0] == offen[0] and z[1] >= offen[1] and z[2].strip() == "":
                offen = None
            continue
        if z is not None and (z[0] == "~" or "`" not in z[2]):
            offen = (z[0], z[1])
            continue
        h = _ueberschrift(zeile)
        if h is None:
            continue
        stapel = [(s, t) for s, t in stapel if s < h[0]]
        if h[1]:
            stapel.append(h)
        pfad = PFAD_TRENNER.join(t for _, t in stapel)
        aus.append((anfang, pfad if pfad and kennung_form(pfad) else None))
    return aus


def ueberschriftenpfad(text, versatz):
    """Der Bereich einer Einheit: der Überschriftenpfad des Abschnitts, in dem sie beginnt (README 7.2).

    `versatz` ist ein Zeichenversatz in `text`, dem Text nach dem Front Matter. Vor der ersten Überschrift, hinter dem Text und
    in einem Abschnitt, dessen Pfad nicht die Kennungsform hat, gibt es keinen Bereich (None); ein Pfad wird nie gekürzt.
    """
    if type(versatz) is not int or not 0 <= versatz < len(text):
        return None
    pfad = None
    for anfang, p in _abschnitte(text):
        if anfang > versatz:
            break
        pfad = p
    return pfad


def ueberschrift(text, versatz):
    return {"bereich": ueberschriftenpfad(text, versatz)}
