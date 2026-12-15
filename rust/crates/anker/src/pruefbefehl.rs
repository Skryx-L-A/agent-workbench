//! The check command `werkbank-anker pruefen` (section 9.4): program, rule file and entry of the hook after R-ROOT, the
//! command in the entry with an absolute path, the program of the harness after R-ROOT, and duties 1 to 3 of the own
//! account of the orchestrator (section 6.1).

use std::ffi::OsString;

use crate::codes::Code;
use crate::orte::{self, System};
use crate::rechte::{Konten, KontoArt, Rechte, dienst_eigen, root_eigen};

/// What the platform measured of the hook and the harness.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Einrichtung {
    /// The program of the hook.
    pub hook_programm: Rechte,
    /// The rule file of the hook.
    pub regeldatei: Rechte,
    /// The entry of the hook in the policy level of the harness.
    pub hook_eintrag: Rechte,
    /// The program of the harness.
    pub harness_programm: Rechte,
    /// The command in the entry.
    pub hook_befehl: String,
    /// The system the command runs on; the rule for the command depends on it.
    pub system: System,
    /// Windows only: the folder of the MSI (`<Installationsordner>`, section 4) as the platform names it, ending in
    /// `\\`. The program of the hook must lie below it. Unused under Linux and macOS (their core folder is fixed in
    /// [`orte::kernordner`]).
    pub installationsordner: String,
    /// The own account of the orchestrator as the platform measured it (section 9.4, duties 1 to 3).
    pub konto: Kontolage,
}

/// The groups that make an account an admin: duty 1 of section 6.1 and the kind of an account under Unix (section 16,
/// OPEN 13). A closed list, compared by name.
pub const ADMIN_GRUPPEN: [&str; 5] = ["sudo", "wheel", "admin", "root", "adm"];

/// What the platform knows of the own account of the orchestrator (section 9.4).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Kontolage {
    /// The check of the duties is not built on this system (macOS, Windows): `anker.konto_nicht_gebaut`, never green.
    NichtGebaut,
    /// The root file could not be loaded, so the account is unknown: the code of the root file.
    Stamm(Code),
    /// Measured (boxed: the measurement is far larger than the other variants).
    Gemessen(Box<Konto>),
}

/// The measured account of the orchestrator. What could not be measured is never "measured: nobody": groups are
/// `None`, a place has no owner and is readable and writable for every account.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Konto {
    /// `orchestrator_konto` of the root file.
    pub name: String,
    /// `anker_konto` of the root file.
    pub anker: String,
    /// The name of every group of the account (a group without a name as `gid:<n>`; a gid of an admin group also under
    /// the name of that group), or `None` if not measured.
    pub gruppen: Option<Vec<String>>,
    /// The groups of the running processes of the account are in `gruppen`. If not (`/proc` hides them), the check
    /// says so in [`VERMERK_PROZESSE`], without a finding (section 9.4).
    pub prozesse_gemessen: bool,
    /// The home of the account (duty 2).
    pub heim: Rechte,
    /// The run folder of the account (duty 3).
    pub laufordner: Rechte,
    /// The inbox of the service (duty 3).
    pub eingang: Rechte,
}

/// The note of the check when the groups of the running processes of the account could not be read (section 9.4): no
/// finding, the exit stays as the codes say.
pub const VERMERK_PROZESSE: &str = "vermerk.konto_prozesse_ungemessen";

/// The notes of the account (section 9.4): only [`VERMERK_PROZESSE`], for a measured account whose processes were not.
fn konto_vermerke(lage: &Kontolage) -> Vec<&'static str> {
    match lage {
        Kontolage::Gemessen(k) if !k.prozesse_gemessen => vec![VERMERK_PROZESSE],
        _ => Vec::new(),
    }
}

