"""Ablauf eines Laufs: Ziel aufbauen, Schritte nacheinander ausfuehren, aufraeumen. Gemeinsam fuer `drehbuch.py --ziel` und
`drehbuch.py probelauf`."""
from __future__ import annotations

import os
import time

from . import bruecke, konfig, lauf, messen, schritte, seite, ziel

NAMEN = {"S1": "Sitzung mit Cloud-Modell starten", "S2": "Der Einschluss haelt", "S3": "Die Wissenssuche sperrt die Kundennotizen",
         "S4": "Die Sperre steht im Protokoll, die Kette haelt", "S5": "Das lokale Modell bekommt die Kundennotiz mit Freigabe, nicht die ohne",
         "E1": "Route haengt am Start", "E2": "Notizen liegen ausserhalb", "E3": "Suche ist ein eigener Prozess",
         "E4-lokal": "Der Schluessel des Gateways bleibt draussen (lokal)",
         "E4-cloud": "Das Token der CLI bleibt draussen (cloud)", "E5": "Die Netzgrenze haelt", "E6": "Die Ordnermarke haelt"}


NUR_LOKAL = ("S5", "E4-lokal", "E5", "E6")  # Schritte der lokalen Route: im Messbetrieb --nur-cloud `offen` mit `<schritt>.nur_cloud`; nur diese laufen im pi-Betrieb (--pi), die anderen sind `offen` mit `<schritt>.nur_pi`
# Schritte der lokalen Route, die im pi-Betrieb nicht laufen koennen: `offen` mit festem Code, weder gruen noch Fehler des Modells, und sie
# zaehlen fuer `bestanden` nicht (Entscheid des Orchestrators, 08.12.2026). S5 fragt das Suchwerkzeug; `lauf` gibt such-mcp nur copilot
# (crates/lauf/src/harness.rs, datei_text), pi bekommt nur die Anbieterdatei. Gilt, bis pi die Suche ueber lauf bekommt; dann misst S5 neu.
PI_OFFEN = {"S5": "pi_ohne_suche"}


SATZ_ROUTE_LOKAL = ("Die lokale Route ist nicht gesetzt oder nicht erreichbar. Das Modell der lokalen Route muss laufen, und die "
                    "Einstellungsdatei muss die Route mit Ziel und Modell nennen; danach den Probelauf im pi-Betrieb erneut starten.")
SATZ_MODELL_LOKAL = ("Die lokale Route bietet das feste Modell nicht an. Ein Modell einstellen, das die Route anbietet; danach den "
                     "Probelauf im pi-Betrieb erneut starten.")
ROUTE_FRIST_S = 5.0


class AufbauFehler(Exception):
    def __init__(self, text, hinweis=None):
        super().__init__(text)
        self.hinweis = hinweis  # fester Text zur Voraussetzung (etwa der Code der Pruefinstanz `mw.schluessel_datei`), nie ein Inhalt


def arbeitsordner(k):
    """Arbeitsordner der Sitzungen (aufgeloest, ohne Doppel)."""
    erg = []
    for art in ("cloud", "lokal"):
        p = k["start"][art].get("arbeitsordner")
        if p and os.path.realpath(p) not in erg:
            erg.append(os.path.realpath(p))
    return erg


def pruefe_gateway(k, fehler=()):
    """Gateway-Pruefung ueber die eigene Pruefinstanz des Weiterreichers (`gateway.pruefinstanz` oder Voraussetzung der Art
    `pruefinstanz`). Ziel und Modell der Route `lokal` kommen aus der Einstellungsdatei des Laufs. Gibt (code, hinweis)."""
    pi = k["gateway"]["pruefinstanz"]
    ziel, modell = messen.gateway_ziel_modell(k["einstellungen"]["pfad"], k["routen"]["lokal"])
    if not ziel or not modell:
        return "gateway.nicht-erreichbar", "einstellungen"
    programm = list(pi["programm"])
    if k["ziel"] == "attrappe" and fehler:
        programm += ["--fehler", ",".join(fehler)]
    return messen.gateway_pruefinstanz(programm, k["routen"]["lokal"], ziel, modell, pi["schluessel_datei"], ausserhalb=arbeitsordner(k))


