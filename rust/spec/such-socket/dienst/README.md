# Nachtrag zu Vertrag 4: Anfrage des Dienstes

Stand 16.12.2026. Nachtrag; Bedarf 2 aus dem Vertrag des Brain-Dienstes `braind` (Abschnitt 9 und 14, sobald er im Baum
liegt). Dieser
Nachtrag ergänzt Vertrag 4 (`../README.md`) um die Betriebsart Dienst von `rangkern sitzung`: den Such-Prozess je Stufe
für den Brain-Dienst `braind`. Wo hier nichts anderes steht, gilt Vertrag 4 unverändert. Ohne die Option `--dienst` bleiben
Aufruf, Antworten und Fälle Byte für Byte, wie sie sind.

„(V)“ heißt: in diesem Nachtrag festgelegt. „(H)“ heißt: aus Vertrag 4, Vertrag `braind` oder Vertrag 2 hergeleitet.

| Vertrag | Ablage | Was dieser Nachtrag daraus nimmt |
|---|---|---|
| 2 Einstellungsdatei | `rust/spec/einstellungen/` | `klassen`, `vorgabestufe`, `routen`, `kunden` |
| 3 `darf` | `rust/spec/datentor/` | das Tor je Treffer, unverändert wie in Vertrag 4 |
| 5 Protokollzeile | `rust/spec/protokollzeile/` | `ausgabe.gesperrt` und `suche.rueckfall`, unverändert wie in Vertrag 4 |
| `braind` | der Vertrag des Brain-Dienstes `braind`, sobald er im Baum liegt | ein Such-Prozess je Stufe, Mischen mit RRF, Prüfung jedes Treffers und Nachfolgers mit der Regel R (Abschnitt 9) |

Anforderungen: A34 (gefiltert wird vor der Ausgabe), A12 und A104 (kein Name und keine Kennung in einer Protokollzeile),
A124 (leere Umgebung des Such-Prozesses).

## 1. Zweck und Grenze

`braind` fragt die Wissenssuche für Personen. Es braucht dafür zwei Dinge, die Vertrag 4 einem Agenten nie gibt (Vertrag
`braind`, Abschnitt 9):

- **Einen Korpus je Stufe.** Der Such-Prozess einer Stufe kennt nur Einheiten bis zu dieser Stufe, für Kundendaten nur die
  eines Kunden. Seine IDF kennt so keine höhere Klasse und keinen fremden Kunden.
- **Die Felder `klasse`, `kunde` und `space` je Treffer und je Nachfolger.** Mit ihnen prüft `braind` jeden Treffer und jeden
  Verweis noch einmal mit seiner Regel R, auch wenn die Stufe ihn schon ausgeschlossen hätte.

**Nur der Peer `braind` bekommt die Felder (V).** Die Felder gibt es nur in der Betriebsart Dienst und dort nur für den
Peer, der den Such-Prozess gestartet hat (Abschnitt 4). Jeder andere Peer bekommt die Antwort wie heute nach Vertrag 4,
ohne die Felder (fail closed). In der Betriebsart je Sitzung bekommt sie kein Peer.

## 2. Aufruf

`rangkern sitzung <korpus> --socket <pfad> --route <schlüssel> --sitzung <schlüssel> --einstellungen <datei> --protokoll <ordner> --dienst braind [--kunde <schlüssel>]`

Das ist der Aufruf von Vertrag 4 mit zwei weiteren Optionen. Es gelten dessen Regeln (volle Schreibweise, höchstens
einmal, `--name=wert` gleich `--name wert`, kein leerer Wert, Abschirmung über `kernabbild` mit Exit 5 vor allem anderen).
Die Optionen für Vektoren und Einbettung dürfen stehen wie in Vertrag 4.

- **`<korpus>`** ist der Ordner des Korpus einer Stufe. `braind` legt ihn an und füllt ihn, mit der Form
  `<stufen_ordner>/<klasse>` und für Kundendaten `<stufen_ordner>/<klasse>/<kunde>` (Vertrag `braind`, Abschnitt 9). Für
  `rangkern` ist er ein Korpus wie jeder andere.
