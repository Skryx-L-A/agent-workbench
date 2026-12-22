#!/usr/bin/env python3
"""Baut die sichtbaren Fälle des Vertrags `wissensquellen` neu: faelle/<name>.json und erwartet/<name>.json.

Aufruf: python3 -I -B rust/spec/wissensquellen/bau-faelle.py
Jede Erwartung rechnet die Referenz (referenz.py); keine ist von Hand geschrieben. Jeder Fall trägt `richtung` (`gut` oder
`schlecht`); die Prüfung hält sie gegen die Erwartung. Alle Daten sind erfunden. Gleiche Eingabe ergibt gleiche Bytes.
"""
import copy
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

Q = {
    "notizen": {"art": "markdown-vault", "ort": {"repo": "https://git.example.org/person-a/notizen.git", "zweig": "main"},
                "regeldatei": "/srv/regeln/notizen.json"},
    "tagebuch": {"art": "markdown-vault", "ort": {"repo": "/home/person-a/tagebuch", "zweig": "main"},
                 "datenklasse": "vertraulich"},
    "wiki": {"art": "wiki", "ort": {"server": "wiki"}, "datenklasse": "intern",
             "bereiche": {"BROT": {"datenklasse": "kundendaten", "kunde": "k-brot"}, "OFFEN": {"datenklasse": "oeffentlich"}}},
    "tickets": {"art": "tickets", "ort": {"server": "tickets"}, "datenklasse": "intern",
                "bereiche": {"RAD": {"datenklasse": "vertraulich", "kunde": "k-rad"}}, "schreiben": True},
    "planung": {"art": "planung", "ort": {"server": "planung"}, "nur": ["P1", "P2"]},
    "ablage": {"art": "dokumentablage", "ort": {"server": "https://dokumente.example.org/ablage", "wurzel": "abteilung"},
               "datenklasse": "intern", "bereiche": {"kunden/brot": {"datenklasse": "kundendaten", "kunde": "k-brot"}}},
    "code": {"art": "git-repo", "ort": {"repo": "https://git.example.org/team/werkzeug.git", "zweig": "main"},
             "datenklasse": "intern"},
    "index": {"art": "vektorindex", "ort": {"server": "https://index.example.org"}, "datenklasse": "vertraulich",
              "bereiche": {"handbuecher": {"datenklasse": "intern"}}},
    "portal": {"art": "fachportal", "ort": {"server": "fachportal"}, "datenklasse": "oeffentlich"},
}
RD = {"fassung": 1, "klassen_sha256": "0" * 64, "vorgabe": "intern", "altklassen": ALT, "altkunden": {"BROT": "k-brot"},
      "ordner": {"projekte/garten": {"klasse": "vertraulich", "kunden": [], "herkunft": "zuordnung"},
                 "kunden/brot": {"klasse": "kundendaten", "kunden": ["k-brot"], "herkunft": "zuordnung"},
                 "kunden/beide": {"klasse": "kundendaten", "kunden": ["k-brot", "k-rad"], "herkunft": "zuordnung"}}}
RDS = {"notizen": RD}
COMMIT = "3f" * 20


def qd(*namen, **mehr):
    quellen = {n: copy.deepcopy(Q[n]) for n in namen}
    for n, q in mehr.items():
        quellen[n] = q
    return {"fassung": 1, "quellen": quellen}


def alle():
    return qd(*Q)


def mit(name, **aend):
    q = copy.deepcopy(Q[name])
    for k, v in aend.items():
        if v is None:
            q.pop(k, None)
        else:
            q[k] = v
    return q


FAELLE = []
AUSSTEHEND = []


def fall(name, form, regel, richtung, beschreibung, **daten):
    FAELLE.append((name, {"form": form, "regel": regel, "richtung": richtung, "beschreibung": beschreibung,
                          "vorgabe": VORGABE, **daten}))


def fall_aus(name, form, regel, richtung, beschreibung, **daten):
    """Ein Fall, dessen Bau ein späterer Schritt liefert: er liegt in faelle-ausstehend/ und läuft in den Tests des Crates nicht."""
    AUSSTEHEND.append((name, {"form": form, "regel": regel, "richtung": richtung, "beschreibung": beschreibung,
                              "vorgabe": VORGABE, **daten}))


# ---- Form anmeldung (Q1 bis Q7) -------------------------------------------------------------------------------------
fall("a-alle-acht", "anmeldung", ["Q1", "Q2", "Q3", "Q5", "Q7"], "gut",
     "Eine Person meldet acht Quellen der acht Arten an, darunter zwei Vaults.", quellendatei=alle())
fall("a-leer", "anmeldung", ["Q1"], "gut", "Eine Quellendatei ohne Quelle ist gültig.", quellendatei=qd())
fall("a-mehrere-vaults", "anmeldung", ["Q1", "Q6"], "gut", "Drei Vaults derselben Person in drei Repos.",
     quellendatei=qd("notizen", "tagebuch", zweiter=mit("tagebuch", ort={"repo": "https://git.example.org/person-a/lesen",
                                                                          "zweig": "main"})))
fall("a-unlesbar", "anmeldung", ["Q1"], "schlecht", "Kein JSON: Exit 3.", text='{"fassung": 1,')
fall("a-schluessel-doppelt", "anmeldung", ["Q1", "Q6"], "schlecht", "Ein Quellschlüssel zweimal ist ein doppelter "
     "JSON-Schlüssel: Exit 3.", text='{"fassung": 1, "quellen": {"wiki": {"art": "wiki", "ort": {"server": "wiki"}}, '
     '"wiki": {"art": "wiki", "ort": {"server": "wiki2"}}}}')
fall("a-fassung", "anmeldung", ["Q1"], "schlecht", "fassung 2 ist unbekannt.", quellendatei={**qd("wiki"), "fassung": 2})
fall("a-feld-unbekannt", "anmeldung", ["Q1"], "schlecht", "Ein unbekanntes Feld in einer Quelle.",
     quellendatei=qd(wiki=mit("wiki", passwort="x")))
fall("a-schluessel-form", "anmeldung", ["Q1"], "schlecht", "Ein Quellschlüssel mit Großbuchstaben.",
     quellendatei=qd(Wiki=mit("wiki")))
fall("a-nur-leer", "anmeldung", ["Q1"], "schlecht", "Eine leere Auswahl nur wählt nichts und ist ungültig.",
     quellendatei=qd(planung=mit("planung", nur=[])))
fall("a-art-unbekannt", "anmeldung", ["Q2"], "schlecht", "Eine Art, die der Vertrag nicht kennt.",
     quellendatei=qd(wiki=mit("wiki", art="chat")))
fall("a-repo-lokal", "anmeldung", ["Q2"], "gut", "Ein Vault als absoluter Pfad auf dem Arbeitsplatz.",
     quellendatei=qd("tagebuch"))
fall("a-ort-ssh", "anmeldung", ["Q2"], "schlecht", "Git über SSH ist kein Ort dieses Vertrags.",
     quellendatei=qd(code=mit("code", ort={"repo": "git@git.example.org:team/werkzeug.git", "zweig": "main"})))
fall("a-zugangsdaten", "anmeldung", ["Q2"], "schlecht", "Name und Kennwort im Ort sind verboten.",
     quellendatei=qd(code=mit("code", ort={"repo": "https://a:geheim@git.example.org/team/werkzeug.git", "zweig": "main"})))
fall("a-zugangsdaten-index", "anmeldung", ["Q2"], "schlecht", "Auch ein Name allein vor @ im Server eines Index.",
     quellendatei=qd(index=mit("index", ort={"server": "https://leser@index.example.org"})))
fall("a-http", "anmeldung", ["Q2"], "schlecht", "Ein Server ohne TLS.",
     quellendatei=qd(index=mit("index", ort={"server": "http://index.example.org"})))
fall("a-ort-feld-fehlt", "anmeldung", ["Q2"], "schlecht", "Ein Git-Ort ohne zweig.",
     quellendatei=qd(code=mit("code", ort={"repo": "https://git.example.org/team/werkzeug.git"})))
fall("a-zweig-form", "anmeldung", ["Q2"], "schlecht", "Ein Zweig mit ..",
     quellendatei=qd(code=mit("code", ort={"repo": "https://git.example.org/team/werkzeug.git", "zweig": "a/../b"})))
fall("a-klasse-unbekannt", "anmeldung", ["Q3"], "schlecht", "Ein alter Klassenname ist keine Datenklasse der Vorgabe.",
     quellendatei=qd(code=mit("code", datenklasse="INTERNAL")))
fall("a-bereich-klasse-unbekannt", "anmeldung", ["Q3"], "schlecht", "Ein Bereich mit unbekannter Datenklasse.",
     quellendatei=qd(wiki=mit("wiki", bereiche={"X": {"datenklasse": "geheim"}})))
fall("a-ohne-klasse", "anmeldung", ["Q3"], "gut", "Eine Quelle ohne Datenklasse ist gültig; sie bekommt die Vorgabestufe.",
     quellendatei=qd("planung"))
fall("a-fachportal-bereiche", "anmeldung", ["Q3"], "schlecht", "Ein Fachportal kennt keine Bereiche.",
     quellendatei=qd(portal=mit("portal", bereiche={"A": {"datenklasse": "intern"}})))
fall("a-bereich-gesperrt", "anmeldung", ["Q3"], "schlecht", "Ein Pfadbereich in einem gesperrten Ordner.",
     quellendatei=qd(ablage=mit("ablage", bereiche={"x/90-Secrets": {"datenklasse": "intern"}})))
fall("a-bereich-kennung-form", "anmeldung", ["Q3"], "schlecht", "Eine Bereichskennung mit Leerraum am Rand.",
     quellendatei=qd(wiki=mit("wiki", bereiche={" BROT": {"datenklasse": "intern"}})))
fall("a-kunde-unbekannt", "anmeldung", ["Q4"], "schlecht", "Ein Kunde, den die Vorgabe nicht kennt.",
     quellendatei=qd(wiki=mit("wiki", bereiche={"ZELT": {"datenklasse": "kundendaten", "kunde": "k-zelt"}})))
fall("a-kunde-widerspruch", "anmeldung", ["Q4"], "schlecht", "Quelle eines Kunden, Bereich eines anderen Kunden.",
     quellendatei=qd(wiki=mit("wiki", kunde="k-brot", bereiche={"RAD": {"datenklasse": "kundendaten", "kunde": "k-rad"}})))
fall("a-kunde-gleich", "anmeldung", ["Q4"], "gut", "Quelle und Bereich nennen denselben Kunden.",
     quellendatei=qd(wiki=mit("wiki", kunde="k-brot", bereiche={"BROT": {"datenklasse": "kundendaten", "kunde": "k-brot"}})))
fall("a-schreiben-wiki", "anmeldung", ["Q5"], "gut", "Schreiben ausdrücklich für ein Wiki.",
     quellendatei=qd(wiki=mit("wiki", schreiben=True)))
fall("a-schreiben-index", "anmeldung", ["Q5"], "schlecht", "Ein Vektorindex ist nie beschreibbar.",
     quellendatei=qd(index=mit("index", schreiben=True)))
fall("a-schreiben-portal", "anmeldung", ["Q5"], "schlecht", "Ein öffentliches Fachportal ist nie beschreibbar.",
     quellendatei=qd(portal=mit("portal", schreiben=True)))
fall("a-doppelt-schreibweise", "anmeldung", ["Q6"], "schlecht", "Dasselbe Repo in zwei Schreibweisen ist doppelt.",
     quellendatei=qd("code", code2=mit("code", ort={"repo": "https://GIT.example.org/team/werkzeug/", "zweig": "main"})))
fall("a-anderer-zweig", "anmeldung", ["Q6"], "schlecht", "Ein anderer Zweig desselben Repos ist dieselbe Quelle.",
     quellendatei=qd("code", code2=mit("code", ort={"repo": "https://git.example.org/team/werkzeug.git",
                                                     "zweig": "entwicklung"})))
fall("a-vault-und-repo", "anmeldung", ["Q6"], "schlecht", "Vault und Repo auf demselben Repo mit überlappender Auswahl.",
     quellendatei=qd(v=mit("tagebuch", ort=Q["code"]["ort"], nur=["texte"]), code=mit("code", nur=["texte/api"])))
fall("a-getrennte-auswahl", "anmeldung", ["Q6"], "gut", "Zwei Quellen auf demselben Repo mit getrennter Auswahl.",
     quellendatei=qd(v=mit("tagebuch", ort=Q["code"]["ort"], nur=["texte"]), code=mit("code", nur=["src", "docsatz"])))
fall("a-mcp-gleicher-server", "anmeldung", ["Q6", "Q17"], "gut", "Wiki und Ticketsystem ohne Auswahl auf demselben MCP-Server: "
     "Kennungsbereiche verschiedener Arten werden nicht verglichen.",
     quellendatei=qd("wiki", t=mit("tickets", ort={"server": "wiki"})))
