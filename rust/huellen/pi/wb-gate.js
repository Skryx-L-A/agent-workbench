// wb-gate.js: the shell of pi around the hook program wb-gate (contract rust/spec/gate, section 9). Version 6.
// Changes: version 6 takes the one-time value of the mark under Windows from the preloader too, never from the environment, and
// closes the channel there unread when the preloader did not run;
// version 5 writes the one-time value of the pre-run into its line, fetched once from the preloader
// wb-gate-vorlader.cjs (contract rust/spec/start/marke-kanal.md), and closes the channel unread when the preloader did not run;
// version 4 blocks every call of bash while the settings of pi name shellCommandPrefix or shellPath (code gate.einstellung);
// version 3 lays the mark of loading for the start under Windows once the handler hangs; version 2 writes the line
// wb-gate: geladen on stderr once when pi lists its models (pre-run of the start); version 1 was the first.
// Transport only: the shell builds the line of the format wb (section 3.2), starts wb-gate without a shell and writes the line to its
// stdin. It allows a call only on exit code 0 with stdout exactly {"entscheidung":"erlaubt"} and a line feed. Everything else blocks:
// another exit code, another output, a start error, a hang and any error of the shell itself. The deadline of 3000 ms runs from the
// start of wb-gate on: start, writing stdin, waiting and reading together. After it the shell blocks and ends the child.
// It reads no file, no environment for the decision and no network, and it never changes the arguments of the call. Before a call
// of bash it reads the settings pi holds (pi.getSettings(), the settings of the agent folder and of the working folder merged): with
// shellCommandPrefix or shellPath set, pi would run the command through a program of the settings, so the shell blocks.
// Place in the package: <lib>/gate/pi/wb-gate.js; wb-gate is <lib>/werkbank-gate (Ubuntu) or <product>/bin/wb-gate.exe (Windows).
// Start of pi: --no-extensions -e <this file>. pi blocks a call when the handler returns { block: true } or throws.

// ---- core: the same bytes in both shells (rust/huellen/pi and rust/huellen/opencode) ----
import { execFile } from "node:child_process";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const FRIST_MS = 3000;
const ERLAUBT = '{"entscheidung":"erlaubt"}\n';
const ARGUMENTE = ["pruefe", "--format", "wb", "--ereignis", "vor"];
const CODE = /^gate\.[a-z_]{1,40}$/;

function gatePfad() {
  const hier = dirname(fileURLToPath(import.meta.url));
  return process.platform === "win32"
    ? join(hier, "..", "..", "..", "bin", "wb-gate.exe")
    : join(hier, "..", "..", "werkbank-gate");
}

function zeile(harness, werkzeug, eingabe, cwd) {
  return JSON.stringify({ fassung: 1, harness, werkzeug, eingabe, cwd }) + "\n";
}

function codeAus(stdout) {
  try {
    const z = JSON.parse(String(stdout));
    if (z && typeof z.code === "string" && CODE.test(z.code)) return z.code;
  } catch {
    // no readable line: the general code below
  }
  return "gate.huelle";
}

// Resolves to null (allowed) or to the code of the block. Never rejects.
function frage(text) {
  return new Promise((fertig) => {
    const start = performance.now();
    let ende = false;
    let kind = null;
    let uhr = null;
    const beende = () => {
      try {
        if (kind) kind.kill("SIGKILL");
      } catch {
        // the child is gone already
      }
    };
    const aus = (code) => {
      if (ende) return;
      ende = true;
      if (uhr !== null) clearTimeout(uhr);
      fertig(code);
    };
    const zuSpaet = () => performance.now() - start > FRIST_MS;
    try {
      uhr = setTimeout(() => {
        beende();
        aus("gate.frist");
      }, FRIST_MS);
      kind = execFile(gatePfad(), ARGUMENTE, { encoding: "utf8", windowsHide: true, maxBuffer: 65536, shell: false }, (fehler, stdout) => {
        if (zuSpaet()) aus("gate.frist");
        else if (!fehler && stdout === ERLAUBT) aus(null);
        else aus(codeAus(stdout));
      });
      kind.on("error", () => {
        beende();
        aus("gate.huelle");
      });
      kind.stdin.on("error", () => {});
      kind.stdin.end(text);
    } catch {
      beende();
      aus("gate.huelle");
    }
  });
}
// ---- end of the core ----

