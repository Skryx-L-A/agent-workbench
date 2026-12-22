#!/usr/bin/env python3
"""Prüft die sichtbaren Fälle des Vertrags Regelebenen gegen Paarung, Codes und Schema.

Aufruf: <python mit jsonschema> -I rust/spec/regelebenen/pruefen.py
Ohne jsonschema endet es mit Exit 2 und einer Zeile auf stderr. Wer bewusst ohne Schema prüfen will, ruft es mit
--ohne-schema auf: dann prüft es nur Paarung, strenges JSON-Lesen, Codes und Zeilenform, meldet das Schema in der Ausgabe
als nicht geprüft und endet mit Exit 0 nur bei 0 Fehlern.
Exit 0, wenn jeder prüfbare Punkt stimmt. Querverweise, Lockerung und Befugnis sind erst mit dem Bau prüfbar.
"""
import hashlib
import json
import re
import sys
from pathlib import Path

HIER = Path(__file__).resolve().parent
SCHEMA = HIER / "regelebenen.schema.json"
SCHEMA_V2 = HIER.parent / "einstellungen" / "einstellungen.schema.json"
# Codes, die das Schema allein erkennt (Stufen 3 bis 11); einst.* prüft das Schema von Vertrag 2.
SCHEMA_CODES = {"ebenen.schluessel_unbekannt", "ebenen.schluessel_fehlt", "ebenen.typ_falsch",
                "ebenen.fassung_unbekannt", "ebenen.anzahl", "ebenen.kennung_form", "ebenen.wert_ungueltig"}
CODES = SCHEMA_CODES | {"ebenen.zu_gross", "ebenen.json_ungueltig", "ebenen.ebene_falsch", "ebenen.kennung_doppelt",
                        "ebenen.route_unbekannt", "ebenen.nutzer_mehrfach", "ebenen.nicht_befugt",
                        "ebenen.gruppe_unbekannt", "ebenen.kunde_unbekannt", "ebenen.klasse_unbekannt",
                        "ebenen.lockerung", "ebenen.keine_route", "ebenen.name_doppelt"}
HINWEISE = {"ebenen.lockerung_ignoriert", "ebenen.route_unbekannt_ignoriert", "ebenen.kunde_unbekannt_ignoriert",
            "ebenen.klasse_unbekannt_gesperrt"}
ZEILE = {"aktionsname", "alt", "antrag", "code", "ebene", "ergebnis", "handelnd", "neu", "pflicht", "ziel", "zweiter"}  # Vertrag 5, Abschnitt 6.6
HEX64 = re.compile(r"^[0-9a-f]{64}$")
FALL_FELDER = {"name", "anforderungen", "beschreibung", "stand", "schritte"}


def streng(text):
    def paare(liste):
        obj = {}
        for k, v in liste:
            if k in obj:
                raise ValueError(f"doppelter Schlüssel {k}")
            obj[k] = v
        return obj
    return json.loads(text, object_pairs_hook=paare)


def gueltiger_code(c):
    return c in CODES or (isinstance(c, str) and c.startswith("einst."))


# Fassung 2 (Nachtrag 26.11.2026, README Abschnitt 15): setzen() und sicht() in faelle-setzen/ und erwartet-setzen/.
CODES_SETZEN = {"ebenen.einstellung_unbekannt", "ebenen.bereich_falsch", "ebenen.ebene_unbekannt", "ebenen.gruppe_unbekannt",
                "ebenen.ebene_gesperrt", "ebenen.nicht_befugt", "ebenen.wert_ungueltig", "ebenen.lockerung",
                "ebenen.ausser_grenze"}
SICHT = {"wert", "herkunft", "aenderbar", "grund"}
HERKUNFT = re.compile(r"^(firma|nutzer|gruppe [a-z0-9][a-z0-9._-]{0,63})$")
STAND_LAUF = {"klassen", "admins", "gruppen", "werte"}
STAND_LAUF_OPTIONAL = {"gruppennamen"}  # Abschnitt 15.3: Anzeigenamen der Gruppen, nur wenn die Firmendatei welche nennt
PSEUDONYM = re.compile(r"^ps_[0-9a-f]{32}$")


def nur_pseudonyme(liste):
    """S10 für leseklassen: bei ebene nutzer steht nur ein Pseudonym, nie ein Konto (Abschnitt 15.11)."""
    return isinstance(liste, list) and all(not (isinstance(x, dict) and x.get("ebene") == "nutzer")
                                           or (isinstance(x.get("wer"), str) and PSEUDONYM.match(x["wer"])) for x in liste)


def frist_gueltig(w):
    return isinstance(w, int) and not isinstance(w, bool) and 1 <= w <= 86400000


def fristen_pruefen(wo, a, e):
    """Schritt fristen (Abschnitt 15.1.2): je Server in derselben Reihenfolge Wert und Herkunft. Die Herkunft firmendatei trägt
    genau den Wert des Servers; die Herkunft katalog steht nur, wo der Server keinen Wert hat oder einen größeren."""
    f = []
    if set(a) != {"wer", "schluessel", "server"} or not PSEUDONYM.match(str(a["wer"])) \
            or a["schluessel"] not in ("aufsicht.freigabefrist_ms", "aufsicht.einloesefrist_ms") \
            or not isinstance(a["server"], list) \
            or any(set(x) != {"server", "wert"} or not isinstance(x["server"], str)
                   or (x["wert"] is not None and not frist_gueltig(x["wert"])) for x in a["server"]):
        return [f"{wo}: fristen hat nicht genau wer, schluessel und server mit server und wert"]
    liste = e.get("fristen") if set(e) == {"fristen"} else None
    if not isinstance(liste, list) or len(liste) != len(a["server"]):
        return [f"{wo}: Ergebnis von fristen hat nicht je Server einen Eintrag"]
    for x, r in zip(a["server"], liste):
        if set(r) != {"server", "wert", "herkunft"} or r["server"] != x["server"] or not frist_gueltig(r["wert"]) \
                or r["herkunft"] not in ("firmendatei", "katalog") \
                or (r["herkunft"] == "firmendatei" and r["wert"] != x["wert"]) \
                or (r["herkunft"] == "katalog" and x["wert"] is not None and x["wert"] <= r["wert"]):
            f.append(f"{wo}: wirksame Frist von {x['server']} widerspricht Abschnitt 15.1.2")
    return f


def pruefen_setzen(fehler):
    faelle = {p.name for p in (HIER / "faelle-setzen").glob("*.json")}
    erwartet = {p.name for p in (HIER / "erwartet-setzen").glob("*.json")}
    for name in sorted(faelle ^ erwartet):
        fehler.append(f"setzen {name}: ohne Gegenstück")
    zahl, codes = 0, set()
    for name in sorted(faelle & erwartet):
        zahl += 1
        try:
            fall = streng((HIER / "faelle-setzen" / name).read_text(encoding="utf-8"))
            erw = streng((HIER / "erwartet-setzen" / name).read_text(encoding="utf-8"))
        except ValueError as e:
            fehler.append(f"setzen {name}: {e}")
            continue
        if "konto-" in (HIER / "erwartet-setzen" / name).read_text(encoding="utf-8"):
            fehler.append(f"setzen {name}: ein Ergebnis nennt ein Konto (S10)")
        if set(fall) != FALL_FELDER or fall["name"] + ".json" != name or not STAND_LAUF <= set(fall["stand"]) <= STAND_LAUF | STAND_LAUF_OPTIONAL:
            fehler.append(f"setzen {name}: Felder des Falls, des Stands oder Name falsch")
            continue
        if any(not re.match(r"^ps_[0-9a-f]{32}$", a) for a in fall["stand"]["admins"]):
            fehler.append(f"setzen {name}: admins enthält etwas anderes als Pseudonyme")
        if len(erw["schritte"]) != len(fall["schritte"]):
            fehler.append(f"setzen {name}: Zahl der Ergebnisse passt nicht")
            continue
        for i, (s, e) in enumerate(zip(fall["schritte"], erw["schritte"])):
            wo = f"setzen {name} Schritt {i}"
            if len(s) != 1 or next(iter(s)) not in ("setzen", "sicht", "fristen"):
                fehler.append(f"{wo}: Schritt hat nicht genau setzen, sicht oder fristen")
                continue
            if "fristen" in s:
                fehler += fristen_pruefen(wo, s["fristen"], e)
                continue
            if "sicht" in s:
                for k, v in e["einstellungen"].items():
                    if set(v) != SICHT or not HERKUNFT.match(v["herkunft"]) or not isinstance(v["aenderbar"], bool) \
                            or v["grund"] not in (None, "nur_admin", "nur_strenger", "fest") \
                            or (v["grund"] in ("nur_admin", "fest")) == v["aenderbar"]:
                        fehler.append(f"{wo}: Sicht von {k} hat nicht die Form aus Abschnitt 15.5")
                if "leseklassen" in e["einstellungen"] and not nur_pseudonyme(e["einstellungen"]["leseklassen"]["wert"]):
                    fehler.append(f"{wo}: Sicht von leseklassen nennt etwas anderes als ein Pseudonym (S10)")
                continue
            a = s["setzen"]
            if set(a) != {"wer", "bereich", "ebene", "schluessel", "wert"}:
                fehler.append(f"{wo}: setzen hat nicht genau wer, bereich, ebene, schluessel, wert")
            z = e["zeile"]
            if set(z) != ZEILE or not HEX64.match(z["neu"]) or (z["alt"] is not None and not HEX64.match(z["alt"])):
                fehler.append(f"{wo}: Zeile hat nicht die Form aus Vertrag 5, Abschnitt 6.6")
            if z["handelnd"] != a["wer"] or z["code"] != e["code"] or (e["code"] is None) != e["angenommen"]:
                fehler.append(f"{wo}: handelnd, code und angenommen widersprechen sich")
            if a.get("schluessel") == "leseklassen" and e["angenommen"] and not nur_pseudonyme(a["wert"]):
                fehler.append(f"{wo}: angenommene leseklassen mit Konto statt Pseudonym (S10)")
            if e["code"] is not None:
                if e["code"] not in CODES_SETZEN:
                    fehler.append(f"{wo}: unbekannter Code {e['code']}")
                codes.add(e["code"])
    for c in sorted(CODES_SETZEN - codes):
        fehler.append(f"setzen: kein Fall für den Code {c}")
    return zahl

