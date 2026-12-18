#!/usr/bin/env python3
"""Prüft die sichtbaren Fälle der Fassung 2 des Vertrags Einschluss unter macOS.

Aufruf: <python mit jsonschema> -I rust/spec/macos-einschluss/fassung-2/pruefen.py
Ohne jsonschema endet es mit Exit 2; mit --ohne-schema prüft es bewusst ohne Schema und meldet das.
Geprüft wird: Paarung faelle/erwartet, "fassung": 2 je Datei, das Schema, die Fälle profil gegen den Referenzbau von
Fassung 1 mit den Ablehnungen aus Abschnitt 1, die Fälle grenze, sockpfad, entscheid und rolle gegen Referenzen nach dem
README, die stderr- und Meldezeilen der Fälle aufruf gegen Vertrag 1 und je Eigenschaft M18 bis M31 genau ein Fall und eine
Gegenprobe mit Anforderung und Beleg. Erst mit dem Bau prüfbar sind alle Fälle aufruf und mac.
Fassung 1 (../pruefen.py) wird nur gelesen, nie geändert.
"""
import hashlib
import importlib.util
import json
import re
import sys
import unicodedata
from pathlib import Path

HIER = Path(__file__).resolve().parent
EIGENSCHAFTEN = [f"M{i}" for i in range(18, 32)]
ANFORDERUNGEN = {"A142", "A143", "A145", "A149"}


def fassung1():
    spec = importlib.util.spec_from_file_location("einschluss_fassung1", HIER.parent / "pruefen.py")
    modul = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(modul)
    return modul


F1 = fassung1()
KENNUNG = re.compile(r"^[a-z0-9][a-z0-9._-]{0,63}$")
VERWEISE = ("/tmp", "/var", "/etc")
TEMP_ANFANG = "/private/var/folders/"
SUN_PATH = 103
GRUENDE = {**F1.GRUENDE, "lauf.meldung_fehlt": "Meldung an den Dienst nicht moeglich"}


# ---- Abschnitt 1 und 3.3: aufgelöste Pfade --------------------------------------------------------
def unaufgeloest(p):
    return not isinstance(p, str) or not p.startswith("/") or any(p == v or p.startswith(v + "/") for v in VERWEISE)


CLT = "/Library/Developer/CommandLineTools/usr/bin"


def git_pfade(g):
    """Die Pfade des Feldes git (Abschnitt 6.3): repo, hookordner und, wenn nicht null, objekte und ausgabe."""
    return [g["repo"], g["hookordner"]] + [x for x in (g["objekte"], g["ausgabe"]) if x is not None]


def git_ordner(objekte):
    """<git> aus <git>/objects, oder None, wenn der letzte Teil nicht objects ist oder kein Ordner bleibt."""
    if not objekte.endswith("/objects") or objekte == "/objects":
        return None
    return objekte[:-len("/objects")]


def git_form(b, g):
    """Form des Feldes git (Abschnitt 6.3, Punkte 2 und 4); im Bau nach der Form von Fassung 1 (beides BeschreibungUngueltig)."""
    if any(not F1.posixpfad(p) for p in git_pfade(g)):
        raise F1.Abgelehnt("BeschreibungUngueltig")
    if g["objekte"] is not None and git_ordner(g["objekte"]) is None:
        raise F1.Abgelehnt("BeschreibungUngueltig")
    teile = b["umgebung"]["path"].split(":")
    if CLT not in teile or ("/usr/bin" in teile and teile.index("/usr/bin") < teile.index(CLT)):
        raise F1.Abgelehnt("BeschreibungUngueltig")


SUBPATH = '(subpath "'


def ueber_heim_pruefen(text, heim):
    """Teil der Prüfung am Text, den der Bau zusätzlich prüft (Abschnitt 13): kein `subpath` einer Regel `allow` auf dem Heim
    oder darüber. Ein `subpath` gehört zu `allow`, wenn das letzte `(allow ` davor nach dem letzten `(deny ` steht. Gibt den Text
    zurück oder wirft BeschreibungUngueltig, wie der Bau nach der zweiten Prüfung."""
    n = F1.normalisiert(text)
    ab = 0
    while (anfang := n.find(SUBPATH, ab)) >= 0:
        start = anfang + len(SUBPATH)
        ende = n.find('"', start)
        if ende < 0:
            break
        if n.rfind("(allow ", 0, anfang) > n.rfind("(deny ", 0, anfang) and F1.innerhalb(heim, n[start:ende]):
            raise F1.Abgelehnt("BeschreibungUngueltig")
        ab = ende + 1
    return text


