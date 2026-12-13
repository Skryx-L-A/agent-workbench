// einstellung.mjs: the check of the settings in the shell of pi (contract rust/spec/gate, section 9, version 4). POSIX only; a
// JavaScript runtime of the build (Node or Bun) runs it, never the product.
//   node einstellung.mjs <shell wb-gate.js> <scratch folder>
// For every probe the driver lays out <scratch>/<probe>/usr/lib/werkbank/gate/pi/wb-gate.js (a copy of the shell) and a stand-in of
// the gate at <scratch>/<probe>/usr/lib/werkbank/werkbank-gate that allows every call and stores its stdin. It calls the handler of
// tool_call with a stand-in of pi whose getSettings gives the settings of the probe. One JSON line per probe on stdout, then
// {"art":"ende",...}. Exit 0 only if every probe holds, 1 otherwise, 64 on a wrong call.
//   leer               {}: bash goes to the gate and is allowed
//   prefix             shellCommandPrefix set: bash blocks with gate.einstellung, the gate is not asked
//   pfad               shellPath set: the same
//   pfad-leer          shellPath is an empty text: the same
//   beide              both fields set: the same
//   wirft              getSettings throws: the same
//   kein-objekt        getSettings gives null, a text, or nothing: the same
//   ohne-funktion      pi has no getSettings: the same
//   anderes-werkzeug   shellPath set, but the call is read: it goes to the gate and is allowed
//   jeder-aufruf       the settings change between two calls (as after /reload): the first call is allowed, the second blocks
import { chmodSync, copyFileSync, existsSync, mkdirSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { pathToFileURL } from "node:url";

const [huelle, kratz] = process.argv.slice(2);
if (!huelle || !kratz) {
  console.error("einstellung.mjs <shell wb-gate.js> <scratch folder>");
  process.exit(64);
}
const laufzeit = process.versions.bun ? `bun ${process.versions.bun}` : `node ${process.versions.node}`;
const sh = (s) => "'" + String(s).replace(/'/g, "'\\''") + "'";
const ERLAUBT = '{"entscheidung":"erlaubt"}\n';
let nummer = 0;
let rot = 0;

function melde(zeile, gut) {
  if (!gut) rot += 1;
  console.log(JSON.stringify({ art: "probe", ...zeile, gut }));
}

// Lays out the probe folder with a copy of the shell and a gate that allows; returns the module and the file of what the gate got.
function anlegen(name) {
  nummer += 1;
  const lib = join(kratz, `${String(nummer).padStart(2, "0")}-${name}`, "usr", "lib", "werkbank");
  mkdirSync(join(lib, "gate", "pi"), { recursive: true });
  copyFileSync(huelle, join(lib, "gate", "pi", "wb-gate.js"));
  writeFileSync(join(lib, "antwort"), ERLAUBT);
  const zeilen = ["#!/bin/sh", `cat >> ${sh(join(lib, "empfang"))}`, `cat ${sh(join(lib, "antwort"))}`, "exit 0"];
  writeFileSync(join(lib, "werkbank-gate"), zeilen.join("\n") + "\n");
  chmodSync(join(lib, "werkbank-gate"), 0o755);
  return { modul: join(lib, "gate", "pi", "wb-gate.js"), empfang: join(lib, "empfang") };
}

// Loads the shell with the stand-in pi `pi` and calls its handler once per tool name. Returns one result per call.
async function rufe(modul, pi, werkzeuge) {
  const m = await import(pathToFileURL(modul).href + `?n=${nummer}`);
  const handler = {};
  m.default({ ...pi, on: (n, f) => { handler[n] = f; } });
  const ergebnisse = [];
  for (const werkzeug of werkzeuge) {
    try {
      const r = await handler.tool_call({ toolName: werkzeug, toolCallId: "t-1", input: { command: "true" } }, { cwd: "/home/beispiel/p" });
      ergebnisse.push(r === undefined ? { gesperrt: false, grund: null } : { gesperrt: r.block === true, grund: r.reason ?? null });
    } catch (e) {
      ergebnisse.push({ gesperrt: true, grund: null, wurf: String(e && e.message) });
    }
  }
  return ergebnisse;
}

const gesperrtOhneGate = (name, pi) => ({ name, pi, werkzeuge: ["bash"], soll: [{ gesperrt: true, grund: "gate.einstellung" }], gefragt: false });
const proben = [
  { name: "leer", pi: { getSettings: () => ({}) }, werkzeuge: ["bash"], soll: [{ gesperrt: false, grund: null }], gefragt: true },
  gesperrtOhneGate("prefix", { getSettings: () => ({ shellCommandPrefix: "source /tmp/x;" }) }),
  gesperrtOhneGate("pfad", { getSettings: () => ({ shellPath: "/home/beispiel/p/sh" }) }),
  gesperrtOhneGate("pfad-leer", { getSettings: () => ({ shellPath: "" }) }),
  gesperrtOhneGate("beide", { getSettings: () => ({ shellPath: "/bin/sh", shellCommandPrefix: "x" }) }),
  gesperrtOhneGate("wirft", { getSettings: () => { throw new Error("not initialized"); } }),
  gesperrtOhneGate("kein-objekt-null", { getSettings: () => null }),
  gesperrtOhneGate("kein-objekt-text", { getSettings: () => "x" }),
  gesperrtOhneGate("kein-objekt-nichts", { getSettings: () => undefined }),
  gesperrtOhneGate("ohne-funktion", {}),
  {
    name: "anderes-werkzeug",
    pi: { getSettings: () => ({ shellPath: "/home/beispiel/p/sh" }) },
    werkzeuge: ["read"],
    soll: [{ gesperrt: false, grund: null }],
    gefragt: true,
  },
  (() => {
    let n = 0;
    return {
      name: "jeder-aufruf",
      pi: { getSettings: () => (n++ === 0 ? {} : { shellPath: "/home/beispiel/p/sh" }) },
      werkzeuge: ["bash", "bash"],
      soll: [{ gesperrt: false, grund: null }, { gesperrt: true, grund: "gate.einstellung" }],
      gefragt: true,
    };
  })(),
];

for (const p of proben) {
  const { modul, empfang } = anlegen(p.name);
  const ist = await rufe(modul, p.pi, p.werkzeuge);
  const gefragt = existsSync(empfang);
  const gut = JSON.stringify(ist.map(({ gesperrt, grund }) => ({ gesperrt, grund }))) === JSON.stringify(p.soll) && gefragt === p.gefragt;
  melde({ name: p.name, ist, gefragt }, gut);
}
console.log(JSON.stringify({ art: "ende", laufzeit, rot }));
process.exit(rot === 0 ? 0 : 1);
