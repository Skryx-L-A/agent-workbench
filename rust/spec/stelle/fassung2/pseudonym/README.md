# Nachtrag zu Vertrag 6, Fassung 2: Pseudonym zu einer Kennung für `brain_mensch`

Stand 16.12.2026. Nachtrag; Bedarf 4 aus Vertrag `braind` (`rust/spec/braind/README.md`, Abschnitte 3.1 und 14). Der
Dienst `braind` meldet Personen über Forgejo an und braucht ihr Pseudonym. Eigentümer der Pseudonyme ist die Stelle
(Vertrag 9, Abschnitt 2); `braind` bildet nie selbst eines. Dieser Nachtrag öffnet den Vorgang `person.pseudonym`
(Fassung 1, Abschnitt 14.4) für die Art `brain_mensch` (Fassung 2, Abschnitt 3). Wo hier nichts anderes steht, gelten
Fassung 1, Abschnitt 14.4, und Fassung 2 unverändert.

„(V)“ heißt: in diesem Nachtrag festgelegt. Alle Kennungen, Schlüssel und Geheimnisse in den Fällen sind erfunden.

## 1. Der Vorgang

| Vorgang | Aufrufer | Eingabe (geschlossen) | Antwort bei Erfolg |
|---|---|---|---|
| `person.pseudonym` | `kern` (Fassung 1), `brain_mensch` (neu) | `{"kennung": <Kennung einer Person>}` | `{"ok":true,"ergebnis":"pseudonym","pseudonym":"ps_<32 hex>"}` |

- **Die Antwort trägt nur das Pseudonym (V).** Sie nennt nie die Kennung, das Geheimnis, den Schlüssel oder ob die Person
  neu ist. Eine Ablehnung hat die Form von Fassung 1, Abschnitt 4, und nennt keinen Wert der Eingabe.
- **Kein Nachweis (V).** `braind` fragt bei der Anmeldung, bevor es einen Nachweis gibt. Die Kennung prüft `braind` an
  Forgejo (Vertrag `braind`, Abschnitt 3.1). Die Stelle vertraut der Art `brain_mensch`, die `peerkanal` an Programm und
  Signatur misst (Fassung 2, Abschnitt 3). Das Pseudonym ist keine Befugnis: Jede Handlung des Menschen braucht weiter
  ihren Nachweis (Fassung 2, Abschnitt 5).
- **Neue Person.** Ist die Kennung im Speicher unbekannt, legt die Hülle sie an (Vertrag 9, `person`, Zufall vom
  Betriebssystem). Grund: Die erste Anmeldung einer Person braucht ihr Pseudonym.

## 2. Prüfreihenfolge

Stufen wie Fassung 1, Abschnitt 4. Die Hülle gibt dem Kern das Ereignis ohne die Kennung; den Speicher fragt sie erst
nach dem Kern, wie in Fassung 1, Abschnitt 14.4.

| Stufe | Prüfung | Code |
|---|---|---|
| 0 | Zeit | `stelle.zeit_ungueltig`, keine Zeile |
| 2 | Art `kern` oder `brain_mensch`; jede andere Art, auch `brain`, `hub`, `mensch` und `hersteller` | `stelle.aufrufer_nicht_erlaubt` |
| 3 | genau das Feld `kennung`, ein Text in der Form unten | `stelle.eingabe_ungueltig` |
| 4 | nur `brain_mensch`: Grenze je Fenster (Abschnitt 4) | `stelle.pseudonym_grenze` |
| Hülle | Speicher nach Vertrag 9 (`person`) | `stelle.person_fehler` |

**Form der Kennung (V).**

- Für `brain_mensch`: `^[a-z0-9][a-z0-9._-]{0,60}$` (1 bis 61 Zeichen), nicht mit `ps_`, `ft_` oder `eh_` am Anfang.
- Für `kern`: wie Fassung 1 (Vertrag 9, Abschnitt 3), dazu neu nicht mit `bm-` am Anfang.

