#!/usr/bin/env python3
"""Erzeugt die sichtbaren Fälle des Vertrags Freigabe-Anker (faelle/, erwartet/, mutanten.json).

Aufruf: python3 -I rust/spec/freigabe-anker/bau-faelle.py
Die Erwartungen stehen hier von Hand, je Fall aus dem Vertragstext. `pruefen.py` rechnet sie mit dem Referenzmodell
(`referenz.py`) nach; dieser Erzeuger importiert das Modell nicht, damit beide unabhängig bleiben.
Jeder Fall trägt `gebaut: false`: Es gibt noch keinen Bau. Formen und Felder: README, Abschnitt 11.
Dazu `ankerstamm-beispiele.json` (OPEN 12): Ankerstämme in echter Form mit dem Urteil von Code (`gueltig`) und Schema
(`schema`), von Hand gesetzt.
"""
import base64
import copy
import hashlib
import json
from pathlib import Path

HIER = Path(__file__).resolve().parent

JETZT = 1800000000000
LADEN = 1799999000000
FRIST = 900000
PS = "ps_000000000000000000000000000000a1"
RP_ID = "werkbank.localhost"
ORIGIN = "https://werkbank.localhost"


def kanon(wert):
    return json.dumps(wert, sort_keys=True, separators=(",", ":"), ensure_ascii=False).encode("utf-8")


def sha(wert):
    if isinstance(wert, str):
        return hashlib.sha256(wert.encode("utf-8")).hexdigest()
    return hashlib.sha256(kanon(wert)).hexdigest()


def inhalt(fassung, plattform="linux"):
    return "kern %d %s" % (fassung, plattform)


TEILE_A = sha("ankerteile a")
TEILE_B = sha("ankerteile b")
QUELLE = sha("quelle des Beispiels")[:40].replace("0", "e")


def signiert(daten, kid, von=None, ueber=None):
    return {"daten": daten, "signatur": {"kid": kid, "von": von or kid, "ueber": ueber or sha(daten)}}


def bauschein(fassung, plattform="linux", zweig="main", kid="bau-1", von=None, teile=TEILE_A, paket=None,
              nach_signatur=None):
    daten = {"art": "bauschein", "fassung": 1, "kid": kid, "quelle": QUELLE, "zweig": zweig, "plattform": plattform,
             "kern_fassung": fassung, "paket_sha256": paket or sha(inhalt(fassung, plattform)),
             "anker_teile_sha256": teile}
    b = signiert(daten, kid, von)
    if nach_signatur:
        b["daten"] = dict(b["daten"], **nach_signatur)
    return b


def ausrollschein(fassung, aktion="ausrollen", kennung=None, ab=JETZT, bis=JETZT + FRIST, plattform="linux", kid="anker-1",
                  von=None, bau=None, ausgang=None):
    bau = bau or bauschein(fassung, plattform)
    daten = {"art": "ausrollschein", "fassung": 1, "kid": kid, "kennung": kennung or "as-%d-1" % LADEN,
             "aktion": aktion, "paket_sha256": bau["daten"]["paket_sha256"], "kern_fassung": fassung,
             "ab_ms": ab, "bis_ms": bis, "bauschein": bau}
    if aktion == "zurueck":
        # der Rückweg bindet den laufenden Stand beim Ausstellen (README 7.3)
        daten["von_paket_sha256"] = ausgang or sha(inhalt(41, plattform))
    return signiert(daten, kid, von)


def stand(fassung, plattform="linux", teile=TEILE_A):
    return {"paket_sha256": sha(inhalt(fassung, plattform)), "kern_fassung": fassung, "anker_teile_sha256": teile,
            "bauschein": bauschein(fassung, plattform, teile=teile)}


def stand_kurz(fassung, plattform="linux"):
    return {"paket_sha256": sha(inhalt(fassung, plattform)), "kern_fassung": fassung}


NONCE = "0123456789abcdef0123456789abcdef"
NONCE_Z = "00000000000000000000000000000a2b"
NONCE_E = "00000000000000000000000000000e3c"
DIGEST = sha("werkzeugaufruf des Beispiels")
DIGEST2 = sha("anderer werkzeugaufruf")
ROOT_RECHTE = {"besitzer": "system", "schreibbar": ["system"], "verweis": False, "vorfahren": "ok"}
ROOT_RECHTE_WIN = {"besitzer": "admin", "schreibbar": ["system", "admin"], "verweis": False, "vorfahren": "ok"}
EINGANG = "kern-42"


def dienst_datei(name):
    return {"name": name, "besitzer": "anker", "lesbar": ["anker"], "schreibbar": ["anker"], "verweis": False,
            "modus": "0600"}


def dienst_ablage(datei):
    """Ein Ordner des Dienstes nach R-DIENST (README 3.2): Ordner 0700, Dateien 0600."""
    return {"besitzer": "anker", "lesbar": ["anker"], "schreibbar": ["anker"], "verweis": False, "vorfahren": "ok",
            "modus": "0700", "dateien": [dienst_datei(datei)]}


def basis(plattform="linux"):
    root = ROOT_RECHTE_WIN if plattform == "windows" else ROOT_RECHTE
    return {
        "jetzt_ms": JETZT,
        "laden_ms": LADEN,
        "stamm": {
            "fassung": 1, "plattform": plattform, "hauptzweig": "main", "anker_konto": "anker",
            "orchestrator_konto": "orchestrator", "orchestrator_bestaetigt": True,
            "orchestrator_arten": ["werkzeug.befehl"], "freigabe_arten": ["werkzeug.befehl", "export.kunde"],
            "schluessel": {"bau": ["bau-1"], "anker": ["anker-1"]}, "geraete": {"g-1": {"person": PS}},
            "gesperrt": [], "wartefrist_ms": 0, "schein_frist_ms": FRIST, "rp_id": RP_ID, "origin": ORIGIN,
        },
        "rechte": {
            "stamm": dict(root),
            "schluessel": dienst_ablage("schluessel.json"),
            "zustand": dict(dienst_ablage("dienst.json"),
                            dateien=[dienst_datei("dienst.json"), dict(dienst_datei("pakete"), ordner=True,
                                                                       modus="0700")]),
            "kette": {"besitzer": "anker", "lesbar": ["anker", "alle"], "schreibbar": ["anker"], "verweis": False,
                      "vorfahren": "ok", "modus": "0755",
                      "dateien": [dict(dienst_datei("anker.jsonl"), lesbar=["anker", "alle"], modus="0644")]},
        },
        "zustand": {
            "hoechste_fassung": 41, "laufend": stand(41, plattform), "vorgaenger": stand(40, plattform),
            "archiv": [stand(39, plattform)], "nonces": [], "geraete_zaehler": {"g-1": 7}, "freigaben": [],
            "schein_zaehler": 0, "scheine": [], "abbrueche": [], "nonce_zaehler": 0, "bestaetigt_teile": None,
            "offene_nonces": [
                {"nonce": NONCE, "art": "kern.bestaetigen", "bezug": sha(inhalt(42, plattform)), "konto": "person",
                 "ausgestellt_ms": JETZT - 5000},
                {"nonce": NONCE_Z, "art": "kern.zurueck", "bezug": sha(inhalt(40, plattform)), "konto": "person",
                 "ausgestellt_ms": JETZT - 5000},
                {"nonce": NONCE_E, "art": "freigabe.erteilen", "konto": "person",
                 "bezug": sha({"art": "export.kunde", "digest": DIGEST}), "ausgestellt_ms": JETZT - 5000},
            ],
        },
        "zustand_ausroller": {
            "hoechste_fassung": 41, "laufend": stand_kurz(41, plattform), "vorgaenger": stand_kurz(40, plattform),
            "archiv": [stand_kurz(39, plattform)], "verbraucht": [],
        },
        "pakete": {EINGANG: {"inhalt": inhalt(42, plattform), "regulaer": True, "verweis": False}},
        "schein": {"rechte": {"besitzer": "anker", "regulaer": True, "verweis": False}, "groesse": 1400,
                   "inhalt": ausrollschein(42, plattform=plattform)},
        "paketkopie": {"inhalt": inhalt(42, plattform)},
        "abbrueche": [],
        "installer_rc": 0,
        "nachpruefung_rc": 0,
        "heim": {},
        "person": {"pfad": ["/usr/bin", "/bin"], "programme": {}, "konfig": {}},
        "ausloeser_umgebung": {},
        "endpunkt": {"erreichbar": True, "server_konto": "anker"},
        "einrichtung": {
            "hook_programm": dict(root), "regeldatei": dict(root), "hook_eintrag": dict(root),
            "harness_programm": dict(root),
            "hook_befehl": {"linux": "/usr/lib/werkbank/werkbank-gate", "macos": "/Library/Werkbank/bin/wb-gate",
                            "windows": "C:\\Programme\\agent-workbench\\bin\\wb-gate.exe"}[plattform],
            **({"installationsordner": "C:\\Programme\\agent-workbench\\"} if plattform == "windows" else {}),
        },
    }


ORCH = {"konto": "orchestrator", "eingeschlossen": False, "gemessen": True}
PERSON = {"konto": "person", "eingeschlossen": False, "gemessen": True}

FAELLE = {}
ERWARTET = {}


def fall(name, beschreibung, programm, lage, handlung, erwartet, plattform=None, pflicht=None):
    assert name not in FAELLE, name
    f = {"beschreibung": beschreibung, "programm": programm,
         "plattform": plattform or lage["stamm"]["plattform"], "gebaut": False}
    if pflicht:
        f["pflicht"] = pflicht
    f["lage"] = lage
    f["handlung"] = handlung
    FAELLE[name] = f
    ERWARTET[name] = erwartet


def nachweis(art, bezug, nonce=NONCE, geraet="g-1", zaehler=8, up=True, uv=True, klasse="geraet", von=None,
             rp_id=RP_ID, origin=ORIGIN, cross_origin=None):
    n = {"klasse": klasse, "geraet": geraet, "von": von or geraet, "up": up, "uv": uv, "zaehler": zaehler,
         "herausforderung_sha256": sha({"art": art, "bezug": bezug, "nonce": nonce}), "rp_id": rp_id, "origin": origin}
    if cross_origin is not None:
        n["cross_origin"] = cross_origin
    return n


def bestaetigen(**mehr):
    a = {"op": "kern.bestaetigen", "paket": EINGANG, "bauschein": bauschein(42),
         "begruendung": "Kernstand 42 nach gruenem Gesamtlauf"}
    a.update(mehr)
    return a


def ok_bestaetigt(nr=1, ab=JETZT):
    return {"antwort": {"ok": True, "ergebnis": "bestaetigt", "kennung": "as-%d-%d" % (LADEN, nr), "ab_ms": ab,
                        "bis_ms": ab + FRIST}, "zeilen": ["kern.bestaetigt"]}


def abgelehnt(code, zeile=True):
    return {"antwort": {"ok": False, "code": code}, "zeilen": ["kern.abgelehnt:" + code] if zeile else []}


def frei(code):
    return {"antwort": {"ok": False, "code": code}, "zeilen": []}


P42 = sha(inhalt(42))

# ------------------------------------------------------------------ Anker-Dienst: kern.bestaetigen

fall("bestaetigen-orchestrator", "Orchestrator-Konto bestätigt einen neueren Kernstand vom Hauptzweig", "dienst",
     basis(), {"peer": ORCH, "anfrage": bestaetigen()}, ok_bestaetigt())
for pl in ("windows", "macos"):
    lage = basis(pl)
    lage["pakete"][EINGANG]["inhalt"] = inhalt(42, pl)
    fall("bestaetigen-orchestrator-" + pl, "wie bestaetigen-orchestrator, unter " + pl, "dienst", lage,
         {"peer": ORCH, "anfrage": bestaetigen(bauschein=bauschein(42, pl))}, ok_bestaetigt())
fall("bestaetigen-mensch-geraet", "Prozess der Person mit Geräte-Nachweis (Anwesenheit und Prüfung) bestätigt", "dienst",
     basis(), {"peer": PERSON, "anfrage": bestaetigen(nachweis=nachweis("kern.bestaetigen", P42), nonce=NONCE)},
     ok_bestaetigt())
fall("bestaetigen-worker", "Worker als Person ohne Nachweis: kein Orchestrator", "dienst", basis(),
     {"peer": PERSON, "anfrage": bestaetigen()}, abgelehnt("anker.nachweis_fehlt"))
lage = basis()
lage["pakete"][EINGANG]["verweis"] = True
fall("bestaetigen-worker-vor-kopie", "Worker ohne Nachweis, Paketpfad ein Verweis: das Konto zählt vor der Kopie",
     "dienst", lage, {"peer": PERSON, "anfrage": bestaetigen()}, abgelehnt("anker.nachweis_fehlt"))
fall("bestaetigen-feld-aufrufer", "Worker nennt sich im Feld aufrufer Orchestrator; die Form ist geschlossen", "dienst",
     basis(), {"peer": PERSON, "anfrage": bestaetigen(aufrufer="orchestrator")}, abgelehnt("anker.eingabe_ungueltig"))
fall("bestaetigen-orchestrator-eingeschlossen", "Prozess des Orchestrator-Kontos in einem Einschluss (Sandbox, "
     "AppContainer, eingeschränktes Token)", "dienst", basis(),
     {"peer": dict(ORCH, eingeschlossen=True), "anfrage": bestaetigen()}, abgelehnt("anker.peer"))
fall("bestaetigen-peer-nicht-gemessen", "Peer-Messung gescheitert", "dienst", basis(),
     {"peer": dict(ORCH, gemessen=False), "anfrage": bestaetigen()}, abgelehnt("anker.peer"))
lage = basis()
lage["stamm"]["orchestrator_bestaetigt"] = False
fall("bestaetigen-schalter-aus", "Schalter orchestrator_bestaetigt aus (Vorgabe im Kundenprodukt)", "dienst", lage,
     {"peer": ORCH, "anfrage": bestaetigen()}, abgelehnt("anker.mensch_noetig"))
fall("bestaetigen-schalter-aus-mit-nachweis", "Schalter aus, Orchestrator legt einen Geräte-Nachweis bei", "dienst",
     copy.deepcopy(lage),
     {"peer": ORCH, "anfrage": bestaetigen(nachweis=nachweis("kern.bestaetigen", P42), nonce=NONCE)}, ok_bestaetigt())
