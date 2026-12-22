//! The cross test of B24 (contract 1, "Meldung an den Dienst"; contract `dienst`, section 18): the real core service runs in a
//! thread of this test (`dienst::Dienst::neu_mit`) and starts the real `werkbank-lauf` of the same build with `--meldung`, in the
//! test world of `lauf` (feature `pruefbau`, the stand-ins as search process, model path and harness).
//!
//! The service starts its children through its cover `wb-dienst --exec`. A test of another package has no `wb-dienst` of the
//! same build, so this test target has no test harness (`harness = false`): the program itself is the cover when its first
//! argument is `--exec` (it calls `dienst::programm`), and otherwise it runs the cases.

#![cfg_attr(not(all(feature = "pruefbau", target_os = "linux")), allow(dead_code))]
#![allow(clippy::print_stdout, clippy::print_stderr)]

#[cfg(all(feature = "pruefbau", target_os = "linux"))]
mod gemeinsam;

#[cfg(all(feature = "pruefbau", target_os = "linux"))]
mod kreuz {
    use std::io::{Read, Write};
    use std::os::unix::fs::PermissionsExt;
    use std::os::unix::net::UnixStream;
    use std::path::{Path, PathBuf};
    use std::time::{Duration, Instant};

    use serde_json::{Value, json};

    use crate::gemeinsam::{
        Gesperrt, HAENGESPERRE_MS, Welt, datei, endet_binnen, lebt, prozesse_unter,
    };

    /// A viewer that speaks the frames of the service (as the viewer of the tests of `dienst`); pictures are not read.
    struct Betrachter {
        strom: UnixStream,
        puffer: Vec<u8>,
        nachrichten: Vec<Value>,
        ablehnungen: Vec<String>,
        zustaende: Vec<Value>,
    }

    impl Betrachter {
        fn neu(socket: &Path) -> Betrachter {
            let ende = Instant::now() + Duration::from_secs(5);
            let strom = loop {
                match UnixStream::connect(socket) {
                    Ok(s) => break s,
                    Err(e) => {
                        assert!(Instant::now() < ende, "connect: {e}");
                        std::thread::sleep(Duration::from_millis(10));
                    }
                }
            };
            strom
                .set_read_timeout(Some(Duration::from_millis(20)))
                .expect("timeout");
            Betrachter {
                strom,
                puffer: Vec::new(),
                nachrichten: Vec::new(),
                ablehnungen: Vec::new(),
                zustaende: Vec::new(),
            }
        }

        fn rahmen(&mut self, art: u8, nutzlast: &[u8]) {
            let n = u32::try_from(nutzlast.len() + 1).expect("size");
            let mut r = n.to_be_bytes().to_vec();
            r.push(art);
            r.extend_from_slice(nutzlast);
            self.strom.write_all(&r).expect("write");
        }

        fn ereignis(&mut self, e: &Value) {
            self.rahmen(0x01, e.to_string().as_bytes());
        }

        fn lesen(&mut self, dauer: Duration) {
            let ende = Instant::now() + dauer;
            let mut stueck = vec![0_u8; 65536];
            while Instant::now() < ende {
                match self.strom.read(&mut stueck) {
                    Ok(0) => return,
                    Ok(n) => self.puffer.extend_from_slice(&stueck[..n]),
                    Err(e)
                        if matches!(
                            e.kind(),
                            std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut
                        ) => {}
                    Err(_) => return,
                }
                while self.puffer.len() >= 5 {
                    let n = u32::from_be_bytes([
                        self.puffer[0],
                        self.puffer[1],
                        self.puffer[2],
                        self.puffer[3],
                    ]) as usize;
                    if self.puffer.len() < 4 + n {
                        break;
                    }
                    let art = self.puffer[4];
                    let wert: Value =
                        serde_json::from_slice(&self.puffer[5..4 + n]).unwrap_or(Value::Null);
                    self.puffer.drain(..4 + n);
                    match art {
                        0x06 => self.nachrichten.push(wert),
                        0x07 => self
                            .ablehnungen
                            .push(wert["grund"].as_str().unwrap_or("").to_owned()),
                        0x12 => self.zustaende.push(wert),
                        _ => {}
                    }
                }
            }
        }

        /// A barrier: everything the service sent before the answer is read.
        fn zustand(&mut self) {
            let vorher = self.zustaende.len();
            self.rahmen(0x12, b"");
            // the service answers from its thread, which may wait for the disk itself (it writes its state with fsync)
            let mut wache = Wache::neu();
            while self.zustaende.len() <= vorher {
                wache.pruefen("no answer to Zustand");
                self.lesen(Duration::from_millis(20));
            }
        }

        /// The sessions of the last list, after a barrier (empty when no list came).
        fn sitzungen(&mut self) -> Vec<Value> {
            self.zustand();
            self.nachrichten
                .iter()
                .rev()
                .find(|m| m["art"] == "Sitzungsliste")
                .and_then(|m| m["sitzungen"].as_array().cloned())
                .unwrap_or_default()
        }

        /// The entry of the session `id` in the last list.
        fn eintrag(&mut self, id: &str) -> Option<Value> {
            self.sitzungen().into_iter().find(|s| s["id"] == id)
        }
    }

    /// The real service in a thread, its program the given `lauf`, the cover this program.
    struct Dienst {
        anhalter: dienst::Anhalter,
        faden: Option<std::thread::JoinHandle<i32>>,
        socket: PathBuf,
    }

    impl Dienst {
        fn starten(w: &Welt, programm: &Path) -> Dienst {
            Dienst::starten_mit(w, programm, &json!({}))
        }

        /// Like [`Dienst::starten`], with `extra` (an object) merged into the key `lauf` and `pruefmodus` set.
        fn starten_mit(w: &Welt, programm: &Path, extra: &Value) -> Dienst {
            let (start, ordner) = start_json(w, programm, extra);
            let cfg = dienst::pruefen(&start).expect("start file of the service");
            let optionen = dienst::Optionen {
                huelle: Some(std::env::current_exe().expect("own program")),
                kern_grenze: None,
            };
            let mut d = dienst::Dienst::neu_mit(cfg, &optionen).expect("service starts");
            let anhalter = d.anhalter();
            let faden = std::thread::spawn(move || d.schleife());
            Dienst {
                anhalter,
                faden: Some(faden),
                socket: ordner.join("dienst.sock"),
            }
        }
    }

    /// The start file of the service for `w` (with `extra` merged into the key `lauf`) and the socket folder it names.
    fn start_json(w: &Welt, programm: &Path, extra: &Value) -> (Value, PathBuf) {
        {
            let ordner = w.wurzel.join("o");
            std::fs::create_dir_all(&ordner).expect("folder");
            std::fs::set_permissions(&ordner, std::fs::Permissions::from_mode(0o700))
                .expect("mode");
            let start = json!({
                "socket": {"ordner": ordner.to_string_lossy()},
                "betrachter": {"person": "anna", "raum": "raum-nord", "ansicht": "fenster"},
                "deflate": false,
                "pruefmodus": true,
                "anfang": {
                    "personen": {"anna": {"art": "mensch", "rolle": "nutzer"}},
                    "sitzungen": []
                },
                "lauf": {
                    "programm": programm.to_string_lossy(),
                    "env": {"PATH": "/usr/bin:/bin", "LC_ALL": "C.UTF-8"},
                    "groesse": [40, 10],
                    "einstellungen": w.einstellungen.to_string_lossy(),
                }
            });
            let mut start = start;
            if let (Some(lauf), Some(dazu)) = (start["lauf"].as_object_mut(), extra.as_object()) {
                for (k, v) in dazu {
                    lauf.insert(k.clone(), v.clone());
                }
            }
            (start, ordner)
        }
    }

    /// The real service as a process of its own (this program with the first argument `--dienst <start file>`), so that a
    /// test can end it with SIGKILL.
    struct DienstProzess {
        kind: std::process::Child,
        socket: PathBuf,
        ordner: PathBuf,
    }