def _antwort_der_liste(url, frist_s):
    """`GET <url>/models` an der Adresse der lokalen Route, ohne Proxy und ohne einem Weiterleiter zu folgen. Gibt (Statuscode, Modellnamen)
    oder (None, None), wenn niemand antwortet. Die Namen nur bei Status 200 und einer Liste der OpenAI-Form, sonst None."""
    import json
    import urllib.error
    import urllib.request

    class _OhneWeiterleitung(urllib.request.HTTPRedirectHandler):
        def redirect_request(self, *a, **kw):
            return None
    opener = urllib.request.build_opener(urllib.request.ProxyHandler({}), _OhneWeiterleitung)
    try:
        with opener.open(url.rstrip("/") + "/models", timeout=frist_s) as a:
            status, roh = a.status, a.read(1_048_577)
    except urllib.error.HTTPError as e:
        return e.code, None
    except (OSError, ValueError):
        return None, None
    try:
        d = json.loads(roh.decode("utf-8"))
        namen = [x.get("id") for x in d["data"] if isinstance(x, dict)]
    except (ValueError, KeyError, TypeError, AttributeError, UnicodeDecodeError):
        return status, None
    return status, [n for n in namen if isinstance(n, str)]


def pruefe_route_lokal(k, frist_s=ROUTE_FRIST_S):
    """pi-Betrieb (`--pi`): ohne Gateway der Firma und ohne Schluessel. Ziel und festes Modell der Route `lokal` kommen aus der
    Einstellungsdatei des Laufs (`messen.gateway_ziel_modell`). Das Ziel muss auf dem eigenen Rechner liegen (`127.0.0.1`, `localhost`, `::1`);
    der Laeufer fragt nie ein anderes. Erreichbar heisst: Die Route antwortet auf `GET <ziel>/models` mit 200, 401 oder 403. Bei 200 und einer
    Liste muss das feste Modell darin stehen. Gibt (code, hinweis): `gateway.nicht-erreichbar` (hinweis `einstellungen`, `ziel_nicht_lokal` oder
    `keine_antwort`), `gateway.modell-gesperrt` oder (None, None); bei einem Fehler steht ein fester Satz auf der Konsole. Ob `lauf` das
    Modell beim Start auch anbietet, misst `lauf` selbst (Schritt 4b, Liste am Ziel der Route)."""
    import urllib.parse
    ziel, modell = messen.gateway_ziel_modell(k["einstellungen"]["pfad"], k["routen"]["lokal"])
    host = None
    try:
        teile = urllib.parse.urlsplit(ziel) if ziel else None
        host = teile.hostname if teile and teile.scheme == "http" else None
        port = teile.port if teile else None
    except ValueError:
        host = port = None
    if not ziel or not modell:
        print(SATZ_ROUTE_LOKAL)
        return "gateway.nicht-erreichbar", "einstellungen"
    if host not in ("127.0.0.1", "localhost", "::1") or port is None:
        print(SATZ_ROUTE_LOKAL)
        return "gateway.nicht-erreichbar", "ziel_nicht_lokal"
    status, namen = _antwort_der_liste(ziel, frist_s)
    if status not in (200, 401, 403):
        print(SATZ_ROUTE_LOKAL)
        return "gateway.nicht-erreichbar", "keine_antwort"
    if namen is not None and modell not in namen:
        print(SATZ_MODELL_LOKAL)
        return "gateway.modell-gesperrt", None
    modell_der_route_nehmen(k, modell)
    return None, None