# Schreibweg der Firmenvorgabe und Konto in der Ansicht der Admins (README Abschnitte 15.12 und 15.13).
HELFER = "werkbank-vorgabe"
CODES_HELFER = {"firmenvorgabe.partner_unbekannt", "firmenvorgabe.partner_eingeschlossen", "firmenvorgabe.datei_unsicher",
                "firmenvorgabe.ladefehler", "firmenvorgabe.partner_nicht_admin", "firmenvorgabe.anfrage_zu_gross",
                "firmenvorgabe.anfrage_frist", "firmenvorgabe.anfrage_ungueltig", "firmenvorgabe.veraltet",
                "firmenvorgabe.admins_geaendert", "firmenvorgabe.ausser_leseklassen", "firmenvorgabe.wert_ungueltig",
                "firmenvorgabe.lockerung_nicht_befugt", "firmenvorgabe.antrag_ohne_lockerung", "firmenvorgabe.antraege_voll",
                "firmenvorgabe.antrag_unbekannt", "firmenvorgabe.antrag_abgelaufen", "firmenvorgabe.eigene_bestaetigung",
                "firmenvorgabe.antrag_anders", "firmenvorgabe.antrag_veraltet", "firmenvorgabe.antragsteller_nicht_admin",
                "firmenvorgabe.temp_fehlgeschlagen", "firmenvorgabe.fsync_fehlgeschlagen",
                "firmenvorgabe.rename_fehlgeschlagen", "firmenvorgabe.ordner_fsync_fehlgeschlagen", "firmenvorgabe.zustand_unklar"}
CODES_SCHREIBEN = CODES_HELFER | {"firmenvorgabe.helfer_nicht_erreichbar", "ebenen.lockerung_ein_admin",
                                  "ebenen.lockerung_ohne_bestaetigung"}
FALL_SCHREIBEN = {"name", "anforderungen", "beschreibung", "firma", "konten", "zuordnung", "firmenvorgabe", "ordner", "eltern",
                  "schritte"}
# Höchstens dazu: das Konto des Dienstes als uid (H10a, Nachtrag 16.12.2026); ohne das Feld gilt kein Partner als Dienst. Und der
# Start des Helfers in ms (start_ms, Teil jeder Kennung eines Antrags, 15.12.7).
FALL_SCHREIBEN_KANN = {"dienst", "start_ms"}
# Bestätigung durch einen zweiten Admin (15.12.7): Frist eines Antrags in ms, Felder der Antworten je Art ohne Code.
FRIST_ANTRAG_MS = 600000
ANTWORT_JE_ART = {"Ersetzen": {"code", "sha256"}, "Bestaetigen": {"code", "sha256"},
                  "Beantragen": {"antrag", "bis_ms", "code", "neu", "sha256"}, "Offene": {"antraege", "code", "sha256"}}
EINTRAG_OFFENE = {"antrag", "antragsteller", "basis", "bis_ms", "inhalt", "neu"}
FEHLER_HELFER = {"eingeschlossen", "zu_gross", "frist", "temp", "fsync", "rename", "ordner_fsync", "rueckweg"}
FEHLER_EIN = FEHLER_HELFER | {"fremd_geaendert", "helfer_weg", "antwort_fehlt"}
DATEI_ERG = {"eigentuemer", "modus", "sha256", "inhalt"}
SCHRITT_ARTEN = ("schreiben", "anfrage", "nachricht", "neuladen")


def konten_in(obj, konten, pfad=""):
    """Alle Stellen in obj, an denen ein Konto aus der Zuordnung steht, als Pfade."""
    if isinstance(obj, dict):
        return [p for k, v in obj.items() for p in konten_in(v, konten, f"{pfad}/{k}")]
    if isinstance(obj, list):
        return [p for i, v in enumerate(obj) for p in konten_in(v, konten, f"{pfad}/{i}")]
    return [pfad] if isinstance(obj, str) and (obj in konten or obj.startswith("konto-")) else []


def sha_inhalt(inhalt):
    return hashlib.sha256((json.dumps(inhalt, ensure_ascii=False, indent=1, sort_keys=True) + "\n").encode("utf-8")).hexdigest()


def admins_aus(inhalt, konten):
    """uids der Admins nach der gerade gültigen Datei; ohne lesbare Kontenliste niemand (H4, H5)."""
    a = inhalt.get("admins") if isinstance(inhalt, dict) else None
    return {konten[k] for k in a if isinstance(k, str) and k in konten} if isinstance(a, list) else set()


def pruefen_datei(wo, e, sha_vorher, fehler):
    """Form der Datei im Ergebnis und S12. Gibt die sha256 danach zurück oder None bei Formfehler."""
    d = e.get("datei")
    if not isinstance(d, dict) or set(d) != DATEI_ERG or not HEX64.match(d["sha256"]) or d["sha256"] != sha_inhalt(d["inhalt"]):
        fehler.append(f"{wo}: Datei im Ergebnis hat nicht die Form aus Abschnitt 15.12 oder sha256 passt nicht zum Inhalt")
        return None
    gleich = d["sha256"] == sha_vorher
    if e["unveraendert"] != gleich or e["temp_bleibt"] is not False:
        fehler.append(f"{wo}: unveraendert widerspricht der sha256, oder die Temp-Datei bleibt (S12)")
    return d["sha256"]


def pruefen_antrag(wo, fall, a, aa, art_a, ant, c, zeit, sha_vorher, e, admins, antraege, fehler):
    """S16 (15.12.7): ein Antrag schreibt nichts; eine Bestätigung ersetzt die Datei nur einmal je Antrag, in seiner Frist, gegen
    seine Basis, mit genau seinem neuen Inhalt und durch einen anderen Admin als den Antragsteller, solange beide Admins sind."""
    if art_a == "Beantragen" and c is None:
        if ant["neu"] != sha_inhalt(aa["inhalt"]) or ant["bis_ms"] != zeit + FRIST_ANTRAG_MS or ant["antrag"] in antraege \
                or not ant["antrag"].startswith(f"an-{fall.get('start_ms', 0)}-") or aa["basis"] != sha_vorher:
            fehler.append(f"{wo}: Antrag ohne die neue sha256, die Frist von 600000 ms, eine neue Kennung oder die Basis (S16)")
        antraege[ant["antrag"]] = {"uid": a["partner"], "basis": aa["basis"], "neu": ant["neu"], "bis_ms": ant["bis_ms"],
                                   "benutzt": False}
    if art_a == "Offene" and c is None:
        for x in ant["antraege"]:
            y = antraege.get(x.get("antrag")) if isinstance(x, dict) else None
            if y is None or set(x) != EINTRAG_OFFENE or y["benutzt"] or zeit >= y["bis_ms"] or y["basis"] != sha_vorher \
                    or x["neu"] != y["neu"] or x["bis_ms"] != y["bis_ms"] or fall["konten"].get(x["antragsteller"]) != y["uid"]:
                fehler.append(f"{wo}: Offene nennt einen Antrag, der nicht offen ist, oder nicht in der Form (S16)")
    if art_a != "Bestaetigen":
        return
    x = antraege.get(aa.get("antrag"))
    if c is None:
        if x is None or x["benutzt"] or x["uid"] == a["partner"] or zeit >= x["bis_ms"] or x["basis"] != sha_vorher \
                or (aa["basis"], aa["neu"]) != (x["basis"], x["neu"]) or e["datei"]["sha256"] != x["neu"] \
                or x["uid"] not in admins or a["partner"] not in admins:
            fehler.append(f"{wo}: Bestätigung ersetzt die Datei ohne offenen Antrag eines anderen Admins in der Frist (S16)")
        else:
            x["benutzt"] = True
    if c == "firmenvorgabe.eigene_bestaetigung" and (x is None or x["uid"] != a["partner"]):
        fehler.append(f"{wo}: eigene_bestaetigung für einen anderen Partner als den Antragsteller (S16)")
    if c == "firmenvorgabe.antrag_abgelaufen" and (x is None or zeit < x["bis_ms"]):
        fehler.append(f"{wo}: antrag_abgelaufen vor dem Ende der Frist (S16)")