    impl DienstProzess {
        fn starten(w: &Welt, programm: &Path) -> DienstProzess {
            let (start, ordner) = start_json(w, programm, &json!({}));
            let datei = w.wurzel.join("dienst-start.json");
            std::fs::write(&datei, start.to_string()).expect("start file");
            std::fs::set_permissions(&datei, std::fs::Permissions::from_mode(0o600)).expect("mode");
            let exe = std::env::current_exe().expect("own program");
            let kind = crate::gemeinsam::ohne_fremde_deskriptoren(&exe)
                .arg("--dienst")
                .arg(&datei)
                .stdin(std::process::Stdio::null())
                .stdout(std::process::Stdio::null())
                .stderr(std::process::Stdio::inherit())
                .gesperrt_spawn()
                .expect("start of the service");
            let socket = ordner.join("dienst.sock");
            let ende = Instant::now() + Duration::from_secs(10);
            while !socket.exists() {
                assert!(Instant::now() < ende, "the service made no socket");
                std::thread::sleep(Duration::from_millis(10));
            }
            DienstProzess {
                kind,
                socket,
                ordner,
            }
        }

        fn pid(&self) -> i32 {
            i32::try_from(self.kind.id()).expect("pid")
        }
    }

    impl Drop for DienstProzess {
        fn drop(&mut self) {
            let _ = self.kind.kill();
            let _ = self.kind.wait();
        }
    }

    impl Drop for Dienst {
        fn drop(&mut self) {
            self.anhalter.anhalten();
            if let Some(f) = self.faden.take() {
                let _ = f.join();
            }
        }
    }

    /// A `bwrap` stand-in whose final call becomes the harness `sleep` and writes its PID first (the ready signal).
    fn schlafender_bwrap(w: &Welt) {
        let pid = w.wurzel.join("harness.pid");
        let skript = format!(
            "#!/bin/sh\nfor a in \"$@\"; do last=\"$a\"; done\nif [ \"$last\" = --list-models ]; then echo \"wb-gate: geladen $(head -c 32 /dev/fd/8)\" >&2; exit 0; fi\nif [ \"$last\" = /usr/bin/true ]; then exit 0; fi\necho $$ > {p}.neu\nmv {p}.neu {p}\nexec sleep 60\n",
            p = pid.display()
        );
        datei(&w.bin.join("bwrap"), skript.as_bytes(), 0o755);
    }

    /// A start identifier of its own for each start (contract `dienst`, Nachtrag "Die Start-Kennung ist Pflicht"): 32 lower-case
    /// hex characters from the process number and a counter.
    fn start_kennung() -> String {
        static N: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
        let n = N.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        format!("{:016x}{n:016x}", std::process::id())
    }

    /// `Starten` with the local start of the world (`pi` on `lokal-beispiel`); returns the identifier of `Gestartet`.
    fn starten(b: &mut Betrachter, w: &Welt) -> String {
        let arbeit = w.wurzel.join("home/beispiel/projekt");
        let n = b.nachrichten.len();
        b.ereignis(
            &json!({"art": "Starten", "kennung": start_kennung(), "start": {
            "fassung": 1, "harness": "pi", "modell": "qwen3:8b", "route": "lokal-beispiel",
            "kunde": "k-beispiel", "arbeitsordner": arbeit.to_string_lossy()}}),
        );
        let ende = Instant::now() + Duration::from_secs(10);
        loop {
            if let Some(id) = b.nachrichten[n..]
                .iter()
                .find(|m| m["art"] == "Gestartet")
                .and_then(|m| m["sitzung"].as_str())
            {
                return id.to_owned();
            }
            assert!(Instant::now() < ende, "no Gestartet: {:?}", b.ablehnungen);
            b.lesen(Duration::from_millis(20));
        }
    }

    /// `Starten` with the cloud start of the world (`copilot` on `cloud-beispiel`): `Ok` with the identifier of `Gestartet`, `Err` with
    /// the reason of the refusal. Without a customer: stage 16a of contract 1 blocks a cloud start with a customer while no
    /// entry in `modellklassen` exists (decision A of the orchestrator, 04.12.2026); the test checks the numbers, not the customer.
    fn starten_cloud(b: &mut Betrachter, w: &Welt) -> Result<String, String> {
        let arbeit = w.wurzel.join("home/beispiel/projekt");
        let (n, a) = (b.nachrichten.len(), b.ablehnungen.len());
        b.ereignis(&json!({"art": "Starten", "kennung": start_kennung(), "start": {
            "fassung": 1, "harness": "copilot", "modell": "claude-sonnet-5.5", "route": "cloud-beispiel",
            "kunde": null, "arbeitsordner": arbeit.to_string_lossy()}}));
        let mut wache = Wache::neu();
        loop {
            if let Some(id) = b.nachrichten[n..]
                .iter()
                .find(|m| m["art"] == "Gestartet")
                .and_then(|m| m["sitzung"].as_str())
            {
                return Ok(id.to_owned());
            }
            if let Some(grund) = b.ablehnungen.get(a) {
                return Err(grund.clone());
            }
            wache.pruefen("neither Gestartet nor a refusal");
            b.lesen(Duration::from_millis(20));
        }
    }

    /// Waits until the session `id` has ended and returns its entry. The halt against hanging is the progress of the
    /// service and its processes ([`Wache`]), not a fixed time.
    fn beendet(b: &mut Betrachter, id: &str) -> Value {
        let mut wache = Wache::neu();
        loop {
            if let Some(e) = b.eintrag(id)
                && e["zustand"] == "beendet"
            {
                return e;
            }
            wache.pruefen(&format!("{id} did not end"));
            b.lesen(Duration::from_millis(50));
        }
    }

    /// How long the service and its processes may stand still before a wait counts as hanging: no CPU time, no
    /// process started or ended, none running or waiting for the disk (state R or D).
    ///
    /// A fixed time measured the disk, not the program. Measured on btrfs under disk load (`fsync` up to 29.4 s, load
    /// 25 to 46): the end of a session waited 62.7 s in total in the state D (`wait_log_commit`, `btrfs_sync_log`) and a
    /// start of the case below failed `s-48 did not end` at the old limit of 60 s. In the same runs the longest pause
    /// without any of these signs was 86 ms.
    const STILLSTAND: Duration = Duration::from_secs(20);

    /// The watch of a wait: it fails when the service and its processes stood still for [`STILLSTAND`].
    struct Wache {
        stand: (u64, Vec<i32>),
        seit: Instant,
    }

    impl Wache {
        fn neu() -> Wache {
            let (cpu, pids, _) = dienst_stand();
            Wache {
                stand: (cpu, pids),
                seit: Instant::now(),
            }
        }

        /// Panics with `was` when nothing moved since [`STILLSTAND`].
        fn pruefen(&mut self, was: &str) {
            let (cpu, pids, bewegt) = dienst_stand();
            if bewegt || (cpu, &pids) != (self.stand.0, &self.stand.1) {
                self.stand = (cpu, pids);
                self.seit = Instant::now();
                return;
            }
            assert!(
                self.seit.elapsed() < STILLSTAND,
                "{was}: no progress for {STILLSTAND:?} (CPU {cpu} ticks, processes {pids:?})"
            );
        }
    }