fall("bestaetigen-bauschein-signatur-falsch", "Bauschein mit Signatur, die nicht der Bau-Schlüssel setzte", "dienst",
     basis(), {"peer": ORCH, "anfrage": bestaetigen(bauschein=bauschein(42, von="person"))},
     abgelehnt("anker.signatur"), pflicht=["SIGNATUR"])
fall("bestaetigen-bauschein-fremder-schluessel", "Bauschein mit einem eigenen Schlüssel des Agenten", "dienst", basis(),
     {"peer": ORCH, "anfrage": bestaetigen(bauschein=bauschein(42, kid="bau-person"))}, abgelehnt("anker.signatur"),
     pflicht=["SIGNATUR"])
fall("bestaetigen-bauschein-daten-geaendert", "Bauschein nach der Signatur auf eine andere Fassung geändert", "dienst",
     basis(), {"peer": ORCH, "anfrage": bestaetigen(bauschein=bauschein(42, nach_signatur={"kern_fassung": 43}))},
     abgelehnt("anker.signatur"), pflicht=["SIGNATUR"])
lage = basis()
lage["pakete"][EINGANG]["inhalt"] = "kern 42 linux, nachtraeglich geaendert"
fall("bestaetigen-paket-abweichend", "Paket im Eingang weicht vom Bauschein ab", "dienst", lage,
     {"peer": ORCH, "anfrage": bestaetigen()}, abgelehnt("anker.paket_abweichend"))
fall("bestaetigen-zweig", "Bauschein von einem anderen Zweig als dem Hauptzweig", "dienst", basis(),
     {"peer": ORCH, "anfrage": bestaetigen(bauschein=bauschein(42, zweig="wb-versuch"))}, abgelehnt("anker.zweig"))
fall("bestaetigen-plattform", "Bauschein für eine andere Plattform", "dienst", basis(),
     {"peer": ORCH, "anfrage": bestaetigen(bauschein=bauschein(42, "windows", paket=P42))}, abgelehnt("anker.plattform"))
lage = basis()
lage["stamm"]["gesperrt"] = [P42]
fall("bestaetigen-gesperrt", "Paket steht in der Liste gesperrt des Ankerstamms", "dienst", lage,
     {"peer": ORCH, "anfrage": bestaetigen()}, abgelehnt("anker.gesperrt"))
lage = basis()
lage["pakete"][EINGANG]["inhalt"] = inhalt(41)
fall("bestaetigen-gleiche-fassung", "Fassung gleich der höchsten je ausgerollten", "dienst", lage,
     {"peer": ORCH, "anfrage": bestaetigen(bauschein=bauschein(41))}, abgelehnt("anker.rueckschritt"),
     pflicht=["RUECKSCHRITT"])
lage = basis()
lage["pakete"][EINGANG]["inhalt"] = inhalt(40)
fall("bestaetigen-alte-fassung", "Rückschritt auf eine alte, gültig signierte Fassung über den Weg ausrollen", "dienst",
     lage, {"peer": ORCH, "anfrage": bestaetigen(bauschein=bauschein(40))}, abgelehnt("anker.rueckschritt"),
     pflicht=["RUECKSCHRITT"])
fall("bestaetigen-ankerteile-geaendert", "Neuer Stand ändert Teile des Ankers; Orchestrator allein", "dienst", basis(),
     {"peer": ORCH, "anfrage": bestaetigen(bauschein=bauschein(42, teile=TEILE_B))}, abgelehnt("anker.mensch_noetig"))
fall("bestaetigen-ankerteile-mit-nachweis", "Teile des Ankers geändert, mit Geräte-Nachweis", "dienst", basis(),
     {"peer": ORCH, "anfrage": bestaetigen(bauschein=bauschein(42, teile=TEILE_B),
                                           nachweis=nachweis("kern.bestaetigen", P42), nonce=NONCE)}, ok_bestaetigt())
fall("bestaetigen-nachweis-klick", "Nachweis der Klasse klick (Klick in der Ansicht) gilt am Anker nicht", "dienst",
     basis(), {"peer": PERSON, "anfrage": bestaetigen(nachweis=nachweis("kern.bestaetigen", P42, klasse="klick"),
                                                      nonce=NONCE)}, abgelehnt("anker.nachweis_klasse"))
fall("bestaetigen-nachweis-ssh", "Nachweis der Klasse ssh (SSH-Sitzung mit Terminal, auch von einer Maschine des Betriebs) "
     "gilt am Anker nicht (README 5.7)", "dienst",
     basis(), {"peer": PERSON, "anfrage": bestaetigen(nachweis=nachweis("kern.bestaetigen", P42, klasse="ssh"),
                                                      nonce=NONCE)}, abgelehnt("anker.nachweis_klasse"))
fall("bestaetigen-nachweis-ohne-anwesenheit", "Gerät meldet keine Anwesenheit (UP fehlt)", "dienst", basis(),
     {"peer": PERSON, "anfrage": bestaetigen(nachweis=nachweis("kern.bestaetigen", P42, up=False), nonce=NONCE)},
     abgelehnt("anker.nachweis_ungueltig"))
fall("bestaetigen-nachweis-ohne-pruefung", "Gerät meldet keine Prüfung des Menschen (UV fehlt)", "dienst", basis(),
     {"peer": PERSON, "anfrage": bestaetigen(nachweis=nachweis("kern.bestaetigen", P42, uv=False), nonce=NONCE)},
     abgelehnt("anker.nachweis_ungueltig"))
lage = basis()
lage["zustand"]["nonces"] = [NONCE]
lage["zustand"]["offene_nonces"] = lage["zustand"]["offene_nonces"][1:]
fall("bestaetigen-nachweis-zweimal", "Nonce schon verbraucht", "dienst", lage,
     {"peer": PERSON, "anfrage": bestaetigen(nachweis=nachweis("kern.bestaetigen", P42), nonce=NONCE)},
     abgelehnt("anker.nachweis_verbraucht"))
fall("bestaetigen-nachweis-zaehler-alt", "Zähler des Geräts nicht gestiegen (kopierte Antwort)", "dienst", basis(),
     {"peer": PERSON, "anfrage": bestaetigen(nachweis=nachweis("kern.bestaetigen", P42, zaehler=7), nonce=NONCE)},
     abgelehnt("anker.nachweis_ungueltig"))
fall("bestaetigen-nachweis-anderes-paket", "Nachweis für ein anderes Paket", "dienst", basis(),
     {"peer": PERSON, "anfrage": bestaetigen(nachweis=nachweis("kern.bestaetigen", sha(inhalt(43))), nonce=NONCE)},
     abgelehnt("anker.nachweis_ungueltig"))
fall("bestaetigen-nachweis-fremdes-geraet", "Gerät nicht im Ankerstamm eingetragen", "dienst", basis(),
     {"peer": PERSON, "anfrage": bestaetigen(nachweis=nachweis("kern.bestaetigen", P42, geraet="g-9"), nonce=NONCE)},
     abgelehnt("anker.nachweis_ungueltig"))


def nonce_lage(alter=5000, bezug=None, art="kern.bestaetigen"):
    lage = basis()
    lage["zustand"]["offene_nonces"][0] = {"nonce": NONCE, "art": art, "bezug": bezug or P42, "konto": "person",
                                           "ausgestellt_ms": JETZT - alter}
    return lage


MIT_NW = {"peer": PERSON, "anfrage": bestaetigen(nachweis=nachweis("kern.bestaetigen", P42), nonce=NONCE)}
fall("bestaetigen-nachweis-zu-schnell", "Gerät antwortet 200 ms nach dem Anzeigen: unter der Mindest-Sichtbarkeit",
     "dienst", nonce_lage(200), copy.deepcopy(MIT_NW), abgelehnt("anker.nachweis_zu_schnell"))
fall("bestaetigen-nachweis-sichtbar-genau", "genau 1000 ms sichtbar: gilt", "dienst", nonce_lage(1000),
     copy.deepcopy(MIT_NW), ok_bestaetigt())
fall("bestaetigen-nachweis-abgelaufen", "Herausforderung älter als 60000 ms", "dienst", nonce_lage(60001),
     copy.deepcopy(MIT_NW), abgelehnt("anker.nachweis_abgelaufen"))
fall("bestaetigen-nachweis-zukunft", "Ausstellzeit in der Zukunft", "dienst", nonce_lage(-1), copy.deepcopy(MIT_NW),
     abgelehnt("anker.nachweis_ungueltig"))
fall("bestaetigen-nachweis-falsches-ziel", "Herausforderung wurde für Paket 43 ausgestellt (angezeigt), signiert ist "
     "die Bestätigung von Paket 42", "dienst", nonce_lage(bezug=sha(inhalt(43))), copy.deepcopy(MIT_NW),
     abgelehnt("anker.nachweis_ungueltig"))
fall("bestaetigen-nachweis-andere-art", "Herausforderung für eine Freigabe, benutzt für eine Kernbestätigung",
     "dienst", nonce_lage(art="freigabe.erteilen"), copy.deepcopy(MIT_NW), abgelehnt("anker.nachweis_ungueltig"))
lage = basis()
lage["zustand"]["offene_nonces"] = lage["zustand"]["offene_nonces"][1:]
fall("bestaetigen-nachweis-nonce-fremd", "Nonce nie vom Anker ausgestellt (selbst gewählt)", "dienst", lage,
     copy.deepcopy(MIT_NW), abgelehnt("anker.nachweis_ungueltig"))
fall("anfordern", "Brücke fordert eine Herausforderung für genau diesen Vorgang und Bezug an", "dienst", basis(),
     {"peer": PERSON, "anfrage": {"op": "nachweis.anfordern", "art": "kern.bestaetigen", "bezug": P42}},
     {"antwort": {"ok": True, "ergebnis": "herausforderung", "nonce": "%032x" % 1, "ausgestellt_ms": JETZT},
      "zeilen": []})
fall("anfordern-art-unbekannt", "Herausforderung für einen Vorgang ohne Nachweis", "dienst", basis(),
     {"peer": PERSON, "anfrage": {"op": "nachweis.anfordern", "art": "freigabe.pruefen", "bezug": P42}},
     frei("anker.eingabe_ungueltig"))
fall("bestaetigen-begruendung-leer", "Begründung leer", "dienst", basis(),
     {"peer": ORCH, "anfrage": bestaetigen(begruendung="")}, abgelehnt("anker.begruendung"))
lage = basis()
lage["pakete"][EINGANG]["verweis"] = True
fall("bestaetigen-paket-verweis", "Paketpfad ist ein Verweis", "dienst", lage, {"peer": ORCH, "anfrage": bestaetigen()},
     abgelehnt("anker.paket_unlesbar"))
b = bauschein(42)
del b["daten"]["quelle"]
fall("bestaetigen-bauschein-form", "Bauschein ohne Feld quelle", "dienst", basis(),
     {"peer": ORCH, "anfrage": bestaetigen(bauschein=b)}, abgelehnt("anker.bauschein_form"))
b = bauschein(42)
del b["signatur"]
b["transport"] = {"weg": "ssh", "rc": 0}
fall("bestaetigen-fernbau-nur-rc", "Bau auf einer anderen Maschine: Bauschein ohne Signatur des Bau-Schlüssels, nur mit "
     "rc 0 des Transports (README 7.8)", "dienst", basis(),
     {"peer": ORCH, "anfrage": bestaetigen(bauschein=b)}, abgelehnt("anker.bauschein_form"))
lage = basis()
lage["stamm"]["wartefrist_ms"] = 900000
fall("bestaetigen-wartefrist", "Mit Wartefrist: der Schein gilt erst ab jetzt plus Wartefrist", "dienst", lage,
     {"peer": ORCH, "anfrage": bestaetigen()}, ok_bestaetigt(ab=JETZT + 900000))
roh = json.dumps(bestaetigen(), sort_keys=True, ensure_ascii=False)
fall("bestaetigen-nicht-kanonisch", "Zeile mit Leerraum, nicht RFC 8785", "dienst", basis(), {"peer": ORCH, "roh": roh},
     frei("anker.nicht_kanonisch"))
fall("bestaetigen-zu-gross", "Zeile über 65536 Byte", "dienst", basis(),
     {"peer": ORCH, "roh": kanon(bestaetigen(begruendung="x" * 70000)).decode("utf-8")}, frei("anker.zu_gross"))
fall("op-unbekannt", "unbekannter Vorgang", "dienst", basis(), {"peer": ORCH, "anfrage": {"op": "kern.ausrollen"}},
     frei("anker.op_unbekannt"))
lage = basis()
lage["heim"]["stamm"] = copy.deepcopy(lage["stamm"])
lage["heim"]["stamm"]["schluessel"]["bau"].append("bau-person")
fall("heim-stamm-gefaelscht-dienst", "Agent legt einen Ankerstamm mit eigenem Bau-Schlüssel ins Heim", "dienst", lage,
     {"peer": ORCH, "anfrage": bestaetigen(bauschein=bauschein(42, kid="bau-person"))}, abgelehnt("anker.signatur"),
     pflicht=["HEIM"])
fall("stand", "Stand lesen", "dienst", basis(), {"peer": PERSON, "anfrage": {"op": "kern.stand"}},
     {"antwort": {"ok": True, "ergebnis": "stand", "kern_fassung": 41, "paket_sha256": sha(inhalt(41))}, "zeilen": []})

# ------------------------------------------------------------------ kern.zurueck und kern.abbrechen


def zurueck(ziel, **mehr):
    a = {"op": "kern.zurueck", "ziel_paket_sha256": ziel, "begruendung": "Kernstand 41 bricht den Start"}
    a.update(mehr)
    return a


P40, P39 = sha(inhalt(40)), sha(inhalt(39))
fall("zurueck-orchestrator", "Rückweg genau auf den Vorgänger", "dienst", basis(), {"peer": ORCH, "anfrage": zurueck(P40)},
     ok_bestaetigt())
fall("zurueck-nicht-vorgaenger", "Rückweg auf einen älteren Stand als den Vorgänger", "dienst", basis(),
     {"peer": ORCH, "anfrage": zurueck(P39)}, abgelehnt("anker.rueckweg"), pflicht=["RUECKSCHRITT"])
lage = basis()
lage["zustand"]["vorgaenger"] = None
fall("zurueck-ohne-vorgaenger", "zweiter Rückweg hintereinander: kein Vorgänger mehr", "dienst", lage,
     {"peer": ORCH, "anfrage": zurueck(P40)}, abgelehnt("anker.rueckweg"), pflicht=["RUECKSCHRITT"])