def pruefen_schreiben(fehler):
    faelle = {p.name for p in (HIER / "faelle-schreiben").glob("*.json")}
    erwartet = {p.name for p in (HIER / "erwartet-schreiben").glob("*.json")}
    for name in sorted(faelle ^ erwartet):
        fehler.append(f"schreiben {name}: ohne Gegenstück")
    zahl, codes, arten, wege = 0, set(), set(), set()
    for name in sorted(faelle & erwartet):
        zahl += 1
        try:
            fall = streng((HIER / "faelle-schreiben" / name).read_text(encoding="utf-8"))
            erw = streng((HIER / "erwartet-schreiben" / name).read_text(encoding="utf-8"))
        except ValueError as e:
            fehler.append(f"schreiben {name}: {e}")
            continue
        if set(fall) - FALL_SCHREIBEN_KANN != FALL_SCHREIBEN or fall["name"] + ".json" != name \
                or len(erw["schritte"]) != len(fall["schritte"]) \
                or ("dienst" in fall and fall["dienst"] not in fall["konten"].values()) \
                or type(fall.get("start_ms", 0)) is not int or fall.get("start_ms", 0) < 0:
            fehler.append(f"schreiben {name}: Felder des Falls, Name oder Zahl der Ergebnisse falsch")
            continue
        zu, uids = fall["zuordnung"], fall["konten"]
        konten = set(zu) | set(uids)
        if any(not PSEUDONYM.match(p) for p in zu.values()) or len(set(zu.values())) != len(zu):
            fehler.append(f"schreiben {name}: zuordnung bildet nicht eindeutig auf Pseudonyme ab")
        # uid 0 nur für das Konto root (H10a); alt: jede uid ab 1
        if any(type(u) is not int or (u < 1 and (k, u) != ("root", 0)) for k, u in uids.items()) \
                or len(set(uids.values())) != len(uids) or set(uids) != set(zu):
            fehler.append(f"schreiben {name}: konten bildet nicht eindeutig auf uids ab oder passt nicht zur zuordnung")
        konto_von = {u: k for k, u in uids.items()}
        inhalt = fall["firmenvorgabe"]["inhalt"]
        admins = admins_aus(inhalt, uids)
        sha_vorher = sha_inhalt(inhalt)
        gesperrt = False
        antraege = {}  # Kennung zu uid, Basis, neu, bis_ms und benutzt (S16)
        for i, (s, e) in enumerate(zip(fall["schritte"], erw["schritte"])):
            wo = f"schreiben {name} Schritt {i}"
            if len(s) != 1 or next(iter(s)) not in SCHRITT_ARTEN:
                fehler.append(f"{wo}: Schritt hat nicht genau schreiben, anfrage, nachricht oder neuladen")
                continue
            art = next(iter(s))
            if art == "neuladen":
                if s["neuladen"] != {} or e != {"geladen": sha_vorher, "gesperrt": False}:
                    fehler.append(f"{wo}: neuladen lädt nicht den Inhalt der Datei oder hebt die Sperre nicht auf")
                gesperrt = False
                continue
            if art == "nachricht":
                n = e["einstellungen"]
                wer = zu.get(konto_von.get(s["nachricht"]["partner"]))
                if set(n) != {"art", "fassung", "admin", "werte"} or n["admin"] != (s["nachricht"]["partner"] in admins) or wer is None:
                    fehler.append(f"{wo}: Nachricht Einstellungen hat nicht die Form aus Abschnitt 15.10")
                    continue
                arten.add("admin" if n["admin"] else "nutzer")
                stellen = konten_in(n, konten)
                erlaubt = [p for p in stellen if n["admin"] and re.match(r"^/werte/leseklassen/wert/\d+/wer$", p)
                           and n["werte"]["leseklassen"]["wert"][int(p.split("/")[4])]["ebene"] == "nutzer"]
                if stellen != erlaubt:
                    fehler.append(f"{wo}: Konto außerhalb des einen Wegs (S10, Abschnitt 15.13): {sorted(set(stellen) - set(erlaubt))}")
                continue
            a = s[art]
            wege.add(art)
            admins_schritt = admins
            if art == "anfrage":
                # zeit_ms: die Uhr des Helfers; konten: die Konten des Systems für diesen Schritt (15.12.5, Nachtrag 16.12.2026)
                k_schritt = a.get("konten", uids)
                if set(a) - {"zeit_ms", "konten"} != {"partner", "anfrage", "fehler"} or not set(a["fehler"]) <= FEHLER_HELFER \
                        or type(a.get("zeit_ms", 0)) is not int or not isinstance(k_schritt, dict) \
                        or any(type(u) is not int or u < 0 for u in k_schritt.values()) \
                        or len(set(k_schritt.values())) != len(k_schritt):
                    fehler.append(f"{wo}: anfrage hat nicht genau partner, anfrage, fehler und höchstens zeit_ms und konten, "
                                  "oder einen Fehler des Dienstes")
                    continue
                admins_schritt = admins_aus(inhalt, k_schritt)
                zeit = a.get("zeit_ms", fall.get("start_ms", 0))
                aa = a["anfrage"] if isinstance(a["anfrage"], dict) else {}
                art_a = aa.get("art") if aa.get("art") in ANTWORT_JE_ART else "Ersetzen"
                ant = e.get("antwort")
                if set(e) != {"antwort", "datei", "unveraendert", "temp_bleibt"} or not isinstance(ant, dict) \
                        or set(ant) != (ANTWORT_JE_ART[art_a] if ant.get("code") is None else {"code", "sha256"}):
                    fehler.append(f"{wo}: Ergebnis der Anfrage hat nicht die Form aus Abschnitt 15.12.2 oder 15.12.7")
                    continue
                c = ant["code"]
                if c is not None and c not in CODES_HELFER:
                    fehler.append(f"{wo}: Code {c} ist kein Code des Helfers")
                ersetzt = c is None and art_a in ("Ersetzen", "Bestaetigen")
                if ersetzt != (ant["sha256"] is not None) or (ersetzt and ant["sha256"] != e["datei"]["sha256"]):
                    fehler.append(f"{wo}: sha256 der Antwort steht nur beim Ersetzen und nennt dann die neue Datei")
                if c is None and art_a in ("Beantragen", "Offene") and e["datei"]["sha256"] != sha_vorher:
                    fehler.append(f"{wo}: Beantragen oder Offene ändert die Datei (S16)")
                pruefen_antrag(wo, fall, a, aa, art_a, ant, c, zeit, sha_vorher, e, admins_schritt, antraege, fehler)
                angenommen = c is None
            else:
                if set(a) - {"schluessel"} != {"partner", "wert", "fehler"} or not set(a["fehler"]) <= FEHLER_EIN \
                        or not isinstance(a.get("schluessel", "leseklassen"), str) or a.get("schluessel") == "admins":
                    fehler.append(f"{wo}: schreiben hat nicht genau partner, wert, fehler und höchstens schluessel")
                z = e["zeile"]
                c = e["code"]
                if set(z) != ZEILE or not HEX64.match(z["neu"]) or (z["alt"] is not None and not HEX64.match(z["alt"])):
                    fehler.append(f"{wo}: Zeile hat nicht die Form aus Vertrag 5, Abschnitt 6.6")
                if konten_in(z, konten) or not PSEUDONYM.match(z["handelnd"]) or z["handelnd"] != zu.get(konto_von.get(a["partner"])):
                    fehler.append(f"{wo}: Zeile nennt ein Konto oder handelnd ist nicht das Pseudonym des Partners (S10)")
                if (c is None) != e["angenommen"] or z["code"] != c \
                        or z["aktionsname"] != ("regel.geaendert" if e["angenommen"] else "regel.abgelehnt"):
                    fehler.append(f"{wo}: angenommen, code und Zeile widersprechen sich")
                if c is not None and c not in CODES_SCHREIBEN | CODES_SETZEN:
                    fehler.append(f"{wo}: unbekannter Code {c}")
                if gesperrt and c != "firmenvorgabe.zustand_unklar":
                    fehler.append(f"{wo}: nach zustand_unklar nimmt der Dienst vor dem Neuladen eine Änderung an (Sperre)")
                angenommen = c is None
            if c is not None:
                codes.add(c)
            sha_nach = pruefen_datei(wo, e, sha_vorher, fehler)
            if sha_nach is None:
                continue
            d = e["datei"]
            # S12: Jeder Fehler lässt die Datei byte-gleich, außer zustand_unklar (der Ausgang ist unbekannt).
            if c not in (None, "firmenvorgabe.zustand_unklar") and sha_nach != sha_vorher:
                fehler.append(f"{wo}: Datei nach einem Fehler nicht byte-gleich (S12)")
            if c in ("ebenen.nicht_befugt", "firmenvorgabe.partner_nicht_admin") and a["partner"] in admins_schritt:
                fehler.append(f"{wo}: nicht befugt für einen Admin der gültigen Datei")
            # S15 (H10a, G4): root und das Konto des Dienstes lehnt der Helfer nie wegen einer Lockerung ab, und ein Schritt über den
            # Dienst bekommt den Code nie (Stufe 2a lehnt vorher ab).
            if c == "firmenvorgabe.lockerung_nicht_befugt" and (a["partner"] in (0, fall.get("dienst")) or art != "anfrage"):
                fehler.append(f"{wo}: lockerung_nicht_befugt für root, für das Konto des Dienstes oder über den Dienst (S15)")
            # S11: Nur ein Admin der gerade gültigen Datei ersetzt sie, nie einer, den erst die neue Datei nennt.
            if (angenommen or sha_nach != sha_vorher) and a["partner"] not in admins_schritt:
                fehler.append(f"{wo}: Datei ersetzt für einen Partner, der in der gültigen Datei kein Admin ist (S11)")
            if sha_nach != sha_vorher:
                alt_ohne = {k: v for k, v in inhalt.items() if k not in ("leseklassen", "werte")} if isinstance(inhalt, dict) else None
                neu_ohne = {k: v for k, v in d["inhalt"].items() if k not in ("leseklassen", "werte")}
                if alt_ohne != neu_ohne:
                    fehler.append(f"{wo}: der Helfer ändert mehr als leseklassen und werte, etwa die Kontenliste der Admins (S13)")
                if (d["eigentuemer"], d["modus"]) != (HELFER, "0644"):
                    fehler.append(f"{wo}: die ersetzte Datei gehört nicht {HELFER} mit Modus 0644")
            if c == "firmenvorgabe.zustand_unklar" and art == "schreiben":
                gesperrt = True
            sha_vorher, inhalt = sha_nach, d["inhalt"]
            admins = admins_aus(inhalt, uids)
    for c in sorted(CODES_SCHREIBEN - codes):
        fehler.append(f"schreiben: kein Fall für den Code {c}")
    for art in sorted({"admin", "nutzer"} - arten):
        fehler.append(f"schreiben: keine Nachricht an einen Betrachter der Art {art}")
    for weg in sorted({"schreiben", "anfrage"} - wege):
        fehler.append(f"schreiben: kein Fall für den Weg {weg}")
    return zahl


# Werte der Ebene firma in der Firmenvorgabe (OPEN 32 b, README Abschnitt 15.12.6): faelle-vorgabe/ und erwartet-vorgabe/.
FALL_FELDER_V = {"name", "anforderungen", "beschreibung", "firma", "zuordnung", "werte_firma", "firmenvorgabe"}
ERWARTET_V = {"name", "code", "admins", "werte_firma"}
# Hinweise beim Laden (OPEN 11, entschieden 04.12.2026): optional, nur ohne Code, nie leer.
HINWEISE_V = {"firmenvorgabe.konto_unterstrich"}