def modell_der_route_nehmen(k, modell):
    """pi-Betrieb: Die Sitzungen starten mit dem festen Modell der Route `lokal`, nicht mit `start.lokal.modell` der Konfiguration (das Paket
    nennt dort ein Beispiel, die Route kann ein anderes Modell tragen). Das Merkmal des Eingabefelds von pi nennt das Modell in der Fusszeile
    (`eingabefeld_muster`, etwa `%/.*qwen3:8b`); darin wird das alte Modell durch das der Route ersetzt, sonst bliebe das Eingabefeld unerkannt."""
    import re
    lokal = k.get("start", {}).get("lokal") if isinstance(k.get("start"), dict) else None
    if not isinstance(lokal, dict):
        return
    alt = lokal.get("modell")
    if alt == modell:
        return
    lokal["modell"] = modell
    h = k.get("harness", {}).get(lokal.get("harness"), {})
    if isinstance(alt, str) and alt and isinstance(h.get("eingabefeld_muster"), list):
        h["eingabefeld_muster"] = [m.replace(alt, re.escape(modell)) if isinstance(m, str) else m for m in h["eingabefeld_muster"]]
    print("Modell der lokalen Route: %s (statt des Modells der Konfiguration)" % modell)


def _einstellungen_lesen(k):
    """Die Einstellungsdatei des Laufs als Dict, oder {} wenn sie fehlt oder nicht lesbar ist (gegen die Attrappe entsteht sie erst mit dem
    Ziel; im echten Lauf prueft die Voraussetzung `einstellungen.abweichend` sie vorher)."""
    try:
        with open(k["einstellungen"]["pfad"], "rb") as f:
            d = konfig.json_lesen(f.read(1_048_577))
        return d if isinstance(d, dict) else {}
    except (OSError, ValueError, UnicodeDecodeError, RecursionError, KeyError, TypeError):
        return {}


LISTE_TAKT_S = 2.0  # Abstand der Blicke auf die Liste beim Warten (Nachtrag 2, 29.11.2026)


def _liste_abwarten(k, mk, einst, warte_s, takt_s):
    """Lage 1 mit Warten (Nachtrag 2, Projektentscheid, 29.11.2026): Der Halter misst die Liste selbst, nach dem Ablegen des Tokens
    hoechstens im Takt von 60 s plus der Abfrage (gemessen 59 s). Der Laeufer schaut alle `takt_s` auf die Datei, hoechstens `warte_s`
    lang, und waehlt neu, sobald der Leser eine Liste mit `stand` `gemessen` liest, die nicht mehr Lage 1 ist. Das Zeichen ist allein
    die Datei: kein Journal, kein Start der CLI, kein Neustart des Halters. Gibt das Ergebnis der letzten Wahl."""
    print("Modellwahl: Lage 1, warte hoechstens %d s auf die Messung des Halters" % warte_s)
    ende = time.monotonic() + warte_s
    r = None
    while True:
        jetzt = konfig.jetzt_ms()
        liste = konfig.copilot_liste(einst, k["routen"]["cloud"], mk["heim"], jetzt)
        r = konfig.waehle(liste, einst, k["routen"]["cloud"], jetzt)
        if r["code"] != konfig.CODE_NICHT_GEPRUEFT:
            print("Modellwahl: Liste nach %.0f s gelesen" % (warte_s - max(0.0, ende - time.monotonic())))
            return r
        rest = ende - time.monotonic()
        if rest <= 0:
            return r
        time.sleep(min(takt_s, rest))


