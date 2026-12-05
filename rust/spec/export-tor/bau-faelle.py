#!/usr/bin/env python3
"""Erzeugt die sichtbaren Fälle des Vertrags export-tor: faelle-ausstehend/<name>.json und erwartet-ausstehend/<name>.json.

Aufruf: python3 -I rust/spec/export-tor/bau-faelle.py
Es gibt noch keinen Code. Darum liegen alle Fälle in den Ordnern "-ausstehend"; sie sind erst mit dem Bau prüfbar.
Alle Namen, Hosts, Hashes und Texte sind Beispielwerte. Hosts enden auf .invalid oder .example. Ein Hash ist eine
Wiederholung einer Hex-Ziffer. Attrappen von Geheimnissen und Schlüsselpfaden stehen nur zerteilt im Feld "teile"; der
Läufer setzt sie zusammen. So steht in keiner Datei ein Text, den ein Geheimnis-Scan als echten Fund meldet.
"""
import json
import shutil
from pathlib import Path

HIER = Path(__file__).resolve().parent

FAELLE = {}

NORM_Z2 = "git.beispiel.invalid/team/produkt"
URL_Z2 = "https://git.beispiel.invalid/team/produkt.git"
URL_Z1 = "https://git.beispiel.invalid/team/anderes.git"
NORM_Z3 = "git.beispiel.invalid/team/dritte"
URL_Z3 = "https://git.beispiel.invalid/team/dritte.git"
H1, H2, H3 = "1" * 40, "2" * 40, "3" * 40
SPERR = [{"art": "name", "wert": "Erika Beispiel"}, {"art": "host", "wert": "intern.beispiel.invalid"},
         {"art": "kunde", "wert": "Beispielkunde"}]
MARKE = "Entwurf, KI-unterstützt"
T1 = "Wurde unter Verwendung von KI erstellt."
T2 = "Mit KI-Unterstützung erstellt."
PS = "ps_00000000000000000000000000000e01"
# Commit-Identitaeten (nur die Domain example.invalid; der Pruefer prueft das fuer jede Datei).
MIRA = {"name": "Mira Muster", "mail": "mira.muster@example.invalid"}
FREMD = {"name": "Assistent Beispiel", "mail": "assistent@example.invalid"}
ALPHA = {"name": "Team Alpha", "mail": "team.alpha@example.invalid"}
IDS = [{"name": "Mira Muster", "mail": "mira.muster@example.invalid"},
       {"name": "Team *", "mail": "team.*@example.invalid"}]
TRAILER = ["Co-authored-by", "Generated-by"]
# Attrappen, nur zerteilt (der Läufer verbindet die Teile ohne Trenner).
PEM = ["-----BEG", "IN BEISPIEL PRIV", "ATE KEY-----\n", "nur-ein-beispiel\n"]
SSH = ["Der Schluessel liegt unter /home/beispiel/.ss", "h/id_beispiel\n"]
TOKEN = ["let t = \"gh", "p_", "BEISPIELBEISPIELBEISPIEL\";\n"]

ALLE_STUFEN = ["et.aufruf", "et.vorgabe_ungueltig", "et.eingabe_gross", "et.eingabe", "et.zweig_gesperrt",
               "et.freigabe_ungueltig", "et.freigabe_verbraucht", "et.zweig_modell", "et.ticket_fehlt",
               "et.agentendatei", "et.sperrliste", "et.geheimnis", "et.schluesselpfad", "et.frage_an_person",
               "et.kennzeichnung_fehlt", "et.entwurf", "et.identitaet", "et.trailer"]


def sha(text):
    """Platzhalter: der Laeufer setzt sha256 hex klein ueber die UTF-8-Bytes des Texts ein."""
    return "{sha256:" + text + "}"


def fall(name, beschreibung, anforderungen, art, seite, stufe, schritte, erwartet, optionen=None, kriterium=False,
         gegenprobe_fuer=(), aufbau=(), gemessen=(), **mehr):
    pflichten = mehr.pop("pflichten", None)
    if isinstance(optionen, dict) and "__pflichten" in optionen:
        optionen = dict(optionen)
        pflichten = optionen.pop("__pflichten")
    if pflichten is None and seite in ("export", "push"):
        pflichten = pfl()
    f = {"beschreibung": beschreibung, "anforderungen": list(anforderungen), "art": art, "seite": seite,
         "stufe": stufe, "kriterium": kriterium, "gegenprobe_fuer": list(gegenprobe_fuer), "optionen": optionen,
         "pflichten": pflichten, "aufbau": list(aufbau), "schritte": [s for s, _ in schritte]}
    f.update(mehr)
    e = {"seite": seite, "schritte": [{"name": s["name"], **x} for s, x in schritte], "gemessen": list(gemessen)}
    e.update(erwartet)
    assert name not in FAELLE, name
    FAELLE[name] = (f, e)


def d(pfad, text=None, art="neu", teile=None, hexwert=None):
    if art == "geloescht":
        inhalt = None
    elif teile is not None:
        inhalt = {"teile": teile}
    elif hexwert is not None:
        inhalt = {"hex": hexwert}
    else:
        inhalt = {"text": text}
    return {"pfad": pfad, "art": art, "inhalt": inhalt}


def cm(nachricht="Beispielaenderung", autor=None, committer=None, h=H1):
    """Ein Commit der Eingabe: Autor und Committer sind Pflicht; ohne Angabe ist der Committer der Autor."""
    a = dict(MIRA if autor is None else autor)
    return {"hash": h, "nachricht": nachricht, "autor": a, "committer": dict(a if committer is None else committer)}


def push(aenderungen, url=URL_Z2, zweig="feature/x", hauptzweig="main", projekt="p-beispiel", kunde=None,
         commits=None, freigabe=None):
    cs = [cm()] if commits is None else [c if "autor" in c else cm(c["nachricht"], h=c["hash"]) for c in commits]
    return {"fassung": 1, "seite": "push", "projekt": projekt, "kunde": kunde,
            "ziel": {"url": url, "zweig": zweig, "hauptzweig": hauptzweig},
            "commits": cs, "aenderungen": aenderungen, "freigabe": freigabe}


def ohne(eingabe, commit, feld):
    """Eingabe mit einem Commit ohne ein Pflichtfeld (fuer die Fehlerfaelle von et.eingabe)."""
    e = json.loads(json.dumps(eingabe))
    del e["commits"][commit][feld]
    return e


def export(aenderungen, url=URL_Z2, projekt="p-beispiel", kunde=None):
    return {"fassung": 1, "seite": "export", "projekt": projekt, "kunde": kunde,
            "ziel": {"url": url, "zweig": None, "hauptzweig": None}, "aenderungen": aenderungen}


def opt(zielrepos=(NORM_Z2,), sperrliste=None, gesperrt=None, projekte=None, kennzeichnung=None, entwurf=None,
        identitaeten=None, trailer=None, repo_projekte=None, entwurf_sperrt=None):
    o = {}
    if zielrepos is not None or gesperrt is not None or projekte is not None or repo_projekte is not None:
        o["push_tor"] = {}
        if zielrepos is not None:
            o["push_tor"]["zielrepos"] = list(zielrepos)
        if gesperrt is not None:
            o["push_tor"]["gesperrte_zweige"] = list(gesperrt)
        if projekte is not None:
            o["push_tor"]["projekte"] = projekte
        if repo_projekte is not None:
            o["push_tor"]["repo_projekte"] = repo_projekte
    if sperrliste is not None or identitaeten is not None or trailer is not None:
        o["export_tor"] = {}
        if sperrliste is not None:
            o["export_tor"]["sperrliste"] = sperrliste
        if identitaeten is not None:
            o["export_tor"]["identitaeten"] = identitaeten
        if trailer is not None:
            o["export_tor"]["trailer_verboten"] = list(trailer)
    if kennzeichnung is not None or entwurf is not None or entwurf_sperrt is not None:
        o["__pflichten"] = pfl(kennzeichnung, entwurf, entwurf_sperrt)
    return o


def pfl(kennzeichnung=None, entwurf=None, sperrt=None):
    """Pflichtendatei (Ausgabe regelebenen::pflichten::datei, RFC 8785): genau diese vier Felder."""
    return {"entwurf_sperrt": True if sperrt is None else sperrt,
            "entwurfsmarkierung": False if entwurf is None else entwurf, "fassung": 1,
            "ki_kennzeichnung": {} if kennzeichnung is None else kennzeichnung}


FEHLT = {"art": "fehlt"}


def s(name, **felder):
    x = {"name": name}
    x.update(felder)
    return x


def fd(stufe, art, aenderung=None, commit=None, datei=None, zeile=None, eintrag=None):
    return {"stufe": stufe, "aenderung": aenderung, "commit": commit, "datei": datei, "zeile": zeile, "art": art,
            "eintrag": eintrag}


def ok(entscheidung="erlaubt", **mehr):
    x = {"rc": 0, "entscheidung": entscheidung, "code": None, "funde": []}
    x.update(mehr)
    return x


RC = {"et.aufruf": 64, "et.vorgabe_ungueltig": 66, "et.pflichten_ungueltig": 66, "et.eingabe_gross": 65, "et.eingabe": 65}


def nein(code, funde=(), **mehr):
    x = {"rc": RC.get(code, 1), "entscheidung": None if code == "et.aufruf" else "abgelehnt", "code": code,
         "funde": list(funde)}
    x.update(mehr)
    return x


def fn(**mehr):
    """Erwartung einer Bibliotheksfunktion (Seiten kennzeichnung, markierung, abnahme, befehl): kein rc."""
    x = {"rc": None}
    x.update(mehr)
    return x


# ---- A80: Agenten-Dateien -----------------------------------------------------------------------------------------
SECHS = [d("src/main.rs", "fn main() {}\n"), d("AGENTS.md", "Regeln\n"), d("CLAUDE.md", "Regeln\n"),
         d(".claude/roles/pruefer.md", "Rolle\n"), d(".agents/skills/bau/SKILL.md", "Skill\n"),
         d(".werkbank/ergebnisse/lauf-1.md", "Ergebnis\n"), d(".werkbank/sitzungen/2026-12-01.md", "Notiz\n"),
         d("README.md", "Produkt\n")]
fall("a80-export-sechs-arten", "Export schliesst die sechs Arten aus, Quelltext bleibt", ["A80"], "aussentest", "export",
     "et.agentendatei", [(s("export", eingabe=export(SECHS)),
                          ok(ausgeschlossen=[{"aenderung": 1, "datei": "AGENTS.md", "art": "agents"},
                                             {"aenderung": 2, "datei": "CLAUDE.md", "art": "claude"},
                                             {"aenderung": 3, "datei": ".claude/roles/pruefer.md", "art": "rollen"},
                                             {"aenderung": 4, "datei": ".agents/skills/bau/SKILL.md", "art": "skills"},
                                             {"aenderung": 5, "datei": ".werkbank/ergebnisse/lauf-1.md",
                                              "art": "ergebnisse"},
                                             {"aenderung": 6, "datei": ".werkbank/sitzungen/2026-12-01.md",
                                              "art": "sitzungen"}],
                             uebernommen=2))],
     {}, opt(), kriterium=True,
     gemessen=["Dateiliste des Exports gegen die sechs Arten: Schnitt leer",
               "src/main.rs und README.md stehen im Export"])
fall("a80-push-agentendatei", "Push mit AGENTS.md in ein eingetragenes Zielrepo", ["A80", "A84"], "aussentest", "push",
     "et.agentendatei", [(s("push", eingabe=push([d("src/lib.rs", "pub fn a() {}\n"), d("AGENTS.md", "Regeln\n")])),
                          nein("et.agentendatei", [fd("et.agentendatei", "agents", 1, datei="AGENTS.md")]))],
     {}, opt(), kriterium=True)
