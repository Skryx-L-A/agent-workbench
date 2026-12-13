/**
 * wb-inbox fuer opencode — Nachrichten an eine laufende opencode-Sitzung, ohne die
 * Eingabezeile.
 *
 * Installiert von `wb-inbox einrichten opencode` nach ~/.config/opencode/plugin/wb-inbox.ts
 * (Quelle: shell/inbox/opencode-wb-inbox.ts im Repo claude-workbench). Nicht von Hand aendern.
 *
 * Anlass (Regel vom 29.09.2026): Bei einer Freigabe wird nichts automatisch in den Pane
 * getippt, und der Nachrichtenweg muss fuer alle Harnesses funktionieren.
 *
 * Protokoll: die gemeinsame Datei-Inbox aus shell/wb-inbox (Abschnitt "DATEI-INBOX").
 * Das Plugin laeuft im opencode-Prozess, meldet ihn unter <inbox>/<pid>.json an und holt
 * jede Datei aus <inbox>/<pid>/neu/ ab. Zugestellt wird ueber den eingebauten Server des
 * Prozesses, nicht ueber die Eingabezeile:
 *   - Ziel ist die Sitzung, in der dieser Prozess zuletzt gearbeitet hat (Ereignisse
 *     session.status / message.updated, nur Hauptsitzungen ohne parentID). Gibt es noch
 *     keine, legt das Plugin eine an und laesst die TUI zu ihr wechseln
 *     (tui.session.select), damit der Mensch sieht, was ankommt.
 *   - Ist die Sitzung beschaeftigt, wartet die Nachricht bis session.idle: sie kommt an
 *     der Zuggrenze an. Ist sie untaetig, startet `session.promptAsync` sofort einen Zug.
 *   - Modell und Agent kommen aus der letzten Nutzer-Nachricht der Sitzung, damit eine
 *     Nachricht nicht still auf ein anderes Modell wechselt (vgl. Harness-Matrix K4).
 *   - Traegt die Sitzung noch keine Nutzer-Nachricht (der Normalfall beim ERSTEN Auftrag
 *     eines frisch gestarteten Workers), gilt das Modell aus $WB_HARNESS_MODEL, das
 *     wb-harness-run aus der aufgeloesten Startzeile setzt. Ohne diese Angabe nahm der
 *     Server sein eigenes Standardmodell: `--model` der TUI erreicht eine per API
 *     angelegte Sitzung nicht (opencode.log 01.10. und 06.10.2026: Sitzung mit
 *     `model=undefined` angelegt, danach `providerID=ollama modelID=ornith:9b`, obwohl
 *     `--model cline-pass/cline-pass/glm-5.3-flash` bestellt war).
 * Danach wandert die Datei nach <inbox>/<pid>/zugestellt/.
 *
 * MODELLSPERRE (opencode 2, 12.12.2026, Orchestrator): Kommt das Modell nur ueber die Konfiguration
 * (die TUI kennt in 2.x kein --model) und fehlt es im geladenen Katalog, antwortet opencode still
 * mit einem anderen Modell (gemessen: Rueckfall auf big-pickle, Klasse B, und lokal von einem
 * unbekannten ollama-Namen in die Cloud bzw. auf ein anderes lokales Modell). Eine Sitzung, die mit
 * Modell angelegt wurde, faellt nicht zurueck, sondern endet mit "Model unavailable"; eine ohne
 * Modell (model null) nimmt still das Standardmodell. Darum stellt das v2-Plugin nur zu, wenn
 *   - $WB_HARNESS_MODEL gesetzt ist,
 *   - die Zielsitzung (auch die eben selbst angelegte, per GET geprueft) genau dieses Modell traegt,
 *   - die Sitzung in der Sitzungsdatenbank (session_v2) steht und dort dieses Modell traegt, und jede
 *     bisherige Antwort der Sitzung und ihrer Kindsitzungen (Unteragenten, parent_id) laut session_message
 *     von diesem Modell stammt; nach jedem Ende eines Zuges wird erneut geprueft, und dann muss es mehr
 *     Antworten geben als zuvor (sonst laese die Pruefung ins Leere; Gegenlese W1/W3, 12.12.2026),
 *   - der zuletzt gegebene Auftrag zu Ende und danach geprueft ist: hoechstens ein Auftrag je Zug, die
 *     Datei wandert erst nach der Zustellung nach zugestellt/ (Gegenlese W2/H5),
 *   - "model" und "small_model" in $OPENCODE_CONFIG_CONTENT genau das bestellte Modell nennen,
 *   - KEIN UNTERAGENT (Orchestrator 12.12.2026, W3): $OPENCODE_CONFIG_CONTENT verbietet "subagent" global
 *     und je eingebautem Agenten, und jeder aufgeloeste Agent (ctx.agent.list().permissions, auch nach
 *     dem Neuladen einer Projektdatei) verbietet es mit seiner letzten passenden Regel.
 *     Gemessen (2.3.2, Schein-Provider): Das Werkzeug "subagent" gab einen Unterauftrag ueber seinen
 *     Parameter "model" ("providerID/modelID", auch beim gepinnten Agenten general) oder ueber einen
 *     Projekt-Agenten an ein anderes Modell (Kindsitzung mit parent_id). provider.<id>.whitelist und
 *     .blacklist hielten das nicht auf; "permission": {"subagent": "deny"} nimmt das Werkzeug aus dem
 *     Angebot. Es gilt die letzte passende Regel: ein nur globales deny hob eine Projektdatei mit
 *     agent.build.permission {subagent: allow, *: allow} auf, das deny je Agent in der Variable nicht.
 *     Die Pruefung der Kindsitzungen bleibt als zweite Linie.
 * NEBENWEG TITEL (gemessen 12.12.2026, 2.3.2, Schein-Provider): Mit small_model fake/m1 ging der erste
 * Auftragstext zur Titelbildung an m1, obwohl fake/m2 bestellt und die Sitzung damit angelegt war.
 * Darum legt das Plugin seine Sitzung mit festem Titel an (dann bildet opencode keinen Titel: 0
 * Anfragen an m1) und sperrt, wenn die Konfiguration ein anderes small_model nennt. Der aisdk-Hook
 * "language" taugt dafuer nicht: er laesst sich registrieren, wurde aber bei keiner Anfrage gerufen.
 * Gemessen wird gleich nach dem Start: das Plugin legt seine Sitzung (mit Modell) im ersten Takt an
 * und prueft sie; erst danach holt es Dateien ab. Der Befund steht als "modell" {bestellt, status
 * offen|ok|gesperrt, grund, antworten} in der Anmeldung. Bei Abweichung, und wenn es nicht messen
 * kann, stellt es nichts mehr zu und holt keine Datei mehr ab. wb-inbox stellt nur bei "ok" zu
 * (sonst Exit 10), und pi-worker beendet den Worker (fail closed). Das Serverpasswort braucht das Plugin nicht: es spricht
 * mit dem Server ueber den Plugin-Kontext im selben Prozess.
 *
 * <inbox> ist $WB_INBOX_DIR, sonst ~/.claude/workbench/inbox. Ohne $TMUX_PANE meldet sich
 * das Plugin nicht an.
 *
 * OPENCODE 1 UND 2 (20.11.2026): Ein Default-Export; opencode 1 (ab 1.18.29) ruft server(),
 * opencode 2 ruft setup() (Doku opencode.ai/v2/docs/build/plugins/migrate-v1). Kein Laufzeit-Import
 * von @opencode/plugin. Unterschiede in v2 (gemessen mit 2.3.2, eigenes HOME, Stub-Modell):
 *   - Plugins laufen im Server, nicht in der TUI. Ohne Schalter teilt sich jede TUI den
 *     Hintergrunddienst `opencode serve --service`; der gehoert keinem Pane. Dort meldet sich das
 *     Plugin NICHT an (Pane und PID waeren falsch). Mit `--standalone` laeuft je TUI ein eigener
 *     Server (`serve --stdio`) mit der Umgebung der TUI; dort gilt alles wie in v1.
 *   - Zustellung ueber ctx.session.prompt mit delivery "queue": v2 haelt die Nachricht selbst bis
 *     zur Zuggrenze zurueck. Die Sitzung behaelt in v2 ihr Modell; nur eine neue Sitzung bekommt
 *     das Modell aus $WB_HARNESS_MODEL.
 *   - Ziel ist die letzte Hauptsitzung (ohne parentID), die einen Prompt bekam.
 *   - Eine neu angelegte Sitzung kann das Plugin der TUI nicht zeigen: der v2-Plugin-Kontext hat
 *     kein tui.publish. Der Zug laeuft, die TUI wechselt aber nicht von selbst (OFFEN).
 */
