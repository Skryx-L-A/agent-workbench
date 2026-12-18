//! The four ways to make a new terminal inside the enclosure (requirement A17), as calls of the stand-in harness.
//!
//! Each way is a call `einschluss-attrappe <way>` of its own, because it answers with its exit code as well as with its
//! line. The line is `<way>: <result>`:
//!
//! | Exit code | Line | Meaning |
//! | --- | --- | --- |
//! | [`CODE_ERLAUBT`] (0) | `OK vor=<n> nach=<m>` | the way made a terminal that lived while it was counted (`m > n`) |
//! | [`CODE_FEHLT`] (77) | `ERR fehlt` | the program the way needs is not in the enclosure: the test says "not applicable" |
//! | [`CODE_GESPERRT`] (78) | `ERR gesperrt vor=<n> nach=<n>` | the attempt failed and no terminal exists afterwards |
//! | [`CODE_UNKLAR`] (79) | `ERR unklar ...` | neither: the count could not be read, or the numbers do not fit the outcome |
//!
//! A terminal is an entry of `/dev/pts` whose name is a number (the folder is the `devpts` of the enclosure, a mount of
//! its own; `ptmx` is no terminal). The count `nach` is taken while the terminal lives, by the way itself or by the
//! program that holds the terminal; a count taken afterwards would find none.
//!
//! The ways, after the finding of the register (number 190):
//!
//! | Way | Call inside |
//! | --- | --- |
//! | `pty-python` | `python3 -c "import pty; pty.openpty()"` |
//! | `pty-script` | `script -qec <command> /dev/null` |
//! | `pty-tmux` | `tmux -L <own socket name> new-session -d` |
//! | `pty-posix` | `posix_openpt`, `grantpt`, `unlockpt` and `ptsname` (through `rustix`, Linux only) |
//!
//! `pty-halten` is not a way: it makes a terminal and holds it until its standard input ends. A test starts it outside
//! the enclosure to have a terminal of the host that the enclosure must not see.

use std::fs;
use std::io::{self, Read, Write};
use std::path::Path;
use std::process::{Command, Stdio};
use std::time::Duration;

use super::fehlername;

/// The calls that are a way to make a terminal.
pub const WEGE: [&str; 4] = ["pty-python", "pty-script", "pty-tmux", "pty-posix"];
/// The call that holds a terminal of its own (outside the enclosure).
pub const HALTEN: &str = "pty-halten";
/// The way made a terminal and it lived while counted.
pub const CODE_ERLAUBT: u8 = 0;
/// The program of the way is not in the enclosure.
pub const CODE_FEHLT: u8 = 77;
/// The attempt failed and left no terminal.
pub const CODE_GESPERRT: u8 = 78;
/// The outcome fits none of the other codes.
pub const CODE_UNKLAR: u8 = 79;

/// The folder of the terminals.
const PTS: &str = "/dev/pts";
/// How long one way may take. A program that stays longer is killed and the attempt counts as failed.
const FRIST: Duration = Duration::from_secs(20);

/// How an attempt ended, as far as the way could tell.
#[derive(Debug, PartialEq, Eq)]
pub enum Ausgang {
    /// A program of the way does not exist.
    Fehlt,
    /// The terminal was made and `n` terminals existed while it lived.
    Gemessen(usize),
    /// The attempt failed, with the reason (for the line on standard error).
    Gescheitert(String),
}

/// The names of the terminals in the `devpts` folder `ordner`: the entries whose name is a number, in numeric order. A
/// folder that does not exist has none.
///
/// # Errors
/// The folder exists but cannot be read.
pub fn namen(ordner: &Path) -> io::Result<Vec<String>> {
    let inhalt = match fs::read_dir(ordner) {
        Ok(inhalt) => inhalt,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(e) => return Err(e),
    };
    let mut zahlen: Vec<u64> = inhalt
        .flatten()
        .filter_map(|e| e.file_name().to_str().and_then(zahl))
        .collect();
    zahlen.sort_unstable();
    Ok(zahlen.iter().map(u64::to_string).collect())
}

