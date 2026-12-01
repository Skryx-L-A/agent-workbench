# Rekorder der Vorführung (`aufnahme.py`)

Der Rekorder nimmt einen Probelauf als ein Video auf: Titel, Live-Ansicht der Brücke in der VM, Schlussseite mit Ausgabe des
Läufers und Ergebnisdatei. Er läuft auf dem Messrechner der Wegwerf-VM mit Python-Playwright, nie am Mac (Projektentscheid,
21.11.2026). Herkunft: Weg des Gesamtlaufs, seit 29.11.2026 im Repo (Entscheid des Orchestrators, 29.11.2026). Der Weg liest diese
Fassung.

- **Nur zusehen.** Die Sperre gilt für den ganzen Browser-Kontext, bevor die erste Seite öffnet. `POST /starten` bricht sie immer
  ab, `POST /eingabe` lässt sie nur mit `art` `Abo` durch. Jeder andere Versuch wird abgebrochen und mit seiner Art in
  `aufnahme.json` (`blockiert`) gezählt.
- **Gegenprobe** (`--gegenprobe-eingabe`, nur mit Attrappe). Gleich nach der Wahl der Sitzung schickt die Seite genau ein
  `POST /eingabe` mit `art` `Text`; die Sperre muss es abbrechen. alt: „nach dem ersten Raster“. Grund: Im Gesamtlauf auf m1u
  dauerte S1 4,3 s. Das Raster zeigte nie Zeilen, die Gegenprobe ging nie hinaus, und rc 5 sah aus wie „nicht blockiert“.
- **Codes am Ende** (`urteil`, Reihenfolge wie dort):

| rc | Bedeutung |
|---|---|
| 0 | fertig: Gegenprobe gesendet und blockiert (falls verlangt), genau eine Größe des Rasters |
| 3 | keine Verbindung zur Brücke |
| 4 | Zeitgrenze erreicht |
| 7 | Token der Brücke in einer abgelegten Datei |
| 10 | Gegenprobe nicht gesendet: Die Positivkontrolle fehlt; das ist nie grün (Entscheid des Orchestrators, 29.11.2026) |
| 5 | Gegenprobe gesendet, aber nicht wie erwartet blockiert, oder ein anderer Versuch wurde blockiert |
| 6 | Größe des Rasters (Zeilen) hat sich geändert |
| 8 | Größe der Sitzung nicht lesbar: Das Raster zeigte nie Zeilen. Das gilt auch bei einer kurzen Sitzung mit gesendeter Gegenprobe; die Aufnahme zeigt die Sitzung dann nicht |

- **Raster lesen** (Entscheid des Orchestrators, 29.11.2026): Der Rekorder liest die Zeilen über die vertraglichen Merkmale des Vertrags `seite` (SE7): `[data-testid="terminal-raster"] [data-testid^="terminal-zeile-"]`, Text je Zeile ist `textContent`. alt: „`#raster-inhalt .raster-zeile`“. Grund: Seit dem Umbau der Ansicht vom 26.11.2026 ist `raster-inhalt` nur eine Klasse; in den Gesamtläufen auf m1u und m1v fand der Rekorder darum 0 Zeilen und endete mit rc 8.
- **Test:** `python3 -I -B test_aufnahme_urteil.py` und `test_aufnahme_merkmale.py`. Der erste prüft `urteil` ohne Playwright, auch den Fall der kurzen Sitzung (rc 10). Der zweite liest die Merkmale aus den Quellen der Ansicht und aus dem Vertrag.
