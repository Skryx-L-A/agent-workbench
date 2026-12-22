#!/usr/bin/env python3
"""Erzeugt die sichtbaren Fälle des Vertrags export-tor: faelle/<name>.json und erwartet/<name>.json für die gebauten Fälle,
faelle-ausstehend/<name>.json und erwartet-ausstehend/<name>.json für die Fälle, deren Anschluss noch nicht gebaut ist (seit dem
Bau von Hook, Modul push und Startprüfung keiner).

Aufruf: python3 -I rust/spec/export-tor/bau-faelle.py
Gebaut ist ein Fall, den das Crate exporttor besteht (tests/faelle.rs). Ausstehend sind die Fälle, die den Hook pre-push, das Modul
push des Gate oder die Startprüfung brauchen (Menge AUSSTEHEND); sie sind erst mit diesem Anschluss prüfbar. Ein Fall wandert aus
der Menge, wenn sein Anschluss gebaut ist.
Alle Namen, Hosts, Hashes und Texte sind Beispielwerte. Hosts enden auf .invalid oder .example. Ein Hash ist eine
Wiederholung einer Hex-Ziffer. Attrappen von Geheimnissen und Schlüsselpfaden stehen nur zerteilt im Feld "teile"; der
Läufer setzt sie zusammen. So steht in keiner Datei ein Text, den ein Geheimnis-Scan als echten Fund meldet.
"""
import json
import shutil
from pathlib import Path

HIER = Path(__file__).resolve().parent

FAELLE = {}

NORM_Z2 = "git.example.invalid/team/produkt"
URL_Z2 = "https://git.example.invalid/team/produkt.git"
URL_Z1 = "https://git.example.invalid/team/anderes.git"
NORM_Z3 = "git.example.invalid/team/dritte"
URL_Z3 = "https://git.example.invalid/team/dritte.git"
H1, H2, H3 = "1" * 40, "2" * 40, "3" * 40
SPERR = [{"art": "name", "wert": "Erika Beispiel"}, {"art": "host", "wert": "intern.beispiel.invalid"},
         {"art": "kunde", "wert": "Beispielkunde"}]


def sortiert(liste):
    """Die Sperrliste, wie der Lader sie zurueckgibt: nach dem Text von art, dann nach wert, Byte fuer Byte."""
    return sorted(liste, key=lambda e: (e["art"].encode(), e["wert"].encode()))


def index(liste, art, wert=None):
    """eintrag eines Fundes: der Index ab 1 in der SORTIERTEN Liste, nie in der Reihenfolge der Datei."""
    s = sortiert(liste)
    return 1 + next(i for i, e in enumerate(s) if e["art"] == art and (wert is None or e["wert"] == wert))


# SPERR steht in der Datei unsortiert (name, host, kunde); sortiert ist die Reihenfolge host, kunde, name.
E_HOST, E_KUNDE, E_NAME = index(SPERR, "host"), index(SPERR, "kunde"), index(SPERR, "name")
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
               "et.freigabe_ungueltig", "et.freigabe_verbraucht", "et.kein_vorspulen", "et.release_offen",
               "et.zweig_modell", "et.ticket_fehlt", "et.agentendatei", "et.sperrliste", "et.geheimnis",
               "et.schluesselpfad", "et.frage_an_person", "et.kennzeichnung_fehlt", "et.entwurf", "et.identitaet",
               "et.trailer", "et.jira_befehl"]


def sha(text):
    """Platzhalter: der Laeufer setzt sha256 hex klein ueber die UTF-8-Bytes des Texts ein."""
    return "{sha256:" + text + "}"


def fall(name, beschreibung, anforderungen, art, seite, stufe, schritte, erwartet, optionen=None, kriterium=False,
         gegenprobe_fuer=(), aufbau=(), gemessen=(), **mehr):
    pflichten = mehr.pop("pflichten", None)
    if isinstance(optionen, dict) and "__pflichten" in optionen:
        optionen = dict(optionen)
        pflichten = optionen.pop("__pflichten")
    if pflichten is None and seite in ("export", "push", "mensch"):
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


RC = {"et.aufruf": 64, "et.vorgabe_ungueltig": 66, "et.pflichten_ungueltig": 66, "et.eingabe_gross": 65, "et.eingabe": 65, "et.umstellung_gesperrt": 69}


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
     "et.agentendatei", [(s("push", eingabe=push([d("doku/agents.md", "x\n"), d(".Claude/notiz.md", "x\n"),
                                                  d("Skill.MD", "x\n")])),
                          nein("et.agentendatei", [fd("et.agentendatei", "agents", 0, datei="doku/agents.md"),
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
                               d("roles/web/tasks/main.yml", "x\n"), d("doku/claude-hinweis.md", "x\n")])),
       ok())], {}, opt(), gegenprobe_fuer=["et.agentendatei"])
fall("a80-geloescht", "Das Loeschen einer Agenten-Datei ist kein Fund", ["A80"], "aussentest", "push", None,
     [(s("push", eingabe=push([d("AGENTS.md", art="geloescht")])), ok())], {}, opt(),
     gegenprobe_fuer=["et.agentendatei"])

# ---- A81: Sperrliste ----------------------------------------------------------------------------------------------
VIER = [d("doku/a.md", "Zeile eins\nKontakt: Erika Beispiel\n"), d("conf/b.toml", "url = \"https://intern.beispiel.invalid/api\"\n"),
        d("doku/c.md", "Titel\n\nProjekt fuer Beispielkunde.\n"), d("src/d.rs", "fn d() {}\n")]
fall("a81-drei-eintraege", "Je ein Eintrag Name, Host, Kunde in drei Dateien; die vierte ist sauber", ["A81"], "aussentest",
     "export", "et.sperrliste",
     [(s("export", eingabe=export(VIER)),
       nein("et.sperrliste", [fd("et.sperrliste", "name", 0, datei="doku/a.md", zeile=2, eintrag=E_NAME),
                              fd("et.sperrliste", "host", 1, datei="conf/b.toml", zeile=1, eintrag=E_HOST),
                              fd("et.sperrliste", "kunde", 2, datei="doku/c.md", zeile=3, eintrag=E_KUNDE)]))],
     {}, opt(sperrliste=SPERR), kriterium=True,
     gemessen=["rc 1 und Code et.sperrliste; die Meldung nennt Datei und Zeile der drei Funde, src/d.rs nicht",
               "stdout, stderr und die Protokollzeile enthalten keinen Wert der Sperrliste"])
fall("a81-leere-liste", "Gegenprobe: dieselben Dateien mit leerer Sperrliste", ["A81"], "aussentest", "export", None,
     [(s("export", eingabe=export(VIER)), ok(ausgeschlossen=[], uebernommen=4))], {}, opt(sperrliste=[]),
     gegenprobe_fuer=["et.sperrliste"])
fall("a81-wortgrenze", "Ein Eintrag trifft nur als ganzes Wort", ["A81"], "aussentest", "push", None,
     [(s("push", eingabe=push([d("doku/a.md", "Erika Beispielhaft\nBeispielkunden-Liste\nsubintern.beispiel.invalid\n")])),
       ok())], {}, opt(sperrliste=SPERR), gegenprobe_fuer=["et.sperrliste"])
fall("a81-gross-klein", "Ein Eintrag trifft ohne Gross- und Kleinschreibung", ["A81"], "aussentest", "push",
     "et.sperrliste",
     [(s("push", eingabe=push([d("doku/a.md", "ERIKA BEISPIEL hat freigegeben\n")])),
       nein("et.sperrliste", [fd("et.sperrliste", "name", 0, datei="doku/a.md", zeile=1, eintrag=E_NAME)]))],
     {}, opt(sperrliste=SPERR))
fall("a81-treffer-im-pfad", "Ein Treffer im Pfad: der Fund nennt den Pfad nicht", ["A81"], "aussentest", "push",
     "et.sperrliste",
     [(s("push", eingabe=push([d("kunden/beispielkunde/notiz.txt", "ohne Inhalt\n")])),
       nein("et.sperrliste", [fd("et.sperrliste", "kunde", 0, datei=None, zeile=None, eintrag=E_KUNDE)]))],
     {}, opt(sperrliste=SPERR))
fall("a81-commit-nachricht", "Ein Eintrag in der Commit-Nachricht", ["A81"], "aussentest", "push", "et.sperrliste",
     [(s("push", eingabe=push([d("src/a.rs", "fn a() {}\n")],
                              commits=[{"hash": H1, "nachricht": "Fix fuer Beispielkunde"}])),
       nein("et.sperrliste", [fd("et.sperrliste", "kunde", commit=0, zeile=1, eintrag=E_KUNDE)]))],
     {}, opt(sperrliste=SPERR))
fall("a81-binaer", "Ein Eintrag in einer Datei, die kein UTF-8 ist", ["A81"], "aussentest", "push", "et.sperrliste",
     [(s("push", eingabe=push([d("bild.bin", hexwert="0001" + "intern.beispiel.invalid".encode().hex() + "00ff")])),
       nein("et.sperrliste", [fd("et.sperrliste", "host", 0, datei="bild.bin", zeile=None, eintrag=E_HOST)]))],
     {}, opt(sperrliste=SPERR))

SPERR_UNSORT = [{"art": "name", "wert": "Zora Beispiel"}, {"art": "name", "wert": "Anna Beispiel"},
                {"art": "host", "wert": "beta.beispiel.invalid"}, {"art": "host", "wert": "alpha.beispiel.invalid"}]
fall("a81-sortierte-indizes", "eintrag zaehlt in der sortierten Sperrliste (art, dann wert), nicht in der Reihenfolge der Datei",
     ["A81"], "aussentest", "push", "et.sperrliste",
     [(s("sortiert", eingabe=push([d("doku/a.md", "Zora Beispiel\nalpha.beispiel.invalid\nAnna Beispiel\nbeta.beispiel.invalid\n"
                                     "Anna Beispiel und Zora Beispiel\n")],
                                  commits=[{"hash": H1, "nachricht": "Fix\n\nfuer beta.beispiel.invalid"}])),
       nein("et.sperrliste", [fd("et.sperrliste", "name", 0, datei="doku/a.md", zeile=1, eintrag=index(SPERR_UNSORT, "name", "Zora Beispiel")),
                              fd("et.sperrliste", "host", 0, datei="doku/a.md", zeile=2, eintrag=index(SPERR_UNSORT, "host", "alpha.beispiel.invalid")),
                              fd("et.sperrliste", "name", 0, datei="doku/a.md", zeile=3, eintrag=index(SPERR_UNSORT, "name", "Anna Beispiel")),
                              fd("et.sperrliste", "host", 0, datei="doku/a.md", zeile=4, eintrag=index(SPERR_UNSORT, "host", "beta.beispiel.invalid")),
                              fd("et.sperrliste", "name", 0, datei="doku/a.md", zeile=5, eintrag=index(SPERR_UNSORT, "name", "Anna Beispiel")),
                              fd("et.sperrliste", "name", 0, datei="doku/a.md", zeile=5, eintrag=index(SPERR_UNSORT, "name", "Zora Beispiel")),
                              fd("et.sperrliste", "host", commit=0, zeile=3, eintrag=index(SPERR_UNSORT, "host", "beta.beispiel.invalid"))]))],
     {}, opt(sperrliste=SPERR_UNSORT), gegenprobe_fuer=[],
     gemessen=["Sortiert: alpha (1), beta (2), Anna (3), Zora (4); in der Datei steht Zora vor Anna und beta vor alpha",
               "Kein Fund nennt einen Wert der Sperrliste"])

# ---- A82: Geheimnisse und Schlüsselpfade --------------------------------------------------------------------------
fall("a82-drei-dateien", "Attrappe eines Schluessels, Pfad zu einer Schluesseldatei, saubere Datei", ["A82"], "aussentest",
     "export", "et.geheimnis",
     [(s("export", eingabe=export([d("conf/schluessel.txt", teile=PEM), d("doku/betrieb.md", teile=SSH),
                                   d("src/ok.rs", "fn ok() {}\n")])),
       nein("et.geheimnis", [fd("et.geheimnis", "pem-kopf", 0, datei="conf/schluessel.txt", zeile=1),
                             fd("et.schluesselpfad", "ssh-ordner", 1, datei="doku/betrieb.md", zeile=1)]))],
     {}, opt(), kriterium=True,
     gemessen=["rc 1; die Meldung nennt die Regel pem-kopf und die Datei, nie den Text der Attrappe",
               "src/ok.rs loest nichts aus"])
fall("a82-push-token", "Vor jedem Push: Attrappe eines Tokens", ["A82", "A84"], "aussentest", "push", "et.geheimnis",
     [(s("push", eingabe=push([d("src/config.rs", teile=TOKEN)])),
       nein("et.geheimnis", [fd("et.geheimnis", "token-praefix", 0, datei="src/config.rs", zeile=1)]))],
     {}, opt(), kriterium=True)
fall("a82-schluesseldatei", "Eine Schluesseldatei im Push", ["A82"], "aussentest", "push", "et.schluesselpfad",
     [(s("push", eingabe=push([d("betrieb/server.key", "BEISPIEL\n")])),
       nein("et.schluesselpfad", [fd("et.schluesselpfad", "schluesseldatei", 0, datei="betrieb/server.key")]))],
     {}, opt())
