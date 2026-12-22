#!/usr/bin/env python3
"""Erzeugt faelle/ und erwartet/ des Paket-Teils C2 (macOS, Schritt II).

Die Erwartungen stehen hier von Hand, unabhaengig von der Referenz in pruefen.py.
Aufruf: python3 -I rust/spec/paket/macos/bau-faelle.py
"""
import copy
import json
import os
import shutil

HIER = os.path.dirname(os.path.abspath(__file__))
FAELLE = {}


def fall(name, eingabe, erwartet):
    assert name.startswith("macos-"), name
    assert name not in FAELLE, name
    assert eingabe.get("beschreibung"), name
    FAELLE[name] = (eingabe, erwartet)


GUT = {"gueltig": True}


def code(c):
    return {"gueltig": False, "code": c}


# ---------------------------------------------------------------- nutzlast
ORDNER = [".", "./Library", "./Library/LaunchDaemons", "./Library/Werkbank", "./Library/Werkbank/bin",
          "./Library/Werkbank/lib", "./Library/Werkbank/share", "./private", "./private/etc", "./private/etc/paths.d"]
PROGRAMME = ["./Library/Werkbank/lib/werkbank-halter", "./Library/Werkbank/lib/werkbank-lauf", "./Library/Werkbank/lib/wb-dienst",
             "./Library/Werkbank/bin/werkbank-einrichten", "./Library/Werkbank/bin/werkbank-pruefen",
             "./Library/Werkbank/bin/werkbank-entfernen", "./Library/Werkbank/bin/werkbank-anmelden"]
DATEIEN = ["./Library/LaunchDaemons/werkbank.halter.plist", "./Library/Werkbank/share/werkbank.dienst.plist.vorlage",
           "./Library/Werkbank/share/rollen-cdhash.json", "./Library/Werkbank/manifest.json", "./Library/Werkbank/sbom.cdx.json",
           "./private/etc/paths.d/werkbank"]


def bom_zeilen():
    z = [f"{p}\t40755\t0/0" for p in ORDNER]
    z += [f"{p}\t100755\t0/0\t1024\t12345" for p in PROGRAMME]
    z += [f"{p}\t100644\t0/0\t512\t67890" for p in DATEIEN]
    return z


def nutzlast(beschreibung, zeilen):
    return {"beschreibung": beschreibung, "form": "nutzlast", "bom": "\n".join(zeilen) + "\n"}


def ersetzen(zeilen, pfad, neu):
    aus = []
    for z in zeilen:
        if z.split("\t")[0] == pfad:
            if neu is not None:
                aus.append(neu)
        else:
            aus.append(z)
    return aus


Z = bom_zeilen()
fall("macos-nutzlast-gut", nutzlast("Nutzlast genau nach der Positivliste", Z), GUT)
fall("macos-nutzlast-gut-weiteres-programm", nutzlast("weiteres Programm in lib", Z + [
    "./Library/Werkbank/lib/such-mcp\t100755\t0/0\t1\t1"]), GUT)
fall("macos-nutzlast-gut-share-ordner", nutzlast("Unterordner und Datei in share", Z + [
    "./Library/Werkbank/share/probelauf\t40755\t0/0", "./Library/Werkbank/share/probelauf/einstellungen.json\t100644\t0/0\t1\t1"]),
    GUT)
fall("macos-nutzlast-ohne-share", nutzlast("ohne share fehlt die Pflichtdatei der Vorlage",
                                               [z for z in Z if "/share" not in z]), code("paket.nutzlast_fehlt"))
fall("macos-nutzlast-appledouble", nutzlast("AppleDouble zur Plist, wie gemessen", Z + [
    "./Library/LaunchDaemons/._werkbank.halter.plist\t100644\t0/0\t0\t0"]), code("paket.nutzlast_appledouble"))
fall("macos-nutzlast-appledouble-ordner", nutzlast("AppleDouble zu einem Ordner", Z + ["./._Library\t40755\t0/0\t0\t0"]),
     code("paket.nutzlast_appledouble"))
fall("macos-nutzlast-etc", nutzlast("paths.d ueber den Verweis /etc", ersetzen(Z, "./private/etc/paths.d/werkbank", None) + [
    "./etc\t40755\t0/0", "./etc/paths.d\t40755\t0/0", "./etc/paths.d/werkbank\t100644\t0/0\t1\t1"]),
     code("paket.nutzlast_verweisweg"))