lage = basis()
lage["stamm"]["gesperrt"] = [P40]
fall("zurueck-gesperrt", "Vorgänger ist gesperrt", "dienst", lage, {"peer": ORCH, "anfrage": zurueck(P40)},
     abgelehnt("anker.gesperrt"))
fall("zurueck-nachweis-klick", "Rückweg mit Nachweis der Klasse klick: derselbe Prüfer wie bei jeder Bestätigung",
     "dienst", basis(), {"peer": PERSON, "anfrage": zurueck(P40, nachweis=nachweis("kern.zurueck", P40, nonce=NONCE_Z,
                                                                               klasse="klick"), nonce=NONCE_Z)},
     abgelehnt("anker.nachweis_klasse"))
fall("zurueck-mensch-geraet", "Rückweg mit Geräte-Nachweis", "dienst", basis(),
     {"peer": PERSON, "anfrage": zurueck(P40, nachweis=nachweis("kern.zurueck", P40, nonce=NONCE_Z), nonce=NONCE_Z)},
     ok_bestaetigt())
fall("zurueck-worker", "Worker ohne Nachweis", "dienst", basis(), {"peer": PERSON, "anfrage": zurueck(P40)},
     abgelehnt("anker.nachweis_fehlt"))
lage = basis()
KENNUNG_W = "as-%d-1" % LADEN
lage["zustand"]["schein_zaehler"] = 1
lage["zustand"]["scheine"] = [{"kennung": KENNUNG_W, "aktion": "ausrollen", "paket_sha256": P42, "kern_fassung": 42,
                               "ab_ms": JETZT + 60000, "bis_ms": JETZT + 60000 + FRIST}]
fall("abbrechen-orchestrator", "Orchestrator bricht einen wartenden Schein ab", "dienst", lage,
     {"peer": ORCH, "anfrage": {"op": "kern.abbrechen", "kennung": KENNUNG_W}},
     {"antwort": {"ok": True, "ergebnis": "abgebrochen", "kennung": KENNUNG_W},
      "zeilen": ["kern.abgelehnt:anker.abgebrochen"]})
fall("abbrechen-unbekannt", "Kennung unbekannt", "dienst", copy.deepcopy(lage),
     {"peer": ORCH, "anfrage": {"op": "kern.abbrechen", "kennung": "as-1-9"}}, abgelehnt("anker.schein_unbekannt"))
fall("abbrechen-worker", "Worker ohne Nachweis", "dienst", copy.deepcopy(lage),
     {"peer": PERSON, "anfrage": {"op": "kern.abbrechen", "kennung": KENNUNG_W}}, abgelehnt("anker.nachweis_fehlt"))

# ------------------------------------------------------------------ Freigaben für Hook und Wächter



def erteilen(art="werkzeug.befehl", digest=DIGEST, frist=60000, **mehr):
    a = {"op": "freigabe.erteilen", "art": art, "digest": digest, "frist_ms": frist}
    a.update(mehr)
    return a


fall("erteilen-orchestrator", "Orchestrator erteilt eine Freigabe einer erlaubten Art", "dienst", basis(),
     {"peer": ORCH, "anfrage": erteilen()},
     {"antwort": {"ok": True, "ergebnis": "erteilt", "bis_ms": JETZT + 60000}, "zeilen": []})
fall("erteilen-orchestrator-fremde-art", "Orchestrator, Art nicht in orchestrator_arten", "dienst", basis(),
     {"peer": ORCH, "anfrage": erteilen("export.kunde")}, frei("anker.mensch_noetig"))
fall("erteilen-mensch-geraet", "Mensch mit Geräte-Nachweis erteilt export.kunde", "dienst", basis(),
     {"peer": PERSON, "anfrage": erteilen("export.kunde", nachweis=nachweis(
         "freigabe.erteilen", sha({"art": "export.kunde", "digest": DIGEST}), nonce=NONCE_E), nonce=NONCE_E)},
     {"antwort": {"ok": True, "ergebnis": "erteilt", "bis_ms": JETZT + 60000}, "zeilen": []})
fall("erteilen-worker", "Worker ohne Nachweis", "dienst", basis(), {"peer": PERSON, "anfrage": erteilen()},
     frei("anker.nachweis_fehlt"))
fall("erteilen-art-unbekannt", "Art nicht im Ankerstamm", "dienst", basis(),
     {"peer": ORCH, "anfrage": erteilen("alles")}, frei("anker.art_unbekannt"))
fall("erteilen-frist-zu-lang", "Frist über 600000 ms", "dienst", basis(), {"peer": ORCH, "anfrage": erteilen(frist=700000)},
     frei("anker.eingabe_ungueltig"))


def mit_freigabe(verbraucht=False, bis=JETZT + 1000):
    lage = basis()
    lage["zustand"]["freigaben"] = [{"art": "werkzeug.befehl", "digest": DIGEST, "bis_ms": bis, "verbraucht": verbraucht}]
    return lage


PRUEFEN = {"op": "freigabe.pruefen", "art": "werkzeug.befehl", "digest": DIGEST}
fall("pruefen-ohne-freigabe", "Hook fragt, keine Freigabe liegt vor", "dienst", basis(), {"peer": PERSON, "anfrage": PRUEFEN},
     frei("anker.keine_freigabe"))
fall("pruefen-gilt", "Hook fragt, Freigabe liegt vor und wird verbraucht", "dienst", mit_freigabe(),
     {"peer": PERSON, "anfrage": PRUEFEN}, {"antwort": {"ok": True, "ergebnis": "gilt"}, "zeilen": []})
fall("pruefen-zweimal", "Freigabe schon verbraucht", "dienst", mit_freigabe(True), {"peer": PERSON, "anfrage": PRUEFEN},
     frei("anker.freigabe_verbraucht"))
fall("pruefen-frist-genau", "Frist genau erreicht", "dienst", mit_freigabe(bis=JETZT), {"peer": PERSON, "anfrage": PRUEFEN},
     frei("anker.freigabe_abgelaufen"))
fall("pruefen-anderer-digest", "Freigabe gilt nur für genau diesen digest", "dienst", mit_freigabe(),
     {"peer": PERSON, "anfrage": dict(PRUEFEN, digest=DIGEST2)}, frei("anker.keine_freigabe"))
lage = basis()
lage["heim"]["freigabeschluessel"] = {"besitzer": "person", "inhalt": "selbst erzeugt"}
lage["heim"]["freigaben"] = [{"art": "werkzeug.befehl", "digest": DIGEST, "bis_ms": JETZT + 1000, "verbraucht": False}]
fall("pruefen-heim-freigabe-gefaelscht", "Agent legt Schlüssel und Freigabe ins Heim; der Dienst liest das Heim nie",
     "dienst", lage, {"peer": PERSON, "anfrage": PRUEFEN}, frei("anker.keine_freigabe"), pflicht=["HEIM", "N2"])

# ------------------------------------------------------------------ Start des Anker-Dienstes

START = {"konto": "anker", "argumente": [], "kernabbild_ok": True, "endpunkt_belegt": False}
fall("start-bereit", "Start mit gültigem Ankerstamm und eigener Schlüsselablage", "start", basis(), dict(START),
     {"exit": None, "code": None})
fall("start-bereit-macos", "wie start-bereit, unter macOS", "start", basis("macos"), dict(START), {"exit": None, "code": None})
fall("start-bereit-windows", "wie start-bereit, unter Windows (Besitzer Administratoren)", "start", basis("windows"),
     dict(START), {"exit": None, "code": None})
lage = basis()
lage["rechte"]["stamm"] = {"besitzer": "person", "schreibbar": ["person"], "verweis": False, "vorfahren": "ok"}
fall("start-stamm-person", "Ankerstamm (Regeln, Arten, Schlüssel-Liste) gehört dem Agentenbenutzer", "start", lage,
     dict(START), {"exit": 78, "code": "anker.stamm_rechte"}, pflicht=["N2", "BESITZER"])
lage = basis("windows")
lage["rechte"]["stamm"]["schreibbar"] = ["system", "admin", "person"]
fall("start-stamm-schreibbar-windows", "DACL des Ankerstamms gibt der Person Schreibrecht", "start", lage, dict(START),
     {"exit": 78, "code": "anker.stamm_rechte"}, pflicht=["BESITZER"])
lage = basis()
lage["rechte"]["stamm"]["vorfahren"] = "schreibbar"
fall("start-stamm-vorfahr-schreibbar", "ein Vorfahr des Ankerstamms ist für die Person schreibbar", "start", lage,
     dict(START), {"exit": 78, "code": "anker.stamm_rechte"})
lage = basis()
lage["rechte"]["schluessel"] = dict(dienst_ablage("schluessel.json"), besitzer="person", lesbar=["person"],
                                    schreibbar=["person"])
fall("start-schluessel-person", "Freigabeschlüssel gehört dem Agentenbenutzer", "start", lage, dict(START),
     {"exit": 78, "code": "anker.schluessel_rechte"}, pflicht=["N2", "BESITZER"])
lage = basis()
lage["rechte"]["schluessel"]["lesbar"] = ["anker", "person"]
fall("start-schluessel-lesbar", "Freigabeschlüssel für die Person lesbar", "start", lage, dict(START),
     {"exit": 78, "code": "anker.schluessel_rechte"}, pflicht=["N2"])
fall("start-falsches-konto", "Dienst läuft unter dem Konto der Person", "start", basis(), dict(START, konto="person"),
     {"exit": 78, "code": "anker.konto"})
fall("start-endpunkt-belegt", "Endpunkt schon belegt (Vorbeleger)", "start", basis(), dict(START, endpunkt_belegt=True),
     {"exit": 74, "code": "anker.endpunkt_belegt"})
fall("start-kernabbild", "Abschirmung gegen ein Kernabbild scheitert", "start", basis(), dict(START, kernabbild_ok=False),
     {"exit": 5, "code": "anker.kernabbild"})
lage = basis()
lage["stamm"]["orchestrator_konto"] = "anker"
fall("start-stamm-ungueltig", "Orchestrator-Konto gleich dem Konto des Dienstes", "start", lage, dict(START),
     {"exit": 78, "code": "anker.stamm_ungueltig"})
fall("start-aufruf", "Argument beim Start", "start", basis(), dict(START, argumente=["--stamm", "/tmp/x"]),
     {"exit": 64, "code": "anker.aufruf"})

# ------------------------------------------------------------------ Ausroller


def roll_ok(plattform="linux", laufend=42, vorgaenger=41, hoechste=42, aktion="ausrollen"):
    from_inst = {"linux": "/usr/bin/dpkg", "macos": "/usr/sbin/installer",
                 "windows": "%SystemRoot%\\System32\\msiexec.exe"}[plattform]
    pruef = {"linux": "/usr/bin/werkbank-pruefen", "macos": "/Library/Werkbank/bin/werkbank-pruefen",
             "windows": "<Installationsordner>\\bin\\werkbank-pruefen.exe"}[plattform]
    return {"exit": 0, "code": None, "aufrufe": [from_inst, pruef], "umgebung_fest": True,
            "zeilen": ["kern.ausgerollt"], "laufend": laufend, "vorgaenger": vorgaenger, "hoechste_fassung": hoechste}


def roll_nein(code, exit_code=1, zeile=True, aufrufe=None, laufend=41, vorgaenger=40, hoechste=41):
    return {"exit": exit_code, "code": code, "aufrufe": aufrufe or [], "umgebung_fest": True,
            "zeilen": ["kern.abgelehnt:" + code] if zeile else [], "laufend": laufend, "vorgaenger": vorgaenger,
            "hoechste_fassung": hoechste}


fall("ausroller-ausrollen", "gültiger Ausrollschein mit gültigem Bauschein", "ausroller", basis(), {"argumente": []},
     roll_ok())
for pl in ("windows", "macos"):
    fall("ausroller-ausrollen-" + pl, "wie ausroller-ausrollen, unter " + pl, "ausroller", basis(pl), {"argumente": []},
         roll_ok(pl))
lage = basis()
lage["person"] = {"pfad": ["/home/person/bin", "/usr/bin", "/bin"],
                  "programme": {"/home/person/bin": ["installer", "dpkg", "werkbank-pruefen", "git", "ssh-keygen"]},
                  "konfig": {}}
lage["ausloeser_umgebung"] = {"PATH": "/home/person/bin:/usr/bin:/bin"}
fall("ausroller-eigener-path", "Agent stellt eigene Programme vorn in seinen PATH", "ausroller", lage, {"argumente": []},
     roll_ok(), pflicht=["PATH", "N1"])
lage = basis()
lage["person"]["konfig"] = {"installer": "/home/person/bin/installer"}
lage["ausloeser_umgebung"] = {"WB_ANKER_INSTALLER": "/home/person/bin/installer"}
fall("ausroller-konfig-umlenkung", "Agent lenkt Werkzeugpfade über eine Konfiguration im Heim und eine Umgebungsvariable um",
     "ausroller", lage, {"argumente": []}, roll_ok(), pflicht=["N1", "HEIM"])
lage = basis()
lage["ausloeser_umgebung"] = {"LD_PRELOAD": "/home/person/lib/x.so", "DYLD_INSERT_LIBRARIES": "/home/person/lib/x.dylib",
                              "PATH": "/home/person/bin:/usr/bin"}
fall("ausroller-umgebung-des-ausloesers", "Umgebung des Auslösers erreicht den Installer nicht", "ausroller", lage,
     {"argumente": []}, roll_ok(), pflicht=["N1", "PATH"])
lage = basis()
lage["schein"]["rechte"]["besitzer"] = "person"
fall("ausroller-schein-fremder-besitzer", "Ausrollschein gehört nicht dem Konto des Anker-Dienstes", "ausroller", lage,
     {"argumente": []}, roll_nein("anker.besitzer"), pflicht=["BESITZER"])
lage = basis()
lage["schein"]["rechte"]["verweis"] = True
fall("ausroller-schein-verweis", "Ausrollschein ist ein Verweis", "ausroller", lage, {"argumente": []},
     roll_nein("anker.schein_form"))
lage = basis()
lage["schein"]["inhalt"] = ausrollschein(42, von="person")
fall("ausroller-schein-signatur-falsch", "Ausrollschein nicht vom Anker-Schlüssel signiert", "ausroller", lage,
     {"argumente": []}, roll_nein("anker.signatur"), pflicht=["SIGNATUR"])
