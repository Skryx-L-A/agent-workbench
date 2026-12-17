"""wb_register -- der eine Leser fuer Claudes Sitzungsregister ~/.claude/sessions.

WOZU (14.12.2026, gemessen am Mac um 20:36 bei voller Platte): Claude Code schrieb
sessions/<pid>.json kuerzer neu, und ein altes "}" blieb hinter dem JSON stehen. json.load
meldete "Extra data", und jedes Werkzeug verlor die lebende Sitzung: wb-inbox fand weder Absender
noch Empfaenger, die anderen Leser verloren Pane-Zuordnung, Kennung oder fremde Besitzer.

REGEL. lesen(pfad, werkzeug) liefert das erste JSON-Objekt der Datei oder None.
  * JSON-Leerraum (" \\t\\n\\r") am Anfang wird uebersprungen, wie bei json.load.
  * Hinter dem ersten Wert nur JSON-Leerraum: der Wert gilt, ohne Warnung (der alte Fall).
  * Hinter dem ersten Wert mehr: der erste Wert gilt trotzdem. stderr bekommt eine Warnung mit
    Datei und Zahl der Restbytes, je Datei und Prozess einmal. Inhalte erscheinen nie.
    Eine Schluesseldatei <pid>.<kennung>.key wird nur als <pid>.*.key genannt.
  * Unlesbar, kein gueltiges UTF-8, kein JSON am Anfang oder kein Objekt: None. Die Datei ist
    verworfen wie bisher.
Jede Pruefung nach dem Lesen (pid, procStart, Lebendigkeit, Pane, Socket) bleibt beim Werkzeug
und gilt dem ersten Wert. Ein zweites Objekt hinter dem ersten wird nie ausgewertet.

FINDEN. Jedes Werkzeug laedt dieses Modul neben seinem eigenen, per realpath aufgeloesten Pfad,
wie wb_identitaet.py und wb_naht_ziel.py; nie aus PATH, PYTHONPATH, HOME oder einer Variable.
Fehlt es, endet das Werkzeug beim ersten Registerzugriff mit einer klaren Meldung (oder, wo ein
Abbruch die Pruefung oeffnen wuerde, mit einem Ergebnis, das nichts erlaubt). Ein stiller
Rueckfall auf json.load ist verboten. Nur Standardbibliothek, gleich auf macOS und Linux.
"""
import json
import os
import sys

JSON_LEER = " \t\n\r"
_GEWARNT = set()


def anzeige(pfad):
    """Der Dateiname fuer Meldungen: eine Schluesseldatei nur als <ordner>/<pid>.*.key."""
    ordner, name = os.path.split(pfad)
    if name.endswith(".key"):
        name = name.split(".", 1)[0] + ".*.key"
    return os.path.join(ordner, name)


def lesen(pfad, werkzeug="wb-register"):
    """Das erste JSON-Objekt der Datei pfad, oder None (unlesbar, kein JSON am Anfang, kein Objekt)."""
    try:
        with open(pfad, encoding="utf-8") as f:
            text = f.read()
    except (OSError, ValueError):
        return None
    anfang = len(text) - len(text.lstrip(JSON_LEER))
    try:
        d, ende = json.JSONDecoder().raw_decode(text, anfang)
    except ValueError:
        return None
    if not isinstance(d, dict):
        return None
    rest = text[ende:]
    if rest.strip(JSON_LEER) and pfad not in _GEWARNT:
        _GEWARNT.add(pfad)
        try:
            sys.stderr.write("%s: WARNUNG: %s traegt hinter dem ersten JSON-Wert %d Restbytes; "
                             "der erste Wert gilt.\n" % (werkzeug, anzeige(pfad), len(rest.encode("utf-8"))))
        except (OSError, ValueError):
            pass
    return d