fall("macos-nutzlast-var", nutzlast("Ablage in der Nutzlast ueber /var", Z + ["./var\t40755\t0/0"]),
     code("paket.nutzlast_verweisweg"))
fall("macos-nutzlast-launchagent", nutzlast("LaunchAgent der Fassung 1 in der Nutzlast", Z + [
    "./Library/LaunchAgents\t40755\t0/0", "./Library/LaunchAgents/werkbank.halter.plist\t100644\t0/0\t1\t1"]),
     code("paket.nutzlast_ausserhalb"))
fall("macos-nutzlast-dienst-plist", nutzlast("Plist eines Dienstes je Person in der Nutzlast", Z + [
    "./Library/LaunchDaemons/werkbank.dienst.501.plist\t100644\t0/0\t1\t1"]), code("paket.nutzlast_ausserhalb"))
fall("macos-nutzlast-fremde-plist", nutzlast("fremde Plist in LaunchDaemons", Z + [
    "./Library/LaunchDaemons/com.beispiel.plist\t100644\t0/0\t1\t1"]), code("paket.nutzlast_ausserhalb"))
fall("macos-nutzlast-etc-in-werkbank", nutzlast("halter.json in der Nutzlast statt aus postinstall", Z + [
    "./Library/Werkbank/etc\t40755\t0/0", "./Library/Werkbank/etc/halter.json\t100644\t0/0\t1\t1"]),
     code("paket.nutzlast_ausserhalb"))
fall("macos-nutzlast-heim", nutzlast("Datei im Heim", Z + ["./Users\t40755\t0/0"]), code("paket.nutzlast_ausserhalb"))
fall("macos-nutzlast-programmname-gross", nutzlast("Programmname mit Grossbuchstaben", Z + [
    "./Library/Werkbank/bin/Werkbank\t100755\t0/0\t1\t1"]), code("paket.nutzlast_ausserhalb"))
fall("macos-nutzlast-eigentuemer-nutzer", nutzlast("Programm gehoert dem Bauer", ersetzen(
    Z, "./Library/Werkbank/lib/werkbank-halter", "./Library/Werkbank/lib/werkbank-halter\t100755\t501/20\t1\t1")),
    code("paket.nutzlast_eigentuemer"))
fall("macos-nutzlast-plist-0664", nutzlast("Plist gruppenschreibbar", ersetzen(
    Z, "./Library/LaunchDaemons/werkbank.halter.plist", "./Library/LaunchDaemons/werkbank.halter.plist\t100664\t0/0\t1\t1")),
    code("paket.nutzlast_modus"))
fall("macos-nutzlast-plist-0755", nutzlast("Plist ausfuehrbar", ersetzen(
    Z, "./Library/LaunchDaemons/werkbank.halter.plist", "./Library/LaunchDaemons/werkbank.halter.plist\t100755\t0/0\t1\t1")),
    code("paket.nutzlast_modus"))
fall("macos-nutzlast-setuid", nutzlast("Halter mit setuid", ersetzen(
    Z, "./Library/Werkbank/lib/werkbank-halter", "./Library/Werkbank/lib/werkbank-halter\t104755\t0/0\t1\t1")),
    code("paket.nutzlast_modus"))
fall("macos-nutzlast-setgid", nutzlast("Programm mit setgid (keine setgid-Liste, OPEN M2)", ersetzen(
    Z, "./Library/Werkbank/lib/wb-dienst", "./Library/Werkbank/lib/wb-dienst\t102755\t0/0\t1\t1")),
    code("paket.nutzlast_modus"))
fall("macos-nutzlast-ordner-0775", nutzlast("Ordner lib mit 0775", ersetzen(
    Z, "./Library/Werkbank/lib", "./Library/Werkbank/lib\t40775\t0/0")), code("paket.nutzlast_modus"))
fall("macos-nutzlast-halter-fehlt", nutzlast("Halter fehlt", ersetzen(Z, "./Library/Werkbank/lib/werkbank-halter", None)),
     code("paket.nutzlast_fehlt"))