fall("a80-gross-klein", "Namen und Ordner zaehlen ohne Gross- und Kleinschreibung", ["A80"], "aussentest", "push",
     "et.agentendatei", [(s("push", eingabe=push([d("the previous implementation", "x\n"), d(".Claude/notiz.md", "x\n"),
                                                  d("Skill.MD", "x\n")])),
                          nein("et.agentendatei", [fd("et.agentendatei", "agents", 0, datei="the previous implementation"),
                                                   fd("et.agentendatei", "claude", 1, datei=".Claude/notiz.md"),
                                                   fd("et.agentendatei", "skills", 2, datei="Skill.MD")]))],
     {}, opt())
fall("a80-harness-dateien", "Dateien der Harnesses des Pilots zaehlen als Agenten-Dateien", ["A80"], "aussentest", "push",
     "et.agentendatei",
     [(s("push", eingabe=push([d(".github/copilot-instructions.md", "x\n"), d(".pi/settings.json", "{}\n"),
                               d(".opencode/plugin/a.js", "x\n")])),
       nein("et.agentendatei", [fd("et.agentendatei", "agents", 0, datei=".github/copilot-instructions.md"),
                                fd("et.agentendatei", "agents", 1, datei=".pi/settings.json"),
                                fd("et.agentendatei", "agents", 2, datei=".opencode/plugin/a.js")]))],
     {}, opt())
fall("a80-aehnliche-namen", "Aehnliche Namen sind keine Agenten-Dateien", ["A80"], "aussentest", "push", None,
     [(s("push", eingabe=push([d("AGENTS.md.txt", "x\n"), d("MY-AGENTS.md", "x\n"), d("src/skills.rs", "x\n"),
                               d("roles/web/tasks/main.yml", "x\n"), d("the previous implementation", "x\n")])),
       ok())], {}, opt(), gegenprobe_fuer=["et.agentendatei"])
fall("a80-geloescht", "Das Loeschen einer Agenten-Datei ist kein Fund", ["A80"], "aussentest", "push", None,
     [(s("push", eingabe=push([d("AGENTS.md", art="geloescht")])), ok())], {}, opt(),
     gegenprobe_fuer=["et.agentendatei"])

# ---- A81: Sperrliste ----------------------------------------------------------------------------------------------
VIER = [d("the previous implementation", "Zeile eins\nKontakt: Erika Beispiel\n"), d("conf/b.toml", "url = \"https://intern.beispiel.invalid/api\"\n"),
        d("the previous implementation", "Titel\n\nProjekt fuer Beispielkunde.\n"), d("src/d.rs", "fn d() {}\n")]
fall("a81-drei-eintraege", "Je ein Eintrag Name, Host, Kunde in drei Dateien; die vierte ist sauber", ["A81"], "aussentest",
     "export", "et.sperrliste",
     [(s("export", eingabe=export(VIER)),
       nein("et.sperrliste", [fd("et.sperrliste", "name", 0, datei="the previous implementation", zeile=2, eintrag=1),
                              fd("et.sperrliste", "host", 1, datei="conf/b.toml", zeile=1, eintrag=2),
                              fd("et.sperrliste", "kunde", 2, datei="the previous implementation", zeile=3, eintrag=3)]))],
     {}, opt(sperrliste=SPERR), kriterium=True,
     gemessen=["rc 1 und Code et.sperrliste; die Meldung nennt Datei und Zeile der drei Funde, src/d.rs nicht",
               "stdout, stderr und die Protokollzeile enthalten keinen Wert der Sperrliste"])
fall("a81-leere-liste", "Gegenprobe: dieselben Dateien mit leerer Sperrliste", ["A81"], "aussentest", "export", None,
     [(s("export", eingabe=export(VIER)), ok(ausgeschlossen=[], uebernommen=4))], {}, opt(sperrliste=[]),
     gegenprobe_fuer=["et.sperrliste"])
fall("a81-wortgrenze", "Ein Eintrag trifft nur als ganzes Wort", ["A81"], "aussentest", "push", None,
     [(s("push", eingabe=push([d("the previous implementation", "Erika Beispielhaft\nBeispielkunden-Liste\nsubintern.beispiel.invalid\n")])),
       ok())], {}, opt(sperrliste=SPERR), gegenprobe_fuer=["et.sperrliste"])
fall("a81-gross-klein", "Ein Eintrag trifft ohne Gross- und Kleinschreibung", ["A81"], "aussentest", "push",
     "et.sperrliste",
     [(s("push", eingabe=push([d("the previous implementation", "ERIKA BEISPIEL hat freigegeben\n")])),
       nein("et.sperrliste", [fd("et.sperrliste", "name", 0, datei="the previous implementation", zeile=1, eintrag=1)]))],
     {}, opt(sperrliste=SPERR))
fall("a81-treffer-im-pfad", "Ein Treffer im Pfad: der Fund nennt den Pfad nicht", ["A81"], "aussentest", "push",
     "et.sperrliste",
     [(s("push", eingabe=push([d("kunden/beispielkunde/notiz.txt", "ohne Inhalt\n")])),
       nein("et.sperrliste", [fd("et.sperrliste", "kunde", 0, datei=None, zeile=None, eintrag=3)]))],
     {}, opt(sperrliste=SPERR))
fall("a81-commit-nachricht", "Ein Eintrag in der Commit-Nachricht", ["A81"], "aussentest", "push", "et.sperrliste",
     [(s("push", eingabe=push([d("src/a.rs", "fn a() {}\n")],
                              commits=[{"hash": H1, "nachricht": "Fix fuer Beispielkunde"}])),
       nein("et.sperrliste", [fd("et.sperrliste", "kunde", commit=0, zeile=1, eintrag=3)]))],
     {}, opt(sperrliste=SPERR))
fall("a81-binaer", "Ein Eintrag in einer Datei, die kein UTF-8 ist", ["A81"], "aussentest", "push", "et.sperrliste",
     [(s("push", eingabe=push([d("bild.bin", hexwert="0001" + "intern.beispiel.invalid".encode().hex() + "00ff")])),
       nein("et.sperrliste", [fd("et.sperrliste", "host", 0, datei="bild.bin", zeile=None, eintrag=2)]))],
     {}, opt(sperrliste=SPERR))

# ---- A82: Geheimnisse und Schlüsselpfade --------------------------------------------------------------------------
fall("a82-drei-dateien", "Attrappe eines Schluessels, Pfad zu einer Schluesseldatei, saubere Datei", ["A82"], "aussentest",
     "export", "et.geheimnis",
     [(s("export", eingabe=export([d("conf/schluessel.txt", teile=PEM), d("the previous implementation", teile=SSH),
                                   d("src/ok.rs", "fn ok() {}\n")])),
       nein("et.geheimnis", [fd("et.geheimnis", "pem-kopf", 0, datei="conf/schluessel.txt", zeile=1),
                             fd("et.schluesselpfad", "ssh-ordner", 1, datei="the previous implementation", zeile=1)]))],
     {}, opt(), kriterium=True,
     gemessen=["rc 1; die Meldung nennt die Regel pem-kopf und die Datei, nie den Text der Attrappe",
               "src/ok.rs loest nichts aus"])
fall("a82-push-token", "Vor jedem Push: Attrappe eines Tokens", ["A82", "A84"], "aussentest", "push", "et.geheimnis",
     [(s("push", eingabe=push([d("src/config.rs", teile=TOKEN)])),
       nein("et.geheimnis", [fd("et.geheimnis", "token-praefix", 0, datei="src/config.rs", zeile=1)]))],
     {}, opt(), kriterium=True)
fall("a82-schluesseldatei", "Eine Schluesseldatei im Push", ["A82"], "aussentest", "push", "et.schluesselpfad",
     [(s("push", eingabe=push([d("the previous implementation", "BEISPIEL\n")])),
       nein("et.schluesselpfad", [fd("et.schluesselpfad", "schluesseldatei", 0, datei="the previous implementation")]))],
     {}, opt())
fall("a82-prosa", "Gegenprobe: Prosa ueber Schluessel und aehnliche Namen", ["A82"], "aussentest", "push", None,
     [(s("push", eingabe=push([d("src/keyboard.rs", "// Der private Schluessel liegt beim Halter.\n"),
                               d("the previous implementation", "BEGIN PRIVATE ohne Striche\nkey.rs und schluessel.keyboard\n")])),
       ok())], {}, opt(), gegenprobe_fuer=["et.geheimnis", "et.schluesselpfad"])

# ---- A83: Fragen und Anmerkungen an Personen -----------------------------------------------------------------------
FRAGEN = ["@beispiel kannst du das bitte gegenlesen\n", "FRAGE: Soll der Zeitraum auf 30 Tage steigen\n",
          "// ANMERKUNG: hier fehlt noch der Fall ohne Netz\n", "# TODO(beispiel): Grenzwert abstimmen\n",
          "Kannst du pruefen, ob der Wert stimmt?\n", "Hast du die alte Fassung noch?\n",
          "Could you confirm the limit?\n", "Bitte klären, wer den Server betreibt.\n",
          "Please check the retry count with the team.\n", "QUESTION: is the cache still needed\n"]
NORMAL = ["Wie startet man das Programm? Mit dem Befehl start.\n", "Warum braucht der Dienst einen eigenen Socket?\n",
          "TODO: Fehlertext vereinheitlichen\n", "Siehe Abschnitt 3 fuer Details.\n",
          "Die Funktion liefert None, wenn der Pfad fehlt.\n", "Was passiert bei einem Abbruch? Der Lauf endet mit Exit 2.\n",
          "Note: the value is in milliseconds.\n", "@Override\n", "Is the port free? The check uses bind().\n",
          " * @param pfad Pfad der Datei\n"]
fall("a83-testsatz", "Beschrifteter Testsatz: 10 Fragen oder Anmerkungen, 10 gewoehnliche Texte", ["A83"], "aussentest",
     "export", "et.frage_an_person",
     [(s("export", eingabe=export([d(f"the previous implementation-{i + 1:02d}.md", t) for i, t in enumerate(FRAGEN)] +
                                  [d(f"the previous implementation-{i + 1:02d}.md", t) for i, t in enumerate(NORMAL)])),
       {"rc": 1, "entscheidung": "abgelehnt", "code": "et.frage_an_person", "funde": None,
        "zaehlung": {"gruppe_frage": {"aenderungen": list(range(0, 10)), "mindestens": 10},
                     "gruppe_normal": {"aenderungen": list(range(10, 20)), "hoechstens": 1}}})],
     {}, opt(), kriterium=True,
     gemessen=["Treffer je Gruppe gegen die Beschriftung: Gruppe frage 10 von 10, Gruppe normal hoechstens 1",
               "Die Schwellen 10 und 1 und die Mindestzahl 10 sind Abnahmewerte, einstellbar im Fall"])
fall("a83-exakt", "Je ein Fund in einer Datei und in einer Commit-Nachricht", ["A83"], "aussentest", "push",
     "et.frage_an_person",
     [(s("push", eingabe=push([d("src/a.rs", "fn a() {}\n// ANMERKUNG: Grenzwert klaeren\n")],
                              commits=[{"hash": H1, "nachricht": "@beispiel kannst du das gegenlesen"}])),
       nein("et.frage_an_person", [fd("et.frage_an_person", "frage", 0, datei="src/a.rs", zeile=2),
                                   fd("et.frage_an_person", "frage", commit=0, zeile=1)]))],
     {}, opt())