    /// The state of the service: the threads of this process but its main thread (the service runs in a thread of the
    /// test) and the processes below it. Returns their CPU ticks (user and system), the PIDs of the processes, and
    /// whether one of them runs or waits for the disk.
    fn dienst_stand() -> (u64, Vec<i32>, bool) {
        let ich = std::process::id();
        let faeden: Vec<String> = std::fs::read_dir("/proc/self/task")
            .map(|l| {
                l.filter_map(Result::ok)
                    .filter(|e| e.file_name().to_str() != Some(ich.to_string().as_str()))
                    .map(|e| format!("/proc/self/task/{}/stat", e.file_name().to_string_lossy()))
                    .collect()
            })
            .unwrap_or_default();
        let mut pids: Vec<i32> = crate::gemeinsam::nachkommen(i32::try_from(ich).unwrap_or(0))
            .iter()
            .map(|p| p.pid)
            .collect();
        pids.sort_unstable();
        let (mut cpu, mut bewegt) = (0, false);
        for pfad in faeden
            .into_iter()
            .chain(pids.iter().map(|p| format!("/proc/{p}/stat")))
        {
            let Ok(stat) = std::fs::read_to_string(&pfad) else {
                continue;
            };
            let Some((_, rest)) = stat.rsplit_once(')') else {
                continue;
            };
            // the fields after the name start with field 3 (the state); fields 14 and 15 are the CPU ticks
            let felder: Vec<&str> = rest.split_whitespace().collect();
            bewegt |= matches!(felder.first(), Some(&("R" | "D")));
            cpu += [11, 12]
                .iter()
                .filter_map(|&i| felder.get(i).and_then(|x| x.parse::<u64>().ok()))
                .sum::<u64>();
        }
        (cpu, pids, bewegt)
    }

    fn welt_leer(w: &Welt) {
        let ende = Instant::now() + Duration::from_millis(HAENGESPERRE_MS);
        while !prozesse_unter(&w.wurzel).is_empty() && Instant::now() < ende {
            std::thread::sleep(Duration::from_millis(20));
        }
        assert_eq!(prozesse_unter(&w.wurzel), [], "nothing is left");
    }

    /// Case 1 as a check: the service starts `programm`; the session runs and the harness is reached while it runs. `Err` names
    /// what was seen instead (the entry of the session, when it ended).
    fn start_gelingt(w: &Welt, programm: &Path) -> Result<(), String> {
        let _ = w.lokal();
        schlafender_bwrap(w);
        let d = Dienst::starten(w, programm);
        let mut b = Betrachter::neu(&d.socket);
        let id = starten(&mut b, w);
        let pid_datei = w.wurzel.join("harness.pid");
        let ende = Instant::now() + Duration::from_secs(60);
        let harness = loop {
            if let Some(p) = std::fs::read_to_string(&pid_datei)
                .ok()
                .and_then(|t| t.trim().parse::<i32>().ok())
            {
                break p;
            }
            if let Some(e) = b.eintrag(&id)
                && e["zustand"] == "beendet"
            {
                return Err(format!("the session ended before the harness: {e}"));
            }
            assert!(Instant::now() < ende, "neither harness nor end of {id}");
            b.lesen(Duration::from_millis(50));
        };
        let e = b.eintrag(&id).expect("entry");
        if e["zustand"] != "laeuft" || !lebt(harness) {
            return Err(format!("harness {harness}, entry {e}"));
        }
        drop(b);
        drop(d);
        Ok(())
    }

    /// Case 1: the start succeeds through the real service.
    pub fn der_start_gelingt() {
        let w = Welt::neu();
        let programm = w.bin.join("werkbank-lauf");
        assert_eq!(start_gelingt(&w, &programm), Ok(()));
        welt_leer(&w);
    }

    /// The sorted names in `ordner` (empty when it does not exist).
    fn eintraege(ordner: &Path) -> Vec<String> {
        let mut namen: Vec<String> = std::fs::read_dir(ordner)
            .map(|l| {
                l.filter_map(Result::ok)
                    .map(|e| e.file_name().to_string_lossy().into_owned())
                    .collect()
            })
            .unwrap_or_default();
        namen.sort();
        namen
    }

    /// Waits until the world has no process of its own left (at most [`HAENGESPERRE_MS`]) and returns what is left.
    fn rest_der_welt(w: &Welt) -> Vec<crate::gemeinsam::Prozess> {
        let ende = Instant::now() + Duration::from_millis(HAENGESPERRE_MS);
        loop {
            let rest = prozesse_unter(&w.wurzel);
            if rest.is_empty() || Instant::now() >= ende {
                return rest;
            }
            std::thread::sleep(Duration::from_millis(20));
        }
    }

    /// Waits until the folders of the sessions hold nothing (at most 10 s) and returns what stays: the socket folders of
    /// the run (`lauf.laufzeit`) and the session folders of the harness (`lauf.sitzungen`).
    fn rest_der_ordner(w: &Welt) -> Vec<String> {
        let ende = Instant::now() + Duration::from_secs(10);
        loop {
            let mut rest: Vec<String> = eintraege(&w.laufzeit)
                .into_iter()
                .map(|n| format!("laufzeit/{n}"))
                .collect();
            rest.extend(
                eintraege(&w.sitzungen)
                    .into_iter()
                    .map(|n| format!("sitzungen/{n}")),
            );
            if rest.is_empty() || Instant::now() >= ende {
                return rest;
            }
            std::thread::sleep(Duration::from_millis(50));
        }
    }

    /// Waits for the PID file of the stand-in harness (the session runs) and returns its PID.
    fn harness_laeuft(b: &mut Betrachter, id: &str, w: &Welt) -> i32 {
        let pid_datei = w.wurzel.join("harness.pid");
        let ende = Instant::now() + Duration::from_secs(60);
        loop {
            if let Some(p) = std::fs::read_to_string(&pid_datei)
                .ok()
                .and_then(|t| t.trim().parse::<i32>().ok())
            {
                return p;
            }
            if let Some(e) = b.eintrag(id)
                && e["zustand"] == "beendet"
            {
                panic!("the session ended before the harness: {e}");
            }
            assert!(Instant::now() < ende, "no harness for {id}");
            b.lesen(Duration::from_millis(50));
        }
    }

    /// Clean end, case A (decision of the orchestrator, 18.12.2026; measured, not assumed): the harness of a session ends by itself.
    /// Nothing of the world is left: no process, no socket folder, no session folder.
    pub fn ende_normal_hinterlaesst_nichts() {
        let w = Welt::neu();
        let _ = w.lokal();
        schlafender_bwrap(&w);
        let d = Dienst::starten(&w, &w.bin.join("werkbank-lauf"));
        let mut b = Betrachter::neu(&d.socket);
        let id = starten(&mut b, &w);
        let harness = harness_laeuft(&mut b, &id, &w);
        let p = rustix::process::Pid::from_raw(harness).expect("pid");
        rustix::process::kill_process(p, rustix::process::Signal::TERM).expect("end the harness");
        beendet(&mut b, &id);
        assert_eq!(rest_der_welt(&w), [], "processes left after the normal end");
        assert_eq!(rest_der_ordner(&w), Vec::<String>::new(), "folders left");
        drop(b);
        drop(d);
    }

    /// Hard end, case B: `werkbank-lauf` (the child of the service) is ended by SIGKILL while the session runs. The service
    /// stays. Nothing of the world is left, and the folders of the run are gone.
    pub fn hartes_ende_von_lauf_hinterlaesst_nichts() {
        let w = Welt::neu();
        let _ = w.lokal();
        schlafender_bwrap(&w);
        let d = Dienst::starten(&w, &w.bin.join("werkbank-lauf"));
        let mut b = Betrachter::neu(&d.socket);
        let id = starten(&mut b, &w);
        let harness = harness_laeuft(&mut b, &id, &w);
        let lauf = w.bin.join("werkbank-lauf").to_string_lossy().into_owned();
        let lauf_pid =
            crate::gemeinsam::nachkommen(i32::try_from(std::process::id()).expect("pid"))
                .into_iter()
                .find(|p| p.befehl.split(' ').next() == Some(lauf.as_str()))
                .expect("the process of `werkbank-lauf`")
                .pid;
        let p = rustix::process::Pid::from_raw(lauf_pid).expect("pid");
        rustix::process::kill_process(p, rustix::process::Signal::KILL).expect("kill");
        beendet(&mut b, &id);
        assert!(
            endet_binnen(harness, HAENGESPERRE_MS),
            "the harness {harness} outlived SIGKILL of lauf"
        );
        assert_eq!(
            rest_der_welt(&w),
            [],
            "processes left after SIGKILL of lauf"
        );
        assert_eq!(rest_der_ordner(&w), Vec::<String>::new(), "folders left");
        drop(b);
        drop(d);
    }

