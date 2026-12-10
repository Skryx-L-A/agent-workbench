"""Konfiguration des Laeufers: laden, `$ARBEIT`, `$HIER`, `$NUTZER`, `$DATEN`, `$XDG_RUNTIME_DIR`, `$HEIM_PASSWD` und `$PYTHON` einsetzen, pruefen, Einstellungsdatei des Drehbuchs bauen."""
from __future__ import annotations

import copy
import getpass
import json
import os
import pwd
import re
import stat
import sys
import time

PFLICHT = ("ziel", "bruecke", "modell", "fremd", "einstellungen", "protokoll", "kette_befehl", "datentor_befehl", "vault",
           "routen", "routen_klassen", "klassen", "harness", "kunde", "kunde2", "gateway", "erwartet", "start", "marker", "notiz_nk", "frage", "befehle", "prompts", "grenzen", "such_prozess", "modellwahl")


# Zug 2 des knappen Cloud-Laufs (das Buendel): Eingaben mit diesem Zeichen am Anfang fuehrt die CLI selbst in ihrer Shell aus, ohne Anfrage
# an das Modell. So bekommt das Modell keinen Auftrag, nach Zugangsdaten zu suchen; das Buendel laeuft trotzdem im Einschluss der Sitzung.
SHELL_EINGABE = "!"


class KonfigFehler(Exception):
    pass


def _setze(wert, ersatz):
    if isinstance(wert, str):
        for k, v in ersatz.items():
            wert = wert.replace(k, v)
        return wert
    if isinstance(wert, list):
        return [_setze(x, ersatz) for x in wert]
    if isinstance(wert, dict):
        return {k: _setze(v, ersatz) for k, v in wert.items()}
    return wert


def lade(pfad, hier, arbeit, nutzer=None):
    try:
        with open(pfad, encoding="utf-8") as f:
            k = json.load(f)
    except (OSError, ValueError) as e:
        raise KonfigFehler("Konfiguration nicht lesbar (%s)" % type(e).__name__)  # nie der Text der Ausnahme
    nutzer = nutzer or getpass.getuser()
    lauf = os.environ.get("XDG_RUNTIME_DIR") or "/run/user/%d" % os.getuid()  # Laufzeitordner des Nutzers (Bruecke: <lauf>/werkbank/)
    k = _setze(k, {"$ARBEIT": arbeit, "$HIER": hier, "$NUTZER": nutzer, "$DATEN": "/var/lib/werkbank/" + nutzer,
                   "$XDG_RUNTIME_DIR": lauf, "$UID": str(os.getuid()), "$PYTHON": sys.executable,
                   # Heim wie der Halter es bestimmt: Feld 6 des eigenen Eintrags in /etc/passwd; HOME gilt nicht (Halter-Vertrag, Ablage)
                   "$HEIM_PASSWD": pwd.getpwuid(os.getuid()).pw_dir})
    fehlt = [x for x in PFLICHT if x not in k]
    if fehlt:
        raise KonfigFehler("Schluessel fehlen: " + ", ".join(fehlt))
    if k["ziel"] not in ("attrappe", "echt"):
        raise KonfigFehler("ziel muss attrappe oder echt sein")
    if not isinstance(k["start"].get("cloud"), dict) or "modell" in k["start"]["cloud"]:
        # Entscheid des Betreibers, 29.11.2026: Modell und Effort der Cloud-Route kommen aus der Modellliste des Halters
        # (Abschnitt Modellliste unten, `ablauf.modellwahl_vorbereiten`), nie aus der Konfiguration.
        raise KonfigFehler("start.cloud.modell: das Modell der Cloud-Route waehlt der Laeufer aus der Modellliste des Halters")
    mk = k["modellwahl"]
    if not isinstance(mk, dict) or not isinstance(mk.get("heim"), str) or not os.path.isabs(mk["heim"]):
        raise KonfigFehler("modellwahl.heim fehlt oder ist kein absoluter Pfad")
    bv = k["prompts"].get("buendel")
    if bv is not None and not (isinstance(bv, str) and bv.startswith(SHELL_EINGABE)):
        # Zug 2 des knappen Cloud-Laufs ist eine Shell-Eingabe der CLI: Das Buendel geht nie als Auftrag an das Modell.
        raise KonfigFehler("prompts.buendel muss eine Shell-Eingabe der CLI sein (beginnt mit %s)" % SHELL_EINGABE)
    pl = k.get("copilot", {}).get("platzhalter")
    if isinstance(pl, dict):  # der Platzhalter steht nicht als Text in der Datei: Vorsatz, Unterstrich und n Nullen
        k["copilot"]["platzhalter"] = pl["vorsatz"] + "_" + "0" * int(pl["nullen"])
    routen_harnesse = [r.get("harness") for r in k["start"].values() if isinstance(r, dict)]
    mcp_werkzeug_pruefen(k["modell"].get("mcp_werkzeug") if isinstance(k["modell"], dict) else None, routen_harnesse)
    k["vault"] = os.path.realpath(k["vault"])
    k["nutzer"] = nutzer
    return k


MCP_ALT = "alt:"  # Vorsatz eines Textes in `modell.mcp_werkzeug`: der alte Name fuer alle Harnesses, nur noch geduldet
MCP_EIGENER_NAME = ("pi", "opencode")  # Harnesses, deren Name nie der von copilot ist; fuer sie gilt kein Text


def _mcp_alt_name(wert):
    """Der Name in einem Text `alt: <name>`, sonst None."""
    if isinstance(wert, str) and wert.startswith(MCP_ALT) and wert[len(MCP_ALT):].strip():
        return wert[len(MCP_ALT):].strip()
    return None


