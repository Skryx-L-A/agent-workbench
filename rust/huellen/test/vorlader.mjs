// vorlader.mjs: the preloader of the shell of pi (contract rust/spec/start/marke-kanal.md, sections 3 and 5). POSIX only; Node runs it,
// never the product.
//   node vorlader.mjs <wb-gate-vorlader.cjs>
// Every probe is a process of its own, because the fetch function of the preloader stays for the life of a process. The probes of
// Windows tell the preloader that the platform is win32 and put a stand-in in the place of bun:ffi, which plays an anonymous pipe:
// the pieces in order, then the error; it notes every call. The probes linux read a real pipe at descriptor 3. One JSON line per probe
// on stdout, then {"art":"ende",...}. Exit 0 only if every probe holds, 1 otherwise, 64 on a wrong call.
import { spawnSync } from "node:child_process";
import Module, { createRequire } from "node:module";
import { fileURLToPath } from "node:url";

const WERT = "0123456789abcdef0123456789abcdef";
const VARIABLEN = ["WB_GATE_KANAL", "WB_GATE_MARKE", "NODE_OPTIONS"];
const [vorlader, kind] = process.argv.slice(2);
if (!vorlader) {
  console.error("Aufruf: vorlader.mjs <wb-gate-vorlader.cjs>");
  process.exit(64);
}

// ---- the process of one probe ----
if (kind) {
  const p = JSON.parse(kind);
  const rufe = [];
  if (p.windows) {
    Object.defineProperty(process, "platform", { value: "win32", configurable: true });
    const stuecke = [...p.stuecke];
    const k = {
      ReadFile(griff, puffer, laenge, gelesen, ueberlappt) {
        rufe.push(`ReadFile(${griff},${laenge},${ueberlappt})`);
        if (stuecke.length === 0) return 0;
        const b = Buffer.from(stuecke.shift(), "latin1");
        const jetzt = b.subarray(0, laenge);
        if (jetzt.length < b.length) stuecke.unshift(b.toString("latin1", jetzt.length));
        puffer.set(jetzt);
        gelesen[0] = jetzt.length;
        return 1;
      },
      CloseHandle(griff) {
        rufe.push(`CloseHandle(${griff})`);
        return p.schliessen;
      },
      GetLastError() {
        rufe.push("GetLastError()");
        return p.fehler;
      },
    };
    const laden = Module._load;
    Module._load = function (name, ...rest) {
      if (name !== "bun:ffi") return laden.call(this, name, ...rest);
      if (!p.ffi) throw new Error("no bun:ffi");
      return {
        dlopen(bibliothek, namen) {
          if (bibliothek !== "kernel32.dll") throw new Error("another library");
          return { symbols: Object.fromEntries(Object.keys(namen).map((n) => [n, k[n]])) };
        },
      };
    };
  }
  createRequire(import.meta.url)(vorlader);
  const holen = globalThis[Symbol.for("wb.gate.marke")];
  const werte = [holen(), holen()];
  console.log(JSON.stringify({ werte, rufe, rest: VARIABLEN.filter((v) => v in process.env) }));
  process.exit(0);
}

// ---- the probes ----
const basis = { windows: true, kanal: "96", stuecke: [WERT], fehler: 109, schliessen: 1, ffi: true, wert: null };
const lies = (n) => `ReadFile(96,${n},null)`;
const ENDE = ["GetLastError()", "CloseHandle(96)"];
const proben = [
  { name: "ein-stueck", wert: WERT, rufe: [lies(33), lies(1), ...ENDE] },
  { name: "zwei-stuecke", stuecke: [WERT.slice(0, 20), WERT.slice(20)], wert: WERT, rufe: [lies(33), lies(13), lies(1), ...ENDE] },
  { name: "einzeln", stuecke: [...WERT], wert: WERT, rufe: [...Array.from({ length: 33 }, (_, i) => lies(33 - i)), ...ENDE] },
  { name: "zu-kurz", stuecke: [WERT.slice(1)], rufe: [lies(33), lies(2), ...ENDE] },
  // 33 bytes are read, no more, and the channel closes
  { name: "zu-lang", stuecke: [WERT + "00"], rufe: [lies(33), "CloseHandle(96)"] },
  { name: "gross", stuecke: [WERT.toUpperCase()], rufe: [lies(33), lies(1), ...ENDE] },
  { name: "leer", stuecke: [], rufe: [lies(33), ...ENDE] },
  // a full value and then another error than the end of the file (ERROR_INVALID_HANDLE): no value
  { name: "anderer-fehler", fehler: 6, rufe: [lies(33), lies(1), ...ENDE] },
  { name: "null-bytes", stuecke: [WERT, ""], rufe: [lies(33), lies(1), "CloseHandle(96)"] },
  { name: "schliessen-scheitert", schliessen: 0, rufe: [lies(33), lies(1), ...ENDE] },
  { name: "ohne-ffi", ffi: false, rufe: [] },
  { name: "ohne-kanal", kanal: null, rufe: [] },
  ...["", "0", "8 ", "08", "-8", "97", "0x60", "1000000000", "8\n"].map((kanal, i) => ({ name: `form-${i + 1}`, kanal, rufe: [] })),
  { name: "linux", windows: false, kanal: "3", wert: WERT, rufe: [] },
  { name: "linux-kurz", windows: false, kanal: "3", stuecke: [WERT.slice(1)], rufe: [] },
];

const laufzeit = `node ${process.versions.node}`;
let rot = 0;
for (const eigen of proben) {
  const p = { ...basis, ...eigen };
  const env = { ...process.env, WB_GATE_MARKE: WERT };
  delete env.NODE_OPTIONS;
  if (p.kanal !== null) env.WB_GATE_KANAL = p.kanal;
  // descriptor 3 is a real pipe that holds the bytes and whose write end closes
  const befehl = p.windows
    ? [process.execPath, [fileURLToPath(import.meta.url), vorlader, JSON.stringify(p)]]
    : ["/bin/sh", ["-c", 'printf %s "$1" | "$2" "$3" "$4" "$5" 3<&0 </dev/null', "sh", p.stuecke.join(""), process.execPath,
        fileURLToPath(import.meta.url), vorlader, JSON.stringify(p)]];
  const r = spawnSync(befehl[0], befehl[1], { env, encoding: "utf8", timeout: 30000 });
  const soll = JSON.stringify({ werte: [p.wert, null], rufe: p.rufe, rest: [] });
  const gut = r.status === 0 && r.stdout === soll + "\n";
  if (!gut) rot += 1;
  console.log(JSON.stringify({ art: "probe", name: p.name, laufzeit, status: r.status, ist: r.stdout.trim(), fehler: r.stderr.slice(0, 300), gut }));
}
console.log(JSON.stringify({ art: "ende", laufzeit, rot }));
process.exit(rot === 0 ? 0 : 1);
