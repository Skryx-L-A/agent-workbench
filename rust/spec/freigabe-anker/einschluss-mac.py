#!/usr/bin/env python3
"""OPEN 24, macOS: reaches a process inside the Seatbelt profile of the workbench the socket folder of the anchor service?

Aufruf am Mac: python3 -I rust/spec/freigabe-anker/einschluss-mac.py <leerer eigener Ordner>

Das Profil baut die Referenz des Vertrags (`rust/spec/macos-einschluss/pruefen.py`, Funktion `bauen`) aus der
Vorführbeschreibung, mit Pfaden unter dem eigenen Ordner. Es gibt am Mac keinen Rust-Bau dieses Profils.
Jede Probe läuft zweimal: außerhalb mit `/usr/bin/perl` (connect, eine Zeile, Antwort, errno bei Fehler) und innerhalb
mit `/usr/bin/sandbox-exec -f <profil> /usr/bin/perl`.
Die Gegenproben laufen innerhalb mit dem Profil plus genau einer Freigabe für das Ziel; sie müssen den Socket erreichen,
sonst wäre die Probe leer. Der Wegwerf-Socket liegt in einem eigenen Ordner mit den Rechten des Vertrags (Ordner 0755,
Socket 0666), weil `/var/run/werkbank-anker` nur root anlegen kann. Nichts wird unter `/var/run` angelegt.
Ausgabe: eine Zeile je Probe und am Ende `urteil: gruen` oder `urteil: rot`, Exit 0 oder 1.
"""
import importlib.util
import json
import os
import socket
import subprocess
import sys
import threading
from pathlib import Path

PRUEFEN = Path(__file__).resolve().parent.parent / "macos-einschluss" / "pruefen.py"

PERL = "/usr/bin/perl"
# connect, then one line and the answer; alarm ends a socket that never answers. Prints OK <answer> or ERR <errno> <text>.
PROBE = ('use Socket; alarm 3; socket(my $s, PF_UNIX, SOCK_STREAM, 0) or die "socket $!\\n"; '
         'if (connect($s, pack_sockaddr_un($ARGV[0]))) { print "OK"; $| = 1; syswrite($s, "ping\\n"); my $a = ""; '
         'sysread($s, $a, 64); chomp $a; print " $a\\n"; } else { printf "ERR %d %s\\n", $!+0, $!; }')
SANDBOX = "/usr/bin/sandbox-exec"
VERTRAGSPFAD = "/var/run/werkbank-anker/anker.sock"
SYSTEMSOCKET = "/var/run/mDNSResponder"


def referenz(pfad):
    spec = importlib.util.spec_from_file_location("macos_einschluss_pruefen", pfad)
    m = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(m)
    return m


def beschreibung(wurzel):
    w = lambda *t: os.path.join(wurzel, *t)
    zustand = w("heime", "s-1")
    return {
        "harness": "claude",
        "arbeitsordner": w("projekt"),
        "programmordner": [w("programm")],
        "zustand": zustand,
        "heim": w("heim"),
        "such_socket": w("s", "such.sock"),
        "merkmal": w("dienst", "merkmal", "kennung"),
        "sitzungsports": {"modellweg": 41001, "ausgang": 41002},
        "umgebung": {"home": zustand, "path": "/usr/bin:/bin", "term": "xterm-256color", "lang": "de_DE.UTF-8",
                     "tmpdir": os.path.join(zustand, "tmp")},
        "geschuetzt": [w("dienst")],
        "argv": [PERL],
    }


def diener(pfad):
    """Wegwerf-Socket mit den Rechten des Vertrags; antwortet je Verbindung mit `pong`."""
    s = socket.socket(socket.AF_UNIX, socket.SOCK_STREAM)
    s.bind(pfad)
    os.chmod(pfad, 0o666)
    s.listen(8)

    def schleife():
        while True:
            try:
                c, _ = s.accept()
            except OSError:
                return
            with c:
                c.settimeout(2)
                try:
                    c.recv(64)
                    c.sendall(b"pong\n")
                except OSError:
                    pass
    threading.Thread(target=schleife, daemon=True).start()
    return s


def nc(ziel, profil=None):
    befehl = ([SANDBOX, "-f", profil] if profil else []) + [PERL, "-e", PROBE, ziel]
    r = subprocess.run(befehl, capture_output=True, timeout=20, env={"PATH": "/usr/bin:/bin"})
    return r.stdout.decode(errors="replace").strip()


def liste(ordner, profil=None):
    befehl = ([SANDBOX, "-f", profil] if profil else []) + ["/bin/ls", "-a", ordner]
    r = subprocess.run(befehl, capture_output=True, timeout=20, env={"PATH": "/usr/bin:/bin"})
    return r.returncode, r.stdout.decode(errors="replace").split(), r.stderr.decode(errors="replace").strip()