/// Duty 1: a group of the closed list, or groups that say nothing (not measured, empty, a group without a name).
#[must_use]
pub fn gruppen_admin(gruppen: Option<&[String]>) -> bool {
    match gruppen {
        None | Some([]) => true,
        Some(g) => g
            .iter()
            .any(|n| n.starts_with("gid:") || ADMIN_GRUPPEN.contains(&n.as_str())),
    }
}

/// Duty 3 for the inbox: owned by the service, written only by the service, the orchestrator and root, no link,
/// ancestors after R-ROOT. Reading is no duty.
#[must_use]
pub fn eingang_ok(k: &Konto, konten: &dyn Konten) -> bool {
    let erlaubt = |w: &String| *w == k.anker || *w == k.name || konten.art(w) == KontoArt::Root;
    let r = &k.eingang;
    r.besitzer == k.anker && r.schreibbar.iter().all(erlaubt) && !r.verweis && r.vorfahren_ok
}

/// The findings of duties 1 to 3 (section 9.4); R-KONTO is R-DIENST for the account of the orchestrator.
fn konto_codes(lage: &Kontolage, konten: &dyn Konten) -> Vec<Code> {
    let k = match lage {
        Kontolage::NichtGebaut => return vec![Code::KontoNichtGebaut],
        Kontolage::Stamm(code) => return vec![*code],
        Kontolage::Gemessen(k) => k,
    };
    let mut codes = Vec::new();
    if gruppen_admin(k.gruppen.as_deref()) {
        codes.push(Code::KontoAdmin);
    }
    if !dienst_eigen(&k.heim, &k.name) {
        codes.push(Code::KontoLesbar);
    }
    if !dienst_eigen(&k.laufordner, &k.name) || !eingang_ok(k, konten) {
        codes.push(Code::KontoSchreibbar);
    }
    codes
}

/// The result: exit, the sorted codes of the findings and the notes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ergebnis {
    /// 0 without a finding, 1 with one, 64 for a wrong call.
    pub exit: u8,
    /// One code per finding, sorted, each once.
    pub codes: Vec<Code>,
    /// Notes without a finding (section 9.4), sorted; they never change the exit.
    pub vermerke: Vec<&'static str>,
}

/// Programs that start another program found by name, by `PATH` or by a script (section 9.4): never the hook itself.
/// Compared without case and without `.exe`; every name that begins with `python` counts.
const STARTER: [&str; 10] = [
    "env",
    "sh",
    "bash",
    "zsh",
    "dash",
    "busybox",
    "perl",
    "cmd",
    "powershell",
    "pwsh",
];

fn starter(name: &str) -> bool {
    let klein = name.to_ascii_lowercase();
    let ohne = klein.strip_suffix(".exe").unwrap_or(&klein);
    ohne.starts_with("python") || STARTER.contains(&ohne)
}

/// A character an argument may hold: nothing a shell or `cmd` expands or splits (`$`, `%`, quotes, `;`, `|`, ...).
fn argument_zeichen(b: u8, system: System) -> bool {
    let fest = b.is_ascii_alphanumeric()
        || matches!(
            b,
            b'.' | b'_' | b'-' | b'+' | b'=' | b',' | b':' | b'@' | b'/'
        );
    fest || (system == System::Windows && b == b'\\')
}

/// The program of a command under Linux and macOS: an absolute path from `/`, every part a plain name.
fn programm_unix(p: &str) -> bool {
    let Some(rest) = p.strip_prefix('/') else {
        return false;
    };
    let teile: Vec<&str> = rest.split('/').collect();
    let teil_ok = |t: &&str| {
        !t.is_empty()
            && *t != "."
            && *t != ".."
            && t.bytes().all(|b| argument_zeichen(b, System::Linux))
    };
    teile.iter().all(teil_ok) && teile.last().is_some_and(|n| !starter(n))
}

