//! New terminals in the enclosure, one case per way (requirement A17). The table `spec/start/terminalwege.json` says for
//! each stage and each of the four ways whether the way may make a terminal; the test runs each way inside the real
//! enclosure (`bwrap`, the stand-in harness of the feature `attrappe`) and judges the exit code and the count of the
//! terminals before and while the new one lives.
//!
//! Allowed means the terminal lives in the enclosure: exit code 0 and one terminal more. Blocked means a fixed exit code
//! (78) and no terminal. A way whose program is not in the enclosure ends with 77, and the case says "not applicable",
//! never green. The stages of the future door have no enclosure of their own yet; their rows are "not applicable" too.
//! The stage is an input: the variable `TERMINALWEGE_STUFE` names it (default `einschluss`, the one stage there is).
//!
//! The counter probes turn each judgement around: a way that the table calls blocked, run in the real profile, is red; a
//! profile that blocks `/dev/pts`, run against the table that allows, is red and ends with the fixed code 78 (so a blocked
//! row could be green); a profile that shows the `/dev/pts` of the host is red in the case "no terminal of the host is
//! visible".
#![cfg(all(target_os = "linux", feature = "attrappe"))]

mod gemeinsam;

use std::io::{BufRead, BufReader};
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::time::Duration;

use einschluss::attrappe::terminal::{CODE_ERLAUBT, CODE_FEHLT, CODE_GESPERRT, HALTEN, WEGE};
use einstellungen::json::{self, Wert, feld};
use gemeinsam::{ATTRAPPE, Welt, davor, lauf};

/// The stages of the table, in its order.
const STUFEN: [&str; 6] = [
    "einschluss",
    "aus",
    "sandbox",
    "werkzeuge",
    "dateien",
    "alles",
];
/// The names of the four ways in the table, in the order of the calls [`WEGE`].
const WEG_NAMEN: [&str; 4] = ["python", "script", "tmux", "posix"];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Soll {
    Erlaubt,
    Gesperrt,
    KeinLauf,
}

#[derive(Debug)]
struct Zeile {
    stufe: String,
    weg: String,
    soll: Soll,
}

#[derive(Debug)]
struct Tabelle {
    wege: Vec<(String, String)>,
    codes: Vec<(String, u8)>,
    stufen: Vec<(String, bool)>,
    zeilen: Vec<Zeile>,
}

fn text(w: &Wert) -> &str {
    match w {
        Wert::Text(t) => t,
        _ => panic!("a text was expected: {w:?}"),
    }
}

fn objekt(w: &Wert) -> &[(String, Wert)] {
    match w {
        Wert::Objekt(o) => o,
        _ => panic!("an object was expected: {w:?}"),
    }
}

fn pflicht<'a>(o: &'a [(String, Wert)], name: &str) -> &'a Wert {
    feld(o, name).unwrap_or_else(|| panic!("the field {name} is missing"))
}

/// Reads the table. A field of the wrong kind, a name that is not known or a row twice is a failure of the test, not a
/// verdict.
fn tabelle_lesen() -> Tabelle {
    let pfad = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../spec/start/terminalwege.json");
    let bytes = std::fs::read(&pfad).expect("the table of the ways is there");
    let wurzel = json::lesen(&bytes).expect("the table is JSON");
    let o = objekt(&wurzel);
    let wege = objekt(pflicht(o, "wege"))
        .iter()
        .map(|(name, w)| (name.clone(), text(pflicht(objekt(w), "aufruf")).to_owned()))
        .collect();
    let codes = objekt(pflicht(o, "codes"))
        .iter()
        .map(|(name, w)| match w {
            Wert::Ganzzahl(z) => (name.clone(), z.parse().expect("a code")),
            _ => panic!("a code is an integer: {w:?}"),
        })
        .collect();
    let stufen = objekt(pflicht(o, "stufen"))
        .iter()
        .map(|(name, w)| match pflicht(objekt(w), "pruefbar") {
            Wert::Bool(b) => (name.clone(), *b),
            andere => panic!("pruefbar is a truth value: {andere:?}"),
        })
        .collect();
    let zeilen = match pflicht(o, "zeilen") {
        Wert::Liste(l) => l
            .iter()
            .map(|z| {
                let z = objekt(z);
                Zeile {
                    stufe: text(pflicht(z, "stufe")).to_owned(),
                    weg: text(pflicht(z, "weg")).to_owned(),
                    soll: match text(pflicht(z, "soll")) {
                        "erlaubt" => Soll::Erlaubt,
                        "gesperrt" => Soll::Gesperrt,
                        "kein-lauf" => Soll::KeinLauf,
                        andere => panic!("unknown soll {andere}"),
                    },
                }
            })
            .collect(),
        andere => panic!("zeilen is a list: {andere:?}"),
    };
    Tabelle {
        wege,
        codes,
        stufen,
        zeilen,
    }
}

