// wb-gate-vorlader.cjs: the preloader of the shell of pi (contract rust/spec/start/marke-kanal.md). Version 1.
// Only the pre-run of the start loads it: the profile of the enclosure sets NODE_OPTIONS=--require <this file> and
// WB_GATE_KANAL=<descriptor>, and node runs this file before the main module of pi, so before pi can start a child.
// It removes WB_GATE_KANAL, WB_GATE_MARKE and NODE_OPTIONS from process.env first; a child of pi gets none of them and
// does not load this file. With a channel of the form of a decimal descriptor it reads until end of file, at most 33
// bytes, and closes the channel in every case. Only exactly 32 lower hex characters followed by the end of file are a
// value; the start closed the write end after them, so no read blocks. The shell of the gate fetches the value once
// through Symbol.for("wb.gate.marke"); a second fetch gives null. Without a channel, with another form or after any error there is no value, and the shell writes no mark.
// The value decides only the mark of the pre-run, never a call of the gate.
"use strict";

const fs = require("node:fs");

const kanal = process.env.WB_GATE_KANAL;
delete process.env.WB_GATE_KANAL;
delete process.env.WB_GATE_MARKE;
delete process.env.NODE_OPTIONS;

let wert = null;
if (typeof kanal === "string" && /^[1-9][0-9]{0,8}$/.test(kanal)) {
  const fd = Number(kanal);
  const puffer = Buffer.alloc(33);
  let n = 0;
  try {
    while (n < 33) {
      const k = fs.readSync(fd, puffer, n, 33 - n, null);
      if (k <= 0) break;
      n += k;
    }
  } catch {
    n = -1;
  }
  try {
    fs.closeSync(fd);
  } catch {
    // closed already or never open: no value either way
  }
  const text = n === 32 ? puffer.toString("latin1", 0, 32) : "";
  if (/^[0-9a-f]{32}$/.test(text)) wert = text;
}

let abgeholt = false;
Object.defineProperty(globalThis, Symbol.for("wb.gate.marke"), {
  value: function holen() {
    if (abgeholt) return null;
    abgeholt = true;
    const w = wert;
    wert = null;
    return w;
  },
  enumerable: false,
  writable: false,
  configurable: false,
});