import * as fs from "node:fs";
import * as os from "node:os";
import * as path from "node:path";

const BASIS = process.env.WB_INBOX_DIR || path.join(os.homedir(), ".claude", "workbench", "inbox");
const PID = process.pid;
const ANMELDUNG = path.join(BASIS, `${PID}.json`);
const ORDNER = path.join(BASIS, String(PID));
const NEU = path.join(ORDNER, "neu");
const FERTIG = path.join(ORDNER, "zugestellt");

// Ein Prozess, ein Beobachter: opencode laedt Plugins je Projektinstanz, die Inbox
// gehoert aber dem Prozess.
const g = globalThis as any;

/** Datei <inbox>/<pid>.json schreiben (atomar per rename). */
function anmeldungSchreiben(pane: string, sitzung: string, busy: boolean, modell?: object) {
  const daten: Record<string, unknown> = {
    version: 1,
    pid: PID,
    harness: "opencode",
    pane,
    tmux: process.env.TMUX || "",
    cwd: process.cwd(),
    status: busy ? "busy" : "idle",
    seit: new Date().toISOString(),
    sitzung,
  };
  if (modell) daten.modell = modell;
  const tmp = `${ANMELDUNG}.${PID}.tmp`;
  try {
    fs.writeFileSync(tmp, JSON.stringify(daten) + "\n", { mode: 0o600 });
    fs.renameSync(tmp, ANMELDUNG);
  } catch {}
}

