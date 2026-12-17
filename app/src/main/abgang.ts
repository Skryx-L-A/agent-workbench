// WIE DIESES PROGRAMM ENDETE (Auftrag Abgangsprotokoll, Entscheid des Orchestrators 14.12.2026).
//
// Anlass: Auf peer verschwand der Hauptprozess der Werkbank mehrmals, ohne eine Spur zu hinterlassen (Scopes vom
// 03.12., 08.12. und 09.12.: nur die context-guards blieben, absturz.log leer, das Journal ohne Ende und ohne OOM).
// absturz.ts sieht nur das Ende von tmux-Panes, nicht das Ende dieses Programms.
//
// WAS HIER STEHT: eine Datei `abgang.log` im Zustandsverzeichnis, eine Zeile je Ereignis, Tabulator als Trenner:
// Zeit (ISO), PID, Art, Text. Arten:
//   start       dieser Start, mit PPID, Plattform und Electron-Fassung
//   vorgaenger  ein frueherer Start endete OHNE eigene Zeile `ende`: SIGKILL, OOM-Killer, Absturz des Hauptprozesses,
//               Stromausfall. Die Zeile nennt dessen PID und das letzte Lebenszeichen (`abgang.lebt`, einmal je
//               Minute geschrieben), also die Spanne, in der er endete. Steht vor dem fehlenden Ende eine Zeile
//               `fehler` derselben PID, nennt die Meldung diese statt "SIGKILL, OOM": ein Riegel-Exit vor `ready`
//               schreibt kein `ende`. Jeder offene Start wird genau einmal gemeldet, auch wenn danach ein anderer
//               Start auf demselben Zustandsordner sauber endete.
//   quit        der geordnete Weg (`before-quit`, `will-quit`): Menue, app.quit() oder ein SIGTERM/SIGINT/SIGHUP, das
//               Electron selbst in ein geordnetes Beenden uebersetzt.
//   fehler      eine unbehandelte Ausnahme (`uncaughtExceptionMonitor`) oder eine unbehandelte Promise-Ablehnung
//               (`unhandledRejection`, vor den Riegel in main.ts gestellt); was danach geschieht, bleibt beim Riegel
//   kind        ein Hilfsprozess endete unerwartet (`child-process-gone`, `render-process-gone`), mit Grund und Code;
//               ein Ende mit `clean-exit` ist erwartet und erscheint bei beiden nicht
//   ende        der Prozess endet (`process.on('exit')`), mit Exit-Code und dem letzten Grund
//   neben       ein frueherer Start ohne `ende` lebt noch (zweites Programm auf demselben Zustandsordner); kein
//               `vorgaenger`. Er bleibt offen und wird spaeter gemeldet, wenn er doch ohne `ende` stirbt.
//
// WARUM KEIN EIGENER SIGNAL-HANDLER: Ein `process.on('SIGTERM')` ersetzte Electrons eigene Behandlung (es beendet
// auf SIGTERM geordnet); nach dem Entfernen stuende SIG_DFL da, also ein hartes Ende statt eines geordneten. Das
// Signal selbst erscheint darum nicht; ein geordnetes Ende steht als `quit`, ein hartes als `vorgaenger` beim
// naechsten Start. Wer das Signal eines harten Endes braucht, startet die App als Dienst statt als Scope: dann
// schreibt systemd "code=killed, status=9/KILL" ins Journal.
//
// Die Datei waechst nicht ohne Grenze: ueber GRENZE_BYTES behaelt der Start die juengere Haelfte. Kein Schreiben
// wirft je: ein volles Laufwerk darf das Beenden nicht stoeren.
import { appendFileSync, mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { dirname } from 'node:path';
import type { App } from 'electron';

export const ABGANG_LOG_NAME = 'abgang.log';
const GRENZE_BYTES = 256 * 1024;

/** Eine Zeile des Protokolls, zerlegt. */
export interface AbgangZeile {
  zeit: string;
  pid: number;
  art: string;
  text: string;
}

export function zeileLesen(z: string): AbgangZeile | null {
  const t = z.split('\t');
  if (t.length < 4) return null;
  const pid = Number(t[1]);
  if (!Number.isInteger(pid) || pid <= 0) return null;
  return { zeit: t[0], pid, art: t[2], text: t.slice(3).join(' ') };
}

/**
 * Die PIDs aller Starts in `zeilen`, die weder eine eigene Zeile `ende` noch schon eine Meldung `vorgaenger` haben,
 * in der Reihenfolge ihres Starts. Reine Funktion. Offene Starts zaehlen je PID: ein anderer Start, der danach sauber
 * endet (etwa ein zweites Programm, das am belegten Socket aufgibt), schliesst einen frueheren nicht mit ab. Ein
 * schon gemeldeter `vorgaenger` erscheint nicht bei jedem Start erneut. `neben` schliesst nicht ab.
 */
export function ohneAbgang(zeilen: AbgangZeile[]): number[] {
  const offen = new Set<number>();
  for (const z of zeilen) {
    if (z.art === 'start') offen.add(z.pid);
    else if (z.art === 'ende') offen.delete(z.pid);
    else if (z.art === 'vorgaenger') {
      const m = /^PID (\d+) /.exec(z.text);
      if (m) offen.delete(Number(m[1]));
    }
  }
  return [...offen];
}

/** Der Text der letzten Zeile `fehler` dieser PID nach ihrem letzten `start`, sonst null. Reine Funktion. */
export function letzterFehler(zeilen: AbgangZeile[], pid: number): string | null {
  for (let i = zeilen.length - 1; i >= 0; i--) {
    const z = zeilen[i];
    if (z.pid !== pid) continue;
    if (z.art === 'fehler') return z.text;
    if (z.art === 'start') return null;
  }
  return null;
}

/** Ob ein Prozess mit dieser PID lebt (EPERM heisst: lebt, gehoert aber einem anderen Benutzer). */
function lebt(pid: number): boolean {
  try {
    process.kill(pid, 0);
    return true;
  } catch (e) {
    return (e as NodeJS.ErrnoException).code === 'EPERM';
  }
}

/** Ein Feld ohne Tabulator und Zeilenumbruch. */
function feld(s: string): string {
  return s.replace(/[\t\r\n]+/g, ' ').trim();
}

export class Abgang {
  private grund = 'unbekannt';

  constructor(
    private readonly datei: string,
    private readonly pid: number = process.pid,
    private readonly jetzt: () => Date = () => new Date(),
  ) {}

  /** Die Datei des Lebenszeichens neben dem Protokoll. */
  get lebtDatei(): string {
    return `${this.datei.replace(/\.log$/, '')}.lebt`;
  }

  /** Haengt eine Zeile an; wirft nie. */
  vermerke(art: string, text: string): void {
    if (art === 'quit' || art === 'fehler') this.grund = `${art}: ${feld(text)}`.slice(0, 200);
    try {
      appendFileSync(this.datei, `${this.jetzt().toISOString()}\t${this.pid}\t${art}\t${feld(text)}\n`);
    } catch {
      /* ein volles Laufwerk stoert das Beenden nicht */
    }
  }

  /**
   * Beim Start: kuerzt, meldet jeden offenen frueheren Start (`neben` oder `vorgaenger`), schreibt `start`. Gibt die
   * Vorgaengermeldungen zurueck (mehrere durch "; " getrennt), sonst null.
   */
  start(text: string): string | null {
    let vorher = '';
    try {
      mkdirSync(dirname(this.datei), { recursive: true });
      vorher = readFileSync(this.datei, 'utf8');
      if (vorher.length > GRENZE_BYTES) {
        vorher = vorher.slice(vorher.length - GRENZE_BYTES / 2);
        vorher = vorher.slice(vorher.indexOf('\n') + 1);
        writeFileSync(this.datei, vorher);
      }
    } catch {
      /* keine Datei: erster Start */
    }
    const zeilen = vorher.split('\n').map(zeileLesen).filter((z): z is AbgangZeile => z !== null);
    const meldungen: string[] = [];
    for (const alt of ohneAbgang(zeilen)) {
      if (alt !== this.pid && lebt(alt)) {
        // Ein zweites Programm auf demselben Zustandsordner (es gibt keine Einzelinstanz-Sperre): der fruehere Start
        // lebt noch. Er bleibt offen: endet er geordnet, schliesst sein `ende` ihn; stirbt er hart, meldet ihn ein
        // spaeterer Start als `vorgaenger`. Eine wiederverwendete PID meldet hier faelschlich `neben` statt
        // `vorgaenger`; das ist der kleinere Fehler.
        this.vermerke('neben', `PID ${alt} laeuft noch auf demselben Zustandsordner`);
        continue;
      }
      // Das Lebenszeichen teilen sich alle Starts auf dem Zustandsordner; es ist das juengste von allen.
      let lebte = 'unbekannt';
      try {
        lebte = readFileSync(this.lebtDatei, 'utf8').trim() || lebte;
      } catch {
        /* nie geschrieben */
      }
      const fehler = letzterFehler(zeilen, alt);
      const meldung = fehler
        ? `PID ${alt} endete ohne Abgang nach fehler: ${fehler} (Exit vor ready oder hartes Ende danach); letztes Lebenszeichen ${lebte}`
        : `PID ${alt} endete ohne Abgang (SIGKILL, OOM, Absturz oder Stromausfall); letztes Lebenszeichen ${lebte}`;
      this.vermerke('vorgaenger', meldung);
      meldungen.push(meldung);
    }
    this.vermerke('start', text);
    this.lebenszeichen();
    return meldungen.length ? meldungen.join('; ') : null;
  }

  /** Schreibt die Zeit des Lebenszeichens; wirft nie. */
  lebenszeichen(): void {
    try {
      writeFileSync(this.lebtDatei, `${this.jetzt().toISOString()}\n`);
    } catch {
      /* wie vermerke */
    }
  }

  /** Beim Ende des Prozesses (`process.on('exit')`). */
  ende(code: number | undefined): void {
    this.vermerke('ende', `code=${code ?? 'unbekannt'} grund=${this.grund}`);
  }
}

/** Der Ausschnitt von Electrons `app`, an dem das Protokoll haengt; ein Test baut ihn mit einem EventEmitter nach. */
export type AbgangApp = Pick<App, 'on'>;

/**
 * Meldet das Protokoll an: Start, geordnetes Ende, beobachtete Fehler, Hilfsprozesse, Exit, Lebenszeichen je Minute.
 * Gibt die Vorgaengerzeile zurueck (fuer das eigene Protokoll auf stderr).
 */
export function abgangAnmelden(abgang: Abgang, app: AbgangApp, startText: string, takt_ms = 60_000): string | null {
  const vorgaenger = abgang.start(startText);
  app.on('before-quit', () => abgang.vermerke('quit', 'before-quit'));
  app.on('will-quit', () => abgang.vermerke('quit', 'will-quit'));
  app.on('child-process-gone', (_e, d) => {
    if (d.reason !== 'clean-exit') abgang.vermerke('kind', `${d.type} ${d.reason} code=${d.exitCode}`);
  });
  app.on('render-process-gone', (_e, _w, d) => {
    if (d.reason !== 'clean-exit') abgang.vermerke('kind', `renderer ${d.reason} code=${d.exitCode}`);
  });
  const fehlerText = (e: unknown): string => (e instanceof Error ? `${e.name}: ${e.message}` : String(e));
  process.on('uncaughtExceptionMonitor', (e, herkunft) => abgang.vermerke('fehler', `${herkunft} ${fehlerText(e)}`));
  // Fuer eine Promise-Ablehnung gibt es keinen Monitor. Der Riegel in main.ts steht vorher und ruft sofort
  // app.exit(1); darum `prepend`. Am Verhalten aendert das nichts, solange der Riegel steht. Ohne ihn verschluckte
  // dieser Beobachter die Ablehnung (Node wirft dann nicht mehr); darum nur zusammen mit dem Riegel anmelden.
  process.prependListener('unhandledRejection', (g) => abgang.vermerke('fehler', `unhandledRejection ${fehlerText(g)}`));
  process.on('exit', (code) => abgang.ende(code));
  const t = setInterval(() => abgang.lebenszeichen(), takt_ms);
  t.unref();
  return vorgaenger;
}
