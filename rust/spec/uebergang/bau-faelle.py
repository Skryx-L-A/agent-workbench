#!/usr/bin/env python3
"""Baut die sichtbaren Fälle des Vertrags `uebergang` neu: faelle/<name>.json und erwartet/<name>.json.

Aufruf: python3 -I -B rust/spec/uebergang/bau-faelle.py
Jede Erwartung der Formen klassendatei, ist-stand, rechnen und pruefen rechnet die Referenz (referenz.py); keine ist von Hand
geschrieben. Die Formen aufruf und ablauf beschreiben Aufrufe des gebauten Programms; ihre Erwartung steht im Katalog unten und
trägt `gebaut: true`; sie läuft in crates/uebergang/tests/ablauf.rs. Alle Daten sind erfunden. Gleiche Eingabe ergibt gleiche Bytes.
"""
import hashlib
import json
import shutil
import sys
from pathlib import Path

HIER = Path(__file__).resolve().parent
sys.path.insert(0, str(HIER))
import referenz as R  # noqa: E402

VORGABE = {"klassen": ["oeffentlich", "intern", "vertraulich", "kundendaten"], "routen": [],
           "kunden": [{"schluessel": "k-brot"}, {"schluessel": "k-rad"}], "vorgabestufe": "kundendaten"}
ALT = {"PUBLIC": "oeffentlich", "INTERNAL": "intern", "CONFIDENTIAL": "vertraulich", "CUSTOMER": "kundendaten"}


def kd(ordner=None, **mehr):
    d = {"fassung": 1, "altklassen": dict(ALT), "vorgabe": "intern", "ordner": ordner or {}}
    d.update(mehr)
    return {k: v for k, v in d.items() if v is not None}


def sha(text):
    return hashlib.sha256(text.encode("utf-8")).hexdigest()


def e(rel, kopf=None):
    return {"rel": rel, "sha256": sha("inhalt:" + rel), "kopf": kopf}


FAELLE = []


def fall(name, form, regel, beschreibung, **daten):
    FAELLE.append((name, {"form": form, "regel": regel, "beschreibung": beschreibung, **daten}))


# ---- Form klassendatei (U1) ------------------------------------------------------------------------------------------
fall("k-gueltig", "klassendatei", ["U1"], "Vollständige Klassendatei mit Vorgabe, zwei Ordnern, Kunde und senken.",
     vorgabe=VORGABE, klassendatei=kd({"projekte/garten": {"klasse": "vertraulich"},
                                       "kunden/brot": {"klasse": "kundendaten", "kunden": ["k-brot"]},
                                       "themen/offen": {"klasse": "oeffentlich", "senken": True}}))
fall("k-ohne-vorgabe", "klassendatei", ["U1", "U7"], "Ohne Feld vorgabe gilt die Vorgabestufe der Einstellungen.",
     vorgabe=VORGABE, klassendatei=kd(vorgabe=None))
fall("k-fassung", "klassendatei", ["U1"], "fassung 2 ist unbekannt.", vorgabe=VORGABE, klassendatei=kd(fassung=2))
fall("k-schluessel-unbekannt", "klassendatei", ["U1"], "Ein unbekannter Schlüssel oben macht die Datei ungültig.",
     vorgabe=VORGABE, klassendatei=kd(kommentar="x"))
fall("k-eintrag-unbekannt", "klassendatei", ["U1"], "Ein unbekannter Schlüssel in einem Eintrag.",
     vorgabe=VORGABE, klassendatei=kd({"a": {"klasse": "intern", "lower": True}}))
fall("k-altklassen-fehlt", "klassendatei", ["U1"], "altklassen nennt CONFIDENTIAL nicht.",
     vorgabe=VORGABE, klassendatei=kd(altklassen={k: v for k, v in ALT.items() if k != "CONFIDENTIAL"}))