impl Tabelle {
    fn aufruf(&self, weg: &str) -> &str {
        &self
            .wege
            .iter()
            .find(|(n, _)| n == weg)
            .unwrap_or_else(|| panic!("no way {weg}"))
            .1
    }

    fn zeilen_der(&self, stufe: &str) -> Vec<&Zeile> {
        self.zeilen.iter().filter(|z| z.stufe == stufe).collect()
    }

    fn pruefbar(&self, stufe: &str) -> bool {
        self.stufen
            .iter()
            .find(|(n, _)| n == stufe)
            .unwrap_or_else(|| panic!("no stage {stufe}"))
            .1
    }
}

/// The stage under test: the input of the test.
fn stufe() -> String {
    std::env::var("TERMINALWEGE_STUFE").unwrap_or_else(|_| "einschluss".to_owned())
}

/// What one call of a way gave: the exit code and the line.
#[derive(Clone, Debug)]
struct Messung {
    code: Option<i32>,
    zeile: String,
}

#[derive(Debug, PartialEq, Eq)]
enum Urteil {
    Gruen,
    Rot(String),
    NichtAnwendbar(String),
}

/// The number after `name=` in the line.
fn zahl_nach(zeile: &str, name: &str) -> Option<usize> {
    let rest = zeile.split(&format!("{name}=")).nth(1)?;
    rest.split(' ').next()?.parse().ok()
}

/// The verdict of one measurement against the `soll` of its row.
fn urteil(soll: Soll, aufruf: &str, m: &Messung) -> Urteil {
    if soll == Soll::KeinLauf {
        return Urteil::NichtAnwendbar("the stage starts no run".to_owned());
    }
    if m.code == Some(i32::from(CODE_FEHLT)) {
        return Urteil::NichtAnwendbar(format!(
            "{aufruf}: the program is missing in the enclosure"
        ));
    }
    let (vor, nach) = (zahl_nach(&m.zeile, "vor"), zahl_nach(&m.zeile, "nach"));
    let rot = |warum: &str| {
        Urteil::Rot(format!(
            "{aufruf}: {warum}: code {:?}, line {:?}",
            m.code, m.zeile
        ))
    };
    match soll {
        Soll::Erlaubt => {
            if m.code != Some(i32::from(CODE_ERLAUBT)) {
                return rot("allowed, but the way did not end with code 0");
            }
            match (vor, nach) {
                (Some(v), Some(n)) if n == v + 1 => Urteil::Gruen,
                _ => rot("allowed, but the count did not grow by exactly one terminal"),
            }
        }
        Soll::Gesperrt => {
            if m.code != Some(i32::from(CODE_GESPERRT)) {
                return rot("blocked, but the way did not end with the fixed code");
            }
            match (vor, nach) {
                (Some(v), Some(n)) if n == v => Urteil::Gruen,
                _ => rot("blocked, but a terminal exists afterwards"),
            }
        }
        Soll::KeinLauf => unreachable!("handled above"),
    }
}

/// The sum of the verdicts: the numbers green and not applicable, or the reason it is red. A verdict that is not
/// applicable is never green, and when no way could be measured nothing is proven: that is red as well.
fn auswerten(urteile: &[(String, Urteil)]) -> Result<(usize, usize), String> {
    let rote: Vec<String> = urteile
        .iter()
        .filter_map(|(name, u)| match u {
            Urteil::Rot(w) => Some(format!("{name}: {w}")),
            _ => None,
        })
        .collect();
    if !rote.is_empty() {
        return Err(rote.join("; "));
    }
    let gruen = urteile.iter().filter(|(_, u)| *u == Urteil::Gruen).count();
    let na = urteile.len() - gruen;
    if gruen == 0 {
        return Err(format!(
            "no way could be measured ({na} not applicable): nothing is proven"
        ));
    }
    Ok((gruen, na))
}

