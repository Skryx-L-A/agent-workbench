// TESTFENSTER NEHMEN WEDER FOKUS NOCH SICHT.
//
// Anlass: kopflose Suiten (test-fenster-spiegel-groesse, test-app-groessensprung,
// test-app-tab-ueberholt, test-app-tab-zweifenster) legten ein Fenster vor die
// Fenster des Menschen, obwohl das Hauptfenster mit show:false entsteht. Sie rufen
// `ctl fenster maximieren`, und `maximize()` zeigt unter macOS ein verstecktes
// Fenster. Die Regel: Tests duerfen laufen, solange sie dem Menschen am Mac nicht
// die Sicht auf seine Fenster nehmen.
//
// Die EINE Stelle dafuer ist hier, nicht je Fenster: unter `WB_TESTUMGEBUNG=1`
// (run-all, Testheimat; ein Live-Start setzt sie nie) behandelt
// `testfensterZaehmen` jedes BrowserWindow, sobald es entsteht
// ('browser-window-created' kommt synchron aus dem Konstruktor, vor jedem
// show): Deckkraft 0, klickdurchlaessig, `show()` wird `showInactive()`,
// `focus()`/`moveTop()` tun nichts, Deckkraft und Klickdurchlass lassen sich
// nicht zuruecksetzen. Dazu bleibt das Dock versteckt (die App ist "Zubehoer"
// und wird nicht aktiv), `app.dock.show()` und `app.focus()` tun nichts.
//
// Warum Deckkraft 0 und nicht neben die Bildschirme: `maximize()` legt das
// Fenster auf seinen Bildschirm zurueck. Rahmen, Inhaltsgroesse, Zoom und
// `capturePage()` haengen nicht an der Deckkraft; die Suiten messen genau
// diese und bleiben deshalb, was sie waren. Der Fokuswaechter
// (shell/tests/fokus-waechter.py) zaehlt ein Fenster mit Deckkraft 0 nicht als
// sichtbar -- so wie ein Mensch es nicht sieht.
//
// DAS HID-TOR IM STARTWEG (auch ein Direktlauf ohne run-all brachte ein Fenster
// in die Sicht des Menschen). Jeder Weg, auf dem
// ein Fenster der Testumgebung auf den Bildschirm kommt -- show(),
// showInactive(), maximize(), setFullScreen(true) --, fragt vorher den
// HID-Leerlauf: unter 600 s endet der Kern sofort mit "WARTET: Mensch am
// Rechner" und Exit 77, ohne das Fenster zu zeigen. Danach misst ein Begleiter
// jede Sekunde weiter und beendet den Kern bei jeder Eingabe (Leerlauf < 3 s)
// ebenso. Dieselben Schwellen wie shell/tests/lib-mensch-leerlauf.sh, dieselben
// Attrappen der Messung (WB_HID_LEERLAUF_S, WB_HID_LEERLAUF_DATEI).
//
// Typen nur als `import type`: das Modul laeuft in test-app-testfenster.sh
// ohne Electron gegen Attrappen.
import type { App, BrowserWindow } from 'electron';
import { execFileSync } from 'node:child_process';
import { closeSync, constants as fsKonstanten, fstatSync, lstatSync, openSync, readdirSync, readFileSync, readSync } from 'node:fs';
import { userInfo } from 'node:os';
import { join } from 'node:path';

/** Ob dieser Prozess ein Kern der Testumgebung ist. */
export function istTestumgebung(env: NodeJS.ProcessEnv): boolean {
  return env.WB_TESTUMGEBUNG === '1';
}

/** Die feste Erkennungszeile der Testmarke (wie shell/tests/testmaschine_marke.py und shell/wb-ausrollen). */
export const TESTMARKE_ZEILE = 'wb-testumgebung: Testheimat, Ausrollen dieses Stands erlaubt';