def bauen2(b):
    """Referenzbau der Fassung 2: zuerst die neuen Ablehnungen (Abschnitt 1), dann der Bau von Fassung 1, mit dem Feld git
    nach Abschnitt 6.3 in der Reihenfolge des Kerns (Abschnitt 13): Form, Stufe 2 und 3 mit der Ausgabe als Freigabe, Sperren
    des Repos der Person, dann die zwei Zeilen (und die Ausgabe) nach der Freigabe des Arbeitsordners."""
    g = b.get("git")
    pfade = [b["arbeitsordner"], b["zustand"], b["heim"], b["such_socket"], b["merkmal"], b["umgebung"]["home"],
             b["umgebung"]["tmpdir"]] + b["programmordner"] + b["geschuetzt"] + (git_pfade(g) if g else [])
    if any(unaufgeloest(p) for p in pfade):
        raise F1.Abgelehnt("BeschreibungUngueltig")
    if not b["such_socket"].startswith(TEMP_ANFANG):
        raise F1.Abgelehnt("BeschreibungUngueltig")
    if not g:
        return ueber_heim_pruefen(F1.bauen(b), b["heim"])
    git_form(b, g)
    aus = g["ausgabe"]
    # Stufe 1 bis 3 von Fassung 1 mit der Ausgabe als letzter Freigabe (wie im Kern hinter den Programmordnern): Stufe 2 prüft
    # sie auf Geheimnisteile, Anmeldespeicher und Heim, Stufe 3 auf Überlappung, geschützte Ordner, Such-Socket und Merkmal.
    # Der Text dieses Laufs zählt nicht, nur seine Ablehnung.
    if aus is not None:
        F1.bauen({**b, "programmordner": b["programmordner"] + [aus]})
    text = F1.bauen(b)
    gitordner = git_ordner(g["objekte"]) if g["objekte"] is not None else None
    person = [g["repo"]] + ([gitordner] if gitordner else [])
    andere = ([b["arbeitsordner"], b["zustand"]] + b["programmordner"] + ([aus] if aus is not None else [])
              + F1.SYSTEM_LESEN + [g["hookordner"]])
    if any(F1.ueberlappt(p, a) for p in person for a in andere):
        raise F1.Abgelehnt("BeschreibungUngueltig")
    zeilen = text.splitlines()
    i = next(n for n, z in enumerate(zeilen) if z.startswith("(allow file-read* file-write* (subpath ")) + 1
    neu = []
    if gitordner:
        neu += ['(allow file-read* (subpath "%s"))' % g["objekte"],
                '(allow file-read-metadata (literal "%s") (literal "%s"))' % (g["repo"], gitordner)]
    if aus is not None:
        neu.append('(allow file-read* file-write* (subpath "%s"))' % aus)
    zeilen[i:i] = neu
    return ueber_heim_pruefen("\n".join(zeilen) + "\n", b["heim"])


# ---- Abschnitt 3.4: Pfadgrenze mit Richtung -------------------------------------------------------
def sperrform(p):
    return "/".join(unicodedata.normalize("NFD", unicodedata.normalize("NFD", t).casefold()) for t in p.split("/"))


def grenze(richtung, oben, pfad):
    if not F1.posixpfad(oben) or not F1.posixpfad(pfad) or unaufgeloest(oben) or unaufgeloest(pfad):
        return "unaufgeloest"
    if richtung == "freigabe":
        return pfad.startswith(oben + "/")
    o, k = sperrform(oben), sperrform(pfad)
    return o == k or k.startswith(o + "/") or o.startswith(k + "/")


# ---- Abschnitt 3.2: Pfad des Such-Sockets ---------------------------------------------------------
def sockpfad(temp, sitzung):
    if not temp.startswith(TEMP_ANFANG) or not temp.endswith("/") or not F1.posixpfad(temp[:-1]):
        return {"fehler": "ort_fremd"}
    if not KENNUNG.match(sitzung):
        return {"fehler": "sitzung_form"}
    pfad = temp + "wbs/" + hashlib.sha256(sitzung.encode("utf-8")).hexdigest()[:16] + "/such.sock"
    if len(pfad.encode("utf-8")) > SUN_PATH:
        return {"fehler": "zu_lang"}
    return {"pfad": pfad, "laenge": len(pfad.encode("utf-8"))}