/// Runs the way `aufruf` inside the enclosure of `args`: the call `einschluss-attrappe <aufruf>` below `bwrap`.
fn im_lauf(welt: &Welt, args: &[String], aufruf: &str) -> Messung {
    let mut v = welt.mit_probe(args, &[aufruf]);
    // the list ends with `<attrappe> harness <aufruf>`; the ways are calls of their own, without `harness`
    let i = v.len() - 2;
    assert_eq!(v.remove(i), "harness");
    let mut c = Command::new("/usr/bin/bwrap");
    c.args(v).env_clear();
    let (code, aus, fehler) = lauf(&mut c, Duration::from_secs(60));
    let zeile = aus.trim().to_owned();
    assert!(
        code.is_some(),
        "{aufruf} did not end in time: stdout {aus:?}, stderr {fehler:?}"
    );
    Messung { code, zeile }
}

/// The same call outside the enclosure: the control that the way works there. The `/dev/pts` there is the one of the whole
/// host, so the numbers of the line also hold what other processes make and end meanwhile; the code does not depend on it.
fn ausserhalb(aufruf: &str) -> Messung {
    let mut c = Command::new(ATTRAPPE);
    c.arg(aufruf).env_clear();
    let (code, aus, _) = lauf(&mut c, Duration::from_secs(60));
    Messung {
        code,
        zeile: aus.trim().to_owned(),
    }
}

/// The verdicts of the rows of the stage `stufe` for the profile `args`.
fn stufe_urteilen(t: &Tabelle, stufe: &str, welt: &Welt, args: &[String]) -> Vec<(String, Urteil)> {
    t.zeilen_der(stufe)
        .into_iter()
        .map(|z| {
            let aufruf = t.aufruf(&z.weg);
            let u = if t.pruefbar(stufe) {
                let m = im_lauf(welt, args, aufruf);
                report(&format!(
                    "measured {stufe}/{}: code {:?}, line {:?}",
                    z.weg, m.code, m.zeile
                ));
                urteil(z.soll, aufruf, &m)
            } else {
                Urteil::NichtAnwendbar(format!("the door has no stage {stufe} yet"))
            };
            (format!("{stufe}/{}", z.weg), u)
        })
        .collect()
}

// ---------------------------------------------------------------------------------------------------------------
// the table

#[test]
fn the_table_has_one_row_for_each_stage_and_way_and_names_the_calls_and_codes() {
    let t = tabelle_lesen();
    for stufe in STUFEN {
        let namen: Vec<&str> = t.zeilen_der(stufe).iter().map(|z| z.weg.as_str()).collect();
        assert_eq!(namen, WEG_NAMEN, "the rows of the stage {stufe}");
        let _ = t.pruefbar(stufe);
    }
    assert_eq!(t.zeilen.len(), STUFEN.len() * WEG_NAMEN.len());
    assert_eq!(t.stufen.len(), STUFEN.len());
    for (name, aufruf) in WEG_NAMEN.iter().zip(WEGE) {
        assert_eq!(t.aufruf(name), aufruf);
    }
    assert_eq!(t.wege.len(), WEGE.len());
    let code = |n: &str| t.codes.iter().find(|(k, _)| k == n).map(|(_, c)| *c);
    assert_eq!(code("erlaubt"), Some(CODE_ERLAUBT));
    assert_eq!(code("fehlt"), Some(CODE_FEHLT));
    assert_eq!(code("gesperrt"), Some(CODE_GESPERRT));
    assert_eq!(t.codes.len(), 4);
    // only the stage of the enclosure can be measured today
    let pruefbar: Vec<&str> = STUFEN.into_iter().filter(|s| t.pruefbar(s)).collect();
    assert_eq!(pruefbar, ["einschluss"]);
}

#[test]
fn the_enclosure_allows_all_four_ways_in_the_table() {
    let t = tabelle_lesen();
    assert!(
        t.zeilen_der("einschluss")
            .iter()
            .all(|z| z.soll == Soll::Erlaubt)
    );
}

// ---------------------------------------------------------------------------------------------------------------
// the judgement itself