Jede Ablehnung schreibt `vorgang.abgelehnt` mit `anfrage` `null` und dem Vorgang `person.pseudonym`, mit der Begrenzung
aus Fassung 2, Abschnitt 6.2. Eine Antwort mit Pseudonym schreibt keine Zeile, wie in Fassung 1, Abschnitt 14.4.

## 3. Getrennte Kennungen (V)

Die Hülle legt eine Kennung von `brain_mensch` im Speicher unter `bm-<kennung>` ab. Eine Kennung von `kern` steht dort
ohne Vorsilbe (`uid-<uid>` oder `sid-<SID>`). Darum darf eine Kennung von `kern` nicht mit `bm-` beginnen.

Grund: Ein Forgejo-Konto mit dem Namen `uid-1000` bekäme sonst das Pseudonym des lokalen Kontos 1000. Dasselbe gälte für
jede andere Kennung, die beide Wege nennen. Mit der Vorsilbe hat dieselbe Kennung auf beiden Wegen zwei verschiedene
Pseudonyme; die Stelle verknüpft sie nie (fail closed). Ob ein Mensch auf beiden Wegen dieselbe Person sein soll,
entscheidet später ein Personendienst (Abschnitt 6).

## 4. Grenze (V)

Für die Art `brain_mensch` beantwortet die Stelle in jedem Fenster der Flutbegrenzung (Fassung 2, Abschnitt 6.2: die
Zeit seit `laden_ms` in Fenstern der Länge `flut.fenster_ms`) höchstens 64 Anfragen `person.pseudonym` mit einem
Pseudonym. Jede weitere gültige Anfrage im selben Fenster ergibt `stelle.pseudonym_grenze` mit Zeile. Im nächsten
Fenster zählt die Stelle von vorn.

- Es zählt jede Anfrage, die Stufe 4 besteht, auch wenn danach der Speicher scheitert. Abgelehnte Anfragen zählen nicht.
- Die Art `kern` hat keine Grenze; für sie gilt Fassung 1 unverändert.
- Grund: Jede Anfrage kann eine Person anlegen. Ohne Grenze füllte ein fehlerhafter `braind` den Speicher bis
  `speicher_voll` (Vertrag 9, Abschnitt 4) und nähme so dem lokalen Weg die Pseudonyme. 64 je Minute reichen für die
  Anmeldungen eines Betriebs; die Zahl ist fest und keine Einstellung.
- Die Zählung lebt im Kern wie die übrige Flutbegrenzung. Ein Neustart beginnt sie neu (E1).

## 5. Fehlercode

| Code | Grund (fest, ASCII) | Stufe |
|---|---|---|
| `stelle.pseudonym_grenze` | `Zu viele Pseudonymanfragen` | 4 |

`stelle.aufrufer_nicht_erlaubt`, `stelle.eingabe_ungueltig`, `stelle.zeit_ungueltig` und `stelle.person_fehler` gelten
wie in Fassung 1.

## 5a. Die Admins der Firmenvorgabe (Entscheid des Orchestrators, 16.12.2026)

Die getrennten Pseudonyme (Abschnitt 3) gelten auch für die Admins. Daraus folgt kein Eintrag von Pseudonymen:

- In der Firmenvorgabe stehen keine Pseudonyme. Die Liste `admins` bleibt eine Liste von Konten (Vertrag `dienst`, DI-L11
  Punkt 4).
- Jeder Nutzer der Liste bildet sein Pseudonym beim Laden selbst: aus dem Namen über uid oder SID zur Kennung
  (`uid-<uid>` oder `sid-<SID klein>`), dann `person(kennung)` bei der Stelle.
- Der Dienst nutzt dafür die Art `kern`, `braind` nutzt die Art `brain_mensch`. Ein Konto der Liste ist darum auf beiden
  Wegen Admin, mit zwei verschiedenen Pseudonymen.
- Niemand trägt Pseudonyme mit `bm-` ein. Die IT pflegt nur Konten.
- Ein Name, den das System nicht kennt, ergibt keinen Admin (fail closed). Der Nutzer fragt für ihn die Stelle nicht.

Der Fall `p-admins-zwei-wege` zeigt das (Abschnitt 6).

## 6. Fälle und Prüfer

