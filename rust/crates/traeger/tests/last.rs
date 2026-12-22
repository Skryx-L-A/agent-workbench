//! The load cases of the carrier (contract `traeger`, section 11): T2 (10,000 keys under continuous output, none lost, in order),
//! T5 (throughput of the output into the screen) and P7 (memory of one session with 2000 lines of scrollback). The goal they stand
//! for: a terminal of 200 by 60 characters runs under continuous output without losing an input.
//!
//! The child and the measuring programs are the program `last_kind` of the crate (`src/bin/last_kind.rs`, see there). The tests wait for states, never for a time: the
//! only waits are upper bounds that end a hanging run (a stall without progress, or a wide cap), and the lower bounds of the
//! throughput are half of the median of several runs on the build machine, and a case only fails when the best of three runs is below.
#![cfg(unix)]

use std::path::PathBuf;
use std::process::Command;
use std::time::{Duration, Instant};

use traeger::{Ereignis, Kind, Start};

/// The window of the cases: 200 columns, 60 rows.
const SPALTEN: usize = 200;
const ZEILEN: usize = 60;
/// T2: the number of keys.
const TASTEN: usize = 10_000;

/// How long the end of a run may go without progress (the file of the keys grows, or the child ends) before the run counts as
/// hanging. The child needs well under a second for 10,000 keys on a free machine; 60 s is a stall, not a slow machine.
const STILLSTAND: Duration = Duration::from_secs(60);
/// The wide cap of every run against a child that writes forever and never grows the file.
const HOECHSTENS: Duration = Duration::from_secs(300);

/// The program `last_kind` of this crate (`src/bin/last_kind.rs`): cargo builds it for every call that builds this test, and names it here.
fn beispiel() -> PathBuf {
    PathBuf::from(env!("CARGO_BIN_EXE_last_kind"))
}

fn env() -> Vec<(String, String)> {
    [
        ("TERM", "xterm-256color"),
        ("LC_ALL", "C"),
        ("PATH", "/usr/bin:/bin"),
    ]
    .iter()
    .map(|(a, b)| ((*a).to_owned(), (*b).to_owned()))
    .collect()
}

fn start(argumente: &[String]) -> Start {
    let mut argv = vec![beispiel().to_string_lossy().into_owned()];
    argv.extend(argumente.iter().cloned());
    Start {
        argv,
        env: env(),
        cwd: PathBuf::from("/"),
        spalten: SPALTEN,
        zeilen: ZEILEN,
        ruecklauf: traeger::RUECKLAUF_VORGABE,
    }
}

/// A folder of the test below the temporary folder, removed at the end.
struct Ordner(PathBuf);