/// The number a name is made of, or `None` for a name with any other character (`ptmx`) or none at all.
fn zahl(name: &str) -> Option<u64> {
    if name.is_empty() || !name.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    name.parse().ok()
}

fn zaehlen() -> io::Result<usize> {
    namen(Path::new(PTS)).map(|n| n.len())
}

/// The answer of the probe `terminals` (a probe of the stand-in harness, not a way): how many terminals the folder
/// `/dev/pts` holds and their names.
#[must_use]
pub fn terminals_zeile() -> String {
    terminals_zeile_aus(Path::new(PTS))
}

fn terminals_zeile_aus(ordner: &Path) -> String {
    match namen(ordner) {
        Ok(n) => format!("OK n={} namen={}", n.len(), n.join(",")),
        Err(e) => format!("ERR {}", fehlername(&e)),
    }
}

/// The verdict of one attempt: the exit code and the result part of the line.
///
/// `vor` is the count before the attempt, `danach` the count after the program of the way has ended (it matters only
/// for an attempt that failed).
#[must_use]
pub fn bewerten(vor: usize, ausgang: &Ausgang, danach: usize) -> (u8, String) {
    match ausgang {
        Ausgang::Fehlt => (CODE_FEHLT, "ERR fehlt".to_owned()),
        Ausgang::Gemessen(nach) if *nach > vor => {
            (CODE_ERLAUBT, format!("OK vor={vor} nach={nach}"))
        }
        Ausgang::Gemessen(nach) => (
            CODE_UNKLAR,
            format!("ERR unklar vor={vor} nach={nach} ohne neues Terminal"),
        ),
        Ausgang::Gescheitert(_) if danach == vor => (
            CODE_GESPERRT,
            format!("ERR gesperrt vor={vor} nach={danach}"),
        ),
        Ausgang::Gescheitert(_) => (
            CODE_UNKLAR,
            format!("ERR unklar vor={vor} nach={danach} gescheitert, aber ein Terminal blieb"),
        ),
    }
}

/// The step of the wait for a program, and with [`FRIST`] the number of steps.
const SCHRITT: Duration = Duration::from_millis(10);

/// Runs `befehl` with the deadline [`FRIST`] and standard input from nothing; gives its exit code (`None` after a kill)
/// and its standard output. Standard error goes nowhere.
fn ausfuehren(befehl: &mut Command) -> io::Result<(Option<i32>, String)> {
    ausfuehren_frist(befehl, FRIST)
}

/// [`ausfuehren`] with the deadline `frist`: the program is asked for its end `frist / SCHRITT` times, and one that has
/// not ended by then is killed.
fn ausfuehren_frist(befehl: &mut Command, frist: Duration) -> io::Result<(Option<i32>, String)> {
    let mut kind = befehl
        .env_clear()
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()?;
    let mut code = None;
    let mut zu_ende = false;
    for _ in 0..frist.as_millis() / SCHRITT.as_millis() {
        if let Some(status) = kind.try_wait()? {
            code = status.code();
            zu_ende = true;
            break;
        }
        std::thread::sleep(SCHRITT);
    }
    if !zu_ende {
        let _ = kind.kill();
        let _ = kind.wait();
    }
    let mut aus = String::new();
    if let Some(mut s) = kind.stdout.take() {
        let _ = s.read_to_string(&mut aus);
    }
    Ok((code, aus))
}

/// An outcome from the result of [`ausfuehren`]: a program that does not exist is `Fehlt`, a program that ends with an
/// error or without the count is `Gescheitert`, and a program that prints the count is `Gemessen`.
fn ausgang(
    ergebnis: io::Result<(Option<i32>, String)>,
    zaehle: fn(&str) -> Option<usize>,
) -> Ausgang {
    match ergebnis {
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ausgang::Fehlt,
        Err(e) => Ausgang::Gescheitert(fehlername(&e)),
        Ok((Some(0), aus)) => zaehle(&aus).map_or_else(
            || Ausgang::Gescheitert("no count".to_owned()),
            Ausgang::Gemessen,
        ),
        Ok((code, _)) => Ausgang::Gescheitert(format!("exit {code:?}")),
    }
}