fall("a-mcp-drei-arten", "anmeldung", ["Q17"], "gut", "Wiki, Ticketsystem und Planung ohne Auswahl auf einem Server.",
     quellendatei=qd("wiki", t=mit("tickets", ort={"server": "wiki"}), p=mit("planung", ort={"server": "wiki"}, nur=None)))
fall("a-mcp-zwei-wikis", "anmeldung", ["Q6", "Q17"], "schlecht", "Zwei Wikis ohne Auswahl auf demselben Server: doppelt.",
     quellendatei=qd("wiki", w2=mit("wiki")))
fall("a-mcp-zwei-wikis-ueberlappend", "anmeldung", ["Q6", "Q17"], "schlecht",
     "Zwei Wikis auf demselben Server, eines liest alles, das andere einen Bereich: ueberlappend.",
     quellendatei=qd("wiki", w2=mit("wiki", nur=["BROT"])))
fall("a-mcp-zwei-wikis-getrennt", "anmeldung", ["Q6", "Q17"], "gut", "Zwei Wikis auf demselben Server mit getrennter Auswahl.",
     quellendatei=qd(w1=mit("wiki", nur=["A"]), w2=mit("wiki", nur=["B"])))
fall("a-mcp-getrennt", "anmeldung", ["Q6"], "gut", "Zwei Quellen auf demselben MCP-Server mit getrennter Auswahl.",
     quellendatei=qd(wiki=mit("wiki", nur=["BROT"]), t=mit("tickets", ort={"server": "wiki"}, nur=["RAD"])))
fall("a-ablage-wurzel", "anmeldung", ["Q6"], "schlecht", "Zwei Ablagen, eine Wurzel liegt in der anderen.",
     quellendatei=qd("ablage", a2=mit("ablage", ort={"server": "https://dokumente.example.org/ablage",
                                                     "wurzel": "abteilung/vertrieb"}, bereiche=None)))
fall("a-ablage-nachbarn", "anmeldung", ["Q6"], "gut", "Zwei Ablagen mit Wurzeln, die nur im Namen beginnen wie die andere.",
     quellendatei=qd("ablage", a2=mit("ablage", ort={"server": "https://dokumente.example.org/ablage",
                                                     "wurzel": "abteilungen"}, bereiche=None)))
fall("a-port-443-doppelt", "anmeldung", ["Q19", "Q6"], "schlecht", "Der Standardport :443 gehört nicht zur Identität des Orts.",
     quellendatei=qd("code", code2=mit("code", ort={"repo": "https://git.example.org:443/team/werkzeug.git", "zweig": "main"})))
fall("a-port-anders", "anmeldung", ["Q19"], "gut", "Ein anderer Port ist ein anderer Ort.",
     quellendatei=qd("code", code2=mit("code", ort={"repo": "https://git.example.org:8443/team/werkzeug.git", "zweig": "main"})))
fall("a-port-443-index", "anmeldung", ["Q19", "Q6"], "schlecht", "Auch der Server eines Index: :443 und kein Port sind derselbe Ort.",
     quellendatei=qd("index", i2=mit("index", ort={"server": "https://INDEX.example.org:443/"})))
fall("a-regeldatei-nicht-vault", "anmeldung", ["Q7"], "schlecht", "Eine Regeldatei gibt es nur für den Vault.",
     quellendatei=qd(code=mit("code", datenklasse=None, regeldatei="/srv/r.json")))
fall("a-regeldatei-mit-klasse", "anmeldung", ["Q7"], "schlecht", "Regeldatei und Datenklasse der Quelle zugleich.",
     quellendatei=qd(notizen=mit("notizen", datenklasse="intern")))
fall("a-regeldatei-relativ", "anmeldung", ["Q7"], "schlecht", "Der Pfad der Regeldatei ist nicht absolut.",
     quellendatei=qd(notizen=mit("notizen", regeldatei="regeln/notizen.json")))

# ---- Form verbindung (Q13) ------------------------------------------------------------------------------------------
GUT = {"erreichbar": True, "lesbar": True, "schreibbar": False}
fall("v-alle-bereit", "verbindung", ["Q13", "Q5"], "gut", "Alle Proben gut; schreiben nur, wo angemeldet und möglich.",
     quellendatei=qd("wiki", "tickets", "code"), hub_server=["wiki", "tickets"],
     proben={"wiki": {**GUT, "schreibbar": True}, "tickets": {**GUT, "schreibbar": True}, "code": GUT})
fall("v-einzelausfall", "verbindung", ["Q13"], "schlecht", "Jede Quelle fällt allein aus; die übrigen bleiben bereit.",
     quellendatei=qd("wiki", "tickets", "code", "index", portal=mit("portal", an=False)),
     hub_server=["wiki", "fachportal"],
     proben={"wiki": GUT, "tickets": GUT, "code": {"erreichbar": False}, "index": {"erreichbar": True, "lesbar": False}})
fall("v-schreibrecht-fehlt", "verbindung", ["Q13", "Q5"], "gut", "Angemeldet mit schreiben, aber ohne Schreibrecht: "
     "bereit, nur lesend.", quellendatei=qd("tickets"), hub_server=["tickets"], proben={"tickets": GUT})

# ---- Form einstufen (Q3, Q4, Q5, Q7, Q8, Q12) -----------------------------------------------------------------------
A = alle()
fall("e-bereich-kunde", "einstufen", ["Q3", "Q4"], "gut", "Wiki-Bereich eines Kunden.", quellendatei=A, regeldateien=RDS,
     quelle="wiki", anfrage={"bereich": "BROT"})
fall("e-bereich-niedriger", "einstufen", ["Q3"], "gut", "Ein Bereich darf unter der Quelle liegen.", quellendatei=A,
     regeldateien=RDS, quelle="wiki", anfrage={"bereich": "OFFEN"})
fall("e-ohne-bereichseintrag", "einstufen", ["Q3"], "gut", "Ein Bereich ohne Eintrag bekommt die Datenklasse der Quelle.",
     quellendatei=A, regeldateien=RDS, quelle="wiki", anfrage={"bereich": "TEAM"})
fall("e-vorgabestufe", "einstufen", ["Q3"], "gut", "Eine Quelle ohne Datenklasse gibt die Vorgabestufe.", quellendatei=A,
     regeldateien=RDS, quelle="planung", anfrage={"bereich": "P1"})
fall("e-pfad-laengster", "einstufen", ["Q3", "Q4"], "gut", "Pfadbereich nach ganzen Teilen.", quellendatei=A,
     regeldateien=RDS, quelle="ablage", anfrage={"pfad": "kunden/brot/angebot.pdf"})
fall("e-pfad-nachbar", "einstufen", ["Q3"], "gut", "kunden/brotkorb liegt nicht in kunden/brot.", quellendatei=A,
     regeldateien=RDS, quelle="ablage", anfrage={"pfad": "kunden/brotkorb/liste.pdf"})
fall("e-portal", "einstufen", ["Q3"], "gut", "Ein Fachportal hat eine Datenklasse für alles.", quellendatei=A,
     regeldateien=RDS, quelle="portal", anfrage={})
fall("e-schreiben-vorgabe", "einstufen", ["Q5"], "gut", "Ohne Angabe ist eine Quelle nur lesbar.", quellendatei=A,
     regeldateien=RDS, quelle="wiki", anfrage={"bereich": "TEAM"})
fall("e-schreiben-ausdruecklich", "einstufen", ["Q5", "Q4"], "gut", "Ausdrücklich beschreibbar; Kunde des Bereichs.",
     quellendatei=A, regeldateien=RDS, quelle="tickets", anfrage={"bereich": "RAD"})
fall("e-quelle-kunde", "einstufen", ["Q4"], "gut", "Der Kunde der Quelle gilt auch für einen Bereich ohne Kunde.",
     quellendatei=qd(wiki=mit("wiki", kunde="k-brot", bereiche={"OFFEN": {"datenklasse": "oeffentlich"}})), regeldateien={},
     quelle="wiki", anfrage={"bereich": "OFFEN"})
fall("e-quelle-unbekannt", "einstufen", ["Q8"], "schlecht", "Eine Quelle, die nicht angemeldet ist.", quellendatei=A,
     regeldateien=RDS, quelle="fremd", anfrage={})
fall("e-quelle-aus", "einstufen", ["Q8"], "schlecht", "Eine abgeschaltete Quelle liefert nichts.",
     quellendatei=qd(wiki=mit("wiki", an=False)), regeldateien={}, quelle="wiki", anfrage={"bereich": "TEAM"})
fall("e-ausserhalb-auswahl", "einstufen", ["Q8"], "schlecht", "Ein Projekt außerhalb der Auswahl nur.", quellendatei=A,
     regeldateien=RDS, quelle="planung", anfrage={"bereich": "P3"})
fall("e-auswahl-ohne-bereich", "einstufen", ["Q8"], "schlecht", "Mit Auswahl braucht jedes Stück einen Bereich.",
     quellendatei=A, regeldateien=RDS, quelle="planung", anfrage={"bereich": None})
fall("e-auswahl-pfad", "einstufen", ["Q8"], "gut", "Ein Pfad in der Auswahl nur.",
     quellendatei=qd(code=mit("code", nur=["texte"])), regeldateien={}, quelle="code", anfrage={"pfad": "texte/a.md"})
fall("e-pfad-gesperrt", "einstufen", ["Q8"], "schlecht", "Ein Pfad in .git wird nie gelesen.", quellendatei=A,
     regeldateien=RDS, quelle="code", anfrage={"pfad": ".git/config"})
fall("e-anfrage-form", "einstufen", ["Q8"], "schlecht", "Ein Wiki kennt keinen Pfad.", quellendatei=A, regeldateien=RDS,
     quelle="wiki", anfrage={"pfad": "a.md"})
fall("e-regel-ordner", "einstufen", ["Q7"], "gut", "Datenklasse aus der Regeldatei, längster Präfix.", quellendatei=A,
     regeldateien=RDS, quelle="notizen", anfrage={"pfad": "projekte/garten/beete/hoch.md"})
fall("e-regel-vorgabe", "einstufen", ["Q7"], "gut", "Ohne Eintrag gilt vorgabe der Regeldatei.", quellendatei=A,
     regeldateien=RDS, quelle="notizen", anfrage={"pfad": "frei/x.md"})
fall("e-regel-kunde", "einstufen", ["Q7", "Q4"], "gut", "Kunde aus der Regeldatei.", quellendatei=A, regeldateien=RDS,
     quelle="notizen", anfrage={"pfad": "kunden/brot/a.md"})
fall("e-regel-zwei-kunden", "einstufen", ["Q7", "Q4"], "gut", "Zwei Kunden ergeben den leeren Kunden; darf sperrt ihn.",
     quellendatei=A, regeldateien=RDS, quelle="notizen", anfrage={"pfad": "kunden/beide/a.md"})
fall("e-regel-fehlt", "einstufen", ["Q7"], "schlecht", "Die Regeldatei ist nicht da: nichts aus der Quelle.",
     quellendatei=A, regeldateien={}, quelle="notizen", anfrage={"pfad": "frei/x.md"})
fall("e-regel-ungueltig", "einstufen", ["Q7"], "schlecht", "Die Regeldatei nennt eine unbekannte Datenklasse.",
     quellendatei=A, regeldateien={"notizen": {**RD, "vorgabe": "geheim"}}, quelle="notizen", anfrage={"pfad": "frei/x.md"})
fall("e-kopf-hebt", "einstufen", ["Q12"], "gut", "Der Kopf hebt über altklassen.", quellendatei=A, regeldateien=RDS,
     quelle="notizen", anfrage={"pfad": "frei/x.md", "kopf": {"datenklasse": "CONFIDENTIAL"}})
fall("e-kopf-senkt-nicht", "einstufen", ["Q12"], "gut", "Ein niedrigerer Kopf zählt nicht und gibt einen Befund.",
     quellendatei=A, regeldateien=RDS, quelle="notizen",
     anfrage={"pfad": "projekte/garten/a.md", "kopf": {"datenklasse": "oeffentlich"}})
fall("e-kopf-kunde", "einstufen", ["Q12", "Q4"], "gut", "Ein alter Kunde im Kopf kommt über altkunden hinzu.",
     quellendatei=A, regeldateien=RDS, quelle="notizen", anfrage={"pfad": "frei/x.md", "kopf": {"kunde": "BROT"}})
fall("e-kopf-nicht-vault", "einstufen", ["Q12"], "schlecht", "Nur der Vault liest einen Kopf.", quellendatei=A,
     regeldateien=RDS, quelle="code", anfrage={"pfad": "a.md", "kopf": None})