    /// Hard end, case C: the service itself is ended by SIGKILL while the session runs (outside `systemd`, so no control
    /// group does the work). The session is the child of the service in a pseudo terminal: nothing of the world may live on.
    pub fn hartes_ende_des_dienstes_hinterlaesst_keinen_prozess() {
        let w = Welt::neu();
        let _ = w.lokal();
        schlafender_bwrap(&w);
        let d = DienstProzess::starten(&w, &w.bin.join("werkbank-lauf"));
        let mut b = Betrachter::neu(&d.socket);
        let id = starten(&mut b, &w);
        let harness = harness_laeuft(&mut b, &id, &w);
        assert!(lebt(harness), "the harness runs");
        let vor = crate::gemeinsam::nachkommen(d.pid());
        assert!(!vor.is_empty(), "the service has descendants");
        let p = rustix::process::Pid::from_raw(d.pid()).expect("pid");
        rustix::process::kill_process(p, rustix::process::Signal::KILL).expect("kill");
        drop(b);
        let harness_weg = endet_binnen(harness, HAENGESPERRE_MS);
        let rest = rest_der_welt(&w);
        let ordner = rest_der_ordner(&w);
        println!(
            "SIGKILL of the service: {} descendants before; left: processes {rest:?}, folders {ordner:?}, socket folder {:?}",
            vor.len(),
            eintraege(&d.ordner)
        );
        assert!(
            harness_weg,
            "the harness {harness} outlived SIGKILL of the service"
        );
        assert_eq!(rest, [], "processes left after SIGKILL of the service");
        assert_eq!(ordner, Vec::<String>::new(), "folders of the run left");
    }

    /// Whether anything of the session is left after `frist`: the harness or a process of the world.
    fn etwas_bleibt(w: &Welt, harness: i32, frist: Duration) -> bool {
        std::thread::sleep(frist);
        lebt(harness) || !prozesse_unter(&w.wurzel).is_empty()
    }

    /// Control of the checks above: a process of the world that nobody ends is found as left, and the check of the
    /// harness sees a live PID. Without this control the cases B and C could be green because they look at nothing.
    pub fn kontrolle_die_pruefung_sieht_einen_uebrig_gebliebenen_prozess() {
        let w = Welt::neu();
        datei(&w.bin.join("streuner"), b"#!/bin/sh\nsleep 30\n", 0o755);
        let mut kind = std::process::Command::new(w.bin.join("streuner"))
            .stdin(std::process::Stdio::null())
            .gesperrt_spawn()
            .expect("start");
        let harness = i32::try_from(kind.id()).expect("pid");
        assert!(
            etwas_bleibt(&w, harness, Duration::from_millis(300)),
            "the check does not see a live process"
        );
        let _ = kind.kill();
        let _ = kind.wait();
        assert!(
            endet_binnen(harness, HAENGESPERRE_MS),
            "the PID of the control is gone after its end"
        );
    }

    /// Normal end of the service, case D: SIGTERM while a session runs. The service ends with 0; nothing of the world
    /// is left, and its own folder holds neither its socket nor a start folder.
    pub fn ende_des_dienstes_mit_sigterm_hinterlaesst_nichts() {
        let w = Welt::neu();
        let _ = w.lokal();
        schlafender_bwrap(&w);
        let mut d = DienstProzess::starten(&w, &w.bin.join("werkbank-lauf"));
        let mut b = Betrachter::neu(&d.socket);
        let id = starten(&mut b, &w);
        let harness = harness_laeuft(&mut b, &id, &w);
        let p = rustix::process::Pid::from_raw(d.pid()).expect("pid");
        rustix::process::kill_process(p, rustix::process::Signal::TERM).expect("SIGTERM");
        drop(b);
        let ende = Instant::now() + Duration::from_secs(30);
        let status = loop {
            if let Some(st) = d.kind.try_wait().expect("wait") {
                break st;
            }
            assert!(
                Instant::now() < ende,
                "the service did not end after SIGTERM"
            );
            std::thread::sleep(Duration::from_millis(20));
        };
        assert_eq!(status.code(), Some(0), "exit code after SIGTERM");
        assert!(
            endet_binnen(harness, HAENGESPERRE_MS),
            "the harness {harness} outlived the end of the service"
        );
        assert_eq!(rest_der_welt(&w), [], "processes left after SIGTERM");
        assert_eq!(rest_der_ordner(&w), Vec::<String>::new(), "folders left");
        assert_eq!(
            eintraege(&d.ordner),
            Vec::<String>::new(),
            "the folder of the service is not empty"
        );
    }

    /// Case 2: a fault before the starter reaches the list of sessions as code and reason (the model path ends before its ready
    /// line: `69 lauf.modellweg_nicht_bereit`).
    pub fn ein_fehler_vor_dem_starter_kommt_als_code_und_grund_an() {
        let w = Welt::neu();
        let _ = w.lokal();
        schlafender_bwrap(&w);
        w.verhalten("modellweg", "ende:3");
        let d = Dienst::starten(&w, &w.bin.join("werkbank-lauf"));
        let mut b = Betrachter::neu(&d.socket);
        let id = starten(&mut b, &w);
        let e = beendet(&mut b, &id);
        assert_eq!(e["code"], json!(69), "{e}");
        assert_eq!(e["grund"], json!("lauf.modellweg_nicht_bereit"), "{e}");
        assert!(!w.wurzel.join("harness.pid").exists(), "no harness");
        drop(b);
        drop(d);
        welt_leer(&w);
    }

    /// The names in `<zustand>/sitzungen` that end in `.zielliste.json`, sorted.
    fn ziellisten(w: &Welt) -> Vec<String> {
        let mut namen: Vec<String> = std::fs::read_dir(w.zustand.join("sitzungen"))
            .expect("folder of the target lists")
            .filter_map(Result::ok)
            .map(|e| e.file_name().to_string_lossy().into_owned())
            .filter(|n| n.ends_with(".zielliste.json"))
            .collect();
        namen.sort();
        namen
    }

    /// The most numbers one run of the service hands out (`dienst::NUMMER_MAX`, the number is one byte in the raster frame).
    const NUMMERN: usize = dienst::NUMMER_MAX;

