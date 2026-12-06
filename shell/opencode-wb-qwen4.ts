/**
 * wb-qwen4 fuer opencode -- Serverstart von qwen4 fuer jede Sitzung: Splash am Mac, das Fernmodell von peer mit dem
 * groessten Kontext (am Mac) und der Server auf peer selbst (Ziel 6, qwen4-fern, 05.12.2026).
 *
 * Gehoert nach ~/.config/opencode/plugin/wb-qwen4.ts (Quelle: shell/opencode-wb-qwen4.ts im Repo claude-workbench).
 * der Nutzer. Gleiche Aufgabe und gleiches Programm wie
 * shell/pi-wb-qwen4.ts: vor der ersten Nachricht an das Splash-qwen4 ruft das Plugin `wb-qwen4-start mac --harness
 * opencode`; das Programm waehlt ueber die Speicherleiter die Stufe und gibt eine JSON-Zeile {status, zeile} zurueck.
 *
 * WARUM KEIN PROXY-WEG: der Modell-Proxy (Port 8001) startet den Server erst, wenn ein Client schon verbunden ist, und
 * kennt weder Rolle noch Halter; ein abgelehnter Start liefe als stiller Verbindungsfehler statt als Zeile mit Grund und
 * Auswegen. Das Plugin ist dafuer die duenne Seite, die Logik liegt in wb-qwen4-start.
 *
 * MODI: `wb-qwen4-start pruefe` antwortet mac (Splash-qwen4), fern-max (qwen4-peer-max), peer (qwen4 auf peer selbst) oder
 * nein; bei den ersten drei laeuft `wb-qwen4-start <modus>`. fern-max und peer haben einen Server, der nach 20 Minuten
 * Leerlauf endet: kommt eine Nachricht mehr als vier Minuten nach dem letzten Aufruf, laeuft er noch einmal (die Zeile
 * "bereit" dabei nicht noch einmal, Warnung und Ablehnung schon).
 *
 * ABLAUF: Hook chat.message (opencode wartet auf ihn, bevor die Anfrage rausgeht). Gehoert das Modell der Nachricht
 * (input.model.providerID/modelID) dem Splash-qwen4 (`wb-qwen4-start pruefe`), laeuft der Start einmal je Sitzung und
 * Modell; bei abgelehntem Start wird er mit der naechsten Nachricht erneut versucht. bereit/warnung/abgelehnt erscheinen
 * als Hinweis in der Oberflaeche (client.tui.showToast). Das gewaehlte Modell aendert das Plugin nie.
 *
 * HALTER: der Aufruf traegt process.pid ein; die Leerlaufwache von wb-splash-server nimmt dem Server einer offenen
 * Sitzung nichts weg. Fehlt das Programm (nicht ausgerollt), tut das Plugin nichts.
 *
 * NUR EIN EXPORT, FUER OPENCODE 1 UND 2 (06.12.2026): opencode 1 ruft jeden Export einer Plugin-Datei als Plugin auf;
 * opencode 2 laedt nur einen Default-Export {id, setup} und meldet sonst "Plugin must export a default definition with
 * an id and an effect or setup function" (das Plugin fehlt dann still). Darum ein einziger Default-Export: opencode 1
 * (ab 1.18.29) ruft dessen server(), opencode 2 dessen setup() (wie opencode-wb-hooks.ts). Kein doppelter Lauf.
 *   v1: Hook chat.message {sessionID, model: {providerID, modelID}}; Hinweis per client.tui.showToast
 *   v2: ctx.session.hook("context") und ("compaction"), Ereignis {sessionID, model: {id, providerID}} (gemessen mit
 *       opencode 2.3.2 und Stub-Modell: "context" laeuft vor jedem Schritt einer Sitzung); setup hat keine
 *       Toast-Schnittstelle, Hinweise gehen auf stderr.
 */
import { spawn } from "node:child_process";
import * as fs from "node:fs";
import * as os from "node:os";
import * as path from "node:path";

