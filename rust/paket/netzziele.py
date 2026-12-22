#!/usr/bin/env python3
"""The list of network targets for the IT (A189): rust/paket/unterlagen/netzziele.md, written from the route templates of both packages
and the closed list of the telemetry hosts.

Sources (read, never changed):
  Linux    the first-start profile that rust/paket/ubuntu-26.04-x64/postinst copies to /etc/werkbank/vorgabe.json in step 2d; its source
           is the line of usr/share/werkbank/probelauf/erststart.json in rust/paket/ubuntu-26.04-x64/lieferumfang.txt
  Windows  the line of vorlage/lauf/vorgabe.json in rust/paket/windows-x64/lieferumfang.txt (rust/paket/windows-x64/vorgabe-vorlage.json)
  both     TELEMETRIE_HOSTS in rust/crates/regelebenen/src/einstellungsdatei.rs (option copilot_telemetrie)

Run:
  python3 -I rust/paket/netzziele.py              writes rust/paket/unterlagen/netzziele.md
  python3 -I rust/paket/netzziele.py --pruefen    exit 0 when the file equals the output byte for byte, else exit 1
A source that is missing or has the wrong form ends with exit 65 and one line `netzziele.<code>: <detail>` on stderr.
Standard library only. The test is the class Netzziele in rust/paket/test_bau.py.
"""
import json
import os
import re
import sys
from urllib.parse import urlsplit

HIER = os.path.dirname(os.path.abspath(__file__))
RUST = os.path.dirname(HIER)
ZIEL = os.path.join("paket", "unterlagen", "netzziele.md")
VORLAGEN = (
    ("Linux", "ubuntu-26.04-x64", "usr/share/werkbank/probelauf/erststart.json", "`postinst` kopiert sie nach `/etc/werkbank/vorgabe.json`"),
    ("Windows", "windows-x64", "vorlage/lauf/vorgabe.json",
     "`wb laufordner anlegen` schreibt sie als `vorgabe.json` in `%ProgramData%\\agent-workbench\\lauf\\<SID>\\`"),
)
TELEMETRIE_QUELLE = os.path.join("crates", "regelebenen", "src", "einstellungsdatei.rs")
TELEMETRIE_LISTE = re.compile(r"pub const TELEMETRIE_HOSTS: \[&str; \d+\] = \[(.*?)\];", re.S)
LOOPBACK = ("127.0.0.1", "localhost", "::1")
HOST = re.compile(r"^[a-z0-9]([a-z0-9-]*[a-z0-9])?(\.[a-z0-9]([a-z0-9-]*[a-z0-9])?)*$")


class Fehler(Exception):
    """A source is missing or has the wrong form: (code, detail)."""


def lesen(pfad):
    try:
        with open(pfad, encoding="utf-8") as f:
            return f.read()
    except (OSError, UnicodeDecodeError) as e:
        raise Fehler("quelle_fehlt", f"{pfad}: {e}") from e


def vorlage_quelle(rust, plattform, ziel):
    """The source path (relative to rust/) of the line `<art> <ziel> datei:<quelle>` of the positive list of the platform."""
    liste = os.path.join("paket", plattform, "lieferumfang.txt")
    for z in lesen(os.path.join(rust, liste)).split("\n"):
        teile = z.split()
        if len(teile) == 3 and not z.lstrip().startswith("#") and teile[1] == ziel and teile[2].startswith("datei:"):
            return teile[2][len("datei:"):]
    raise Fehler("vorlage_ohne_zeile", f"{liste}: {ziel}")


def telemetrie_hosts(rust):
    """The closed list TELEMETRIE_HOSTS of the loader, in its order."""
    m = TELEMETRIE_LISTE.search(lesen(os.path.join(rust, TELEMETRIE_QUELLE)))
    hosts = re.findall(r'"([^"]*)"', m.group(1)) if m else []
    if not hosts or any(not HOST.match(h) for h in hosts):
        raise Fehler("telemetrie_form", TELEMETRIE_QUELLE)
    return hosts


def routen(rust, quelle):
    """The routes of a template: a list of (key, kind, targets, loopback target) with targets [(host, port, key, paths)]."""
    try:
        doc = json.loads(lesen(os.path.join(rust, quelle)))
        aus = []
        for r in doc["routen"]:
            ziele = []
            for n in r["netzziele"]:
                host, port = n["host"], n["port"]
                if not isinstance(host, str) or not HOST.match(host) or type(port) is not int or not 0 < port < 65536:
                    raise ValueError(f"{r['schluessel']}: {host}:{port}")
                ziele.append((host, port, n.get("schluessel") is True, [(p["methode"], p["pfad"]) for p in n.get("pfade", [])]))
            aus.append((r["schluessel"], r["art"], ziele, r.get("ziel")))
        return aus
    except (ValueError, KeyError, TypeError) as e:
        raise Fehler("vorlage_form", f"{quelle}: {e}") from e