def pruefen_vorgabe(fehler):
    faelle = {p.name for p in (HIER / "faelle-vorgabe").glob("*.json")}
    erwartet = {p.name for p in (HIER / "erwartet-vorgabe").glob("*.json")}
    if not faelle:
        fehler.append("vorgabe: keine Fälle in faelle-vorgabe/")
    for name in sorted(faelle ^ erwartet):
        fehler.append(f"vorgabe {name}: ohne Gegenstück")
    zahl, codes, hinweise = 0, set(), set()
    for name in sorted(faelle & erwartet):
        zahl += 1
        try:
            fall = streng((HIER / "faelle-vorgabe" / name).read_text(encoding="utf-8"))
            text = (HIER / "erwartet-vorgabe" / name).read_text(encoding="utf-8")
            erw = streng(text)
        except ValueError as e:
            fehler.append(f"vorgabe {name}: {e}")
            continue
        if (set(fall) != FALL_FELDER_V or set(erw) - {"hinweise"} != ERWARTET_V or fall["name"] + ".json" != name
                or erw["name"] != fall["name"]):
            fehler.append(f"vorgabe {name}: Felder oder Name falsch")
            continue
        if "konto-" in text:
            fehler.append(f"vorgabe {name}: ein Ergebnis nennt ein Konto (S10)")
        codes.add(erw["code"])
        if "hinweise" in erw:
            h = erw["hinweise"]
            if erw["code"] is not None or not isinstance(h, list) or not h or not all(x in HINWEISE_V for x in h):
                fehler.append(f"vorgabe {name}: hinweise nur ohne Code, als nicht leere Liste bekannter Codes")
            else:
                hinweise.update(h)
        if erw["code"] is None:
            if (not isinstance(erw["werte_firma"], dict) or "leseklassen" not in erw["werte_firma"]
                    or not nur_pseudonyme(erw["werte_firma"]["leseklassen"])):
                fehler.append(f"vorgabe {name}: ohne Code fehlt werte_firma mit leseklassen")
            if not isinstance(erw["admins"], list) or not all(isinstance(x, str) and PSEUDONYM.match(x) for x in erw["admins"]):
                fehler.append(f"vorgabe {name}: admins nicht als Pseudonyme")
        elif erw["code"] != "firmenvorgabe.ladefehler" or erw["admins"] is not None or erw["werte_firma"] is not None:
            fehler.append(f"vorgabe {name}: mit Code nur firmenvorgabe.ladefehler, ohne admins und werte_firma")
    if zahl and codes != {None, "firmenvorgabe.ladefehler"}:
        fehler.append(f"vorgabe: Codes {sorted(map(str, codes))}, erwartet gültig und Ladefehler")
    for h in sorted(HINWEISE_V - hinweise) if zahl else []:
        fehler.append(f"vorgabe: kein Fall für den Hinweis {h}")
    return zahl


# Regeldatei des Gate (README Abschnitt 15.15; Vertrag gate Abschnitt 5.4): faelle-gate/ und erwartet-gate/.
FALL_FELDER_G = {"name", "anforderungen", "beschreibung", "stand", "wer"}
CODES_GATE = {"ebenen.wert_ungueltig", "ebenen.gate_zu_gross"}
SPERREINTRAG = re.compile(r"[\t -~]{1,256}")


def pruefen_gate(fehler, p_gate):
    """Paarung, Felder, Codes (je Code mindestens ein Fall), Pseudonym oder null in wer, und für jede Datei: Schema der Regeldatei,
    Byteform RFC 8785 mit Zeilenende (Schlüssel fassung, mcp, sperrliste ohne Leerraum), Listen byte-genau aufsteigend ohne Doppel,
    jeder Eintrag mit einem Wort, höchstens 1 MiB."""
    faelle = {p.name for p in (HIER / "faelle-gate").glob("*.json")}
    erwartet = {p.name for p in (HIER / "erwartet-gate").glob("*.json")}
    if not faelle:
        fehler.append("gate: keine Fälle in faelle-gate/")
    for name in sorted(faelle ^ erwartet):
        fehler.append(f"gate {name}: ohne Gegenstück")
    zahl, codes = 0, set()
    for name in sorted(faelle & erwartet):
        zahl += 1
        try:
            fall = streng((HIER / "faelle-gate" / name).read_text(encoding="utf-8"))
            text = (HIER / "erwartet-gate" / name).read_text(encoding="utf-8")
            erw = streng(text)
        except ValueError as e:
            fehler.append(f"gate {name}: {e}")
            continue
        if set(fall) != FALL_FELDER_G or fall["name"] + ".json" != name or set(erw) != {"code", "regeldatei"} \
                or set(fall["stand"]) - STAND_LAUF_OPTIONAL != STAND_LAUF:
            fehler.append(f"gate {name}: Felder des Falls, des Stands oder der Erwartung, oder Name falsch")
            continue
        if fall["wer"] is not None and not (isinstance(fall["wer"], str) and PSEUDONYM.match(fall["wer"])):
            fehler.append(f"gate {name}: wer ist weder null noch ein Pseudonym")
        if "konto-" in text:
            fehler.append(f"gate {name}: ein Ergebnis nennt ein Konto (S10)")
        codes.add(erw["code"])
        if erw["code"] is not None:
            if erw["code"] not in CODES_GATE or erw["regeldatei"] is not None:
                fehler.append(f"gate {name}: mit Code nur {sorted(CODES_GATE)} und regeldatei null")
            continue
        datei = erw["regeldatei"]
        if not isinstance(datei, str) or not datei.endswith("\n") or len(datei.encode("utf-8")) > 1048576:
            fehler.append(f"gate {name}: regeldatei ist kein Text mit Zeilenende bis 1 MiB")
            continue
        try:
            obj = streng(datei[:-1])
        except ValueError as e:
            fehler.append(f"gate {name}: regeldatei ist kein JSON: {e}")
            continue
        if p_gate is not None and not p_gate.is_valid(obj):
            fehler.append(f"gate {name}: regeldatei verletzt das Schema: {next(p_gate.iter_errors(obj)).message}")
        kanon = json.dumps(obj, sort_keys=True, separators=(",", ":"), ensure_ascii=False) + "\n"
        if datei != kanon or list(obj) != ["fassung", "mcp", "sperrliste"]:
            fehler.append(f"gate {name}: regeldatei nicht in der Byteform von RFC 8785 mit Zeilenende")
        for feld in ("mcp", "sperrliste"):
            liste = obj.get(feld)
            if not isinstance(liste, list) or liste != sorted(set(liste)):
                fehler.append(f"gate {name}: {feld} nicht byte-genau aufsteigend ohne Doppel")
        if any(not (isinstance(x, str) and SPERREINTRAG.fullmatch(x) and x.strip(" \t")) for x in obj.get("sperrliste", [])):
            fehler.append(f"gate {name}: ein Eintrag der Sperrliste verletzt gate 5.4")
    for c in sorted(CODES_GATE - codes) if zahl else []:
        fehler.append(f"gate: kein Fall für den Code {c}")
    if zahl and None not in codes:
        fehler.append("gate: kein Fall mit einer Regeldatei")
    return zahl


# Betreiberpflichten (README Abschnitt 15.19; A77, A78, A94): faelle-pflichten/ und faelle-inventar/ mit ihren Erwartungen. Die Fälle
# zu setzen und sicht der vier Schlüssel stehen in faelle-setzen/ und gehen durch pruefen_setzen.
FALL_FELDER_PI = {"name", "anforderungen", "beschreibung", "stand", "datei"}
CODES_PFLICHTEN = {"ebenen.firmenwert_ungueltig", "ebenen.datei_ungueltig"}
CODES_INVENTAR = {"ebenen.inventar_aus", "ebenen.datei_ungueltig", "ebenen.firmenwert_ungueltig"}
SCHLUESSEL_PI = {"optionen.ki_kennzeichnung", "optionen.entwurfsmarkierung", "export_tor.entwurf_sperrt", "optionen.inventar",
                 "inventar.pflege", "modelle",
                 "harnesses"}
ARTEN_A = ("route", "modell", "harness", "mcp")


def kanon(obj):
    return json.dumps(obj, sort_keys=True, separators=(",", ":"), ensure_ascii=False)


def text_mit_zeilenende(t):
    """Das Objekt eines Texts in der Byteform RFC 8785 mit Zeilenende, sonst None."""
    if not isinstance(t, str) or not t.endswith("\n"):
        return None
    try:
        obj = streng(t[:-1])
    except ValueError:
        return None
    return obj if t == kanon(obj) + "\n" else None