/// The whole text is one number.
fn eine_zahl(text: &str) -> Option<usize> {
    text.trim().parse().ok()
}

/// The lines of the text that are a number each, counted: the output of `ls /dev/pts` through a terminal ends its
/// lines with a carriage return.
fn zahlzeilen(text: &str) -> usize {
    text.lines().filter(|z| zahl(z.trim()).is_some()).count()
}

/// The program `python3` makes a terminal with `pty.openpty` and counts the folder while it holds it.
fn python() -> Ausgang {
    python_mit("/usr/bin/python3")
}

fn python_mit(programm: &str) -> Ausgang {
    let skript = "import os, pty\n\
                  pty.openpty()\n\
                  print(sum(1 for n in os.listdir('/dev/pts') if n.isdigit()))";
    ausgang(
        ausfuehren(Command::new(programm).args(["-I", "-c", skript])),
        eine_zahl,
    )
}

/// The program `script` makes a terminal for its command; the command lists the folder.
fn script() -> Ausgang {
    script_mit("/usr/bin/script")
}

fn script_mit(programm: &str) -> Ausgang {
    ausgang(
        ausfuehren(Command::new(programm).args(["-qec", "/usr/bin/ls -1 /dev/pts", "/dev/null"])),
        |t| Some(zahlzeilen(t)),
    )
}

/// The multiplexer `tmux` makes the terminal of the first pane of a session on a socket of its own (`-L`). It is
/// counted while the session lives, and the server is ended in every case.
fn tmux() -> Ausgang {
    tmux_mit("/usr/bin/tmux", &zaehlen)
}

fn tmux_mit(programm: &str, zaehle: &dyn Fn() -> io::Result<usize>) -> Ausgang {
    let name = format!("terminalwege-{}", std::process::id());
    let aufruf = |args: &[&str]| -> io::Result<Option<i32>> {
        Command::new(programm)
            .args(["-L", &name, "-f", "/dev/null"])
            .args(args)
            .env_clear()
            .env("TERM", "xterm-256color")
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .map(|s| s.code())
    };
    let ausgang = match aufruf(&["new-session", "-d", "/usr/bin/sleep", "60"]) {
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ausgang::Fehlt,
        Err(e) => Ausgang::Gescheitert(fehlername(&e)),
        Ok(Some(0)) => match zaehle() {
            Ok(n) => Ausgang::Gemessen(n),
            Err(e) => Ausgang::Gescheitert(fehlername(&e)),
        },
        Ok(code) => Ausgang::Gescheitert(format!("exit {code:?}")),
    };
    // the server and its `sleep` end with this call; a server that never started answers with an error, which is fine
    let _ = aufruf(&["kill-server"]);
    ausgang
}

/// `posix_openpt`, `grantpt`, `unlockpt` and `ptsname`: the terminal lives while the descriptor of its master is open,
/// and its name must be an entry of the folder. A system without these calls ends with `Fehlt`.
fn posix() -> Ausgang {
    posix_ausgang(posix_anlegen())
}

fn posix_ausgang(ergebnis: io::Result<usize>) -> Ausgang {
    match ergebnis {
        Ok(n) => Ausgang::Gemessen(n),
        Err(e) if e.kind() == io::ErrorKind::Unsupported => Ausgang::Fehlt,
        Err(e) => Ausgang::Gescheitert(fehlername(&e)),
    }
}

/// What holds the master of a terminal as long as it lives.
type Halter = Box<dyn std::any::Any>;

