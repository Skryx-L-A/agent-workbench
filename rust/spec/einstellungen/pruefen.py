#!/usr/bin/env python3
"""Prüft die sichtbaren Fälle des Vertrags Einstellungsdatei gegen Paarung, JSON-Lesen und Schema.

Aufruf: <python mit jsonschema> -I rust/spec/einstellungen/pruefen.py
Ohne jsonschema endet es mit Exit 2 und einer Zeile auf stderr. Wer bewusst ohne Schema prüfen will, ruft es mit
--ohne-schema auf: dann prüft es nur Paarung, Größe und JSON-Lesen und meldet das Schema in der Ausgabe als nicht geprüft.
Exit 0, wenn jeder prüfbare Punkt stimmt. Codes außerhalb des Schemas sind erst mit dem Bau prüfbar.
"""
import base64
import json
import sys
from pathlib import Path

HIER = Path(__file__).resolve().parent
PRAEFIX = "einst"
GRENZE = 65536
SCHEMA_DATEI = HIER / "einstellungen.schema.json"
# Codes, die das Schema allein erkennt; die übrigen prüft erst die Umsetzung.
SCHEMA_CODES = {
    "ziel_art", "ziel_schema", "ziel_form", "modell_form", "netzziel_lokal", "netzziel_form", "netzziel_port", "zugriff_unbekannt",
    "zugriff_felder", "pfad_form", "verbinden_mit_schluessel", "schluessel_unterdomaene",
    "schluessel_unbekannt", "route_ohne_klasse", "schluessel_fehlt", "typ_falsch", "fassung_unbekannt",
    "anzahl", "kennung_form", "art_unbekannt", "vorgabe_wert", "frist_bereich", "werkzeug_wert", "token_ohne_schluessel",
    "leseklasse_ebene", "leseklasse_pseudonym", "oeffentlich_ohne_name", "pseudonym_form", "rolle_unbekannt",
    "vorbelegung_unbekannt", "ordner_form",  # Nachtrag 17.12.2026
}
# Fälle, die das Schema nicht trennen kann: JSON Schema hält 1.0 und 1 für gleich; IPv4-Teile über 255 sehen aus wie Namen.
SCHEMA_BLIND = {"typ-fassung-bruch.json", "ziel-form-ipv4-256.json", "fassung-3-bruch.json"}


TIEFE = 127


def tiefe_pruefen(text):
    """Mehr als 127 Ebenen sind ungültig; Klammern in Texten zählen nicht. Läuft vor json.loads (Stackschutz)."""
    tiefe, im_text, maskiert = 0, False, False
    for zeichen in text:
        if im_text:
            if maskiert:
                maskiert = False
            elif zeichen == "\\":
                maskiert = True
            elif zeichen == '"':
                im_text = False
        elif zeichen == '"':
            im_text = True
        elif zeichen in "[{":
            tiefe += 1
            if tiefe > TIEFE:
                raise ValueError("Verschachtelung über 127 Ebenen")
        elif zeichen in "]}":
            tiefe -= 1


def streng_lesen(roh):
    if roh.startswith(b"\xef\xbb\xbf"):
        raise ValueError("BOM")
    text = roh.decode("utf-8")
    tiefe_pruefen(text)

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


def pfad_trifft(muster, pfad):
    """Pfadregel des Vertrags: genau dieser Pfad; `/x/*` trifft alles darunter; `/*` trifft jeden Pfad."""
    if muster.endswith("/*"):
        return pfad.startswith(muster[:-1]) and len(pfad) > len(muster) - 1
    return muster == pfad


# Gemessene Pfade am Wert von endpoints.api (Copilot CLI 1.0.88): GET /models (Vertrag 8), GET /responses (zweiter
# angemeldeter Start, WebSocket), die fünf POST-Pfade (Messung zum Token der CLI vom 20.11.2026, Vertrag 2).
# GET /meta: erster Abruf der Copilot CLI ab 1.0.117 (Entscheid des Orchestrators, 15.12.2026); alt: die Liste ohne /meta.
GEMESSEN_MODELL_HOST = [("GET", "/models"), ("GET", "/responses"), ("POST", "/auto"), ("POST", "/models/session"),
                        ("POST", "/models/session/intent"), ("POST", "/chat/completions"), ("POST", "/agents/sessions"),
                        ("GET", "/meta")]