# ---- Abschnitt 4.3: Entscheidung des Modellwegs ---------------------------------------------------
def entscheid(z, koepfe, schein):
    if z["treffer"] != 1 or not z["uniqueid_gleich"] or z["kennung"] not in (0, 1) or z["gegen"] not in (0, 1):
        return "mw.peer_fehler"
    if not (z["kennung"] == 0 and z["gegen"] == 1):
        return "mw.peer_fremde_sitzung"
    if z["dauer_ms"] > 500:
        return "mw.peer_fehler"
    werte = []
    for name, wert in koepfe:
        n = name.lower()
        if n == "authorization":
            werte.append(wert[len("Bearer "):] if wert.startswith("Bearer ") else None)
        elif n == "x-api-key":
            werte.append(wert)
    if not werte or any(w != schein for w in werte):
        return "mw.schein_falsch"
    return "angenommen"


# ---- Abschnitt 5.3: Rollenprogramm ----------------------------------------------------------------
CS_VALID, CS_GET_TASK_ALLOW, CS_RUNTIME = 0x1, 0x4, 0x10000


def rolle(r, m, programmordner, liste):
    if not m["messbar"]:
        return "rolle.unmessbar"
    if not m["status"] & CS_VALID:
        return "rolle.ungueltig"
    if not m["status"] & CS_RUNTIME:
        return "rolle.ohne_runtime"
    if m["status"] & CS_GET_TASK_ALLOW:
        return "rolle.debugbar"
    if m["sandbox"]:
        return "rolle.sandbox"
    if any(t in ("", ".", "..") for t in m["programm"].split("/")[1:]):
        return "rolle.ort_fremd"
    if not m["programm"].startswith(programmordner + "/") or not m["ordner_root"]:
        return "rolle.ort_fremd"
    if m["cdhash"] not in liste.get(r, []):
        return "rolle.cdhash_fremd"
    return "erlaubt"


def zeile_vertrag1(z):
    code = z.split(":", 1)[0]
    return z.endswith("\n") and z.count("\n") == 1 and z.isascii() and z == f"{code}: {GRUENDE.get(code, '?')}\n", code