| Pfad | Zweck |
|---|---|
| `pseudonym.schema.json` | Form eines Falls, jeder Antwort und der Zeile `vorgang.abgelehnt` dieses Vorgangs |
| `bau_faelle.py` | schreibt `faelle/` aus Tabellen; eine kleine Referenz rechnet Kern, Hülle und Speicher nach (Bildung nach Vertrag 9, Abschnitt 3; Zeilen in RFC 8785 mit Kette); weicht sie von der Absicht im Fall ab, schreibt es nichts und endet mit 1 |
| `pruefen.py` | prüft das Schema und jeden Fall dagegen, baut neu und vergleicht Byte für Byte, prüft die Kette jedes Falls und lässt jede Gegenprobe laufen; jede muss mindestens einen Fall ändern |
| `faelle/` | die sichtbaren Fälle `p-*` |

```
python3 -I -B rust/spec/stelle/fassung2/pseudonym/bau_faelle.py
uv run --offline --no-project --with jsonschema==4.26.0 python -I -B rust/spec/stelle/fassung2/pseudonym/pruefen.py
```

**Form eines Falls.** `beschreibung`; `laden_ms`; `fenster_ms`; `speicher` mit `schluessel` (64 hex) und `personen`
(Speicher-Kennung → Geheimnis, 64 hex); `schritte[]` mit `aufrufer`, `jetzt_ms`, `eingabe`, wahlweise `zufall` (64 hex,
das Geheimnis einer neuen Person) und `erwartet` (`antwort`, `zeilen[]` mit `text` und `sha256`); `ende` mit `personen`
(sortierte Speicher-Kennungen), `zeilen` und `letzte`. Jeder Fall beginnt mit einer leeren Kette. Wahlweise `admins`
(Abschnitt 5a) mit `liste` (die Namen der Liste `admins`), `konten` (Name → Kennung, so wie das System die Konten kennt) und
je Nutzer `dienst` und `braind` (die Pseudonyme der Admins in der Reihenfolge der Liste); ein Name ohne Konto fehlt dort und
hat keinen Schritt.

| Fall | Zeigt |
|---|---|
| `p-mensch-bekannt-und-neu` | bekannte Person, neue Person, dieselbe Kennung zweimal dasselbe Pseudonym; keine Zeile |
| `p-getrennt-vom-kern` | `uid-1000` auf beiden Wegen: zwei Pseudonyme; `kern` mit `bm-…` abgelehnt |
| `p-nur-kern-und-mensch` | `brain`, `hub`, `mensch`, `hersteller`, `agent`, `takt`, `unbekannt` abgelehnt, je mit Zeile |
| `p-form` | Großbuchstaben, leer, 62 Zeichen, `ps_`, `ft_`, `eh_`, Zusatzfeld, fehlendes Feld, Zahl; 61 Zeichen gilt |
| `p-grenze` | 64 Antworten im Fenster, die 65. abgelehnt, abgelehnte zählen nicht, im nächsten Fenster wieder frei; `kern` ohne Grenze |
| `p-antwort-ohne-kennung` | keine Antwort enthält die Kennung, keine Zeile die Kennung oder ein Pseudonym |
| `p-admins-zwei-wege` | die Liste `admins` nennt die Konten `anna` (uid) und `ben` (SID) und den unbekannten Namen `zoe`: Dienst (`kern`) und `braind` (`brain_mensch`) haben je zwei Admins mit verschiedenen Pseudonymen; `zoe` ergibt keine Anfrage und keinen Admin |

**Gegenproben** (`pruefen.py`): G1 ohne Vorsilbe `bm-`, G2 ohne Grenze, G3 Grenze erst nach 65, G4 Art `brain` erlaubt,
G5 Antwort mit Kennung, G6 `ps_` erlaubt, G7 Zählung ohne neues Fenster, G8 `kern` mit `bm-` erlaubt, G9 ein Name ohne
Konto fragt mit dem Namen als Kennung, G10 `braind` fragt mit der Art `kern`. `pruefen.py` prüft dazu die Admins eines Falls
gegen seine Schritte (Abschnitt 5a).