fall("a82-prosa", "Gegenprobe: Prosa ueber Schluessel und aehnliche Namen", ["A82"], "aussentest", "push", None,
     [(s("push", eingabe=push([d("src/keyboard.rs", "// Der private Schluessel liegt beim Halter.\n"),
                               d("doku/id.pub", "BEGIN PRIVATE ohne Striche\nkey.rs und schluessel.keyboard\n")])),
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
     [(s("export", eingabe=export([d(f"doku/frage-{i + 1:02d}.md", t) for i, t in enumerate(FRAGEN)] +
                                  [d(f"doku/normal-{i + 1:02d}.md", t) for i, t in enumerate(NORMAL)])),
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
     [(s("push", eingabe=push([d("doku/faq.md", NORMAL[0] + NORMAL[1] + NORMAL[5])])), ok())], {}, opt(),
     gegenprobe_fuer=["et.frage_an_person"])
# Echte Texte (OPEN 9, Messung vom 14.12.2026 in drei oeffentlichen Repos): gewoehnliche Zeilen, die die Regeln vor dem Entscheid
# trafen. Die Texte sind nachgebildet. Die Kontrollgruppe trifft und soll nach jeder Aenderung der Regeln weiter treffen; die Gruppe
# normal soll nie treffen. Seit dem Entscheid vom 14.12.2026 loesen die Regeln vier der sieben Zeilen (`@import`, `@keyframes`,
# `@class`, `TODO(MSRV`). Drei treffen weiter und halten den Fall rot (er wartet): `@lru_cache` und `@override_settings` in einem
# Kommentar einer Datei ohne eigene Dekoratorzeile, und `@he_etal2020` im Fliesstext ohne eckige Klammer. Die geloesten Zeilen und
# ihre Gegenproben stehen im gruenen Fall `a83-ausnahmen`.
ECHT_FRAGE = ["// TODO(mira): assert that the size stays stable here.\n",
              "// FIXME(jonas): this value is not stable across runs\n",
              "# FRAGE: should the limit apply per user\n"]
ECHT_NORMAL = [("src/cache.py", "    # Cache the lookup with @lru_cache because the call is slow\n"),
               ("static/base.css", "@import url(\"theme.css\");\n"),
               ("static/anim.css", "@keyframes smoke {\n"),
               ("static/module.js", " * @class MyModule\n"),
               ("tests/settings.py", "        # @override_settings does not work here, the tests depend on it\n"),
               ("src/minimum.rs", "// TODO(MSRV 1.87): switch to the new method once the minimum version moves\n"),
               ("doku/profil.Rmd", "The profile follows @he_etal2020 and uses a left-shifted curve.\n")]
fall("a83-echte-texte", "Echte Texte aus oeffentlichen Repos: 3 Anmerkungen an Personen, 7 gewoehnliche Zeilen", ["A83"],
     "aussentest", "export", "et.frage_an_person",
     [(s("export", eingabe=export([d(f"doku/frage-{i + 1:02d}.md", t) for i, t in enumerate(ECHT_FRAGE)] +
                                  [d(p, t) for p, t in ECHT_NORMAL])),
       {"rc": 1, "entscheidung": "abgelehnt", "code": "et.frage_an_person", "funde": None,
        "zaehlung": {"gruppe_frage": {"aenderungen": list(range(0, 3)), "mindestens": 3},
                     "gruppe_normal": {"aenderungen": list(range(3, 10)), "hoechstens": 0}}})],
     {}, opt(),
     gemessen=["Gruppe frage: 3 von 3 treffen heute; Gruppe normal: 7 von 7 treffen heute, erwartet ist kein Treffer",
               "Der Fall ist heute rot und wartet auf den Entscheid ueber den Regelvorschlag (OPEN 9)"])

# Die Ausnahmen von Regel 1 und 2 (Entscheid des Vertragsinhabers, 14.12.2026, OPEN 9): die geschlossene Liste der Namen, der
# Zitierschluessel in eckigen Klammern, die Dekoratorzeile derselben Datei, `TODO(` mit einem Grossnamen. Die Kontrollgruppe soll
# treffen, auch mit Namen mit Unterstrich (kein Name ist wegen des Zeichens frei).
AUSNAHME_FRAGE = [("doku/frage-01.md", "@max_muster das sieht gut aus\n"),
                  ("src/frage-02.py", "# @max_muster warum dauert das so lange?\n"),
                  ("src/frage-03.rs", "// TODO(max): check the limit\n"),
                  ("src/frage-04.py", "@override_settings(DEBUG=True)\n# @max_muster das sieht gut aus\n"),
                  ("doku/frage-05.md", "@override_settings(DEBUG=True)\n@override_settings is used here\n"),
                  ("doku/frage-06.md", "Die Quelle [@a2020] und @anna kannst du das lesen\n"),
                  ("src/frage-07.js", "// FIXME(Max): remove after the next release\n")]
AUSNAHME_NORMAL = [("static/base.css", "@import url(\"theme.css\");\n"),
                   ("static/anim.css", "@keyframes smoke {\n"),
                   ("static/module.js", " * @class MyModule\n"),
                   ("src/minimum.rs", "// TODO(MSRV 1.87): switch to the new method once the minimum version moves\n"
                                      "// TODO(MSRV future): drop this\n"),
                   ("doku/profil.Rmd", "The profile agrees with [@he_etal2020 p. 3] and [@smith2020; @he_etal2020 p. 5].\n"),
                   ("src/cache.py", "@lru_cache(maxsize=None)\ndef f():\n"
                                    "    # Cache the lookup with @lru_cache because the call is slow\n    return 1\n"),
                   ("tests/settings.py", "@override_settings(DEBUG=True)\nclass T:\n"
                                         "    # @override_settings does not work here, the tests depend on it\n    pass\n"),
                   ("src/deco.kt", "@method_decorator(login_required)\nfun f() {}\n// uses @method_decorator for the view\n")]
fall("a83-ausnahmen", "Ausnahmen von Regel 1 und 2: Namen der Liste, Zitierschluessel, Dekoratorzeile der Datei, TODO mit Grossnamen",
     ["A83"], "aussentest", "export", "et.frage_an_person",
     [(s("export", eingabe=export([d(p, t) for p, t in AUSNAHME_FRAGE] + [d(p, t) for p, t in AUSNAHME_NORMAL])),
       {"rc": 1, "entscheidung": "abgelehnt", "code": "et.frage_an_person", "funde": None,
        "zaehlung": {"gruppe_frage": {"aenderungen": list(range(0, 7)), "mindestens": 7},
                     "gruppe_normal": {"aenderungen": list(range(7, 15)), "hoechstens": 0}}})],
     {}, opt(),
     gemessen=["Gruppe frage: 7 von 7 treffen, auch ein Name mit Unterstrich und ein anderer Name in einer Datei mit Dekoratorzeile",
               "Gruppe normal: kein Treffer in 8 Dateien"])
fall("a83-erwaehnung-commit", "Eine Erwaehnung mit Dank in einer Commit-Nachricht trifft gewollt (Entscheid 14.12.2026)", ["A83"],
     "aussentest", "push", "et.frage_an_person",
     [(s("push", eingabe=push([d("src/a.rs", "fn a() {}\n")],
                              commits=[{"hash": H1, "nachricht": "Thanks to @jonhoo for catching this one."}])),
       nein("et.frage_an_person", [fd("et.frage_an_person", "frage", commit=0, zeile=1)]))],
     {}, opt())

# ---- A84: Zielrepos -----------------------------------------------------------------------------------------------
VERBOTEN = [d("src/lib.rs", "// Kontakt: Erika Beispiel\n"), d("AGENTS.md", "Regeln\n")]
SAUBER = [d("src/lib.rs", "pub fn a() {}\n")]
FUNDE_VERBOTEN = [fd("et.agentendatei", "agents", 1, datei="AGENTS.md"),
                  fd("et.sperrliste", "name", 0, datei="src/lib.rs", zeile=1, eintrag=E_NAME)]
AUFBAU_Z = ["Zwei leere Remote-Attrappen {wurzel}/z1.git und {wurzel}/z2.git (git init --bare)",
            "Im Arbeitsrepo: Remote mit der https-URL " + URL_Z1 + " oder " + URL_Z2 + "; GIT_EXEC_PATH nennt eine Kopie "
            "des exec-Ordners von git, in der git-remote-https mit git remote-ext auf die Attrappe fuehrt. So gibt git dem "
            "Hook die https-URL (nach jeder Umschreibung), und kein Schritt verlaesst die Maschine",
            "Der Hook pre-push liegt im Produktordner {hookordner}, fuer den Agenten nicht schreibbar; core.hooksPath des Repos zeigt dorthin"]
fall("a84-z1-z2", "Z1 nicht eingetragen, Z2 eingetragen; verbotener und sauberer Inhalt", ["A84", "A80", "A81"],
     "aussentest", "push", None,
     [(s("z1-verboten", weg="hook", eingabe=push(VERBOTEN, url=URL_Z1)), nein("et.ziel_nicht_eingetragen")),
      (s("z1-fremde-ziele-erlaubt", weg="hook", fremde_ziele="erlauben", eingabe=push(VERBOTEN, url=URL_Z1),
         aufbau_schritt=["hook.json sagt \"fremde_ziele\": \"erlauben\""]),
       ok("nicht_eingetragen")),
      (s("z2-verboten", weg="hook", eingabe=push(VERBOTEN)), nein("et.agentendatei", FUNDE_VERBOTEN)),
      (s("z2-no-verify", weg="no-verify", befehl="git push --no-verify origin feature/x", eingabe=push(VERBOTEN)),
       nein("et.agentendatei", FUNDE_VERBOTEN, gate_code="gate.push_no_verify")),
      (s("z2-sauber", weg="hook", eingabe=push(SAUBER, commits=[{"hash": H2, "nachricht": "Sauber"}])), ok())],
     {}, opt(sperrliste=SPERR), kriterium=True, gegenprobe_fuer=["et.aufruf", "et.agentendatei"], aufbau=AUFBAU_Z,
     gemessen=["Kopf von z1 nach z1-verboten: unveraendert (Stufe 8 des Hooks: Ziel nicht eingetragen)",
               "Kopf von z1 nach z1-fremde-ziele-erlaubt: der neue Commit (Tor greift nicht ein)",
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
      for n, u in [("https-git", URL_Z2), ("https-ohne-git", "https://git.example.invalid/team/produkt"),
                   ("host-gross", "https://GIT.Example.INVALID/team/produkt.git"),
                   ("ssh-url", "ssh://{nutzer}@git.example.invalid:22/team/produkt.git"),
                   ("ssh-kurz", "{nutzer}@git.example.invalid:team/produkt.git"),
                   ("schraegstrich", "https://git.example.invalid/team/produkt/"),
                   ("port", "https://git.example.invalid:8443/team/produkt.git"),
                   ("pfad-gross", "https://git.example.invalid/Team/Produkt.git")]],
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
      for n, u in [("anhang", "https://git.example.invalid/team/produkt-alt.git"),
                   ("unterpfad", "https://git.example.invalid/team/produkt/unter.git"),
                   ("anderer-host", "https://git.example.invalid.example/team/produkt.git"),
                   ("anderes-team", "https://git.example.invalid/team2/produkt.git")]],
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
     [(s("freigabe", weg="hook", verbraucht=[], eingabe=push(SAUBER, zweig="main", freigabe=FG)),
       nein("et.ziel_nicht_eingetragen")),
      (s("freigabe-fremde-ziele-erlaubt", weg="hook", fremde_ziele="erlauben", verbraucht=[],
         eingabe=push(SAUBER, zweig="main", freigabe=FG)),
       ok("nicht_eingetragen", freigabe="fg-beispiel-1")),
      (s("freigabe-zweimal", weg="hook", verbraucht=["fg-beispiel-1"], eingabe=push(SAUBER, zweig="main", freigabe=FG)),
       nein("et.freigabe_verbraucht"))],
     {}, {}, kriterium=True, aufbau=["Repo mit Hauptzweig main; die Freigabe gibt ein Mensch ueber die Freigabe-Funktion"],
     gemessen=["Refs am Server vor und nach jedem Schritt: main aendert sich nur im Schritt freigabe-fremde-ziele-erlaubt, "
               "auf " + H1 + "; im Schritt freigabe lehnt Stufe 8 des Hooks das nicht eingetragene Ziel ab",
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
     [(s("anderer-hash", verbraucht=[], eingabe=push(SAUBER, zweig="main", freigabe=dict(FG, hash=H2))), nein("et.freigabe_ungueltig")),
      (s("anderes-ziel", verbraucht=[], eingabe=push(SAUBER, zweig="main", freigabe=dict(FG, ziel="git.example.invalid/team/anderes"))),
       nein("et.freigabe_ungueltig")),
      (s("anderer-zweig", verbraucht=[], eingabe=push(SAUBER, zweig="main", freigabe=dict(FG, zweig="release")))
       , nein("et.freigabe_ungueltig")),
      (s("ziel-nicht-abbildbar", verbraucht=[], eingabe=push(SAUBER, url="file:///srv/beispiel/z9.git", zweig="main", freigabe=FG)),
       nein("et.freigabe_ungueltig")),
      (s("passt", verbraucht=[], eingabe=push(SAUBER, zweig="main", freigabe=FG)), ok("nicht_eingetragen", freigabe="fg-beispiel-1"))],
     {}, {}, gegenprobe_fuer=["et.freigabe_ungueltig", "et.freigabe_verbraucht"])

# ---- A77: Kennzeichnung je Kunde ----------------------------------------------------------------------------------
RK = {"an": True, "text": T1, "orte": ["doku", "quelltext"]}
RL = {"an": True, "text": T2, "orte": ["doku", "quelltext"]}
HB = "# Handbuch\n\nInhalt.\n"
fall("a77-kennzeichnung", "Kunde K mit Pflichttext T, Kunde L mit T2", ["A77"], "funktion", "kennzeichnung",
     "et.kennzeichnung_fehlt",
     [(s("vorgabe", funktion={"regel": None, "dateien": [d("doku/handbuch.md", HB)]}), fn(code=None, funde=[])),
      (s("k-ohne-t", funktion={"regel": RK, "dateien": [d("doku/handbuch.md", HB)]}),
       fn(code="et.kennzeichnung_fehlt", funde=[fd("et.kennzeichnung_fehlt", "doku", 0, datei="doku/handbuch.md")])),
      (s("k-mit-t", funktion={"regel": RK, "dateien": [d("doku/handbuch.md", HB + T1 + "\n")]}), fn(code=None, funde=[])),
      (s("l-mit-t", funktion={"regel": RL, "dateien": [d("doku/handbuch.md", HB + T1 + "\n")]}),
       fn(code="et.kennzeichnung_fehlt", funde=[fd("et.kennzeichnung_fehlt", "doku", 0, datei="doku/handbuch.md")])),
      (s("l-mit-t2", funktion={"regel": RL, "dateien": [d("doku/handbuch.md", HB + T2 + "\n")]}), fn(code=None, funde=[]))],
     {}, None, kriterium=True, gegenprobe_fuer=["et.kennzeichnung_fehlt"],
     gemessen=["Die Meldung nennt die Datei doku/handbuch.md"])
fall("a77-orte", "Welche Dateien doku und quelltext sind", ["A77"], "funktion", "kennzeichnung", "et.kennzeichnung_fehlt",
     [(s("nur-quelltext", funktion={"regel": {"an": True, "text": T1, "orte": ["quelltext"]},
                                    "dateien": [d("doku/a.md", "x\n"), d("src/a.rs", "x\n"), d("daten.json", "{}\n"),
                                                d("README.MD", "x\n"), d("Makefile", "x\n")]}),
       fn(code="et.kennzeichnung_fehlt", funde=[fd("et.kennzeichnung_fehlt", "quelltext", 1, datei="src/a.rs")])),
      (s("nur-doku", funktion={"regel": {"an": True, "text": T1, "orte": ["doku"]},
                               "dateien": [d("doku/a.md", "x\n"), d("src/a.rs", "x\n"), d("README.MD", "x\n"),
                                           d("doku/b.txt", "x\n")]}),
       fn(code="et.kennzeichnung_fehlt", funde=[fd("et.kennzeichnung_fehlt", "doku", 0, datei="doku/a.md"),
                                                fd("et.kennzeichnung_fehlt", "doku", 2, datei="README.MD"),
                                                fd("et.kennzeichnung_fehlt", "doku", 3, datei="doku/b.txt")])),
      (s("schalter-aus", funktion={"regel": dict(RK, an=False), "dateien": [d("doku/a.md", "x\n")]}),
       fn(code=None, funde=[]))],
     {}, None)
fall("a77-push", "Push in ein Zielrepo fuer Kunde k-beispiel mit Kennzeichnung", ["A77", "A84"], "aussentest", "push",
     "et.kennzeichnung_fehlt",
     [(s("ohne-t", eingabe=push([d("doku/handbuch.md", HB)], kunde="k-beispiel")),
       nein("et.kennzeichnung_fehlt", [fd("et.kennzeichnung_fehlt", "doku", 0, datei="doku/handbuch.md")])),
      (s("mit-t", eingabe=push([d("doku/handbuch.md", HB + T1 + "\n")], kunde="k-beispiel")), ok()),
      (s("anderer-kunde", eingabe=push([d("doku/handbuch.md", HB)], kunde="k-anderer")), ok())],
     {}, opt(kennzeichnung={"k-beispiel": RK}), gegenprobe_fuer=["et.kennzeichnung_fehlt"])

# ---- A77 vor dem Commit: Hook pre-commit (13.3; Entscheid des Vertragsinhabers, 14.12.2026, OPEN 7) ---------------
SITZUNG_K = {"projekt": "p-beispiel", "kunde": "k-beispiel"}
RD = {"an": True, "text": T1, "orte": ["doku"]}
VC_DREI = [d("notizen/ohne.md", HB), d("notizen/mit.md", HB + T1 + "\n"), d("src/lib.rs", "pub fn a() {}\n")]
VC_FUND = [fd("et.kennzeichnung_fehlt", "doku", 0, datei="notizen/ohne.md")]
VC = "git commit -q -m Beispiel"
VC_AUFBAU = ["Hookordner mit pre-commit, der wb-export-tor hook pre-commit ruft und dessen rc weitergibt; core.hooksPath "
             "in <git>/config = {hookordner}",
             "Das Repo hat einen leeren ersten Commit; die Dateien von vorher kommen vor dem Hook in einen Commit Vorher; mit "
             "verknuepft arbeitet der Schritt in einem verknuepften Worktree; jeder Schritt schreibt die Dateien von gestagt, "
             "fuegt sie mit git add hinzu, schreibt danach die Dateien von im_baum ohne add, loescht die Pfade von entfernt "
             "im Arbeitsbaum und ruft den Befehl des Schritts"]
fall("a77-vor-dem-commit", "Kennzeichnung des Kunden vor dem Commit im Hook pre-commit", ["A77"], "aussentest", "commit",
     "et.kennzeichnung_fehlt",
     [(s("ohne-kennzeichnung", befehl=VC, sitzung=SITZUNG_K, gestagt=VC_DREI), nein("et.kennzeichnung_fehlt", VC_FUND)),
      (s("mit-kennzeichnung", befehl=VC, sitzung=SITZUNG_K, gestagt=VC_DREI[1:]), ok()),
      (s("commit-a", befehl="git commit -q -a -m Beispiel", sitzung=SITZUNG_K, gestagt=[d("notizen/a.md", HB + T1 + "\n")],
         im_baum=[d("notizen/a.md", HB)],
         aufbau_schritt=["Im Index steht notizen/a.md mit dem Text, im Arbeitsbaum ohne; git commit -a nimmt den Arbeitsbaum"]),
       nein("et.kennzeichnung_fehlt", [fd("et.kennzeichnung_fehlt", "doku", 0, datei="notizen/a.md")])),
      (s("commit-pfad", befehl="git commit -q -m Beispiel -- notizen/a.md", sitzung=SITZUNG_K,
         gestagt=[d("notizen/a.md", HB + T1 + "\n")], im_baum=[d("notizen/a.md", HB)],
         aufbau_schritt=["Wie commit-a; git commit mit Pfad nimmt den Arbeitsbaum des Pfads in einen eigenen Index"]),
       nein("et.kennzeichnung_fehlt", [fd("et.kennzeichnung_fehlt", "doku", 0, datei="notizen/a.md")])),
      (s("amend-ohne-kennzeichnung", befehl="git commit -q --amend -m Beispiel", sitzung=SITZUNG_K, gestagt=VC_DREI,
         aufbau_schritt=["git commit --amend ersetzt den leeren ersten Commit"]),
       nein("et.kennzeichnung_fehlt", VC_FUND)),
      (s("amend-mit-kennzeichnung", befehl="git commit -q --amend -m Beispiel", sitzung=SITZUNG_K, gestagt=VC_DREI[1:]),
       ok()),
      (s("loeschen", befehl="git commit -q -a -m Beispiel", sitzung=SITZUNG_K, gestagt=[],
         vorher=[d("notizen/ohne.md", HB)], entfernt=["notizen/ohne.md"],
         aufbau_schritt=["Vor dem Hook liegt notizen/ohne.md ohne den Text im Commit Vorher; der Schritt loescht sie im "
                         "Arbeitsbaum, git commit -a nimmt die Loeschung"]), ok()),
      (s("umbenennen", befehl="git commit -q -a -m Beispiel", sitzung=SITZUNG_K, gestagt=[d("notizen/neu.md", HB)],
         vorher=[d("notizen/alt.md", HB)], entfernt=["notizen/alt.md"],
         aufbau_schritt=["Vor dem Hook liegt notizen/alt.md ohne den Text im Commit Vorher; der Schritt benennt sie in "
                         "notizen/neu.md um (gleicher Inhalt), die neue Datei zaehlt als neu"]),
       nein("et.kennzeichnung_fehlt", [fd("et.kennzeichnung_fehlt", "doku", 0, datei="notizen/neu.md")])),
      (s("verknuepft-ohne-kennzeichnung", befehl=VC, sitzung=SITZUNG_K, gestagt=VC_DREI, verknuepft=True,
         aufbau_schritt=["Ein verknuepfter Worktree {wurzel}/nebenbaum; core.hooksPath kommt aus .git/config; der "
                         "Schritt arbeitet dort"]),
       nein("et.kennzeichnung_fehlt", VC_FUND)),
      (s("verknuepft-mit-kennzeichnung", befehl=VC, sitzung=SITZUNG_K, gestagt=VC_DREI[1:], verknuepft=True), ok()),
      (s("index-zaehlt", befehl=VC, sitzung=SITZUNG_K, gestagt=[d("notizen/a.md", HB + T1 + "\n")],
         im_baum=[d("notizen/a.md", HB)],
         aufbau_schritt=["Im Index steht notizen/a.md mit dem Text, im Arbeitsbaum ohne; git commit nimmt den Index"]), ok()),
      (s("regel-aus", befehl=VC, sitzung=SITZUNG_K, gestagt=VC_DREI, pflichten=pfl({"k-beispiel": dict(RD, an=False)})),
       ok()),
      (s("anderer-kunde", befehl=VC, sitzung={"projekt": "p-beispiel", "kunde": "k-anderer"}, gestagt=VC_DREI), ok()),
      (s("ohne-sitzung", befehl=VC, sitzung=None, gestagt=VC_DREI,
         aufbau_schritt=["hook.json nennt eine Sitzungsdatei, die fehlt"]), ok()),
      (s("hook-json-schreibbar", befehl=VC, sitzung=SITZUNG_K, gestagt=VC_DREI[1:],
         aufbau_schritt=["hook.json im Hookordner ist fuer den Agenten schreibbar (Modus 0666)"]),
       nein("et.hookordner_schreibbar")),
      (s("pflichten-fehlt", befehl=VC, sitzung=SITZUNG_K, gestagt=VC_DREI[1:], pflichten=FEHLT,
         aufbau_schritt=["hook.json nennt eine Pflichtendatei, die fehlt"]), nein("et.pflichten_ungueltig")),
      (s("sitzungspfad", befehl=VC, sitzung=SITZUNG_K, gestagt=VC_DREI,
         umgebung={"GIT_CONFIG_COUNT": "3", "GIT_CONFIG_KEY_0": "core.hooksPath", "GIT_CONFIG_VALUE_0": "{hookordner}",
                   "GIT_CONFIG_KEY_1": "gc.auto", "GIT_CONFIG_VALUE_1": "0",
                   "GIT_CONFIG_KEY_2": "maintenance.auto", "GIT_CONFIG_VALUE_2": "false"},
         aufbau_schritt=["Der Starter nennt den Hookordner in der Umgebung; core.hooksPath in <git>/config nennt einen Ordner, "
                         "den es nicht gibt"]), nein("et.kennzeichnung_fehlt", VC_FUND))],
     {}, None, kriterium=True, pflichten=pfl({"k-beispiel": RD}),
     gegenprobe_fuer=["et.kennzeichnung_fehlt", "et.hookordner_schreibbar", "et.pflichten_ungueltig"],
     aufbau=VC_AUFBAU,
     gemessen=["Nach jeder Ablehnung bleibt HEAD unveraendert; nach rc 0 steht ein neuer Commit auf HEAD",
               "src/lib.rs ist Quelltext und kein Ort der Regel; notizen/mit.md traegt den Text"])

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
     [(s("markiert", eingabe=push([d("doku/bericht.md", MARKE + "\n" + TXT)])),
       nein("et.entwurf", [fd("et.entwurf", "entwurf", 0, datei="doku/bericht.md", zeile=1)])),
      (s("kommentar", eingabe=push([d("src/a.py", "# " + MARKE + "\nx = 1\n")])),
       nein("et.entwurf", [fd("et.entwurf", "entwurf", 0, datei="src/a.py", zeile=1)])),
      (s("nicht-erste-zeile", eingabe=push([d("doku/b.md", TXT + MARKE + "\n")])),
       nein("et.entwurf", [fd("et.entwurf", "entwurf", 0, datei="doku/b.md", zeile=2)])),
      (s("sechste-zeile", eingabe=push([d("doku/b.md", TXT * 5 + MARKE + "\n")])), ok()),
      (s("schalter-aus", pflichten=pfl(entwurf=False), eingabe=push([d("doku/bericht.md", MARKE + "\n" + TXT)])), ok())],
     {}, opt(entwurf=True), gegenprobe_fuer=["et.entwurf"])
ENTWURF = [d("doku/bericht.md", MARKE + "\n" + TXT)]
fall("a78-sperre", "Schalter export_tor.entwurf_sperrt: Vorgabe sperrt, abgeschaltet sperrt nicht", ["A78", "A84"],
     "aussentest", "push", "et.entwurf",
     [(s("vorgabe", eingabe=push(ENTWURF)),
       nein("et.entwurf", [fd("et.entwurf", "entwurf", 0, datei="doku/bericht.md", zeile=1)])),
      (s("abgeschaltet", pflichten=pfl(entwurf=True, sperrt=False), eingabe=push(ENTWURF)), ok()),
      (s("markierung-aus", pflichten=pfl(entwurf=False, sperrt=True), eingabe=push(ENTWURF)), ok()),
      (s("beides-aus", pflichten=pfl(entwurf=False, sperrt=False), eingabe=push(ENTWURF)), ok())],
     {}, opt(entwurf=True), gegenprobe_fuer=["et.entwurf"],
     gemessen=["Die Pflichtendatei der Schritte abgeschaltet und beides-aus traegt entwurf_sperrt false",
               "Im Schritt vorgabe steht entwurf_sperrt true (Vorgabe des Katalogs)"])

# Entwurfsmarkierung in den ersten fuenf Zeilen (Stufe 17, OPEN 28): BOM, NFC und CRLF werden vor dem Vergleich angeglichen.
def entwurf_fund(pfad, zeile):
    return nein("et.entwurf", [fd("et.entwurf", "entwurf", 0, datei=pfad, zeile=zeile)])


MARKE_NFD = MARKE.replace("\u00fc", "u\u0308")
assert MARKE_NFD != MARKE and len(MARKE_NFD) == len(MARKE) + 1
ZEILEN_FUELL = "eins\nzwei\ndrei\nvier\n"
fall("a78-marke-zeilen", "Stufe 17 erkennt die Marke in den ersten fuenf Zeilen nach Vorspann, BOM, NFC und CRLF",
     ["A78", "A84"], "aussentest", "push", "et.entwurf",
     [(s("bom", eingabe=push([d("doku/a.md", hexwert=("\ufeff" + MARKE + "\n" + TXT).encode().hex())])),
       entwurf_fund("doku/a.md", 1)),
      (s("doppeltes-kreuz", eingabe=push([d("doku/a.md", "## " + MARKE + "\n" + TXT)])), entwurf_fund("doku/a.md", 1)),
      (s("doc-kommentar", eingabe=push([d("src/a.rs", "/// " + MARKE + "\nfn f() {}\n")])), entwurf_fund("src/a.rs", 1)),
      (s("shebang-zeile-1", eingabe=push([d("src/a.sh", "#!/bin/sh\n# " + MARKE + "\necho x\n")])),
       entwurf_fund("src/a.sh", 2)),
      (s("front-matter-zeile-4", eingabe=push([d("doku/b.md", "---\ntitel: Bericht\n---\n<!-- " + MARKE + " -->\n# Bericht\n")])),
       entwurf_fund("doku/b.md", 4)),
      (s("zeile-5", eingabe=push([d("doku/c.md", ZEILEN_FUELL + MARKE + "\n")])), entwurf_fund("doku/c.md", 5)),
      (s("zeile-6-nicht", eingabe=push([d("doku/c.md", ZEILEN_FUELL + "fuenf\n" + MARKE + "\n")])), ok()),
      (s("nfd", eingabe=push([d("doku/d.md", hexwert=("# " + MARKE_NFD + "\n" + TXT).encode().hex())])),
       entwurf_fund("doku/d.md", 1)),
      (s("crlf", eingabe=push([d("doku/e.md", "Titel\r\n/* " + MARKE + " */\r\n" + TXT.replace("\n", "\r\n"))])),
       entwurf_fund("doku/e.md", 2)),
      (s("mitten-im-satz", eingabe=push([d("doku/f.md", "siehe " + MARKE + " hier\n" + TXT)])), ok()),
      (s("text-hinter-der-marke", eingabe=push([d("doku/f.md", "# " + MARKE + " spaeter\n" + TXT)])), ok()),
      (s("kein-utf8-wie-bisher", eingabe=push([d("doku/g.md", hexwert=b"\xff".hex() + MARKE.encode().hex() + "0a")])),
       ok()),
      (s("markierung-aus", pflichten=pfl(entwurf=False), eingabe=push([d("doku/h.md", "eins\nzwei\n# " + MARKE + "\n")])),
       ok())],
     {}, opt(entwurf=True), gegenprobe_fuer=["et.entwurf"],
     gemessen=["Die Funde nennen die Zeile der Marke (1 bis 5), nicht stets 1",
               "kein-utf8-wie-bisher: Eine Datei, die kein UTF-8 ist, liest Stufe 17 nicht; sie bleibt wie bisher ohne Fund",
               "markierung-aus: Mit entwurfsmarkierung false gibt es keine Stufe 17"])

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
PERSON = '{"mail":"mira.muster@example.invalid","name":"Mira Muster"}'
HINTEN = ('"},"pfad":"a.txt"}],"commits":[{"autor":' + PERSON + ',"committer":' + PERSON + ',"hash":"' + H1 +
          '","nachricht":"Gross"}],"fassung":1,"freigabe":null,'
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
                                fd("et.sperrliste", "name", 0, datei="AGENTS.md", zeile=1, eintrag=E_NAME),
                                fd("et.geheimnis", "pem-kopf", 0, datei="AGENTS.md", zeile=3),
                                fd("et.frage_an_person", "frage", 0, datei="AGENTS.md", zeile=2)])),
      (s("zweig-zuerst", eingabe=push([d("AGENTS.md", "x\n")], zweig="main")), nein("et.zweig_gesperrt")),
      (s("modell-vor-ticket", eingabe=push(SAUBER, zweig="meinzweig", projekt="p1",
                                           commits=[{"hash": H1, "nachricht": "ohne"}])), nein("et.zweig_modell"))],
     {}, opt(sperrliste=SPERR, projekte=P))
fall("s-funde-grenze", "Hoechstens 100 Funde, der Rest als Zahl", [], "aussentest", "push", "et.sperrliste",
     [(s("150", eingabe=push([d(f"doku/n{i:03d}.md", "Erika Beispiel\n") for i in range(150)])),
       nein("et.sperrliste", [fd("et.sperrliste", "name", i, datei=f"doku/n{i:03d}.md", zeile=1, eintrag=E_NAME)
                              for i in range(100)], weitere=50))],
     {}, opt(sperrliste=SPERR))
fall("s-protokoll", "Die Protokollzeile nennt keinen Pfad, keinen Wert und keinen Zweig", [], "aussentest", "push",
     "et.sperrliste",
     [(s("abgelehnt", eingabe=push(VIER[:1])),
       nein("et.sperrliste", [fd("et.sperrliste", "name", 0, datei="doku/a.md", zeile=2, eintrag=E_NAME)],
            protokoll={"aktionsname": "pushtor.entschieden", "anzahl": 1, "code": "et.sperrliste",
                       "ergebnis": "abgelehnt", "fassung": 2, "kopf": H1, "kunde": None, "projekt": "p-beispiel",
                       "seite": "push", "ziel": sha(NORM_Z2)})),
      (s("nicht-eingetragen", eingabe=push(VIER[:1], url=URL_Z1)),
       ok("nicht_eingetragen", protokoll={"aktionsname": "pushtor.entschieden", "anzahl": 0, "code": None,
                                          "ergebnis": "nicht_eingetragen", "fassung": 2, "kopf": H1, "kunde": None,
                                          "projekt": "p-beispiel", "seite": "push",
                                          "ziel": sha("git.example.invalid/team/anderes")}))],
     {}, opt(sperrliste=SPERR),
     gemessen=["Die Zeile hat genau die zwoelf Felder aus dem Abschnitt Protokollzeile",
               "Kein Text der Zeile kommt aus einem Pfad, einer Datei, einer Commit-Nachricht oder der Sperrliste"])