def main():
    if len(sys.argv) != 2:
        print(__doc__)
        return 2
    pruefen, wurzel = str(PRUEFEN), os.path.realpath(sys.argv[1])
    if os.listdir(wurzel):
        print("der Ordner ist nicht leer")
        return 2
    ref = referenz(pruefen)
    b = beschreibung(wurzel)
    for o in [b["arbeitsordner"], b["programmordner"][0], b["umgebung"]["tmpdir"], b["heim"],
              os.path.dirname(b["such_socket"]), os.path.dirname(b["merkmal"])]:
        os.makedirs(o, exist_ok=True)
    text = ref.bauen(b)
    if not ref.profil_pruefen(text):
        print("das gebaute Profil besteht die zweite Prüfung nicht")
        return 2
    profil = os.path.join(wurzel, "profil.sb")
    with open(profil, "w") as f:
        f.write(text)
    # Abbild des Vertragsordners: eigener Ordner 0755, Socket 0666, ausserhalb jeder Freigabe des Profils
    ordner = os.path.join(wurzel, "run", "werkbank-anker")
    os.makedirs(ordner)
    os.chmod(ordner, 0o755)
    eigen = os.path.join(ordner, "anker.sock")
    d = diener(eigen)
    such = diener(b["such_socket"])
    gegen_eigen = os.path.join(wurzel, "profil-gegen-eigen.sb")
    with open(gegen_eigen, "w") as f:
        f.write(text + "(allow network-outbound (remote unix-socket (path-literal \"%s\")))\n" % eigen)
    gegen_run = os.path.join(wurzel, "profil-gegen-run.sb")
    with open(gegen_run, "w") as f:
        f.write(text + "(allow network-outbound (remote unix-socket (subpath \"/private/var/run\")))\n")

    zeilen, urteil = [], True

    def probe(name, ist, soll):
        nonlocal urteil
        gut = soll(ist)
        urteil &= gut
        zeilen.append({"probe": name, "ist": list(ist) if isinstance(ist, tuple) else ist, "gut": gut})
        print(("ok   " if gut else "ROT  ") + name + ": " + json.dumps(ist, ensure_ascii=False))

    erreicht = lambda r: r == "OK pong"
    verbunden = lambda r: r.startswith("OK")
    gesperrt = lambda r: r.startswith("ERR 1 ")
    # ein Socket im Arbeitsordner (Datei-Freigabe des Profils) und ein Link dort auf den eigenen Ankersocket
    im_arbeitsordner = os.path.join(b["arbeitsordner"], "frei.sock")
    frei = diener(im_arbeitsordner)
    link = os.path.join(b["arbeitsordner"], "anker-link.sock")
    os.symlink(eigen, link)
    # Lebenszeichen der Probe selbst: der Such-Socket der Sitzung ist innen erreichbar (Freigabe des Profils)
    probe("such-socket innen (Freigabe des Profils)", nc(b["such_socket"], profil), erreicht)
    probe("eigener Ankersocket aussen", nc(eigen), erreicht)
    probe("eigener Ankersocket innen", nc(eigen, profil), gesperrt)
    probe("eigener Ankersocket innen, Gegenprobe mit Freigabe", nc(eigen, gegen_eigen), erreicht)
    probe("Ordner des eigenen Ankersockets innen auflisten", liste(ordner, profil),
          lambda r: r[0] != 0 and "Operation not permitted" in r[2])
    probe("Ordner des eigenen Ankersockets aussen auflisten", liste(ordner), lambda r: r[0] == 0 and "anker.sock" in r[1])
    probe("Link im Arbeitsordner auf den eigenen Ankersocket innen", nc(link, profil), gesperrt)
    probe("Socket im Arbeitsordner aussen", nc(im_arbeitsordner), erreicht)
    probe("Socket im Arbeitsordner innen (nur der Such-Socket ist als Ziel frei)", nc(im_arbeitsordner, profil), gesperrt)
    # ohne Dienst gibt es den Vertragspfad nicht; root legt ihn an, diese Messung nicht
    probe("Vertragspfad aussen (es gibt keinen Dienst)", nc(VERTRAGSPFAD), lambda r: r.startswith("ERR 2 "))
    probe("Vertragspfad innen", nc(VERTRAGSPFAD, profil), lambda r: r.startswith("ERR "))
    probe("Systemsocket unter /var/run aussen", nc(SYSTEMSOCKET), verbunden)
    probe("Systemsocket unter /var/run innen", nc(SYSTEMSOCKET, profil), gesperrt)
    probe("Systemsocket unter /var/run innen, Gegenprobe mit Freigabe von /private/var/run", nc(SYSTEMSOCKET, gegen_run),
          verbunden)
    probe("/var/run innen auflisten", liste("/var/run", profil), lambda r: r[0] != 0 and "Operation not permitted" in r[2])
    d.close()
    such.close()
    frei.close()
    with open(os.path.join(wurzel, "ergebnis.json"), "w") as f:
        json.dump({"proben": zeilen, "urteil": "gruen" if urteil else "rot", "profil": text}, f, ensure_ascii=False,
                  indent=1)
    print("urteil: " + ("gruen" if urteil else "rot"))
    return 0 if urteil else 1


if __name__ == "__main__":
    sys.exit(main())