function abmeldenDatei() {
  try { fs.rmSync(ANMELDUNG, { force: true }); } catch {}
  try { fs.rmSync(ORDNER, { recursive: true, force: true }); } catch {}
}

/** Eine Datei aus neu/ nach zugestellt/ verschieben. */
function ablegen(name: string) {
  try { fs.mkdirSync(FERTIG, { recursive: true, mode: 0o700 }); } catch {}
  try { fs.renameSync(path.join(NEU, name), path.join(FERTIG, name)); } catch {}
}

/** Die erste zustellbare Datei in neu/ (Namensreihenfolge), OHNE sie zu verschieben: sie wandert erst
 *  nach der Zustellung nach zugestellt/, bei einer Sperre bleibt sie in neu/ (Gegenlese H5, 12.12.2026).
 *  Leere Texte wandern gleich nach zugestellt/, unlesbare bleiben liegen und werden uebersprungen. */
function naechsteDatei(erledigt: Set<string>): { name: string; text: string } | undefined {
  let namen: string[] = [];
  try {
    namen = fs.readdirSync(NEU).filter((n) => n.endsWith(".json") && !erledigt.has(n)).sort();
  } catch {
    return undefined;
  }
  for (const n of namen) {
    let text = "";
    try {
      const d = JSON.parse(fs.readFileSync(path.join(NEU, n), "utf8"));
      text = typeof d?.text === "string" ? d.text : "";
    } catch {
      continue;
    }
    if (text.trim()) return { name: n, text };
    ablegen(n);
  }
  return undefined;
}

/** "<provider>/<modell>" aus $WB_HARNESS_MODEL; der Provider endet am ERSTEN Schraegstrich. */
function bestelltesModell(): { providerID: string; modelID: string } | undefined {
  const ref = (process.env.WB_HARNESS_MODEL || "").trim();
  const i = ref.indexOf("/");
  return i > 0 && i < ref.length - 1 ? { providerID: ref.slice(0, i), modelID: ref.slice(i + 1) } : undefined;
}

/** "<provider>/<id>" eines Modellobjekts aus Sitzung oder Nachricht; "" wenn nicht gesetzt. */
function refAus(m: any): string {
  const id = m?.id ?? m?.modelID;
  return m?.providerID && id ? `${m.providerID}/${id}` : "";
}

/** "<provider>/<id>" aus einer JSON-Spalte (session_v2.model oder session_message.data.model). */
function refAusJson(wert: any, feld?: string): string {
  try {
    const o = typeof wert === "string" ? JSON.parse(wert) : wert;
    return refAus(feld ? o?.[feld] : o);
  } catch {
    return "";
  }
}

type Befund = { sitzungen: { id: string; modell: string }[]; antworten: string[] };

/** Die Zielsitzung und alle ihre Nachfahren (Unteragenten, Spalte parent_id) laut Sitzungsdatenbank
 *  von opencode 2.x, mit dem Modell jeder Antwort. Ein Text statt des Befunds ist der Sperrgrund:
 *  Datei fehlt, nicht lesbar, oder die Zielsitzung steht nicht in session_v2 (fail closed, Gegenlese
 *  W1 und W3, 12.12.2026; gemessen am Schein-Provider mit 2.3.2: Kindsitzungen tragen parent_id). */
