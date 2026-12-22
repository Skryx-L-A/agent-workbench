#!/usr/bin/env python3
"""Erzeugt die sichtbaren Fälle des Vertrags Modellwahl (faelle/, erwartet/).

Aufruf: python3 -I rust/spec/modellwahl/bau-faelle.py
Fünf Arten (README.md, Abschnitt „Fälle“):
- `messung`: eine Antwort der Quelle wird zur erkannten Liste;
- `liste`: eine Liste ist gültig oder nicht;
- `wahl`: Liste, Zeitpunkt und Start ergeben Start, Abbruch (Worker) oder Rückfall (vom Menschen gestartet);
- `werkbankwahl`: Liste, Zeitpunkt, Modell der Route und Effort ergeben das Modell von Weg (b) oder kein wählbares Modell.
- `paar`: Harness, Anbieter, Modell, Berater, die Paare des Admins und die Datenklassen ergeben die Empfänger oder eine Sperre
  (Abschnitt 10, Nachtrag A199).
- `freigabe`, `wegfall`, `wiederkehr`, `erkennung`: die Freigabe der Modelle je Anbieter und Modell, die weggefallenen Modelle
  mit ihrem Hinweis, die Folge von Messungen und der Anlass einer Messung (Abschnitt 13, Nachtrag A196).
Dazu faehigkeiten.json: die feste Tabelle der Fähigkeiten je Harness (Abschnitt 10). Dazu glieder.json: die Namen der Regel „`auto` als eigenes Glied“, gesperrt und frei (Abschnitt 4, Nachtrag 2).
Die erwarteten Werte stehen hier von Hand; pruefen.py rechnet sie mit einer eigenen Umsetzung der Regeln nach.
"""
import json
import shutil
from pathlib import Path

HIER = Path(__file__).resolve().parent

T = 1_000_000_000          # neutraler Zeitpunkt der Messung in ms
HOECHSTDAUER_MS = 86_400_000
STUFEN_HALTER = ["none", "low", "medium", "high", "xhigh", "max"]
PI_DENKEN = ["off", "minimal", "low", "medium", "high"]
PI_OHNE = ["off"]
OPENCODE_DENKEN = ["low", "medium", "high"]
ORDNER = "/heim/beispiel/projekt"


def eintrag(modell, verfuegbar="ja", grund=None, efforts=None):
    return {"modell": modell, "verfuegbar": verfuegbar, "grund": grund, "efforts": efforts}


def liste(harness, modelle, anbieter=None, quelle=None, stand="gemessen", grund=None, gemessen_ms=T, verworfen=0,
          abgeschnitten=False):
    if anbieter is None:
        anbieter = "copilot" if harness == "copilot" else "wb-lokal"
    if quelle is None:
        quelle = "halter-get-models" if harness == "copilot" else "lokal-api-tags"
    return {"fassung": 1, "harness": harness, "anbieter": anbieter, "quelle": quelle, "stand": stand, "grund": grund,
            "gemessen_ms": gemessen_ms, "verworfen": verworfen, "abgeschnitten": abgeschnitten, "modelle": modelle}


def halter_modell(stufen, picker, policy):
    return {"capabilities.supports.reasoning_effort": stufen, "model_picker_enabled": picker, "policy.state": policy}


FAELLE = {}


def fall(name, eingabe, erwartet):
    assert name not in FAELLE, name
    FAELLE[name] = (eingabe, erwartet)


# ---- messung: copilot (die Zeile halter.antwortform von GET /models, Feld modelle) -----------------------------------

I8C = {
    "claude-haiku-4.5": halter_modell(None, False, "enabled"),
    "gpt-4o-mini": halter_modell(None, False, "disabled"),
    "gpt-6-luna": halter_modell(STUFEN_HALTER, False, "enabled"),
    "mai-code-1.1-flash": halter_modell(["low", "medium", "high"], False, "enabled"),
}
I8C_LISTE = liste("copilot", [
    eintrag("claude-haiku-4.5", "nein", "picker_aus", []),
    eintrag("gpt-4o-mini", "nein", "policy_disabled", []),
    eintrag("gpt-6-luna", "nein", "picker_aus", STUFEN_HALTER),
    eintrag("mai-code-1.1-flash", "nein", "picker_aus", ["low", "medium", "high"]),
])
fall("messung-copilot-picker-aus", {"art": "messung", "harness": "copilot", "gemessen_ms": T,
                                    "antwort": {"status": 200, "form": "json", "modelle": I8C}}, {"liste": I8C_LISTE})

WAEHLBAR = {
    "gpt-6-luna": halter_modell(STUFEN_HALTER, True, "enabled"),
    "modell-b": halter_modell("anderer", True, "enabled"),
    "modell-c": halter_modell(["low"], True, None),
    "modell-d": halter_modell(["low"], None, "enabled"),
    "modell-e": halter_modell(["low"], True, "anderer"),
    "modell-f": halter_modell(None, True, "enabled"),
}
WAEHLBAR_LISTE = liste("copilot", [
    eintrag("gpt-6-luna", "ja", None, STUFEN_HALTER),
    eintrag("modell-b", "ja", None, None),
    eintrag("modell-c", "nicht_geprueft", "policy_fehlt", ["low"]),
    eintrag("modell-d", "nicht_geprueft", "picker_fehlt", ["low"]),
    eintrag("modell-e", "nein", "policy_anderer", ["low"]),
    eintrag("modell-f", "ja", None, []),
])
fall("messung-copilot-gruende", {"art": "messung", "harness": "copilot", "gemessen_ms": T,
                                 "antwort": {"status": 200, "form": "json", "modelle": WAEHLBAR}}, {"liste": WAEHLBAR_LISTE})

fall("messung-copilot-namen-verworfen", {"art": "messung", "harness": "copilot", "gemessen_ms": T, "antwort": {
    "status": 200, "form": "json", "modelle": {
        "a-abcdefghijklmnopqrstu": halter_modell(None, True, "enabled"),
        "ghp_kurz": halter_modell(None, True, "enabled"),
        "mit leer": halter_modell(None, True, "enabled"),
        "modell-secret-x": halter_modell(None, True, "enabled"),
        "ok-modell": halter_modell(["low"], True, "enabled"),
    }}}, {"liste": liste("copilot", [eintrag("ok-modell", "ja", None, ["low"])], verworfen=4)})

fall("messung-copilot-keine-messung", {"art": "messung", "harness": "copilot", "gemessen_ms": None, "antwort": None},
     {"liste": liste("copilot", [], stand="nicht_geprueft", grund="keine_messung", gemessen_ms=None)})
fall("messung-copilot-status-400", {"art": "messung", "harness": "copilot", "gemessen_ms": T,
                                    "antwort": {"status": 400, "form": "json", "modelle": {}}},
     {"liste": liste("copilot", [], stand="nicht_geprueft", grund="antwort_ungueltig")})
# 401 und 403 heißen `nicht_berechtigt`, jeder andere Status ohne 200 bleibt `antwort_ungueltig` (Entscheid des Orchestrators,
# 29.11.2026; gemessen im Lauf mit Konto vom 29.11.2026)
for status, grund in ((401, "nicht_berechtigt"), (403, "nicht_berechtigt"), (500, "antwort_ungueltig")):
    fall(f"messung-copilot-status-{status}", {"art": "messung", "harness": "copilot", "gemessen_ms": T,
                                              "antwort": {"status": status, "form": "json", "modelle": {}}},
         {"liste": liste("copilot", [], stand="nicht_geprueft", grund=grund)})
fall("messung-copilot-kein-json", {"art": "messung", "harness": "copilot", "gemessen_ms": T,
                                   "antwort": {"status": 200, "form": "kein_json", "modelle": {}}},
     {"liste": liste("copilot", [], stand="nicht_geprueft", grund="antwort_ungueltig")})

