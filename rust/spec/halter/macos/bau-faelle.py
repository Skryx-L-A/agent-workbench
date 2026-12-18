#!/usr/bin/env python3
"""Erzeugt faelle/ und erwartet/ des Halter-Teils macOS Schritt II (README.md, Abschnitt 8).

Die Erwartungen stehen hier von Hand, unabhaengig von der Referenz in pruefen.py.
Aufruf: python3 -I rust/spec/halter/macos/bau-faelle.py
"""
import copy
import json
import os
import shutil

HIER = os.path.dirname(os.path.abspath(__file__))
H = 470          # uid und gid von _wbhalter in den Faellen
N = 471          # gid von _wbnutzer
P1 = 501
P2 = 502
B = "/private/var/db/werkbank"

FAELLE = {}


def fall(name, eingabe, erwartet):
    assert name.startswith("macos-"), name
    assert name not in FAELLE, name
    FAELLE[name] = (eingabe, erwartet)


def gut():
    return {"gueltig": True}


def schlecht(code, **mehr):
    e = {"gueltig": False, "code": code}
    e.update(mehr)
    return e


# ---------------------------------------------------------------- start (Schritt 0a)
KONTO = {
    "RecordName": ["_wbhalter"],
    "UniqueID": [str(H)],
    "PrimaryGroupID": [str(H)],
    "NFSHomeDirectory": ["/var/empty"],
    "UserShell": ["/usr/bin/false"],
    "IsHidden": ["1"],
    "Password": ["*"],
}


def start(**aend):
    e = {
        "beschreibung": "",
        "form": "start",
        "prozess": {"euid": H, "ruid": H, "egid": H, "gruppen": []},
        "konto": copy.deepcopy(KONTO),
        "gruppen": {
            "_wbhalter": {"gid": H, "mitglieder": []},
            "_wbnutzer": {"gid": N, "mitglieder": ["p1"]},
            "admin": {"gid": 80, "mitglieder": ["root", "verwalter"]},
            "wheel": {"gid": 0, "mitglieder": ["root"]},
        },
        "andere_uids": [0, 1, 70, 441, P1, P2],
        "konten": [P1],
    }
    for k, v in aend.items():
        e[k] = v
    return e


def start_konto(**attr):
    s = start()
    for k, v in attr.items():
        if v is None:
            del s["konto"][k]
        else:
            s["konto"][k] = v
    return s


fall("macos-start-gut", start(beschreibung="Konto und Prozess in der Form aus Abschnitt 2"), gut())
fall("macos-start-konto-fehlt", start(beschreibung="Kein Eintrag _wbhalter im Verzeichnis", konto=None),
     schlecht("halter.konto"))
fall("macos-start-als-root", start(beschreibung="Prozess laeuft als root",
                                   prozess={"euid": 0, "ruid": 0, "egid": 0, "gruppen": []}),
     schlecht("halter.konto"))
fall("macos-start-als-person", start(beschreibung="Prozess laeuft als Person P1 (LaunchAgent der Fassung 1)",
                                     prozess={"euid": P1, "ruid": P1, "egid": 20, "gruppen": [20, N]}),
     schlecht("halter.konto"))
fall("macos-start-ruid-anders", start(beschreibung="effektive uid stimmt, reale uid ist root",
                                      prozess={"euid": H, "ruid": 0, "egid": H, "gruppen": []}),
     schlecht("halter.konto"))
fall("macos-start-egid-anders", start(beschreibung="gid des Prozesses ist staff",
                                      prozess={"euid": H, "ruid": H, "egid": 20, "gruppen": []}),
     schlecht("halter.konto"))
fall("macos-start-gruppe-admin", start(beschreibung="Ergaenzungsgruppe admin",
                                       prozess={"euid": H, "ruid": H, "egid": H, "gruppen": [80]}),
     schlecht("halter.konto"))
fall("macos-start-gruppe-nutzer", start(beschreibung="Ergaenzungsgruppe _wbnutzer",
                                        prozess={"euid": H, "ruid": H, "egid": H, "gruppen": [N]}),
     schlecht("halter.konto"))
fall("macos-start-gruppe-eigene", start(beschreibung="Ergaenzungsgruppe ist nur die eigene Hauptgruppe",
                                        prozess={"euid": H, "ruid": H, "egid": H, "gruppen": [H]}),
     gut())
