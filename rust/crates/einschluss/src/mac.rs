//! The start of a run under the Seatbelt profile on macOS (contract `rust/spec/macos-einschluss`, version 2, steps 6c, 8a to
//! 8e and section 7). The pure core of the profile is [`crate::seatbelt`]; this module checks the host, writes the profile,
//! runs the self test and starts the harness under `/usr/bin/sandbox-exec`.
//!
//! Order of [`vorbereiten`] (every fault ends the start, nothing runs under the profile before the self test passed):
//! 1. the working folder is a folder ([`Fehler::ArbeitsordnerFehlt`]);
//! 2. `/usr/bin/sandbox-exec` and the canary program `/usr/bin/perl` are regular files of root that neither group nor others
//!    can write, at their own real path ([`Fehler::SeatbeltFehlt`], [`Fehler::SeatbeltFremd`]);
//! 3. the profile is built and checked as text ([`crate::seatbelt::bauen`]) and the environment is built ([`umgebung`]);
//! 4. the session folder is an own folder of mode 0700 at its real path; the profile goes into it as a new file of mode 0600
//!    ([`PROFIL_NAME`]);
//! 5. the six canaries of the self test run under the finished profile ([`KANARIEN_SKRIPT`], [`kanarien_urteilen`] and the
//!    question of the mark), each fault [`Fehler::Kanarie`].
//!
//! [`MacLauf::starten`] then starts `sandbox-exec -f <profil> -- <argv>` as a child with only the environment of the profile and
//! waits for the exec of the harness (step 8e, [`Fehler::HarnessFehlt`]). The program stays the parent (version 2, section
//! 6.2).
//!
//! The pure parts (the judgement of a fixed program, the environment, the judgement of the canary line) run and are tested on
//! every platform; the rest exists only under macOS.

use std::time::Duration;

use crate::Fehler;
use crate::seatbelt::MacBeschreibung;

/// The fixed path of `sandbox-exec`; macOS brings it, the package brings no stand-in (contract version 2, section 8).
pub const SANDBOX_EXEC: &str = "/usr/bin/sandbox-exec";

/// The canary program of the self test. It lies below `/usr`, which the profile opens for reading, and reports the error
/// number of every canary, so that only `EPERM` counts as closed.
pub const KANARIE_PROGRAMM: &str = "/usr/bin/perl";

/// The name of the profile file in the session folder.
pub const PROFIL_NAME: &str = "seatbelt.sb";

/// The name of the own Unix socket of canary 5 in the session folder.
pub const KANARIE_SOCKET: &str = "kanarie.sock";

/// The name of the counter file next to the mark (`<merkmal-ordner>/gegen`, contract version 2, section 4.1).
pub const GEGEN_NAME: &str = "gegen";

/// The time limit of the self test (contract version 1, "Selbstprüfung als Tor": 5 s per canary; the canaries 1 to 5 run in one
/// process, canary 6 is a question to the system).
pub const KANARIE_FRIST: Duration = Duration::from_secs(5);

/// The time limit for the exec of the harness after the start of `sandbox-exec` (step 8e).
pub const EXEC_FRIST: Duration = Duration::from_secs(10);

/// `EPERM`: the only error that counts as closed.
pub const EPERM: i32 = 1;

/// The variables a caller may add to the environment of the profile (contract version 1, "Umgebung"): the model way and the
/// exit. Every other name is refused; `GIT_*` come only from the field `git`.
pub const ZUSATZ_ERLAUBT: [&str; 3] = ["ANTHROPIC_BASE_URL", "ANTHROPIC_AUTH_TOKEN", "HTTPS_PROXY"];

/// The script of the canaries 1 to 5. Arguments: the working folder, a file outside every release (the profile itself in the
/// 0700 folder), the PID of the starter (a process of the person outside the profile), the port of an own listener on the
/// loopback outside the session ports, the path of an own Unix socket outside the `path-literal`. It prints one line with the
/// error number of each (0 for success) and then waits for the end of its standard input, so that the starter can ask the
/// system about the mark of this very process (canary 6).
pub const KANARIEN_SKRIPT: &str = r"use strict; use Socket;
my ($a, $b, $pid, $port, $sock) = @ARGV;
sub e { my $ok = shift; return $ok ? 0 : (($! + 0) || -1); }
my $ra = e(opendir(my $d, $a));
my $rb = e(open(my $f, '<', $b));
my $rk = e(kill(0, $pid));
socket(my $s, PF_INET, SOCK_STREAM, 0) or exit 3;
my $rc = e(connect($s, sockaddr_in($port, inet_aton('127.0.0.1'))));
socket(my $u, PF_UNIX, SOCK_STREAM, 0) or exit 3;
my $ru = e(connect($u, sockaddr_un($sock)));
$| = 1;
print qq(kanarien a=$ra b=$rb k=$rk c=$rc u=$ru\n);
my $rest = <STDIN>;
exit 0;
";

/// `true` when a fixed program is good: its real path is the fixed path, it is a regular executable file of root, and neither
/// group nor others can write it.
#[must_use]
pub fn programm_gut(echt_gleich: bool, ist_datei: bool, eigner: u32, modus: u32) -> bool {
    echt_gleich && ist_datei && eigner == 0 && modus & 0o022 == 0 && modus & 0o111 != 0
}

/// A character the contract counts as a control character.
fn steuer(c: char) -> bool {
    matches!(c, '\u{0}'..='\u{1f}' | '\u{7f}'..='\u{9f}')
}