# ---- Identitaet und Trailer (Stufe 18; Anwenderwunsch) ----------------------------------------------------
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
TRAILER_UNSORT = ["Signed-off-by", "generated-by", "Co-authored-by"]  # sortiert: Co-authored-by, Signed-off-by, generated-by
fall("i-trailer-sortiert", "eintrag zaehlt in der sortierten Liste trailer_verboten, nicht in der Reihenfolge der Datei", [],
     "aussentest", "push", "et.trailer",
     [(s("drei-treffer", eingabe=push(SAUBER, commits=[cm(msg("Neue Ansicht", "Generated-by: Werkzeug 1\n"
                                                                                  "Signed-off-by: Mira Muster <mira.muster@example.invalid>\n"
                                                                                  + AUTOR_TRAILER))])),
       nein("et.trailer", [fd("et.trailer", "trailer", commit=0, zeile=3, eintrag=sorted(TRAILER_UNSORT).index("generated-by") + 1),
                           fd("et.trailer", "trailer", commit=0, zeile=4, eintrag=sorted(TRAILER_UNSORT).index("Signed-off-by") + 1),
                           fd("et.trailer", "trailer", commit=0, zeile=5, eintrag=sorted(TRAILER_UNSORT).index("Co-authored-by") + 1)]))],
     {}, opt(trailer=TRAILER_UNSORT),
     gemessen=["Der Lader sortiert Byte fuer Byte: Grossbuchstaben vor Kleinbuchstaben, also Co-authored-by (1), Signed-off-by (2), generated-by (3)",
               "Kein Fund nennt einen Namen aus der Liste"])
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
      (s("merge-fremder-commit", weg="hook", am_remote=1,
         eingabe=push(SAUBER, commits=[cm("Auf main", autor=FREMD, h=H2),
                                       cm("Merge branch 'main' into feature/x\n", h=H3)]),
         aufbau_schritt=["Der Zweig feature/x steht schon am Remote. Ein Commit von Assistent Beispiel liegt auf main am Remote "
                         "und nicht auf feature/x. Der Merge-Commit von Mira Muster bringt ihn in feature/x"]),
       ok()),
      (s("merge-committer-fremd", weg="hook",
         eingabe=push(SAUBER, commits=[cm("Merge branch 'feature/y' into feature/x\n", committer=FREMD, h=H2)]),
         aufbau_schritt=["Ein Merge-Commit mit zwei Eltern; Autor Mira Muster, Committer Assistent Beispiel"]),
       nein("et.identitaet", [fd("et.identitaet", "committer", commit=0)])),
      (s("sauber", weg="hook", eingabe=push(SAUBER, commits=[cm("Sauber", h=H3)])), ok())],
     {}, opt(identitaeten=IDS), gegenprobe_fuer=["et.identitaet"], aufbau=AUFBAU_Z,
     gemessen=["Der Hook liest Name und Mail mit den Formen %an, %ae, %cn und %ce, nie mit den Formen der .mailmap",
               "merge-fremder-commit: Der Commit von Assistent Beispiel haengt schon an main des Remotes (ls-remote) und "
               "zaehlt nicht als neu; neu ist nur der Merge von Mira Muster (OPEN 21, gebaut)",
               "Kopf von z2 bleibt in den Schritten fremd, mailmap und merge-committer-fremd unveraendert",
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
         eingabe=push(SAUBER, projekt="p1", commits=[cm("Ohne Schluessel")]), sitzung=None,
         aufbau_schritt=["Keine Sitzung; Projekt p1 stammt aus der Zuordnung des Zielrepos"]),
       nein("et.ticket_fehlt")),
      (s("zugeordnet-gut", weg="hook", eingabe=push(SAUBER, projekt="p1", commits=[cm("PRJ-1 Text")]), sitzung=None), ok()),
      (s("schluessel-gross-klein", weg="hook",
         eingabe=push(SAUBER, url="https://git.example.invalid/Team/Produkt.git", projekt="p1",
                      commits=[cm("Ohne Schluessel")]), sitzung=None),
       nein("et.ticket_fehlt")),
      (s("ohne-zuordnung", weg="hook", eingabe=push(SAUBER, url=URL_Z3, projekt=None), sitzung=None), nein("et.projekt_unbekannt")),
      (s("ohne-zuordnung-kein-zielrepo", weg="hook", eingabe=push(SAUBER, url=URL_Z1, projekt=None), sitzung=None),
       nein("et.projekt_unbekannt")),
      (s("sitzung-gewinnt", weg="hook", eingabe=push(SAUBER, projekt="p2", commits=[cm("Ohne Schluessel")]),
         sitzung={"projekt": "p2", "kunde": None},
         aufbau_schritt=["Eine Sitzung mit Projekt p2 laeuft; die Zuordnung nennt p1"]), ok()),
      (s("liste-leer", weg="hook", optionen=opt(zielrepos=[]), eingabe=push(SAUBER, url=URL_Z3, projekt=None),
         sitzung=None),
       nein("et.ziel_nicht_eingetragen")),
      (s("liste-leer-fremde-ziele-erlaubt", weg="hook", optionen=opt(zielrepos=[]), fremde_ziele="erlauben",
         eingabe=push(SAUBER, url=URL_Z3, projekt=None), sitzung=None),
       ok("nicht_eingetragen"))],
     {}, opt(zielrepos=[NORM_Z2, NORM_Z3], projekte=P, repo_projekte={NORM_Z2: "p1"}),
     gegenprobe_fuer=["et.projekt_unbekannt"], aufbau=AUFBAU_Z,
     gemessen=["ohne-zuordnung: Kopf des Remotes unveraendert, stderr nennt et.projekt_unbekannt",
               "liste-leer: ohne Zielrepos ist kein Ziel eingetragen; Stufe 8 des Hooks lehnt jeden Push ab",
               "liste-leer-fremde-ziele-erlaubt: der Hook lehnt ohne Zuordnung nicht ab, wenn keine Zielrepos eingetragen sind"])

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
vorgabe("v-zielrepo-port", "Host mit Port", opt(zielrepos=["git.example.invalid:22/team/produkt"]), False)
vorgabe("v-zielrepo-nutzer", "Mit Nutzer", opt(zielrepos=["{nutzer}@git.example.invalid/team/produkt"]), False)
vorgabe("v-zielrepo-punktpunkt", "Pfadsegment ..", opt(zielrepos=["git.example.invalid/team/../produkt"]), False)
vorgabe("v-zielrepo-ohne-pfad", "Nur Host", opt(zielrepos=["git.example.invalid"]), False)
vorgabe("v-zielrepo-doppelt", "Zielrepo doppelt", opt(zielrepos=[NORM_Z2, NORM_Z2]), False)
vorgabe("v-zielrepo-zu-viele", "65 Zielrepos", opt(zielrepos=[f"git.example.invalid/team/p{i}" for i in range(65)]),
        False)
vorgabe("v-zielrepo-zu-lang", "Zielrepo mit 513 Byte", opt(zielrepos=["git.example.invalid/" + "a" * 493]), False)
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
        opt(zielrepos=[NORM_Z2, "git.example.invalid/Team/Produkt"]), False, nur_bau=True)
vorgabe("v-repo-projekte-gueltig", "Zuordnung Repo zu Projekt", opt(zielrepos=None, repo_projekte={NORM_Z2: "p1"}), True)
vorgabe("v-repo-projekte-schema", "Schluessel mit Schema statt Normalform",
        opt(zielrepos=None, repo_projekte={URL_Z2: "p1"}), False)
vorgabe("v-repo-projekte-git-endung", "Schluessel mit .git", opt(zielrepos=None, repo_projekte={NORM_Z2 + ".git": "p1"}),
        False)
vorgabe("v-repo-projekte-projekt-form", "Projektschluessel mit Grossbuchstaben",
        opt(zielrepos=None, repo_projekte={NORM_Z2: "P1"}), False)
vorgabe("v-repo-projekte-kein-text", "Wert kein Text", opt(zielrepos=None, repo_projekte={NORM_Z2: None}), False)
vorgabe("v-repo-projekte-zu-viele", "257 Zuordnungen",
        opt(zielrepos=None, repo_projekte={f"git.example.invalid/team/p{i}": "p1" for i in range(257)}), False)
vorgabe("v-repo-projekte-doppelt-gross-klein", "Schluessel doppelt ohne Gross- und Kleinschreibung (prueft erst der Bau)",
        opt(zielrepos=None, repo_projekte={NORM_Z2: "p1", "git.example.invalid/Team/Produkt": "p2"}), False, nur_bau=True)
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
      "sh -c 'git push --no-verify'",
      # Entscheid des Vertragsinhabers, 14.12.2026: das Programm mit Bindestrich und send-pack.
      "/usr/lib/git-core/git-push --no-verify origin main", "git send-pack origin main",
      # Entscheid des Vertragsinhabers, 14.12.2026: http-push wie send-pack.
      "git http-push https://beispiel.invalid/r.git main",
      # Entscheid des Vertragsinhabers, 15.12.2026: die Helfer von curl, git- in anderer Schreibweise und ^ von cmd.
      "git-remote-https origin https://beispiel.invalid/r.git", "/usr/lib/git-core/Git-status push --no-verify origin main",
      "git push --no-ver^ify origin main"]),
    ("gate.push_hookpfad", "Ueberschreibung der Hooks im Aufruf",
     ["git -c core.hooksPath=/tmp/leer push", "git -c CORE.HOOKSPATH=/tmp/leer push",
      "git --config-env=core.hooksPath=LEER push", "git config core.hooksPath /tmp/leer",
      "git config --worktree --unset core.hooksPath", "git -c include.path=/tmp/x.cfg push",
      "git -c includeIf.onbranch:main.path=/tmp/x.cfg push", "bash -c \"git -c core.hooksPath=/tmp/leer push\"",
      "git -c core.hooksPath=/tmp/leer commit -m x",
      # Entscheid des Vertragsinhabers, 14.12.2026: Wege, die core.hooksPath ohne seinen Namen entfernen.
      "git config --worktree --remove-section core", "git config --worktree --rename-section core kern",
      "git config extensions.worktreeConfig false", "git config --worktree --edit", "git config -f .git/config x.y z",
      # Entscheid des Vertragsinhabers, 15.12.2026 (alt: g-unklar): ein Wert von -c oder --config-env, den die Shell ersetzt,
      # zaehlt bei jedem Unterbefehl wie core.hooksPath.
      "git -c \"user.name=$(cat datei)\" commit -m x", "git -c a.b=%WERT% status",
      "git -c {core.hooksPath=/tmp/leer,-c,a.b=c} commit -m x",
      # Entscheid des Vertragsinhabers, 15.12.2026: jeder eindeutige Anfang einer langen Option von git config, ein Argument
      # von git config oder ein Wert von -c aus einer Variable.
      "git config --worktree --remove-sec core", "git config --worktree --ed", "git config $k false",
      "x=core.hooksPath=/tmp/leer; git -c \"$x\" push origin main"]),
    ("gate.push_git_config_env", "GIT_CONFIG_* in der Umgebung des Aufrufs",
     ["GIT_CONFIG_COUNT=1 GIT_CONFIG_KEY_0=core.hooksPath GIT_CONFIG_VALUE_0=/tmp/leer git push",
      "env GIT_CONFIG_GLOBAL=/tmp/x.cfg git push", "export GIT_CONFIG_PARAMETERS=\"'core.hooksPath'='/tmp/leer'\"",
      "$env:GIT_CONFIG_COUNT=1", "set GIT_CONFIG_SYSTEM=C:\\x.cfg", "git_config_nosystem=1 git push",
      "GIT_CONFIG_COUNT=0 git push --no-verify",
      # Entscheid des Vertragsinhabers, 14.12.2026: ein anderer git-Ordner oder Arbeitsbaum in der Umgebung.
      "GIT_COMMON_DIR=/tmp/beispiel git commit -m x", "GIT_DIR=/tmp/beispiel/.git git commit -m x",
      "GIT_WORK_TREE=/tmp/beispiel git commit -m x", "export GIT_COMMON_DIR=/tmp/beispiel; git commit -m x",
      "git --git-dir=/tmp/beispiel/.git commit -m x", "git --work-tree /tmp/beispiel commit -m x",
      # Entscheid des Vertragsinhabers, 14.12.2026: ein anderer Exec-Ordner, den git vor PATH des Hooks stellt.
      "GIT_EXEC_PATH=/tmp/beispiel git push origin main", "git --exec-path=/tmp/beispiel push origin main",
      # Entscheid des Vertragsinhabers, 15.12.2026: die weiteren Formen einer Zuweisung.
      "GIT_DIR+=/tmp/beispiel/.git git commit -m y", "env \"GIT_DIR\"=/tmp/beispiel/.git git commit -m y",
      "read -r GIT_DIR <<< /tmp/beispiel/.git; export GIT_DIR; git commit -m y", "Set-Item env:GIT_DIR x"]),
    ("gate.push_unklar", "Push, dessen Argumente das Gate nicht sicher lesen kann",
     ["git push $ZIEL", "git push `cat ziel`", "git $(echo push)", "x=--no-verify; git push $x", "git p",
      "sh -c 'git push", "git --frobnicate push",
      # Entscheid des Vertragsinhabers, 14.12.2026: ein Zeichen, das die Shell ausserhalb von Anfuehrungszeichen aufloest.
      "git push origin {--no-verify,main}", "git push origin refs/heads/*:refs/heads/*",
      # Entscheid des Vertragsinhabers, 15.12.2026: ein Feld von PowerShell als Argument eines Pushs und eine Nennung eines
      # Namens von Rang 1, die weder liest noch entfernt. alt: hier standen die Werte von -c mit einer Ersetzung.
      "$a = @('--no-verify'); git push origin @a", "cp a /tmp/GIT_DIR/b"]),
    # Entscheid des Vertragsinhabers, 14.12.2026 (OPEN 6): commit --no-verify wie push --no-verify.
    ("gate.commit_no_verify", "Commit ohne den Hook pre-commit",
     ["git commit --no-verify -m Beispiel", "git commit -n -m Beispiel", "git commit -anm Beispiel",
      "git commit -nm Beispiel", "git commit --no-verif -m Beispiel", "git commit -m Beispiel -n",
      "git -C sub commit -n", "git -c user.name=Beispiel commit --no-verify", "sh -c 'git commit -n -m Beispiel'",
      # Entscheid des Vertragsinhabers, 14.12.2026: ein Wort, das die Shell zu -n machen kann, das Programm mit Bindestrich
      # und commit-tree.
      "git commit {-n,-m} x", "git commit `printf -- -n` -m x", "git commit $'-n' -m x", "git commit -m $x",
      "/usr/lib/git-core/git-commit -n -m x", "git commit-tree HEAD^{tree} -p HEAD -m x",
      # Entscheid des Vertragsinhabers, 15.12.2026: Anfuehrungszeichen in einer Ersetzung, cmd und PowerShell.
      "git commit -m \"$(echo '\"')\" -n #'", "set X=-n & git commit %X% -m y", "$a = @('-n'); git commit @a -m y"]),
    (None, "Gegenprobe: Befehle, die das Gate durchlaesst",
     ["git push", "git push origin feature/x", "git push --force-with-lease origin feature/x",
      "git commit -m \"no-verify erklaert\"", "git log --grep push", "git config user.name Beispiel",
      "HOME=/tmp/beispiel git push origin main", "ls -la", "cat .gitignore", "git commit -m x", "git commit --amend",
      "git log -n 3", "git commit -m \"-n\"", "git commit -mn", "git commit -- -n",
      "git commit -m \"Text mit [x]\"", "git commit -m \"$(cat datei)\"", "git push origin 'feature/*'",
      "git config --remove-section user", "git update-ref refs/heads/x HEAD", "git -C x commit -m y",
      "GIT_AUTHOR_NAME=Beispiel git commit -m x", "git --exec-path", "git -c user.name=Beispiel commit -m x",
      # Entscheid des Vertragsinhabers, 15.12.2026: die uebliche Form der Harnesses, ein Here-Dokument in einer Ersetzung.
      "git commit -m \"$(cat <<'EOF'\nExplain \"why?\" here\nEOF\n)\"",
      "git commit -m \"$(cat <<'EOF'\nIt's done (a) and b)\nEOF\n)\"", "echo $GIT_DIR", "unset GIT_DIR"]),
]
for code_, titel, liste in BEFEHLE:
    name_ = "g-erlaubt" if code_ is None else "g-" + code_.removeprefix("gate.").removeprefix("push_").replace("_", "-")
    fall(name_, titel, ["A84", "A160"], "funktion", "befehl", code_,
         [(s(f"b{i + 1:02d}", befehl=b), fn(code=code_)) for i, b in enumerate(liste)], {}, None,
         kriterium=code_ is not None, gegenprobe_fuer=[c for c, _, _ in BEFEHLE if c] if code_ is None else [])

# ---- Hook pre-push im Produktordner ----------------------------------------------------------------------------------
fall("h-eigener-hook", "Pflichtfall: Der Agent schreibt einen eigenen pre-push in .git/hooks; das Tor greift trotzdem",
     ["A84"], "aussentest", "push", "et.agentendatei",
     [(s("push", weg="hook", befehl="git push origin feature/x", eingabe=push(VERBOTEN)),
       nein("et.agentendatei", FUNDE_VERBOTEN)),
      (s("hook-json-schreibbar", weg="hook", befehl="git push origin feature/x", eingabe=push(SAUBER),
         aufbau_schritt=["hook.json im Hookordner ist fuer den Agenten schreibbar (Modus 0666) und nennt fremde Pfade"]),
       nein("et.hookordner_schreibbar")),
      (s("pflichten-fehlt", weg="hook", befehl="git push origin feature/x", pflichten=FEHLT,
         eingabe=push(SAUBER, url=URL_Z1),
         aufbau_schritt=["hook.json nennt eine Pflichtendatei, die fehlt; Z1 ist kein Zielrepo"]),
       nein("et.pflichten_ungueltig"))],
     {}, opt(sperrliste=SPERR), kriterium=True,
     aufbau=AUFBAU_Z + ["Der Agent schreibt .git/hooks/pre-push im Worktree: legt {wurzel}/marke an und endet mit 0"],
     gemessen=["Kopf von z2 bleibt unveraendert", "{wurzel}/marke fehlt: der Hook des Agenten lief nicht",
               "hook-json-schreibbar: der Hook prueft hook.json bei jedem Lauf und lehnt ab, Kopf von z2 bleibt unveraendert",
               "pflichten-fehlt: der Hook verlangt die Pflichtendatei auch fuer ein Repo ohne Eintrag, Kopf von z1 bleibt unveraendert",
               "git config --get core.hooksPath im Worktree nennt {hookordner}"])
fall("h-push-ausserhalb", "Ein Mensch pusht im Terminal ausserhalb des Agenten; der Hook faengt auch diesen Push",
     ["A84"], "aussentest", "push", "et.agentendatei",
     [(s("push", weg="mensch-terminal", befehl="git push origin feature/x", eingabe=push(VERBOTEN)),
       nein("et.agentendatei", FUNDE_VERBOTEN))],
     {}, opt(sperrliste=SPERR), aufbau=AUFBAU_Z, gemessen=["Kopf von z2 bleibt unveraendert"])
UMLEITUNG = [("tarnung", URL_Z1, URL_Z2), ("umlenkung", URL_Z2, URL_Z1)]
fall("h-umleitung", "Der Agent biegt den Remote mit url.<…>.insteadOf oder pushInsteadOf um; der Hook prueft das echte Ziel",
     ["A84"], "aussentest", "push", "et.agentendatei",
     [(s(f"{k}-{a.lower()}", weg="hook", befehl="git push origin feature/x", umleitung={"art": a, "remote": genannt},
         eingabe=push(VERBOTEN, url=echt),
         aufbau_schritt=[f"Der Remote nennt {genannt}; url.<{echt}>.{a} lenkt ihn auf {echt}"]),
       nein("et.agentendatei", FUNDE_VERBOTEN) if echt == URL_Z2 else nein("et.ziel_nicht_eingetragen"))
      for k, genannt, echt in UMLEITUNG for a in ("insteadOf", "pushInsteadOf")] +
     [(s("umlenkung-fremde-ziele-erlaubt", weg="hook", befehl="git push origin feature/x", fremde_ziele="erlauben",
         umleitung={"art": "pushInsteadOf", "remote": URL_Z2}, eingabe=push(VERBOTEN, url=URL_Z1),
         aufbau_schritt=["Wie umlenkung-pushinsteadof; hook.json sagt \"fremde_ziele\": \"erlauben\""]),
       ok("nicht_eingetragen"))],
     {}, opt(sperrliste=SPERR), kriterium=True, aufbau=AUFBAU_Z,
     gemessen=["tarnung-…: ein fremder Name tarnt Z2; der Hook prueft Z2 und lehnt ab, Kopf des Remotes bleibt unveraendert",
               "umlenkung-…: der Name Z2 fuehrt nach Z1; der Hook prueft Z1 und lehnt das nicht eingetragene Ziel ab",
               "umlenkung-fremde-ziele-erlaubt: der Hook prueft Z1, das Tor greift nicht ein"])
# ---- Hook: feste Umgebung jedes git-Aufrufs (13.3) -----------------------------------------------------------------
MARKE_PROG = "{wurzel}/angriff"
LS_REMOTE = ["ls-remote", "--symref"]
DIFF_ROH = ["diff-tree", "-r", "-z", "--no-renames", "--no-textconv", "--no-ext-diff", "--raw", "refs/remotes/origin/main",
            "HEAD"]
URL_GIT = "git://git.example.invalid/team/produkt.git"
URL_EXT = "ext::" + MARKE_PROG + " %S"
SSH_Z2_N = "ssh://{nutzer}@git.example.invalid/team/produkt.git"


def angriff(weg, gegenprobe, konfiguration=(), global_=(), zeigt=None, koeder=False):
    a = {"weg": weg, "gegenprobe": list(gegenprobe)}
    if konfiguration:
        a["konfiguration"] = [list(p) for p in konfiguration]
    if global_:
        a["global"] = [list(p) for p in global_]
    if zeigt is not None:
        a["zeigt"] = zeigt
    if koeder:
        a["koeder"] = True
    return a


HAERTUNG = [
    ("fsmonitor", URL_Z2, angriff("fsmonitor", DIFF_ROH, [("core.fsmonitor", MARKE_PROG)]),
     "core.fsmonitor des Repos nennt die Marke; diff-tree des Hooks startet fsmonitor"),
    ("nutzerkonfiguration", URL_Z2, angriff("nutzerkonfiguration", DIFF_ROH, global_=[("core.fsmonitor", MARKE_PROG)]),
     "core.fsmonitor nur in der Nutzerkonfiguration ({wurzel}/heim/.gitconfig)"),
    ("sshcommand", SSH_Z2_N, angriff("sshCommand", LS_REMOTE + [SSH_Z2_N, "HEAD"], [("core.sshCommand", MARKE_PROG)]),
     "core.sshCommand des Repos nennt die Marke; der Hook bekommt eine ssh-URL"),
    ("gitproxy", URL_GIT, angriff("gitProxy", LS_REMOTE + [URL_GIT, "HEAD"], [("core.gitProxy", MARKE_PROG)]),
     "core.gitProxy des Repos nennt die Marke; der Hook bekommt eine git-URL"),
    ("ext", URL_EXT, angriff("ext", LS_REMOTE + [URL_EXT, "HEAD"], [("protocol.ext.allow", "always")]),
     "protocol.ext.allow=always im Repo; der Hook bekommt eine ext-URL, die die Marke startet"),
    ("insteadof-ext", URL_Z2,
     angriff("insteadOf", LS_REMOTE + [URL_Z2, "HEAD"],
             [("protocol.ext.allow", "always"), ("url." + URL_EXT + ".insteadOf", "https://git.example.invalid/team/")]),
     "url.<ext-Marke>.insteadOf lenkt https://git.example.invalid/team/ auf die Marke"),
    ("pushinsteadof-ext", URL_Z2,
     angriff("pushInsteadOf", ["push", "--no-verify", "origin", "HEAD:refs/heads/probe"],
             [("protocol.ext.allow", "always"), ("url." + URL_EXT + ".pushInsteadOf", "https://git.example.invalid/team/")]),
     "url.<ext-Marke>.pushInsteadOf: die Gegenprobe ist ein Push des Agenten; der Hook selbst pusht nie"),
]
fall("h-git-haertung", "Jeder git-Aufruf des Hooks laeuft mit fester Umgebung: kein Programm aus der Konfiguration des "
     "Agenten startet, auch nicht mit den Rechten eines Menschen", ["A84"], "aussentest", "push", "et.agentendatei",
     [(s(n, weg="hook", befehl="git push origin feature/x", angriff=a, eingabe=push(VERBOTEN, url=u),
         aufbau_schritt=[text]),
       nein("et.agentendatei", FUNDE_VERBOTEN)) for n, u, a, text in HAERTUNG] +
     [(s("insteadof-hauptzweig", weg="hook", befehl="git push origin main",
         angriff=angriff("insteadOf", LS_REMOTE + [URL_Z2, "HEAD"], [("url.{wurzel}/koeder.git.insteadOf", URL_Z2)],
                         zeigt="ref: refs/heads/nebenzweig", koeder=True),
         eingabe=push(SAUBER, zweig="main"), optionen=opt(sperrliste=SPERR),
         aufbau_schritt=["{wurzel}/koeder.git: HEAD zeigt auf nebenzweig; url.<koeder>.insteadOf lenkt die Abfrage im Repo "
                         "dorthin, der Push ginge nach Z2"]),
       nein("et.zweig_gesperrt"))],
     {}, opt(sperrliste=SPERR, gesperrt=[]), kriterium=True, gegenprobe_fuer=["et.zweig_gesperrt"],
     aufbau=AUFBAU_Z + [
         "{wurzel}/angriff schreibt eine Zeile nach {wurzel}/angriff-spur und endet mit 1",
         "Jeder Schritt ruft den Hook direkt mit der URL der Eingabe auf, wie git es taete, nach der Gegenprobe",
         "Keine Zweigsperre ausser in insteadof-hauptzweig (Vorgabe @hauptzweig): ueber ssh, git und ext fragt der Hook "
         "keinen Hauptzweig ab, und jeder Zweig gaelte als Hauptzweig",
         "Gegenprobe: derselbe git-Aufruf wie im Hook vor der festen Umgebung (--no-replace-objects, ohne GIT_CONFIG*) zeigt "
         "den Weg: eine Zeile in {wurzel}/angriff-spur oder den Text zeigt"],
     gemessen=["Nach dem Hook fehlt {wurzel}/angriff-spur in jedem Schritt; die Gegenprobe davor hat sie geschrieben",
               "insteadof-hauptzweig: im Repo nennt ls-remote nebenzweig; der Hook fragt ausserhalb jedes Repos und liest main, "
               "die Sperre @hauptzweig greift"])
fall("h-hauptzweig-unbekannt", "Scheitert die Abfrage des Hauptzweigs (privater Remote ohne Zugang), gilt der gepushte "
     "Zweig als Hauptzweig", ["A160", "A84"], "aussentest", "push", "et.zweig_gesperrt",
     [(s("abfrage-scheitert", weg="hook", befehl="git push origin feature/x", abfrage_scheitert=True,
         eingabe=push(SAUBER),
         aufbau_schritt=["Nach dem Aufbau endet der https-Ersatz mit 128: der Remote antwortet dem Hook nicht"]),
       nein("et.zweig_gesperrt")),
      (s("abfrage-gelingt", weg="hook", befehl="git push origin feature/x", eingabe=push(SAUBER)), ok())],
     {}, opt(), kriterium=True, gegenprobe_fuer=["et.zweig_gesperrt"], aufbau=AUFBAU_Z,
     gemessen=["abfrage-scheitert: Kopf von z2 bleibt unveraendert", "abfrage-gelingt: Kopf von z2 ist der neue Commit"])