fall("macos-start-uid-zu-klein", start_konto(UniqueID=["399"], PrimaryGroupID=["399"]) | {
    "beschreibung": "uid 399 liegt unter dem Bereich",
    "prozess": {"euid": 399, "ruid": 399, "egid": 399, "gruppen": []},
    "gruppen": {"_wbhalter": {"gid": 399, "mitglieder": []}, "_wbnutzer": {"gid": N, "mitglieder": ["p1"]}}},
    schlecht("halter.konto"))
fall("macos-start-uid-500", start_konto(UniqueID=["500"], PrimaryGroupID=["500"]) | {
    "beschreibung": "uid 500 liegt ueber dem Bereich",
    "prozess": {"euid": 500, "ruid": 500, "egid": 500, "gruppen": []},
    "gruppen": {"_wbhalter": {"gid": 500, "mitglieder": []}, "_wbnutzer": {"gid": N, "mitglieder": ["p1"]}}},
    schlecht("halter.konto"))
fall("macos-start-uid-doppelt", start(beschreibung="ein anderes Konto traegt dieselbe uid",
                                      andere_uids=[0, 70, H, P1]),
     schlecht("halter.konto"))
fall("macos-start-uid-in-konten", start(beschreibung="uid des Halters steht in konten", konten=[P1, H]),
     schlecht("halter.konto"))
fall("macos-start-shell", start_konto(UserShell=["/bin/zsh"]) | {"beschreibung": "Konto mit Shell"},
     schlecht("halter.konto"))
fall("macos-start-heim", start_konto(NFSHomeDirectory=["/Users/_wbhalter"]) | {"beschreibung": "Konto mit Heim"},
     schlecht("halter.konto"))
fall("macos-start-nicht-versteckt", start_konto(IsHidden=None) | {"beschreibung": "IsHidden fehlt"},
     schlecht("halter.konto"))
fall("macos-start-versteckt-null", start_konto(IsHidden=["0"]) | {"beschreibung": "IsHidden 0"},
     schlecht("halter.konto"))
fall("macos-start-passwort", start_konto(ShadowHashData=["<daten>"]) | {"beschreibung": "Konto hat einen Passwort-Hash"},
     schlecht("halter.konto"))
fall("macos-start-authority", start_konto(AuthenticationAuthority=[";ShadowHash;HASHLIST:<SALTED-SHA512-PBKDF2>"]) | {
    "beschreibung": "Konto hat AuthenticationAuthority"}, schlecht("halter.konto"))
fall("macos-start-zweiter-name", start_konto(RecordName=["_wbhalter", "wbhalter"]) | {
    "beschreibung": "zweiter Name am Konto"}, schlecht("halter.konto"))
fall("macos-start-hauptgruppe-staff", start_konto(PrimaryGroupID=["20"]) | {
    "beschreibung": "Hauptgruppe ist staff, nicht die eigene"}, schlecht("halter.konto"))
s = start(beschreibung="_wbhalter ist Mitglied von admin")
s["gruppen"]["admin"]["mitglieder"].append("_wbhalter")
fall("macos-start-mitglied-admin", s, schlecht("halter.konto"))
s = start(beschreibung="eigene Gruppe _wbhalter hat ein Mitglied")
s["gruppen"]["_wbhalter"]["mitglieder"] = ["p1"]
fall("macos-start-eigene-gruppe-mitglied", s, schlecht("halter.konto"))
s = start(beschreibung="Gruppe _wbhalter hat eine andere Zahl als die uid")
s["gruppen"]["_wbhalter"]["gid"] = 472
fall("macos-start-gruppe-andere-zahl", s, schlecht("halter.konto"))


# ---------------------------------------------------------------- ablage (Schritt 3)
def eintrag(typ, uid, modus, gid=None):
    return {"typ": typ, "uid": uid, "gid": H if gid is None and uid == H else (0 if gid is None else gid),
            "modus": modus}