def tarif(host):
    if ".business." in host:
        return "the test account"
    if ".individual." in host:
        return "Copilot Individual"
    return "beide Tarife"


def zweck(host, schluessel, pfade, telemetrie):
    wege = ", ".join(f"`{m} {p}`" for m, p in pfade) or "kein Pfad genannt"
    teile = [tarif(host)]
    if host in telemetrie:
        teile.append("Telemetrie, nur mit Option `copilot_telemetrie` an")
    teile.append("mit Anmeldung der Person" if schluessel else "ohne Anmeldung der Person")
    return "; ".join(teile) + "; " + wege


def lokal_ziel(ziel):
    """Host and port of the target of a local route, or None."""
    if not ziel:
        return None
    teile = urlsplit(ziel)
    if not teile.hostname:
        return None
    return teile.hostname, teile.port or (443 if teile.scheme == "https" else 80)


def erzeugen(rust=RUST):
    """The text of netzziele.md (str, LF, ends with one LF)."""
    telemetrie = telemetrie_hosts(rust)
    z = ["# Netzziele für die IT", "",
         "Diese Liste nennt je Route die Hosts und Ports, die die Werkbank nach außen erreicht. Ein Programm erzeugt sie aus den Vorlagen "
         "der Routentabelle beider Pakete und aus der geschlossenen Liste der Telemetrie-Hosts. Sie gilt für den Stand des Pakets, mit "
         "dem sie ausgeliefert wird.", "",
         "Erzeugt von `rust/paket/netzziele.py` aus diesen Quellen:", ""]
    quellen = []
    for name, plattform, ziel, ort in VORLAGEN:
        quelle = vorlage_quelle(rust, plattform, ziel)
        quellen.append((name, plattform, ziel, ort, quelle))
        z.append(f"- {name}: `rust/{quelle}`, im Paket `{ziel}`; {ort}.")
    z.append(f"- Telemetrie-Hosts: `TELEMETRIE_HOSTS` in `rust/{TELEMETRIE_QUELLE}` (Option `copilot_telemetrie`).")
    z += ["", "Die Einstellungen der Person dürfen Ziele dieser Vorlagen nur streichen (`rust/paket/ubuntu-26.04-x64/postinst`, Schritt "
          "2d). Steht die Option `copilot_telemetrie` der Firma auf aus oder fehlt sie, streicht der Lader jedes Ziel mit einem "
          "Telemetrie-Host aus der Routentabelle der Einstellungen. Eine Mitschnittmessung je Route folgt mit dem Abnahmelauf von A189.",
          ""]
    for name, plattform, ziel, ort, quelle in quellen:
        z += [f"## {name} ({plattform})", ""]
        for schluessel, art, ziele, lokal in routen(rust, quelle):
            z += [f"### Route `{schluessel}` ({art})", ""]
            if ziele:
                z += ["| Host | Port | Zweck |", "|---|---|---|"]
                z += [f"| `{h}` | {p} | {zweck(h, s, pf, telemetrie)} |" for h, p, s, pf in ziele]
            else:
                z.append("Kein Netzziel nach außen.")
            hp = lokal_ziel(lokal)
            if hp:
                ort = "Loopback, der Weg verlässt den Rechner nicht" if hp[0] in LOOPBACK else "die IT gibt dieses Ziel frei"
                z += ["", f"Ziel des Modells: `{lokal}` (Host `{hp[0]}`, Port {hp[1]}; {ort})."]
            z.append("")
    z += ["## Telemetrie-Hosts", "",
          "Die geschlossene Liste der Telemetrie-Hosts von Copilot. Ein Host zählt nur, wenn er Byte für Byte gleicht.", ""]
    z += [f"- `{h}`, Port 443" for h in telemetrie]
    return "\n".join(z) + "\n"


def main(argv):
    if argv not in ([], ["--pruefen"]):
        sys.stderr.write("Aufruf: netzziele.py [--pruefen]\n")
        return 64
    try:
        text = erzeugen(RUST)
    except Fehler as e:
        sys.stderr.write(f"netzziele.{e.args[0]}: {e.args[1]}\n")
        return 65
    pfad = os.path.join(RUST, ZIEL)
    if argv == ["--pruefen"]:
        try:
            with open(pfad, "rb") as f:
                gleich = f.read() == text.encode("utf-8")
        except OSError:
            gleich = False
        if not gleich:
            sys.stderr.write(f"netzziele.abweichung: {ZIEL} gleicht nicht der Ausgabe von paket/netzziele.py\n")
        return 0 if gleich else 1
    with open(pfad, "wb") as f:
        f.write(text.encode("utf-8"))
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