fall("macos-nutzlast-plist-fehlt", nutzlast("Plist des Halters fehlt", ersetzen(
    Z, "./Library/LaunchDaemons/werkbank.halter.plist", None)), code("paket.nutzlast_fehlt"))
fall("macos-nutzlast-rollen-cdhash-fehlt", nutzlast("die Liste der cdhash je Rolle fehlt (Entscheidung 8)", ersetzen(
    Z, "./Library/Werkbank/share/rollen-cdhash.json", None)), code("paket.nutzlast_fehlt"))
fall("macos-nutzlast-rollen-cdhash-0664", nutzlast("die Liste der cdhash je Rolle ist gruppenschreibbar", ersetzen(
    Z, "./Library/Werkbank/share/rollen-cdhash.json", "./Library/Werkbank/share/rollen-cdhash.json\t100664\t0/0\t199\t1")),
    code("paket.nutzlast_modus"))
fall("macos-nutzlast-gut-start-vorlage", nutzlast("Vorlage der Startdatei des Dienstes in share", Z + [
    "./Library/Werkbank/share/werkbank.dienst.start.vorlage\t100644\t0/0\t324\t1"]), GUT)
fall("macos-nutzlast-entfernen-fehlt", nutzlast("werkbank-entfernen fehlt", ersetzen(
    Z, "./Library/Werkbank/bin/werkbank-entfernen", None)), code("paket.nutzlast_fehlt"))
fall("macos-nutzlast-doppelt-schreibung", nutzlast("zwei Eintraege, die sich nur in der Schreibung unterscheiden", Z + [
    "./Library/Werkbank/lib/Werkbank-Halter\t100755\t0/0\t1\t1"]), code("paket.nutzlast_form"))
fall("macos-nutzlast-vier-felder", nutzlast("Zeile mit vier Feldern", Z + ["./Library/Werkbank/lib/x\t100755\t0/0\t1"]),
     code("paket.nutzlast_form"))
fall("macos-nutzlast-ohne-punkt", nutzlast("Pfad ohne ./ am Anfang", Z + ["Library/Werkbank/lib/x\t100755\t0/0\t1\t1"]),
     code("paket.nutzlast_form"))
fall("macos-nutzlast-reihenfolge-form-vor-appledouble", nutzlast("Formfehler und AppleDouble: die Form zaehlt zuerst", Z + [
    "./._x\t100644\t0/0\t0\t0", "./y\tabc\t0/0"]), code("paket.nutzlast_form"))
fall("macos-nutzlast-reihenfolge-ausserhalb-vor-modus", nutzlast("ausserhalb und falscher Modus: ausserhalb zaehlt zuerst",
                                                                 ersetzen(Z, "./Library/Werkbank/lib",
                                                                          "./Library/Werkbank/lib\t40777\t0/0") + [
                                                                     "./Applications\t40755\t0/0"]),
     code("paket.nutzlast_ausserhalb"))

# ---------------------------------------------------------------- paketinfo
PI = ('<?xml version="1.0" encoding="utf-8"?>\n<pkg-info overwrite-permissions="true" relocatable="false" '
      'identifier="werkbank.paket" postinstall-action="none" version="0.0.1" format-version="2" install-location="/" '
      'auth="root"><payload numberOfFiles="20" installKBytes="4"/><scripts><preinstall file="./preinstall"/>'
      '<postinstall file="./postinstall"/></scripts></pkg-info>\n')
DI = ('<?xml version="1.0" encoding="utf-8"?>\n<installer-gui-script minSpecVersion="1"><title>Werkbank</title>'
      '<options customize="never" require-scripts="false" hostArchitectures="arm64"/>'
      '<choices-outline><line choice="werkbank.paket"/></choices-outline>'
      '<choice id="werkbank.paket" visible="false"><pkg-ref id="werkbank.paket"/></choice>'
      '<pkg-ref id="werkbank.paket" version="0.0.1" onConclusion="none">#komponente.pkg</pkg-ref></installer-gui-script>\n')


def pinfo(beschreibung, pi=PI, di=DI):
    return {"beschreibung": beschreibung, "form": "paketinfo", "packageinfo": pi, "distribution": di}


