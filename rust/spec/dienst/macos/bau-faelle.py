#!/usr/bin/env python3
"""Erzeugt faelle/ und erwartet/ des Dienst-Teils macOS (README.md).

Die Erwartungen stehen hier von Hand, unabhaengig von der Referenz in pruefen.py.
Aufruf: python3 -I rust/spec/dienst/macos/bau-faelle.py
"""
import copy
import json
import os
import plistlib
import shutil

HIER = os.path.dirname(os.path.abspath(__file__))
FAELLE = {}
GUT = {"gueltig": True}
H, N = 499, 498


def code(c):
    return {"gueltig": False, "code": c}


def fall(name, eingabe, erwartet):
    assert name.startswith("macos-") and name not in FAELLE and eingabe.get("beschreibung"), name
    FAELLE[name] = (eingabe, erwartet)


HALTER = {
    "Label": "werkbank.halter",
    "UserName": "_wbhalter",
    "GroupName": "_wbhalter",
    "InitGroups": False,
    "ProgramArguments": ["/Library/Werkbank/lib/werkbank-halter"],
    "RunAtLoad": True,
    "KeepAlive": True,
    "ThrottleInterval": 5,
    "ExitTimeOut": 10,
    "Umask": 63,
    "ProcessType": "Standard",
}
DIENST = {
    "Label": "werkbank.dienst.501",
    "UserName": "p1",
    "ProgramArguments": ["/Library/Werkbank/lib/wb-dienst", "/Library/Werkbank/etc/dienst-501.json"],
    "RunAtLoad": True,
    "KeepAlive": True,
    "ThrottleInterval": 5,
    "ExitTimeOut": 15,
    "Umask": 63,
    "ProcessType": "Interactive",
}
KONTEN = {"p1": 501}


def plist(beschreibung, inhalt, pfad=None, typ="datei", uid=0, gid=0, modus="0644", text=None):
    if pfad is None:
        pfad = "/Library/LaunchDaemons/" + str(inhalt.get("Label")) + ".plist"
    if text is None:
        text = plistlib.dumps(inhalt, fmt=plistlib.FMT_XML).decode("utf-8")
    return {"beschreibung": beschreibung, "form": "plist", "pfad": pfad, "typ": typ, "uid": uid, "gid": gid, "modus": modus,
            "inhalt": text, "konten": dict(KONTEN)}


def aend(basis, **werte):
    d = copy.deepcopy(basis)
    for k, v in werte.items():
        if v is None:
            d.pop(k, None)
        else:
            d[k] = v
    return d


fall("macos-plist-halter-gut", plist("Plist des Halters nach der Tabelle", HALTER), GUT)
fall("macos-plist-dienst-gut", plist("Plist des Dienstes von p1", DIENST), GUT)
fall("macos-plist-dienst-initgroups-wahr", plist("InitGroups true ausdruecklich", aend(DIENST, InitGroups=True)), GUT)
fall("macos-plist-binaer", plist("binaere Plist", HALTER, text="bplist00"), code("dienst.plist_form"))
fall("macos-plist-kein-woerterbuch", plist("Wurzel ist eine Liste", HALTER,
                                           text=plistlib.dumps(["werkbank.halter"]).decode()),
     code("dienst.plist_form"))
fall("macos-plist-throttle-text", plist("ThrottleInterval als Text", aend(HALTER, ThrottleInterval="5")),
     code("dienst.plist_form"))
fall("macos-plist-label-fremd", plist("Label ohne werkbank.", aend(HALTER, Label="de.werkbank.halter")),
     code("dienst.plist_ort"))
fall("macos-plist-label-uid-null", plist("Label mit fuehrender Null", aend(DIENST, Label="werkbank.dienst.0501")),
     code("dienst.plist_ort"))
fall("macos-plist-label-uid-system", plist("Label mit uid 499", aend(DIENST, Label="werkbank.dienst.499")),
     code("dienst.plist_ort"))