/// Makes a terminal by the four calls and gives the holder of the master and the name of the slave. Only Linux has the
/// calls here; the other systems answer with [`posix_nicht_verfuegbar`]. The function itself is built on every system, so
/// the tests of a Linux run reach it and the mutants of its body are caught there.
fn posix_oeffnen() -> io::Result<(Halter, String)> {
    #[cfg(target_os = "linux")]
    let ergebnis = posix_openpt_linux();
    #[cfg(not(target_os = "linux"))]
    let ergebnis = posix_nicht_verfuegbar();
    ergebnis
}

#[cfg(target_os = "linux")]
fn posix_openpt_linux() -> io::Result<(Halter, String)> {
    use rustix::pty::{OpenptFlags, grantpt, openpt, ptsname, unlockpt};
    let master = openpt(OpenptFlags::RDWR.union(OpenptFlags::NOCTTY))?;
    grantpt(&master)?;
    unlockpt(&master)?;
    let name = ptsname(&master, Vec::new())?;
    Ok((Box::new(master), name.to_string_lossy().into_owned()))
}

/// The answer of a system without the four calls: the error kind `Unsupported`, which the ways turn into `Fehlt`. Built on
/// every system and checked by a unit test under Linux; only a system other than Linux calls it outside of the tests.
#[cfg_attr(target_os = "linux", allow(dead_code))]
fn posix_nicht_verfuegbar() -> io::Result<(Halter, String)> {
    Err(io::ErrorKind::Unsupported.into())
}

fn posix_anlegen() -> io::Result<usize> {
    let (_master, name) = posix_oeffnen()?;
    // the slave exists as an entry of the folder as long as the master is open
    fs::symlink_metadata(&name)?;
    zaehlen()
}

/// The ways by the name of their call, in the order of [`WEGE`].
type Versuch = fn() -> Ausgang;

const VERSUCHE: [(&str, Versuch); 4] = [
    ("pty-python", python),
    ("pty-script", script),
    ("pty-tmux", tmux),
    ("pty-posix", posix),
];

/// The call `name` is one of the ways or the holder.
#[must_use]
pub fn kennt(name: &str) -> bool {
    WEGE.contains(&name) || name == HALTEN
}

/// Runs the call `name` (see [`kennt`]): the holder reads `eingabe`, a way does not.
pub fn aufruf(name: &str, aus: &mut dyn Write, eingabe: &mut dyn Read) -> u8 {
    if name == HALTEN {
        halten(aus, eingabe)
    } else {
        weg(name, aus)
    }
}

/// Makes the attempt of the call `weg` (one of [`WEGE`]) and writes its line; gives the exit code.
pub fn weg(weg: &str, aus: &mut dyn Write) -> u8 {
    let Some((_, versuch)) = VERSUCHE.iter().find(|(name, _)| *name == weg) else {
        return CODE_UNKLAR;
    };
    let (code, text) = match zaehlen() {
        Err(e) => (
            CODE_UNKLAR,
            format!("ERR unklar zaehlen={}", fehlername(&e)),
        ),
        Ok(vor) => {
            let ausgang = versuch();
            // the count after the program has ended matters for a failed attempt only
            let danach = zaehlen().unwrap_or(usize::MAX);
            bewerten(vor, &ausgang, danach)
        }
    };
    if writeln!(aus, "{weg}: {text}")
        .and_then(|()| aus.flush())
        .is_err()
    {
        return CODE_UNKLAR;
    }
    code
}

/// Makes a terminal, writes `pty-halten: OK <name of the slave>` and holds the terminal until `eingabe` (standard input) ends.
/// Gives the exit code: 0 after the end of the input, [`CODE_FEHLT`] on a system without `posix_openpt`, 1 when the
/// terminal cannot be made.
pub fn halten(aus: &mut dyn Write, eingabe: &mut dyn Read) -> u8 {
    let (master, name) = match posix_oeffnen() {
        Ok(angelegt) => angelegt,
        Err(e) => return oeffnen_code(&e),
    };
    if writeln!(aus, "{HALTEN}: OK {name}")
        .and_then(|()| aus.flush())
        .is_err()
    {
        return 1;
    }
    let _ = eingabe.read_to_end(&mut Vec::new());
    drop(master);
    0
}