/// The program of a command under Windows: `X:\...` with a drive letter, every part a plain name that neither starts
/// with a space nor ends in `.` or a space (Win32 strips those; `.` and `..` fall under this), no `%`, ending in
/// `.exe` (an unquoted `C:\Program Files\x.exe` would otherwise start `C:\Program`).
fn programm_windows(p: &str) -> bool {
    let (Some(kopf), Some(rest)) = (p.get(..3), p.get(3..)) else {
        return false;
    };
    let b = kopf.as_bytes();
    if !b[0].is_ascii_alphabetic() || &b[1..] != b":\\" {
        return false;
    }
    let teile: Vec<&str> = rest.split('\\').collect();
    let zeichen = |c: u8| {
        c.is_ascii_alphanumeric()
            || matches!(c, b' ' | b'.' | b'_' | b'-' | b'(' | b')' | b'+' | b',')
    };
    let teil_ok = |t: &&str| {
        !t.is_empty() && !t.starts_with(' ') && !t.ends_with(['.', ' ']) && t.bytes().all(zeichen)
    };
    let exe = |n: &&str| {
        n.len() > 4
            && n.get(n.len() - 4..)
                .is_some_and(|e| e.eq_ignore_ascii_case(".exe"))
    };
    teile.iter().all(teil_ok) && teile.last().is_some_and(|n| exe(n) && !starter(n))
}

/// True if `befehl` names its program by a fixed absolute path for `system` and its arguments expand nothing
/// (section 9.4). Linux and macOS: `/...`, never a starter such as `env` or `sh`, words split at a space. Windows:
/// `X:\...` without `%`, the program in double quotes if it holds a space. No environment variable, no search by
/// `PATH`.
#[must_use]
pub fn absolut(system: System, befehl: &str) -> bool {
    let Some((programm, rest)) = zerlegen(system, befehl) else {
        return false;
    };
    let programm_ok = match system {
        System::Windows => programm_windows(programm),
        System::Linux | System::Macos => programm_unix(programm) && !programm.contains(' '),
    };
    let argumente_ok = rest
        .split(' ')
        .filter(|a| !a.is_empty())
        .all(|a| a.bytes().all(|b| argument_zeichen(b, system)));
    programm_ok && argumente_ok && !befehl.ends_with(' ') && !befehl.contains("  ")
}

/// The program of `befehl` and the rest after it (with its leading space); `None` for a broken quote.
fn zerlegen(system: System, befehl: &str) -> Option<(&str, &str)> {
    match system {
        System::Windows => match befehl.strip_prefix('"') {
            Some(q) => match q.split_once('"') {
                Some((p, r)) if r.is_empty() || r.starts_with(' ') => Some((p, r)),
                _ => None,
            },
            None => Some(befehl.split_once(' ').unwrap_or((befehl, ""))),
        },
        System::Linux | System::Macos => Some(befehl.split_once(' ').unwrap_or((befehl, ""))),
    }
}

/// True if `befehl` is [`absolut`] and its program lies below the core folder of the system (section 9.4, a list of
/// what is allowed instead of a list of starters): `/usr/lib/werkbank/` under Linux, `/Library/Werkbank/bin/` under
/// macOS, the folder of the MSI (`installationsordner`, without case) under Windows. A folder that is not a folder
/// below a drive (`X:\\name\\`) allows nothing.
#[must_use]
pub fn gebunden(system: System, installationsordner: &str, befehl: &str) -> bool {
    let Some((programm, _)) = zerlegen(system, befehl) else {
        return false;
    };
    let unter = match system {
        System::Linux | System::Macos => programm.starts_with(orte::kernordner(system)),
        System::Windows => {
            let o = installationsordner.as_bytes();
            let ordner_ok = o.len() > 3
                && o.ends_with(b"\\")
                && programm_windows(&format!("{installationsordner}x.exe"));
            ordner_ok
                && programm
                    .get(..o.len())
                    .is_some_and(|k| k.eq_ignore_ascii_case(installationsordner))
        }
    };
    unter && absolut(system, befehl)
}