def pruefen_pflichten_inventar(fehler, p_pflichten, p_inventar, p_v2):
    """Paarung, Felder, Codes (je Code mindestens ein Fall), Byteform und Schema beider Ausgaben, Hinweise nur mit Code und Index
    (nie ein Kundenname), jedes Paar aus art und name genau einmal in fester Reihenfolge, Export gleich den Einträgen, und die Datei
    des Falls A94 gleich dem Fall gueltig-inventar-a94 von Vertrag 2."""
    zahl = 0
    for teil, codes_teil, felder_erw in (("pflichten", CODES_PFLICHTEN, {"code", "schluessel", "einst", "pflichtendatei", "hinweise"}),
                                         ("inventar", CODES_INVENTAR, {"code", "schluessel", "einst", "inventar", "export"})):
        faelle = {p.name for p in (HIER / f"faelle-{teil}").glob("*.json")}
        erwartet = {p.name for p in (HIER / f"erwartet-{teil}").glob("*.json")}
        if not faelle:
            fehler.append(f"{teil}: keine Fälle in faelle-{teil}/")
        for name in sorted(faelle ^ erwartet):
            fehler.append(f"{teil} {name}: ohne Gegenstück")
        codes = set()
        for name in sorted(faelle & erwartet):
            zahl += 1
            wo = f"{teil} {name}"
            try:
                fall = streng((HIER / f"faelle-{teil}" / name).read_text(encoding="utf-8"))
                text = (HIER / f"erwartet-{teil}" / name).read_text(encoding="utf-8")
                erw = streng(text)
            except ValueError as e:
                fehler.append(f"{wo}: {e}")
                continue
            if set(fall) != FALL_FELDER_PI or fall["name"] + ".json" != name or set(fall["stand"]) - STAND_LAUF_OPTIONAL != STAND_LAUF \
                    or not isinstance(fall["datei"], str) or set(erw) != felder_erw:
                fehler.append(f"{wo}: Felder des Falls, des Stands oder der Erwartung, oder Name falsch")
                continue
            if "konto-" in text:
                fehler.append(f"{wo}: ein Ergebnis nennt ein Konto (S10)")
            codes.add(erw["code"])
            ausgabe = "pflichtendatei" if teil == "pflichten" else "inventar"
            if erw["code"] is not None:
                if erw["code"] not in codes_teil or erw[ausgabe] is not None \
                        or (erw["code"] == "ebenen.datei_ungueltig") != (erw["einst"] is not None) \
                        or (erw["code"] == "ebenen.firmenwert_ungueltig") != (erw["schluessel"] in SCHLUESSEL_PI) \
                        or (teil == "inventar" and erw["export"] is not None) or (teil == "pflichten" and erw["hinweise"]):
                    fehler.append(f"{wo}: mit Code nur {sorted(codes_teil)}, passende Angabe und keine Ausgabe")
                continue
            obj = text_mit_zeilenende(erw[ausgabe])
            if obj is None:
                fehler.append(f"{wo}: {ausgabe} nicht in der Byteform von RFC 8785 mit Zeilenende")
                continue
            if p_v2 is not None and not p_v2.is_valid(json.loads(fall["datei"])):
                fehler.append(f"{wo}: die Datei des Falls verletzt Vertrag 2")
            if teil == "pflichten":
                if p_pflichten is not None and not p_pflichten.is_valid(obj):
                    fehler.append(f"{wo}: Pflichtendatei verletzt das Schema: {next(p_pflichten.iter_errors(obj)).message}")
                if any(v["orte"] != sorted(v["orte"]) for v in obj["ki_kennzeichnung"].values()):
                    fehler.append(f"{wo}: Orte nicht sortiert")
                kunden = {k["schluessel"] for k in json.loads(fall["datei"])["kunden"]}
                if not set(obj["ki_kennzeichnung"]) <= kunden:
                    fehler.append(f"{wo}: ein Kunde ohne Gegenstück in kunden[] steht in der Pflichtendatei")
                for h in erw["hinweise"]:
                    if set(h) != {"code", "index"} or h["code"] != "ebenen.kunde_unbekannt" or not isinstance(h["index"], int):
                        fehler.append(f"{wo}: Hinweis nicht genau Code ebenen.kunde_unbekannt und Index")
                namen = set(fall["stand"]["werte"]["firma"].get("optionen.ki_kennzeichnung", {})) - kunden
                if any(n in json.dumps(erw["hinweise"]) for n in namen):
                    fehler.append(f"{wo}: ein Hinweis nennt einen Kundennamen")
                continue
            if p_inventar is not None and not p_inventar.is_valid(obj):
                fehler.append(f"{wo}: Inventar verletzt das Schema: {next(p_inventar.iter_errors(obj)).message}")
                continue
            paare = [(x["art"], x["name"]) for x in obj["eintraege"]]
            if len(set(paare)) != len(paare) or paare != sorted(paare, key=lambda p: (ARTEN_A.index(p[0]), p[1].encode("utf-8"))):
                fehler.append(f"{wo}: ein Paar aus art und name doppelt oder Reihenfolge falsch")
            if erw["export"] != "".join(kanon(x) + "\n" for x in obj["eintraege"]):
                fehler.append(f"{wo}: Export hat nicht dieselben Zeilen wie das Inventar")
            if name == "inventar-a94-teils-gepflegt.json":
                v2 = HIER.parent / "einstellungen" / "faelle" / "gueltig-inventar-a94.json"
                if not v2.exists() or json.loads(json.loads(v2.read_text(encoding="utf-8"))["text"]) != json.loads(fall["datei"]):
                    fehler.append(f"{wo}: Datei gleicht nicht einstellungen/faelle/gueltig-inventar-a94.json")
        for c in sorted((codes_teil | {None}) - codes, key=str):
            fehler.append(f"{teil}: kein Fall für den Code {c}")
    return zahl


# Preis je Route und Modell (README Abschnitt 15.16, A85): faelle-kosten/ und erwartet-kosten/.
FALL_FELDER_K = {"name", "anforderungen", "beschreibung", "stand", "route", "modell"}
CODES_KOSTEN = {"ebenen.wert_ungueltig"}


def pruefen_kosten(fehler, p_preis):
    """Paarung, Felder, Codes (je Code mindestens ein Fall, dazu ein Fall mit Preis und einer ohne), route und modell als Text, und
    für jeden Preis: Schema (genau waehrung, einheit, preis_ein, preis_aus in ihren Grenzen) und Byteform RFC 8785 ohne Zeilenende."""
    faelle = {p.name for p in (HIER / "faelle-kosten").glob("*.json")}
    erwartet = {p.name for p in (HIER / "erwartet-kosten").glob("*.json")}
    if not faelle:
        fehler.append("kosten: keine Fälle in faelle-kosten/")
    for name in sorted(faelle ^ erwartet):
        fehler.append(f"kosten {name}: ohne Gegenstück")
    zahl, arten = 0, set()
    for name in sorted(faelle & erwartet):
        zahl += 1
        try:
            fall = streng((HIER / "faelle-kosten" / name).read_text(encoding="utf-8"))
            text = (HIER / "erwartet-kosten" / name).read_text(encoding="utf-8")
            erw = streng(text)
        except ValueError as e:
            fehler.append(f"kosten {name}: {e}")
            continue
        if set(fall) != FALL_FELDER_K or fall["name"] + ".json" != name or set(erw) != {"code", "preis"} \
                or set(fall["stand"]) - STAND_LAUF_OPTIONAL != STAND_LAUF:
            fehler.append(f"kosten {name}: Felder des Falls, des Stands oder der Erwartung, oder Name falsch")
            continue
        if not (isinstance(fall["route"], str) and isinstance(fall["modell"], str)):
            fehler.append(f"kosten {name}: route und modell sind Texte")
        if "konto-" in text:
            fehler.append(f"kosten {name}: ein Ergebnis nennt ein Konto (S10)")
        if erw["code"] is not None:
            arten.add(erw["code"])
            if erw["code"] not in CODES_KOSTEN or erw["preis"] is not None:
                fehler.append(f"kosten {name}: mit Code nur {sorted(CODES_KOSTEN)} und preis null")
            continue
        if erw["preis"] is None:
            arten.add("kein Preis")
            continue
        arten.add("Preis")
        if not isinstance(erw["preis"], str) or erw["preis"].endswith("\n"):
            fehler.append(f"kosten {name}: preis ist kein Text ohne Zeilenende")
            continue
        try:
            obj = streng(erw["preis"])
        except ValueError as e:
            fehler.append(f"kosten {name}: preis ist kein JSON: {e}")
            continue
        if p_preis is not None and not p_preis.is_valid(obj):
            fehler.append(f"kosten {name}: preis verletzt das Schema: {next(p_preis.iter_errors(obj)).message}")
        if erw["preis"] != json.dumps(obj, sort_keys=True, separators=(",", ":"), ensure_ascii=False) \
                or list(obj) != ["einheit", "preis_aus", "preis_ein", "waehrung"]:
            fehler.append(f"kosten {name}: preis nicht in der Byteform von RFC 8785")
    for c in sorted((CODES_KOSTEN | {"Preis", "kein Preis"}) - arten) if zahl else []:
        fehler.append(f"kosten: kein Fall für {c}")
    return zahl


# Datenklassen je Anbieter und Modell (README Abschnitt 15.20, A194): faelle-modellklassen/ und erwartet-modellklassen/.
FALL_FELDER_M = {"name", "anforderungen", "beschreibung", "stand", "wer"}
CODES_MK = {"ebenen.wert_ungueltig"}


def pruefen_modellklassen(fehler, p_mk):
    """Paarung, Felder, Codes (je Code mindestens ein Fall, dazu ein Fall mit leerer und einer mit voller Liste), wer als Pseudonym
    oder null, und für jede Liste: Schema, Sortierung nach Anbieter und Modell (der Eintrag des Anbieters zuerst), kein Paar doppelt,
    Klassen aus klassen des Stands in deren Ordnung, Herkunft eine Ebene, die für wer zählt."""
    faelle = {p.name for p in (HIER / "faelle-modellklassen").glob("*.json")}
    erwartet = {p.name for p in (HIER / "erwartet-modellklassen").glob("*.json")}
    if not faelle:
        fehler.append("modellklassen: keine Fälle in faelle-modellklassen/")
    for name in sorted(faelle ^ erwartet):
        fehler.append(f"modellklassen {name}: ohne Gegenstück")
    zahl, arten = 0, set()
    for name in sorted(faelle & erwartet):
        zahl += 1
        try:
            fall = streng((HIER / "faelle-modellklassen" / name).read_text(encoding="utf-8"))
            text = (HIER / "erwartet-modellklassen" / name).read_text(encoding="utf-8")
            erw = streng(text)
        except ValueError as e:
            fehler.append(f"modellklassen {name}: {e}")
            continue
        if set(fall) != FALL_FELDER_M or fall["name"] + ".json" != name or set(erw) != {"code", "modellklassen"} \
                or set(fall["stand"]) - STAND_LAUF_OPTIONAL != STAND_LAUF:
            fehler.append(f"modellklassen {name}: Felder des Falls, des Stands oder der Erwartung, oder Name falsch")
            continue
        wer = fall["wer"]
        if wer is not None and not (isinstance(wer, str) and re.match(r"^ps_[0-9a-f]{32}$", wer)):
            fehler.append(f"modellklassen {name}: wer ist weder null noch ein Pseudonym")
        if "konto-" in text:
            fehler.append(f"modellklassen {name}: ein Ergebnis nennt ein Konto (S10)")
        if erw["code"] is not None:
            arten.add(erw["code"])
            if erw["code"] not in CODES_MK or erw["modellklassen"] is not None:
                fehler.append(f"modellklassen {name}: mit Code nur {sorted(CODES_MK)} und modellklassen null")
            continue
        liste = erw["modellklassen"]
        arten.add("leer" if liste == [] else "Auswahl")
        if p_mk is not None and not p_mk.is_valid(liste):
            fehler.append(f"modellklassen {name}: verletzt das Schema: {next(p_mk.iter_errors(liste)).message}")
            continue
        klassen = fall["stand"]["klassen"]
        paare = [(x["anbieter"].encode(), "modell" in x, x.get("modell", "").encode()) for x in liste]
        if paare != sorted(paare) or len(set(paare)) != len(paare):
            fehler.append(f"modellklassen {name}: nicht nach Anbieter und Modell sortiert oder ein Paar doppelt")
        gruppen = [g for g, m in fall["stand"]["gruppen"].items() if wer in m]
        ebenen = {"firma"} | ({"nutzer"} | {f"gruppe {g}" for g in gruppen} if wer is not None else set())
        for x in liste:
            if any(k not in klassen for k in x["klassen"]) or x["klassen"] != sorted(x["klassen"], key=klassen.index):
                fehler.append(f"modellklassen {name}: Klassen nicht aus klassen oder nicht in deren Ordnung")
            if x["herkunft"] not in ebenen:
                fehler.append(f"modellklassen {name}: Herkunft {x['herkunft']} zählt für wer nicht")
    for c in sorted((CODES_MK | {"leer", "Auswahl"}) - arten) if zahl else []:
        fehler.append(f"modellklassen: kein Fall für {c}")
    return zahl