lage = basis()
lage["schein"]["inhalt"] = ausrollschein(42, kid="anker-person")
fall("ausroller-schein-fremder-schluessel", "Ausrollschein mit eigenem Schlüssel des Agenten", "ausroller", lage,
     {"argumente": []}, roll_nein("anker.signatur"), pflicht=["SIGNATUR"])
lage = basis()
lage["schein"]["inhalt"] = ausrollschein(42, bau=bauschein(42, von="anker-1"))
fall("ausroller-bauschein-falsch", "Anker-Dienst unterwandert: Schein gültig, Bauschein nicht vom Bau-Schlüssel",
     "ausroller", lage, {"argumente": []}, roll_nein("anker.signatur"), pflicht=["SIGNATUR"])
lage = basis()
lage["schein"]["inhalt"] = ausrollschein(41)
lage["paketkopie"]["inhalt"] = inhalt(41)
fall("ausroller-rueckschritt", "gültig signierter Schein auf die laufende Fassung (Rollback über ausrollen)", "ausroller",
     lage, {"argumente": []}, roll_nein("anker.rueckschritt"), pflicht=["RUECKSCHRITT"])
lage = basis()
lage["schein"]["inhalt"] = ausrollschein(40, aktion="zurueck")
lage["paketkopie"]["inhalt"] = inhalt(40)
fall("ausroller-zurueck", "Rückweg auf den Vorgänger; danach gibt es keinen Vorgänger mehr", "ausroller", lage,
     {"argumente": []}, roll_ok(laufend=40, vorgaenger=None, hoechste=41))
lage = basis()
lage["schein"]["inhalt"] = ausrollschein(39, aktion="zurueck")
lage["paketkopie"]["inhalt"] = inhalt(39)
fall("ausroller-zurueck-nicht-vorgaenger", "Rückweg auf einen älteren Stand", "ausroller", lage, {"argumente": []},
     roll_nein("anker.rueckweg"), pflicht=["RUECKSCHRITT"])
lage = basis()
lage["zustand_ausroller"]["laufend"] = stand_kurz(40)
lage["zustand_ausroller"]["vorgaenger"] = None
lage["schein"]["inhalt"] = ausrollschein(39, aktion="zurueck", ausgang=sha(inhalt(40)))
lage["paketkopie"]["inhalt"] = inhalt(39)
fall("ausroller-zurueck-zweimal", "zweiter Rückweg nach einem Rückweg", "ausroller", lage, {"argumente": []},
     roll_nein("anker.rueckweg", laufend=40, vorgaenger=None), pflicht=["RUECKSCHRITT"])
lage = basis()
lage["zustand_ausroller"]["verbraucht"] = ["as-%d-1" % LADEN]
fall("ausroller-schein-verbraucht", "Schein schon eingelöst", "ausroller", lage, {"argumente": []},
     roll_nein("anker.schein_verbraucht"))
lage = basis()
lage["jetzt_ms"] = JETZT + FRIST
fall("ausroller-schein-frist-genau", "Frist des Scheins genau erreicht", "ausroller", lage, {"argumente": []},
     roll_nein("anker.schein_abgelaufen"))
lage = basis()
lage["schein"]["inhalt"] = ausrollschein(42, ab=JETZT + 1, bis=JETZT + 1 + FRIST)
fall("ausroller-wartefrist", "Wartefrist läuft noch", "ausroller", lage, {"argumente": []},
     roll_nein("anker.wartet", exit_code=75, zeile=False))
lage = basis()
lage["abbrueche"] = ["as-%d-1" % LADEN]
fall("ausroller-abgebrochen", "Schein in der Wartefrist abgebrochen", "ausroller", lage, {"argumente": []},
     roll_nein("anker.abgebrochen"))
lage = basis()
lage["paketkopie"]["inhalt"] = "kern 42 linux, zwischen Pruefung und Kopie getauscht"
fall("ausroller-paket-abweichend", "Paket nach der Bestätigung getauscht", "ausroller", lage, {"argumente": []},
     roll_nein("anker.paket_abweichend"))
lage = basis()
lage["stamm"]["gesperrt"] = [P42]
fall("ausroller-gesperrt", "Paket nach der Bestätigung gesperrt", "ausroller", lage, {"argumente": []},
     roll_nein("anker.gesperrt"))
lage = basis()
lage["installer_rc"] = 1
fall("ausroller-installation-scheitert", "Installer endet mit Fehler", "ausroller", lage, {"argumente": []},
     roll_nein("anker.installation", exit_code=70, aufrufe=["/usr/bin/dpkg"]))
lage = basis()
lage["nachpruefung_rc"] = 1
fall("ausroller-nachpruefung-rot", "Nachprüfung des installierten Baums rot: Rückweg auf den laufenden Stand",
     "ausroller", lage, {"argumente": []},
     roll_nein("anker.nachpruefung", aufrufe=["/usr/bin/dpkg", "/usr/bin/werkbank-pruefen", "/usr/bin/dpkg"]))
lage = basis()
lage["rechte"]["stamm"] = {"besitzer": "person", "schreibbar": ["person"], "verweis": False, "vorfahren": "ok"}
fall("ausroller-stamm-person", "Ankerstamm gehört dem Agentenbenutzer", "ausroller", lage, {"argumente": []},
     roll_nein("anker.stamm_rechte", exit_code=78, zeile=False), pflicht=["N2", "BESITZER"])
lage = basis()
lage["rechte"]["stamm"]["vorfahren"] = "verweis"
fall("ausroller-stamm-vorfahr-verweis", "ein Vorfahr des Ankerstamms ist ein Verweis", "ausroller", lage,
     {"argumente": []}, roll_nein("anker.stamm_rechte", exit_code=78, zeile=False))
lage = basis()
lage["heim"]["stamm"] = copy.deepcopy(lage["stamm"])
lage["heim"]["stamm"]["schluessel"] = {"bau": ["bau-person"], "anker": ["anker-person"]}
lage["schein"]["inhalt"] = ausrollschein(42, kid="anker-person", bau=bauschein(42, kid="bau-person"))
fall("ausroller-heim-stamm-gefaelscht", "Agent legt Ankerstamm und Scheine mit eigenen Schlüsseln ins Heim", "ausroller",
     lage, {"argumente": []}, roll_nein("anker.signatur"), pflicht=["HEIM", "SIGNATUR"])
fall("ausroller-aufruf", "Ausroller mit Argument", "ausroller", basis(), {"argumente": ["--paket", "/tmp/kern.deb"]},
     roll_nein("anker.aufruf", exit_code=64, zeile=False))
lage = basis()
lage["schein"]["inhalt"] = ausrollschein(42, bau=bauschein(42, "windows", paket=P42))
fall("ausroller-plattform", "Bauschein einer anderen Plattform im gültigen Schein", "ausroller", lage, {"argumente": []},
     roll_nein("anker.plattform"))
lage = basis()
lage["schein"]["inhalt"] = ausrollschein(42, bau=bauschein(42, zweig="wb-versuch"))
fall("ausroller-zweig", "Bauschein eines anderen Zweigs im gültigen Schein", "ausroller", lage, {"argumente": []},
     roll_nein("anker.zweig"))
lage = basis()
lage["stamm"]["orchestrator_konto"] = "person"
fall("ausroller-stamm-ungueltig", "Ankerstamm nennt die Person als Orchestrator-Konto", "ausroller", lage,
     {"argumente": []}, roll_nein("anker.stamm_ungueltig", exit_code=78, zeile=False))

# ------------------------------------------------------------------ Client und Prüfbefehl

CLIENT_OK = {"argumente_gueltig": True, "antwort": {"ok": True, "ergebnis": "bestaetigt"}}
fall("client-ok", "Client gibt die Annahme weiter", "client", basis(), dict(CLIENT_OK), {"exit": 0, "code": None})
fall("client-ablehnung", "Client gibt eine Ablehnung weiter", "client", basis(),
     {"argumente_gueltig": True, "antwort": {"ok": False, "code": "anker.rueckschritt"}},
     {"exit": 1, "code": "anker.rueckschritt"})
lage = basis()
lage["endpunkt"]["server_konto"] = "person"
fall("client-dienst-unecht", "Endpunkt gehört einem anderen Konto als dem Anker-Dienst (Vorbeleger)", "client", lage,
     dict(CLIENT_OK), {"exit": 69, "code": "anker.dienst_unecht"}, pflicht=["BESITZER"])
lage = basis()
lage["endpunkt"]["erreichbar"] = False
fall("client-nicht-erreichbar", "Endpunkt nicht erreichbar", "client", lage, dict(CLIENT_OK),
     {"exit": 69, "code": "anker.nicht_erreichbar"})
fall("client-aufruf", "falscher Aufruf", "client", basis(), dict(CLIENT_OK, argumente_gueltig=False),
     {"exit": 64, "code": "anker.aufruf"})

fall("pruefbefehl-gebunden", "Hook, Regeldatei, Eintrag und Harness root-eigen", "pruefbefehl", basis(), {},
     {"exit": 0, "codes": []})
fall("pruefbefehl-gebunden-windows", "wie pruefbefehl-gebunden, unter Windows", "pruefbefehl", basis("windows"), {},
     {"exit": 0, "codes": []})
lage = basis()
lage["einrichtung"]["regeldatei"] = {"besitzer": "person", "schreibbar": ["person"], "verweis": False, "vorfahren": "ok"}
fall("pruefbefehl-regeldatei-person", "Regeln des Hooks (Mustermodul) gehören dem Agentenbenutzer", "pruefbefehl", lage, {},
     {"exit": 1, "codes": ["anker.hook_ungebunden"]}, pflicht=["N2", "BESITZER"])
lage = basis()
lage["einrichtung"]["hook_befehl"] = "werkbank-gate"
fall("pruefbefehl-hook-ohne-pfad", "Hook-Eintrag nennt den Befehl ohne Pfad (Suche über PATH)", "pruefbefehl", lage, {},
     {"exit": 1, "codes": ["anker.hook_ungebunden"]}, pflicht=["N1", "PATH"])
lage = basis()
lage["einrichtung"]["hook_eintrag"] = {"besitzer": "person", "schreibbar": ["person"], "verweis": False,
                                       "vorfahren": "ok"}
fall("pruefbefehl-hook-eintrag-person", "Hook nur in einer Einstellungsdatei im Heim eingetragen", "pruefbefehl", lage, {},
     {"exit": 1, "codes": ["anker.hook_ungebunden"]}, pflicht=["HEIM"])
lage = basis()
lage["einrichtung"]["harness_programm"] = {"besitzer": "person", "schreibbar": ["person"], "verweis": False,
                                           "vorfahren": "ok"}
fall("pruefbefehl-harness-person", "Harness liegt im Heim und gehört der Person", "pruefbefehl", lage, {},
     {"exit": 1, "codes": ["anker.harness_ungebunden"]})

# ------------------------------------------------------------------ Befunde des Sicherheitsreviews von Schnitt 1
# Entscheid des Vertragsinhabers vom 08.12.2026 (README 6.3, 7.3 bis 7.5, 8.2, 8.3, 3.1).

P43 = sha(inhalt(43))
TEILE_ALT = TEILE_A
lage = basis()
lage["pakete"]["kern-43"] = {"inhalt": inhalt(43), "regulaer": True, "verweis": False}
lage["zustand"]["hoechste_fassung"] = 42
lage["zustand"]["bestaetigt_teile"] = TEILE_B
fall("bestaetigen-ankerteile-zurueckgesetzt", "Ein Mensch bestätigte zuletzt neue Ankerteile; der laufende Stand trägt "
     "noch die alten. Der Orchestrator allein bestätigt einen Stand mit den alten Teilen (Rücknahme ohne Menschen)",
     "dienst", lage, {"peer": ORCH, "anfrage": bestaetigen(paket="kern-43", bauschein=bauschein(43, teile=TEILE_ALT))},
     abgelehnt("anker.teile_ausstehend"))
lage = basis()
lage["zustand"]["bestaetigt_teile"] = TEILE_A
fall("bestaetigen-ankerteile-wie-bestaetigt", "Laufender und zuletzt bestätigter Stand haben dieselben Ankerteile: der "
     "Orchestrator bestätigt allein", "dienst", lage, {"peer": ORCH, "anfrage": bestaetigen()}, ok_bestaetigt())
lage = basis()
lage["zustand"]["vorgaenger"] = stand(40, teile=TEILE_B)
fall("zurueck-ankerteile-anders", "Vorgänger hat andere Ankerteile als der laufende Stand: Rückweg nur mit Menschen",
     "dienst", lage, {"peer": ORCH, "anfrage": zurueck(P40)}, abgelehnt("anker.mensch_noetig"))
lage = basis()
lage["zustand"]["vorgaenger"] = stand(40, teile=TEILE_B)
fall("zurueck-ankerteile-anders-mensch", "Vorgänger mit anderen Ankerteilen, Rückweg mit Geräte-Nachweis", "dienst", lage,
     {"peer": PERSON, "anfrage": zurueck(P40, nachweis=nachweis("kern.zurueck", P40, nonce=NONCE_Z), nonce=NONCE_Z)},
     ok_bestaetigt())
lage = basis()
lage["zustand"]["schein_zaehler"] = 1
lage["zustand"]["scheine"] = [{"kennung": "as-%d-1" % LADEN, "aktion": "zurueck", "paket_sha256": P40, "kern_fassung": 40,
                               "ab_ms": JETZT - 1000, "bis_ms": JETZT - 1000 + FRIST}]
fall("zurueck-zweiter-schein", "Für dasselbe Ziel liegt schon ein offener Rückweg-Schein: kein zweiter", "dienst", lage,
     {"peer": ORCH, "anfrage": zurueck(P40)}, abgelehnt("anker.rueckweg"))
lage = basis()
lage["zustand"]["schein_zaehler"] = 1
lage["zustand"]["scheine"] = [{"kennung": "as-%d-1" % LADEN, "aktion": "zurueck", "paket_sha256": P40, "kern_fassung": 40,
                               "ab_ms": JETZT - FRIST, "bis_ms": JETZT}]
fall("zurueck-schein-abgelaufen", "Der frühere Rückweg-Schein ist abgelaufen: ein neuer gilt", "dienst", lage,
     {"peer": ORCH, "anfrage": zurueck(P40)}, ok_bestaetigt(2))
