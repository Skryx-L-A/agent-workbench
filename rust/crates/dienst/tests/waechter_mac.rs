//! Outside tests of the watch under macOS (contract `macos-einschluss`, "Prozessende" and the Nachtrag "Bau des Wächters", M15 and
//! M16), with the real Seatbelt. The program of a session is a test hull: it puts its helpers under `sandbox-exec` with a profile
//! that allows `file-write-data` on `kennung` of the mark of its session and denies it on `gegen` (the mark of the contract), and it
//! starts a twin without a profile. The helpers leave the group and the session of the hull in every way the contract names:
//! `setsid`, `setpgid`, a double `fork`, and one ignores SIGTERM.
//!
//! The mark folder is the one the service makes (`<socket folder>/merkmal/<sitzung>/`). Without the service having made it, the hull
//! makes it itself (so that the test is red on a service without the watch: the helpers live on), and notes that in `selbst-<sitzung>`.
//!
//! Every process a test starts writes its pid into the throw-away folder; [`KindWaechter`] ends each that still runs at the end of the
//! test (also after a failed assertion), and every test checks that none is left.

#![cfg(target_os = "macos")]

mod gemeinsam;

use std::fmt::Write as _;
use std::os::unix::fs::PermissionsExt;
use std::path::Path;
use std::time::{Duration, Instant};

use gemeinsam::{DIENST, KindWaechter, Probe, Prozess, Wegwerf, lebt, startdatei};
use serde_json::{Value, json};

/// The helpers below the profile, and the twin without it.
const MIT_MERKMAL: [&str; 4] = ["setsid", "setpgid", "doppel", "stur"];
const ZWILLING: &str = "zwilling";

/// The helper in Perl: it leaves the hull in the way `art` names, writes its pid into `<datei>` and becomes `/bin/sleep 300`.
const HELFER: &str = r#"use POSIX;
my ($art, $datei) = @ARGV;
exit 0 if fork;
if ($art eq "setpgid") { setpgid(0, 0); }
else { POSIX::setsid(); }
if ($art eq "doppel") { exit 0 if fork; }
if ($art eq "stur") { $SIG{TERM} = "IGNORE"; }
open(my $f, ">", "$datei.neu") or die;
print $f "$$\n";
close $f;
rename("$datei.neu", $datei);
exec "/bin/sleep", "300";
"#;

/// The hull: `$2` is the socket of the report in `<socket folder>/<sitzung>/`. It finds the mark folder of its session, starts the four
/// helpers under the profile and the twin without, writes its own pid, and waits until `los` exists or its parent is gone.
fn huelle(w: &Wegwerf) -> String {
    let helfer = w.0.join("helfer.pl");
    std::fs::write(&helfer, HELFER).expect("helper");
    let d = w.0.display();
    let mut s = format!(
        "#!/bin/sh\nW=\"{d}\"\ns=$(dirname \"$2\"); k=$(basename \"$s\"); m=\"$(dirname \"$s\")/merkmal/$k\"\n\
         if [ ! -d \"$m\" ]; then mkdir -p \"$m\"; : > \"$m/kennung\"; : > \"$m/gegen\"; echo ja > \"$W/selbst-$k\"; fi\n\
         m=$(cd -P \"$m\" && pwd -P)\n\
         P=\"(version 1)(allow default)(deny file-write-data (literal \\\"$m/gegen\\\"))\"\n\
         echo $$ > \"$W/pid-huelle-$k\"\n"
    );
    for art in MIT_MERKMAL {
        let _ = writeln!(
            s,
            "/usr/bin/sandbox-exec -p \"$P\" /usr/bin/perl \"$W/helfer.pl\" {art} \"$W/pid-{art}-$k\""
        );
    }
    let _ = writeln!(
        s,
        "/usr/bin/perl \"$W/helfer.pl\" {ZWILLING} \"$W/pid-{ZWILLING}-$k\"\n\
         while kill -0 $PPID 2>/dev/null && [ ! -e \"$W/los\" ]; do sleep 0.05; done"
    );
    let pfad = w.0.join("huelle.sh");
    std::fs::write(&pfad, s).expect("hull");
    std::fs::set_permissions(&pfad, std::fs::Permissions::from_mode(0o700)).expect("mode");
    pfad.to_string_lossy().into_owned()
}