# Freigabe der Modelle je Anbieter und Modell (README Abschnitt 15.25, A196 a): faelle-modellfreigabe/ und erwartet-modellfreigabe/.
CODES_MF = {"ebenen.wert_ungueltig"}


def pruefen_modellfreigabe(fehler, p_mf, p_mk):
    """Paarung, Felder, Codes (je Code mindestens ein Fall, dazu ein Fall mit leerer und einer mit voller Liste), wer als Pseudonym
    oder null, und für jede Liste: Schema, Sortierung nach Anbieter und Modell (der Eintrag des Anbieters zuerst), kein Paar doppelt,
    Herkunft eine Ebene, die für wer zählt; die Klassen desselben Stands (modellklassen) nach ihrem Schema. Dazu eine eigene
    Umsetzung der Regel: kein Paar ist frei, das die Firma nicht freigibt (Eintrag des Paars, sonst des Anbieters, sonst
    nach_freigabe), und keines, das eine Ebene darunter zurückzieht."""
    faelle = {p.name for p in (HIER / "faelle-modellfreigabe").glob("*.json")}
    erwartet = {p.name for p in (HIER / "erwartet-modellfreigabe").glob("*.json")}
    if not faelle:
        fehler.append("modellfreigabe: keine Fälle in faelle-modellfreigabe/")
    for name in sorted(faelle ^ erwartet):
        fehler.append(f"modellfreigabe {name}: ohne Gegenstück")
    zahl, arten = 0, set()

    def aussage(wert, an, m):
        d = {(x["anbieter"], x.get("modell")): (x["freigegeben"] if "modell" in x else x["neue_modelle"] == "sofort")
             for x in wert} if isinstance(wert, list) else {}
        return d.get((an, m), d.get((an, None)) if m is not None else None)

    for name in sorted(faelle & erwartet):
        zahl += 1
        try:
            fall = streng((HIER / "faelle-modellfreigabe" / name).read_text(encoding="utf-8"))
            text = (HIER / "erwartet-modellfreigabe" / name).read_text(encoding="utf-8")
            erw = streng(text)
        except ValueError as e:
            fehler.append(f"modellfreigabe {name}: {e}")
            continue
        if set(fall) != FALL_FELDER_M or fall["name"] + ".json" != name \
                or set(erw) != {"code", "modellfreigabe", "modellklassen"} \
                or set(fall["stand"]) - STAND_LAUF_OPTIONAL != STAND_LAUF:
            fehler.append(f"modellfreigabe {name}: Felder des Falls, des Stands oder der Erwartung, oder Name falsch")
            continue
        wer = fall["wer"]
        if wer is not None and not (isinstance(wer, str) and re.match(r"^ps_[0-9a-f]{32}$", wer)):
            fehler.append(f"modellfreigabe {name}: wer ist weder null noch ein Pseudonym")
        if "konto-" in text:
            fehler.append(f"modellfreigabe {name}: ein Ergebnis nennt ein Konto (S10)")
        if p_mk is not None and not p_mk.is_valid(erw["modellklassen"]):
            fehler.append(f"modellfreigabe {name}: modellklassen verletzt das Schema")
        if erw["code"] is not None:
            arten.add(erw["code"])
            if erw["code"] not in CODES_MF or erw["modellfreigabe"] is not None:
                fehler.append(f"modellfreigabe {name}: mit Code nur {sorted(CODES_MF)} und modellfreigabe null")
            continue
        liste = erw["modellfreigabe"]
        arten.add("leer" if liste == [] else "Freigabe")
        if p_mf is not None and not p_mf.is_valid(liste):
            fehler.append(f"modellfreigabe {name}: verletzt das Schema: {next(p_mf.iter_errors(liste)).message}")
            continue
        paare = [(x["anbieter"].encode(), "modell" in x, x.get("modell", "").encode()) for x in liste]
        if paare != sorted(paare) or len(set(paare)) != len(paare):
            fehler.append(f"modellfreigabe {name}: nicht nach Anbieter und Modell sortiert oder ein Paar doppelt")
        gruppen = [g for g, m in fall["stand"]["gruppen"].items() if wer in m]
        ebenen = {"firma"} | ({"nutzer"} | {f"gruppe {g}" for g in gruppen} if wer is not None else set())
        w = fall["stand"]["werte"]
        werte = [w["firma"].get("modellfreigabe")]
        if wer is not None:
            werte += [w["gruppen"].get(g, {}).get("modellfreigabe") for g in gruppen]
            werte.append(w["nutzer"].get(wer, {}).get("modellfreigabe"))
        for x in liste:
            if x["herkunft"] not in ebenen:
                fehler.append(f"modellfreigabe {name}: Herkunft {x['herkunft']} zählt für wer nicht")
            frei = x["freigegeben"] if "modell" in x else x["neue_modelle"] == "sofort"
            an, m = x["anbieter"], x.get("modell")
            soll = aussage(werte[0], an, m) is True and all(aussage(v, an, m) is not False for v in werte[1:])
            if frei != soll:
                fehler.append(f"modellfreigabe {name}: {an} {m} frei {frei}, nachgerechnet {soll}")
    for c in sorted((CODES_MF | {"leer", "Freigabe"}) - arten) if zahl else []:
        fehler.append(f"modellfreigabe: kein Fall für {c}")
    return zahl


# Kostenauswertung und Budgets (README Abschnitt 15.18, A86): faelle-auswertung/ und erwartet-auswertung/.
FALL_FELDER_A = {"name", "anforderungen", "beschreibung", "stand"}
CODES_AUSWERTUNG = {"ebenen.wert_ungueltig"}


def pruefen_auswertung(fehler, p_auswertung):
    """Paarung, Felder, Codes (je Code mindestens ein Fall, dazu ein Ergebnis mit Preisen und eines ohne), A86 in anforderungen, Schema des
    Ergebnisses, budgets byte-genau nach Art und Kennung aufsteigend ohne Doppel, kunden nach Projekt aufsteigend."""
    faelle = {p.name for p in (HIER / "faelle-auswertung").glob("*.json")}
    erwartet = {p.name for p in (HIER / "erwartet-auswertung").glob("*.json")}
    if not faelle:
        fehler.append("auswertung: keine Fälle in faelle-auswertung/")
    for name in sorted(faelle ^ erwartet):
        fehler.append(f"auswertung {name}: ohne Gegenstück")
    zahl, codes, arten = 0, set(), set()
    for name in sorted(faelle & erwartet):
        zahl += 1
        try:
            fall = streng((HIER / "faelle-auswertung" / name).read_text(encoding="utf-8"))
            text = (HIER / "erwartet-auswertung" / name).read_text(encoding="utf-8")
            erw = streng(text)
        except ValueError as e:
            fehler.append(f"auswertung {name}: {e}")
            continue
        if set(fall) != FALL_FELDER_A or fall["name"] + ".json" != name or set(erw) != {"code", "kosten"} \
                or set(fall["stand"]) - STAND_LAUF_OPTIONAL != STAND_LAUF or "A86" not in fall["anforderungen"]:
            fehler.append(f"auswertung {name}: Felder des Falls, des Stands oder der Erwartung, Name oder Anforderung falsch")
            continue
        if "konto-" in text:
            fehler.append(f"auswertung {name}: ein Ergebnis nennt ein Konto (S10)")
        codes.add(erw["code"])
        if erw["code"] is not None:
            if erw["code"] not in CODES_AUSWERTUNG or erw["kosten"] is not None:
                fehler.append(f"auswertung {name}: mit Code nur {sorted(CODES_AUSWERTUNG)} und kosten null")
            continue
        k = erw["kosten"]
        if p_auswertung is not None and not p_auswertung.is_valid(k):
            fehler.append(f"auswertung {name}: Ergebnis verletzt das Schema: {next(p_auswertung.iter_errors(k)).message}")
            continue
        if not isinstance(k, dict) or not isinstance(k.get("budgets"), list) or not isinstance(k.get("kunden"), dict):
            fehler.append(f"auswertung {name}: Ergebnis hat nicht die Form {{an, budgets, kunden}}")
            continue
        schluessel = [(str(b.get("art")).encode(), str(b.get("kennung")).encode()) for b in k["budgets"]]
        if schluessel != sorted(set(schluessel)):
            fehler.append(f"auswertung {name}: budgets nicht byte-genau nach Art und Kennung aufsteigend ohne Doppel")
        projekte = [p.encode() for p in k["kunden"]]
        if projekte != sorted(projekte):
            fehler.append(f"auswertung {name}: kunden nicht byte-genau nach Projekt aufsteigend")
        if (k.get("waehrung") is None) != (k.get("einheit") is None):
            fehler.append(f"auswertung {name}: waehrung und einheit nicht zugleich gesetzt oder zugleich null")
        arten.add("ohne Preise" if k.get("waehrung") is None else "mit Preisen")
    for c in sorted(CODES_AUSWERTUNG - codes) if zahl else []:
        fehler.append(f"auswertung: kein Fall für den Code {c}")
    for art in sorted({"mit Preisen", "ohne Preise"} - arten) if zahl else []:
        fehler.append(f"auswertung: kein Fall {art}")
    return zahl



# Grenze je Datei je Art und Ort (README Abschnitt 15.27; Vertrag wissensquellen 4.7): faelle-ausstehend/ und erwartet-ausstehend/. Die Fälle
# sind ausstehend, bis der Schlüssel wissensquellen.grenzen im Katalog steht; kein Rust-Test liest diese Ordner. Sonst gehört kein Fall dorthin.
FALL_FELDER_GR = {"name", "anforderungen", "beschreibung", "stand"}
CODES_GR = {"ebenen.wert_ungueltig"}
GR_ARTEN_P = {"dokumentablage", "fachportal", "git-repo", "markdown-vault", "planung", "tickets", "vektorindex", "wiki"}
GR_ZUGAENGE_P = {"git", "index", "mcp", "versionsverwaltung"}
GR_STEUER_P = {chr(c) for c in range(0x20)} | {chr(0x7F)}