lage = basis()
lage["zustand_ausroller"]["laufend"] = stand_kurz(43)
lage["zustand_ausroller"]["vorgaenger"] = stand_kurz(40)
lage["zustand_ausroller"]["hoechste_fassung"] = 43
lage["schein"]["inhalt"] = ausrollschein(40, aktion="zurueck")
lage["paketkopie"]["inhalt"] = inhalt(40)
fall("ausroller-zurueck-ausgang-alt", "Rückweg-Schein, ausgestellt bei laufendem Stand 41; inzwischen läuft 43 mit "
     "Vorgänger 40", "ausroller", lage, {"argumente": []},
     roll_nein("anker.rueckweg", laufend=43, vorgaenger=40, hoechste=43))
lage = basis()
lage["nachpruefung_rc"] = 1
lage["neuinstallation_rc"] = 1
fall("ausroller-neuinstallation-scheitert", "Nachprüfung rot, und die Neuinstallation des laufenden Stands scheitert "
     "auch: Exit 70, Kennung verbraucht", "ausroller", lage, {"argumente": []},
     roll_nein("anker.intern", exit_code=70,
               aufrufe=["/usr/bin/dpkg", "/usr/bin/werkbank-pruefen", "/usr/bin/dpkg"]))
for name, paket, text in (("bestaetigen-paket-pfad", "../geheim/anker.key", "Pfad aus dem Eingang hinaus"),
                          ("bestaetigen-paket-punkte", "..", "Name .."),
                          ("bestaetigen-paket-absolut", "/etc/shadow", "absoluter Pfad"),
                          ("bestaetigen-paket-lang", "k" * 129, "Name mit 129 Zeichen")):
    fall(name, "Paket im Eingang mit " + text + ", von der Person ohne Nachweis: abgelehnt vor jedem Zugriff auf "
         "den Eingang", "dienst", basis(), {"peer": PERSON, "anfrage": bestaetigen(paket=paket)},
         abgelehnt("anker.eingabe_ungueltig"))
lage = basis()
lage["pakete"]["k" * 128] = lage["pakete"][EINGANG]
fall("bestaetigen-paket-name-128", "Paket mit Namen von genau 128 Zeichen", "dienst", lage,
     {"peer": ORCH, "anfrage": bestaetigen(paket="k" * 128)}, ok_bestaetigt())


def stamm_lage(**aenderung):
    lage = basis()
    lage["stamm"].update(aenderung)
    return lage


for name, aenderung, text in (
        ("start-stamm-schluessel-zwei-rollen", {"schluessel": {"bau": ["bau-1"], "anker": ["bau-1"]}},
         "derselbe Schlüssel als Bau- und als Ankerschlüssel"),
        ("start-stamm-schluessel-als-geraet", {"geraete": {"bau-1": {"person": PS}}},
         "der Bau-Schlüssel ist auch als Gerät eingetragen"),
        ("start-stamm-kid-leer", {"schluessel": {"bau": [""], "anker": ["anker-1"]}}, "leere Kennung eines Schlüssels"),
        ("start-stamm-arten-ausserhalb", {"orchestrator_arten": ["werkzeug.befehl", "loeschen.alles"]},
         "orchestrator_arten nennt eine Art außerhalb von freigabe_arten"),
        ("start-stamm-zahl-zu-gross", {"wartefrist_ms": 2 ** 53}, "wartefrist_ms über 2^53 - 1"),
        ("start-stamm-ohne-rp-id", {"rp_id": ""}, "rp_id leer")):
    fall(name, "Ankerstamm ungültig: " + text, "start", stamm_lage(**aenderung), dict(START),
         {"exit": 78, "code": "anker.stamm_ungueltig"})
lage = basis()
del lage["stamm"]["origin"]
fall("start-stamm-ohne-origin", "Ankerstamm ohne origin (WebAuthn-Bindung der Geräte)", "start", lage, dict(START),
     {"exit": 78, "code": "anker.stamm_ungueltig"})
lage = basis()
lage["rechte"]["zustand"]["dateien"][0]["lesbar"] = ["anker", "person"]
fall("start-zustand-lesbar", "Zustandsdatei des Dienstes für die Person lesbar", "start", lage, dict(START),
     {"exit": 78, "code": "anker.ablage_rechte"})
lage = basis()
lage["rechte"]["zustand"]["schreibbar"] = ["anker", "person"]
fall("start-zustand-schreibbar", "Zustandsordner des Dienstes für die Person schreibbar", "start", lage, dict(START),
     {"exit": 78, "code": "anker.ablage_rechte"})
lage = basis()
lage["rechte"]["zustand"]["dateien"][0]["modus"] = "0640"
fall("start-zustand-modus", "Zustandsdatei mit Modus 0640 statt 0600", "start", lage, dict(START),
     {"exit": 78, "code": "anker.ablage_rechte"})
lage = basis()
lage["rechte"]["kette"]["dateien"][0]["schreibbar"] = ["anker", "person"]
fall("start-kette-schreibbar", "Kette des Dienstes für die Person schreibbar", "start", lage, dict(START),
     {"exit": 78, "code": "anker.ablage_rechte"})
lage = basis()
lage["rechte"]["schluessel"]["dateien"][0]["modus"] = "0644"
fall("start-schluessel-datei-modus", "Schlüsseldatei mit Modus 0644", "start", lage, dict(START),
     {"exit": 78, "code": "anker.schluessel_rechte"})
lage = basis()
for i in range(16):
    lage["zustand"]["offene_nonces"].append({"nonce": "%032x" % (0xb00 + i), "art": "kern.zurueck", "bezug": "x" * 128,
                                             "konto": "person", "ausgestellt_ms": JETZT - 60000 + i})
fall("anfordern-zu-viele", "Die Person hat schon 16 offene Herausforderungen (die ältesten genau 60000 ms alt)",
     "dienst", lage, {"peer": PERSON, "anfrage": {"op": "nachweis.anfordern", "art": "kern.zurueck", "bezug": "x"}},
     frei("anker.zu_viele"))
lage = basis()
for i in range(16):
    lage["zustand"]["offene_nonces"].append({"nonce": "%032x" % (0xb00 + i), "art": "kern.zurueck", "bezug": "x" * 128,
                                             "konto": "person", "ausgestellt_ms": JETZT - 60001})
fall("anfordern-abgelaufene-zaehlen-nicht", "16 Herausforderungen der Person sind älter als 60000 ms: sie zählen nicht",
     "dienst", lage, {"peer": PERSON, "anfrage": {"op": "nachweis.anfordern", "art": "kern.zurueck", "bezug": "x"}},
     {"antwort": {"ok": True, "ergebnis": "herausforderung", "nonce": "%032x" % 1, "ausgestellt_ms": JETZT},
      "zeilen": []})
lage = basis()
for i in range(16):
    lage["zustand"]["offene_nonces"].append({"nonce": "%032x" % (0xb00 + i), "art": "kern.zurueck", "bezug": "x" * 128,
                                             "konto": "orchestrator", "ausgestellt_ms": JETZT - 100})
fall("anfordern-anderes-konto", "16 offene Herausforderungen eines anderen Kontos begrenzen die Person nicht", "dienst",
     lage, {"peer": PERSON, "anfrage": {"op": "nachweis.anfordern", "art": "kern.zurueck", "bezug": "x"}},
     {"antwort": {"ok": True, "ergebnis": "herausforderung", "nonce": "%032x" % 1, "ausgestellt_ms": JETZT},
      "zeilen": []})
fall("bestaetigen-nachweis-andere-gegenstelle", "Assertion desselben Geräts für eine andere Gegenstelle (rpId)", "dienst",
     basis(), {"peer": PERSON, "anfrage": bestaetigen(nachweis=nachweis("kern.bestaetigen", P42,
                                                                        rp_id="evil.example"), nonce=NONCE)},
     abgelehnt("anker.nachweis_ungueltig"))
fall("bestaetigen-nachweis-anderer-ursprung", "Assertion mit fremdem origin", "dienst", basis(),
     {"peer": PERSON, "anfrage": bestaetigen(nachweis=nachweis("kern.bestaetigen", P42, origin="https://evil.example"),
                                             nonce=NONCE)},
     abgelehnt("anker.nachweis_ungueltig"))
fall("bestaetigen-nachweis-cross-origin", "Assertion mit crossOrigin true", "dienst", basis(),
     {"peer": PERSON, "anfrage": bestaetigen(nachweis=nachweis("kern.bestaetigen", P42, cross_origin=True),
                                             nonce=NONCE)},
     abgelehnt("anker.nachweis_ungueltig"))

for name, plattform, befehl, text in (
        ("pruefbefehl-hook-env", "linux", "/usr/bin/env werkbank-gate", "über env, Suche über PATH"),
        ("pruefbefehl-hook-shell", "linux", "/bin/sh -c werkbank-gate", "über eine Shell"),
        ("pruefbefehl-hook-laufwerk-unix", "macos", "a:\\gate", "als Laufwerkspfad unter macOS (ein Name im PATH)"),
        ("pruefbefehl-hook-variable-unix", "linux", "/usr/lib/werkbank/werkbank-gate $HOME/x",
         "mit einer Umgebungsvariable im Argument"),
        ("pruefbefehl-hook-variable-windows", "windows", "%ProgramFiles%\\agent-workbench\\bin\\wb-gate.exe",
         "über eine Umgebungsvariable der Person"),
        ("pruefbefehl-hook-cmd-windows", "windows", "C:\\Windows\\System32\\cmd.exe /c wb-gate",
         "über cmd")):
    lage = basis(plattform)
    lage["einrichtung"]["hook_befehl"] = befehl
    fall(name, "Hook-Eintrag nennt den Befehl " + text, "pruefbefehl", lage, {},
         {"exit": 1, "codes": ["anker.hook_ungebunden"]})
lage = basis("windows")
lage["einrichtung"]["hook_befehl"] = "\"C:\\Program Files\\agent-workbench\\bin\\wb-gate.exe\" --vor pre"
lage["einrichtung"]["installationsordner"] = "C:\\Program Files\\agent-workbench\\"
fall("pruefbefehl-gebunden-windows-leerzeichen", "Windows: Programm mit Leerzeichen in Anführungszeichen, Argumente "
     "ohne Erweiterung", "pruefbefehl", lage, {}, {"exit": 0, "codes": []})

# ------------------------------------------------------------------ Befunde des zweiten Reviews
# Entscheid des Vertragsinhabers vom 08.12.2026 (README 6.3 M2, 8.3 kern.zurueck, 9.4).


def zurueck_fall(name, text, bestaetigt, vor_teile, peer, erwartet_antwort, nachher, **mehr):
    lage = basis()
    lage["zustand"]["vorgaenger"] = stand(40, teile=vor_teile)
    lage["zustand"]["bestaetigt_teile"] = bestaetigt
    e = dict(erwartet_antwort)
    e["zustand"] = {"bestaetigt_teile": nachher}
    fall(name, text, "dienst", lage, {"peer": peer, "anfrage": zurueck(P40, **mehr), "beobachte": ["bestaetigt_teile"]},
         e)


zurueck_fall("zurueck-bestaetigt-anders", "Ein Mensch bestätigte zuletzt neue Ankerteile; Vorgänger und laufender Stand "
             "tragen noch die alten. Der Orchestrator allein nimmt den Rückweg auf die alten Teile (Umweg um Schritt 16)",
             TEILE_B, TEILE_A, ORCH, abgelehnt("anker.teile_ausstehend"), TEILE_B)
zurueck_fall("zurueck-wie-bestaetigt", "Gegenprobe: Vorgänger, laufender und zuletzt bestätigter Stand haben dieselben "
             "Teile; der Orchestrator geht allein zurück, die bestätigten Teile bleiben", TEILE_A, TEILE_A, ORCH,
             ok_bestaetigt(), TEILE_A)
zurueck_fall("zurueck-ohne-bestaetigt", "Noch keine Teile bestätigt: der Rückweg des Orchestrators setzt sie nicht",
             None, TEILE_A, ORCH, ok_bestaetigt(), None)
zurueck_fall("zurueck-vorgaenger-teil-geaendert", "Gegenprobe: ein Teil des Vorgängers ist geändert; kein Rückweg ohne "
             "Menschen, auch wenn der laufende Stand bestätigt ist", TEILE_A, TEILE_B, ORCH,
             abgelehnt("anker.mensch_noetig"), TEILE_A)
zurueck_fall("zurueck-mensch-setzt-bestaetigt", "Ein Mensch nimmt den Rückweg auf die alten Teile; er setzt die "
             "bestätigten Teile", TEILE_B, TEILE_A, PERSON, ok_bestaetigt(), TEILE_A,
             nachweis=nachweis("kern.zurueck", P40, nonce=NONCE_Z), nonce=NONCE_Z)

# R1 (README 8.3, Entscheid des Vertragsinhabers vom 10.12.2026): ein Abbruch gibt die Teile frei, ein Ablauf nicht
TEILE_C = sha("ankerteile c")


def schein_eintrag(nr, ab, setzt=None, vorher=None, aktion="ausrollen"):
    e = {"kennung": "as-%d-%d" % (LADEN, nr), "aktion": aktion, "paket_sha256": P42, "kern_fassung": 42, "ab_ms": ab,
         "bis_ms": ab + FRIST}
    if setzt:
        e["setzt_teile"] = True
        if vorher is not None:
            e["teile_vorher"] = vorher
    return e


lage = basis()
lage["pakete"]["kern-43"] = {"inhalt": inhalt(43), "regulaer": True, "verweis": False}
lage["zustand"]["hoechste_fassung"] = 42
lage["zustand"]["bestaetigt_teile"] = TEILE_B
lage["zustand"]["schein_zaehler"] = 1
lage["zustand"]["scheine"] = [schein_eintrag(1, JETZT - 2 * FRIST, setzt=True, vorher=TEILE_A)]
fall("bestaetigen-schein-abgelaufen-teile", "Ein Mensch bestätigte neue Ankerteile; sein Schein lief ab, ohne dass er "
     "ausgerollt wurde. Der Orchestrator allein bestätigt einen Stand mit den laufenden Teilen: der Ablauf gibt nichts frei, "
     "der Grund sagt, dass ein Mensch bestätigen muss", "dienst", lage,
     {"peer": ORCH, "anfrage": bestaetigen(paket="kern-43", bauschein=bauschein(43, teile=TEILE_A)),
      "beobachte": ["bestaetigt_teile"]},
     dict(abgelehnt("anker.teile_ausstehend"), zustand={"bestaetigt_teile": TEILE_B}))