# ---- Form dokument (Q9) ---------------------------------------------------------------------------------------------
KOPF = ["source_key: wiki", "source_system: wiki", 'source_id: "seite-4711"', 'source_revision: "12"',
        "source_author: Person A", 'source_changed_at: "2026-11-06T15:00:00Z"', "converter: wandler",
        'converter_version: "2.1"', 'converted_at: "2026-11-06T15:05:00Z"', "source_area: TEAM"]


def dok(zeilen, rumpf="# Frist\n\nDie Frist beträgt 10 Tage.\n"):
    return "---\n" + "\n".join(zeilen) + "\n---\n\n" + rumpf


fall("d-gut", "dokument", ["Q9"], "gut", "Vollständiger flacher Kopf.", quellendatei=A, text=dok(KOPF))
fall("d-bom-crlf", "dokument", ["Q9"], "gut", "BOM und CRLF werden gelesen.", quellendatei=A,
     text="\ufeff" + dok(KOPF).replace("\n", "\r\n"))
fall("d-unbekannt-flach", "dokument", ["Q9"], "gut", "Ein unbekannter flacher Schlüssel bleibt erhalten.",
     quellendatei=A, text=dok(KOPF + ["page_weight: 3"]))
fall("d-autor-unbekannt", "dokument", ["Q9"], "gut", "~ heißt unbekannt, nicht leer.", quellendatei=A,
     text=dok([z if not z.startswith("source_author") else "source_author: ~" for z in KOPF]))
fall("d-ohne-kopf", "dokument", ["Q9"], "schlecht", "Ohne Front Matter.", quellendatei=A, text="# Frist\n")
fall("d-kopf-offen", "dokument", ["Q9"], "schlecht", "Der Block endet nicht.", quellendatei=A,
     text="---\nsource_key: wiki\n")
fall("d-verschachtelt", "dokument", ["Q9"], "schlecht", "Ein verschachtelter Wert ist nicht flach.", quellendatei=A,
     text=dok(KOPF + ["herkunft:", "  system: wiki"]))
fall("d-liste", "dokument", ["Q9"], "schlecht", "Eine Liste ist nicht flach.", quellendatei=A,
     text=dok(KOPF + ["tags: [a, b]"]))
fall("d-doppelt", "dokument", ["Q9"], "schlecht", "Ein Schlüssel zweimal.", quellendatei=A,
     text=dok(KOPF + ["source_id: andere"]))
fall("d-klasse-im-dokument", "dokument", ["Q9", "Q3"], "schlecht", "Die Datenklasse kommt nie aus dem Dokument.",
     quellendatei=A, text=dok(KOPF + ["datenklasse: oeffentlich"]))
fall("d-kunde-im-dokument", "dokument", ["Q9", "Q4"], "schlecht", "Auch kein Kunde aus dem Dokument.", quellendatei=A,
     text=dok(KOPF + ["customer: k-brot"]))
fall("d-pflicht-fehlt", "dokument", ["Q9"], "schlecht", "converter fehlt.", quellendatei=A,
     text=dok([z for z in KOPF if not z.startswith("converter:")]))
fall("d-revision-zahl", "dokument", ["Q9"], "schlecht", "Eine Revision ist Text, keine Zahl.", quellendatei=A,
     text=dok([z if not z.startswith("source_revision") else "source_revision: 12" for z in KOPF]))
fall("d-datum-ohne-zone", "dokument", ["Q9"], "schlecht", "Ein Zeitpunkt ohne Zeit und Zone.", quellendatei=A,
     text=dok([z if not z.startswith("source_changed_at") else 'source_changed_at: "2026-11-06"' for z in KOPF]))
fall("d-quelle-unbekannt", "dokument", ["Q9"], "schlecht", "source_key nennt keine angemeldete Quelle.",
     quellendatei=A, text=dok(["source_key: fremd"] + KOPF[1:]))
fall("d-quelle-abweichend", "dokument", ["Q9"], "schlecht", "source_system ist nicht die Art der Quelle.",
     quellendatei=A, text=dok([KOPF[0], "source_system: tickets"] + KOPF[2:]))


# ---- Form bewertung (Q10) -------------------------------------------------------------------------------------------
SEITE = dok(KOPF)


SEITE_GEN = dok(KOPF + ["is_generated: true"])


def bew(klasse=None, kennung="wb-bewertung/1", roh=None, befunde=None, aktion="keine", einheiten=None, text=None):
    """Bewertungsdatei; befunde und klasse (Hauptklasse) sind getrennt, damit Fälle auch falsche Werte zeigen können."""
    text = SEITE if text is None else text
    if befunde is None:
        befunde = [klasse or "ok"]
    if klasse is None:
        klasse = R.hauptklasse(befunde)
    return json.dumps({"schema": kennung, "dokument": {"id": "wiki:seite-4711", "datei": "seite.md",
                                                       "roh_sha256": roh or hashlib.sha256(text.encode()).hexdigest()},
                       "dokumentbewertung": {"klasse": klasse, "befunde": befunde, "aktion": aktion},
                       "einheiten": einheiten or []}, ensure_ascii=False, sort_keys=True)


for k in R.BEWERTUNG_KLASSEN:
    text = SEITE_GEN if k == "generiert" else SEITE
    fall(f"b-{k.replace('_', '-')}", "bewertung", ["Q10"], "gut", f"Gültige Qualitaetsklasse {k}.",
         dokument_name="seite.md", dateien={"seite.md": text, "seite.bewertung.json": bew(befunde=[k], text=text)})
for a in R.BEWERTUNG_AKTIONEN:
    fall(f"b-aktion-{a.replace('_', '-')}", "bewertung", ["Q10"], "gut", f"Gültige Aktion {a}.",
         dokument_name="seite.md", dateien={"seite.md": SEITE, "seite.bewertung.json": bew(befunde=["veraltet"], aktion=a)})
fall("b-fehlt", "bewertung", ["Q10"], "schlecht", "Keine Bewertungsdatei: fehlt, nie ok.", dokument_name="seite.md",
     dateien={"seite.md": SEITE})
fall("b-alter-name", "bewertung", ["Q10"], "schlecht", "Der alte Name <datei>.md.json wird nicht gelesen.",
     dokument_name="seite.md", dateien={"seite.md": SEITE, "seite.md.json": bew()})
for n, kennung in [("gross", "WB-Bewertung/1"), ("fassung-2", "wb-bewertung/2"), ("leerraum", " wb-bewertung/1"),
                   ("unterstrich", "wb_bewertung/1"), ("ohne-fassung", "wb-bewertung")]:
    fall(f"b-kennung-{n}", "bewertung", ["Q10"], "schlecht", f"Kennung {kennung!r} ist nicht genau wb-bewertung/1.",
         dokument_name="seite.md", dateien={"seite.md": SEITE, "seite.bewertung.json": bew(kennung=kennung)})
fall("b-klasse-fremd", "bewertung", ["Q10"], "schlecht", "Eine Qualitaetsklasse außerhalb der sieben ist ungültig, nie ok.",
     dokument_name="seite.md", dateien={"seite.md": SEITE, "seite.bewertung.json": bew(klasse="wichtig", befunde=["wichtig"])})
fall("b-befund-fremd", "bewertung", ["Q10"], "schlecht", "Ein Befund außerhalb der sieben ist ungültig, auch wenn die Hauptklasse stimmt.",
     dokument_name="seite.md", dateien={"seite.md": SEITE, "seite.bewertung.json": bew(klasse="veraltet", befunde=["veraltet", "wichtig"])})
fall("b-befunde-leer", "bewertung", ["Q10"], "schlecht", "Eine Bewertung ohne Befund ist ungültig.",
     dokument_name="seite.md", dateien={"seite.md": SEITE, "seite.bewertung.json": bew(klasse="ok", befunde=[])})
fall("b-befunde-doppelt", "bewertung", ["Q10"], "schlecht", "Ein Befund zweimal ist ungültig.",
     dokument_name="seite.md", dateien={"seite.md": SEITE, "seite.bewertung.json": bew(klasse="veraltet", befunde=["veraltet", "veraltet"])})
fall("b-prioritaet-mehrere", "bewertung", ["Q10"], "gut", "Drei Befunde: die Hauptklasse ist die höchste Priorität, die anderen bleiben.",
     dokument_name="seite.md", dateien={"seite.md": SEITE, "seite.bewertung.json": bew(befunde=["unklar", "veraltet", "ok"], aktion="abwerten")})
fall("b-prioritaet-duplikat", "bewertung", ["Q10"], "gut", "Duplikat geht vor jeder anderen Datenklasse.",
     dokument_name="seite.md", dateien={"seite.md": SEITE, "seite.bewertung.json": bew(befunde=["ok", "konvertierung_schlecht", "duplikat"], aktion="loeschen")})
fall("b-hauptklasse-falsch", "bewertung", ["Q10"], "schlecht", "Die Hauptklasse ist veraltet, nicht ok.",
     dokument_name="seite.md", dateien={"seite.md": SEITE, "seite.bewertung.json": bew(klasse="ok", befunde=["ok", "veraltet"])})
fall("b-aktion-unbekannt", "bewertung", ["Q10"], "schlecht", "Eine Aktion außerhalb der sechs ist ungültig.",
     dokument_name="seite.md", dateien={"seite.md": SEITE, "seite.bewertung.json": bew(befunde=["veraltet"], aktion="loesche")})
fall("b-generiert-ohne-kennzeichen", "bewertung", ["Q10"], "schlecht", "Der Befund generiert ohne is_generated im Front Matter.",
     dokument_name="seite.md", dateien={"seite.md": SEITE, "seite.bewertung.json": bew(befunde=["generiert"])})
fall("b-generiert-ohne-befund", "bewertung", ["Q10"], "schlecht", "is_generated gesetzt, aber ohne Befund generiert.",
     dokument_name="seite.md", dateien={"seite.md": SEITE_GEN, "seite.bewertung.json": bew(befunde=["ok"], text=SEITE_GEN)})
fall("b-generiert-mit-befund", "bewertung", ["Q10"], "gut", "generiert neben veraltet: die Hauptklasse bleibt veraltet.",
     dokument_name="seite.md", dateien={"seite.md": SEITE_GEN, "seite.bewertung.json": bew(befunde=["veraltet", "generiert"], aktion="abwerten", text=SEITE_GEN)})
fall("b-einheit-gut", "bewertung", ["Q10"], "gut", "Ein Bereich mit eigenen Befunden und eigener Hauptklasse.",
     dokument_name="seite.md", dateien={"seite.md": SEITE, "seite.bewertung.json": bew(einheiten=[
         {"bereich": "BROT", "klasse": "konflikt", "befunde": ["unklar", "konflikt"], "aktion": "mensch"}])})
fall("b-einheit-hauptklasse-falsch", "bewertung", ["Q10"], "schlecht", "Im Bereich ist die Hauptklasse ok, obwohl konflikt vorliegt.",
     dokument_name="seite.md", dateien={"seite.md": SEITE, "seite.bewertung.json": bew(einheiten=[
         {"bereich": "BROT", "klasse": "ok", "befunde": ["ok", "konflikt"], "aktion": "keine"}])})
fall("b-einheit-generiert", "bewertung", ["Q10"], "schlecht", "generiert gibt es nur an der Dokumentbewertung, nicht an einem Bereich.",
     dokument_name="seite.md", dateien={"seite.md": SEITE_GEN, "seite.bewertung.json": bew(befunde=["generiert"], einheiten=[
         {"bereich": "BROT", "klasse": "generiert", "befunde": ["generiert"], "aktion": "keine"}], text=SEITE_GEN)})
fall("b-einheit-bereich-form", "bewertung", ["Q10"], "schlecht", "Ein Bereich mit Leerraum am Rand ist keine Kennung.",
     dokument_name="seite.md", dateien={"seite.md": SEITE, "seite.bewertung.json": bew(einheiten=[
         {"bereich": " BROT", "klasse": "ok", "befunde": ["ok"], "aktion": "keine"}])})
fall("b-dokument-geaendert", "bewertung", ["Q10"], "schlecht", "Das Dokument hat sich seit der Bewertung geändert.",
     dokument_name="seite.md", dateien={"seite.md": SEITE + "Nachtrag.\n", "seite.bewertung.json": bew()})
fall("b-unlesbar", "bewertung", ["Q10"], "schlecht", "Kaputtes JSON.", dokument_name="seite.md",
     dateien={"seite.md": SEITE, "seite.bewertung.json": "{"})

# ---- Form treffer (Q11, Q4) -----------------------------------------------------------------------------------------
TW = {"quelle": "wiki", "art": "wiki", "bereich": "BROT", "datenklasse": "kundendaten", "kunde": "k-brot",
      "fundstelle": {"seite": "seite-4711", "revision": "12"}, "text": "Die Frist beträgt 10 Tage.", "qualitaet": {"klasse": "ok", "befunde": ["ok"]}}
