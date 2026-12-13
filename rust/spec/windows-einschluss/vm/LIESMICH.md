# Attrappen-Block

Prüfschritt vor jeder Windows-Auslieferung (Vertrag `windows-einschluss`, Nachtrag „DLL-Suche im Dienstweg“, Punkt 7). Der
Block zeigt, dass kein ausgeliefertes Programm und kein Dienst eine Bibliothek aus dem Ordner eines Programms lädt.

## Dateien

- `dll-attrappen.ps1`: der Block im Gast.
- `attrappe.c`: die Attrappe. `attrappe.c` ist ein Testwerkzeug für den VM-Block und wird nicht ausgeliefert. Beim Laden
  schreibt sie eine Marke `<dll>__<exe>__<pid>.txt` nach `C:\ProgramData\wb-dll-marke` (sonst
  `C:\Windows\Temp\wb-dll-marke`). Bau:
  `x86_64-w64-mingw32-gcc -O2 -Wall -Werror -shared -municode attrappe.c -o attrappe.dll`.

## Ablauf

1. Einen Wegwerfklon des Grundabbilds anlegen und darin das MSI dieser Auslieferung installieren (`msiexec /i … /qn`). Die
   Dienste laufen danach.
2. `attrappe.dll` in den Gast kopieren und den Block als Administrator oder `SYSTEM` starten:

   ```
   powershell -NoProfile -ExecutionPolicy Bypass -File dll-attrappen.ps1 -Attrappe C:\…\attrappe.dll -Aus C:\…\aus
   ```

   Weitere Schalter:
   - `-Inst`: der Installationsordner, Vorgabe `C:\Program Files\agent-workbench`.
   - `-Marke`: das Wort im Dateinamen und in den Zeilen.
   - `-Waehrend`: ein Skript, das mit `-Aus` und `-Inst` läuft, solange die Attrappen liegen und die Dienste laufen, etwa die
     Funktion der Dienste als Person.
   - `-ProgrammFrist`: die Sekunden je Programm, Vorgabe 10.
3. Das Protokoll `dll-attrappen-<marke>.txt` aus dem Gast holen und den Klon verwerfen.

Der Block legt Attrappen in jeden Programmordner, für folgende Namen:
- jede Bibliothek, die ein Programm statisch oder verzögert importiert;
- die Importe dieser Bibliotheken aus System32, transitiv;
- jedes Modul der laufenden Dienste.

KnownDLLs, API-Sets und `ntdll.dll` bekommen keine Attrappe. Eine Datei, die im Ordner schon liegt, bleibt unberührt.

Danach startet der Block die Dienste neu, startet jedes Programm einmal mit `--attrappe-probe` und lässt das Skript von
`-Waehrend` laufen. Zum Schluss nimmt er die Attrappen wieder weg und startet die Dienste erneut.

## Soll

Grün ist der Block nur mit Exitcode 0 und der Zeile `ATTR|<marke>|urteil|block|gruen`. Dazu gehören:
- `marken=0`;
- `lader=0`: kein Programm endet mit einem Abbruch des Laders (0xC0000135, 0xC0000139, 0xC000007B oder 0xC0000142), weder im
  Probelauf noch in einer Zeile `W|<name>|…|rc=<code>` von `-Waehrend`. Der Lader löst einen statischen Import vor `DllMain`
  auf; eine Attrappe ohne die gesuchte Funktion hinterlässt dann keine Marke, und der Abbruch ist der einzige Hinweis;
- `fremd=0`: kein Modul eines Dienstes außerhalb von System32 und WinSxS;
- jeder Dienst, der vor dem Block lief, läuft während des Blocks, am Ende und danach;
- `uebrig=0`: keine Attrappe bleibt liegen.

Die Zeilen `ATTR|<marke>|marken_je_exe|<exe>|<n>` nennen die Marken je Programm, bei einem Abbruch des Laders mit
`|lader=0x…`. Vor jedem Probelauf nennt `ATTR|<marke>|vor_start|<exe>|…` Zeit und Attrappen im Ordner; ein Programm, das bis zur
Frist lebt, nennt seine Module außerhalb von System32 (`frist_modul`). `dll-attrappen.ps1 -Selbstprobe` prüft das Lesen der
Abbrüche an festen Fällen und ändert nichts.

Jede andere Zeile ist rot, und die Auslieferung wartet. Eine Bibliothek, die der Block grün zeigt, darf in
`rust/spec/windows-einschluss/statische-importe.txt` geschlossen werden. Der Beleg lautet `Block <Name> <TT.MM.JJJJ> marken=0`
und nennt die gemessenen Programme. Er setzt `lader=0` voraus.

## Grenze

Der Block sieht nur, was in seiner Laufzeit geladen wird:
- die statischen und verzögerten Importe beim Start;
- was die Dienste in den ersten Sekunden laden;
- was `-Waehrend` auslöst.

Eine Bibliothek, die ein Programm erst später mit bloßem Namen lädt, deckt `dllsuche::haerten` (Punkt 1). Der Block misst sie
nur, wenn `-Waehrend` den Weg dorthin geht.