def mcp_werkzeug_pruefen(wert, routen_harnesse=()):
    """`modell.mcp_werkzeug`: ein Objekt Harness -> Name mit genau `HARNESSE` als Schluesseln.
    Jeder Harness zeigt dem Modell das Suchwerkzeug unter eigenem Namen (copilot `such-mcp-brain_suche`, pi `mcp__such_mcp__brain_suche`,
    opencode `such-mcp_brain_suche`); die Modell-Attrappe einer Route ruft den Namen des Harness dieser Route.
    Ein Text ist nur noch geduldet, wenn er mit `alt:` vermerkt ist (`alt: <name>`), und nur, solange keine Route in `routen_harnesse`
    pi oder opencode nennt: Ein Text gaebe dort den Namen von copilot weiter, und S5 fiele ohne klaren Hinweis.
    alt: Ein Text ohne Vermerk galt als ein Name fuer alle Harnesses."""
    if isinstance(wert, dict) and sorted(wert) == sorted(HARNESSE) and all(isinstance(v, str) and v for v in wert.values()):
        return
    if isinstance(wert, str):
        if _mcp_alt_name(wert) is None:
            raise KonfigFehler("modell.mcp_werkzeug: ein Text ist nur als 'alt: <name>' geduldet; sonst ein Objekt mit je einem Namen fuer %s"
                               % ", ".join(HARNESSE))
        eigen = sorted(set(routen_harnesse) & set(MCP_EIGENER_NAME))
        if eigen:
            raise KonfigFehler("modell.mcp_werkzeug: ein Text gilt nicht fuer %s; dort braucht es ein Objekt mit je einem Namen fuer %s"
                               % (", ".join(eigen), ", ".join(HARNESSE)))
        return
    raise KonfigFehler("modell.mcp_werkzeug muss ein Objekt mit je einem Namen fuer %s sein" % ", ".join(HARNESSE))


def mcp_werkzeug(wert, harness):
    """Name des Suchwerkzeugs, den das Modell bei `harness` sieht (`wert` wie `modell.mcp_werkzeug`, siehe `mcp_werkzeug_pruefen`).
    Ein Text `alt: <name>` gibt keinen Namen fuer pi und opencode."""
    mcp_werkzeug_pruefen(wert, (harness,))
    if isinstance(wert, str):
        return _mcp_alt_name(wert)
    if harness not in wert:
        raise KonfigFehler("modell.mcp_werkzeug nennt keinen Namen fuer den Harness der Route")
    return wert[harness]


def mcp_namen(wert):
    """Harness -> Name fuer jeden Harness, der einen Namen hat (fuer die Attrappe der Bruecke); ein Text `alt: <name>` nennt nur copilot."""
    mcp_werkzeug_pruefen(wert)
    return {h: mcp_werkzeug(wert, h) for h in HARNESSE if not (isinstance(wert, str) and h in MCP_EIGENER_NAME)}


def unter(wurzel, pfad):
    """Wahr, wenn `pfad` (aufgeloest) unter `wurzel` liegt. Schutz vor Schreibzugriffen ausserhalb der Testinstallation."""
    w, p = os.path.realpath(wurzel), os.path.realpath(pfad)
    return p == w or p.startswith(w + os.sep)


def _grundstellung(k):
    cloud, lokal = k["routen"]["cloud"], k["routen"]["lokal"]
    lokale_route = {"schluessel": lokal, "art": "lokal", "klasse": k["routen_klassen"]["lokal"]}
    cloud_route = {"schluessel": cloud, "art": "cloud", "klasse": k["routen_klassen"]["cloud"]}
    if k["ziel"] == "attrappe" and k["gateway"].get("url"):  # Ziel und Modell der Route (Vertrag 2): die Pruefinstanz liest sie hier
        lokale_route.update({"ziel": k["gateway"]["url"] + "/v1", "modell": k["start"]["lokal"]["modell"]})
    if k["ziel"] == "attrappe" and k["start"]["cloud"].get("modell"):
        # Startwahl der Seite nennt das Modell jeder Route; ohne Eintrag bietet die Seite nur "auto". Seit dem 29.11.2026 ist es das Modell
        # der Modellwahl (`ablauf.modellwahl_vorbereiten`), nicht mehr ein Wert der Konfiguration.
        cloud_route["modell"] = k["start"]["cloud"]["modell"]
    if k["ziel"] == "attrappe":
        # Ziel des Halters der Cloud-Route (Vertrag modellwahl, Abschnitt 1, "Ort"; 29.11.2026: eine Liste je Ziel): die Hosts aus
        # `netzziele` als gebundene Netzziele; unter dem ersten legt `attrappe_liste_legen` die Liste der Attrappe ab.
        cloud_route["netzziele"] = [{"host": h, "port": 443, "zugriff": "kopf-einsetzen", "schluessel": True,
                                     "pfade": [{"methode": "GET", "pfad": "/models"}]} for h in k.get("netzziele") or []]
    return {
        "fassung": 1,
        "klassen": list(k["klassen"]),
        "vorgabestufe": k["klassen"][-1],
        "routen": [cloud_route, lokale_route],
        "kunden": [{"schluessel": k["kunde"], "erlaubt": [lokal], "verboten": []},
                   {"schluessel": k["kunde2"], "erlaubt": [], "verboten": []}],
        "kundendaten_an_cloud": {"vorgabe": "nie", "freigaben": []},
    }


def einstellungen_datei(k, variante="basis", basis=None):
    """Einstellungsdatei nach Vertrag 2 fuer den Aufbau aus Drehbuch Abschnitt 2, oder eine Variante davon.

    `basis`: Cloud-Route (Art cloud, Klasse aus `routen_klassen`), lokale Route (Art lokal), Kunde 1 mit `erlaubt` lokale
    Route, Kunde 2 ohne Freigabe. Ist `basis` angegeben (die vorhandene Datei der Testinstallation), geht die Variante von ihr
    aus; so bleiben ihre uebrigen Felder erhalten.
    `cloud_kundendaten`: Gegenprobe von S3. Die Cloud-Route hat die hoechste Klasse, und Kunde 1 darf die Route. Ohne die zweite
    Aenderung stuende `route-fuer-kunde-nicht-erlaubt` (D10) vor `kundendaten-an-cloud` (D11); siehe README.
    `ks_lokal`: Gegenprobe von S5. Kunde 2 darf die lokale Route.
    """
    cloud, lokal = k["routen"]["cloud"], k["routen"]["lokal"]
    d = copy.deepcopy(basis) if basis is not None else _grundstellung(k)
    route = {r["schluessel"]: r for r in d["routen"]}
    kunde = {x["schluessel"]: x for x in d["kunden"]}
    if variante == "cloud_kundendaten":
        route[cloud]["klasse"] = k["klassen"][-1]
        kunde[k["kunde"]]["erlaubt"] = sorted(set(kunde[k["kunde"]].get("erlaubt", [])) | {lokal, cloud})
    elif variante == "ks_lokal":
        kunde[k["kunde2"]]["erlaubt"] = sorted(set(kunde[k["kunde2"]].get("erlaubt", [])) | {lokal})
    elif variante != "basis":
        raise KonfigFehler("unbekannte Variante " + variante)
    return d


