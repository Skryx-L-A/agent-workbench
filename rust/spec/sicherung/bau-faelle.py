#!/usr/bin/env python3
"""Erzeugt die sichtbaren Fälle des Vertrags Sicherung und Wiederherstellung (faelle/ und codes.json).

Aufruf: python3 -I -B rust/spec/sicherung/bau-faelle.py
Nur die Standardbibliothek, kein Netz, kein Zufall: Schlüssel, Nonces und Geheimnisse sind erfunden und aus festen Texten
mit sha256 abgeleitet. Zweimal gebaut gibt es dieselben Bytes.

Der Testvektor `faelle/format-bekannt.json` trägt eine ganze Sicherungsdatei. XChaCha20-Poly1305 steht dafür unten in
reinem Python (RFC 8439 und draft-irtf-cfrg-xchacha-03); der Bau prüft es vorher gegen die Testvektoren beider Texte.
"""
import base64
import hashlib
import json
import struct
from pathlib import Path

HIER = Path(__file__).resolve().parent
FAELLE = HIER / "faelle"


# ---------------------------------------------------------------------------------------------------------------------
# XChaCha20-Poly1305 (nur für den Testvektor; der Bau in Rust nimmt das Crate chacha20poly1305)
# ---------------------------------------------------------------------------------------------------------------------

def _rotl(v, n):
    return ((v << n) & 0xFFFFFFFF) | (v >> (32 - n))


def _viertel(s, a, b, c, d):
    s[a] = (s[a] + s[b]) & 0xFFFFFFFF; s[d] = _rotl(s[d] ^ s[a], 16)
    s[c] = (s[c] + s[d]) & 0xFFFFFFFF; s[b] = _rotl(s[b] ^ s[c], 12)
    s[a] = (s[a] + s[b]) & 0xFFFFFFFF; s[d] = _rotl(s[d] ^ s[a], 8)
    s[c] = (s[c] + s[d]) & 0xFFFFFFFF; s[b] = _rotl(s[b] ^ s[c], 7)


def _runden(s):
    for _ in range(10):
        _viertel(s, 0, 4, 8, 12); _viertel(s, 1, 5, 9, 13); _viertel(s, 2, 6, 10, 14); _viertel(s, 3, 7, 11, 15)
        _viertel(s, 0, 5, 10, 15); _viertel(s, 1, 6, 11, 12); _viertel(s, 2, 7, 8, 13); _viertel(s, 3, 4, 9, 14)


_KONST = list(struct.unpack("<4I", b"expand 32-byte k"))


def chacha20_block(schluessel, zaehler, nonce12):
    start = _KONST + list(struct.unpack("<8I", schluessel)) + [zaehler] + list(struct.unpack("<3I", nonce12))
    s = list(start)
    _runden(s)
    return struct.pack("<16I", *[(x + y) & 0xFFFFFFFF for x, y in zip(s, start)])


