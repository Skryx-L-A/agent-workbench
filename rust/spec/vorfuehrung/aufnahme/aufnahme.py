#!/usr/bin/env python3
"""Rekorder fuer den Copilot-Start (Projektentscheid, 21.11.2026): EIN Video aus Titel, Live-Ansicht der
Bruecke der VM und Schlussseite. Laeuft auf dem Messrechner mit Python-Playwright (chromium headless), nie am Mac.

NUR ZUSEHEN, technisch erzwungen (Projektentscheid, 21.11.2026): POST /starten wird immer abgebrochen. POST /eingabe geht
nur mit dem JSON-Koerper art "Abo" durch (das Abo der Ansicht laeuft selbst ueber /eingabe, seite-netz.js:22); jede andere
Art und jeder Koerper ohne JSON wird abgebrochen und mit der Art gezaehlt (aufnahme.json "blockiert", erwartet leer; rc 5
bei jeder Art ausser "Groesse", die nur genannt wird). Der Rekorder klickt nur die Sitzung in der Liste an (Ansicht 2a: #liste button[data-testid="sitzung-<id>"], data-zustand) und tippt nie.
--gegenprobe-eingabe (nur Probe mit Attrappe): nach dem ersten Raster schickt die Seite genau einen fetch POST /eingabe mit
art "Text"; erwartet: geblockt, gezaehlt, das Raster laeuft weiter. --schluss-text (mehrfach): Zeile oben auf der Schlussseite.
Beleg der Groesse (Berichtigung nach Probe 1, 21.11.): Die Sitzungsliste des Dienstes traegt keine Groesse (dienst.rs
liste_nachricht), und das Raster kommt als Binaerrahmen. Gemessen wird darum die Zahl der Rasterzeilen im DOM
(ZEILEN: die vertraglichen Merkmale terminal-raster und terminal-zeile-<n>, Vertrag seite SE7; alt: #raster-inhalt .raster-zeile, seit dem Umbau der Ansicht vom 26.11.2026 ohne Treffer) bei jeder Runde; sie steht in
groessen.txt und muss vom ersten Raster bis zum Ende gleich bleiben (rc 6). Die Spaltenzahl zeigt das DOM nicht; aufnahme.json
nennt dazu die Spalten und Zeilen, die das eigene Abo verlangt hat ("abo"). Bleibt das Raster nach der Wahl der Sitzung 30 s
leer, endet der Rekorder sofort mit rc 8 und der Zeile "aufnahme: Groesse der Sitzung nicht lesbar".

Port und Token der Bruecke liest der Rekorder selbst ueber ssh aus der VM (Ausgabe nur im Speicher). Das Token geht nie
in argv, eine Datei, ein Log oder ins Bild (Adresse nur im Browser, kein Adressbalken im Video). Mit --erst-nach-wechsel
verbindet er erst, wenn Port oder Token vom Stand beim Start abweichen (werkbank-probelauf startet Kern und Bruecke neu);
bis dahin steht die Titelseite. Aendern sie sich spaeter erneut, baut er Weiterleitung und Seite neu.

Aufruf (auf dem Messrechner):
  cd /var/tmp/wb-aufnahme && python3 aufnahme.py --ssh "<ssh-Optionen und Ziel der VM>" --laeufer-log <Pfad in der VM> --ergebnis <Pfad in der VM>
      --aus <Ordner auf dem Messrechner> --stand <development-Kopf> [--laufzeit /run/user/1000] [--erst-nach-wechsel]
      [--breite 1600 --hoehe 900] [--max-s 2400]
stdout: "BEREIT" (Titel laeuft, Aufnahme steht; erst dann darf der Laeufer starten), "VERBUNDEN <port>", "SITZUNG <id>",
"BEENDET", "FERTIG rc=<n> blockiert=<arten|-> groessen=<a>".
Ohne -I: playwright liegt auf dem Messrechner im User-Site; am Messrechner liegt der Ordner mit aufnahme.py, pruefen.py und schnitt.sh (im Repo nur aufnahme.py, sein Test und README.md).
Ende: Sobald das Laeufer-Log eine Zeile "rc=" hat, holt der Rekorder Log und Ergebnisdatei (nach <aus>/laeufer.txt und
<aus>/ergebnis.txt, 0600), zeigt sie auf der Schlussseite und schliesst. Video: <aus>/roh.webm.
Exit: 0 fertig, 2 Aufruf, 3 keine Verbindung zur Bruecke, 4 Zeitgrenze, 5 Eingabe-Versuch blockiert (bzw. Gegenprobe gesendet,
aber nicht wie erwartet blockiert), 6 Groesse (Rasterzeilen) geaendert, 8 Groesse der Sitzung nicht lesbar,
7 Token der Bruecke in einer abgelegten Datei, 10 Gegenprobe nicht gesendet (Positivkontrolle fehlt; nie gruen).
Gegenprobe (Entscheid des Orchestrators, 29.11.2026): Sie geht sofort nach der Wahl der Sitzung hinaus, nicht erst, wenn das Raster Text
zeigt. alt: „nach dem ersten Raster“. Grund: Im Gesamtlauf auf m1u dauerte S1 4,3 s; das Raster zeigte nie Zeilen, die
Gegenprobe ging nie hinaus, und rc 5 sah aus wie „nicht blockiert“. Das Urteil steht in `urteil` (Test: test_aufnahme_urteil.py).
"""
import argparse
import datetime
import html
import json
import os
import re
import glob
import shlex
import socket
import subprocess
import sys
import time