/// One run with the arguments after the program name (exactly `pruefen`).
pub fn pruefen(argumente: &[OsString], e: &Einrichtung, konten: &dyn Konten) -> Ergebnis {
    if argumente != [OsString::from("pruefen")] {
        return Ergebnis {
            exit: Code::Aufruf.programm_exit(),
            codes: vec![Code::Aufruf],
            vermerke: Vec::new(),
        };
    }
    let mut codes = Vec::new();
    let hook_gebunden = [&e.hook_programm, &e.regeldatei, &e.hook_eintrag]
        .iter()
        .all(|r| root_eigen(r, konten));
    if !hook_gebunden || !gebunden(e.system, &e.installationsordner, &e.hook_befehl) {
        codes.push(Code::HookUngebunden);
    }
    if !root_eigen(&e.harness_programm, konten) {
        codes.push(Code::HarnessUngebunden);
    }
    codes.extend(konto_codes(&e.konto, konten));
    codes.sort_by_key(|c| c.text());
    Ergebnis {
        exit: u8::from(!codes.is_empty()),
        codes,
        vermerke: konto_vermerke(&e.konto),
    }
}

#[cfg(test)]
mod tests {
    use super::{
        Konto, Kontolage, VERMERK_PROZESSE, absolut, eingang_ok, gebunden, gruppen_admin,
        konto_codes, pruefen,
    };
    use crate::codes::Code;
    use crate::orte::System::{Linux, Macos, Windows};
    use crate::rechte::{Konten, KontoArt, Rechte};
    use std::ffi::OsString;

    struct K;
    impl Konten for K {
        fn art(&self, name: &str) -> KontoArt {
            match name {
                "root" => KontoArt::Root,
                "person" => KontoArt::Person,
                _ => KontoArt::Andere,
            }
        }
    }

    fn r(besitzer: &str, lesbar: &[&str], schreibbar: &[&str]) -> Rechte {
        Rechte {
            besitzer: besitzer.into(),
            schreibbar: schreibbar.iter().map(|s| (*s).to_owned()).collect(),
            lesbar: lesbar.iter().map(|s| (*s).to_owned()).collect(),
            verweis: false,
            vorfahren_ok: true,
        }
    }

    fn sauber() -> Konto {
        Konto {
            name: "orch".into(),
            anker: "anker".into(),
            gruppen: Some(vec!["orch".into()]),
            prozesse_gemessen: true,
            heim: r("orch", &["orch"], &["orch"]),
            laufordner: r("orch", &["orch"], &["orch"]),
            eingang: r("anker", &["anker", "orch"], &["anker", "orch"]),
        }
    }

    fn codes(k: Konto) -> Vec<Code> {
        konto_codes(&Kontolage::Gemessen(Box::new(k)), &K)
    }

    /// Duty 1 as a pure rule over the names of the groups: the closed list, nothing similar, and groups that say
    /// nothing count as an admin group.
    #[test]
    fn groups_of_the_account() {
        let g = |n: &[&str]| -> bool {
            let namen: Vec<String> = n.iter().map(|s| (*s).to_owned()).collect();
            gruppen_admin(Some(namen.as_slice()))
        };
        assert!(!g(&["orch"]));
        assert!(!g(&[
            "orch", "sudoers", "admins", "wheel2", "adm-x", "Sudo", "gid"
        ]));
        for a in super::ADMIN_GRUPPEN {
            assert!(g(&["orch", a]), "{a}");
            assert!(g(&[a, "orch"]), "{a}");
        }
        assert!(gruppen_admin(None));
        assert!(gruppen_admin(Some(&[][..])));
        assert!(g(&["orch", "gid:27"]));
        assert_eq!(
            super::ADMIN_GRUPPEN,
            ["sudo", "wheel", "admin", "root", "adm"]
        );
    }