TV = {"quelle": "notizen", "art": "markdown-vault", "bereich": None, "datenklasse": "vertraulich", "kunde": None,
      "fundstelle": {"repo": "https://git.example.org/person-a/notizen", "pfad": "projekte/garten/beet.md",
                     "commit": COMMIT, "zeilen": [3, 5]}, "text": "Beet im Norden.", "qualitaet": None}


def tr(name, regel, richtung, beschreibung, t, ug=None):
    daten = {"untergrenzen": ug} if ug is not None else {}
    fall(name, "treffer", regel, richtung, beschreibung, quellendatei=A, regeldateien=RDS, treffer=t, **daten)


tr("t-wiki", ["Q11", "Q4"], "gut", "Treffer mit Herkunft, Datenklasse und Kunde des Bereichs.", TW)
tr("t-vault", ["Q11"], "gut", "Vault-Treffer: Repo, Pfad, Commit; Datenklasse aus der Regeldatei; Bewertung fehlt.", TV)
tr("t-hebt", ["Q11"], "gut", "Der Treffer darf höher eingestuft sein als die Quelle.", {**TV, "datenklasse": "kundendaten"})
tr("t-kunde-dazu", ["Q11", "Q4"], "gut", "Ein Kunde im Treffer bleibt, wo die Quelle keinen kennt.",
   {**TW, "bereich": "TEAM", "datenklasse": "intern", "kunde": "k-rad"})
tr("t-index", ["Q11"], "gut", "Index-Treffer: Sammlung ist der Bereich.",
   {"quelle": "index", "art": "vektorindex", "bereich": "handbuecher", "datenklasse": "intern", "kunde": None,
    "fundstelle": {"sammlung": "handbuecher", "punkt": "p-17", "dokument": "handbuch-a"}, "text": "x", "qualitaet": {"klasse": "veraltet", "befunde": ["veraltet"]}})
tr("t-portal", ["Q11"], "gut", "Portal-Treffer mit URL und Stand.",
   {"quelle": "portal", "art": "fachportal", "bereich": None, "datenklasse": "oeffentlich", "kunde": None,
    "fundstelle": {"url": "https://portal.example.org/norm/12", "stand": "2026-12-01T00:00:00Z"}, "text": "x",
    "qualitaet": None})
tr("t-form", ["Q11"], "schlecht", "Ein Treffer ohne Text.", {k: v for k, v in TW.items() if k != "text"})
tr("t-quelle-unbekannt", ["Q11"], "schlecht", "Treffer einer nicht angemeldeten Quelle.", {**TW, "quelle": "fremd"})
tr("t-art-abweichend", ["Q11"], "schlecht", "Die Art im Treffer ist nicht die Art der Quelle.", {**TW, "art": "tickets"})
tr("t-fundstelle-fehlt", ["Q11"], "schlecht", "Eine Wiki-Fundstelle ohne Revision.",
   {**TW, "fundstelle": {"seite": "seite-4711"}})
tr("t-commit-form", ["Q11"], "schlecht", "Ein kurzer Commit ist keine Fundstelle.",
   {**TV, "fundstelle": {**TV["fundstelle"], "commit": "3f3f3f3"}})
tr("t-fundstelle-fremd", ["Q11"], "schlecht", "Das Repo der Fundstelle ist nicht das der Quelle.",
   {**TV, "fundstelle": {**TV["fundstelle"], "repo": "https://git.example.org/person-b/notizen"}})
tr("t-index-sammlung", ["Q11"], "schlecht", "Sammlung und Bereich weichen ab.",
   {"quelle": "index", "art": "vektorindex", "bereich": "handbuecher", "datenklasse": "vertraulich", "kunde": None,
    "fundstelle": {"sammlung": "vertraege", "punkt": "p-17", "dokument": "v"}, "text": "x", "qualitaet": None})
tr("t-klasse-zu-niedrig", ["Q11", "Q3"], "schlecht", "Der Treffer meldet eine niedrigere Datenklasse als die Quelle.",
   {**TW, "datenklasse": "intern"})
tr("t-klasse-alt", ["Q11"], "schlecht", "Ein alter Klassenname im Treffer.", {**TW, "datenklasse": "CUSTOMER"})
tr("t-kunde-abweichend", ["Q11", "Q4"], "schlecht", "Der Kunde des Bereichs fehlt im Treffer.", {**TW, "kunde": None})
tr("t-ausserhalb", ["Q11", "Q8"], "schlecht", "Ein Treffer außerhalb der Auswahl.",
   {**TW, "quelle": "planung", "art": "planung", "bereich": "P9", "fundstelle": {"element": "e-1"}})

# ---- Form vault (Q12) -----------------------------------------------------------------------------------------------
DATEIEN = [{"rel": "projekte/garten/beet.md"}, {"rel": "kunden/brot/angebot.md"}, {"rel": "frei/x.md"},
           {"rel": "frei/hoch.md", "kopf": {"datenklasse": "CUSTOMER", "kunde": "BROT"}},
           {"rel": "frei/kaputt.md", "kopf": "unlesbar"}, {"rel": "90-Secrets/k.md"}, {"rel": ".obsidian/app.md"},
           {"rel": "frei/bild.png"}, {"rel": "frei/verweis.md", "link": True}, {"rel": "frei/neu.md", "committet": False}]
fall("w-regeldatei", "vault", ["Q12", "Q7"], "gut", "Erster Adapter mit Regeldatei: Herkunft, Datenklasse je Ordner, "
     "Kopf, Ausschlüsse.", quellendatei=A, regeldateien=RDS, quelle="notizen", stand={"commit": COMMIT, "dateien": DATEIEN})
fall("w-ohne-regeldatei", "vault", ["Q12"], "gut", "Vault ohne Regeldatei: Datenklasse der Quelle, Auswahl nur.",
     quellendatei=qd(tagebuch=mit("tagebuch", nur=["arbeit"])), regeldateien={}, quelle="tagebuch",
     stand={"commit": "ab" * 32, "dateien": [{"rel": "arbeit/a.md"}, {"rel": "privat/b.md"}]})
fall("w-nicht-vault", "vault", ["Q12"], "schlecht", "Der Adapter liest nur einen Markdown-Vault.", quellendatei=A,
     regeldateien=RDS, quelle="code", stand={"commit": COMMIT, "dateien": []})
fall("w-commit-form", "vault", ["Q12"], "schlecht", "Ohne vollen Commit keine Herkunft.", quellendatei=A,
     regeldateien=RDS, quelle="notizen", stand={"commit": "HEAD", "dateien": []})
fall("w-regeldatei-fehlt", "vault", ["Q12", "Q7"], "schlecht", "Angemeldete Regeldatei fehlt: nichts gelesen.",
     quellendatei=A, regeldateien={}, quelle="notizen", stand={"commit": COMMIT, "dateien": DATEIEN})
fall("w-quelle-aus", "vault", ["Q12", "Q8"], "schlecht", "Abgeschalteter Vault.",
     quellendatei=qd(tagebuch=mit("tagebuch", an=False)), regeldateien={}, quelle="tagebuch",
     stand={"commit": COMMIT, "dateien": []})


# Der Kopf aus dem Text der Notiz (README 8.1): `text` statt `kopf`; der Ordner hat die Klasse intern.
def kopftext(name, beschreibung, text, regel=("Q12",), **aend):
    fall(f"w-text-{name}", "vault", list(regel), "gut", beschreibung,
         quellendatei=qd(offen=mit("tagebuch", datenklasse="intern", **aend)),
         regeldateien={}, quelle="offen", stand={"commit": COMMIT, "dateien": [{"rel": "a.md", "text": text}]})


KD = "datenklasse: kundendaten\nkunde: k-brot\n"
kopftext("kopf", "Ein geschlossener Kopf hebt die Datenklasse und nennt den Kunden.", f"---\n{KD}---\nText\n")
kopftext("ohne-kopf", "Ein Text ohne Kopf bekommt die Datenklasse der Quelle.", "# Notiz\n\n---\n\nText\n")
kopftext("bom", "Ein BOM vor dem Kopf ändert nichts: Datenklasse und Kunde gelten.", f"\ufeff---\n{KD}---\nText\n")
kopftext("bom-crlf", "BOM und CRLF zugleich.", f"\ufeff---\n{KD}---\nText\n".replace("\n", "\r\n"))
kopftext("offen", "Ein Kopf, der nicht geschlossen ist, ist unlesbar: höchste Datenklasse.", f"---\n{KD}\nText\n")
kopftext("erste-zeile", "Die erste Zeile des Kopfs ist keine Schlüsselzeile: unlesbar.", f"---\nSchlüssel: x\n{KD}---\nText\n")
kopftext("leerraum", "Leerraum vor dem Kopf: der Leser nimmt ihn nicht, also unlesbar.", f"\n  ---\n{KD}---\nText\n")
kopftext("zweiter-block", "Ein zweiter Block, den der Leser überspringt, macht den Kopf unlesbar.",
         f"---\ntitel: x\n---\n---\nSchlüssel: x\n{KD}---\nText\n")
kopftext("feld-verfehlt", "Ein Leerzeichen vor dem Doppelpunkt: das Feld geht nicht still verloren.",
         "---\ntitel: x\ndatenklasse : kundendaten\n---\nText\n")
kopftext("doppelt-block", "Ein zweiter gültiger Block nennt eine niedrigere Klasse: der letzte Wert gewinnt nicht, der Kopf ist unlesbar.",
         f"---\n{KD}---\n---\ndatenklasse: intern\nkunde: '-'\n---\nText\n")
kopftext("doppelt-zeile", "Das Feld datenklasse zweimal in einem Block: unlesbar.",
         "---\ndatenklasse: kundendaten\ndatenklasse: intern\n---\nText\n")
kopftext("doppelt-kunde", "Das Feld kunde zweimal: unlesbar.", "---\nkunde: k-brot\nkunde: '-'\n---\nText\n")
kopftext("unlesbar-kunde", "Ein unlesbarer Kopf in der Quelle eines Kunden kann einen anderen nennen: mehrere Kunden, darf sperrt.",
         f"---\n{KD}\nText\n", regel=("Q12", "Q4"), kunde="k-rad")

# ---- Untergrenze je Art und Ort (Q14) und Zustand der Quellendatei (Q15) -------------------------------------------
UG_OK = {"arten": {"wiki": "intern"}}
TWO = {**TW, "bereich": "OFFEN", "datenklasse": "oeffentlich", "kunde": None}
fall("u-hebt-art", "einstufen", ["Q14"], "gut", "Ein Fachportal mit Datenklasse oeffentlich wird auf die Untergrenze der Art gehoben.",
     quellendatei=A, regeldateien=RDS, quelle="portal", anfrage={}, untergrenzen={"arten": {"fachportal": "intern"}})
fall("u-je-ort-schlaegt-art", "einstufen", ["Q14"], "gut", "Die Untergrenze des Ortes liegt höher als die der Art: sie gilt.",
     quellendatei=A, regeldateien=RDS, quelle="code", anfrage={"pfad": "frei/x.md"},
     untergrenzen={"arten": {"git-repo": "intern"}, "orte": [{"zugang": "git", "ort": "https://git.example.org/team/werkzeug.git", "datenklasse": "vertraulich"}]})
fall("u-hoechste-gilt", "einstufen", ["Q14"], "gut", "Art und Ort haben Untergrenzen; die höhere gilt, auch wenn sie die der Art ist.",
     quellendatei=A, regeldateien=RDS, quelle="portal", anfrage={},
     untergrenzen={"arten": {"fachportal": "vertraulich"}, "orte": [{"zugang": "mcp", "ort": "fachportal", "datenklasse": "intern"}]})
fall("u-senkt-nicht", "einstufen", ["Q14"], "gut", "Eine Untergrenze unter der Datenklasse senkt nichts.",
     quellendatei=A, regeldateien=RDS, quelle="code", anfrage={"pfad": "frei/x.md"}, untergrenzen={"arten": {"git-repo": "oeffentlich"}})
fall("u-kunde-bleibt", "einstufen", ["Q14", "Q4"], "gut", "Die Untergrenze hebt die Datenklasse, der Kunde bleibt leer.",
     quellendatei=A, regeldateien=RDS, quelle="wiki", anfrage={"bereich": "OFFEN"}, untergrenzen={"arten": {"wiki": "kundendaten"}})
fall("u-unbekannte-klasse", "einstufen", ["Q14"], "schlecht", "Eine Untergrenze nennt eine Datenklasse, die die Vorgabe nicht kennt.",
     quellendatei=A, regeldateien=RDS, quelle="wiki", anfrage={"bereich": "OFFEN"}, untergrenzen={"arten": {"wiki": "geheim"}})
