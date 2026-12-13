// marke.mjs: the mark of loading of the shell of pi for the start under Windows (contract rust/spec/start, step 8; contract
// rust/spec/gate, section 9). POSIX only; a JavaScript runtime of the build (Node or Bun) runs it, never the product.
//   node marke.mjs <shell wb-gate.js> <scratch folder>
// For every probe the driver points the temp folder of the process (TMPDIR) at a new folder of its own, sets WB_GATE_MARKE, loads the
// shell and calls its default export with a stand-in of pi. One JSON line per probe on stdout, then {"art":"ende",...}. Exit 0 only if
// every probe holds, 1 otherwise, 64 on a wrong call.
//   gelegt               a good value: exactly the file wb-gate-<value> with the value as content, and only after pi took the handler
//   einhaengen-scheitert pi.on throws: no file
//   ohne-wert            no WB_GATE_MARKE: no file
//   form-gross, form-kurz, form-lang, form-pfad   another form of the value: no file
//   besteht              an entry of that name stands (a file and a folder): it stays as it was, and the export does not throw
import { existsSync, mkdirSync, readdirSync, readFileSync, statSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { pathToFileURL } from "node:url";

const [huelle, kratz] = process.argv.slice(2);
if (!huelle || !kratz) {
  console.error("Aufruf: marke.mjs <wb-gate.js> <Kratzordner>");
  process.exit(64);
}
const laufzeit = process.versions.bun ? `bun ${process.versions.bun}` : `node ${process.versions.node}`;
const WERT = "0123456789abcdef0123456789abcdef";
let nummer = 0;
let rot = 0;

function melde(zeile, gut) {
  if (!gut) rot += 1;
  console.log(JSON.stringify({ ...zeile, gut }));
}

// Loads a fresh copy of the shell with the given value and temp folder and calls its export. Returns what happened.
async function lade(name, wert, piOn) {
  nummer += 1;
  const ordner = join(kratz, `${String(nummer).padStart(2, "0")}-${name}`);
  mkdirSync(ordner, { recursive: true });
  process.env.TMPDIR = ordner;
  if (wert === undefined) delete process.env.WB_GATE_MARKE;
  else process.env.WB_GATE_MARKE = wert;
  return { ordner, lauf: async (vorher) => {
    if (vorher) vorher(ordner);
    const m = await import(pathToFileURL(huelle).href + `?n=${nummer}`);
    let wurf = null;
    try {
      m.default({ on: (n, f) => piOn(n, f, ordner) });
    } catch (e) {
      wurf = String(e && e.message);
    }
    return wurf;
  } };
}

// gelegt: the file stands after the export, and it did not stand when pi took the handler.
{
  let beimEinhaengen = null;
  let handler = null;
  const { ordner, lauf } = await lade("gelegt", WERT, (n, f, o) => {
    beimEinhaengen = readdirSync(o);
    if (n === "tool_call") handler = f;
  });
  const wurf = await lauf();
  const datei = join(ordner, `wb-gate-${WERT}`);
  const fehler = [];
  if (wurf !== null) fehler.push(`wurf=${wurf}`);
  if (typeof handler !== "function") fehler.push("kein Handler tool_call");
  if (JSON.stringify(beimEinhaengen) !== "[]") fehler.push(`beim Einhaengen schon da: ${JSON.stringify(beimEinhaengen)}`);
  if (JSON.stringify(readdirSync(ordner)) !== JSON.stringify([`wb-gate-${WERT}`])) fehler.push(`Ordner: ${JSON.stringify(readdirSync(ordner))}`);
  else {
    if (!statSync(datei).isFile()) fehler.push("keine Datei");
    if (readFileSync(datei, "utf8") !== WERT) fehler.push(`Inhalt: ${JSON.stringify(readFileSync(datei, "utf8"))}`);
    if ((statSync(datei).mode & 0o077) !== 0) fehler.push(`Modus: ${(statSync(datei).mode & 0o777).toString(8)}`);
  }
  melde({ art: "probe", name: "gelegt", laufzeit, fehler }, fehler.length === 0);
}

// einhaengen-scheitert: pi does not take the handler; there is no mark.
{
  const { ordner, lauf } = await lade("einhaengen-scheitert", WERT, () => {
    throw new Error("pi nimmt den Handler nicht");
  });
  const wurf = await lauf();
  const inhalt = readdirSync(ordner);
  melde({ art: "probe", name: "einhaengen-scheitert", laufzeit, wurf, inhalt }, inhalt.length === 0);
}

// ohne-wert and the other forms: no file.
for (const [name, wert] of [
  ["ohne-wert", undefined],
  ["form-gross", WERT.toUpperCase()],
  ["form-kurz", WERT.slice(1)],
  ["form-lang", WERT + "0"],
  ["form-pfad", "../" + WERT.slice(3)],
  ["form-zeile", WERT + "\n"],
]) {
  const { ordner, lauf } = await lade(name, wert, () => {});
  const wurf = await lauf();
  const inhalt = readdirSync(ordner);
  const oben = readdirSync(kratz).filter((n) => n.startsWith("wb-gate-"));
  melde({ art: "probe", name, laufzeit, wurf, inhalt, oben }, wurf === null && inhalt.length === 0 && oben.length === 0);
}

// besteht: an entry of that name stands; the shell writes nothing over it and does not throw.
for (const art of ["datei", "ordner"]) {
  const { ordner, lauf } = await lade(`besteht-${art}`, WERT, () => {});
  const datei = join(ordner, `wb-gate-${WERT}`);
  const wurf = await lauf((o) => {
    if (art === "datei") writeFileSync(join(o, `wb-gate-${WERT}`), "frueher");
    else mkdirSync(join(o, `wb-gate-${WERT}`));
  });
  const fehler = [];
  if (wurf !== null) fehler.push(`wurf=${wurf}`);
  if (art === "datei" && readFileSync(datei, "utf8") !== "frueher") fehler.push("ueberschrieben");
  if (art === "ordner" && !(existsSync(datei) && statSync(datei).isDirectory() && readdirSync(datei).length === 0)) fehler.push("Ordner veraendert");
  melde({ art: "probe", name: `besteht-${art}`, laufzeit, fehler }, fehler.length === 0);
}

console.log(JSON.stringify({ art: "ende", laufzeit, rot }));
process.exit(rot === 0 ? 0 : 1);