/**
 * Ob diese Maschine eine Testmaschine ist (26.10.2026, Entscheidung Hauptagent; dieselbe Regel wie
 * shell/tests/testmaschine_marke.py): `<heim>/.wb-testumgebung` ist eine regulaere Datei (kein Link) mit genau
 * einem Link, gehoert `eigentuemer` (root), ist weder gruppen- noch weltschreibbar und traegt als erste Zeile
 * TESTMARKE_ZEILE. `heim` ist die Heimat laut Benutzerdatenbank (os.userInfo), nie $HOME; nur root legt die
 * Marke an. Die Parameter sind die Testnaht im Repo-Stand, keine Umgebungsvariable.
 */
export function testmaschineMarkiert(heim: string = userInfo().homedir, eigentuemer = 0): boolean {
  let fd: number;
  try {
    fd = openSync(join(heim, '.wb-testumgebung'), fsKonstanten.O_RDONLY | fsKonstanten.O_NOFOLLOW | fsKonstanten.O_NONBLOCK);
  } catch {
    return false;
  }
  try {
    const s = fstatSync(fd);
    if (!s.isFile() || s.nlink !== 1 || s.uid !== eigentuemer || (s.mode & 0o022) !== 0) return false;
    const puffer = Buffer.alloc(4096);
    const n = readSync(fd, puffer, 0, puffer.length, 0);
    return puffer.subarray(0, n).toString('utf8').split('\n')[0] === TESTMARKE_ZEILE;
  } catch {
    return false;
  } finally {
    closeSync(fd);
  }
}

/** Programmname wie `ps -o comm=` in mensch_prozess_name: ohne Pfad, bis zum ersten Leerzeichen. */
function prozessName(pid: number): string {
  const c = readFileSync(`/proc/${pid}/comm`, 'utf8').split('\n')[0];
  return c.slice(c.lastIndexOf('/') + 1).split(' ')[0];
}

/** Ob an `pfad` nichts liegt, auch kein haengender Verweis. Nur "fehlt" (ENOENT) zaehlt; jeder andere Fehler wirft. */
function nichtsDa(pfad: string): boolean {
  try {
    lstatSync(pfad);
    return false;
  } catch (e) {
    if ((e as NodeJS.ErrnoException).code === 'ENOENT') return true;
    throw e;
  }
}

/** Ordner, kein Verweis, Besitzer ist der effektive Nutzer (`[ -d ] && [ ! -L ] && [ -O ]`). */
function eigenerOrdner(pfad: string): boolean {
  const s = lstatSync(pfad);
  return s.isDirectory() && s.uid === process.geteuid?.();
}

/**
 * Laufzeitordner (14.12.2026, Entscheid des Orchestrators, K1; wie die Shell): `<d>/laufzeit` ist ein eigener Ordner,
 * kein Verweis. `lz` ist genau dieser Ordner oder ein eigener Unterordner genau eine Ebene darin (kein ".", kein "..",
 * kein "/" im Namen): Ordner, kein Verweis, eigener Besitz, keine Rechte fuer Gruppe und Welt. Jeder Lesefehler wirft.
 */
function laufzeitGilt(lz: string | undefined, d: string): boolean {
  const basis = `${d}/laufzeit`;
  if (!eigenerOrdner(basis)) return false;
  if (lz === basis) return true;
  if (lz === undefined || !lz.startsWith(`${basis}/`)) return false;
  const name = lz.slice(basis.length + 1);
  if (name === '' || name === '.' || name === '..' || name.includes('/')) return false;
  const s = lstatSync(lz);
  return s.isDirectory() && s.uid === process.geteuid?.() && (s.mode & 0o077) === 0;
}

/** Leerraum am Rand wie in eigene_testanzeige_gilt: nur die ASCII-Zeichen von [:space:]. */
const LEERRAUM_RAND = /^[ \t\n\v\f\r]+|[ \t\n\v\f\r]+$/g;

/**
 * Ob /tmp/.X<n>-lock die PID `wp` traegt (wie die Shell): regulaere Datei, kein Verweis (lstat, dann O_NOFOLLOW),
 * eigener Besitz; kein NUL; ohne Leerraum am Rand nur Ziffern, hoechstens 10, dezimal gelesen (fuehrende Nullen
 * erlaubt, nie oktal). Jeder Lesefehler wirft.
 */