fall("macos-plist-dateiname-anders", plist("Dateiname weicht vom Label ab", HALTER,
                                           pfad="/Library/LaunchDaemons/werkbank.halter2.plist"), code("dienst.plist_ort"))
fall("macos-plist-launchagents", plist("Plist liegt in LaunchAgents", HALTER,
                                       pfad="/Library/LaunchAgents/werkbank.halter.plist"), code("dienst.plist_ort"))
fall("macos-plist-heim", plist("Plist im Heim der Person (Fassung 1)", HALTER,
                               pfad="/Users/p1/Library/LaunchAgents/werkbank.halter.plist"), code("dienst.plist_ort"))
fall("macos-plist-modus-0664", plist("Plist gruppenschreibbar", HALTER, modus="0664"), code("dienst.plist_rechte"))
fall("macos-plist-modus-0600", plist("Plist 0600", HALTER, modus="0600"), code("dienst.plist_rechte"))
fall("macos-plist-gruppe-admin", plist("Plist der Gruppe admin (wie Homebrew, gemessen)", HALTER, gid=80),
     code("dienst.plist_rechte"))
fall("macos-plist-eigentuemer-person", plist("Plist gehoert der Person", HALTER, uid=501, gid=20), code("dienst.plist_rechte"))
fall("macos-plist-verweis", plist("Plist ist ein Verweis", HALTER, typ="verweis"), code("dienst.plist_rechte"))
fall("macos-plist-umgebung", plist("EnvironmentVariables mit Schluessel", aend(HALTER, EnvironmentVariables={"TOKEN": "x"})),
     code("dienst.plist_schluessel"))
fall("macos-plist-umgebung-leer", plist("EnvironmentVariables leer", aend(DIENST, EnvironmentVariables={})),
     code("dienst.plist_schluessel"))
fall("macos-plist-abandon", plist("AbandonProcessGroup", aend(DIENST, AbandonProcessGroup=True)),
     code("dienst.plist_schluessel"))
fall("macos-plist-stderr", plist("StandardErrorPath wie im alten Stack", aend(HALTER, StandardErrorPath="/tmp/h.err")),
     code("dienst.plist_schluessel"))
fall("macos-plist-sockets", plist("Sockets von launchd", aend(HALTER, Sockets={"s": {"SockPathName": "/tmp/s"}})),
     code("dienst.plist_schluessel"))
fall("macos-plist-program", plist("Program statt ProgramArguments", aend(HALTER, Program="/Library/Werkbank/lib/werkbank-halter")),
     code("dienst.plist_schluessel"))
fall("macos-plist-halter-als-root", plist("Halter ohne UserName (root)", aend(HALTER, UserName=None)),
     code("dienst.plist_konto"))
fall("macos-plist-halter-als-person", plist("Halter als Person", aend(HALTER, UserName="p1")), code("dienst.plist_konto"))
fall("macos-plist-halter-initgroups", plist("Halter mit InitGroups true", aend(HALTER, InitGroups=True)),
     code("dienst.plist_konto"))
fall("macos-plist-halter-initgroups-fehlt", plist("Halter ohne InitGroups (Vorgabe true)", aend(HALTER, InitGroups=None)),
     code("dienst.plist_konto"))
fall("macos-plist-dienst-als-root", plist("Dienst als root", aend(DIENST, UserName="root")), code("dienst.plist_konto"))
fall("macos-plist-dienst-andere-person", plist("Label 501, UserName p2", aend(DIENST, UserName="p2")),
     code("dienst.plist_konto"))
fall("macos-plist-dienst-uid-nicht-in-konten", plist("Label 502, keine Person mit 502",
                                                     aend(DIENST, Label="werkbank.dienst.502",
                                                          ProgramArguments=["/Library/Werkbank/lib/wb-dienst",
                                                                            "/Library/Werkbank/etc/dienst-502.json"])),
     code("dienst.plist_konto"))