def ablage(**aend):
    e = {
        "beschreibung": "",
        "form": "ablage",
        "halter_uid": H,
        "halter_gid": H,
        "konten": [P1, P2],
        "eintraege": {
            "/private/var/db": eintrag("ordner", 0, "0755"),
            B: eintrag("ordner", 0, "0755"),
            B + "/halter": eintrag("ordner", H, "0700"),
            B + "/halter/geheim": eintrag("ordner", H, "0700"),
            B + "/halter/geheim/501": eintrag("ordner", H, "0700"),
            B + "/halter/geheim/501/anmeldung.copilot": eintrag("datei", H, "0600"),
            B + "/halter/protokoll": eintrag("ordner", H, "0700"),
        },
    }
    for k, v in aend.items():
        e[k] = v
    return e


def ablage_mit(beschreibung, aend):
    a = ablage(beschreibung=beschreibung)
    for pfad, wert in aend.items():
        if wert is None:
            del a["eintraege"][pfad]
        else:
            a["eintraege"][pfad] = wert
    return a


G = B + "/halter/geheim"
fall("macos-ablage-gut", ablage(beschreibung="Ablage mit einer Person und einem Geheimnis"), gut())
fall("macos-ablage-geheim-fehlt", ablage_mit("geheim fehlt; der Halter legt es an", {
    G: None, G + "/501": None, G + "/501/anmeldung.copilot": None}), gut())
fall("macos-ablage-person-fehlt", ablage_mit("Ordner der Person fehlt; der Halter legt ihn an", {
    G + "/501": None, G + "/501/anmeldung.copilot": None}), gut())
fall("macos-ablage-protokoll-fehlt", ablage_mit("protokoll fehlt; der Halter legt es an", {
    B + "/halter/protokoll": None}), gut())
fall("macos-ablage-halter-fehlt", ablage_mit("Ordner halter fehlt", {
    B + "/halter": None, G: None, G + "/501": None, G + "/501/anmeldung.copilot": None, B + "/halter/protokoll": None}),
    schlecht("halter.ablage_rechte"))
fall("macos-ablage-werkbank-fehlt", ablage_mit("Ordner werkbank fehlt", {
    B: None, B + "/halter": None, G: None, G + "/501": None, G + "/501/anmeldung.copilot": None,
    B + "/halter/protokoll": None}), schlecht("halter.ablage_rechte"))
fall("macos-ablage-werkbank-person", ablage_mit("werkbank gehoert der Person", {
    B: eintrag("ordner", P1, "0755", 20)}), schlecht("halter.ablage_rechte"))
fall("macos-ablage-werkbank-gruppe-schreibbar", ablage_mit("werkbank mit 0775", {
    B: eintrag("ordner", 0, "0775")}), schlecht("halter.ablage_rechte"))
fall("macos-ablage-db-schreibbar", ablage_mit("/private/var/db fuer andere schreibbar", {
    "/private/var/db": eintrag("ordner", 0, "0757")}), schlecht("halter.ablage_rechte"))
fall("macos-ablage-werkbank-verweis", ablage_mit("werkbank ist ein Verweis", {
    B: eintrag("verweis", 0, "0755")}), schlecht("halter.ablage_rechte"))
fall("macos-ablage-halter-0755", ablage_mit("halter mit 0755", {
    B + "/halter": eintrag("ordner", H, "0755")}), schlecht("halter.ablage_rechte"))
fall("macos-ablage-halter-0750", ablage_mit("halter mit 0750", {
    B + "/halter": eintrag("ordner", H, "0750")}), schlecht("halter.ablage_rechte"))
fall("macos-ablage-halter-root", ablage_mit("halter gehoert root", {
    B + "/halter": eintrag("ordner", 0, "0700")}), schlecht("halter.ablage_rechte"))
fall("macos-ablage-halter-person", ablage_mit("halter gehoert der Person", {
    B + "/halter": eintrag("ordner", P1, "0700", 20)}), schlecht("halter.ablage_rechte"))
fall("macos-ablage-geheim-0711", ablage_mit("geheim mit 0711", {
    G: eintrag("ordner", H, "0711")}), schlecht("halter.ablage_rechte"))
fall("macos-ablage-person-ordner-0755", ablage_mit("Ordner der Person mit 0755", {
    G + "/501": eintrag("ordner", H, "0755")}), schlecht("halter.ablage_rechte"))
fall("macos-ablage-person-ordner-der-person", ablage_mit("Ordner 501 gehoert der Person 501", {
    G + "/501": eintrag("ordner", P1, "0700", 20)}), schlecht("halter.ablage_rechte"))