function lockTraegt(n: string, wp: string): boolean {
  const pfad = `/tmp/.X${n}-lock`;
  if (!lstatSync(pfad).isFile()) return false;
  const fd = openSync(pfad, fsKonstanten.O_RDONLY | fsKonstanten.O_NOFOLLOW | fsKonstanten.O_NONBLOCK);
  try {
    const s = fstatSync(fd);
    if (!s.isFile() || s.uid !== process.geteuid?.()) return false;
    const inhalt = readFileSync(fd, 'latin1');
    if (inhalt.includes('\0')) return false;
    const v = inhalt.replace(LEERRAUM_RAND, '');
    return /^[0-9]{1,10}$/.test(v) && String(parseInt(v, 10)) === wp;
  } finally {
    closeSync(fd);
  }
}

/**
 * Jedes Xwayland-Kind von `wp` (PPID aus /proc/<pid>/stat, Name aus /proc/<pid>/comm) muss als argv[1] genau `x`
 * tragen. Ein Prozess, der beim Durchsehen verschwindet, zaehlt nicht (wie pgrep -P und ps in der Shell). Die
 * Kommandozeile eines Xwayland-Kinds muss lesbar sein; sonst wirft sie, und das Tor gilt.
 */
function xwaylandKinderPassen(wp: string, x: string): boolean {
  for (const e of readdirSync('/proc')) {
    if (!/^[0-9]+$/.test(e)) continue;
    let name: string;
    try {
      const stat = readFileSync(`/proc/${e}/stat`, 'latin1');
      if (stat.slice(stat.lastIndexOf(')') + 2).split(' ')[1] !== wp) continue;
      name = prozessName(Number(e));
    } catch {
      continue;
    }
    if (name !== 'Xwayland') continue;
    // NUL-getrennt, jedes Argument mit NUL am Ende: argv[1] gibt es erst ab drei Teilen.
    const argv = readFileSync(`/proc/${e}/cmdline`, 'latin1').split('\0');
    if (argv.length < 3 || argv[1] !== x) return false;
  }
  return true;
}

/**
 * DIE EIGENE TESTANZEIGE (14.12.2026, Entscheid des Orchestrators, Vorschlag A): die Zwillingsregel zu
 * eigene_testanzeige_gilt in shell/tests/lib-mensch-leerlauf.sh. Unter Linux startet run-all.sh eine eigene headless
 * Anzeige (weston mit Xwayland), einen eigenen Session-Bus und einen eigenen Laufzeitordner, ohne Ton, und gibt der
 * Fenster-Suite die Marke WB_EIGENE_TESTANZEIGE ("<wayland>|<display>|<bus>|<weston-pid>|<bus-pid>"). Ein Fenster dort
 * erscheint nie im Fokus des Menschen. Nur wenn alles passt, gilt das Tor nicht: genau 5 Felder; WAYLAND_DISPLAY,
 * DISPLAY und DBUS_SESSION_BUS_ADDRESS gleich der Marke; Ordner genau /var/tmp/wb-testanzeige.XXXXXX (Ordner, kein
 * Verweis, eigener Besitz); Bus unix:path=<ordner>/bus; DISPLAY :N, nicht :0; beide Sockets da; weston und dbus-daemon
 * leben unter diesen PIDs; Ton (PULSE_SERVER, PIPEWIRE_REMOTE) und ydotool an leeren Orten im Ordner; keine
 * Hyprland-Steuerung; XDG_RUNTIME_DIR = <ordner>/laufzeit oder ein eigener 0700-Unterordner genau eine Ebene darin
 * (laufzeitGilt, K1 vom 14.12.2026). Seit dem zweiten Entscheid vom 14.12.2026 dazu: beide Sockets
 * am Pfad selbst, kein Verweis; DISPLAY :N gehoert dieser weston (/tmp/.X<N>-lock ist eine eigene Datei, kein Verweis,
 * und traegt dezimal ihre PID; /tmp/.X11-unix/X<N> ist ein Socket am Pfad selbst; ein Xwayland-Kind der weston traegt
 * argv[1] = DISPLAY). Fail closed: jeder Lesefehler (/proc, stat, Socket) heisst
 * "Tor gilt". Ein angehaengtes "|" oder eine zweite Zeile in der Marke und ein Verweis am Ton-Ort heissen "Tor gilt"
 * (seit 197d9402a auch in der Shell).
 * Die Faelle stehen EINMAL in shell/tests/daten/eigene-testanzeige-faelle.tsv; test-mensch-tor-eigene-anzeige.sh prueft
 * mit ihnen die Shell, test-app-testfenster.sh diese Funktion. Ein neuer Fall kommt nur dort hinein.
 */
