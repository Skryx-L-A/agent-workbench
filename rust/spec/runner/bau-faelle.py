#!/usr/bin/env python3
"""Baut die sichtbaren Fälle der Prüfung einer Nachricht des Servers im Runner (Vertrag runner, Abschnitt 4.2 und 10).

Aufruf: python3 rust/spec/runner/bau-faelle.py            schreibt faelle/ neben diesem Skript neu
        python3 rust/spec/runner/bau-faelle.py --pruefen  vergleicht faelle/ Byte für Byte mit einem neuen Lauf (0 gleich, 1 verschieden)

Die Formen der Nachrichten legt der Vertrag vergabe fest (rust/spec/vergabe/README.md, Abschnitt 4). Ed25519 steht hier nach
RFC 8032, Abschnitt 6, und wird vor jedem Lauf gegen Testvektor 1 aus RFC 8032, Abschnitt 7.1, geprüft. Alle Schlüssel kommen aus
festen, erfundenen Seeds; kein Wert ist ein echter Schlüssel. Ohne Abhängigkeit außer der Standardbibliothek.
"""
import base64
import copy
import hashlib
import json
import os
import sys

# --- Ed25519 nach RFC 8032, Abschnitt 6 ---------------------------------------------------------------------------

P = 2 ** 255 - 19
Q = 2 ** 252 + 27742317777372353535851937790883648493


def _inv(x):
    return pow(x, P - 2, P)


