// wb-recall.js: the recall shell of opencode 1.19.5 (plugin API v1) around `such-mcp hook recall` (contract rust/spec/brain-hooks,
// section 4.7). Version 1.
// Changes: version 1 is the first version.
// Transport only: the shell builds the line of the format wb (section 4.2), starts such-mcp without a shell and writes the line to its
// stdin. It takes a context only on exit code 0 with stdout exactly one line {"kontext":<text or null>} and a line feed. Everything else
// ends without a context: another exit code, another output, a start error, a hang and any error of the shell itself. The deadline of
// 2500 ms runs from the start of such-mcp on. On every error the shell writes exactly one line `wb-recall: <code>` to stderr, never the
// prompt. A recall never blocks: the shell never throws, never blocks a prompt and has no hook on tool calls (the gate decides those in
// its own shell). It reads no file, no environment and no network itself.
// Place in the package: <lib>/brain/opencode/wb-recall.js; such-mcp is <lib>/such-mcp (Ubuntu) or <product>/bin/such-mcp.exe (Windows).
// opencode loads it from the key `plugin` of /etc/opencode/opencode.json next to the gate shell and calls every export as a plugin, so the
// module has exactly one export. chat.message asks such-mcp with the text parts of the prompt; experimental.chat.system.transform adds
// the context of the same session to the system prompt of each model call of that prompt. The next prompt of the session replaces it.

// ---- core: the same bytes in both shells (rust/huellen/pi and rust/huellen/opencode) ----
import { execFile } from "node:child_process";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const FRIST_MS = 2500;
const EINGABE_MAX = 1048576;
const KONTEXT_MAX = 4000;
const ARGUMENTE = ["hook", "recall", "--format", "wb"];
const KIND_CODE = /^such-mcp: (brain\.[a-z_]{1,40})\n$/;

function suchPfad() {
  const hier = dirname(fileURLToPath(import.meta.url));
  return process.platform === "win32"
    ? join(hier, "..", "..", "..", "bin", "such-mcp.exe")
    : join(hier, "..", "..", "such-mcp");
}

// One ASCII line on stderr, at most 200 bytes; never the prompt. Never throws.
function melde(code) {
  try {
    process.stderr.write(`wb-recall: ${code}\n`.slice(0, 200));
  } catch {
    // no stderr: the line falls away
  }
}

// The context of an answer: a text with at most KONTEXT_MAX bytes, or null for "no context". undefined if the answer is not valid.
function kontextAus(stdout) {
  if (typeof stdout !== "string" || !stdout.endsWith("\n") || stdout.indexOf("\n") !== stdout.length - 1) return undefined;
  let z;
  try {
    z = JSON.parse(stdout);
  } catch {
    return undefined;
  }
  if (!z || typeof z !== "object" || Array.isArray(z)) return undefined;
  const namen = Object.keys(z);
  if (namen.length !== 1 || namen[0] !== "kontext") return undefined;
  if (z.kontext === null) return null;
  if (typeof z.kontext !== "string" || Buffer.byteLength(z.kontext, "utf8") > KONTEXT_MAX) return undefined;
  return z.kontext.trim() === "" ? null : z.kontext;
}

// Resolves to the context text or to null. Never rejects and never throws.
function recall(harness, text) {
  return new Promise((fertig) => {
    let ende = false;
    let kind = null;
    let uhr = null;
    const aus = (kontext, code) => {
      if (ende) return;
      ende = true;
      if (uhr !== null) clearTimeout(uhr);
      if (code) melde(code);
      fertig(kontext);
    };
    try {
      if (typeof text !== "string") return aus(null, null);
      const zeile = JSON.stringify({ fassung: 1, harness, ereignis: "prompt", text }) + "\n";
      if (Buffer.byteLength(zeile, "utf8") > EINGABE_MAX) return aus(null, "brain.huelle_gross");
      const start = performance.now();
      const beende = () => {
        try {
          if (kind) kind.kill("SIGKILL");
        } catch {
          // the child is gone already
        }
      };
      uhr = setTimeout(() => {
        beende();
        aus(null, "brain.huelle_frist");
      }, FRIST_MS);
      kind = execFile(suchPfad(), ARGUMENTE, { encoding: "utf8", windowsHide: true, maxBuffer: 65536, shell: false }, (fehler, stdout, stderr) => {
        if (performance.now() - start > FRIST_MS) {
          beende();
          return aus(null, "brain.huelle_frist");
        }
        if (fehler) {
          beende();
          if (fehler.code === "ERR_CHILD_PROCESS_STDIO_MAXBUFFER") return aus(null, "brain.huelle_antwort");
          return aus(null, typeof fehler.code === "number" || fehler.signal ? "brain.huelle_rc" : "brain.huelle_start");
        }
        const kontext = kontextAus(stdout);
        if (kontext === undefined) return aus(null, "brain.huelle_antwort");
        const m = KIND_CODE.exec(typeof stderr === "string" ? stderr : "");
        aus(kontext, kontext === null && m ? m[1] : null);
      });
      kind.on("error", () => {
        beende();
        aus(null, "brain.huelle_start");
      });
      kind.stdin.on("error", () => {});
      kind.stdin.end(zeile);
    } catch {
      try {
        if (kind) kind.kill("SIGKILL");
      } catch {
        // nothing more to end
      }
      aus(null, "brain.huelle");
    }
  });
}
// ---- end of the core ----

const SITZUNGEN_MAX = 16;

export const WbRecall = async () => {
  const kontexte = new Map();
  return {
    "chat.message": async (input, output) => {
      try {
        const sitzung = input && input.sessionID;
        if (typeof sitzung !== "string") return;
        kontexte.delete(sitzung);
        const teile = output && Array.isArray(output.parts) ? output.parts : [];
        const text = teile
          .filter((t) => t && t.type === "text" && !t.synthetic && typeof t.text === "string")
          .map((t) => t.text)
          .join("\n");
        if (text.trim() === "") return;
        const kontext = await recall("opencode", text);
        if (kontext === null) return;
        kontexte.set(sitzung, kontext);
        while (kontexte.size > SITZUNGEN_MAX) kontexte.delete(kontexte.keys().next().value);
      } catch {
        melde("brain.huelle");
      }
    },
    "experimental.chat.system.transform": async (input, output) => {
      try {
        const kontext = input && typeof input.sessionID === "string" ? kontexte.get(input.sessionID) : undefined;
        if (typeof kontext === "string" && output && Array.isArray(output.system)) output.system.push(kontext);
      } catch {
        melde("brain.huelle");
      }
    },
  };
};