export function eigeneTestanzeigeGilt(env: NodeJS.ProcessEnv, plattform: string): boolean {
  if (plattform !== 'linux') return false;
  try {
    const m = env.WB_EIGENE_TESTANZEIGE ?? '';
    const felder = m.split('|');
    if (!m || m.includes('\n') || felder.length !== 5) return false;
    const [w, x, b, wp, bp] = felder;
    if (w !== (env.WAYLAND_DISPLAY ?? '') || x !== (env.DISPLAY ?? '') || b !== (env.DBUS_SESSION_BUS_ADDRESS ?? '')) return false;
    // Wie das Muster der Shell: /var/tmp/wb-testanzeige.*/wbtest-anzeige-* (ein * deckt auch "/"), dann keine tiefere Ebene.
    if (!/^\/var\/tmp\/wb-testanzeige\..*\/wbtest-anzeige-/s.test(w)) return false;
    const d = w.slice(0, w.lastIndexOf('/'));
    if (d.split('/').length > 4) return false;
    if (b !== `unix:path=${d}/bus`) return false;
    if (x === ':0' || x.startsWith(':0.') || !/^:[0-9]/.test(x)) return false;
    // PIDs ohne fuehrende Null wie die Shell (task T1, 14.12.2026): ps liest "0555545" oktal, Number() dezimal.
    if (!/^[1-9][0-9]*$/.test(wp) || !/^[1-9][0-9]*$/.test(bp)) return false;
    // Sockets am Pfad selbst, kein Verweis auf einen fremden (14.12.2026, Entscheid des Orchestrators; Shell -S und ! -L).
    if (!eigenerOrdner(d) || !lstatSync(w).isSocket() || !lstatSync(`${d}/bus`).isSocket()) return false;
    // DISPLAY gehoert der weston der Marke (14.12.2026, Entscheid des Hauptagenten, gemessen auf peer): weston schreibt
    // seine PID in /tmp/.X<N>-lock und haelt /tmp/.X11-unix/X<N> selbst. N ist DISPLAY ohne ":" und ohne ".<screen>".
    const n = x.slice(1).split('.')[0];
    // N ohne fuehrende Null (task T3): Xlib liest ":0600" als Anzeige 600, die Regel pruefte /tmp/.X0600-lock.
    if (!/^[1-9][0-9]*$/.test(n) || !lockTraegt(n, wp) || !lstatSync(`/tmp/.X11-unix/X${n}`).isSocket()) return false;
    if (env.PULSE_SERVER !== `unix:${d}/kein-ton` || env.PIPEWIRE_REMOTE !== `${d}/kein-ton` || !nichtsDa(`${d}/kein-ton`)) return false;
    if (env.HYPRLAND_INSTANCE_SIGNATURE !== undefined) return false;
    // WAYLAND_SOCKET (task T5): libwayland nimmt einen geerbten Socket vor WAYLAND_DISPLAY; gesetzt, auch leer: Tor.
    if (env.WAYLAND_SOCKET !== undefined) return false;
    if (env.YDOTOOL_SOCKET !== `${d}/kein-ydotool` || !nichtsDa(`${d}/kein-ydotool`)) return false;
    if (!laufzeitGilt(env.XDG_RUNTIME_DIR, d)) return false;
    process.kill(Number(wp), 0);
    process.kill(Number(bp), 0);
    if (prozessName(Number(wp)) !== 'weston' || prozessName(Number(bp)) !== 'dbus-daemon') return false;
    // Xwayland startet erst beim ersten X-Client. Laeuft schon ein Xwayland-Kind der weston, muss es genau diese
    // Anzeige bedienen; fehlt es, hat das Lock entschieden.
    return xwaylandKinderPassen(wp, x);
  } catch {
    return false;
  }
}