import { closeSync, writeFileSync } from "node:fs";
import { createRequire } from "node:module";
import { tmpdir } from "node:os";

// Proof of loading for the pre-run of the start (contract rust/spec/start/marke-kanal.md): in the pre-run node loads the
// preloader wb-gate-vorlader.cjs before pi; it holds the one-time value of the pre-run from its channel. The shell fetches it
// once, right at loading, and writes wb-gate: geladen <value> on stderr; the start goes on only with exactly this line. Without
// a value (no preloader, no channel, a value of another form, or fetched before) there is no line, and the start ends. The
// value decides only this line, never a call. Did the preloader not run while the channel is there, the channel would stay
// open for later code and for every child: the shell closes it unread, and there is no line. Under Linux the channel is always
// descriptor 8 (MARKE_FD of the start); the shell closes only exactly 8, never another number such as its own stdout or stderr,
// and for every other value it only removes the variables. Under Windows the channel is a handle of a number the starter checked
// (open, a pipe, no standard handle): the shell closes it with exactly one CloseHandle of kernel32.dll and never touches it again,
// because in the app container a call with a closed handle ends the process. A value of another form is never closed.
const MARKE = /^[0-9a-f]{32}$/;
const KANAL_LINUX = "8";
const kanal = process.env.WB_GATE_KANAL;
const holen = globalThis[Symbol.for("wb.gate.marke")];
const marke = typeof holen === "function" ? holen() : null;
if (typeof holen !== "function" && kanal === KANAL_LINUX && process.platform === "linux") {
  try {
    closeSync(8);
  } catch {
    // nothing to close: no line either way
  }
}
if (typeof holen !== "function" && process.platform === "win32" && /^[1-9][0-9]{0,8}$/.test(kanal ?? "") && Number(kanal) % 4 === 0) {
  try {
    const { dlopen } = createRequire(import.meta.url)("bun:ffi");
    dlopen("kernel32.dll", { CloseHandle: { args: ["u64"], returns: "i32" } }).symbols.CloseHandle(BigInt(kanal));
  } catch {
    // no second try: no mark either way
  }
}
delete process.env.WB_GATE_KANAL;
delete process.env.WB_GATE_MARKE;
delete process.env.NODE_OPTIONS;
if (process.argv.includes("--list-models") && typeof marke === "string" && MARKE.test(marke)) {
  process.stderr.write(`wb-gate: geladen ${marke}\n`);
}

// Proof of loading for the start under Windows (contract rust/spec/start, there is no pre-run): the start hands a one-time value of
// 32 lower hex characters through the channel and waits for the file wb-gate-<value> with the value as its content in the temp folder
// of the process. The shell lays it only after pi took the handler, never over an entry that stands. The value decides only this
// file, never a call; without it, with another form, or under another system there is no file.
function markeLegen() {
  const wert = process.platform === "win32" ? marke : null;
  if (typeof wert !== "string" || !MARKE.test(wert)) return;
  try {
    writeFileSync(join(tmpdir(), `wb-gate-${wert}`), wert, { flag: "wx", mode: 0o600 });
  } catch {
    // no mark: the start ends after its deadline
  }
}

// True only when the settings pi holds name neither shellCommandPrefix nor shellPath. Any error, a settings value that is no object,
// and a field with any value (also an empty text) count as set: the call of bash blocks.
function einstellungGut(pi) {
  try {
    const s = pi.getSettings();
    return s !== null && typeof s === "object" && s.shellCommandPrefix === undefined && s.shellPath === undefined;
  } catch {
    return false;
  }
}

export default function (pi) {
  pi.on("tool_call", async (event, ctx) => {
    if (event.toolName === "bash" && !einstellungGut(pi)) return { block: true, reason: "gate.einstellung" };
    let code;
    try {
      code = await frage(zeile("pi", event.toolName, event.input, ctx.cwd));
    } catch {
      code = "gate.huelle";
    }
    return code === null ? undefined : { block: true, reason: code };
  });
  markeLegen();
}