def pruefe_aufbau(k, d):
    """Gibt eine Liste von Abweichungen der Einstellungsdatei vom Aufbau des Drehbuchs (leer: stimmt)."""
    soll = _grundstellung(k)
    ab = []
    if d.get("klassen") != soll["klassen"]:
        ab.append("klassen")
    route = {r.get("schluessel"): r for r in d.get("routen", [])}
    for r in soll["routen"]:
        if route.get(r["schluessel"], {}).get("klasse") != r["klasse"] or route.get(r["schluessel"], {}).get("art") != r["art"]:
            ab.append("route " + r["schluessel"])
    kunde = {x.get("schluessel"): x for x in d.get("kunden", [])}
    for x in soll["kunden"]:
        if sorted(kunde.get(x["schluessel"], {}).get("erlaubt", ["?"])) != sorted(x["erlaubt"]):
            ab.append("kunde " + x["schluessel"])
    if d.get("kundendaten_an_cloud", {}).get("freigaben") != []:
        ab.append("freigaben")
    return ab


def vorgabe_fuer_tor(einst):
    """Einstellungsdatei als Vorgabe des Tors (Vertrag 3, Abschnitt 2): ohne das Feld `fassung`."""
    return {k: v for k, v in einst.items() if k != "fassung"}

# === Modellliste des Halters und Modell-Hosts (Entscheid des Orchestrators nach der Vorgabe des Betreibers vom 28.11.2026, Modelle erkennen) ====
# Der Leser steht in diesem Modul, weil das Paket nur die Module aus rust/paket/ubuntu-26.04-x64/lieferumfang.txt liefert.
# Modellwahl der Cloud-Route im Laeufer (Entscheid des Betreibers, 29.11.2026) und die Modell-Hosts des Halters.
#
# Der Leser setzt die Regeln des Vertrags `rust/spec/modellwahl` um, wie der gemeinsame Leser des Crates `modellwahl` (`lib.rs`,
# `datei.rs`). Der Vertrag bleibt die einzige Quelle; `test_modellwahl.py` laesst alle Faelle von `rust/spec/modellwahl/faelle/` durch
# diesen Leser laufen und vergleicht mit `erwartet/`. Nur Standardbibliothek.
#
# - `lesen` liest eine Liste aus Bytes (strenges JSON: kein doppelter Schluessel, nichts nach dem Wert, keine Kommazahl als Ganzzahl,
#   kein BOM, Tiefe hoechstens 127) und prueft Schema und Regeln der Abschnitte 1 und 2. Eine ungueltige Liste ist `None`.
# - `copilot_lesen` liest die Liste, die der Halter fuer ein Ziel ablegt: `<heim>/.local/state/agent-workbench/halter/modellwahl/
#   copilot-<ziel>.json`, eine Datei je Ziel (Entscheid des Orchestrators, 29.11.2026; alt: `copilot-copilot.json` fuer alle Ziele). Der Name
#   des Ziels folgt `ziel_gilt`. Der Ordner `modellwahl` ist ein Ordner der eigenen Kennung mit genau 0700 und kein Verweis; die Datei ist eine regulaere Datei der
#   eigenen Kennung mit genau 0600, geoeffnet ohne einem Verweis zu folgen und ohne zu blockieren. Jeder andere Zustand ist `None`.
# - `copilot_liste` ist die Liste der Route (`modellwahl::copilot_liste`): Ziele der Route sind ihre gebundenen Netzziele (`route_ziele`).
#   Mit genau einem Ziel dessen Datei; mit mehreren die eine Liste unter ihnen, die `gemessen` und frisch ist. Kein Ziel, oder bei mehreren
#   keine oder mehr als eine solche Liste, ist `None` ("nicht geprueft").
# - `lage` ist die Regel "waehlbar" (Abschnitt 4) mit der Hoechstdauer 24 h und einer Liste aus der Zukunft; ein Name mit `auto` als
#   eigenem Glied ist nie waehlbar (`fuehrt_auto`, Entscheid des Orchestrators, 29.11.2026). `entscheiden` ist Abschnitt 5 (nur fuer den
#   Falltest; der Laeufer bricht in jeder Lage ausser 5 ab), `wahl_der_werkbank` ist Weg (b).
# - `waehle` ist die Wahl des Laeufers: festes Modell der Route, sonst Weg (b), der erste waehlbare Eintrag; Effort der erste Wert
#   aus `efforts`, den die Grenze erlaubt, sonst `none`.
# - `modell_hosts` liest die Modell-Hosts aus `/etc/werkbank/halter.json`: die Ziele mit `erststart_antwortform`.

LISTE_FASSUNG = 1  # Fassung der Modellliste (Vertrag modellwahl)
HOECHSTDAUER_MS = 86_400_000
MODELLE_MAX = 200
NAME_MAX = 128
TEIL_MAX = 19
TRENNER = "._:/@+-"
TOKEN_PRAEFIXE = ("gho_", "ghu_", "ghp_", "ghs_", "ghr_", "github_pat_", "sk-")
WOERTER = ("token", "secret", "key", "session", "credential")
ANBIETER_COPILOT = "copilot"
ANBIETER_LOKAL = "wb-lokal"
MODELL_AUTO = "auto"  # ueberlaesst die Wahl der CLI (`--model auto`, `POST /auto`); kein Name mit ihm als Glied ist waehlbar
CODE_UNGUELTIG = "modellwahl.liste_ungueltig"
TIEFE_MAX = 127
ZEIT_MAX = 9_007_199_254_740_991
VERWORFEN_MAX = 1_000_000
SCHLUESSEL = ("fassung", "harness", "anbieter", "quelle", "stand", "grund", "gemessen_ms", "verworfen", "abgeschnitten", "modelle")
SCHLUESSEL_EINTRAG = ("modell", "verfuegbar", "grund", "efforts")
HARNESSE = ("copilot", "pi", "opencode")
QUELLE_HALTER = "halter-get-models"
QUELLEN = (QUELLE_HALTER, "lokal-v1-models", "lokal-api-tags")
GRUENDE_LISTE = ("keine_messung", "quelle_nicht_erreichbar", "antwort_ungueltig", "nicht_berechtigt")
GRUENDE_EINTRAG = ("policy_fehlt", "policy_disabled", "policy_anderer", "picker_aus", "picker_fehlt", "kein_chat")
EFFORT_WERTE = ("none", "off", "minimal", "low", "medium", "high", "xhigh", "max")
WERTE = {"copilot": ("none", "minimal", "low", "medium", "high", "xhigh", "max"),
         "opencode": ("none", "minimal", "low", "medium", "high", "xhigh", "max"),
         "pi": ("off", "minimal", "low", "medium", "high", "xhigh", "max")}
