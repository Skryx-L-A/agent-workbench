// wb-gate-vorlader.cjs: the preloader of the shell of pi (contract rust/spec/start/marke-kanal.md). Version 2.
// Changes: version 2 reads the channel under Windows too; version 1 was the first (Linux only).
// Linux: only the pre-run of the start loads it: the profile of the enclosure sets NODE_OPTIONS=--require <this file> and
// WB_GATE_KANAL=<descriptor>, and node runs this file before the main module of pi, so before pi can start a child.
// Windows: the start of the session loads it: the bunfig.toml of the start names it in preload, Bun runs it before cli.js of pi,
// and WB_GATE_KANAL=<value of the handle> comes from the start.
// It removes WB_GATE_KANAL, WB_GATE_MARKE and NODE_OPTIONS from process.env first; a child of pi gets none of them and
// does not load this file. With a channel of the form of a decimal descriptor it reads until end of file, at most 33
// bytes, and closes the channel in every case. Only exactly 32 lower hex characters followed by the end of file are a
// value; the start closed the write end after them, so no read blocks. The shell of the gate fetches the value once
// through Symbol.for("wb.gate.marke"); a second fetch gives null. Without a channel, with another form or after any error there is no value, and the shell writes no mark.
// Under Windows the channel is the read end of an anonymous pipe as a handle, and the calls are ReadFile and CloseHandle of
// kernel32.dll through bun:ffi. In the app container a call with a handle that is not open ends the process with 0xC0000008, which
// no catch holds (ProcessStrictHandleCheckPolicy). So there is exactly one CloseHandle, its return value counts, and nothing
// touches the handle afterwards, not even a question whether it is closed. The end of the file is ReadFile giving 0 with the error
// 109 (ERROR_BROKEN_PIPE); every other error and a read of 0 bytes is no value. The value of a handle is a multiple of 4.
// The value decides only the mark of the start, never a call of the gate.
"use strict";

const fs = require("node:fs");

const kanal = process.env.WB_GATE_KANAL;
delete process.env.WB_GATE_KANAL;
delete process.env.WB_GATE_MARKE;
delete process.env.NODE_OPTIONS;

// The bytes of the channel up to the end of the file as text, or "" for an error, more than 32 bytes, or a failed close.
function lesenWindows(griff) {
  let k;
  try {
    k = require("bun:ffi").dlopen("kernel32.dll", {
      ReadFile: { args: ["u64", "ptr", "u32", "ptr", "ptr"], returns: "i32" },
      CloseHandle: { args: ["u64"], returns: "i32" },
      GetLastError: { args: [], returns: "u32" },
    }).symbols;
  } catch {
    return "";
  }
  const puffer = Buffer.alloc(33);
  let n = 0;
  let dateiende = false;
  try {
    while (n < 33) {
      const teil = new Uint8Array(33 - n);
      const gelesen = new Uint32Array(1);
      if (k.ReadFile(griff, teil, 33 - n, gelesen, null) === 0) {
        dateiende = k.GetLastError() === 109;
        break;
      }
      if (gelesen[0] === 0) break;
      puffer.set(teil.subarray(0, gelesen[0]), n);
      n += gelesen[0];
    }
  } catch {
    dateiende = false;
  }
  let zu = false;
  try {
    zu = k.CloseHandle(griff) !== 0;
  } catch {
    // no second try: the handle may be closed already
  }
  return dateiende && zu ? puffer.toString("latin1", 0, n) : "";
}

let wert = null;
if (typeof kanal !== "string" || !/^[1-9][0-9]{0,8}$/.test(kanal)) {
  // no channel: no value
} else if (process.platform === "win32") {
  const text = Number(kanal) % 4 === 0 ? lesenWindows(BigInt(kanal)) : "";
  if (/^[0-9a-f]{32}$/.test(text)) wert = text;
} else {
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
