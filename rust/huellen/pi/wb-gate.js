// wb-gate.js: the shell of pi around the hook program wb-gate (contract rust/spec/gate, section 9). Version 2.
// Changes: version 2 writes the line wb-gate: geladen on stderr once when pi lists its models (pre-run of the start); version 1 was the first.
// Transport only: the shell builds the line of the format wb (section 3.2), starts wb-gate without a shell and writes the line to its
// stdin. It allows a call only on exit code 0 with stdout exactly {"entscheidung":"erlaubt"} and a line feed. Everything else blocks:
// another exit code, another output, a start error, a hang and any error of the shell itself. The deadline of 3000 ms runs from the
// start of wb-gate on: start, writing stdin, waiting and reading together. After it the shell blocks and ends the child.
// It reads no file, no environment for the decision and no network, and it never changes the arguments of the call.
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

// Proof of loading for the pre-run of the start (contract rust/spec/start): pi --list-models loads this file, and the start goes
// on only with exactly one such line on stderr. The argument list decides only this line, never a call.
if (process.argv.includes("--list-models")) process.stderr.write("wb-gate: geladen\n");

export default function (pi) {
  pi.on("tool_call", async (event, ctx) => {
    let code;
    try {
      code = await frage(zeile("pi", event.toolName, event.input, ctx.cwd));
    } catch {
      code = "gate.huelle";
    }
    return code === null ? undefined : { block: true, reason: code };
  });
}