fall("macos-plist-dienst-gruppe", plist("Dienst mit GroupName", aend(DIENST, GroupName="staff")), code("dienst.plist_konto"))
fall("macos-plist-dienst-initgroups-falsch", plist("Dienst ohne Ergaenzungsgruppen", aend(DIENST, InitGroups=False)),
     code("dienst.plist_konto"))
fall("macos-plist-halter-argument", plist("Halter mit Argument", aend(HALTER, ProgramArguments=[
    "/Library/Werkbank/lib/werkbank-halter", "--frei"])), code("dienst.plist_programm"))
fall("macos-plist-halter-programm-heim", plist("Halter aus dem Heim", aend(HALTER, ProgramArguments=[
    "/Users/p1/werkbank-halter"])), code("dienst.plist_programm"))
fall("macos-plist-dienst-startdatei-fremd", plist("Startdatei einer anderen Person", aend(DIENST, ProgramArguments=[
    "/Library/Werkbank/lib/wb-dienst", "/Library/Werkbank/etc/dienst-502.json"])), code("dienst.plist_programm"))
fall("macos-plist-dienst-startdatei-heim", plist("Startdatei im Heim", aend(DIENST, ProgramArguments=[
    "/Library/Werkbank/lib/wb-dienst", "/Users/p1/dienst.json"])), code("dienst.plist_programm"))
fall("macos-plist-ohne-keepalive", plist("KeepAlive fehlt", aend(HALTER, KeepAlive=None)), code("dienst.plist_start"))
fall("macos-plist-keepalive-bedingung", plist("KeepAlive als Woerterbuch", aend(HALTER, KeepAlive={"SuccessfulExit": False})),
     code("dienst.plist_start"))
fall("macos-plist-ohne-runatload", plist("RunAtLoad fehlt", aend(DIENST, RunAtLoad=None)), code("dienst.plist_start"))
fall("macos-plist-throttle-10", plist("ThrottleInterval 10", aend(HALTER, ThrottleInterval=10)), code("dienst.plist_start"))
fall("macos-plist-umask-18", plist("Umask 18 wie im alten Stack", aend(HALTER, Umask=18)), code("dienst.plist_start"))
fall("macos-plist-exittimeout-dienst-5", plist("ExitTimeOut des Dienstes gleich der Frist des Waechters",
                                               aend(DIENST, ExitTimeOut=5)), code("dienst.plist_start"))
fall("macos-plist-processtype-fehlt", plist("ProcessType fehlt", aend(DIENST, ProcessType=None)), code("dienst.plist_start"))
fall("macos-plist-processtype-background", plist("Halter als Background", aend(HALTER, ProcessType="Background")),
     code("dienst.plist_start"))
fall("macos-plist-reihenfolge-rechte-vor-schluessel", plist("0664 und EnvironmentVariables: Rechte zaehlen zuerst",
                                                            aend(HALTER, EnvironmentVariables={"A": "b"}), modus="0664"),
     code("dienst.plist_rechte"))


# ---------------------------------------------------------------- ordner
def e(typ, uid, gid, modus):
    return {"typ": typ, "uid": uid, "gid": gid, "modus": modus}


def ordner(beschreibung, aenderung=None, konten=None):
    ein = {
        "/Library/Werkbank/etc": e("ordner", 0, 0, "0755"),
        "/Library/Werkbank/etc/halter.json": e("datei", 0, 0, "0644"),
        "/Library/Werkbank/etc/dienst-501.json": e("datei", 0, 0, "0644"),
        "/private/var/db/werkbank": e("ordner", 0, 0, "0755"),
        "/private/var/db/werkbank/halter": e("ordner", H, H, "0700"),
        "/private/var/db/werkbank/halter-socket": e("ordner", H, N, "0750"),
        "/private/var/db/werkbank/dienst": e("ordner", 0, 0, "0755"),
        "/private/var/db/werkbank/dienst/501": e("ordner", 501, 20, "0700"),
    }
    for p, w in (aenderung or {}).items():
        if w is None:
            ein.pop(p)
        else:
            ein[p] = w
    return {"beschreibung": beschreibung, "form": "ordner", "konten": konten or {"p1": {"uid": 501, "gid": 20}},
            "halter_uid": H, "nutzer_gid": N, "eintraege": ein}