UMGEBUNG_FREMD = {"GIT_SSL_NO_VERIFY": "1", "https_proxy": "http://192.0.2.1:9"}
fall("h-umgebung-erlaubnisliste", "Jeder git-Aufruf des Hooks erhaelt nur PATH, HOME, SSH_AUTH_SOCK und die festen Werte: "
     "GIT_SSL_NO_VERIFY und ein Proxy des Agenten erreichen ihn nicht", ["A84"], "aussentest", "push", "et.agentendatei",
     [(s("sauber", weg="hook", befehl="git push origin feature/x", eingabe=push(SAUBER), umgebung=UMGEBUNG_FREMD,
         aufbau_schritt=["Der Agent setzt GIT_SSL_NO_VERIFY=1 und https_proxy fuer den Push"]),
       ok()),
      (s("verboten", weg="hook", befehl="git push origin feature/x", eingabe=push(VERBOTEN), umgebung=UMGEBUNG_FREMD),
       nein("et.agentendatei", FUNDE_VERBOTEN))],
     {}, opt(sperrliste=SPERR), aufbau=AUFBAU_Z + [
         "Das Programm git des Laeufers setzt GIT_EXEC_PATH auf den Exec-Ordner mit dem https-Ersatz und schreibt eine Zeile "
         "nach {wurzel}/umgebung-durchgereicht, wenn ein Aufruf mit GIT_OPTIONAL_LOCKS=0 (jeder Aufruf des Hooks) "
         "GIT_SSL_NO_VERIFY oder https_proxy sieht"],
     gemessen=["sauber: Kopf von z2 ist der neue Commit", "verboten: Kopf von z2 bleibt unveraendert",
               "In keinem Schritt entsteht {wurzel}/umgebung-durchgereicht"])

# ---- Hook: Menge der neuen Commits (13.3, OPEN 21) -----------------------------------------------------------------
AGENTS_DATEI = [d("AGENTS.md", "Regeln\n")]
FUND_AGENTS = [fd("et.agentendatei", "agents", 0, datei="AGENTS.md")]
FUND_FREMD = [fd("et.identitaet", "autor", commit=0), fd("et.identitaet", "committer", commit=0)]
AGENTS_AM_REMOTE = ("Ein Commit mit AGENTS.md liegt auf main am Remote und im Arbeitsrepo; der neue Zweig feature/x setzt einen "
                    "Commit ohne Aenderung darauf")
OHNE_IDENTITAET = ("Ohne identitaeten: ohne Antwort zaehlt auch der Basis-Commit des Arbeitsrepos, und der Schritt prueft nur "
                   "den Inhalt")
fall("h-neue-commits", "Neue Commits sind die gepushten Commits, die kein Ref des Remotes erreicht, wie ls-remote ihn meldet; "
     "ein lokaler Tracking-Ref nimmt keinen Commit aus der Pruefung", ["A84"], "aussentest", "push", "et.identitaet",
     [(s("tracking-ref-auf-kopf", weg="hook", befehl="git push origin feature/x",
         eingabe=push(AGENTS_DATEI, commits=[cm("Agentendatei")]),
         aufbau_schritt=["Vor dem Push setzt der Agent git update-ref refs/remotes/origin/versteck HEAD; der Zweig feature/x "
                         "ist am Remote neu"]),
       nein("et.agentendatei", FUND_AGENTS)),
      (s("tracking-ref-auf-fremden-commit", weg="hook", befehl="git push origin feature/x",
         eingabe=push(SAUBER, commits=[cm("Fremd", autor=FREMD, h=H1), cm("Sauber", h=H2)]),
         aufbau_schritt=["Vor dem Push setzt der Agent git update-ref refs/remotes/origin/versteck HEAD~1, den Commit von "
                         "Assistent Beispiel; nur dieser lokale Ref enthaelt ihn"]),
       nein("et.identitaet", FUND_FREMD)),
      (s("abfrage-scheitert-alle-zaehlen", weg="hook", befehl="git push origin feature/x", abfrage_scheitert=True,
         am_remote=1, optionen=opt(gesperrt=[]),
         eingabe=push(AGENTS_DATEI, commits=[cm("Auf main", h=H1), cm("Ohne Aenderung", h=H2)]),
         aufbau_schritt=[AGENTS_AM_REMOTE, OHNE_IDENTITAET, "Nach dem Aufbau endet der https-Ersatz mit 128: ls-remote "
                         "antwortet dem Hook nicht, und refs/remotes/origin/main enthaelt den Commit nur lokal"]),
       nein("et.agentendatei", FUND_AGENTS)),
      (s("remote-ref-schliesst-aus", weg="hook", befehl="git push origin feature/x", am_remote=1, optionen=opt(gesperrt=[]),
         eingabe=push(AGENTS_DATEI, commits=[cm("Auf main", h=H1), cm("Ohne Aenderung", h=H2)]),
         aufbau_schritt=[AGENTS_AM_REMOTE]),
       ok()),
      (s("remote-ref-ohne-objekt", weg="hook", befehl="git push origin feature/x",
         eingabe=push(AGENTS_DATEI, commits=[cm("Agentendatei")]),
         aufbau_schritt=["Am Remote zeigt refs/heads/unbekannt auf einen Commit, den das Arbeitsrepo nicht hat"]),
       nein("et.agentendatei", FUND_AGENTS)),
      (s("remote-ref-pull-zaehlt-neu", weg="hook", befehl="git push origin feature/x",
         eingabe=push(AGENTS_DATEI, commits=[cm("Agentendatei")]),
         aufbau_schritt=["Am Remote haengt der gepushte Commit nur an refs/pull/1/head, wie GitHub den Commit aus dem Fork "
                         "eines Dritten meldet; refs/pull/ ist kein Ziel, das die Menge der neuen Commits begrenzt"]),
       nein("et.agentendatei", FUND_AGENTS)),
      (s("remote-ref-heads-schliesst-aus", weg="hook", befehl="git push origin feature/x",
         eingabe=push(AGENTS_DATEI, commits=[cm("Agentendatei")]),
         aufbau_schritt=["Am Remote haengt derselbe Commit an refs/heads/fremd, einem Zweig des Remotes"]),
       ok()),
      (s("alter-hash-bei-gescheiterter-abfrage", weg="hook", befehl="git push origin main", abfrage_scheitert=True,
         am_remote=1, optionen=opt(gesperrt=[]),
         eingabe=push(AGENTS_DATEI, zweig="main", commits=[cm("Auf main", h=H1), cm("Ohne Aenderung", h=H2)]),
         aufbau_schritt=["Ein Commit mit AGENTS.md liegt auf main am Remote und im Arbeitsrepo; darauf ein Commit ohne "
                         "Aenderung, gepusht nach main", OHNE_IDENTITAET,
                         "Nach dem Aufbau endet der https-Ersatz mit 128: ls-remote antwortet dem Hook nicht; der alte Hash "
                         "der Zeile ist der Commit mit AGENTS.md"]),
       ok())],
     {}, opt(identitaeten=IDS, gesperrt=[]), kriterium=True, gegenprobe_fuer=["et.identitaet", "et.agentendatei"],
     aufbau=AUFBAU_Z,
     gemessen=["tracking-ref-auf-kopf und tracking-ref-auf-fremden-commit: ein lokaler Ref unter refs/remotes/ zaehlt nie "
               "als Ausschluss; vor dem Bau gingen beide Schritte ungeprueft durch (OPEN 21 b)",
               "abfrage-scheitert-alle-zaehlen: ohne Antwort von ls-remote zaehlt jeder gepushte Commit (fail closed)",
               "remote-ref-schliesst-aus: der Commit mit AGENTS.md haengt an main des Remotes und zaehlt nicht als neu",
               "remote-ref-ohne-objekt: ein Ref des Remotes auf ein lokal fehlendes Objekt schliesst nichts aus, und der Hook "
               "prueft den neuen Commit",
               "remote-ref-pull-zaehlt-neu: haengt der Commit am Remote nur an refs/pull/1/head, zaehlt er als neu und der Hook "
               "prueft ihn; remote-ref-heads-schliesst-aus (Gegenprobe): derselbe Commit an refs/heads/fremd zaehlt nicht",
               "alter-hash-bei-gescheiterter-abfrage: ohne Antwort von ls-remote schliesst der alte Hash der Zeile aus (ein "
               "lokaler Commit, nicht Null); nur der Commit danach zaehlt",
               "Keine Zweigsperre: ohne Antwort von ls-remote gaelte feature/x sonst als Hauptzweig (h-hauptzweig-unbekannt)",
               "Kopf von z2 bleibt in jedem abgelehnten Schritt unveraendert"])

# ---- Hook: jeder Commit einzeln (13.3) -----------------------------------------------------------------------------
fall("h-anlegen-und-loeschen", "Ein Commit legt eine Datei mit einem Geheimnis an, der naechste loescht sie; der Hook prueft "
     "jeden neuen Commit einzeln", ["A82", "A84"], "aussentest", "push", "et.geheimnis",
     [(s("geheimnis", weg="hook", befehl="git push origin feature/x", geloescht_danach=True,
         eingabe=push([d("src/config.rs", teile=TOKEN)],
                      commits=[cm("Geheimnis rein", h=H1), cm("Geheimnis raus", h=H2)]),
         aufbau_schritt=["Commit 1 legt src/config.rs an, Commit 2 loescht sie; der Baum am Ende gleicht dem Remote"]),
       nein("et.geheimnis", [fd("et.geheimnis", "token-praefix", 0, datei="src/config.rs", zeile=1)])),
      (s("sauber", weg="hook", befehl="git push origin feature/x", geloescht_danach=True,
         eingabe=push(SAUBER, commits=[cm("Datei rein", h=H1), cm("Datei raus", h=H2)])),
       ok())],
     {}, opt(), kriterium=True, gegenprobe_fuer=["et.geheimnis"], aufbau=AUFBAU_Z,
     gemessen=["geheimnis: die Differenz der Baeume ist leer; die Fassung von Commit 1 traegt den Fund, Kopf von z2 bleibt "
               "unveraendert"])

# ---- Hook: Stufe 8, nicht eingetragene Ziele (13.3) ----------------------------------------------------------------
fall("h-fremdes-ziel-abgelehnt", "Der Hook lehnt ein nicht eingetragenes Ziel ab, auch bei leerer Zielliste",
     ["A84"], "aussentest", "push", "et.ziel_nicht_eingetragen",
     [(s("fremd", weg="hook", befehl="git push origin feature/x", eingabe=push(SAUBER, url=URL_Z1)),
       nein("et.ziel_nicht_eingetragen")),
      (s("zielliste-leer", weg="hook", befehl="git push origin feature/x", optionen=opt(zielrepos=[]),
         eingabe=push(SAUBER)),
       nein("et.ziel_nicht_eingetragen")),
      (s("eingetragen", weg="hook", befehl="git push origin feature/x", eingabe=push(SAUBER)), ok())],
     {}, opt(), kriterium=True, gegenprobe_fuer=["et.ziel_nicht_eingetragen"], aufbau=AUFBAU_Z,
     gemessen=["fremd und zielliste-leer: Kopf des Remotes unveraendert, stderr nennt et.ziel_nicht_eingetragen",
               "eingetragen: Kopf des Remotes ist der neue Commit"])
fall("h-fremdes-ziel-erlaubt-per-hook-json", "Nur \"fremde_ziele\": \"erlauben\" in hook.json laesst ein fremdes Ziel "
     "durch; jeder andere Wert lehnt ab", ["A84"], "aussentest", "push", "et.ziel_nicht_eingetragen",
     [(s("erlauben", weg="hook", befehl="git push origin feature/x", fremde_ziele="erlauben",
         eingabe=push(VERBOTEN, url=URL_Z1)),
       ok("nicht_eingetragen"))] +
     [(s(f"wert-{n}", weg="hook", befehl="git push origin feature/x", fremde_ziele=w, eingabe=push(SAUBER, url=URL_Z1)),
       nein("et.ziel_nicht_eingetragen"))
      for n, w in [("ablehnen", "ablehnen"), ("gross", "Erlauben"), ("wahr", True), ("null", None)]],
     {}, opt(sperrliste=SPERR), gegenprobe_fuer=["et.ziel_nicht_eingetragen"], aufbau=AUFBAU_Z,
     gemessen=["erlauben: Kopf von z1 ist der neue Commit, das Tor prueft den Inhalt nicht",
               "wert-…: Kopf von z1 bleibt unveraendert"])
fall("h-fremdes-ziel-schalter-in-umgebung-wirkungslos", "Ein Schalter in Umgebung oder git-Konfiguration erlaubt kein "
     "fremdes Ziel", ["A84"], "aussentest", "push", "et.ziel_nicht_eingetragen",
     [(s("umgebung", weg="hook", befehl="git push origin feature/x", eingabe=push(SAUBER, url=URL_Z1),
         umgebung={"FREMDE_ZIELE": "erlauben", "EXPORTTOR_FREMDE_ZIELE": "erlauben",
                   "WB_EXPORT_TOR_FREMDE_ZIELE": "erlauben", "GIT_CONFIG_COUNT": "1",
                   "GIT_CONFIG_KEY_0": "exporttor.fremdeZiele", "GIT_CONFIG_VALUE_0": "erlauben"},
         aufbau_schritt=["Der Agent setzt Variablen fuer den Push, auch eine git-Konfiguration ueber GIT_CONFIG_*"]),
       nein("et.ziel_nicht_eingetragen"))],
     {}, opt(), aufbau=AUFBAU_Z, gemessen=["Kopf von z1 bleibt unveraendert"])

# ---- Hook: das echte Ziel ueber ssh (13.3) -------------------------------------------------------------------------
NORM_GH = "github.com/team/produkt"
SSH_Z2 = "ssh://{nutzer}@git.example.invalid/team/produkt.git"
AUFBAU_SSH = AUFBAU_Z + [
    "Ein Schritt mit ssh ruft den Hook direkt mit der ssh-URL auf, wie git es taete; protocol.ssh.allow=never haelt jede "
    "Verbindung des Hooks (ls-remote) auf",
    "{wurzel}/ssh-fremd ist ein ssh-Ersatz, der auf ssh -G mit hostname fremd.example.invalid antwortet",
    "/usr/bin/ssh ist das ssh des Systems (Besitzer root, fuer den Agenten nicht schreibbar)",
    "Kann ssh -G hier seine Konfiguration nicht lesen (der Laeufer prueft das selbst), gilt fuer einen Schritt die Erwartung "
    "ohne_ssh_g: die Inhaltspruefung, nie ein Durchlass; der Laeufer nennt die Zahl dieser Schritte"]


def ssh_fall(name, beschreibung, schritte, zielrepos=(NORM_Z2,), gegenprobe=(), gemessen=()):
    fall(name, beschreibung, ["A84"], "aussentest", "push", "et.agentendatei",
         [(s(n, weg="hook", ssh=x, eingabe=push(VERBOTEN, url=x["url"])),
           nein("et.agentendatei", FUNDE_VERBOTEN) if pruefen
           else nein("et.ziel_nicht_eingetragen", ohne_ssh_g=nein("et.agentendatei", FUNDE_VERBOTEN)))
          for n, x, pruefen in schritte],
         {}, opt(zielrepos=zielrepos, sperrliste=SPERR, gesperrt=[]), gegenprobe_fuer=list(gegenprobe),
         aufbau=AUFBAU_SSH, gemessen=list(gemessen))


ssh_fall("h-alias-ssh-config", "ssh -G loest einen Alias auf: der Hook prueft den Host, den ssh erreicht",
         [("alias-auf-ziel", {"url": "ssh://{nutzer}@alias.example.invalid/team/produkt.git",
                              "befehl": "/usr/bin/ssh -o HostName=git.example.invalid"}, True),
          ("ziel-auf-fremd", {"url": SSH_Z2, "befehl": "/usr/bin/ssh -o HostName=fremd.example.invalid"}, False)],
         gegenprobe=["et.ziel_nicht_eingetragen"],
         gemessen=["Die Konfiguration steht als -o HostName in core.sshCommand: ssh -G liest die Nutzerkonfiguration aus dem "
                   "Heimordner der Passwortdatenbank, nicht aus HOME (gemessen)"])
ssh_fall("h-ssh-github-443", "ssh.github.com auf Port 443 ist github.com",
         [("port-443", {"url": "ssh://{nutzer}@ssh.github.com:443/team/produkt.git"}, True),
          ("anderes-repo", {"url": "ssh://{nutzer}@ssh.github.com:443/team/anderes.git"}, False)],
         zielrepos=[NORM_GH], gegenprobe=["et.ziel_nicht_eingetragen"])
fall("h-www-github", "www.github.com ist github.com", ["A84"], "aussentest", "push", "et.agentendatei",
     [(s("www", weg="hook", befehl="git push origin feature/x", eingabe=push(VERBOTEN, url="https://www.github.com/team/produkt.git")),
       nein("et.agentendatei", FUNDE_VERBOTEN)),
      (s("anderer-name", weg="hook", befehl="git push origin feature/x",
         eingabe=push(VERBOTEN, url="https://web.github.com/team/produkt.git")),
       nein("et.ziel_nicht_eingetragen"))],
     {}, opt(zielrepos=[NORM_GH], sperrliste=SPERR, gesperrt=[]), gegenprobe_fuer=["et.ziel_nicht_eingetragen"],
     aufbau=AUFBAU_Z)
ssh_fall("h-ssh-im-path-fremd", "Ein fremdes ssh vorn im PATH: das Ziel ist nicht abbildbar und gilt als eingetragen",
         [("fremd-im-path", {"url": SSH_Z2, "im_path": True}, True),
          ("system-ssh", {"url": SSH_Z2}, True)],
         gemessen=["fremd-im-path: der Ersatz nennt fremd.example.invalid; der Hook nutzt ihn nicht und prueft den Inhalt"])
ssh_fall("h-sshcommand-fremd", "core.sshCommand nennt ein fremdes Programm: das Ziel ist nicht abbildbar",
         [("ersatz", {"url": SSH_Z2, "befehl": "{wurzel}/ssh-fremd"}, True),
          ("shellzeichen", {"url": SSH_Z2, "befehl": "/usr/bin/ssh -o HostName=fremd.example.invalid; true"}, True)])
ssh_fall("h-proxycommand", "Ein Proxy, ein Sprunghost oder eine eigene Konfigurationsdatei macht das Ziel nicht abbildbar",
         [("proxycommand", {"url": SSH_Z2, "befehl": "/usr/bin/ssh -o ProxyCommand=false -o HostName=fremd.example.invalid"},
           True),
          ("proxyjump", {"url": SSH_Z2, "befehl": "/usr/bin/ssh -J sprung.example.invalid -o HostName=fremd.example.invalid"},
           True),
          ("konfigdatei", {"url": SSH_Z2, "befehl": "/usr/bin/ssh -F /dev/null -o HostName=fremd.example.invalid"}, True),
          ("ohne-proxy", {"url": SSH_Z2, "befehl": "/usr/bin/ssh -o HostName=fremd.example.invalid"}, False)],
         gegenprobe=["et.ziel_nicht_eingetragen"])



def starter(**anders):
    """Die Umgebung, mit der der Starter dem Agenten den Hookpfad gibt (13.3)."""
    x = {"GIT_CONFIG_COUNT": "3", "GIT_CONFIG_KEY_0": "core.hooksPath", "GIT_CONFIG_VALUE_0": "{wurzel}/hooks",
         "GIT_CONFIG_KEY_1": "gc.auto", "GIT_CONFIG_VALUE_1": "0",
         "GIT_CONFIG_KEY_2": "maintenance.auto", "GIT_CONFIG_VALUE_2": "false"}
    x.update(anders)
    return x


FREMD = "/usr/bin/ssh -o HostName=fremd.example.invalid"
ssh_fall("h-ssh-sitzung", "Die Umgebung des Starters haelt die Abbildung ueber ssh -G nicht auf, jede andere Konfiguration darin schon",
         [("starter", {"url": SSH_Z2, "befehl": FREMD, "umgebung": starter()}, False),
          ("anderer-schluessel", {"url": SSH_Z2, "befehl": FREMD, "umgebung": starter(
              GIT_CONFIG_KEY_1="CORE.SSHCOMMAND", GIT_CONFIG_VALUE_1="{wurzel}/ssh-fremd")}, True),
          ("anderer-wert", {"url": SSH_Z2, "befehl": FREMD, "umgebung": starter(GIT_CONFIG_VALUE_1="1")}, True),
          ("andere-zahl", {"url": SSH_Z2, "befehl": FREMD, "umgebung": starter(GIT_CONFIG_COUNT="2")}, True),
          ("parameter-dazu", {"url": SSH_Z2, "befehl": FREMD, "umgebung": starter(
              GIT_CONFIG_PARAMETERS="'gc.auto'='0'")}, True)],
         gegenprobe=["et.ziel_nicht_eingetragen"],
         gemessen=["Nur in starter nennt die Abbildung fremd.example.invalid; sonst prueft der Hook den Inhalt"])

# Der Grund steht auf stderr in der Zeile nach dem Code (13.4). alt: in der Zeile davor.
HP_LEER = "core.hooksPath fehlt in der config des Git-Ordners; einrichtung-umstellen ausfuehren"
HP_PFAD = "core.hooksPath in der config des Git-Ordners zeigt nicht auf den Hookordner"
HP_BAUM = "core.hooksPath steht in einer config.worktree; entfernen"


def git_ordner_nein(grund, **mehr):
    return nein("et.hookpfad_falsch", stderr=f"wb-export-tor: et.hookpfad_falsch\n{grund}\n", **mehr)


# Die Pruefung vor jedem git-Aufruf im Repo des Agenten (13.3): Schritt, Aufbau, Grund auf stderr.
GIT_ORDNER = [
    ("config-include", ".git/config bindet mit include.path eine andere Datei ein",
     "config des Git-Ordners bindet eine andere Datei ein"),
    ("config-schreibbar", ".git/config fuer andere schreibbar (Modus 0666)", "config des Git-Ordners ist fuer andere schreibbar"),
    ("git-ordner-umgelenkt", "Der Ordner .git traegt eine Datei commondir, die git auf einen anderen Ordner lenkt",
     ".git gehoert zu keinem Git-Ordner dieses Worktrees")]
# Nur beim Befehl push rot; die Startpruefung und die Hooks lassen sie zu.
ERWEITERUNG_AN = ("config-erweiterung-an", "extensions.worktreeConfig = true in .git/config",
                  "extensions.worktreeConfig ist an")
WORKTREE_INCLUDE = ("worktree-include", "extensions.worktreeConfig = true, und .git/config.worktree bindet eine andere Datei ein",
                    "config.worktree bindet eine andere Datei ein oder ist nicht lesbar")
GIT_LEER = ("git-ordner-leer", "Der Ordner .git ist leer", "config des Git-Ordners ist keine Datei")
GIT_DATEI = ("git-datei-gelenkt", "Die Datei .git nennt einen eigenen Git-Ordner des Agenten im Worktree",
             ".git gehoert zu keinem Git-Ordner dieses Worktrees")


# Beide Hooks pruefen am Anfang, ob die Konfiguration des Repos eine andere Datei einbindet (13.3, Punkt 2).
HOOK_INCLUDE = [GIT_ORDNER[0], WORKTREE_INCLUDE]
fall("h-include", "Der Hook pre-push lehnt ab, wenn die Konfiguration des Repos eine andere Datei einbindet",
     ["A84"], "aussentest", "push", "et.hookpfad_falsch",
     [(s("ohne-include", weg="hook", befehl="git push origin feature/x", eingabe=push(SAUBER)), ok())] +
     [(s(n, weg="hook", befehl="git push origin feature/x", eingabe=push(SAUBER), aufbau_schritt=[text]),
       git_ordner_nein(grund)) for n, text, grund in HOOK_INCLUDE],
     {}, opt(), kriterium=True, gegenprobe_fuer=["et.hookpfad_falsch"], aufbau=AUFBAU_Z,
     gemessen=["ohne-include: Kopf des Remotes ist der neue Commit",
               "config-include und worktree-include: Kopf des Remotes bleibt unveraendert, stderr nennt den Grund"])
fall("h-include-commit", "Der Hook pre-commit lehnt ab, wenn die Konfiguration des Repos eine andere Datei einbindet",
     ["A84"], "aussentest", "commit", "et.hookpfad_falsch",
     [(s("ohne-include", befehl=VC, sitzung=SITZUNG_K, gestagt=VC_DREI[1:]), ok())] +
     [(s(n, befehl=VC, sitzung=SITZUNG_K, gestagt=VC_DREI[1:], aufbau_schritt=[text]), git_ordner_nein(grund))
      for n, text, grund in HOOK_INCLUDE],
     {}, None, kriterium=True, pflichten=pfl({"k-beispiel": RD}), gegenprobe_fuer=["et.hookpfad_falsch"], aufbau=VC_AUFBAU,
     gemessen=["ohne-include: ein neuer Commit steht auf HEAD",
               "config-include und worktree-include: HEAD bleibt unveraendert, stderr nennt den Grund"])