/// A start file with `lauf` and no first session; the program is the hull.
fn lauf_start(w: &Wegwerf) -> Value {
    let einst = w.0.join("einst.json");
    std::fs::write(
        &einst,
        include_str!("werkzeug/einstellungen/vorfuehrung.json"),
    )
    .expect("settings");
    std::fs::set_permissions(&einst, std::fs::Permissions::from_mode(0o600)).expect("mode 0600");
    let mut start = startdatei(w, &[DIENST], &json!({}));
    let o = start.as_object_mut().expect("object");
    o.remove("kind");
    o.remove("groesse");
    start["anfang"]["sitzungen"] = json!([]);
    start["lauf"] = json!({
        "programm": huelle(w),
        "env": {"LC_ALL": "C", "PATH": "/usr/bin:/bin"},
        "groesse": [40, 10],
        "einstellungen": einst.to_string_lossy(),
    });
    start
}

/// Sends `Starten` and waits for `Gestartet`; returns the identifier.
fn starten(v: &mut Probe) -> String {
    let vorher = v.nachrichten.len();
    v.ereignis(&json!({"art": "Starten", "kennung": gemeinsam::start_kennung(), "start": {"fassung": 1, "harness": "claude", "modell": "m", "route": "cloud-beispiel", "kunde": null, "arbeitsordner": "/tmp"}}));
    assert!(
        v.warte(Duration::from_secs(10), |p| p.nachrichten[vorher..]
            .iter()
            .any(|m| m["art"] == "Gestartet")),
        "no `Gestartet`: refusals {:?}, errors {:?}",
        v.ablehnungen,
        v.fehler
    );
    v.nachrichten[vorher..]
        .iter()
        .find(|m| m["art"] == "Gestartet")
        .and_then(|m| m["sitzung"].as_str())
        .expect("identifier")
        .to_owned()
}

/// The pid in `pid-<name>`, once the file is there (at most 15 s).
fn pid_von(w: &Wegwerf, name: &str) -> u32 {
    let pfad = w.0.join(format!("pid-{name}"));
    let ende = Instant::now() + Duration::from_secs(15);
    loop {
        if let Some(pid) = std::fs::read_to_string(&pfad)
            .ok()
            .and_then(|t| t.trim().parse().ok())
        {
            return pid;
        }
        assert!(Instant::now() < ende, "{name} wrote no pid");
        std::thread::sleep(Duration::from_millis(10));
    }
}