    #[test]
    fn the_inbox() {
        let k = sauber();
        assert!(eingang_ok(&k, &K));
        for (schreiber, ok) in [
            (&["anker", "orch", "root"][..], true),
            (&["anker"][..], true),
            (&["anker", "orch", "person"][..], false),
            (&["anker", "alle"][..], false),
            (&["anker", "gruppe:5"][..], false),
        ] {
            let mut k = sauber();
            k.eingang.schreibbar = schreiber.iter().map(|s| (*s).to_owned()).collect();
            assert_eq!(eingang_ok(&k, &K), ok, "{schreiber:?}");
        }
        // reading is no duty of the inbox
        let mut k = sauber();
        k.eingang.lesbar.push("alle".into());
        assert!(eingang_ok(&k, &K));
        let mut k = sauber();
        k.eingang.besitzer = "orch".into();
        assert!(!eingang_ok(&k, &K));
        let mut k = sauber();
        k.eingang.verweis = true;
        assert!(!eingang_ok(&k, &K));
        let mut k = sauber();
        k.eingang.vorfahren_ok = false;
        assert!(!eingang_ok(&k, &K));
    }

    /// Section 9.4: processes of the account that cannot be read are a note, never a finding; a measured account, an
    /// account not built and a wrong call have none.
    #[test]
    fn a_note_for_processes_not_measured() {
        let root = r("root", &["root"], &["root"]);
        let einrichtung = |konto: Kontolage| super::Einrichtung {
            hook_programm: root.clone(),
            regeldatei: root.clone(),
            hook_eintrag: root.clone(),
            harness_programm: root.clone(),
            hook_befehl: "/usr/lib/werkbank/werkbank-gate".into(),
            system: Linux,
            installationsordner: String::new(),
            konto,
        };
        let lauf =
            |konto: Kontolage| pruefen(&[OsString::from("pruefen")], &einrichtung(konto), &K);
        let r = lauf(Kontolage::Gemessen(Box::new(sauber())));
        assert_eq!((r.exit, r.codes, r.vermerke), (0, vec![], vec![]));
        let mut k = sauber();
        k.prozesse_gemessen = false;
        let r = lauf(Kontolage::Gemessen(Box::new(k.clone())));
        assert_eq!(
            (r.exit, r.codes, r.vermerke),
            (0, vec![], vec![VERMERK_PROZESSE])
        );
        k.gruppen = Some(vec!["sudo".into()]);
        let r = lauf(Kontolage::Gemessen(Box::new(k)));
        assert_eq!(
            (r.exit, r.codes, r.vermerke),
            (1, vec![Code::KontoAdmin], vec![VERMERK_PROZESSE])
        );
        assert_eq!(lauf(Kontolage::NichtGebaut).vermerke, Vec::<&str>::new());
        let falsch = pruefen(&[], &einrichtung(Kontolage::NichtGebaut), &K);
        assert_eq!((falsch.exit, falsch.vermerke), (64, vec![]));
        assert_eq!(VERMERK_PROZESSE, "vermerk.konto_prozesse_ungemessen");
    }

    #[test]
    fn duties_one_to_three() {
        assert_eq!(codes(sauber()), []);
        assert_eq!(
            konto_codes(&Kontolage::NichtGebaut, &K),
            [Code::KontoNichtGebaut]
        );
        assert_eq!(
            konto_codes(&Kontolage::Stamm(Code::StammRechte), &K),
            [Code::StammRechte]
        );
        let mut k = sauber();
        k.gruppen = Some(vec!["orch".into(), "wheel".into()]);
        assert_eq!(codes(k), [Code::KontoAdmin]);
        let mut k = sauber();
        k.heim.lesbar.push("gruppe:1000".into());
        assert_eq!(codes(k), [Code::KontoLesbar]);
        let mut k = sauber();
        k.heim.besitzer = "person".into();
        assert_eq!(codes(k), [Code::KontoLesbar]);
        let mut k = sauber();
        k.laufordner.schreibbar.push("alle".into());
        assert_eq!(codes(k), [Code::KontoSchreibbar]);
        let mut k = sauber();
        k.laufordner.lesbar.push("person".into());
        assert_eq!(codes(k), [Code::KontoSchreibbar]);
        let mut k = sauber();
        k.eingang.schreibbar.push("person".into());
        assert_eq!(codes(k), [Code::KontoSchreibbar]);
        let mut k = sauber();
        k.gruppen = None;
        k.heim.verweis = true;
        k.laufordner.vorfahren_ok = false;
        assert_eq!(
            codes(k),
            [Code::KontoAdmin, Code::KontoLesbar, Code::KontoSchreibbar]
        );
    }