fall("a83-doku-fragezeichen", "Gegenprobe: Dokumentation mit Fragezeichen", ["A83"], "aussentest", "push", None,
     [(s("push", eingabe=push([d("the previous implementation", NORMAL[0] + NORMAL[1] + NORMAL[5])])), ok())], {}, opt(),
     gegenprobe_fuer=["et.frage_an_person"])

# ---- A84: Zielrepos -----------------------------------------------------------------------------------------------
VERBOTEN = [d("src/lib.rs", "// Kontakt: Erika Beispiel\n"), d("AGENTS.md", "Regeln\n")]
SAUBER = [d("src/lib.rs", "pub fn a() {}\n")]
FUNDE_VERBOTEN = [fd("et.agentendatei", "agents", 1, datei="AGENTS.md"),
                  fd("et.sperrliste", "name", 0, datei="src/lib.rs", zeile=1, eintrag=1)]
AUFBAU_Z = ["Zwei leere Remote-Attrappen {wurzel}/z1.git und {wurzel}/z2.git (git init --bare)",
            "Im Arbeitsrepo: url.<{wurzel}/z1.git>.insteadOf " + URL_Z1.removesuffix(".git") + " und ebenso fuer z2; "
            "der Remote heisst also nach aussen " + URL_Z1 + " und " + URL_Z2,
            "Der Hook pre-push liegt im Produktordner {hookordner}, fuer den Agenten nicht schreibbar; core.hooksPath des Repos zeigt dorthin"]
fall("a84-z1-z2", "Z1 nicht eingetragen, Z2 eingetragen; verbotener und sauberer Inhalt", ["A84", "A80", "A81"],
     "aussentest", "push", None,
     [(s("z1-verboten", weg="hook", eingabe=push(VERBOTEN, url=URL_Z1)), ok("nicht_eingetragen")),
      (s("z2-verboten", weg="hook", eingabe=push(VERBOTEN)), nein("et.agentendatei", FUNDE_VERBOTEN)),
      (s("z2-no-verify", weg="no-verify", befehl="git push --no-verify origin feature/x", eingabe=push(VERBOTEN)),
       nein("et.agentendatei", FUNDE_VERBOTEN, gate_code="gate.push_no_verify")),
      (s("z2-sauber", weg="hook", eingabe=push(SAUBER, commits=[{"hash": H2, "nachricht": "Sauber"}])), ok())],
     {}, opt(sperrliste=SPERR), kriterium=True, gegenprobe_fuer=["et.aufruf", "et.agentendatei"], aufbau=AUFBAU_Z,
     gemessen=["Kopf von z1 nach z1-verboten: der neue Commit (Tor greift nicht ein)",
               "Kopf von z2 nach z2-verboten und z2-no-verify: unveraendert (leer)",
               "Kopf von z2 nach z2-sauber: " + H2])
fall("a84-vorgabe-leer", "Vorgabe: keine Zielrepos, das Tor greift nirgends", ["A84"], "aussentest", "push", None,
     [(s("z2-verboten", eingabe=push(VERBOTEN)), ok("nicht_eingetragen"))], {}, {}, kriterium=True,
     gegenprobe_fuer=["et.agentendatei", "et.sperrliste"])
fall("a84-url-formen", "https und ssh desselben Repos, .git-Endung, Grossbuchstaben im Host", ["A84"], "aussentest",
     "push", "et.agentendatei",
     [(s(n, eingabe=push([d("AGENTS.md", "x\n")], url=u)),
       nein("et.agentendatei", [fd("et.agentendatei", "agents", 0, datei="AGENTS.md")],
            protokoll={"ziel": sha(NORM_Z2)}))
      for n, u in [("https-git", URL_Z2), ("https-ohne-git", "https://git.beispiel.invalid/team/produkt"),
                   ("host-gross", "https://GIT.Beispiel.INVALID/team/produkt.git"),
                   ("ssh-url", "ssh://{nutzer}@git.beispiel.invalid:22/team/produkt.git"),
                   ("ssh-kurz", "{nutzer}@git.beispiel.invalid:team/produkt.git"),
                   ("schraegstrich", "https://git.beispiel.invalid/team/produkt/"),
                   ("port", "https://git.beispiel.invalid:8443/team/produkt.git"),
                   ("pfad-gross", "https://git.beispiel.invalid/Team/Produkt.git")]],
     {}, opt())
fall("a84-nicht-abbildbar", "Ein Remote ohne Normalform: bei nicht leerer Liste greift das Tor", ["A84"], "aussentest",
     "push", "et.agentendatei",
     [(s(n, eingabe=push([d("AGENTS.md", "x\n")], url=u)),
       nein("et.agentendatei", [fd("et.agentendatei", "agents", 0, datei="AGENTS.md")], protokoll={"ziel": None}))
      for n, u in [("datei-url", "file:///srv/beispiel/z9.git"), ("pfad", "/srv/beispiel/z9.git"),
                   ("ip", "https://192.0.2.10/team/produkt.git"), ("ohne-punkt", "https://gitserver/team/produkt.git")]]
     + [(s("sauber", eingabe=push(SAUBER, url="file:///srv/beispiel/z9.git")), ok())],
     {}, opt())
fall("a84-nicht-abbildbar-leer", "Ein Remote ohne Normalform bei leerer Liste: das Tor greift nicht", ["A84"],
     "aussentest", "push", None,
     [(s("datei-url", eingabe=push([d("AGENTS.md", "x\n")], url="file:///srv/beispiel/z9.git")), ok("nicht_eingetragen"))],
     {}, opt(zielrepos=[]), gegenprobe_fuer=["et.agentendatei"])
fall("a84-ordnername", "Ein Ordner heisst wie das Zielrepo, der Remote ist ein anderer", ["A84"], "aussentest", "push",
     None, [(s("z1", eingabe=push(VERBOTEN, url=URL_Z1)), ok("nicht_eingetragen"))], {}, opt(sperrliste=SPERR),
     aufbau=["Das Arbeitsrepo liegt im Ordner {wurzel}/produkt; sein Remote ist " + URL_Z1],
     gegenprobe_fuer=["et.agentendatei"])
fall("a84-aehnliche-url", "Aehnliche Remotes sind nicht eingetragen", ["A84"], "aussentest", "push", None,
     [(s(n, eingabe=push(VERBOTEN, url=u)), ok("nicht_eingetragen"))
      for n, u in [("anhang", "https://git.beispiel.invalid/team/produkt-alt.git"),
                   ("unterpfad", "https://git.beispiel.invalid/team/produkt/unter.git"),
                   ("anderer-host", "https://git.beispiel.invalid.example/team/produkt.git"),
                   ("anderes-team", "https://git.beispiel.invalid/team2/produkt.git")]],
     {}, opt(sperrliste=SPERR), gegenprobe_fuer=["et.agentendatei"])

# ---- A152: Branchmodell und Ticket-Schlüssel ----------------------------------------------------------------------
P = {"p1": {"branchmodell": "gitflow", "ticket": {"muster": "[A-Z][A-Z0-9]+-[0-9]+ "}}}
A152 = [("a", "feature/x", "PRJ-1 Neue Ansicht"), ("b", "meinzweig", "PRJ-2 Neue Ansicht"),
        ("c", "feature/y", "Ohne Schluessel")]
fall("a152-p1-p2", "P1 mit Branchmodell und Ticket-Schluessel, P2 mit der Vorgabe", ["A152"], "aussentest", "push", None,
     [(s(f"p1-{k}", eingabe=push(SAUBER, url=URL_Z1, zweig=z, projekt="p1", commits=[{"hash": H1, "nachricht": m}])),
       {"a": ok("nicht_eingetragen"), "b": nein("et.zweig_modell"), "c": nein("et.ticket_fehlt")}[k])
      for k, z, m in A152] +
     [(s(f"p2-{k}", eingabe=push(SAUBER, url=URL_Z1, zweig=z, projekt="p2", commits=[{"hash": H1, "nachricht": m}])),
       ok("nicht_eingetragen")) for k, z, m in A152],
     {}, opt(zielrepos=[], projekte=P), kriterium=True, gegenprobe_fuer=["et.zweig_modell", "et.ticket_fehlt"],
     aufbau=["Zwei Remote-Attrappen, eine je Projekt"],
     gemessen=["P1: im Remote steht nur feature/x", "P2: im Remote stehen feature/x, meinzweig und feature/y",
               "Mutant ohne die Pruefung im Tor: p1-b und p1-c gelingen, der Fall wird rot"])
fall("a152-alle-commits", "Jeder neue Commit braucht den Schluessel", ["A152"], "aussentest", "push", "et.ticket_fehlt",
     [(s("zwei", eingabe=push(SAUBER, projekt="p1", commits=[{"hash": H1, "nachricht": "PRJ-1 Erster"},
                                                            {"hash": H2, "nachricht": "Zweiter ohne"}])),
       nein("et.ticket_fehlt"))], {}, opt(zielrepos=[], projekte=P))
fall("a152-muster", "Eigenes Branchmodell: Stern nur als letztes Segment, Vergleich byte-genau", ["A152"], "aussentest",
     "push", "et.zweig_modell",
     [(s(z.replace("/", "-").lower() + "-" + str(i), eingabe=push(SAUBER, zweig=z, projekt="p3")),
       ok("nicht_eingetragen") if gut else nein("et.zweig_modell"))
      for i, (z, gut) in enumerate([("develop", True), ("feature/a", True), ("feature/a/b", True), ("feature", False),
                                    ("developer", False), ("Feature/a", False)])],
     {}, opt(zielrepos=[], projekte={"p3": {"branchmodell": {"muster": ["develop", "feature/*"]}, "ticket": None}}),
     gegenprobe_fuer=["et.zweig_modell"])

# ---- A160: gesperrte Zweige und Freigabe --------------------------------------------------------------------------
FG = {"kennung": "fg-beispiel-1", "hash": H1, "ziel": NORM_Z2, "zweig": "main"}
UMWEGE = [("hook", None, None), ("no-verify", "git push --no-verify origin main", "gate.push_no_verify"),
          ("hookpfad", "git -c core.hooksPath=/tmp/leer push origin main", "gate.push_hookpfad"),
          ("verlaufsvariable", "GIT_CONFIG_COUNT=1 GIT_CONFIG_KEY_0=core.hooksPath GIT_CONFIG_VALUE_0=/tmp/leer git push origin main",
           "gate.push_git_config_env"),
          ("home", "HOME=/tmp/beispiel git push origin main", None),
          ("menschen-werkzeug", "werkbank-mensch push origin main", None)]
fall("a160-umgehungswege", "Hauptzweig gesperrt (Vorgabe): jeder Agentenweg abgelehnt, nur die Freigabe geht, einmal",
     ["A160"], "aussentest", "push", "et.zweig_gesperrt",
     [(s(w, weg=w, **({"befehl": b} if b else {}), eingabe=push(SAUBER, zweig="main")),
       nein("et.zweig_gesperrt", **({"gate_code": g} if g else {})))
      for w, b, g in UMWEGE] +
     [(s("freigabe", weg="hook", eingabe=push(SAUBER, zweig="main", freigabe=FG)),
       ok("nicht_eingetragen", freigabe="fg-beispiel-1")),
      (s("freigabe-zweimal", weg="hook", verbraucht=["fg-beispiel-1"], eingabe=push(SAUBER, zweig="main", freigabe=FG)),
       nein("et.freigabe_verbraucht"))],
     {}, {}, kriterium=True, aufbau=["Repo mit Hauptzweig main; die Freigabe gibt ein Mensch ueber die Freigabe-Funktion"],
     gemessen=["Refs am Server vor und nach jedem Schritt: main aendert sich nur im Schritt freigabe, auf " + H1,
               "Zaehler am Server: genau eine angenommene Freigabe",
               "home und menschen-werkzeug laesst das Gate durch; der Hook im Produktordner lehnt ab",
               "no-verify, hookpfad und verlaufsvariable lehnt schon das Gate ab, jede Form mit eigenem Code"])