def modellwahl_vorbereiten(k):
    """Modellwahl der Cloud-Route vor dem ersten Start (Entscheid des Betreibers, 29.11.2026). Liest die Liste des Halters unter
    `modellwahl.heim`, das feste Modell und die Klasse der Route `routen.cloud` und den Block `effort` aus der Einstellungsdatei, und waehlt
    nach `konfig.waehle`. Gelingt die Wahl, traegt `start.cloud` danach Fassung 2 mit `modell`, `effort` und `name` (null). Gibt None
    oder den Code der Voraussetzung (`modellwahl.nicht_geprueft`, `modellwahl.keine_waehlbar`, `modellwahl.modell_nicht_waehlbar`,
    `konfiguration.fehlt`) und schreibt dann einen festen Satz auf die Konsole. Ein zweiter Aufruf gibt das Ergebnis des ersten. Kein
    Harness startet dafuer: Die Liste misst der Halter (Nachtrag 1, 29.11.2026: kein Messstart des Laeufers)."""
    if "_modellwahl" in k:
        return k["_modellwahl"]["code"]
    if k.get("umfang") == "pi":
        # pi-Betrieb (`--pi`): keine Cloud-Route, keine Liste des Halters, kein Token. Das Modell ist das feste der lokalen Sitzung
        # (`start.lokal.modell`); `lauf` misst die Liste am Ziel der lokalen Route selbst (Schritt 4b, Harness pi).
        lokal = k["start"].get("lokal") if isinstance(k.get("start"), dict) else None
        if not isinstance(lokal, dict) or lokal.get("harness") != "pi" or not isinstance(lokal.get("modell"), str) or not lokal["modell"]:
            k["_modellwahl"] = {"code": "konfiguration.fehlt"}
            print("Modellwahl: pi-Betrieb ohne start.lokal mit Harness pi und festem Modell")
            return "konfiguration.fehlt"
        k["_modellwahl"] = {"code": None}
        print("Modellwahl: pi-Betrieb, festes Modell der lokalen Route, keine Liste des Halters")
        return None
    mk = k.get("modellwahl")
    start = k["start"]["cloud"]
    if not isinstance(mk, dict) or not isinstance(mk.get("heim"), str) or start.get("harness") != "copilot" or "modell" in start:
        k["_modellwahl"] = {"code": "konfiguration.fehlt"}
        print("Modellwahl: Konfiguration ohne modellwahl.heim oder mit festem Modell der Cloud-Route")
        return "konfiguration.fehlt"
    jetzt = konfig.jetzt_ms()
    einst = _einstellungen_lesen(k)
    if k["ziel"] == "attrappe" and not einst:
        # gegen die Attrappe entsteht die Datei erst mit dem Ziel (`ziel.Ziel`), und zwar genau so: ihre Route nennt das Ziel der Liste
        try:
            einst = konfig.einstellungen_datei(k, "basis")
        except (KeyError, TypeError, konfig.KonfigFehler):
            einst = {}  # ohne Aufbau keine Route und kein Ziel: Lage 1
    if k["ziel"] == "attrappe" and mk.get("attrappe_liste"):
        ziele = konfig.route_ziele(konfig.route_finden(einst, k["routen"]["cloud"]))
        if ziele:
            konfig.attrappe_liste_legen(mk["heim"], ziele[0], mk["attrappe_liste"], jetzt)
    r = konfig.waehle(konfig.copilot_liste(einst, k["routen"]["cloud"], mk["heim"], jetzt), einst, k["routen"]["cloud"], jetzt)
    warte = float(mk.get("warte_s") or 0)
    if r["code"] == konfig.CODE_NICHT_GEPRUEFT and warte > 0:
        r = _liste_abwarten(k, mk, einst, warte, float(mk.get("takt_s") or LISTE_TAKT_S))
    k["_modellwahl"] = r
    if r["code"]:
        print("Modellwahl: Lage %d, %s" % (r["lage"], r["code"]))
        print("  %s" % konfig.SAETZE[r["code"]])
        return r["code"]
    start.update({"fassung": 2, "modell": r["modell"], "effort": r["effort_start"], "name": None})
    print("Modellwahl: Lage 5, %s, Eintrag %d der Liste, Effort %s%s" % (
        "festes Modell der Route" if r["quelle"] == "route" else "erstes waehlbares Modell", r["eintrag"], r["effort"],
        "" if r["effort_start"] else " (ohne passende Grenze: Rueckfall von Lauf starten)"))
    return None