VIELE = {f"m-{i:03d}": halter_modell(None, True, "enabled") for i in range(1, 202)}
fall("messung-copilot-201-modelle", {"art": "messung", "harness": "copilot", "gemessen_ms": T,
                                     "antwort": {"status": 200, "form": "json", "modelle": VIELE}},
     {"liste": liste("copilot", [eintrag(f"m-{i:03d}", "ja", None, []) for i in range(1, 201)], abgeschnitten=True)})

# ---- messung: lokaler Server (GET <ziel>/models, wahlweise GET /api/tags) ------------------------------------------

V1 = {"status": 200, "koerper": {"object": "list", "data": [
    {"id": "qwen3:8b", "object": "model"}, {"id": "embeddinggemma:latest", "object": "model"},
    {"id": "granite4:micro", "object": "model"}, {"id": "huihui_ai/qwen3-abliterated:4b", "object": "model"}]}}
TAGS = {"status": 200, "koerper": {"models": [
    {"name": "qwen3:8b", "capabilities": ["completion", "tools", "thinking"]},
    {"name": "embeddinggemma:latest", "capabilities": ["embedding"]},
    {"name": "granite4:micro", "capabilities": ["completion", "tools"]},
    {"name": "huihui_ai/qwen3-abliterated:4b", "capabilities": ["completion", "tools", "thinking"]}]}}


def lokal(harness, v1, tags, gemessen_ms=T):
    return {"art": "messung", "harness": harness, "anbieter": "wb-lokal", "ziel": "http://127.0.0.1:11434/v1",
            "gemessen_ms": gemessen_ms, "v1_models": v1, "api_tags": tags}


fall("messung-pi-tags", lokal("pi", V1, TAGS), {"liste": liste("pi", [
    eintrag("qwen3:8b", "ja", None, PI_DENKEN),
    eintrag("embeddinggemma:latest", "nein", "kein_chat", PI_OHNE),
    eintrag("granite4:micro", "ja", None, PI_OHNE),
    eintrag("huihui_ai/qwen3-abliterated:4b", "ja", None, PI_DENKEN)])})
fall("messung-opencode-tags", lokal("opencode", V1, TAGS), {"liste": liste("opencode", [
    eintrag("qwen3:8b", "ja", None, OPENCODE_DENKEN),
    eintrag("embeddinggemma:latest", "nein", "kein_chat", []),
    eintrag("granite4:micro", "ja", None, []),
    eintrag("huihui_ai/qwen3-abliterated:4b", "ja", None, OPENCODE_DENKEN)])})
fall("messung-pi-nur-v1", lokal("pi", V1, None), {"liste": liste("pi", [
    eintrag("qwen3:8b", "ja", None, None), eintrag("embeddinggemma:latest", "ja", None, None),
    eintrag("granite4:micro", "ja", None, None), eintrag("huihui_ai/qwen3-abliterated:4b", "ja", None, None)],
    quelle="lokal-v1-models")})
fall("messung-pi-tags-status-500", lokal("pi", V1, {"status": 500, "koerper": None}), {"liste": liste("pi", [
    eintrag("qwen3:8b", "ja", None, None), eintrag("embeddinggemma:latest", "ja", None, None),
    eintrag("granite4:micro", "ja", None, None), eintrag("huihui_ai/qwen3-abliterated:4b", "ja", None, None)],
    quelle="lokal-v1-models")})
fall("messung-pi-tags-teilweise", lokal("pi", V1, {"status": 200, "koerper": {"models": [
    {"name": "qwen3:8b", "capabilities": ["completion", "thinking"]}]}}), {"liste": liste("pi", [
        eintrag("qwen3:8b", "ja", None, PI_DENKEN), eintrag("embeddinggemma:latest", "ja", None, None),
        eintrag("granite4:micro", "ja", None, None), eintrag("huihui_ai/qwen3-abliterated:4b", "ja", None, None)])})
fall("messung-pi-nicht-erreichbar", lokal("pi", {"status": None, "koerper": None}, None),
     {"liste": liste("pi", [], quelle="lokal-v1-models", stand="nicht_geprueft", grund="quelle_nicht_erreichbar")})
fall("messung-opencode-antwort-ungueltig", lokal("opencode", {"status": 200, "koerper": {"data": "qwen3:8b"}}, None),
     {"liste": liste("opencode", [], quelle="lokal-v1-models", stand="nicht_geprueft", grund="antwort_ungueltig")})
# `v1_models` ist die letzte Antwort: nach 401 oder 403 die mit dem Schlüssel der Route, ohne Schlüssel die erste
for h, status, grund in (("pi", 401, "nicht_berechtigt"), ("opencode", 403, "nicht_berechtigt"),
                         ("pi", 500, "antwort_ungueltig")):
    fall(f"messung-{h}-status-{status}", lokal(h, {"status": status, "koerper": {"error": {"code": "x"}}}, None),
         {"liste": liste(h, [], quelle="lokal-v1-models", stand="nicht_geprueft", grund=grund)})
fall("messung-pi-namen", lokal("pi", {"status": 200, "koerper": {"data": [
    {"id": "q:8b"}, {"id": "q:8b"}, {"id": 42}, {"id": "x" * 129}, {"id": "modell-token"},
    {"id": "huihui_ai/qwen3-abliterated:4b-41k"}, {}]}}, None),
    {"liste": liste("pi", [eintrag("q:8b", "ja", None, None), eintrag("huihui_ai/qwen3-abliterated:4b-41k", "ja", None, None)],
                    quelle="lokal-v1-models", verworfen=5)})

# ---- liste: Form einer gelesenen Liste ----------------------------------------------------------------------------

GUELTIG_PI = liste("pi", [eintrag("qwen3:8b", "ja", None, PI_DENKEN), eintrag("granite4:micro", "ja", None, PI_OHNE)])


def anders(basis, **felder):
    neu = json.loads(json.dumps(basis))
    neu.update(felder)
    return neu


def anders_eintrag(basis, i, **felder):
    neu = json.loads(json.dumps(basis))
    neu["modelle"][i].update(felder)
    return neu


UNGUELTIG = {"gueltig": False, "code": "modellwahl.liste_ungueltig"}
fall("liste-gueltig-copilot", {"art": "liste", "liste": WAEHLBAR_LISTE}, {"gueltig": True})
fall("liste-gueltig-pi", {"art": "liste", "liste": GUELTIG_PI}, {"gueltig": True})
fall("liste-gueltig-nicht-geprueft", {"art": "liste", "liste": liste(
    "copilot", [], stand="nicht_geprueft", grund="keine_messung", gemessen_ms=None)}, {"gueltig": True})
fall("liste-schluessel-unbekannt", {"art": "liste", "liste": anders(GUELTIG_PI, schluessel="wert")}, UNGUELTIG)
fall("liste-fassung-2", {"art": "liste", "liste": anders(GUELTIG_PI, fassung=2)}, UNGUELTIG)
fall("liste-gemessen-mit-grund", {"art": "liste", "liste": anders(GUELTIG_PI, grund="keine_messung")}, UNGUELTIG)
fall("liste-gemessen-ohne-zeit", {"art": "liste", "liste": anders(GUELTIG_PI, gemessen_ms=None)}, UNGUELTIG)
fall("liste-nicht-geprueft-ohne-grund", {"art": "liste", "liste": anders(GUELTIG_PI, stand="nicht_geprueft", modelle=[])},
     UNGUELTIG)
fall("liste-nicht-geprueft-mit-modellen", {"art": "liste", "liste": anders(GUELTIG_PI, stand="nicht_geprueft",
                                                                           grund="antwort_ungueltig")}, UNGUELTIG)
