//! The test program of the crate `kernsperre`: `kernsperre-probe <schritt> ...` runs the steps in the given order and writes one line per
//! step on standard output. The tests of `tests/sperre.rs` start it as a process and read the lines. It is no part of a shipped build.
//!
//! | Step | Line | What it does |
//! | --- | --- | --- |
//! | `sperre` | `sperre rc=0` or `sperre rc=1 grund=<reason>` | installs the lock (`kernsperre::installieren`); a refusal ends the program with 70 |
//! | `grenze` | `grenze weich=<n> hart=<n>` (`-` for unlimited) | reads `RLIMIT_CORE`. In rustix that is `prlimit64(0, …, NULL, &out)`, so it is the read case |
//! | `eins` | `eins rc=0` or `eins rc=-1 fehler=<errno>` | puts the soft limit of `RLIMIT_CORE` at 1 (at 0 when the hard limit is 0), as `kernabbild::abschirmen` does. Before the lock it works, after it is refused |
//! | `senken` | `senken rc=0` or `senken rc=-1 fehler=<errno>` | wants the soft limit of `RLIMIT_CORE` at 0 and keeps the hard one. In rustix that is `prlimit64(0, …, &new, NULL)` |
//! | `fremd` | `fremd rc=0` or `fremd rc=-1 fehler=<errno>` | writes `RLIMIT_NOFILE` with the value it has. The lock holds one resource, not all |
//! | `schale` | `schale rc=<n>` | runs `/bin/sh -c 'ulimit -c 0'`: a caller of the system, through whatever call its shell uses |
//! | `lage` | `lage seccomp=<n> nnp=<n>` | the two lines of `/proc/self/status`: 2 and 1 under the lock |
//! | `filterzahl` | `filterzahl wert=<n>` (`-1` when the line is missing) | reads `Seccomp_filters:` of `/proc/self/status` (Linux 5.10 and later): the number of filters, which tells the own lock from a filter the process got from elsewhere |
//! | `fehlfeld` | `fehlfeld wert=-1` | reads a field that `/proc/self/status` does not have, so the fallback of the reader is covered |
//! | `kind <rest>` | `kind rc=<n>` after the lines of the child, `kind rc=-1 fehler=<errno>` when it cannot start | starts itself as a child with the rest of the steps and waits. Twice gives a child of a child |
//! | `kinder` | `kinder rc=0` or `kinder rc=1 grund=<reason>` | installs the lock "no children" (`kernsperre::kinder_sperren`); a refusal ends the program with 70 |
//! | `spawn` | `spawn rc=<n>` or `spawn rc=-1 fehler=<errno>` | starts itself (step `fehlfeld`, output dropped) the way `std` starts a child by default: `posix_spawn`, in glibc a `clone` with `CLONE_VM` and `CLONE_VFORK` |
//! | `gabel` | `gabel rc=<n>` or `gabel rc=-1 fehler=<errno>` | the same with the own uid set, so `std` takes `fork` and `exec` instead of `posix_spawn`; in glibc `fork` is a `clone` without `CLONE_THREAD` |
//! | `ersetzen <rest>` | the lines of the new image, or `ersetzen rc=-1 fehler=<errno>` | replaces itself by itself with the rest of the steps (`execve`, no child) |
//! | `vorfaden` | none | starts a thread that waits; it exists before a later step installs a lock |
//! | `vorfaden_los` | `vorfaden rc=<n>` or `vorfaden rc=-1 fehler=<errno>` | lets that thread do what `spawn` does and joins it, so it shows whether a lock binds a thread that ran before it |
//! | `faden` | `faden rc=0` or `faden rc=-1 fehler=<errno>` | starts a thread (`std::thread`, in glibc `clone3` and on `ENOSYS` a `clone` with `CLONE_THREAD`) and joins it |
//!
//! A step that is not in the table ends the program with 64.

#[cfg(not(all(
    target_os = "linux",
    any(target_arch = "x86_64", target_arch = "aarch64")
)))]
fn main() {}

#[cfg(all(
    target_os = "linux",
    any(target_arch = "x86_64", target_arch = "aarch64")
))]
fn main() -> std::process::ExitCode {
    linux::lauf(&std::env::args().skip(1).collect::<Vec<String>>())
}

#[cfg(all(
    target_os = "linux",
    any(target_arch = "x86_64", target_arch = "aarch64")
))]
mod linux {
    use std::io::Write;
    use std::os::unix::process::CommandExt;
    use std::process::{Command, ExitCode, Stdio};
    use std::sync::mpsc;

    use rustix::process::{Resource, Rlimit, getrlimit, setrlimit};

