/**
 * wb-qwen4 fuer pi -- Serverstart von qwen4 fuer jede Sitzung: Splash am Mac, das Fernmodell von peer mit dem groessten
 * Kontext (am Mac) und der Server auf peer selbst (Ziel 6, qwen4-fern, 05.12.2026).
 *
 * Gehoert nach ~/.pi/agent/extensions/wb-qwen4.ts (Registry pi toolAdapter.plugins.dateien; Quelle:
 * shell/pi-wb-qwen4.ts im Repo claude-workbench). der Nutzer.
 *
 * WARUM EINE ERWEITERUNG: pi spricht den Provider splash-lokal ueber den Modell-Proxy (Port 8001). Dessen ensureCmd
 * `wb-splash-server ensure` kennt das Modell der Anfrage nicht und nimmt das zuletzt bediente; ein blosser Wechsel des
 * Vorgabemodells in ~/.pi/agent/settings.json startete also den falschen Server. Die Erweiterung ruft vor der ersten
 * Anfrage `wb-qwen4-start mac` (gleiche Logik fuer opencode; dort entscheidet das Programm, nicht diese Datei).
 *
 * ABLAUF
 *   session_start     `wb-qwen4-start pruefe <provider> <modell>` antwortet mac (Splash-qwen4), fern-max (Fernmodell
 *                     qwen4-peer-max), peer (qwen4 auf peer selbst) oder nein; bei den ersten drei startet
 *                     `wb-qwen4-start <modus>` sofort im Hintergrund; pi bleibt bedienbar
 *   model_select      dasselbe bei jedem Wechsel auf dieses Modell
 *   before_agent_start wartet auf den laufenden Start, bevor die erste Anfrage rausgeht (und startet ihn, falls
 *                     session_start kein Modell kannte)
 * Das Programm antwortet eine JSON-Zeile {status, zeile}. bereit/warnung/abgelehnt zeigen die Zeile sichtbar
 * (ctx.ui.notify, ohne Oberflaeche stderr); abgelehnt nennt Grund und Auswege und startet nichts. Es gibt keinen stillen
 * Modellwechsel: die Erweiterung aendert das gewaehlte Modell nie.
 *
 * ERNEUERN: fern-max und peer haben einen Server, der nach 20 Minuten Leerlauf endet. Vor einer Anfrage, die mehr als vier
 * Minuten nach dem letzten Aufruf kommt, laeuft der Aufruf noch einmal (billig, wenn der Server steht); die Zeile
 * "bereit" erscheint dabei nicht noch einmal, Warnung und Ablehnung schon.
 *
 * HALTER: der Aufruf traegt process.pid als --halter ein. Die Leerlaufwache von wb-splash-server nimmt dem Server einer
 * offenen Sitzung dadurch nichts weg, auch ohne tmux-Pane.
 *
 * FEHLT das Programm (nicht ausgerollt, anderer Rechner), tut die Erweiterung nichts.
 */
import { spawn } from "node:child_process";
import * as fs from "node:fs";
import * as os from "node:os";
import * as path from "node:path";

function programm(): string {
  return process.env.WB_QWEN4_START || path.join(os.homedir(), ".local", "bin", "wb-qwen4-start");
}

type Antwort = { status: string; zeile: string };

function rufen(args: string[], fristMs: number): Promise<{ aus: string; ok: boolean }> {
  return new Promise((fertig) => {
    let aus = "";
    let p: ReturnType<typeof spawn>;
    try {
      p = spawn(programm(), args, { stdio: ["ignore", "pipe", "ignore"] });
    } catch {
      fertig({ aus: "", ok: false });
      return;
    }
    const frist = setTimeout(() => {
      try { p.kill("SIGTERM"); } catch { /* beendet */ }
    }, fristMs);
    p.stdout!.on("data", (d: Buffer) => { aus += d.toString("utf8"); });
    p.on("error", () => { clearTimeout(frist); fertig({ aus: "", ok: false }); });
    p.on("close", (code: number | null) => { clearTimeout(frist); fertig({ aus, ok: code === 0 }); });
  });
}

function letzteZeile(aus: string): string {
  const z = aus.split("\n").map((s) => s.trim()).filter(Boolean);
  return z.length ? z[z.length - 1] : "";
}

export default function (pi: any) {
  const ERNEUERN_MS = 4 * 60 * 1000;
  type Lauf = { schluessel: string; versprechen: Promise<Antwort | null>; erneuern: boolean; ende: number };
  let laufend: Lauf | null = null;

  const zeigen = (ctx: any, a: Antwort) => {
    if (!a.zeile) return;
    const art = a.status === "bereit" ? "info" : a.status === "warnung" ? "warning" : "error";
    try {
      if (ctx?.hasUI && ctx?.ui?.notify) ctx.ui.notify(a.zeile, art);
      else console.error(`wb-qwen4: ${a.zeile}`);
    } catch { /* Anzeige darf nie die Sitzung stoeren */ }
  };

  const sitzungsId = (ctx: any): string => {
    try {
      return String(ctx?.sessionManager?.getSessionId?.() ?? process.pid).replace(/[^A-Za-z0-9._-]/g, "_");
    } catch {
      return String(process.pid);
    }
  };

  const starten = (ctx: any, modell: any): void => {
    if (!modell || !fs.existsSync(programm())) return;
    const schluessel = `${modell.provider}/${modell.id}`;
    let wiederholung = false;
    if (laufend && laufend.schluessel === schluessel) {
      // gleicher Start laeuft schon oder lief schon; bei Servern mit Leerlaufende nach vier Minuten noch einmal
      if (!(laufend.erneuern && laufend.ende > 0 && Date.now() - laufend.ende > ERNEUERN_MS)) return;
      wiederholung = true;
    }
    const lauf: Lauf = { schluessel, versprechen: Promise.resolve(null), erneuern: false, ende: 0 };
    const v = (async (): Promise<Antwort | null> => {
      const p = await rufen(["pruefe", String(modell.provider), String(modell.id)], 30000);
      const modus = letzteZeile(p.aus);
      if (!p.ok || !["mac", "fern-max", "peer"].includes(modus)) return null;
      lauf.erneuern = modus !== "mac";
      const r = await rufen([modus, "--harness", "pi", "--sitzung", sitzungsId(ctx), "--halter", String(process.pid)], 20 * 60 * 1000);
      lauf.ende = Date.now();
      if (!r.ok) return null;
      try {
        const a = JSON.parse(letzteZeile(r.aus)) as Antwort;
        if (a && typeof a.status === "string" && a.status !== "nichts") {
          if (!(wiederholung && a.status === "bereit")) zeigen(ctx, a);
          return a;
        }
      } catch { /* keine Antwort: nichts zeigen */ }
      return null;
    })();
    lauf.versprechen = v;
    laufend = lauf;
    // Ein abgelehnter Start darf beim naechsten Wechsel oder Prompt erneut versucht werden.
    v.then((a) => { if (laufend && laufend.versprechen === v && (!a || a.status === "abgelehnt")) laufend = null; });
  };

  pi.on("session_start", async (_ev: any, ctx: any) => {
    starten(ctx, ctx?.model);
    return undefined;
  });
  pi.on("model_select", async (ev: any, ctx: any) => {
    laufend = null; // ein Wechsel auf das Modell startet neu (ensure ist bei laufendem Server billig)
    starten(ctx, ev?.model);
    return undefined;
  });
  pi.on("before_agent_start", async (_ev: any, ctx: any) => {
    starten(ctx, ctx?.model);
    if (laufend) await laufend.versprechen;
    return undefined;
  });
}