/**
 * DIE PLATTFORMREGEL (26.10.2026, Entscheidung Hauptagent), dieselbe wie mensch_tor_noetig in
 * shell/tests/lib-mensch-leerlauf.sh: auf einer Testmaschine (`testmaschine`, root-eigene Testmarke) nie,
 * dort sitzt niemand; sonst auf macOS immer, auf Linux nur mit grafischer Sitzung (DISPLAY oder
 * WAYLAND_DISPLAY). Ohne sie (ssh) hat niemand eine Sicht. Die Zaehmung der Fenster gilt unabhaengig davon.
 *
 * EIGENE TESTANZEIGE (14.12.2026, Entscheid des Orchestrators, Vorschlag A): unter Linux gilt das Tor auch dann
 * nicht, wenn eigeneTestanzeigeGilt zutrifft -- die Zwillingsregel zu eigene_testanzeige_gilt in
 * shell/tests/lib-mensch-leerlauf.sh, Faelle in shell/tests/daten/eigene-testanzeige-faelle.tsv. Die Wirkung bleibt
 * auf Linux unter WB_TESTUMGEBUNG=1 beschraenkt: torNoetig fragt nur testfensterZaehmen, und nur in der Testumgebung.
 * Eine feste Suitenliste, die unter Linux trotz passender Marke am Tor hielt, gibt es nicht mehr (Entscheid des
 * Orchestrators, 14.12.2026); Shell und Kern urteilen allein nach der Marke.
 */
export function torNoetig(
  env: NodeJS.ProcessEnv, plattform: string, testmaschine: boolean = testmaschineMarkiert(), argv: string[] = process.argv,
): boolean {
  if (testmaschine) return false;
  if (plattform === 'darwin') return true;
  // `--display=<x>` waehlt in Chromium die X-Anzeige vor $DISPLAY (task T4, 14.12.2026); die Regel prueft nur die
  // Umgebung, also gilt mit diesem Schalter das Tor. Chromium nimmt unter POSIX "--" und "-" als Vorsatz.
  if (argv.some((a) => /^--?display(=|$)/.test(a))) return true;
  if (!anzeigeMoeglich(env)) return false;
  return !eigeneTestanzeigeGilt(env, plattform);
}

/**
 * Ob ein Programm hier eine Anzeige erreichen kann (Zwilling: mensch_anzeige_moeglich in shell/tests/lib-mensch-leerlauf.sh,
 * task T8, 14.12.2026): DISPLAY oder WAYLAND_DISPLAY nicht leer, WAYLAND_SOCKET gesetzt, oder an
 * $XDG_RUNTIME_DIR/wayland-0 liegt etwas (libwayland verbindet ohne WAYLAND_DISPLAY dorthin). Nur "fehlt" (ENOENT,
 * ENOTDIR) heisst nichts; jeder andere Lesefehler (etwa ein nicht durchsuchbarer Ordner) zaehlt als da.
 */
function anzeigeMoeglich(env: NodeJS.ProcessEnv): boolean {
  if (env.DISPLAY || env.WAYLAND_DISPLAY || env.WAYLAND_SOCKET !== undefined) return true;
  if (!env.XDG_RUNTIME_DIR) return false;
  try {
    lstatSync(`${env.XDG_RUNTIME_DIR}/wayland-0`);
    return true;
  } catch (e) {
    const code = (e as NodeJS.ErrnoException).code;
    return code !== 'ENOENT' && code !== 'ENOTDIR';
  }
}