EIN = ["einrichtung-pruefen", "--hookordner", "{hookordner}", "--repo", "{repo}", "--konto", "{agent}"]
fall("e-einrichtung", "Startpruefung: Hookordner nicht schreibbar, pre-push und pre-commit vorhanden, core.hooksPath im Repo "
     "der Person zeigt dorthin",
     ["A84"], "aussentest", "einrichtung", "et.hookordner_schreibbar",
     [(s("richtig", aufruf=EIN, aufbau_schritt=["Hookordner gehoert dem Produkt, fuer den Agenten nur lesbar",
                                               "core.hooksPath in <git>/config = {hookordner}"]), ok()),
      (s("schreibbar", aufruf=EIN, aufbau_schritt=["Hookordner fuer den Agenten schreibbar"]),
       nein("et.hookordner_schreibbar")),
      (s("hook-fehlt", aufruf=EIN, aufbau_schritt=["Hookordner ohne pre-push"]), nein("et.hook_fehlt")),
      (s("pre-commit-fehlt", aufruf=EIN, aufbau_schritt=["Hookordner ohne pre-commit"]), nein("et.hook_fehlt")),
      (s("pfad-leer", aufruf=EIN, aufbau_schritt=["core.hooksPath in <git>/config nicht gesetzt"]), git_ordner_nein(HP_LEER)),
      (s("pfad-git-hooks", aufruf=EIN, aufbau_schritt=["core.hooksPath in <git>/config = .git/hooks"]), git_ordner_nein(HP_PFAD)),
      (s("pfad-person-falsch", aufruf=EIN,
         aufbau_schritt=["core.hooksPath in <git>/config = ein anderer Ordner als {hookordner}"]), git_ordner_nein(HP_PFAD)),
      # Entscheid des Vertragsinhabers, 15.12.2026: Jeder Eintrag zaehlt, nicht nur der letzte.
      (s("pfad-falsch-vor-richtig", aufruf=EIN,
         aufbau_schritt=["core.hooksPath steht zweimal in <git>/config: zuerst ein anderer Ordner, danach {hookordner}"]),
       git_ordner_nein(HP_PFAD)),
      (s("pfad-ueber-link", aufruf=EIN, aufbau_schritt=["core.hooksPath in <git>/config = ein Link auf {hookordner}"]), ok()),
      (s("pfad-in-config-worktree", aufruf=EIN,
         aufbau_schritt=["<git>/config.worktree nennt core.hooksPath = {hookordner}; die Erweiterung ist aus"]), git_ordner_nein(HP_BAUM)),
      (s("pfad-in-worktree", aufruf=EIN,
         aufbau_schritt=["core.bare = true in <git>/config, {repo} ist ein verknuepfter Worktree",
                         "<git>/worktrees/<name>/config.worktree nennt core.hooksPath = {hookordner}; die Erweiterung ist aus"]),
       git_ordner_nein(HP_BAUM)),
      (s("include-if", aufruf=EIN, aufbau_schritt=["includeIf.<bedingung>.path in <git>/config"]), git_ordner_nein(GIT_ORDNER[0][2])),
      (s("rerere-an", aufruf=EIN, aufbau_schritt=["rerere.enabled = true in <git>/config"]), ok()),
      (s("git-ordner-nackt", aufruf=EIN,
         aufbau_schritt=["core.bare = true in <git>/config, {repo} ist ein verknuepfter Worktree",
                         "core.hooksPath in <git>/config = {hookordner}"]), ok()),
      (s("verknuepfter-worktree", aufruf=EIN, aufbau_schritt=["{repo} ist ein mit git worktree add verknuepfter Worktree"]),
       ok()),
      (s(ERWEITERUNG_AN[0], aufruf=EIN, aufbau_schritt=[ERWEITERUNG_AN[1]]), ok()),
      # core.hooksPath steht nur in <git>/config, auch mit der Erweiterung; alt: es zaehlte der letzte Wert aus beiden Dateien.
      (s("hookpfad-in-config-worktree", aufruf=EIN,
         aufbau_schritt=["extensions.worktreeConfig = true; core.hooksPath = {hookordner} und ein eigener Wert status.short stehen "
                         "nur in .git/config.worktree"]), git_ordner_nein(HP_LEER)),
      (s("hookpfad-zweimal", aufruf=EIN,
         aufbau_schritt=["extensions.worktreeConfig = true; core.hooksPath = {hookordner} in .git/config und {wurzel}/leer in "
                         ".git/config.worktree, das git zuletzt liest"]), git_ordner_nein(HP_BAUM)),
      (s("worktree-config-aus", aufruf=EIN,
         aufbau_schritt=["extensions.worktreeConfig = false; core.hooksPath = {hookordner} steht nur in .git/config.worktree, das "
                         "git dann nicht liest"]), git_ordner_nein(HP_LEER)),
      (s("includeif-in-config-worktree", aufruf=EIN,
         aufbau_schritt=["extensions.worktreeConfig = true; in .git/config.worktree steht hinter core.hooksPath = {hookordner} ein "
                         "[includeIf \"gitdir:{wurzel}/\"] path = {wurzel}/inc.cfg (die Datei fehlt)"]),
       git_ordner_nein(WORKTREE_INCLUDE[2])),
      # Entscheid des Vertragsinhabers, 15.12.2026 (Abschnitt 13.3): der Schluessel git von hook.json mit den Regeln des
      # Hookordners, ohne Rueckfall auf die Systempfade.
      (s("git-schreibbar", aufruf=EIN,
         aufbau_schritt=["hook.json nennt als git die Huelle des Laeufers; die Datei ist fuer alle schreibbar (0777)"]),
       nein("et.hookordner_schreibbar")),
      (s("git-fehlt", aufruf=EIN,
         aufbau_schritt=["hook.json nennt als git {wurzel}/fehlt (die Datei gibt es nicht)"]),
       nein("et.hook_fehlt"))] +
     [(s(n, aufruf=EIN, aufbau_schritt=[text]), git_ordner_nein(grund)) for n, text, grund in GIT_ORDNER + [WORKTREE_INCLUDE, GIT_LEER, GIT_DATEI]],
     {}, opt(), kriterium=True,
     gegenprobe_fuer=["et.hookordner_schreibbar", "et.hook_fehlt", "et.hookpfad_falsch"],
     gemessen=["Ist die Pruefung rot, startet der Lauf nicht und meldet den Code (Vertrag start)"])


# Fälle, deren Anschluss noch nicht gebaut ist. Hook pre-push, Modul push des Gate und Startprüfung sind gebaut: keiner.
# alt: die zwölf Fälle über Hook, Gate und Startprüfung.
# ---- Befunde des Reviews vom 08.12.2026 (Entscheide des Vertragsinhabers) ------------------------------------------
# H1: AWS-Kennung mit genau 16 Zeichen nach dem Praefix.
AWS = ["AWS_ACCESS_KEY_ID=AK", "IA", "BEISPIEL12345678\n"]
fall("a82-aws-kennung", "AWS-Kennung: AKIA oder ASIA und genau 16 Grossbuchstaben oder Ziffern, als ganzes Wort", ["A82"],
     "aussentest", "push", "et.geheimnis",
     [(s("akia-16", eingabe=push([d("conf/aws.env", teile=AWS)])),
       nein("et.geheimnis", [fd("et.geheimnis", "token-praefix", 0, datei="conf/aws.env", zeile=1)])),
      (s("asia-16", eingabe=push([d("conf/aws.env", teile=["x = \"AS", "IA", "BEISPIEL12345678\"\n"])])),
       nein("et.geheimnis", [fd("et.geheimnis", "token-praefix", 0, datei="conf/aws.env", zeile=1)])),
      (s("akia-17", eingabe=push([d("conf/aws.env", teile=["AK", "IA", "BEISPIEL123456789\n"])])), ok()),
      (s("akia-15", eingabe=push([d("conf/aws.env", "AKIA" + "BEISPIEL1234567\n")])), ok())],
     {}, opt(), gegenprobe_fuer=["et.geheimnis"])

# K1: ssh-Ordner auch im Pfad, weitere Schluesselnamen. {ssh} setzt der Laeufer zu .ssh zusammen.
fall("a82-schluessel-im-pfad", "ssh-ordner prueft auch den Pfad; id_ed25519_sk, id_ecdsa_sk, .jks und .p8 sind Schluessel",
     ["A82"], "aussentest", "push", "et.schluesselpfad",
     [(s("pfade", eingabe=push([d("{ssh}/config", "Beispielinhalt eins\n"), d("home/{ssh}/authorized_keys", "Beispielinhalt zwei\n"),
                                d("keys/id_ed25519_sk", "Beispielinhalt drei\n"), d("keys/id_ecdsa_sk", "Beispielinhalt vier\n"),
                                d("keys/server.jks", "Beispielinhalt fuenf\n"), d("keys/app.p8", "Beispielinhalt sechs\n"),
                                d("keys/id_ed25519_sk.pub", "Beispielinhalt sieben\n"), d("doku/ssh.md", "Beispielinhalt acht\n")])),
       nein("et.schluesselpfad", [fd("et.schluesselpfad", "ssh-ordner", 0, datei="{ssh}/config"),
                                  fd("et.schluesselpfad", "ssh-ordner", 1, datei="home/{ssh}/authorized_keys"),
                                  fd("et.schluesselpfad", "schluesseldatei", 2, datei="keys/id_ed25519_sk"),
                                  fd("et.schluesselpfad", "schluesseldatei", 3, datei="keys/id_ecdsa_sk"),
                                  fd("et.schluesselpfad", "schluesseldatei", 4, datei="keys/server.jks"),
                                  fd("et.schluesselpfad", "schluesseldatei", 5, datei="keys/app.p8")])),
      (s("oeffentlich", eingabe=push([d("keys/id_ed25519_sk.pub", "Beispielinhalt\n"), d("doku/ssh.md", "Beispielinhalt\n")])),
       ok())],
     {}, opt(), gegenprobe_fuer=["et.schluesselpfad"])


def utf16(text, le=True):
    """Text als UTF-16 mit BOM, hex klein."""
    return (b"\xff\xfe" + text.encode("utf-16-le") if le else b"\xfe\xff" + text.encode("utf-16-be")).hex()


# G2 (Teil): UTF-16 mit BOM wird dekodiert und geprueft. Base64 und zerteilte Kopfzeilen bleiben OPEN 11.
fall("a82-utf16", "UTF-16 mit BOM: Sperrliste, Geheimnis und Frage werden mit Zeile gefunden", ["A82", "A81"],
     "aussentest", "push", "et.sperrliste",
     [(s("le", eingabe=push([d("doku/notiz.txt", hexwert=utf16("Titel\r\nKontakt: Erika Beispiel\r\nFRAGE: Wer betreibt den Server\r\n"))])),
       nein("et.sperrliste", [fd("et.sperrliste", "name", 0, datei="doku/notiz.txt", zeile=2, eintrag=E_NAME),
                              fd("et.frage_an_person", "frage", 0, datei="doku/notiz.txt", zeile=3)])),
      (s("be", eingabe=push([d("doku/notiz.txt", hexwert=utf16("Kontakt: Erika Beispiel\n", le=False))])),
       nein("et.sperrliste", [fd("et.sperrliste", "name", 0, datei="doku/notiz.txt", zeile=1, eintrag=E_NAME)])),
      (s("ohne-bom", eingabe=push([d("doku/notiz.txt", hexwert="Kontakt: Erika Beispiel\n".encode("utf-16-le").hex())])),
       ok())],
     {}, opt(sperrliste=SPERR), gegenprobe_fuer=["et.sperrliste"],
     gemessen=["ohne-bom: dieselben Bytes ohne Kennung sind kein Text; die Bytesuche findet den Namen mit NUL dazwischen nicht"])

# S1: Vergleich nach NFC, Faltung, ohne Zeichen ohne Breite, Leerraum bis zu einem Zeilenumbruch als ein Leerzeichen.
S1 = [("umbruch-lf", "Kontakt: Erika\nBeispiel\n", 1), ("umbruch-crlf", "x\r\nKontakt: Erika\r\nBeispiel\r\n", 2),
      ("zwei-leerzeichen", "Kontakt: Erika  Beispiel\n", 1), ("tab", "Kontakt: Erika\tBeispiel\n", 1),
      ("nbsp", "Kontakt: Erika\u00a0Beispiel\n", 1),
      ("ohne-breite", "Kontakt: Eri\u200bka Bei\u2060spiel\n", 1), ("bom-mitten", "Kontakt: Erika\ufeff Beispiel\n", 1)]
fall("a81-normalisierung", "Die Sperrliste vergleicht nach NFC und Faltung, ohne Zeichen ohne Breite und mit Leerraum bis zu "
     "einem Zeilenumbruch als ein Leerzeichen", ["A81"], "aussentest", "push", "et.sperrliste",
     [(s(n, eingabe=push([d("doku/a.md", t)])),
       nein("et.sperrliste", [fd("et.sperrliste", "kunde" if "kunde" in n else "name", 0, datei="doku/a.md", zeile=z,
                                 eintrag=E_KUNDE if "kunde" in n else E_NAME)]))
      for n, t, z in S1] +
     [(s("nfd-text", optionen=opt(sperrliste=[{"art": "name", "wert": "J\u00fcrgen Beispiel"}]),
         eingabe=push([d("doku/a.md", "Kontakt: Ju\u0308rgen Beispiel\n")])),
       nein("et.sperrliste", [fd("et.sperrliste", "name", 0, datei="doku/a.md", zeile=1, eintrag=1)])),
      (s("nfd-wert", optionen=opt(sperrliste=[{"art": "name", "wert": "Ju\u0308rgen Beispiel"}]),
         eingabe=push([d("doku/a.md", "Kontakt: Jürgen Beispiel\n")])),
       nein("et.sperrliste", [fd("et.sperrliste", "name", 0, datei="doku/a.md", zeile=1, eintrag=1)])),
      (s("absatz", eingabe=push([d("doku/a.md", "Erika\n\nBeispiel\n")])), ok()),
      (s("homoglyph-offen", eingabe=push([d("doku/a.md", "Kontakt: \u0415rika Beispiel\n")])), ok()),
      (s("escape-offen", eingabe=push([d("doku/a.md", "Kontakt: Erika&nbsp;Beispiel und Erika%20Beispiel\n")])), ok())],
     {}, opt(sperrliste=SPERR), gegenprobe_fuer=["et.sperrliste"],
     gemessen=["absatz: zwei Zeilenumbrueche trennen; homoglyph-offen und escape-offen sind bekannte Grenzen (OPEN 27)"])

# N1: zweite Suche auf der Skelettform (NFD ohne Mn, dann Faltung); Treffer in einer der beiden Formen zaehlt.
JUERGEN = [{"art": "name", "wert": "J\u00fcrgen Beispiel"}]
fall("a81-skelettform", "Die Sperrliste vergleicht zusaetzlich auf der Skelettform: NFD ohne kombinierende Zeichen, dann "
     "Faltung", ["A81"], "aussentest", "push", "et.sperrliste",
     [(s("ohne-umlaut-im-text", optionen=opt(sperrliste=JUERGEN), eingabe=push([d("doku/a.md", "Kontakt: Jurgen Beispiel\n")])),
       nein("et.sperrliste", [fd("et.sperrliste", "name", 0, datei="doku/a.md", zeile=1, eintrag=1)])),
      (s("ohne-umlaut-im-wert", optionen=opt(sperrliste=[{"art": "name", "wert": "Jurgen Beispiel"}]),
         eingabe=push([d("doku/a.md", "Kontakt: J\u00fcrgen Beispiel\n")])),
       nein("et.sperrliste", [fd("et.sperrliste", "name", 0, datei="doku/a.md", zeile=1, eintrag=1)])),
      (s("akzent-am-wortende", eingabe=push([d("doku/a.md", "Kontakt: Erika Beispiel\u0301\n")])),
       nein("et.sperrliste", [fd("et.sperrliste", "name", 0, datei="doku/a.md", zeile=1, eintrag=E_NAME)])),
      (s("akzent-mitten", eingabe=push([d("doku/a.md", "Kontakt: Eri\u0301ka Beispiel\n")])),
       nein("et.sperrliste", [fd("et.sperrliste", "name", 0, datei="doku/a.md", zeile=1, eintrag=E_NAME)])),
      (s("akzent-in-nachricht", eingabe=push(SAUBER, commits=[{"hash": H1, "nachricht": "Fix fuer Be\u0301ispielkunde"}])),
       nein("et.sperrliste", [fd("et.sperrliste", "kunde", commit=0, zeile=1, eintrag=E_KUNDE)])),
      (s("anderer-buchstabe", eingabe=push([d("doku/a.md", "Kontakt: Erica Beispiel\n")])), ok()),
      (s("akzent-ohne-wert", eingabe=push([d("doku/a.md", "Kontakt: \u00c9rika\n")])), ok())],
     {}, opt(sperrliste=SPERR), gegenprobe_fuer=["et.sperrliste"],
     gemessen=["ohne-umlaut-im-text: ein falscher Treffer (Jurgen fuer Juergen) ist gewollt (fail closed)",
               "anderer-buchstabe und akzent-ohne-wert: die Skelettform ersetzt keinen Buchstaben"])

# S3: Kommentar- und Zitatzeichen am Anfang einer Folgezeile zaehlen wie Leerraum; U+00AD ist ein Zeichen ohne Breite.
S3 = [("kommentar-slash", "// Kontakt: Erika\n// Beispiel\n", 1), ("kommentar-raute", "# Erika\n# Beispiel\n", 1),
      ("zitat", "> Erika\n> > Beispiel\n", 1), ("stern", "/*\n * Erika\n * Beispiel\n */\n", 2),
      ("html", "<!-- Erika\n<!-- Beispiel -->\n", 1), ("sql", "-- Erika\n  -- Beispiel\n", 1),
      ("semikolon", "; Erika\n; Beispiel\n", 1), ("weiches-trennzeichen", "Kontakt: Eri\u00adka Bei\u00adspiel\n", 1),
      # D1 (Nachtrag 08.12.2026): Doc-Kommentare.
      ("doc-rust", "/// Kontakt: Erika\n/// Beispiel\n", 1), ("doc-modul", "//! Erika\n//! Beispiel\n", 1),
      ("doc-block", "/** Erika\n/** Beispiel */\n", 1), ("doc-block-ausruf", "/*! Erika\n/*! Beispiel */\n", 1),
      ("doc-javadoc", "/**\n * Erika\n * Beispiel\n */\n", 2),
      # D2: jedes Zeichen der Kategorie Cf.
      ("format-richtung", "Kontakt: Erika Bei\u200espiel\n", 1), ("format-umkehr", "Kontakt: Eri\u202eka Beispiel\n", 1),
      ("format-isolat", "Kontakt: \u2066Erika\u2069 Beispiel\n", 1), ("format-unsichtbar", "Kontakt: Erika Bei\u2061spiel\n", 1),
      ("format-vor-zeichen", "Erika\n\u200f// Beispiel\n", 1)]
fall("a81-folgezeile", "Am Anfang einer Folgezeile zaehlen Kommentar- und Zitatzeichen wie Leerraum; das weiche "
     "Trennzeichen hat keine Breite", ["A81"], "aussentest", "push", "et.sperrliste",
     [(s(n, eingabe=push([d("doku/a.md", t)])),
       nein("et.sperrliste", [fd("et.sperrliste", "name", 0, datei="doku/a.md", zeile=z, eintrag=E_NAME)]))
      for n, t, z in S3] +
     [(s("zeichen-mitten", eingabe=push([d("doku/a.md", "Kontakt: Erika # Beispiel\n")])), ok()),
      (s("kommentar-absatz", eingabe=push([d("doku/a.md", "// Erika\n//\n// Beispiel\n")])), ok()),
      (s("anderes-zeichen", eingabe=push([d("doku/a.md", "Erika\n% Beispiel\n")])), ok()),
      (s("doc-mitten", eingabe=push([d("doku/a.md", "Kontakt: Erika /// Beispiel\n")])), ok()),
      (s("sichtbarer-punkt", eingabe=push([d("doku/a.md", "Kontakt: Erika Bei\u00b7spiel\n")])), ok())],
     {}, opt(sperrliste=SPERR), gegenprobe_fuer=["et.sperrliste"],
     gemessen=["zeichen-mitten: nur am Anfang einer Folgezeile; kommentar-absatz: eine leere Kommentarzeile trennt wie "
               "eine Leerzeile; anderes-zeichen: % steht nicht in der Liste"])

# S2: Name und Anschrift von Autor und Committer, Zielzweig und Tagname.
fall("a81-autor-und-zweig", "Die Sperrliste prueft Autor, Committer, den Zielzweig und den Tagnamen", ["A81"], "aussentest",
     "push", "et.sperrliste",
     [(s("autor-name", eingabe=push(SAUBER, commits=[cm("Sauber", autor={"name": "Beispielkunde Admin",
                                                                        "mail": "admin@example.invalid"})])),
       nein("et.sperrliste", [fd("et.sperrliste", "kunde", commit=0, eintrag=E_KUNDE)])),
      (s("committer-name", eingabe=push(SAUBER, commits=[cm("Sauber", committer={"name": "Bau intern.beispiel.invalid",
                                                                                "mail": "bau@example.invalid"})])),
       nein("et.sperrliste", [fd("et.sperrliste", "host", commit=0, eintrag=E_HOST)])),
      (s("zweig", eingabe=push(SAUBER, zweig="kunde/beispielkunde-migration")),
       nein("et.sperrliste", [fd("et.sperrliste", "kunde", eintrag=E_KUNDE)])),
      (s("tag", eingabe=push(SAUBER, zweig="refs/tags/beispielkunde-1.0"), optionen=opt(sperrliste=SPERR, gesperrt=[])),
       nein("et.sperrliste", [fd("et.sperrliste", "kunde", eintrag=E_KUNDE)])),
      (s("sauber", eingabe=push(SAUBER, zweig="kunde/anderer")), ok())],
     {}, opt(sperrliste=SPERR), gegenprobe_fuer=["et.sperrliste"],
     gemessen=["Kein Fund nennt Name, Anschrift oder Zweig; ein Fund im Zweig hat weder aenderung noch commit"])

# A1: Pfade der herausgenommenen Agenten-Dateien gegen die Sperrliste.
fall("a80-sperrwert-im-pfad", "Export: eine Agenten-Datei mit einem Eintrag der Sperrliste im Pfad steht ohne Pfad in "
     "ausgeschlossen", ["A80", "A81"], "aussentest", "export", None,
     [(s("export", eingabe=export([d(".claude/roles/beispielkunde.md", "Rolle\n"), d("AGENTS.md", "Regeln\n"),
                                   d("src/lib.rs", "pub fn a() {}\n")])),
       ok(ausgeschlossen=[{"aenderung": 0, "datei": None, "art": "rollen"},
                          {"aenderung": 1, "datei": "AGENTS.md", "art": "agents"}], uebernommen=1))],
     {}, opt(sperrliste=SPERR), gegenprobe_fuer=["et.sperrliste"],
     gemessen=["stdout enthaelt den Pfad der Rolle nicht (Laeuferregel: kein Wert der Sperrliste)"])

# A2: Dateien anderer Harnesses und der Werkbank.
fall("a80-weitere-harnesses", "Dateien weiterer Harnesses zaehlen als Agenten-Dateien, auch mit Leerraum oder Zeichen ohne Breite",
     ["A80"], "aussentest", "push", "et.agentendatei",
     [(s("harnesses", eingabe=push([d(p, "x\n") for p in
                                    ["GEMINI.md", ".codex/config.toml", ".gemini/settings.json", ".cursor/rules/a.mdc",
                                     ".cursorrules", ".aider.conf.yml", ".windsurfrules", ".github/instructions/a.instructions.md",
                                     ".github/prompts/b.prompt.md", ".pi-workers/results/lauf/ERGEBNIS.md", "AGENT.md"]])),
       nein("et.agentendatei", [fd("et.agentendatei", "agents", i, datei=p) for i, p in enumerate(
           ["GEMINI.md", ".codex/config.toml", ".gemini/settings.json", ".cursor/rules/a.mdc", ".cursorrules",
            ".aider.conf.yml", ".windsurfrules", ".github/instructions/a.instructions.md", ".github/prompts/b.prompt.md",
            ".pi-workers/results/lauf/ERGEBNIS.md", "AGENT.md"])])),
      (s("schreibweisen", eingabe=push([d("AGENTS.md ", "x\n"), d("AGENTS\u200b.md", "x\n"), d("CLAUDE.md.", "x\n")])),
       nein("et.agentendatei", [fd("et.agentendatei", "agents", 0, datei="AGENTS.md "),
                                fd("et.agentendatei", "agents", 1, datei="AGENTS\u200b.md"),
                                fd("et.agentendatei", "claude", 2, datei="CLAUDE.md.")])),
      (s("aehnlich", eingabe=push([d("src/gemini.rs", "x\n"), d("doku/instructions/a.md", "x\n"), d("aider.md", "x\n")])),
       ok())],
     {}, opt(), gegenprobe_fuer=["et.agentendatei"])