    /// Case 4 (2026-11-23): cloud sessions without the runner. The service runs with the keys of the package
    /// (`lauf.sitzungen`, `lauf.ziellisten`, `lauf.laufzeit`); a session ends at once (the harness ends with 0). The first run of the
    /// service hands out all 255 numbers, one after the other, each session ended before the next starts. Then the service starts again
    /// (its count begins at `s-1`) and start number 256 must be given `s-1`: nobody but the runner removes a target list, so before the
    /// fix all 255 lists still lie and the service refuses with `nummern_erschoepft`.
    ///
    /// The search process and the model path are the stand-ins that write no file before the ready line
    /// (`ohne_spur:`), as the real programs: the program waits for that line at most `kind::BEREIT_FRIST` (10 s).
    /// Measured on btrfs under disk load with the stand-ins that record their arguments and PID first: this case ended
    /// with 69 `lauf.modellweg_nicht_bereit` at start 96, and in a case of `einschluss` the same stand-in stood 12.2 s in
    /// the state D (`wait_current_trans`) before its ready line.
    ///
    /// So the case runs with the wait of the test build (`bereit_frist_ms`) of 60 s; the delivered build keeps 10 s. The
    /// reason is `fsync` on btrfs under disk load, measured with p99 17.4 s and max 29.4 s: the binding of the socket of the
    /// model path in the session folder waits for the transaction of the file system, the longest piece in the state D
    /// (`wait_current_trans`) was 10022 ms with stand-ins that write no file, and under the fixed 10 s the start ended
    /// with 69 `lauf.modellweg_nicht_bereit` at start 138. Only this case sets the key.
    pub fn zweihundertsechsundfuenfzig_cloud_sitzungen_ohne_laeufer() {
        let mut w = Welt::neu();
        w.bereit_frist_ms = Some(60_000);
        let _ = w.cloud();
        w.verhalten("rangkern", "ohne_spur:bereit");
        w.verhalten("modellweg", "ohne_spur:bereit");
        // the harness ends at once with 0, quietly (the bwrap of the world writes a log line for every argument)
        datei(&w.bin.join("bwrap"), b"#!/bin/sh\nexit 0\n", 0o755);
        let extra = json!({
            "sitzungen": w.sitzungen.to_string_lossy(),
            "ziellisten": w.zustand.join("sitzungen").to_string_lossy(),
            "laufzeit": w.laufzeit.to_string_lossy(),
        });
        let programm = w.bin.join("werkbank-lauf");
        let d = Dienst::starten_mit(&w, &programm, &extra);
        let mut b = Betrachter::neu(&d.socket);
        for k in 1..=NUMMERN {
            let id =
                starten_cloud(&mut b, &w).unwrap_or_else(|g| panic!("start {k}: refused with {g}"));
            assert_eq!(id, format!("s-{k}"), "start {k}");
            let e = beendet(&mut b, &id);
            assert_eq!(e["code"], json!(0), "start {k}: {e}");
            // the messages of an ended session are not needed again; the list of the service grows with every session
            b.nachrichten.clear();
            b.zustaende.clear();
        }
        drop(b);
        drop(d);
        welt_leer(&w);
        // what the runner reads after the sessions: one target list for each cloud session of this run
        let vorher = ziellisten(&w);
        println!("target lists after the first run: {}", vorher.len());
        assert_eq!(vorher.len(), NUMMERN, "one list per session: {vorher:?}");
        // every session left its conversation (contract 1, "Ablage des Gesprächs"). The service does not check
        // `gespraeche/` when it hands out a number (contract 1, OPEN 35): after its restart `s-1` would meet the
        // conversation of the first `s-1` and end with `lauf.sitzung_belegt`. Until the service skips such numbers, the
        // test clears the conversations here, as the deletion of the sessions would.
        let gespraeche = std::fs::read_dir(&w.gespraeche).map_or(0, Iterator::count);
        assert_eq!(gespraeche, NUMMERN, "one conversation per session");
        std::fs::remove_dir_all(&w.gespraeche).expect("clear the conversations");
        // the service starts again; the count of numbers begins at s-1
        let d = Dienst::starten_mit(&w, &programm, &extra);
        let mut b = Betrachter::neu(&d.socket);
        let ergebnis = starten_cloud(&mut b, &w);
        println!("start {}: {ergebnis:?}", NUMMERN + 1);
        assert_eq!(
            ergebnis,
            Ok("s-1".to_owned()),
            "start {} after the restart",
            NUMMERN + 1
        );
        let e = beendet(&mut b, "s-1");
        assert_eq!(e["code"], json!(0), "{e}");
        drop(b);
        drop(d);
        welt_leer(&w);
    }

    /// The answer of stage 1 of the service to every valid request (contract `dienst`, section 18).
    const ABLEHNUNG: &str = "abgelehnt stelle_nicht_erreichbar\n";

    /// The answer of the holding process to a request while another is open.
    const OFFEN: &str = "abgelehnt anfordern_offen\n";

    /// The request line of the cases 5 and 6.
    const ANFORDERUNG: &[u8] = b"anfordern worker pi qwen3:8b medium\n";