/**
 * Ein Direktlauf soll als WARTET enden, nicht als Fehlschlag (26.10.2026): eine Suite, die
 * shell/tests/lib-testwerkzeuge.sh einliest, hat einen USR1-Trap (Exit 77) und nennt ihre PID in
 * WB_SUITE_WARTET_PID. Ist sie ein Vorfahr dieses Kerns (dazwischen liegt oft der Node-Shim
 * node_modules/.bin/electron), bekommt sie USR1. Gibt zurueck, ob gesendet wurde.
 */
export function wartetAnSuite(
  env: NodeJS.ProcessEnv,
  start: number,
  eltern: (pid: number) => number | null = elternVon,
  senden: (pid: number) => void = (pid) => { process.kill(pid, 'SIGUSR1'); },
): boolean {
  const ziel = Number(env.WB_SUITE_WARTET_PID);
  if (!Number.isInteger(ziel) || ziel <= 1) return false;
  let p: number | null = start;
  for (let n = 0; p !== null && p > 1 && n < 12; n += 1) {
    if (p === ziel) {
      try { senden(ziel); return true; } catch { return false; }
    }
    p = eltern(p);
  }
  return false;
}

function elternVon(pid: number): number | null {
  try {
    const n = Number(execFileSync('ps', ['-o', 'ppid=', '-p', String(pid)], { encoding: 'utf8', timeout: 2000 }).trim());
    return Number.isInteger(n) ? n : null;
  } catch { return null; }
}

/** Sekunden ohne Eingabe; null heisst: nicht messbar (dann gilt der Mensch als da). */
export type Leerlauf = () => number | null;

/** Mindestleerlauf vor einem sichtbaren Weg und Schwelle fuer "Eingabe waehrend des Laufs". */
export const TOR_MIN_S = 600;
export const EINGABE_S = 3;

/**
 * Die Messung: Attrappe aus der Umgebung, sonst die echte (powerMonitor, von main.ts gereicht). Unter Linux mit gesetztem
 * WAYLAND_DISPLAY gibt es keine belegte Messung (task T2, Entscheid des Orchestrators 14.12.2026: fail closed):
 * powerMonitor misst unter der X11-Plattform an Xwayland, das Eingaben an Wayland-Fenster nie sieht; dann null, wie
 * hid_leerlauf_s in der Shell.
 */
export function leerlaufMessung(env: NodeJS.ProcessEnv, echt: Leerlauf, plattform: string = process.platform): Leerlauf {
  return () => {
    let roh: string | undefined;
    if (env.WB_HID_LEERLAUF_DATEI) {
      try { roh = readFileSync(env.WB_HID_LEERLAUF_DATEI, 'utf8').trim(); } catch { return null; }
    } else if (env.WB_HID_LEERLAUF_S !== undefined) {
      roh = env.WB_HID_LEERLAUF_S;
    } else {
      if (plattform === 'linux' && env.WAYLAND_DISPLAY) return null;
      try { return echt(); } catch { return null; }
    }
    return /^\d+$/.test(roh) ? Number(roh) : null;
  };
}

export interface Tor {
  /** Vor jedem sichtbaren Weg: true nur, wenn niemand am Rechner ist; sonst endet der Kern (Exit 77). */
  vorSichtbar(wofuer: string): boolean;
}

/**
 * Das Tor fuer einen Kern der Testumgebung. `beenden` ist app.exit (im Test eine Attrappe);
 * `melde` schreibt die WARTET-Zeile (stderr). `takt` startet den Begleiter (setInterval).
 */