fall("macos-ablage-datei-0644", ablage_mit("Geheimnis mit 0644", {
    G + "/501/anmeldung.copilot": eintrag("datei", H, "0644")}), schlecht("halter.ablage_rechte"))
fall("macos-ablage-datei-0400", ablage_mit("Geheimnis mit 0400", {
    G + "/501/anmeldung.copilot": eintrag("datei", H, "0400")}), schlecht("halter.ablage_rechte"))
fall("macos-ablage-datei-person", ablage_mit("Geheimnis gehoert der Person", {
    G + "/501/anmeldung.copilot": eintrag("datei", P1, "0600", 20)}), schlecht("halter.ablage_rechte"))
fall("macos-ablage-datei-verweis", ablage_mit("Geheimnis ist ein Verweis", {
    G + "/501/anmeldung.copilot": eintrag("verweis", H, "0600")}), schlecht("halter.ablage_rechte"))
fall("macos-ablage-datei-ordner", ablage_mit("an der Stelle eines Geheimnisses liegt ein Ordner", {
    G + "/501/anmeldung.copilot": eintrag("ordner", H, "0700")}), schlecht("halter.ablage_rechte"))
fall("macos-ablage-temp-datei", ablage_mit("Temp-Datei mit Punkt am Anfang und 0644 ist kein Geheimnis", {
    G + "/501/.anmeldung.copilot.tmp": eintrag("datei", H, "0644")}), gut())
fall("macos-ablage-fremde-uid", ablage_mit("Ordner einer uid, die nicht in konten steht", {
    G + "/503": eintrag("ordner", H, "0700"), G + "/503/anmeldung.copilot": eintrag("datei", H, "0600")}), gut())
fall("macos-ablage-name-keine-uid", ablage_mit("Ordner in geheim, dessen Name keine uid ist", {
    G + "/p1": eintrag("ordner", H, "0700")}), schlecht("halter.ablage_rechte"))
fall("macos-ablage-name-fuehrende-null", ablage_mit("Ordner 0501 mit fuehrender Null", {
    G + "/0501": eintrag("ordner", H, "0700")}), schlecht("halter.ablage_rechte"))
fall("macos-ablage-datei-in-geheim", ablage_mit("Datei direkt in geheim", {
    G + "/anmeldung.copilot": eintrag("datei", H, "0600")}), schlecht("halter.ablage_rechte"))
fall("macos-ablage-zu-tief", ablage_mit("Ordner unter dem Ordner einer Person", {
    G + "/501/unter": eintrag("ordner", H, "0700")}), schlecht("halter.ablage_rechte"))
fall("macos-ablage-protokoll-0755", ablage_mit("protokoll mit 0755", {
    B + "/halter/protokoll": eintrag("ordner", H, "0755")}), schlecht("halter.ablage_rechte"))
fall("macos-ablage-protokoll-verweis", ablage_mit("protokoll ist ein Verweis", {
    B + "/halter/protokoll": eintrag("verweis", H, "0700")}), schlecht("halter.ablage_rechte"))
fall("macos-ablage-unter-var", ablage_mit("Ablage unter /var statt /private/var (A149); werkbank fehlt am aufgeloesten Ort", {
    B: None, B + "/halter": None, G: None, G + "/501": None, G + "/501/anmeldung.copilot": None,
    B + "/halter/protokoll": None, "/var/db/werkbank": eintrag("ordner", 0, "0755"),
    "/var/db/werkbank/halter": eintrag("ordner", H, "0700")}), schlecht("halter.ablage_rechte"))


# ---------------------------------------------------------------- socket (Schritt 4)
SP = B + "/halter-socket/halter.sock"


def sock(beschreibung, **aend):
    e = {
        "beschreibung": beschreibung,
        "form": "socket",
        "halter_uid": H,
        "nutzer_gid": N,
        "ordner": {"typ": "ordner", "uid": H, "gid": N, "modus": "0750"},
        "pfad": SP,
        "vorher": "nichts",
        "nach_bind": {"typ": "socket", "uid": H, "gid": N, "modus": "0660"},
    }
    e.update(aend)
    return e