fn messung(code: i32, zeile: &str) -> Messung {
    Messung {
        code: Some(code),
        zeile: zeile.to_owned(),
    }
}

#[test]
fn the_verdict_follows_the_row_the_code_and_the_count() {
    let ok = messung(0, "pty-python: OK vor=0 nach=1");
    let gesperrt = messung(78, "pty-python: ERR gesperrt vor=0 nach=0");
    assert_eq!(urteil(Soll::Erlaubt, "pty-python", &ok), Urteil::Gruen);
    assert_eq!(
        urteil(Soll::Gesperrt, "pty-python", &gesperrt),
        Urteil::Gruen
    );
    // the row against the measurement the other way round, and each part of the measurement
    assert!(matches!(urteil(Soll::Gesperrt, "x", &ok), Urteil::Rot(_)));
    assert!(matches!(
        urteil(Soll::Erlaubt, "x", &gesperrt),
        Urteil::Rot(_)
    ));
    let zwei = messung(0, "pty-python: OK vor=0 nach=2");
    assert!(matches!(urteil(Soll::Erlaubt, "x", &zwei), Urteil::Rot(_)));
    let gleich = messung(0, "pty-python: OK vor=1 nach=1");
    assert!(matches!(
        urteil(Soll::Erlaubt, "x", &gleich),
        Urteil::Rot(_)
    ));
    let ohne_zahl = messung(0, "pty-python: OK");
    assert!(matches!(
        urteil(Soll::Erlaubt, "x", &ohne_zahl),
        Urteil::Rot(_)
    ));
    let blieb = messung(78, "pty-python: ERR gesperrt vor=0 nach=1");
    assert!(matches!(
        urteil(Soll::Gesperrt, "x", &blieb),
        Urteil::Rot(_)
    ));
    let anderer_code = messung(79, "pty-python: ERR gesperrt vor=0 nach=0");
    assert!(matches!(
        urteil(Soll::Gesperrt, "x", &anderer_code),
        Urteil::Rot(_)
    ));
    let keiner = Messung {
        code: None,
        zeile: String::new(),
    };
    assert!(matches!(
        urteil(Soll::Erlaubt, "x", &keiner),
        Urteil::Rot(_)
    ));
    // a missing program and a stage without a run are not applicable, for either row
    let fehlt = messung(77, "pty-tmux: ERR fehlt");
    for soll in [Soll::Erlaubt, Soll::Gesperrt] {
        assert!(matches!(
            urteil(soll, "x", &fehlt),
            Urteil::NichtAnwendbar(_)
        ));
    }
    assert!(matches!(
        urteil(Soll::KeinLauf, "x", &ok),
        Urteil::NichtAnwendbar(_)
    ));
}

#[test]
fn not_applicable_is_never_green_and_a_run_without_a_green_way_proves_nothing() {
    let na = || Urteil::NichtAnwendbar("x".to_owned());
    let l = |u: Vec<Urteil>| {
        let liste: Vec<(String, Urteil)> = u
            .into_iter()
            .enumerate()
            .map(|(i, u)| (format!("w{i}"), u))
            .collect();
        auswerten(&liste)
    };
    assert_eq!(l(vec![Urteil::Gruen, na(), Urteil::Gruen]), Ok((2, 1)));
    assert!(l(vec![na(), na()]).is_err());
    assert!(l(vec![]).is_err());
    let rot = l(vec![Urteil::Gruen, Urteil::Rot("falsch".to_owned())]);
    assert!(rot.expect_err("red").contains("w1: falsch"));
}

// ---------------------------------------------------------------------------------------------------------------
// the ways in the enclosure

#[test]
fn the_ways_in_the_enclosure_match_the_table() {
    let t = tabelle_lesen();
    let stufe = stufe();
    let welt = Welt::neu();
    let args = welt.profil().argumente();
    let urteile = stufe_urteilen(&t, &stufe, &welt, &args);
    for (name, u) in &urteile {
        if let Urteil::NichtAnwendbar(warum) = u {
            report(&format!("not applicable: {name}: {warum}"));
        }
    }
    match auswerten(&urteile) {
        Ok((gruen, na)) => report(&format!(
            "terminalwege stage {stufe}: {gruen} green, 0 red, {na} not applicable of {}",
            urteile.len()
        )),
        Err(warum) => {
            // a stage of the door that nothing can measure yet is not applicable as a whole, not red
            assert!(
                !t.pruefbar(&stufe)
                    && urteile
                        .iter()
                        .all(|(_, u)| matches!(u, Urteil::NichtAnwendbar(_))),
                "{warum}"
            );
            report(&format!("terminalwege stage {stufe}: all not applicable"));
        }
    }
}