# Pfade außerhalb der Liste (Gegenprobe zu N1 und F1): das abgeleitete Token an api.github.com, ein beliebiger Pfad und ein
# Unterpfad am Modell-Host, eine falsche Methode.
# Die Modell-Hosts der Pläne individual und Business (Nachtrag Business, 26.11.2026): dieselben genauen Pfade, je mit Schlüssel.
MODELL_HOSTS = ("api.individual.githubcopilot.com", "api.business.githubcopilot.com")
AUSSERHALB = [("api.github.com", "GET", "/copilot_internal/v2/token")] + [
    (h, m, q) for h in MODELL_HOSTS for m, q in [("GET", "/copilot_internal/v2/token"), ("POST", "/v1/fremd"), ("GET", "/models/x"),
                                                 ("POST", "/models"), ("GET", "/chat/completions")]]
# Gegenprobe zu GET /meta (Entscheid des Orchestrators, 15.12.2026): an den drei Hosten der Route copilot gehen POST /meta,
# GET /meta/x und GET /metax nicht durch. Nur genau GET /meta ist erlaubt.
META_HOSTE = ("api.githubcopilot.com", *MODELL_HOSTS)
AUSSERHALB += [(h, m, q) for h in META_HOSTE for m, q in [("POST", "/meta"), ("GET", "/meta/x"), ("GET", "/metax")]]
# Ziele der Route copilot mit Schlüssel: genau diese Hosts. Jedes andere Ziel (Telemetrie, exp) trägt keinen Schlüssel.
GEBUNDEN_ERWARTET = {"api.github.com", "api.githubcopilot.com", *MODELL_HOSTS}
# Telemetrie beider Pläne: ohne Schlüssel, genau POST /telemetry (die Business-Telemetrie gemeldet aus dem Betrieb).
TELEMETRIE = ("telemetry.individual.githubcopilot.com", "telemetry.business.githubcopilot.com")


def plaene_pruefen(name, obj, fehler):
    """Beide Pläne in der Route copilot (Nachtrag Business): Schlüssel genau an GEBUNDEN_ERWARTET, nie an einer Unterdomänen-Form,
    beide Modell-Hosts mit denselben Pfaden, beide Telemetrie-Ziele ohne Schlüssel mit genau POST /telemetry."""
    route = next(r for r in obj["routen"] if r["schluessel"] == "copilot")
    ziele = {z["host"]: z for z in route["netzziele"]}
    gebunden = {h for h, z in ziele.items() if z.get("schluessel") is True}
    for h in sorted(gebunden - GEBUNDEN_ERWARTET):
        fehler.append(f"{name}: Schlüssel an {h}, erwartet nur an {sorted(GEBUNDEN_ERWARTET)}")
    for h in sorted(GEBUNDEN_ERWARTET - gebunden):
        fehler.append(f"{name}: {h} fehlt oder trägt keinen Schlüssel")
    for h in sorted(h for h in gebunden if h.startswith("*.")):
        fehler.append(f"{name}: Schlüssel an der Unterdomänen-Form {h}")
    pfade = [sorted((q["methode"], q["pfad"]) for q in ziele[h]["pfade"]) if h in ziele else None for h in MODELL_HOSTS]
    if pfade[0] != pfade[1]:
        fehler.append(f"{name}: Pfade an {MODELL_HOSTS[0]} und {MODELL_HOSTS[1]} ungleich")
    for h in TELEMETRIE:
        z = ziele.get(h)
        if z is None or z.get("schluessel") is not False or [(q["methode"], q["pfad"]) for q in z["pfade"]] != [("POST", "/telemetry")]:
            fehler.append(f"{name}: {h} fehlt oder nicht ohne Schlüssel mit genau POST /telemetry")