fall("liste-name-doppelt", {"art": "liste", "liste": anders_eintrag(GUELTIG_PI, 1, modell="qwen3:8b")}, UNGUELTIG)
fall("liste-name-tokenaehnlich", {"art": "liste", "liste": anders_eintrag(GUELTIG_PI, 1, modell="modell-credential")},
     UNGUELTIG)
fall("liste-name-zeichen", {"art": "liste", "liste": anders_eintrag(GUELTIG_PI, 1, modell="qwen3 8b")}, UNGUELTIG)
fall("liste-effort-fremd-pi", {"art": "liste", "liste": anders_eintrag(GUELTIG_PI, 0, efforts=["none"])}, UNGUELTIG)
fall("liste-effort-fremd-copilot", {"art": "liste", "liste": anders_eintrag(WAEHLBAR_LISTE, 0, efforts=["off"])}, UNGUELTIG)
fall("liste-grund-fremd-harness", {"art": "liste", "liste": anders_eintrag(GUELTIG_PI, 1, verfuegbar="nein",
                                                                           grund="picker_aus")}, UNGUELTIG)
fall("liste-ja-mit-grund", {"art": "liste", "liste": anders_eintrag(GUELTIG_PI, 0, grund="kein_chat")}, UNGUELTIG)
fall("liste-nein-ohne-grund", {"art": "liste", "liste": anders_eintrag(GUELTIG_PI, 0, verfuegbar="nein")}, UNGUELTIG)
fall("liste-quelle-fremd-harness", {"art": "liste", "liste": anders(GUELTIG_PI, quelle="halter-get-models")}, UNGUELTIG)

# ---- wahl: Start eines Workers und eines vom Menschen gestarteten Laufs ----------------------------------------------

COPILOT_JA = liste("copilot", [eintrag("gpt-6-luna", "ja", None, STUFEN_HALTER), eintrag("modell-b", "ja", None, None),
                               eintrag("modell-d", "nicht_geprueft", "picker_fehlt", ["low"]),
                               eintrag("modell-f", "ja", None, [])])
PI_LISTE = liste("pi", [eintrag("qwen3:8b", "ja", None, PI_DENKEN), eintrag("granite4:micro", "ja", None, PI_OHNE),
                        eintrag("embeddinggemma:latest", "nein", "kein_chat", PI_OHNE)])
OPENCODE_LISTE = liste("opencode", [eintrag("qwen3:8b", "ja", None, OPENCODE_DENKEN)])


def wahl(lst, harness, modell, effort, worker, jetzt=T + 1000, route_modell="wie-start", grenze=False):
    # Eine lokale Route trägt ihr Modell immer (Vertrag 1, Stufe 15), eine Cloud-Route hier ohne, wenn nichts anderes steht.
    if route_modell == "wie-start":
        route_modell = None if harness == "copilot" else modell
    return {"art": "wahl", "liste": lst, "jetzt_ms": jetzt,
            "start": {"harness": harness, "modell": modell, "effort": effort, "worker": worker, "arbeitsordner": ORDNER,
                      "route_modell": route_modell, "grenze": grenze}}


def start(modell, effort):
    return {"ergebnis": "start", "modell": modell, "effort": effort}


def abbruch(code):
    return {"ergebnis": "abbruch", "exit": 69, "code": "lauf." + code}


def rueckfall(weg, modell, hinweis):
    return {"ergebnis": "rueckfall", "weg": weg, "modell": modell, "hinweis": "modellwahl." + hinweis}


def werkbank(weg, modell, hinweis):
    """Weg (b), die Wahl der Werkbank (Abschnitt 5, Regel „tragfähig“ Punkt 2)."""
    return dict(rueckfall(weg, modell, hinweis), wahl="werkbank")


def ende(hinweis):
    """Kein tragfähiger Rückfall: Ende ohne Startdatei, der Hinweis der Lage als Grund (Regel „tragfähig“ Punkt 3)."""
    return {"ergebnis": "ende", "code": "modellwahl.kein_waehlbares_modell", "grund": "modellwahl." + hinweis}


fall("wahl-worker-gueltig", wahl(COPILOT_JA, "copilot", "gpt-6-luna", "low", True), start("gpt-6-luna", "low"))
fall("wahl-worker-modell-fehlt", wahl(COPILOT_JA, "copilot", "gpt-7", "low", True), abbruch("modell_nicht_waehlbar"))
fall("wahl-worker-picker-aus", wahl(I8C_LISTE, "copilot", "gpt-6-luna", "low", True), abbruch("modell_nicht_waehlbar"))
fall("wahl-worker-eintrag-nicht-geprueft", wahl(COPILOT_JA, "copilot", "modell-d", "low", True),
     abbruch("modell_nicht_waehlbar"))
fall("wahl-worker-effort", wahl(COPILOT_JA, "copilot", "gpt-6-luna", "minimal", True), abbruch("effort_nicht_waehlbar"))
fall("wahl-worker-modell-vor-effort", wahl(COPILOT_JA, "copilot", "gpt-7", "minimal", True),
     abbruch("modell_nicht_waehlbar"))
fall("wahl-worker-none-ohne-stufen", wahl(COPILOT_JA, "copilot", "modell-f", "none", True), start("modell-f", "none"))
fall("wahl-worker-low-ohne-stufen", wahl(COPILOT_JA, "copilot", "modell-f", "low", True), abbruch("effort_nicht_waehlbar"))
fall("wahl-worker-stufen-unbekannt", wahl(COPILOT_JA, "copilot", "modell-b", "low", True), abbruch("effort_nicht_waehlbar"))
fall("wahl-worker-stufen-unbekannt-none", wahl(COPILOT_JA, "copilot", "modell-b", "none", True), start("modell-b", "none"))
fall("wahl-worker-keine-liste", wahl(None, "copilot", "gpt-6-luna", "low", True), abbruch("modellwahl_nicht_geprueft"))
fall("wahl-worker-liste-nicht-geprueft", wahl(liste("copilot", [], stand="nicht_geprueft", grund="keine_messung",
                                                    gemessen_ms=None), "copilot", "gpt-6-luna", "low", True),
     abbruch("modellwahl_nicht_geprueft"))
fall("wahl-worker-genau-hoechstdauer", wahl(COPILOT_JA, "copilot", "gpt-6-luna", "low", True, jetzt=T + HOECHSTDAUER_MS),
     start("gpt-6-luna", "low"))
fall("wahl-worker-zu-alt", wahl(COPILOT_JA, "copilot", "gpt-6-luna", "low", True, jetzt=T + HOECHSTDAUER_MS + 1),
     abbruch("modellwahl_nicht_geprueft"))
fall("wahl-worker-aus-der-zukunft", wahl(COPILOT_JA, "copilot", "gpt-6-luna", "low", True, jetzt=T - 1),
     abbruch("modellwahl_nicht_geprueft"))
fall("wahl-worker-liste-ungueltig", wahl(anders(COPILOT_JA, fassung=2), "copilot", "gpt-6-luna", "low", True),
     abbruch("modellwahl_nicht_geprueft"))
fall("wahl-worker-fremder-harness", wahl(PI_LISTE, "copilot", "qwen3:8b", "low", True), abbruch("modellwahl_nicht_geprueft"))
fall("wahl-worker-gross-klein", wahl(COPILOT_JA, "copilot", "GPT-6-luna", "low", True), abbruch("modell_nicht_waehlbar"))
fall("wahl-worker-pi-gueltig", wahl(PI_LISTE, "pi", "qwen3:8b", "low", True), start("qwen3:8b", "low"))
fall("wahl-worker-pi-ohne-effort", wahl(PI_LISTE, "pi", "qwen3:8b", None, True), start("qwen3:8b", None))
fall("wahl-worker-pi-off-ohne-denken", wahl(PI_LISTE, "pi", "granite4:micro", "off", True), start("granite4:micro", "off"))
fall("wahl-worker-pi-low-ohne-denken", wahl(PI_LISTE, "pi", "granite4:micro", "low", True),
     abbruch("effort_nicht_waehlbar"))