    /// Review 2, NEU-2: only a program below the core folder is the hook; every other program, starter or not, is not.
    #[test]
    fn only_the_core_folder_is_bound() {
        assert!(gebunden(
            Linux,
            "",
            "/usr/lib/werkbank/werkbank-gate --vor pre"
        ));
        assert!(gebunden(Macos, "", "/Library/Werkbank/bin/wb-gate"));
        for b in [
            "/usr/bin/nohup werkbank-gate",
            "/usr/bin/timeout 5 werkbank-gate",
            "/usr/bin/xargs werkbank-gate",
            "/usr/bin/nice werkbank-gate",
            "/usr/bin/sudo werkbank-gate",
            "/bin/ksh -c werkbank-gate",
            "/bin/tcsh -c werkbank-gate",
            "/usr/bin/ruby /tmp/x.rb",
            "/usr/bin/node /tmp/x.js",
            "/usr/bin/osascript /tmp/x",
            "/usr/lib/werkbank",
            "/usr/lib/werkbank/",
            "/usr/lib/werkbankx/gate",
            "/usr/lib/werkbank/../../bin/sh",
            "/usr/lib/werkbank/sh -c gate",
            "/usr/lib/werkbank/gate $HOME",
            "/Library/Werkbank/bin/wb-gate",
        ] {
            assert!(!gebunden(Linux, "", b), "{b}");
        }
        assert!(!gebunden(Macos, "", "/usr/lib/werkbank/werkbank-gate"));
        assert!(!gebunden(Macos, "", "/library/werkbank/bin/wb-gate"));
        let o = "C:\\Program Files\\agent-workbench\\";
        assert!(gebunden(
            Windows,
            o,
            "\"C:\\Program Files\\agent-workbench\\bin\\wb-gate.exe\" --vor pre"
        ));
        assert!(gebunden(
            Windows,
            o,
            "\"c:\\program files\\Agent-Workbench\\wb-gate.exe\""
        ));
        for b in [
            "C:\\Windows\\System32\\wscript.exe C:\\Users\\p\\x.js",
            "C:\\Windows\\System32\\cscript.exe C:\\x.vbs",
            "C:\\Windows\\System32\\mshta.exe x",
            "C:\\Windows\\System32\\wsl.exe werkbank-gate",
            "C:\\Windows\\System32\\rundll32.exe x,y",
            "\"C:\\Program Files\\agent-workbench\\bin\\cmd.exe\" /c x",
            "\"C:\\Program Files\\agent-workbench-x\\wb-gate.exe\"",
            "\"C:\\Program Files\\agent-workbench\\..\\x\\wb-gate.exe\"",
            "\"C:\\Program Files\\agent-workbench\\bin\\wb-gate.exe",
            "D:\\agent-workbench\\wb-gate.exe",
        ] {
            assert!(!gebunden(Windows, o, b), "{b}");
        }
        // a folder that is not a folder below a drive allows nothing
        for ordner in [
            "",
            "C:\\",
            "C:\\Program Files\\agent-workbench",
            "%ProgramFiles%\\agent-workbench\\",
            "<Installationsordner>\\",
            "C:\\x\\..\\",
        ] {
            let b = format!("{ordner}wb-gate.exe");
            assert!(!gebunden(Windows, ordner, &b), "{ordner}");
        }
        assert!(gebunden(Windows, "C:\\x\\", "C:\\x\\wb-gate.exe"));
    }