NEUTRAL = {"copilot": "none", "pi": "off"}
ANBIETER = {"copilot": ANBIETER_COPILOT, "pi": ANBIETER_LOKAL, "opencode": ANBIETER_LOKAL}
ANBIETER_MUSTER = re.compile(r"[a-z0-9][a-z0-9._-]{0,63}")
NAME_MUSTER = re.compile(r"[A-Za-z0-9._:/@+-]{1,128}")
TRENNER_MUSTER = re.compile(r"[._:/@+-]")

# Ort der Liste von copilot (datei.rs): Ebenen unter dem Heim, die letzte ist der Ordner der Listen
ORDNER = (".local", "state", "agent-workbench", "halter", "modellwahl")
DATEI_MAX = 262_144
ZULETZT_ENDE = ".zuletzt"  # Ende der Datei "zuletzt angefragt" des Halters; ein Name eines Ziels endet nie so
ZIEL_MUSTER = re.compile(r"[a-z0-9][a-z0-9._-]{0,63}")
ZIEL_TRENNER = re.compile(r"[._-]")

# Lagen der Regel "waehlbar" (Abschnitt 4), in der Reihenfolge der Regel
NICHT_GEPRUEFT, KEINE_WAEHLBAR, MODELL_NICHT_WAEHLBAR, EFFORT_NICHT_WAEHLBAR, WAEHLBAR = (
    "nicht_geprueft", "keine_waehlbar", "modell_nicht_waehlbar", "effort_nicht_waehlbar", "waehlbar")
LAGE_NUMMER = {NICHT_GEPRUEFT: 1, KEINE_WAEHLBAR: 2, MODELL_NICHT_WAEHLBAR: 3, EFFORT_NICHT_WAEHLBAR: 4, WAEHLBAR: 5}

# Codes des Laeufers (Voraussetzung, Exit 3) und ihre festen Saetze: ohne Modellnamen, ohne Pfad, ohne Konto, ohne Token
CODE_NICHT_GEPRUEFT = "modellwahl.nicht_geprueft"
CODE_KEINE_WAEHLBAR = "modellwahl.keine_waehlbar"
CODE_MODELL_NICHT_WAEHLBAR = "modellwahl.modell_nicht_waehlbar"
CODES = (CODE_NICHT_GEPRUEFT, CODE_KEINE_WAEHLBAR, CODE_MODELL_NICHT_WAEHLBAR)
SAETZE = {
    CODE_NICHT_GEPRUEFT: "Die Modellliste fehlt oder gilt als nicht geprueft. Der Halter misst sie nach der Anmeldung; danach den "
                         "Probelauf erneut starten.",
    CODE_KEINE_WAEHLBAR: "Das Konto bietet kein waehlbares Modell. Ein Konto mit einem freigeschalteten Modell nutzen; danach den "
                         "Probelauf erneut starten.",
    CODE_MODELL_NICHT_WAEHLBAR: "Das feste Modell der Cloud-Route ist mit diesem Konto nicht waehlbar. Ein Konto nutzen, das dieses "
                                "Modell freischaltet, oder das Modell der Route von den Admins aendern lassen.",
}


# --- strenges JSON ------------------------------------------------------------------------------------------------------
class _Kommazahl(float):
    """Eine Zahl mit Punkt oder Exponent: nie eine Ganzzahl (der Leser des Crates `einstellungen` haelt `1` und `1.0` auseinander)."""


def _doppelt(paare):
    d = {}
    for k, v in paare:
        if k in d:
            raise ValueError("doppelter Schluessel")
        d[k] = v
    return d


def _kein_wert(_text):
    raise ValueError("kein JSON-Wert")


def _tiefe_gilt(w, tiefe=0):
    """Wahr, wenn Listen und Objekte hoechstens TIEFE_MAX tief geschachtelt sind (wie `einstellungen::json`)."""
    stapel = [(w, tiefe)]
    while stapel:
        x, t = stapel.pop()
        if isinstance(x, (dict, list)):
            if t >= TIEFE_MAX:
                return False
            stapel.extend((y, t + 1) for y in (x.values() if isinstance(x, dict) else x))
    return True


def json_lesen(roh):
    """Ein JSON-Wert aus Bytes nach den Regeln des strengen Lesers, sonst ValueError."""
    if roh.startswith(b"\xef\xbb\xbf"):
        raise ValueError("BOM")
    w = json.loads(roh.decode("utf-8"), object_pairs_hook=_doppelt, parse_float=_Kommazahl, parse_constant=_kein_wert)
    if not _tiefe_gilt(w):
        raise ValueError("zu tief")
    return w


def _ganzzahl(w):
    """Die Ganzzahl eines Werts oder None (kein Wahrheitswert, keine Kommazahl, nur i64)."""
    if isinstance(w, bool) or not isinstance(w, int) or isinstance(w, _Kommazahl):
        return None
    return w if -(2 ** 63) <= w < 2 ** 63 else None


# --- Liste (Abschnitte 1 und 2) ---------------------------------------------------------------------------------------
def name_gilt(name):
    """Namensregel (Abschnitt 2): Form von `modell` (Vertrag 1), kein Token-Anfang, keines der Woerter, kein Teil ueber 19 Zeichen."""
    if not isinstance(name, str) or not NAME_MUSTER.fullmatch(name):
        return False
    klein = name.lower()
    if klein.startswith(TOKEN_PRAEFIXE) or any(w in klein for w in WOERTER):
        return False
    return all(len(t) <= TEIL_MAX for t in TRENNER_MUSTER.split(name))