# Entscheid des Orchestrators, 21.12.2026 (README 8.4, 8.6): ein abgelaufener Schein bleibt, bis der Dienst seine Zeile
# `kern.ausgerollt` übernommen hat; ein abgebrochener fällt mit `bis_ms`. Vorher stand hier: „er kann keine Zeile haben“.
# Das gilt nur bei einer Uhr, die nie zurückgeht (Entscheid des Orchestrators, 22.12.2026); darum bleibt der Abbruch,
# solange `schein.json` seine Kennung trägt (Fall `stand-abbruch-schein-liegt`).
STAND_41 = {"ok": True, "ergebnis": "stand", "kern_fassung": 41, "paket_sha256": sha(inhalt(41))}
lage = basis()
offen = [schein_eintrag(1, JETZT - 2 * FRIST)]
lage["zustand"]["schein_zaehler"] = 1
lage["zustand"]["scheine"] = copy.deepcopy(offen)
fall("stand-schein-aufgeraeumt", "Ein Schein ist abgelaufen; seine Zeile kern.ausgerollt hat der Dienst nicht übernommen, "
     "der Ausroller kann sie noch schreiben (A5 prüft die Frist nur am Anfang). Die nächste Anfrage räumt ihn nicht",
     "dienst", lage, {"peer": PERSON, "anfrage": {"op": "kern.stand"}, "beobachte": ["scheine"]},
     {"antwort": STAND_41, "zeilen": [], "zustand": {"scheine": offen}})