- **`--route`** ist die Route, deren Klasse die Klasse der Stufe ist. Das Tor von Vertrag 4 läuft mit ihr unverändert:
  Was der Ordner trotzdem über der Stufe enthält, sperrt `darf`, zählt in `gesperrt` und steht in `ausgabe.gesperrt`.
- **`--sitzung`** ist eine Kennung, die `braind` je Prozess wählt; sie steht in den Protokollzeilen wie bei Vertrag 4.
- **`--dienst braind`** schaltet die Betriebsart Dienst ein. Ein anderer Wert ist ein Aufruffehler.
- **`--kunde <schlüssel>`**: der Kunde des Korpus (Abschnitt 3). Seit dem Nachtrag 18.12.2026 gilt `--kunde` auch ohne
  `--dienst` als Kunde der Sitzung (Vertrag 4, „Kunde der Sitzung“), mit demselben Korpus. alt: „nur mit `--dienst`“.

| Exit | Wann (zusätzlich zu Vertrag 4, an dessen Stelle für die Prüfung des Aufrufs) |
|---|---|
| 64 | `--dienst` mit einem anderen Wert als `braind`. `--dienst` zusammen mit `--probelauf`, `--marker` oder `--marker-zaehlung`. `--socket-rechte` mit `--dienst` und einem anderen Wert als `0600`. `--kunde` nicht in der Schlüsselform `^[a-z0-9][a-z0-9._-]{0,63}$`. Unter Windows jedes `--dienst` (Abschnitt 6) |
| 78 | wie Vertrag 4; dazu: `--kunde` steht nicht in `kunden` der Einstellungsdatei |
| 74 | wie Vertrag 4 |

- **Rechte des Sockets.** In der Betriebsart Dienst immer 0600. `braind` und der Such-Prozess laufen unter derselben
  Kennung, und kein Agent soll den Socket erreichen. Der Ordner des Sockets ist ein Ordner 0700 von `braind`.
- **Bereitschaftszeile, Ende, Umgebung.** Wie Vertrag 4.

## 3. Korpus der Stufe (V)

Das Tor von Vertrag 4 bleibt die Sperre je Treffer. Davor nimmt der Prozess in der Betriebsart Dienst Notizen aus der Liste
`L`, die nicht zum Kunden des Korpus gehören. Eine solche Notiz gibt es für diesen Prozess nicht: Sie steht in keiner
Trefferliste und in keinem Verweis, zählt nicht in `gesperrt` und bekommt keine Zeile.

- **Ohne `--kunde`:** Jede Notiz, die ein Feld `kunde` mit einem anderen Wert als `null` trägt, fehlt.
- **Mit `--kunde K`:** Jede Notiz, deren Feld `kunde` weder fehlt noch `null` noch genau der Text `K` ist, fehlt. Ein
  leerer Text, eine Zahl und ein Kunde ohne Eintrag fehlen damit ebenso wie ein anderer Kunde.

Grund: Den Korpus füllt `braind`. Füllt es einen Ordner falsch, darf die Notiz eines fremden Kunden trotzdem nie an seinen
Prozess kommen; das Tor allein ließe sie durch, wenn die Route für beide Kunden frei ist. Eine Notiz über der Klasse der
Stufe sperrt dagegen das Tor über die Route.

Die IDF eines Prozesses rechnet `rangkern` über die Notizen seines Ordners. Dass ein Ordner nur Einheiten bis zu seiner
Stufe enthält, sichert `braind` beim Füllen; dieser Nachtrag prüft es nicht.

## 4. Peer `braind`

**Messung je Verbindung (V).** Nach `accept` und bevor er ein Byte liest oder schreibt, misst der Prozess in der Betriebsart
Dienst den Peer:

- unter Linux mit `SO_PEERCRED` (pid und uid),
- unter macOS mit `getpeereid` (euid) und `LOCAL_PEERPID` (pid).

Der Peer ist `braind`, wenn seine pid gleich `getppid()` des Such-Prozesses im Augenblick der Messung ist, seine (e)uid
gleich der eigenen euid ist und `getppid()` nicht 1 ist. Scheitert die Messung, ist der Peer nicht `braind`. Die Messung
gilt für die ganze Verbindung.