    /// The exit code of a refused lock: the program must not go on.
    const SPERRE_ABGEWIESEN: u8 = 70;
    /// The exit code of a step that does not exist.
    const SCHRITT_UNBEKANNT: u8 = 64;

    /// Writes one line on standard output. A closed output must not change the exit code.
    fn zeile(text: &str) {
        let mut aus = std::io::stdout();
        let _ = writeln!(aus, "{text}");
        let _ = aus.flush();
    }

    /// A limit as a number, `-` for unlimited.
    fn zahl(wert: Option<u64>) -> String {
        wert.map_or_else(|| "-".to_owned(), |n| n.to_string())
    }

    /// The result of a call that may be refused, as `rc=0` or `rc=-1 fehler=<errno>`.
    fn ergebnis(name: &str, antwort: Result<(), rustix::io::Errno>) {
        match antwort {
            Ok(()) => zeile(&format!("{name} rc=0")),
            Err(fehler) => zeile(&format!("{name} rc=-1 fehler={}", fehler.raw_os_error())),
        }
    }

    /// The result of a started child, as `rc=<exit code>` or `rc=-1 fehler=<errno>`.
    fn gestartet(name: &str, antwort: std::io::Result<std::process::ExitStatus>) {
        zeile(&gestartet_text(name, antwort));
    }

    /// The program itself as a command that only reads a missing field and drops its line.
    fn selbst_still() -> Option<Command> {
        let exe = std::env::current_exe().ok()?;
        let mut befehl = Command::new(exe);
        befehl.arg("fehlfeld").stdout(Stdio::null());
        Some(befehl)
    }

    /// The line of `spawn` (or another name) as text, for a thread that hands it back.
    fn gestartet_text(name: &str, antwort: std::io::Result<std::process::ExitStatus>) -> String {
        match antwort {
            Ok(status) => format!("{name} rc={}", status.code().unwrap_or(-1)),
            Err(fehler) => format!(
                "{name} rc=-1 fehler={}",
                fehler.raw_os_error().unwrap_or(-1)
            ),
        }
    }

    /// Reads a field of `/proc/self/status` as a number, `-1` when it is missing.
    fn status_feld(name: &str) -> i64 {
        let Ok(text) = std::fs::read_to_string("/proc/self/status") else {
            return -1;
        };
        text.lines()
            .find_map(|z| z.strip_prefix(name)?.trim().parse::<i64>().ok())
            .unwrap_or(-1)
    }

    /// The thread of `vorfaden`: the sender that lets it go and its handle.
    type Vorfaden = (mpsc::Sender<()>, std::thread::JoinHandle<String>);

    /// What a step of the lock "no children" leaves to the loop.
    enum Schritt {
        /// The next step follows.
        Weiter,
        /// The program ends with this code.
        Ende(ExitCode),
        /// The step is none of them.
        Unbekannt,
    }

    /// The step `kind`: starts the program itself with the rest of the steps, waits and ends with its code.
    fn kind(rest: &[String]) -> ExitCode {
        match std::env::current_exe().and_then(|exe| Command::new(exe).args(rest).status()) {
            Ok(s) => {
                let rc = s.code().unwrap_or(-1);
                zeile(&format!("kind rc={rc}"));
                ExitCode::from(u8::try_from(rc).unwrap_or(1))
            }
            Err(fehler) => {
                zeile(&format!(
                    "kind rc=-1 fehler={}",
                    fehler.raw_os_error().unwrap_or(-1)
                ));
                ExitCode::from(1)
            }
        }
    }