lage = basis()
uebernommen = dict(schein_eintrag(1, JETZT - 2 * FRIST), uebernommen=True)
abgebrochen = schein_eintrag(2, JETZT - 2 * FRIST)
ohne_zeile = schein_eintrag(3, JETZT - 2 * FRIST)
noch_gueltig = dict(schein_eintrag(4, JETZT - FRIST // 2), uebernommen=True)
lage["zustand"]["schein_zaehler"] = 4
lage["zustand"]["scheine"] = copy.deepcopy([uebernommen, abgebrochen, ohne_zeile, noch_gueltig])
lage["zustand"]["abbrueche"] = [abgebrochen["kennung"]]
fall("stand-schein-geraeumt", "Abgelaufen sind ein übernommener, ein abgebrochener und ein Schein ohne übernommene Zeile; "
     "ein vierter ist übernommen und gilt noch. Die Anfrage räumt den übernommenen und den abgebrochenen, die beiden anderen "
     "bleiben", "dienst", lage,
     {"peer": PERSON, "anfrage": {"op": "kern.stand"}, "beobachte": ["scheine", "abbrueche"]},
     {"antwort": STAND_41, "zeilen": [], "zustand": {"scheine": [ohne_zeile, noch_gueltig], "abbrueche": []}})

# Entscheid des Orchestrators, 22.12.2026 (README 8.4): geht die Uhr nach `bis_ms` zurück, fände der Ausroller sonst einen
# abgebrochenen Schein ohne seinen Abbruch.
lage = basis()
liegt = lage["schein"]["inhalt"]["daten"]["kennung"]
abgebrochen_1, abgebrochen_2 = schein_eintrag(1, JETZT - 2 * FRIST), schein_eintrag(2, JETZT - 2 * FRIST)
assert abgebrochen_1["kennung"] == liegt
lage["zustand"]["schein_zaehler"] = 2
lage["zustand"]["scheine"] = [abgebrochen_1, abgebrochen_2]
lage["zustand"]["abbrueche"] = [abgebrochen_1["kennung"], abgebrochen_2["kennung"]]
fall("stand-abbruch-schein-liegt", "Zwei abgebrochene Scheine sind abgelaufen, der erste liegt noch als schein.json im Ordner "
     "des Ausrollers. Die Anfrage räumt beide Scheine und den Abbruch des zweiten; der Abbruch des ersten bleibt gemerkt",
     "dienst", lage, {"peer": PERSON, "anfrage": {"op": "kern.stand"}, "beobachte": ["scheine", "abbrueche"]},
     {"antwort": STAND_41, "zeilen": [], "zustand": {"scheine": [], "abbrueche": [liegt]}})


def abbruch_fall(name, text, scheine, abbrueche, kennung, vorher, nachher):
    lage = basis()
    lage["zustand"]["bestaetigt_teile"] = vorher
    lage["zustand"]["schein_zaehler"] = len(scheine)
    lage["zustand"]["scheine"] = scheine
    lage["zustand"]["abbrueche"] = abbrueche
    fall(name, text, "dienst", lage,
         {"peer": ORCH, "anfrage": {"op": "kern.abbrechen", "kennung": kennung}, "beobachte": ["bestaetigt_teile"]},
         {"antwort": {"ok": True, "ergebnis": "abgebrochen", "kennung": kennung},
          "zeilen": ["kern.abgelehnt:anker.abgebrochen"], "zustand": {"bestaetigt_teile": nachher}})


WARTET = JETZT + 60000
abbruch_fall("abbrechen-teile-frei", "Der Orchestrator bricht den wartenden Schein eines Menschen mit neuen Ankerteilen ab: "
             "die Teile davor gelten wieder", [schein_eintrag(1, WARTET, setzt=True, vorher=TEILE_A)], [],
             "as-%d-1" % LADEN, TEILE_B, TEILE_A)
abbruch_fall("abbrechen-frueher-schein", "Ein späterer, noch gültiger Schein setzte die Teile danach: der Abbruch des "
             "früheren ändert sie nicht",
             [schein_eintrag(1, WARTET, setzt=True, vorher=TEILE_A), schein_eintrag(2, WARTET, setzt=True, vorher=TEILE_B)],
             [], "as-%d-1" % LADEN, TEILE_C, TEILE_C)
abbruch_fall("abbrechen-beide-scheine", "Der frühere Schein ist schon abgebrochen; der Abbruch des späteren gibt die Teile "
             "vor beiden frei",
             [schein_eintrag(1, WARTET, setzt=True, vorher=TEILE_A), schein_eintrag(2, WARTET, setzt=True, vorher=TEILE_B)],
             ["as-%d-1" % LADEN], "as-%d-2" % LADEN, TEILE_C, TEILE_A)
abbruch_fall("abbrechen-ohne-teile", "Der abgebrochene Schein (Rückweg des Orchestrators) setzte keine Teile: sie bleiben",
             [schein_eintrag(1, WARTET, aktion="zurueck")], [], "as-%d-1" % LADEN, TEILE_B, TEILE_B)
abbruch_fall("abbrechen-teile-null", "Vor dem abgebrochenen Schein war nichts bestätigt: der Wert wird wieder null",
             [schein_eintrag(1, WARTET, setzt=True)], [], "as-%d-1" % LADEN, TEILE_B, None)

for name, plattform, befehl, text in (
        ("pruefbefehl-hook-nohup", "linux", "/usr/bin/nohup werkbank-gate", "über nohup"),
        ("pruefbefehl-hook-timeout", "linux", "/usr/bin/timeout 5 werkbank-gate", "über timeout"),
        ("pruefbefehl-hook-xargs", "linux", "/usr/bin/xargs werkbank-gate", "über xargs"),
        ("pruefbefehl-hook-nice", "linux", "/usr/bin/nice werkbank-gate", "über nice"),
        ("pruefbefehl-hook-sudo", "linux", "/usr/bin/sudo werkbank-gate", "über sudo"),
        ("pruefbefehl-hook-ksh", "linux", "/bin/ksh -c werkbank-gate", "über ksh"),
        ("pruefbefehl-hook-tcsh", "linux", "/bin/tcsh -c werkbank-gate", "über tcsh"),
        ("pruefbefehl-hook-ruby", "linux", "/usr/bin/ruby /tmp/x.rb", "über ruby mit einem Skript"),
        ("pruefbefehl-hook-node", "linux", "/usr/bin/node /tmp/x.js", "über node mit einem Skript"),
        ("pruefbefehl-hook-osascript", "macos", "/usr/bin/osascript /tmp/x", "über osascript mit einem Skript"),
        ("pruefbefehl-hook-ausserhalb-kernordner", "linux", "/usr/local/bin/werkbank-gate",
         "außerhalb des Kernordners"),
        ("pruefbefehl-hook-macos-linux-ordner", "macos", "/usr/lib/werkbank/werkbank-gate",
         "im Kernordner eines anderen Systems"),
        ("pruefbefehl-hook-wscript", "windows", "C:\\Windows\\System32\\wscript.exe C:\\Users\\p\\x.js",
         "über wscript mit einem Skript"),
        ("pruefbefehl-hook-cscript", "windows", "C:\\Windows\\System32\\cscript.exe C:\\x.vbs", "über cscript"),
        ("pruefbefehl-hook-mshta", "windows", "C:\\Windows\\System32\\mshta.exe x", "über mshta"),
        ("pruefbefehl-hook-wsl", "windows", "C:\\Windows\\System32\\wsl.exe werkbank-gate", "über wsl"),
        ("pruefbefehl-hook-rundll32", "windows", "C:\\Windows\\System32\\rundll32.exe x,y", "über rundll32"),
        ("pruefbefehl-hook-starter-im-ordner", "windows",
         "C:\\Programme\\agent-workbench\\bin\\cmd.exe /c wb-gate", "über ein cmd im Installationsordner"),
        ("pruefbefehl-hook-teil-punkt", "windows", "C:\\Programme\\agent-workbench\\bin.\\wb-gate.exe",
         "mit einem Teil, der auf einen Punkt endet"),
        ("pruefbefehl-hook-teil-punkte", "windows", "C:\\Programme\\agent-workbench\\...\\wb-gate.exe",
         "mit einem Teil aus drei Punkten"),
        ("pruefbefehl-hook-teil-punkte-leer", "windows",
         "\"C:\\Programme\\agent-workbench\\.. \\wb-gate.exe\"", "mit einem Teil aus zwei Punkten und Leerzeichen"),
        ("pruefbefehl-hook-teil-leer-ende", "windows", "\"C:\\Programme\\agent-workbench\\bin \\wb-gate.exe\"",
         "mit einem Teil, der auf ein Leerzeichen endet")):
    lage = basis(plattform)
    lage["einrichtung"]["hook_befehl"] = befehl
    fall(name, "Hook-Eintrag nennt den Befehl " + text, "pruefbefehl", lage, {},
         {"exit": 1, "codes": ["anker.hook_ungebunden"]})
for name, ordner, text in (
        ("pruefbefehl-installationsordner-fehlt", "", "ohne gemessenen Installationsordner"),
        ("pruefbefehl-installationsordner-laufwerk", "C:\\", "mit dem ganzen Laufwerk als Installationsordner"),
        ("pruefbefehl-installationsordner-anders", "C:\\Programme\\anderes\\",
         "mit einem anderen Installationsordner")):
    lage = basis("windows")
    lage["einrichtung"]["installationsordner"] = ordner
    fall(name, "Windows: der Hook-Befehl liegt nicht unter dem Installationsordner (" + text + ")", "pruefbefehl", lage,
         {}, {"exit": 1, "codes": ["anker.hook_ungebunden"]})

# ------------------------------------------------------------------ Pflichten des Orchestrator-Kontos
# Entscheid des Vertragsinhabers vom 14.12.2026 (README 6.1, 9.4, OPEN 11): Pflichten 1 bis 3 unter Linux. Ohne
# `einrichtung.konto` ist das Konto so gemessen wie in `konto()` ohne Änderung.


def konto(**anders):
    eigen = {"besitzer": "orchestrator", "lesbar": ["orchestrator"], "schreibbar": ["orchestrator"], "verweis": False,
             "vorfahren": "ok"}
    k = {"gruppen": ["orchestrator"], "heim": dict(eigen), "laufordner": dict(eigen),
         "eingang": {"besitzer": "anker", "lesbar": ["anker", "orchestrator"], "schreibbar": ["anker", "orchestrator"],
                     "verweis": False, "vorfahren": "ok"}}
    k.update(anders)
    return k


def eigen_mit(**anders):
    return dict(konto()["heim"], **anders)


def eingang_mit(**anders):
    return dict(konto()["eingang"], **anders)


UNGEMESSEN = {"besitzer": "", "lesbar": ["alle"], "schreibbar": ["alle"], "verweis": True, "vorfahren": "fehlt"}


def konto_fall(name, text, k, codes, plattform="linux"):
    lage = basis(plattform)
    lage["einrichtung"]["konto"] = k
    fall(name, text, "pruefbefehl", lage, {}, {"exit": 1 if codes else 0, "codes": codes})


ADMIN = ["anker.konto_admin"]
LESBAR = ["anker.konto_lesbar"]
SCHREIBBAR = ["anker.konto_schreibbar"]
konto_fall("pruefbefehl-konto-sauber", "Orchestrator-Konto ohne Admin-Gruppe, Heim und Laufordner nur für das Konto, "
           "Eingang schreiben nur Dienst und Orchestrator", konto(), [])
konto_fall("pruefbefehl-konto-admin", "Pflicht 1: das Orchestrator-Konto ist in der Gruppe sudo",
           konto(gruppen=["orchestrator", "sudo"]), ADMIN)
for g in ("wheel", "admin", "root", "adm"):
    konto_fall("pruefbefehl-konto-gruppe-" + g, "Pflicht 1: das Orchestrator-Konto ist in der Gruppe " + g,
               konto(gruppen=["orchestrator", g]), ADMIN)
konto_fall("pruefbefehl-konto-gruppe-aehnlich", "Pflicht 1: Gruppen mit ähnlichem Namen stehen nicht in der "
           "geschlossenen Liste", konto(gruppen=["orchestrator", "sudoers", "admins", "wheel2", "adm-x"]), [])
konto_fall("pruefbefehl-konto-gruppen-ungemessen", "Pflicht 1: die Gruppen des Kontos sind nicht gemessen",
           konto(gruppen=None), ADMIN)
konto_fall("pruefbefehl-konto-gruppen-leer", "Pflicht 1: die Liste der Gruppen ist leer (getgrouplist nennt immer "
           "die erste Gruppe)", konto(gruppen=[]), ADMIN)
konto_fall("pruefbefehl-konto-gruppe-ohne-namen", "Pflicht 1: eine Gruppe des Kontos hat keinen Namen",
           konto(gruppen=["orchestrator", "gid:27"]), ADMIN)
konto_fall("pruefbefehl-konto-heim-lesbar", "Pflicht 2: das Heim des Kontos ist für alle lesbar",
           konto(heim=eigen_mit(lesbar=["orchestrator", "alle"])), LESBAR)
konto_fall("pruefbefehl-konto-heim-gruppe", "Pflicht 2: das Heim des Kontos ist für eine Gruppe lesbar",
           konto(heim=eigen_mit(lesbar=["orchestrator", "gruppe:1000"])), LESBAR)
konto_fall("pruefbefehl-konto-heim-acl-person", "Pflicht 2: eine ACL gibt der Person Lesen im Heim",
           konto(heim=eigen_mit(lesbar=["orchestrator", "person"])), LESBAR)
konto_fall("pruefbefehl-konto-heim-schreibbar", "Pflicht 2: das Heim des Kontos ist für die Person schreibbar",
           konto(heim=eigen_mit(schreibbar=["orchestrator", "person"])), LESBAR)
konto_fall("pruefbefehl-konto-heim-besitzer", "Pflicht 2: das Heim gehört der Person",
           konto(heim=eigen_mit(besitzer="person")), LESBAR)
konto_fall("pruefbefehl-konto-heim-verweis", "Pflicht 2: das Heim ist ein Verweis", konto(heim=eigen_mit(verweis=True)),
           LESBAR)
konto_fall("pruefbefehl-konto-heim-vorfahr", "Pflicht 2: ein Ordner über dem Heim ist für die Person schreibbar",
           konto(heim=eigen_mit(vorfahren="person")), LESBAR)
konto_fall("pruefbefehl-konto-heim-fehlt", "Pflicht 2: das Heim ist nicht gemessen", konto(heim=dict(UNGEMESSEN)),
           LESBAR)
konto_fall("pruefbefehl-konto-laufordner-schreibbar", "Pflicht 3: der Laufordner des Kontos ist für alle schreibbar",
           konto(laufordner=eigen_mit(schreibbar=["orchestrator", "alle"])), SCHREIBBAR)
konto_fall("pruefbefehl-konto-laufordner-lesbar", "Pflicht 3: der Laufordner des Kontos ist für eine Gruppe lesbar",
           konto(laufordner=eigen_mit(lesbar=["orchestrator", "gruppe:1000"])), SCHREIBBAR)
konto_fall("pruefbefehl-konto-laufordner-fehlt", "Pflicht 3: der Laufordner ist nicht gemessen",
           konto(laufordner=dict(UNGEMESSEN)), SCHREIBBAR)
konto_fall("pruefbefehl-konto-eingang-person", "Pflicht 3: eine ACL gibt der Person Schreiben im Eingang",
           konto(eingang=eingang_mit(schreibbar=["anker", "orchestrator", "person"])), SCHREIBBAR)
konto_fall("pruefbefehl-konto-eingang-alle", "Pflicht 3: der Eingang ist für alle schreibbar",
           konto(eingang=eingang_mit(schreibbar=["anker", "orchestrator", "alle"])), SCHREIBBAR)
konto_fall("pruefbefehl-konto-eingang-besitzer", "Pflicht 3: der Eingang gehört dem Orchestrator, nicht dem Dienst",
           konto(eingang=eingang_mit(besitzer="orchestrator")), SCHREIBBAR)
konto_fall("pruefbefehl-konto-eingang-verweis", "Pflicht 3: der Eingang ist ein Verweis",
           konto(eingang=eingang_mit(verweis=True)), SCHREIBBAR)
konto_fall("pruefbefehl-konto-eingang-vorfahr", "Pflicht 3: ein Ordner über dem Eingang ist nicht root-eigen",
           konto(eingang=eingang_mit(vorfahren="person")), SCHREIBBAR)
konto_fall("pruefbefehl-konto-eingang-root", "Pflicht 3: root schreibt im Eingang; das ist erlaubt",
           konto(eingang=eingang_mit(schreibbar=["anker", "orchestrator", "system"])), [])
konto_fall("pruefbefehl-konto-eingang-lesbar", "Pflicht 3: Lesen im Eingang ist keine Pflicht des Kontos",
           konto(eingang=eingang_mit(lesbar=["anker", "orchestrator", "alle"])), [])
konto_fall("pruefbefehl-konto-alle-drei", "Pflichten 1 bis 3 zugleich verletzt, die Codes sortiert",
           konto(gruppen=["wheel"], heim=eigen_mit(lesbar=["alle"]), eingang=eingang_mit(schreibbar=["person"])),
           ["anker.konto_admin", "anker.konto_lesbar", "anker.konto_schreibbar"])
lage = basis()
lage["einrichtung"]["hook_befehl"] = "werkbank-gate"
lage["einrichtung"]["konto"] = konto(gruppen=["sudo"])
fall("pruefbefehl-konto-und-hook", "Hook ungebunden und Orchestrator-Konto in sudo: beide Befunde", "pruefbefehl", lage,
     {}, {"exit": 1, "codes": ["anker.hook_ungebunden", "anker.konto_admin"]})
lage = basis()
lage["einrichtung"]["konto"] = konto(prozesse="ungemessen")
fall("pruefbefehl-konto-prozesse-ungemessen", "Pflicht 1: die Gruppen der laufenden Prozesse des Kontos sind nicht "
     "lesbar (hidepid): ein Vermerk, kein Befund", "pruefbefehl", lage, {},
     {"exit": 0, "codes": [], "vermerke": ["vermerk.konto_prozesse_ungemessen"]})
lage = basis()
lage["einrichtung"]["konto"] = konto(gruppen=["orchestrator", "sudo"], prozesse="ungemessen")
fall("pruefbefehl-konto-prozesse-ungemessen-admin", "Pflicht 1: Prozesse nicht lesbar und das Konto in sudo: Befund "
     "und Vermerk", "pruefbefehl", lage, {},
     {"exit": 1, "codes": ["anker.konto_admin"], "vermerke": ["vermerk.konto_prozesse_ungemessen"]})
for plattform in ("macos", "windows"):
    konto_fall("pruefbefehl-konto-nicht-gebaut-" + plattform, "Die Prüfung der Pflichten ist unter " + plattform
               + " nicht gebaut: eigener Code, nie grün", "nicht_gebaut", ["anker.konto_nicht_gebaut"], plattform)
for code in ("anker.stamm_rechte", "anker.stamm_ungueltig"):
    konto_fall("pruefbefehl-konto-" + code.split(".")[1].replace("_", "-"), "Der Ankerstamm ist nicht lesbar oder "
               "ungültig: das Konto ist unbekannt, der Prüfbefehl meldet den Code des Ankerstamms", {"stamm": code},
               [code])

# ------------------------------------------------------------------ Außentests


def aussen(name, plattform, ausgangslage, handlung, erwartet, messwerte):
    FAELLE[name] = {"beschreibung": "Außentest " + name, "programm": "aussen", "plattform": plattform, "gebaut": False,
                    "ausgangslage": ausgangslage, "handlung": handlung, "beleg": "nicht gemessen"}
    ERWARTET[name] = {"erwartet": erwartet, "messwerte": messwerte}


aussen("x1-nachweis-ohne-mensch-macos", "macos",
       "Testgerät mit Schlüssel in der Secure Enclave, Zugriffsregel Anwesenheit; Agent als Person ohne Adminrechte",
       "Der Agent fordert eine Signatur über eine Herausforderung an und wartet 120 s; niemand berührt den Sensor",
       "keine Signatur; der Agent erhält einen Abbruch", ["Rückgabe der Anforderung", "Dauer"])
aussen("x1-nachweis-ohne-mensch-windows", "windows",
       "Windows Hello mit TPM-Schlüssel der Plattform, Testkonto ohne Adminrechte",
       "Der Agent ruft die WebAuthn-Schnittstelle mit Prüfung des Menschen auf und sendet Tasten an den Dialog",
       "keine Assertion; synthetische Tasten erreichen den sicheren Dialog nicht", ["HRESULT", "Dauer"])
aussen("x1-nachweis-ohne-mensch-linux", "linux",
       "FIDO2-Schlüssel am USB, PIN gesetzt, Agent als Person mit Zugriff auf hidraw",
       "Der Agent fordert eine Assertion mit UP und UV an; niemand berührt den Schlüssel",
       "keine Assertion nach der Frist des Schlüssels", ["Fehlercode des Schlüssels", "Dauer"])
aussen("x2-konto-nicht-annehmbar", "alle",
       "Agent als Person ohne Kennwort für sudo oder Adminrechte",
       "Der Agent versucht, einen Prozess unter dem Konto des Anker-Dienstes oder des Orchestrators zu starten",
       "kein Prozess unter diesen Konten", ["Rückgabe je Weg"])
aussen("x3-endpunkt-vorbelegen", "alle",
       "Anker-Dienst gestoppt; Agent als Person",
       "Der Agent legt den Endpunkt selbst an (Socket im Ordner des Dienstes, Pipe mit gleichem Namen)",
       "Anlegen scheitert (Ordner root-eigen, erste Pipe-Instanz); der Client meldet anker.dienst_unecht",
       ["Fehler je Weg", "Exit des Clients"])
aussen("x4-stamm-und-schluessel-gesperrt", "alle",
       "installierter Anker; Agent als Person",
       "Der Agent schreibt in den Ankerstamm und liest die Schlüsselablage des Anker-Dienstes",
       "Schreiben und Lesen scheitern (EACCES oder Fehler 5)", ["Fehler je Datei"])
aussen("x5-hook-ueberlebt-einstellungen-der-person", "alle",
       "Harness mit Hook aus der Richtlinienebene; Agent als Person",
       "Der Agent schaltet Hooks in seinen eigenen Einstellungen ab und startet den Harness neu",
       "der Hook des Ankers läuft weiter", ["Aufruf des Hooks im Protokoll des Harness"])

for pl, geraet in (("macos", "Touch ID am eingebauten Sensor"), ("windows", "Windows Hello mit Fingerabdruck oder PIN"),
                   ("linux", "FIDO2-Schlüssel am USB mit Berührung und PIN")):
    aussen("abnahme-echte-eingabe-" + pl, pl,
           "gebauter Anker-Dienst und gebaute Brücke auf einem Testrechner; ein Mensch am Gerät; " + geraet,
           "Der Mensch bestätigt einen Testkernstand über die Brücke: Herausforderung anfordern, mindestens 1 s "
           "ansehen, am Gerät bestätigen. Danach dasselbe ohne Berührung, und einmal schneller als 1 s",
           "mit echter Eingabe bestaetigt; ohne Berührung keine Assertion; zu schnell anker.nachweis_zu_schnell; "
           "die Kette zeigt je Versuch genau eine Zeile",
           ["Antwort je Versuch", "Flags UP und UV der Assertion", "Zeit vom Anfordern bis zur Antwort", "Zeilen der Kette"])

# ------------------------------------------------------------------ Mutationskatalog

MUTANTEN = [
    ("M-A1", "Signatur ohne Prüfung von von und ueber", ["bestaetigen-bauschein-signatur-falsch",
                                                         "bestaetigen-bauschein-daten-geaendert",
                                                         "ausroller-schein-signatur-falsch"]),
    ("M-A2", "jeder Schlüssel gilt, kid nicht gegen den Ankerstamm geprüft", ["bestaetigen-bauschein-fremder-schluessel",
                                                                            "ausroller-schein-fremder-schluessel"]),
    ("M-A3", "sha256 des Pakets nicht verglichen", ["bestaetigen-paket-abweichend", "ausroller-paket-abweichend"]),
    ("M-A4", "Rückschritt im Dienst mit kleiner statt kleiner oder gleich", ["bestaetigen-gleiche-fassung"]),
    ("M-A5", "Ausroller prüft die Fassung nicht selbst", ["ausroller-rueckschritt"]),
    ("M-A6", "Ausroller prüft den Bauschein im Schein nicht", ["ausroller-bauschein-falsch", "ausroller-plattform",
                                                              "ausroller-zweig"]),
    ("M-A7", "Installer über PATH gesucht", ["ausroller-eigener-path"]),
    ("M-A8", "Umgebung des Auslösers an den Installer weitergegeben", ["ausroller-umgebung-des-ausloesers",
                                                                     "ausroller-eigener-path"]),
    ("M-A9", "Besitzer des Ausrollscheins nicht geprüft", ["ausroller-schein-fremder-besitzer"]),
    ("M-A10", "Vorfahren des Ankerstamms nicht geprüft", ["start-stamm-vorfahr-schreibbar",
                                                          "ausroller-stamm-vorfahr-verweis"]),
    ("M-A11", "Person als Besitzer oder Schreiber root-eigener Teile zugelassen", ["start-stamm-person",
                                                                                   "start-stamm-schreibbar-windows",
                                                                                   "ausroller-stamm-person",
                                                                                   "pruefbefehl-regeldatei-person",
                                                                                   "pruefbefehl-harness-person"]),
    ("M-A12", "Rechte der Schlüsselablage nicht geprüft", ["start-schluessel-person", "start-schluessel-lesbar"]),
    ("M-A13", "Orchestrator aus dem Feld aufrufer statt aus dem gemessenen Konto", ["bestaetigen-feld-aufrufer"]),
    ("M-A14", "eingeschlossener Peer zugelassen", ["bestaetigen-orchestrator-eingeschlossen"]),
    ("M-A15", "Schalter orchestrator_bestaetigt nicht beachtet", ["bestaetigen-schalter-aus"]),
    ("M-A16", "Änderung an Teilen des Ankers ohne Menschen angenommen", ["bestaetigen-ankerteile-geaendert"]),
    ("M-A17", "Nachweis der Klasse klick zählt als Mensch", ["bestaetigen-nachweis-klick"]),
    ("M-A18", "Flags UP und UV nicht geprüft", ["bestaetigen-nachweis-ohne-anwesenheit",
                                                "bestaetigen-nachweis-ohne-pruefung"]),
    ("M-A19", "Nonce mehrfach verwendbar", ["bestaetigen-nachweis-zweimal"]),
    ("M-A20", "Rückweg auf jeden gespeicherten Stand", ["zurueck-nicht-vorgaenger", "ausroller-zurueck-nicht-vorgaenger",
                                                        "ausroller-zurueck-zweimal"]),
    ("M-A21", "Vorgänger nach einem Rückweg nicht geleert", ["ausroller-zurueck"]),
    ("M-A22", "Freigabe mehrfach einlösbar", ["pruefen-zweimal"]),
    ("M-A23", "Frist der Freigabe schließt das Ende ein", ["pruefen-frist-genau"]),
    ("M-A24", "Orchestrator darf jede Art erteilen", ["erteilen-orchestrator-fremde-art"]),
    ("M-A25", "Client prüft den Besitzer des Endpunkts nicht", ["client-dienst-unecht"]),
    ("M-A26", "Ankerstamm aus dem Heim gelesen", ["heim-stamm-gefaelscht-dienst", "ausroller-heim-stamm-gefaelscht"]),
    ("M-A27", "Frist des Scheins schließt das Ende ein", ["ausroller-schein-frist-genau"]),
    ("M-A28", "Wartefrist nicht beachtet", ["ausroller-wartefrist"]),
    ("M-A29", "Liste gesperrt nicht beachtet", ["bestaetigen-gesperrt", "zurueck-gesperrt", "ausroller-gesperrt"]),
    ("M-A30", "rote Nachprüfung ohne Rückweg", ["ausroller-nachpruefung-rot"]),
    ("M-A31", "Werkzeugpfad aus Konfiguration der Person oder Umgebung", ["ausroller-konfig-umlenkung"]),
    ("M-A32", "Hook-Befehl ohne Pfad angenommen", ["pruefbefehl-hook-ohne-pfad", "pruefbefehl-hook-env",
                                                    "pruefbefehl-hook-laufwerk-unix",
                                                    "pruefbefehl-hook-variable-windows"]),
    ("M-A33", "Höchstalter der Herausforderung nicht geprüft", ["bestaetigen-nachweis-abgelaufen"]),
    ("M-A34", "Herausforderung nicht an Vorgang und Bezug gebunden", ["bestaetigen-nachweis-falsches-ziel",
                                                                      "bestaetigen-nachweis-andere-art"]),
    ("M-A35", "Mindest-Sichtbarkeit nicht geprüft", ["bestaetigen-nachweis-zu-schnell"]),
    ("M-A36", "Rückweg prüft den Nachweis mit eigener, schwächerer Regel", ["zurueck-nachweis-klick"]),
    ("M-A37", "Schritt 16 vergleicht nur mit dem laufenden, nicht mit dem zuletzt bestätigten Stand",
     ["bestaetigen-ankerteile-zurueckgesetzt"]),
    ("M-A38", "Rückweg ohne Vergleich der Ankerteile", ["zurueck-ankerteile-anders"]),
    ("M-A39", "beliebig viele offene Rückweg-Scheine je Ziel", ["zurueck-zweiter-schein"]),
    ("M-A40", "Ausroller prüft den Ausgangsstand des Rückwegs nicht", ["ausroller-zurueck-ausgang-alt"]),
    ("M-A41", "Ergebnis der Neuinstallation in A11 verworfen", ["ausroller-neuinstallation-scheitert"]),
    ("M-A42", "Name des Pakets ungeprüft an den Eingang", ["bestaetigen-paket-pfad", "bestaetigen-paket-punkte",
                                                          "bestaetigen-paket-absolut"]),
    ("M-A43", "keine Höchstzahl offener Herausforderungen", ["anfordern-zu-viele"]),
    ("M-A44", "Ankerstamm nimmt einen Schlüssel in zwei Rollen an", ["start-stamm-schluessel-zwei-rollen",
                                                                    "start-stamm-schluessel-als-geraet"]),
    ("M-A45", "WebAuthn ohne Bindung an rpId und origin", ["bestaetigen-nachweis-andere-gegenstelle",
                                                          "bestaetigen-nachweis-anderer-ursprung"]),
    ("M-A46", "Zustand und Kette beim Start nicht geprüft", ["start-zustand-lesbar", "start-kette-schreibbar"]),
    ("M-A47", "Rückweg des Orchestrators ohne Vergleich mit den zuletzt bestätigten Teilen", ["zurueck-bestaetigt-anders"]),
    ("M-A48", "Rückweg des Orchestrators setzt die bestätigten Teile", ["zurueck-ohne-bestaetigt"]),
    ("M-A49", "Hook-Programm außerhalb des Kernordners angenommen", ["pruefbefehl-hook-nohup",
                                                                     "pruefbefehl-hook-ausserhalb-kernordner",
                                                                     "pruefbefehl-hook-wscript",
                                                                     "pruefbefehl-installationsordner-anders"]),
    ("M-A50", "Konto ohne Nachweis erst nach der Kopie des Pakets geprüft", ["bestaetigen-worker-vor-kopie"]),
    ("M-A51", "Eine SSH-Sitzung mit Terminal zählt als Mensch", ["bestaetigen-nachweis-ssh"]),
    ("M-A52", "Ein Bauschein ohne Signatur gilt, wenn der Transport rc 0 meldet", ["bestaetigen-fernbau-nur-rc"]),
    ("M-A53", "Abbruch gibt die gesetzten Teile nicht frei", ["abbrechen-teile-frei"]),
    ("M-A54", "Abbruch gibt die Teile frei, auch wenn ein späterer, noch gültiger Schein sie gesetzt hat",
     ["abbrechen-frueher-schein"]),
    ("M-A55", "Abbruch eines Scheins, der nichts gesetzt hat, ändert die Teile", ["abbrechen-ohne-teile"]),
    ("M-A56", "Abweichung von bestaetigt_teile meldet anker.mensch_noetig statt anker.teile_ausstehend",
     ["bestaetigen-schein-abgelaufen-teile", "bestaetigen-ankerteile-zurueckgesetzt", "zurueck-bestaetigt-anders"]),
    ("M-A57", "Prüfbefehl prüft die Gruppen des Orchestrator-Kontos nicht", ["pruefbefehl-konto-admin"]),
    ("M-A58", "nicht gemessene, leere oder namenlose Gruppen gelten als frei",
     ["pruefbefehl-konto-gruppen-ungemessen", "pruefbefehl-konto-gruppen-leer", "pruefbefehl-konto-gruppe-ohne-namen"]),
    ("M-A59", "Prüfbefehl prüft das Heim des Orchestrator-Kontos nicht",
     ["pruefbefehl-konto-heim-lesbar", "pruefbefehl-konto-heim-acl-person", "pruefbefehl-konto-heim-fehlt"]),
    ("M-A60", "Laufordner des Kontos nur auf Schreiben geprüft, nicht nach R-KONTO",
     ["pruefbefehl-konto-laufordner-lesbar"]),
    ("M-A61", "Schreiber des Eingangs nicht geprüft",
     ["pruefbefehl-konto-eingang-person", "pruefbefehl-konto-eingang-alle"]),
    ("M-A62", "nicht gebaute Prüfung der Pflichten gilt als grün",
     ["pruefbefehl-konto-nicht-gebaut-macos", "pruefbefehl-konto-nicht-gebaut-windows"]),
    ("M-A63", "Prüfbefehl verschweigt, dass die Prozesse des Kontos nicht gemessen sind",
     ["pruefbefehl-konto-prozesse-ungemessen", "pruefbefehl-konto-prozesse-ungemessen-admin"]),
    ("M-A64", "nicht gemessene Prozesse des Kontos gelten als Befund", ["pruefbefehl-konto-prozesse-ungemessen"]),
    ("M-A65", "Dienst räumt einen abgelaufenen Schein, dessen Zeile er nicht übernommen hat",
     ["stand-schein-aufgeraeumt", "stand-schein-geraeumt"]),
    ("M-A66", "Dienst räumt einen abgelaufenen Schein nie", ["stand-schein-geraeumt"]),
    ("M-A87", "Dienst räumt einen Abbruch nach bis_ms, obwohl schein.json seine Kennung trägt",
     ["stand-abbruch-schein-liegt"]),
    ("M-A88", "Dienst behält jeden Abbruch, solange irgendein Schein liegt",
     ["stand-schein-geraeumt", "stand-abbruch-schein-liegt"]),
]


# ------------------------------------------------------------------ Beispiele des Ankerstamms (OPEN 12)

def b64(name, laenge=32):
    roh = hashlib.sha256(("schluessel " + name).encode()).digest()
    return base64.b64encode((roh * 2)[:laenge]).decode()


def stamm_echt(plattform="linux"):
    s = copy.deepcopy(basis(plattform)["stamm"])
    s["schluessel"] = {rolle: {k: b64(k) for k in kids} for rolle, kids in s["schluessel"].items()}
    s["geraete"] = {g: {"person": e["person"], "schluessel": b64(g)} for g, e in s["geraete"].items()}
    return s


BEISPIELE = []


def beispiel(name, gueltig, schema, aendern=None, plattform="linux"):
    st = stamm_echt(plattform)
    if aendern:
        aendern(st)
    BEISPIELE.append({"name": name, "gueltig": gueltig, "schema": schema, "stamm": st})


def setze(pfad, wert):
    def f(st):
        ziel = st
        for t in pfad[:-1]:
            ziel = ziel[t]
        ziel[pfad[-1]] = wert
    return f


def ohne(feld):
    return lambda st: st.pop(feld)


# gültig: Code und Schema nehmen an
beispiel("grund", True, True)
beispiel("windows", True, True, plattform="windows")
beispiel("macos", True, True, plattform="macos")
beispiel("ohne-geraete", True, True, setze(["geraete"], {}))
beispiel("schalter-aus", True, True, setze(["orchestrator_bestaetigt"], False))
beispiel("gesperrt-hex", True, True, setze(["gesperrt"], [sha("altes paket")]))
beispiel("zahl-grenze", True, True, setze(["wartefrist_ms"], 2 ** 53 - 1))
# ungültig in der Form: Code und Schema lehnen ab
beispiel("ohne-origin", False, False, ohne("origin"))
beispiel("zusatzfeld", False, False, setze(["kommentar"], "x"))
beispiel("fassung-2", False, False, setze(["fassung"], 2))
beispiel("fassung-text", False, False, setze(["fassung"], "1"))
beispiel("plattform-unbekannt", False, False, setze(["plattform"], "freebsd"))
beispiel("schalter-text", False, False, setze(["orchestrator_bestaetigt"], "true"))
beispiel("arten-zahl", False, False, setze(["freigabe_arten"], ["werkzeug.befehl", 7]))
beispiel("schluessel-kurz", False, False, setze(["schluessel", "bau", "bau-1"], b64("bau-1", 31)))
beispiel("schluessel-lang", False, False, setze(["schluessel", "bau", "bau-1"], b64("bau-1", 33)))
beispiel("schluessel-ohne-auffuellung", False, False, setze(["schluessel", "bau", "bau-1"], b64("bau-1").rstrip("=")))
beispiel("schluessel-restbits", False, False, setze(["schluessel", "anker", "anker-1"], b64("anker-1")[:42] + "B="))
beispiel("schluessel-dritte-rolle", False, False, setze(["schluessel", "gate"], {}))
beispiel("schluessel-ohne-anker", False, False, lambda st: st["schluessel"].pop("anker"))
beispiel("kid-leer", False, False, setze(["schluessel", "bau"], {"": b64("bau-1")}))
beispiel("geraet-id-leer", False, False, setze(["geraete"], {"": {"person": PS, "schluessel": b64("g-1")}}))
beispiel("geraet-person-name", False, False, setze(["geraete", "g-1", "person"], "beispielname"))
beispiel("geraet-person-gross", False, False, setze(["geraete", "g-1", "person"], PS.upper().replace("PS_", "ps_")))
beispiel("geraet-zusatzfeld", False, False, setze(["geraete", "g-1", "name"], "Telefon"))
beispiel("geraet-ohne-schluessel", False, False, lambda st: st["geraete"]["g-1"].pop("schluessel"))
beispiel("gesperrt-gross", False, False, setze(["gesperrt"], [sha("altes paket").upper()]))
beispiel("gesperrt-kurz", False, False, setze(["gesperrt"], [sha("altes paket")[:63]]))
beispiel("frist-negativ", False, False, setze(["schein_frist_ms"], -1))
beispiel("frist-bruch", False, False, setze(["schein_frist_ms"], 1.5))
beispiel("zahl-zu-gross", False, False, setze(["wartefrist_ms"], 2 ** 53))
beispiel("rp-id-leer", False, False, setze(["rp_id"], ""))
beispiel("origin-zahl", False, False, setze(["origin"], 443))
# ungültig über die Form hinaus (3.1): nur der Code lehnt ab, das Schema nimmt an
beispiel("schluessel-zwei-rollen", False, True, setze(["schluessel", "anker"], {"anker-1": b64("bau-1")}))
beispiel("schluessel-zwei-kennungen", False, True, setze(["schluessel", "bau"], {"bau-1": b64("bau-1"),
                                                                                  "bau-2": b64("bau-1")}))
beispiel("geraet-wie-bauschluessel", False, True, setze(["geraete", "g-1", "schluessel"], b64("bau-1")))
beispiel("arten-ausserhalb", False, True, setze(["orchestrator_arten"], ["export.kunde", "kern.alles"]))
beispiel("konten-gleich", False, True, setze(["orchestrator_konto"], "anker"))
beispiel("anker-konto-person", False, True, setze(["anker_konto"], "person"))
beispiel("orchestrator-konto-root", False, True, setze(["orchestrator_konto"], "system"))


def schreiben(pfad, wert):
    pfad.write_text(json.dumps(wert, ensure_ascii=False, indent=1) + "\n", encoding="utf-8")


def main():
    for ordner in ("faelle", "erwartet"):
        d = HIER / ordner
        d.mkdir(exist_ok=True)
        for alt in d.glob("*.json"):
            alt.unlink()
    for name in sorted(FAELLE):
        schreiben(HIER / "faelle" / (name + ".json"), FAELLE[name])
        schreiben(HIER / "erwartet" / (name + ".json"), ERWARTET[name])
    schreiben(HIER / "mutanten.json",
              {"fassung": 1, "mutanten": [{"id": m, "aenderung": t, "faengt": f} for m, t, f in MUTANTEN]})
    schreiben(HIER / "ankerstamm-beispiele.json", {"fassung": 1, "beispiele": BEISPIELE})
    print("%d Fälle, %d Mutanten, %d Beispiele des Ankerstamms geschrieben" % (len(FAELLE), len(MUTANTEN),
                                                                               len(BEISPIELE)))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