# ---- Hauptteil -------------------------------------------------------------------------------------
def main():
    fehler = []
    faelle = {p.name: p for p in (HIER / "faelle").glob("*.json")}
    erwartet = {p.name: p for p in (HIER / "erwartet").glob("*.json")}
    for n in sorted(set(faelle) ^ set(erwartet)):
        fehler.append(f"{n}: ohne Gegenstück")
    schema = json.loads((HIER / "einschluss-2.schema.json").read_text(encoding="utf-8"))
    try:
        import jsonschema
        jsonschema.Draft202012Validator.check_schema(schema)

        def gegen_schema(obj, teil):
            return jsonschema.Draft202012Validator({**schema, "$ref": f"#/$defs/{teil}"}).is_valid(obj)
        schema_stand = "geprüft"
    except ImportError:
        if "--ohne-schema" not in sys.argv[1:]:
            print("pruefen.py: das Modul jsonschema fehlt, das Schema wäre ungeprüft; Exit 2 "
                  "(mit --ohne-schema bewusst ohne Schema prüfen)", file=sys.stderr)
            return 2
        gegen_schema = None
        schema_stand = "NICHT geprüft (--ohne-schema, jsonschema fehlt)"
    abdeckung, zahl = {}, {}
    for name in sorted(set(faelle) & set(erwartet)):
        try:
            f = json.loads(faelle[name].read_text(encoding="utf-8"))
            e = json.loads(erwartet[name].read_text(encoding="utf-8"))
        except ValueError as x:
            fehler.append(f"{name}: kein JSON ({x})")
            continue
        if f.get("fassung") != 2 or e.get("fassung") != 2:
            fehler.append(f"{name}: fassung ist nicht 2")
        if gegen_schema:
            if not gegen_schema(f, "anfrage"):
                fehler.append(f"{name}: Fall verletzt das Schema")
            if not gegen_schema(e, "erwartung"):
                fehler.append(f"{name}: Erwartung verletzt das Schema")
        form = f.get("form")
        zahl[form] = zahl.get(form, 0) + 1
        if form == "profil":
            try:
                text, ist = bauen2(f["eingabe"]), None
            except F1.Abgelehnt as x:
                text, ist = "", str(x)
            if e.get("gueltig"):
                if ist:
                    fehler.append(f"{name}: Referenz lehnt ab ({ist})")
                    continue
                if not F1.profil_pruefen(text):
                    fehler.append(f"{name}: Prüfung am Text schlägt fehl")
                for s in e["enthaelt"]:
                    if s not in text:
                        fehler.append(f"{name}: fehlt {s!r}")
                for s in e["enthaelt_nicht"]:
                    if s in text:
                        fehler.append(f"{name}: enthält {s!r}")
            elif ist != e.get("fehler"):
                fehler.append(f"{name}: Referenz {ist}, erwartet {e.get('fehler')}")
        elif form == "grenze":
            ist = grenze(f["richtung"], f["oben"], f["pfad"])
            if ist != e.get("ergebnis"):
                fehler.append(f"{name}: Referenz {ist!r}, erwartet {e.get('ergebnis')!r}")
        elif form == "sockpfad":
            ist = sockpfad(f["temp"], f["sitzung"])
            soll = {k: v for k, v in e.items() if k != "fassung"}
            if ist != soll:
                fehler.append(f"{name}: Referenz {ist}, erwartet {soll}")
        elif form == "entscheid":
            ist = entscheid(f["zuordnung"], f["koepfe"], f["schein_lauf"])
            if ist != e.get("ergebnis"):
                fehler.append(f"{name}: Referenz {ist}, erwartet {e.get('ergebnis')}")
        elif form == "rolle":
            ist = rolle(f["rolle"], f["messung"], f["programmordner"], f["liste"])
            if ist != e.get("ergebnis"):
                fehler.append(f"{name}: Referenz {ist}, erwartet {e.get('ergebnis')}")
        elif form == "aufruf":
            if "kind" in e:
                if e.get("stderr") != "" or e["kind"][:2] != ["/usr/bin/sandbox-exec", "-f"] or e.get("meldung") != "laeuft\n":
                    fehler.append(f"{name}: ein gelungener Start geht stumm in das Kind /usr/bin/sandbox-exec -f und meldet laeuft")
            else:
                code = (e.get("meldung") or "").rstrip("\n").split(" ", 1)[-1]
                if e.get("meldung") != f"{e.get('exit')} {code}\n" or code not in GRUENDE:
                    fehler.append(f"{name}: Meldezeile verletzt Vertrag 1")
                if "stderr" in e:
                    gut, c = zeile_vertrag1(e["stderr"])
                    if not gut or c != code:
                        fehler.append(f"{name}: stderr-Zeile verletzt Vertrag 1")
                elif not str(e.get("stderr_beginnt", "")).startswith("sandbox-exec: "):
                    fehler.append(f"{name}: weder stderr-Zeile noch die Grenze aus OPEN F2-13")
                if e.get("exit") not in (64, 65, 66, 69, 70, 73, 77, 78):
                    fehler.append(f"{name}: Exitcode außerhalb von Vertrag 1")
        elif form == "mac":
            m = f.get("eigenschaft")
            abdeckung.setdefault(m, []).append(f.get("art"))
            if f.get("anforderung") not in ANFORDERUNGEN:
                fehler.append(f"{name}: Anforderung fehlt oder unbekannt")
            if not str(f.get("beleg", "")).startswith(("gemessen", "hergeleitet", "nicht gemessen")):
                fehler.append(f"{name}: Beleg ohne Stand")
            for feld in ("ausgangslage", "handlung"):
                if not f.get(feld):
                    fehler.append(f"{name}: {feld} fehlt")
            if not e.get("erwartet") or not e.get("messwerte"):
                fehler.append(f"{name}: erwartet oder messwerte fehlt")
        else:
            fehler.append(f"{name}: Form {form!r} unbekannt")
    for m in EIGENSCHAFTEN:
        if sorted(abdeckung.get(m, [])) != ["fall", "gegenprobe"]:
            fehler.append(f"{m}: braucht genau einen Fall und eine Gegenprobe, hat {abdeckung.get(m)}")
    for m in set(abdeckung) - set(EIGENSCHAFTEN):
        fehler.append(f"{m}: Eigenschaft unbekannt")
    print(f"Fassung 2: Fälle {sum(zahl.values())} ({', '.join(f'{k} {v}' for k, v in sorted(zahl.items()))}); Schema: {schema_stand}")
    for x in fehler:
        print("FEHLER", x)
    print(f"{len(fehler)} Fehler")
    return 1 if fehler else 0


if __name__ == "__main__":
    sys.exit(main())
