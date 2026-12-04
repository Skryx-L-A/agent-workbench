//! Test of the readiness message to systemd (contract `dienst`, addendum "Bereitschaft an systemd"; Linux only): the program
//! `wb-dienst` sends `READY=1` to `NOTIFY_SOCKET` after `dienst.sock` is bound and before the first `accept`, starts anyway when the
//! target cannot be reached, hands the variable to no child, and does nothing without it.

#![cfg(target_os = "linux")]

mod gemeinsam;

use std::os::unix::fs::PermissionsExt;
use std::os::unix::net::{UnixDatagram, UnixStream};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

use gemeinsam::{DIENST, Probe, Wegwerf, datei_schreiben, startdatei};
use serde_json::{Value, json};

/// The running service. At the end of the test, also after a failed assertion, it gets SIGTERM and, if it does not end in 5 s,
/// SIGKILL: a red test must leave no service behind.
struct Laufend(Child);

impl Drop for Laufend {
    fn drop(&mut self) {
        if self.0.try_wait().ok().flatten().is_some() {
            return;
        }
        let _ = Command::new("kill")
            .arg("-TERM")
            .arg(self.0.id().to_string())
            .status();
        let ende = Instant::now() + Duration::from_secs(5);
        while self.0.try_wait().ok().flatten().is_none() {
            if Instant::now() >= ende {
                let _ = self.0.kill();
                let _ = self.0.wait();
                return;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
    }
}

/// The service with `NOTIFY_SOCKET` set to `notify` (`None`: the variable is removed); standard error goes into a file.
fn starten(w: &Wegwerf, argv: &[&str], notify: Option<&std::ffi::OsStr>) -> Laufend {
    starten_mit(w, &startdatei(w, argv, &json!({})), notify)
}

/// Like [`starten`] with a ready start file.
fn starten_mit(w: &Wegwerf, start: &Value, notify: Option<&std::ffi::OsStr>) -> Laufend {
    let datei = datei_schreiben(w, start);
    let mut befehl = Command::new(DIENST);
    befehl
        .arg(&datei)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(std::fs::File::create(w.0.join("stderr.txt")).expect("stderr file"));
    match notify {
        Some(n) => befehl.env("NOTIFY_SOCKET", n),
        None => befehl.env_remove("NOTIFY_SOCKET"),
    };
    Laufend(befehl.spawn().expect("wb-dienst starts"))
}

/// SIGTERM and wait for the end of the service (at most 10 s); the service must end by itself.
fn beenden(mut dienst: Laufend) {
    let status = Command::new("kill")
        .arg("-TERM")
        .arg(dienst.0.id().to_string())
        .status()
        .expect("kill runs");
    assert!(status.success());
    let ende = Instant::now() + Duration::from_secs(10);
    while dienst.0.try_wait().expect("try_wait").is_none() {
        if Instant::now() >= ende {
            let _ = dienst.0.kill();
            let _ = dienst.0.wait();
            panic!("the service did not end after SIGTERM");
        }
        std::thread::sleep(Duration::from_millis(10));
    }
}

fn stderr_zeilen(w: &Wegwerf) -> Vec<String> {
    std::fs::read_to_string(w.0.join("stderr.txt"))
        .unwrap_or_default()
        .lines()
        .map(str::to_owned)
        .collect()
}

/// The lines of standard error once the first whole line is there; at most 10 s. A `connect` works as soon as the socket is
/// bound, but the service writes the line of a failed readiness message only after it tried to send, so reading at once races.
/// At the deadline the lines read so far come back and the assertion of the caller fails.
fn stderr_zeilen_abwarten(w: &Wegwerf) -> Vec<String> {
    let ende = Instant::now() + Duration::from_secs(10);
    loop {
        let text = std::fs::read_to_string(w.0.join("stderr.txt")).unwrap_or_default();
        if text.ends_with('\n') || Instant::now() >= ende {
            return text.lines().map(str::to_owned).collect();
        }
        std::thread::sleep(Duration::from_millis(10));
    }
}

/// Waits until the socket accepts a connection (the service is running); at most 10 s.
fn verbindet_bald(w: &Wegwerf) -> bool {
    let ende = Instant::now() + Duration::from_secs(10);
    while Instant::now() < ende {
        if UnixStream::connect(w.socket()).is_ok() {
            return true;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    false
}

/// One datagram within `frist`, through `frist::Strom`.
fn empfangen(
    empfaenger: &UnixDatagram,
    puffer: &mut [u8],
    frist: Duration,
) -> std::io::Result<usize> {
    std::io::Read::read(
        &mut frist::Strom::mit_frist(frist::Datagramm(empfaenger), frist),
        puffer,
    )
}

#[test]
fn bereit_kommt_nach_bind_und_vor_dem_ersten_accept() {
    // the order is the point: the moment `READY=1` is read, one `connect` must work, on every round
    for runde in 0..10 {
        let w = Wegwerf::neu("sd-bereit");
        let notify = w.0.join("notify.sock");
        let empfaenger = UnixDatagram::bind(&notify).expect("bind notify");
        empfaenger
            .set_read_timeout(Some(Duration::from_secs(10)))
            .expect("timeout");
        let dienst = starten(&w, &["/bin/cat"], Some(notify.as_os_str()));
        let mut puffer = [0_u8; 64];
        let n =
            empfangen(&empfaenger, &mut puffer, Duration::from_secs(10)).expect("READY=1 comes");
        assert_eq!(&puffer[..n], b"READY=1", "round {runde}");
        assert!(
            UnixStream::connect(w.socket()).is_ok(),
            "round {runde}: connect right after READY=1 must work"
        );
        // exactly one message, no repetition
        empfaenger
            .set_read_timeout(Some(Duration::from_millis(200)))
            .expect("timeout");
        assert!(
            empfangen(&empfaenger, &mut puffer, Duration::from_millis(200)).is_err(),
            "round {runde}: READY=1 comes once"
        );
        assert_eq!(stderr_zeilen(&w), Vec::<String>::new(), "round {runde}");
        beenden(dienst);
    }
}

#[test]
fn unerreichbares_ziel_startet_trotzdem_und_schreibt_eine_feste_zeile() {
    let w = Wegwerf::neu("sd-unerreichbar");
    let fehlt = w.0.join("niemand.sock");
    let dienst = starten(&w, &["/bin/cat"], Some(fehlt.as_os_str()));
    assert!(verbindet_bald(&w), "the service runs and accepts");
    // one fixed line: no path, no text of the system
    assert_eq!(
        stderr_zeilen_abwarten(&w),
        ["wb-dienst: bereitschaft: senden gescheitert"]
    );
    beenden(dienst);
}

#[test]
fn ungueltige_form_startet_trotzdem() {
    let w = Wegwerf::neu("sd-form");
    let dienst = starten(&w, &["/bin/cat"], Some("relativ/notify.sock".as_ref()));
    assert!(verbindet_bald(&w), "the service runs and accepts");
    assert_eq!(
        stderr_zeilen_abwarten(&w),
        ["wb-dienst: bereitschaft: senden gescheitert"]
    );
    beenden(dienst);
}

#[test]
fn ohne_notify_socket_aendert_sich_nichts() {
    let w = Wegwerf::neu("sd-ohne");
    let dienst = starten(&w, &["/bin/cat"], None);
    assert!(verbindet_bald(&w), "the service runs and accepts");
    assert_eq!(stderr_zeilen(&w), Vec::<String>::new());
    beenden(dienst);
}

#[test]
fn das_kind_bekommt_notify_socket_nicht() {
    let w = Wegwerf::neu("sd-kind");
    let notify = w.0.join("notify.sock");
    let empfaenger = UnixDatagram::bind(&notify).expect("bind notify");
    empfaenger
        .set_read_timeout(Some(Duration::from_secs(10)))
        .expect("timeout");
    let ausgabe = w.0.join("kind-env.txt");
    let befehl = format!("/usr/bin/env > '{}'; exec /bin/cat", ausgabe.display());
    let dienst = starten(&w, &["/bin/sh", "-c", &befehl], Some(notify.as_os_str()));
    let mut puffer = [0_u8; 16];
    let n = empfangen(&empfaenger, &mut puffer, Duration::from_secs(10)).expect("READY=1 comes");
    assert_eq!(&puffer[..n], b"READY=1");
    let ende = Instant::now() + Duration::from_secs(10);
    let env = loop {
        let text = std::fs::read_to_string(&ausgabe).unwrap_or_default();
        if text.contains("TERM=") {
            break text;
        }
        assert!(Instant::now() < ende, "the child wrote no environment");
        std::thread::sleep(Duration::from_millis(10));
    };
    assert!(
        !env.contains("NOTIFY_SOCKET"),
        "the child must not inherit NOTIFY_SOCKET: {env}"
    );
    beenden(dienst);
}

/// A start file with `lauf` and no first session; the program of every session is the script `text`, its environment is `lauf.env`.
fn lauf_start(w: &Wegwerf, text: &str) -> Value {
    let programm = w.0.join("lauf.sh");
    std::fs::write(&programm, text).expect("script");
    std::fs::set_permissions(&programm, std::fs::Permissions::from_mode(0o700)).expect("mode");
    let einst = w.0.join("einst.json");
    std::fs::write(
        &einst,
        include_str!("werkzeug/einstellungen/vorfuehrung.json"),
    )
    .expect("settings");
    // Nachtrag "Arbeitskopie nach E4" point 4: the service writes the settings file only with the mode 0600
    std::fs::set_permissions(&einst, std::fs::Permissions::from_mode(0o600)).expect("mode 0600");
    let mut start = startdatei(w, &[DIENST], &json!({}));
    let o = start.as_object_mut().expect("object");
    o.remove("kind");
    o.remove("groesse");
    start["anfang"]["sitzungen"] = json!([]);
    start["lauf"] = json!({
        "programm": programm.to_string_lossy(),
        "env": {"PATH": "/usr/bin:/bin", "LC_ALL": "C.UTF-8", "KIND_ORDNER": w.0.to_string_lossy()},
        "groesse": [40, 10],
        "einstellungen": einst.to_string_lossy(),
    });
    start
}

#[test]
fn das_kind_einer_sitzung_von_starten_bekommt_notify_socket_nicht() {
    let w = Wegwerf::neu("sd-starten");
    let notify = w.0.join("notify.sock");
    let empfaenger = UnixDatagram::bind(&notify).expect("bind notify");
    empfaenger
        .set_read_timeout(Some(Duration::from_secs(10)))
        .expect("timeout");
    let start = lauf_start(
        &w,
        "#!/bin/sh\n/usr/bin/env > \"$KIND_ORDNER/lauf-env.txt\"\nexit 0\n",
    );
    let dienst = starten_mit(&w, &start, Some(notify.as_os_str()));
    let mut puffer = [0_u8; 16];
    let n = empfangen(&empfaenger, &mut puffer, Duration::from_secs(10)).expect("READY=1 comes");
    assert_eq!(&puffer[..n], b"READY=1");
    let mut v = Probe::neu(&w.socket(), false);
    let z = v.nachrichten.len();
    v.ereignis(&json!({"art": "Starten", "kennung": gemeinsam::start_kennung(), "start": {
        "fassung": 1, "harness": "claude", "modell": "m", "route": "cloud-beispiel", "kunde": "k-beispiel", "arbeitsordner": "/tmp"
    }}));
    assert!(
        v.warte(Duration::from_secs(10), |p| p.nachrichten[z..]
            .iter()
            .any(|m| m["art"] == "Gestartet")),
        "no Gestartet: {:?}",
        v.ablehnungen
    );
    let ende = Instant::now() + Duration::from_secs(10);
    let env = loop {
        let text = std::fs::read_to_string(w.0.join("lauf-env.txt")).unwrap_or_default();
        if text.contains("KIND_ORDNER=") {
            break text;
        }
        assert!(Instant::now() < ende, "the child wrote no environment");
        std::thread::sleep(Duration::from_millis(10));
    };
    assert!(
        env.contains("LC_ALL=C.UTF-8"),
        "the child has lauf.env: {env}"
    );
    assert!(
        !env.contains("NOTIFY_SOCKET"),
        "the child of a session of Starten must not inherit NOTIFY_SOCKET: {env}"
    );
    beenden(dienst);
}