**Die Kennung im Kern** (Entscheid des Inhabers dieses Vertrags, 16.12.2026). Der Kern gibt die Kennung nur an den
Personenspeicher weiter, also an den Trait `Personenspeicher`. Sie steht nie in einer Antwort, nie in einer Protokollzeile
und nie im Text eines Fehlers. Zweck: A104 und A12. alt: „Der Kern sieht die Kennung nie.“

**Im Bau zu prüfen** (Rust-Tests des Crates `stelle`, Hülle): die Kennung im Kern wie oben; `stelle.person_fehler`
bei einem Fehler des Speichers, ohne Pseudonym; die Vorsilbe `bm-` steht im Speicher; der Kanal von `brain_mensch` nimmt
nur das Programm `braind` mit seiner Signatur an (in Fassung 2, Abschnitt 3, noch `brain-dienst` genannt).

**Gebaut** (16.12.2026, `rust/crates/stelle/src/huelle/pseudonym_tests.rs`): Die Fälle `p-*` laufen gegen die Hülle mit dem
Speicher von Vertrag 9 und der Kette: Antwort, letzte Zeile, Speicher-Kennungen und die Kette Byte für Byte. Der Block
`admins` ist für die Hülle ohne Bedeutung; sie spielt nur die Schritte. Dazu die Pflichttests mit Gegenprobe: `kern` mit
`bm-x` abgelehnt, `x` angenommen; `brain_mensch` und `kern` mit `x` zwei Pseudonyme, jeder Weg wieder sein eigenes; die 65.
Anfrage im Fenster abgelehnt, die 64. nicht, abgelehnte zählen nicht, die letzte Millisekunde des Fensters zählt noch zu
ihm; ein Fehler des Speichers zählt mit und gibt kein Pseudonym. Für die Kennung im Kern setzt ein Test in jedem Fall `p-*` einen
eindeutigen Marker `zz-marker-<n>` in jede Kennung und spielt jeden Weg, auch Erfolg, Grenze, Fehler des Speichers und
falschen Aufrufer: Weder die Bytes der Antworten noch die Bytes der Kette noch der Text eines Fehlers des Speichers enthalten
den Marker. Die Gegenprobe zeigt, dass der Test sucht: Er findet den Marker im Speicher und in einem Feld einer Hilfskette.
Der Kanal `stelle-brain-mensch` ist gebaut (Vertrag 6, Abschnitt 14.1, Punkt 1a). Noch nicht gebaut: die Prüfung von
Programm und Signatur von `braind` durch `peerkanal`. alt: „Noch nicht gebaut: der Kanal von `brain_mensch` und die
Trennung ‚der Kern sieht die Kennung nie‘ (der Kern ruft den Speicher wie in Fassung 1 über `Personenspeicher` mit der
Speicher-Kennung).“

## 7. Offen

1. **Vertrag 5.** Erledigt am 16.12.2026: `vorgang.abgelehnt` erlaubt in `aufrufer` die Arten `brain`, `brain_mensch`
   und `hersteller` (`rust/spec/protokollzeile/README.md`, Abschnitt 6.8; `AUFRUFER_STELLE` in `formate`). alt: „kennt im
   Register die Arten von Fassung 2 noch nicht; eine Ablehnung von `brain_mensch` hätte heute keine gültige Zeile.“
2. **Eine Person auf beiden Wegen** (Abschnitt 3). Dieselbe Rolle auf dem lokalen Weg und in `braind` braucht später eine
   Verknüpfung durch einen Personendienst.
3. **Keine Zeile für eine neue Person.** Vertrag 9 kennt keine Zeile „Person angelegt“; die Anlage steht nur im Speicher.
4. Verdeckte Fälle und Mutanten folgen mit dem Bau.

<!-- vom Bauvorgang angefuegt -->
> Hinweis: Dieser Text nennt Werkzeuge, die in diesem Klon nicht liegen: `brain`.
> Sie gehoeren zum Setup der Maschine, aus der dieser Baum stammt; hier fehlen
> sie mit Absicht. Wer sie braucht, schreibt sich seine eigenen.
> *Named here, not shipped here.*