fall("wahl-worker-pi-kein-chat", wahl(PI_LISTE, "pi", "embeddinggemma:latest", None, True), abbruch("modell_nicht_waehlbar"))
fall("wahl-worker-opencode-none", wahl(OPENCODE_LISTE, "opencode", "qwen3:8b", "none", True),
     abbruch("effort_nicht_waehlbar"))
fall("wahl-worker-opencode-high", wahl(OPENCODE_LISTE, "opencode", "qwen3:8b", "high", True), start("qwen3:8b", "high"))

fall("wahl-worker-route-mit-modell", wahl(I8C_LISTE, "copilot", "gpt-6-luna", "low", True, route_modell="gpt-6-luna"),
     abbruch("modell_nicht_waehlbar"))

# Vom Menschen gestartet: Regel „tragfähig“ (Abschnitt 5; Entscheid des Orchestrators, 01.12.2026, Fund 3 der Prüfrunde).
# Rückfall (a), das Modell der Route oder des Starts, ohne Effort-Option, mit einer passenden Grenze der neutrale Effort
# ausdrücklich; (a) trägt nach der Tabelle bei `pi` und `opencode`, bei `copilot` nicht (gemessen 400). Bei `copilot` darum
# (b) die Wahl der Werkbank mit dem Effort des Rückfalls (`ohne_effort`: `medium`; `neutraler_effort`: `none`), nie in Lage 1;
# sonst Ende `modellwahl.kein_waehlbares_modell`. Der Weg ohne Modell ist nie der Rückfall (gemessen: ohne --model kein
# Chat-Aufruf).
fall("wahl-mensch-gueltig", wahl(COPILOT_JA, "copilot", "gpt-6-luna", "high", False), start("gpt-6-luna", "high"))
fall("wahl-mensch-keine-waehlbar", wahl(I8C_LISTE, "copilot", "gpt-6-luna", "low", False), ende("keine_waehlbar"))
fall("wahl-mensch-modell", wahl(COPILOT_JA, "copilot", "gpt-7", "low", False),
     werkbank("ohne_effort", "gpt-6-luna", "modell_nicht_waehlbar"))
fall("wahl-mensch-effort", wahl(COPILOT_JA, "copilot", "gpt-6-luna", "minimal", False),
     werkbank("ohne_effort", "gpt-6-luna", "effort_nicht_waehlbar"))
fall("wahl-mensch-keine-liste", wahl(None, "copilot", "gpt-6-luna", "low", False), ende("nicht_geprueft"))
# Lage 1 mit einer Liste, die Einträge `ja` hat (zu alt): (b) gilt nie in Lage 1.
fall("wahl-mensch-zu-alt", wahl(COPILOT_JA, "copilot", "gpt-6-luna", "low", False, jetzt=T + HOECHSTDAUER_MS + 1),
     ende("nicht_geprueft"))
# (b) mit dem Effort des Rückfalls: `modell-f` hat keine Stufen, `medium` ist dort nicht wählbar; `gpt-6-luna` fehlt hier.
fall("wahl-mensch-werkbank-effort", wahl(liste("copilot", [eintrag("modell-f", "ja", None, []),
                                                           eintrag("modell-g", "ja", None, ["low", "medium"])]),
                                         "copilot", "gpt-7", "low", False),
     werkbank("ohne_effort", "modell-g", "modell_nicht_waehlbar"))
fall("wahl-mensch-ohne-modell", wahl(None, "copilot", None, None, False), start(None, None))
fall("wahl-mensch-pi-modell", wahl(PI_LISTE, "pi", "qwen3:14b", "low", False),
     rueckfall("ohne_effort", "qwen3:14b", "modell_nicht_waehlbar"))
fall("wahl-mensch-pi-nicht-geprueft", wahl(None, "pi", "qwen3:8b", "low", False),
     rueckfall("ohne_effort", "qwen3:8b", "nicht_geprueft"))

# Route und Grenze beim Rückfall: Die Vorgabe der Firma gilt. Das Modell der Route bleibt; mit Grenze der neutrale Effort.
fall("wahl-mensch-route-mit-modell", wahl(I8C_LISTE, "copilot", "gpt-6-luna", "low", False, route_modell="gpt-6-luna"),
     ende("keine_waehlbar"))
fall("wahl-mensch-route-mit-modell-nicht-geprueft", wahl(None, "copilot", "gpt-6-luna", "low", False,
                                                         route_modell="gpt-6-luna"),
     ende("nicht_geprueft"))
# Festes Modell der Route bei (b): nur dieses zählt. `modell-b` hat unbekannte Stufen: ohne Grenze (`medium`) Ende, mit Grenze
# (`none`, neutral) wählbar.
fall("wahl-mensch-route-werkbank-ende", wahl(COPILOT_JA, "copilot", "gpt-7", "low", False, route_modell="modell-b"),
     ende("modell_nicht_waehlbar"))
fall("wahl-mensch-route-werkbank", wahl(COPILOT_JA, "copilot", "gpt-7", "low", False, route_modell="modell-b", grenze=True),
     werkbank("neutraler_effort", "modell-b", "modell_nicht_waehlbar"))
fall("wahl-mensch-grenze", wahl(COPILOT_JA, "copilot", "gpt-7", "low", False, grenze=True),
     werkbank("neutraler_effort", "gpt-6-luna", "modell_nicht_waehlbar"))
fall("wahl-mensch-grenze-nicht-geprueft", wahl(None, "copilot", "gpt-6-luna", "low", False, grenze=True),
     ende("nicht_geprueft"))
fall("wahl-mensch-grenze-effort", wahl(COPILOT_JA, "copilot", "gpt-6-luna", "minimal", False, grenze=True),
     werkbank("neutraler_effort", "gpt-6-luna", "effort_nicht_waehlbar"))
fall("wahl-mensch-grenze-gueltig", wahl(COPILOT_JA, "copilot", "gpt-6-luna", "high", False, grenze=True),
     start("gpt-6-luna", "high"))
fall("wahl-mensch-pi-grenze", wahl(PI_LISTE, "pi", "granite4:micro", "low", False, grenze=True),
     rueckfall("neutraler_effort", "granite4:micro", "effort_nicht_waehlbar"))

# `auto` ist nie wählbar, in keiner Schreibweise (Abschnitt 4; Entscheid des Orchestrators, 29.11.2026): --model auto lässt die
# CLI POST /auto rufen, und das gibt ihr ein access_token. Ein Eintrag `auto` mit `ja` zählt auch für Lage 2 nicht.
AUTO_ZUERST = liste("copilot", [eintrag("auto", "ja", None, STUFEN_HALTER), eintrag("gpt-6-luna", "ja", None, STUFEN_HALTER)])
NUR_AUTO = liste("copilot", [eintrag("auto", "ja", None, STUFEN_HALTER),
                             eintrag("gpt-6-luna", "nein", "policy_disabled", STUFEN_HALTER)])
fall("wahl-worker-auto", wahl(AUTO_ZUERST, "copilot", "auto", "none", True), abbruch("modell_nicht_waehlbar"))
fall("wahl-worker-auto-gross", wahl(liste("copilot", [eintrag("AUTO", "ja", None, STUFEN_HALTER)]), "copilot", "AUTO", "none",
                                    True), abbruch("modell_nicht_waehlbar"))