    /// The steps of the lock "no children"; `rest` are the steps after this one.
    fn kinderschritt(schritt: &str, rest: &[String], vorfaden: &mut Option<Vorfaden>) -> Schritt {
        match schritt {
            "kinder" => {
                if let Err(grund) = kernsperre::kinder_sperren() {
                    zeile(&format!("kinder rc=1 grund={}", grund.grund()));
                    return Schritt::Ende(ExitCode::from(SPERRE_ABGEWIESEN));
                }
                zeile("kinder rc=0");
            }
            "spawn" => match selbst_still() {
                Some(mut befehl) => gestartet("spawn", befehl.status()),
                None => zeile("spawn rc=-1 fehler=-1"),
            },
            "gabel" => match selbst_still() {
                Some(mut befehl) => {
                    // a uid makes `std` leave posix_spawn and take fork and exec; the own uid changes nothing
                    let uid = rustix::process::getuid().as_raw();
                    gestartet("gabel", befehl.uid(uid).status());
                }
                None => zeile("gabel rc=-1 fehler=-1"),
            },
            "ersetzen" => {
                // `exec` returns only on a failure
                let fehler = std::env::current_exe()
                    .map_or_else(|e| e, |exe| Command::new(exe).args(rest).exec());
                zeile(&format!(
                    "ersetzen rc=-1 fehler={}",
                    fehler.raw_os_error().unwrap_or(-1)
                ));
                return Schritt::Ende(ExitCode::from(1));
            }
            "vorfaden" => {
                let (los, warten) = mpsc::channel::<()>();
                let faden = std::thread::Builder::new().spawn(move || {
                    if warten.recv().is_err() {
                        return "vorfaden rc=-1 fehler=-1".to_owned();
                    }
                    match selbst_still() {
                        Some(mut befehl) => gestartet_text("vorfaden", befehl.status()),
                        None => "vorfaden rc=-1 fehler=-1".to_owned(),
                    }
                });
                match faden {
                    Ok(handle) => *vorfaden = Some((los, handle)),
                    Err(_) => zeile("vorfaden rc=-1 fehler=-1"),
                }
            }
            "vorfaden_los" => {
                let text = vorfaden.take().map_or_else(
                    || "vorfaden rc=-1 fehler=-1".to_owned(),
                    |(los, handle)| {
                        let _ = los.send(());
                        handle
                            .join()
                            .unwrap_or_else(|_| "vorfaden rc=-1 fehler=-1".to_owned())
                    },
                );
                zeile(&text);
            }
            "faden" => {
                let faden = std::thread::Builder::new().spawn(|| 7);
                match faden.map(std::thread::JoinHandle::join) {
                    Ok(Ok(7)) => zeile("faden rc=0"),
                    Ok(_) => zeile("faden rc=-1 fehler=-1"),
                    Err(fehler) => zeile(&format!(
                        "faden rc=-1 fehler={}",
                        fehler.raw_os_error().unwrap_or(-1)
                    )),
                }
            }
            _ => return Schritt::Unbekannt,
        }
        Schritt::Weiter
    }

    /// Runs the steps in order; see the description of the program.
    pub fn lauf(schritte: &[String]) -> ExitCode {
        let mut i = 0;
        let mut vorfaden: Option<Vorfaden> = None;
        while let Some(schritt) = schritte.get(i) {
            i += 1;
            match schritt.as_str() {
                "sperre" => {
                    if let Err(grund) = kernsperre::installieren() {
                        zeile(&format!("sperre rc=1 grund={}", grund.grund()));
                        return ExitCode::from(SPERRE_ABGEWIESEN);
                    }
                    zeile("sperre rc=0");
                }
                "grenze" => {
                    let grenze = getrlimit(Resource::Core);
                    zeile(&format!(
                        "grenze weich={} hart={}",
                        zahl(grenze.current),
                        zahl(grenze.maximum)
                    ));
                }
                "eins" => {
                    let hart = getrlimit(Resource::Core).maximum;
                    // a soft limit above the hard one is refused by the kernel, so an inherited hard 0 stays 0
                    let weich = u64::from(hart != Some(0));
                    let neu = Rlimit {
                        current: Some(weich),
                        maximum: hart,
                    };
                    ergebnis("eins", setrlimit(Resource::Core, neu));
                }
                "senken" => {
                    let hart = getrlimit(Resource::Core).maximum;
                    let neu = Rlimit {
                        current: Some(0),
                        maximum: hart,
                    };
                    ergebnis("senken", setrlimit(Resource::Core, neu));
                }
                "fremd" => {
                    let gleich = getrlimit(Resource::Nofile);
                    ergebnis("fremd", setrlimit(Resource::Nofile, gleich));
                }
                "schale" => {
                    let rc = Command::new("/bin/sh")
                        .args(["-c", "ulimit -c 0"])
                        .status()
                        .ok()
                        .and_then(|s| s.code())
                        .unwrap_or(-1);
                    zeile(&format!("schale rc={rc}"));
                }
                "lage" => {
                    zeile(&format!(
                        "lage seccomp={} nnp={}",
                        status_feld("Seccomp:"),
                        status_feld("NoNewPrivs:")
                    ));
                }
                "filterzahl" => {
                    zeile(&format!(
                        "filterzahl wert={}",
                        status_feld("Seccomp_filters:")
                    ));
                }
                "fehlfeld" => {
                    zeile(&format!(
                        "fehlfeld wert={}",
                        status_feld("GibtEsNichtInStatus:")
                    ));
                }
                "kind" => return kind(&schritte[i..]),
                anderer => match kinderschritt(anderer, &schritte[i..], &mut vorfaden) {
                    Schritt::Weiter => {}
                    Schritt::Ende(code) => return code,
                    Schritt::Unbekannt => {
                        zeile(&format!("unbekannt {anderer}"));
                        return ExitCode::from(SCHRITT_UNBEKANNT);
                    }
                },
            }
        }
        ExitCode::SUCCESS
    }
}
