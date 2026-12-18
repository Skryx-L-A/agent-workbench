//! `wb sichern`, `wb wiederherstellen` and `wb sicherung …` (contract `rust/spec/sicherung`, section 3) on every system. The
//! commands stand in the crate `sicherung`; this module only chooses the real system.

use sicherung::befehl::{Ausgabe, ausfuehren as befehl};
use sicherung::{Code, echt};

/// True when the first argument names a command of the backup.
#[must_use]
pub fn ist_befehl(argumente: &[String]) -> bool {
    argumente
        .first()
        .is_some_and(|e| sicherung::befehl::ist_befehl(e))
}

/// Runs the command on the real system. A system that this version does not serve ends with `sich.intern` (70) before any read.
#[must_use]
pub fn ausfuehren(argumente: &[String]) -> Ausgabe {
    match echt::umgebung() {
        Ok(env) => befehl(argumente, env.as_ref()),
        Err(c) => ohne_system(argumente, c),
    }
}

/// The answer without a system: a wrong call stays `sich.aufruf`, every other call ends with `code`.
#[must_use]
pub fn ohne_system(argumente: &[String], code: Code) -> Ausgabe {
    let c = if sicherung::befehl::lesen(argumente).is_err() {
        Code::Aufruf
    } else {
        code
    };
    Ausgabe {
        rc: c.rc(),
        stdout: Vec::new(),
        stderr: vec![c.zeile()],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn a(s: &[&str]) -> Vec<String> {
        s.iter().map(|x| (*x).to_owned()).collect()
    }

    #[test]
    fn auswahl() {
        assert!(ist_befehl(&a(&["sichern"])));
        assert!(ist_befehl(&a(&["wiederherstellen", "x"])));
        assert!(ist_befehl(&a(&["sicherung", "aufraeumen"])));
        assert!(!ist_befehl(&a(&["vorgabe"])));
        assert!(!ist_befehl(&[]));
    }

    // Contract sicherung, section 7.3: not built under Windows; every command ends with `sich.intern` (70), writes nothing on
    // stdout and reads nothing (fail closed). A wrong call stays `sich.aufruf`.
    #[cfg(windows)]
    #[test]
    fn windows_endet_fail_closed() {
        for b in [
            &["sichern"][..],
            &["wiederherstellen", "C:\\x.wbs", "--nur-pruefen"],
            &["wiederherstellen", "--zurueck"],
            &["sicherung", "aufraeumen"],
            &["sicherung", "schluessel", "anlegen"],
            &["sicherung", "schluessel", "ausgeben", "E:\\"],
        ] {
            let x = ausfuehren(&a(b));
            assert_eq!(
                (x.rc, x.stdout, x.stderr),
                (70, Vec::<String>::new(), vec![Code::Intern.zeile()]),
                "{b:?}"
            );
        }
        let y = ausfuehren(&a(&["sichern", "--force"]));
        assert_eq!((y.rc, y.stderr), (64, vec![Code::Aufruf.zeile()]));
    }

    #[test]
    fn ohne_system_bleibt_der_aufruf() {
        let x = ohne_system(&a(&["sichern", "--force"]), Code::Intern);
        assert_eq!((x.rc, x.stderr.clone()), (64, vec![Code::Aufruf.zeile()]));
        let y = ohne_system(&a(&["sichern"]), Code::Intern);
        assert_eq!((y.rc, y.stderr.clone()), (70, vec![Code::Intern.zeile()]));
        assert_eq!(y.stdout, Vec::<String>::new());
    }
}