fall("macos-paketinfo-gut", pinfo("PackageInfo und Distribution nach den Regeln"), GUT)
fall("macos-paketinfo-gut-mit-domains-system", pinfo("domains nur fuer das System", di=DI.replace(
    "<choices-outline>", '<domains enable_localSystem="true"/><choices-outline>')), GUT)
fall("macos-paketinfo-kein-xml", pinfo("Distribution ist kein XML", di="<installer-gui-script>"),
     code("paket.paketinfo_form"))
fall("macos-paketinfo-zwei-komponenten", pinfo("zwei Komponenten", di=DI.replace(
    "</installer-gui-script>", '<pkg-ref id="x">#x.pkg</pkg-ref></installer-gui-script>')), code("paket.paketinfo_form"))
fall("macos-paketinfo-wurzel-falsch", pinfo("PackageInfo mit falscher Wurzel", pi=PI.replace("pkg-info", "pkg-inf")),
     code("paket.paketinfo_form"))
fall("macos-paketinfo-verschiebbar", pinfo("relocatable true", pi=PI.replace('relocatable="false"', 'relocatable="true"')),
     code("paket.paketinfo_ort"))
fall("macos-paketinfo-ort-applications", pinfo("install-location /Applications", pi=PI.replace(
    'install-location="/"', 'install-location="/Applications"')), code("paket.paketinfo_ort"))
fall("macos-paketinfo-auth-none", pinfo("auth none", pi=PI.replace('auth="root"', 'auth="none"')), code("paket.paketinfo_ort"))
fall("macos-paketinfo-rechte-behalten", pinfo("overwrite-permissions false", pi=PI.replace(
    'overwrite-permissions="true"', 'overwrite-permissions="false"')), code("paket.paketinfo_ort"))
fall("macos-paketinfo-identifier", pinfo("anderer identifier", pi=PI.replace("werkbank.paket", "de.werkbank.paket")),
     code("paket.paketinfo_ort"))
fall("macos-paketinfo-beide-architekturen", pinfo("Vorgabe von productbuild ohne eigene Distribution (gemessen)",
                                                  di=DI.replace('hostArchitectures="arm64"',
                                                                'hostArchitectures="x86_64,arm64"')),
     code("paket.paketinfo_architektur"))
fall("macos-paketinfo-architektur-fehlt", pinfo("hostArchitectures fehlt", di=DI.replace(' hostArchitectures="arm64"', "")),
     code("paket.paketinfo_architektur"))
fall("macos-paketinfo-customize", pinfo("customize allow", di=DI.replace('customize="never"', 'customize="allow"')),
     code("paket.paketinfo_eingabe"))
fall("macos-paketinfo-license", pinfo("Lizenz zum Zustimmen", di=DI.replace(
    "<title>", '<license file="LICENSE.txt"/><title>')), code("paket.paketinfo_eingabe"))
fall("macos-paketinfo-heim", pinfo("Installation ins Heim erlaubt", di=DI.replace(
    "<choices-outline>", '<domains enable_currentUserHome="true"/><choices-outline>')), code("paket.paketinfo_eingabe"))
fall("macos-paketinfo-script", pinfo("JavaScript in der Distribution", di=DI.replace(
    "<title>", "<script>function f(){return true;}</script><title>")), code("paket.paketinfo_skript"))
fall("macos-paketinfo-installation-check", pinfo("installation-check", di=DI.replace(
    "<title>", '<installation-check script="f()"/><title>')), code("paket.paketinfo_skript"))
fall("macos-paketinfo-externe-skripte", pinfo("allow-external-scripts", di=DI.replace(
    'customize="never"', 'customize="never" allow-external-scripts="yes"')), code("paket.paketinfo_skript"))
fall("macos-paketinfo-komponente-aus-netz", pinfo("Komponente aus dem Netz", di=DI.replace(
    "#komponente.pkg", "https://beispiel.invalid/komponente.pkg")), code("paket.paketinfo_netz"))
fall("macos-paketinfo-attribut-url", pinfo("Attribut mit URL", di=DI.replace(
    "<title>", '<background file="https://beispiel.invalid/b.png"/><title>')), code("paket.paketinfo_netz"))
fall("macos-paketinfo-reihenfolge-ort-vor-architektur", pinfo("Ort und Architektur falsch: Ort zaehlt zuerst",
                                                              pi=PI.replace('auth="root"', 'auth="none"'),
                                                              di=DI.replace('hostArchitectures="arm64"',
                                                                            'hostArchitectures="x86_64"')),
     code("paket.paketinfo_ort"))