fall("k-klasse-unbekannt", "klassendatei", ["U1"], "Ein Ordner nennt eine Klasse, die die Einstellungen nicht kennen.",
     vorgabe=VORGABE, klassendatei=kd({"a": {"klasse": "geheim"}}))
fall("k-alt-gross-geschrieben", "klassendatei", ["U1"], "Eine Klasse in alter Schreibweise ist keine neue Klasse.",
     vorgabe=VORGABE, klassendatei=kd({"a": {"klasse": "INTERNAL"}}))
fall("k-altklassen-reihenfolge", "klassendatei", ["U1"], "INTERNAL läge über CONFIDENTIAL.",
     vorgabe=VORGABE, klassendatei=kd(altklassen={**ALT, "INTERNAL": "vertraulich", "CONFIDENTIAL": "intern"}))
fall("k-altklassen-zusammen", "klassendatei", ["U1"], "Zwei alte Klassen auf dieselbe neue Klasse sind erlaubt.",
     vorgabe=VORGABE, klassendatei=kd(altklassen={**ALT, "CONFIDENTIAL": "kundendaten"}))
fall("k-altklassen-kunde", "klassendatei", ["U1"], "CUSTOMER muss auf die höchste Klasse gehen.",
     vorgabe=VORGABE, klassendatei=kd(altklassen={**ALT, "CUSTOMER": "vertraulich", "CONFIDENTIAL": "vertraulich"}))
for n, p in [("punkt", "a/./b"), ("zurueck", "a/../b"), ("leer-teil", "a//b"), ("schraeg-anfang", "/a"),
             ("schraeg-ende", "a/"), ("wurzel", ""), ("steuer", "a\tb")]:
    fall(f"k-pfad-{n}", "klassendatei", ["U1"], f"Pfad {p!r} hat nicht die Form.",
         vorgabe=VORGABE, klassendatei=kd({p: {"klasse": "intern"}}))
for n, p in [("geheim-tief", "projekte/90-Secrets/x"), ("meta", "_meta"), ("git", "a/.git"), ("punktordner", ".brain")]:
    fall(f"k-pfad-{n}", "klassendatei", ["U1"], f"Pfad {p!r} liegt in einem gesperrten Ordner.",
         vorgabe=VORGABE, klassendatei=kd({p: {"klasse": "intern"}}))
fall("k-kunde-unbekannt", "klassendatei", ["U1", "U4"], "Ein Eintrag nennt einen Kunden, den die Einstellungen nicht kennen.",
     vorgabe=VORGABE, klassendatei=kd({"a": {"klasse": "kundendaten", "kunden": ["k-zelt"]}}))
fall("k-altkunde-unbekannt", "klassendatei", ["U1", "U4"], "altkunden zeigt auf einen unbekannten Kunden.",
     vorgabe=VORGABE, klassendatei=kd(altkunden={"BROT": "k-zelt"}))
fall("k-syntax", "klassendatei", ["U1"], "Kein JSON: Exit 3, nicht 5.", vorgabe=VORGABE, text='{"fassung": 1,')
fall("k-doppelt", "klassendatei", ["U1"], "Ein doppelter Schlüssel ist unlesbar (Exit 3).", vorgabe=VORGABE,
     text='{"fassung": 1, "fassung": 1, "altklassen": {}, "ordner": {}}')
fall("k-liste", "klassendatei", ["U1"], "Eine Liste statt eines Objekts ist unlesbar.", vorgabe=VORGABE, text="[]")

# ---- Form ist-stand (U6) ---------------------------------------------------------------------------------------------
IST = {"folders": {"projekte/garten": {"class": "CONFIDENTIAL"}, "kunden/brot": {"class": "CUSTOMER", "customers": ["BROT"]}},
       "folder_default": {"class": "INTERNAL", "customers": []}}
fall("i-gueltig", "ist-stand", ["U6", "U4"], "Ist-Stand mit alten Namen und einem alten Kunden aus altkunden.",
     vorgabe=VORGABE, klassendatei=kd(altkunden={"BROT": "k-brot"}), ist=IST)
