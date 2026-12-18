# Messhilfe Suchziel (A132)

Stand 18.12.2026. Die Messhilfe misst, wie oft die Suche von `braind` eine richtige Notiz unter die ersten 1, 5 und 10 Treffer
bringt. Sie misst die Option LLM-Sortierung an und aus getrennt (Vertrag `braind`, Abschnitt 9.1). Das Ziel der Suche ist
Top 5 ≥ 0,95 und Top 10 ≥ 0,99, mit und ohne die Option.

## Teile

| Datei | Zweck |
|---|---|
| `laeufer.rs` | Läufer, gebaut als Beispiel `suchziel` des Crates `braind`: jede Frage geht durch die Suche von `braind` mit den Prozessen `rangkern sitzung`, der Mischung, der Regel R und dem Tor der LLM-Sortierung |
| `auswerten.py` | Auswertung: Top 1, 5 und 10 mit 95-%-Intervall je Einstellung, gepaarter Vergleich an minus aus, Zahl der ungeurteilten Top-10-Paare |
| `claude_weg.py` | Transport einer Cloud-Route für den Läufer: eine Anfrage des Modellwegs an `claude -p` |
| `probe_auswerten.py` | Test der Auswertung mit einem erfundenen kleinen Satz |

## Ablauf

```sh
cargo build --locked --release -p rangkern -p braind --example suchziel
<target>/release/examples/suchziel --einstellungen <datei> --rangkern <target>/release/rangkern \
    --stufen <ordner> --arbeit <ordner 0700> --person <pseudonym> --raum <raum> … \
    --fragen <fragen.json> --aus <lauf.json> --einstellung beide \
    --befehl rust/messung/suchziel/claude_weg.py --modell <modell der Registry>
python3 -I rust/messung/suchziel/auswerten.py --lauf <lauf.json> --fragen <satz.json> --urteile <urteile.json> \
    --haelfte test --ungeurteilt <paare.json>
python3 -I rust/messung/suchziel/probe_auswerten.py
```

- Die Einstellungsdatei ist Fassung 3 mit `llm_sortierung` an. Für „aus“ setzt der Läufer die Option für den zweiten Durchgang
  selbst ab; beide Durchgänge laufen über dieselben Prozesse.
- Die Route der Option ist eine Route der Registry. `--modell` ist das Modell, das die Registry dieser Route gibt.
- Rechnung wie die bisherige Messung des Blindsatzes: Ein Treffer zählt ab Grad 2, ein `expected`-Ziel zählt als Grad 2.
  Ein ungeurteiltes Paar zählt als 0 und wird gemeldet, nie von der Messhilfe beurteilt. Intervall aus dem Bootstrap über
  Fragen, 5000 Ziehungen, Seed 7.

## Daten

Satz, Urteile und Ausgaben enthalten Fragen und Pfade von Notizen. Sie bleiben in einem Ordner mit Modus 0700 außerhalb des
Repos. Läufer und Auswertung schreiben ihre Dateien mit Modus 0600. Auf die Standardausgabe gehen nur Frage-ids und Zahlen. In
diesem Ordner stehen nur erfundene Beispiele.

## Ort

Der Ordner gehört zum Produktexport, weil der Export alles unter `rust/` nimmt. Das ist gewollt: Die Messhilfe hängt am Crate
`braind`, und wer die Suche ändert, soll das Ziel mit demselben Werkzeug nachmessen können. Sie enthält keine Daten, keinen
Schlüssel und keinen Pfad einer Maschine.
