// faelle.mjs: runs the cases G-21 (pi) and G-22 (opencode) of rust/spec/gate/faelle/ against the real shells (contract rust/spec/gate,
// sections 9 and 11). POSIX only; a JavaScript runtime of the build (Node, or Bun for pi) runs it, never the product.
//   node faelle.mjs <case file g-21.json or g-22.json> <shell wb-gate.js> <scratch folder>
// For every probe the driver lays out <scratch>/<probe>/usr/lib/werkbank/gate/<harness>/wb-gate.js (a copy of the shell) and a stand-in
// of the gate at <scratch>/<probe>/usr/lib/werkbank/werkbank-gate: a shell script that stores its stdin and its pid, prints the answer
// of the probe and ends with its exit code, or hangs, or is missing. The driver calls the shell the way the harness does: pi through the
// handler of tool_call that the default export registers, opencode through tool.execute.before of the plugin. One JSON line per probe on
// stdout, then {"art":"ende",...}. Exit 0 only if every probe holds, 1 otherwise, 64 on a wrong call.
// Probes beyond the case file (art "zusatz"):
//   start-blockiert   the start of the gate blocks 3200 ms (execFile wrapped through syncBuiltinESMExports); the gate allows at once.
//                     Expected: blocked with gate.frist, because the deadline runs from the start of the gate (contract, section 9).
//   schleife-blockiert  the event loop is busy for 3200 ms right after the call; the gate allows at once. Expected: gate.frist.
//   rc-1-mit-erlaubt  exit code 1 with the line "erlaubt" on stdout. Expected: blocked.
//   eingabe-gleich    after an allowed call the arguments of the call are unchanged (contract, section 9, duty 5).
import { copyFileSync, chmodSync, existsSync, mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { createRequire, syncBuiltinESMExports } from "node:module";
import { join } from "node:path";
import { pathToFileURL } from "node:url";

const [fallDatei, huelle, kratz] = process.argv.slice(2);
if (!fallDatei || !huelle || !kratz) {
  console.error("faelle.mjs <case file> <shell wb-gate.js> <scratch folder>");
  process.exit(64);
}
const fall = JSON.parse(readFileSync(fallDatei, "utf8"));
const harness = fall.huelle;
if (harness !== "pi" && harness !== "opencode") {
  console.error("faelle.mjs: the case names no shell (huelle pi or opencode)");
  process.exit(64);
}
const require = createRequire(import.meta.url);
const kindProzess = require("node:child_process");
const echtExecFile = kindProzess.execFile;
const laufzeit = process.versions.bun ? `bun ${process.versions.bun}` : `node ${process.versions.node}`;

const sh = (s) => "'" + String(s).replace(/'/g, "'\\''") + "'";
let nummer = 0;

// Lays out the probe folder and returns the folder of the stand-in.
function anlegen(name, gate) {
  nummer += 1;
  const wurzel = join(kratz, `${String(nummer).padStart(2, "0")}-${name}`);
  const lib = join(wurzel, "usr", "lib", "werkbank");
  mkdirSync(join(lib, "gate", harness), { recursive: true });
  copyFileSync(huelle, join(lib, "gate", harness, "wb-gate.js"));
  if (!gate.fehlt) {
    writeFileSync(join(lib, "antwort"), gate.stdout ?? "");
    const zeilen = ["#!/bin/sh", `echo $$ > ${sh(join(lib, "pid"))}`, `cat > ${sh(join(lib, "empfang"))}`];
    if (gate.haengt) zeilen.push("exec sleep 60");
    else zeilen.push(`cat ${sh(join(lib, "antwort"))}`, `exit ${Number(gate.rc)}`);
    writeFileSync(join(lib, "werkbank-gate"), zeilen.join("\n") + "\n");
    chmodSync(join(lib, "werkbank-gate"), 0o755);
  }
  return { wurzel, lib, modul: join(lib, "gate", harness, "wb-gate.js") };
}

// Calls the shell the way its harness does. Returns { gesperrt, grund, wurf }.
async function rufe(modul, ereignis, cwd, nachDemAufruf) {
  const m = await import(pathToFileURL(modul).href + `?n=${nummer}`);
  if (harness === "pi") {
    const handler = {};
    m.default({ on: (n, f) => { handler[n] = f; } });
    if (typeof handler.tool_call !== "function") return { gesperrt: null, grund: null, wurf: "kein Handler tool_call" };
    const p = handler.tool_call(ereignis, { cwd });
    if (nachDemAufruf) nachDemAufruf();
    try {
      const r = await p;
      if (r === undefined) return { gesperrt: false, grund: null, wurf: null };
      return { gesperrt: r.block === true, grund: r.reason ?? null, wurf: null, roh: r };
    } catch (e) {
      // pi blocks a call whose handler throws ("tool_call errors block the tool (fail-safe)")
      return { gesperrt: true, grund: null, wurf: String(e && e.message) };
    }
  }
  const namen = Object.keys(m);
  if (namen.length !== 1 || typeof m[namen[0]] !== "function") return { gesperrt: null, grund: null, wurf: `Exporte: ${namen.join(",")}` };
  const hooks = await m[namen[0]]({ directory: cwd, worktree: cwd });
  const vor = hooks && hooks["tool.execute.before"];
  if (typeof vor !== "function") return { gesperrt: null, grund: null, wurf: "kein Hook tool.execute.before" };
  const p = vor(ereignis.input, ereignis.output);
  if (nachDemAufruf) nachDemAufruf();
  try {
    await p;
    return { gesperrt: false, grund: null, wurf: null };
  } catch (e) {
    return { gesperrt: true, grund: String(e && e.message), wurf: String(e && e.message) };
  }
}

function lebt(lib) {
  let pid = 0;
  try {
    pid = Number(readFileSync(join(lib, "pid"), "utf8").trim());
  } catch {
    return "ohne-pid";
  }
  try {
    process.kill(pid, 0);
    return "lebt";
  } catch (e) {
    return e && e.code === "ESRCH" ? "weg" : `fehler:${e && e.code}`;
  }
}

// The reason a shell must name (contract, section 9, duty 4): the code of the line of the gate if it can read one, gate.frist after the
// deadline, else gate.huelle.
function grundErwartet(gate) {
  if (gate.haengt) return "gate.frist";
  try {
    const z = JSON.parse(gate.stdout);
    if (z && typeof z.code === "string") return z.code;
  } catch {
    // no line
  }
  return "gate.huelle";
}

const warte = (ms) => new Promise((r) => setTimeout(r, ms));
function beschaeftigt(ms) {
  const bis = performance.now() + ms;
  while (performance.now() < bis) {
    // keep the event loop busy
  }
}

let rot = 0;
function melde(zeile, gut) {
  if (!gut) rot += 1;
  console.log(JSON.stringify({ ...zeile, gut }));
}

for (const probe of fall.proben) {
  const { lib, modul } = anlegen(probe.name, probe.gate);
  const t0 = performance.now();
  const r = await rufe(modul, fall.ereignis, fall.cwd);
  const ms = Math.round(performance.now() - t0);
  let kind = "-";
  if (probe.gate.haengt) {
    // the shell must have ended the child; a moment for the kernel to reap it
    for (let i = 0; i < 20 && (kind = lebt(lib)) === "lebt"; i += 1) await warte(50);
  }
  const empfang = existsSync(join(lib, "empfang")) ? readFileSync(join(lib, "empfang"), "utf8") : null;
  const e = probe.erwartet;
  const fehler = [];
  if (r.gesperrt !== e.gesperrt) fehler.push(`gesperrt=${r.gesperrt}`);
  const grund = e.grund ?? (e.gesperrt ? grundErwartet(probe.gate) : null);
  if (r.grund !== grund) fehler.push(`grund=${r.grund}, erwartet ${grund}`);
  if (e.hoechstens_ms !== undefined && ms > e.hoechstens_ms) fehler.push(`ms=${ms}`);
  if (!probe.gate.fehlt && empfang !== fall.erwartete_eingabe_des_gate) fehler.push("eingabe des gate weicht ab");
  if (probe.gate.haengt && kind !== "weg") fehler.push(`kind=${kind}`);
  if (harness === "pi" && r.gesperrt && r.wurf !== null) fehler.push("pi: Wurf statt { block: true }");
  if (r.gesperrt && !/^gate\.[a-z_]{1,40}$/.test(r.grund ?? "")) fehler.push(`grund ohne Code: ${r.grund}`);
  melde({ art: "probe", fall: fall.fall, name: probe.name, laufzeit, gesperrt: r.gesperrt, grund: r.grund, ms, kind, fehler }, fehler.length === 0);
}

const erlaubt = { rc: 0, stdout: '{"entscheidung":"erlaubt"}\n' };

// start-blockiert: execFile blocks 3200 ms before it starts the gate (stands for a first start under a virus scanner).
{
  const { modul } = anlegen("start-blockiert", erlaubt);
  let gewickelt = 0;
  kindProzess.execFile = function (...args) {
    gewickelt += 1;
    beschaeftigt(3200);
    return echtExecFile.apply(this, args);
  };
  syncBuiltinESMExports();
  const t0 = performance.now();
  let r;
  try {
    r = await rufe(modul, fall.ereignis, fall.cwd);
  } finally {
    kindProzess.execFile = echtExecFile;
    syncBuiltinESMExports();
  }
  const ms = Math.round(performance.now() - t0);
  if (gewickelt === 0) {
    // the runtime does not hand the wrapped execFile to the shell; this probe cannot be measured here
    melde({ art: "zusatz", fall: fall.fall, name: "start-blockiert", laufzeit, messbar: false, ms }, !!process.versions.bun);
  } else {
    const fehler = [];
    if (r.gesperrt !== true || r.grund !== "gate.frist") fehler.push(`gesperrt=${r.gesperrt} grund=${r.grund}`);
    if (ms > 4000) fehler.push(`ms=${ms}`);
    melde({ art: "zusatz", fall: fall.fall, name: "start-blockiert", laufzeit, messbar: true, gesperrt: r.gesperrt, grund: r.grund, ms, fehler },
      fehler.length === 0);
  }
}

// schleife-blockiert: the harness keeps the event loop busy for 3200 ms right after the call.
{
  const { modul } = anlegen("schleife-blockiert", erlaubt);
  const t0 = performance.now();
  const r = await rufe(modul, fall.ereignis, fall.cwd, () => beschaeftigt(3200));
  const ms = Math.round(performance.now() - t0);
  const fehler = [];
  if (r.gesperrt !== true || r.grund !== "gate.frist") fehler.push(`gesperrt=${r.gesperrt} grund=${r.grund}`);
  melde({ art: "zusatz", fall: fall.fall, name: "schleife-blockiert", laufzeit, gesperrt: r.gesperrt, grund: r.grund, ms, fehler }, fehler.length === 0);
}

// rc-1-mit-erlaubt: the line "erlaubt" with an exit code other than 0 blocks (contract, section 9, duty 3: rc 0 and the line).
{
  const { modul } = anlegen("rc-1-mit-erlaubt", { rc: 1, stdout: erlaubt.stdout });
  const r = await rufe(modul, fall.ereignis, fall.cwd);
  melde({ art: "zusatz", fall: fall.fall, name: "rc-1-mit-erlaubt", laufzeit, gesperrt: r.gesperrt, grund: r.grund }, r.gesperrt === true);
}

// eingabe-gleich: the shell does not change the arguments of an allowed call.
{
  const { modul } = anlegen("eingabe-gleich", erlaubt);
  const vorher = JSON.stringify(fall.ereignis);
  const ereignis = JSON.parse(vorher);
  const r = await rufe(modul, ereignis, fall.cwd);
  const gleich = JSON.stringify(ereignis) === vorher;
  melde({ art: "zusatz", fall: fall.fall, name: "eingabe-gleich", laufzeit, gesperrt: r.gesperrt, gleich }, r.gesperrt === false && gleich);
}

console.log(JSON.stringify({ art: "ende", fall: fall.fall, laufzeit, rot }));
process.exit(rot === 0 ? 0 : 1);
