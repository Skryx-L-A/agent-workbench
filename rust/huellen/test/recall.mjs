// recall.mjs: runs the cases of the recall shells (contract rust/spec/brain-hooks, section 4.7) against the real shells. POSIX only; a
// JavaScript runtime of the build (Node, or Bun for pi) runs it, never the product.
//   node recall.mjs <pi|opencode> <shell wb-recall.js> <scratch folder>
// For every probe the driver lays out <scratch>/<probe>/usr/lib/werkbank/brain/<harness>/wb-recall.js (a copy of the shell) and a stand-in
// of such-mcp at <scratch>/<probe>/usr/lib/werkbank/such-mcp: a shell script that stores its arguments, its stdin and its pid, prints the
// answer of the probe (and a line on stderr) and ends with its exit code, or hangs, or crashes, or is missing. The driver calls the shell
// the way the harness does: pi through the handler of before_agent_start, opencode through chat.message and then
// experimental.chat.system.transform of the same session. It catches what the shell writes to stderr.
// Every probe checks the rules of the contract: the shell never throws, never blocks (pi: only undefined or a message with display false;
// opencode: no hook on tool calls, parts unchanged, the system prompt only gains the context), takes a context only from a valid answer,
// writes exactly one line `wb-recall: <code>` on an error and none on success, and never writes the prompt to stderr.
// One JSON line per probe on stdout, then {"art":"ende",...}. Exit 0 only if every probe holds, 1 otherwise, 64 on a wrong call.
import { chmodSync, copyFileSync, existsSync, mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { pathToFileURL } from "node:url";

const [harness, huelle, kratz] = process.argv.slice(2);
if ((harness !== "pi" && harness !== "opencode") || !huelle || !kratz) {
  console.error("recall.mjs <pi|opencode> <shell wb-recall.js> <scratch folder>");
  process.exit(64);
}
const laufzeit = process.versions.bun ? `bun ${process.versions.bun}` : `node ${process.versions.node}`;
const sh = (s) => "'" + String(s).replace(/'/g, "'\\''") + "'";
const PROMPT = "Wie richte ich den Proxy ein? GEHEIMWORT-Q7";
const KONTEXT = "- Proxy: Der Proxy steht in der Datei der Firma.\n- Netz: Nur Loopback im Einschluss.";
const ANTWORT = JSON.stringify({ kontext: KONTEXT }) + "\n";
const ARGUMENTE = "hook recall --format wb";
let nummer = 0;

// Lays out the probe folder; `such` describes the stand-in: { stdout, stderr, rc } or { haengt } or { absturz } or { fehlt } or { gross }.
function anlegen(name, such) {
  nummer += 1;
  const wurzel = join(kratz, `${String(nummer).padStart(2, "0")}-${name}`);
  const lib = join(wurzel, "usr", "lib", "werkbank");
  mkdirSync(join(lib, "brain", harness), { recursive: true });
  copyFileSync(huelle, join(lib, "brain", harness, "wb-recall.js"));
  if (!such.fehlt) {
    writeFileSync(join(lib, "antwort"), such.stdout ?? "");
    writeFileSync(join(lib, "fehlerzeile"), such.stderr ?? "");
    const zeilen = ["#!/bin/sh", `echo $$ > ${sh(join(lib, "pid"))}`, `echo "$*" > ${sh(join(lib, "argumente"))}`, `cat > ${sh(join(lib, "empfang"))}`];
    if (such.haengt) zeilen.push("exec sleep 60");
    // The crash is an end by a signal without a core dump. With SIGSEGV the kernel hands the process to a core collector where
    // core_pattern is a pipe, and with core_pipe_limit above 0 it waits for the collector, even with `ulimit -c 0` (the collector still
    // runs and logs). Under load that took longer than the deadline of the shell (2.5 s, 08.12.2026). SIGKILL never dumps a core, and
    // the shell files every end by a signal alike (`fehler.signal`, brain.huelle_rc). alt: "kill -SEGV $$".
    else if (such.absturz) zeilen.push("kill -KILL $$");
    else if (such.gross) zeilen.push(`head -c ${Number(such.gross)} /dev/zero | tr '\\000' a`, "exit 0");
    else zeilen.push(`cat ${sh(join(lib, "antwort"))}`, `cat ${sh(join(lib, "fehlerzeile"))} >&2`, `exit ${Number(such.rc ?? 0)}`);
    writeFileSync(join(lib, "such-mcp"), zeilen.join("\n") + "\n");
    chmodSync(join(lib, "such-mcp"), 0o755);
  }
  return { lib, modul: join(lib, "brain", harness, "wb-recall.js") };
}

// Catches stderr of this process while `f` runs.
async function mitFehlerzeilen(f) {
  const echt = process.stderr.write;
  let text = "";
  process.stderr.write = function (s, ...rest) {
    text += String(s);
    const cb = rest.find((r) => typeof r === "function");
    if (cb) cb();
    return true;
  };
  try {
    const r = await f();
    return { r, stderr: text };
  } finally {
    process.stderr.write = echt;
  }
}

// Calls the shell the way its harness does. Returns { kontext, wurf, verstoss } where verstoss lists breaks of the rules.
async function rufe(modul, prompt, opt = {}) {
  const m = await import(pathToFileURL(modul).href + `?n=${nummer}`);
  const verstoss = [];
  if (harness === "pi") {
    const handler = {};
    let andere = 0;
    m.default({ on: (n, f) => { if (n === "before_agent_start") handler[n] = f; else andere += 1; } });
    if (andere) verstoss.push(`weitere Handler: ${andere}`);
    if (typeof handler.before_agent_start !== "function") return { kontext: null, wurf: "kein Handler before_agent_start", verstoss };
    const ereignis = { messageType: opt.art ?? "user", prompt, images: [], systemPrompt: "basis", systemPromptOptions: { sections: {} } };
    const vorher = JSON.stringify(ereignis);
    try {
      const p = handler.before_agent_start(ereignis, { cwd: "/arbeit" });
      if (opt.nachDemAufruf) opt.nachDemAufruf();
      const r = await p;
      if (JSON.stringify(ereignis) !== vorher) verstoss.push("Ereignis geaendert");
      if (r === undefined) return { kontext: null, wurf: null, verstoss };
      const namen = Object.keys(r ?? {});
      if (namen.length !== 1 || namen[0] !== "message") verstoss.push(`Rueckgabe: ${namen.join(",")}`);
      const msg = r && r.message;
      if (!msg || msg.customType !== "wb-recall" || msg.display !== false || typeof msg.content !== "string") verstoss.push("Nachricht falsch");
      return { kontext: msg ? msg.content : null, wurf: null, verstoss };
    } catch (e) {
      return { kontext: null, wurf: String(e && e.message), verstoss };
    }
  }
  const namen = Object.keys(m);
  if (namen.length !== 1 || typeof m[namen[0]] !== "function") return { kontext: null, wurf: `Exporte: ${namen.join(",")}`, verstoss };
  const hooks = await m[namen[0]]({ directory: "/arbeit", worktree: "/arbeit" });
  const erlaubt = ["chat.message", "experimental.chat.system.transform"];
  for (const k of Object.keys(hooks ?? {})) if (!erlaubt.includes(k)) verstoss.push(`Hook ${k}`);
  const teile = prompt === undefined ? [] : [{ id: "prt_1", type: "text", text: prompt }];
  const ausgabe = { message: { id: "msg_1" }, parts: teile };
  const vorher = JSON.stringify(ausgabe);
  const system = ["basis"];
  try {
    const p = hooks["chat.message"]({ sessionID: "ses_1", agent: "build", messageID: "msg_1" }, ausgabe);
    if (opt.nachDemAufruf) opt.nachDemAufruf();
    await p;
    if (JSON.stringify(ausgabe) !== vorher) verstoss.push("parts geaendert");
    await hooks["experimental.chat.system.transform"]({ sessionID: "ses_1", model: {} }, { system });
    // another session never sees this context
    const fremd = ["basis"];
    await hooks["experimental.chat.system.transform"]({ sessionID: "ses_2", model: {} }, { system: fremd });
    if (fremd.length !== 1) verstoss.push("Kontext in fremder Sitzung");
  } catch (e) {
    return { kontext: null, wurf: String(e && e.message), verstoss };
  }
  if (system[0] !== "basis" || system.length > 2) verstoss.push(`system: ${JSON.stringify(system).slice(0, 200)}`);
  return { kontext: system.length === 2 ? system[1] : null, wurf: null, verstoss };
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

const warte = (ms) => new Promise((r) => setTimeout(r, ms));
function beschaeftigt(ms) {
  const bis = performance.now() + ms;
  while (performance.now() < bis) {
    // keep the event loop busy
  }
}

let rot = 0;
// erwartet: { kontext (text or null), zeile (code or null), anfrage (true: the stand-in gets the line), hoechstens_ms }
async function probe(name, such, erwartet, opt = {}) {
  const { lib, modul } = anlegen(name, such);
  const prompt = opt.prompt === undefined && !opt.ohnePrompt ? PROMPT : opt.prompt;
  const t0 = performance.now();
  const { r, stderr } = await mitFehlerzeilen(() => rufe(modul, prompt, opt));
  const ms = Math.round(performance.now() - t0);
  let kind = "-";
  if (such.haengt) for (let i = 0; i < 20 && (kind = lebt(lib)) === "lebt"; i += 1) await warte(50);
  const fehler = [...r.verstoss];
  if (r.wurf !== null) fehler.push(`Wurf: ${r.wurf}`);
  if (r.kontext !== erwartet.kontext) fehler.push(`kontext=${JSON.stringify(r.kontext)?.slice(0, 80)}`);
  const zeilen = stderr === "" ? [] : stderr.split("\n").filter((z, i, a) => !(z === "" && i === a.length - 1));
  if (erwartet.zeile === null && zeilen.length !== 0) fehler.push(`stderr=${JSON.stringify(stderr).slice(0, 120)}`);
  if (erwartet.zeile !== null && (zeilen.length !== 1 || zeilen[0] !== `wb-recall: ${erwartet.zeile}`)) fehler.push(`stderr=${JSON.stringify(stderr).slice(0, 120)}, erwartet ${erwartet.zeile}`);
  if (stderr.includes("GEHEIMWORT") || /[^\x20-\x7e\n]/.test(stderr) || zeilen.some((z) => z.length > 200)) fehler.push("stderr traegt Freitext oder Nicht-ASCII");
  const empfang = existsSync(join(lib, "empfang")) ? readFileSync(join(lib, "empfang"), "utf8") : null;
  if (erwartet.anfrage === false && empfang !== null) fehler.push("such-mcp wurde gestartet");
  if (erwartet.anfrage === true) {
    const soll = JSON.stringify({ fassung: 1, harness, ereignis: "prompt", text: prompt }) + "\n";
    if (empfang !== soll) fehler.push(`eingabe von such-mcp weicht ab: ${JSON.stringify(empfang)?.slice(0, 120)}`);
    const arg = existsSync(join(lib, "argumente")) ? readFileSync(join(lib, "argumente"), "utf8").trim() : null;
    if (arg !== ARGUMENTE) fehler.push(`argumente=${arg}`);
  }
  if (erwartet.hoechstens_ms !== undefined && ms > erwartet.hoechstens_ms) fehler.push(`ms=${ms}`);
  if (such.haengt && kind !== "weg") fehler.push(`kind=${kind}`);
  const gut = fehler.length === 0;
  if (!gut) rot += 1;
  console.log(JSON.stringify({ art: "probe", harness, name, laufzeit, kontext: r.kontext !== null, zeile: zeilen[0] ?? null, ms, kind, fehler, gut }));
}

const ok = { rc: 0, stdout: ANTWORT };
await probe("erfolg", ok, { kontext: KONTEXT, zeile: null, anfrage: true, hoechstens_ms: 2000 });
await probe("kontext-null", { rc: 0, stdout: '{"kontext":null}\n', stderr: "such-mcp: brain.socket\n" }, { kontext: null, zeile: "brain.socket", anfrage: true });
await probe("kontext-null-still", { rc: 0, stdout: '{"kontext":null}\n' }, { kontext: null, zeile: null, anfrage: true });
await probe("kind-stderr-fremd", { rc: 0, stdout: '{"kontext":null}\n', stderr: "such-mcp: brain.socket GEHEIMWORT\n" }, { kontext: null, zeile: null, anfrage: true });
await probe("leere-antwort", { rc: 0, stdout: "" }, { kontext: null, zeile: "brain.huelle_antwort", anfrage: true });
await probe("muell", { rc: 0, stdout: "hallo welt\n" }, { kontext: null, zeile: "brain.huelle_antwort", anfrage: true });
await probe("ohne-zeilenende", { rc: 0, stdout: JSON.stringify({ kontext: KONTEXT }) }, { kontext: null, zeile: "brain.huelle_antwort", anfrage: true });
await probe("zwei-zeilen", { rc: 0, stdout: ANTWORT + ANTWORT }, { kontext: null, zeile: "brain.huelle_antwort", anfrage: true });
await probe("fremdes-feld", { rc: 0, stdout: JSON.stringify({ kontext: KONTEXT, gesperrt: 3 }) + "\n" }, { kontext: null, zeile: "brain.huelle_antwort", anfrage: true });
await probe("kontext-zahl", { rc: 0, stdout: '{"kontext":5}\n' }, { kontext: null, zeile: "brain.huelle_antwort", anfrage: true });
await probe("kontext-4001", { rc: 0, stdout: JSON.stringify({ kontext: "x".repeat(4001) }) + "\n" }, { kontext: null, zeile: "brain.huelle_antwort", anfrage: true });
await probe("kontext-4000", { rc: 0, stdout: JSON.stringify({ kontext: "ä".repeat(2000) }) + "\n" }, { kontext: "ä".repeat(2000), zeile: null, anfrage: true });
await probe("sehr-gross", { gross: 5 * 1048576 }, { kontext: null, zeile: "brain.huelle_antwort", anfrage: true, hoechstens_ms: 2700 });
await probe("rc-1-mit-kontext", { rc: 1, stdout: ANTWORT }, { kontext: null, zeile: "brain.huelle_rc", anfrage: true });
await probe("rc-64", { rc: 64, stdout: "", stderr: "such-mcp: brain.aufruf\n" }, { kontext: null, zeile: "brain.huelle_rc", anfrage: true });
await probe("absturz", { absturz: true }, { kontext: null, zeile: "brain.huelle_rc", anfrage: true });
await probe("haengt", { haengt: true }, { kontext: null, zeile: "brain.huelle_frist", anfrage: true, hoechstens_ms: 2900 });
await probe("fehlt", { fehlt: true }, { kontext: null, zeile: "brain.huelle_start", anfrage: false, hoechstens_ms: 2000 });
await probe("eingabe-zu-gross", ok, { kontext: null, zeile: "brain.huelle_gross", anfrage: false }, { prompt: "a".repeat(1048576) });
await probe("leerer-prompt", ok, { kontext: null, zeile: null, anfrage: false }, { prompt: " \n\t " });
await probe("schleife-blockiert", ok, { kontext: null, zeile: "brain.huelle_frist", anfrage: true }, { nachDemAufruf: () => beschaeftigt(2700) });
if (harness === "pi") {
  await probe("lauf-ohne-prompt", ok, { kontext: null, zeile: null, anfrage: false }, { art: "custom", ohnePrompt: true });
} else {
  await probe("ohne-textteil", ok, { kontext: null, zeile: null, anfrage: false }, { ohnePrompt: true });
}

console.log(JSON.stringify({ art: "ende", harness, laufzeit, rot }));
process.exit(rot === 0 ? 0 : 1);