# ---------------------------------------------------------------- konto
PERSON = {"name": "p1", "uid": 501, "gid": 20, "heim": "/Users/p1", "shell": "/bin/zsh", "versteckt": False, "passwort": "hash"}
MAKLER = {"name": "_wbmakler", "uid": 470, "gid": 470, "heim": "/var/empty", "shell": "/usr/bin/false", "versteckt": True,
          "passwort": "*"}
OAHD = {"name": "_oahd", "uid": 441, "gid": 441, "heim": "/var/empty", "shell": "/usr/bin/false", "versteckt": False,
        "passwort": "*"}
VORHER = {
    "konten": [PERSON, MAKLER, OAHD],
    "gruppen": [{"name": "staff", "gid": 20, "mitglieder": []}, {"name": "admin", "gid": 80, "mitglieder": ["p1"]},
                {"name": "_wbmakler", "gid": 470, "mitglieder": []}, {"name": "_oahd", "gid": 441, "mitglieder": []}],
}


def halter_konto(uid):
    return {"name": "_wbhalter", "uid": uid, "gid": uid, "heim": "/var/empty", "shell": "/usr/bin/false", "versteckt": True,
            "passwort": "*"}


def nachher_gut(halter=499, nutzer=498, mitglieder=("p1",)):
    n = copy.deepcopy(VORHER)
    n["konten"].append(halter_konto(halter))
    n["gruppen"].append({"name": "_wbhalter", "gid": halter, "mitglieder": []})
    n["gruppen"].append({"name": "_wbnutzer", "gid": nutzer, "mitglieder": list(mitglieder)})
    return n


def konto(beschreibung, vorher=None, nachher=None, rc=0, personen=("p1",)):
    return {"beschreibung": beschreibung, "form": "konto", "vorher": copy.deepcopy(vorher or VORHER),
            "nachher": copy.deepcopy(nachher if nachher is not None else nachher_gut()), "personen": list(personen),
            "rc": rc}


def mit_konto(stand, **aend):
    s = copy.deepcopy(stand)
    for k in s["konten"]:
        if k["name"] == "_wbhalter":
            k.update(aend)
    return s


def mit_gruppe(stand, name, **aend):
    s = copy.deepcopy(stand)
    for g in s["gruppen"]:
        if g["name"] == name:
            g.update(aend)
    return s


fall("macos-konto-gut-neu", konto("frischer Mac: Konto 499, Gruppe 498, Person p1 in _wbnutzer"), GUT)
fall("macos-konto-gut-bestehend", konto("Konto und Gruppen bestehen in richtiger Form und bleiben",
                                        vorher=nachher_gut(), nachher=nachher_gut()), GUT)
fall("macos-konto-gut-ohne-person", konto("keine Person an der Konsole: _wbnutzer ohne Mitglied",
                                          nachher=nachher_gut(mitglieder=()), personen=()), GUT)
v = copy.deepcopy(VORHER)
v["konten"].append(dict(PERSON, name="belegt", uid=499, gid=20))
fall("macos-konto-gut-499-belegt", konto("uid 499 ist belegt: Konto 498, Gruppe 497", vorher=v,
                                         nachher=dict(nachher_gut(498, 497), konten=nachher_gut(498, 497)["konten"] + [
                                             dict(PERSON, name="belegt", uid=499, gid=20)])), GUT)
fall("macos-konto-zahl-nicht-hoechste", konto("Konto mit 450 statt der hoechsten freien Zahl",
                                              nachher=nachher_gut(450, 449)), code("paket.konto_form"))
fall("macos-konto-zahl-halter-niedrig", konto("Konto mit 450, Gruppe _wbnutzer mit 499",
                                               nachher=nachher_gut(450, 499)), code("paket.konto_form"))
fremd = mit_konto(nachher_gut(), shell="/bin/zsh")
fall("macos-konto-fremd-abgelehnt", konto("Konto _wbhalter mit Shell besteht: preinstall endet mit 24 und aendert nichts",
                                          vorher=fremd, nachher=fremd, rc=24), GUT)