fall("i-unbekannte-klasse", "ist-stand", ["U6"], "Ein unbekannter alter Klassenname gilt als höchste Klasse.",
     vorgabe=VORGABE, klassendatei=kd(), ist={"folders": {"a": {"class": "SECRET"}}, "folder_default": {"class": "internal"}})
fall("i-ohne-default", "ist-stand", ["U6"], "folder_default fehlt: falsche Form, Exit 3.",
     vorgabe=VORGABE, klassendatei=kd(), ist={"folders": {}})
fall("i-ohne-class", "ist-stand", ["U6"], "Ein Eintrag ohne class: falsche Form, Exit 3.",
     vorgabe=VORGABE, klassendatei=kd(), ist={"folders": {"a": {"customers": []}}, "folder_default": {"class": "INTERNAL"}})

# ---- Form rechnen (U2 bis U8) ----------------------------------------------------------------------------------------
GARTEN = {"projekte/garten": {"klasse": "vertraulich"}, "projekte/garten/offen": {"klasse": "oeffentlich"}}
fall("r-vererbung", "rechnen", ["U2", "U5"], "Längster Präfix nach ganzen Teilen; projekte/gartenzaun erbt nicht von projekte/garten.",
     vorgabe=VORGABE, klassendatei=kd(GARTEN), ist=None,
     einheiten=[e("projekte/garten/beet.md"), e("projekte/garten/offen/samen.md"), e("projekte/garten/offen/tief/topf.md"),
                e("projekte/gartenzaun/latte.md"), e("wurzel.md")])
fall("r-a57", "rechnen", ["U2", "U7"], "Zuordnung F1 intern, F2 kundendaten; ein dritter Ordner ohne Angabe erhält die Vorgabe.",
     vorgabe=VORGABE, klassendatei=kd({"f1": {"klasse": "intern"}, "f2": {"klasse": "kundendaten", "kunden": ["k-rad"]}}),
     ist=None, einheiten=[e("f1/a.md"), e("f1/b.md"), e("f2/c.md"), e("f3/d.md")])
fall("r-ohne-vorgabe", "rechnen", ["U7"], "Ohne vorgabe der Klassendatei gilt die Vorgabestufe, hier die höchste Klasse.",
     vorgabe=VORGABE, klassendatei=kd({"f1": {"klasse": "intern"}}, vorgabe=None), ist=None,
     einheiten=[e("f1/a.md"), e("frei/b.md")])
fall("r-kopf-hebt", "rechnen", ["U3"], "Kopf in alter Schreibung hebt; gleiche und neue Schreibung; Groß und klein zählen nicht.",
     vorgabe=VORGABE, klassendatei=kd({"t": {"klasse": "intern"}}), ist=None,
     einheiten=[e("t/a.md", {"datenklasse": "CONFIDENTIAL"}), e("t/b.md", {"datenklasse": "internal"}),
                e("t/c.md", {"datenklasse": "Customer"}), e("t/d.md", {"datenklasse": "vertraulich"}),
                e("t/e.md", {"datenklasse": " INTERNAL "})])
fall("r-kopf-senkt-nicht", "rechnen", ["U3"], "Ein niedrigeres Kopffeld zählt nicht und gibt einen Befund.",
     vorgabe=VORGABE, klassendatei=kd({"t": {"klasse": "vertraulich"}}), ist=None,
     einheiten=[e("t/a.md", {"datenklasse": "PUBLIC"}), e("t/b.md", {"datenklasse": "oeffentlich"})])
fall("r-kopf-unbekannt", "rechnen", ["U3"], "Unbekannter, leerer oder Listenwert: höchste Klasse mit Befund.",
     vorgabe=VORGABE, klassendatei=kd({"t": {"klasse": "oeffentlich"}}), ist=None,
     einheiten=[e("t/a.md", {"datenklasse": "SECRET"}), e("t/b.md", {"datenklasse": ""}),
                e("t/c.md", {"datenklasse": ["INTERNAL"]})])