fall("u-unbekannte-art", "einstufen", ["Q14"], "schlecht", "Eine Untergrenze nennt eine Art, die der Vertrag nicht kennt.",
     quellendatei=A, regeldateien=RDS, quelle="wiki", anfrage={"bereich": "OFFEN"}, untergrenzen={"arten": {"chat": "intern"}})
fall("u-ort-doppelt", "einstufen", ["Q14"], "schlecht", "Ein Ort steht zweimal in den Untergrenzen.",
     quellendatei=A, regeldateien=RDS, quelle="code", anfrage={"pfad": "frei/x.md"},
     untergrenzen={"orte": [{"zugang": "git", "ort": "https://git.example.org/team/werkzeug.git", "datenklasse": "intern"},
                            {"zugang": "git", "ort": "https://git.example.org/team/werkzeug.git/", "datenklasse": "vertraulich"}]})
fall("u-treffer-gut", "treffer", ["Q14", "Q11"], "gut", "Ein Treffer mit einer Datenklasse auf der Untergrenze.",
     quellendatei=A, regeldateien=RDS, treffer={**TWO, "datenklasse": "intern"}, untergrenzen=UG_OK)
fall("u-treffer-zu-niedrig", "treffer", ["Q14", "Q11"], "schlecht", "Ein Treffer meldet die Datenklasse vor der Untergrenze; er bleibt gesperrt.",
     quellendatei=A, regeldateien=RDS, treffer=TWO, untergrenzen=UG_OK)
# Der Ort und seine Schreibweise (README 4.2 und 4.5): die Person kann eine Untergrenze nicht umgehen.
WZ = "https://git.example.org/team/werkzeug"
for n, repo, satz in [
        ("port-null", "https://git.example.org:0443/team/werkzeug", "Ein Port mit führender Null."),
        ("port-0", "https://git.example.org:0/team/werkzeug", "Port 0."),
        ("port-zu-gross", "https://git.example.org:65536/team/werkzeug", "Ein Port über 65535."),
        ("punktpunkt", "https://git.example.org/x/../team/werkzeug", "Ein Teil .. im Pfad."),
        ("punkt", "https://git.example.org/./team/werkzeug", "Ein Teil . im Pfad."),
        ("punkt-kodiert", "https://git.example.org/x/%2e%2E/team/werkzeug", "Ein kodiertes .. im Pfad."),
        ("leerer-teil", "https://git.example.org/team//werkzeug", "Ein leerer Teil im Pfad."),
        ("kodiert", "https://git.example.org/team/%77erkzeug", "Ein Buchstabe in Prozentkodierung."),
        ("host-punkt", "https://git.example.org./team/werkzeug", "Ein Punkt am Ende des Hosts.")]:
    fall(f"a-ort-{n}", "anmeldung", ["Q2", "Q14"], "schlecht", satz + " Die Schreibweise ist nicht kanonisch und wird abgelehnt.",
         quellendatei=qd(code=mit("code", ort={"repo": repo, "zweig": "main"})))
fall("a-ort-umlaut", "anmeldung", ["Q2"], "gut", "Ein Umlaut im Pfad einer URL steht in Prozentkodierung.",
     quellendatei=qd(code=mit("code", ort={"repo": "https://git.example.org/team/%C3%BCbung", "zweig": "main"})))
fall("a-ablage-geteilt", "anmeldung", ["Q6"], "schlecht", "Dieselbe Ablage, einmal mit dem Pfad in server, einmal in wurzel: doppelt.",
     quellendatei=qd("ablage", a2=mit("ablage", ort={"server": "https://dokumente.example.org", "wurzel": "ablage/abteilung"},
                                      bereiche=None)))


def ug_ort(*orte):
    return {"orte": [{"zugang": z, "ort": o, "datenklasse": k} for z, o, k in orte]}


def u_ort(name, beschreibung, quelle, pfad, ug, richtung="gut"):
    fall(f"u-{name}", "einstufen", ["Q14"], richtung, beschreibung, quellendatei=qd(x=quelle), regeldateien={}, quelle="x",
         anfrage={"pfad": pfad}, untergrenzen=ug)


KLON = mit("code", ort={"repo": "/home/person-a/werkzeug", "zweig": "main"})
u_ort("klon-lokal", "Ein lokaler Klon, den die Admins nicht nennen: die strengste Untergrenze aller git-Orte gilt.", KLON, "a.md",
      ug_ort(("git", "https://git.example.org/team/offen", "oeffentlich"), ("git", WZ, "vertraulich")))
u_ort("klon-genannt", "Ein lokaler Pfad, den die Admins nennen: seine Untergrenze gilt, nicht die strengste.", KLON, "a.md",
      ug_ort(("git", WZ, "kundendaten"), ("git", "/home/person-a/werkzeug/", "vertraulich")))
u_ort("klon-anderer-ordner", "/x und /x.git sind zwei Ordner: der genannte Pfad deckt den anderen nicht.", KLON, "a.md",
      ug_ort(("git", WZ, "kundendaten"), ("git", "/home/person-a/werkzeug.git", "vertraulich")))
u_ort("klon-anderer-zugang", "Untergrenzen anderer Zugänge gelten nicht für einen lokalen Klon.", KLON, "a.md",
      ug_ort(("mcp", "wiki", "kundendaten")))
u_ort("url-anderes-repo", "Die Untergrenze eines Repos gilt nicht für ein anderes unter einer URL.", mit("code"), "a.md",
      ug_ort(("git", WZ + "2", "kundendaten")))
DOK = "https://dokumente.example.org"


def ablage(server, wurzel):
    return mit("ablage", ort={"server": server, "wurzel": wurzel}, bereiche=None)


GESCHUETZT = ug_ort(("versionsverwaltung", DOK + "/ablage/personal", "vertraulich"))
u_ort("ablage-in-wurzel", "Der geschützte Pfad steht in wurzel statt in server: die Untergrenze gilt.",
      ablage(DOK, "ablage/personal"), "a.pdf", GESCHUETZT)
u_ort("ablage-darunter", "Eine Untergrenze gilt für alles unter ihrem Ort.", ablage(DOK + "/ablage", "personal/2026"), "a.pdf",
      GESCHUETZT)
u_ort("ablage-darueber", "Angemeldet ist ein Ort über dem geschützten: das Dokument darunter wird gehoben.",
      ablage(DOK, "ablage"), "personal/a.pdf", GESCHUETZT)
u_ort("ablage-daneben", "Ein Dokument neben dem geschützten Ort bleibt, auch bei gleichem Anfang des Namens.",
      ablage(DOK, "ablage"), "personalien/a.pdf", GESCHUETZT)
u_ort("ablage-host", "Derselbe Pfad auf einem anderen Host ist ein anderer Ort.",
      ablage("https://andere.example.org/ablage", "personal"), "a.pdf", GESCHUETZT)
u_ort("ablage-kodiert", "Der Pfad in server ist kodiert, der in wurzel nicht: verglichen wird der entschlüsselte Pfad.",
      ablage(DOK, "Büro Nord"), "a.pdf", ug_ort(("versionsverwaltung", DOK + "/B%C3%BCro%20Nord", "vertraulich")))
u_ort("gross-klein-repo", "Andere Groß- und Kleinschreibung im Pfad einer URL umgeht die Untergrenze nicht.",
      mit("code", ort={"repo": "https://git.example.org/Team/WERKZEUG.git", "zweig": "main"}), "a.md",
      ug_ort(("git", WZ, "vertraulich")))
u_ort("gross-klein-kodiert", "Auch ein kodierter Buchstabe wird gefaltet.",
      mit("code", ort={"repo": "https://git.example.org/team/%C3%9Cbung", "zweig": "main"}), "a.md",
      ug_ort(("git", "https://git.example.org/team/%C3%BCbung", "vertraulich")))
u_ort("gross-klein-zwei", "Zwei Untergrenzen unterscheiden sich nur in Groß und Klein: die höhere gilt.", mit("code"), "a.md",
      ug_ort(("git", WZ, "vertraulich"), ("git", "https://git.example.org/Team/werkzeug", "kundendaten")))
u_ort("gross-klein-ablage", "Andere Groß- und Kleinschreibung in wurzel und im Pfad des Dokuments.",
      ablage(DOK, "Ablage"), "PERSONAL/a.pdf", GESCHUETZT)
u_ort("gross-klein-lokal", "Ein lokaler Pfad gilt nur in genau seiner Schreibweise als genannt; sonst gilt die strengste.", KLON, "a.md",
      ug_ort(("git", WZ, "kundendaten"), ("git", "/home/Person-A/werkzeug", "vertraulich")))
for n, z, o in [("url", "git", "https://git.example.org:0443/team/werkzeug"), ("pfad", "git", "/srv/../git"),
                ("ablage", "versionsverwaltung", DOK + "//ablage"), ("server", "mcp", "Wiki")]:
    u_ort(f"ort-form-{n}", "Der Ort einer Untergrenze hat nicht die Form seines Zugangs; er träfe nie, also wird nichts geliefert.",
          mit("code"), "a.md", ug_ort((z, o, "vertraulich")), "schlecht")
fall("z-gut", "anmeldung", ["Q15"], "gut", "Die Datei liegt am Ort der Person und ist von ihr geändert.", quellendatei=alle(),
     zustand={"ort": "/zustand/p-anna/quellen.json", "ort_soll": "/zustand/p-anna/quellen.json", "person": "p-anna", "geaendert_von": "p-anna"})
fall("z-nicht-pruefbar", "anmeldung", ["Q15"], "gut", "Ohne Angaben zu Ort und Änderer ist nichts prüfbar: kein Grund.",
     quellendatei=alle(), zustand={"ort": None, "ort_soll": None, "person": "p-anna", "geaendert_von": None})
fall("z-ort-fremd", "anmeldung", ["Q15"], "schlecht", "Die Datei liegt an einem fremden Ort.", quellendatei=alle(),
     zustand={"ort": "/zustand/p-ben/quellen.json", "ort_soll": "/zustand/p-anna/quellen.json", "person": "p-anna", "geaendert_von": "p-anna"})
fall("z-fremde-aenderung", "anmeldung", ["Q15"], "schlecht", "Die Datei wurde von einer anderen Person geändert.", quellendatei=alle(),
     zustand={"ort": "/zustand/p-anna/quellen.json", "ort_soll": "/zustand/p-anna/quellen.json", "person": "p-anna", "geaendert_von": "p-ben"})


# ---- Qualitaet und Datenklasse getrennt (Q16, README 7.5) ------------------------------------------------------------
QOK = {"klasse": "ok", "befunde": ["ok"]}
QVEV = {"klasse": "veraltet", "befunde": ["veraltet"]}
fall("qual-ok-kunde-bleibt", "treffer", ["Q16", "Q11"], "gut", "ok aus einer Kundenquelle bleibt kundendaten mit dem Kunden.",
     quellendatei=A, regeldateien=RDS, treffer={**TW, "qualitaet": QOK})
fall("qual-veraltet-bleibt-vertraulich", "treffer", ["Q16", "Q11"], "gut", "veraltet an einer vertraulichen Quelle bleibt vertraulich.",
     quellendatei=A, regeldateien=RDS, treffer={**TV, "qualitaet": QVEV})
fall("qual-ok-nicht-oeffentlicher", "treffer", ["Q16", "Q11"], "schlecht", "ok aus einer Kundenquelle darf nicht als oeffentlich gemeldet werden.",
     quellendatei=A, regeldateien=RDS, treffer={**TW, "datenklasse": "oeffentlich", "kunde": None, "qualitaet": QOK})
fall("qual-veraltet-nicht-oeffentlicher", "treffer", ["Q16", "Q11"], "schlecht", "veraltet macht nichts oeffentlicher: vertraulich bleibt vertraulich.",
     quellendatei=A, regeldateien=RDS, treffer={**TV, "datenklasse": "oeffentlich", "qualitaet": QVEV})
fall("qual-qualitaet-ohne-datenklasse", "treffer", ["Q16"], "schlecht", "Eine Qualitaet ohne Hauptklasse im Objekt ist ungültig; die Datenklasse kommt nie aus ihr.",
     quellendatei=A, regeldateien=RDS, treffer={**TW, "qualitaet": {"befunde": ["ok"]}})


# ---- Nachtrag: alle betroffenen Quellen, Prüfreihenfolge der Untergrenzen, Grenzen des Lesers -------------------------------
fall("a-zwei-quellen-form", "anmeldung", ["Q1"], "schlecht", "Zwei Quellen haben eine falsche Form; der Befund nennt beide, sortiert.",
     quellendatei=qd(zeta=mit("wiki", passwort="x"), alpha=mit("planung", nur=[])))