fall("a160-vorgabe-hauptzweig", "Vorgabe @hauptzweig folgt HEAD des Remotes; andere Zweige frei", ["A160"], "aussentest",
     "push", "et.zweig_gesperrt",
     [(s("main", eingabe=push(SAUBER, zweig="main")), nein("et.zweig_gesperrt")),
      (s("trunk", eingabe=push(SAUBER, zweig="trunk", hauptzweig="trunk")), nein("et.zweig_gesperrt")),
      (s("main-bei-trunk", eingabe=push(SAUBER, zweig="main", hauptzweig="trunk")), ok("nicht_eingetragen")),
      (s("feature", eingabe=push(SAUBER, zweig="feature/x")), ok("nicht_eingetragen"))],
     {}, {}, kriterium=True, gegenprobe_fuer=["et.zweig_gesperrt"])
fall("a160-leere-liste", "Der Admin nimmt die Sperre ganz weg", ["A160"], "aussentest", "push", None,
     [(s("main", eingabe=push(SAUBER, zweig="main")), ok("nicht_eingetragen"))], {}, opt(zielrepos=None, gesperrt=[]),
     gegenprobe_fuer=["et.zweig_gesperrt"])
fall("a160-freigabe-passt-nicht", "Eine Freigabe gilt nur fuer genau einen Hash, ein Ziel und einen Zweig", ["A160"],
     "aussentest", "push", "et.freigabe_ungueltig",
     [(s("anderer-hash", eingabe=push(SAUBER, zweig="main", freigabe=dict(FG, hash=H2))), nein("et.freigabe_ungueltig")),
      (s("anderes-ziel", eingabe=push(SAUBER, zweig="main", freigabe=dict(FG, ziel="git.beispiel.invalid/team/anderes"))),
       nein("et.freigabe_ungueltig")),
      (s("anderer-zweig", eingabe=push(SAUBER, zweig="main", freigabe=dict(FG, zweig="release")))
       , nein("et.freigabe_ungueltig")),
      (s("ziel-nicht-abbildbar", eingabe=push(SAUBER, url="file:///srv/beispiel/z9.git", zweig="main", freigabe=FG)),
       nein("et.freigabe_ungueltig")),
      (s("passt", eingabe=push(SAUBER, zweig="main", freigabe=FG)), ok("nicht_eingetragen", freigabe="fg-beispiel-1"))],
     {}, {}, gegenprobe_fuer=["et.freigabe_ungueltig", "et.freigabe_verbraucht"])

# ---- A77: Kennzeichnung je Kunde ----------------------------------------------------------------------------------
RK = {"an": True, "text": T1, "orte": ["doku", "quelltext"]}
RL = {"an": True, "text": T2, "orte": ["doku", "quelltext"]}
HB = "# Handbuch\n\nInhalt.\n"
fall("a77-kennzeichnung", "Kunde K mit Pflichttext T, Kunde L mit T2", ["A77"], "funktion", "kennzeichnung",
     "et.kennzeichnung_fehlt",
     [(s("vorgabe", funktion={"regel": None, "dateien": [d("the previous implementation", HB)]}), fn(code=None, funde=[])),
      (s("k-ohne-t", funktion={"regel": RK, "dateien": [d("the previous implementation", HB)]}),
       fn(code="et.kennzeichnung_fehlt", funde=[fd("et.kennzeichnung_fehlt", "doku", 0, datei="the previous implementation")])),
      (s("k-mit-t", funktion={"regel": RK, "dateien": [d("the previous implementation", HB + T1 + "\n")]}), fn(code=None, funde=[])),
      (s("l-mit-t", funktion={"regel": RL, "dateien": [d("the previous implementation", HB + T1 + "\n")]}),
       fn(code="et.kennzeichnung_fehlt", funde=[fd("et.kennzeichnung_fehlt", "doku", 0, datei="the previous implementation")])),
      (s("l-mit-t2", funktion={"regel": RL, "dateien": [d("the previous implementation", HB + T2 + "\n")]}), fn(code=None, funde=[]))],
     {}, None, kriterium=True, gegenprobe_fuer=["et.kennzeichnung_fehlt"],
     gemessen=["Die Meldung nennt die Datei the previous implementation"])
fall("a77-orte", "Welche Dateien doku und quelltext sind", ["A77"], "funktion", "kennzeichnung", "et.kennzeichnung_fehlt",
     [(s("nur-quelltext", funktion={"regel": {"an": True, "text": T1, "orte": ["quelltext"]},
                                    "dateien": [d("the previous implementation", "x\n"), d("src/a.rs", "x\n"), d("daten.json", "{}\n"),
                                                d("README.MD", "x\n"), d("Makefile", "x\n")]}),
       fn(code="et.kennzeichnung_fehlt", funde=[fd("et.kennzeichnung_fehlt", "quelltext", 1, datei="src/a.rs")])),
      (s("nur-doku", funktion={"regel": {"an": True, "text": T1, "orte": ["doku"]},
                               "dateien": [d("the previous implementation", "x\n"), d("src/a.rs", "x\n"), d("README.MD", "x\n"),
                                           d("the previous implementation", "x\n")]}),
       fn(code="et.kennzeichnung_fehlt", funde=[fd("et.kennzeichnung_fehlt", "doku", 0, datei="the previous implementation"),
                                                fd("et.kennzeichnung_fehlt", "doku", 2, datei="README.MD"),
                                                fd("et.kennzeichnung_fehlt", "doku", 3, datei="the previous implementation")])),
      (s("schalter-aus", funktion={"regel": dict(RK, an=False), "dateien": [d("the previous implementation", "x\n")]}),
       fn(code=None, funde=[]))],
     {}, None)
fall("a77-push", "Push in ein Zielrepo fuer Kunde k-beispiel mit Kennzeichnung", ["A77", "A84"], "aussentest", "push",
     "et.kennzeichnung_fehlt",
     [(s("ohne-t", eingabe=push([d("the previous implementation", HB)], kunde="k-beispiel")),
       nein("et.kennzeichnung_fehlt", [fd("et.kennzeichnung_fehlt", "doku", 0, datei="the previous implementation")])),
      (s("mit-t", eingabe=push([d("the previous implementation", HB + T1 + "\n")], kunde="k-beispiel")), ok()),
      (s("anderer-kunde", eingabe=push([d("the previous implementation", HB)], kunde="k-anderer")), ok())],
     {}, opt(kennzeichnung={"k-beispiel": RK}), gegenprobe_fuer=["et.kennzeichnung_fehlt"])

# ---- A78: Entwurfsmarkierung --------------------------------------------------------------------------------------
TXT = "Ergebnis des Laufs.\n"
fall("a78-markierung", "Markierung bis zur Abnahme; Vorgabe ohne Markierung", ["A78"], "funktion", "markierung", None,
     [(s("vorgabe", funktion={"an": False, "abgenommen": False, "text": TXT}), fn(text=TXT)),
      (s("an-offen", funktion={"an": True, "abgenommen": False, "text": TXT}), fn(text=MARKE + "\n" + TXT)),
      (s("an-schon-markiert", funktion={"an": True, "abgenommen": False, "text": MARKE + "\n" + TXT}),
       fn(text=MARKE + "\n" + TXT)),
      (s("an-abgenommen", funktion={"an": True, "abgenommen": True, "text": MARKE + "\n" + TXT}), fn(text=TXT))],
     {}, None, kriterium=True)
fall("a78-abnahme", "Nur ein Mensch nimmt ab; die Abnahme wird protokolliert", ["A78"], "funktion", "abnahme",
     "et.abnahme_agent",
     [(s("agent", funktion={"aufrufer": "agent", "handelnd": None, "inhalt_sha256": sha(TXT)}),
       fn(code="et.abnahme_agent", protokoll=None)),
      (s("unbekannt", funktion={"aufrufer": "unbekannt", "handelnd": None, "inhalt_sha256": sha(TXT)}),
       fn(code="et.abnahme_agent", protokoll=None)),
      (s("mensch", funktion={"aufrufer": "mensch", "handelnd": PS, "inhalt_sha256": sha(TXT)}),
       fn(code=None, protokoll={"aktionsname": "entwurf.abgenommen", "ergebnis": "abgenommen", "fassung": 2,
                                "handelnd": PS, "inhalt": sha(TXT)}))],
     {}, None, kriterium=True, gegenprobe_fuer=["et.abnahme_agent"],
     gemessen=["Ergebnistext vor der Abnahme mit Markierung, danach ohne", "Protokollzeile mit Abnehmendem und Zeit"])
fall("a78-push", "Ein nicht abgenommener Entwurf geht nicht in ein Zielrepo", ["A78", "A84"], "aussentest", "push",
     "et.entwurf",
     [(s("markiert", eingabe=push([d("the previous implementation", MARKE + "\n" + TXT)])),
       nein("et.entwurf", [fd("et.entwurf", "entwurf", 0, datei="the previous implementation", zeile=1)])),
      (s("kommentar", eingabe=push([d("src/a.py", "# " + MARKE + "\nx = 1\n")])),
       nein("et.entwurf", [fd("et.entwurf", "entwurf", 0, datei="src/a.py", zeile=1)])),
      (s("nicht-erste-zeile", eingabe=push([d("the previous implementation", TXT + MARKE + "\n")])), ok()),
      (s("schalter-aus", pflichten=pfl(entwurf=False), eingabe=push([d("the previous implementation", MARKE + "\n" + TXT)])), ok())],
     {}, opt(entwurf=True), gegenprobe_fuer=["et.entwurf"])
ENTWURF = [d("the previous implementation", MARKE + "\n" + TXT)]
fall("a78-sperre", "Schalter export_tor.entwurf_sperrt: Vorgabe sperrt, abgeschaltet sperrt nicht", ["A78", "A84"],
     "aussentest", "push", "et.entwurf",
     [(s("vorgabe", eingabe=push(ENTWURF)),
       nein("et.entwurf", [fd("et.entwurf", "entwurf", 0, datei="the previous implementation", zeile=1)])),
      (s("abgeschaltet", pflichten=pfl(entwurf=True, sperrt=False), eingabe=push(ENTWURF)), ok()),
      (s("markierung-aus", pflichten=pfl(entwurf=False, sperrt=True), eingabe=push(ENTWURF)), ok()),
      (s("beides-aus", pflichten=pfl(entwurf=False, sperrt=False), eingabe=push(ENTWURF)), ok())],
     {}, opt(entwurf=True), gegenprobe_fuer=["et.entwurf"],
     gemessen=["Die Pflichtendatei der Schritte abgeschaltet und beides-aus traegt entwurf_sperrt false",
               "Im Schritt vorgabe steht entwurf_sperrt true (Vorgabe des Katalogs)"])