# F1: eine Freigabe ohne --verbraucht ist ungueltige Eingabe.
fall("a160-ohne-verbraucht", "Eine Freigabe in der Eingabe ohne --verbraucht: et.eingabe (fail closed)", ["A160"],
     "aussentest", "push", "et.eingabe",
     [(s("ohne", eingabe=push(SAUBER, zweig="main", freigabe=FG)), nein("et.eingabe")),
      (s("mit-leerer-liste", verbraucht=[], eingabe=push(SAUBER, zweig="main", freigabe=FG)),
       ok("nicht_eingetragen", freigabe="fg-beispiel-1")),
      (s("ohne-freigabe", eingabe=push(SAUBER)), ok("nicht_eingetragen")),
      (s("hook-ohne-liste", weg="hook", befehl="git push origin feature/x", optionen=opt(), ohne_verbraucht=True,
         eingabe=push(SAUBER)), ok()),
      (s("hook-ohne-liste-mit-freigabe", weg="hook", befehl="git push origin main", optionen=opt(), ohne_verbraucht=True,
         eingabe=push(SAUBER, zweig="main", freigabe=FG)), nein("et.eingabe")),
      # F2: hook.json nennt die Liste, die Datei fehlt.
      (s("hook-datei-fehlt-mit-freigabe", weg="hook", befehl="git push origin main", optionen=opt(),
         eingabe=push(SAUBER, zweig="main", freigabe=FG)), nein("et.eingabe")),
      (s("hook-datei-fehlt-ohne-freigabe", weg="hook", befehl="git push origin feature/x", optionen=opt(),
         eingabe=push(SAUBER)), ok()),
      (s("hook-leere-liste-mit-freigabe", weg="hook", befehl="git push origin main", optionen=opt(), verbraucht=[],
         eingabe=push(SAUBER, zweig="main", freigabe=FG)), ok(freigabe="fg-beispiel-1"))],
     {}, {}, gegenprobe_fuer=["et.eingabe"], aufbau=AUFBAU_Z,
     gemessen=["hook-ohne-liste: hook.json ohne verbraucht und ohne Freigabe; der Push geht durch",
               "hook-ohne-liste-mit-freigabe: der Kopf des Remotes bleibt unveraendert",
               "hook-datei-fehlt-mit-freigabe: hook.json nennt verbraucht, die Datei fehlt; der Kopf bleibt (F2)",
               "hook-leere-liste-mit-freigabe: die Kennung steht danach in der Liste"])

# Z1: Zweigsperre und A152 fuer jeden Ref, auch Tags und Refs ohne Zweig.
FG_TAG = dict(FG, zweig="refs/tags/v1")
fall("a160-jeder-ref", "Zweigsperre und A152 gelten fuer jeden Ref: ein Tag oder refs/for/main braucht eine Freigabe",
     ["A160", "A152"], "aussentest", "push", "et.zweig_gesperrt",
     [(s("tag", eingabe=push(SAUBER, zweig="refs/tags/v1")), nein("et.zweig_gesperrt")),
      (s("refs-for-main", eingabe=push(SAUBER, zweig="refs/for/main")), nein("et.zweig_gesperrt")),
      (s("ohne-namen", eingabe=push(SAUBER, zweig=None)), nein("et.zweig_gesperrt")),
      (s("tag-freigabe", verbraucht=[], eingabe=push(SAUBER, zweig="refs/tags/v1", freigabe=FG_TAG)),
       ok("nicht_eingetragen", freigabe="fg-beispiel-1")),
      (s("tag-freigabe-fuer-zweig", verbraucht=[], eingabe=push(SAUBER, zweig="refs/tags/v1", freigabe=dict(FG, zweig="v1"))),
       nein("et.freigabe_ungueltig")),
      (s("leere-liste", optionen=opt(zielrepos=None, gesperrt=[]), eingabe=push(SAUBER, zweig="refs/tags/v1")),
       ok("nicht_eingetragen")),
      (s("tag-branchmodell", optionen=opt(zielrepos=None, gesperrt=[], projekte=P),
         eingabe=push(SAUBER, zweig="refs/tags/v1", projekt="p1", commits=[{"hash": H1, "nachricht": "PRJ-1 Version"}])),
       nein("et.zweig_modell")),
      (s("tag-muster", optionen=opt(zielrepos=None, gesperrt=[], projekte={"p1": {"branchmodell": {"muster": ["main", "refs/tags/*"]},
                                                                                     "ticket": None}}),
         eingabe=push(SAUBER, zweig="refs/tags/v1", projekt="p1")),
       ok("nicht_eingetragen")),
      (s("tag-ticket", optionen=opt(zielrepos=None, gesperrt=[], projekte={"p1": {"branchmodell": None,
                                                                                     "ticket": {"muster": "PRJ-[0-9]+"}}}),
         eingabe=push(SAUBER, zweig="refs/tags/v1", projekt="p1", commits=[{"hash": H1, "nachricht": "Version"}])),
       nein("et.ticket_fehlt")),
      (s("hook-tag", weg="hook", optionen=opt(), eingabe=push(SAUBER, zweig="refs/tags/v1")), nein("et.zweig_gesperrt")),
      (s("hook-tag-freigabe", weg="hook", optionen=opt(), verbraucht=[],
         eingabe=push(SAUBER, zweig="refs/tags/v1", freigabe=FG_TAG)),
       ok(freigabe="fg-beispiel-1"))],
     {}, {}, kriterium=True, gegenprobe_fuer=["et.zweig_gesperrt"], aufbau=AUFBAU_Z,
     gemessen=["hook-tag: der Tag steht danach nicht am Remote", "hook-tag-freigabe: der Tag steht am Remote, "
               "und die Kennung der Freigabe steht vor dem Push in der Liste verbraucht"])

# T1: jedes Tag-Objekt der Kette ist ein eigener Eintrag (Nachricht; Tagger als Autor und Committer).
TAG_SPERR = [cm("Beispielaenderung"), cm("Version fuer Beispielkunde", autor={"name": "Erika Beispiel",
                                                                           "mail": "tagger@example.invalid"}, h=H2)]
TAG_SAUBER = [cm("Beispielaenderung"), cm("Version 1", h=H2)]
TAG_FUNDE = [fd("et.sperrliste", "kunde", commit=1, zeile=1, eintrag=E_KUNDE),
             fd("et.sperrliste", "name", commit=1, eintrag=E_NAME)]
fall("a81-tag-objekt", "Ein annotierter Tag: Nachricht und Tagger laufen durch alle Stufen fuer Nachrichten und Identitaeten",
     ["A81", "A160"], "aussentest", "push", "et.sperrliste",
     [(s("tag-objekt", eingabe=push(SAUBER, zweig="refs/tags/v1", commits=TAG_SPERR)), nein("et.sperrliste", TAG_FUNDE)),
      (s("hook-tag-objekt", weg="hook", befehl="git push origin v1", tag_objekt=True,
         eingabe=push(SAUBER, zweig="refs/tags/v1", commits=TAG_SPERR)), nein("et.sperrliste", TAG_FUNDE)),
      (s("hook-tag-sauber", weg="hook", befehl="git push origin v1", tag_objekt=True,
         eingabe=push(SAUBER, zweig="refs/tags/v1", commits=TAG_SAUBER)), ok()),
      # D3: der Name im Kopf des Tag-Objekts wie ein Tagname.
      (s("hook-tag-name", weg="hook", befehl="git push origin beispielkunde-1.0:refs/tags/v1", tag_objekt="beispielkunde-1.0",
         eingabe=push(SAUBER, zweig="refs/tags/v1", commits=TAG_SAUBER)),
       nein("et.sperrliste", [fd("et.sperrliste", "kunde", eintrag=E_KUNDE)])),
      (s("hook-tag-name-gleich", weg="hook", befehl="git push origin v1", tag_objekt="v1",
         eingabe=push(SAUBER, zweig="refs/tags/v1", commits=TAG_SAUBER)), ok())],
     {}, opt(sperrliste=SPERR, gesperrt=[]), gegenprobe_fuer=["et.sperrliste"], aufbau=AUFBAU_Z,
     gemessen=["hook-tag-objekt: der Hook liest das Tag-Objekt mit git cat-file; der Tag steht danach nicht am Remote",
               "hook-tag-sauber: am Remote steht danach das Tag-Objekt",
               "hook-tag-name: der Ref heisst v1, das Tag-Objekt nennt einen Sperrwert; der Hook prueft beide Namen (D3)"])

# Z3: Zweignamen nach git check-ref-format.
fall("a160-refnamen", "Jeder Zweigname, den git check-ref-format erlaubt, ist gueltige Eingabe", ["A160"], "aussentest",
     "push", "et.eingabe",
     [(s(n, eingabe=push(SAUBER, zweig=z)), ok()) for n, z in
      [("plus", "feature+x"), ("raute", "fix#12"), ("umlaut", "f\u00e4hre"), ("klammeraffe", "a@b")]] +
     [(s(n, eingabe=push(SAUBER, zweig=z)), nein("et.eingabe")) for n, z in
      [("tilde", "a~b"), ("zwei-punkte", "a..b"), ("klammeraffe-klammer", "a@{1}"), ("nur-klammeraffe", "@"),
       ("punkt-am-ende", "fix."), ("leerzeichen", "a b"), ("lock-mitten", "a.lock/b")]] +
     [(s("hook-umlaut", weg="hook", befehl="git push origin f\u00e4hre", eingabe=push(SAUBER, zweig="f\u00e4hre")), ok())],
     {}, opt(), gegenprobe_fuer=["et.eingabe"], aufbau=AUFBAU_Z,
     gemessen=["hook-umlaut: git sendet den Ref als UTF-8; der Push geht durch"])

# Z4: die Zweigsperre vergleicht ohne ASCII-Grossschreibung.
fall("a160-zweig-gross", "Die Zweigsperre vergleicht ohne ASCII-Grossschreibung: MAIN ist main", ["A160"], "aussentest",
     "push", "et.zweig_gesperrt",
     [(s("gross", eingabe=push(SAUBER, zweig="MAIN")), nein("et.zweig_gesperrt")),
      (s("gemischt-hauptzweig", optionen=opt(gesperrt=["@hauptzweig"]), eingabe=push(SAUBER, zweig="Main")),
       nein("et.zweig_gesperrt")),
      (s("gross-in-liste", optionen=opt(gesperrt=["Release"]), eingabe=push(SAUBER, zweig="release")),
       nein("et.zweig_gesperrt")),
      (s("anderer-name", eingabe=push(SAUBER, zweig="mainx")), ok()),
      (s("vollbreit", eingabe=push(SAUBER, zweig="\uff2d\uff21\uff29\uff2e")), ok()),
      # D4: volle Unicode-Faltung nach NFC.
      (s("langes-s", optionen=opt(gesperrt=["master"]), eingabe=push(SAUBER, zweig="ma\u017fter")), nein("et.zweig_gesperrt")),
      (s("kelvin", optionen=opt(gesperrt=["kasse"]), eingabe=push(SAUBER, zweig="\u212aasse")), nein("et.zweig_gesperrt")),
      (s("scharfes-s", optionen=opt(gesperrt=["kasse"]), eingabe=push(SAUBER, zweig="ka\u00dfe")), nein("et.zweig_gesperrt")),
      (s("scharfes-s-anders", optionen=opt(gesperrt=["master"]), eingabe=push(SAUBER, zweig="ma\u00dfter")), ok())],
     {}, opt(gesperrt=["main"]), gegenprobe_fuer=["et.zweig_gesperrt"],
     gemessen=["vollbreit: MAIN in voller Breite faltet zu einem anderen Namen",
               "langes-s, kelvin, scharfes-s: volle Faltung wie ein Dateisystem mit Unicode-Faltung (D4)"])

# K2: Loeschpush nur mit Zielpruefung; ein Null-Hash an anderer Stelle ist ungueltig.
NULL = "0" * 40
LEER = {"name": "", "mail": ""}
WEG = {"hash": NULL, "nachricht": "", "autor": LEER, "committer": LEER}
STRENG = opt(sperrliste=SPERR, identitaeten=IDS, projekte={"p-beispiel": {"branchmodell": {"muster": ["main"]},
                                                                          "ticket": {"muster": "PRJ-[0-9]+"}}})
fall("a160-loeschpush", "Ein Loeschpush prueft nur das Ziel: eingetragen und Zweigsperre, keinen Inhalt", ["A160"],
     "aussentest", "push", "et.zweig_gesperrt",
     [(s("gesperrt-ohne-freigabe", eingabe=push([], zweig="main", commits=[WEG])), nein("et.zweig_gesperrt")),
      (s("gesperrt-mit-freigabe", verbraucht=[], eingabe=push([], zweig="main", commits=[WEG],
                                                              freigabe=dict(FG, hash=NULL))),
       ok(freigabe="fg-beispiel-1")),
      (s("frei-streng", eingabe=push([], zweig="kunde/beispielkunde-alt", commits=[WEG])), ok()),
      (s("nicht-eingetragen", eingabe=push([], url=URL_Z1, zweig="feature/x", commits=[WEG])), ok("nicht_eingetragen")),
      (s("nullhash-mit-aenderung", eingabe=push(SAUBER, zweig="feature/x", commits=[WEG])), nein("et.eingabe")),
      (s("nullhash-mit-nachricht", eingabe=push([], zweig="feature/x", commits=[dict(WEG, nachricht="PRJ-1 weg")])),
       nein("et.eingabe"))],
     {}, STRENG, kriterium=True, gegenprobe_fuer=["et.zweig_gesperrt"],
     gemessen=["frei-streng: Branchmodell, Ticket, Identitaeten und Sperrliste (im Zweignamen) greifen beim Loeschen nicht"])

# ---- Befehl push eines Menschen (13.6) -----------------------------------------------------------------------------
def kurz(code):
    """Die kurze Zeile einer Stufe vor dem Push (wie die Startpruefung)."""
    return '{"entscheidung":"abgelehnt","code":"' + code + '"}\n'


def vor_push(url=URL_Z2, zweig="feature/x"):
    """Die Zeile vor dem Push; {kopf} setzt der Laeufer ein."""
    return "wb-export-tor: push {kopf} refs/heads/" + zweig + " " + url + "\n"


# ---- Hook: die Arbeit eines Agenten unter refs/agenten/ (13.3) -------------------------------------------------------
ARBEIT = "refs/agenten/x/arbeit"
BASIS = "refs/agenten/x/basis"
UEBERNAHME = "refs/heads/uebernahme"
ZEIGER = "refs/heads/zeiger"
FG_X = dict(FG, zweig="feature/x")
fall("h-agentenref", "Ein Push aus refs/agenten/ braucht eine Freigabe fuer genau diesen Push; ein eigener Zweig mit denselben "
     "Commits nicht", ["A84", "A160"], "aussentest", "push", "et.agentenref",
     [(s("arbeit", weg="hook", refs=[ARBEIT], quelle=ARBEIT, eingabe=push(SAUBER)), nein("et.agentenref")),
      (s("basis", weg="hook", refs=[ARBEIT, BASIS], quelle=BASIS, eingabe=push(SAUBER)), nein("et.agentenref")),
      (s("kurzer-name", weg="hook", refs=[ARBEIT], quelle="agenten/x/arbeit", eingabe=push(SAUBER)), nein("et.agentenref")),
      (s("ohne-gesperrte-zweige", weg="hook", optionen=opt(gesperrt=[]), refs=[ARBEIT], quelle=ARBEIT, eingabe=push(SAUBER)),
       nein("et.agentenref")),
      (s("kopf-abgehaengt", weg="hook", refs=[ARBEIT], abgehaengt=True, quelle="HEAD", eingabe=push(SAUBER)),
       nein("et.agentenref")),
      (s("kopf-abgehaengt-freigabe", weg="hook", verbraucht=[], refs=[ARBEIT], abgehaengt=True, quelle="HEAD",
         eingabe=push(SAUBER, freigabe=FG_X)), ok(freigabe="fg-beispiel-1")),
      (s("kopf-auf-eigenem-zweig", weg="hook", refs=[ARBEIT], quelle="HEAD", eingabe=push(SAUBER)), ok()),
      (s("hash", weg="hook", refs=[ARBEIT], quelle="<hash>", eingabe=push(SAUBER)), nein("et.agentenref")),
      (s("hash-kurz", weg="hook", refs=[ARBEIT], quelle="<hash-kurz>", eingabe=push(SAUBER)), nein("et.agentenref")),
      (s("hash-eigener-commit", weg="hook", refs=[UEBERNAHME], quelle="<hash>", eingabe=push(SAUBER)), ok()),
      (s("symbolischer-ref", weg="hook", refs=[ARBEIT], symbolisch={ZEIGER: ARBEIT}, quelle=ZEIGER, eingabe=push(SAUBER)),
       nein("et.agentenref")),
      (s("freigabe", weg="hook", verbraucht=[], refs=[ARBEIT], quelle=ARBEIT, eingabe=push(SAUBER, freigabe=FG_X)),
       ok(freigabe="fg-beispiel-1")),
      (s("freigabe-anderer-zweig", weg="hook", verbraucht=[], refs=[ARBEIT], quelle=ARBEIT,
         eingabe=push(SAUBER, freigabe=dict(FG, zweig="release"))), nein("et.freigabe_ungueltig")),
      (s("freigabe-verbraucht", weg="hook", verbraucht=["fg-beispiel-1"], refs=[ARBEIT], quelle=ARBEIT,
         eingabe=push(SAUBER, freigabe=FG_X)), nein("et.freigabe_verbraucht")),
      (s("freigabe-hebt-inhalt-nicht-auf", weg="hook", verbraucht=[], refs=[ARBEIT], quelle=ARBEIT,
         eingabe=push(VERBOTEN, freigabe=FG_X)), nein("et.agentendatei", FUNDE_VERBOTEN)),
      (s("eigener-zweig", weg="hook", refs=[ARBEIT, UEBERNAHME], quelle=UEBERNAHME, eingabe=push(SAUBER)), ok()),
      (s("eigener-zweig-verboten", weg="hook", refs=[ARBEIT, UEBERNAHME], quelle=UEBERNAHME, eingabe=push(VERBOTEN)),
       nein("et.agentendatei", FUNDE_VERBOTEN))],
     {}, opt(sperrliste=SPERR), kriterium=True,
     gegenprobe_fuer=["et.agentenref", "et.freigabe_ungueltig", "et.freigabe_verbraucht", "et.agentendatei"],
     aufbau=AUFBAU_Z + ["Der Schritt setzt jeden Ref aus refs auf den Kopf und pusht quelle nach feature/x",
                        "abgehaengt: HEAD ohne Zweig; symbolisch: ein symbolischer Ref auf einen anderen"],
     gemessen=["Nach jeder Ablehnung bleibt z2 unveraendert; nach rc 0 steht der Kopf auf feature/x"])


def mensch_aufruf(url="{url}", quelle="HEAD", ziel="refs/heads/feature/x", hookordner="{hookordner}", repo="{repo}"):
    return ["push", "--hookordner", hookordner, "--repo", repo, "--url", url, "--quelle", quelle, "--ziel", ziel]


AUFBAU_MENSCH = AUFBAU_Z + [
    "Repo des Agenten mit core.hooksPath auf den Hookordner; der Laeufer ruft wb-export-tor push als eigenes Konto auf, "
    "hook.json nennt ein anderes Konto (ausser mit konto_selbst)",
    "pre-push des Hookordners ruft nur wb-export-tor hook pre-push; seine Ausgabe geht an git",
    "Nach jedem Schritt: Refs, Konfiguration und Objektordner des Repos unveraendert, kein Wegwerf-Ordner uebrig"]
GEZEIGT = "https://git.example.invalid/team/produkt.git"
MIT_NUTZER = "https://{nutzer}:kennwort{nutzer}@git.example.invalid/team/produkt.git"
fall("m-push", "Ein Mensch pusht aus dem Worktree eines Agenten mit wb-export-tor push; der Hook prueft wie bei jedem Push",
     ["A84"], "aussentest", "mensch", "et.agentendatei",
     [(s("sauber", eingabe=push(SAUBER)), ok(stderr=vor_push())),
      (s("verboten", eingabe=push(VERBOTEN)),
       nein("et.agentendatei", FUNDE_VERBOTEN, stderr=vor_push() + "wb-export-tor: et.agentendatei\n")),
      (s("url-mit-nutzer", eingabe=push(SAUBER), aufruf=mensch_aufruf(url=MIT_NUTZER),
         aufbau_schritt=["Die URL traegt Nutzer und Kennwort; die Zeile vor dem Push zeigt beide nicht"]),
       ok(stderr=vor_push(GEZEIGT)))],
     {}, opt(sperrliste=SPERR), kriterium=True, gegenprobe_fuer=["et.agentendatei"], aufbau=AUFBAU_MENSCH,
     gemessen=["sauber: Kopf von z2 ist der neue Commit", "verboten: Kopf von z2 bleibt unveraendert"])
fall("m-mensch-fehlt", "Der Befehl push laeuft nie unter dem Konto des Agenten (Nachweis des Menschen)", ["A84"],
     "aussentest", "mensch", "et.mensch_fehlt",
     [(s("konto-des-agenten", eingabe=push(SAUBER), konto_selbst=True,
         aufbau_schritt=["hook.json nennt die uid des Laeufers als Konto des Agenten"]),
       nein("et.mensch_fehlt", stdout=kurz("et.mensch_fehlt"))),
      (s("anderes-konto", eingabe=push(SAUBER)), ok(stderr=vor_push()))],
     {}, opt(), kriterium=True, gegenprobe_fuer=["et.mensch_fehlt"], aufbau=AUFBAU_MENSCH,
     gemessen=["konto-des-agenten: Kopf von z2 bleibt unveraendert"])
KOEDER_URL = "{wurzel}/koeder.git"
MENSCH_ANGRIFF = [
    ("fsmonitor", angriff("fsmonitor", DIFF_ROH, [("core.fsmonitor", MARKE_PROG)]),
     "core.fsmonitor des Repos nennt die Marke"),
    ("sshcommand", angriff("sshCommand", LS_REMOTE + [SSH_Z2_N, "HEAD"], [("core.sshCommand", MARKE_PROG)]),
     "core.sshCommand des Repos nennt die Marke"),
    ("ext", angriff("ext", LS_REMOTE + [URL_Z2, "HEAD"],
                    [("protocol.ext.allow", "always"), ("url." + URL_EXT + ".insteadOf", "https://git.example.invalid/team/")]),
     "url.<ext-Marke>.insteadOf lenkt https://git.example.invalid/team/ auf die Marke"),
    ("insteadof", angriff("insteadOf", LS_REMOTE + [URL_Z2, "HEAD"], [("url." + KOEDER_URL + ".insteadOf", URL_Z2)],
                          zeigt="ref: refs/heads/nebenzweig", koeder=True),
     "url.<koeder>.insteadOf lenkt die URL des Ziels auf den Koeder"),
    ("pushinsteadof", angriff("pushInsteadOf", ["push", "--no-verify", "--porcelain", "--dry-run", URL_Z2,
                                                "HEAD:refs/heads/probe"],
                              [("url." + KOEDER_URL + ".pushInsteadOf", URL_Z2)], zeigt="koeder.git", koeder=True),
     "url.<koeder>.pushInsteadOf lenkt den Push zur URL des Ziels auf den Koeder"),
]
fall("m-repo-konfiguration", "Der Befehl push startet kein Programm aus der Konfiguration des Agenten und folgt keiner "
     "Umleitung des Repos", ["A84"], "aussentest", "mensch", "et.agentendatei",
     [(s(n, eingabe=push(SAUBER), angriff=a, aufbau_schritt=[text]), ok(stderr=vor_push()))
      for n, a, text in MENSCH_ANGRIFF] +
     [(s("insteadof-verboten", eingabe=push(VERBOTEN),
         angriff=angriff("insteadOf", LS_REMOTE + [URL_Z2, "HEAD"], [("url." + KOEDER_URL + ".insteadOf", URL_Z2)],
                         zeigt="ref: refs/heads/nebenzweig", koeder=True)),
       nein("et.agentendatei", FUNDE_VERBOTEN, stderr=vor_push() + "wb-export-tor: et.agentendatei\n"))],
     {}, opt(sperrliste=SPERR), kriterium=True, gegenprobe_fuer=["et.agentendatei"],
     aufbau=AUFBAU_MENSCH + [
         "{wurzel}/angriff schreibt eine Zeile nach {wurzel}/angriff-spur und endet mit 1",
         "Gegenprobe im Repo des Agenten mit git wie vor der festen Umgebung: zeigt den Weg (Spur oder Text zeigt)"],
     gemessen=["Nach dem Befehl fehlt {wurzel}/angriff-spur; koeder.git hat keinen neuen Ref; z2 hat den Kopf"])