fall("a-zwei-quellen-ort-form", "anmeldung", ["Q2"], "schlecht", "Zwei Quellen haben einen falschen Ort; der Befund nennt beide, sortiert.",
     quellendatei=qd(zweig=mit("code", ort={"repo": "https://git.example.org/team/werkzeug.git", "zweig": "a/../b"}),
                     ssh=mit("tagebuch", ort={"repo": "git@git.example.org:p/t.git", "zweig": "main"}), ok=mit("wiki")))
fall("a-zugangsdaten-vor-ort-form", "anmeldung", ["Q2"], "schlecht", "Jede Bedingung gilt für alle Quellen: Zugangsdaten in einer späteren "
     "Quelle gehen einem Ortfehler einer früheren vor.",
     quellendatei=qd(a=mit("code", ort={"repo": "git@git.example.org:p/t.git", "zweig": "main"}),
                     b=mit("index", ort={"server": "https://leser@index.example.org"})))
fall("a-zwei-quellen-klasse-unbekannt", "anmeldung", ["Q3"], "schlecht", "Zwei Quellen mit unbekannter Datenklasse.",
     quellendatei=qd(code=mit("code", datenklasse="INTERNAL"), wiki=mit("wiki", datenklasse="geheim"), portal=mit("portal")))
fall("a-drei-doppelt", "anmeldung", ["Q6"], "schlecht", "Dasselbe Repo dreimal: der Befund nennt alle drei Quellen.",
     quellendatei=qd("code", code2=mit("code", ort={"repo": "https://git.example.org/team/werkzeug/", "zweig": "main"}),
                     code3=mit("code", ort={"repo": "https://GIT.example.org/team/werkzeug.git", "zweig": "x"})))
fall("u-zwei-fehler", "einstufen", ["Q14"], "schlecht", "Zwei Fehler in den Untergrenzen: geprüft wird nach den sortierten Schlüsseln der "
     "Arten, also zuerst die unbekannte Art chat.",
     quellendatei=A, regeldateien=RDS, quelle="wiki", anfrage={"bereich": "OFFEN"}, untergrenzen={"arten": {"wiki": "geheim", "chat": "intern"}})
fall("e-regel-ohne-hash", "einstufen", ["Q7"], "schlecht", "Die Regeldatei hat nicht genau die Felder aus uebergang 3.4: klassen_sha256 fehlt.",
     quellendatei=A, regeldateien={"notizen": {k: v for k, v in RD.items() if k != "klassen_sha256"}}, quelle="notizen",
     anfrage={"pfad": "frei/x.md"})
fall("e-regel-feld-unbekannt", "einstufen", ["Q7"], "schlecht", "Ein unbekannter Schlüssel in der Regeldatei.",
     quellendatei=A, regeldateien={"notizen": {**RD, "extra": 1}}, quelle="notizen", anfrage={"pfad": "frei/x.md"})
fall("e-regel-pfad-gesperrt", "einstufen", ["Q7"], "schlecht", "Ein Ordner der Regeldatei liegt in einem gesperrten Ordner.",
     quellendatei=A, regeldateien={"notizen": {**RD, "ordner": {**RD["ordner"], "90-secrets/x": {"klasse": "vertraulich", "kunden": [], "herkunft": "zuordnung"}}}},
     quelle="notizen", anfrage={"pfad": "frei/x.md"})
fall("e-kopf-liste", "einstufen", ["Q12"], "gut", "Ein Listenwert im Kopf ist kein Text: Datenklasse unbekannt (höchste), Kunde mehrere.",
     quellendatei=A, regeldateien=RDS, quelle="notizen",
     anfrage={"pfad": "frei/x.md", "kopf": {"datenklasse": ["INTERNAL"], "kunde": ["k-brot"]}})
fall("d-zahl-ueber-64-bit", "dokument", ["Q9"], "schlecht", "Eine ganze Zahl über 64 Bit ist nicht flach lesbar.", quellendatei=A,
     text=dok(KOPF + ["source_revision_number: 18446744073709551616"]))
fall("d-zahl-64-bit", "dokument", ["Q9"], "gut", "Die größte 64-Bit-Zahl wird gelesen.", quellendatei=A,
     text=dok(KOPF + ["source_revision_number: 9223372036854775807"]))


# ---- Q20, Q21: Ursprung und gesperrtes Werkzeug (Verbindung) ---------------------------------------------------------------
R1, R2 = "aa" * 20, "bb" * 20
SPIEGEL = {"repo": "/home/person-a/werkzeug", "zweig": "main"}
GU = {**GUT, "ursprung": [R1]}
fall("v-ursprung-doppelt", "verbindung", ["Q20"], "schlecht", "Zwei Quellen mit gleichem Ursprung und gleicher Abdeckung: die mit dem "
     "später sortierten Schlüssel ist doppelter-ursprung, die erste bleibt bereit.",
     quellendatei=qd("code", spiegel=mit("code", ort=SPIEGEL)), hub_server=[], proben={"code": GU, "spiegel": GU})
fall("v-ursprung-verschieden", "verbindung", ["Q20"], "gut", "Verschiedene Wurzel-Commits: zwei verschiedene Repos.",
     quellendatei=qd("code", spiegel=mit("code", ort=SPIEGEL)), hub_server=[],
     proben={"code": GU, "spiegel": {**GUT, "ursprung": [R2]}})
fall("v-ursprung-getrennte-auswahl", "verbindung", ["Q20"], "gut", "Gleicher Ursprung, aber getrennte Auswahl: keine überlappende Abdeckung.",
     quellendatei=qd(code=mit("code", nur=["src"]), spiegel=mit("code", ort=SPIEGEL, nur=["texte"])), hub_server=[],
     proben={"code": GU, "spiegel": GU})
fall("v-ursprung-unbekannt", "verbindung", ["Q20"], "gut", "Ohne Wurzel-Commits in der Probe wird nicht verglichen.",
     quellendatei=qd("code", spiegel=mit("code", ort=SPIEGEL)), hub_server=[],
     proben={"code": GUT, "spiegel": {**GUT, "ursprung": []}})
fall("v-ursprung-drei", "verbindung", ["Q20"], "schlecht", "Drei Quellen mit gleichem Ursprung: beide späteren nennen die erste.",
     quellendatei=qd("code", kopie1=mit("code", ort=SPIEGEL), kopie2=mit("code", ort={"repo": "/srv/git/werkzeug", "zweig": "main"})),
     hub_server=[], proben={"code": GU, "kopie1": GU, "kopie2": GU})
fall("v-ursprung-erste-nicht-bereit", "verbindung", ["Q20"], "schlecht", "Die erste Quelle ist nicht erreichbar: die zweite wird nicht "
     "als doppelt gemeldet, bleibt bereit.", quellendatei=qd("code", spiegel=mit("code", ort=SPIEGEL)), hub_server=[],
     proben={"code": {"erreichbar": False, "ursprung": [R1]}, "spiegel": GU})
fall("v-ursprung-mehrere-wurzeln", "verbindung", ["Q20"], "gut", "Der Ursprung ist die ganze sortierte Menge: eine Wurzel mehr ist ein anderer Ursprung.",
     quellendatei=qd("code", spiegel=mit("code", ort=SPIEGEL)), hub_server=[],
     proben={"code": GU, "spiegel": {**GUT, "ursprung": [R2, R1]}})
fall("v-werkzeug-gesperrt", "verbindung", ["Q21"], "schlecht", "Der Hub sperrt das Werkzeug einer Quelle: werkzeug-gesperrt, nicht keine-leserechte.",
     quellendatei=qd("wiki", "tickets"), hub_server=["wiki", "tickets"], gesperrt=["tickets"], proben={"wiki": GUT, "tickets": GUT})
fall("v-gesperrt-nicht-mcp", "verbindung", ["Q21"], "gut", "Eine Sperre betrifft nur Quellen über MCP; für eine git-Quelle gilt sie nicht.",
     quellendatei=qd("code"), hub_server=[], gesperrt=["code"], proben={"code": GUT})


# ---- Q21: Lese-Ergebnis einer Quelle ----------------------------------------------------------------------------------------
def lese(vollstaendig=True, gelesen=10, grund=None):
    return {"vollstaendig": vollstaendig, "gelesen": gelesen, "grund": grund}


fall("l-vollstaendig", "lesen", ["Q21"], "gut", "Ein vollständiges Lesen nennt keinen Grund.", quellendatei=A,
     ergebnisse={"wiki": lese(gelesen=120)})
fall("l-unvollstaendig-abbruch", "lesen", ["Q21"], "gut", "Das Paging brach ab: die Quelle wird als unvollständig genannt.",
     quellendatei=A, ergebnisse={"wiki": lese(False, 40, "abbruch"), "tickets": lese()})
fall("l-zwei-unvollstaendig", "lesen", ["Q21"], "gut", "Zwei unvollständige Quellen, sortiert nach dem Schlüssel.", quellendatei=A,
     ergebnisse={"wiki": lese(False, 7, "ratenbegrenzung"), "tickets": lese(False, 300, "frist")})
fall("l-nichts-gelesen", "lesen", ["Q21"], "gut", "Nichts gelesen, weil der Hub das Werkzeug sperrt.", quellendatei=A,
     ergebnisse={"wiki": lese(False, 0, "werkzeug-gesperrt")})
fall("l-grenze", "lesen", ["Q21"], "gut", "Die Grenze je Lauf wurde erreicht.", quellendatei=A, ergebnisse={"wiki": lese(False, 1000, "grenze")})
fall("l-liste-veraendert", "lesen", ["Q21"], "gut", "Eine Liste änderte sich beim Lesen (dieselbe Kennung zweimal): ein Eintrag kann fehlen, die Quelle ist unvollständig.",
     quellendatei=A, ergebnisse={"wiki": lese(False, 7, "liste-veraendert")})
fall("l-gelesen-max", "lesen", ["Q21"], "gut", "Die größte zulässige Zahl gelesener Stücke ist 2^63 - 1.", quellendatei=A,
     ergebnisse={"wiki": lese(False, 9223372036854775807, "grenze")})
fall("l-gelesen-zu-gross", "lesen", ["Q21"], "schlecht", "2^63 ist keine zulässige Zahl gelesener Stücke.", quellendatei=A,
     ergebnisse={"wiki": lese(False, 9223372036854775808, "grenze")})
fall("l-grund-fehlt", "lesen", ["Q21"], "schlecht", "Unvollständig ohne Grund.", quellendatei=A, ergebnisse={"wiki": lese(False, 5, None)})
fall("l-grund-unerwartet", "lesen", ["Q21"], "schlecht", "Vollständig mit einem Grund.", quellendatei=A,
     ergebnisse={"wiki": lese(True, 5, "frist")})
fall("l-grund-unbekannt", "lesen", ["Q21"], "schlecht", "Ein Grund außerhalb der fünf.", quellendatei=A,
     ergebnisse={"wiki": lese(False, 5, "kaputt")})
fall("l-quelle-unbekannt", "lesen", ["Q21"], "schlecht", "Ein Ergebnis einer nicht angemeldeten Quelle.", quellendatei=A,
     ergebnisse={"fremd": lese()})
fall("l-quelle-aus", "lesen", ["Q21"], "schlecht", "Ein Ergebnis einer abgeschalteten Quelle.",
     quellendatei=qd(wiki=mit("wiki", an=False)), ergebnisse={"wiki": lese()})
fall("l-gelesen-negativ", "lesen", ["Q21"], "schlecht", "Die Zahl der gelesenen Stücke ist nie negativ.", quellendatei=A,
     ergebnisse={"wiki": lese(True, -1)})
fall("l-vollstaendig-text", "lesen", ["Q21"], "schlecht", "vollstaendig ist ein Wahrheitswert, kein Text.", quellendatei=A,
     ergebnisse={"wiki": lese("ja")})
fall("l-feld-fehlt", "lesen", ["Q21"], "schlecht", "Ein Ergebnis ohne gelesen.", quellendatei=A,
     ergebnisse={"wiki": {"vollstaendig": True, "grund": None}})


# ---- Q18: gleicher Inhalt in zwei Quellen -----------------------------------------------------------------------------------
H1, H2, H3 = hashlib.sha256(b"1").hexdigest(), hashlib.sha256(b"2").hexdigest(), hashlib.sha256(b"3").hexdigest()


def stueck(quelle, anfrage, h):
    return {"quelle": quelle, "anfrage": anfrage, "inhalt_sha256": h}


NOTIZ = {"pfad": "frei/x.md"}
WOFFEN = {"bereich": "OFFEN"}
fall("dup-vault-wiki", "abgleich", ["Q18"], "gut", "Derselbe Inhalt in Vault und Wiki: der Befund duplikat geht an das Wiki (später "
     "sortiert), Aktion abwerten, ein Hinweis mit beiden Klassen; die Klassen bleiben.", quellendatei=A, regeldateien=RDS,
     stuecke=[stueck("notizen", NOTIZ, H1), stueck("wiki", WOFFEN, H1)])