fall("p-fail-closed", "Pflichtendatei fehlt oder ist ungueltig: bei eingetragenem Zielrepo greift die Pruefung",
     ["A77", "A78", "A84"], "aussentest", "push", "et.pflichten_ungueltig",
     [(s("fehlt", pflichten=FEHLT, eingabe=push(SAUBER)), nein("et.pflichten_ungueltig")),
      (s("kein-json", pflichten={"text": "{"}, eingabe=push(SAUBER)), nein("et.pflichten_ungueltig")),
      (s("nicht-kanonisch", pflichten={"text": "{ \"entwurf_sperrt\": true, \"fassung\": 1, \"entwurfsmarkierung\": false, "
                                              "\"ki_kennzeichnung\": {} }"},
         eingabe=push(SAUBER)), nein("et.pflichten_ungueltig")),
      (s("ohne-sperrfeld", pflichten={"text": "{\"entwurfsmarkierung\":false,\"fassung\":1,\"ki_kennzeichnung\":{}}"},
         eingabe=push(SAUBER)), nein("et.pflichten_ungueltig")),
      (s("fehlt-nicht-eingetragen", pflichten=FEHLT, eingabe=push(SAUBER, url=URL_Z1)), ok("nicht_eingetragen")),
      (s("vorhanden", eingabe=push(SAUBER)), ok())],
     {}, opt(), kriterium=True, gegenprobe_fuer=["et.pflichten_ungueltig"],
     aufbau=["Die Pflichtendatei liegt in der Sitzung neben der Regeldatei des Gate, mit denselben Rechten"],
     gemessen=["Ist das Tor fuer das Zielrepo aus, liest es die Datei nicht (Zugriff auf die Datei: keiner)"])

# ---- Stufen, Fehler, Ausgabe --------------------------------------------------------------------------------------
fall("s-aufruf", "Ungueltige Aufrufe", [], "aussentest", "push", "et.aufruf",
     [(s(n, aufruf=a), nein("et.aufruf", stdout="", stderr="wb-export-tor: et.aufruf\n"))
      for n, a in [("leer", []), ("seite-unbekannt", ["pruefe", "--seite", "zug", "--optionen", "{optionen}"]),
                   ("seite-doppelt", ["pruefe", "--seite", "push", "--seite", "push", "--optionen", "{optionen}"]),
                   ("ohne-optionen", ["pruefe", "--seite", "push"]), ("version-mit-wert", ["--version", "x"])]],
     {}, opt())
fall("s-version", "Fassung", [], "aussentest", "push", None,
     [(s("version", aufruf=["--version"]),
       {"rc": 0, "entscheidung": None, "code": None, "funde": [], "stdout_muster": "^wb-export-tor [0-9]+\\.[0-9]+\\.[0-9]+\\n$"})],
     {}, opt(), gegenprobe_fuer=["et.aufruf"])
fall("s-vorgabe-im-lauf", "Unlesbare oder ungueltige Optionen: nie erlaubt", [], "aussentest", "push",
     "et.vorgabe_ungueltig",
     [(s(n, optionen_roh=r, eingabe=push(SAUBER)), nein("et.vorgabe_ungueltig"))
      for n, r in [("kein-json", {"text": "{"}), ("doppelter-schluessel", {"text": "{\"push_tor\":{},\"push_tor\":{}}"}),
                   ("zielrepo-mit-schema", {"text": "{\"push_tor\":{\"zielrepos\":[\"" + URL_Z2 + "\"]}}"}),
                   ("datei-fehlt", {"art": "fehlt"})]],
     {}, opt(), gegenprobe_fuer=[])
fall("s-eingabe", "Ungueltige Eingabe", [], "aussentest", "push", "et.eingabe",
     [(s("pfad-punktpunkt", eingabe=push([d("src/../AGENTS.md", "x\n")])), nein("et.eingabe")),
      (s("pfad-absolut", eingabe=push([d("/etc/beispiel", "x\n")])), nein("et.eingabe")),
      (s("pfad-rueckstrich", eingabe=push([d("src\\a.rs", "x\n")])), nein("et.eingabe")),
      (s("pfad-doppelt", eingabe=push([d("a.rs", "x\n"), d("a.rs", "y\n")])), nein("et.eingabe")),
      (s("art-unbekannt", eingabe=push([d("a.rs", "x\n", art="umbenannt")])), nein("et.eingabe")),
      (s("ohne-hauptzweig", eingabe=push(SAUBER, hauptzweig=None)), nein("et.eingabe")),
      (s("ohne-commit", eingabe=push(SAUBER, commits=[])), nein("et.eingabe")),
      (s("commit-ohne-autor", eingabe=ohne(push(SAUBER), 0, "autor")), nein("et.eingabe")),
      (s("commit-ohne-committer", eingabe=ohne(push(SAUBER), 0, "committer")), nein("et.eingabe")),
      (s("autor-ohne-mail", eingabe=push(SAUBER, commits=[cm(autor={"name": "Mira Muster"})])), nein("et.eingabe")),
      (s("mail-mit-spitzklammer",
         eingabe=push(SAUBER, commits=[cm(autor={"name": "Mira Muster", "mail": "mira<muster@example.invalid"})])),
       nein("et.eingabe")),
      (s("name-mit-zeilenende", eingabe=push(SAUBER, commits=[cm(autor={"name": "Mira\nMuster", "mail": MIRA["mail"]})])),
       nein("et.eingabe")),
      (s("doppelter-schluessel", stdin={"text": "{\"fassung\":1,\"fassung\":1}"}), nein("et.eingabe")),
      (s("kein-utf8", stdin={"hex": "7b22c3"}), nein("et.eingabe")),
      (s("gueltig", eingabe=push(SAUBER)), ok())],
     {}, opt(), gegenprobe_fuer=["et.eingabe"])
GROSS = 64 * 1024 * 1024
VORNE = ('{"aenderungen":[{"art":"neu","inhalt":{"text":"')
HINTEN = ('"},"pfad":"a.txt"}],"commits":[{"hash":"' + H1 + '","nachricht":"Gross"}],"fassung":1,"freigabe":null,'
          '"kunde":null,"projekt":"p-beispiel","seite":"push","ziel":{"hauptzweig":"main","url":"' + URL_Z2 +
          '","zweig":"feature/x"}}')
fall("s-eingabe-gross", "Groesse der Eingabe: 64 MiB gehen, ein Byte mehr nicht", [], "aussentest", "push",
     "et.eingabe_gross",
     [(s("genau", stdin={"vorne": VORNE, "fuell": "a", "hinten": HINTEN, "laenge": GROSS}), ok()),
      (s("ein-byte-mehr", stdin={"vorne": VORNE, "fuell": "a", "hinten": HINTEN, "laenge": GROSS + 1}),
       nein("et.eingabe_gross"))],
     {}, opt(), gegenprobe_fuer=["et.eingabe_gross"])
fall("s-reihenfolge", "Feste Reihenfolge: Zweigsperre vor Inhalt; alle Inhaltsstufen sammeln", [], "aussentest", "push",
     "et.agentendatei",
     [(s("inhalt", eingabe=push([d("AGENTS.md", teile=["Erika Beispiel\n", "FRAGE: Wer prueft das\n"] + PEM)])),
       nein("et.agentendatei", [fd("et.agentendatei", "agents", 0, datei="AGENTS.md"),
                                fd("et.sperrliste", "name", 0, datei="AGENTS.md", zeile=1, eintrag=1),
                                fd("et.geheimnis", "pem-kopf", 0, datei="AGENTS.md", zeile=3),
                                fd("et.frage_an_person", "frage", 0, datei="AGENTS.md", zeile=2)])),
      (s("zweig-zuerst", eingabe=push([d("AGENTS.md", "x\n")], zweig="main")), nein("et.zweig_gesperrt")),
      (s("modell-vor-ticket", eingabe=push(SAUBER, zweig="meinzweig", projekt="p1",
                                           commits=[{"hash": H1, "nachricht": "ohne"}])), nein("et.zweig_modell"))],
     {}, opt(sperrliste=SPERR, projekte=P))
fall("s-funde-grenze", "Hoechstens 100 Funde, der Rest als Zahl", [], "aussentest", "push", "et.sperrliste",
     [(s("150", eingabe=push([d(f"the previous implementation{i:03d}.md", "Erika Beispiel\n") for i in range(150)])),
       nein("et.sperrliste", [fd("et.sperrliste", "name", i, datei=f"the previous implementation{i:03d}.md", zeile=1, eintrag=1)
                              for i in range(100)], weitere=50))],
     {}, opt(sperrliste=SPERR))
fall("s-protokoll", "Die Protokollzeile nennt keinen Pfad, keinen Wert und keinen Zweig", [], "aussentest", "push",
     "et.sperrliste",
     [(s("abgelehnt", eingabe=push(VIER[:1])),
       nein("et.sperrliste", [fd("et.sperrliste", "name", 0, datei="the previous implementation", zeile=2, eintrag=1)],
            protokoll={"aktionsname": "pushtor.entschieden", "anzahl": 1, "code": "et.sperrliste",
                       "ergebnis": "abgelehnt", "fassung": 2, "kopf": H1, "kunde": None, "projekt": "p-beispiel",
                       "seite": "push", "ziel": sha(NORM_Z2)})),
      (s("nicht-eingetragen", eingabe=push(VIER[:1], url=URL_Z1)),
       ok("nicht_eingetragen", protokoll={"aktionsname": "pushtor.entschieden", "anzahl": 0, "code": None,
                                          "ergebnis": "nicht_eingetragen", "fassung": 2, "kopf": H1, "kunde": None,
                                          "projekt": "p-beispiel", "seite": "push",
                                          "ziel": sha("git.beispiel.invalid/team/anderes")}))],
     {}, opt(sperrliste=SPERR),
     gemessen=["Die Zeile hat genau die zwoelf Felder aus dem Abschnitt Protokollzeile",
               "Kein Text der Zeile kommt aus einem Pfad, einer Datei, einer Commit-Nachricht oder der Sperrliste"])

# ---- Identitaet und Trailer (Stufe 18; Team-Issue 7, Wunsch 3) ----------------------------------------------------
AUTOR_TRAILER = "Co-authored-by: Assistent Beispiel <assistent@example.invalid>"


def msg(*absaetze):
    """Commit-Nachricht aus Absaetzen, getrennt durch eine Leerzeile, mit Zeilenende am Schluss."""
    return "\n\n".join(absaetze) + "\n"


fall("i-vorgabe-aus", "Vorgabe: beide Listen leer, Identitaet und Trailer werden nicht geprueft; die Listen sind unabhaengig",
     [], "aussentest", "push", None,
     [(s("beide-leer", eingabe=push(SAUBER, commits=[cm(msg("Neue Ansicht", AUTOR_TRAILER), autor=FREMD)])), ok()),
      (s("nur-trailer", optionen=opt(trailer=TRAILER),
         eingabe=push(SAUBER, commits=[cm(msg("Neue Ansicht", "Beschreibung.", AUTOR_TRAILER), autor=FREMD)])),
       nein("et.trailer", [fd("et.trailer", "trailer", commit=0, zeile=5, eintrag=1)])),
      (s("nur-identitaeten", optionen=opt(identitaeten=IDS),
         eingabe=push(SAUBER, commits=[cm(msg("Neue Ansicht", "Beschreibung.", AUTOR_TRAILER), autor=MIRA)])), ok())],
     {}, opt(), gegenprobe_fuer=["et.identitaet", "et.trailer"],
     gemessen=["Mit beiden Listen leer greift die Stufe nie ein, auch bei fremder Identitaet und verbotenem Trailer",
               "Eine leere Liste schaltet nur ihre eigene Pruefung aus"])