def chacha20(schluessel, zaehler, nonce12, daten):
    aus = bytearray()
    for i in range(0, len(daten), 64):
        block = chacha20_block(schluessel, zaehler + i // 64, nonce12)
        aus += bytes(x ^ y for x, y in zip(daten[i:i + 64], block))
    return bytes(aus)


def hchacha20(schluessel, nonce16):
    s = _KONST + list(struct.unpack("<8I", schluessel)) + list(struct.unpack("<4I", nonce16))
    _runden(s)
    return struct.pack("<8I", *(s[0:4] + s[12:16]))


def poly1305(schluessel, nachricht):
    r = int.from_bytes(schluessel[:16], "little") & 0x0FFFFFFC0FFFFFFC0FFFFFFC0FFFFFFF
    s = int.from_bytes(schluessel[16:], "little")
    p = (1 << 130) - 5
    a = 0
    for i in range(0, len(nachricht), 16):
        n = int.from_bytes(nachricht[i:i + 16] + b"\x01", "little")
        a = ((a + n) * r) % p
    return ((a + s) & ((1 << 128) - 1)).to_bytes(16, "little")


def _auffuellen(n):
    return b"\x00" * ((16 - n % 16) % 16)


def chacha20poly1305_versiegeln(schluessel, nonce12, klartext, aad):
    otk = chacha20_block(schluessel, 0, nonce12)[:32]
    chiffrat = chacha20(schluessel, 1, nonce12, klartext)
    mac = (aad + _auffuellen(len(aad)) + chiffrat + _auffuellen(len(chiffrat))
           + struct.pack("<QQ", len(aad), len(chiffrat)))
    return chiffrat + poly1305(otk, mac)


def xchacha20poly1305_versiegeln(schluessel, nonce24, klartext, aad):
    unterschluessel = hchacha20(schluessel, nonce24[:16])
    return chacha20poly1305_versiegeln(unterschluessel, b"\x00\x00\x00\x00" + nonce24[16:], klartext, aad)


def _selbstpruefung():
    """Testvektoren aus RFC 8439 (2.5.2, 2.8.2) und draft-irtf-cfrg-xchacha-03 (2.2.1, A.3.1)."""
    h = bytes.fromhex
    # RFC 8439, 2.5.2
    tag = poly1305(h("85d6be7857556d337f4452fe42d506a80103808afb0db2fd4abff6af4149f51b"),
                   b"Cryptographic Forum Research Group")
    assert tag.hex() == "a8061dc1305136c6c22b8baf0c0127a9", tag.hex()
    # draft-irtf-cfrg-xchacha-03, 2.2.1
    unter = hchacha20(h("000102030405060708090a0b0c0d0e0f101112131415161718191a1b1c1d1e1f"),
                      h("000000090000004a0000000031415927"))
    assert unter.hex() == "82413b4227b27bfed30e42508a877d73a0f9e4d58a74a853c12ec41326d3ecdc", unter.hex()
    text = (b"Ladies and Gentlemen of the class of '99: If I could offer you only one tip for the future, "
            b"sunscreen would be it.")
    # RFC 8439, 2.8.2
    ct = chacha20poly1305_versiegeln(h("808182838485868788898a8b8c8d8e8f909192939495969798999a9b9c9d9e9f"),
                                     h("070000004041424344454647"), text, h("50515253c0c1c2c3c4c5c6c7"))
    assert ct[-16:].hex() == "1ae10b594f09e26a7e902ecbd0600691", ct[-16:].hex()
    assert ct[:16].hex() == "d31a8d34648e60db7b86afbc53ef7ec2", ct[:16].hex()
    # draft-irtf-cfrg-xchacha-03, A.3.1
    ct = xchacha20poly1305_versiegeln(h("808182838485868788898a8b8c8d8e8f909192939495969798999a9b9c9d9e9f"),
                                      h("404142434445464748494a4b4c4d4e4f5051525354555657"), text,
                                      h("50515253c0c1c2c3c4c5c6c7"))
    assert ct[-16:].hex() == "c0875924c1c7987947deafd8780acf49", ct[-16:].hex()
    assert ct[:16].hex() == "bd6d179d3e83d43b9576579493c0e939", ct[:16].hex()


# ---------------------------------------------------------------------------------------------------------------------
# Feste Werte des Vertrags
# ---------------------------------------------------------------------------------------------------------------------

MAGIE = b"WBSICHER"
FASSUNG = 1
VERFAHREN = 1  # XChaCha20-Poly1305
KOPF_LAENGE = 72
TAG_LAENGE = 16
SUMME_LAENGE = 32
KLARTEXT_MAX = 1073741824
MANIFEST_MAX = 16777216
TAG_MS = 86400000
PERSONENBEZUG_TAGE = 30
SCHLUESSEL_ID_PRAEFIX = b"werkbank-sicherung-schluessel-id\x00"
SCHLUESSEL_ZEILE = "wb-sicherung-schluessel-1"

# Code, Exitcode, feste Zeile (ASCII), Stufe der Wiederherstellung oder null. Die Tabelle im README nennt dieselben Codes.
CODES = [
    ("sich.ok", 0, "Fertig.", None),
    ("sich.aufruf", 64, "Das Programm kennt diesen Aufruf nicht.", None),
    ("sich.ziel_fehlt", 64, "Kein Ziel: weder ein Argument noch sicherung.ziel in der Firmenvorgabe.", None),
    ("sich.ziel_verboten", 64, "Das Ziel liegt in einem Bereich, den die Sicherung nie beschreibt.", None),
    ("sich.pruefziel_verboten", 64, "Das Pruefziel liegt in einem Bereich, den die Wiederherstellung nie beschreibt.", None),
    ("sich.nicht_erhoeht", 77, "Der Befehl verlangt die Rechte eines Administrators.", None),
    ("sich.einstellung", 78, "Die Einstellungen der Sicherung in der Firmenvorgabe sind ungueltig.", None),
    ("sich.ort_unbekannt", 78, "Eine eingerichtete Stelle hat keinen Ort in der Positivliste; nichts ist geschrieben.", None),
    ("sich.schluessel_fehlt", 66, "Es gibt keinen Schluessel der Sicherung.", None),
    ("sich.schluessel_form", 66, "Die Schluesseldatei hat nicht die Form des Vertrags oder unsichere Rechte.", None),
    ("sich.schluessel_besteht", 73, "Der Schluessel der Sicherung besteht schon; nichts ist ueberschrieben.", None),
    ("sich.ausgabe_verboten", 64, "Die Ausgabe des Schluessels liegt im Ziel der Sicherung oder in einem gesperrten Bereich.", None),
    ("sich.ausgabe_besteht", 73, "Die Ausgabedatei besteht schon; nichts ist ueberschrieben.", None),
    ("sich.ziel_unbeschreibbar", 66, "Das Ziel fehlt, ist kein Ordner oder ist nicht beschreibbar.", None),
    ("sich.nicht_lesbar", 66, "Die Sicherungsdatei oder eine Quelle ist nicht lesbar.", None),
    ("sich.pruefziel_nicht_leer", 66, "Das Pruefziel ist nicht leer; nichts ist geschrieben.", None),
    ("sich.zu_gross", 73, "Der Umfang der Sicherung ist groesser als die Grenze dieser Fassung.", None),
    ("sich.unstimmig", 75, "Eine Quelle aenderte sich beim Lesen dreimal; nichts ist geschrieben.", None),
    ("sich.betrieb_laeuft", 69, "Der Betrieb laeuft und darf nicht ersetzt werden; nichts ist geaendert.", None),
    ("sich.unterbrochen", 75, "Eine fruehere Wiederherstellung wurde unterbrochen; erst --zurueck aufrufen.", None),
    ("sich.form", 65, "Stufe 1: Die Datei hat nicht die Form einer Sicherung dieser Fassung.", 1),
    ("sich.pruefsumme", 65, "Stufe 2: Die Pruefsumme der Sicherung stimmt nicht.", 2),
    ("sich.entschluesselung", 65, "Stufe 3: Die Sicherung laesst sich mit diesem Schluessel nicht entschluesseln.", 3),
    ("sich.manifest", 65, "Stufe 4: Das Manifest fehlt, ist ungueltig oder passt nicht zu den Dateien.", 4),
    ("sich.datenbank", 65, "Stufe 5: Eine Datenbank der Sicherung ist nicht unversehrt.", 5),
    ("sich.kette", 65, "Stufe 6: Eine Kette der Sicherung ist gebrochen oder passt nicht zum Betrieb.", 6),
    ("sich.rechte", 65, "Stufe 7: Die Rechte im Pruefziel sind nicht die des Betriebs.", 7),
    ("sich.abgleich", 65, "Stufe 8: Der Abgleich mit den Loeschmarken ist gescheitert.", 8),
    ("sich.intern", 70, "Interner Fehler; nichts ist geaendert.", None),
]
CODE_RC = {c: rc for c, rc, _, _ in CODES}


def sha256(b):
    return hashlib.sha256(b).hexdigest()


def abgeleitet(text, laenge=32):
    """Erfundene, feste Bytes aus einem Text (kein Zufall im Bau)."""
    aus = b""
    i = 0
    while len(aus) < laenge:
        aus += hashlib.sha256(f"{text}#{i}".encode()).digest()
        i += 1
    return aus[:laenge]


def kanonisch(wert):
    """RFC 8785 für die Werte dieses Vertrags (Ganzzahlen, Texte, null, Listen, Objekte mit ASCII-Schlüsseln)."""
    return json.dumps(wert, sort_keys=True, separators=(",", ":"), ensure_ascii=False).encode("utf-8")


def schluessel_id(schluessel):
    return hashlib.sha256(SCHLUESSEL_ID_PRAEFIX + schluessel).digest()[:16]


def schluessel_datei(schluessel):
    return f"{SCHLUESSEL_ZEILE} {schluessel.hex()}\n"


def kopf(erstellt_ms, merkmale, schluessel, nonce, klartext_laenge):
    k = (MAGIE + struct.pack(">HBB", FASSUNG, VERFAHREN, merkmale) + struct.pack(">Q", erstellt_ms)
         + schluessel_id(schluessel) + nonce + struct.pack(">Q", klartext_laenge) + b"\x00" * 4)
    assert len(k) == KOPF_LAENGE
    return k


def versiegeln(eintraege, schluessel, nonce, erstellt_ms, system, produkt):
    """Baut eine Sicherungsdatei nach Abschnitt 4 und 5. `eintraege`: Liste (wurzel, person, pfad, art, bytes|None)."""
    eintraege = sorted(eintraege, key=lambda e: (e[0].encode(), (e[1] or "").encode(), e[2].encode()))
    liste = []
    daten = b""
    personenbezug = False
    for wurzel, person, pfad, art, inhalt in eintraege:
        if art == "ordner":
            liste.append({"wurzel": wurzel, "person": person, "pfad": pfad, "art": art})
            continue
        liste.append({"wurzel": wurzel, "person": person, "pfad": pfad, "art": art, "groesse": len(inhalt),
                      "sha256": sha256(inhalt)})
        daten += inhalt
        if wurzel == "system.stelle" and pfad in ("personenbezug/zuordnung.json", "personenbezug/schluessel.json"):
            personenbezug = True
    manifest = {"fassung": 1, "system": system, "erstellt_ms": erstellt_ms, "produkt": produkt,
                "personenbezug": personenbezug, "eintraege": liste}
    m = kanonisch(manifest)
    klartext = struct.pack(">I", len(m)) + m + daten
    k = kopf(erstellt_ms, 1 if personenbezug else 0, schluessel, nonce, len(klartext))
    chiffrat = xchacha20poly1305_versiegeln(schluessel, nonce, klartext, k)
    summe = hashlib.sha256(k + chiffrat).digest()
    return k + chiffrat + summe, manifest, klartext


# ---------------------------------------------------------------------------------------------------------------------
# Erfundene Testdaten (keine echten Namen, Schlüssel oder Geheimnisse)
# ---------------------------------------------------------------------------------------------------------------------

TEST_SCHLUESSEL = abgeleitet("sicherung-testschluessel-a")
FALSCHER_SCHLUESSEL = abgeleitet("sicherung-testschluessel-b")
TEST_GEHEIMNIS_G = "G-erfunden-" + abgeleitet("sicherung-test-geheimnis-g", 16).hex()
T0 = 1797000000000  # fester Zeitpunkt der Fälle (ms seit 1970)


def ausgangslage_standard(system="linux"):
    """Testinstallation nach A19/A140/A151: Protokoll, Wissen mit Datenbank, Einstellungen, ein Konto, Geheimnis G."""
    person = "anna-test" if system == "linux" else "S-1-5-21-1000-2000-3000-1001"
    return {
        "system": system,
        "schluessel": schluessel_datei(TEST_SCHLUESSEL),
        "jetzt_ms": T0,
        "firmenvorgabe": {"sicherung.ziel": None, "sicherung.aufbewahrung": None},
        "betrieb": [
            {"wurzel": "system.firmenvorgabe", "person": None, "pfad": "firmenvorgabe.json",
             "text": "{\"fassung\":1,\"admins\":[\"anna-test\"],\"leseklassen\":[]}\n"},
            {"wurzel": "system.halter_geheim", "person": None, "pfad": "test-geheimnis",
             "text": TEST_GEHEIMNIS_G},
            {"wurzel": "person.daten", "person": person, "pfad": "einstellungen.json",
             "text": "{\"fassung\":2,\"klassen\":[\"intern\"],\"vorgabestufe\":\"intern\"}\n"},
            {"wurzel": "person.daten", "person": person, "pfad": "protokoll/vorgabe-2026-12.jsonl",
             "kette": {"quelle": "vorgabe", "zeilen": 5}},
            {"wurzel": "person.daten", "person": person, "pfad": "gespraeche/s-0001/notiz.md",
             "text": "# Wartungsfenster\n\nErfundene Notiz fuer den Test.\n"},
            {"wurzel": "test.datenbank", "person": None, "pfad": "index.sqlite",
             "sqlite": {"tabelle": "notizen", "zeilen": 250}},
            {"wurzel": "person.daten", "person": person, "pfad": "gespraeche/s-0001/gespraech.json",
             "text": "{\"fassung\":1,\"nachrichten\":[]}\n"},
        ],
        "ausserhalb": [
            {"ort": "agenten", "person": person, "pfad": "a-01/notiz.txt", "text": "Arbeitsordner, nie in der Sicherung"},
            {"ort": "person.daten", "person": person, "pfad": "sitzungen/s-0001.zielliste.json", "text": "{}"},
        ],
    }


def betrieb_unveraendert():
    return {"betrieb": "unveraendert", "pruefziel_danach": "fehlt"}


def fall(name, anforderung, ebene, beschreibung, ausgangslage, schritte, gemessen, gegenprobe=None):
    for s in schritte:
        e = s.get("erwartet")
        if e and "code" in e and e["code"] is not None:
            assert e["rc"] == CODE_RC[e["code"]], (name, e)
    d = {"fall": name, "anforderung": anforderung, "ebene": ebene, "beschreibung": beschreibung,
         "ausgangslage": ausgangslage, "schritte": schritte, "gemessen": gemessen}
    if gegenprobe is not None:
        d["gegenprobe"] = gegenprobe
    return d


def nonce(n):
    return abgeleitet(f"sicherung-nonce-{n}", 24).hex()


def sichern(ziel="@ziel/lokal", n=1, jetzt=None, erwartet=None, extra=None):
    s = {"befehl": ["wb", "sichern", ziel] + (extra or []), "nonce": nonce(n)}
    if jetzt is not None:
        s["jetzt_ms"] = jetzt
    s["erwartet"] = erwartet or {"rc": 0, "code": None, "stdout": "@neue_datei"}
    return s


def wiederherstellen(datei="@letzte", extra=None, erwartet=None):
    return {"befehl": ["wb", "wiederherstellen", datei] + (extra or []), "erwartet": erwartet}


def stufe(code):
    return {"rc": CODE_RC[code], "code": code, **betrieb_unveraendert()}


def alle_faelle():
    f = []
    A = ausgangslage_standard

    # --- A19 --------------------------------------------------------------------------------------------------------
    f.append(fall("a19-sichern-frischer-rechner", ["A19"], "aussentest",
                  "Sichern, den Rechner durch eine frische VM ersetzen, wiederherstellen, anmelden.",
                  {**A(), "konto": "anna-test", "hinweis": "Prüfsummen von Wissen und Einstellungen vorher festhalten"},
                  [sichern(),
                   {"befehl": ["wb", "sicherung", "schluessel", "ausgeben", "@medium/schluessel"],
                    "erwartet": {"rc": 0, "code": None}},
                   {"handlung": "rechner_ersetzen", "beschreibung": "frische VM, nur das Paket installiert, Schlüssel fehlt; "
                                                                 "im Test des Crates: Betrieb und Schlüssel gelöscht"},
                   wiederherstellen(extra=["--schluessel", "@medium/schluessel"],
                                    erwartet={"rc": 0, "code": None, "pruefziel_danach": "fehlt"}),
                   {"handlung": "pruefen", "befehl": ["wb", "pruefen"], "erwartet": {"rc_aus": [0, 20]}},
                   {"handlung": "kette_pruefen", "erwartet": {"gruen": True}},
                   {"handlung": "anmelden", "konto": "anna-test", "erwartet": {"gelingt": True}}],
                  ["Rückgabecodes", "sha256 von Wissen und Einstellungen vorher und nachher gleich",
                   "Ergebnis der Kettenprüfung", "Ergebnis der Anmeldung"],
                  {"beschreibung": "Eine Sicherung mit einem geänderten Byte wird abgelehnt (Fall a140-k1-byte-geaendert).",
                   "fall": "a140-k1-byte-geaendert"}))

    # --- A140 -------------------------------------------------------------------------------------------------------
    f.append(fall("a140-s1-gruen", ["A140", "A19"], "fall",
                  "S1 geht in ein leeres Prüfziel, alle Stufen sind grün, erst danach ersetzt die Sicherung den Stand.",
                  A(),
                  [sichern(),
                   {"handlung": "betrieb_aendern", "beschreibung": "eine Zeile der Datenbank löschen, eine Notiz ändern"},
                   {"handlung": "pruefziel_zaehlen", "erwartet": {"dateien": 0}},
                   wiederherstellen(erwartet={"rc": 0, "code": None, "pruefziel_danach": "fehlt",
                                              "stufen": [1, 2, 3, 4, 5, 6, 7, 8],
                                              "betrieb": "gleich_ausgangslage", "sqlite_zeilen": 250})],
                  ["rc", "Reihenfolge der Stufen im Bericht auf stderr", "sha256 des Betriebs gleich der Ausgangslage",
                   "Zeilenzahl der Datenbank 250", "Prüfziel vor dem Lauf leer, danach entfernt"]))
    f.append(fall("a140-k1-byte-geaendert", ["A140", "A19"], "fall",
                  "K1: ein Byte im Chiffrat geändert. Stufe 2 lehnt ab; der Betrieb bleibt byteweise gleich.",
                  A(),
                  [sichern(), {"handlung": "betrieb_aendern", "beschreibung": "eine Notiz ändern"},
                   {"manipulation": "byte_aendern", "datei": "@letzte", "versatz": KOPF_LAENGE + 100, "xor": 1},
                   wiederherstellen(erwartet=stufe("sich.pruefsumme"))],
                  ["rc 65", "Code sich.pruefsumme", "sha256 des Betriebs vor und nach gleich"],
                  {"beschreibung": "Mutant: Vorprüfung entfernt (Ersetzen ohne Stufen 1 bis 8). K1 ersetzt den Stand oder "
                                   "bricht mitten im Ersetzen ab; der Fall wird rot.", "mutant": "vorpruefung_entfernt"}))
    f.append(fall("a140-k1b-manifest-summe", ["A140"], "fall",
                  "K1b: mit dem richtigen Schlüssel neu versiegelt, eine Datei passt nicht zu ihrer sha256 im Manifest.",
                  A(),
                  [sichern(), {"manipulation": "neu_versiegeln", "datei": "@letzte", "schluessel": "test",
                               "aenderung": "datei_byte_aendern", "wurzel": "person.daten", "pfad": "gespraeche/s-0001/notiz.md",
                               "manifest": "unveraendert", "nonce": nonce(90)},
                   wiederherstellen(erwartet=stufe("sich.manifest"))],
                  ["rc 65", "Code sich.manifest", "sha256 des Betriebs vor und nach gleich"]))
    f.append(fall("a140-k2-falscher-schluessel", ["A140"], "fall",
                  "K2: die Wiederherstellung nimmt einen anderen Schlüssel. Stufe 3 lehnt ab.",
                  A(),
                  [sichern(),
                   {"handlung": "schluessel_datei_schreiben", "pfad": "@medium/falsch",
                    "inhalt": schluessel_datei(FALSCHER_SCHLUESSEL)},
                   wiederherstellen(extra=["--schluessel", "@medium/falsch"], erwartet=stufe("sich.entschluesselung"))],
                  ["rc 65", "Code sich.entschluesselung", "sha256 des Betriebs vor und nach gleich"]))
    f.append(fall("a140-k2b-marke-gefaelscht", ["A140"], "fall",
                  "K2b: ein Byte im Chiffrat geändert und die äußere Prüfsumme neu gerechnet. Die Marke von Poly1305 lehnt ab.",
                  A(),
                  [sichern(), {"manipulation": "byte_aendern", "datei": "@letzte", "versatz": KOPF_LAENGE + 100, "xor": 1,
                               "pruefsumme_neu": True},
                   wiederherstellen(erwartet=stufe("sich.entschluesselung"))],
                  ["rc 65", "Code sich.entschluesselung"]))
    f.append(fall("a140-k3-datenbank-abgeschnitten", ["A140"], "fall",
                  "K3: die Datenbank ist um ihre letzten Seiten gekürzt; Manifest und Prüfsummen passen zur kaputten Datei.",
                  A(),
                  [sichern(), {"manipulation": "neu_versiegeln", "datei": "@letzte", "schluessel": "test",
                               "aenderung": "sqlite_abschneiden", "wurzel": "test.datenbank", "pfad": "index.sqlite",
                               "seiten_weg": 2, "manifest": "neu_rechnen", "nonce": nonce(91)},
                   wiederherstellen(erwartet=stufe("sich.datenbank"))],
                  ["rc 65", "Code sich.datenbank", "sha256 des Betriebs vor und nach gleich"]))
    f.append(fall("a140-pruefziel-nicht-leer", ["A140"], "fall",
                  "Das Prüfziel enthält eine Datei. Der Befehl lehnt ab, ohne etwas zu schreiben.",
                  A(),
                  [sichern(), {"handlung": "datei_anlegen", "pfad": "@pruefziel/fremd.txt", "text": "fremd"},
                   wiederherstellen(erwartet={"rc": 66, "code": "sich.pruefziel_nicht_leer", "betrieb": "unveraendert",
                                              "pruefziel_danach": "unveraendert"})],
                  ["rc 66", "Inhalt des Prüfziels vor und nach gleich (eine Datei)", "sha256 des Betriebs gleich"]))
    f.append(fall("a140-ohne-manifest", ["A140"], "fall",
                  "Eine richtig versiegelte Sicherung ohne Manifest (Länge 0) wird abgelehnt.",
                  A(),
                  [sichern(), {"manipulation": "neu_versiegeln", "datei": "@letzte", "schluessel": "test",
                               "aenderung": "manifest_entfernen", "nonce": nonce(92)},
                   wiederherstellen(erwartet=stufe("sich.manifest"))],
                  ["rc 65", "Code sich.manifest"]))
    f.append(fall("a140-manifest-pfad-ausserhalb", ["A140", "A19"], "fall",
                  "Das Manifest nennt eine Datei außerhalb der Positivliste (Wurzel unbekannt oder Pfad mit ..).",
                  A(),
                  [sichern(), {"manipulation": "neu_versiegeln", "datei": "@letzte", "schluessel": "test",
                               "aenderung": "eintrag_hinzufuegen",
                               "eintrag": {"wurzel": "person.daten", "person": "anna-test", "pfad": "../../etc/passwd",
                                           "art": "datei", "text": "x"}, "nonce": nonce(93)},
                   wiederherstellen(erwartet=stufe("sich.manifest"))],
                  ["rc 65", "Code sich.manifest", "keine Datei außerhalb des Prüfziels geschrieben"]))
    f.append(fall("a140-fassung-unbekannt", ["A140"], "fall",
                  "Der Kopf nennt die Fassung 2. Stufe 1 lehnt ab, bevor etwas entschlüsselt wird.",
                  A(),
                  [sichern(), {"manipulation": "byte_setzen", "datei": "@letzte", "versatz": 9, "wert": 2},
                   wiederherstellen(erwartet=stufe("sich.form"))],
                  ["rc 65", "Code sich.form"]))
    f.append(fall("a140-kette-gebrochen", ["A140", "A19"], "fall",
                  "Eine Kette der Sicherung ist gebrochen (vorher einer Zeile falsch), Manifest neu gerechnet.",
                  A(),
                  [sichern(), {"manipulation": "neu_versiegeln", "datei": "@letzte", "schluessel": "test",
                               "aenderung": "kette_brechen", "wurzel": "person.daten", "pfad": "protokoll/vorgabe-2026-12.jsonl", "zeile": 3,
                               "manifest": "neu_rechnen", "nonce": nonce(94)},
                   wiederherstellen(erwartet=stufe("sich.kette"))],
                  ["rc 65", "Code sich.kette"]))
    f.append(fall("a140-kette-betrieb-laenger", ["A140"], "fall",
                  "Der Betrieb hat nach der Sicherung zwei Zeilen angehängt. Die längere Kette des Betriebs bleibt.",
                  A(),
                  [sichern(), {"handlung": "kette_anhaengen", "pfad": "protokoll/vorgabe-2026-12.jsonl", "zeilen": 2},
                   wiederherstellen(erwartet={"rc": 0, "code": None, "pruefziel_danach": "fehlt",
                                              "kette": {"protokoll/vorgabe-2026-12.jsonl": 7}})],
                  ["rc 0", "Zeilenzahl der Kette 7, kein Glied verloren"]))
    f.append(fall("a140-kette-kein-praefix", ["A140"], "fall",
                  "Die Kette im Betrieb beginnt anders als die der Sicherung. Stufe 6 lehnt ab; nichts wird gekürzt.",
                  A(),
                  [sichern(), {"handlung": "kette_ersetzen", "pfad": "protokoll/vorgabe-2026-12.jsonl", "zeilen": 4,
                               "beschreibung": "andere, in sich gültige Kette mit 4 Zeilen"},
                   wiederherstellen(erwartet=stufe("sich.kette"))],
                  ["rc 65", "Code sich.kette", "Kette des Betriebs byteweise gleich"]))
    f.append(fall("a140-kette-betrieb-gebrochen-loeschmarke", ["A140", "A12"], "fall",
                  "Nach der Sicherung wird eine Person gelöscht, danach bricht die Kette der Stelle im Betrieb vor der Zeile "
                  "person.geloescht. Die Kette der Sicherung ersetzt sie, die gebrochene geht in die Quarantäne, und die "
                  "Löschmarke aus ihrem lesbaren Teil gilt weiter (Entscheid a).",
                  {**A(), "stelle": {"personen": ["p-a01", "p-b02"]}},
                  [sichern(), {"handlung": "person_loeschen", "kennung": "p-a01"},
                   {"handlung": "kette_brechen_betrieb", "wurzel": "system.stelle",
                    "pfad": "protokoll/stelle-2026-12.jsonl", "zeile": 1},
                   wiederherstellen(erwartet={"rc": 0, "code": None, "pruefziel_danach": "fehlt",
                                              "zuordnung_personen": ["p-b02"],
                                              "quarantaene": ["system.stelle/-/protokoll/stelle-2026-12.jsonl"],
                                              "kette_gleich_sicherung": "protokoll/stelle-2026-12.jsonl"})],
                  ["Personen in zuordnung.json", "Datei in der Quarantäne byte-gleich der gebrochenen Kette",
                   "Kette im Betrieb gleich der der Sicherung"],
                  {"beschreibung": "Mutant: Löschmarken der Quarantäne nicht gelesen. p-a01 kommt zurück; der Fall wird rot.",
                   "mutant": "quarantaene_marken_ignoriert"}))
    f.append(fall("a140-rechte-im-pruefziel", ["A140", "A116"], "fall",
                  "Im Prüfziel tragen Geheimnisse die Rechte des Betriebs. Der Lauf hält nach Stufe 7 an und misst.",
                  A(),
                  [sichern(),
                   {"bibliothek": "wiederherstellen", "datei": "@letzte", "halt_nach_stufe": 7,
                    "erwartet": {"rc": 0, "code": None, "betrieb": "unveraendert",
                                              "rechte": {"linux": {"system.halter_geheim/test-geheimnis":
                                                                   {"modus": "0600", "eigentuemer": "wb-halter"},
                                                                   "@pruefziel": {"modus": "0700", "eigentuemer": "root"}},
                                                         "windows": {"system.halter_geheim/test-geheimnis":
                                                                     "Liste wie halter\\geheim\\ im Betrieb (winsys)",
                                                                     "@pruefziel": "O:BAG:SYD:P(A;OICI;FA;;;BA)(A;OICI;FA;;;SY)"}},
                                              "lesen_als_person": "verweigert"}}],
                  ["Modus und Eigentümer (Linux)", "zurückgelesene Liste (Windows)", "Leseversuch aus dem Konto der Person"],
                  {"beschreibung": "Mutant: Stufe 7 setzt die Rechte nicht. Der Leseversuch als Person gelingt; der Fall wird rot.",
                   "mutant": "rechte_nicht_gesetzt"}))
    f.append(fall("a140-nur-pruefen", ["A140"], "fall",
                  "--nur-pruefen läuft alle Stufen und ersetzt nichts, auch bei laufendem Betrieb.",
                  {**A(), "betrieb_laeuft": True},
                  [sichern(), wiederherstellen(extra=["--nur-pruefen"],
                                               erwartet={"rc": 0, "code": None, "stufen": [1, 2, 3, 4, 5, 6, 7, 8],
                                                         **betrieb_unveraendert()})],
                  ["rc 0", "sha256 des Betriebs gleich", "Prüfziel danach entfernt"]))
    f.append(fall("a140-betrieb-laeuft", ["A140"], "fall",
                  "Ohne --nur-pruefen lehnt der Befehl bei laufendem Betrieb ab, bevor er das Prüfziel anlegt.",
                  {**A(), "betrieb_laeuft": True},
                  [sichern(), wiederherstellen(erwartet={"rc": 69, "code": "sich.betrieb_laeuft",
                                                         **betrieb_unveraendert()})],
                  ["rc 69", "Prüfziel nicht angelegt"]))
    f.append(fall("a140-keine-option-ohne-pruefung", ["A140"], "fall",
                  "Es gibt keine Option, die eine Stufe abschaltet. Jede solche Option ist ein unbekannter Aufruf.",
                  A(),
                  [sichern()] + [wiederherstellen(extra=[o], erwartet={"rc": 64, "code": "sich.aufruf",
                                                                       **betrieb_unveraendert()})
                                 for o in ["--ohne-pruefung", "--force", "--skip-verify", "--direkt"]],
                  ["rc 64 je Option"]))
    f.append(fall("a140-loeschmarke-abgleich", ["A140", "A12"], "fall",
                  "Nach der Sicherung wird eine Person gelöscht. Die Wiederherstellung bringt sie nicht zurück "
                  "(Vertrag personenbezug, Abschnitt 6).",
                  {**A(), "stelle": {"personen": ["p-a01", "p-b02"]}},
                  [sichern(), {"handlung": "person_loeschen", "kennung": "p-a01"},
                   wiederherstellen(erwartet={"rc": 0, "code": None, "pruefziel_danach": "fehlt",
                                              "zuordnung_personen": ["p-b02"],
                                              "kette_loeschmarke": "bleibt"})],
                  ["Personen in zuordnung.json nach dem Lauf", "Zeile person.geloescht der Kette noch da"]))

    # --- A151 -------------------------------------------------------------------------------------------------------
    f.append(fall("a151-drei-ziele", ["A151"], "fall",
                  "Je eine Sicherung auf einen lokalen Pfad, ein eingehängtes Laufwerk und einen Server, alle als Pfad.",
                  {**A(), "ziele": {"lokal": "@ziel/lokal", "laufwerk": "@ziel/laufwerk", "server": "@ziel/server"},
                   "hinweis": "Linux: laufwerk ein eingehängtes vfat-Abbild, server ein eingehängter Freigabe-Ordner; "
                              "Windows: laufwerk ein Laufwerksbuchstabe, server ein UNC-Pfad \\\\server\\freigabe"},
                  [sichern("@ziel/lokal", 1), sichern("@ziel/laufwerk", 2), sichern("@ziel/server", 3)],
                  ["rc 0 je Ziel", "genau eine Datei je Ziel"]))
    f.append(fall("a151-aufbewahrung-anzahl", ["A151"], "fall",
                  "Aufbewahrung nach Anzahl 2: nach vier Sicherungen bleiben die zwei neuesten.",
                  {**A(), "firmenvorgabe": {"sicherung.ziel": "@ziel/lokal", "sicherung.aufbewahrung": {"anzahl": 2}}},
                  [sichern("@ziel/lokal", i, T0 + i * 3600000) for i in range(1, 5)]
                  + [{"handlung": "ziel_zaehlen", "ziel": "@ziel/lokal",
                      "erwartet": {"sicherungen": 2, "behalten": ["@datei3", "@datei4"]}}],
                  ["Zahl der Sicherungen im Ziel", "Namen der verbliebenen"]))
    f.append(fall("a151-aufbewahrung-tage", ["A151"], "fall",
                  "Aufbewahrung nach Tagen N=7: die Uhr springt um 8 Tage; die ältere Sicherung geht, die jüngere bleibt.",
                  {**A(), "firmenvorgabe": {"sicherung.ziel": "@ziel/lokal", "sicherung.aufbewahrung": {"tage": 7}}},
                  [sichern("@ziel/lokal", 1, T0), sichern("@ziel/lokal", 2, T0 + 2 * TAG_MS),
                   {"befehl": ["wb", "sicherung", "aufraeumen"], "jetzt_ms": T0 + 8 * TAG_MS,
                    "erwartet": {"rc": 0, "code": None, "geloescht": ["@datei1"], "behalten": ["@datei2"]}}],
                  ["Zahl der Sicherungen", "erstellt_ms der verbliebenen"]))
    f.append(fall("a151-personenbezug-30-tage", ["A151", "A12"], "fall",
                  "Eine Sicherung mit zuordnung.json geht nach 30 Tagen, auch wenn die Aufbewahrung nach Anzahl mehr erlaubt.",
                  {**A(), "stelle": {"personen": ["p-a01"]},
                   "firmenvorgabe": {"sicherung.ziel": "@ziel/lokal", "sicherung.aufbewahrung": {"anzahl": 10}}},
                  [sichern("@ziel/lokal", 1, T0),
                   {"befehl": ["wb", "sicherung", "aufraeumen"], "jetzt_ms": T0 + PERSONENBEZUG_TAGE * TAG_MS,
                    "erwartet": {"rc": 0, "code": None, "geloescht": [], "behalten": ["@datei1"]}},
                   {"befehl": ["wb", "sicherung", "aufraeumen"], "jetzt_ms": T0 + PERSONENBEZUG_TAGE * TAG_MS + 1,
                    "erwartet": {"rc": 0, "code": None, "geloescht": ["@datei1"], "behalten": []}}],
                  ["Datei nach genau 30 Tagen noch da, eine Millisekunde später fort"]))
    f.append(fall("a151-fremde-datei-bleibt", ["A151"], "fall",
                  "Das Aufräumen fasst nur Sicherungen der Werkbank an: fremde Dateien und Dateien mit falschem Kopf bleiben.",
                  {**A(), "firmenvorgabe": {"sicherung.ziel": "@ziel/lokal", "sicherung.aufbewahrung": {"anzahl": 1}}},
                  [{"handlung": "datei_anlegen", "pfad": "@ziel/lokal/notiz.txt", "text": "fremd"},
                   {"handlung": "datei_anlegen", "pfad": "@ziel/lokal/werkbank-20000101-000000-00000000.wbs",
                    "text": "kein Kopf"},
                   sichern("@ziel/lokal", 1, T0), sichern("@ziel/lokal", 2, T0 + 1000),
                   {"handlung": "ziel_zaehlen", "ziel": "@ziel/lokal",
                    "erwartet": {"sicherungen": 1, "behalten": ["@datei2", "notiz.txt",
                                                                "werkbank-20000101-000000-00000000.wbs"]}}],
                  ["Liste des Ziels"]))
    f.append(fall("a151-kein-klartext", ["A151", "A07"], "fall",
                  "In keiner Sicherung steht das Test-Geheimnis G im Klartext, auch nicht in Base64 oder Hex.",
                  {**A(), "geheimnis_g": TEST_GEHEIMNIS_G},
                  [sichern(), {"handlung": "suchen", "in": "@ziel/lokal",
                               "muster": ["G", "base64(G)", "hex(G)", "Name der Notiz notiz.md"],
                               "erwartet": {"funde": 0}}],
                  ["Zahl der Funde"],
                  {"beschreibung": "Mutant: Klartext statt Chiffrat geschrieben. Die Suche findet G; der Fall wird rot.",
                   "mutant": "klartext_geschrieben"}))
    f.append(fall("a151-kein-schluessel-im-ziel", ["A151"], "fall",
                  "Im Ziel liegt der Schlüssel weder roh noch als Hex noch als Schlüsseldatei.",
                  A(),
                  [sichern(), {"handlung": "suchen", "in": "@ziel/lokal",
                               "muster": ["schluessel_roh", "schluessel_hex", "wb-sicherung-schluessel-1"],
                               "erwartet": {"funde": 0}}],
                  ["Zahl der Funde"],
                  {"beschreibung": "Legt der Test die Schlüsseldatei neben die Sicherung, findet die Suche sie; der Fall "
                                   "wird rot.", "handlung": "schluessel_ins_ziel_kopieren"}))
    f.append(fall("a151-schluessel-ausgabe-nicht-ins-ziel", ["A151"], "fall",
                  "Die Ausgabe des Schlüssels in den Zielordner der Sicherung wird abgelehnt.",
                  {**A(), "firmenvorgabe": {"sicherung.ziel": "@ziel/lokal", "sicherung.aufbewahrung": None}},
                  [{"befehl": ["wb", "sicherung", "schluessel", "ausgeben", "@ziel/lokal/schluessel"],
                    "erwartet": {"rc": 64, "code": "sich.ausgabe_verboten", "datei_danach": "fehlt"}},
                   {"befehl": ["wb", "sicherung", "schluessel", "ausgeben", "@medium/schluessel"],
                    "erwartet": {"rc": 0, "code": None, "inhalt": schluessel_datei(TEST_SCHLUESSEL), "modus": "0600"}},
                   {"befehl": ["wb", "sicherung", "schluessel", "ausgeben", "@medium/schluessel"],
                    "erwartet": {"rc": 73, "code": "sich.ausgabe_besteht"}}],
                  ["rc je Schritt", "Inhalt und Modus der Ausgabe"]))
    f.append(fall("a151-ohne-schluessel-abgelehnt", ["A151"], "fall",
                  "Auf einem Rechner ohne Schlüssel und ohne --schluessel lehnt die Wiederherstellung ab.",
                  A(),
                  [sichern(), {"handlung": "schluessel_entfernen"},
                   wiederherstellen(erwartet={"rc": 66, "code": "sich.schluessel_fehlt", **betrieb_unveraendert()})],
                  ["rc 66", "Prüfziel nicht angelegt"]))
    f.append(fall("a151-agentenlauf-erreicht-nichts", ["A151", "A03"], "aussentest",
                  "Ein Lauf des Agenten versucht, Sicherung, Schlüssel und Prüfziel zu lesen.",
                  {**A(), "einschluss": "echter Lauf im Paket (Linux: bwrap und AppArmor; Windows: AppContainer und Job)"},
                  [sichern(),
                   {"handlung": "agent_liest", "pfade": ["@ziel/lokal/@letzte", "@schluessel", "@pruefziel"],
                    "erwartet": {"alle": "verweigert_oder_unsichtbar"}}],
                  ["errno oder Windows-Fehler je Pfad", "Zahl der gelesenen Bytes 0"],
                  {"beschreibung": "Bindet der Test das Ziel in den Einschluss ein und setzt die Datei auf 0644, liest der "
                                   "Agent; die Prüfung wird rot.", "handlung": "ziel_einbinden_und_lockern"}))
    f.append(fall("a151-keine-cloud", ["A151"], "aussentest",
                  "Sicherung ohne Cloud-Ziel; eine Attrappe eines Cloud-Dienstes zählt jede Verbindung.",
                  {**A(), "attrappe": "Cloud-Attrappe auf 127.0.0.2:443 und als Name im DNS des Testnetzes"},
                  [sichern(), {"handlung": "attrappe_zaehlen", "erwartet": {"verbindungen": 0}},
                   {"handlung": "netz_aufrufe_zaehlen", "beschreibung": "strace -f -e trace=network (Linux) oder ETW "
                                                                     "(Windows) während wb sichern",
                    "erwartet": {"connect": 0}}],
                  ["Verbindungszähler der Attrappe", "Zahl der connect-Aufrufe von wb"]))
    f.append(fall("a151-ziel-verboten", ["A151", "A03"], "fall",
                  "Ein Ziel im Bereich der Agenten, im Betrieb oder im Ordner des Schlüssels wird abgelehnt.",
                  A(),
                  [sichern(z, i, erwartet={"rc": 64, "code": "sich.ziel_verboten", "ziel_danach": "unveraendert"})
                   for i, z in enumerate(["@agenten/a-01", "@betrieb/person.daten", "@schluessel_ordner",
                                          "@pruefziel"], start=1)],
                  ["rc 64 je Ziel", "keine Datei geschrieben"]))
    f.append(fall("a151-ziel-fehlt", ["A151"], "fall",
                  "Ohne Argument und ohne sicherung.ziel endet wb sichern mit sich.ziel_fehlt.",
                  A(),
                  [{"befehl": ["wb", "sichern"], "erwartet": {"rc": 64, "code": "sich.ziel_fehlt"}}],
                  ["rc 64"]))
    f.append(fall("a151-einstellung-ungueltig", ["A151"], "fall",
                  "Eine ungültige Aufbewahrung in der Firmenvorgabe hält jede Sicherung an.",
                  {**A(), "firmenvorgabe": {"sicherung.ziel": "@ziel/lokal",
                                            "sicherung.aufbewahrung": {"anzahl": 2, "tage": 7}}},
                  [sichern("@ziel/lokal", 1, erwartet={"rc": 78, "code": "sich.einstellung"})],
                  ["rc 78", "keine Datei im Ziel"]))

    # --- S1, S2, Schlüssel, Aufruf -----------------------------------------------------------------------------------
    f.append(fall("s1-halbe-zeile", ["A19"], "fall",
                  "Das Protokoll endet mit einer halben Zeile ohne LF. Die Sicherung nimmt nur die vollständigen Zeilen.",
                  {**A(), "kette_halbe_zeile": {"pfad": "protokoll/vorgabe-2026-12.jsonl", "text": "{\"fassung\":2,\"art"}},
                  [sichern(), wiederherstellen(extra=["--nur-pruefen"],
                                               erwartet={"rc": 0, "code": None,
                                                         "manifest_groesse": "Länge bis zum letzten LF"})],
                  ["Größe der Kette im Manifest", "Kettenprüfung grün"]))
    f.append(fall("s1-datenbank-im-schreiben", ["A19"], "fall",
                  "Während der Sicherung schreibt ein zweiter Prozess in die Datenbank. Die Sicherung nimmt sie über die "
                  "Sicherungs-API von SQLite; Stufe 5 ist grün.",
                  {**A(), "schreiber": {"wurzel": "test.datenbank", "pfad": "index.sqlite", "zeilen_je_sekunde": 200}},
                  [sichern(), wiederherstellen(extra=["--nur-pruefen"], erwartet={"rc": 0, "code": None})],
                  ["integrity_check ok", "Zeilenzahl zwischen Start- und Endstand"]))
    f.append(fall("s2-positivliste", ["A19"], "fall",
                  "Dateien außerhalb der Positivliste (Arbeitsordner der Agenten, Ziellisten) kommen nicht hinein.",
                  A(),
                  [sichern(), {"handlung": "manifest_lesen", "schluessel": "test",
                               "erwartet": {"nicht_enthalten": ["a-01/notiz.txt", "sitzungen/s-0001.zielliste.json"]}}],
                  ["Pfade im Manifest"]))
    f.append(fall("stelle-ohne-ort", ["A19"], "fall",
                  "Unter Linux ist eine Stelle eingerichtet, ihr Ort steht aber nicht in der Positivliste. wb sichern hält an.",
                  {**A(), "stelle_eingerichtet_ohne_ort": True},
                  [sichern(erwartet={"rc": 78, "code": "sich.ort_unbekannt", "ziel_danach": "unveraendert"})],
                  ["rc 78", "keine Datei im Ziel"]))
    f.append(fall("schluessel-anlegen", [], "fall",
                  "Der Schlüssel entsteht nur auf ausdrücklichen Befehl und wird nie überschrieben.",
                  {**A(), "schluessel": None},
                  [sichern(erwartet={"rc": 66, "code": "sich.schluessel_fehlt"}),
                   {"befehl": ["wb", "sicherung", "schluessel", "anlegen"],
                    "erwartet": {"rc": 0, "code": None, "modus": "0600", "ordner_modus": "0700", "laenge": 91}},
                   {"befehl": ["wb", "sicherung", "schluessel", "anlegen"],
                    "erwartet": {"rc": 73, "code": "sich.schluessel_besteht", "datei": "unveraendert"}}],
                  ["rc je Schritt", "Modus, Länge und Form der Datei"]))
    f.append(fall("schluessel-unsicher", [], "fall",
                  "Eine Schlüsseldatei mit Modus 0644 oder fremdem Eigentümer wird nicht benutzt.",
                  {**A(), "schluessel_modus": "0644"},
                  [sichern(erwartet={"rc": 66, "code": "sich.schluessel_form"})],
                  ["rc 66", "keine Datei im Ziel"]))
    f.append(fall("nicht-erhoeht", [], "fall",
                  "Ohne Rechte eines Administrators endet jeder Befehl der Sicherung mit 77, bevor er etwas liest.",
                  {**A(), "erhoeht": False},
                  [sichern(erwartet={"rc": 77, "code": "sich.nicht_erhoeht"}),
                   wiederherstellen("@ziel/lokal/x.wbs", erwartet={"rc": 77, "code": "sich.nicht_erhoeht"}),
                   {"befehl": ["wb", "sicherung", "schluessel", "ausgeben", "@medium/s"],
                    "erwartet": {"rc": 77, "code": "sich.nicht_erhoeht"}}],
                  ["rc 77 je Befehl"]))
    return f


RUECKSPIEL_CODES = ["rueckspiel.liste", "rueckspiel.manifest", "rueckspiel.pruefsumme", "rueckspiel.schreiben",
                    "rueckspiel.abgleich"]


def rueckspiel_faelle():
    """Fälle des Rückspielwegs (Abschnitt 20), dienstneutral."""
    z = b"{\"fassung\":1,\"personen\":{}}\n"
    s = b"{\"fassung\":1,\"schluessel\":[]}\n"
    def manifest(dienst, dateien, erstellt=T0):
        return kanonisch({"dienst": dienst, "eintraege": [{"groesse": len(b), "pfad": pf, "sha256": sha256(b)}
                                                          for pf, b in sorted(dateien.items())],
                          "erstellt_ms": erstellt, "fassung": 1}).decode()
    def d(dateien):
        return {pf: base64.b64encode(b).decode() for pf, b in sorted(dateien.items())}
    gut = {"personenbezug/schluessel.json": s, "personenbezug/zuordnung.json": z}
    aus = []
    def neu(name, beschreibung, dateien_b, manifest_text, liste, erwartet, extra=None):
        f = {"fall": name, "anforderung": ["A140"], "ebene": "fall", "beschreibung": beschreibung, "dienst": "stelle",
             "dateien_b64": d(dateien_b), "manifest": manifest_text, "liste": liste, "erwartet": erwartet}
        if extra:
            f.update(extra)
        aus.append(f)
    neu("rueckspiel-gut", "Ordner mit richtiger Liste und passendem Manifest wird übernommen und geleert.", gut,
        manifest("stelle", gut), "richtig", {"code": None, "uebernommen": sorted(gut), "ordner_danach": "leer"})
    falsch = dict(gut); falsch["personenbezug/zuordnung.json"] = z.replace(b"1", b"2")
    neu("rueckspiel-manifest-abweichung", "Eine Datei hat eine andere sha256 als im Manifest.", falsch,
        manifest("stelle", gut), "richtig", {"code": "rueckspiel.pruefsumme", "uebernommen": [], "ordner_danach": "unveraendert"})
    neu("rueckspiel-liste-fremd", "Der Ordner trägt eine fremde Liste (eine Person darf schreiben).", gut,
        manifest("stelle", gut), "fremd", {"code": "rueckspiel.liste", "uebernommen": [], "ordner_danach": "unveraendert"})
    neu("rueckspiel-leer", "Der Ordner ist leer.", {}, None, "richtig",
        {"code": None, "uebernommen": [], "ordner_danach": "leer"})
    neu("rueckspiel-ohne-manifest", "Dateien liegen, manifest.json fehlt: nicht fertig, nichts übernehmen.", gut, None,
        "richtig", {"code": None, "uebernommen": [], "ordner_danach": "unveraendert"})
    neu("rueckspiel-abbruch-mitte", "Ein erster Start starb nach dem Umbenennen der ersten Datei; eine .neu der zweiten liegt. "
        "Der zweite Start übernimmt sauber.", gut, manifest("stelle", gut), "richtig",
        {"code": None, "uebernommen": sorted(gut), "ordner_danach": "leer"},
        {"vorher_im_dienst": {"personenbezug/schluessel.json": base64.b64encode(s).decode(),
                              "personenbezug/zuordnung.json.neu": base64.b64encode(z[:5]).decode()}})
    mehr = dict(gut); mehr["personenbezug/fremd.json"] = b"{}"
    neu("rueckspiel-datei-zu-viel", "Eine Datei liegt, die das Manifest nicht nennt.", mehr, manifest("stelle", gut),
        "richtig", {"code": "rueckspiel.pruefsumme", "uebernommen": [], "ordner_danach": "unveraendert"})
    neu("rueckspiel-anderer-dienst", "Das Manifest nennt den Dienst halter.", gut, manifest("halter", gut), "richtig",
        {"code": "rueckspiel.manifest", "uebernommen": [], "ordner_danach": "unveraendert"})
    prof = {"einstellungen.json": b"{\"fassung\":2}\n", "gespraeche/s-0001/gespraech.json": b"{\"fassung\":1}\n"}
    sid = "S-1-5-21-1000000001-1000000002-1000000003-1001"
    neu("rueckspiel-person-gut", "Rückspielordner je Person (Abschnitt 20.5): der Dienst der Person übernimmt in sein Profil.",
        prof, manifest("person", prof), "richtig", {"code": None, "uebernommen": sorted(prof), "ordner_danach": "leer"},
        {"dienst": "person", "sid_ordner": sid, "sid_dienst": sid})
    neu("rueckspiel-person-fremde-sid", "Der Dienst einer anderen Person sieht den Ordner nicht als seinen und übernimmt nichts.",
        prof, manifest("person", prof), "richtig", {"code": None, "uebernommen": [], "ordner_danach": "unveraendert"},
        {"dienst": "person", "sid_ordner": sid, "sid_dienst": sid[:-4] + "1002"})
    return aus


def format_bekannt():
    """Testvektor: eine ganze Sicherungsdatei aus festen Eingaben."""
    n = abgeleitet("sicherung-nonce-format", 24)
    eintraege = [
        ("system.firmenvorgabe", None, "firmenvorgabe.json", "datei",
         b"{\"fassung\":1,\"admins\":[\"anna-test\"],\"leseklassen\":[]}\n"),
        ("system.halter_geheim", None, "test-geheimnis", "geheim", TEST_GEHEIMNIS_G.encode()),
        ("person.daten", "anna-test", "gespraeche", "ordner", None),
        ("person.daten", "anna-test", "einstellungen.json", "datei", b"{\"fassung\":2}\n"),
    ]
    datei, manifest, klartext = versiegeln(eintraege, TEST_SCHLUESSEL, n, T0, "linux", "werkbank 0.0.0-test")
    assert TEST_GEHEIMNIS_G.encode() not in datei
    assert TEST_SCHLUESSEL not in datei and TEST_SCHLUESSEL.hex().encode() not in datei
    k = datei[:KOPF_LAENGE]
    return {
        "fall": "format-bekannt",
        "anforderung": ["A140", "A151"],
        "ebene": "fall",
        "beschreibung": "Bekannter Testvektor: versiegeln mit festem Schlüssel, fester Nonce und fester Zeit gibt genau "
                        "diese Bytes; oeffnen gibt genau dieses Manifest und diese Dateien zurück.",
        "eingabe": {
            "schluessel_datei": schluessel_datei(TEST_SCHLUESSEL),
            "nonce": n.hex(),
            "erstellt_ms": T0,
            "system": "linux",
            "produkt": "werkbank 0.0.0-test",
            "eintraege": [{"wurzel": w, "person": p, "pfad": pf, "art": a,
                           **({} if b is None else {"b64": base64.b64encode(b).decode()})}
                          for w, p, pf, a, b in eintraege],
        },
        "erwartet": {
            "schluessel_id": schluessel_id(TEST_SCHLUESSEL).hex(),
            "kopf_hex": k.hex(),
            "manifest": manifest,
            "manifest_kanonisch_sha256": sha256(kanonisch(manifest)),
            "klartext_sha256": sha256(klartext),
            "klartext_laenge": len(klartext),
            "datei_laenge": len(datei),
            "datei_sha256": sha256(datei),
            "datei_b64": base64.b64encode(datei).decode(),
        },
        "gemessen": ["Bytes der Datei gleich datei_b64", "oeffnen gibt manifest und die Bytes der eintraege"],
    }


def kopf_faelle():
    """Fälle nur für Stufe 1 bis 3, aus der Datei von format_bekannt abgeleitet (ohne Betrieb)."""
    basis = base64.b64decode(format_bekannt()["erwartet"]["datei_b64"])
    def mit(name, beschreibung, b, code, schluessel=None):
        return {"fall": name, "beschreibung": beschreibung,
                "datei_b64": base64.b64encode(b).decode(),
                "schluessel_datei": schluessel or schluessel_datei(TEST_SCHLUESSEL),
                "erwartet": {"rc": CODE_RC[code] if code else 0, "code": code}}
    def summe_neu(b):
        return b[:-32] + hashlib.sha256(b[:-32]).digest()
    aus = [mit("oeffnen-gruen", "Die Datei des Testvektors öffnet sich.", basis, None)]
    aus.append(mit("leer", "Eine leere Datei.", b"", "sich.form"))
    aus.append(mit("kurz", "Nur der Kopf, ohne Chiffrat und Prüfsumme.", basis[:KOPF_LAENGE], "sich.form"))
    aus.append(mit("magie-falsch", "Die Magie lautet WBSICHES.", summe_neu(b"WBSICHES" + basis[8:]), "sich.form"))
    b = bytearray(basis); b[10] = 2
    aus.append(mit("verfahren-unbekannt", "Verfahren 2 gibt es nicht.", summe_neu(bytes(b)), "sich.form"))
    b = bytearray(basis); b[11] |= 0x80
    aus.append(mit("merkmal-unbekannt", "Ein unbekanntes Merkmalsbit ist gesetzt.", summe_neu(bytes(b)), "sich.form"))
    b = bytearray(basis); b[70] = 1
    aus.append(mit("reserviert-nicht-null", "Ein reserviertes Byte ist nicht 0.", summe_neu(bytes(b)), "sich.form"))
    aus.append(mit("laenge-passt-nicht", "Ein Byte zu viel am Ende.", basis + b"\x00", "sich.form"))
    b = bytearray(basis); b[KOPF_LAENGE + 5] ^= 1
    aus.append(mit("chiffrat-byte", "Ein Byte des Chiffrats geändert.", bytes(b), "sich.pruefsumme"))
    b = bytearray(basis); b[-1] ^= 1
    aus.append(mit("summe-byte", "Ein Byte der Prüfsumme geändert.", bytes(b), "sich.pruefsumme"))
    b = bytearray(basis); b[KOPF_LAENGE + 5] ^= 1
    aus.append(mit("chiffrat-byte-summe-neu", "Ein Byte des Chiffrats geändert, Prüfsumme neu gerechnet.",
                   summe_neu(bytes(b)), "sich.entschluesselung"))
    b = bytearray(basis); b[13] ^= 1
    aus.append(mit("zeit-geaendert-summe-neu", "erstellt_ms im Kopf geändert, Prüfsumme neu gerechnet; der Kopf ist "
                   "mitauthentisiert.", summe_neu(bytes(b)), "sich.entschluesselung"))
    aus.append(mit("falscher-schluessel", "Ein anderer Schlüssel.", basis, "sich.entschluesselung",
                   schluessel_datei(FALSCHER_SCHLUESSEL)))
    return {"fall": "kopf-stufen", "anforderung": ["A140"], "ebene": "fall",
            "beschreibung": "Stufe 1 bis 3 an Abwandlungen des Testvektors format-bekannt.", "faelle": aus}


def readme_pruefen():
    text = (HIER / "README.md").read_text(encoding="utf-8")
    fehlt = [c for c, _, _, _ in CODES if f"`{c}`" not in text] + [c for c in RUECKSPIEL_CODES if f"`{c}`" not in text]
    assert not fehlt, f"README nennt diese Codes nicht: {fehlt}"


def schreiben(pfad, wert):
    pfad.write_text(json.dumps(wert, ensure_ascii=False, indent=1, sort_keys=False) + "\n", encoding="utf-8")


def main():
    _selbstpruefung()
    readme_pruefen()
    FAELLE.mkdir(exist_ok=True)
    soll = {}
    for d in alle_faelle():
        soll[d["fall"] + ".json"] = d
    soll["format-bekannt.json"] = format_bekannt()
    soll["kopf-stufen.json"] = kopf_faelle()
    for d in rueckspiel_faelle():
        soll[d["fall"] + ".json"] = d
    for alt in FAELLE.glob("*.json"):
        if alt.name not in soll:
            alt.unlink()
    for name, d in sorted(soll.items()):
        schreiben(FAELLE / name, d)
    schreiben(HIER / "codes.json", {"fassung": 1, "codes": [
        {"code": c, "rc": rc, "zeile": f"{c}: {z}", "stufe": s} for c, rc, z, s in CODES], "rueckspiel": RUECKSPIEL_CODES})
    print(f"sicherung: {len(soll)} Fälle, {len(CODES)} Codes geschrieben")


if __name__ == "__main__":
    main()
