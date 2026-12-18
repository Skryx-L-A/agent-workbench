//! The Windows side of the rights of the hook folder (contract 13.4, row for Windows; OPEN 24): whom the check judges for, and
//! the one call into winsys. Every call of the system stands in winsys ([`winsys::schreibbar`], the access check of the person
//! and its app container); this file names only the inputs. cargo-mutants leaves out every `src/sys/windows.rs`
//! (`rust/.cargo/mutants.toml`): it is never compiled under Linux; its cases run in the Windows VM.

use std::path::Path;

use winsys::Sid;

use crate::hook::{Konto, ohne_geraetepfad};

/// Whom the rights are judged for under Windows: the account of the agent (the SID of the person, `konto` of `hook.json`) and
/// the app container SID of the project. `container` is `None` when the hook could not derive it; then every entry counts as
/// writable (fail closed).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Wer {
    /// The SID of the person.
    pub(crate) konto: Sid,
    /// The app container SID of the project.
    pub(crate) container: Option<Sid>,
    /// The rights are judged for the token of this process itself, its person and its app container
    /// ([`winsys::schreibbar_fuer_prozess`]): the trusted git of the system (contract 13.3). `konto` and `container` are then
    /// those of the token.
    pub(crate) prozess: bool,
}

/// The account under Windows: a SID in text form (`S-1-5-21-…`, [`Sid::aus_text`]); a SID of app packages (authority 15) is
/// never the account of a person.
pub(crate) fn konto_lesen(text: &str) -> Option<Sid> {
    Sid::aus_text(text).ok().filter(|s| s.autoritaet() != 15)
}

/// The start check: the account and `--container`, which must be the SID of one app container (`S-1-15-2-` and seven numbers).
pub(crate) fn wer(konto: &Konto, container: &str) -> Option<Wer> {
    let container = Sid::aus_text(container)
        .ok()
        .filter(Sid::ist_appcontainer)?;
    Some(Wer {
        konto: konto.clone(),
        container: Some(container),
        prozess: false,
    })
}

/// The hook: the app container SID derived as the starter derives it, from the root of the work tree `baum` (folder key of the
/// final path of its handle, name of the container of the person and that key, SID of the name). Derived, not measured: whether
/// it is the SID of the starter, also for a work tree outside the project folder, is OPEN in the contract. Any error leaves
/// `container` empty (fail closed).
pub(crate) fn wer_im_hook(konto: &Konto, baum: &Path) -> Wer {
    let container = std::fs::canonicalize(baum)
        .ok()
        .as_deref()
        .and_then(Path::to_str)
        .and_then(ohne_geraetepfad)
        .and_then(|p| winsys::ordner_oeffnen(Path::new(p)).ok())
        .and_then(|g| winsys::ordner_schluessel_von(&g).ok())
        .and_then(|k| winsys::appcontainer_name(konto, &k).ok())
        .and_then(|n| winsys::appcontainer_sid(&n).ok());
    Wer {
        konto: konto.clone(),
        container,
        prozess: false,
    }
}

/// Whom the trusted git of the system is judged for (contract 13.3): the person and the app container of the token of this
/// process ([`winsys::prozess_konto`]). `None` when the token cannot be read (fail closed: no git is trusted, and every call
/// ends with `et.intern`).
pub(crate) fn wer_des_prozesses() -> Option<Wer> {
    wer_aus_token(winsys::prozess_konto())
}

/// [`wer_des_prozesses`] for the answer `token` of the token.
fn wer_aus_token(token: Result<(Sid, Option<Sid>), winsys::Fehler>) -> Option<Wer> {
    let (konto, container) = token.ok()?;
    Some(Wer {
        konto,
        container,
        prozess: true,
    })
}

/// Whether the entry `pfad` (resolved, as `std::fs::canonicalize` gives it) is writable for `wer`, or its rights cannot be
/// read (fail closed). With `oben` it is a folder above the hook folder.
pub(crate) fn schreibbar(pfad: &Path, wer: &Wer, oben: bool) -> bool {
    let Some(text) = pfad.to_str().and_then(ohne_geraetepfad) else {
        return true;
    };
    if wer.prozess {
        return winsys::schreibbar_fuer_prozess(Path::new(text), oben).unwrap_or(true);
    }
    winsys::schreibbar(Path::new(text), &wer.konto, wer.container.as_ref(), oben).unwrap_or(true)
}