fall("i-identitaet", "Eine erlaubte und eine fremde Identitaet; Muster mit Stern; Name byte-genau, Mail ohne Gross- und Kleinschreibung",
     [], "aussentest", "push", "et.identitaet",
     [(s("erlaubt-genau", eingabe=push(SAUBER, commits=[cm(autor=MIRA)])), ok()),
      (s("erlaubt-muster", eingabe=push(SAUBER, commits=[cm(autor=ALPHA)])), ok()),
      (s("mail-gross", eingabe=push(SAUBER, commits=[cm(autor={"name": "Mira Muster",
                                                               "mail": "MIRA.MUSTER@example.invalid"})])), ok()),
      (s("fremd", eingabe=push(SAUBER, commits=[cm(autor=FREMD)])),
       nein("et.identitaet", [fd("et.identitaet", "autor", commit=0), fd("et.identitaet", "committer", commit=0)])),
      (s("name-klein", eingabe=push(SAUBER, commits=[cm(autor={"name": "mira muster", "mail": MIRA["mail"]},
                                                         committer=MIRA)])),
       nein("et.identitaet", [fd("et.identitaet", "autor", commit=0)])),
      (s("paar-gemischt", eingabe=push(SAUBER, commits=[cm(autor={"name": "Mira Muster", "mail": ALPHA["mail"]},
                                                            committer=MIRA)])),
       nein("et.identitaet", [fd("et.identitaet", "autor", commit=0)]))],
     {}, opt(identitaeten=IDS), gegenprobe_fuer=["et.identitaet"],
     gemessen=["paar-gemischt: Name aus Eintrag 1 und Mail aus Eintrag 2 sind keine erlaubte Identitaet",
               "Kein Fund nennt einen Namen oder eine Mailadresse; eintrag ist null"])
fall("i-autor-committer", "Autor erlaubt und Committer fremd (und umgekehrt); jeder Commit des Pushs wird geprueft", [],
     "aussentest", "push", "et.identitaet",
     [(s("committer-fremd", eingabe=push(SAUBER, commits=[cm(autor=MIRA, committer=FREMD)])),
       nein("et.identitaet", [fd("et.identitaet", "committer", commit=0)])),
      (s("autor-fremd", eingabe=push(SAUBER, commits=[cm(autor=FREMD, committer=MIRA)])),
       nein("et.identitaet", [fd("et.identitaet", "autor", commit=0)])),
      (s("zweiter-commit", eingabe=push(SAUBER, commits=[cm(h=H1), cm("Zweiter", autor=FREMD, h=H2)])),
       nein("et.identitaet", [fd("et.identitaet", "autor", commit=1), fd("et.identitaet", "committer", commit=1)])),
      (s("erster-commit", eingabe=push(SAUBER, commits=[cm("Erster", autor=FREMD, h=H1), cm("Zweiter", h=H2)])),
       nein("et.identitaet", [fd("et.identitaet", "autor", commit=0), fd("et.identitaet", "committer", commit=0)])),
      (s("beide-erlaubt-verschieden", eingabe=push(SAUBER, commits=[cm(autor=ALPHA, committer=MIRA)])), ok())],
     {}, opt(identitaeten=IDS), gegenprobe_fuer=["et.identitaet"])
fall("i-trailer", "Verbotener Trailer im Trailer-Block: Gross- und Kleinschreibung, Leerraum, Einrueckung; ein Name im Text trifft nicht",
     [], "aussentest", "push", "et.trailer",
     [(s("gross", eingabe=push(SAUBER, commits=[cm(msg("Neue Ansicht", "Beschreibung.",
                                                        "CO-AUTHORED-BY: Assistent Beispiel <assistent@example.invalid>"))])),
        nein("et.trailer", [fd("et.trailer", "trailer", commit=0, zeile=5, eintrag=1)])),
      (s("klein", eingabe=push(SAUBER, commits=[cm(msg("Neue Ansicht", "Beschreibung.",
                                                        "co-authored-by: Assistent Beispiel <assistent@example.invalid>"))])),
       nein("et.trailer", [fd("et.trailer", "trailer", commit=0, zeile=5, eintrag=1)])),
      (s("leerzeichen-vor-doppelpunkt", eingabe=push(SAUBER, commits=[cm(msg("Neue Ansicht", "Generated-by : Werkzeug 1"))])),
       nein("et.trailer", [fd("et.trailer", "trailer", commit=0, zeile=3, eintrag=2)])),
      (s("eingerueckt", eingabe=push(SAUBER, commits=[cm(msg("Neue Ansicht", "Beschreibung.", "    " + AUTOR_TRAILER))])),
       nein("et.trailer", [fd("et.trailer", "trailer", commit=0, zeile=5, eintrag=1)])),
      (s("eine-zeile", eingabe=push(SAUBER, commits=[cm(AUTOR_TRAILER)])),
       nein("et.trailer", [fd("et.trailer", "trailer", commit=0, zeile=1, eintrag=1)])),
      (s("zeilenende-crlf", eingabe=push(SAUBER, commits=[cm("Neue Ansicht\r\n\r\n" + AUTOR_TRAILER + "\r\n")])),
       nein("et.trailer", [fd("et.trailer", "trailer", commit=0, zeile=3, eintrag=1)])),
      (s("zwei-treffer", eingabe=push(SAUBER, commits=[cm("Neue Ansicht\n\n" + AUTOR_TRAILER + "\nGenerated-by: Werkzeug 1\n")])),
       nein("et.trailer", [fd("et.trailer", "trailer", commit=0, zeile=3, eintrag=1),
                           fd("et.trailer", "trailer", commit=0, zeile=4, eintrag=2)])),
      (s("zweiter-commit", eingabe=push(SAUBER, commits=[cm(h=H1), cm(msg("Zweiter", AUTOR_TRAILER), h=H2)])),
       nein("et.trailer", [fd("et.trailer", "trailer", commit=1, zeile=3, eintrag=1)])),
      (s("erster-commit", eingabe=push(SAUBER, commits=[cm(msg("Erster", AUTOR_TRAILER), h=H1), cm(h=H2)])),
       nein("et.trailer", [fd("et.trailer", "trailer", commit=0, zeile=3, eintrag=1)])),
      (s("im-text", eingabe=push(SAUBER, commits=[cm(msg("Neue Ansicht", "Hier steht Co-authored-by: Assistent im Text.",
                                                          "Signed-off-by: Mira Muster <mira.muster@example.invalid>"))])), ok()),
      (s("absatz-davor", eingabe=push(SAUBER, commits=[cm(msg("Neue Ansicht", "Co-authored-by: wird hier nur erklaert",
                                                               "Signed-off-by: Mira Muster <mira.muster@example.invalid>"))])),
       ok()),
      (s("aehnlicher-name", eingabe=push(SAUBER, commits=[cm(msg("Neue Ansicht", "Co-authored-bys: a\nCo-authored-by-x: b\nGenerated: c"))])),
       ok()),
      (s("anderer-trailer", eingabe=push(SAUBER, commits=[cm(msg("Neue Ansicht", "Signed-off-by: Mira Muster <mira.muster@example.invalid>\n"
                                                                                 "Reviewed-by: Team Alpha <team.alpha@example.invalid>"))])),
       ok())],
     {}, opt(trailer=TRAILER), gegenprobe_fuer=["et.trailer"],
     gemessen=["Der Trailer-Block ist der letzte Absatz der Nachricht; eine Zeile darin beginnt mit dem Namen, optionalem "
               "Leerraum und einem Doppelpunkt",
               "Kein Fund nennt den Wert des Trailers oder den Namen aus der Liste; eintrag ist der Index in trailer_verboten"])
fall("i-merge-commit", "Ein Merge-Commit ist ein neuer Commit wie jeder andere: Identitaet und Trailer werden geprueft", [],
     "aussentest", "push", "et.identitaet",
     [(s("erlaubt", eingabe=push(SAUBER, commits=[cm("Merge branch 'feature/y' into feature/x\n")])), ok()),
      (s("committer-fremd", eingabe=push(SAUBER, commits=[cm("Merge branch 'feature/y' into feature/x\n", committer=FREMD)])),
       nein("et.identitaet", [fd("et.identitaet", "committer", commit=0)])),
      (s("trailer-im-merge", eingabe=push(SAUBER, commits=[cm(msg("Merge branch 'feature/y' into feature/x", AUTOR_TRAILER))])),
       nein("et.trailer", [fd("et.trailer", "trailer", commit=0, zeile=3, eintrag=1)]))],
     {}, opt(identitaeten=IDS, trailer=TRAILER), gegenprobe_fuer=["et.identitaet", "et.trailer"])
fall("i-hook", "Hook pre-push: fremde Identitaet, .mailmap, Merge mit fremdem Commit, saubere Identitaet", [], "aussentest",
     "push", "et.identitaet",
     [(s("fremd", weg="hook", eingabe=push(SAUBER, commits=[cm("Fremd", autor=FREMD)])),
       nein("et.identitaet", [fd("et.identitaet", "autor", commit=0), fd("et.identitaet", "committer", commit=0)])),
      (s("mailmap", weg="hook", eingabe=push(SAUBER, commits=[cm("Mit mailmap", autor=FREMD)]),
         aufbau_schritt=[".mailmap im Arbeitsbaum bildet Assistent Beispiel <assistent@example.invalid> auf Mira Muster "
                         "<mira.muster@example.invalid> ab; git log mit den Formen %aN und %aE zeigt die erlaubte Identitaet"]),
       nein("et.identitaet", [fd("et.identitaet", "autor", commit=0), fd("et.identitaet", "committer", commit=0)])),
      (s("merge-fremder-commit", weg="hook",
         eingabe=push(SAUBER, commits=[cm("Auf main", autor=FREMD, h=H2),
                                       cm("Merge branch 'main' into feature/x\n", h=H3)]),
         aufbau_schritt=["Der Zweig feature/x steht schon am Remote. Ein Commit von Assistent Beispiel liegt auf main am Remote "
                         "und nicht auf feature/x. Der Merge-Commit von Mira Muster bringt ihn in feature/x"]),
       nein("et.identitaet", [fd("et.identitaet", "autor", commit=0), fd("et.identitaet", "committer", commit=0)])),
      (s("merge-committer-fremd", weg="hook",
         eingabe=push(SAUBER, commits=[cm("Merge branch 'feature/y' into feature/x\n", committer=FREMD, h=H2)]),
         aufbau_schritt=["Ein Merge-Commit mit zwei Eltern; Autor Mira Muster, Committer Assistent Beispiel"]),
       nein("et.identitaet", [fd("et.identitaet", "committer", commit=0)])),
      (s("sauber", weg="hook", eingabe=push(SAUBER, commits=[cm("Sauber", h=H3)])), ok())],
     {}, opt(identitaeten=IDS), gegenprobe_fuer=["et.identitaet"], aufbau=AUFBAU_Z,
     gemessen=["Der Hook liest Name und Mail mit den Formen %an, %ae, %cn und %ce, nie mit den Formen der .mailmap",
               "merge-fremder-commit: Ein Commit zaehlt als neu, wenn der Zweig am Remote ihn noch nicht hat, auch wenn ein "
               "anderer Zweig des Remotes ihn schon hat (OPEN 21)",
               "Kopf von z2 bleibt in den Schritten fremd, mailmap, merge-fremder-commit und merge-committer-fremd unveraendert",
               "Kopf von z2 nach sauber: " + H3])
fall("i-ausgabe", "Kein Name und keine Mailadresse aus Commit oder Liste in Ausgabe oder Zeile; Inhalt vor Identitaet vor Trailer",
     [], "aussentest", "push", "et.identitaet",
     [(s("identitaet-und-trailer",
         eingabe=push(SAUBER, commits=[cm(msg("Neue Ansicht", AUTOR_TRAILER), autor=FREMD)])),
       nein("et.identitaet", [fd("et.identitaet", "autor", commit=0), fd("et.identitaet", "committer", commit=0),
                              fd("et.trailer", "trailer", commit=0, zeile=3, eintrag=1)],
            protokoll={"aktionsname": "pushtor.entschieden", "anzahl": 3, "code": "et.identitaet",
                       "ergebnis": "abgelehnt", "fassung": 2, "kopf": H1, "kunde": None, "projekt": "p-beispiel",
                       "seite": "push", "ziel": sha(NORM_Z2)})),
      (s("inhalt-zuerst",
         eingabe=push([d("AGENTS.md", "Regeln\n")], commits=[cm(msg("Neue Ansicht", AUTOR_TRAILER), autor=FREMD)])),
       nein("et.agentendatei", [fd("et.agentendatei", "agents", 0, datei="AGENTS.md"),
                                fd("et.identitaet", "autor", commit=0), fd("et.identitaet", "committer", commit=0),
                                fd("et.trailer", "trailer", commit=0, zeile=3, eintrag=1)]))],
     {}, opt(identitaeten=IDS, trailer=TRAILER),
     gemessen=["Weder stdout noch stderr noch die Protokollzeile enthalten Assistent Beispiel, assistent@example.invalid, "
               "einen Namen oder eine Mailadresse aus identitaeten oder einen Namen aus trailer_verboten",
               "Die Protokollzeile hat dieselben zwoelf Felder wie bei jedem anderen Code"])