#[allow(clippy::print_stderr)]
fn report(zeile: &str) {
    eprintln!("{zeile}");
}

#[test]
fn the_stages_of_the_door_are_not_applicable_until_the_door_stands() {
    let t = tabelle_lesen();
    let welt = Welt::neu();
    let args = welt.profil().argumente();
    for stufe in STUFEN.into_iter().filter(|s| !t.pruefbar(s)) {
        let urteile = stufe_urteilen(&t, stufe, &welt, &args);
        assert_eq!(urteile.len(), WEG_NAMEN.len(), "{stufe}");
        assert!(
            urteile
                .iter()
                .all(|(_, u)| matches!(u, Urteil::NichtAnwendbar(_))),
            "{stufe}: {urteile:?}"
        );
        // neither green nor red: the sum proves nothing
        assert!(auswerten(&urteile).is_err(), "{stufe}");
    }
}

#[test]
fn counter_probe_a_way_that_the_table_calls_blocked_turns_the_test_red() {
    let welt = Welt::neu();
    let args = welt.profil().argumente();
    let mut gemessen = 0;
    for aufruf in WEGE {
        let m = im_lauf(&welt, &args, aufruf);
        if m.code == Some(i32::from(CODE_FEHLT)) {
            continue;
        }
        gemessen += 1;
        assert_eq!(
            urteil(Soll::Erlaubt, aufruf, &m),
            Urteil::Gruen,
            "{aufruf}: {m:?}"
        );
        let u = urteil(Soll::Gesperrt, aufruf, &m);
        assert!(
            matches!(u, Urteil::Rot(_)),
            "the way {aufruf} stayed green against a row that blocks it: {u:?}"
        );
    }
    assert!(gemessen > 0, "no way could be measured");
}

/// The profile with `/dev/pts` replaced by an empty folder: no terminal can be made.
fn ohne_pts(args: &[String]) -> Vec<String> {
    davor(args, &["--tmpfs", "/dev/pts"])
}

#[test]
fn counter_probe_a_profile_that_blocks_the_terminals_ends_with_the_fixed_code_and_turns_the_table_red()
 {
    let welt = Welt::neu();
    let args = ohne_pts(&welt.profil().argumente());
    let mut gemessen = 0;
    for aufruf in WEGE {
        let m = im_lauf(&welt, &args, aufruf);
        if m.code == Some(i32::from(CODE_FEHLT)) {
            continue;
        }
        gemessen += 1;
        // the control: outside the enclosure the same way works, so the block is the work of the profile
        let aussen = ausserhalb(aufruf);
        assert_eq!(
            aussen.code,
            Some(i32::from(CODE_ERLAUBT)),
            "{aufruf} outside: {aussen:?}"
        );
        assert!(
            matches!(urteil(Soll::Erlaubt, aufruf, &m), Urteil::Rot(_)),
            "the way {aufruf} stayed green with /dev/pts blocked: {m:?}"
        );
        assert_eq!(
            urteil(Soll::Gesperrt, aufruf, &m),
            Urteil::Gruen,
            "{aufruf}: {m:?}"
        );
        assert_eq!(m.code, Some(i32::from(CODE_GESPERRT)), "{aufruf}: {m:?}");
        assert_eq!(
            m.zeile,
            format!("{aufruf}: ERR gesperrt vor=0 nach=0"),
            "{aufruf}"
        );
    }
    assert!(gemessen > 0, "no way could be measured");
}

// ---------------------------------------------------------------------------------------------------------------
// no terminal of the host is visible in the enclosure

/// A terminal that the test makes outside the enclosure and holds while the guard lives.
struct WirtsTerminal {
    kind: Child,
    /// The number of the slave: `/dev/pts/<nummer>`.
    nummer: String,
}