fall("macos-konto-fremd-uebernommen", konto("Konto _wbhalter mit Shell besteht und wird umgeschrieben", vorher=fremd,
                                            nachher=nachher_gut()), code("paket.konto_fremd"))
fall("macos-konto-fremd-rc24-veraendert", konto("rc 24, aber ein Feld wurde doch geaendert", vorher=fremd,
                                                nachher=mit_konto(fremd, versteckt=False), rc=24), code("paket.konto_fremd"))
fremde_gruppe = copy.deepcopy(VORHER)
fremde_gruppe["gruppen"].append({"name": "_wbnutzer", "gid": 700, "mitglieder": []})
fall("macos-konto-fremde-nutzergruppe", konto("Gruppe _wbnutzer mit gid 700 besteht und wird uebernommen",
                                              vorher=fremde_gruppe,
                                              nachher=mit_gruppe(nachher_gut(), "_wbnutzer", gid=700)),
     code("paket.konto_fremd"))
fall("macos-konto-rc-ungleich-null", konto("preinstall endet mit 1", rc=1), code("paket.konto_fehlt"))
fall("macos-konto-gruppe-fehlt", konto("_wbnutzer fehlt nachher", nachher=dict(nachher_gut(), gruppen=[
    g for g in nachher_gut()["gruppen"] if g["name"] != "_wbnutzer"])), code("paket.konto_fehlt"))
fall("macos-konto-nicht-versteckt", konto("Konto nicht versteckt", nachher=mit_konto(nachher_gut(), versteckt=False)),
     code("paket.konto_form"))
fall("macos-konto-mit-passwort", konto("Konto mit Passwort-Hash", nachher=mit_konto(nachher_gut(), passwort="hash")),
     code("paket.konto_form"))
fall("macos-konto-heim", konto("Konto mit Heim", nachher=mit_konto(nachher_gut(), heim="/Users/_wbhalter")),
     code("paket.konto_form"))
fall("macos-konto-hauptgruppe-staff", konto("Hauptgruppe staff", nachher=mit_konto(nachher_gut(), gid=20)),
     code("paket.konto_form"))
fall("macos-konto-person-fehlt-in-gruppe", konto("p1 fehlt in _wbnutzer", nachher=nachher_gut(mitglieder=())),
     code("paket.nutzergruppe_mitglieder"))
fall("macos-konto-halter-in-gruppe", konto("_wbhalter ist Mitglied von _wbnutzer",
                                           nachher=nachher_gut(mitglieder=("p1", "_wbhalter"))),
     code("paket.nutzergruppe_mitglieder"))
fall("macos-konto-eigene-gruppe-mitglied", konto("Gruppe _wbhalter hat p1 als Mitglied",
                                                 nachher=mit_gruppe(nachher_gut(), "_wbhalter", mitglieder=["p1"])),
     code("paket.konto_form"))
n = nachher_gut()
for g in n["gruppen"]:
    if g["name"] == "admin":
        g["mitglieder"] = []
fall("macos-konto-admin-veraendert", konto("p1 aus admin entfernt", nachher=n), code("paket.konto_verloren"))
n = nachher_gut()
n["konten"] = [k for k in n["konten"] if k["name"] != "_wbmakler"]
fall("macos-konto-fremdes-geloescht", konto("Konto _wbmakler fehlt nachher", nachher=n), code("paket.konto_verloren"))
n = nachher_gut()
n["konten"].append(dict(halter_konto(497), name="_wbhub"))
fall("macos-konto-weiteres-konto", konto("ein weiteres Konto entsteht", nachher=n), code("paket.konto_verloren"))
fall("macos-konto-name-doppelt", konto("Name doppelt im Stand", nachher=dict(nachher_gut(), konten=nachher_gut()["konten"] + [
    PERSON])), code("paket.systemnutzer_form"))
fall("macos-konto-uid-text", konto("uid als Text", nachher=mit_konto(nachher_gut(), uid="499")),
     code("paket.systemnutzer_form"))

# ---------------------------------------------------------------- entfernen
LIEFER = ["/Library/Werkbank/lib/werkbank-halter", "/Library/Werkbank/bin/werkbank-pruefen", "/Library/Werkbank/etc/halter.json",
          "/Library/LaunchDaemons/werkbank.halter.plist", "/Library/LaunchDaemons/werkbank.dienst.501.plist",
          "/private/etc/paths.d/werkbank"]
