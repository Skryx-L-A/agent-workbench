//! Child program and measurement aid of the load cases T2, T5 and P7 (contract `traeger`, section 11; test `tests/last.rs`). Not part of
//! the contract's outside tests. Every mode writes its result as one JSON line to stdout, except the modes that are children of the
//! carrier (`tasten`, `ausgabe`), whose stdout is the PTY.
//!
//! - `last_kind tasten <file> <columns>`: the child of T2. Sets the terminal to raw mode (`stty raw -echo`), writes `BEREIT`, then
//!   writes endless lines of `<columns> - 1` characters on a thread of its own (the continuous output) and, on its main thread,
//!   appends every byte it reads to `<file>` until the byte `0` (the end mark; it never occurs in the keys), then ends with code 0.
//! - `last_kind ausgabe <bytes> <columns>`: the child of T5 and of the memory measurement of a session: raw mode, then numbered
//!   lines of `<columns> - 1` characters, each ended by `CR LF`, until at least `<bytes>` bytes are written; ends with code 0.
//! - `last_kind durchsatz <bytes> <columns> <rows>`: T5 without a child: feeds `<bytes>` bytes of such lines into a `Raster` in pieces of
//!   16 KiB and prints the bytes and the nanoseconds.
//! - `last_kind speicher <columns> <rows> <scrollback>`: P7 without a child: the resident memory of the process before and after a
//!   `Raster` of this size took lines until the scrollback is full and one screen more.
//! - `last_kind rueckstau <columns> <rows> <seconds>`: the memory of a session whose output nobody reads for `<seconds>` seconds, while
//!   its child writes without end.
//! - `last_kind sitzung <columns> <rows> <scrollback>`: P7 with a session: the same, with a `Kind` that runs `ausgabe` and is read to the
//!   end of the child (the screen, the reading thread, the channel and the queue of the session are all there).

use std::fs::OpenOptions;
use std::io::{Read, Write};
use std::path::PathBuf;
use std::process::{Command, ExitCode};
use std::time::{Duration, Instant};

use serde_json::json;
use traeger::{Kind, Raster, Start};

/// Characters that fill a line; with the colour changes every ten characters the cells are never default cells.
const MUSTER: &[u8] = b"abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789";

/// The line `nummer` of `breite - 1` visible characters with colour changes, ended by `CR LF`.
fn zeile(nummer: u64, breite: usize) -> Vec<u8> {
    let sichtbar = breite.saturating_sub(1).max(1);
    let mut aus = Vec::with_capacity(sichtbar * 2);
    let mut text = format!("{nummer:08} ").into_bytes();
    let mut i = 0usize;
    while text.len() < sichtbar {
        text.push(MUSTER[(i + usize::try_from(nummer % 61).unwrap_or(0)) % MUSTER.len()]);
        i += 1;
    }
    text.truncate(sichtbar);
    for (nr, stueck) in text.chunks(10).enumerate() {
        aus.extend_from_slice(
            format!(
                "\x1b[3{}m",
                (nr + usize::try_from(nummer % 7).unwrap_or(0)) % 8
            )
            .as_bytes(),
        );
        aus.extend_from_slice(stueck);
    }
    aus.extend_from_slice(b"\x1b[0m\r\n");
    aus
}

/// `stty raw -echo` on the terminal this process runs in (stdin is the PTY).
fn roh() -> bool {
    Command::new("stty")
        .args(["raw", "-echo"])
        .status()
        .is_ok_and(|s| s.success())
}

/// The resident memory of this process in KiB, and its peak where the system tells it (Linux).
fn speicher_kib() -> (u64, u64) {
    if let Ok(status) = std::fs::read_to_string("/proc/self/status") {
        let feld = |name: &str| -> u64 {
            status
                .lines()
                .find_map(|z| z.strip_prefix(name))
                .and_then(|r| r.split_whitespace().next())
                .and_then(|z| z.parse().ok())
                .unwrap_or(0)
        };
        return (feld("VmRSS:"), feld("VmHWM:"));
    }
    let rss = Command::new("ps")
        .args(["-o", "rss=", "-p", &std::process::id().to_string()])
        .output()
        .ok()
        .and_then(|a| String::from_utf8(a.stdout).ok())
        .and_then(|t| t.trim().parse().ok())
        .unwrap_or(0);
    (rss, rss)
}

fn zahl(argumente: &[String], stelle: usize) -> Option<usize> {
    argumente.get(stelle)?.parse().ok()
}