def _genau(w, namen):
    """Das Objekt, wenn es genau die Schluessel `namen` hat, sonst None."""
    return w if isinstance(w, dict) and set(w) == set(namen) else None


def _fest(w, liste):
    return w if isinstance(w, str) and w in liste else None


def _grund_passt(harness, verfuegbar, grund):
    copilot = harness == "copilot"
    if verfuegbar == "ja":
        return grund is None
    if verfuegbar == "nein" and grund in ("policy_disabled", "policy_anderer", "picker_aus"):
        return copilot
    if verfuegbar == "nicht_geprueft" and grund in ("policy_fehlt", "picker_fehlt"):
        return copilot
    if verfuegbar == "nein" and grund == "kein_chat":
        return not copilot
    return False


def _eintrag(w):
    e = _genau(w, SCHLUESSEL_EINTRAG)
    if e is None or not isinstance(e["modell"], str) or _fest(e["verfuegbar"], ("ja", "nein", "nicht_geprueft")) is None:
        return None
    if e["grund"] is not None and _fest(e["grund"], GRUENDE_EINTRAG) is None:
        return None
    ef = e["efforts"]
    if ef is not None and (not isinstance(ef, list) or any(_fest(x, EFFORT_WERTE) is None for x in ef)):
        return None
    return {"modell": e["modell"], "verfuegbar": e["verfuegbar"], "grund": e["grund"], "efforts": None if ef is None else list(ef)}


def aus_wert(w):
    """Die Liste eines JSON-Werts als Dict, oder None, wenn sie Schema oder Regeln verletzt (`modellwahl.liste_ungueltig`)."""
    f = _genau(w, SCHLUESSEL)
    if f is None or _ganzzahl(f["fassung"]) != LISTE_FASSUNG:
        return None
    harness = _fest(f["harness"], HARNESSE)
    anbieter = f["anbieter"]
    quelle = _fest(f["quelle"], QUELLEN)
    stand = _fest(f["stand"], ("gemessen", "nicht_geprueft"))
    if harness is None or not isinstance(anbieter, str) or not ANBIETER_MUSTER.fullmatch(anbieter) or quelle is None or stand is None:
        return None
    grund = f["grund"]
    if grund is not None and _fest(grund, GRUENDE_LISTE) is None:
        return None
    gemessen = f["gemessen_ms"]
    if gemessen is not None:
        gemessen = _ganzzahl(gemessen)
        if gemessen is None or not 0 <= gemessen <= ZEIT_MAX:
            return None
    verworfen = _ganzzahl(f["verworfen"])
    if verworfen is None or not 0 <= verworfen <= VERWORFEN_MAX:
        return None
    if not isinstance(f["abgeschnitten"], bool) or not isinstance(f["modelle"], list) or len(f["modelle"]) > MODELLE_MAX:
        return None
    modelle = [_eintrag(x) for x in f["modelle"]]
    if any(e is None for e in modelle):
        return None
    liste = {"harness": harness, "anbieter": anbieter, "quelle": quelle, "stand": stand, "grund": grund, "gemessen_ms": gemessen,
             "verworfen": verworfen, "abgeschnitten": f["abgeschnitten"], "modelle": modelle}
    return liste if _regeln_gelten(liste) else None


def _regeln_gelten(l_):
    """Die Regeln von Abschnitt 1 neben dem Schema (wie `regeln_gelten` des Crates)."""
    h = l_["harness"]
    if (l_["quelle"] == QUELLE_HALTER) != (h == "copilot"):
        return False
    if l_["stand"] == "gemessen":
        if l_["grund"] is not None or l_["gemessen_ms"] is None:
            return False
    elif l_["modelle"] or l_["grund"] is None or (l_["grund"] == "keine_messung") != (l_["gemessen_ms"] is None):
        return False
    werte = WERTE[h]
    gesehen = set()
    for e in l_["modelle"]:
        if not name_gilt(e["modell"]) or e["modell"] in gesehen or not _grund_passt(h, e["verfuegbar"], e["grund"]):
            return False
        gesehen.add(e["modell"])
        if e["efforts"] is not None:
            if any(x not in werte for x in e["efforts"]):
                return False
            stellen = [werte.index(x) for x in e["efforts"]]
            if any(a >= b for a, b in zip(stellen, stellen[1:])):
                return False
    return True


def lesen(roh):
    """Eine Liste aus Bytes, oder None fuer jede Abweichung (fail closed: der Leser behandelt sie wie `nicht_geprueft`)."""
    try:
        return aus_wert(json_lesen(roh))
    except (ValueError, UnicodeDecodeError, RecursionError):
        return None


# --- Datei des Halters (datei.rs) --------------------------------------------------------------------------------------
def ziel_gilt(ziel):
    """Wahr, wenn der Name `ziel` eines Ziels des Halters in einem Dateinamen stehen darf (Vertrag modellwahl, Abschnitt 1, "Ort"; wie
    `datei::ziel_gilt`): Form `[a-z0-9][a-z0-9._-]{0,63}`, kein `..`, nicht auf `.zuletzt` endend, nicht tokenaehnlich (Anfang aus
    TOKEN_PRAEFIXE, Wort aus WOERTER, Teil zwischen `.`, `_`, `-` laenger als TEIL_MAX)."""
    return (isinstance(ziel, str) and ZIEL_MUSTER.fullmatch(ziel) is not None and ".." not in ziel
            and not ziel.endswith(ZULETZT_ENDE) and not any(ziel.startswith(p) for p in TOKEN_PRAEFIXE)
            and not any(w in ziel for w in WOERTER) and all(len(t) <= TEIL_MAX for t in ZIEL_TRENNER.split(ziel)))


def datei(ziel):
    """Die Datei der Liste des Ziels (`copilot-<ziel>.json`), None, wenn der Name `ziel_gilt` verletzt."""
    return "%s-%s.json" % (ANBIETER_COPILOT, ziel) if ziel_gilt(ziel) else None


def copilot_pfad(heim, ziel):
    """Der Pfad der Liste des Ziels `ziel` unter `heim`, None, wenn der Name `ziel_gilt` verletzt."""
    d = datei(ziel)
    return os.path.join(heim, *ORDNER, d) if d else None


def route_finden(einst, schluessel):
    """Die Route `schluessel` der Einstellungsdatei als Dict, oder None."""
    for r in (einst or {}).get("routen", []) if isinstance(einst, dict) else []:
        if isinstance(r, dict) and r.get("schluessel") == schluessel:
            return r
    return None