**Jeder andere Peer** bekommt auf dieser Verbindung die Antworten von Vertrag 4, Byte für Byte so, als liefe der Prozess
ohne `--dienst`, aber mit dem Korpus aus Abschnitt 3. Es entsteht keine weitere Zeile und keine Meldung. Die Prüfung des
Peers unter macOS aus dem macOS-Nachtrag (euid, `kanal.abgewiesen`) gilt davor unverändert.

**Was die Messung leistet.** Ein Agent derselben Kennung, der den Socket trotzdem erreicht, bekommt keine Felder; er bekommt,
was ein Agent auf dieser Route bekommt. Ein Kindprozess von `braind` ist nicht `braind`. `braind` fragt darum jeden
Such-Prozess aus seinem eigenen Prozess.

## 5. Protokoll (H)

Wie Vertrag 4: `ausgabe.gesperrt` mit Route und Sitzung aus dem Start, wenn das Tor sperrt; `suche.rueckfall` beim
Rückfall der Einbettung. Die Zeile je Zugriff einer Person schreibt `braind` (`braind.zugriff`, Vertrag 5, Abschnitt 6.13).
Was Abschnitt 3 ausnimmt, bekommt keine Zeile, denn es wurde nie gesperrt, sondern gehört nicht zum Korpus.

## 6. Antworten an den Peer `braind` (V)

**Anfragen.** Dieselben Felder und Regeln wie Vertrag 4. Ein Feld `route`, `kunde`, `sitzung` oder `klasse` macht die
Anfrage ungültig, auch in der Betriebsart Dienst.

**Antwort auf `search` an den Peer `braind`:**

```
{"fallback":false,"gesperrt":0,"hits":[{"abgeloest_durch":[{"klasse":"oeffentlich","kunde":null,"rel":"projekte/regel-neu.md","space":"kern"}],"klasse":"intern","kunde":null,"rel":"projekte/regel-alt.md","score":1.0,"space":"kern","status":"superseded"}],"id":1}
```

- `hits` und `gesperrt` sind die von Vertrag 4 über den Korpus aus Abschnitt 3.
- Jeder Treffer trägt dazu:
  - `klasse`: der Wert von `datenklasse`; fehlt er oder ist er `null`, die `vorgabestufe`. Eine Notiz ohne gültige Klasse
    sperrt schon das Tor (`einheit-ohne-klasse`), sie steht nie in `hits`.
  - `kunde`: der Schlüssel des Kunden oder `null`.
  - `space`: der Raum der Notiz, immer, auch `kern` (anders als `rangkern serve`, das `kern` weglässt).
- **`abgeloest_durch`** ist für den Peer `braind` eine Liste von Objekten mit genau `rel`, `klasse`, `kunde` und `space`
  des Nachfolgers, in der Reihenfolge von Vertrag 4. Sie nennt wie dort nur erlaubte Nachfolger; ein Nachfolger, den
  Abschnitt 3 ausnimmt, fehlt ebenso. Bleibt keiner, fehlt das Feld; `status` bleibt.
- Kein Grund aus `darf`, keine Meldung und kein Pfad einer gesperrten Notiz, wie Vertrag 4.
- `ping`, ungültige Anfragen, `unreadable` und `protokoll` antworten wie in Vertrag 4.

**Unter Windows (V).** Die Betriebsart Dienst gibt es unter Windows in dieser Fassung nicht; `--dienst` ist dort ein
Aufruffehler (Exit 64). Ein Nachtrag folgt, wenn `braind` unter Windows läuft; die Messung des Peers käme dann über
`peerkanal` mit pid und Startzeit des Elternprozesses.

## 7. Fälle und Prüfer

| Pfad | Zweck |
|---|---|
| `dienst.schema.json` | Formen eines Falls, seiner Erwartung, der Antwort an `braind` und ihrer Treffer und Nachfolger |
| `bau_faelle.py` | schreibt `faelle/` und `erwartet/` aus Tabellen; eine kleine Referenz der Abschnitte 2 bis 6 mit `darf` aus `../bauen.py` rechnet jede Erwartung nach; weicht sie von der Absicht im Fall ab, schreibt es nichts und endet mit 1 |
| `pruefen.py` | prüft das Schema, jeden Fall und jede Erwartung gegen das Schema, baut neu und vergleicht Byte für Byte, vergleicht `darf` mit `../bauen.py` und lässt jede Gegenprobe der Referenz laufen; jede muss mindestens eine Erwartung ändern |
| `faelle/`, `erwartet/` | die sichtbaren Fälle `d-*` |