fall("wahl-mensch-nur-auto", wahl(NUR_AUTO, "copilot", "gpt-6-luna", "low", False), ende("keine_waehlbar"))
# `auto` nimmt nie Weg (a), auch wo (a) nach der Tabelle trägt: Bei `pi` ist das Modell der Route hier `auto`, (b) zählt nur dieses.
fall("wahl-mensch-pi-auto", wahl(PI_LISTE, "pi", "auto", "low", False), ende("modell_nicht_waehlbar"))


# ---- werkbankwahl: Weg (b) des Rückfalls, die Wahl der Werkbank aus der Liste (Abschnitt 5, Regel „tragfähig“ Punkt 2) ---

def werkbankwahl(lst, harness, effort, route_modell=None, jetzt=T + 1000):
    return {"art": "werkbankwahl", "liste": lst, "jetzt_ms": jetzt, "harness": harness, "route_modell": route_modell,
            "effort": effort}


def gewaehlt(modell):
    return {"ergebnis": "modell", "modell": modell}


KEIN_WAEHLBARES = {"ergebnis": "kein_waehlbares_modell", "code": "modellwahl.kein_waehlbares_modell"}

fall("werkbankwahl-gueltig", werkbankwahl(COPILOT_JA, "copilot", "low"), gewaehlt("gpt-6-luna"))
fall("werkbankwahl-route-modell", werkbankwahl(COPILOT_JA, "copilot", "none", route_modell="modell-b"), gewaehlt("modell-b"))
fall("werkbankwahl-effort", werkbankwahl(COPILOT_JA, "copilot", "minimal"), KEIN_WAEHLBARES)
fall("werkbankwahl-keine-liste", werkbankwahl(None, "copilot", "none"), KEIN_WAEHLBARES)
fall("werkbankwahl-auto-zuerst", werkbankwahl(AUTO_ZUERST, "copilot", "none"), gewaehlt("gpt-6-luna"))
fall("werkbankwahl-auto-gross-zuerst", werkbankwahl(liste("copilot", [eintrag("Auto", "ja", None, STUFEN_HALTER),
                                                                       eintrag("gpt-6-luna", "ja", None, STUFEN_HALTER)]),
                                                    "copilot", "none"), gewaehlt("gpt-6-luna"))
fall("werkbankwahl-nur-auto", werkbankwahl(NUR_AUTO, "copilot", "none"), KEIN_WAEHLBARES)
fall("werkbankwahl-route-auto", werkbankwahl(AUTO_ZUERST, "copilot", "none", route_modell="auto"), KEIN_WAEHLBARES)

# Nachtrag 2 (Entscheid des Orchestrators, 29.11.2026): nie wählbar ist jeder Name mit `auto` als eigenem Glied (Glieder trennen
# . - _ : / @ +); gpt-5.6-luna-free-auto stand am 29.11.2026 in der gemessenen Liste von individual. autopilot bleibt möglich.
GLIED_AUTO_ZUERST = liste("copilot", [eintrag("gpt-5.6-luna-free-auto", "ja", None, STUFEN_HALTER),
                                      eintrag("a.auto.b", "ja", None, STUFEN_HALTER),
                                      eintrag("autopilot", "ja", None, STUFEN_HALTER),
                                      eintrag("gpt-6-luna", "ja", None, STUFEN_HALTER)])
fall("werkbankwahl-glied-auto-zuerst", werkbankwahl(GLIED_AUTO_ZUERST, "copilot", "none"), gewaehlt("autopilot"))
fall("werkbankwahl-route-glied-auto", werkbankwahl(GLIED_AUTO_ZUERST, "copilot", "none",
                                                    route_modell="gpt-5.6-luna-free-auto"), KEIN_WAEHLBARES)
fall("wahl-worker-glied-auto", wahl(GLIED_AUTO_ZUERST, "copilot", "gpt-5.6-luna-free-auto", "none", True),
     abbruch("modell_nicht_waehlbar"))
fall("wahl-worker-autopilot", wahl(GLIED_AUTO_ZUERST, "copilot", "autopilot", "none", True), start("autopilot", "none"))


# ---- faehigkeiten.json und paar: Berater je Worker (Abschnitt 10, Nachtrag A199; Entscheid des Orchestrators, 04.12.2026) ----
# Die feste Tabelle der Fähigkeiten je Harness. Quelle: die Dokumentation der Harnesses, gelesen am 04.12.2026 (A199); nichts
# davon kommt aus dem Netz zur Laufzeit. Nur `ja` ist wählbar.

def faehig(verfuegbar, weg=None, bedingung=None):
    return {"verfuegbar": verfuegbar, "weg": weg, "bedingung": bedingung}


NB = faehig("nicht_belegt")
FAEHIGKEITEN = {
    "fassung": 1,
    "stand": "04.12.2026",
    "harnesses": {
        "claude": {
            "version": "2.1.337",
            "advisor": faehig("ja", "--advisor <modell>; Einstellung advisorModel",
                              {"anbieter": ["anthropic", "anthropic-aws", "anthropic-google"], "experimentell": True}),
            "subagent_modell": faehig("ja", "Feld model der Subagent-Definition; CLAUDE_CODE_SUBAGENT_MODEL"),
            "effort": faehig("ja", "--effort low|medium|high|xhigh|max|ultracode"),
            "schnell": faehig("ja", "--settings mit fastMode true",
                              {"modelle": ["claude-fable-5-2", "claude-opus-5-5", "claude-opus-5"]}),
            "json_tokens": faehig("ja", "-p --output-format json"),
        },
        "codex": {
            "version": "0.174.0",
            "advisor": NB,
            "subagent_modell": faehig("ja", "agents.default_subagent_model"),
            "effort": faehig("ja", "model_reasoning_effort"),
            "schnell": faehig("ja", "features.fast_mode; service_tier fast"),
            "json_tokens": faehig("ja", "exec --json"),
        },
        "copilot": {
            "version": "1.0.120",
            "advisor": NB,
            "subagent_modell": faehig("ja", "Feld model eines eigenen Agenten"),
            "effort": faehig("ja", "--reasoning-effort none|minimal|low|medium|high|xhigh|max"),
            "schnell": NB,
            "json_tokens": faehig("ja", "--usage-output-file"),
        },
        "opencode": {
            "version": "2.3.2",
            "advisor": NB,
            "subagent_modell": faehig("ja", "Feld model eines Agenten"),
            "effort": faehig("ja", "Variante des Modells"),
            "schnell": NB,
            "json_tokens": NB,
        },
        "pi": {
            "version": "1.8.0",
            "advisor": NB,
            "subagent_modell": faehig("nein"),
            "effort": faehig("ja", "--thinking off|minimal|low|medium|high|xhigh|max"),
            "schnell": NB,
            "json_tokens": faehig("ja", "--mode json"),
        },
    },
    # Rang je Modell für die Regel „der Berater mindestens so hoch wie das arbeitende Modell“. Belegt ist nur die Zeile mit
    # claude-haiku-5-5 als arbeitendem Modell; die übrige Ordnung folgt der Familie (Projektentscheid, OPEN M19).
    "raenge": {
        "claude-haiku-5-5": 1,
        "claude-sonnet-5": 2,
        "claude-sonnet-5-5": 2,
        "claude-opus-4-7": 3,
        "claude-opus-5": 3,
        "claude-opus-5-5": 3,
        "claude-fable-5-2": 4,
    },
}

HAIKU, SONNET, OPUS, FABLE = "claude-haiku-5-5", "claude-sonnet-5-5", "claude-opus-5-5", "claude-fable-5-2"


def paar(arbeitet, beraet, anbieter="anthropic"):
    return {"anbieter": anbieter, "arbeitet": arbeitet, "beraet": beraet}