def vorfuehrung_pruefen(pruefer, fehler):
    """Die Vorführdatei besteht das Schema, lässt die gemessenen Pfade am Modell-Host zu (auch GET /responses, das
    WebSocket-Upgrade) und hat an Zielen mit Schlüssel nur genaue Pfade (N1); Pfade außerhalb der Liste sind abgelehnt."""
    obj = json.loads((HIER / "vorfuehrung.json").read_text(encoding="utf-8"))
    if pruefer is not None and not pruefer.is_valid(obj):
        fehler.append(f"vorfuehrung.json: Schema lehnt ab: {next(pruefer.iter_errors(obj)).message}")
    ziele = [z for r in obj["routen"] if r["schluessel"] == "copilot" for z in r["netzziele"]
             if z["host"] == "api.individual.githubcopilot.com"]
    if not any(q["methode"] == "GET" and pfad_trifft(q["pfad"], "/responses") for z in ziele for q in z["pfade"]):
        fehler.append("vorfuehrung.json: GET /responses an api.individual.githubcopilot.com nicht zugelassen")
    # N1 (Entscheid der Leitung, 25.11.2026): an einem Ziel mit Schlüssel nur genaue Pfade, kein Teilbaum; ein Pfad, der
    # ein Token ausgibt, steht nie in einer Regel (Halter-Vertrag, Abschnitt 4)
    gebunden = [z for r in obj["routen"] for z in r["netzziele"] if z.get("schluessel")]
    for z in gebunden:
        for q in z["pfade"]:
            if q["pfad"].endswith("*"):
                fehler.append(f"vorfuehrung.json: Teilbaum {q['methode']} {q['pfad']} an {z['host']} mit Schlüssel")

    def zugelassen(host, methode, pfad):
        return any(q["methode"] == methode and pfad_trifft(q["pfad"], pfad)
                   for z in gebunden if z["host"] == host for q in z["pfade"])

    # Fall: die gemessenen Pfade gehen durch, an beiden Modell-Hosts (am Business-Host hergeleitet)
    for modell in MODELL_HOSTS:
        for methode, pfad in GEMESSEN_MODELL_HOST:
            if not zugelassen(modell, methode, pfad):
                fehler.append(f"vorfuehrung.json: gemessener Pfad {methode} {pfad} an {modell} nicht zugelassen")
    # Gegenprobe: ein Pfad außerhalb der Liste ist abgelehnt, auch ein Unterpfad eines genauen Pfads
    for host, methode, pfad in AUSSERHALB:
        if zugelassen(host, methode, pfad):
            fehler.append(f"vorfuehrung.json: {methode} {pfad} an {host} zugelassen, steht aber in keiner Regel")
    plaene_pruefen("vorfuehrung.json", obj, fehler)


# Erststart-Profil (Entscheid der Leitung, 25.11.2026): am Modell-Host genau diese Pfade, die fünf übrigen gemessenen
# Pfade gesperrt. Entscheid des Orchestrators, 29.11.2026: Die Route copilot trägt kein festes Modell; das Modell kommt aus der
# Liste des Halters. alt: das Modell fest gewählt.
# Entscheid des Orchestrators, 15.12.2026: GET /meta kommt dazu (Copilot CLI 1.0.117 ruft ihn als ersten Abruf). alt: nur die
# zwei Pfade unten ohne /meta.
ERSTSTART_FREI = [("GET", "/models"), ("POST", "/chat/completions"), ("GET", "/meta")]
# Block effort des Erststart-Profils (Entscheid des Orchestrators, 28.11.2026): copilot mit gpt-6-luna an der Route copilot nur none und low
ERSTSTART_EFFORT = {"grenzen": [{"harness": "copilot", "klasse": "internal", "modell": "gpt-6-luna", "erlaubt": ["none", "low"]}]}
ERSTSTART_GESPERRT = [("GET", "/responses"), ("POST", "/auto"), ("POST", "/models/session"),
                      ("POST", "/models/session/intent"), ("POST", "/agents/sessions")]