try:
    from playwright.sync_api import sync_playwright
except ImportError:  # nur fuer den Test von `urteil` ohne Playwright; main braucht es
    sync_playwright = None

RC_OHNE_GEGENPROBE = 10


def urteil(rc, funde, blockiert, gegenprobe_eingabe, gegenprobe, groessen):
    """Der Endcode aus dem Stand am Ende (in dieser Reihenfolge): ein frueher Fehler bleibt; Token in einer Datei 7; mit
    --gegenprobe-eingabe und ohne gesendete Gegenprobe 10 (fehlende Positivkontrolle, nie gruen); eine andere Liste der
    blockierten Arten als erwartet, oder eine Gegenprobe, die nicht `abgebrochen` meldet, 5; mehr als eine Groesse 6; keine 8."""
    if rc != 0:
        return rc
    if funde:
        return 7
    if gegenprobe_eingabe and gegenprobe is None:
        return RC_OHNE_GEGENPROBE
    erwartet = ["Text"] if gegenprobe_eingabe else []
    if [b for b in blockiert if b != "Groesse"] != erwartet or (gegenprobe_eingabe and gegenprobe != "abgebrochen"):
        return 5
    if len(groessen) > 1:
        return 6
    if not groessen:
        return 8
    return 0

TITEL = """<!doctype html><html><head><meta charset="utf-8"><style>
body{margin:0;height:100vh;display:flex;align-items:center;justify-content:center;background:#10141a;color:#e8edf3;
font-family:"DejaVu Sans",sans-serif}
main{text-align:center} h1{font-size:54px;margin:0 0 28px} p{font-size:30px;margin:10px 0;color:#b8c4d0}
</style></head><body><main><h1>Werkbank: Copilot-Pr&uuml;fung</h1><p>%s</p><p>Stand: development %s</p>
<p>Cloud-Route, Teilumfang</p><p id="w" style="font-size:22px;color:#7f8c99">%s</p></main></body></html>"""

SCHLUSS = """<!doctype html><html><head><meta charset="utf-8"><style>
body{margin:0;background:#10141a;color:#e8edf3;font-family:"DejaVu Sans Mono",monospace}
h2{font-family:"DejaVu Sans",sans-serif;font-size:28px;margin:24px 32px 8px;color:#9fd3ff}
pre{font-size:17px;line-height:1.35;margin:0 32px 16px;white-space:pre-wrap;word-break:break-all}
.treffer{background:#2d4a22;color:#d8ffc8} .hinweis{font-family:"DejaVu Sans",sans-serif;font-size:24px;margin:24px 32px 0;color:#ffd38a}
</style></head><body>%s<h2>Ausgabe des L&auml;ufers</h2><pre>%s</pre><h2>Ergebnisdatei</h2><pre>%s</pre></body></html>"""

# Eintrag der Sitzungsliste in der Ansicht 2a: button.orch-zeile mit data-testid "sitzung-<id>" und data-zustand "laeuft" oder
# "beendet" in ul#liste (oberflaeche.rs sitzungszeile); so waehlt auch der Laeufer (testid "sitzung-{id}"). Der Eintrag
# "sitzung-start" (Knopf Starten) und die Liste selbst ("sitzung-liste") liegen nicht in #liste als button.
RASTER = '[data-testid="terminal-raster"]'  # Container des Hauptterminals (Vertrag seite SE7)
ZEILEN = RASTER + ' [data-testid^="terminal-zeile-"]'  # je Zeile des Rasters ein Element, Text = textContent