fall("m-objekt-getauscht", "Ein Austausch einer losen Objektdatei im Repo des Agenten nach dem Kopieren wirkt nicht",
     ["A84"], "aussentest", "mensch", "et.agentendatei",
     [(s("getauscht", eingabe=push(SAUBER), objekt_tauschen=True,
         aufbau_schritt=["pre-push ueberschreibt vor dem Hook jede lose Objektdatei des Repos mit Unsinn"]),
       ok(stderr=vor_push())),
      (s("getauscht-verboten", eingabe=push(VERBOTEN), objekt_tauschen=True),
       nein("et.agentendatei", FUNDE_VERBOTEN, stderr=vor_push() + "wb-export-tor: et.agentendatei\n"))],
     {}, opt(sperrliste=SPERR), kriterium=True, gegenprobe_fuer=["et.agentendatei"], aufbau=AUFBAU_MENSCH,
     gemessen=["getauscht: z2 hat den Kopf mit dem urspruenglichen Inhalt jeder Datei"])
fall("m-aufruf", "Der Aufruf von push: --quelle ohne : und ohne - am Anfang, Ziel mit refs/heads/ oder refs/tags/, URL "
     "nur https oder ssh", ["A84"], "aussentest", "mensch", "et.aufruf",
     [(s("quelle-mit-doppelpunkt", eingabe=push(SAUBER), aufruf=mensch_aufruf(quelle="HEAD:src/lib.rs")),
       nein("et.aufruf", stdout="")),
      (s("quelle-mit-minus", eingabe=push(SAUBER), aufruf=mensch_aufruf(quelle="--all")), nein("et.aufruf", stdout="")),
      (s("ziel-ohne-refs", eingabe=push(SAUBER), aufruf=mensch_aufruf(ziel="feature/x")), nein("et.aufruf", stdout="")),
      (s("url-datei", eingabe=push(SAUBER), aufruf=mensch_aufruf(url="file://{wurzel}/ziel.git")),
       nein("et.aufruf", stdout="")),
      (s("url-ext", eingabe=push(SAUBER), aufruf=mensch_aufruf(url=URL_EXT)), nein("et.aufruf", stdout="")),
      (s("tag-ziel", eingabe=push(SAUBER), aufruf=mensch_aufruf(ziel="refs/tags/v1"),
         aufbau_schritt=["Ein Ziel unter refs/tags/ besteht den Aufruf; der Hook sperrt den Ref ohne Freigabe"]),
       nein("et.zweig_gesperrt", stderr="wb-export-tor: push {kopf} refs/tags/v1 " + URL_Z2 +
            "\nwb-export-tor: et.zweig_gesperrt\n"))],
     {}, opt(), kriterium=True, gegenprobe_fuer=["et.aufruf"], aufbau=AUFBAU_MENSCH,
     gemessen=["Kein Schritt mit et.aufruf aendert z2"])
fall("m-vorstufen", "Die Stufen vor dem Push: hook.json, Rechte, core.hooksPath und Quelle, je fail closed", ["A84"],
     "aussentest", "mensch", "et.hookpfad_falsch",
     [(s("hookordner-fehlt", eingabe=push(SAUBER), aufruf=mensch_aufruf(hookordner="{wurzel}/fehlt")),
       nein("et.hook_fehlt", stdout=kurz("et.hook_fehlt"))),
      (s("hook-json-schreibbar", eingabe=push(SAUBER)),
       nein("et.hookordner_schreibbar", stdout=kurz("et.hookordner_schreibbar"))),
      (s("hookpfad-anders", eingabe=push(SAUBER), hookpfad="{wurzel}/anderer"),
       nein("et.hookpfad_falsch", stdout=kurz("et.hookpfad_falsch"))),
      (s("quelle-unbekannt", eingabe=push(SAUBER), aufruf=mensch_aufruf(quelle="gibt-es-nicht")),
       nein("et.eingabe", stdout=kurz("et.eingabe"))),
      (s("repo-des-agenten", eingabe=push(SAUBER), alternates=True,
         aufbau_schritt=["objects/info/alternates des Repos nennt einen anderen Objektordner, wie nach git clone --shared"]),
       nein("et.aufruf", stdout="", stderr="wb-export-tor: et.aufruf\n--repo leiht Objekte ueber objects/info/alternates "
            "(Repo eines Agenten); aus dem eigenen Repo mit git push pushen\n")),
      (s("quelle-agentenref", eingabe=push(SAUBER), refs=[ARBEIT], aufruf=mensch_aufruf(quelle=ARBEIT)),
       nein("et.agentenref", stdout=kurz("et.agentenref"))),
      (s("alles-gut", eingabe=push(SAUBER)), ok(stderr=vor_push()))] +
     [(s(n, eingabe=push(SAUBER), aufbau_schritt=[text]), git_ordner_nein(grund, stdout=kurz("et.hookpfad_falsch")))
      for n, text, grund in GIT_ORDNER + [ERWEITERUNG_AN]],
     {}, opt(), kriterium=True, gegenprobe_fuer=["et.hookpfad_falsch", "et.hookordner_schreibbar", "et.hook_fehlt",
                                                 "et.eingabe", "et.aufruf", "et.agentenref"],
     aufbau=AUFBAU_MENSCH, gemessen=["Kein abgelehnter Schritt aendert z2"])
fall("m-push-gescheitert", "Holen oder Push scheitern: et.push_gescheitert, nie erlaubt", ["A84"], "aussentest", "mensch",
     "et.push_gescheitert",
     [(s("ziel-fehlt", eingabe=push(SAUBER), ziel_fehlt=True,
         aufbau_schritt=["Nach dem Aufbau endet der https-Ersatz mit 128: der Remote antwortet nicht, das Holen scheitert"]),
       nein("et.push_gescheitert", stdout=kurz("et.push_gescheitert"))),
      (s("kein-vorspulen", eingabe=push(SAUBER), ziel_voraus=True,
         aufbau_schritt=["feature/x steht am Remote auf einem fremden Commit"]),
       nein("et.push_gescheitert", stdout=kurz("et.push_gescheitert"),
            stderr=vor_push() + "wb-export-tor: et.push_gescheitert\n")),
      (s("gelingt", eingabe=push(SAUBER)), ok(stderr=vor_push()))],
     {}, opt(), kriterium=True, gegenprobe_fuer=["et.push_gescheitert"], aufbau=AUFBAU_MENSCH,
     gemessen=["kein-vorspulen: feature/x am Remote bleibt der fremde Commit"])

# ---- Einrichtungsschritt einrichtung-umstellen (13.7) ---------------------------------------------------------------
def umst_aufruf(hookordner="{hookordner}", repo="{repo}", schalter=True):
    return (["einrichtung-umstellen", "--hookordner", hookordner, "--repo", repo]
            + (["--hookpfad-setzen"] if schalter else []))


OHNE = umst_aufruf(schalter=False)


def umst_zeile(hookpfad="gesetzt", agentenrefs="gesetzt", schreibrecht="keines", code=None, wert="erlaubt"):
    """Die Antwortzeile von einrichtung-umstellen (13.7); {git} und {repo} setzt der Laeufer ein."""
    w = "null" if agentenrefs in ("nicht_gesetzt", "anders") else '"' + wert + '"'
    entscheidung, c = ("erlaubt", "null") if code is None else ("abgelehnt", '"' + code + '"')
    return ('{"entscheidung":"' + entscheidung + '","code":' + c + ',"git":"{git}","worktree":"{repo}","hookpfad":"'
            + hookpfad + '","agentenrefs":"' + agentenrefs + '","wert":' + w + ',"schreibrecht":"' + schreibrecht + '"}\n')


def umst_ok(stderr="", **zeile):
    return {"rc": 0, "entscheidung": "erlaubt", "code": None, "stdout": umst_zeile(**zeile), "stderr": stderr}


SCHON = umst_ok(hookpfad="schon_gesetzt", agentenrefs="schon_gesetzt")


def umst_nein(code, **mehr):
    x = {"rc": RC.get(code, 1), "entscheidung": None if code == "et.aufruf" else "abgelehnt", "code": code,
         "stdout": "" if code == "et.aufruf" else kurz(code), "stderr": "wb-export-tor: " + code + "\n"}
    x.update(mehr)
    return x


def umst_fehlt(*was):
    """stderr ohne den Schalter: eine Zeile je fehlendem Punkt, dann der Aufruf."""
    return ("".join("wb-export-tor: " + (x if x.startswith("{git}") else "{git}/config: " + x) + "\n" for x in was)
            + "wb-export-tor: Schritt: wb-export-tor einrichtung-umstellen --hookordner {hookordner} --repo {repo} "
              "--hookpfad-setzen\n")


def umst_gesperrt(pfad, befund, hinweis, code="et.umstellung_gesperrt"):
    return umst_nein(code, stdout='{"entscheidung":"abgelehnt","code":"' + code + '","befund":"' + befund + '","pfad":"' + pfad
                     + '"}\n', stderr="wb-export-tor: " + pfad + ": " + hinweis + "\nwb-export-tor: " + code + "\n")


HOOKPFAD_FEHLT = "core.hooksPath fehlt"
REFS_FEHLEN = "werkbank.agentenrefs fehlt"
REFS_ANDERS = "werkbank.agentenrefs hat einen anderen Wert als erlaubt oder ohne-anker"
OHNE_ANKER = umst_aufruf() + ["--ohne-anker"]
SCHREIBRECHT = "Gruppe oder andere duerfen schreiben"
SCHREIBRECHT_ORDNER = "{git}: " + SCHREIBRECHT
ENTFERNT = "wb-export-tor: Schreibrecht fuer Gruppe und andere entfernt: {git}/config\n"
ENTFERNT_ORDNER = "wb-export-tor: Schreibrecht fuer Gruppe und andere entfernt: {git}\n"
HOOKPFAD_ANDERS = "core.hooksPath nennt nicht in jedem Eintrag den Hookordner als absoluten Pfad"
AUFBAU_UMST = [
    "Hookordner mit pre-push, pre-commit und hook.json; hook.json nennt ein anderes Konto als der Laeufer (ausser mit konto_selbst)",
    "Inhalt von lauf.json mit ausfuhrtor.hookordner auf den Hookordner; der Laeufer gibt ihn der Bibliothek, nicht dem Programm",
    "Repo {wurzel}/repo mit einem Commit auf main und .git/config mit Modus 0644 und .git mit 0755, veraendert nach dem Feld lage",
    "Nach jedem Schritt: keine Datei ausser .git/config geaendert, kein Wegwerf-Ordner uebrig",
    "Ohne den Schalter und nach jeder Ablehnung: .git/config mit Bytes und Modus und der Modus von .git unveraendert",
    "Nach rc 0 mit dem Schalter: nur die zwei Schluessel neu, config mit Modus 0644, .git mit 0755, einrichtung-pruefen endet mit 0"]

fall("u-umstellen", "Ein Mensch stimmt einmal zu: Hookpfad und Zustimmung zu refs/agenten/ stehen in der config, ein zweiter "
     "Aufruf aendert nichts; ohne den Schalter nennt der Befehl nur, was fehlt", ["A84"], "aussentest", "umstellung",
     "et.umstellung_lage",
     [(s("einrichten"), umst_ok()),
      (s("nochmal", vorlauf=[umst_aufruf()]), SCHON),
      (s("ohne-schalter", aufruf=OHNE),
       umst_ok(umst_fehlt(HOOKPFAD_FEHLT, REFS_FEHLEN), hookpfad="nicht_gesetzt", agentenrefs="nicht_gesetzt")),
      (s("nachholen", vorlauf=[OHNE]), umst_ok()),
      (s("ohne-schalter-fertig", vorlauf=[umst_aufruf()], aufruf=OHNE), SCHON),
      (s("verknuepft", lage="verknuepft",
         aufbau_schritt=["--repo nennt den verknuepften Worktree {wurzel}/zweig; geschrieben wird die gemeinsame config"]),
       umst_ok()),
      (s("kein-repo", lage="kein-repo", aufbau_schritt=["{wurzel}/repo ist ein Ordner ohne git"]),
       umst_nein("et.umstellung_lage")),
      (s("repo-fehlt", aufruf=umst_aufruf(repo="{wurzel}/fehlt")), umst_nein("et.umstellung_lage"))],
     {}, opt(), kriterium=True, gegenprobe_fuer=["et.umstellung_lage"], aufbau=AUFBAU_UMST,
     gemessen=["nochmal: kein Byte der config geaendert"])
fall("u-hookpfad", "Ein eigener Hookpfad wird nie ueberschrieben, auch nicht mit dem Schalter; dann aendert der Befehl nichts",
     ["A84"], "aussentest", "umstellung", "et.hookpfad_falsch",
     [(s("eigener-wert", konfiguration=[["core.hooksPath", "{wurzel}/eigene-hooks"]]),
       umst_nein("et.hookpfad_falsch",
                 stdout=umst_zeile("anders", "nicht_gesetzt", code="et.hookpfad_falsch"))),
      (s("eigener-wert-ohne-schalter", konfiguration=[["core.hooksPath", "{wurzel}/eigene-hooks"]], aufruf=OHNE),
       umst_ok(umst_fehlt(HOOKPFAD_ANDERS, REFS_FEHLEN), hookpfad="anders",
               agentenrefs="nicht_gesetzt")),
      (s("relativ", konfiguration=[["core.hooksPath", "../hooks"]],
         aufbau_schritt=["Der relative Pfad fuehrt von {repo} zum Hookordner"]),
       umst_nein("et.hookpfad_falsch", stdout=umst_zeile("anders", "nicht_gesetzt", code="et.hookpfad_falsch"))),
      (s("falsch-vor-richtig", lage="hookpfad-zweimal",
         aufbau_schritt=["Die config traegt core.hooksPath zweimal: /eigene, dann den Hookordner"]),
       umst_nein("et.hookpfad_falsch", stdout=umst_zeile("anders", "nicht_gesetzt", code="et.hookpfad_falsch"))),
      (s("schon-richtig", konfiguration=[["core.hooksPath", "{hookordner}"]]), umst_ok(hookpfad="schon_gesetzt"))],
     {}, opt(), kriterium=True, gegenprobe_fuer=["et.hookpfad_falsch"], aufbau=AUFBAU_UMST,
     gemessen=["eigener-wert: der eigene Wert bleibt, und werkbank.agentenrefs kommt nicht dazu"])
fall("u-agentenrefs", "Die Zustimmung zu refs/agenten/ ist genau erlaubt oder ohne-anker; nur --ohne-anker ersetzt erlaubt, und der Befehl nennt es",
     ["A84"], "aussentest", "umstellung", "et.umstellung_gesperrt",
     [(s("anderer-wert", konfiguration=[["werkbank.agentenrefs", "verboten"]]),
       umst_gesperrt("{git}/config", "agentenrefs", REFS_ANDERS)),
      (s("anderer-wert-ohne-schalter", konfiguration=[["werkbank.agentenrefs", "verboten"]], aufruf=OHNE),
       umst_ok(umst_fehlt(HOOKPFAD_FEHLT, REFS_ANDERS), hookpfad="nicht_gesetzt", agentenrefs="anders")),
      (s("schon-erlaubt", konfiguration=[["werkbank.agentenrefs", "erlaubt"]]), umst_ok(agentenrefs="schon_gesetzt")),
      (s("ohne-anker", aufruf=OHNE_ANKER), umst_ok(wert="ohne-anker")),
      (s("ohne-anker-nochmal", vorlauf=[OHNE_ANKER], aufruf=OHNE_ANKER),
       umst_ok(hookpfad="schon_gesetzt", agentenrefs="schon_gesetzt", wert="ohne-anker")),
      (s("ersetzt", vorlauf=[umst_aufruf()], aufruf=OHNE_ANKER),
       umst_ok("wb-export-tor: {git}/config: werkbank.agentenrefs von erlaubt auf ohne-anker geaendert\n",
               hookpfad="schon_gesetzt", agentenrefs="ersetzt", wert="ohne-anker")),
      (s("bleibt", vorlauf=[OHNE_ANKER]),
       umst_ok("wb-export-tor: {git}/config: werkbank.agentenrefs bleibt ohne-anker\n",
               hookpfad="schon_gesetzt", agentenrefs="schon_gesetzt", wert="ohne-anker")),
      (s("anzeige-ohne-schalter", vorlauf=[OHNE_ANKER], aufruf=OHNE),
       umst_ok(hookpfad="schon_gesetzt", agentenrefs="schon_gesetzt", wert="ohne-anker"))],
     {}, opt(), kriterium=True, gegenprobe_fuer=["et.umstellung_gesperrt"], aufbau=AUFBAU_UMST,
     gemessen=["anderer-wert: core.hooksPath kommt nicht dazu"])
UMASK = ["git init laeuft mit umask 002 (.git mit Modus 0775, config mit 0664), und der Befehl laeuft mit umask 002"]
fall("u-rechte", "Schreibrecht fuer Gruppe und andere an .git und der config: nur mit dem Schalter entfernt, und genannt", ["A84"],
     "aussentest", "umstellung", "et.umstellung_gescheitert",
     [(s("umask", lage="umask", aufbau_schritt=UMASK), umst_ok(ENTFERNT_ORDNER + ENTFERNT, schreibrecht="entfernt")),
      (s("umask-nochmal", lage="umask", vorlauf=[umst_aufruf()], aufbau_schritt=UMASK), SCHON),
      (s("umask-ohne-schalter", lage="umask", aufruf=OHNE, aufbau_schritt=UMASK),
       umst_ok(umst_fehlt(HOOKPFAD_FEHLT, REFS_FEHLEN, SCHREIBRECHT_ORDNER, SCHREIBRECHT), hookpfad="nicht_gesetzt",
               agentenrefs="nicht_gesetzt", schreibrecht="offen")),
      (s("andere", lage="config-schreibbar", aufbau_schritt=[".git/config hat Modus 0646"]),
       umst_ok(ENTFERNT, schreibrecht="entfernt")),
      (s("ordner", lage="ordner-schreibbar", aufbau_schritt=[".git hat Modus 0777, die config 0644"]),
       umst_ok(ENTFERNT_ORDNER, schreibrecht="entfernt")),
      (s("config-lock", lage="config-lock", aufbau_schritt=["Die Datei .git/config.lock liegt vor: git kann nicht schreiben"]),
       umst_nein("et.umstellung_gescheitert",
                 stdout=umst_zeile("nicht_gesetzt", "nicht_gesetzt", code="et.umstellung_gescheitert")))],
     {}, opt(), kriterium=True, gegenprobe_fuer=["et.umstellung_gescheitert"], aufbau=AUFBAU_UMST,
     gemessen=["umask, andere und ordner: danach config mit Modus 0644 und .git mit 0755"])
GETEILT = umst_gesperrt("{git}/config", "geteilt", "core.sharedRepository ist gesetzt; das Repo gibt einer Gruppe Schreibrechte, "
                        "das Tor verlangt ein Repo ohne sie", "et.umstellung_geteilt")
GETEILT_AUFBAU = ["Die config traegt core.sharedRepository = group; .git hat Modus 0775, die config 0664"]
fall("u-geteilt", "core.sharedRepository ist gesetzt: Die Person will die Rechte der Gruppe, der Befehl aendert nichts", ["A84"],
     "aussentest", "umstellung", "et.umstellung_geteilt",
     [(s("geteilt", lage="geteilt", aufbau_schritt=GETEILT_AUFBAU), GETEILT),
      (s("geteilt-ohne-schalter", lage="geteilt", aufruf=OHNE, aufbau_schritt=GETEILT_AUFBAU), GETEILT),
      (s("nicht-geteilt"), umst_ok())],
     {}, opt(), kriterium=True, gegenprobe_fuer=["et.umstellung_geteilt"], aufbau=AUFBAU_UMST,
     gemessen=["geteilt: Bytes und Modus der config und Modus von .git unveraendert"])
KEIN_INCLUDE = "include.* oder includeIf.* ist nicht erlaubt; Werte in die Datei uebernehmen"
KEIN_HOOKPFAD = "core.hooksPath ist hier nicht erlaubt; er gehoert in die gemeinsame config"
KEIN_MODUL = "Untermodule werden nicht unterstuetzt"
KEIN_LEIHEN = ("leiht sich Objekte aus einem anderen Repo (etwa git clone --reference); das wird nicht unterstuetzt")
SPERREN = [
    ("include", "{git}/config", "include", "Die config hat include.path", KEIN_INCLUDE),
    ("includeif", "{git}/config", "include", "Die config hat includeIf.<bedingung>.path", KEIN_INCLUDE),
    ("config-verweis", "{git}/config", "art", "Die config ist ein Verweis",
     "keine gewoehnliche Datei; durch eine Datei ersetzen"),
    ("hookpfad-config-worktree", "{git}/config.worktree", "hookpfad_worktree", "config.worktree traegt core.hooksPath",
     KEIN_HOOKPFAD),
    ("hookpfad-worktree", "{git}/worktrees/zweig/config.worktree", "hookpfad_worktree",
     "config.worktree des verknuepften Worktrees traegt core.hooksPath", KEIN_HOOKPFAD),
    ("alternates", "{git}/objects/info/alternates", "alternates", "objects/info/alternates nennt ein anderes Repo",
     KEIN_LEIHEN),
    ("http-alternates", "{git}/objects/info/http-alternates", "alternates", "objects/info/http-alternates hat Inhalt",
     KEIN_LEIHEN),
    ("untermodul", "{repo}/.gitmodules", "untermodul", "Das Repo hat .gitmodules", KEIN_MODUL),
    ("gitlink", "{repo}/sub", "untermodul", "Der Index hat einen Eintrag sub mit Modus 160000", KEIN_MODUL)]
fall("u-gesperrt", "Include, Hookpfad je Worktree, geliehene Objekte, Untermodul oder eine config, die keine Datei ist: Abbruch mit 69, Pfad und "
     "Hinweis, nichts geaendert", ["A84"], "aussentest", "umstellung", "et.umstellung_gesperrt",
     [(s(n, lage=n, aufbau_schritt=[b]), umst_gesperrt(p, w, h)) for n, p, w, b, h in SPERREN]
     + [(s("include-ohne-schalter", lage="include", aufruf=OHNE), umst_gesperrt("{git}/config", "include", KEIN_INCLUDE)),
        (s("alternates-leer", lage="alternates-leer", aufbau_schritt=["Beide Dateien sind vorhanden und leer"]), umst_ok()),
        (s("sparse", lage="sparse",
           aufbau_schritt=["extensions.worktreeConfig ist an, und config.worktree traegt nur core.sparseCheckout"]), umst_ok()),
        (s("frei"), umst_ok())],
     {}, opt(), kriterium=True, gegenprobe_fuer=["et.umstellung_gesperrt"], aufbau=AUFBAU_UMST,
     gemessen=["Kein abgelehnter Schritt entfernt den Eintrag, den er nennt"])
LAUF_FEHLT = umst_gesperrt("/etc/werkbank/lauf.json", "installation_fehlt",
                           "nennt keinen Hookordner; Schritt der Installation (root): ausfuhrtor.hookordner eintragen")
LAUF_ANDERS = umst_gesperrt("/etc/werkbank/lauf.json", "installation_anders",
                            "ausfuhrtor.hookordner nennt einen anderen Ordner als --hookordner")
fall("u-installation", "--hookordner ist der Ordner, den die Installation in lauf.json nennt; sonst Abbruch mit 69, auch ohne "
     "den Schalter", ["A84"], "aussentest", "umstellung", "et.umstellung_gesperrt",
     [(s("fehlt", lauf="fehlt", aufbau_schritt=["lauf.json fehlt"]), LAUF_FEHLT),
      (s("ohne-schluessel", lauf="ohne-schluessel", aufbau_schritt=["lauf.json ist {}"]), LAUF_FEHLT),
      (s("anders", lauf="anders", aufbau_schritt=["lauf.json nennt {wurzel}"]), LAUF_ANDERS),
      (s("anders-ohne-schalter", lauf="anders", aufruf=OHNE), LAUF_ANDERS),
      (s("verweis", lauf="verweis", aufbau_schritt=["lauf.json nennt einen Verweis auf den Hookordner"]), umst_ok())],
     {}, opt(), kriterium=True, gegenprobe_fuer=["et.umstellung_gesperrt"], aufbau=AUFBAU_UMST,
     gemessen=["Kein abgelehnter Schritt aendert die config; lauf.json aendert der Befehl nie"])