fall("macos-socket-gut", sock("frischer Start"), gut() | {"aktion": "angelegt"})
fall("macos-socket-toter", sock("toter Socket des Halters am Pfad", vorher="toter_socket"),
     gut() | {"aktion": "toten_entfernt_und_angelegt"})
for v in ("lebender_socket", "datei", "verweis", "fremder_socket"):
    fall("macos-socket-vorher-" + v.replace("_", "-"), sock("am Pfad liegt: " + v, vorher=v),
         schlecht("halter.pipe_belegt", aktion="nichts_veraendert"))
fall("macos-socket-ordner-0755", sock("Ordner mit 0755", ordner={"typ": "ordner", "uid": H, "gid": N, "modus": "0755"}),
     schlecht("halter.pipe_belegt", aktion="nichts_veraendert"))
fall("macos-socket-ordner-0770", sock("Ordner mit 0770", ordner={"typ": "ordner", "uid": H, "gid": N, "modus": "0770"}),
     schlecht("halter.pipe_belegt", aktion="nichts_veraendert"))
fall("macos-socket-ordner-gruppe-staff", sock("Ordner der Gruppe staff",
                                              ordner={"typ": "ordner", "uid": H, "gid": 20, "modus": "0750"}),
     schlecht("halter.pipe_belegt", aktion="nichts_veraendert"))
fall("macos-socket-ordner-root", sock("Ordner gehoert root", ordner={"typ": "ordner", "uid": 0, "gid": N, "modus": "0750"}),
     schlecht("halter.pipe_belegt", aktion="nichts_veraendert"))
fall("macos-socket-ordner-verweis", sock("Ordner ist ein Verweis",
                                         ordner={"typ": "verweis", "uid": H, "gid": N, "modus": "0750"}),
     schlecht("halter.pipe_belegt", aktion="nichts_veraendert"))
fall("macos-socket-nach-bind-0666", sock("Socket nach bind mit 0666",
                                         nach_bind={"typ": "socket", "uid": H, "gid": N, "modus": "0666"}),
     schlecht("halter.pipe_belegt", aktion="neuen_entfernt"))
fall("macos-socket-nach-bind-gruppe-halter", sock("Socket erbt die Gruppe nicht",
                                                  nach_bind={"typ": "socket", "uid": H, "gid": H, "modus": "0660"}),
     schlecht("halter.pipe_belegt", aktion="neuen_entfernt"))
fall("macos-socket-pfad-103", sock("Pfad mit genau 103 Byte", pfad="/private/var/db/werkbank/" + "s" * 78),
     gut() | {"aktion": "angelegt"})
fall("macos-socket-pfad-104", sock("Pfad mit 104 Byte", pfad="/private/var/db/werkbank/" + "s" * 79),
     schlecht("halter.pipe_belegt", aktion="nichts_veraendert"))


# ---------------------------------------------------------------- peer
def peer(beschreibung, uid, sandbox=False):
    return {"beschreibung": beschreibung, "form": "peer", "uid": uid, "sandbox": sandbox, "halter_uid": H,
            "konten": [P1]}


fall("macos-peer-person", peer("Person aus konten ohne Einschluss", P1), gut())
fall("macos-peer-person-im-einschluss", peer("Person aus konten im Einschluss", P1, True), schlecht("halter.peer"))
fall("macos-peer-fremd", peer("Konto nicht in konten", P2), schlecht("halter.peer"))
fall("macos-peer-root", peer("root", 0), schlecht("halter.peer"))
fall("macos-peer-halter-selbst", peer("das Dienstkonto selbst", H), schlecht("halter.peer"))


def main():
    for ordner in ("faelle", "erwartet"):
        pfad = os.path.join(HIER, ordner)
        if os.path.isdir(pfad):
            shutil.rmtree(pfad)
        os.makedirs(pfad)
    for name, (eingabe, erwartet) in sorted(FAELLE.items()):
        assert eingabe["beschreibung"], name
        for ordner, wert in (("faelle", eingabe), ("erwartet", erwartet)):
            with open(os.path.join(HIER, ordner, name + ".json"), "w", encoding="utf-8") as f:
                json.dump(wert, f, ensure_ascii=False, indent=1, sort_keys=True)
                f.write("\n")
    print(f"{len(FAELLE)} Faelle geschrieben")


if __name__ == "__main__":
    main()