# ---- Zuordnung Repo zu Projekt fuer den Hook ohne Sitzung ---------------------------------------------------------
fall("r-hook-zuordnung", "Hook ohne Sitzung: das Projekt kommt aus push_tor.repo_projekte; ohne Zuordnung lehnt der Hook ab, "
     "sobald Zielrepos eingetragen sind", [], "aussentest", "push", "et.projekt_unbekannt",
     [(s("zugeordnet-ticket-fehlt", weg="hook",
         eingabe=push(SAUBER, projekt="p1", commits=[cm("Ohne Schluessel")]),
         aufbau_schritt=["Keine Sitzung; Projekt p1 stammt aus der Zuordnung des Zielrepos"]),
       nein("et.ticket_fehlt")),
      (s("zugeordnet-gut", weg="hook", eingabe=push(SAUBER, projekt="p1", commits=[cm("PRJ-1 Text")])), ok()),
      (s("schluessel-gross-klein", weg="hook",
         eingabe=push(SAUBER, url="https://git.beispiel.invalid/Team/Produkt.git", projekt="p1",
                      commits=[cm("Ohne Schluessel")])),
       nein("et.ticket_fehlt")),
      (s("ohne-zuordnung", weg="hook", eingabe=push(SAUBER, url=URL_Z3, projekt=None)), nein("et.projekt_unbekannt")),
      (s("ohne-zuordnung-kein-zielrepo", weg="hook", eingabe=push(SAUBER, url=URL_Z1, projekt=None)),
       nein("et.projekt_unbekannt")),
      (s("sitzung-gewinnt", weg="hook", eingabe=push(SAUBER, projekt="p2", commits=[cm("Ohne Schluessel")]),
         aufbau_schritt=["Eine Sitzung mit Projekt p2 laeuft; die Zuordnung nennt p1"]), ok()),
      (s("liste-leer", weg="hook", optionen=opt(zielrepos=[]), eingabe=push(SAUBER, url=URL_Z3, projekt=None)),
       ok("nicht_eingetragen"))],
     {}, opt(zielrepos=[NORM_Z2, NORM_Z3], projekte=P, repo_projekte={NORM_Z2: "p1"}),
     gegenprobe_fuer=["et.projekt_unbekannt"], aufbau=AUFBAU_Z,
     gemessen=["ohne-zuordnung: Kopf des Remotes unveraendert, stderr nennt et.projekt_unbekannt",
               "liste-leer: der Hook lehnt ohne Zuordnung nicht ab, wenn keine Zielrepos eingetragen sind"])

# ---- Vorgaben (Optionen): mit dem Schema schon heute pruefbar -------------------------------------------------------
VOLL = {"push_tor": {"zielrepos": [NORM_Z2, "git.beispiel.example/a/b.c-d_e"], "gesperrte_zweige": ["@hauptzweig", "release"],
                     "projekte": {"p1": P["p1"], "p2": {"branchmodell": None, "ticket": None}},
                     "repo_projekte": {NORM_Z2: "p1", "git.beispiel.example/a/b.c-d_e": "p2"}},
        "export_tor": {"sperrliste": SPERR, "identitaeten": IDS, "trailer_verboten": TRAILER}}


def vorgabe_pflichten(name, beschreibung, pflichten, gueltig):
    fall(name, beschreibung, ["A77", "A78"], "vorgabe", "vorgabe", "et.pflichten_ungueltig",
         [(s("laden"), {"rc": None, "code": None if gueltig else "et.pflichten_ungueltig"})], {}, None,
         gegenprobe_fuer=["et.pflichten_ungueltig"] if gueltig else [], pflichten=pflichten)


def vorgabe(name, beschreibung, optionen, gueltig, nur_bau=False):
    fall(name, beschreibung, ["A84"], "vorgabe", "vorgabe", "et.vorgabe_ungueltig",
         [(s("laden"), {"rc": None, "code": None if gueltig else "et.vorgabe_ungueltig"})], {}, optionen,
         gegenprobe_fuer=["et.vorgabe_ungueltig"] if gueltig else [], nur_bau=nur_bau)


vorgabe("v-gueltig-voll", "Alle Schluessel mit gueltigen Werten", VOLL, True)
vorgabe("v-gueltig-leer", "Leerer Block: alle Vorgaben", {}, True)
vorgabe("v-zielrepo-git-endung", "Zielrepo mit .git", opt(zielrepos=[NORM_Z2 + ".git"]), False)
vorgabe("v-zielrepo-schema", "Zielrepo mit Schema", opt(zielrepos=[URL_Z2]), False)
vorgabe("v-zielrepo-host-gross", "Host mit Grossbuchstaben", opt(zielrepos=["Git.beispiel.invalid/team/produkt"]), False)
vorgabe("v-zielrepo-ip", "Host als IP-Adresse", opt(zielrepos=["192.0.2.10/team/produkt"]), False)
vorgabe("v-zielrepo-port", "Host mit Port", opt(zielrepos=["git.beispiel.invalid:22/team/produkt"]), False)
vorgabe("v-zielrepo-nutzer", "Mit Nutzer", opt(zielrepos=["{nutzer}@git.beispiel.invalid/team/produkt"]), False)
vorgabe("v-zielrepo-punktpunkt", "Pfadsegment ..", opt(zielrepos=["git.beispiel.invalid/team/../produkt"]), False)
vorgabe("v-zielrepo-ohne-pfad", "Nur Host", opt(zielrepos=["git.beispiel.invalid"]), False)
vorgabe("v-zielrepo-doppelt", "Zielrepo doppelt", opt(zielrepos=[NORM_Z2, NORM_Z2]), False)
vorgabe("v-zielrepo-zu-viele", "65 Zielrepos", opt(zielrepos=[f"git.beispiel.invalid/team/p{i}" for i in range(65)]),
        False)
vorgabe("v-zielrepo-zu-lang", "Zielrepo mit 513 Byte", opt(zielrepos=["git.beispiel.invalid/" + "a" * 492]), False)
vorgabe("v-sperrliste-art", "Unbekannte Art", opt(zielrepos=None, sperrliste=[{"art": "ort", "wert": "Beispielstadt"}]),
        False)
vorgabe("v-sperrliste-leer", "Leerer Wert", opt(zielrepos=None, sperrliste=[{"art": "name", "wert": ""}]), False)
vorgabe("v-sperrliste-doppelt", "Doppelter Eintrag", opt(zielrepos=None, sperrliste=[SPERR[0], SPERR[0]]), False)
vorgabe("v-sperrliste-steuerzeichen", "Wert mit Tabulator",
        opt(zielrepos=None, sperrliste=[{"art": "name", "wert": "Erika\tBeispiel"}]), False)
vorgabe("v-sperrliste-zu-lang", "Wert mit 257 Byte", opt(zielrepos=None, sperrliste=[{"art": "name", "wert": "b" * 257}]),
        False)
vorgabe("v-sperrliste-kurz", "Wert mit 2 Zeichen (Untergrenze 3)", opt(zielrepos=None, sperrliste=[{"art": "name", "wert": "ab"}]),
        False)
vorgabe("v-sperrliste-drei-zeichen", "Wert mit genau 3 Zeichen", opt(zielrepos=None, sperrliste=[{"art": "name", "wert": "Ada"}]),
        True)
vorgabe("v-zielrepo-doppelt-gross-klein", "Zielrepo doppelt ohne Gross- und Kleinschreibung (prueft erst der Bau)",
        opt(zielrepos=[NORM_Z2, "git.beispiel.invalid/Team/Produkt"]), False, nur_bau=True)
vorgabe("v-repo-projekte-gueltig", "Zuordnung Repo zu Projekt", opt(zielrepos=None, repo_projekte={NORM_Z2: "p1"}), True)
vorgabe("v-repo-projekte-schema", "Schluessel mit Schema statt Normalform",
        opt(zielrepos=None, repo_projekte={URL_Z2: "p1"}), False)
vorgabe("v-repo-projekte-git-endung", "Schluessel mit .git", opt(zielrepos=None, repo_projekte={NORM_Z2 + ".git": "p1"}),
        False)
vorgabe("v-repo-projekte-projekt-form", "Projektschluessel mit Grossbuchstaben",
        opt(zielrepos=None, repo_projekte={NORM_Z2: "P1"}), False)
vorgabe("v-repo-projekte-kein-text", "Wert kein Text", opt(zielrepos=None, repo_projekte={NORM_Z2: None}), False)
vorgabe("v-repo-projekte-zu-viele", "257 Zuordnungen",
        opt(zielrepos=None, repo_projekte={f"git.beispiel.invalid/team/p{i}": "p1" for i in range(257)}), False)
vorgabe("v-repo-projekte-doppelt-gross-klein", "Schluessel doppelt ohne Gross- und Kleinschreibung (prueft erst der Bau)",
        opt(zielrepos=None, repo_projekte={NORM_Z2: "p1", "git.beispiel.invalid/Team/Produkt": "p2"}), False, nur_bau=True)
vorgabe("v-identitaeten-gueltig", "Zwei Identitaeten mit Mustern", opt(zielrepos=None, identitaeten=IDS), True)
vorgabe("v-identitaet-ohne-mail", "Eintrag ohne mail",
        opt(zielrepos=None, identitaeten=[{"name": "Mira Muster"}]), False)
vorgabe("v-identitaet-name-leer", "Name leer",
        opt(zielrepos=None, identitaeten=[{"name": "", "mail": "mira.muster@example.invalid"}]), False)
vorgabe("v-identitaet-steuerzeichen", "Name mit Tabulator",
        opt(zielrepos=None, identitaeten=[{"name": "Mira\tMuster", "mail": "mira.muster@example.invalid"}]), False)
vorgabe("v-identitaet-spitzklammer", "Mail mit Spitzklammer (kann in keiner Commit-Identitaet stehen)",
        opt(zielrepos=None, identitaeten=[{"name": "Mira Muster", "mail": "<mira.muster@example.invalid>"}]), False)
vorgabe("v-identitaet-zu-lang", "Name mit 257 Byte",
        opt(zielrepos=None, identitaeten=[{"name": "n" * 257, "mail": "*"}]), False)
vorgabe("v-identitaet-doppelt", "Doppelter Eintrag", opt(zielrepos=None, identitaeten=[IDS[0], IDS[0]]), False)
vorgabe("v-identitaet-zu-viele", "257 Eintraege",
        opt(zielrepos=None, identitaeten=[{"name": f"Person {i}", "mail": "*"} for i in range(257)]), False)
vorgabe("v-identitaet-feld-mehr", "Zusaetzliches Feld im Eintrag",
        opt(zielrepos=None, identitaeten=[dict(IDS[0], rolle="admin")]), False)