fall("dup-klasse-bleibt", "abgleich", ["Q18", "Q16"], "gut", "Die Kopie in einem Kundenbereich bleibt kundendaten mit Kunde, auch als duplikat.",
     quellendatei=A, regeldateien=RDS,
     stuecke=[stueck("notizen", {"pfad": "kunden/brot/a.md"}, H1), stueck("wiki", {"bereich": "BROT"}, H1)])
fall("dup-drei-quellen", "abgleich", ["Q18"], "gut", "Drei Quellen mit gleichem Inhalt: nur die erste in der Reihenfolge der Schlüssel bleibt ohne Befund.",
     quellendatei=A, regeldateien=RDS,
     stuecke=[stueck("wiki", WOFFEN, H1), stueck("code", {"pfad": "texte/a.md"}, H1), stueck("notizen", NOTIZ, H1)])
fall("dup-gleiche-quelle", "abgleich", ["Q18"], "gut", "Gleicher Inhalt zweimal in derselben Quelle sind nicht zwei Quellen: kein Befund.",
     quellendatei=A, regeldateien=RDS, stuecke=[stueck("notizen", NOTIZ, H1), stueck("notizen", {"pfad": "frei/y.md"}, H1)])
fall("dup-verschieden", "abgleich", ["Q18"], "gut", "Verschiedener Inhalt: nichts zu melden.", quellendatei=A, regeldateien=RDS,
     stuecke=[stueck("notizen", NOTIZ, H1), stueck("wiki", WOFFEN, H2), stueck("code", {"pfad": "a.md"}, H3)])
fall("dup-untergrenze-bleibt", "abgleich", ["Q18", "Q14"], "gut", "Die Untergrenze hebt die Klasse des Wikis; das duplikat ändert sie nicht weiter.",
     quellendatei=A, regeldateien=RDS, untergrenzen={"arten": {"wiki": "vertraulich"}},
     stuecke=[stueck("notizen", NOTIZ, H1), stueck("wiki", WOFFEN, H1)])
fall("dup-hash-form", "abgleich", ["Q18"], "schlecht", "Ein Hash in Großbuchstaben ist keine Form.", quellendatei=A, regeldateien=RDS,
     stuecke=[stueck("notizen", NOTIZ, H1.upper())])
fall("dup-quelle-unbekannt", "abgleich", ["Q18", "Q8"], "schlecht", "Ein Stück einer nicht angemeldeten Quelle.", quellendatei=A, regeldateien=RDS,
     stuecke=[stueck("fremd", {}, H1)])
fall("dup-stueck-feld-fehlt", "abgleich", ["Q18"], "schlecht", "Ein Stück ohne anfrage.", quellendatei=A, regeldateien=RDS,
     stuecke=[{"quelle": "wiki", "inhalt_sha256": H1}])
fall("dup-ausserhalb-auswahl", "abgleich", ["Q18", "Q8"], "schlecht", "Ein Stück außerhalb der Auswahl liefert nichts.", quellendatei=A,
     regeldateien=RDS, stuecke=[stueck("planung", {"bereich": "P3"}, H1)])


# ---- Q19: der Standardport in Treffer und Untergrenze -----------------------------------------------------------------------
fall("t-fundstelle-port-443", "treffer", ["Q19", "Q11"], "gut", "Die Fundstelle nennt den Standardport; sie ist dasselbe Repo wie die Quelle.",
     quellendatei=A, regeldateien=RDS, treffer={**TV, "fundstelle": {**TV["fundstelle"], "repo": "https://GIT.example.org:443/person-a/notizen"}})
fall("u-ort-port-443", "einstufen", ["Q19", "Q14"], "gut", "Die Untergrenze des Orts mit :443 gilt für die Quelle ohne Port.",
     quellendatei=A, regeldateien=RDS, quelle="code", anfrage={"pfad": "frei/x.md"},
     untergrenzen={"orte": [{"zugang": "git", "ort": "https://git.example.org:443/team/werkzeug", "datenklasse": "vertraulich"}]})


# ---- Q23: die wirksame Grenze je Datei --------------------------------------------------------------------------------------
GE = "https://git.example.org/team/werkzeug.git"
fall("gr-vorgabe", "grenze", ["Q23"], "gut", "Ohne Angabe gilt 1 MiB.", quellendatei=A, quelle="code")
fall("gr-art", "grenze", ["Q23"], "gut", "Die Grenze der Art.", quellendatei=A, quelle="code", grenzen={"arten": {"git-repo": {"datei_max": 2097152}}})
fall("gr-art-andere", "grenze", ["Q23"], "gut", "Die Grenze einer anderen Art gilt nicht.", quellendatei=A, quelle="code",
     grenzen={"arten": {"wiki": {"datei_max": 4096}}})
fall("gr-ort-schlaegt-art", "grenze", ["Q23"], "gut", "Der Ort geht vor der Art, auch wenn er niedriger ist.", quellendatei=A, quelle="code",
     grenzen={"arten": {"git-repo": {"datei_max": 2097152}}, "orte": [{"zugang": "git", "ort": GE + "/", "datei_max": 524288}]})
fall("gr-ort-hoeher", "grenze", ["Q23"], "gut", "Der Ort darf höher liegen als die Art (nicht: die höhere gilt, sondern: der Ort gilt).", quellendatei=A,
     quelle="code", grenzen={"arten": {"git-repo": {"datei_max": 1024}}, "orte": [{"zugang": "git", "ort": GE, "datei_max": 16777216}]})
fall("gr-ort-443", "grenze", ["Q23", "Q19"], "gut", "Der Ort mit :443 ist derselbe Ort.", quellendatei=A, quelle="code",
     grenzen={"orte": [{"zugang": "git", "ort": "https://git.example.org:443/team/werkzeug", "datei_max": 8192}]})
fall("gr-unten", "grenze", ["Q23"], "gut", "Genau 1024 Byte ist die kleinste zulässige Grenze.", quellendatei=A, quelle="code",
     grenzen={"arten": {"git-repo": {"datei_max": 1024}}})
fall("gr-zu-klein", "grenze", ["Q23"], "schlecht", "Unter 1024 Byte ist keine Grenze.", quellendatei=A, quelle="code",
     grenzen={"arten": {"git-repo": {"datei_max": 1023}}})
fall("gr-zu-gross", "grenze", ["Q23"], "schlecht", "Über 16 MiB ist keine Grenze.", quellendatei=A, quelle="code",
     grenzen={"arten": {"git-repo": {"datei_max": 16777217}}})
fall("gr-text", "grenze", ["Q23"], "schlecht", "Die Grenze ist eine ganze Zahl, kein Text.", quellendatei=A, quelle="code",
     grenzen={"arten": {"git-repo": {"datei_max": "2048"}}})
fall("gr-art-unbekannt", "grenze", ["Q23"], "schlecht", "Eine Art, die der Vertrag nicht kennt.", quellendatei=A, quelle="code",
     grenzen={"arten": {"chat": {"datei_max": 2048}}})
fall("gr-ort-doppelt", "grenze", ["Q23"], "schlecht", "Ein Ort steht zweimal.", quellendatei=A, quelle="code",
     grenzen={"orte": [{"zugang": "git", "ort": GE, "datei_max": 2048}, {"zugang": "git", "ort": GE + "/", "datei_max": 4096}]})
fall("gr-feld-unbekannt", "grenze", ["Q23"], "schlecht", "Ein unbekanntes Feld an der Grenze der Art.", quellendatei=A, quelle="code",
     grenzen={"arten": {"git-repo": {"datei_max": 2048, "zeilen_max": 10}}})
fall("gr-zwei-fehler", "grenze", ["Q23"], "schlecht", "Zwei Fehler: geprüft wird nach den sortierten Schlüsseln der Arten, zuerst chat (Form).",
     quellendatei=A, quelle="code", grenzen={"arten": {"wiki": {"datei_max": 5}, "chat": {"datei_max": 2048}}})
fall("gr-quelle-unbekannt", "grenze", ["Q23"], "schlecht", "Eine Quelle, die nicht angemeldet ist.", quellendatei=A, quelle="fremd")


# ---- Q23: der Adapter git-repo ---------------------------------------------------------------
GITREPO = qd("code")
SH = "5c" * 20


def datei(rel, groesse=100, zeilen=3, **mehr):
    d = {"rel": rel, "groesse": groesse}
    if zeilen is not None:
        d["zeilen"] = zeilen
    return {**d, **mehr}


def stand(*dateien, commit=SH):
    return {"commit": commit, "dateien": list(dateien)}


def gr(name, richtung, beschreibung, regel=("Q23",), quellendatei=None, quelle="code", **daten):
    fall(name, "gitrepo", list(regel), richtung, beschreibung, quellendatei=quellendatei or GITREPO, quelle=quelle, **daten)


gr("g-lesen", "gut", "Textarten und Quelltext werden gelesen, Herkunft mit Zeilen; Binärdateien, andere Endungen, gesperrte Pfade, Links und "
   "nicht eingecheckte Dateien nicht.",
   stand=stand(datei("README.md", 500, 12), datei("src/main.rs", 2000, 80), datei("texte/a.RST", 50, 2), datei("Makefile", 40, 5),
               datei("LICENSE", 900, 20), datei("data/x.csv", 70, 4), datei("tools/Run.PY", 60, 3), datei("texte/leer.txt", 0, None),
               datei("img/logo.png", 5000, None), datei("archiv/a.tar.gz", 5000, None), datei(".env", 40, 2),
               datei(".github/workflows/ci.yml", 40, 2), datei("verweis.md", 10, 1, link=True),
               datei("neu.md", 10, 1, committet=False), datei("texte/roh.md", 300, 3, nul=100)))
gr("g-grenze-rand", "gut", "Genau 1 MiB wird gelesen, ein Byte mehr nicht.",
   stand=stand(datei("a/genau.txt", 1048576, 10), datei("a/eins-mehr.txt", 1048577, 10)))
gr("g-nul-rand", "gut", "Ein NUL-Byte an Stelle 8191 macht die Datei zur Binärdatei, an Stelle 8192 nicht mehr.",
   stand=stand(datei("a/innen.txt", 9000, 10, nul=8191), datei("a/aussen.txt", 9000, 10, nul=8192), datei("a/anfang.txt", 9000, 10, nul=0)))
gr("g-gross-und-binaer", "gut", "Eine Datei, die zu groß und binär ist, wird als zu-gross gezählt.",
   stand=stand(datei("a/x.txt", 2000000, 5, nul=3)))
gr("g-grenze-admin", "gut", "Die Admins senken die Grenze der Art auf 4096 Byte.", grenzen={"arten": {"git-repo": {"datei_max": 4096}}},
   stand=stand(datei("a.md", 4096, 3), datei("b.md", 4097, 3)))
gr("g-grenze-ort", "gut", "Die Grenze des Orts geht vor der Art.",
   grenzen={"arten": {"git-repo": {"datei_max": 4096}}, "orte": [{"zugang": "git", "ort": GE, "datei_max": 8192}]},
   stand=stand(datei("a.md", 8192, 3), datei("b.md", 8193, 3)))
gr("g-auswahl", "gut", "Mit Auswahl nur Dateien darin.", quellendatei=qd(code=mit("code", nur=["src"])),
   stand=stand(datei("src/a.rs"), datei("texte/b.md"), datei("srcx/c.rs")))
gr("g-bereich", "gut", "Datenklasse je Bereich aus der Anmeldung; ohne Regeldatei.",
   quellendatei=qd(code=mit("code", bereiche={"texte": {"datenklasse": "oeffentlich"}})), stand=stand(datei("texte/a.md"), datei("src/b.rs")))
gr("g-untergrenze", "gut", "Die Untergrenze der Art hebt die Datenklasse.", regel=("Q23", "Q14"), untergrenzen={"arten": {"git-repo": "vertraulich"}},
   stand=stand(datei("a.md")))
gr("g-nicht-git-repo", "schlecht", "Der Adapter liest nur ein git-repo, keinen Vault.", quellendatei=A, quelle="notizen", stand=stand(datei("a.md")))
gr("g-commit-form", "schlecht", "Ohne vollen Commit keine Herkunft.", stand=stand(datei("a.md"), commit="HEAD"))
gr("g-quelle-aus", "schlecht", "Abgeschaltete Quelle.", quellendatei=qd(code=mit("code", an=False)), stand=stand())
gr("g-quelle-unbekannt", "schlecht", "Eine Quelle, die nicht angemeldet ist.", quelle="fremd", stand=stand())
gr("g-kopf", "schlecht", "Kein Kopf bei git-repo: eine Datei mit Kopf ist eine falsche Anfrage.",
   stand=stand(datei("a.md", kopf={"datenklasse": "intern"})))