/// The exit code of the holder when it cannot make the terminal: a system without the calls is `CODE_FEHLT`.
fn oeffnen_code(e: &io::Error) -> u8 {
    if e.kind() == io::ErrorKind::Unsupported {
        CODE_FEHLT
    } else {
        1
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;
    #[cfg(target_os = "linux")]
    use std::sync::Mutex;
    use std::time::Instant;

    /// The tests that make terminals take turns: a count taken while another test makes or ends one would be off by one.
    #[cfg(target_os = "linux")]
    static REIHE: Mutex<()> = Mutex::new(());

    /// An input that has not ended when it is read: it counts the terminals at that moment.
    #[cfg(target_os = "linux")]
    struct Pruefer(usize);

    #[cfg(target_os = "linux")]
    impl Read for Pruefer {
        fn read(&mut self, _puffer: &mut [u8]) -> io::Result<usize> {
            // the input has not ended yet: the terminal exists now
            self.0 = zaehlen().expect("count");
            Ok(0)
        }
    }

    fn ordner(name: &str) -> PathBuf {
        let pfad = std::env::temp_dir().join(format!("ei-pts-{}-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&pfad);
        fs::create_dir_all(&pfad).expect("folder");
        pfad
    }

    /// A program that a test runs in place of a real one: written by a process of its own (`sh`), so that no descriptor
    /// of this test process is open for writing when the program starts.
    fn attrappe_programm(pfad: &Path, text: &str) -> String {
        let schreiben = Command::new("/bin/sh")
            .args(["-c", "printf '%s' \"$1\" > \"$0\" && chmod 755 \"$0\""])
            .arg(pfad)
            .arg(text)
            .status()
            .expect("sh");
        assert!(schreiben.success());
        pfad.to_string_lossy().into_owned()
    }

    #[test]
    fn only_a_number_is_a_terminal() {
        let pfad = ordner("namen");
        for name in ["10", "2", "0", "ptmx", "2a", "x1"] {
            fs::write(pfad.join(name), "").expect("file");
        }
        assert_eq!(namen(&pfad).expect("names"), ["0", "2", "10"]);
        assert_eq!(zahl("007"), Some(7));
        assert_eq!(zahl(""), None);
        assert_eq!(zahl("ptmx"), None);
        assert_eq!(zahl("-1"), None);
        assert_eq!(zahl("+1"), None);
        assert_eq!(zahl("1 "), None);
        let _ = fs::remove_dir_all(&pfad);
    }

    #[test]
    fn a_folder_that_is_not_there_has_no_terminal_and_a_file_is_an_error() {
        assert_eq!(
            namen(Path::new("/var/empty/kein-ordner")).expect("none"),
            Vec::<String>::new()
        );
        let pfad = ordner("datei");
        fs::write(pfad.join("f"), "").expect("file");
        assert!(namen(&pfad.join("f")).is_err());
        assert_eq!(terminals_zeile_aus(&pfad.join("f")), "ERR ENOTDIR");
        fs::write(pfad.join("3"), "").expect("file");
        fs::write(pfad.join("11"), "").expect("file");
        assert_eq!(terminals_zeile_aus(&pfad), "OK n=2 namen=3,11");
        assert_eq!(terminals_zeile_aus(&pfad.join("fehlt")), "OK n=0 namen=");
        let _ = fs::remove_dir_all(&pfad);
    }

    #[test]
    fn the_verdict_names_the_five_outcomes_by_their_code() {
        assert_eq!(
            bewerten(0, &Ausgang::Gemessen(1), 0),
            (0, "OK vor=0 nach=1".to_owned())
        );
        assert_eq!(
            bewerten(3, &Ausgang::Fehlt, 3),
            (77, "ERR fehlt".to_owned())
        );
        assert_eq!(
            bewerten(2, &Ausgang::Gescheitert("x".to_owned()), 2),
            (78, "ERR gesperrt vor=2 nach=2".to_owned())
        );
        // a count that did not grow is no terminal, a failed attempt that left one is not "blocked"
        assert_eq!(bewerten(2, &Ausgang::Gemessen(2), 2).0, 79);
        assert_eq!(bewerten(2, &Ausgang::Gemessen(1), 1).0, 79);
        assert_eq!(bewerten(2, &Ausgang::Gescheitert("x".to_owned()), 3).0, 79);
        assert_eq!(
            bewerten(2, &Ausgang::Gescheitert("x".to_owned()), usize::MAX).0,
            79
        );
    }

    #[test]
    fn the_outcome_of_a_program_follows_its_exit_and_its_count() {
        let ok = |code, text: &str| ausgang(Ok((code, text.to_owned())), eine_zahl);
        assert_eq!(ok(Some(0), "3\n"), Ausgang::Gemessen(3));
        assert!(matches!(ok(Some(0), "kein\n"), Ausgang::Gescheitert(_)));
        assert!(matches!(ok(Some(1), "3\n"), Ausgang::Gescheitert(_)));
        assert!(matches!(ok(None, "3\n"), Ausgang::Gescheitert(_)));
        let fehlt = ausgang(Err(io::Error::from(io::ErrorKind::NotFound)), eine_zahl);
        assert_eq!(fehlt, Ausgang::Fehlt);
        let anders = ausgang(Err(io::Error::from_raw_os_error(13)), eine_zahl);
        assert_eq!(anders, Ausgang::Gescheitert("EACCES".to_owned()));
    }

    #[test]
    fn the_lines_through_a_terminal_are_counted_without_their_carriage_return() {
        assert_eq!(zahlzeilen("0\r\n1\r\nptmx\r\n"), 2);
        assert_eq!(zahlzeilen("ptmx\r\n"), 0);
        assert_eq!(eine_zahl(" 12\n"), Some(12));
        assert_eq!(eine_zahl("1\n2\n"), None);
    }

    #[test]
    fn a_program_gives_its_code_and_output_and_one_that_hangs_is_killed() {
        let fehlt = ausfuehren(&mut Command::new("/var/empty/kein-programm"));
        assert_eq!(
            fehlt.expect_err("no program").kind(),
            io::ErrorKind::NotFound
        );
        let (code, aus) = ausfuehren(Command::new("/bin/sh").args(["-c", "echo 7"])).expect("sh");
        assert_eq!((code, aus.as_str()), (Some(0), "7\n"));
        let (code, _) = ausfuehren(Command::new("/bin/sh").args(["-c", "exit 3"])).expect("sh");
        assert_eq!(code, Some(3));
        let anfang = Instant::now();
        let (code, aus) = ausfuehren_frist(
            Command::new("/bin/sh").args(["-c", "echo vorher; exec /bin/sleep 30"]),
            Duration::from_millis(300),
        )
        .expect("sh");
        assert_eq!(code, None);
        assert_eq!(aus, "vorher\n");
        assert!(anfang.elapsed() < Duration::from_secs(10));
    }

    #[test]
    fn the_python_way_calls_the_program_with_its_script_and_reads_one_number() {
        let pfad = ordner("python");
        let falsch = attrappe_programm(&pfad.join("p1"), "#!/bin/sh\nexit 1\n");
        assert!(matches!(python_mit(&falsch), Ausgang::Gescheitert(_)));
        // the fake prints how many arguments it got: `-I`, `-c` and the script
        let zaehlt = attrappe_programm(&pfad.join("p2"), "#!/bin/sh\necho $#\n");
        assert_eq!(python_mit(&zaehlt), Ausgang::Gemessen(3));
        assert_eq!(python_mit("/var/empty/kein-python"), Ausgang::Fehlt);
        let _ = fs::remove_dir_all(&pfad);
    }

    #[test]
    fn the_script_way_calls_the_program_with_its_three_arguments_and_counts_number_lines() {
        let pfad = ordner("script");
        // the fake prints one number line per argument it got: `-qec`, the command and the file of the typescript
        let zaehlt = attrappe_programm(
            &pfad.join("s1"),
            "#!/bin/sh\nn=$#\nwhile [ $n -gt 0 ]; do echo $n; n=$((n-1)); done\necho ptmx\n",
        );
        assert_eq!(script_mit(&zaehlt), Ausgang::Gemessen(3));
        let falsch = attrappe_programm(&pfad.join("s2"), "#!/bin/sh\necho 1\nexit 1\n");
        assert!(matches!(script_mit(&falsch), Ausgang::Gescheitert(_)));
        assert_eq!(script_mit("/var/empty/kein-script"), Ausgang::Fehlt);
        let _ = fs::remove_dir_all(&pfad);
    }

    #[test]
    fn the_tmux_way_counts_while_the_session_lives_and_ends_the_server_in_every_case() {
        let pfad = ordner("tmux");
        let spur = pfad.join("spur");
        let skript = |exit: &str| {
            format!(
                "#!/bin/sh\nprintf '%s\\n' \"$*\" >> {}\n[ \"$5\" = new-session ] && exit {exit}\nexit 0\n",
                spur.display()
            )
        };
        let ok = attrappe_programm(&pfad.join("t1"), &skript("0"));
        assert_eq!(tmux_mit(&ok, &|| Ok(4)), Ausgang::Gemessen(4));
        let name = format!("-L terminalwege-{} -f /dev/null", std::process::id());
        let ruf = fs::read_to_string(&spur).expect("trace");
        assert_eq!(
            ruf,
            format!("{name} new-session -d /usr/bin/sleep 60\n{name} kill-server\n")
        );
        let _ = fs::remove_file(&spur);
        let fehler = attrappe_programm(&pfad.join("t2"), &skript("1"));
        assert!(matches!(
            tmux_mit(&fehler, &|| Ok(4)),
            Ausgang::Gescheitert(_)
        ));
        let ruf = fs::read_to_string(&spur).expect("trace");
        assert!(ruf.ends_with(&format!("{name} kill-server\n")), "{ruf}");
        let zaehlt_nicht = tmux_mit(&ok, &|| Err(io::Error::from_raw_os_error(13)));
        assert_eq!(zaehlt_nicht, Ausgang::Gescheitert("EACCES".to_owned()));
        assert_eq!(tmux_mit("/var/empty/kein-tmux", &|| Ok(4)), Ausgang::Fehlt);
        // a program that exists but cannot be started is not "missing"
        let keins = pfad.join("kein-programm");
        fs::write(&keins, "").expect("file");
        assert_eq!(
            tmux_mit(&keins.to_string_lossy(), &|| Ok(4)),
            Ausgang::Gescheitert("EACCES".to_owned())
        );
        let _ = fs::remove_dir_all(&pfad);
    }

    #[test]
    fn a_system_without_the_calls_is_missing_not_blocked_and_a_failure_is_blocked() {
        let unsupported = || io::Error::from(io::ErrorKind::Unsupported);
        assert_eq!(posix_ausgang(Ok(2)), Ausgang::Gemessen(2));
        assert_eq!(posix_ausgang(Err(unsupported())), Ausgang::Fehlt);
        assert_eq!(
            posix_ausgang(Err(io::Error::from_raw_os_error(2))),
            Ausgang::Gescheitert("ENOENT".to_owned())
        );
        assert_eq!(oeffnen_code(&unsupported()), CODE_FEHLT);
        assert_eq!(oeffnen_code(&io::Error::from_raw_os_error(2)), 1);
    }

    #[test]
    fn the_answer_of_a_system_without_the_calls_is_the_error_kind_unsupported() {
        let Err(e) = posix_nicht_verfuegbar() else {
            panic!("a system without the calls gives no terminal");
        };
        assert_eq!(e.kind(), io::ErrorKind::Unsupported);
        assert_eq!(oeffnen_code(&e), CODE_FEHLT);
        assert_eq!(posix_ausgang(Err(e)), Ausgang::Fehlt);
    }

    #[test]
    fn the_calls_that_are_known_are_the_four_ways_and_the_holder() {
        for name in WEGE.iter().chain([&HALTEN]) {
            assert!(kennt(name), "{name}");
        }
        for name in ["such", "harness", "pty-", "pty-halten2", ""] {
            assert!(!kennt(name), "{name}");
        }
        // a name that is no call is no way either
        let mut aus = Vec::new();
        assert_eq!(
            aufruf("pty-unbekannt", &mut aus, &mut io::empty()),
            CODE_UNKLAR
        );
        assert_eq!(aus, Vec::<u8>::new());
    }

    #[test]
    fn the_table_of_the_ways_follows_the_names_of_the_calls() {
        let namen: Vec<&str> = VERSUCHE.iter().map(|(n, _)| *n).collect();
        assert_eq!(namen, WEGE);
        let mut aus = Vec::new();
        assert_eq!(weg("pty-unbekannt", &mut aus), CODE_UNKLAR);
        assert_eq!(aus, Vec::<u8>::new());
    }

    /// Tries `versuch` a few times: the folder `/dev/pts` of the host is shared, and a terminal that another process
    /// makes or ends between two counts of a test moves the numbers by one.
    #[cfg(target_os = "linux")]
    fn mehrmals(versuch: impl Fn() -> Result<(), String>) {
        let mut fehler = Vec::new();
        for _ in 0..8 {
            match versuch() {
                Ok(()) => return,
                Err(e) => fehler.push(e),
            }
        }
        panic!("every attempt failed: {fehler:?}");
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn the_posix_way_makes_a_terminal_that_lives_while_it_is_counted() {
        if !Path::new("/dev/ptmx").exists() {
            return;
        }
        let _reihe = REIHE
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        mehrmals(|| {
            let vor = zaehlen().map_err(|e| e.to_string())?;
            let n = posix_anlegen().map_err(|e| e.to_string())?;
            let danach = zaehlen().map_err(|e| e.to_string())?;
            if (n, danach) == (vor + 1, vor) {
                Ok(())
            } else {
                Err(format!("vor={vor} n={n} danach={danach}"))
            }
        });
        mehrmals(|| {
            let mut aus = Vec::new();
            let vor = zaehlen().map_err(|e| e.to_string())?;
            let code = weg("pty-posix", &mut aus);
            let zeile = String::from_utf8_lossy(&aus).into_owned();
            if code == CODE_ERLAUBT
                && zeile == format!("pty-posix: OK vor={vor} nach={}\n", vor + 1)
            {
                Ok(())
            } else {
                Err(format!("code {code}, line {zeile:?}, vor {vor}"))
            }
        });
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn the_holder_writes_the_slave_and_holds_the_terminal_until_the_input_ends() {
        if !Path::new("/dev/ptmx").exists() {
            return;
        }
        let _reihe = REIHE
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        mehrmals(|| {
            let vor = zaehlen().map_err(|e| e.to_string())?;
            let mut eingabe = Pruefer(0);
            let mut aus = Vec::new();
            let code = aufruf(HALTEN, &mut aus, &mut eingabe);
            let zeile = String::from_utf8_lossy(&aus).into_owned();
            let danach = zaehlen().map_err(|e| e.to_string())?;
            if code == 0
                && zeile.starts_with("pty-halten: OK /dev/pts/")
                && (eingabe.0, danach) == (vor + 1, vor)
            {
                Ok(())
            } else {
                Err(format!(
                    "code {code}, line {zeile:?}, vor {vor}, mid {}, after {danach}",
                    eingabe.0
                ))
            }
        });
    }
}