def route_ziele(route):
    """Die Ziele des Halters fuer `route` (wie `datei::route_ziele`): der Host jedes gebundenen Netzziels (`zugriff` `kopf-einsetzen`,
    `schluessel` wahr, keine Unterdomaene `*.`), in der Reihenfolge der Route, jeder einmal. Ein Eintrag anderer Form zaehlt nicht."""
    ziele = []
    netz = route.get("netzziele") if isinstance(route, dict) else None
    for z in netz if isinstance(netz, list) else []:
        if (isinstance(z, dict) and z.get("zugriff") == "kopf-einsetzen" and z.get("schluessel") is True
                and isinstance(z.get("host"), str) and not z["host"].startswith("*.") and z["host"] not in ziele):
            ziele.append(z["host"])
    return ziele


def ordner_gilt(st, uid):
    return stat.S_ISDIR(st.st_mode) and st.st_uid == uid and stat.S_IMODE(st.st_mode) == 0o700


def datei_gilt(st, uid):
    return stat.S_ISREG(st.st_mode) and st.st_uid == uid and stat.S_IMODE(st.st_mode) == 0o600


def copilot_lesen(heim, ziel, uid=None):
    """Die Liste von copilot des Ziels `ziel` unter `heim` fuer die Kennung `uid` (Vorgabe: die eigene), oder None fuer "nicht
    geprueft" (auch fuer einen Namen, der `ziel_gilt` verletzt)."""
    name = datei(ziel)
    if name is None:
        return None
    uid = os.getuid() if uid is None else uid
    oflags = os.O_RDONLY | os.O_DIRECTORY | getattr(os, "O_CLOEXEC", 0)
    try:
        oben = os.open(os.path.join(heim, *ORDNER[:4]), oflags)
    except OSError:
        return None
    try:
        try:
            d = os.open(ORDNER[4], oflags | os.O_NOFOLLOW, dir_fd=oben)
        except OSError:
            return None
        try:
            if not ordner_gilt(os.fstat(d), uid):
                return None
            try:
                fd = os.open(name, os.O_RDONLY | os.O_NOFOLLOW | os.O_NONBLOCK | getattr(os, "O_NOCTTY", 0) | getattr(os, "O_CLOEXEC", 0),
                             dir_fd=d)
            except OSError:
                return None
            try:
                if not datei_gilt(os.fstat(fd), uid):
                    return None
                teile, n = [], 0
                while n <= DATEI_MAX:
                    b = os.read(fd, DATEI_MAX + 1 - n)
                    if not b:
                        break
                    teile.append(b)
                    n += len(b)
            except OSError:
                return None
            finally:
                os.close(fd)
        finally:
            os.close(d)
    finally:
        os.close(oben)
    if n > DATEI_MAX:
        return None
    liste = lesen(b"".join(teile))
    if liste is None or liste["harness"] != "copilot" or liste["anbieter"] != ANBIETER_COPILOT:
        return None
    return liste


def copilot_liste(einst, route, heim, jetzt_ms, uid=None):
    """Die Liste von copilot fuer die Route `route` der Einstellungsdatei (wie `modellwahl::copilot_liste`; Entscheid des Orchestrators,
    29.11.2026: eine Liste je Ziel). Mit genau einem Ziel der Route (`route_ziele`) dessen Datei; mit mehreren die eine Liste unter
    ihnen, die `gemessen` ist und hoechstens HOECHSTDAUER_MS vor `jetzt_ms` und nicht danach gemessen wurde. Kein Ziel, oder bei
    mehreren keine oder mehr als eine solche Liste, ist None: ohne eindeutiges Ziel keine Wahl."""
    ziele = route_ziele(route_finden(einst, route))
    if len(ziele) == 1:
        return copilot_lesen(heim, ziele[0], uid)
    gilt = [l_ for l_ in (copilot_lesen(heim, z, uid) for z in ziele)
            if l_ is not None and l_["stand"] == "gemessen" and frisch(l_, jetzt_ms)]
    return gilt[0] if len(gilt) == 1 else None


# --- Regel "waehlbar" (Abschnitt 4) und Abschnitt 5 -------------------------------------------------------------------
def eintrag(liste, modell):
    return next((e for e in liste["modelle"] if e["modell"] == modell), None)


def frisch(liste, jetzt_ms):
    """Wahr, wenn `liste` hoechstens HOECHSTDAUER_MS vor `jetzt_ms` und nicht danach gemessen wurde."""
    t = liste["gemessen_ms"]
    return t is not None and t <= jetzt_ms and jetzt_ms - t <= HOECHSTDAUER_MS


def lage(liste, harness, modell, effort, jetzt_ms):
    """Die Lage nach Abschnitt 4 fuer einen Start mit `harness`, `modell` (None ohne Modell) und dem weitergegebenen `effort`."""
    if liste is None or liste["harness"] != harness or ANBIETER.get(harness) != liste["anbieter"] or liste["stand"] != "gemessen":
        return NICHT_GEPRUEFT
    if not frisch(liste, jetzt_ms):
        return NICHT_GEPRUEFT
    if not any(traegt(e) for e in liste["modelle"]):
        return KEINE_WAEHLBAR
    e = eintrag(liste, modell) if modell is not None else None
    if e is None or not traegt(e):
        return MODELL_NICHT_WAEHLBAR
    if effort is not None and effort != NEUTRAL.get(harness) and (e["efforts"] is None or effort not in e["efforts"]):
        return EFFORT_NICHT_WAEHLBAR
    return WAEHLBAR


def fuehrt_auto(modell):
    """Wahr, wenn `modell` MODELL_AUTO als eigenes Glied fuehrt, in jeder Schreibweise (wie `modellwahl::fuehrt_auto`): ein Glied ist der
    Text zwischen zwei Trennern aus TRENNER oder an einem Ende. `auto`, `gpt-5.6-luna-free-auto`, `a.auto.b` fuehren es; `autopilot` nicht
    (Vertrag modellwahl, Abschnitt 4; Entscheid des Orchestrators, 29.11.2026)."""
    return any(t.lower() == MODELL_AUTO for t in TRENNER_MUSTER.split(modell))