fall("r-kunden", "rechnen", ["U4"], "Kunden aus Ordner und Kopf vereinigt; altkunden übersetzt; '-' heißt kein Kunde; Unbekannte bleiben mit Befund.",
     vorgabe=VORGABE, klassendatei=kd({"k": {"klasse": "kundendaten", "kunden": ["k-brot"]}}, altkunden={"RAD": "k-rad"}),
     ist=None, einheiten=[e("k/a.md", {"kunde": "RAD, k-brot"}), e("k/b.md", {"kunde": "-"}),
                          e("k/c.md", {"kunde": ["RAD", " k-brot "]}), e("k/d.md", {"kunde": "ZELT"}),
                          e("k/e.md", {"kunde": ["a,b"]})])
fall("r-ist-hebt", "rechnen", ["U6", "U5"], "Ist-Stand höher als die Vorgabe: Klasse still gehoben, Zusatzeintrag ist-stand.",
     vorgabe=VORGABE, klassendatei=kd({"projekte/garten": {"klasse": "vertraulich"}}),
     ist={"folders": {"projekte/rad": {"class": "CONFIDENTIAL"}, "projekte/garten": {"class": "INTERNAL"}},
          "folder_default": {"class": "PUBLIC"}},
     einheiten=[e("projekte/rad/kette.md"), e("projekte/garten/beet.md"), e("frei/x.md")])
fall("r-ist-blockiert", "rechnen", ["U6"], "Zuordnung unter dem Ist-Stand ohne senken: blockierender Befund, Exit 5.",
     vorgabe=VORGABE, klassendatei=kd({"projekte/garten": {"klasse": "intern"}}),
     ist={"folders": {"projekte/garten": {"class": "CONFIDENTIAL"}}, "folder_default": {"class": "INTERNAL"}},
     einheiten=[e("projekte/garten/beet.md")])
fall("r-ist-geerbt-blockiert", "rechnen", ["U6"], "Auch ein geerbter ausdrücklicher Eintrag unter dem Ist-Stand blockiert.",
     vorgabe=VORGABE, klassendatei=kd({"projekte": {"klasse": "intern"}}),
     ist={"folders": {"projekte/garten/protokolle": {"class": "CONFIDENTIAL"}}, "folder_default": {"class": "INTERNAL"}},
     einheiten=[e("projekte/garten/beet.md"), e("projekte/garten/protokolle/p1.md")])
fall("r-ist-senken", "rechnen", ["U6", "U5"], "senken: true setzt die eigene Klasse unter dem Ist-Stand; Kunden nur die des Eintrags.",
     vorgabe=VORGABE, klassendatei=kd({"themen/offen": {"klasse": "oeffentlich", "senken": True}}),
     ist={"folders": {"themen/offen": {"class": "INTERNAL", "customers": ["k-rad"]},
                      "themen/offen/tief": {"class": "CONFIDENTIAL"}},
          "folder_default": {"class": "INTERNAL"}},
     einheiten=[e("themen/offen/a.md"), e("themen/offen/tief/b.md")])
fall("r-ist-kunden", "rechnen", ["U6", "U4"], "Kunden des Ist-Stands kommen hinzu, auch bei gleicher Klasse.",
     vorgabe=VORGABE, klassendatei=kd({"k": {"klasse": "kundendaten"}}, altkunden={"BROT": "k-brot"}),
     ist={"folders": {"k": {"class": "CUSTOMER", "customers": ["BROT"]}}, "folder_default": {"class": "INTERNAL"}},
     einheiten=[e("k/a.md")])
