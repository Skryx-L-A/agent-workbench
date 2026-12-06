/**
 * wb-tokens fuer opencode -- zeigt nach jeder Antwort die Decode- und Prefill-Token/s (Ziel 6, B, qwen4-fern,
 * 05.12.2026). der Nutzer.
 *
 * Gehoert nach ~/.config/opencode/plugin/wb-tokens.ts (Quelle: shell/opencode-wb-tokens.ts im Repo claude-workbench).
 * Gegenstueck zu shell/pi-wb-footer.ts.
 *
 * MESSUNG (Typen @opencode-ai/sdk 1.18.x gen/types.gen.d.ts): das Ereignis message.part.updated liefert je Teil
 * (reasoning, text, Werkzeug) `time.start`; der fruehste Start eines Teils der Antwort ist der erste Token. Das
 * Ereignis message.updated einer Assistant-Nachricht liefert `time.created`, bei Abschluss `time.completed` und
 * `tokens {input, output, reasoning, cache}`.
 *   Decode  = (output + reasoning) / (completed - erster Teil)             Sekunden ab dem ersten Token
 *   Prefill = input / (erster Teil - created)                              nur mit mindestens 64 Eingabetokens und
 *                                                                          0,3 s; sonst keine Rate (gecachter Prompt)
 * Fehlt ein Teil der Zeiten, wird nur gezeigt, was sich messen laesst; nichts wird geschaetzt oder erfunden.
 *
 * ANZEIGE: die Plugin-Schnittstelle fuer Server-Plugins (opencode 1.18/1.19, Typ Hooks) hat keine Statuszeile und
 * kein Fuss-Element (PluginModule.tui ist `never`); der einzige belegte Weg zur Oberflaeche ist
 * client.tui.showToast. Darum ein kurzer Hinweis nach jeder abgeschlossenen Antwort statt einer festen Zeile.
 *
 * NUR EIN EXPORT, FUER OPENCODE 1 UND 2 (06.12.2026): opencode 1 ruft jeden Export einer Plugin-Datei als Plugin auf;
 * opencode 2 laedt nur einen Default-Export {id, setup} und meldet sonst "Plugin must export a default definition with
 * an id and an effect or setup function" (das Plugin fehlt dann still). Darum ein einziger Default-Export: opencode 1
 * (ab 1.18.29) ruft dessen server(), opencode 2 dessen setup() (wie opencode-wb-hooks.ts). Kein doppelter Lauf.
 * OPENCODE 2 (gemessen 06.12.2026 mit 2.3.2 und Stub-Modell, Ereignisse aus ctx.event.subscribe, Zeit in `created`):
 *   session.step.started      {sessionID, assistantMessageID, model: {id, providerID}, started}
 *   session.step.first-token  {sessionID, assistantMessageID}                     -> erster Token
 *   session.step.ended        {sessionID, assistantMessageID, finish, tokens {input, output, reasoning, cache}}
 * Die Rechnung ist dieselbe (created = started, completed = created von step.ended). setup hat keine
 * Toast-Schnittstelle; die Zeile geht auf stderr.
 */
const fmt = (n: number) => (n < 1000 ? `${Math.round(n)}` : `${(n / 1000).toFixed(n < 10000 ? 1 : 0)}k`);

/** Die Anzeigezeile einer abgeschlossenen Antwort, oder "" wenn sich nichts messen laesst. */
function zeile(modell: string | undefined, tok: any, angelegt: number | undefined, erster: number | undefined,
               fertig: number | undefined): string {
  tok = tok ?? {};
  const out = (tok.output ?? 0) + (tok.reasoning ?? 0);
  const teile: string[] = [];
  if (erster && fertig && out > 0 && fertig - erster > 200) teile.push(`Decode ${fmt(out / ((fertig - erster) / 1000))} tok/s`);
  const pre = erster && angelegt ? (erster - angelegt) / 1000 : 0;
  if ((tok.input ?? 0) >= 64 && pre >= 0.3) teile.push(`Prefill ${fmt(tok.input / pre)} tok/s (${pre.toFixed(pre < 10 ? 1 : 0)} s)`);
  return teile.length ? `${modell ?? "Modell"}: ${teile.join(" · ")}` : "";
}

const wbTokensV1 = async ({ client }: any) => {
  const erster = new Map<string, number>(); // messageID -> frueheste Startzeit eines Teils
  const gezeigt = new Set<string>();

  const zeige = async (info: any) => {
    const text = zeile(info.modelID, info.tokens, info.time?.created, erster.get(info.id), info.time?.completed);
    if (!text) return;
    try {
      await client?.tui?.showToast?.({ body: { message: text, variant: "info", duration: 6000 } });
    } catch { /* Anzeige darf nie die Sitzung stoeren */ }
  };

  return {
    event: async ({ event }: any) => {
      try {
        if (event?.type === "message.part.updated") {
          const p = event.properties?.part;
          const s = p?.time?.start ?? p?.state?.time?.start;
          if (p?.messageID && typeof s === "number") {
            const alt = erster.get(p.messageID);
            if (alt === undefined || s < alt) erster.set(p.messageID, s);
          }
        } else if (event?.type === "message.updated") {
          const info = event.properties?.info;
          if (info?.role === "assistant" && info.time?.completed && !gezeigt.has(info.id)) {
            gezeigt.add(info.id);
            await zeige(info);
            erster.delete(info.id);
          }
        }
      } catch { /* ein Fehler hier darf nie eine Sitzung stoeren */ }
    },
  };
};

const wbTokensV2 = {
  id: "werkbank.wb-tokens",
  async setup(ctx: any) {
    // opencode 1.19 ruft setup() ZUSAETZLICH zu server(), mit einem Kontext ohne event (gemessen 06.12.2026); dann
    // arbeitet nur server(), sonst kaeme jede Zeile doppelt.
    if (typeof ctx?.event?.subscribe !== "function") return;
    const schritte = new Map<string, { modell?: string; angelegt?: number; erster?: number }>();
    const ende = new AbortController();
    void (async () => {
      try {
        for await (const e of ctx.event.subscribe({ signal: ende.signal })) {
          try {
            const d = e?.data ?? {};
            const id = String(d.assistantMessageID ?? "");
            if (!id) continue;
            if (e.type === "session.step.started") {
              schritte.set(id, { modell: d.model?.id, angelegt: typeof d.started === "number" ? d.started : e.created });
            } else if (e.type === "session.step.first-token") {
              const s = schritte.get(id);
              if (s && s.erster === undefined && typeof e.created === "number") s.erster = e.created;
            } else if (e.type === "session.step.ended" || e.type === "session.step.failed") {
              const s = schritte.get(id);
              schritte.delete(id);
              if (!s || e.type === "session.step.failed") continue;
              const text = zeile(s.modell, d.tokens, s.angelegt, s.erster, e.created);
              if (text) console.error(`wb-tokens: ${text}`);
            }
          } catch { /* ein Fehler hier darf nie eine Sitzung stoeren */ }
        }
      } catch { /* Strom beendet (Abbau oder Abbruch) */ }
    })();
    return () => ende.abort();
  },
};

export default { ...wbTokensV2, server: wbTokensV1 };