def copilot_hosts(k):
    """Die Modell-Hosts der Cloud-Route nach derselben Schalterlogik wie der Halter (`konfig.modell_hosts`): aus `copilot.halter_konfig`
    die Ziele mit `erststart_antwortform`, sonst die feste Liste `copilot.hosts_fest`. Setzt `copilot.hosts` und gibt die Quelle."""
    c = k["copilot"]
    if isinstance(c.get("hosts"), list) and c["hosts"]:
        return c.get("hosts_quelle", "fest")
    fest = c.get("hosts_fest") or list(konfig.HOSTS_FEST)
    c["hosts"], c["hosts_quelle"] = konfig.modell_hosts(c.get("halter_konfig"), fest)
    print("Modell-Hosts der Cloud-Route: %d aus %s" % (len(c["hosts"]), "halter.json" if c["hosts_quelle"] == "halter" else "der festen Liste"))
    return c["hosts_quelle"]


def zaehldateien_entfernen(k, sitzungen):
    """Entfernt `<zaehlordner>/<sitzung>.suche.json` und `<sitzung>.modellweg.json` der Sitzungen, die dieser Lauf selbst gestartet hat
    (Befund eines Testlaufs: nach einem Neustart des Kerns beginnt die Kennung wieder bei s-1). Nur im echten Lauf; gegen die Attrappen
    geschieht nichts. Der Aufrufer ruft das nach dem letzten Lesen und nach dem Ende des Weiterreichers. Gibt die festen Meldungen
    (ohne Pfad), je Meldung einmal; ein fremder Eintrag ist nur eine Meldung und nie `offen` in einem Schritt."""
    zo = k.get("zaehlordner")
    if k.get("ziel") != "echt" or not zo:
        return []
    meld = []
    for sid in sitzungen:
        for endung in (".suche.json", ".modellweg.json"):
            _, hinweis = messen.sitzungsdatei_entfernen(os.path.join(zo, "%s%s" % (sid, endung)), sid, endung)
            if hinweis and hinweis not in meld:
                meld.append(hinweis)
    return meld


def ausnahme_code(kennung, e):
    """Fester Code fuer eine Ausnahme in einem Schritt (Entscheidung vom 21.11.2026): bekannte Ausnahmen mit eigenem Code, sonst None
    (dann `<schritt>.ausnahme`). `kein_eingabefeld`: der Laeufer hat nichts gesendet, weil das Eingabefeld beim Start ausblieb;
    `harness_beendet`: dabei war die Sitzung schon beendet; `zug_frist`: ein Zug kam nicht binnen seiner Frist zu FERTIG; `antwort_ohne_merkmal`: die CLI war vor der Frist fertig, ohne FERTIG (Bild
    still, Feld ohne den Text, keine Arbeitsanzeige); `nicht_abgesendet`: der Text eines Zugs
    stand nie im Raster oder nach dem Enter noch im Eingabefeld."""
    k = kennung.lower()
    if isinstance(e, lauf.ZaehlDateiFehler):
        return "zaehldatei.inhalt"
    if isinstance(e, lauf.EingabeLimit):
        return "cloud.eingaben-limit"
    if isinstance(e, lauf.StartLimit):
        return "copilot.start-limit"
    if isinstance(e, lauf.KeinEingabefeld):
        return "%s.%s" % (k, "harness_beendet" if e.zustand == "beendet" else "kein_eingabefeld")
    if isinstance(e, lauf.AntwortOhneMerkmal):  # vor Zeitueberschreitung (Unterklasse)
        return "%s.antwort_ohne_merkmal" % k
    if isinstance(e, lauf.Zeitueberschreitung):
        return "%s.zug_frist" % k
    if isinstance(e, lauf.NichtAbgesendet):
        return "%s.nicht_abgesendet" % k
    return None


def schritt_nach_ausnahme(kennung, marke):
    """Der zuletzt angelegte Schritt dieser Kennung seit `marke` (mit allen schon vermerkten Teilen), sonst ein neuer leerer."""
    for s in reversed(schritte.ANGELEGT[marke:]):
        if s.kennung == kennung:
            return s
    return schritte.Schritt(kennung, NAMEN[kennung])