fall("r-kaputt", "rechnen", ["U8"], "Ein unlesbarer Kopf ergibt die höchste Klasse mit Befund; ohne Kopf gilt der Ordner.",
     vorgabe=VORGABE, klassendatei=kd({"t": {"klasse": "oeffentlich"}}), ist=None,
     einheiten=[e("t/kaputt.md", "unlesbar"), e("t/ohne-kopf.md", None), e("t/leer-kopf.md", {})])
fall("r-sitzungen", "rechnen", ["U2", "U12"], "Sitzungen und Quellen werden wie jede Einheit eingestuft, nie geschrieben.",
     vorgabe=VORGABE, klassendatei=kd({"projekte/garten": {"klasse": "vertraulich"}}), ist=None,
     einheiten=[e("projekte/garten/sessions/s1.md", {"datenklasse": "PUBLIC"}), e("00-sources/q1.md")])

# ---- Form pruefen (U9, A55) ------------------------------------------------------------------------------------------
_basis = R.rechnen(R.vorgabe_lesen(VORGABE), R.klassendatei_pruefen(kd({"f1": {"klasse": "intern"},
                                                                        "f2": {"klasse": "kundendaten"}}),
                                                                     R.vorgabe_lesen(VORGABE)), None,
                   [e("f1/a.md"), e("f1/b.md", {"datenklasse": "CONFIDENTIAL"}), e("f2/c.md")])
JETZT = [e("f1/a.md"), e("f1/b.md", {"datenklasse": "CONFIDENTIAL"}), e("f2/c.md")]
ALT_M = {x["rel"]: x["sha256"] for x in JETZT}
RD, KS = _basis["regeldatei"], _basis["klassenstand"]


def ks_mit(aend):
    k = json.loads(json.dumps(KS))
    for x in k["einheiten"]:
        x.update(aend.get(x["rel"], {}))
    return k


fall("p-gruen", "pruefen", ["U9"], "Unverändert übergeführt: grün.", vorgabe=VORGABE, alt=ALT_M, jetzt=JETZT,
     regeldatei=RD, klassenstand=KS)
fall("p-a55-rot", "pruefen", ["U9"], "A55: eine Notiz gelöscht und eine Klasse im Klassenstand geändert; beide Pfade erscheinen.",
     vorgabe=VORGABE, alt=ALT_M, jetzt=[x for x in JETZT if x["rel"] != "f2/c.md"],
     regeldatei=RD, klassenstand=ks_mit({"f1/a.md": {"geerbt": "oeffentlich"}}))
fall("p-notiz-geaendert", "pruefen", ["U9"], "Eine Notiz hat seit dem Übergang andere Bytes.", vorgabe=VORGABE, alt=ALT_M,
     jetzt=[{**x, "sha256": sha("neu")} if x["rel"] == "f1/a.md" else x for x in JETZT], regeldatei=RD, klassenstand=KS)
fall("p-neue-notiz", "pruefen", ["U9"], "Eine Notiz ist nach dem Übergang dazugekommen.", vorgabe=VORGABE, alt=ALT_M,
     jetzt=JETZT + [e("f1/neu.md")], regeldatei=RD, klassenstand=KS)
fall("p-regeln-geaendert", "pruefen", ["U9"], "Die Regeldatei passt nicht mehr zum Klassenstand.", vorgabe=VORGABE, alt=ALT_M,
     jetzt=JETZT, regeldatei={**RD, "ordner": {**RD["ordner"], "f2": {**RD["ordner"]["f2"], "klasse": "vertraulich"}}},
     klassenstand=KS)
fall("p-kopf-geaendert", "pruefen", ["U9", "U3"], "Der Kopf einer Notiz hebt heute höher als beim Übergang.", vorgabe=VORGABE,
     alt=ALT_M, jetzt=[{**x, "kopf": {"datenklasse": "CUSTOMER"}} if x["rel"] == "f1/a.md" else x for x in JETZT],
     regeldatei=RD, klassenstand=KS)

