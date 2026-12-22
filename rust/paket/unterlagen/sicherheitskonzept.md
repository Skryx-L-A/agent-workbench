# Sicherheitskonzept

Dieses Dokument nennt, was die Werkbank gegen Fehler und Missbrauch leistet. Jede Aussage darüber trägt die Kennung der Anforderung, deren Außentest sie belegt. Eine Aussage steht hier nur, wenn dieser Außentest im ausgelieferten Stand grün ist; der Paketbau prüft das mit `rust/spec/unterlagen/pruefen.py`. Fehlt eine Aussage, ist ihr Außentest in diesem Stand nicht grün.

Begriffe: Ein **Lauf** ist eine Sitzung eines Agenten in einem Arbeitsordner. Die **Route** ist der Weg zu einem Modell, lokal oder in der Cloud. Eine **Einheit** ist ein Stück Daten mit seiner Klasse. Der **Halter** ist der Dienst, der die Geheimnisse außerhalb des Laufs hält. Die **Tür** ist der einzige Netzweg eines Laufs. Die **Entscheidungsstelle** entscheidet über die Freigabe eines MCP-Schreibaufrufs; sie führt nichts aus.

## 1. Agent und Mensch

**Schutz [A03]:** Agent und Mensch sind getrennt. Ein Agentenprozess liest keine Sitzungsdaten des Menschen.

**Schutz [A02]:** Weder ein Projekt noch eine Person schaltet das Gate ab. Das Gate entscheidet über jeden Werkzeugaufruf des Agenten, bevor der Aufruf läuft.

**Schutz [A117]:** Unter Windows läuft das Shell-Werkzeug des Agenten in einem AppContainer mit Job-Objekt. Die Grenzen des Laufs gelten auch für jeden Prozess, den das Werkzeug startet.

## 2. Netz

**Schutz [A10]:** Ohne Halter und Tür ist das Netz eines Laufs am Arbeitsrechner zu.

**Schutz [A122]:** Unter Windows setzt ein Dienst der Plattformschicht für jeden Agentencontainer ein Filterpaar der Windows-Filterplattform, für IPv4 und für IPv6. Der Container erreicht auf dem eigenen Rechner nur den Port seines Modellwegs. Weder der Agent noch die Person setzt oder entfernt diese Filter.

**Schutz [A123]:** Unter Windows hat jeder Agentencontainer eine eigene Kennung je Person und Projekt. Ihre Loopback-Ausnahme setzt ein Helfer mit Systemrechten beim Anlegen des Projekts und entfernt sie beim Löschen. Der Helfer nimmt nur diese zwei Anfragen an, nur vom Plattformdienst.

**Schutz [A115]:** Unter Windows erkennt ein Dienst den Aufrufer an seiner Named Pipe an der Kennung des Kontos. Die Pipe nimmt nur berechtigte Konten an, und der Aufrufer prüft den Dienst am Besitzer der Pipe.

## 3. Geheimnisse

**Schutz [A14]:** Kein Geheimnis steht in einer Umgebung oder in einer Befehlszeile, die ein Agent lesen kann.

**Schutz [A116]:** Unter Windows legt das Produkt kein Geheimnis mit DPAPI für den angemeldeten Benutzer ab. Der Halter hält es in einer Datei unter einem eigenen Dienstkonto, lesbar nur für dieses Konto und das System.

**Schutz [A167]:** Jedes Programm des Produkts schaltet beim Start das Speicherabbild seines Prozesses ab, auf allen Systemen mit demselben Baustein. Kann es das Speicherabbild nicht abschalten, startet es nicht.

## 4. Daten und Modelle

**Schutz [A43]:** Jeder Lauf nennt seine Route. Eine Anfrage ohne Route lehnt das Datentor ab.

**Schutz [A34]:** Das Datentor filtert vor der Ausgabe. Ein Modell sieht unzulässige Daten nie, weder als Treffer noch als Zitat, Titel, Pfad oder Verweis. Route und Person müssen beide zulassen; es gilt der strengere Wert.

**Schutz [A50]:** Kundendaten gehen nie an ein Cloud-Modell, solange ein Admin es nicht freigibt. Die Freigabe ist ein Schalter der Admins je Route und Kunde; die Vorgabe ist „nie“.

**Schutz [A51]:** Ein Kunde ohne Eintrag in der Kundenvorgabe der Admins erhält keine Route für seine Daten.

**Schutz [A156]:** Ein Arbeitsordner ohne Marke gilt als Ordner eines Kunden. Seine Daten tragen damit die Klasse „Kunde“, bis ein Admin die Vorgabe umstellt.

## 5. Freigaben und Protokoll

**Schutz [A92]:** Ein Agent oder Worker erteilt keine Freigabe. Die Entscheidungsstelle misst, wer sie aufruft, an der Verbindung und nie an einem Feld der Anfrage. Ein Prozess im Einschluss eines Laufs darf bei ihr keinen Vorgang aufrufen, und eine Freigabe verlangt zusätzlich den Nachweis des Menschen mit Signatur.

**Schutz [A105]:** Eine Freigabe gilt für genau diesen Aufruf, genau einmal, nur innerhalb ihrer Frist und nur von einem Menschen mit gültigem Nachweis. Die Stelle bildet den Digest aus Server, Werkzeug und Argumenten selbst; ändert sich eines davon, entsteht eine neue Anfrage. Eine Sammelfreigabe gibt es nicht.

**Schutz [A102]:** Das Protokoll ist eine Hashkette. Jede Zeile trägt den sha256 der vorigen Zeile, und eine geänderte Zeile macht die Prüfung der Kette rot.

## 6. Installation

**Schutz [A73]:** Die Dateien des Produkts liegen systemweit und sind für Benutzer schreibgeschützt. Die Firmenvorgabe liegt in einem Pfad der Admins, die Daten eines Nutzers in seinem Profil.

## Was dieses Dokument nicht behauptet

Anforderungen ohne grünen Außentest in diesem Stand stehen hier nicht, auch wenn ihr Code schon im Produkt ist. Die Liste aller Anforderungen und ihr Stand stehen auf der Stand-Seite des Projekts.

Grenzen, die der Neubau selbst nennt:

- Die Entscheidungsstelle läuft unter der Kennung der Person. Gegen einen übernommenen Prozess derselben Person hält sie nicht ab, denn dieselbe Kennung liest ihre Schlüssel. Das nennt der Vertrag der Stelle, Abschnitt 22, ausdrücklich.
- Der Prüfbefehl unter Linux prüft die Stelle und den MCP-Hub noch nicht. Fehlt die Stelle, endet jede Freigabe sicher mit `stelle_nicht_erreichbar`; der Prüfbefehl meldet das nicht.
- Die Stelle unter Windows ist als Dienst `wb-stelle` im Paket; der Befehl `wb stelle einrichten` fehlt dort noch.

<!-- vom Bauvorgang angefuegt -->
> Hinweis: Dieser Text nennt Werkzeuge, die in diesem Klon nicht liegen: `wb-stelle`.
> Sie gehoeren zum Setup der Maschine, aus der dieser Baum stammt; hier fehlen
> sie mit Absicht. Wer sie braucht, schreibt sich seine eigenen.
> *Named here, not shipped here.*