ERLAUBT = [paar(HAIKU, OPUS), paar(HAIKU, HAIKU), paar(OPUS, HAIKU), paar(HAIKU, "opus"), paar(HAIKU, OPUS, "bedrock"),
           paar(SONNET, "claude-opus-4-7")]
KLASSEN_BEIDE = [{"anbieter": "anthropic", "klassen": ["kundendaten"]}]
KLASSEN_NUR_HAIKU = [{"anbieter": "anthropic", "modell": HAIKU, "klassen": ["kundendaten"]},
                     {"anbieter": "anthropic", "klassen": []}]


def paarfall(modell, berater, harness="claude", anbieter="anthropic", modellpaare=None, kunde=None, modellklassen=None,
             ohne_feld=False):
    f = {"art": "paar", "harness": harness, "anbieter": anbieter, "modell": modell, "berater": berater,
         "modellpaare": ERLAUBT if modellpaare is None else modellpaare,
         "kunde": None if kunde is None else {"klasse": kunde}, "modellklassen": modellklassen or []}
    if ohne_feld:
        del f["berater"]
    return f


def empfaenger(anbieter, arbeitet, beraet=None):
    liste_e = [{"anbieter": anbieter, "modell": arbeitet, "rolle": "arbeitet"}]
    if beraet is not None:
        liste_e.append({"anbieter": anbieter, "modell": beraet, "rolle": "beraet"})
    return {"ergebnis": "start", "empfaenger": liste_e}


def gesperrt(code, grund):
    return {"ergebnis": "gesperrt", "code": code, "grund": grund}


UNGUELTIG_PAAR = "modellwahl.paar_ungueltig"
NICHT_ERLAUBT = "modellwahl.paar_nicht_erlaubt"
TOR = "start.kunde_route_gesperrt"

# Die sieben Fälle des Auftrags
fall("paar-erlaubt", paarfall(HAIKU, OPUS), empfaenger("anthropic", HAIKU, OPUS))
fall("paar-advisor-nicht-belegt", paarfall("gpt-6-luna", "gpt-6-luna", harness="copilot", anbieter="copilot",
                                           modellpaare=[paar("gpt-6-luna", "gpt-6-luna", "copilot")]),
     gesperrt(UNGUELTIG_PAAR, "advisor_nicht_ja"))
fall("paar-advisor-bedrock", paarfall(HAIKU, OPUS, anbieter="bedrock"), gesperrt(UNGUELTIG_PAAR, "anbieter_ohne_advisor"))
fall("paar-berater-niedriger", paarfall(OPUS, HAIKU), gesperrt(UNGUELTIG_PAAR, "berater_niedriger"))
fall("paar-nicht-erlaubt", paarfall(HAIKU, FABLE), gesperrt(NICHT_ERLAUBT, "paar_fehlt"))
fall("paar-berater-ohne-klasse", paarfall(HAIKU, OPUS, kunde="kundendaten", modellklassen=KLASSEN_NUR_HAIKU),
     gesperrt(TOR, "klasse-nicht-fuer-modell"))
fall("paar-ohne-berater", paarfall(OPUS, None, modellpaare=[]), empfaenger("anthropic", OPUS))
# Gegenfälle
fall("paar-ohne-feld", paarfall(OPUS, None, modellpaare=[], ohne_feld=True), empfaenger("anthropic", OPUS))
fall("paar-ohne-berater-mit-kunde", paarfall(HAIKU, None, kunde="kundendaten", modellklassen=KLASSEN_NUR_HAIKU),
     empfaenger("anthropic", HAIKU))
fall("paar-beide-mit-klasse", paarfall(HAIKU, OPUS, kunde="kundendaten", modellklassen=KLASSEN_BEIDE),
     empfaenger("anthropic", HAIKU, OPUS))
fall("paar-rang-gleich", paarfall(HAIKU, HAIKU), empfaenger("anthropic", HAIKU, HAIKU))
fall("paar-rang-unbekannt", paarfall(HAIKU, "opus"), gesperrt(UNGUELTIG_PAAR, "rang_unbekannt"))
fall("paar-rang-familie", paarfall(SONNET, "claude-opus-4-7"), empfaenger("anthropic", SONNET, "claude-opus-4-7"))
fall("paar-nicht-erlaubt-andere-richtung", paarfall(OPUS, OPUS), gesperrt(NICHT_ERLAUBT, "paar_fehlt"))
fall("paar-paare-nicht-lesbar", paarfall(HAIKU, OPUS, modellpaare={"code": "ebenen.wert_ungueltig"}),
     gesperrt(NICHT_ERLAUBT, "paare_nicht_lesbar"))
fall("paar-pi-subagent-nein", paarfall("qwen3:8b", "qwen3:8b", harness="pi", anbieter="wb-lokal",
                                       modellpaare=[paar("qwen3:8b", "qwen3:8b", "wb-lokal")]),
     gesperrt(UNGUELTIG_PAAR, "advisor_nicht_ja"))
fall("paar-harness-unbekannt", paarfall(HAIKU, OPUS, harness="anderer"), gesperrt(UNGUELTIG_PAAR, "advisor_nicht_ja"))
fall("paar-berater-auto", paarfall(HAIKU, "auto", modellpaare=[paar(HAIKU, "auto")]), gesperrt(UNGUELTIG_PAAR, "auto"))


# ---- glieder: die Regel „`auto` als eigenes Glied“ allein, für jede Fassung der Regel (Abschnitt 4, Nachtrag 2) ---------
# Eine Datei, glieder.json: `gesperrt` führt `auto` als eigenes Glied, `frei` nicht. Der Leser (`modellwahl::fuehrt_auto`), das
# Fenster (seine Fassung der Regel) und pruefen.py prüfen jeden Namen (Entscheid des Orchestrators, 29.11.2026).
GLIEDER = {
    "gesperrt": ["auto", "Auto", "AUTO", "AuTo", "gpt-5.6-luna-free-auto", "auto-x", "a.auto.b", "x_auto", "x:auto", "x/auto",
                 "x@auto", "x+auto", "-auto", "m:auto", "a/auto", "auto@1", "p+auto"],
    "frei": ["autopilot", "gpt-auton", "x-autox", "claude-sonnet-5.5", "", "automat-1", "gpt-6-luna", "sonnet",
             "qwen3-coder"],
}


# ---- freigabe, wegfall, wiederkehr, erkennung: Freigabe der Modelle und Erkennung (Abschnitt 13, Nachtrag A196) -----------
# Die Freigabe kommt aus dem Schlüssel `modellfreigabe` der Ebenen (Vertrag `regelebenen`, Abschnitt 15.25), in der Form von
# `regelebenen::modellfreigabe::wirksam` (mit oder ohne `herkunft`). Ohne Eintrag gilt `nach_freigabe`.
TAKT_MS = 82_800_000   # der tägliche Anlass: 23 h nach der letzten Messung, eine Stunde unter der Höchstdauer
CODE_ENTFALLEN = "modellwahl.modell_entfallen"
TEXT_ENTFALLEN = ("Diese Modelle bietet der Anbieter nicht mehr an. Sie sind nicht mehr wählbar. Ihre Einstellungen bleiben "
                  "gespeichert und gelten wieder, sobald der Anbieter das Modell wieder anbietet.")
ART_FREIGABE = ("freigabe", "wegfall", "wiederkehr", "erkennung")


def fa(anbieter, wert, herkunft=None):
    x = {"anbieter": anbieter, "neue_modelle": wert}
    return x if herkunft is None else dict(x, herkunft=herkunft)