impl Ordner {
    fn neu(name: &str) -> Self {
        let pfad = std::env::temp_dir().join(format!("trlast-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&pfad);
        std::fs::create_dir_all(&pfad).expect("folder");
        Self(pfad)
    }
}

impl Drop for Ordner {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

// ---------------------------------------------------------------------------------------------------------------------------------
// T2: keys under continuous output
// ---------------------------------------------------------------------------------------------------------------------------------

/// The key number `i` of the known sequence: a printable ASCII character (`!` to `~`), never `0`, which is the end mark. The
/// quadratic step makes neighbours differ, so a lost, doubled or swapped key shows in the comparison.
fn taste(i: usize) -> u8 {
    b'!' + u8::try_from((i * i + 7 * i + i / 94) % 94).expect("fits")
}

fn folge(n: usize) -> Vec<u8> {
    (0..n).map(taste).collect()
}

/// What a run of T2 saw.
struct Lauf {
    /// What the child wrote to its file: every key it received.
    empfangen: Vec<u8>,
    /// How many pieces of the continuous output the carrier read while the keys went in.
    stuecke: usize,
    /// The code of the end of the child.
    code: Option<u32>,
}

/// Reads one round; true if a piece of output came. The code of `Kindende` goes to `code`.
fn runde(kind: &mut Kind, frist: Duration, code: &mut Option<u32>) -> bool {
    for e in kind.lies(frist) {
        if let Ereignis::Kindende { code: c } = e {
            *code = Some(c);
        }
    }
    kind.daten_gelesen()
}

/// Waits until the screen shows `gesucht`.
fn bis_text(kind: &mut Kind, gesucht: &str) {
    let ende = Instant::now() + HOECHSTENS;
    while !kind.raster().klartext().iter().any(|z| z.contains(gesucht)) {
        assert!(
            Instant::now() < ende,
            "{gesucht:?} did not show: {:?}",
            kind.raster().klartext()
        );
        kind.lies(Duration::from_millis(50));
    }
}

/// T2: starts the child in a window of 200 by 60, sends `TASTEN` keys one by one (the `weg`-th, 2 `weg`-th ... key is dropped by
/// the dummy when `weg` is `Some`: the counter-test), then the end mark, and gives what the child received.
///
/// The keys go while the child writes without a pause. After every hundred keys the sender reads until at least one piece of output
/// came, so keys and output really alternate, whatever the speed of the machine. No time is assumed: the keys are queued
/// (`Kind::schreibe` never waits), and the wait for the end only ends a stall of the file.
fn lauf_tasten(weg: Option<usize>) -> Lauf {
    let ordner = Ordner::neu(if weg.is_some() { "attrappe" } else { "tasten" });
    let datei = ordner.0.join("empfangen");
    let mut kind = Kind::starten(start(&[
        "tasten".to_owned(),
        datei.to_string_lossy().into_owned(),
        SPALTEN.to_string(),
    ]))
    .expect("child starts");
    bis_text(&mut kind, "BEREIT");

    let mut stuecke = 0usize;
    let mut code = None;
    for i in 0..TASTEN {
        let gesendet = weg.is_none_or(|n| (i + 1) % n != 0);
        if gesendet {
            send(&mut kind, &[taste(i)], &mut stuecke, &mut code);
        }
        if i % 100 == 99 {
            // Output and keys alternate: read until a piece of output came (the child writes without end).
            let ende = Instant::now() + HOECHSTENS;
            while !runde(&mut kind, Duration::from_millis(50), &mut code) {
                assert!(Instant::now() < ende, "no output while the keys went in");
            }
            stuecke += 1;
        }
    }
    send(&mut kind, &[0], &mut stuecke, &mut code);

    // The end of the child comes after the mark. Progress: the file grows or the child ends; a stall ends the run.
    let alle = Instant::now() + HOECHSTENS;
    let mut groesse = 0u64;
    let mut letzter = Instant::now();
    while !kind.ist_zu_ende() {
        let gelesen = runde(&mut kind, Duration::from_millis(50), &mut code);
        stuecke += usize::from(gelesen);
        let jetzt = std::fs::metadata(&datei).map_or(0, |m| m.len());
        if jetzt != groesse || gelesen {
            groesse = jetzt;
            letzter = Instant::now();
        }
        assert!(
            letzter.elapsed() < STILLSTAND && Instant::now() < alle,
            "the child did not end after the end mark ({groesse} bytes in the file, ps: {:?}, {stuecke} pieces read)",
            kind.pid().map(|p| Command::new("ps")
                .args(["-o", "stat=", "-p", &p.to_string()])
                .output()
                .map(|a| String::from_utf8_lossy(&a.stdout).trim().to_owned()))
        );
    }
    Lauf {
        empfangen: std::fs::read(&datei).unwrap_or_default(),
        stuecke,
        code,
    }
}

/// Sends the bytes; if the queue is full (the child does not read), reads output until it has room.
fn send(kind: &mut Kind, bytes: &[u8], stuecke: &mut usize, code: &mut Option<u32>) {
    let ende = Instant::now() + HOECHSTENS;
    loop {
        match kind.schreibe(bytes) {
            Ok(()) => return,
            Err(f) if f.kind() == std::io::ErrorKind::WouldBlock => {
                *stuecke += usize::from(runde(kind, Duration::from_millis(20), code));
                assert!(Instant::now() < ende, "the queue stayed full");
            }
            Err(f) => panic!("the keys could not be written: {f}"),
        }
    }
}

/// Compares what the child received with the sequence sent; `Err` names the first difference.
fn pruefe(erwartet: &[u8], ist: &[u8]) -> Result<(), String> {
    if let Some(i) = erwartet.iter().zip(ist).position(|(a, b)| a != b) {
        return Err(format!(
            "key {i}: expected {:?}, the child received {:?}",
            erwartet[i] as char, ist[i] as char
        ));
    }
    if ist.len() != erwartet.len() {
        return Err(format!(
            "{} keys expected, the child received {}",
            erwartet.len(),
            ist.len()
        ));
    }
    Ok(())
}

#[test]
fn t2_zehntausend_tasten_unter_dauerausgabe_vollstaendig_und_in_reihenfolge() {
    // `TR_LAST_ATTRAPPE=<n>` runs the case with the dummy that drops every n-th key: the case must then be red (evidence of the
    // red state before the green one; the counter-test below does the same inside the test).
    let weg = std::env::var("TR_LAST_ATTRAPPE")
        .ok()
        .and_then(|t| t.parse::<usize>().ok());
    let lauf = lauf_tasten(weg);
    if let Err(grund) = pruefe(&folge(TASTEN), &lauf.empfangen) {
        panic!("keys lost or out of order under continuous output: {grund}");
    }
    // The output really ran beside the keys: at least one piece after every hundred keys.
    assert!(
        lauf.stuecke >= TASTEN / 100,
        "only {} pieces of output while {TASTEN} keys went in",
        lauf.stuecke
    );
    assert_eq!(
        lauf.code,
        Some(0),
        "the child ended with the code 0 after the end mark"
    );
}

#[test]
fn t2_gegenprobe_eine_verlorene_taste_macht_den_fall_rot() {
    // The dummy drops every 1000th key: ten keys of 10,000 are missing. The comparison must name it.
    let lauf = lauf_tasten(Some(1000));
    assert_eq!(
        lauf.empfangen.len(),
        TASTEN - TASTEN / 1000,
        "the child received the keys the dummy let through"
    );
    let fehler = pruefe(&folge(TASTEN), &lauf.empfangen);
    assert!(fehler.is_err(), "ten lost keys went unseen");
}

#[test]
fn t2_vergleich_erkennt_verlust_doppelung_vertauschung_und_rest() {
    let soll = folge(TASTEN);
    assert!(pruefe(&soll, &soll).is_ok());
    let mut verloren = soll.clone();
    verloren.remove(5000);
    assert!(pruefe(&soll, &verloren).is_err(), "a lost key");
    let mut doppelt = soll.clone();
    doppelt.insert(5000, soll[5000]);
    assert!(pruefe(&soll, &doppelt).is_err(), "a doubled key");
    let mut vertauscht = soll.clone();
    vertauscht.swap(4000, 4001);
    assert_ne!(
        soll[4000], soll[4001],
        "the sequence must tell neighbours apart"
    );
    assert!(pruefe(&soll, &vertauscht).is_err(), "two swapped keys");
    assert!(
        pruefe(&soll, &soll[..TASTEN - 1]).is_err(),
        "the last key missing"
    );
    let mut mehr = soll.clone();
    mehr.push(b'x');
    assert!(pruefe(&soll, &mehr).is_err(), "a key too many");
    assert!(pruefe(&soll, &[]).is_err(), "nothing received");
}

#[test]
fn t2_die_folge_hat_nie_die_endmarke() {
    assert!(folge(TASTEN).iter().all(|&b| (b'!'..=b'~').contains(&b)));
}

// ---------------------------------------------------------------------------------------------------------------------------------
// T5 and P7: measured by the example, in a process of its own
// ---------------------------------------------------------------------------------------------------------------------------------

/// Runs a mode of the example that prints one JSON line.
fn messe(argumente: &[&str]) -> serde_json::Value {
    let aus = Command::new(beispiel())
        .args(argumente)
        .env_clear()
        .env("PATH", "/usr/bin:/bin")
        .output()
        .expect("the example runs");
    assert!(
        aus.status.success(),
        "last_kind {argumente:?} ended with {:?}: {}",
        aus.status,
        String::from_utf8_lossy(&aus.stderr)
    );
    serde_json::from_slice(&aus.stdout).expect("one JSON line")
}

/// The lower bound of the throughput of the grid alone, in bytes per second (contract `traeger`, section 11, T5): half of the median of
/// the runs of the debug build. Linux: median 3.06 MB/s of 30 runs on the build machine under the load of other jobs (load 8 to 33,
/// 21.12.2026), so 1.53 MB/s, rounded down to 1.5 MB/s. Other systems: median 4.65 MB/s of one run of three on the Mac (21.12.2026), so
/// 2.3 MB/s.
const UNTERGRENZE_RASTER: f64 = if cfg!(target_os = "linux") {
    1_500_000.0
} else {
    2_300_000.0
};
/// The lower bound of the throughput through the PTY into the grid (a child that writes, the carrier that reads), same rule. Linux: median
/// 0.93 MB/s of 30 runs, so 0.47 MB/s, rounded down to 0.45 MB/s. Other systems: median 0.41 MB/s of one run of three on the Mac, so
/// 0.2 MB/s.
const UNTERGRENZE_KIND: f64 = if cfg!(target_os = "linux") {
    450_000.0
} else {
    200_000.0
};
/// The bytes of a run of T5: into the grid alone, and through the PTY.
const RASTER_BYTES: u32 = 16 * 1024 * 1024;
const KIND_BYTES: u32 = 8 * 1024 * 1024;
/// The runs a case may take: it fails only when none reaches the lower bound (a spike of load costs one run, not the case).
const VERSUCHE: usize = 3;

fn durchsatz_raster() -> f64 {
    let wert = messe(&[
        "durchsatz",
        &RASTER_BYTES.to_string(),
        &SPALTEN.to_string(),
        &ZEILEN.to_string(),
    ]);
    let bytes = wert["bytes"].as_f64().expect("bytes");
    let ns = wert["nanosekunden"].as_f64().expect("nanoseconds");
    assert_eq!(
        wert["ruecklauf"],
        traeger::RUECKLAUF_VORGABE,
        "the scrollback is full"
    );
    bytes / (ns / 1e9)
}

fn durchsatz_kind() -> f64 {
    let mut code = None;
    let mut kind = Kind::starten(start(&[
        "ausgabe".to_owned(),
        KIND_BYTES.to_string(),
        SPALTEN.to_string(),
    ]))
    .expect("child starts");
    // The clock starts with the first piece of output: the start of the child is not the throughput.
    let ende = Instant::now() + HOECHSTENS;
    while !runde(&mut kind, Duration::from_millis(50), &mut code) {
        assert!(Instant::now() < ende, "the child wrote nothing");
    }
    let anfang = Instant::now();
    let mut letzter = Instant::now();
    while !kind.ist_zu_ende() {
        if runde(&mut kind, Duration::from_millis(50), &mut code) {
            letzter = Instant::now();
        }
        assert!(
            letzter.elapsed() < STILLSTAND && Instant::now() < ende + HOECHSTENS,
            "the output stood still"
        );
    }
    let dauer = anfang.elapsed();
    assert_eq!(code, Some(0), "the child wrote all bytes and ended with 0");
    // The bytes of the first piece are not counted: the share is below a thousandth of the 32 MiB.
    f64::from(KIND_BYTES) / dauer.as_secs_f64()
}

/// The lower bound times the factor of `TR_LAST_FAKTOR` (default 1): with a large factor the case must be red (evidence of the red state).
fn grenze(untergrenze: f64) -> f64 {
    untergrenze
        * std::env::var("TR_LAST_FAKTOR")
            .ok()
            .and_then(|t| t.parse::<f64>().ok())
            .unwrap_or(1.0)
}

/// Runs until one run reaches `grenze`, at most `VERSUCHE` times; gives the best and all runs.
fn bestes(mut lauf: impl FnMut() -> f64, grenze: f64) -> (f64, Vec<f64>) {
    let mut alle = Vec::new();
    for _ in 0..VERSUCHE {
        alle.push(lauf());
        if alle.last().is_some_and(|&w| w >= grenze) {
            break;
        }
    }
    (alle.iter().copied().fold(0.0, f64::max), alle)
}

#[test]
#[allow(clippy::print_stderr)]
fn t5_durchsatz_in_den_bildschirmspeicher() {
    let grenze = grenze(UNTERGRENZE_RASTER);
    let (bestes, alle) = bestes(durchsatz_raster, grenze);
    eprintln!("t5: GEMESSEN raster_bytes_je_s={alle:?}");
    assert!(
        bestes >= grenze,
        "throughput of the grid {alle:?} bytes/s, lower bound {grenze}"
    );
}

#[test]
#[allow(clippy::print_stderr)]
fn t5_durchsatz_durch_die_pty_in_den_bildschirmspeicher() {
    let grenze = grenze(UNTERGRENZE_KIND);
    let (bestes, alle) = bestes(durchsatz_kind, grenze);
    eprintln!("t5: GEMESSEN kind_bytes_je_s={alle:?}");
    assert!(
        bestes >= grenze,
        "throughput through the PTY {alle:?} bytes/s, lower bound {grenze}"
    );
}

/// P7: the budget of one session, 11.4 MiB at 2000 lines of scrollback (contract `traeger`, section 10), in KiB.
///
/// Measured 21.12.2026: under Linux the grid alone takes 10.2 MiB and the session 11.5 MiB (before the limit of the output queue), under macOS
/// the grid alone 11.8 MiB (12 064 to 12 224 KiB in three runs, the session 12 672 KiB; the allocator of macOS keeps more). The budget holds as the limit under Linux; under the other
/// systems the limit is its own assumption (decision of the orchestrator, 22.12.2026): the highest measured value plus 10 %,
/// 12 672 KiB * 1.1 = 13 939 KiB. If a later run on macOS measures more, the limit is the new highest value plus 10 % (contract `traeger`,
/// Nachtrag 21.12.2026, point 3).
const SPEICHER_GRENZE_KIB: f64 = if cfg!(target_os = "linux") {
    11.4 * 1024.0
} else {
    13_939.0
};

fn speicher_zuwachs(art: &str, ruecklauf: usize) -> (f64, serde_json::Value) {
    let wert = messe(&[
        art,
        &SPALTEN.to_string(),
        &ZEILEN.to_string(),
        &ruecklauf.to_string(),
    ]);
    assert_eq!(
        wert["ruecklauf"], ruecklauf,
        "the scrollback is full: {wert}"
    );
    let vorher = wert["vorher_kib"].as_f64().expect("before");
    let nachher = wert["nachher_kib"].as_f64().expect("after");
    assert!(vorher > 0.0, "the resident memory was not measured: {wert}");
    (nachher - vorher, wert)
}

#[test]
#[allow(clippy::print_stderr)]
fn p7_speicher_je_sitzung_bei_2000_zeilen_ruecklauf() {
    for art in ["speicher", "sitzung"] {
        let (zuwachs, wert) = speicher_zuwachs(art, 2000);
        eprintln!("p7: GEMESSEN {art} zuwachs_kib={zuwachs} {wert}");
        assert!(
            zuwachs <= SPEICHER_GRENZE_KIB,
            "{art}: {zuwachs} KiB for one session at 2000 lines, budget {SPEICHER_GRENZE_KIB} KiB: {wert}"
        );
    }
}

/// What a session may bind while nobody reads its output and the child writes without end: the limit of the queue between the reading
/// thread and `lies` (256 KiB), the screen and the threads stay far below this; without a limit the memory follows the speed of the
/// child (measured 21.12.2026: hundreds of MiB in three seconds).
const RUECKSTAU_GRENZE_KIB: f64 = 16.0 * 1024.0;

#[test]
#[allow(clippy::print_stderr)]
fn t2_ein_kind_das_ohne_ende_schreibt_fuellt_bei_ungelesener_ausgabe_den_speicher_nicht() {
    let wert = messe(&["rueckstau", &SPALTEN.to_string(), &ZEILEN.to_string(), "3"]);
    let zuwachs =
        wert["nachher_kib"].as_f64().expect("after") - wert["vorher_kib"].as_f64().expect("before");
    eprintln!("t2: GEMESSEN rueckstau zuwachs_kib={zuwachs} {wert}");
    assert!(
        zuwachs <= RUECKSTAU_GRENZE_KIB,
        "{zuwachs} KiB bound by a session whose output nobody read for 3 s (limit {RUECKSTAU_GRENZE_KIB} KiB): {wert}"
    );
}

#[test]
fn p7_gegenprobe_der_zuwachs_folgt_dem_ruecklauf() {
    // The measure must answer to the size: with 3 times the scrollback it grows past the budget and past 2 times the growth of
    // 2000 lines. A measure that always gives the same number (or 0) would pass the case above and fail here.
    let (klein, _) = speicher_zuwachs("speicher", 2000);
    let (gross, wert) = speicher_zuwachs("speicher", 6000);
    assert!(
        klein > 1024.0,
        "the growth at 2000 lines is below 1 MiB: {klein} KiB"
    );
    assert!(
        gross > 2.0 * klein && gross > SPEICHER_GRENZE_KIB,
        "6000 lines gave {gross} KiB against {klein} KiB at 2000 lines: {wert}"
    );
}