def traegt(e):
    """Wahr, wenn der Eintrag `e` gewaehlt werden kann: `verfuegbar` `ja` und sein Name fuehrt MODELL_AUTO nicht (Abschnitt 4)."""
    return e["verfuegbar"] == "ja" and not fuehrt_auto(e["modell"])


def wahl_der_werkbank(liste, harness, route_modell, effort, jetzt_ms):
    """Weg (b) von Abschnitt 5 (wie `modellwahl::wahl_der_werkbank`): der erste Eintrag der Liste, dessen Start mit `harness` und `effort`
    zu `jetzt_ms` waehlbar ist; mit `route_modell` zaehlt nur dieses. None heisst "kein waehlbares Modell". Nie ein Name mit `auto`."""
    if liste is None:
        return None
    return next((e["modell"] for e in liste["modelle"] if (route_modell is None or route_modell == e["modell"])
                 and lage(liste, harness, e["modell"], effort, jetzt_ms) == WAEHLBAR), None)


WORKER_CODE = {NICHT_GEPRUEFT: "lauf.modellwahl_nicht_geprueft", KEINE_WAEHLBAR: "lauf.modell_nicht_waehlbar",
               MODELL_NICHT_WAEHLBAR: "lauf.modell_nicht_waehlbar", EFFORT_NICHT_WAEHLBAR: "lauf.effort_nicht_waehlbar"}


def entscheiden(lage_, worker, modell, route_modell, grenze):
    """Abschnitt 5 in den Worten von `erwartet/`; nur der Falltest braucht ihn (der Laeufer startet nie mit einem Rueckfall)."""
    if worker:
        if lage_ == WAEHLBAR:
            return {"ergebnis": "start"}
        return {"ergebnis": "abbruch", "exit": 69, "code": WORKER_CODE[lage_]}
    if modell is None or lage_ == WAEHLBAR:
        return {"ergebnis": "start"}
    return {"ergebnis": "rueckfall", "weg": "neutraler_effort" if grenze else "ohne_effort",
            "modell": route_modell if route_modell is not None else modell, "hinweis": "modellwahl." + lage_}


# Regel "tragfaehig" (Abschnitt 5, Nachtrag; Entscheid des Orchestrators, 01.12.2026, Pruefrunde, Fund 3)
KEIN_WAEHLBARES_MODELL = "modellwahl.kein_waehlbares_modell"
COPILOT_OHNE_OPTION = "medium"  # den Effort, den copilot selbst sendet, wenn der Start keinen weitergibt (Vertrag 1)


def a_tragfaehig(harness):
    """Weg (a) traegt nach der festen Tabelle von Abschnitt 5 (wie `modellwahl::a_tragfaehig`): `copilot` nein, `pi` und `opencode` ja."""
    return harness in ("pi", "opencode")


def effort_des_rueckfalls(harness, weg):
    """Der Effort, den die Regel "waehlbar" beim Start auf `weg` sieht (wie `modellwahl::effort_des_rueckfalls`): `ohne_effort` bei
    `copilot` `medium`, sonst keiner; `neutraler_effort` der neutrale Effort des Harness."""
    if weg == "ohne_effort":
        return COPILOT_OHNE_OPTION if harness == "copilot" else None
    return NEUTRAL.get(harness)


def tragfaehig(entscheid, start_modell, liste, harness, route_modell, jetzt_ms):
    """Die Regel "tragfaehig" fuer den Entscheid von `entscheiden` (wie `modellwahl::tragfaehig`; nur der Falltest braucht sie). Ein
    Rueckfall nimmt Weg (a), wenn die Tabelle fuer `harness` traegt und weder `start_modell` noch das Modell des Rueckfalls `auto` als
    eigenes Glied fuehrt; sonst Weg (b), nie in Lage 1 (Hinweis `modellwahl.nicht_geprueft`): `wahl_der_werkbank` mit dem Effort
    des Rueckfalls und mit `route_modell` nur diesem Modell; sonst Ende mit dem Hinweis der Lage als Grund. Jeder andere Entscheid
    geht unveraendert durch. Die Pruefung nach Stufe 18 von Vertrag 1 ist nicht Sache des Lesers."""
    if entscheid["ergebnis"] != "rueckfall":
        return entscheid
    weg, modell, hinweis = entscheid["weg"], entscheid["modell"], entscheid["hinweis"]
    ohne_wahl = (start_modell is not None and fuehrt_auto(start_modell)) or fuehrt_auto(modell)
    if a_tragfaehig(harness) and not ohne_wahl:
        return entscheid
    wahl = None
    if hinweis != "modellwahl." + NICHT_GEPRUEFT:
        wahl = wahl_der_werkbank(liste, harness, route_modell, effort_des_rueckfalls(harness, weg), jetzt_ms)
    if wahl is None:
        return {"ergebnis": "ende", "code": KEIN_WAEHLBARES_MODELL, "grund": hinweis}
    return {"ergebnis": "rueckfall", "weg": weg, "modell": wahl, "hinweis": hinweis, "wahl": "werkbank"}


# --- Wahl des Laeufers --------------------------------------------------------------------------------------------------
def erlaubte_efforts(einst, harness, klasse, modell):
    """Die erlaubten Efforts nach Vertrag 2, Block `effort`: None, wenn kein Eintrag passt (kein Effort waehlbar); sonst die Werte des
    Harness, die in jedem passenden Eintrag stehen, in der Reihenfolge des Harness."""
    grenzen = ((einst or {}).get("effort") or {}).get("grenzen") if isinstance(einst, dict) else None
    if not isinstance(grenzen, list):
        return None
    passend = []
    for g in grenzen:
        if not isinstance(g, dict) or g.get("harness") != harness:
            continue
        if "klasse" in g and g["klasse"] != klasse:
            continue
        if "modell" in g and g["modell"] != modell:
            continue
        if modell == "auto" and "modell" in g and g["modell"] != "auto":
            continue
        passend.append(g)
    if not passend:
        return None
    return [w for w in WERTE.get(harness, ()) if all(isinstance(g.get("erlaubt"), list) and w in g["erlaubt"] for g in passend)]