fn tasten(argumente: &[String]) -> ExitCode {
    let (Some(datei), Some(breite)) = (argumente.get(2), zahl(argumente, 3)) else {
        return ExitCode::from(2);
    };
    if !roh() {
        return ExitCode::from(3);
    }
    let mut aus = std::io::stdout();
    let _ = aus.write_all(b"BEREIT\r\n");
    let _ = aus.flush();
    std::thread::spawn(move || {
        // One block of 64 lines per write: the output never pauses.
        let mut block = Vec::new();
        for n in 0..64 {
            block.extend_from_slice(&zeile(n, breite));
        }
        let mut aus = std::io::stdout();
        loop {
            if aus.write_all(&block).is_err() || aus.flush().is_err() {
                std::process::exit(4);
            }
        }
    });
    let Ok(mut datei) = OpenOptions::new().create(true).append(true).open(datei) else {
        return ExitCode::from(5);
    };
    let mut ein = std::io::stdin().lock();
    let mut puffer = [0u8; 4096];
    loop {
        let Ok(n) = ein.read(&mut puffer) else {
            return ExitCode::from(6);
        };
        if n == 0 {
            return ExitCode::from(7);
        }
        let stueck = &puffer[..n];
        let (nutz, ende) = stueck
            .iter()
            .position(|&b| b == 0)
            .map_or((stueck, false), |p| (&stueck[..p], true));
        if datei.write_all(nutz).is_err() {
            return ExitCode::from(8);
        }
        if ende {
            return ExitCode::SUCCESS;
        }
    }
}

fn ausgabe(argumente: &[String]) -> ExitCode {
    let (Some(bytes), Some(breite)) = (zahl(argumente, 2), zahl(argumente, 3)) else {
        return ExitCode::from(2);
    };
    if !roh() {
        return ExitCode::from(3);
    }
    let mut aus = std::io::stdout();
    let mut geschrieben = 0usize;
    let mut nummer = 0u64;
    while geschrieben < bytes {
        let mut block = Vec::new();
        for _ in 0..64 {
            block.extend_from_slice(&zeile(nummer, breite));
            nummer += 1;
        }
        geschrieben += block.len();
        if aus.write_all(&block).is_err() {
            return ExitCode::from(4);
        }
    }
    let _ = aus.flush();
    ExitCode::SUCCESS
}