LISTE_LAEUFT = '#liste button[data-testid^="sitzung-"][data-zustand="laeuft"]'

# Gegenprobe des Filters: genau ein Text-Ereignis aus der Seite; der Filter muss es abbrechen (fetch scheitert).
GEGENPROBE = """async (sid) => {
  try {
    await fetch('/eingabe', {method: 'POST', headers: {'Content-Type': 'application/json'},
                             body: JSON.stringify({art: 'Text', sitzung: sid, text: 'gegenprobe'})});
    return 'durchgelassen';
  } catch (e) { return 'abgebrochen'; }
}"""

def ssh(args, befehl, frist=15):
    try:
        r = subprocess.run(["ssh", "-o", "BatchMode=yes", "-o", "ConnectTimeout=5", *args, befehl],
                           capture_output=True, text=True, timeout=frist)
    except subprocess.TimeoutExpired:
        return 124, ""
    return r.returncode, r.stdout


def bruecke_lesen(args, laufzeit):
    rc, out = ssh(args, "cat %s/werkbank/bruecke.port; echo; cat %s/werkbank/bruecke.token"
                  % (shlex.quote(laufzeit), shlex.quote(laufzeit)))
    teile = out.split()
    if rc != 0 or len(teile) != 2 or not teile[0].isdigit() or not re.fullmatch(r"[0-9a-f]{64}", teile[1]):
        return None
    return int(teile[0]), teile[1]


def chrome_pfad(wahl):
    # Python-Playwright 1.60 erwartet headless_shell-1223, auf dem Messrechner liegt 1243 (gemessen 21.11.); der neueste vorhandene reicht.
    if wahl:
        return wahl
    kand = sorted(glob.glob(os.path.expanduser("~/.cache/ms-playwright/chromium_headless_shell-*/*/chrome-headless-shell")))
    return kand[-1] if kand else None


def port_offen(p, frist=10.0):
    ende = time.time() + frist
    while time.time() < ende:
        try:
            with socket.create_connection(("127.0.0.1", p), timeout=1):
                return True
        except OSError:
            time.sleep(0.3)
    return False


def lesen(pfad, grenze=200_000):
    try:
        with open(pfad, encoding="utf-8", errors="replace") as f:
            return f.read(grenze)
    except OSError:
        return "(fehlt: %s)" % os.path.basename(pfad)


def markieren(text):
    return "\n".join('<span class="treffer">%s</span>' % z if re.search(r"treffer", z, re.I) else z
                     for z in html.escape(text).splitlines())