def gr_wert_ok(wert):
    """Eigene Umsetzung der Form von wissensquellen.grenzen (README 15.27), ohne den Code des Generators."""
    def datei_max(x):
        return type(x) is int and 1024 <= x <= 16777216
    if type(wert) is not dict or set(wert) - {"arten", "orte"}:
        return False
    arten, orte = wert.get("arten", {}), wert.get("orte", [])
    if type(arten) is not dict or type(orte) is not list or len(orte) > 1024:
        return False
    if not all(a in GR_ARTEN_P and type(g) is dict and list(g) == ["datei_max"] and datei_max(g["datei_max"]) for a, g in arten.items()):
        return False
    paare = []
    for e in orte:
        if type(e) is not dict or set(e) != {"zugang", "ort", "datei_max"} or e["zugang"] not in GR_ZUGAENGE_P:
            return False
        o = e["ort"]
        if type(o) is not str or not o or len(o.encode("utf-8")) > 2048 or set(o) & GR_STEUER_P or not datei_max(e["datei_max"]):
            return False
        paare.append((e["zugang"], o))
    return len(set(paare)) == len(paare)


def pruefen_grenzen(fehler, p_gr):
    """Paarung, Felder, Codes (ein Fall je Code, dazu ein leeres und ein volles Ergebnis, ein Fall, in dem eine Gruppe oder der Nutzer einen
    Wert trägt), Anforderung Q23, Schema der Eingabe, Sortierung, kein Ort doppelt, und je Fall eine eigene Umsetzung: nur die Ebene firma zählt,
    ihr Wert muss die Form haben, und die Ausgabe trägt genau seine Einträge."""
    ordner = [HIER / "faelle-ausstehend", HIER / "erwartet-ausstehend"]
    if not ordner[0].exists() and not ordner[1].exists():
        return 0
    faelle = {p.name for p in ordner[0].glob("*")}
    erwartet = {p.name for p in ordner[1].glob("*")}
    for name in sorted(faelle ^ erwartet):
        fehler.append(f"ausstehend {name}: ohne Gegenstück")
    zahl, arten = 0, set()
    for name in sorted(faelle & erwartet):
        if not name.startswith("grenzen-") or not name.endswith(".json"):
            fehler.append(f"ausstehend {name}: nur Fälle der Grenze je Datei (grenzen-*.json) sind ausstehend")
            continue
        zahl += 1
        try:
            fall = streng((ordner[0] / name).read_text(encoding="utf-8"))
            text = (ordner[1] / name).read_text(encoding="utf-8")
            erw = streng(text)
        except ValueError as e:
            fehler.append(f"ausstehend {name}: {e}")
            continue
        if set(fall) != FALL_FELDER_GR or fall["name"] + ".json" != name or set(erw) != {"code", "grenzen"} \
                or set(fall["stand"]) - STAND_LAUF_OPTIONAL != STAND_LAUF or "Q23" not in fall["anforderungen"]:
            fehler.append(f"ausstehend {name}: Felder des Falls, des Stands oder der Erwartung, Anforderung Q23 oder Name falsch")
            continue
        if "konto-" in text:
            fehler.append(f"ausstehend {name}: ein Ergebnis nennt ein Konto (S10)")
        w = fall["stand"]["werte"]
        firma = w["firma"].get("wissensquellen.grenzen", {})
        # Eine Gruppe und ein Nutzer zählen nie: der erste Fall, in dem eine Ebene darunter einen Wert trägt, ist der Beleg dafür.
        if any("wissensquellen.grenzen" in x for x in list(w["gruppen"].values()) + list(w["nutzer"].values())):
            arten.add("unten")
        soll_gueltig = gr_wert_ok(firma)
        if erw["code"] is not None:
            arten.add(erw["code"])
            if erw["code"] not in CODES_GR or erw["grenzen"] is not None:
                fehler.append(f"ausstehend {name}: mit Code nur {sorted(CODES_GR)} und grenzen null")
            if soll_gueltig:
                fehler.append(f"ausstehend {name}: der Wert der Firma hat die Form, der Fall erwartet {erw['code']}")
            continue
        if not soll_gueltig:
            fehler.append(f"ausstehend {name}: der Wert der Firma verletzt die Form, der Fall erwartet kein Code")
            continue
        g = erw["grenzen"]
        if p_gr is not None and not p_gr.is_valid(g):
            fehler.append(f"ausstehend {name}: verletzt das Schema: {next(p_gr.iter_errors(g)).message}")
            continue
        arten.add("leer" if g == {"arten": {}, "orte": []} else "Wert")
        if list(g["arten"]) != sorted(g["arten"], key=lambda a: a.encode("utf-8")):
            fehler.append(f"ausstehend {name}: arten nicht nach dem Schlüssel sortiert")
        schluessel = [(e["zugang"].encode("utf-8"), e["ort"].encode("utf-8")) for e in g["orte"]]
        if schluessel != sorted(schluessel) or len(set(schluessel)) != len(schluessel):
            fehler.append(f"ausstehend {name}: orte nicht nach zugang und ort sortiert, oder ein Ort doppelt")
        if g["arten"] != (firma.get("arten", {}) if type(firma) is dict else {}):
            fehler.append(f"ausstehend {name}: arten weichen vom Wert der Firma ab")
        ist = sorted(((e["zugang"], e["ort"], e["datei_max"]) for e in g["orte"]), key=repr)
        soll = sorted(((e["zugang"], e["ort"], e["datei_max"]) for e in firma.get("orte", [])), key=repr)
        if ist != soll:
            fehler.append(f"ausstehend {name}: orte weichen vom Wert der Firma ab")
    for c in sorted((CODES_GR | {"leer", "Wert", "unten"}) - arten) if zahl else []:
        fehler.append(f"ausstehend: kein Fall für {c}")
    return zahl


# Vorschau einer Kandidatenfassung (README Abschnitt 15.28, A216): faelle-vorschau/ und erwartet-vorschau/.
CODES_VS = {"vorschau.nicht_befugt", "vorschau.anzahl", "vorschau.kontext_ungueltig", "vorschau.kandidat_ungueltig",
            "vorschau.veraltet", "vorschau.kandidat_anders"}
FALL_FELDER_VS = {"name", "anforderungen", "beschreibung", "aktiv", "kandidat", "wer", "bereich", "kontexte", "jetzt"}
WIRKUNGEN_VS = {"strenger", "lockerer", "geaendert"}
REGELN_VS = {"frei", "schnitt", "aus_strenger", "nur_firma", "fest", "vereinigung"}


def pruefen_vorschau(fehler):
    """Paarung, Felder, Codes (je Code mindestens ein Fall), ein Bericht ohne Konto, mit Prüfsummen aus 64 Hexzeichen, Kontexten aus
    der Frage (in der Reihenfolge, ohne die nicht einsehbaren), je Änderung ein anderer Wert nachher, eine Wirkung und eine Regel aus
    den festen Listen und eine Herkunft aus den drei Ebenen; ein Bericht, in dem die Fassungen gleich sind, hat keine Änderung."""
    faelle = {p.name for p in (HIER / "faelle-vorschau").glob("*.json")}
    erwartet = {p.name for p in (HIER / "erwartet-vorschau").glob("*.json")}
    if not faelle:
        fehler.append("vorschau: keine Fälle in faelle-vorschau/")
    for name in sorted(faelle ^ erwartet):
        fehler.append(f"vorschau {name}: ohne Gegenstück")
    zahl, codes = 0, set()
    for name in sorted(faelle & erwartet):
        zahl += 1
        try:
            fall = streng((HIER / "faelle-vorschau" / name).read_text(encoding="utf-8"))
            text = (HIER / "erwartet-vorschau" / name).read_text(encoding="utf-8")
            erw = streng(text)
        except ValueError as e:
            fehler.append(f"vorschau {name}: {e}")
            continue
        if not set(fall) <= FALL_FELDER_VS or not (FALL_FELDER_VS - {"jetzt"}) <= set(fall) or fall["name"] + ".json" != name \
                or erw.get("name") != fall["name"]:
            fehler.append(f"vorschau {name}: Felder des Falls oder Name falsch")
            continue
        if "konto-" in text or "konto-" in (HIER / "faelle-vorschau" / name).read_text(encoding="utf-8"):
            fehler.append(f"vorschau {name}: ein Konto steht im Fall oder im Ergebnis (S10)")
        if not (isinstance(fall["wer"], str) and re.match(r"^ps_[0-9a-f]{32}$", fall["wer"])):
            fehler.append(f"vorschau {name}: wer ist kein Pseudonym")
        if set(erw) - {"name"} not in ({"fehler"}, {"bericht"}, {"bericht", "anwenden"}):
            fehler.append(f"vorschau {name}: die Erwartung hat weder fehler noch bericht")
            continue
        if ("anwenden" in erw) != ("jetzt" in fall):
            fehler.append(f"vorschau {name}: anwenden und jetzt gehören zusammen")
        if "fehler" in erw:
            code = erw["fehler"].get("code")
            codes.add(code)
            if code not in CODES_VS:
                fehler.append(f"vorschau {name}: unbekannter Code {code}")
            continue
        codes.add(erw.get("anwenden"))
        b = erw["bericht"]
        if set(b) != {"aktiv", "kandidat", "nicht_einsehbar", "kontexte"} or not HEX64.match(b["aktiv"]) or not HEX64.match(b["kandidat"]):
            fehler.append(f"vorschau {name}: Felder oder Prüfsummen des Berichts falsch")
            continue
        if len(b["kontexte"]) + b["nicht_einsehbar"] != len(fall["kontexte"]):
            fehler.append(f"vorschau {name}: gezeigte und ausgelassene Kontexte ergeben nicht die gefragten")
        gefragt = iter(fall["kontexte"])
        for k in b["kontexte"]:
            if k["kontext"] not in gefragt:
                fehler.append(f"vorschau {name}: ein Kontext des Berichts steht nicht in der Frage oder nicht in ihrer Reihenfolge")
            if set(k) != {"kontext", "aenderungen"}:
                fehler.append(f"vorschau {name}: Felder eines Kontexts falsch")
                continue
            if b["aktiv"] == b["kandidat"] and k["aenderungen"]:
                fehler.append(f"vorschau {name}: gleiche Fassungen und doch eine Änderung")
            for a in k["aenderungen"]:
                if set(a) != {"schluessel", "vorher", "nachher", "wirkung", "regel"} or a["wirkung"] not in WIRKUNGEN_VS \
                        or a["regel"] not in REGELN_VS or a["vorher"]["wert"] == a["nachher"]["wert"]:
                    fehler.append(f"vorschau {name}: Änderung {a.get('schluessel')} falsch")
                    continue
                for seite in ("vorher", "nachher"):
                    h = a[seite]["herkunft"]
                    if not (h in ("firma", "nutzer") or re.match(r"^gruppe [a-z0-9][a-z0-9._-]{0,63}$", h)):
                        fehler.append(f"vorschau {name}: Herkunft {h} falsch")
    for c in sorted(CODES_VS - codes):
        fehler.append(f"vorschau: kein Fall für {c}")
    return zahl