D = -121665 * _inv(121666) % P
SQRT_M1 = pow(2, (P - 1) // 4, P)


def _add(a, b):
    x1, y1, z1, t1 = a
    x2, y2, z2, t2 = b
    aa = (y1 - x1) * (y2 - x2) % P
    bb = (y1 + x1) * (y2 + x2) % P
    cc = 2 * t1 * t2 * D % P
    dd = 2 * z1 * z2 % P
    e, f, g, h = bb - aa, dd - cc, dd + cc, bb + aa
    return (e * f % P, g * h % P, f * g % P, e * h % P)


def _mul(s, pt):
    r = (0, 1, 1, 0)
    while s > 0:
        if s & 1:
            r = _add(r, pt)
        pt = _add(pt, pt)
        s >>= 1
    return r


def _gleich(a, b):
    return (a[0] * b[2] - b[0] * a[2]) % P == 0 and (a[1] * b[2] - b[1] * a[2]) % P == 0


def _x(y, vorzeichen):
    if y >= P:
        return None
    x2 = (y * y - 1) * _inv(D * y * y + 1) % P
    if x2 == 0:
        return None if vorzeichen else 0
    x = pow(x2, (P + 3) // 8, P)
    if (x * x - x2) % P != 0:
        x = x * SQRT_M1 % P
    if (x * x - x2) % P != 0:
        return None
    if (x & 1) != vorzeichen:
        x = P - x
    return x


_GY = 4 * _inv(5) % P
_GX = _x(_GY, 0)
G = (_GX, _GY, 1, _GX * _GY % P)


def _packen(pt):
    zi = _inv(pt[2])
    x, y = pt[0] * zi % P, pt[1] * zi % P
    return int.to_bytes(y | ((x & 1) << 255), 32, "little")


def _entpacken(s):
    if len(s) != 32:
        return None
    y = int.from_bytes(s, "little")
    v = y >> 255
    y &= (1 << 255) - 1
    x = _x(y, v)
    return None if x is None else (x, y, 1, x * y % P)


def _h(b):
    return int.from_bytes(hashlib.sha512(b).digest(), "little") % Q


def _aufweiten(geheim):
    h = hashlib.sha512(geheim).digest()
    a = int.from_bytes(h[:32], "little")
    a &= (1 << 254) - 8
    a |= 1 << 254
    return a, h[32:]


def oeffentlich(geheim):
    return _packen(_mul(_aufweiten(geheim)[0], G))


def signieren(geheim, nachricht):
    a, praefix = _aufweiten(geheim)
    pub = _packen(_mul(a, G))
    r = _h(praefix + nachricht)
    rs = _packen(_mul(r, G))
    s = (r + _h(rs + pub + nachricht) * a) % Q
    return rs + int.to_bytes(s, 32, "little")


def pruefen_sig(pub, nachricht, sig):
    if len(sig) != 64:
        return False
    a = _entpacken(pub)
    r = _entpacken(sig[:32])
    if a is None or r is None:
        return False
    s = int.from_bytes(sig[32:], "little")
    if s >= Q:
        return False
    h = _h(sig[:32] + pub + nachricht)
    return _gleich(_mul(s, G), _add(r, _mul(h, a)))


def _selbsttest():
    geheim = bytes.fromhex("9d61b19deffd5a60ba844af492ec2cc44449c5697b326919703bac031cae7f60")
    pub = bytes.fromhex("d75a980182b10ab7d54bfed3c964073a0ee172f3daa62325af021a68f707511a")
    sig = bytes.fromhex("e5564300c360ac729086e2cc806e828a84877f1eb8e5d974d873e065224901555fb8821590a33bacc61e39701cf9b46bd25bf5f0595bbe24655141438e7a100b")
    if oeffentlich(geheim) != pub or signieren(geheim, b"") != sig or not pruefen_sig(pub, b"", sig):
        sys.stderr.write("bau-faelle: Ed25519 weicht von RFC 8032 Testvektor 1 ab, nichts geschrieben\n")
        sys.exit(2)
    if pruefen_sig(pub, b"x", sig):
        sys.stderr.write("bau-faelle: Gegenprobe der Signaturprüfung gescheitert, nichts geschrieben\n")
        sys.exit(2)


# --- Formen nach Vertrag vergabe, Abschnitt 4 -------------------------------------------------------------------

def jcs(wert):
    # RFC 8785 für die hier benutzten Werte: Objekte, Texte, Ganzzahlen, null; alle Schlüssel ASCII.
    return json.dumps(wert, sort_keys=True, separators=(",", ":"), ensure_ascii=False).encode("utf-8")


def seed(name):
    return hashlib.sha256(("runner-faelle " + name).encode()).digest()


SERVER = seed("server")
GERAET = seed("geraet")
FREMD = seed("fremd")
B64 = lambda b: base64.b64encode(b).decode()
GERAET_ID = hashlib.sha256(oeffentlich(GERAET)).hexdigest()
FREMD_ID = hashlib.sha256(oeffentlich(FREMD)).hexdigest()
PERSON = "ps_" + "0123456789abcdef" * 2
PERSON_FREMD = "ps_" + "fedcba9876543210" * 2
AUSGESTELLT = 1765843200000
UHR = AUSGESTELLT + 1000
START = {"fassung": 1, "harness": "pi", "modell": "qwen3:8b", "route": "lokal-intern", "kunde": None,
         "arbeitsordner": "/srv/beispiel/projekt"}


def signiert(obj, schluessel=SERVER):
    o = {k: v for k, v in obj.items() if k != "signatur"}
    o["signatur"] = B64(signieren(schluessel, jcs(o)))
    return o


def vergabe(**aend):
    o = {"art": "vergabe", "fassung": 1, "vergabe": "vg-1765843200000-7", "geraet": GERAET_ID, "person": PERSON,
         "ausgestellt_ms": AUSGESTELLT, "ablauf_ms": AUSGESTELLT + 60000, "start": copy.deepcopy(START)}
    o.update(aend)
    return o


def lage(**aend):
    l = {"uhr_ms": UHR, "kopplung": {"person": PERSON, "geraet": GERAET_ID, "server_schluessel": B64(oeffentlich(SERVER))},
         "gesehen": [], "dienst": "verbunden", "dienst_antwort": {"gestartet": "s-1"}}
    l.update(aend)
    return l


def abgelehnt(code):
    return {"code": code, "starten": None, "ausgang": {"ergebnis": "abgelehnt", "code": code, "sitzung": None}}


def still(code):
    return {"code": code, "starten": None, "ausgang": None}


def gross_bis(ziel):
    # Vergabe, deren signierte Bytes genau `ziel` Byte lang sind (Füllung im Arbeitsordner der Start-Struktur).
    n = 0
    while True:
        st = dict(START, arbeitsordner="/srv/" + "a" * n)
        text = jcs(signiert(vergabe(start=st)))
        if len(text) == ziel:
            return text.decode(), st
        if len(text) > ziel:
            raise SystemExit("bau-faelle: Größe %d nicht genau erreichbar" % ziel)
        n += ziel - len(text) if ziel - len(text) > 1 else 1


def faelle():
    f = []

    def fall(nr, titel, lg, text, erwartet):
        f.append({"fall": nr, "titel": titel, "lage": lg, "nachricht": text, "erwartet": erwartet})

    t = lambda o: jcs(o).decode()
    ok = {"code": None, "starten": START, "ausgang": {"ergebnis": "gestartet", "code": None, "sitzung": "s-1"}}

    fall("RU-01", "gültige Vergabe, Dienst startet", lage(), t(signiert(vergabe())), ok)
    text, _ = gross_bis(65537)
    fall("RU-02", "Vergabe mit 65537 Byte", lage(), text, still("runner.form"))
    text, st = gross_bis(65536)
    fall("RU-23", "Vergabe mit genau 65536 Byte geht an den Dienst; der Dienst lehnt die zu große Start-Struktur ab",
         lage(dienst_antwort={"ablehnung": "start.zu_gross"}), text,
         {"code": "start.zu_gross", "starten": st, "ausgang": {"ergebnis": "abgelehnt", "code": "start.zu_gross", "sitzung": None}})
    gut = t(signiert(vergabe()))
    fall("RU-03", "ein Schlüssel doppelt", lage(), '{"art":"vergabe",' + gut[1:], still("runner.form"))
    fall("RU-24", "weiteres Feld, gültig signiert", lage(), t(signiert(vergabe(extra=1))), still("runner.form"))
    fall("RU-25", "unbekannte art", lage(), t(signiert(vergabe(art="auftrag"))), still("runner.form"))
    fall("RU-26", "Kennung der Vergabe in falscher Form", lage(), t(signiert(vergabe(vergabe="vg-0-0"))), still("runner.form"))
    fall("RU-04", "Signatur mit fremdem Schlüssel", lage(), t(signiert(vergabe(), FREMD)), still("runner.signatur"))
    o = signiert(vergabe())
    o["ablauf_ms"] += 1
    fall("RU-27", "nach der Signatur geändert", lage(), t(o), still("runner.signatur"))
    fall("RU-28", "fassung 2 mit fremder Signatur: Stufe 2 vor Stufe 3", lage(), t(signiert(vergabe(fassung=2), FREMD)),
         still("runner.fassung_unbekannt"))
    fall("RU-05", "Vergabe für ein anderes Gerät", lage(), t(signiert(vergabe(geraet=FREMD_ID))), abgelehnt("runner.geraet_fremd"))
    fall("RU-34", "anderes Gerät und abgelaufen: Stufe 4 vor Stufe 6", lage(uhr_ms=AUSGESTELLT + 60000),
         t(signiert(vergabe(geraet=FREMD_ID))), abgelehnt("runner.geraet_fremd"))
    fall("RU-06", "Vergabe für eine andere Person", lage(), t(signiert(vergabe(person=PERSON_FREMD))), abgelehnt("runner.person_fremd"))
    fall("RU-07", "ablauf_ms erreicht", lage(uhr_ms=AUSGESTELLT + 60000), t(signiert(vergabe())), abgelehnt("runner.frist"))
    fall("RU-29", "ausgestellt 60001 ms nach der eigenen Uhr", lage(uhr_ms=AUSGESTELLT - 60001),
         t(signiert(vergabe())), abgelehnt("runner.frist"))
    fall("RU-30", "ausgestellt genau 60000 ms nach der eigenen Uhr", lage(uhr_ms=AUSGESTELLT - 60000), t(signiert(vergabe())), ok)
    fall("RU-08", "gültig 600001 ms", lage(), t(signiert(vergabe(ablauf_ms=AUSGESTELLT + 600001))), abgelehnt("runner.frist"))
    fall("RU-31", "gültig genau 600000 ms", lage(), t(signiert(vergabe(ablauf_ms=AUSGESTELLT + 600000))), ok)
    fall("RU-09", "Kennung schon gesehen", lage(gesehen=["vg-1765843200000-7"]), t(signiert(vergabe())),
         still("runner.vergabe_doppelt"))
    fall("RU-10", "Start-Struktur mit sitzung", lage(), t(signiert(vergabe(start=dict(START, sitzung="s-9")))),
         abgelehnt("runner.start_feld"))
    fall("RU-32", "Start-Struktur mit marker", lage(), t(signiert(vergabe(start=dict(START, marker=["m"])))),
         abgelehnt("runner.start_feld"))
    fall("RU-11", "Dienst lehnt mit start.kunde_route_gesperrt ab", lage(dienst_antwort={"ablehnung": "start.kunde_route_gesperrt"}),
         t(signiert(vergabe())),
         {"code": "start.kunde_route_gesperrt", "starten": START,
          "ausgang": {"ergebnis": "abgelehnt", "code": "start.kunde_route_gesperrt", "sitzung": None}})
    fall("RU-12", "Dienst hat keine Sitzung frei", lage(dienst_antwort={"ablehnung": "zu_viele_sitzungen"}), t(signiert(vergabe())),
         {"code": "zu_viele_sitzungen", "starten": START,
          "ausgang": {"ergebnis": "abgelehnt", "code": "zu_viele_sitzungen", "sitzung": None}})
    fall("RU-33", "Kern-Dienst nicht verbunden", lage(dienst="fehlt", dienst_antwort=None), t(signiert(vergabe())),
         abgelehnt("runner.dienst_fehlt"))
    ab = {"art": "abbrechen", "fassung": 1, "vergabe": "vg-1765843200000-8", "geraet": GERAET_ID, "ausgestellt_ms": UHR}
    fall("RU-35", "abbrechen zu einer nie gesehenen Vergabe", lage(), t(signiert(ab)), still("runner.vergabe_unbekannt"))
    fall("RU-36", "abbrechen mit fremder Signatur", lage(gesehen=["vg-1765843200000-8"]), t(signiert(ab, FREMD)),
         still("runner.signatur"))
    return f


def dateien():
    aus = {}
    for fl in faelle():
        name = "ru-%s.json" % fl["fall"].split("-")[1]
        aus[name] = (json.dumps(fl, indent=1, ensure_ascii=False) + "\n").encode("utf-8")
    return aus


def main(argv):
    _selbsttest()
    ordner = os.path.join(os.path.dirname(os.path.abspath(__file__)), "faelle")
    neu = dateien()
    if argv[1:] == ["--pruefen"]:
        da = sorted(n for n in os.listdir(ordner) if n.endswith(".json")) if os.path.isdir(ordner) else []
        if da != sorted(neu):
            sys.stdout.write("verschieden: Dateiliste\n")
            return 1
        for n, b in neu.items():
            with open(os.path.join(ordner, n), "rb") as d:
                if d.read() != b:
                    sys.stdout.write("verschieden: %s\n" % n)
                    return 1
        sys.stdout.write("gleich: %d Dateien\n" % len(neu))
        return 0
    if argv[1:]:
        sys.stderr.write("Aufruf: bau-faelle.py [--pruefen]\n")
        return 64
    os.makedirs(ordner, exist_ok=True)
    for n, b in neu.items():
        with open(os.path.join(ordner, n), "wb") as d:
            d.write(b)
    sys.stdout.write("geschrieben: %d Dateien\n" % len(neu))
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv))