def fm(anbieter, modell, frei, herkunft=None):
    x = {"anbieter": anbieter, "modell": modell, "freigegeben": frei}
    return x if herkunft is None else dict(x, herkunft=herkunft)


def freigabe(lst, freigaben, harness, modell, effort, jetzt=T + 1000):
    return {"art": "freigabe", "liste": lst, "freigaben": freigaben, "jetzt_ms": jetzt, "harness": harness, "modell": modell,
            "effort": effort}


def lage_frei(lage, frei, werkbank_modell):
    """Die Lage nach Abschnitt 4 auf der Liste der freigegebenen Modelle, die Freigabe des Modells beim Anbieter der Liste und
    das Modell von Weg (b) mit demselben Effort (`null`: kein wählbares Modell)."""
    return {"lage": lage, "freigegeben": frei, "werkbank": werkbank_modell}


def hinweis(anbieter, modelle, gemessen_ms):
    return {"code": CODE_ENTFALLEN, "anbieter": anbieter, "modelle": modelle, "gemessen_ms": gemessen_ms, "text": TEXT_ENTFALLEN}


CO_NEU = liste("copilot", [eintrag("gpt-6-luna", "ja", None, STUFEN_HALTER), eintrag("modell-neu", "ja", None, STUFEN_HALTER),
                           eintrag("modell-b", "ja", None, None)])
PI_FREI = liste("pi", [eintrag("qwen3:8b", "ja", None, PI_DENKEN), eintrag("granite4:micro", "ja", None, PI_OHNE)])

fall("freigabe-neu-nach-freigabe", freigabe(CO_NEU, [fa("copilot", "nach_freigabe"), fm("copilot", "gpt-6-luna", True)],
                                            "copilot", "modell-neu", "low"),
     lage_frei("modell_nicht_waehlbar", False, "gpt-6-luna"))
fall("freigabe-neu-sofort", freigabe(CO_NEU, [fa("copilot", "sofort")], "copilot", "modell-neu", "low"),
     lage_frei("waehlbar", True, "gpt-6-luna"))
fall("freigabe-ohne-eintrag", freigabe(CO_NEU, [], "copilot", "gpt-6-luna", "low"),
     lage_frei("keine_waehlbar", False, None))
fall("freigabe-modell-sperrt-trotz-sofort", freigabe(CO_NEU, [fa("copilot", "sofort"), fm("copilot", "gpt-6-luna", False)],
                                                     "copilot", "gpt-6-luna", "low"),
     lage_frei("modell_nicht_waehlbar", False, "modell-neu"))
fall("freigabe-modell-frei-trotz-nach-freigabe", freigabe(CO_NEU, [fa("copilot", "nach_freigabe"), fm("copilot", "modell-b", True)],
                                                          "copilot", "modell-b", None),
     lage_frei("waehlbar", True, "modell-b"))
fall("freigabe-gleiches-modell-anderer-anbieter", freigabe(PI_FREI, [fm("copilot", "qwen3:8b", True)], "pi", "qwen3:8b", "low"),
     lage_frei("keine_waehlbar", False, None))
fall("freigabe-anderer-anbieter-eigene-vorgabe", freigabe(PI_FREI, [fa("copilot", "nach_freigabe"), fa("wb-lokal", "sofort")],
                                                          "pi", "qwen3:8b", "low"),
     lage_frei("waehlbar", True, "qwen3:8b"))
fall("freigabe-form-von-wirksam", freigabe(CO_NEU, [fa("copilot", "sofort", "firma"), fm("copilot", "gpt-6-luna", False, "gruppe g-eins")],
                                           "copilot", "modell-neu", "low"),
     lage_frei("waehlbar", True, "modell-neu"))
# Frische Installation (Entscheid des Orchestrators, 18.12.2026): die Vorlage der Firmenvorgabe im Paket gibt genau die festen Paare des
# Erststart-Profils frei, kein Anbieter steht auf sofort. Die Freigaben kommen hier unverändert aus der Datei des Pakets.
PAKET_FREIGABEN = json.loads((HIER.parent.parent / "paket" / "ubuntu-26.04-x64" / "firmenvorgabe.json")
                             .read_text(encoding="utf-8"))["werte"]["modellfreigabe"]
assert PAKET_FREIGABEN == [fm("wb-lokal", "qwen3:8b", True)], PAKET_FREIGABEN
fall("freigabe-erststart-modell-waehlbar", freigabe(PI_FREI, PAKET_FREIGABEN, "pi", "qwen3:8b", "low"),
     lage_frei("waehlbar", True, "qwen3:8b"))
fall("freigabe-erststart-neues-modell-nicht", freigabe(PI_FREI, PAKET_FREIGABEN, "pi", "granite4:micro", None),
     lage_frei("modell_nicht_waehlbar", False, "qwen3:8b"))
fall("freigabe-erststart-copilot-ohne-festes-paar", freigabe(CO_NEU, PAKET_FREIGABEN, "copilot", "gpt-6-luna", "low"),
     lage_frei("keine_waehlbar", False, None))
# Gegenproben: die Freigabe ersetzt keine Regel von Abschnitt 4, und eine ungültige Freigabe gibt nichts frei.
fall("freigabe-gegenprobe-nicht-verfuegbar", freigabe(I8C_LISTE, [fa("copilot", "sofort")], "copilot", "gpt-6-luna", "low"),
     lage_frei("keine_waehlbar", True, None))
fall("freigabe-gegenprobe-nicht-geprueft",
     freigabe(liste("copilot", [], stand="nicht_geprueft", grund="keine_messung", gemessen_ms=None), [fa("copilot", "sofort")],
              "copilot", "gpt-6-luna", "low"),
     lage_frei("nicht_geprueft", True, None))
fall("freigabe-gegenprobe-effort", freigabe(CO_NEU, [fa("copilot", "sofort")], "copilot", "modell-b", "high"),
     lage_frei("effort_nicht_waehlbar", True, "gpt-6-luna"))
fall("freigabe-gegenprobe-wert-ungueltig", freigabe(CO_NEU, [{"anbieter": "copilot", "neue_modelle": "immer"}], "copilot",
                                                    "gpt-6-luna", "low"),
     lage_frei("keine_waehlbar", False, None))
fall("freigabe-gegenprobe-paar-doppelt", freigabe(CO_NEU, [fa("copilot", "sofort"), fa("copilot", "sofort", "firma")], "copilot",
                                                  "gpt-6-luna", "low"),
     lage_frei("keine_waehlbar", False, None))
fall("freigabe-gegenprobe-name-byte-genau", freigabe(CO_NEU, [fm("copilot", "GPT-6-LUNA", True)], "copilot", "gpt-6-luna", "low"),
     lage_frei("keine_waehlbar", False, None))

CO_ALT = liste("copilot", [eintrag("gpt-6-luna", "ja", None, STUFEN_HALTER), eintrag("modell-alt", "ja", None, None),
                           eintrag("modell-b", "nein", "picker_aus", None)])
CO_OHNE_ALT = liste("copilot", [eintrag("gpt-6-luna", "ja", None, STUFEN_HALTER), eintrag("modell-b", "ja", None, None)],
                    gemessen_ms=T + 5000)
PI_OHNE_GRANITE = liste("pi", [eintrag("qwen3:8b", "ja", None, PI_DENKEN)], gemessen_ms=T + 5000)
OC_MIT_GRANITE = liste("opencode", [eintrag("granite4:micro", "ja", None, [])], gemessen_ms=T + 4000)
OC_ALT = liste("opencode", [eintrag("qwen3-coder", "ja", None, OPENCODE_DENKEN)])

fall("wegfall-modell-weg", {"art": "wegfall", "alt": [CO_ALT], "neu": [CO_OHNE_ALT]},
     {"hinweise": [hinweis("copilot", ["modell-alt"], T + 5000)]})