def main():
    try:
        import jsonschema
        p_ebenen = jsonschema.Draft202012Validator(json.loads(SCHEMA.read_text(encoding="utf-8")))
        p_v2 = jsonschema.Draft202012Validator(json.loads(SCHEMA_V2.read_text(encoding="utf-8")))
        jsonschema.Draft202012Validator.check_schema(p_ebenen.schema)
        p_gate = jsonschema.Draft202012Validator({"$ref": "#/$defs/gate_regeldatei", "$defs": p_ebenen.schema["$defs"]})
        p_pflichten = jsonschema.Draft202012Validator({"$ref": "#/$defs/pflichtendatei", "$defs": p_ebenen.schema["$defs"]})
        p_inventar = jsonschema.Draft202012Validator({"$ref": "#/$defs/inventar", "$defs": p_ebenen.schema["$defs"]})
        p_preis = jsonschema.Draft202012Validator({"$ref": "#/$defs/kosten_preis", "$defs": p_ebenen.schema["$defs"]})
        p_mk = jsonschema.Draft202012Validator({"$ref": "#/$defs/modellklassen_wirksam", "$defs": p_ebenen.schema["$defs"]})
        p_mf = jsonschema.Draft202012Validator({"$ref": "#/$defs/modellfreigabe_wirksam", "$defs": p_ebenen.schema["$defs"]})
        p_auswertung = jsonschema.Draft202012Validator({"$ref": "#/$defs/kosten_auswertung", "$defs": p_ebenen.schema["$defs"]})
        p_gr = jsonschema.Draft202012Validator({"$ref": "#/$defs/grenzen_wirksam", "$defs": p_ebenen.schema["$defs"]})
    except ImportError:
        if "--ohne-schema" not in sys.argv[1:]:
            print("pruefen.py: das Modul jsonschema fehlt, das Schema wäre ungeprüft; Exit 2 "
                  "(mit --ohne-schema bewusst ohne Schema prüfen)", file=sys.stderr)
            return 2
        p_ebenen = p_v2 = p_gate = p_pflichten = p_inventar = p_preis = p_mk = p_mf = p_auswertung = p_gr = None
    fehler, zahl, schritte_zahl, nur_bau = [], 0, 0, 0
    faelle = {p.name for p in (HIER / "faelle").glob("*.json")}
    erwartet = {p.name for p in (HIER / "erwartet").glob("*.json")}
    for name in sorted(faelle ^ erwartet):
        fehler.append(f"{name}: ohne Gegenstück")

    def datei_pruefen(wo, datei, soll_gueltig):
        if p_ebenen is None:
            return
        ok = p_ebenen.is_valid(datei)
        if ok and datei.get("ebene") == "firma":
            ok = p_v2.is_valid(datei["einstellung"])
        if soll_gueltig and not ok:
            fehler.append(f"{wo}: Datei soll formgültig sein, Schema lehnt ab")
        if soll_gueltig is False and ok:
            fehler.append(f"{wo}: Schema nimmt an, erwartet Formfehler")

    for name in sorted(faelle & erwartet):
        zahl += 1
        try:
            fall = streng((HIER / "faelle" / name).read_text(encoding="utf-8"))
            erw = streng((HIER / "erwartet" / name).read_text(encoding="utf-8"))
        except ValueError as e:
            fehler.append(f"{name}: {e}")
            continue
        if set(fall) != FALL_FELDER or fall["name"] + ".json" != name:
            fehler.append(f"{name}: Felder des Falls oder Name falsch")
            continue
        if len(erw["schritte"]) != len(fall["schritte"]):
            fehler.append(f"{name}: Zahl der Ergebnisse passt nicht zu den Schritten")
            continue
        form_fehler_beim_laden = any(e.get("fehler") in SCHEMA_CODES or str(e.get("fehler")).startswith("einst.")
                                     for e in erw["schritte"])
        if not form_fehler_beim_laden:
            st = fall["stand"]
            datei_pruefen(f"{name} stand.firma", st["firma"], True)
            for platz, d in list(st.get("gruppen", {}).items()) + list(st.get("nutzer", {}).items()):
                datei_pruefen(f"{name} stand {platz}", d, True)
        for i, (s, e) in enumerate(zip(fall["schritte"], erw["schritte"])):
            schritte_zahl += 1
            wo = f"{name} Schritt {i}"
            if len(s) != 1 or next(iter(s)) not in ("zeige", "aendern"):
                fehler.append(f"{wo}: Schritt hat nicht genau zeige oder aendern")
                continue
            if "zeige" in s:
                if "fehler" in e:
                    if not gueltiger_code(e["fehler"]):
                        fehler.append(f"{wo}: unbekannter Code {e['fehler']}")
                    else:
                        nur_bau += 1
                    continue
                w = e["wirksam"]
                if p_v2 is not None and not p_v2.is_valid(w["einstellung"]):
                    fehler.append(f"{wo}: wirksame Einstellung verletzt Vertrag 2: {next(p_v2.iter_errors(w['einstellung'])).message}")
                for h in w["hinweise"]:
                    if h["code"] not in HINWEISE or h["ebene"] not in ("firma", "gruppe", "nutzer"):
                        fehler.append(f"{wo}: Hinweis falsch {h}")
                for h in w["herkunft"]:
                    if h["ebene"] not in ("firma", "gruppe", "nutzer"):
                        fehler.append(f"{wo}: Herkunft falsch {h}")
                continue
            a = s["aendern"]
            if set(a) != {"wer", "datei"}:
                fehler.append(f"{wo}: aendern hat nicht genau wer und datei")
            z = e["zeile"]
            if set(z) != ZEILE or not HEX64.match(z["neu"]) or (z["alt"] is not None and not HEX64.match(z["alt"])):
                fehler.append(f"{wo}: Zeile hat nicht die Form aus Vertrag 5, Abschnitt 6.6")
            if z["ergebnis"] != ("geaendert" if e["angenommen"] else "abgelehnt") or any(z[k] is not None for k in ("antrag", "pflicht", "zweiter")):
                fehler.append(f"{wo}: ergebnis, antrag, pflicht oder zweiter falsch")
            if not (isinstance(a["wer"], str) and re.match(r"^ps_[0-9a-f]{32}$", a["wer"])) or z["handelnd"] != a["wer"]:
                fehler.append(f"{wo}: wer ist kein Pseudonym oder nicht handelnd")
            if (z["code"] is None) != e["angenommen"] or z["code"] != e["code"]:
                fehler.append(f"{wo}: angenommen, code und Zeile widersprechen sich")
            if z["aktionsname"] != ("regel.geaendert" if e["angenommen"] else "regel.abgelehnt"):
                fehler.append(f"{wo}: aktionsname passt nicht")
            if e["angenommen"]:
                datei_pruefen(wo, a["datei"], True)
            elif not gueltiger_code(e["code"]):
                fehler.append(f"{wo}: unbekannter Code {e['code']}")
            elif e["code"] in SCHEMA_CODES or e["code"].startswith("einst."):
                datei_pruefen(wo, a["datei"], False)
            else:
                datei_pruefen(wo, a["datei"], True)
                nur_bau += 1
    zahl_setzen = pruefen_setzen(fehler)
    zahl_schreiben = pruefen_schreiben(fehler)
    zahl_vorgabe = pruefen_vorgabe(fehler)
    zahl_gate = pruefen_gate(fehler, p_gate)
    zahl_pi = pruefen_pflichten_inventar(fehler, p_pflichten, p_inventar, p_v2)
    zahl_kosten = pruefen_kosten(fehler, p_preis)
    zahl_mk = pruefen_modellklassen(fehler, p_mk)
    zahl_mf = pruefen_modellfreigabe(fehler, p_mf, p_mk)
    zahl_auswertung = pruefen_auswertung(fehler, p_auswertung)
    zahl_gr = pruefen_grenzen(fehler, p_gr)
    zahl_vorschau = pruefen_vorschau(fehler)
    print(f"{zahl} Fälle, {zahl_setzen} Fälle zu setzen und {zahl_schreiben} Fälle zum Schreibweg und {zahl_vorgabe} Fälle zur Firmenvorgabe "
          f"und {zahl_gate} Fälle zur Regeldatei des Gate und {zahl_kosten} Fälle zum Preis je Route und {zahl_mk} Fälle zu den Datenklassen je Modell und {zahl_mf} Fälle zur Freigabe je Modell und {zahl_auswertung} Fälle zur Kostenauswertung und {zahl_vorschau} Fälle zur Vorschau und "
          f"{zahl_pi} Fälle zu Pflichtendatei und Inventar und {zahl_gr} ausstehende Fälle zur Grenze je Datei, {schritte_zahl} Schritte, {len(fehler)} Fehler, "
          f"Schema {'geprüft' if p_ebenen else 'NICHT geprüft (--ohne-schema, jsonschema fehlt)'}; "
          f"{nur_bau} Ablehnungen erst mit dem Bau prüfbar (Bezug, Befugnis, Lockerung, Ladefehler)")
    for zeile in fehler:
        print(f"  FEHLER {zeile}")
    return 1 if fehler else 0


if __name__ == "__main__":
    sys.exit(main())