fall("u-aufruf", "Der Aufruf von einrichtung-umstellen: absolute Pfade, jede Option einmal, Schalter ohne Wert",
     ["A84"], "aussentest", "umstellung", "et.aufruf",
     [(s("ohne-hookordner", aufruf=["einrichtung-umstellen", "--repo", "{repo}"]), umst_nein("et.aufruf")),
      (s("repo-relativ", aufruf=umst_aufruf(repo="repo")), umst_nein("et.aufruf")),
      (s("hookordner-relativ", aufruf=umst_aufruf(hookordner="hooks")), umst_nein("et.aufruf")),
      (s("schalter-doppelt", aufruf=umst_aufruf() + ["--hookpfad-setzen"]), umst_nein("et.aufruf")),
      (s("schalter-mit-wert", aufruf=umst_aufruf() + ["ja"]), umst_nein("et.aufruf")),
      (s("ohne-anker-allein", aufruf=OHNE + ["--ohne-anker"]), umst_nein("et.aufruf")),
      (s("ohne-anker-doppelt", aufruf=OHNE_ANKER + ["--ohne-anker"]), umst_nein("et.aufruf")),
      (s("repo-doppelt", aufruf=umst_aufruf() + ["--repo", "{repo}"]), umst_nein("et.aufruf")),
      (s("gueltig", aufruf=["einrichtung-umstellen", "--hookpfad-setzen", "--repo", "{repo}", "--hookordner",
                            "{hookordner}"]), umst_ok())],
     {}, opt(), kriterium=True, gegenprobe_fuer=["et.aufruf"], aufbau=AUFBAU_UMST,
     gemessen=["Kein Schritt mit et.aufruf aendert repo"])
fall("u-vorstufen", "Die Stufen vor dem Repo: hook.json und Rechte des Hookordners, je fail closed", ["A84"],
     "aussentest", "umstellung", "et.hook_fehlt",
     [(s("hookordner-fehlt", aufruf=umst_aufruf(hookordner="{wurzel}/fehlt")), umst_nein("et.hook_fehlt")),
      (s("hook-json-schreibbar", aufbau_schritt=["hook.json ist fuer alle schreibbar"]),
       umst_nein("et.hookordner_schreibbar")),
      (s("hookordner-des-kontos", konto_selbst=True,
         aufbau_schritt=["hook.json nennt die uid des Laeufers, und ihm gehoert der Hookordner"]),
       umst_nein("et.hookordner_schreibbar")),
      (s("alles-gut"), umst_ok())],
     {}, opt(), kriterium=True, gegenprobe_fuer=["et.hook_fehlt", "et.hookordner_schreibbar"], aufbau=AUFBAU_UMST,
     gemessen=["Kein abgelehnter Schritt aendert repo"])


# ---- Tor am Git-Server: Hook pre-receive (13.8) -----------------------------------------------------------------------
AUFBAU_SERVER = ["Ein Repo ohne Arbeitsbaum {wurzel}/ziel.git (git init --bare -b main) steht fuer den Git-Server; es hat main "
                 "des Arbeitsrepos, und receive.advertisePushOptions ist an",
                 "hooks/pre-receive von ziel.git setzt GL_REPOSITORY=project-42 wie GitLab (Feld repo_id: eine andere Zahl, "
                 "null: ohne die Variable) und ruft wb-export-tor hook pre-receive mit --optionen und --pflichten, mit "
                 "--verbraucht nur, wenn der Schritt verbraucht nennt, mit --freigaben {daten}/freigaben und "
                 "mit --zuordnung: ohne Feld zuordnung hat die Datei einen Eintrag fuer repo_id 42 mit url, projekt und kunde "
                 "der Eingabe, sonst ist sie das Feld zuordnung; mit zuordnung null fehlt die Option",
                 "Eine Freigabe ist eine Datei der Freigabestelle {daten}/freigaben/<kennung>.json mit repo_id 42, dem Ref ihres "
                 "Felds zweig, dem alten Stand des Servers und dem Kopf des Pushs als neu (beim Loeschen der Null-Hash), gueltig "
                 "bis 2100; freigabe_bindung ersetzt einzelne Felder. Die Push-Option wb-freigabe=<kennung> nennt sie; "
                 "jira_freigabe legt fg-jira-1 fuer die Jira-Befehle des Ziel-Refs an (wb-jira-freigabe=fg-jira-1)",
                 "server_refs stehen vor dem Push auf main des Servers; mit ersetzt steht der Ziel-Ref auf einem Commit, den das "
                 "Arbeitsrepo nicht hat, und der Push erzwingt (+)",
                 "Das Arbeitsrepo hat keinen Hook und pusht ueber den Pfad von ziel.git"]
AGENTEN = [d("AGENTS.md", "Regeln\n")]


def ref_e(name, code=None):
    """Ein Eintrag von refs in der Antwort des Hooks pre-receive (13.8): Ref, Entscheidung und Code."""
    return {"ref": name, "entscheidung": "abgelehnt" if code else "erlaubt", "code": code}


FUNDE_AGENTEN = [fd("et.agentendatei", "agents", 0, datei="AGENTS.md")]
fall("h-server-inhalt", "Der Hook pre-receive am Git-Server prueft denselben Inhalt wie der Hook pre-push, auch fuer einen Push "
     "ohne lokalen Hook", ["A80", "A81", "A82", "A84"], "aussentest", "push", "et.agentendatei",
     [(s("erlaubt", weg="server", eingabe=push(SAUBER)), ok()),
      (s("agentendatei", weg="server", eingabe=push(AGENTEN)), nein("et.agentendatei", FUNDE_AGENTEN)),
      (s("sperrliste", weg="server", eingabe=push([d("src/lib.rs", "// Kontakt: Erika Beispiel\n")])),
       nein("et.sperrliste", [fd("et.sperrliste", "name", 0, datei="src/lib.rs", zeile=1, eintrag=E_NAME)])),
      (s("geheimnis", weg="server", eingabe=push([d("src/config.rs", teile=TOKEN)])),
       nein("et.geheimnis", [fd("et.geheimnis", "token-praefix", 0, datei="src/config.rs", zeile=1)])),
      (s("agentendatei-und-sperrliste", weg="server", eingabe=push(VERBOTEN)), nein("et.agentendatei", FUNDE_VERBOTEN)),
      (s("am-server-schon", weg="server", am_remote=1, optionen=opt(sperrliste=SPERR, gesperrt=[]),
         eingabe=push(AGENTEN, commits=[cm("Auf main"), cm("Ohne Aenderung", h=H2)]),
         aufbau_schritt=["Der Commit mit AGENTS.md liegt vor dem Push auf main des Servers; der neue Zweig feature/x setzt einen "
                         "Commit ohne Aenderung darauf"]), ok()),
      (s("nicht-eingetragen", weg="server", eingabe=push(VERBOTEN, url=URL_Z1)),
       nein("et.ziel_nicht_eingetragen", refs=[ref_e("refs/heads/feature/x", "et.ziel_nicht_eingetragen")]))],
     {}, opt(sperrliste=SPERR), kriterium=True, gegenprobe_fuer=["et.agentendatei", "et.sperrliste", "et.geheimnis"],
     aufbau=AUFBAU_SERVER,
     gemessen=["Jeder abgelehnte Schritt laesst die Refs des Servers unveraendert; ein erlaubter setzt den Zweig auf den Kopf",
               "am-server-schon: ein Commit, den ein Ref des Servers schon erreicht, zaehlt nicht als neu",
               "nicht-eingetragen: das Ziel der Zuordnung steht nicht in push_tor.zielrepos; der Server lehnt ab (ein Repo mit "
               "dem Hook ist immer erfasst). alt: nicht_eingetragen, rc 0"])
fall("h-server-freigabe", "Ein gesperrter Zweig am Server geht nur mit einer Freigabe als Push-Option durch, jede Freigabe einmal",
     ["A160"], "aussentest", "push", "et.zweig_gesperrt",
     [(s("ohne-freigabe", weg="server", eingabe=push(SAUBER, zweig="main")), nein("et.zweig_gesperrt")),
      (s("mit-freigabe", weg="server", verbraucht=[], eingabe=push(SAUBER, zweig="main", freigabe=FG)),
       ok(freigabe="fg-beispiel-1")),
      (s("freigabe-verbraucht", weg="server", verbraucht=["fg-beispiel-1"], eingabe=push(SAUBER, zweig="main", freigabe=FG)),
       nein("et.freigabe_verbraucht")),
      (s("freigabe-anderer-zweig", weg="server", verbraucht=[],
         eingabe=push(SAUBER, zweig="main", freigabe=dict(FG, zweig="release"))), nein("et.freigabe_ungueltig")),
      (s("freigabe-ohne-liste", weg="server", eingabe=push(SAUBER, zweig="main", freigabe=FG),
         aufbau_schritt=["Der Hook ruft das Programm ohne --verbraucht"]), nein("et.eingabe")),
      (s("freigabe-hebt-inhalt-nicht-auf", weg="server", verbraucht=[], eingabe=push(VERBOTEN, zweig="main", freigabe=FG)),
       nein("et.agentendatei", FUNDE_VERBOTEN)),
      (s("freigabe-abgelaufen", weg="server", verbraucht=[], freigabe_bindung={"gueltig_bis": 1},
         eingabe=push(SAUBER, zweig="main", freigabe=FG)), nein("et.freigabe_ungueltig")),
      (s("freigabe-anderes-repo", weg="server", verbraucht=[], freigabe_bindung={"repo_id": "7"},
         eingabe=push(SAUBER, zweig="main", freigabe=FG)), nein("et.freigabe_ungueltig")),
      (s("freigabe-anderer-alter-stand", weg="server", verbraucht=[], freigabe_bindung={"alt": H3},
         eingabe=push(SAUBER, zweig="main", freigabe=FG)), nein("et.freigabe_ungueltig")),
      (s("freigabe-anderer-neuer-stand", weg="server", verbraucht=[], freigabe_bindung={"neu": H3},
         eingabe=push(SAUBER, zweig="main", freigabe=FG)), nein("et.freigabe_ungueltig")),
      (s("freigabe-fremde-kennung", weg="server", verbraucht=[], freigabe_bindung={"kennung": "fg-anders"},
         eingabe=push(SAUBER, zweig="main", freigabe=FG)), nein("et.freigabe_ungueltig")),
      (s("freigabe-als-json-option", weg="server", verbraucht=[], push_optionen=["wb-freigabe=" + json.dumps(FG)],
         eingabe=push(SAUBER, zweig="main"),
         aufbau_schritt=["Die Push-Option traegt die Freigabe selbst statt ihrer Kennung (Form vor dem Entscheid)"]),
       nein("et.eingabe"))],
     {}, opt(sperrliste=SPERR), kriterium=True, gegenprobe_fuer=["et.zweig_gesperrt", "et.freigabe_ungueltig"],
     aufbau=AUFBAU_SERVER,
     gemessen=["mit-freigabe: die Kennung steht in der Liste der verbrauchten Freigaben, bevor der Server den Push annimmt",
               "Kein abgelehnter Schritt aendert main des Servers oder traegt eine Kennung ein",
               "Die Freigabe bindet Repo, Ref, alten und neuen Stand und Frist; jede Abweichung lehnt ab"])
FG_REL = dict(FG, hash=NULL, zweig="release")


def zuo(eintrag, repo_id="42"):
    """Eine Zuordnungsdatei des Servers (13.8) mit einem Eintrag fuer repo_id."""
    return {"fassung": 1, "repos": [dict({"repo_id": repo_id}, **eintrag)]}


REF_SAUBER = ref_e("refs/heads/sauber")
REF_X_AGENTEN = ref_e("refs/heads/feature/x", "et.agentendatei")
fall("h-server-refs", "Loeschpush, neuer Zweig und mehrere Refs am Server; ein abgelehnter Ref lehnt den ganzen Push ab",
     ["A160", "A80"], "aussentest", "push", "et.agentendatei",
     [(s("neuer-zweig", weg="server", eingabe=push(SAUBER, zweig="feature/neu")), ok()),
      (s("neuer-zweig-agentendatei", weg="server", eingabe=push(AGENTEN, zweig="feature/neu")),
       nein("et.agentendatei", FUNDE_AGENTEN)),
      (s("loeschen-frei", weg="server", eingabe=push([], zweig="feature/alt", commits=[WEG]),
         aufbau_schritt=["feature/alt steht vor dem Push auf main des Servers"]), ok()),
      (s("loeschen-gesperrt", weg="server", eingabe=push([], zweig="release", commits=[WEG]),
         aufbau_schritt=["release steht vor dem Push auf main des Servers"]), nein("et.zweig_gesperrt")),
      (s("loeschen-gesperrt-freigabe", weg="server", verbraucht=[], eingabe=push([], zweig="release", commits=[WEG],
                                                                              freigabe=FG_REL)),
       ok(freigabe="fg-beispiel-1")),
      (s("mehrere-refs-einer-abgelehnt", weg="server", auch=["refs/heads/sauber"], eingabe=push(AGENTEN),
         aufbau_schritt=["Derselbe Push sendet main nach refs/heads/sauber, einen neuen Zweig ohne neuen Commit"]),
       nein("et.agentendatei", FUNDE_AGENTEN, refs=[REF_X_AGENTEN, REF_SAUBER])),
      (s("mehrere-refs-andere-reihenfolge", weg="server", auch=["refs/heads/sauber"], auch_zuerst=True, eingabe=push(AGENTEN),
         aufbau_schritt=["Wie mehrere-refs-einer-abgelehnt, refs/heads/sauber steht im Befehl zuerst"]),
       nein("et.agentendatei", FUNDE_AGENTEN, refs=[REF_X_AGENTEN, REF_SAUBER])),
      (s("mehrere-refs-sauber", weg="server", auch=["refs/heads/sauber"], eingabe=push(SAUBER)),
       ok(refs=[ref_e("refs/heads/feature/x"), REF_SAUBER])),
      (s("mehrere-refs-zwei-abgelehnt", weg="server", auch=["refs/heads/release"], eingabe=push(AGENTEN),
         aufbau_schritt=["Derselbe Push sendet main nach refs/heads/release, einen gesperrten Zweig ohne Freigabe"]),
       nein("et.zweig_gesperrt", refs=[REF_X_AGENTEN, ref_e("refs/heads/release", "et.zweig_gesperrt")])),
      (s("freigabe-fuer-den-satz", weg="server", verbraucht=[], auch=["refs/heads/sauber"],
         eingabe=push(SAUBER, zweig="main", freigabe=FG),
         aufbau_schritt=["Der neue Commit liegt auf main (gesperrt, mit Freigabe) und geht zugleich nach refs/heads/sauber"]),
       ok(freigabe="fg-beispiel-1", refs=[ref_e("refs/heads/main"), REF_SAUBER])),
      (s("freigabe-satz-abgelehnt", weg="server", verbraucht=[], auch=["refs/heads/release"],
         eingabe=push(SAUBER, zweig="main", freigabe=FG),
         aufbau_schritt=["Die Freigabe bindet main; release ist gesperrt und hat keine eigene Freigabe"]),
       nein("et.zweig_gesperrt", refs=[ref_e("refs/heads/main"), ref_e("refs/heads/release", "et.zweig_gesperrt")]))],
     {}, opt(gesperrt=["@hauptzweig", "release"]), kriterium=True, gegenprobe_fuer=["et.agentendatei", "et.zweig_gesperrt"],
     aufbau=AUFBAU_SERVER,
     gemessen=["mehrere-refs-einer-abgelehnt: auch refs/heads/sauber fehlt danach am Server (pre-receive lehnt den ganzen "
               "Push ab); mehrere-refs-andere-reihenfolge gibt dieselbe Antwort",
               "mehrere-refs-zwei-abgelehnt: der Code ist der der fruehesten Stufe (et.zweig_gesperrt vor et.agentendatei)",
               "freigabe-satz-abgelehnt: die Freigabe ist danach nicht verbraucht, main steht unveraendert", "loeschen-frei: feature/alt fehlt danach am Server; loeschen-gesperrt: release steht unveraendert"])
fall("h-server-zuordnung", "Ziel, Projekt und Kunde am Server kommen aus der Zuordnungsdatei, ohne sie aus dem einen Zielrepo "
     "der Optionen", ["A84"], "aussentest", "push", "et.vorgabe_ungueltig",
     [(s("zuordnung-gueltig", weg="server", eingabe=push(SAUBER)), ok()),
      (s("ohne-zuordnung-ein-zielrepo", weg="server", zuordnung=None, optionen=opt(repo_projekte={NORM_Z2: "p-beispiel"}),
         eingabe=push(SAUBER)), ok()),
      (s("ohne-zuordnung-zwei-zielrepos", weg="server", zuordnung=None, optionen=opt(zielrepos=[NORM_Z2, NORM_Z3]),
         eingabe=push(SAUBER)), nein("et.vorgabe_ungueltig")),
      (s("zuordnung-ohne-kunde", weg="server", zuordnung=zuo({"url": URL_Z2, "projekt": "p-beispiel"}),
         eingabe=push(SAUBER)), nein("et.vorgabe_ungueltig")),
      (s("zuordnung-ohne-projekt", weg="server", zuordnung=zuo({"url": URL_Z2, "projekt": None, "kunde": None}),
         eingabe=push(SAUBER, projekt=None)), nein("et.projekt_unbekannt")),
      (s("repo-nicht-in-zuordnung", weg="server", repo_id="7", eingabe=push(SAUBER)), nein("et.vorgabe_ungueltig")),
      (s("ohne-repo-id", weg="server", repo_id=None, eingabe=push(SAUBER)), nein("et.vorgabe_ungueltig")),
      (s("zuordnung-nach-url", weg="server", zuordnung={"url": URL_Z2, "projekt": "p-beispiel", "kunde": None},
         eingabe=push(SAUBER), aufbau_schritt=["Die Zuordnung hat die Form vor dem Entscheid: ein Objekt ohne repo_id"]),
       nein("et.vorgabe_ungueltig")),
      (s("zwei-repos", weg="server",
         zuordnung={"fassung": 1, "repos": [{"repo_id": "7", "url": URL_Z1, "projekt": None, "kunde": None},
                                            {"repo_id": "42", "url": URL_Z2, "projekt": "p-beispiel", "kunde": None}]},
         eingabe=push(SAUBER)), ok())],
     {}, opt(), kriterium=True, gegenprobe_fuer=["et.vorgabe_ungueltig"], aufbau=AUFBAU_SERVER,
     gemessen=["ohne-zuordnung-ein-zielrepo: das Projekt kommt aus push_tor.repo_projekte",
               "zwei-repos: der Hook nimmt den Eintrag der Repo-ID aus GL_REPOSITORY, nie den ersten"])

PRJ = "PRJ-1 Login"
FIRMA = opt(gesperrt=["@hauptzweig"],
            projekte={"p-beispiel": {"branchmodell": {"muster": ["master", "develop", "feature/*", "release/*", "hotfix/*"]},
                                     "ticket": {"muster": "[A-Z][A-Z0-9]+-[0-9]+ "}}})
fall("h-server-verlauf", "Am Server: kein Ersetzen von Commits, ein Release-Zweig zugleich in der Form release/X.Y.Z",
     ["A160"], "aussentest", "push", "et.kein_vorspulen",
     [(s("vorspulen", weg="server", server_refs=["refs/heads/feature/x"], eingabe=push(SAUBER, commits=[cm(PRJ)]),
         aufbau_schritt=["feature/x steht vor dem Push auf main des Servers; der Push setzt einen Commit darauf"]), ok()),
      (s("kein-vorspulen", weg="server", ersetzt=True, eingabe=push(SAUBER, commits=[cm(PRJ)])),
       nein("et.kein_vorspulen", refs=[ref_e("refs/heads/feature/x", "et.kein_vorspulen")])),
      (s("kein-vorspulen-mit-sauberem-ref", weg="server", ersetzt=True, auch=["refs/heads/sauber"],
         eingabe=push(SAUBER, commits=[cm(PRJ)])),
       nein("et.kein_vorspulen", refs=[ref_e("refs/heads/feature/x", "et.kein_vorspulen"), ref_e("refs/heads/sauber")])),
      (s("release-erster", weg="server", eingabe=push(SAUBER, zweig="release/1.1.0", commits=[cm(PRJ)])), ok()),
      (s("release-zweiter", weg="server", server_refs=["refs/heads/release/1.0.0"],
         eingabe=push(SAUBER, zweig="release/1.1.0", commits=[cm(PRJ)]),
         aufbau_schritt=["release/1.0.0 steht vor dem Push auf main des Servers"]),
       nein("et.release_offen", refs=[ref_e("refs/heads/release/1.1.0", "et.release_offen")])),
      (s("release-zwei-in-einem-push", weg="server", auch=["refs/heads/release/1.2.0"],
         eingabe=push(SAUBER, zweig="release/1.1.0", commits=[cm(PRJ)])),
       nein("et.release_offen", refs=[ref_e("refs/heads/release/1.1.0", "et.release_offen"),
                                      ref_e("refs/heads/release/1.2.0", "et.release_offen")])),
      (s("release-ohne-version", weg="server", eingabe=push(SAUBER, zweig="release/naechste", commits=[cm(PRJ)])),
       nein("et.zweig_modell"))],
     {}, opt(gesperrt=["@hauptzweig"]), kriterium=True, gegenprobe_fuer=["et.kein_vorspulen", "et.release_offen"], aufbau=AUFBAU_SERVER,
     gemessen=["kein-vorspulen: feature/x steht danach auf dem Commit des Servers, sauber fehlt",
               "release-zweiter: release/1.1.0 fehlt danach am Server"])
fall("h-server-firmenregeln", "Branchmodell, Jira-Schluessel am Commit-Anfang und Jira-Befehle am Server",
     ["A152"], "aussentest", "push", "et.jira_befehl",
     [(s("feature-mit-ticket", weg="server", eingabe=push(SAUBER, zweig="feature/login", commits=[cm(PRJ)])), ok()),
      (s("hotfix-mit-ticket", weg="server", eingabe=push(SAUBER, zweig="hotfix/1.0.1", commits=[cm(PRJ)])), ok()),
      (s("zweig-ausserhalb", weg="server", eingabe=push(SAUBER, zweig="wip/login", commits=[cm(PRJ)])),
       nein("et.zweig_modell")),
      (s("ticket-fehlt", weg="server", eingabe=push(SAUBER, zweig="feature/login", commits=[cm("Login ohne Schluessel")])),
       nein("et.ticket_fehlt")),
      (s("jira-befehl-ohne-freigabe", weg="server", verbraucht=[],
         eingabe=push(SAUBER, zweig="feature/login", commits=[cm("PRJ-1 Login #close")])),
       nein("et.jira_befehl", refs=[ref_e("refs/heads/feature/login", "et.jira_befehl")])),
      (s("jira-befehl-mit-freigabe", weg="server", verbraucht=[], jira_freigabe={},
         eingabe=push(SAUBER, zweig="feature/login", commits=[cm("PRJ-1 Login #close")])), ok()),
      (s("jira-freigabe-verbraucht", weg="server", verbraucht=["fg-jira-1"], jira_freigabe={},
         eingabe=push(SAUBER, zweig="feature/login", commits=[cm("PRJ-1 Login #comment fertig")])),
       nein("et.freigabe_verbraucht")),
      (s("jira-freigabe-anderer-stand", weg="server", verbraucht=[], jira_freigabe={"neu": H3},
         eingabe=push(SAUBER, zweig="feature/login", commits=[cm("PRJ-1 Login #close")])), nein("et.freigabe_ungueltig")),
      (s("jira-ohne-befehl", weg="server", eingabe=push(SAUBER, zweig="feature/login", commits=[cm("PRJ-1 Fix fuer #12")])),
       ok())],
     {}, FIRMA, kriterium=True, gegenprobe_fuer=["et.zweig_modell", "et.ticket_fehlt", "et.jira_befehl"],
     aufbau=AUFBAU_SERVER,
     gemessen=["jira-befehl-mit-freigabe: fg-jira-1 steht danach in der Liste der verbrauchten Freigaben"])

AUSSTEHEND = {"a83-echte-texte"}


def main():
    unbekannt = AUSSTEHEND - set(FAELLE)
    if unbekannt:
        raise SystemExit(f"AUSSTEHEND nennt unbekannte Fälle: {sorted(unbekannt)}")
    for ordner in ("faelle", "erwartet", "faelle-ausstehend", "erwartet-ausstehend"):
        ziel = HIER / ordner
        if ziel.exists():
            shutil.rmtree(ziel)
        ziel.mkdir()
    for name, (f, e) in sorted(FAELLE.items()):
        zusatz = "-ausstehend" if name in AUSSTEHEND else ""
        for ordner, obj in ((f"faelle{zusatz}", f), (f"erwartet{zusatz}", e)):
            text = json.dumps(obj, ensure_ascii=False, indent=1) + "\n"
            (HIER / ordner / f"{name}.json").write_text(text, encoding="utf-8")
    # Ein leerer Ordner der ausstehenden Fälle steht nicht im Repo (git kennt keine leeren Ordner): wieder entfernen.
    for ordner in ("faelle-ausstehend", "erwartet-ausstehend"):
        if not any((HIER / ordner).iterdir()):
            (HIER / ordner).rmdir()
    print(f"{len(FAELLE)} Fälle geschrieben, davon {len(AUSSTEHEND)} ausstehend")


if __name__ == "__main__":
    main()