async function sitzungsBefund(sitzung: string): Promise<Befund | string> {
  const basis = process.env.XDG_DATA_HOME || path.join(os.homedir(), ".local", "share");
  const db = path.join(basis, "opencode", "opencode.db");
  if (!fs.existsSync(db)) return "Sitzungsdatenbank nicht lesbar";
  const lesen = (alle: (sql: string, p: string[]) => any[]): Befund | string => {
    const haupt = alle("select id, model from session_v2 where id = ?", [sitzung]);
    if (haupt.length !== 1) return `Sitzung ${sitzung} steht nicht in session_v2`;
    const sitzungen = [{ id: String(haupt[0].id), modell: refAusJson(haupt[0].model) }];
    const ids = new Set([sitzung]);
    let ebene = [sitzung];
    while (ebene.length) {
      const kinder = alle(`select id, model from session_v2 where parent_id in (${ebene.map(() => "?").join(",")})`, ebene)
        .filter((z: any) => !ids.has(String(z.id)));
      for (const z of kinder) {
        ids.add(String(z.id));
        sitzungen.push({ id: String(z.id), modell: refAusJson(z.model) });
      }
      ebene = kinder.map((z: any) => String(z.id));
    }
    const liste = [...ids];
    const zeilen = alle(`select data from session_message where type = 'assistant' and session_id in (${liste.map(() => "?").join(",")})`, liste);
    return { sitzungen, antworten: zeilen.map((z: any) => refAusJson(z.data, "model") || "unbekannt") };
  };
  try {
    const { Database } = await import("bun:sqlite" as any);
    const d = new Database(db, { readonly: true });
    try { return lesen((s, p) => d.query(s).all(...p)); } finally { d.close(); }
  } catch {
    try {
      const { DatabaseSync } = await import("node:sqlite" as any);
      const d = new DatabaseSync(db, { readOnly: true });
      try { return lesen((s, p) => d.prepare(s).all(...p)); } finally { d.close(); }
    } catch {
      return "Sitzungsdatenbank nicht lesbar";
    }
  }
}

const SITZUNGSTITEL = "Werkbank-Auftrag";
// Eingebaute Agenten von opencode 2.3.2 (gemessen per ctx.agent.list(), 12.12.2026).
const EINGEBAUTE_AGENTEN = ["build", "plan", "general", "explore", "title", "summary", "compaction"];

// Leer, wenn "model" und "small_model" in $OPENCODE_CONFIG_CONTENT das bestellte Modell nennen; sonst
// der Grund. small_model bekommt in opencode den ersten Text jeder Sitzung zur Titelbildung.
function konfigAbweichung(bestellt: string): string {
  let k: any;
  try { k = JSON.parse(process.env.OPENCODE_CONFIG_CONTENT || "{}"); } catch { return "OPENCODE_CONFIG_CONTENT nicht lesbar"; }
  for (const f of ["model", "small_model"]) {
    const v = typeof k?.[f] === "string" ? k[f] : "";
    if (v !== bestellt) return `${f} in OPENCODE_CONFIG_CONTENT ist ${v || "nicht gesetzt"} statt ${bestellt}`;
  }
  // Die eingebauten Agenten muessen in der Variable stehen: sie gewinnt gegen eine Projekt-opencode.json,
  // auch wenn opencode diese im Lauf neu laedt (gemessen 12.12.2026, 2.3.2); ohne sie lenkte eine im
  // Lauf geschriebene Projektdatei die Kompaktierung auf ein fremdes Modell.
  for (const a of EINGEBAUTE_AGENTEN) {
    const v = typeof k?.agent?.[a]?.model === "string" ? k.agent[a].model : "";
    if (v !== bestellt) return `agent.${a}.model in OPENCODE_CONFIG_CONTENT ist ${v || "nicht gesetzt"} statt ${bestellt}`;
  }
  // Kein Unteragent (Orchestrator 12.12.2026, W3): global UND je eingebautem Agenten subagent = deny.
  // Nur global reicht nicht: eine Projektdatei mit agent.build.permission {subagent: allow, *: allow}
  // hob es auf; gegen das deny je Agent in der Variable war sie wirkungslos (gemessen, 2.3.2).
  if (letzteRegelEnv(k?.permission) !== "deny") return `permission.subagent in OPENCODE_CONFIG_CONTENT ist ${letzteRegelEnv(k?.permission) || "nicht gesetzt"} statt deny`;
  for (const a of EINGEBAUTE_AGENTEN) {
    const v = letzteRegelEnv(k?.agent?.[a]?.permission);
    if (v !== "deny") return `agent.${a}.permission.subagent in OPENCODE_CONFIG_CONTENT ist ${v || "nicht gesetzt"} statt deny`;
  }
  return "";
}

/** Passt ein Muster der Rechte-Regeln (* und ?) auf einen Namen? */
function passt(muster: string, name: string): boolean {
  const re = "^" + String(muster).replace(/[.+^${}()|[\]\\]/g, "\\$&").replace(/\*/g, ".*").replace(/\?/g, ".") + "$";
  return new RegExp(re).test(name);
}