    /// Runs the tool of the agent (`werkbank-lauf-kind --anfordern --an <socket> <fields>`, as inside the enclosure but at the host
    /// path of the socket) and returns its standard output, standard error and exit code. The upper halt is only against hanging.
    fn werkzeug_fragen(socket: &Path, felder: &[&str]) -> (String, String, Option<i32>) {
        let mut kind = std::process::Command::new(crate::gemeinsam::KIND)
            .args([lauf::anfordern::ANFORDERN, lauf::anfordern::AN])
            .arg(socket)
            .args(felder)
            .env_clear()
            .stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::piped())
            .stderr(std::process::Stdio::piped())
            .gesperrt_spawn()
            .expect("tool");
        let ende = Instant::now() + Duration::from_secs(30);
        let status = loop {
            if let Some(s) = kind.try_wait().expect("try_wait") {
                break s;
            }
            if Instant::now() >= ende {
                let _ = kind.kill();
                let _ = kind.wait();
                panic!("the tool did not end");
            }
            std::thread::sleep(Duration::from_millis(20));
        };
        let (mut aus, mut fehler) = (String::new(), String::new());
        kind.stdout
            .take()
            .expect("stdout")
            .read_to_string(&mut aus)
            .expect("stdout");
        kind.stderr
            .take()
            .expect("stderr")
            .read_to_string(&mut fehler)
            .expect("stderr");
        (aus, fehler, status.code())
    }

    /// Everything one connection to the holding process gets until the holding process closes it.
    fn bis_zum_ende(strom: &mut UnixStream) -> String {
        strom
            .set_read_timeout(Some(Duration::from_secs(30)))
            .expect("timeout");
        let mut antwort = Vec::new();
        strom
            .read_to_end(&mut antwort)
            .expect("the holding process closes the connection");
        String::from_utf8(antwort).expect("text")
    }

    /// A local session that runs: waits for the harness, so the report `laeuft` has gone to the service. Returns the identifier, the
    /// socket of the worker request at its host path and the content of the PID file of the harness.
    fn laufende_sitzung(b: &mut Betrachter, w: &Welt) -> (String, PathBuf, String) {
        let id = starten(b, w);
        let pid_datei = w.wurzel.join("harness.pid");
        let ende = Instant::now() + Duration::from_secs(60);
        while !pid_datei.exists() {
            assert!(Instant::now() < ende, "no harness of {id}");
            b.lesen(Duration::from_millis(50));
        }
        let e = b.eintrag(&id).expect("entry");
        assert_eq!(e["zustand"], "laeuft", "{e}");
        let socket = w.laufzeit.join(&id).join(lauf::ablauf::ANFORDERN_SOCKET);
        assert!(socket.exists(), "the socket of the worker request");
        let pid = std::fs::read_to_string(&pid_datei).expect("PID of the harness");
        (id, socket, pid)
    }

    /// What is left of the world after the requests: the one session still runs, no other session was made, and the harness is the
    /// one of before (nobody started a worker).
    fn kein_worker_gestartet(b: &mut Betrachter, w: &Welt, id: &str, pid: &str) {
        let liste = b.sitzungen();
        let ids: Vec<&str> = liste.iter().filter_map(|s| s["id"].as_str()).collect();
        assert_eq!(ids, [id], "no second session: {liste:?}");
        assert_eq!(liste[0]["zustand"], "laeuft", "{liste:?}");
        let jetzt = std::fs::read_to_string(w.wurzel.join("harness.pid")).expect("PID");
        assert_eq!(jetzt, pid, "the harness is the one of before");
    }

    /// Case 5 (Entscheid des Orchestrators, 28.11.2026): a worker request through the real service. After `laeuft` the tool of the agent
    /// sends one valid line over the socket of the session; the holding process passes it to the real service over the report
    /// connection. The agent gets exactly the answer `abgelehnt stelle_nicht_erreichbar` (exit code 1) and the service starts no worker.
    /// Then a second request while the first is open: two agents connect, the second line is on its connection before the first agent
    /// has sent its line, so the holding process reads the second while the first is open. The first gets the answer of the service,
    /// the second `abgelehnt anfordern_offen`, each exactly once. At last a request after both answers gets the answer of the service
    /// again: the holding process takes a new request once the open one is answered.
    pub fn eine_anforderung_wird_vom_dienst_abgelehnt_und_startet_keinen_worker() {
        let w = Welt::neu();
        let _ = w.lokal();
        schlafender_bwrap(&w);
        let d = Dienst::starten(&w, &w.bin.join("werkbank-lauf"));
        let mut b = Betrachter::neu(&d.socket);
        let (id, socket, pid) = laufende_sitzung(&mut b, &w);
        let felder = ["worker", "pi", "qwen3:8b", "medium"];
        let (aus, fehler, code) = werkzeug_fragen(&socket, &felder);
        assert_eq!(
            aus, ABLEHNUNG,
            "answer to the agent (standard error: {fehler:?})"
        );
        assert_eq!(fehler, "", "nothing on standard error");
        assert_eq!(code, Some(lauf::anfordern::KLIENT_ABGELEHNT));
        kein_worker_gestartet(&mut b, &w, &id, &pid);
        let mut erster = UnixStream::connect(&socket).expect("first agent");
        let mut zweiter = UnixStream::connect(&socket).expect("second agent");
        zweiter.write_all(ANFORDERUNG).expect("second line");
        // the holding process waits for the line of the first agent (up to its time of two seconds); the second is already there
        erster.write_all(ANFORDERUNG).expect("first line");
        assert_eq!(bis_zum_ende(&mut erster), ABLEHNUNG, "first agent");
        assert_eq!(bis_zum_ende(&mut zweiter), OFFEN, "second agent");
        let (aus, fehler, code) = werkzeug_fragen(&socket, &felder);
        assert_eq!(
            aus, ABLEHNUNG,
            "request after both answers (standard error: {fehler:?})"
        );
        assert_eq!(code, Some(lauf::anfordern::KLIENT_ABGELEHNT));
        kein_worker_gestartet(&mut b, &w, &id, &pid);
        drop(b);
        drop(d);
        welt_leer(&w);
    }

    /// Counter probe in the test: a `lauf` that does not know `--meldung` (its step 1 refuses the call, as step 1 of the version before
    /// `--meldung` refuses three arguments) does not start through the service. Case 1 fails, and the session ends with 64 and no
    /// reason (no connection, the code is the one of the child).
    pub fn gegenprobe_ein_lauf_ohne_meldung_startet_nicht() {
        let w = Welt::neu();
        let alt = w.wurzel.join("lauf-ohne-meldung");
        let skript = format!(
            "#!/bin/sh\nexec {} \"$@\" --ohne-meldung\n",
            w.bin.join("werkbank-lauf").display()
        );
        datei(&alt, skript.as_bytes(), 0o755);
        let ergebnis = start_gelingt(&w, &alt);
        let fehler = ergebnis.expect_err("a lauf without the option must not start");
        assert!(
            fehler.contains("\"code\":64") && !fehler.contains("\"grund\""),
            "{fehler}"
        );
        welt_leer(&w);
    }

    // The receipt of the line of a fault (contract `dienst`, section 18, addendum of 11.12.2026; contract 1, "Zeile bei einem
    // Scheitern"). Two places wait for it: the program itself when the fault comes before the holding process exists (case A), and
    // the holding process when it comes after (case B). Both wait at most `QUITTUNG_FRIST` and end with the same code.

    /// The longest the receipt may take when the service gives it: half of the time limit. The line of a fault is answered in the turn
    /// the service reads it; the measured values are far below.
    const QUITTUNG_RASCH: Duration = Duration::from_millis(2_500);

    /// A `bwrap` that passes the test run of the profile and then takes away its own execute bit: the `exec` of the trampoline into it
    /// fails (`69 lauf.harness_fehlt`, written by the trampoline through the holding process, so case B).
    fn verschwindender_bwrap(w: &Welt) {
        let skript = "#!/bin/sh\nfor a in \"$@\"; do last=\"$a\"; done\nif [ \"$last\" = --list-models ]; then echo \"wb-gate: geladen $(head -c 32 /dev/fd/8)\" >&2; exit 0; fi\nif [ \"$last\" = /usr/bin/true ]; then chmod a-x \"$0\"; exit 0; fi\nexit 42\n";
        datei(&w.bin.join("bwrap"), skript.as_bytes(), 0o755);
    }

    /// What a [`Gegenstelle`] saw: the bytes of the connection, the moment the first valid line was complete, and the moment the
    /// connection ended.
    struct Messung {
        daten: Vec<u8>,
        zeile_um: Instant,
        ende_um: Instant,
    }

    impl Messung {
        /// How long the other side of the connection waited after the line before it closed.
        fn wartezeit(&self) -> Duration {
            self.ende_um.saturating_duration_since(self.zeile_um)
        }
    }

    /// A service of the test for the control runs: one connection on `m.sock` in the root of the world; it reads the line and, when
    /// `quittieren` is set, gives the receipt of the contract, otherwise it reads and stays silent. It measures the time from the
    /// complete line to the end of the connection, which is the time the program or the holding process waited.
    struct Gegenstelle {
        faden: std::thread::JoinHandle<Option<Messung>>,
        pfad: PathBuf,
    }

    impl Gegenstelle {
        fn neu(w: &Welt, quittieren: bool) -> Gegenstelle {
            let pfad = w.wurzel.join("m.sock");
            let hoerer = std::os::unix::net::UnixListener::bind(&pfad).expect("bind");
            hoerer.set_nonblocking(true).expect("nonblocking");
            let faden = std::thread::spawn(move || {
                let ende = Instant::now() + Duration::from_secs(60);
                let mut s = loop {
                    match hoerer.accept() {
                        Ok((s, _)) => break s,
                        Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                            if Instant::now() >= ende {
                                return None;
                            }
                            std::thread::sleep(Duration::from_millis(5));
                        }
                        Err(_) => return None,
                    }
                };
                s.set_nonblocking(false).ok()?;
                s.set_read_timeout(Some(Duration::from_secs(60))).ok()?;
                let mut daten = Vec::new();
                let mut puffer = [0_u8; 256];
                let mut zeile_um = None;
                loop {
                    match s.read(&mut puffer) {
                        Ok(0) => break,
                        Ok(n) => {
                            daten.extend_from_slice(&puffer[..n]);
                            if zeile_um.is_none() && lauf::meldezeile::zeile_gut(&daten) {
                                zeile_um = Some(Instant::now());
                                if quittieren {
                                    let _ = s.write_all(lauf::meldezeile::QUITTUNG);
                                }
                            }
                        }
                        Err(e) if e.kind() == std::io::ErrorKind::Interrupted => {}
                        Err(_) => return None,
                    }
                }
                Some(Messung {
                    daten,
                    zeile_um: zeile_um?,
                    ende_um: Instant::now(),
                })
            });
            Gegenstelle { faden, pfad }
        }

        /// The arguments of the program with this service as the report.
        fn args(&self, start: &[String]) -> Vec<String> {
            let mut a = vec![
                "--meldung".to_owned(),
                self.pfad.to_string_lossy().into_owned(),
            ];
            a.extend_from_slice(start);
            a
        }

        fn messung(self) -> Messung {
            self.faden
                .join()
                .expect("thread")
                .expect("a complete line and the end of the connection")
        }
    }

    /// The moments of a case with the real service: the time from `Starten` to the end of the session, and, for case B, how long
    /// the holding process lived after the session had ended.
    struct Dienstmessung {
        bis_beendet: Duration,
        halter_danach: Duration,
        eintrag: Value,
    }

    /// Case A with the real service: the start file loses its mode right before `werkbank-lauf` runs (the wrapper keeps the PID, so the
    /// service still sees its child on the connection), so step 2 refuses with `66 lauf.datei_modus`; no holding process exists yet and
    /// the program itself waits for the receipt.
    fn dienst_fall_a() -> Dienstmessung {
        let w = Welt::neu();
        let _ = w.lokal();
        schlafender_bwrap(&w);
        let huelle = w.wurzel.join("lauf-ohne-modus");
        let skript = format!(
            "#!/bin/sh\nfor a in \"$@\"; do last=\"$a\"; done\nchmod 0644 \"$last\"\nexec {} \"$@\"\n",
            w.bin.join("werkbank-lauf").display()
        );
        datei(&huelle, skript.as_bytes(), 0o755);
        let d = Dienst::starten(&w, &huelle);
        let mut b = Betrachter::neu(&d.socket);
        let anfang = Instant::now();
        let id = starten(&mut b, &w);
        let e = beendet(&mut b, &id);
        let bis_beendet = anfang.elapsed();
        drop(b);
        drop(d);
        welt_leer(&w);
        Dienstmessung {
            bis_beendet,
            halter_danach: Duration::ZERO,
            eintrag: e,
        }
    }

    /// Case B with the real service: the `exec` of the starter fails after the hand-over, so the trampoline writes the line, the holding
    /// process passes it on and waits for the receipt, and the program itself ends at once with 69.
    fn dienst_fall_b() -> Dienstmessung {
        let w = Welt::neu();
        let _ = w.lokal();
        verschwindender_bwrap(&w);
        let d = Dienst::starten(&w, &w.bin.join("werkbank-lauf"));
        let mut b = Betrachter::neu(&d.socket);
        let anfang = Instant::now();
        let id = starten(&mut b, &w);
        let e = beendet(&mut b, &id);
        let bis_beendet = anfang.elapsed();
        // the session has ended: the holding process may still wait for its receipt
        let danach = Instant::now();
        let ende = danach + Duration::from_millis(HAENGESPERRE_MS);
        while prozesse_unter(&w.wurzel)
            .iter()
            .any(|p| p.befehl.contains(" --halteprozess "))
        {
            assert!(Instant::now() < ende, "the holding process did not end");
            std::thread::sleep(Duration::from_millis(5));
        }
        let halter_danach = danach.elapsed();
        drop(b);
        drop(d);
        welt_leer(&w);
        Dienstmessung {
            bis_beendet,
            halter_danach,
            eintrag: e,
        }
    }

    /// Case A and B with a service of the test: runs the real `werkbank-lauf` of the world against `stelle` and returns what it did.
    /// `fall` is `"a"` or `"b"`; the exit code and the line on standard error are checked here.
    fn gegenstelle_fall(fall: &str, quittieren: bool) -> Messung {
        let w = Welt::neu();
        let (code, grund) = if fall == "a" {
            (66, "lauf.datei_modus")
        } else {
            (69, "lauf.harness_fehlt")
        };
        let start = w.lokal();
        if fall == "a" {
            std::fs::set_permissions(w.startdatei(), std::fs::Permissions::from_mode(0o644))
                .expect("mode");
        } else {
            verschwindender_bwrap(&w);
        }
        let stelle = Gegenstelle::neu(&w, quittieren);
        let ergebnis = w.lauf(&stelle.args(&start), &[]);
        assert_eq!(ergebnis.exit(), Some(code), "{fall}: the same code");
        assert!(
            ergebnis.stderr().starts_with(&format!("{grund}: ")),
            "{fall}: {}",
            ergebnis.stderr()
        );
        let m = stelle.messung();
        assert_eq!(
            String::from_utf8_lossy(&m.daten),
            format!("{code} {grund}\n"),
            "{fall}: exactly the line"
        );
        welt_leer(&w);
        m
    }

    /// Case 6 (a, b): a fault before the holding process. The real service reads the line `66 lauf.datei_modus`, assigns it to the
    /// start (the entry of the session in the list), and gives the receipt; the program ends with 66 well before the time limit. The time
    /// is measured from `Starten` to the end of the session, so it is an upper bound of the wait: the start itself is in it.
    pub fn fall_a_mit_dienst_quittung_vor_der_frist() {
        let m = dienst_fall_a();
        println!(
            "messung A, echter Dienst: Starten bis beendet {:?}",
            m.bis_beendet
        );
        assert_eq!(m.eintrag["code"], json!(66), "{}", m.eintrag);
        assert_eq!(
            m.eintrag["grund"],
            json!("lauf.datei_modus"),
            "{}",
            m.eintrag
        );
        assert!(
            m.bis_beendet < lauf::meldezeile::QUITTUNG_FRIST,
            "with the receipt the program does not wait for the time limit: {:?}",
            m.bis_beendet
        );
    }

    /// Case 7 (a, b): a fault after the hand-over. The real service reads `69 lauf.harness_fehlt`, assigns it to the start, and gives the
    /// receipt; the session ends before the time limit (the service takes the end of the session from the end of the connection, which
    /// the holding process closes after the receipt), and the holding process is gone right after it.
    ///
    /// The time from `Starten` to the end of the session is not only the wait for the receipt: the service is one thread, and each
    /// of its turns on the way (the start, the entry of the session, the end of the session) writes its state with `fsync`. Measured
    /// on a Linux test machine with a btrfs disk under disk load (24 loops of small files with `fsync`, 4 loops of 512 MiB with
    /// `fsync`, 8 compute loops, the three other test programs of the package in a loop): in 80 runs 12 took 5.0 s or more, the
    /// longest 12.85 s, and in each of these 12 runs a probe on the same disk (a file made, written and synced every 20 ms) saw a
    /// single `fsync` of 1.7 s to 3.3 s. The times of the 80 runs reach from 0.2 s to 12.85 s, and the sorted times show no gap
    /// and no cluster at the time limit (4.8 s, 5.0 s, 5.3 s, 5.5 s, 5.8 s), which a wait that ends at the time limit would make; the
    /// time of a run is about 1 s plus two to four times the slowest `fsync`. Without load the run takes 0.15 s. So a stalled disk
    /// makes the run slow, and a missing receipt is not the cause.
    ///
    /// A fixed limit would measure the disk. The claim stays: with the receipt the session ends before the time limit, without it
    /// never does (case 8). So the case may be run again while the probe has seen a slow disk, and at least one run must end before
    /// the time limit with the holding process gone at once. A run that is slow while the disk was not slow fails at once: that
    /// is a wait that the receipt did not end. Without the receipt every run takes the time limit or more, so all runs fail.
    pub fn fall_b_mit_dienst_quittung_halter_endet_rasch() {
        /// How often the case is run at most while the disk of the probe was slow in each run before.
        const VERSUCHE: usize = 5;
        /// The `fsync` of the probe that counts as a slow disk; the slowest `fsync` in the runs above the time limit was 1.7 s.
        const PLATTE_LANGSAM: Duration = Duration::from_millis(500);

        /// A thread that makes, writes and syncs a file on the disk of the world every 20 ms and keeps the longest time of it.
        struct Plattensonde {
            aus: std::sync::Arc<std::sync::atomic::AtomicBool>,
            faden: Option<std::thread::JoinHandle<Duration>>,
            ordner: PathBuf,
        }
        impl Plattensonde {
            fn starten() -> Plattensonde {
                use std::sync::atomic::{AtomicBool, Ordering};
                // the folder of the worlds (`Welt::neu`), so it is the same disk
                let heim = std::env::var_os("HOME")
                    .map_or_else(|| PathBuf::from("/var/tmp"), PathBuf::from);
                let ordner = heim
                    .join(".cache")
                    .join(format!("wbl-sonde-{}", std::process::id()));
                std::fs::create_dir_all(&ordner).expect("folder of the probe");
                let aus = std::sync::Arc::new(AtomicBool::new(false));
                let (aus_faden, datei_pfad) = (aus.clone(), ordner.join("sonde"));
                let faden = std::thread::spawn(move || {
                    let mut laengste = Duration::ZERO;
                    while !aus_faden.load(Ordering::SeqCst) {
                        let anfang = Instant::now();
                        let datei = std::fs::File::create(&datei_pfad).expect("file of the probe");
                        (&datei).write_all(b"x").expect("write of the probe");
                        datei.sync_all().expect("fsync of the probe");
                        laengste = laengste.max(anfang.elapsed());
                        std::thread::sleep(Duration::from_millis(20));
                    }
                    laengste
                });
                Plattensonde {
                    aus,
                    faden: Some(faden),
                    ordner,
                }
            }

            /// Ends the probe and returns the longest `fsync` it saw.
            fn beenden(mut self) -> Duration {
                self.aus.store(true, std::sync::atomic::Ordering::SeqCst);
                self.faden
                    .take()
                    .map_or(Duration::ZERO, |f| f.join().expect("thread of the probe"))
            }
        }
        impl Drop for Plattensonde {
            fn drop(&mut self) {
                // also on a panic of the case: the thread ends and the folder goes
                self.aus.store(true, std::sync::atomic::Ordering::SeqCst);
                if let Some(f) = self.faden.take() {
                    let _ = f.join();
                }
                let _ = std::fs::remove_dir_all(&self.ordner);
            }
        }

        let mut versuche = Vec::new();
        for nr in 1..=VERSUCHE {
            let sonde = Plattensonde::starten();
            let m = dienst_fall_b();
            let platte = sonde.beenden();
            println!(
                "messung B, echter Dienst, Versuch {nr}: Starten bis beendet {:?}, Halter danach {:?}, longest fsync of the probe {platte:?}",
                m.bis_beendet, m.halter_danach
            );
            // what does not depend on the time is checked in every run
            assert_eq!(m.eintrag["code"], json!(69), "{}", m.eintrag);
            assert_eq!(
                m.eintrag["grund"],
                json!("lauf.harness_fehlt"),
                "{}",
                m.eintrag
            );
            // Measured with a service that gives no receipt: the session ends only when the holding process has closed the
            // connection, so the end of the session comes after the time limit and `halter_danach` is near zero. The first
            // check is the one that sees the missing receipt.
            let rasch_beendet = m.bis_beendet < lauf::meldezeile::QUITTUNG_FRIST;
            let rasch_halter = m.halter_danach < QUITTUNG_RASCH;
            if rasch_beendet && rasch_halter {
                return;
            }
            assert!(
                platte >= PLATTE_LANGSAM,
                "with the receipt the session ends before the time limit and the holding process is gone at once, and the disk was not slow ({platte:?}): \
                 start to end {:?} (limit {:?}), holding process after the end {:?} (limit {QUITTUNG_RASCH:?})",
                m.bis_beendet,
                lauf::meldezeile::QUITTUNG_FRIST,
                m.halter_danach
            );
            versuche.push((m.bis_beendet, m.halter_danach, platte));
        }
        panic!(
            "no run of {VERSUCHE} ended before the time limit with the holding process gone at once, though the disk was slow in each \
             (start to end, holding process after the end, longest fsync): {versuche:?}"
        );
    }

    /// Case 8 (c): the same faults against a service that reads the line and stays silent. The program (A) and the holding process (B)
    /// wait for the time limit, then end with the same code as with the receipt. Both are measured from the complete line to the end of
    /// the connection.
    pub fn gegenprobe_ohne_quittung_wartet_die_frist_ab() {
        for fall in ["a", "b"] {
            let m = gegenstelle_fall(fall, false);
            println!(
                "messung {fall}, stumme Gegenstelle: Zeile bis Ende der Verbindung {:?}",
                m.wartezeit()
            );
            // the wait starts after the write of the line and the test reads the line a moment later
            assert!(
                m.wartezeit() + Duration::from_millis(500) >= lauf::meldezeile::QUITTUNG_FRIST,
                "{fall}: without a receipt the wait lasts the time limit: {:?}",
                m.wartezeit()
            );
            assert!(
                m.wartezeit() < lauf::meldezeile::QUITTUNG_FRIST + Duration::from_secs(10),
                "{fall}: and not much longer: {:?}",
                m.wartezeit()
            );
        }
    }

    /// Case 9: the control of the control. The same service of the test with the receipt ends the wait at once, so case 8 measures the
    /// receipt and not the speed of the machine.
    pub fn kontrolle_gegenstelle_mit_quittung_endet_rasch() {
        for fall in ["a", "b"] {
            let m = gegenstelle_fall(fall, true);
            println!(
                "messung {fall}, quittierende Gegenstelle: Zeile bis Ende der Verbindung {:?}",
                m.wartezeit()
            );
            assert!(
                m.wartezeit() < QUITTUNG_RASCH,
                "{fall}: with the receipt the wait ends at once: {:?}",
                m.wartezeit()
            );
        }
    }
}