def erststart_pruefen(pruefer, fehler):
    """erststart.json besteht die Prüfung von erststart_fehler. Gegenprobe bei jedem Lauf: dasselbe Profil mit einem festen
    Modell an der Route copilot (gpt-6-luna, auto) fällt durch."""
    obj = json.loads((HIER / "erststart.json").read_text(encoding="utf-8"))
    vor = json.loads((HIER / "vorfuehrung.json").read_text(encoding="utf-8"))
    fehler.extend(erststart_fehler(obj, vor, pruefer))
    for modell in ("gpt-6-luna", "auto"):
        gegen = json.loads(json.dumps(obj))
        next(r for r in gegen["routen"] if r["schluessel"] == "copilot")["modell"] = modell
        if not any("Route copilot mit festem Modell" in f for f in erststart_fehler(gegen, vor, pruefer)):
            fehler.append(f"erststart.json: Gegenprobe mit modell {modell!r} an der Route copilot fällt nicht durch")


def erststart_fehler(obj, vor, pruefer):
    """Die Fehler des Erststart-Profils obj: Es besteht das Schema, lässt am Modell-Host genau GET /models,
    POST /chat/completions und GET /meta zu, sperrt die fünf übrigen gemessenen Pfade, trägt an der Route copilot kein modell (Entscheid des
    Orchestrators, 29.11.2026; alt: ein festes Modell, nicht auto), trägt genau den Block effort ERSTSTART_EFFORT und gleicht sonst
    der Vorführdatei vor."""
    fehler = []
    if pruefer is not None and not pruefer.is_valid(obj):
        fehler.append(f"erststart.json: Schema lehnt ab: {next(pruefer.iter_errors(obj)).message}")
    route = next(r for r in obj["routen"] if r["schluessel"] == "copilot")
    for modell in MODELL_HOSTS:
        ziele = [z for z in route["netzziele"] if z["host"] == modell]
        paare = sorted((q["methode"], q["pfad"]) for z in ziele for q in z["pfade"])
        if paare != sorted(ERSTSTART_FREI):
            fehler.append(f"erststart.json: an {modell} {paare}, erwartet genau {sorted(ERSTSTART_FREI)}")

        def zugelassen(methode, pfad, ziele=ziele):
            return any(q["methode"] == methode and pfad_trifft(q["pfad"], pfad) for z in ziele for q in z["pfade"])

        for methode, pfad in ERSTSTART_GESPERRT:
            if zugelassen(methode, pfad):
                fehler.append(f"erststart.json: {methode} {pfad} an {modell} zugelassen, beim Erststart gesperrt")
        for methode, pfad in ERSTSTART_FREI:
            if not zugelassen(methode, pfad):
                fehler.append(f"erststart.json: {methode} {pfad} an {modell} nicht zugelassen")
    plaene_pruefen("erststart.json", obj, fehler)
    if "modell" in route:
        fehler.append(f"erststart.json: Route copilot mit festem Modell ({route['modell']!r}), erwartet ohne modell")
    if obj.get("effort") != ERSTSTART_EFFORT:
        fehler.append(f"erststart.json: Block effort {obj.get('effort')!r}, erwartet genau {ERSTSTART_EFFORT!r}")
    # sonst wie die Vorführdatei: dieselben Ziele außer den Pfaden am Modell-Host, keine weitere Änderung
    gleich = json.loads(json.dumps(obj))
    r = next(r for r in gleich["routen"] if r["schluessel"] == "copilot")
    r.pop("modell", None)
    gleich.pop("effort", None)
    for z in r["netzziele"]:
        if z["host"] in MODELL_HOSTS:
            z["pfade"] = next(y for x in vor["routen"] if x["schluessel"] == "copilot"
                              for y in [z2["pfade"] for z2 in x["netzziele"] if z2["host"] == z["host"]])
    if gleich != vor:
        fehler.append("erststart.json: weicht außer Block effort und Pfaden am Modell-Host von vorfuehrung.json ab")
    return fehler