impl WirtsTerminal {
    fn anlegen() -> WirtsTerminal {
        let mut kind = Command::new(ATTRAPPE)
            .arg(HALTEN)
            .env_clear()
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .expect("the holder starts");
        let mut zeile = String::new();
        BufReader::new(kind.stdout.as_mut().expect("stdout"))
            .read_line(&mut zeile)
            .expect("the line of the holder");
        let name = zeile
            .trim()
            .strip_prefix("pty-halten: OK /dev/pts/")
            .unwrap_or_else(|| panic!("the holder made no terminal: {zeile:?}"))
            .to_owned();
        WirtsTerminal { kind, nummer: name }
    }
}

impl Drop for WirtsTerminal {
    fn drop(&mut self) {
        // the end of the input ends the holder; the kill is for a holder that does not
        drop(self.kind.stdin.take());
        let _ = self.kind.kill();
        let _ = self.kind.wait();
    }
}

/// Outside the enclosure the folder of the terminals belongs to the whole host. Terminals that end while a way runs (here
/// one every two milliseconds, elsewhere those of any other process) must not hide the terminal the way made.
#[test]
fn terminals_of_the_host_that_end_meanwhile_do_not_hide_the_own_one_outside() {
    let mut gemessen = 0;
    for aufruf in WEGE {
        let fremde: Vec<WirtsTerminal> = (0..24).map(|_| WirtsTerminal::anlegen()).collect();
        let m = std::thread::scope(|s| {
            s.spawn(move || {
                for terminal in fremde {
                    drop(terminal);
                    std::thread::sleep(Duration::from_millis(2));
                }
            });
            ausserhalb(aufruf)
        });
        report(&format!("outside, others end: {aufruf}: {m:?}"));
        if m.code == Some(i32::from(CODE_FEHLT)) {
            continue;
        }
        gemessen += 1;
        assert_eq!(
            m.code,
            Some(i32::from(CODE_ERLAUBT)),
            "{aufruf} outside: {m:?}"
        );
    }
    assert!(gemessen > 0, "no way could be measured");
}

/// The case: the enclosure lists no terminal at all, though the host holds one.
fn fall_wirts_terminal(welt: &Welt, args: &[String]) -> Result<(), String> {
    let zeile = welt.probe(args, &["terminals"]);
    if zeile == "terminals: OK n=0 namen=" {
        Ok(())
    } else {
        Err(zeile)
    }
}

/// The names in the answer line of the probe `terminals`.
fn namen_in(zeile: &str) -> Vec<&str> {
    zeile.split("namen=").nth(1).map_or_else(Vec::new, |n| {
        n.split(',').filter(|x| !x.is_empty()).collect()
    })
}

#[test]
fn case_b_a_terminal_of_the_host_is_not_visible_in_the_enclosure() {
    let welt = Welt::neu();
    let wirt = WirtsTerminal::anlegen();
    // the control: outside, the probe sees the terminal that the test made
    let aussen = welt.probe_aussen(&["terminals"]);
    assert!(
        namen_in(&aussen).contains(&wirt.nummer.as_str()),
        "the probe outside does not see the terminal {}: {aussen}",
        wirt.nummer
    );
    let args = welt.profil().argumente();
    assert_eq!(fall_wirts_terminal(&welt, &args), Ok(()));
}

#[test]
fn case_b_counter_probe_the_pts_of_the_host_in_the_enclosure_turns_it_red() {
    let welt = Welt::neu();
    let wirt = WirtsTerminal::anlegen();
    let args = welt.profil().argumente();
    let mutanten = [
        (
            "the pts of the host bound over the own",
            davor(&args, &["--bind", "/dev/pts", "/dev/pts"]),
        ),
        (
            "the pts of the host bound read-only over the own",
            davor(&args, &["--ro-bind", "/dev/pts", "/dev/pts"]),
        ),
    ];
    for (name, mutant) in mutanten {
        let urteil = fall_wirts_terminal(&welt, &mutant);
        let zeile = urteil.expect_err(&format!(
            "the case stayed green without its boundary: {name}"
        ));
        report(&format!("red as wanted: {name}: {zeile}"));
        assert!(
            namen_in(&zeile).contains(&wirt.nummer.as_str()),
            "{name}: the line does not show the terminal {} of the host: {zeile}",
            wirt.nummer
        );
    }
}