def main():
    if sync_playwright is None:
        print("aufnahme: Playwright fehlt", file=sys.stderr)
        return 2
    a = argparse.ArgumentParser()
    a.add_argument("--ssh", required=True)
    a.add_argument("--laeufer-log", required=True)
    a.add_argument("--ergebnis", required=True)
    a.add_argument("--aus", required=True)
    a.add_argument("--stand", required=True)
    a.add_argument("--laufzeit", default="/run/user/1000")
    a.add_argument("--erst-nach-wechsel", action="store_true")
    a.add_argument("--breite", type=int, default=1600)
    a.add_argument("--hoehe", type=int, default=900)
    a.add_argument("--max-s", type=int, default=2400)
    a.add_argument("--chrome", default=None)
    a.add_argument("--gegenprobe-eingabe", action="store_true")
    a.add_argument("--schluss-text", action="append", default=[])
    o = a.parse_args()
    if o.breite < 1280 or o.hoehe < 720:
        print("aufnahme: mindestens 1280x720", file=sys.stderr)
        return 2
    sargs = shlex.split(o.ssh)
    os.umask(0o077)
    os.makedirs(o.aus, exist_ok=True)
    raster = open(os.path.join(o.aus, "raster.txt"), "w", encoding="utf-8")
    groessen_log = open(os.path.join(o.aus, "groessen.txt"), "w", encoding="utf-8")
    beginn = time.time()
    start = bruecke_lesen(sargs, o.laufzeit) if o.erst_nach_wechsel else None
    aktuell, weiter = None, None
    blockiert = []
    rc = 0
    gewaehlt, beendet, groessen_je = None, False, {}
    gegenprobe = None
    abo = []
    zeilen_alt, gewaehlt_seit = None, None
    tokens = set()
    with sync_playwright() as pw:
        browser = pw.chromium.launch(headless=True, executable_path=chrome_pfad(o.chrome))
        browser_version = browser.version
        ctx = browser.new_context(viewport={"width": o.breite, "height": o.hoehe},
                                  record_video_dir=os.path.join(o.aus, "roh"),
                                  record_video_size={"width": o.breite, "height": o.hoehe})

        def sperren(route):
            ziel = route.request.url.split("#")[0].split("?")[0].rsplit("/", 1)[-1]
            if ziel == "eingabe" and route.request.method == "POST":
                try:
                    koerper = json.loads(route.request.post_data or "")
                    art = koerper.get("art") if isinstance(koerper, dict) else None
                except ValueError:
                    art = None
                if art == "Abo":
                    abo.append([koerper.get("spalten"), koerper.get("zeilen")])
                    route.continue_()
                    return
                blockiert.append(art if isinstance(art, str) and re.fullmatch(r"[A-Za-z]{1,40}", art) else "kein-JSON-oder-ohne-art")
            else:
                blockiert.append("%s-%s" % (route.request.method, ziel))
            route.abort()
        ctx.route(re.compile(r"^http://127\.0\.0\.1:\d+/(eingabe|starten)(\?.*)?$"), sperren)
        seite = ctx.new_page()
        datum = datetime.datetime.now().strftime("%d.%m.%Y %H:%M")
        seite.set_content(TITEL % (html.escape(datum), html.escape(o.stand), "Warte auf den Start des Laufs"))
        print("BEREIT", flush=True)
        seite.wait_for_timeout(3000)
        try:
            while True:
                jetzt = time.time()
                if jetzt - beginn > o.max_s:
                    print("aufnahme: Zeitgrenze erreicht", file=sys.stderr)
                    rc = 4
                    break
                stand = bruecke_lesen(sargs, o.laufzeit)
                if stand is not None and stand != aktuell and (start is None or stand != start):
                    tokens.add(stand[1])
                    if weiter is not None:
                        weiter.terminate()
                        weiter.wait(timeout=5)
                    p = stand[0]
                    # Ein fremder Dienst auf demselben Port des Messrechners bekaeme sonst Seite und Token zu sehen.
                    if port_offen(p, 0.5):
                        print("aufnahme: Port %d auf dem Messrechner schon belegt, keine Weiterleitung" % p, file=sys.stderr)
                        rc = 3
                        break
                    weiter = subprocess.Popen(["ssh", "-o", "BatchMode=yes", "-o", "ExitOnForwardFailure=yes", *sargs,
                                               "-N", "-L", "127.0.0.1:%d:127.0.0.1:%d" % (p, p)],
                                              stdin=subprocess.DEVNULL, stdout=subprocess.DEVNULL,
                                              stderr=subprocess.DEVNULL)
                    if not port_offen(p) or weiter.poll() is not None:
                        print("aufnahme: Weiterleitung auf %d steht nicht" % p, file=sys.stderr)
                        rc = 3
                        break
                    seite.goto("http://127.0.0.1:%d/#t=%s" % (p, stand[1]), wait_until="load", timeout=15000)
                    seite.wait_for_selector(RASTER, state="attached", timeout=15000)
                    aktuell, gewaehlt = stand, None
                    print("VERBUNDEN %d" % p, flush=True)
                if aktuell is not None:
                    if gewaehlt is None:
                        knopf = seite.query_selector(LISTE_LAEUFT)
                        if knopf is not None:
                            gewaehlt = knopf.get_attribute("data-testid")
                            gewaehlt_seit = jetzt
                            knopf.click()
                            print("SITZUNG %s" % gewaehlt, flush=True)
                            if o.gegenprobe_eingabe and gegenprobe is None:
                                # sofort nach der Wahl, auch wenn die Sitzung gleich endet (Entscheid des Orchestrators, 29.11.2026)
                                try:
                                    gegenprobe = seite.evaluate(GEGENPROBE, gewaehlt[len("sitzung-"):])
                                except Exception as e:  # Seite weg: nicht gesendet, urteil gibt dann rc 10
                                    print("aufnahme: Gegenprobe nicht gesendet (%s)" % type(e).__name__, file=sys.stderr, flush=True)
                                else:
                                    print("GEGENPROBE geschickt: %s" % gegenprobe, flush=True)
                    elif not beendet:
                        k = seite.query_selector('#liste button[data-testid="%s"]' % gewaehlt)
                        if k is not None and k.get_attribute("data-zustand") == "beendet":
                            beendet = True
                            print("BEENDET", flush=True)
                    # je Rasterzeile eine Textzeile: pruefen.py braucht das Zeilenende (umgebrochene Token)
                    text = seite.eval_on_selector_all(ZEILEN,
                                                      "e => e.map(d => d.textContent).join('\\n')") or ""
                    raster.write("=== %.1f\n%s\n" % (jetzt - beginn, text))
                    raster.flush()
                    if gewaehlt is not None:
                        n = seite.eval_on_selector_all(ZEILEN, "e => e.length") or 0
                        if n > 0:
                            groessen_je.setdefault(gewaehlt[len("sitzung-"):], set()).add(n)
                            if n != zeilen_alt:
                                groessen_log.write("%.1f %s zeilen=%d\n" % (jetzt - beginn, gewaehlt, n))
                                groessen_log.flush()
                                zeilen_alt = n
                        elif not groessen_je and jetzt - gewaehlt_seit > 30:
                            print("aufnahme: Groesse der Sitzung nicht lesbar", file=sys.stderr, flush=True)
                            rc = 8
                            break
                lrc, zeilen = ssh(sargs, "grep -c '^rc=' %s 2>/dev/null || true" % shlex.quote(o.laeufer_log))
                if lrc == 0 and zeilen.strip().isdigit() and int(zeilen.strip()) > 0:
                    break
                seite.wait_for_timeout(2000)
            for quelle, ziel in ((o.laeufer_log, "laeufer.txt"), (o.ergebnis, "ergebnis.txt")):
                _, inhalt = ssh(sargs, "cat %s 2>/dev/null || true" % shlex.quote(quelle))
                with open(os.path.join(o.aus, ziel), "w", encoding="utf-8") as f:
                    f.write(inhalt)
            hinweis = "".join('<p class="hinweis">%s</p>' % html.escape(t) for t in o.schluss_text)
            if rc == 4:
                hinweis += '<p class="hinweis">Aufnahme nach %d s beendet: Der Lauf hat bis dahin kein Ende gemeldet.</p>' % o.max_s
            elif rc == 8:
                hinweis += '<p class="hinweis">Aufnahme beendet: Die Groesse der Sitzung war nicht lesbar.</p>'
            elif rc == 3:
                hinweis += '<p class="hinweis">Aufnahme beendet: Die Verbindung zur Seite kam nicht zustande.</p>'
            seite.set_content(SCHLUSS % (hinweis, markieren(lesen(os.path.join(o.aus, "laeufer.txt"))),
                                         markieren(lesen(os.path.join(o.aus, "ergebnis.txt")))))
            seite.wait_for_timeout(4000)
            hoehe = seite.evaluate("document.body.scrollHeight")
            y = 0
            while y + o.hoehe < hoehe:
                y += int(o.hoehe * 0.8)
                seite.evaluate("y => window.scrollTo(0, y)", y)
                seite.wait_for_timeout(5000)
            seite.wait_for_timeout(2000)
        finally:
            video = seite.video
            ctx.close()
            browser.close()
            if weiter is not None:
                weiter.terminate()
                weiter.wait(timeout=5)
            if video is not None:
                os.replace(video.path(), os.path.join(o.aus, "roh.webm"))
                try:
                    os.rmdir(os.path.join(o.aus, "roh"))
                except OSError:
                    pass
            raster.close()
            groessen_log.close()
    # Das Token der Bruecke darf in keiner abgelegten Textdatei stehen (nur Zahl ausgeben, nie das Token).
    funde = 0
    for name in ("raster.txt", "laeufer.txt", "ergebnis.txt", "groessen.txt"):
        inhalt = lesen(os.path.join(o.aus, name), 50_000_000)
        funde += sum(inhalt.count(t) for t in tokens)
    tokens.clear()
    groessen = groessen_je.get((gewaehlt or "")[len("sitzung-"):], set())
    rc = urteil(rc, funde, blockiert, o.gegenprobe_eingabe, gegenprobe, groessen)
    with open(os.path.join(o.aus, "aufnahme.json"), "w", encoding="utf-8") as f:
        json.dump({"rc": rc, "blockiert": blockiert, "gegenprobe_eingabe": gegenprobe, "groessen": sorted(groessen), "abo": abo, "sitzung": gewaehlt,
                   "token_in_dateien": funde, "browser": browser_version}, f, ensure_ascii=False, indent=1)
    print("FERTIG rc=%d blockiert=%s groessen=%s token_in_dateien=%d"
          % (rc, ",".join(blockiert) or "-", ",".join(str(g) for g in sorted(groessen)) or "-", funde), flush=True)
    return rc


if __name__ == "__main__":
    sys.exit(main())