    #[test]
    fn absolute_paths() {
        for s in [Linux, Macos] {
            assert!(absolut(s, "/usr/lib/werkbank/werkbank-gate"));
            assert!(absolut(
                s,
                "/usr/lib/werkbank/werkbank-gate --vor pre_tool_use"
            ));
            assert!(!absolut(s, "werkbank-gate"));
            assert!(!absolut(s, ""));
            assert!(!absolut(s, "./gate"));
            assert!(!absolut(s, "%gate"));
            assert!(!absolut(s, "a:\\gate"));
            assert!(!absolut(s, "C:\\Programme\\gate.exe"));
            // a backslash in an argument is a Windows path only
            assert!(!absolut(s, "/usr/lib/werkbank/werkbank-gate a\\b"));
            // starters search by PATH or run a script
            for b in [
                "/usr/bin/env werkbank-gate",
                "/bin/sh -c werkbank-gate",
                "/bin/bash /x",
                "/bin/zsh",
                "/bin/dash",
                "/bin/busybox gate",
                "/usr/bin/python3 /x.py",
                "/usr/bin/perl /x",
                "/bin/SH",
            ] {
                assert!(!absolut(s, b), "{b}");
            }
            // arguments that a shell expands or splits
            for b in [
                "/usr/lib/gate $HOME",
                "/usr/lib/gate `id`",
                "/usr/lib/gate a;b",
                "/usr/lib/gate a|b",
                "/usr/lib/gate ~/x",
                "/usr/lib/gate \"x\"",
                "/usr/lib/gate %X%",
                "/usr/lib/gate  doppelt",
                "/usr/lib/gate ",
                "/usr/lib/../../home/p/gate",
                "/usr//lib/gate",
                "/usr/lib/gate\tx",
                "/usr/$X/gate",
                "/usr/lib/ga%te",
            ] {
                assert!(!absolut(s, b), "{b}");
            }
        }
        assert!(absolut(Windows, "C:\\Programme\\gate.exe"));
        assert!(absolut(Windows, "a:\\gate.exe"));
        assert!(!absolut(Windows, "a:\\gate"));
        assert!(!absolut(Windows, "C:\\x\\.exe"));
        // Win32 strips a trailing dot or space, so such a part names another folder
        for t in ["bin.", "...", ".. ", "bin "] {
            let b = format!("C:\\Programme\\{t}\\gate.exe");
            assert!(!absolut(Windows, &b), "{b}");
        }
        assert!(absolut(Windows, "C:\\Programme\\bin\\gate.exe"));
        assert!(absolut(
            Windows,
            "\"C:\\Program Files\\agent-workbench\\bin\\wb-gate.exe\" --vor x"
        ));
        for b in [
            "%ProgramFiles%\\gate.exe",
            "%USERPROFILE%\\gate.exe",
            "C:\\x\\%TEMP%\\gate.exe",
            "C:gate.exe",
            "/usr/bin/gate",
            "gate.exe",
            "C:\\Program Files\\gate.exe",
            "\"C:\\Program Files\\gate.exe",
            "C:\\Windows\\System32\\cmd.exe /c gate",
            "C:\\x\\PowerShell.EXE gate",
            "C:\\x\\..\\gate.exe",
            "C:\\gate.exe %TEMP%",
            "C:\\gate.exe a&b",
            "C:\\gate.exe a^b",
            "C:\\",
            "C:",
            "C",
            "",
            "1:\\gate.exe",
            "C;\\gate.exe",
            "\"C:\\gate.exe\"x",
            "\"C:\\gate.exe\"--vor",
        ] {
            assert!(!absolut(Windows, b), "{b}");
        }
        // a backslash in an argument is allowed under Windows, a quoted program needs nothing after it
        assert!(absolut(Windows, "C:\\gate.exe C:\\x"));
        assert!(absolut(Windows, "\"C:\\gate.exe\""));
    }
}