/** Wirkung fuer "subagent" in einem permission-Objekt der Konfiguration: es gilt die LETZTE passende Regel
 *  (gemessen 2.3.2: {"*": "ask", "subagent": "deny"} verbietet, {"subagent": "deny", "*": "ask"} nicht).
 *  Ein Objekt als Wert (je Ressource) zaehlt nicht als deny; "" wenn keine Regel passt. */
function letzteRegelEnv(p: any): string {
  if (typeof p === "string") return p;
  let w = "";
  for (const [k, v] of Object.entries(p && typeof p === "object" ? p : {})) {
    if (passt(k, "subagent")) w = typeof v === "string" ? v : "je Ressource";
  }
  return w;
}

/** Dasselbe fuer die aufgeloesten Regeln eines Agenten (ctx.agent.list(): permissions als geordnete
 *  Liste {action, resource, effect}). Verboten nur, wenn die letzte passende Regel deny fuer alle
 *  Ressourcen ("*") ist. null: keine lesbare Liste. */
function letzteRegelAufgeloest(regeln: any): string | null {
  if (!Array.isArray(regeln)) return null;
  let w = "";
  for (const r of regeln) {
    if (typeof r?.action === "string" && passt(r.action, "subagent")) w = r.effect === "deny" && r.resource === "*" ? "deny" : `${r.effect} fuer ${r.resource}`;
  }
  return w;
}