/// Writes the JSON line of a result.
fn melde(wert: &serde_json::Value) -> ExitCode {
    let mut aus = std::io::stdout().lock();
    if writeln!(aus, "{wert}").is_ok() {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}

fn durchsatz(argumente: &[String]) -> ExitCode {
    let (Some(bytes), Some(breite), Some(zeilen)) =
        (zahl(argumente, 2), zahl(argumente, 3), zahl(argumente, 4))
    else {
        return ExitCode::from(2);
    };
    let Ok(mut raster) = Raster::neu(breite, zeilen, traeger::RUECKLAUF_VORGABE) else {
        return ExitCode::from(2);
    };
    // The input is made before the clock starts: the measure is the grid, not the generator.
    let mut eingabe = Vec::with_capacity(bytes + 1024);
    let mut nummer = 0u64;
    while eingabe.len() < bytes {
        eingabe.extend_from_slice(&zeile(nummer, breite));
        nummer += 1;
    }
    let anfang = Instant::now();
    let mut ereignisse = 0usize;
    for stueck in eingabe.chunks(16 * 1024) {
        ereignisse += raster.bytes(stueck).len();
    }
    let dauer = anfang.elapsed();
    melde(&json!({
        "bytes": eingabe.len(),
        "nanosekunden": u64::try_from(dauer.as_nanos()).unwrap_or(u64::MAX),
        "ereignisse": ereignisse,
        "ruecklauf": raster.ruecklauf_zahl(),
    }))
}

fn speicher(argumente: &[String]) -> ExitCode {
    let (Some(breite), Some(zeilen), Some(ruecklauf)) =
        (zahl(argumente, 2), zahl(argumente, 3), zahl(argumente, 4))
    else {
        return ExitCode::from(2);
    };
    // Warm-up: the allocator, the formatting and the first pages are in before the first measure.
    drop(zeile(0, breite));
    let (vorher, _) = speicher_kib();
    let Ok(mut raster) = Raster::neu(breite, zeilen, ruecklauf) else {
        return ExitCode::from(2);
    };
    let mut nummer = 0u64;
    while raster.ruecklauf_zahl() < ruecklauf {
        raster.bytes(&zeile(nummer, breite));
        nummer += 1;
    }
    for _ in 0..zeilen {
        raster.bytes(&zeile(nummer, breite));
        nummer += 1;
    }
    let (nachher, spitze) = speicher_kib();
    melde(&json!({
        "vorher_kib": vorher,
        "nachher_kib": nachher,
        "spitze_kib": spitze,
        "ruecklauf": raster.ruecklauf_zahl(),
        "zeilen_geschrieben": nummer,
    }))
}

fn sitzung(argumente: &[String]) -> ExitCode {
    let (Some(breite), Some(zeilen), Some(ruecklauf)) =
        (zahl(argumente, 2), zahl(argumente, 3), zahl(argumente, 4))
    else {
        return ExitCode::from(2);
    };
    let Ok(exe) = std::env::current_exe() else {
        return ExitCode::from(2);
    };
    // Lines enough for a full scrollback and one screen more, plus the 64 of the last block.
    let zeilen_noetig = ruecklauf + zeilen + 64;
    let bytes = zeilen_noetig * (breite + 8 + (breite / 10 + 1) * 5 + 8);
    let (vorher, _) = speicher_kib();
    let start = Start {
        argv: vec![
            exe.to_string_lossy().into_owned(),
            "ausgabe".to_owned(),
            bytes.to_string(),
            breite.to_string(),
        ],
        env: vec![
            ("TERM".to_owned(), "xterm-256color".to_owned()),
            ("LC_ALL".to_owned(), "C".to_owned()),
            ("PATH".to_owned(), "/usr/bin:/bin".to_owned()),
        ],
        cwd: PathBuf::from("/"),
        spalten: breite,
        zeilen,
        ruecklauf,
    };
    let Ok(mut kind) = Kind::starten(start) else {
        return ExitCode::from(3);
    };
    let ende = Instant::now() + Duration::from_secs(300);
    while !kind.ist_zu_ende() && Instant::now() < ende {
        kind.lies(Duration::from_millis(100));
    }
    let (nachher, spitze) = speicher_kib();
    melde(&json!({
        "vorher_kib": vorher,
        "nachher_kib": nachher,
        "spitze_kib": spitze,
        "ruecklauf": kind.raster().ruecklauf_zahl(),
        "zu_ende": kind.ist_zu_ende(),
    }))
}

/// The memory a session binds while nobody reads its output: a child writes without end (1 GiB at most), the carrier is not read for
/// `<seconds>` seconds, then the resident memory is measured. With a reading thread that queues every piece without a limit it grows with
/// the speed of the child; with a limit it stays at the size of the limit.
fn rueckstau(argumente: &[String]) -> ExitCode {
    let (Some(breite), Some(zeilen), Some(sekunden)) =
        (zahl(argumente, 2), zahl(argumente, 3), zahl(argumente, 4))
    else {
        return ExitCode::from(2);
    };
    let Ok(exe) = std::env::current_exe() else {
        return ExitCode::from(2);
    };
    let (vorher, _) = speicher_kib();
    let start = Start {
        argv: vec![
            exe.to_string_lossy().into_owned(),
            "ausgabe".to_owned(),
            (1usize << 30).to_string(),
            breite.to_string(),
        ],
        env: vec![("PATH".to_owned(), "/usr/bin:/bin".to_owned())],
        cwd: PathBuf::from("/"),
        spalten: breite,
        zeilen,
        ruecklauf: traeger::RUECKLAUF_VORGABE,
    };
    let Ok(kind) = Kind::starten(start) else {
        return ExitCode::from(3);
    };
    std::thread::sleep(Duration::from_secs(u64::try_from(sekunden).unwrap_or(3)));
    let (nachher, spitze) = speicher_kib();
    drop(kind);
    melde(&json!({
        "vorher_kib": vorher,
        "nachher_kib": nachher,
        "spitze_kib": spitze,
    }))
}

fn main() -> ExitCode {
    let argumente: Vec<String> = std::env::args().collect();
    match argumente.get(1).map(String::as_str) {
        Some("tasten") => tasten(&argumente),
        Some("ausgabe") => ausgabe(&argumente),
        Some("durchsatz") => durchsatz(&argumente),
        Some("speicher") => speicher(&argumente),
        Some("sitzung") => sitzung(&argumente),
        Some("rueckstau") => rueckstau(&argumente),
        _ => ExitCode::from(2),
    }
}