/// The cases of contract 13.4 for Windows on real access lists. They run only in the Windows VM: each one works in an own
/// throwaway folder below the temporary folder, sets its list with `icacls` and changes nothing else. The folder is removed at
/// the end through `FILE_DELETE_CHILD` of the temporary folder, which the person holds, even where the list of the folder
/// itself takes every right from the person.
#[cfg(test)]
mod tests {
    use std::path::PathBuf;
    use std::process::Command;

    use super::*;

    /// A SID in the form of one app container (`S-1-15-2-` and seven numbers): a test value, no profile.
    const TEST_CONTAINER: &str = "S-1-15-2-11-12-13-14-15-16-17";
    /// The administrators and `SYSTEM` with full control, `OWNER RIGHTS` (`S-1-3-4`) with reading only, so the owner (the
    /// person who made the folder) loses `WRITE_DAC`, which the system gives an owner without such an entry.
    const NUR_VERWALTUNG: [&str; 3] = [
        "*S-1-5-32-544:(OI)(CI)F",
        "*S-1-5-18:(OI)(CI)F",
        "*S-1-3-4:(OI)(CI)RX",
    ];

    /// A throwaway folder, resolved as `std::fs::canonicalize` gives it.
    struct Ordner(PathBuf);

    impl Ordner {
        fn neu(name: &str) -> Self {
            let p = std::env::temp_dir().join(format!("et-acl-{name}-{}", std::process::id()));
            std::fs::create_dir(&p).expect("new folder");
            Self(std::fs::canonicalize(&p).expect("resolved"))
        }

        /// Replaces the list: nothing from above, exactly `erlaubt`, then the denials `verboten` (`icacls` puts a denial
        /// in front of every allowing entry).
        fn liste(&self, erlaubt: &[String], verboten: &[String]) {
            let text = self
                .0
                .to_str()
                .and_then(ohne_geraetepfad)
                .expect("drive path");
            let mut c = Command::new("icacls");
            c.arg(text)
                .arg("/inheritance:r")
                .arg("/grant:r")
                .args(erlaubt);
            if !verboten.is_empty() {
                c.arg("/deny").args(verboten);
            }
            assert!(c.status().expect("icacls").success(), "icacls");
        }
    }