IST_GLEICH = {"folders": {"f1": {"class": "INTERNAL"}, "f2": {"class": "CUSTOMER"}}, "folder_default": {"class": "INTERNAL"}}
fall("p-ist-gleich", "pruefen", ["U9", "U6"], "Mit --ist: der Ist-Stand liegt nicht über der Regel, grün.", vorgabe=VORGABE, alt=ALT_M,
     jetzt=JETZT, regeldatei=RD, klassenstand=KS, ist=IST_GLEICH)
fall("p-unter-ist-klasse", "pruefen", ["U9", "U6"], "Mit --ist: f1 liegt unter dem Ist-Stand ohne senken; es steht in unter_ist.",
     vorgabe=VORGABE, alt=ALT_M, jetzt=JETZT, regeldatei=RD, klassenstand=KS,
     ist={**IST_GLEICH, "folders": {**IST_GLEICH["folders"], "f1": {"class": "CONFIDENTIAL"}}})
fall("p-unter-ist-kunde", "pruefen", ["U9", "U6", "U4"],
     "Mit --ist: Der alte Stand hatte für f2 den Kunden k-brot, die Regel hat ihn nicht; f2 steht in unter_ist, der Befehl ist rot.",
     vorgabe=VORGABE, alt=ALT_M, jetzt=JETZT, regeldatei=RD, klassenstand=KS,
     ist={**IST_GLEICH, "folders": {**IST_GLEICH["folders"], "f2": {"class": "CUSTOMER", "customers": ["k-brot"]}}})

# ---- Formen aufruf und ablauf (gebaut: true) ------------------------------------------------------------------------
NOTIZ = "---\nid: 01ABCDEFGHJKMNPQRSTVWXYZ00\nschema: 4\ntitle: Beet\ntype: note\nclass: knowledge\n---\n\nFür künftige Sessions: Beet.\n"
BAUM = {"projekte/garten/beet.md": NOTIZ, "projekte/garten/sessions/s1.md": NOTIZ.replace("type: note", "type: session"),
        "00-sources/q1.md": NOTIZ, "90-secrets/x.md": "geheim\n"}