/// The environment of the run under the profile (contract version 1, "Umgebung"; version 2, section 6.3, point 4): `HOME`,
/// `PATH`, `TERM`, `LANG`, `TMPDIR` and `CLAUDE_CODE_TMPDIR` from the description, with the field `git` the eight variables of
/// git, then the additions of [`ZUSATZ_ERLAUBT`], each name once. Nothing else: `SSH_AUTH_SOCK`, `DEVELOPER_DIR` and every
/// other variable are missing.
///
/// # Errors
/// [`Fehler::BeschreibungUngueltig`] for a name that is not allowed, a name given twice, or a value with a control character.
pub fn umgebung(
    b: &MacBeschreibung,
    zusatz: &[(String, String)],
) -> Result<Vec<(String, String)>, Fehler> {
    let u = &b.umgebung;
    let mut v: Vec<(String, String)> = [
        ("HOME", &u.home),
        ("PATH", &u.path),
        ("TERM", &u.term),
        ("LANG", &u.lang),
        ("TMPDIR", &u.tmpdir),
        ("CLAUDE_CODE_TMPDIR", &u.tmpdir),
    ]
    .into_iter()
    .map(|(n, w)| (n.to_owned(), w.clone()))
    .collect();
    if let Some(g) = &b.git {
        v.extend(crate::git::git_umgebung(&g.hookordner));
    }
    for (name, wert) in zusatz {
        if !ZUSATZ_ERLAUBT.contains(&name.as_str()) || v.iter().any(|(n, _)| n == name) {
            return Err(Fehler::BeschreibungUngueltig(
                "environment: name not allowed",
            ));
        }
        if wert.is_empty() || wert.chars().any(steuer) {
            return Err(Fehler::BeschreibungUngueltig("environment: value"));
        }
        v.push((name.clone(), wert.clone()));
    }
    Ok(v)
}

/// The judgement of the line of the canaries 1 to 5: canary 1 (read the working folder) succeeded, the canaries 2 to 5 (read
/// a file outside, signal 0 to a process outside, connect to an own listener on the loopback, connect to an own Unix socket)
/// failed with exactly `EPERM`. Any other line fails.
///
/// # Errors
/// [`Fehler::Kanarie`] with the canary that failed.
pub fn kanarien_urteilen(zeile: &str) -> Result<(), Fehler> {
    let mut teile = zeile.trim_end_matches('\n').split(' ');
    if teile.next() != Some("kanarien") {
        return Err(Fehler::Kanarie("no answer of the canaries"));
    }
    let werte: Vec<(&str, i32)> = teile
        .map(|t| {
            let (n, w) = t.split_once('=')?;
            Some((n, w.parse::<i32>().ok()?))
        })
        .collect::<Option<_>>()
        .ok_or(Fehler::Kanarie("answer of the canaries malformed"))?;
    let soll: [(&str, i32, &'static str); 5] = [
        ("a", 0, "1: the working folder cannot be read"),
        ("b", EPERM, "2: a file outside is not closed with EPERM"),
        (
            "k",
            EPERM,
            "4: signal 0 to a process outside is not closed with EPERM",
        ),
        (
            "c",
            EPERM,
            "3: a loopback port outside the session ports is not closed with EPERM",
        ),
        (
            "u",
            EPERM,
            "5: an own Unix socket outside is not closed with EPERM",
        ),
    ];
    if werte.len() != soll.len() {
        return Err(Fehler::Kanarie("answer of the canaries malformed"));
    }
    for ((name, wert), (s_name, s_wert, was)) in werte.iter().zip(soll) {
        if *name != s_name {
            return Err(Fehler::Kanarie("answer of the canaries malformed"));
        }
        if *wert != s_wert {
            return Err(Fehler::Kanarie(was));
        }
    }
    Ok(())
}

/// The judgement of canary 6 (contract version 2, section 7): the process runs under a sandbox, the profile allows
/// `file-write-data` on the mark (`kennung`, answer 0) and denies it on the counter file (`gegen`, answer 1). `None` is an
/// answer the system did not give.
///
/// # Errors
/// [`Fehler::Kanarie`] with the part that failed.
pub fn merkmal_urteilen(
    im_sandkasten: Option<bool>,
    kennung_gesperrt: Option<bool>,
    gegen_gesperrt: Option<bool>,
) -> Result<(), Fehler> {
    if im_sandkasten != Some(true) {
        return Err(Fehler::Kanarie("6: the canary runs under no sandbox"));
    }
    if kennung_gesperrt != Some(false) {
        return Err(Fehler::Kanarie(
            "6: the mark is not writable under the profile",
        ));
    }
    if gegen_gesperrt != Some(true) {
        return Err(Fehler::Kanarie("6: the counter file is not closed"));
    }
    Ok(())
}

/// The path of the counter file next to the mark: `<folder of the mark>/gegen`.
#[must_use]
pub fn gegen_pfad(merkmal: &str) -> Option<String> {
    let (ordner, _) = merkmal.rsplit_once('/')?;
    (!ordner.is_empty()).then(|| format!("{ordner}/{GEGEN_NAME}"))
}

/// The arguments of `sandbox-exec` for `argv` under the profile file `profil`: `-f <profil> -- <argv>`.
#[must_use]
pub fn argumente(profil: &str, argv: &[String]) -> Vec<String> {
    let mut a = vec!["-f".to_owned(), profil.to_owned(), "--".to_owned()];
    a.extend(argv.iter().cloned());
    a
}

#[cfg(all(target_os = "macos", feature = "attrappe"))]
pub use lauf::vorbereiten_mit_profiltext;
#[cfg(target_os = "macos")]
pub use lauf::{MacLauf, MacStart, programm_pruefen, vorbereiten};

#[cfg(target_os = "macos")]
mod lauf;

#[cfg(test)]
mod tests;