D = "/private/var/db/werkbank"
fall("macos-ordner-gut", ordner("alle Ordner nach der Tabelle"), GUT)
fall("macos-ordner-gut-zusatz", ordner("zusaetzlicher Eintrag ausserhalb der Tabelle stoert nicht", {
    D + "/dienst/501/merkmal": e("ordner", 501, 20, "0700")}), GUT)
fall("macos-ordner-zwei-personen-fehlt", ordner("zweite Person ohne Ordner und Startdatei",
                                                konten={"p1": {"uid": 501, "gid": 20}, "p2": {"uid": 502, "gid": 20}}),
     code("dienst.ordner_fehlt"))
fall("macos-ordner-startdatei-fehlt", ordner("Startdatei fehlt", {"/Library/Werkbank/etc/dienst-501.json": None}),
     code("dienst.ordner_fehlt"))
fall("macos-ordner-socket-ordner-fehlt", ordner("Socket-Ordner des Halters fehlt", {D + "/halter-socket": None}),
     code("dienst.ordner_fehlt"))
fall("macos-ordner-startdatei-person", ordner("Startdatei gehoert der Person", {
    "/Library/Werkbank/etc/dienst-501.json": e("datei", 501, 20, "0644")}), code("dienst.ordner_rechte"))
fall("macos-ordner-startdatei-0666", ordner("Startdatei fuer alle schreibbar", {
    "/Library/Werkbank/etc/dienst-501.json": e("datei", 0, 0, "0666")}), code("dienst.ordner_rechte"))
fall("macos-ordner-halter-json-verweis", ordner("halter.json ist ein Verweis", {
    "/Library/Werkbank/etc/halter.json": e("verweis", 0, 0, "0644")}), code("dienst.ordner_rechte"))
fall("macos-ordner-dienst-root", ordner("Ordner des Dienstes gehoert root", {
    D + "/dienst/501": e("ordner", 0, 0, "0700")}), code("dienst.ordner_rechte"))
fall("macos-ordner-dienst-0755", ordner("Ordner des Dienstes mit 0755", {
    D + "/dienst/501": e("ordner", 501, 20, "0755")}), code("dienst.ordner_rechte"))
fall("macos-ordner-dienst-fremde-gruppe", ordner("Ordner des Dienstes der Gruppe admin", {
    D + "/dienst/501": e("ordner", 501, 80, "0700")}), code("dienst.ordner_rechte"))
fall("macos-ordner-socket-gruppe-halter", ordner("Socket-Ordner der Gruppe _wbhalter", {
    D + "/halter-socket": e("ordner", H, H, "0750")}), code("dienst.ordner_rechte"))
fall("macos-ordner-dienst-wurzel-person", ordner("Ordner dienst gehoert der Person", {
    D + "/dienst": e("ordner", 501, 20, "0755")}), code("dienst.ordner_rechte"))
fall("macos-ordner-reihenfolge-fehlt-vor-rechte", ordner("fehlt und falsche Rechte: fehlt zaehlt zuerst", {
    D + "/dienst": e("ordner", 501, 20, "0777"), "/Library/Werkbank/etc/halter.json": None}), code("dienst.ordner_fehlt"))


def main():
    for o in ("faelle", "erwartet"):
        p = os.path.join(HIER, o)
        if os.path.isdir(p):
            shutil.rmtree(p)
        os.makedirs(p)
    for name, (eingabe, erwartet) in sorted(FAELLE.items()):
        for o, wert in (("faelle", eingabe), ("erwartet", erwartet)):
            with open(os.path.join(HIER, o, name + ".json"), "w", encoding="utf-8") as f:
                json.dump(wert, f, ensure_ascii=False, indent=1, sort_keys=True)
                f.write("\n")
    print(f"{len(FAELLE)} Faelle geschrieben")


if __name__ == "__main__":
    main()