export function torBauen(
  messen: Leerlauf,
  beenden: (code: number) => void,
  melde: (zeile: string) => void,
  takt: (f: () => void) => void,
): Tor {
  let begleiter = false;
  return {
    vorSichtbar(wofuer) {
      const s = messen();
      if (s === null || s < TOR_MIN_S) {
        melde(`WARTET: Mensch am Rechner -- ${s === null ? 'HID-Leerlauf nicht messbar' : `letzte Eingabe vor ${s} s`}, `
          + `gebraucht ${TOR_MIN_S / 60} min ohne Eingabe; ${wofuer} unterbleibt, der Test-Kern endet (Exit 77)`);
        beenden(77);
        return false;
      }
      if (begleiter) return true;
      begleiter = true;
      takt(() => {
        const jetzt = messen();
        if (jetzt === null || jetzt < EINGABE_S) {
          melde('WARTET: Mensch am Rechner -- Eingabe waehrend des Laufs, der Test-Kern endet (Exit 77)');
          beenden(77);
        }
      });
      return true;
    },
  };
}

const GEZAEHMT = Symbol.for('awb.testfenster.gezaehmt');

/** Ein Fenster der Testumgebung: unsichtbar, klickdurchlaessig, ohne Weg nach vorn, jeder Weg auf den Schirm hinter dem Tor. */
export function fensterZaehmen(w: BrowserWindow, tor?: Tor): void {
  const roh = w as unknown as Record<string | symbol, unknown>;
  if (roh[GEZAEHMT]) return;
  roh[GEZAEHMT] = true;
  w.setOpacity(0);
  w.setIgnoreMouseEvents(true);
  const showInactive = w.showInactive.bind(w);
  const maximize = w.maximize.bind(w);
  const setFullScreen = w.setFullScreen.bind(w);
  // Kein Werfen bei geschlossenem Tor: ein Fehler mitten im Start liefe in den uncaughtException-Riegel
  // (Exit 1 statt 77); der Weg unterbleibt einfach, und der Kern endet ueber beenden(77).
  const frei = (wofuer: string): boolean => !tor || tor.vorSichtbar(wofuer);
  roh.show = () => { if (frei('show()')) showInactive(); };
  roh.showInactive = () => { if (frei('showInactive()')) showInactive(); };
  roh.maximize = () => { if (frei('maximize()')) maximize(); };
  roh.setFullScreen = (an: boolean) => { if (!an || frei('setFullScreen(true)')) setFullScreen(an); };
  roh.focus = () => undefined;
  roh.moveTop = () => undefined;
  roh.setOpacity = () => undefined;
  roh.setIgnoreMouseEvents = () => undefined;
}

/**
 * In der Testumgebung: Dock versteckt, `app.focus()` stumm, jedes neue
 * BrowserWindow gezaehmt und hinter dem HID-Tor. Ausserhalb der Testumgebung
 * geschieht nichts. Muss vor dem ersten Fenster laufen. Gibt zurueck, ob
 * gezaehmt wird. `echtLeerlauf` ist powerMonitor.getSystemIdleTime (erst nach
 * app.whenReady gueltig; sichtbare Wege gibt es erst danach).
 */
export function testfensterZaehmen(
  app: App, env: NodeJS.ProcessEnv, plattform: string, echtLeerlauf: Leerlauf = () => null,
  testmaschine: () => boolean = testmaschineMarkiert,
): boolean {
  if (!istTestumgebung(env)) return false;
  if (plattform === 'darwin' && app.dock) {
    app.dock.hide();
    (app.dock as unknown as Record<string, unknown>).show = () => Promise.resolve();
  }
  (app as unknown as Record<string, unknown>).focus = () => undefined;
  const tor = !torNoetig(env, plattform, testmaschine()) ? undefined : torBauen(
    leerlaufMessung(env, echtLeerlauf, plattform),
    (code) => { wartetAnSuite(env, process.ppid); app.exit(code); },
    (zeile) => { process.stderr.write(`${zeile}\n`); process.stdout.write(`${zeile}\n`); },
    (f) => { setInterval(f, 1000).unref?.(); },
  );
  app.on('browser-window-created', (_e, w) => fensterZaehmen(w, tor));
  return true;
}