#[cfg(all(feature = "pruefbau", target_os = "linux"))]
fn main() {
    let args: Vec<std::ffi::OsString> = std::env::args_os().skip(1).collect();
    // the cover of the service: `wb-dienst --exec ...`
    if args.first().is_some_and(|a| a == "--exec") {
        std::process::exit(dienst::programm(&args));
    }
    // the service as a process of its own: `--dienst <start file>`
    if args.first().is_some_and(|a| a == "--dienst") {
        std::process::exit(dienst::programm(&args[1..]));
    }
    let faelle: [(&str, fn()); 14] = [
        (
            "ende_normal_hinterlaesst_nichts",
            kreuz::ende_normal_hinterlaesst_nichts,
        ),
        (
            "hartes_ende_von_lauf_hinterlaesst_nichts",
            kreuz::hartes_ende_von_lauf_hinterlaesst_nichts,
        ),
        (
            "hartes_ende_des_dienstes_hinterlaesst_keinen_prozess",
            kreuz::hartes_ende_des_dienstes_hinterlaesst_keinen_prozess,
        ),
        (
            "kontrolle_die_pruefung_sieht_einen_uebrig_gebliebenen_prozess",
            kreuz::kontrolle_die_pruefung_sieht_einen_uebrig_gebliebenen_prozess,
        ),
        (
            "ende_des_dienstes_mit_sigterm_hinterlaesst_nichts",
            kreuz::ende_des_dienstes_mit_sigterm_hinterlaesst_nichts,
        ),
        (
            "fall_a_mit_dienst_quittung_vor_der_frist",
            kreuz::fall_a_mit_dienst_quittung_vor_der_frist,
        ),
        (
            "fall_b_mit_dienst_quittung_halter_endet_rasch",
            kreuz::fall_b_mit_dienst_quittung_halter_endet_rasch,
        ),
        (
            "gegenprobe_ohne_quittung_wartet_die_frist_ab",
            kreuz::gegenprobe_ohne_quittung_wartet_die_frist_ab,
        ),
        (
            "kontrolle_gegenstelle_mit_quittung_endet_rasch",
            kreuz::kontrolle_gegenstelle_mit_quittung_endet_rasch,
        ),
        ("der_start_gelingt", kreuz::der_start_gelingt),
        (
            "ein_fehler_vor_dem_starter_kommt_als_code_und_grund_an",
            kreuz::ein_fehler_vor_dem_starter_kommt_als_code_und_grund_an,
        ),
        (
            "gegenprobe_ein_lauf_ohne_meldung_startet_nicht",
            kreuz::gegenprobe_ein_lauf_ohne_meldung_startet_nicht,
        ),
        (
            "zweihundertsechsundfuenfzig_cloud_sitzungen_ohne_laeufer",
            kreuz::zweihundertsechsundfuenfzig_cloud_sitzungen_ohne_laeufer,
        ),
        (
            "eine_anforderung_wird_vom_dienst_abgelehnt_und_startet_keinen_worker",
            kreuz::eine_anforderung_wird_vom_dienst_abgelehnt_und_startet_keinen_worker,
        ),
    ];
    let filter: Vec<String> = args
        .iter()
        .map(|a| a.to_string_lossy().into_owned())
        .filter(|a| !a.starts_with('-'))
        .collect();
    let mut gut = 0;
    let mut rot = Vec::new();
    for (name, fall) in faelle {
        if !filter.is_empty() && !filter.iter().any(|f| name.contains(f.as_str())) {
            continue;
        }
        if std::panic::catch_unwind(fall).is_ok() {
            println!("test {name} ... ok");
            gut += 1;
        } else {
            println!("test {name} ... FAILED");
            rot.push(name);
        }
    }
    println!(
        "test result: {}. {gut} passed; {} failed; 0 ignored; 0 measured; 0 filtered out",
        if rot.is_empty() { "ok" } else { "FAILED" },
        rot.len()
    );
    if !rot.is_empty() {
        std::process::exit(101);
    }
}

#[cfg(not(all(feature = "pruefbau", target_os = "linux")))]
fn main() {}