/// The pids of the four helpers with the mark and of the twin of session `sid`; each is remembered by `wache`.
fn helfer(w: &Wegwerf, sid: &str, wache: &mut KindWaechter) -> (Vec<(&'static str, u32)>, u32) {
    wache.merken(pid_von(w, &format!("huelle-{sid}")));
    let mit: Vec<(&str, u32)> = MIT_MERKMAL
        .iter()
        .map(|a| (*a, pid_von(w, &format!("{a}-{sid}"))))
        .collect();
    let zwilling = pid_von(w, &format!("{ZWILLING}-{sid}"));
    for (_, p) in &mit {
        wache.merken(*p);
    }
    wache.merken(zwilling);
    for (a, p) in &mit {
        assert!(lebt(*p), "the helper {a} runs");
    }
    assert!(lebt(zwilling), "the twin runs");
    (mit, zwilling)
}

/// Waits until every pid of `pids` is gone, at most `frist`; returns those still alive.
fn warte_alle_weg(pids: &[(&'static str, u32)], frist: Duration) -> Vec<&'static str> {
    let ende = Instant::now() + frist;
    loop {
        let leben: Vec<&str> = pids
            .iter()
            .filter(|(_, p)| lebt(*p))
            .map(|(a, _)| *a)
            .collect();
        if leben.is_empty() || Instant::now() >= ende {
            return leben;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
}

/// Waits until `pfad` is gone (at most 10 s).
fn warte_weg_datei(pfad: &Path) -> bool {
    let ende = Instant::now() + Duration::from_secs(10);
    while pfad.exists() && Instant::now() < ende {
        std::thread::sleep(Duration::from_millis(20));
    }
    !pfad.exists()
}

/// Ends the twin (it is no process of the run, the test started it) and checks that nothing of the test is left.
fn zwilling_beenden(zwilling: u32) {
    assert!(lebt(zwilling), "the twin without the mark lives on");
    let _ = std::process::Command::new("kill")
        .args(["-KILL", &zwilling.to_string()])
        .status();
    let ende = Instant::now() + Duration::from_secs(5);
    while lebt(zwilling) && Instant::now() < ende {
        std::thread::sleep(Duration::from_millis(10));
    }
    assert!(!lebt(zwilling), "the twin is gone at the end of the test");
}

/// M15: the end of the session ends every helper with the mark, also after `setsid`, `setpgid` and a double `fork`; the one that
/// ignores SIGTERM ends by SIGKILL after the deadline of 5 s. The twin without the mark lives on. The mark folder goes, and the service
/// made it (the hull did not have to).
#[test]
fn ende_der_sitzung_beendet_jeden_prozess_mit_merkmal() {
    let w = Wegwerf::neu("waechter-ende");
    let mut wache = KindWaechter::neu();
    let start = lauf_start(&w);
    let mut p = Prozess::starten(&w, &start);
    let mut v = Probe::neu(&w.socket(), false);
    let sid = starten(&mut v);
    let (mit, zwilling) = helfer(&w, &sid, &mut wache);
    let vor = Instant::now();
    std::fs::write(w.0.join("los"), "").expect("go");
    let weich: Vec<(&str, u32)> = mit.iter().filter(|(a, _)| *a != "stur").copied().collect();
    assert_eq!(
        warte_alle_weg(&weich, Duration::from_secs(4)),
        Vec::<&str>::new(),
        "the helpers that take SIGTERM end before the deadline; stderr {:?}",
        p.stderr_zeilen()
    );
    let stur: Vec<(&str, u32)> = mit.iter().filter(|(a, _)| *a == "stur").copied().collect();
    assert_eq!(
        warte_alle_weg(&stur, Duration::from_secs(12)),
        Vec::<&str>::new(),
        "the helper that ignores SIGTERM ends by SIGKILL"
    );
    assert!(
        vor.elapsed() >= Duration::from_millis(4900),
        "SIGKILL only after the deadline: {:?}",
        vor.elapsed()
    );
    assert!(
        warte_weg_datei(&w.ordner().join("merkmal").join(&sid)),
        "the mark folder is removed"
    );
    assert!(
        !w.0.join(format!("selbst-{sid}")).exists(),
        "the service made the mark before the start"
    );
    zwilling_beenden(zwilling);
    p.signal("TERM");
    assert_eq!(p.warte_ende(Duration::from_secs(15)), Some(0));
    assert_eq!(warte_alle_weg(&mit, Duration::ZERO), Vec::<&str>::new());
}

/// M15 at the end of the service: SIGTERM to the service ends the runs of its sessions before it exits.
#[test]
fn ende_des_dienstes_beendet_die_laeufe() {
    let w = Wegwerf::neu("waechter-dienstende");
    let mut wache = KindWaechter::neu();
    let start = lauf_start(&w);
    let mut p = Prozess::starten(&w, &start);
    let mut v = Probe::neu(&w.socket(), false);
    let sid = starten(&mut v);
    let (mit, zwilling) = helfer(&w, &sid, &mut wache);
    p.signal("TERM");
    assert_eq!(p.warte_ende(Duration::from_secs(20)), Some(0));
    assert_eq!(
        warte_alle_weg(&mit, Duration::ZERO),
        Vec::<&str>::new(),
        "no helper with the mark outlives the service"
    );
    assert!(!w.ordner().join("merkmal").join(&sid).exists());
    zwilling_beenden(zwilling);
}

/// M16: the service dies by SIGKILL, its runs live on (enclosed); the next start of the service ends them before its socket appears and
/// removes their mark folders. The twin lives on.
#[test]
fn neustart_beendet_die_laeufe_des_toten_dienstes() {
    let w = Wegwerf::neu("waechter-neustart");
    let mut wache = KindWaechter::neu();
    let start = lauf_start(&w);
    let mut p = Prozess::starten(&w, &start);
    let mut v = Probe::neu(&w.socket(), false);
    let sid = starten(&mut v);
    let (mit, zwilling) = helfer(&w, &sid, &mut wache);
    p.kind.kill().expect("SIGKILL");
    let _ = p.kind.wait();
    drop(v);
    std::thread::sleep(Duration::from_millis(300));
    for (a, pid) in &mit {
        assert!(lebt(*pid), "the helper {a} outlives the killed service");
    }
    // the socket of the dead service is left; launchd would start the service on the same folder
    std::fs::remove_file(w.socket()).expect("old socket");
    let vor = Instant::now();
    let mut p2 = Prozess::starten(&w, &start);
    assert_eq!(
        warte_alle_weg(&mit, Duration::ZERO),
        Vec::<&str>::new(),
        "the new service ended the old runs before its socket appeared ({:?}); stderr {:?}",
        vor.elapsed(),
        p2.stderr_zeilen()
    );
    assert!(!w.ordner().join("merkmal").join(&sid).exists());
    zwilling_beenden(zwilling);
    p2.signal("TERM");
    assert_eq!(p2.warte_ende(Duration::from_secs(15)), Some(0));
}