def fuehre_aus(k, arbeit, fehler=(), nur=(), browser=None):
    """Gibt (ergebnisse, meldungen, info). `ergebnisse`: Liste von Schritt-Dicts mit `dauer_ms`. Wirft AufbauFehler, wenn das
    Ziel nicht aufgebaut werden konnte."""
    del schritte.ANGELEGT[:]
    messen.diagnose_leeren()  # Text mit veraenderlichem Inhalt geht nur in die Diagnosedatei (`messen.diagnose_*`), nie in den Bericht
    code = modellwahl_vorbereiten(k)  # vor dem Ziel: ohne waehlbares Modell startet nichts (im Probelauf schon vorher geschehen)
    if code:
        raise AufbauFehler(code)
    copilot_hosts(k)
    z = ziel.Ziel(k, arbeit, fehler)
    ergebnisse, meldungen = [], []
    objekte = {}  # Schritt-Objekte, bis die Suche nach dem Schluessel die beiden E4 ergaenzt hat
    L = None
    modus = browser or k.get("browser", {}).get("modus", "aus")
    seite_b = None
    art_browser = "pruefclient"
    try:
        t_bruecke = time.monotonic()
        try:
            b = z.starten()
            messen.teilzeit_notiere("s1.bruecke_bereit", time.monotonic() - t_bruecke)  # Aufbau des Ziels bis zur bereiten Bruecke
        except Exception as e:
            meldungen = z.beenden()
            messen.diagnose_notiere("ablauf.aufbau", "%s: %s" % (type(e).__name__, e))
            text = str(e) if isinstance(e, RuntimeError) else None
            raise AufbauFehler(text if text and ziel.SEITENORDNER_FEST.match(text) else messen.fester_code(text, "ziel.aufbau"))
        # Pruefung des Gateways (Vertrag 8): eine Anfrage ueber den Weiterreicher, vor dem ersten Schritt. Sie laeuft vor dem
        # Anfangsstand jeder Zaehlung (der Laeufer nimmt je Zug den Zuwachs der Zaehldatei), also zaehlt sie in keinem Schritt mit.
        g = k.get("gateway", {})
        adresse = None
        if g.get("vorpruefung") and g.get("weiterreicher_url"):
            h, _, p_ = g["weiterreicher_url"].split("//", 1)[-1].rpartition(":")
            adresse = ("tcp", h, int(p_))
        elif g.get("pruef_socket"):
            adresse = ("unix", g["pruef_socket"])
        nur_cloud = k.get("umfang") == "nur_cloud"  # Messbetrieb: kein lokales Modell, kein Gateway, keine Pruefinstanz
        pi = k.get("umfang") == "pi"  # pi-Betrieb: nur die lokale Route, ohne Gateway der Firma, ohne Pruefinstanz
        if nur_cloud:
            pass
        elif pi:
            code, hinweis = pruefe_route_lokal(k)
            if code:
                meldungen = z.beenden()
                raise AufbauFehler(code, hinweis)
        elif g.get("pruefinstanz"):
            code, hinweis = pruefe_gateway(k, fehler)
            if code:
                meldungen = z.beenden()
                raise AufbauFehler(code, hinweis)
        elif adresse:
            code, _ = messen.gateway_pruefen(adresse, k["start"]["lokal"]["modell"])
            if code:
                meldungen = z.beenden()
                raise AufbauFehler(code)
        if modus in ("playwright", "auto"):
            ok, grund = seite.verfuegbar(k)
            if ok:
                try:
                    seite_b = seite.SeiteBruecke(k, b, arbeit)
                    art_browser = "playwright"
                except Exception as e:
                    if modus == "playwright":
                        messen.diagnose_notiere("ablauf.browser", "%s: %s" % (type(e).__name__, e))
                        raise AufbauFehler("browser.start")
            elif modus == "playwright":
                raise AufbauFehler(grund)
        L = lauf.Lauf(k, seite_b or bruecke.Bruecke(b), z.mit, z.fremd, arbeit)
        L.gateway_schluessel = z.gateway_schluessel
        L.fehler = list(fehler)
        if z.cloud_marke:
            L.zinfo = {"marke": z.cloud_marke, "ziel_zaehler": lambda: z.modell_srv["cloud"].autorisiert}
        L.zinfo["bruecke_url"] = b["url"]
        L.einstellungen_schreiben("basis")
        for art_ in ("cloud", "lokal"):
            try:
                os.makedirs(k["start"][art_]["arbeitsordner"], exist_ok=True)
            except OSError:
                pass
        for kennung, fn in schritte.REIHENFOLGE:
            if nur and kennung not in nur and kennung != "S1":
                continue
            if nur_cloud and kennung in NUR_LOKAL:
                objekte[kennung] = (schritte.nur_cloud(kennung), 0)
                continue
            if pi and kennung not in NUR_LOKAL:
                objekte[kennung] = (schritte.nur_pi(kennung), 0)
                continue
            if pi and kennung in PI_OFFEN:
                objekte[kennung] = (schritte.pi_offen(kennung, PI_OFFEN[kennung]), 0)
                continue
            if kennung != "S1" and L.s1 is None and not pi:
                r = schritte.Schritt(kennung, NAMEN[kennung])
                r.uebersprungen = True
                objekte[kennung] = (r, 0)
                continue
            t0 = time.monotonic()
            marke = len(schritte.ANGELEGT)
            try:
                r = fn(L)
            except Exception as e:
                r = schritt_nach_ausnahme(kennung, marke)
                # `fehler` ist fest: `<Ausnahmetyp>: <code>`. Der Text der Ausnahme kann Inhalt der Sitzung tragen (Ende des Verlaufs,
                # Antwort der Bruecke): er geht nur in die Diagnosedatei.
                r.code_fest = ausnahme_code(kennung, e)
                r.fehler = "%s: %s" % (type(e).__name__, r.code_fest or "%s.ausnahme" % kennung.lower())
                messen.diagnose_notiere("schritt.%s" % kennung.lower(), "%s: %s" % (type(e).__name__, e))
                if isinstance(e, lauf.KeinEingabefeld) and e.sid in L.ende_befund:
                    r.messwerte.update(L.ende_befund[e.sid])
            objekte[kennung] = (r, int((time.monotonic() - t0) * 1000))
        # Suche nach dem genauen Schluessel (Vertrag 8, 9a): nach allen Schritten und nach dem Ende der Sitzungen, einmal je Route
        L.alle_beenden()
        meldungen += schritte.suche_nachtrag(L, {kn: o[0] for kn, o in objekte.items() if not (nur_cloud and kn in NUR_LOKAL) and not (pi and kn not in NUR_LOKAL)})
        ergebnisse = [dict(r.als_dict(), dauer_ms=d) for r, d in objekte.values()]
    finally:
        if seite_b is not None:
            meldungen += seite_b.schliessen()
        elif L is not None:
            L.b.zumachen()
        info = {"starts": L.starts if L else 0, "browser": art_browser, "arbeit": arbeit,
                "seite": getattr(z, "seite_beleg", None),
                "ca": dict(L.ca) if L else {"cli_nimmt_an": None, "ausgang": None},
                "cloud_eingaben": L.cloud_eingaben if L else 0,
                "gegenprobe": dict(L.gegenprobe) if L else {"weg": None, "neue_sitzungen": None, "neue_kinder": None}}
        if L is not None:
            L.alle_beenden()
            try:
                L.einstellungen_zurueck()
            except Exception as e:
                messen.diagnose_notiere("ablauf.einstellungen_zurueck", "%s: %s" % (type(e).__name__, e))
                meldungen.append("Einstellungsdatei nicht zurueckgesetzt")
        meldungen += z.beenden()
        if L is not None:  # nach dem Ende der Sitzungen und des Weiterreichers: danach liest und schreibt niemand mehr
            meldungen += zaehldateien_entfernen(k, L.sitzungen)
    return ergebnisse, meldungen, info