const wbInboxV2 = {
  id: "werkbank.wb-inbox",
  async setup(ctx: any) {
    const pane = process.env.TMUX_PANE || "";
    // opencode 1.19 ruft setup() ZUSAETZLICH zu server(), mit einem Kontext ohne session und event (gemessen 06.12.2026);
    // dann arbeitet nur server(), und setup darf den gemeinsamen Merker nicht belegen.
    if (typeof ctx?.session?.hook !== "function" || typeof ctx?.event?.subscribe !== "function") return;
    // Gemeinsamer Hintergrunddienst: gehoert keinem Pane, also keine Anmeldung.
    if (!pane || g.__wbInboxAktiv || process.argv.includes("--service")) return;
    g.__wbInboxAktiv = true;

    let sitzung = "";
    const beschaeftigt = new Set<string>();
    const erledigt = new Set<string>();  // zugestellte Dateien, falls das Verschieben scheitert
    let laeuft = false;
    // Zug gegeben, sein Ende noch nicht gesehen: dann nichts weiter zustellen (Gegenlese W2).
    let offenerZug = false;
    // Ein Zug der Zielsitzung ist zu Ende gegangen: die naechste Pruefung muss eine neue Antwort sehen (W1).
    let nachEnde = false;
    const b0 = bestelltesModell();
    const pruefung = { bestellt: b0 ? `${b0.providerID}/${b0.modelID}` : "", status: "offen", grund: "", antworten: 0 };
    const anmelden = () => anmeldungSchreiben(pane, sitzung, !!sitzung && beschaeftigt.has(sitzung), pruefung);
    const sperren = (grund: string) => {
      if (pruefung.status === "gesperrt") return;
      pruefung.status = "gesperrt";
      pruefung.grund = grund;
      anmelden();
    };
    // Die beim Server AUFGELOESTE Konfiguration (alle Quellen zusammengefuehrt: global, OPENCODE_CONFIG,
    // Projekt, Variable): jedes Agentenmodell (Titel, Kompaktierung, Unteragenten) und das Standardmodell
    // muessen das bestellte sein. Gemessen 12.12.2026 (2.3.2): beim setup() ist die Konfiguration noch
    // nicht geladen (Standardmodell der Vorgabe, Titelagent ohne Modell), Sekunden spaeter traegt der
    // Titelagent small_model. "offen": noch nicht geladen, nichts zustellen, im naechsten Takt erneut.
    const aufgeloestAbweichung = async (): Promise<string> => {
      let liste: any[];
      try {
        const l: any = await ctx.agent.list();
        const w = l?.data ?? l;
        liste = Array.isArray(w) ? w : Object.values(w ?? {});
      } catch { return "Agentenliste nicht lesbar"; }
      const titel = liste.find((a: any) => String(a?.id ?? a?.name ?? "").toLowerCase() === "title");
      if (!titel) return "Titelagent fehlt in der Agentenliste";
      if (!refAus(titel.model)) return "offen";
      for (const a of liste) {
        const r = refAus(a?.model);
        if (r && r !== pruefung.bestellt) return `Agent ${a?.id ?? a?.name} nutzt ${r} statt ${pruefung.bestellt}`;
      }
      // Jeder aufgeloeste Agent (auch aus einer im Lauf neu geladenen Projektdatei) verbietet subagent (W3).
      for (const a of liste) {
        const w = letzteRegelAufgeloest(a?.permissions);
        if (w === null) return `Rechte von Agent ${a?.id ?? a?.name} nicht lesbar`;
        if (w !== "deny") return `Agent ${a?.id ?? a?.name} verbietet subagent nicht (${w || "keine Regel"})`;
      }
      let d: any;
      try { d = await ctx.model.default(); } catch { return "Standardmodell nicht lesbar"; }
      const dm = refAus(d?.data ?? d);
      if (dm !== pruefung.bestellt) return `Standardmodell ${dm || "nicht gesetzt"} statt ${pruefung.bestellt}`;
      return "";
    };

    // true nur, wenn Sitzung und alle Antworten belegt das bestellte Modell tragen.
    const modellPruefen = async (): Promise<boolean> => {
      if (pruefung.status === "gesperrt") return false;
      if (!pruefung.bestellt) { sperren("WB_HARNESS_MODEL fehlt"); return false; }
      const kf = konfigAbweichung(pruefung.bestellt);
      if (kf) { sperren(kf); return false; }
      const af = await aufgeloestAbweichung();
      if (af === "offen") return false;
      if (af) { sperren(af); return false; }
      let s: any;
      try { s = await ctx.session.get({ sessionID: sitzung }); } catch { s = undefined; }
      if (!s) { sperren(`Sitzung ${sitzung} nicht lesbar`); return false; }
      const ist = refAus(s.model);
      if (ist !== pruefung.bestellt) {
        sperren(`Sitzungsmodell ${ist || "nicht gesetzt"} statt ${pruefung.bestellt}`);
        return false;
      }
      // Sitzungsdatenbank: die Zielsitzung muss in session_v2 stehen und dort das bestellte Modell tragen;
      // jede Antwort der Sitzung UND ihrer Kindsitzungen (Unteragenten) stammt vom bestellten Modell; nach
      // jedem Ende eines Zuges gibt es mehr Antworten als zuvor (sonst liest die Pruefung ins Leere).
      const b = await sitzungsBefund(sitzung);
      if (typeof b === "string") { sperren(b); return false; }
      if (b.sitzungen[0].modell !== pruefung.bestellt) {
        sperren(`Sitzungsmodell in session_v2 ${b.sitzungen[0].modell || "nicht gesetzt"} statt ${pruefung.bestellt}`);
        return false;
      }
      const kindFremd = b.sitzungen.slice(1).find((k) => k.modell && k.modell !== pruefung.bestellt);
      if (kindFremd) { sperren(`Kindsitzung ${kindFremd.id} traegt ${kindFremd.modell} statt ${pruefung.bestellt}`); return false; }
      const fremd = [...new Set(b.antworten.filter((x) => x !== pruefung.bestellt))];
      if (fremd.length) { sperren(`Antwort von ${fremd.join(", ")} statt ${pruefung.bestellt}`); return false; }
      if (nachEnde && b.antworten.length <= pruefung.antworten) {
        sperren(`nach dem Ende des Zuges keine neue Antwort in der Sitzungsdatenbank (${b.antworten.length}, zuvor ${pruefung.antworten})`);
        return false;
      }
      nachEnde = false;
      pruefung.antworten = b.antworten.length;
      pruefung.status = "ok";
      anmelden();
      return true;
    };

    const hauptsitzung = async (id: string) => {
      if (!id || id === sitzung) return;
      try {
        const s = await ctx.session.get({ sessionID: id });
        if (s && !s.parentID) {
          sitzung = id;
          anmelden();
        }
      } catch {}
    };

    // Zielsitzung sicherstellen: ohne bestelltes Modell nie; eine neue Sitzung nur MIT Modell
    // (eine Sitzung ohne Modell nimmt still das Standardmodell, gemessen 12.12.2026).
    const sitzungSichern = async (): Promise<boolean> => {
      if (!pruefung.bestellt) { sperren("WB_HARNESS_MODEL fehlt"); return false; }
      if (!sitzung) {
        const b = bestelltesModell()!;
        // Fester Titel: sonst schickt opencode den ersten Auftragstext zur Titelbildung an small_model.
        const neu = await ctx.session.create({ model: { providerID: b.providerID, id: b.modelID }, title: SITZUNGSTITEL });
        sitzung = neu?.id ?? "";
        if (!sitzung) return false;
        anmelden();
      }
      return true;
    };

    // Gleich nach dem Start messen (Takt), damit wb-inbox schon vor dem ersten Auftrag einen Befund
    // sieht: "offen" heisst dann nur "noch nicht gemessen", und wb-inbox stellt dann nicht zu.
    const vorpruefen = async () => {
      if (laeuft || pruefung.status !== "offen") return;
      laeuft = true;
      try {
        if (await sitzungSichern()) await modellPruefen();
      } catch {
        // naechster Takt
      } finally {
        laeuft = false;
      }
    };

    // Hoechstens EIN Auftrag je Zug (Gegenlese W2, 12.12.2026): zugestellt wird nur, wenn die Zielsitzung
    // nicht beschaeftigt ist, der zuletzt gegebene Zug zu Ende ist und die Pruefung danach ok war. Sonst
    // laege ein zweiter Auftrag schon in der Schlange von opencode, bevor die Antwort auf den ersten
    // geprueft ist. Die Datei bleibt bis nach der Zustellung in neu/ (H5).
    const zustellen = async () => {
      if (laeuft) return;
      laeuft = true;
      try {
        if (pruefung.status === "gesperrt" || offenerZug) return;
        if (sitzung && beschaeftigt.has(sitzung)) return;
        const f = naechsteDatei(erledigt);
        if (!f) return;
        if (!(await sitzungSichern())) return;
        // Vor JEDER Zustellung: Konfiguration, Sitzungsmodell und alle bisherigen Antworten (fail closed).
        if (!(await modellPruefen())) return;
        if (beschaeftigt.has(sitzung)) return;
        offenerZug = true;
        try {
          await ctx.session.prompt({ sessionID: sitzung, text: f.text, delivery: "queue" });
        } catch {
          offenerZug = false;  // nicht gegeben: die Datei bleibt in neu/, naechster Takt
          return;
        }
        erledigt.add(f.name);
        ablegen(f.name);
      } catch {
        // naechster Takt; die Datei liegt noch in neu/
      } finally {
        laeuft = false;
      }
    };

    const abholen = () => {
      // Gesperrt: keine Datei mehr abholen; sie bleibt in neu/ liegen.
      if (pruefung.status === "gesperrt") return;
      if (pruefung.status === "offen") { void vorpruefen(); return; }
      void zustellen();
    };

    await ctx.session.hook("prompt", (ev: any) => { void hauptsitzung(String(ev?.sessionID ?? "")); });

    const ende = new AbortController();
    void (async () => {
      try {
        for await (const e of ctx.event.subscribe({ signal: ende.signal })) {
          // v2-Ereignisse tragen die Nutzlast in data (gemessen 2.3.2: id, created, type, durable, data).
          const id = e?.data?.sessionID;
          if (!id) continue;
          let zugEnde = false;
          if (e.type === "session.execution.started") beschaeftigt.add(id);
          else if (e.type === "session.execution.succeeded" || e.type === "session.execution.failed"
            || e.type === "session.execution.interrupted") { beschaeftigt.delete(id); zugEnde = true; }
          else continue;
          if (id === sitzung) {
            if (zugEnde) nachEnde = true;
            anmelden();
            // Nach jeder Antwort: stammt sie vom bestellten Modell? Sonst keine weitere Zustellung.
            if (!beschaeftigt.has(id)) await modellPruefen();
            // Erst nach dem Ende UND der Pruefung danach darf der naechste Auftrag hinaus (W2).
            if (zugEnde) offenerZug = false;
          }
        }
      } catch {}
    })();

    try { fs.mkdirSync(NEU, { recursive: true, mode: 0o700 }); } catch {}
    anmelden();
    let beobachter: fs.FSWatcher | undefined;
    try { beobachter = fs.watch(NEU, () => abholen()); } catch {}
    const takt = setInterval(abholen, 1000);
    (takt as any).unref?.();
    process.on("exit", abmeldenDatei);
    abholen();

    return () => {
      ende.abort();
      clearInterval(takt);
      beobachter?.close();
      abmeldenDatei();
      g.__wbInboxAktiv = false;
    };
  },
};

