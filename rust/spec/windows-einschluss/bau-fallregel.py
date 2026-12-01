#!/usr/bin/env python3
"""Erzeugt fallregel.txt, den Testvektor zum Ordner-Schlüssel (README, Nachtrag 30.11.2026).

Aufruf: python3 -I rust/spec/windows-einschluss/bau-fallregel.py
Je Zeile ein Objekt: {"pfad": "<Endpfad>", "schluessel": "<64 kleine Hex>"} oder {"pfad": "…", "erwartet": "abgelehnt"}.
Der Schlüssel ist SHA-256 über die UTF-16LE-Bytes der genauen Zeichenfolge des Pfads, ohne jede Umwandlung der
Schreibung. Zeichen außerhalb von ASCII stehen in der Datei als \\uXXXX (außerhalb der BMP als Ersatzpaar).
Abgelehnt wird nur über die Pfadform (Regel „Windows-Pfad“ im Vertrag). pruefen.py rechnet jede Zeile neu.
"""
import hashlib
import json
from pathlib import Path

HIER = Path(__file__).resolve().parent

# (Pfad, Hinweis). Der Hinweis steht nicht in der Datei; er erklärt hier, wozu die Zeile da ist.
MIT_SCHLUESSEL = [
    ("C:\\Users\\beispiel\\Projekt", "Schreibung der Platte, Großbuchstabe"),
    ("C:\\Users\\beispiel\\projekt", "dieselben Buchstaben klein: anderer Schlüssel als Projekt"),
    ("c:\\users\\BEISPIEL\\projekt", "andere Schreibung: kein Endpfad, aber ein eigener Schlüssel"),
    ("C:\\Users\\beispiel\\k", "k"),
    ("C:\\Users\\beispiel\\\u212a", "KELVIN SIGN: anderer Ordner als k, anderer Schlüssel"),
    ("C:\\Users\\beispiel\\K", "K"),
    ("C:\\Users\\beispiel\\Stra\u00dfe", "ß ist erlaubt"),
    ("C:\\Users\\Wei\u00df", "Profilordner mit ß"),
    ("C:\\Users\\beispiel\\\u00dcbung", "Ü"),
    ("C:\\Users\\beispiel\\\u00fcbung", "ü: anderer Schlüssel als Ü"),
    ("C:\\Users\\beispiel\\\u0131", "ı ist erlaubt"),
    ("C:\\Users\\beispiel\\\u0130", "İ ist erlaubt"),
    ("C:\\Users\\beispiel\\\u03c2", "ς ist erlaubt"),
    ("C:\\Users\\beispiel\\\u03a3", "Σ"),
    ("C:\\Users\\beispiel\\\u03c3", "σ: anderer Schlüssel als Σ und ς"),
    ("C:\\Users\\beispiel\\\u0391\u03a3", "Σ am Wortende, ohne Umwandlung"),
    ("C:\\Users\\beispiel\\\u0391\u03c2", "ς am Wortende"),
    ("C:\\Users\\beispiel\\\u9879\u76ee", "CJK-Name"),
    ("C:\\Users\\beispiel\\\U00010400", "DESERET CAPITAL LETTER LONG I, außerhalb der BMP"),
    ("C:\\Users\\beispiel\\\U00010428", "DESERET SMALL LETTER LONG I: anderer Schlüssel"),
    ("C:\\Users\\beispiel\\\U0001f600", "Zeichen ohne Fall, außerhalb der BMP"),
    ("D:\\Projekte\\beispiel-1", "anderes Laufwerk, Bindestrich"),
]

ABGELEHNT = [
    ("C:\\Users\\beispiel\\Pro:jekt", "Doppelpunkt in einem Segment"),
    ("\\\\?\\C:\\Users\\beispiel\\Projekt", "Gerätepfad"),
    ("C:\\Users\\beispiel\\Projekt\\", "leeres Segment am Ende"),
    ("C:\\Users\\beispiel\\Projekt.", "Segment endet auf Punkt"),
    ("C:\\Users\\beispiel\\Projekt ", "Segment endet auf Leerzeichen"),
    ("C:\\Users\\beispiel\\nul.txt", "Gerätename mit Endung"),
    ("C:\\Users\\beispiel\\a*b", "Stern"),
    ("C:\\Users\\beispiel\\a\u0001b", "Steuerzeichen"),
    ("C:\\", "Laufwerkswurzel allein"),
    ("\\\\server\\freigabe\\ordner", "UNC-Pfad"),
    ("C:\\Users\\beispiel\\COM\u00b9", "Gerätename mit hochgestellter Ziffer (Nachtrag „eine Stelle der Pfadregel“)"),
    ("C:\\Users\\beispiel\\lpt\u00b3.txt", "Gerätename mit hochgestellter Ziffer und Endung, klein"),
    ("C:\\Users\\beispiel\\LPT\u00b2", "LPT mit hochgestellter Zwei"),
    ("C:\\Users\\beispiel\\a\u0085b", "C1-Steuerzeichen (U+0085)"),
    ("C:\\Users\\beispiel\\CONIN$", "Konsolengerät (Nachtrag „Konsolengeräte“)"),
    ("C:\\Users\\beispiel\\conout$.txt", "Konsolengerät mit Endung, klein"),
]


def schluessel(pfad):
    return hashlib.sha256(pfad.encode("utf-16-le")).hexdigest()


def zeile(obj):
    return json.dumps(obj, ensure_ascii=True, separators=(", ", ": ")) + "\n"


def main():
    aus = []
    for pfad, _ in MIT_SCHLUESSEL:
        aus.append(zeile({"pfad": pfad, "schluessel": schluessel(pfad)}))
    for pfad, _ in ABGELEHNT:
        aus.append(zeile({"pfad": pfad, "erwartet": "abgelehnt"}))
    (HIER / "fallregel.txt").write_bytes("".join(aus).encode("ascii"))
    print(f"fallregel.txt: {len(aus)} Zeilen")


if __name__ == "__main__":
    main()
