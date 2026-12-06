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
 * NUR EIN EXPORT: opencode ruft jeden Export einer Plugin-Datei als Plugin auf.
 */
export const WbTokens = async ({ client }: any) => {
  const erster = new Map<string, number>(); // messageID -> frueheste Startzeit eines Teils
  const gezeigt = new Set<string>();
  const fmt = (n: number) => (n < 1000 ? `${Math.round(n)}` : `${(n / 1000).toFixed(n < 10000 ? 1 : 0)}k`);

  const zeige = async (info: any) => {
    const tok = info.tokens ?? {};
    const out = (tok.output ?? 0) + (tok.reasoning ?? 0);
    const start = erster.get(info.id);
    const ende = info.time?.completed;
    const teile: string[] = [];
    if (start && ende && out > 0 && ende - start > 200) teile.push(`Decode ${fmt(out / ((ende - start) / 1000))} tok/s`);
    const pre = start && info.time?.created ? (start - info.time.created) / 1000 : 0;
    if ((tok.input ?? 0) >= 64 && pre >= 0.3) teile.push(`Prefill ${fmt(tok.input / pre)} tok/s (${pre.toFixed(pre < 10 ? 1 : 0)} s)`);
    if (!teile.length) return;
    try {
      await client?.tui?.showToast?.({ body: { message: `${info.modelID ?? "Modell"}: ${teile.join(" · ")}`, variant: "info", duration: 6000 } });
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