fall("wegfall-nichts-weg", {"art": "wegfall", "alt": [CO_OHNE_ALT], "neu": [CO_OHNE_ALT]}, {"hinweise": []})
fall("wegfall-nicht-verfuegbar-ist-nicht-weg", {"art": "wegfall", "alt": [CO_OHNE_ALT],
                                                "neu": [anders(CO_ALT, gemessen_ms=T + 6000)]}, {"hinweise": []})
fall("wegfall-zwei-anbieter", {"art": "wegfall", "alt": [PI_FREI, CO_ALT], "neu": [CO_OHNE_ALT, PI_OHNE_GRANITE]},
     {"hinweise": [hinweis("copilot", ["modell-alt"], T + 5000), hinweis("wb-lokal", ["granite4:micro"], T + 5000)]})
fall("wegfall-anderer-harness-bietet-es", {"art": "wegfall", "alt": [PI_FREI], "neu": [PI_OHNE_GRANITE, OC_MIT_GRANITE]},
     {"hinweise": []})
# Gegenproben: eine gescheiterte, fehlende oder abgeschnittene Messung belegt keinen Wegfall.
fall("wegfall-gegenprobe-neu-nicht-geprueft",
     {"art": "wegfall", "alt": [CO_ALT],
      "neu": [liste("copilot", [], stand="nicht_geprueft", grund="quelle_nicht_erreichbar", gemessen_ms=T + 5000)]},
     {"hinweise": []})
fall("wegfall-gegenprobe-neu-fehlt", {"art": "wegfall", "alt": [CO_ALT], "neu": []}, {"hinweise": []})
fall("wegfall-gegenprobe-harness-fehlt", {"art": "wegfall", "alt": [PI_FREI, OC_ALT], "neu": [PI_OHNE_GRANITE]},
     {"hinweise": []})
fall("wegfall-gegenprobe-abgeschnitten", {"art": "wegfall", "alt": [CO_ALT], "neu": [anders(CO_OHNE_ALT, abgeschnitten=True)]},
     {"hinweise": []})
fall("wegfall-gegenprobe-alt-nicht-geprueft",
     {"art": "wegfall", "alt": [liste("copilot", [], stand="nicht_geprueft", grund="keine_messung", gemessen_ms=None)],
      "neu": [CO_OHNE_ALT]},
     {"hinweise": []})


def messung(harness, namen, zeit):
    efforts = {"copilot": STUFEN_HALTER, "pi": PI_DENKEN}[harness]
    return liste(harness, [eintrag(n, "ja", None, efforts) for n in namen], gemessen_ms=zeit)


def wiederkehr(freigaben, harness, modell, effort, messungen):
    """Je Messung: die Lage des Starts 1000 ms nach der Messung und die Hinweise gegen die Messung davor (Abschnitt 13)."""
    return {"art": "wiederkehr", "freigaben": freigaben, "harness": harness, "modell": modell, "effort": effort,
            "messungen": messungen}


def schritt(lage, hinweise=()):
    return {"lage": lage, "hinweise": list(hinweise)}


T2, T3 = T + 100_000, T + 200_000
fall("wiederkehr-freigabe-gilt-wieder",
     wiederkehr([fa("copilot", "nach_freigabe"), fm("copilot", "gpt-6-luna", True), fm("copilot", "modell-a", True)],
                "copilot", "modell-a", "low",
                [messung("copilot", ["gpt-6-luna", "modell-a"], T), messung("copilot", ["gpt-6-luna"], T2),
                 messung("copilot", ["gpt-6-luna", "modell-a"], T3)]),
     {"schritte": [schritt("waehlbar"), schritt("modell_nicht_waehlbar", [hinweis("copilot", ["modell-a"], T2)]),
                   schritt("waehlbar")]})
fall("wiederkehr-sperre-gilt-wieder",
     wiederkehr([fa("copilot", "sofort"), fm("copilot", "modell-a", False)], "copilot", "modell-a", "low",
                [messung("copilot", ["gpt-6-luna", "modell-a"], T), messung("copilot", ["gpt-6-luna"], T2),
                 messung("copilot", ["gpt-6-luna", "modell-a"], T3)]),
     {"schritte": [schritt("modell_nicht_waehlbar"),
                   schritt("modell_nicht_waehlbar", [hinweis("copilot", ["modell-a"], T2)]),
                   schritt("modell_nicht_waehlbar")]})
fall("wiederkehr-anderer-anbieter-zaehlt-nicht",
     wiederkehr([fm("copilot", "modell-a", True)], "pi", "modell-a", "low",
                [messung("pi", ["qwen3:8b", "modell-a"], T), messung("pi", ["qwen3:8b"], T2),
                 messung("pi", ["qwen3:8b", "modell-a"], T3)]),
     {"schritte": [schritt("keine_waehlbar"), schritt("keine_waehlbar", [hinweis("wb-lokal", ["modell-a"], T2)]),
                   schritt("keine_waehlbar")]})


def erkennung(anlass, letzte, jetzt):
    return {"art": "erkennung", "anlass": anlass, "letzte_ms": letzte, "jetzt_ms": jetzt}


fall("erkennung-start", erkennung("start", T, T + 1000), {"faellig": True})
fall("erkennung-anfrage-sofort", erkennung("anfrage", T, T + 1000), {"faellig": True})
fall("erkennung-takt-ohne-messung", erkennung("takt", None, T), {"faellig": True})
fall("erkennung-takt-zu-frueh", erkennung("takt", T, T + TAKT_MS - 1), {"faellig": False})
fall("erkennung-takt-faellig", erkennung("takt", T, T + TAKT_MS), {"faellig": True})
fall("erkennung-takt-uhr-zurueck", erkennung("takt", T + 1000, T), {"faellig": True})


def schreiben(pfad, obj):
    pfad.write_text(json.dumps(obj, ensure_ascii=True, indent=1) + "\n", encoding="ascii")


def main():
    for teil in ("faelle", "erwartet", "faelle-paar", "erwartet-paar", "faelle-freigabe", "erwartet-freigabe"):
        ordner = HIER / teil
        if ordner.exists():
            shutil.rmtree(ordner)
        ordner.mkdir()
    # Die Fälle der Art `paar` stehen in eigenen Ordnern (Abschnitt 10): die 100 Fälle der übrigen Arten bleiben, wie ihre Leser
    # sie zählen.
    # Ebenso die Fälle zur Freigabe und Erkennung (Abschnitt 13) in faelle-freigabe/ und erwartet-freigabe/.
    for name, (eingabe, erwartet) in sorted(FAELLE.items()):
        zusatz = "-paar" if eingabe["art"] == "paar" else "-freigabe" if eingabe["art"] in ART_FREIGABE else ""
        schreiben(HIER / f"faelle{zusatz}" / f"{name}.json", eingabe)
        schreiben(HIER / f"erwartet{zusatz}" / f"{name}.json", erwartet)
    schreiben(HIER / "glieder.json", GLIEDER)
    schreiben(HIER / "faehigkeiten.json", FAEHIGKEITEN)
    paare = sum(1 for e, _ in FAELLE.values() if e["art"] == "paar")
    frei = sum(1 for e, _ in FAELLE.values() if e["art"] in ART_FREIGABE)
    print(f"{len(FAELLE) - paare - frei} Fälle, {paare} Fälle der Art paar und {frei} Fälle zur Freigabe geschrieben, glieder.json mit "
          f"{len(GLIEDER['gesperrt']) + len(GLIEDER['frei'])} Namen, faehigkeiten.json mit "
          f"{len(FAEHIGKEITEN['harnesses'])} Harnesses")


if __name__ == "__main__":
    main()