    impl Drop for Ordner {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir(&self.0);
        }
    }

    /// The person of this process and [`TEST_CONTAINER`].
    fn test_wer() -> Wer {
        wer(&person(), TEST_CONTAINER).expect("account and container")
    }

    fn person() -> Sid {
        winsys::eigene_sid().expect("own SID")
    }

    fn verwaltung_und(mehr: &[String]) -> Vec<String> {
        NUR_VERWALTUNG
            .iter()
            .map(|s| (*s).to_owned())
            .chain(mehr.iter().cloned())
            .collect()
    }

    /// An elevated token holds the administrators, who may write: there a folder of the administrators is writable for the
    /// person, as it should be.
    fn erhoeht() -> bool {
        winsys::erhoeht().expect("elevation")
    }

    /// A folder that only the administrators and `SYSTEM` may write: not writable (red before the build: every entry was
    /// writable under Windows).
    #[test]
    fn nur_verwaltung_schreibt() {
        let o = Ordner::neu("verwaltung");
        o.liste(
            &verwaltung_und(&[format!("*{}:(OI)(CI)RX", person().text())]),
            &[],
        );
        assert_eq!(schreibbar(&o.0, &test_wer(), false), erhoeht());
        assert_eq!(schreibbar(&o.0, &test_wer(), true), erhoeht());
    }

    /// An allowing entry with a right to write for the SID of the person: writable.
    #[test]
    fn eintrag_fuer_die_person() {
        let o = Ordner::neu("person");
        o.liste(&verwaltung_und(&[format!("*{}:(W)", person().text())]), &[]);
        assert!(schreibbar(&o.0, &test_wer(), false));
    }

    /// An allowing entry only for the app container, without a right to write for the person: the system judges an app
    /// container as the person and the container together, so the container alone does not write, and the entry is not
    /// writable (with an elevated token the administrators write in both checks). ALL APPLICATION PACKAGES counts the same.
    #[test]
    fn eintrag_nur_fuer_den_container() {
        let o = Ordner::neu("container");
        o.liste(
            &verwaltung_und(&[
                format!("*{}:(OI)(CI)RX", person().text()),
                format!("*{TEST_CONTAINER}:(W)"),
            ]),
            &[],
        );
        assert_eq!(schreibbar(&o.0, &test_wer(), false), erhoeht());
        let p = Ordner::neu("pakete");
        p.liste(
            &verwaltung_und(&[
                format!("*{}:(OI)(CI)RX", person().text()),
                "*S-1-15-2-1:(W)".to_owned(),
            ]),
            &[],
        );
        assert_eq!(schreibbar(&p.0, &test_wer(), false), erhoeht());
    }

    /// A denial for the person in front of its grant: the system denies, not writable. A denial for the container in front
    /// of its grant: writable, because the system does not enforce a denial of the package part beside a grant (contract
    /// windows-einschluss, measured 13.12.2026).
    #[test]
    fn verbot_vor_erlauben() {
        let o = Ordner::neu("verbot-person");
        let p = person().text();
        o.liste(
            &verwaltung_und(&[format!("*{p}:(OI)(CI)RX"), format!("*{p}:(W)")]),
            &[format!("*{p}:(W)")],
        );
        assert_eq!(schreibbar(&o.0, &test_wer(), false), erhoeht());
        let c = Ordner::neu("verbot-container");
        c.liste(
            &verwaltung_und(&[format!("*{p}:(OI)(CI)RX"), format!("*{TEST_CONTAINER}:(W)")]),
            &[format!("*{TEST_CONTAINER}:(W)")],
        );
        assert!(schreibbar(&c.0, &test_wer(), false));
    }

    /// Rights that cannot be read (no `READ_CONTROL` for the person), a missing entry, another account than the token and a
    /// path that is no resolved path: writable (fail closed).
    #[test]
    fn nicht_lesbar_und_fremd() {
        let o = Ordner::neu("unlesbar");
        o.liste(
            &[
                "*S-1-5-32-544:(OI)(CI)F".to_owned(),
                "*S-1-5-18:(OI)(CI)F".to_owned(),
                "*S-1-3-4:(RD)".to_owned(),
            ],
            &[],
        );
        // not elevated: no READ_CONTROL, the list cannot be read; elevated: the administrators write
        assert!(schreibbar(&o.0, &test_wer(), false));
        assert!(schreibbar(&o.0.join("fehlt"), &test_wer(), false));
        let v = Ordner::neu("fremd");
        v.liste(
            &verwaltung_und(&[format!("*{}:(OI)(CI)RX", person().text())]),
            &[],
        );
        let anders = wer(
            &Sid::aus_text("S-1-5-21-1-2-3-1001").expect("test SID"),
            TEST_CONTAINER,
        )
        .expect("form");
        assert!(schreibbar(&v.0, &anders, false));
        let ohne_container = Wer {
            konto: person(),
            container: None,
            prozess: false,
        };
        assert!(schreibbar(&v.0, &ohne_container, false));
        let roh = PathBuf::from(r"C:\Windows");
        assert!(schreibbar(&roh, &test_wer(), true));
    }

    /// A folder above the hook folder where the person may only add: not writable as a folder above (the counterpart of the
    /// sticky bit), writable as the hook folder itself.
    #[test]
    fn oben_zaehlt_nur_ersetzen() {
        let o = Ordner::neu("oben");
        o.liste(
            &verwaltung_und(&[format!("*{}:(RX,WD,AD)", person().text())]),
            &[],
        );
        assert_eq!(schreibbar(&o.0, &test_wer(), true), erhoeht());
        assert!(schreibbar(&o.0, &test_wer(), false));
    }

    /// The token of the process: a token that cannot be read gives no account, so no git of the system is trusted
    /// (`et.intern`); a read token judges for itself, with its container.
    #[test]
    fn wer_aus_dem_token() {
        assert_eq!(wer_aus_token(Err(winsys::Fehler::Os(5))), None);
        assert_eq!(wer_aus_token(Err(winsys::Fehler::System)), None);
        let c = Sid::aus_text(TEST_CONTAINER).expect("form");
        let w = wer_aus_token(Ok((person(), Some(c.clone())))).expect("account");
        assert!(w.prozess);
        assert_eq!(w.konto, person());
        assert_eq!(w.container, Some(c));
        assert_eq!(
            wer_aus_token(Ok((person(), None))).map(|w| w.container),
            Some(None)
        );
    }

    /// The forms of the account and of `--container`.
    #[test]
    fn formen() {
        assert!(konto_lesen("S-1-5-21-1-2-3-1001").is_some());
        for t in ["501", "S-1-15-2-1", TEST_CONTAINER, "s-1-5-18", ""] {
            assert!(konto_lesen(t).is_none(), "{t}");
        }
        let k = person();
        assert!(wer(&k, TEST_CONTAINER).is_some());
        for t in [
            "S-1-15-2-1",
            "S-1-5-18",
            "S-1-15-3-1024-1-2-3-4-5-6-7-8",
            "x",
        ] {
            assert!(wer(&k, t).is_none(), "{t}");
        }
    }
}