AUF = [
    ("a-plan-schreibt-nichts", ["U12"], "plan schreibt nichts, nirgends, auch kein Journal.",
     [{"aufruf": ["plan", "<vault>", "--vorgabe", "<vorgabe>", "--klassen", "<klassen>"], "exit": 0,
       "zustand": {"vault": "wie-vorher", "journal": "fehlt", "regeln": "fehlt", "stand": "fehlt"}}]),
    ("a-journal-im-vault", ["U11"], "Ein Journal im Vault ist ein Aufruffehler.",
     [{"aufruf": ["apply", "<vault>", "--vorgabe", "<vorgabe>", "--klassen", "<klassen>", "--regeln", "<regeln>",
                  "--stand", "<stand>", "--journal", "<vault>/j"], "exit": 2, "zustand": {"vault": "wie-vorher"}}]),
    ("a-ausgabe-im-vault", ["U12"], "Regeldatei oder Klassenstand im Vault ist ein Aufruffehler.",
     [{"aufruf": ["apply", "<vault>", "--vorgabe", "<vorgabe>", "--klassen", "<klassen>", "--regeln", "<vault>/r.json",
                  "--stand", "<stand>", "--journal", "<journal>"], "exit": 2, "zustand": {"vault": "wie-vorher"}}]),
    ("a-kurzform", ["U11"], "Eine Kurzform der Option ist ein Aufruffehler.",
     [{"aufruf": ["plan", "<vault>", "-k", "<klassen>"], "exit": 2, "zustand": {"vault": "wie-vorher"}}]),
    ("a-notiz-nicht-utf8", ["U8"], "Eine Notiz mit Bytes, die kein UTF-8 sind: kopf-unlesbar, höchste Klasse, Exit 0.",
     [{"vorher": "kaputt-anlegen", "aufruf": ["plan", "<vault>", "--vorgabe", "<vorgabe>", "--klassen", "<klassen>"], "exit": 0,
       "befund": {"art": "kopf-unlesbar", "rel": "projekte/garten/kaputt.md"}, "zustand": {"vault": "wie-vorher"}}]),
    ("a-notiz-nicht-lesbar", ["U8"], "Eine Notiz ohne Leserecht: Exit 3 unlesbar, nichts geschrieben.",
     [{"vorher": "leserecht-entziehen", "aufruf": ["apply", "<vault>", "--vorgabe", "<vorgabe>", "--klassen", "<klassen>",
                  "--regeln", "<regeln>", "--stand", "<stand>", "--journal", "<journal>"], "exit": 3,
       "zustand": {"vault": "wie-vorher", "journal": "fehlt", "regeln": "fehlt", "stand": "fehlt"}}]),
]
ABL = [
    ("b-apply-rollback-bytegleich", ["U10", "U12"], "A56: apply, dann rollback; Vault, Regeldatei und Klassenstand wie vorher.",
     [{"aufruf": ["apply"], "exit": 0, "zustand": {"vault": "wie-vorher", "regeln": "geaendert", "stand": "geaendert"}},
      {"aufruf": ["rollback"], "exit": 0, "zustand": {"vault": "wie-am-start", "regeln": "wie-am-start", "stand": "wie-am-start"},
       "ausgabe": {"vault_gleich": True}}]),
    ("b-apply-zweimal", ["U10"], "Ein zweites gleiches apply ändert kein Byte, auch nicht im Journal.",
     [{"aufruf": ["apply"], "exit": 0}, {"aufruf": ["apply"], "exit": 0, "ausgabe": {"geaendert": False},
                                        "zustand": {"journal": "wie-nach-1", "regeln": "wie-nach-1", "stand": "wie-nach-1"}}]),
    ("b-stapel", ["U10", "U11"], "apply, apply (andere Klassendatei), rollback, rollback, rollback: Stand vor dem ersten apply, der dritte ändert nichts.",
     [{"aufruf": ["apply"], "exit": 0}, {"aufruf": ["apply", "--klassen", "<klassen-2>"], "exit": 0},
      {"aufruf": ["rollback"], "exit": 0, "zustand": {"regeln": "wie-nach-1", "stand": "wie-nach-1"}},
      {"aufruf": ["rollback"], "exit": 0, "zustand": {"regeln": "wie-am-start", "stand": "wie-am-start"}},
      {"aufruf": ["rollback"], "exit": 0, "ausgabe": {"geaendert": False}}]),
    ("b-sperre", ["U11"], "Liegt <journal>/sperre, enden apply und rollback mit Exit 6 und schreiben nichts.",
     [{"vorher": "sperre-anlegen", "aufruf": ["apply"], "exit": 6, "zustand": {"regeln": "fehlt", "stand": "fehlt"}},
      {"aufruf": ["rollback"], "exit": 6}]),
    ("b-geaendert-seit-apply", ["U10"], "Eine Ausgabedatei wurde nach apply geändert: rollback lehnt ab (Exit 5).",
     [{"aufruf": ["apply"], "exit": 0}, {"vorher": "regeln-aendern", "aufruf": ["rollback"], "exit": 5,
                                        "ausgabe": {"fehler": "geaendert-seit-apply"}}]),
    ("b-notiz-geaendert-dann-rollback", ["U10"], "Eine Notiz wurde nach apply geändert: rollback stellt die eigenen Dateien her, meldet vault_gleich false, Exit 7.",
     [{"aufruf": ["apply"], "exit": 0}, {"vorher": "notiz-aendern", "aufruf": ["rollback"], "exit": 7,
                                        "ausgabe": {"vault_gleich": False, "vault_abweichend": ["projekte/garten/beet.md"]}}]),
    ("b-check-gruen", ["U9"], "Nach apply ist check grün (Exit 0); nach Löschen einer Notiz rot (Exit 7).",
     [{"aufruf": ["apply"], "exit": 0}, {"aufruf": ["check"], "exit": 0, "ausgabe": {"ok": True}},
      {"vorher": "notiz-loeschen", "aufruf": ["check"], "exit": 7, "ausgabe": {"fehlend": ["projekte/garten/beet.md"]}}]),
    ("b-bericht-protokoll", ["U13"], "apply legt Bericht und Protokollzeile an; beide nennen keinen Notizpfad, keinen Titel, keinen Kunden.",
     [{"aufruf": ["apply"], "exit": 0, "bericht": {"enthaelt_nicht": ["beet", "Beet", "sessions/s1", "k-brot"]}}]),
]
for name, regel, b, schritte in AUF:
    fall(name, "aufruf", regel, b, baum=BAUM, vorgabe=VORGABE,
         klassendatei=kd({"projekte/garten": {"klasse": "vertraulich"}}), schritte=schritte)