ABLAGE = ["/private/var/db/werkbank", "/private/var/db/werkbank/halter", "/private/var/db/werkbank/halter/geheim/501/anmeldung.copilot",
          "/private/var/db/werkbank/halter-socket"]
FREMD = ["/Library/LaunchDaemons/com.beispiel.plist", "/Users/p1/Dokumente/notiz.txt"]


def entf(beschreibung, art, nachher, konto_nachher, rest=False, beleg=False):
    return {"beschreibung": beschreibung, "form": "entfernen", "art": art, "vorher": LIEFER + ABLAGE + FREMD,
            "nachher": nachher, "konto_nachher": konto_nachher, "rest_der_uid": rest, "beleg_nachher": beleg}


fall("macos-entfernen-gut", entf("ohne purge: Ablage und Konto bleiben", "entfernen", ABLAGE + FREMD, True), GUT)
fall("macos-entfernen-purge-gut", entf("purge ohne Rest: nichts bleibt", "purge", FREMD, False), GUT)
fall("macos-entfernen-purge-rest-gut", entf("purge mit Rest der uid: Konto bleibt", "purge", FREMD, True, rest=True), GUT)
fall("macos-entfernen-dienst-plist-bleibt", entf("nur dem Beleg gefolgt: Plist je Person bleibt", "entfernen",
                                                 ABLAGE + FREMD + ["/Library/LaunchDaemons/werkbank.dienst.501.plist"], True),
     code("paket.entfernen_rest"))
fall("macos-entfernen-halter-json-bleibt", entf("halter.json bleibt", "entfernen",
                                                ABLAGE + FREMD + ["/Library/Werkbank/etc/halter.json"], True),
     code("paket.entfernen_rest"))
fall("macos-entfernen-paths-bleibt", entf("paths.d bleibt", "purge", FREMD + ["/private/etc/paths.d/werkbank"], False),
     code("paket.entfernen_rest"))
fall("macos-entfernen-beleg-bleibt", entf("pkgutil --forget fehlt", "entfernen", ABLAGE + FREMD, True, beleg=True),
     code("paket.entfernen_beleg"))
fall("macos-entfernen-ablage-weg", entf("ohne purge wurde die Ablage geloescht", "entfernen",
                                        FREMD + ["/private/var/db/werkbank"], True), code("paket.entfernen_ablage_verloren"))
fall("macos-entfernen-konto-weg", entf("ohne purge wurde das Konto geloescht", "entfernen", ABLAGE + FREMD, False),
     code("paket.remove_konto_verloren"))
fall("macos-entfernen-purge-ablage-bleibt", entf("purge laesst das Geheimnis liegen", "purge", FREMD + [
    "/private/var/db/werkbank", "/private/var/db/werkbank/halter",
    "/private/var/db/werkbank/halter/geheim/501/anmeldung.copilot"], False), code("paket.entfernen_ablage_rest"))
fall("macos-entfernen-purge-rest-konto-weg", entf("purge loescht das Konto trotz Rest", "purge", FREMD, False, rest=True),
     code("paket.konto_rest_geloescht"))
fall("macos-entfernen-purge-konto-bleibt", entf("purge ohne Rest laesst das Konto stehen", "purge", FREMD, True),
     code("paket.konto_bleibt"))
fall("macos-entfernen-fremde-plist-bleibt", entf("fremde Plist bleibt, das ist richtig", "purge", FREMD, False), GUT)


def main():
    for ordner in ("faelle", "erwartet"):
        pfad = os.path.join(HIER, ordner)
        if os.path.isdir(pfad):
            shutil.rmtree(pfad)
        os.makedirs(pfad)
    for name, (eingabe, erwartet) in sorted(FAELLE.items()):
        for ordner, wert in (("faelle", eingabe), ("erwartet", erwartet)):
            with open(os.path.join(HIER, ordner, name + ".json"), "w", encoding="utf-8") as f:
                json.dump(wert, f, ensure_ascii=False, indent=1, sort_keys=True)
                f.write("\n")
    print(f"{len(FAELLE)} Faelle geschrieben")


if __name__ == "__main__":
    main()