def main():
    try:
        import jsonschema
        pruefer = jsonschema.Draft202012Validator(json.loads(SCHEMA_DATEI.read_text(encoding="utf-8")))
        jsonschema.Draft202012Validator.check_schema(pruefer.schema)
    except ImportError:
        if "--ohne-schema" not in sys.argv[1:]:
            print("pruefen.py: das Modul jsonschema fehlt, das Schema wäre ungeprüft; Exit 2 "
                  "(mit --ohne-schema bewusst ohne Schema prüfen)", file=sys.stderr)
            return 2
        pruefer = None
    fehler, nur_bau = [], []
    zahl = faelle_pruefen(pruefer, "faelle", "erwartet", fehler, nur_bau)
    # Seit dem Bau von Fassung 3 stehen alle Fälle in faelle/ und erwartet/. Ein Fall, dessen Bau noch aussteht, liegt in
    # faelle-ausstehend/ und erwartet-ausstehend/ (beide Ordner nur, solange einer wartet) und geht durch dieselbe Prüfung.
    if (HIER / "faelle-ausstehend").exists() or (HIER / "erwartet-ausstehend").exists():
        aus = faelle_pruefen(pruefer, "faelle-ausstehend", "erwartet-ausstehend", fehler, nur_bau)
    else:
        aus = 0
    vorfuehrung_pruefen(pruefer, fehler)
    erststart_pruefen(pruefer, fehler)
    print(f"{zahl} Fälle, {aus} ausstehend, {len(fehler)} Fehler, "
          f"Schema {'geprüft' if pruefer else 'NICHT geprüft (--ohne-schema, jsonschema fehlt)'}")
    for zeile in nur_bau:
        print(f"  erst mit dem Bau prüfbar: {zeile}")
    for zeile in fehler:
        print(f"  FEHLER {zeile}")
    return 1 if fehler else 0


def faelle_pruefen(pruefer, f_ordner, e_ordner, fehler, nur_bau):
    """Paarung, Größe, JSON-Lesen und Schema für ein Paar aus Fall- und Erwartungsordner; gibt die Zahl der Fälle."""
    zahl = 0
    faelle = {p.name for p in (HIER / f_ordner).glob("*.json")}
    erwartet = {p.name for p in (HIER / e_ordner).glob("*.json")}
    for name in sorted(faelle ^ erwartet):
        fehler.append(f"{f_ordner}/{name}: ohne Gegenstück")
    for name in sorted(faelle & erwartet):
        zahl += 1
        fall = json.loads((HIER / f_ordner / name).read_text(encoding="utf-8"))
        erw = json.loads((HIER / e_ordner / name).read_text(encoding="utf-8"))
        name = name if f_ordner == "faelle" else f"{f_ordner}/{name}"
        roh = fall["text"].encode("utf-8") if "text" in fall else base64.b64decode(fall["b64"])
        code = None if erw["gueltig"] else erw["code"].removeprefix(PRAEFIX + ".")
        if code is not None and not erw["code"].startswith(PRAEFIX + "."):
            fehler.append(f"{name}: Code ohne Präfix {PRAEFIX}.")
        if len(roh) > GRENZE:
            if code != "zu_gross":
                fehler.append(f"{name}: {len(roh)} Byte, erwartet aber {erw}")
            continue
        if code == "zu_gross":
            fehler.append(f"{name}: erwartet zu_gross bei {len(roh)} Byte")
            continue
        try:
            obj = streng_lesen(roh)
        except (ValueError, UnicodeDecodeError) as fehlerart:
            if code != "json_ungueltig":
                fehler.append(f"{name}: JSON ungültig ({fehlerart}), erwartet {erw}")
            continue
        if code == "json_ungueltig":
            fehler.append(f"{name}: JSON lesbar, erwartet aber json_ungueltig")
            continue
        if pruefer is None:
            continue
        nimmt_an = pruefer.is_valid(obj)
        if code is None and not nimmt_an:
            fehler.append(f"{name}: gültiger Fall, Schema lehnt ab: {next(pruefer.iter_errors(obj)).message}")
        elif code in SCHEMA_CODES and nimmt_an and name not in SCHEMA_BLIND:
            fehler.append(f"{name}: Schema nimmt an, erwartet {erw['code']}")
        elif code is not None and (code not in SCHEMA_CODES or name in SCHEMA_BLIND):
            nur_bau.append(f"{name} ({erw['code']}, Schema {'nimmt an' if nimmt_an else 'lehnt ab'})")
    return zahl


if __name__ == "__main__":
    sys.exit(main())