```
python3 -I -B rust/spec/such-socket/dienst/bau_faelle.py
uv run --offline --no-project --with jsonschema==4.26.0 python -I -B rust/spec/such-socket/dienst/pruefen.py
```

**Form der Fälle.** Wie `../sichtbar/` (`description`, `files`, `dirs`, `args`, `steps`, `verboten`; Erwartung `start`,
`socket_rechte`, `responses`, `protokoll`, `ende`), mit diesen Erweiterungen:

- Schritt `peer`: `dienst` (Vorgabe) verbindet aus dem Prozess des Läufers, der den Such-Prozess gestartet hat; `fremd`
  verbindet aus einem Kindprozess des Läufers.
- Erwartung `rels_menge` statt `rels`: die Treffer ohne Reihenfolge. Die Fälle prüfen Korpus und Felder, nicht die
  Rangfolge; die prüft Vertrag 4. Jede Notiz trägt das Suchwort, `k` ist 50, also ist die Trefferliste der ganze Korpus
  ohne das Gesperrte. Jeder Fall hat höchstens eine Gruppe gesperrter Treffer, so hängt die Folge der Zeilen nicht von der
  Rangfolge ab.
- Erwartung `felder`: je `rel` die Werte von `klasse`, `kunde`, `space` und, wenn es steht, `abgeloest_durch`.
- Erwartung `treffer_ohne`: Felder, die kein Treffer tragen darf (`klasse` und `kunde` für jeden anderen Peer und in der
  Betriebsart je Sitzung); `abgeloest_durch` steht dann, wenn überhaupt, als Liste von Texten (`abgeloest_text`).

**Gegenproben der Referenz** (`pruefen.py`): G1 lässt Notizen anderer Kunden in den Korpus, G2 lässt Kundennotizen in einen
Prozess ohne `--kunde`, G3 nimmt eine fehlende Klasse als niedrigste statt als `vorgabestufe`, G4 lässt Nachfolger
außerhalb des Korpus stehen, G5 gibt die Felder auch einem fremden Peer, G6 gibt die Felder in der Betriebsart je Sitzung,
G7 nimmt ohne `--dienst` einen `--kunde` an, der nicht in den Einstellungen steht (Nachtrag 18.12.2026; alt: „G7 nimmt
`--kunde` ohne `--dienst` an“), G8 schaltet das Tor in der Betriebsart Dienst ab.

**Läufer gegen das Programm.** Die Fälle prüfen den Bau erst, wenn `../pruefe.py` sie fährt. Dafür braucht er die
Erweiterungen oben; sie kommen mit dem Bau. Vertrag 4 steht im Tor `vertraege` auf der Liste der Ausnahmen (gebautes
Programm nötig); dieser Ordner liegt darunter. Darum laufen Bau und Prüfer dieses Nachtrags bis dahin von Hand.

**Im Bau zu prüfen** (Tests im Crate): die pid des Peers ungleich `getppid()`; Elternprozess beendet; Messung scheitert;
die Messung gilt für die ganze Verbindung.

## 8. Offen

1. **Fremder Peer an einem Socket des Dienstes.** Gewählt ist „Antwort wie heute ohne Felder“ (Bedarf 2 von `braind`). Strenger wäre: kein
   Byte und eine Zeile `kanal.abgewiesen`; das braucht einen Grund `such.dienst_fremd` in Vertrag 5, Abschnitt 6.1.
2. **Kundenstufe und Freigabe der Route.** Das Tor sperrt Kundendaten auf einer Route, die für den Kunden nicht erlaubt ist
   (`route-fuer-kunde-nicht-erlaubt`). Der Prozess eines Kunden ohne erlaubte Route liefert darum keine seiner Notizen. Ob
   `braind` dafür eine eigene Route braucht, entscheidet der Inhaber von `braind`.
3. **Windows** (Abschnitt 6).
4. Verdeckte Fälle und Mutanten folgen mit dem Bau.