const kern = (client: any) => {
  const programm = () => process.env.WB_QWEN4_START || path.join(os.homedir(), ".local", "bin", "wb-qwen4-start");
  const rufen = (args: string[], fristMs: number): Promise<{ aus: string; ok: boolean }> =>
    new Promise((fertig) => {
      let aus = "";
      let p: ReturnType<typeof spawn>;
      try {
        p = spawn(programm(), args, { stdio: ["ignore", "pipe", "ignore"] });
      } catch {
        fertig({ aus: "", ok: false });
        return;
      }
      const frist = setTimeout(() => { try { p.kill("SIGTERM"); } catch { /* beendet */ } }, fristMs);
      p.stdout!.on("data", (d: Buffer) => { aus += d.toString("utf8"); });
      p.on("error", () => { clearTimeout(frist); fertig({ aus: "", ok: false }); });
      p.on("close", (code: number | null) => { clearTimeout(frist); fertig({ aus, ok: code === 0 }); });
    });
  const letzteZeile = (aus: string) => {
    const z = aus.split("\n").map((s) => s.trim()).filter(Boolean);
    return z.length ? z[z.length - 1] : "";
  };
  const zeigen = async (status: string, zeile: string) => {
    if (!zeile) return;
    const variant = status === "bereit" ? "info" : status === "warnung" ? "warning" : "error";
    try {
      if (typeof client?.tui?.showToast !== "function") throw new Error("kein Toast"); // opencode 2: stderr
      await client.tui.showToast({ body: { message: zeile, variant, duration: status === "bereit" ? 8000 : 30000 } });
    } catch {
      console.error(`wb-qwen4: ${zeile}`);
    }
  };

  // je Sitzung und Modell einmal; ein laufender Start wird geteilt
  const laufend = new Map<string, Promise<string>>();
  const erneuern = new Map<string, number>(); // Schluessel -> Ende des letzten Aufrufs, nur fuer fern-max und peer
  const ERNEUERN_MS = 4 * 60 * 1000;

  const starten = (sitzung: string, provider: string, modell: string): Promise<string> => {
    const schluessel = `${sitzung}|${provider}/${modell}`;
    const alt = laufend.get(schluessel);
    const letzter = erneuern.get(schluessel);
    const wiederholung = !!alt && letzter !== undefined && Date.now() - letzter > ERNEUERN_MS;
    if (alt && !wiederholung) return alt;
    const v = (async (): Promise<string> => {
      const p = await rufen(["pruefe", provider, modell], 30000);
      const modus = letzteZeile(p.aus);
      if (!p.ok || !["mac", "fern-max", "peer"].includes(modus)) return "nein";
      const r = await rufen(
        [modus, "--harness", "opencode", "--sitzung", String(sitzung).replace(/[^A-Za-z0-9._-]/g, "_"), "--halter", String(process.pid)],
        20 * 60 * 1000,
      );
      if (modus !== "mac") erneuern.set(schluessel, Date.now());
      if (!r.ok) return "nichts";
      try {
        const a = JSON.parse(letzteZeile(r.aus));
        if (a && typeof a.status === "string" && a.status !== "nichts") {
          if (!(wiederholung && a.status === "bereit")) await zeigen(a.status, String(a.zeile ?? ""));
          return a.status;
        }
      } catch { /* keine Antwort: nichts zeigen */ }
      return "nichts";
    })();
    laufend.set(schluessel, v);
    v.then((s) => { if (s === "abgelehnt" || s === "nichts") laufend.delete(schluessel); });
    return v;
  };

  // Ein Fehler hier darf die Nachricht oder die Modellanfrage nie verhindern.
  const vorAnfrage = async (sitzung: unknown, provider: unknown, modell: unknown) => {
    try {
      if (!fs.existsSync(programm())) return;
      if (!provider || !modell) return;
      await starten(String(sitzung ?? "ohne"), String(provider), String(modell));
    } catch { /* siehe oben */ }
  };
  return { vorAnfrage };
};

const wbQwen4V1 = async ({ client }: any) => {
  const { vorAnfrage } = kern(client);
  return {
    "chat.message": async (input: any) => {
      await vorAnfrage(input?.sessionID, input?.model?.providerID, input?.model?.modelID);
    },
  };
};

const wbQwen4V2 = {
  id: "werkbank.wb-qwen4",
  async setup(ctx: any) {
    // opencode 1.19 ruft setup() ZUSAETZLICH zu server(), mit einem Kontext ohne session (gemessen 06.12.2026); dann
    // arbeitet nur server().
    if (typeof ctx?.session?.hook !== "function") return;
    const { vorAnfrage } = kern(undefined);
    const hook = async (ev: any) => { await vorAnfrage(ev?.sessionID, ev?.model?.providerID, ev?.model?.id); };
    await ctx.session.hook("context", hook);
    await ctx.session.hook("compaction", hook);
  },
};

export default { ...wbQwen4V2, server: wbQwen4V1 };