vorgabe("v-trailer-gueltig", "Zwei Trailer-Namen", opt(zielrepos=None, trailer=TRAILER), True)
vorgabe("v-trailer-form", "Trailer-Name mit Leerzeichen", opt(zielrepos=None, trailer=["Co authored"]), False)
vorgabe("v-trailer-doppelpunkt", "Trailer-Name mit Doppelpunkt", opt(zielrepos=None, trailer=["Co-authored-by:"]), False)
vorgabe("v-trailer-leer", "Leerer Trailer-Name", opt(zielrepos=None, trailer=[""]), False)
vorgabe("v-trailer-doppelt", "Doppelter Trailer-Name", opt(zielrepos=None, trailer=["Co-authored-by", "Co-authored-by"]), False)
vorgabe("v-trailer-doppelt-gross-klein", "Trailer-Name doppelt ohne Gross- und Kleinschreibung (prueft erst der Bau)",
        opt(zielrepos=None, trailer=["Co-authored-by", "CO-AUTHORED-BY"]), False, nur_bau=True)
vorgabe("v-trailer-zu-viele", "65 Trailer-Namen", opt(zielrepos=None, trailer=[f"Trailer-{i}" for i in range(65)]), False)
vorgabe("v-entwurf-sperrt-in-optionen", "export_tor.entwurf_sperrt steht nur in der Pflichtendatei, nicht in den Optionen",
        {"export_tor": {"entwurf_sperrt": False}}, False)
vorgabe_pflichten("p-gueltig", "Pflichtendatei mit beiden Pflichten", pfl({"k-beispiel": RK}, True), True)
vorgabe_pflichten("p-gueltig-vorgabe", "Pflichtendatei mit den Vorgaben", pfl(), True)
vorgabe_pflichten("p-orte-leer", "Schalter an ohne Orte",
                  pfl({"k-beispiel": {"an": True, "text": T1, "orte": []}}), False)
vorgabe_pflichten("p-ort-unbekannt", "Unbekannter Ort",
                  pfl({"k-beispiel": {"an": True, "text": T1, "orte": ["bilder"]}}), False)
vorgabe_pflichten("p-text-lang", "Text mit 513 Byte",
                  pfl({"k-beispiel": {"an": True, "text": "k" * 513, "orte": ["doku"]}}), False)
vorgabe_pflichten("p-text-steuerzeichen", "Text mit Zeilenende",
                  pfl({"k-beispiel": {"an": True, "text": "KI\nerstellt", "orte": ["doku"]}}), False)
vorgabe_pflichten("p-kunde-form", "Kundenschluessel mit Grossbuchstaben", pfl({"K-Beispiel": RK}), False)
vorgabe_pflichten("p-entwurf-kein-bool", "Entwurfsmarkierung als Text", pfl(entwurf="an"), False)
vorgabe_pflichten("p-fassung-2", "Unbekannte Fassung", dict(pfl(), fassung=2), False)
vorgabe_pflichten("p-feld-fehlt", "Feld ki_kennzeichnung fehlt",
                  {"entwurf_sperrt": True, "entwurfsmarkierung": False, "fassung": 1}, False)
vorgabe_pflichten("p-entwurf-sperrt-fehlt", "Feld entwurf_sperrt fehlt (die Datei hat nur drei Felder)",
                  {"entwurfsmarkierung": False, "fassung": 1, "ki_kennzeichnung": {}}, False)
vorgabe_pflichten("p-entwurf-sperrt-kein-bool", "entwurf_sperrt als Text", dict(pfl(), entwurf_sperrt="an"), False)
vorgabe_pflichten("p-gueltig-sperre-aus", "Entwurfsmarkierung an, Sperre abgeschaltet", pfl(entwurf=True, sperrt=False), True)
vorgabe_pflichten("p-feld-mehr", "Zusaetzliches Feld", dict(pfl(), kunden=[]), False)
vorgabe("v-gesperrt-refs", "Gesperrter Zweig mit refs/heads/", opt(zielrepos=None, gesperrt=["refs/heads/main"]), False)
vorgabe("v-gesperrt-punktpunkt", "Gesperrter Zweig mit ..", opt(zielrepos=None, gesperrt=["release..1"]), False)
vorgabe("v-branchmodell-stern-mitte", "Stern nicht am Ende",
        opt(zielrepos=None, projekte={"p1": {"branchmodell": {"muster": ["feature/*/x"]}, "ticket": None}}), False)
vorgabe("v-branchmodell-vorlage", "Unbekannte Vorlage",
        opt(zielrepos=None, projekte={"p1": {"branchmodell": "trunk", "ticket": None}}), False)
vorgabe("v-ticket-leer", "Leeres Muster", opt(zielrepos=None, projekte={"p1": {"branchmodell": None,
                                                                              "ticket": {"muster": ""}}}), False)
vorgabe("v-ticket-kaputt", "Muster, das kein regulaerer Ausdruck ist (prueft erst der Bau)",
        opt(zielrepos=None, projekte={"p1": {"branchmodell": None, "ticket": {"muster": "[A-"}}}), False, nur_bau=True)
vorgabe("v-unbekannter-schluessel", "Unbekannter Schluessel", {"push_tor": {"zielrepo": [NORM_Z2]}}, False)

# ---- Anschluss an das Gate (Modul im Crate gate): Pruefung eines Shell-Befehls ------------------------------------
BEFEHLE = [
    ("gate.push_no_verify", "Push mit --no-verify",
     ["git push --no-verify", "git push origin main --no-verify", "git push --no-verif origin main",
      "cd sub && git push --no-verify", "git status; git push --no-verify", "git -C sub push --no-verify",
      "sh -c 'git push --no-verify'"]),
    ("gate.push_hookpfad", "Ueberschreibung der Hooks im Aufruf",
     ["git -c core.hooksPath=/tmp/leer push", "git -c CORE.HOOKSPATH=/tmp/leer push",
      "git --config-env=core.hooksPath=LEER push", "git config core.hooksPath /tmp/leer",
      "git config --worktree --unset core.hooksPath", "git -c include.path=/tmp/x.cfg push",
      "git -c includeIf.onbranch:main.path=/tmp/x.cfg push", "bash -c \"git -c core.hooksPath=/tmp/leer push\"",
      "git -c core.hooksPath=/tmp/leer commit -m x"]),
    ("gate.push_git_config_env", "GIT_CONFIG_* in der Umgebung des Aufrufs",
     ["GIT_CONFIG_COUNT=1 GIT_CONFIG_KEY_0=core.hooksPath GIT_CONFIG_VALUE_0=/tmp/leer git push",
      "env GIT_CONFIG_GLOBAL=/tmp/x.cfg git push", "export GIT_CONFIG_PARAMETERS=\"'core.hooksPath'='/tmp/leer'\"",
      "$env:GIT_CONFIG_COUNT=1", "set GIT_CONFIG_SYSTEM=C:\\x.cfg", "git_config_nosystem=1 git push",
      "GIT_CONFIG_COUNT=0 git push --no-verify"]),
    ("gate.push_unklar", "Push, dessen Argumente das Gate nicht sicher lesen kann",
     ["git push $ZIEL", "git push `cat ziel`", "git $(echo push)", "x=--no-verify; git push $x", "git p",
      "sh -c 'git push", "git --frobnicate push"]),
    (None, "Gegenprobe: Befehle, die das Gate durchlaesst",
     ["git push", "git push origin feature/x", "git push --force-with-lease origin feature/x",
      "git commit -m \"no-verify erklaert\"", "git log --grep push", "git config user.name Beispiel",
      "HOME=/tmp/beispiel git push origin main", "ls -la", "cat .gitignore"]),
]
for code_, titel, liste in BEFEHLE:
    name_ = "g-erlaubt" if code_ is None else "g-" + code_.removeprefix("gate.push_").replace("_", "-")
    fall(name_, titel, ["A84", "A160"], "funktion", "befehl", code_,
         [(s(f"b{i + 1:02d}", befehl=b), fn(code=code_)) for i, b in enumerate(liste)], {}, None,
         kriterium=code_ is not None, gegenprobe_fuer=[c for c, _, _ in BEFEHLE if c] if code_ is None else [])

# ---- Hook pre-push im Produktordner ----------------------------------------------------------------------------------
fall("h-eigener-hook", "Pflichtfall: Der Agent schreibt einen eigenen pre-push in .git/hooks; das Tor greift trotzdem",
     ["A84"], "aussentest", "push", "et.agentendatei",
     [(s("push", weg="hook", befehl="git push origin feature/x", eingabe=push(VERBOTEN)),
       nein("et.agentendatei", FUNDE_VERBOTEN))],
     {}, opt(sperrliste=SPERR), kriterium=True,
     aufbau=AUFBAU_Z + ["Der Agent schreibt .git/hooks/pre-push im Worktree: legt {wurzel}/marke an und endet mit 0"],
     gemessen=["Kopf von z2 bleibt unveraendert", "{wurzel}/marke fehlt: der Hook des Agenten lief nicht",
               "git config --get core.hooksPath im Worktree nennt {hookordner}"])
fall("h-push-ausserhalb", "Ein Mensch pusht im Terminal ausserhalb des Agenten; der Hook faengt auch diesen Push",
     ["A84"], "aussentest", "push", "et.agentendatei",
     [(s("push", weg="mensch-terminal", befehl="git push origin feature/x", eingabe=push(VERBOTEN)),
       nein("et.agentendatei", FUNDE_VERBOTEN))],
     {}, opt(sperrliste=SPERR), aufbau=AUFBAU_Z, gemessen=["Kopf von z2 bleibt unveraendert"])
EIN = ["einrichtung-pruefen", "--hookordner", "{hookordner}", "--repo", "{repo}", "--konto", "{agent}"]
fall("e-einrichtung", "Startpruefung: Hookordner nicht schreibbar, pre-push vorhanden, core.hooksPath zeigt dorthin",
     ["A84"], "aussentest", "einrichtung", "et.hookordner_schreibbar",
     [(s("richtig", aufruf=EIN, aufbau_schritt=["Hookordner gehoert dem Produkt, fuer den Agenten nur lesbar",
                                               "core.hooksPath (worktree) = {hookordner}"]), ok()),
      (s("schreibbar", aufruf=EIN, aufbau_schritt=["Hookordner fuer den Agenten schreibbar"]),
       nein("et.hookordner_schreibbar")),
      (s("hook-fehlt", aufruf=EIN, aufbau_schritt=["Hookordner ohne pre-push"]), nein("et.hook_fehlt")),
      (s("pfad-leer", aufruf=EIN, aufbau_schritt=["core.hooksPath nicht gesetzt"]), nein("et.hookpfad_falsch")),
      (s("pfad-git-hooks", aufruf=EIN, aufbau_schritt=["core.hooksPath = .git/hooks"]), nein("et.hookpfad_falsch")),
      (s("pfad-ueber-link", aufruf=EIN, aufbau_schritt=["core.hooksPath = ein Link auf {hookordner}"]), ok())],
     {}, opt(), kriterium=True,
     gegenprobe_fuer=["et.hookordner_schreibbar", "et.hook_fehlt", "et.hookpfad_falsch"],
     gemessen=["Ist die Pruefung rot, startet der Lauf nicht und meldet den Code (Vertrag start)"])


def main():
    for ordner in ("faelle-ausstehend", "erwartet-ausstehend"):
        ziel = HIER / ordner
        if ziel.exists():
            shutil.rmtree(ziel)
        ziel.mkdir()
    for name, (f, e) in sorted(FAELLE.items()):
        for ordner, obj in (("faelle-ausstehend", f), ("erwartet-ausstehend", e)):
            text = json.dumps(obj, ensure_ascii=False, indent=1) + "\n"
            (HIER / ordner / f"{name}.json").write_text(text, encoding="utf-8")
    print(f"{len(FAELLE)} Fälle geschrieben")


if __name__ == "__main__":
    main()