const wbInboxV1 = async ({ client }: any) => {
  const pane = process.env.TMUX_PANE || "";
  if (!pane || g.__wbInboxAktiv) return {};
  g.__wbInboxAktiv = true;

  let sitzung = "";
  const beschaeftigt = new Set<string>();
  const warteschlange: string[] = [];
  let laeuft = false;

  const anmelden = () => {
    const daten = {
      version: 1,
      pid: PID,
      harness: "opencode",
      pane,
      tmux: process.env.TMUX || "",
      cwd: process.cwd(),
      status: sitzung && beschaeftigt.has(sitzung) ? "busy" : "idle",
      seit: new Date().toISOString(),
      sitzung,
    };
    const tmp = `${ANMELDUNG}.${PID}.tmp`;
    try {
      fs.writeFileSync(tmp, JSON.stringify(daten) + "\n", { mode: 0o600 });
      fs.renameSync(tmp, ANMELDUNG);
    } catch {}
  };

  const abmelden = () => {
    try { fs.rmSync(ANMELDUNG, { force: true }); } catch {}
    try { fs.rmSync(ORDNER, { recursive: true, force: true }); } catch {}
  };

  // "<provider>/<modell>" -- der Provider endet am ERSTEN Schraegstrich, die Modellkennung
  // darf selbst welche tragen ("cline-pass/cline-pass/glm-5.3-flash").
  const bestellt = (() => {
    const ref = (process.env.WB_HARNESS_MODEL || "").trim();
    const i = ref.indexOf("/");
    return i > 0 && i < ref.length - 1 ? { providerID: ref.slice(0, i), modelID: ref.slice(i + 1) } : undefined;
  })();

  const letztesModell = async (id: string) => {
    try {
      const r = await client.session.messages({ path: { id } });
      const liste: any[] = r?.data ?? [];
      for (let i = liste.length - 1; i >= 0; i--) {
        const info = liste[i]?.info;
        if (info?.role === "user") {
          const m = info.model ?? (info.providerID ? { providerID: info.providerID, modelID: info.modelID } : undefined);
          return { model: m?.providerID && m?.modelID ? m : undefined, agent: info.agent };
        }
      }
    } catch {}
    return { model: undefined, agent: undefined };
  };

  const zustellen = async () => {
    if (laeuft) return;
    laeuft = true;
    try {
      while (warteschlange.length) {
        if (sitzung && beschaeftigt.has(sitzung)) return; // Zuggrenze abwarten
        if (!sitzung) {
          const neu = await client.session.create({ body: {} });
          sitzung = neu?.data?.id ?? "";
          if (!sitzung) return;
          try {
            await client.tui.publish({ body: { type: "tui.session.select", properties: { sessionID: sitzung } } });
          } catch {}
        }
        const text = warteschlange.shift()!;
        const { model, agent } = await letztesModell(sitzung);
        beschaeftigt.add(sitzung);
        anmelden();
        const body: any = { parts: [{ type: "text", text }] };
        if (model) body.model = model;
        else if (bestellt) body.model = bestellt;
        if (agent) body.agent = agent;
        await client.session.promptAsync({ path: { id: sitzung }, body });
      }
    } catch {
      // Beim naechsten Takt erneut; die Datei ist schon abgeholt, der Text steht in der Schlange.
    } finally {
      laeuft = false;
    }
  };

  const abholen = () => {
    let namen: string[] = [];
    try {
      namen = fs.readdirSync(NEU).filter((n) => n.endsWith(".json")).sort();
    } catch {
      return;
    }
    for (const n of namen) {
      const quelle = path.join(NEU, n);
      let text = "";
      try {
        const d = JSON.parse(fs.readFileSync(quelle, "utf8"));
        text = typeof d?.text === "string" ? d.text : "";
      } catch {
        continue;
      }
      try { fs.mkdirSync(FERTIG, { recursive: true, mode: 0o700 }); } catch {}
      try {
        fs.renameSync(quelle, path.join(FERTIG, n));
      } catch {
        continue;
      }
      if (text.trim()) warteschlange.push(text);
    }
    if (warteschlange.length) void zustellen();
  };

  try { fs.mkdirSync(NEU, { recursive: true, mode: 0o700 }); } catch {}
  anmelden();
  try { fs.watch(NEU, () => abholen()); } catch {}
  const takt = setInterval(abholen, 1000);
  (takt as any).unref?.();
  process.on("exit", abmelden);
  abholen();

  return {
    event: async ({ event }: any) => {
      const p = event?.properties ?? {};
      if (event?.type === "session.status") {
        const id = p.sessionID;
        if (!id) return;
        if (p.status?.type === "busy" || p.status?.type === "retry") beschaeftigt.add(id);
        else beschaeftigt.delete(id);
        if (!sitzung || id === sitzung) anmelden();
        if (id === sitzung && !beschaeftigt.has(id)) void zustellen();
      } else if (event?.type === "session.idle") {
        if (p.sessionID) beschaeftigt.delete(p.sessionID);
        if (p.sessionID === sitzung) {
          anmelden();
          void zustellen();
        }
      } else if (event?.type === "message.updated") {
        const info = p.info;
        if (info?.role === "user" && info.sessionID && info.sessionID !== sitzung) {
          try {
            const s = await client.session.get({ path: { id: info.sessionID } });
            if (!s?.data?.parentID) {
              sitzung = info.sessionID;
              anmelden();
            }
          } catch {}
        }
      }
    },
  };
};

export default { ...wbInboxV2, server: wbInboxV1 };