gr("g-grenzen-wert", "schlecht", "Eine Grenze unter 1024 Byte.", grenzen={"arten": {"git-repo": {"datei_max": 100}}}, stand=stand(datei("a.md")))
gr("g-grenzen-form", "schlecht", "Eine Grenze ohne datei_max.", grenzen={"arten": {"git-repo": {}}}, stand=stand(datei("a.md")))
gr("g-untergrenze-form", "schlecht", "Falsche Untergrenzen: nichts gelesen.", regel=("Q23", "Q14"), untergrenzen={"arten": {"chat": "intern"}},
   stand=stand(datei("a.md")))


# ---- Q22: Klon-Pflege (Bau später: faelle-ausstehend) -------------------------------------------------------------------------
HALTER = {"code": "schluessel-code", "notizen": "schluessel-notizen"}
KQ = qd("code", "notizen", "tagebuch")


def kl(name, richtung, beschreibung, quelle, klon=None, halter=None, quellendatei=None):
    fall_aus(name, "klon", ["Q22"], richtung, beschreibung, quellendatei=quellendatei or KQ, quelle=quelle,
             klon=klon or {"vorhanden": False}, halter=HALTER if halter is None else halter)


kl("k-klonen", "gut", "Noch kein Klon: der Dienst klont, nur lesend, mit dem Schlüssel des Halters.", "code")
kl("k-aktualisieren", "gut", "Der Klon ist da: der Dienst aktualisiert ihn.", "code", klon={"vorhanden": True})
kl("k-lokal", "gut", "Ein lokaler Pfad wird nicht geklont und nicht aktualisiert.", "tagebuch")
kl("k-kein-schluessel", "schlecht", "Für die Quelle hält der Halter keinen Schlüssel.", "code", halter={"notizen": "schluessel-notizen"})
kl("k-schluessel-geteilt", "schlecht", "Ein Schlüssel für zwei Quellen ist nicht erlaubt: ein Schlüssel je Quelle.", "code",
   halter={"code": "schluessel-1", "notizen": "schluessel-1"})
kl("k-quelle-aus", "schlecht", "Eine abgeschaltete Quelle wird nicht gepflegt.", "code", quellendatei=qd(code=mit("code", an=False)))
kl("k-nicht-git", "schlecht", "Nur git-Quellen haben einen Klon.", "wiki", quellendatei=qd("wiki"))


# ---- Q24: der Bereich einer Einheit ist der Überschriftenpfad --------------------------------------------------------------
def ue(name, richtung, beschreibung, text, marke=None, versatz=None):
    fall(name, "ueberschrift", ["Q24"], richtung, beschreibung, text=text,
         versatz=text.index(marke) if marke is not None else versatz)


GLIEDERUNG = ("Vorwort vor allem.\n\n# Frist\n\nAnfang der Frist.\n\n## Beginn\n\nDer Beginn.\n\n```\n# kein Titel\n```\n\n"
              "Nach dem Code.\n\n## Ende\n\nDas Ende.\n\n# Frist\n\nZweite Frist.\n")
ue("h-verschachtelt", "gut", "Verschachtelte Überschriften: der Pfad aller Ebenen, verbunden mit ' > '.",
   "# A\n\n## B\n\n### C\n\nText in C.\n", "Text in C")
ue("h-gleiche-ebene", "gut", "Eine Überschrift der gleichen Ebene ersetzt den letzten Teil.", "# A\n\n## B\n\n## C\n\nText in C.\n", "Text in C")
ue("h-ebene-zurueck", "gut", "Eine höhere Ebene schließt die tieferen Teile.", "# A\n\n## B\n\n# D\n\nText in D.\n", "Text in D")
ue("h-ebene-ausgelassen", "gut", "Eine übersprungene Ebene ist kein Fehler: A > C.", "# A\n\n### C\n\nText.\n", "Text.")
ue("h-gliederung-anfang", "gut", "Gliederung mit Code: der Abschnitt Beginn.", GLIEDERUNG, "Der Beginn")
ue("h-gliederung-nach-code", "gut", "Nach dem Codeblock gilt der Pfad davor weiter.", GLIEDERUNG, "Nach dem Code")
ue("h-gliederung-zweite", "gut", "Dieselbe Überschrift kommt später wieder: gleicher Pfad.", GLIEDERUNG, "Zweite Frist")
ue("h-codeblock-ueberschrift", "gut", "Eine Überschrift im Codeblock zählt nicht: der Pfad bleibt A.",
   "# A\n\n```\n# B\nText im Code.\n```\n", "Text im Code")
ue("h-tilden", "gut", "Auch ein Zaun aus ~ ist ein Codeblock.", "# A\n\n~~~\n# B\nText im Code.\n~~~\n", "Text im Code")
ue("h-zaun-laenge", "gut", "Ein kürzerer Zaun schließt den längeren nicht: die Überschrift darin zählt nicht.",
   "# A\n\n````\n```\n# B\n```\nText im Code.\n````\n\n# C\n\nDanach.\n", "Text im Code")
ue("h-zaun-geschlossen", "gut", "Nach dem Schluss des langen Zauns zählt die nächste Überschrift wieder.",
   "# A\n\n````\n```\n# B\n```\n````\n\n# C\n\nDanach.\n", "Danach")
ue("h-zaun-backtick-info", "gut", "Eine Zeile mit ``` und einem ` in der Info beginnt keinen Codeblock.",
   "# A\n\n``` a`b\n\n# B\n\nText.\n", "Text.")
ue("h-zaun-offen", "schlecht", "Ein Codeblock ohne Schluss reicht bis zum Ende: die Überschrift darin zählt nicht, davor gibt es keine.",
   "```\n# A\nText.\n", "Text.")
ue("h-ohne-ueberschrift-vor", "schlecht", "Text vor der ersten Überschrift hat keinen Bereich.", "Vorwort.\n\n# A\n\nText.\n", "Vorwort")
ue("h-ohne-ueberschrift", "schlecht", "Ein Text ganz ohne Überschrift hat keinen Bereich.", "Nur Text.\n", "Nur Text")
ue("h-hinter-dem-text", "schlecht", "Ein Versatz hinter dem Text hat keinen Bereich.", "# A\n\nText.\n", versatz=len("# A\n\nText.\n"))
ue("h-versatz-negativ", "schlecht", "Ein negativer Versatz hat keinen Bereich.", "# A\n\nText.\n", versatz=-1)
ue("h-versatz-null", "gut", "Die Überschrift selbst gehört zu ihrem Abschnitt (Versatz 0).", "# A\n\nText.\n", versatz=0)
ue("h-pfad-zu-lang", "schlecht", "Ein Pfad über 200 Zeichen wird nie gekürzt: die Einheit hat keinen Bereich.",
   "# " + "a" * 201 + "\n\nText.\n", "Text.")
ue("h-pfad-200", "gut", "Ein Pfad von genau 200 Zeichen ist erlaubt.", "# " + "a" * 200 + "\n\nText.\n", "Text.")
ue("h-pfad-teile-zu-lang", "schlecht", "Die Teile sind je kurz, der Pfad mit dem Trenner ist es nicht: kein Bereich.",
   "# " + "a" * 100 + "\n\n## " + "b" * 100 + "\n\nText.\n", "Text.")
ue("h-setext", "schlecht", "Eine Setext-Überschrift zählt nicht: ohne ATX-Überschrift gibt es keinen Bereich.",
   "Titel\n=====\n\nText.\n", "Text.")
ue("h-setext-unter-atx", "gut", "Eine Setext-Überschrift beginnt keinen Abschnitt: der Pfad bleibt A.",
   "# A\n\nTitel\n-----\n\nText.\n", "Text.")
ue("h-leere-ueberschrift", "gut", "Eine Überschrift ohne Text beginnt keinen Pfadteil, schließt aber die tieferen Teile: nur A.",
   "# A\n\n## B\n\n##\n\nText.\n", "Text.")
ue("h-leere-ueberschrift-oben", "schlecht", "Eine leere Überschrift allein gibt keinen Pfad.", "#\n\nText.\n", "Text.")
ue("h-einrueckung-drei", "gut", "Bis zu drei Leerzeichen Einrückung sind erlaubt.", "   # A\n\nText.\n", "Text.")
ue("h-einrueckung-vier", "schlecht", "Vier Leerzeichen machen die Zeile zu Code, nicht zur Überschrift.", "    # A\n\nText.\n", "Text.")
ue("h-sieben-rauten", "schlecht", "Mehr als sechs # sind keine Überschrift.", "####### A\n\nText.\n", "Text.")
ue("h-ohne-leerzeichen", "schlecht", "#A ohne Leerzeichen ist keine Überschrift.", "#A\n\nText.\n", "Text.")
ue("h-schluss-rauten", "gut", "Schließende # nach einem Leerzeichen gehören nicht zum Text.", "# A ##\n\nText.\n", "Text.")
ue("h-schluss-rauten-ohne-leerzeichen", "gut", "Schließende # ohne Leerzeichen davor sind Teil des Textes: C#.", "# C#\n\nText.\n", "Text.")
ue("h-leerraum", "gut", "Leerraum und Tabulatoren im Text werden zu einem Leerzeichen.", "#\tA \t B\n\nText.\n", "Text.")
ue("h-crlf", "gut", "Zeilen mit CRLF: der Versatz zählt jedes Zeichen, auch das CR.", "# A\r\n\r\nText.\r\n", "Text.")
ue("h-umlaut", "gut", "Der Versatz zählt Zeichen, nicht Bytes.", "# Ärger\n\nÜber das Ärgernis.\n\n## Öl\n\nÖlpreis.\n", "Ölpreis")
ue("h-steuerzeichen", "gut", "Ein Steuerzeichen in der Überschrift ist ein Trenner und wird zu einem Leerzeichen.",
   "# A\x01B\n\nText.\n", "Text.")


def erwartung(f):
    vg = R.vorgabe_lesen(f["vorgabe"])
    form = f["form"]
    if form == "anmeldung":
        return R.anmeldung(f["text"] if "text" in f else f["quellendatei"], vg, f.get("zustand"))
    if form == "verbindung":
        return R.verbindung(f["quellendatei"], vg, f["hub_server"], f["proben"], f.get("gesperrt", []))
    if form == "lesen":
        return R.lesen(vg, f["quellendatei"], f["ergebnisse"])
    if form == "ueberschrift":
        return R.ueberschrift(f["text"], f["versatz"])
    if form == "abgleich":
        return R.abgleich(vg, f["quellendatei"], f["regeldateien"], f["stuecke"], f.get("untergrenzen"))
    if form == "grenze":
        return R.grenze(vg, f["quellendatei"], f["quelle"], f.get("grenzen"))
    if form == "gitrepo":
        return R.gitrepo(vg, f["quellendatei"], f["quelle"], f["stand"], f.get("untergrenzen"), f.get("grenzen"))
    if form == "klon":
        return R.klon_pflege(vg, f["quellendatei"], f["quelle"], f["klon"], f["halter"])
    if form == "einstufen":
        return R.einstufen(vg, f["quellendatei"], f["regeldateien"], f["quelle"], f["anfrage"], f.get("untergrenzen"))
    if form == "dokument":
        return R.dokument(vg, f["quellendatei"], f["text"])
    if form == "bewertung":
        return R.bewertung(f["dokument_name"], f["dateien"])
    if form == "treffer":
        return R.treffer(vg, f["quellendatei"], f["regeldateien"], f["treffer"], f.get("untergrenzen"))
    if form == "vault":
        return R.vault(vg, f["quellendatei"], f["regeldateien"], f["quelle"], f["stand"], f.get("untergrenzen"))
    raise ValueError(f"Form {form} unbekannt")


def main():
    for teil in ("faelle", "erwartet", "faelle-ausstehend", "erwartet-ausstehend"):
        shutil.rmtree(HIER / teil, ignore_errors=True)
        (HIER / teil).mkdir()
    namen = set()
    for liste, suffix in ((FAELLE, ""), (AUSSTEHEND, "-ausstehend")):
        for name, f in liste:
            if name in namen:
                raise SystemExit(f"Fall doppelt: {name}")
            namen.add(name)
            for teil, obj in (("faelle", f), ("erwartet", erwartung(f))):
                (HIER / (teil + suffix) / f"{name}.json").write_text(
                    json.dumps(obj, ensure_ascii=False, indent=1, sort_keys=True) + "\n", encoding="utf-8")
    print(f"{len(FAELLE)} Fälle geschrieben, {len(AUSSTEHEND)} ausstehend")
    return 0


if __name__ == "__main__":
    sys.exit(main())