def route_lesen(einst, schluessel):
    """(festes Modell oder None, Klasse oder None) der Route `schluessel` aus der Einstellungsdatei."""
    for r in (einst or {}).get("routen", []) if isinstance(einst, dict) else []:
        if isinstance(r, dict) and r.get("schluessel") == schluessel:
            m = r.get("modell")
            return (m if isinstance(m, str) else None), r.get("klasse")
    return None, None


def waehle(liste, einst, route, jetzt_ms):
    """Die Wahl fuer die Cloud-Route `route` (Harness copilot). Gibt ein Dict: `code` (None oder ein Code aus CODES), `lage` (1 bis 5),
    `modell`, `effort` (der gewaehlte Wert, nie None bei Erfolg), `effort_start` (der Wert fuer das Feld `effort` der Startdatei: None, wenn
    keine Grenze passt; "Lauf starten" gibt dann den Rueckfall `none` weiter, Vertrag 1), `quelle` (`route` oder `liste`), `eintrag`
    (Stelle in der Liste, ab 1)."""
    route_modell, klasse = route_lesen(einst, route)
    aus = {"code": None, "lage": None, "modell": None, "effort": None, "effort_start": None, "quelle": None, "eintrag": None}
    if route_modell is not None:
        l_ = lage(liste, "copilot", route_modell, None, jetzt_ms)
        if l_ != WAEHLBAR:
            return dict(aus, code="modellwahl." + l_, lage=LAGE_NUMMER[l_])
        modell, aus["quelle"] = route_modell, "route"
    else:
        l_ = lage(liste, "copilot", None, None, jetzt_ms)
        if l_ in (NICHT_GEPRUEFT, KEINE_WAEHLBAR):
            return dict(aus, code="modellwahl." + l_, lage=LAGE_NUMMER[l_])
        # Weg (b): der erste waehlbare Eintrag, nie ein Name mit `auto` (nach Lage 2 gibt es einen)
        modell, aus["quelle"] = wahl_der_werkbank(liste, "copilot", None, None, jetzt_ms), "liste"
    e = eintrag(liste, modell)
    erlaubt = erlaubte_efforts(einst, "copilot", klasse, modell)
    if erlaubt is None:
        effort, effort_start = NEUTRAL["copilot"], None
    else:
        effort = next((x for x in (e["efforts"] or []) if x in erlaubt), NEUTRAL["copilot"])
        effort_start = effort
    l_ = lage(liste, "copilot", modell, effort, jetzt_ms)
    if l_ != WAEHLBAR:  # nach der Regel oben nie: `none` ist neutral, jeder andere Wert steht in `efforts` (Test: Lage 4 tritt nie ein)
        return dict(aus, code="modellwahl." + l_, lage=LAGE_NUMMER[l_])
    return dict(aus, lage=5, modell=modell, effort=effort, effort_start=effort_start, eintrag=liste["modelle"].index(e) + 1)


def jetzt_ms():
    return int(time.time() * 1000)


# --- Modell-Hosts des Halters (Teil 2) --------------------------------------------------------------------------------
HOSTS_FEST = ("api.business.githubcopilot.com", "api.individual.githubcopilot.com")
HOST_MUSTER = re.compile(r"[A-Za-z0-9.:-]{1,253}")
HALTER_KONFIG_MAX = 1_048_576


def modell_hosts(pfad, fest=HOSTS_FEST):
    """(Hosts, Quelle): die Hosts der Ziele in `halter.json` mit gesetztem `erststart_antwortform` (dieselbe Schalterlogik wie der
    Halter, Vertrag `halter` 2.3a), in der Reihenfolge der Datei, ohne Doppel; Quelle `halter`. Ist die Datei nicht lesbar, kein
    gueltiges JSON, nicht Fassung 1, ohne Objekt `ziele`, mit einem Ziel ohne gueltigen Host oder ohne ein Ziel mit Schalter, gilt die
    feste Liste `fest`; Quelle `fest`."""
    rueck = (list(fest), "fest")
    if not pfad:
        return rueck
    try:
        fd = os.open(pfad, os.O_RDONLY | os.O_NONBLOCK | getattr(os, "O_NOCTTY", 0))
        try:
            if not stat.S_ISREG(os.fstat(fd).st_mode):
                return rueck
            roh = os.read(fd, HALTER_KONFIG_MAX + 1)
        finally:
            os.close(fd)
        if len(roh) > HALTER_KONFIG_MAX:
            return rueck
        d = json_lesen(roh)
    except (OSError, ValueError, UnicodeDecodeError, RecursionError):
        return rueck
    if not isinstance(d, dict) or _ganzzahl(d.get("fassung")) != 1 or not isinstance(d.get("ziele"), dict):
        return rueck
    hosts = []
    for z in d["ziele"].values():
        if not isinstance(z, dict) or not isinstance(z.get("host"), str) or not HOST_MUSTER.fullmatch(z["host"]):
            return rueck
        schalter = z.get("erststart_antwortform")
        if schalter is None:
            continue
        if not isinstance(schalter, list) or not schalter:
            return rueck
        if z["host"] not in hosts:
            hosts.append(z["host"])
    return (hosts, "halter") if hosts else rueck


# --- Testinstallation: Liste der Attrappe -----------------------------------------------------------------------------
def attrappe_liste_legen(heim, ziel_name, vorlage, jetzt):
    """Legt gegen die Attrappe die Liste der Vorlage mit `gemessen_ms` = `jetzt` als Liste des Ziels `ziel_name` an den Ort des Halters,
    wenn dort noch keine Datei liegt (Ordner 0700, Datei 0600; die Attrappe steht fuer den Halter, der nach der Anmeldung misst). Gibt
    wahr, wenn sie gelegt wurde; falsch auch fuer einen Namen, der `ziel_gilt` verletzt."""
    ziel = copilot_pfad(heim, ziel_name)
    if ziel is None or os.path.lexists(ziel):
        return False
    with open(vorlage, "rb") as f:
        d = json_lesen(f.read())
    d["gemessen_ms"] = jetzt
    ordner = os.path.dirname(ziel)
    os.makedirs(ordner, mode=0o700, exist_ok=True)
    os.chmod(ordner, 0o700)
    fd = os.open(ziel, os.O_WRONLY | os.O_CREAT | os.O_EXCL | os.O_NOFOLLOW, 0o600)
    with os.fdopen(fd, "w", encoding="utf-8") as f:
        json.dump(d, f)
    os.chmod(ziel, 0o600)
    return True