for name, regel, b, schritte in ABL:
    fall(name, "ablauf", regel, b, baum=BAUM, vorgabe=VORGABE,
         klassendatei=kd({"projekte/garten": {"klasse": "vertraulich"}}),
         klassendatei_2=kd({"projekte/garten": {"klasse": "kundendaten"}}), schritte=schritte)


# ---- Erwartungen -----------------------------------------------------------------------------------------------------
def streng(text):
    def paare(liste):
        obj = {}
        for k, v in liste:
            if k in obj:
                raise ValueError("doppelt")
            obj[k] = v
        return obj
    return json.loads(text, object_pairs_hook=paare)


def erwartung(f):
    vg = R.vorgabe_lesen(f["vorgabe"])
    form = f["form"]
    if form == "klassendatei":
        try:
            obj = streng(f["text"]) if "text" in f else f["klassendatei"]
            R.klassendatei_pruefen(obj, vg)
            return {"exit": 0, "gueltig": True, "grund": None}
        except (ValueError, R.Unlesbar):
            return {"exit": 3, "gueltig": False, "grund": "unlesbar"}
        except R.Ungueltig as x:
            return {"exit": 5, "gueltig": False, "grund": str(x)}
    if form == "ist-stand":
        k = R.klassendatei_pruefen(f["klassendatei"], vg)
        try:
            return {"exit": 0, "gelesen": R.ist_lesen(f["ist"], vg, k)}
        except R.Unlesbar:
            return {"exit": 3, "gelesen": None}
    if form == "rechnen":
        k = R.klassendatei_pruefen(f["klassendatei"], vg)
        ist = R.ist_lesen(f["ist"], vg, k) if f["ist"] is not None else None
        r = R.rechnen(vg, k, ist, f["einheiten"])
        return {"exit": 5 if r["blockiert"] else 0, **r}
    if form == "pruefen":
        r = R.pruefen(vg, f["alt"], f["jetzt"], f["regeldatei"], f["klassenstand"], f.get("ist"))
        return {"exit": 0 if r["ok"] else 7, **r}
    return {"gebaut": True, "schritte": f["schritte"]}


def main():
    for teil in ("faelle", "erwartet"):
        shutil.rmtree(HIER / teil, ignore_errors=True)
        (HIER / teil).mkdir()
    namen = set()
    for name, f in FAELLE:
        if name in namen:
            raise SystemExit(f"Fall doppelt: {name}")
        namen.add(name)
        if f["form"] in ("aufruf", "ablauf"):
            f = {**f, "gebaut": True}
        for teil, obj in (("faelle", f), ("erwartet", erwartung(f))):
            (HIER / teil / f"{name}.json").write_text(json.dumps(obj, ensure_ascii=False, indent=1, sort_keys=True) + "\n",
                                                     encoding="utf-8")
    print(f"{len(FAELLE)} Fälle geschrieben")
    return 0


if __name__ == "__main__":
    sys.exit(main())
