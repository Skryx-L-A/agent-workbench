//! The shell around the decision: the call, the files and stdin, and the answer. `main` only collects the arguments.
//!
//! A panic is answered by a panic hook, not by `catch_unwind`: the hook runs before the stack unwinds and also before an abort,
//! so the answer is the same with `panic = "unwind"` and with `panic = "abort"`. It writes no part of the panic, never a value
//! of the input, and ends the process with rc 70 and `et.intern`.

use std::ffi::{OsStr, OsString};
use std::fs::File;
use std::io::{self, Read, Write};
use std::panic;
use std::path::Path;
use std::process;

use crate::aufruf::{self, Aufruf, PreReceiveAufruf, PushAufruf, UmstellenAufruf};
use crate::ausgabe::Ausgang;
use crate::code::Code;
use crate::eingabe::Eingabe;
use crate::entscheid::entscheide_mit;
use crate::json;
use crate::optionen::Optionen;

/// The most bytes of stdin: 64 MiB.
pub const GRENZE: usize = 67_108_864;

/// The most bytes of the options file, the duty file and the file of used approvals.
pub const DATEI_GRENZE: usize = 16 * 1024 * 1024;

/// The calls that need the repository and the account: the hooks `pre-push` and `pre-commit` (contract section 13.3), the start
/// check (section 13.4), the command `push` (13.6) and the step `einrichtung-umstellen` (13.7). They are not part of the core;
/// the program calls them through this interface.
pub trait Anschluss {
    /// `hook pre-push <remote-name> <remote-url>`: builds the input from the repository and decides. `stdin` carries the refs.
    fn hook_pre_push(&self, remote: &OsStr, url: &OsStr, stdin: &mut dyn Read) -> Ausgang;

    /// `hook pre-commit`: the marking of AI content (A77) over the staged files of the repository of the current folder.
    fn hook_pre_commit(&self) -> Ausgang;

    /// `hook pre-receive --optionen <pfad> [...]` on the git server (section 13.8): builds the input of every line of `stdin`
    /// from the repository of the current folder and decides over the whole push. Without its own implementation a connection
    /// refuses with `et.intern` (fail closed).
    fn hook_pre_receive(&self, _aufruf: &PreReceiveAufruf, _stdin: &mut dyn Read) -> Ausgang {
        Ausgang::fehler(Code::Intern)
    }

    /// `einrichtung-pruefen --hookordner <pfad> --repo <pfad> --konto <kennung>`; under Windows also `--container <sid>`.
    fn einrichtung_pruefen(
        &self,
        hookordner: &Path,
        repo: &Path,
        konto: &OsStr,
        container: Option<&OsStr>,
    ) -> Ausgang;

    /// `push --hookordner <pfad> --repo <pfad> --url <url> --quelle <ref> --ziel <ref>` (section 13.6).
    fn push(&self, aufruf: &PushAufruf) -> Ausgang;

    /// `einrichtung-umstellen --hookordner <pfad> --repo <pfad> [--hookpfad-setzen]` (section 13.7). Without its own
    /// implementation a connection refuses with `et.intern` (fail closed).
    fn einrichtung_umstellen(&self, _aufruf: &UmstellenAufruf) -> Ausgang {
        Ausgang::fehler(Code::Intern)
    }
}

/// A connection without these calls, for the tests of the core: each refuses with `et.intern` (rc 70). The program uses
/// [`crate::hook::Gebaut`].
#[derive(Debug, Clone, Copy, Default)]
pub struct NichtGebaut;

impl Anschluss for NichtGebaut {
    fn hook_pre_push(&self, _remote: &OsStr, _url: &OsStr, _stdin: &mut dyn Read) -> Ausgang {
        Ausgang::fehler(Code::Intern)
    }

    fn hook_pre_commit(&self) -> Ausgang {
        Ausgang::fehler(Code::Intern)
    }

    fn einrichtung_pruefen(
        &self,
        _hookordner: &Path,
        _repo: &Path,
        _konto: &OsStr,
        _container: Option<&OsStr>,
    ) -> Ausgang {
        Ausgang::fehler(Code::Intern)
    }

    fn push(&self, _aufruf: &PushAufruf) -> Ausgang {
        Ausgang::fehler(Code::Intern)
    }
}

/// Reads a regular file of at most `grenze` bytes; `None` for anything else.
pub(crate) fn datei_lesen(pfad: &Path, grenze: usize) -> Option<Vec<u8>> {
    let datei = File::open(pfad).ok()?;
    if !datei.metadata().ok()?.is_file() {
        return None;
    }
    let mut inhalt = Vec::new();
    datei
        .take(grenze as u64 + 1)
        .read_to_end(&mut inhalt)
        .ok()?;
    (inhalt.len() <= grenze).then_some(inhalt)
}

/// The used identifiers of approvals: a JSON list of texts.
pub(crate) fn verbraucht_lesen(pfad: &Path) -> Option<Vec<String>> {
    let wert = json::lesen(&datei_lesen(pfad, DATEI_GRENZE)?).ok()?;
    wert.as_array()?
        .iter()
        .map(|k| k.as_str().map(str::to_owned))
        .collect()
}

/// The path next to `pfad` with `endung` appended to the file name: the lock (`.sperre`) and the new list (`.neu`).
fn nachbar(pfad: &Path, endung: &str) -> Option<std::path::PathBuf> {
    let mut name = pfad.file_name()?.to_os_string();
    name.push(endung);
    Some(pfad.with_file_name(name))
}

/// Enters `kennung` as used in the list at `pfad` before the push goes on (contract 6.3, F3). An exclusive lock on the file
/// `<list>.sperre` holds from reading to writing; the new list goes to `<list>.neu`, is synced and renamed over the list, so a
/// reader sees the old or the new list, never a part. `et.freigabe_verbraucht` when the list already holds `kennung` (a second
/// push with the same approval that read the list before the first entered it); `et.intern` when the list is missing or cannot be
/// read or written. The push then ends with a refusal, never without the entry (fail closed).
pub(crate) fn verbrauch_eintragen(pfad: &Path, kennung: &str) -> Result<(), Code> {
    let sperre = File::options()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .open(nachbar(pfad, ".sperre").ok_or(Code::Intern)?)
        .map_err(|_| Code::Intern)?;
    sperre.lock().map_err(|_| Code::Intern)?;
    let mut liste = verbraucht_lesen(pfad).ok_or(Code::Intern)?;
    if liste.iter().any(|k| k == kennung) {
        return Err(Code::FreigabeVerbraucht);
    }
    liste.push(kennung.to_owned());
    let mut text = serde_json::to_vec(&liste).map_err(|_| Code::Intern)?;
    text.push(b'\n');
    let neu = nachbar(pfad, ".neu").ok_or(Code::Intern)?;
    // Under the lock a file `.neu` is left over from a broken run; it goes, and a link there is never followed. When it cannot
    // go, it stays, and `create_new` below fails on it.
    let _ = std::fs::remove_file(&neu);
    let mut datei = File::options()
        .write(true)
        .create_new(true)
        .open(&neu)
        .map_err(|_| Code::Intern)?;
    // The new list gets the mode of the old one (D5), 0600 without one; the owner stays the one of the hook.
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt as _;
        let modus = std::fs::metadata(pfad).map_or(0o600, |m| m.permissions().mode() & 0o777);
        datei
            .set_permissions(std::fs::Permissions::from_mode(modus))
            .map_err(|_| Code::Intern)?;
    }
    datei.write_all(&text).map_err(|_| Code::Intern)?;
    datei.sync_all().map_err(|_| Code::Intern)?;
    std::fs::rename(&neu, pfad).map_err(|_| Code::Intern)
}

/// Test build only: a panic of the main thread when the environment names it. The unit tests and the feature `pruefbau` (the
/// cases against the built program) compile it; the delivered program holds neither this function nor the name.
#[cfg(any(test, feature = "pruefbau"))]
fn testpanik() {
    assert!(
        std::env::var_os("WB_EXPORT_TOR_TESTPANIK").is_none(),
        "testpanik"
    );
}

/// Stages 2 to 19 of contract section 8 for `pruefe`.
fn pruefe(
    seite: crate::eingabe::Seite,
    optionen: &Path,
    pflichten: Option<&Path>,
    verbraucht: Option<&Path>,
    stdin: impl Read,
) -> Ausgang {
    let Some(optionen) =
        datei_lesen(optionen, DATEI_GRENZE).and_then(|roh| Optionen::laden(&roh).ok())
    else {
        return Ausgang::fehler(Code::VorgabeUngueltig);
    };
    let mut roh = Vec::new();
    if stdin.take(GRENZE as u64 + 1).read_to_end(&mut roh).is_err() {
        return Ausgang::fehler(Code::Eingabe);
    }
    #[cfg(any(test, feature = "pruefbau"))]
    testpanik();
    if roh.len() > GRENZE {
        return Ausgang::fehler(Code::EingabeGross);
    }
    let eingabe = match Eingabe::lesen(&roh, seite) {
        Ok(e) => e,
        Err(code) => return Ausgang::fehler(code),
    };
    drop(roh);
    // An approval needs the list of used ones: without `--verbraucht` the same approval would pass again (fail closed).
    if eingabe.freigabe.is_some() && verbraucht.is_none() {
        return Ausgang::fehler(Code::Eingabe);
    }
    let verbraucht = match verbraucht {
        None => Vec::new(),
        Some(pfad) => match verbraucht_lesen(pfad) {
            Some(k) => k,
            None => return Ausgang::fehler(Code::Eingabe),
        },
    };
    let holen = || pflichten.and_then(|p| datei_lesen(p, DATEI_GRENZE));
    Ausgang::entschieden(&entscheide_mit(&eingabe, &optionen, holen, &verbraucht))
}

/// The answer of the program to a call, without writing it.
#[must_use]
pub fn ausgang_von(
    argumente: &[OsString],
    anschluss: &dyn Anschluss,
    mut stdin: impl Read,
) -> Ausgang {
    let Some(aufruf) = aufruf::lesen(argumente) else {
        return Ausgang::aufruf();
    };
    match aufruf {
        Aufruf::Version => Ausgang::version(),
        Aufruf::Pruefe {
            seite,
            optionen,
            pflichten,
            verbraucht,
        } => pruefe(
            seite,
            &optionen,
            pflichten.as_deref(),
            verbraucht.as_deref(),
            stdin,
        ),
        Aufruf::HookPrePush { remote, url } => anschluss.hook_pre_push(&remote, &url, &mut stdin),
        Aufruf::HookPreCommit => anschluss.hook_pre_commit(),
        Aufruf::HookPreReceive(a) => anschluss.hook_pre_receive(&a, &mut stdin),
        Aufruf::EinrichtungPruefen {
            hookordner,
            repo,
            konto,
            container,
        } => anschluss.einrichtung_pruefen(&hookordner, &repo, &konto, container.as_deref()),
        Aufruf::Push(p) => anschluss.push(&p),
        Aufruf::EinrichtungUmstellen(u) => anschluss.einrichtung_umstellen(&u),
    }
}

/// Writes stdout and stderr and returns the exit code. When the line on stdout reaches no reader, a decision that would end with
/// rc 0 ends with rc 70 instead (fail closed); a refusal keeps its code. A failing write on stderr changes nothing.
fn schreiben_in(aus: &mut dyn Write, fehler: &mut dyn Write, ausgang: &Ausgang) -> u8 {
    let angekommen = aus
        .write_all(ausgang.stdout.as_bytes())
        .and_then(|()| aus.flush())
        .is_ok();
    let _ = fehler
        .write_all(ausgang.stderr.as_bytes())
        .and_then(|()| fehler.flush());
    if angekommen || ausgang.rc != 0 {
        ausgang.rc
    } else {
        Code::Intern.rc()
    }
}

/// The panic hook: writes the answer to a panic and ends the process with its exit code, without any part of the panic.
fn panik() -> ! {
    let ausgang = Ausgang::fehler(Code::Intern);
    let rc = schreiben_in(&mut io::stdout().lock(), &mut io::stderr().lock(), &ausgang);
    process::exit(i32::from(rc))
}

/// Runs the program with the arguments after its name and returns its exit code. Its first act is the panic hook.
#[must_use]
pub fn ausfuehren(argumente: &[OsString], anschluss: &dyn Anschluss) -> u8 {
    panic::set_hook(Box::new(|_| panik()));
    let ausgang = ausgang_von(argumente, anschluss, io::stdin().lock());
    schreiben_in(&mut io::stdout().lock(), &mut io::stderr().lock(), &ausgang)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;
    use std::path::PathBuf;

    struct Ordner(PathBuf);

    impl Ordner {
        fn neu(name: &str) -> Self {
            let p =
                std::env::temp_dir().join(format!("wb-exporttor-test-{}-{name}", process::id()));
            let _ = std::fs::remove_dir_all(&p);
            std::fs::create_dir_all(&p).expect("test folder");
            Self(p)
        }

        fn datei(&self, name: &str, inhalt: &[u8]) -> PathBuf {
            let p = self.0.join(name);
            std::fs::write(&p, inhalt).expect("test file");
            p
        }
    }

    impl Drop for Ordner {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    const PFLICHT: &str =
        r#"{"entwurf_sperrt":true,"entwurfsmarkierung":false,"fassung":1,"ki_kennzeichnung":{}}"#;
    const OPT: &str = r#"{"push_tor":{"zielrepos":["git.example.invalid/team/produkt"]}}"#;

    fn eingabe(inhalt: &str) -> String {
        format!(
            r#"{{"fassung":1,"seite":"push","projekt":"p1","kunde":null,"ziel":{{"url":"https://git.example.invalid/team/produkt.git","zweig":"feature/x","hauptzweig":"main"}},"commits":[{{"hash":"{}","nachricht":"PRJ-1 Text","autor":{{"name":"Mira Muster","mail":"mira.muster@example.invalid"}},"committer":{{"name":"Mira Muster","mail":"mira.muster@example.invalid"}}}}],"aenderungen":[{{"pfad":"src/lib.rs","art":"neu","inhalt":{{"text":{inhalt:?}}}}}],"freigabe":null}}"#,
            "1".repeat(40)
        )
    }

    fn a(teile: &[&OsStr]) -> Vec<OsString> {
        teile.iter().map(|t| (*t).to_owned()).collect()
    }

    fn lauf(
        ordner: &Ordner,
        seite: &str,
        optionen: &[u8],
        pflichten: Option<&[u8]>,
        stdin: &[u8],
    ) -> Ausgang {
        let o = ordner.datei("optionen.json", optionen);
        let mut args = a(&[
            OsStr::new("pruefe"),
            OsStr::new("--seite"),
            OsStr::new(seite),
            OsStr::new("--optionen"),
            o.as_os_str(),
        ]);
        if let Some(p) = pflichten {
            args.extend(a(&[
                OsStr::new("--pflichten"),
                ordner.datei("pflichten.json", p).as_os_str(),
            ]));
        }
        ausgang_von(&args, &NichtGebaut, stdin)
    }

    #[test]
    fn erlaubt_und_abgelehnt() {
        let o = Ordner::neu("erlaubt");
        let r = lauf(
            &o,
            "push",
            OPT.as_bytes(),
            Some(PFLICHT.as_bytes()),
            eingabe("fn a() {}\n").as_bytes(),
        );
        assert_eq!((r.rc, r.stderr.as_str()), (0, ""));
        assert!(
            r.stdout
                .starts_with("{\"entscheidung\":\"erlaubt\",\"code\":null"),
            "{}",
            r.stdout
        );
        let r = lauf(
            &o,
            "push",
            OPT.as_bytes(),
            Some(PFLICHT.as_bytes()),
            eingabe(concat!(
                "-----",
                "BEGIN \
                PRIVATE KEY-----\n"
            ))
            .as_bytes(),
        );
        assert_eq!(
            (r.rc, r.stderr.as_str()),
            (1, "wb-export-tor: et.geheimnis\n")
        );
        assert!(r.stdout.contains("\"art\":\"pem-kopf\""), "{}", r.stdout);
    }

    #[test]
    fn optionen_pflichten_und_eingabe_fehler() {
        let o = Ordner::neu("fehler");
        let ein = eingabe("x\n");
        assert_eq!(
            lauf(&o, "push", b"{", Some(PFLICHT.as_bytes()), ein.as_bytes()).rc,
            66
        );
        assert_eq!(
            lauf(&o, "push", OPT.as_bytes(), Some(b"{"), ein.as_bytes()).stderr,
            "wb-export-tor: et.pflichten_ungueltig\n"
        );
        assert_eq!(
            lauf(&o, "push", OPT.as_bytes(), None, ein.as_bytes()).rc,
            66
        );
        assert_eq!(
            lauf(&o, "push", OPT.as_bytes(), Some(PFLICHT.as_bytes()), b"{").rc,
            65
        );
        assert_eq!(
            lauf(
                &o,
                "export",
                OPT.as_bytes(),
                Some(PFLICHT.as_bytes()),
                ein.as_bytes()
            )
            .rc,
            65
        );
        // The options come first: they are checked before the input is read.
        assert_eq!(
            lauf(&o, "push", b"{", Some(PFLICHT.as_bytes()), b"{").stderr,
            "wb-export-tor: et.vorgabe_ungueltig\n"
        );
        // No target listed: the duty file is not read, so a missing one is no error.
        assert_eq!(
            lauf(&o, "push", b"{}", None, ein.as_bytes())
                .stdout
                .split(',')
                .next(),
            Some("{\"entscheidung\":\"nicht_eingetragen\"")
        );
        // The options file is missing, or is a folder.
        let args = a(&[
            OsStr::new("pruefe"),
            OsStr::new("--seite"),
            OsStr::new("push"),
            OsStr::new("--optionen"),
            o.0.join("fehlt").as_os_str(),
        ]);
        assert_eq!(ausgang_von(&args, &NichtGebaut, ein.as_bytes()).rc, 66);
        let args = a(&[
            OsStr::new("pruefe"),
            OsStr::new("--seite"),
            OsStr::new("push"),
            OsStr::new("--optionen"),
            o.0.as_os_str(),
        ]);
        assert_eq!(ausgang_von(&args, &NichtGebaut, ein.as_bytes()).rc, 66);
    }

    #[test]
    fn eingabe_gross() {
        let o = Ordner::neu("gross");
        let mut ein = eingabe("x\n").into_bytes();
        // Exactly the limit reaches the check of the input (which refuses the filler as JSON); one byte more is too large.
        ein.resize(GRENZE, b' ');
        assert_eq!(
            lauf(&o, "push", OPT.as_bytes(), Some(PFLICHT.as_bytes()), &ein).rc,
            0
        );
        ein.push(b' ');
        let r = lauf(&o, "push", OPT.as_bytes(), Some(PFLICHT.as_bytes()), &ein);
        assert_eq!(
            (r.rc, r.stderr.as_str()),
            (65, "wb-export-tor: et.eingabe_gross\n")
        );
    }

    #[test]
    fn verbraucht() {
        let o = Ordner::neu("verbraucht");
        let opt = o.datei("optionen.json", OPT.as_bytes());
        let pfl = o.datei("pflichten.json", PFLICHT.as_bytes());
        let ein = eingabe("x\n").replace("feature/x", "main");
        let frei = format!(
            r#""freigabe":{{"kennung":"fg-1","hash":"{}","ziel":"git.example.invalid/team/produkt","zweig":"main"}}"#,
            "1".repeat(40)
        );
        let ein = ein.replace("\"freigabe\":null", &frei);
        let rufe = |v: Option<&[u8]>| {
            let mut args = a(&[
                OsStr::new("pruefe"),
                OsStr::new("--seite"),
                OsStr::new("push"),
                OsStr::new("--optionen"),
                opt.as_os_str(),
                OsStr::new("--pflichten"),
                pfl.as_os_str(),
            ]);
            if let Some(v) = v {
                args.extend(a(&[
                    OsStr::new("--verbraucht"),
                    o.datei("verbraucht.json", v).as_os_str(),
                ]));
            }
            ausgang_von(&args, &NichtGebaut, ein.as_bytes())
        };
        // An approval without the list of used ones is refused (fail closed).
        let r = rufe(None);
        assert_eq!(
            (r.rc, r.stderr.as_str()),
            (65, "wb-export-tor: et.eingabe\n"),
            "{}",
            r.stdout
        );
        let r = rufe(Some(b"[]"));
        assert_eq!(r.rc, 0, "{}", r.stdout);
        assert!(r.stdout.ends_with("\"freigabe\":\"fg-1\"}\n"));
        assert_eq!(rufe(Some(br#"["fg-0"]"#)).rc, 0);
        assert_eq!(
            rufe(Some(br#"["fg-1"]"#)).stderr,
            "wb-export-tor: et.freigabe_verbraucht\n"
        );
        for schlecht in [
            &b"{"[..],
            b"{}",
            b"[1]",
            b"[\"a\",\"a\"",
            b"",
            b"[] x",
            b"[\"a\"] [\"b\"]",
        ] {
            assert_eq!(
                rufe(Some(schlecht)).stderr,
                "wb-export-tor: et.eingabe\n",
                "{schlecht:?}"
            );
        }
        // A named file that is missing is an error too.
        let args = a(&[
            OsStr::new("pruefe"),
            OsStr::new("--seite"),
            OsStr::new("push"),
            OsStr::new("--optionen"),
            opt.as_os_str(),
            OsStr::new("--verbraucht"),
            o.0.join("fehlt").as_os_str(),
        ]);
        assert_eq!(ausgang_von(&args, &NichtGebaut, ein.as_bytes()).rc, 65);
    }

    #[test]
    fn aufruf_ungueltig_liest_nichts() {
        struct Zaehler(RefCell<u32>);
        impl Read for &Zaehler {
            fn read(&mut self, _: &mut [u8]) -> io::Result<usize> {
                *self.0.borrow_mut() += 1;
                Ok(0)
            }
        }
        let z = Zaehler(RefCell::new(0));
        let r = ausgang_von(
            &a(&[
                OsStr::new("pruefe"),
                OsStr::new("--seite"),
                OsStr::new("zug"),
            ]),
            &NichtGebaut,
            &z,
        );
        assert_eq!(
            (r.rc, r.stdout.as_str(), r.stderr.as_str()),
            (64, "", "wb-export-tor: et.aufruf\n")
        );
        assert_eq!(*z.0.borrow(), 0);
        let r = ausgang_von(&a(&[OsStr::new("--version")]), &NichtGebaut, &z);
        assert_eq!(r, Ausgang::version());
        assert_eq!(*z.0.borrow(), 0);
    }

    struct Attrappe(RefCell<Vec<String>>);

    impl Anschluss for Attrappe {
        fn hook_pre_push(&self, remote: &OsStr, url: &OsStr, stdin: &mut dyn Read) -> Ausgang {
            let mut rest = String::new();
            stdin.read_to_string(&mut rest).expect("stdin");
            self.0.borrow_mut().push(format!(
                "hook {} {} {rest}",
                remote.to_string_lossy(),
                url.to_string_lossy()
            ));
            Ausgang {
                rc: 3,
                stdout: "h\n".to_owned(),
                stderr: String::new(),
            }
        }

        fn hook_pre_commit(&self) -> Ausgang {
            self.0.borrow_mut().push("vor-commit".to_owned());
            Ausgang {
                rc: 6,
                stdout: "c\n".to_owned(),
                stderr: String::new(),
            }
        }

        fn einrichtung_pruefen(
            &self,
            hookordner: &Path,
            repo: &Path,
            konto: &OsStr,
            _container: Option<&OsStr>,
        ) -> Ausgang {
            self.0.borrow_mut().push(format!(
                "einrichtung {} {} {}",
                hookordner.display(),
                repo.display(),
                konto.to_string_lossy()
            ));
            Ausgang {
                rc: 4,
                stdout: "e\n".to_owned(),
                stderr: String::new(),
            }
        }

        fn push(&self, aufruf: &PushAufruf) -> Ausgang {
            self.0.borrow_mut().push(format!(
                "push {} {} {} {} {}",
                aufruf.hookordner.display(),
                aufruf.repo.display(),
                aufruf.url,
                aufruf.quelle,
                aufruf.ziel
            ));
            Ausgang {
                rc: 5,
                stdout: "p\n".to_owned(),
                stderr: String::new(),
            }
        }

        fn einrichtung_umstellen(&self, aufruf: &UmstellenAufruf) -> Ausgang {
            self.0.borrow_mut().push(format!(
                "umstellen {} {} {}",
                aufruf.hookordner.display(),
                aufruf.repo.display(),
                aufruf.hookpfad_setzen
            ));
            Ausgang {
                rc: 6,
                stdout: "u\n".to_owned(),
                stderr: String::new(),
            }
        }
    }

    #[test]
    fn hook_und_einrichtung_gehen_durch_den_anschluss() {
        let at = Attrappe(RefCell::new(Vec::new()));
        let r = ausgang_von(
            &a(&[
                OsStr::new("hook"),
                OsStr::new("pre-push"),
                OsStr::new("origin"),
                OsStr::new("u"),
            ]),
            &at,
            &b"refs"[..],
        );
        assert_eq!((r.rc, r.stdout.as_str()), (3, "h\n"));
        let r = ausgang_von(
            &a(&[
                OsStr::new("einrichtung-pruefen"),
                OsStr::new("--konto"),
                OsStr::new("k"),
                OsStr::new("--repo"),
                OsStr::new("r"),
                OsStr::new("--hookordner"),
                OsStr::new("h"),
            ]),
            &at,
            &b""[..],
        );
        assert_eq!((r.rc, r.stdout.as_str()), (4, "e\n"));
        let r = ausgang_von(
            &a(&[
                OsStr::new("push"),
                OsStr::new("--ziel"),
                OsStr::new("refs/heads/x"),
                OsStr::new("--quelle"),
                OsStr::new("HEAD"),
                OsStr::new("--url"),
                OsStr::new("https://h.example/x.git"),
                OsStr::new("--repo"),
                OsStr::new("/r"),
                OsStr::new("--hookordner"),
                OsStr::new("/h"),
            ]),
            &at,
            &b"nie gelesen"[..],
        );
        assert_eq!((r.rc, r.stdout.as_str()), (5, "p\n"));
        let r = ausgang_von(
            &a(&[OsStr::new("hook"), OsStr::new("pre-commit")]),
            &at,
            &b"nie gelesen"[..],
        );
        assert_eq!((r.rc, r.stdout.as_str()), (6, "c\n"));
        let r = ausgang_von(
            &a(&[
                OsStr::new("einrichtung-umstellen"),
                OsStr::new("--hookpfad-setzen"),
                OsStr::new("--repo"),
                OsStr::new("/r"),
                OsStr::new("--hookordner"),
                OsStr::new("/h"),
            ]),
            &at,
            &b"nie gelesen"[..],
        );
        assert_eq!((r.rc, r.stdout.as_str()), (6, "u\n"));
        assert_eq!(
            *at.0.borrow(),
            [
                "hook origin u refs",
                "einrichtung h r k",
                "push /h /r https://h.example/x.git HEAD refs/heads/x",
                "vor-commit",
                "umstellen /h /r true"
            ]
        );
    }

    #[test]
    fn nicht_gebaut_lehnt_ab() {
        for args in [
            a(&[OsStr::new("hook"), OsStr::new("pre-commit")]),
            a(&[
                OsStr::new("hook"),
                OsStr::new("pre-push"),
                OsStr::new("origin"),
                OsStr::new("u"),
            ]),
            a(&[
                OsStr::new("einrichtung-pruefen"),
                OsStr::new("--hookordner"),
                OsStr::new("h"),
                OsStr::new("--repo"),
                OsStr::new("r"),
                OsStr::new("--konto"),
                OsStr::new("k"),
            ]),
            a(&[
                OsStr::new("push"),
                OsStr::new("--hookordner"),
                OsStr::new("/h"),
                OsStr::new("--repo"),
                OsStr::new("/r"),
                OsStr::new("--url"),
                OsStr::new("https://h.example/x.git"),
                OsStr::new("--quelle"),
                OsStr::new("HEAD"),
                OsStr::new("--ziel"),
                OsStr::new("refs/heads/x"),
            ]),
            a(&[
                OsStr::new("einrichtung-umstellen"),
                OsStr::new("--hookordner"),
                OsStr::new("/h"),
                OsStr::new("--repo"),
                OsStr::new("/r"),
            ]),
        ] {
            let r = ausgang_von(&args, &NichtGebaut, &b""[..]);
            assert_eq!(
                (r.rc, r.stderr.as_str()),
                (70, "wb-export-tor: et.intern\n")
            );
        }
    }

    struct Kaputt;

    impl Write for Kaputt {
        fn write(&mut self, _: &[u8]) -> io::Result<usize> {
            Err(io::ErrorKind::BrokenPipe.into())
        }

        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }

    #[test]
    fn schreiben_ohne_leser() {
        let ok = Ausgang {
            rc: 0,
            stdout: "x\n".to_owned(),
            stderr: "e\n".to_owned(),
        };
        let nein = Ausgang {
            rc: 1,
            stdout: "x\n".to_owned(),
            stderr: "e\n".to_owned(),
        };
        let (mut aus, mut fehler) = (Vec::new(), Vec::new());
        assert_eq!(schreiben_in(&mut aus, &mut fehler, &ok), 0);
        assert_eq!(
            (aus.as_slice(), fehler.as_slice()),
            (&b"x\n"[..], &b"e\n"[..])
        );
        assert_eq!(schreiben_in(&mut Kaputt, &mut Vec::new(), &ok), 70);
        assert_eq!(schreiben_in(&mut Kaputt, &mut Vec::new(), &nein), 1);
        // A failing stderr changes nothing.
        assert_eq!(schreiben_in(&mut Vec::new(), &mut Kaputt, &ok), 0);
    }

    /// The text `kopf` followed by blanks up to `laenge` bytes: still the same JSON.
    fn aufgefuellt(kopf: &str, laenge: usize) -> Vec<u8> {
        let mut b = kopf.as_bytes().to_vec();
        b.resize(laenge, b' ');
        b
    }

    #[test]
    fn die_grenze_der_dateien_ist_16_mib() {
        assert_eq!(DATEI_GRENZE, 16 * 1024 * 1024);
    }

    /// Each of the three files is read up to `DATEI_GRENZE` bytes and refused with its own code one byte beyond.
    #[test]
    fn dateien_an_der_grenze() {
        let o = Ordner::neu("grenze");
        let ein = eingabe("x\n");
        let pfl = PFLICHT.as_bytes();
        // The options file.
        let r = lauf(
            &o,
            "push",
            &aufgefuellt(OPT, DATEI_GRENZE),
            Some(pfl),
            ein.as_bytes(),
        );
        assert_eq!((r.rc, r.stderr.as_str()), (0, ""), "{}", r.stdout);
        let r = lauf(
            &o,
            "push",
            &aufgefuellt(OPT, DATEI_GRENZE + 1),
            Some(pfl),
            ein.as_bytes(),
        );
        assert_eq!(
            (r.rc, r.stderr.as_str()),
            (66, "wb-export-tor: et.vorgabe_ungueltig\n")
        );
        // The duty file must be canonical JSON byte for byte, so it cannot be padded to the limit and stay valid: only the
        // refusal beyond the limit is shown here (it would be refused without the limit as well).
        let zu_gross = aufgefuellt(PFLICHT, DATEI_GRENZE + 1);
        let r = lauf(&o, "push", OPT.as_bytes(), Some(&zu_gross), ein.as_bytes());
        assert_eq!(
            (r.rc, r.stderr.as_str()),
            (66, "wb-export-tor: et.pflichten_ungueltig\n")
        );
        // The file of used approvals.
        let opt = o.datei("optionen.json", OPT.as_bytes());
        let pf = o.datei("pflichten.json", pfl);
        let mit_verbraucht = |inhalt: &[u8]| {
            let v = o.datei("verbraucht.json", inhalt);
            let args = a(&[
                OsStr::new("pruefe"),
                OsStr::new("--seite"),
                OsStr::new("push"),
                OsStr::new("--optionen"),
                opt.as_os_str(),
                OsStr::new("--pflichten"),
                pf.as_os_str(),
                OsStr::new("--verbraucht"),
                v.as_os_str(),
            ]);
            ausgang_von(&args, &NichtGebaut, ein.as_bytes())
        };
        let r = mit_verbraucht(&aufgefuellt("[]", DATEI_GRENZE));
        assert_eq!((r.rc, r.stderr.as_str()), (0, ""), "{}", r.stdout);
        let r = mit_verbraucht(&aufgefuellt("[]", DATEI_GRENZE + 1));
        assert_eq!(
            (r.rc, r.stderr.as_str()),
            (65, "wb-export-tor: et.eingabe\n")
        );
    }

    #[test]
    fn datei_lesen_grenzen() {
        let o = Ordner::neu("lesen");
        let p = o.datei("a", b"abcd");
        assert_eq!(datei_lesen(&p, 4), Some(b"abcd".to_vec()));
        assert_eq!(datei_lesen(&p, 3), None);
        assert_eq!(datei_lesen(&p, 5), Some(b"abcd".to_vec()));
        assert_eq!(datei_lesen(&o.0, 100), None);
        assert_eq!(datei_lesen(&o.0.join("fehlt"), 100), None);
    }

    /// The child: runs `pruefe` with the options file named in `WB_EXPORT_TOR_TESTPANIK_OPTIONEN` and the duty file named in
    /// `WB_EXPORT_TOR_TESTPANIK_PFLICHTEN`; without both nothing. With
    /// `WB_EXPORT_TOR_TESTPANIK` set, `testpanik` panics after the input is read and the panic hook answers.
    #[test]
    fn panik_kind() {
        let Some(optionen) = std::env::var_os("WB_EXPORT_TOR_TESTPANIK_OPTIONEN") else {
            return;
        };
        let Some(pflichten) = std::env::var_os("WB_EXPORT_TOR_TESTPANIK_PFLICHTEN") else {
            return;
        };
        let argumente = a(&[
            OsStr::new("pruefe"),
            OsStr::new("--seite"),
            OsStr::new("push"),
            OsStr::new("--optionen"),
            optionen.as_os_str(),
            OsStr::new("--pflichten"),
            pflichten.as_os_str(),
        ]);
        let rc = ausfuehren(&argumente, &NichtGebaut);
        // Reached only without a panic: the parent sees this line and rc 0.
        let _ = io::stdout().write_all(format!("ohne panik: rc {rc}\n").as_bytes());
    }

    fn kind(panik: bool, stdin: &str) -> (Option<i32>, String, String) {
        use std::process::{Command, Stdio};
        let o = Ordner::neu(if panik { "kind-panik" } else { "kind-ohne" });
        let opt = o.datei("optionen.json", OPT.as_bytes());
        let pfl = o.datei("pflichten.json", PFLICHT.as_bytes());
        let mut c = Command::new(std::env::current_exe().expect("own test binary"));
        c.args([
            "--exact",
            "programm::tests::panik_kind",
            "--test-threads",
            "1",
        ])
        .env("WB_EXPORT_TOR_TESTPANIK_OPTIONEN", &opt)
        .env("WB_EXPORT_TOR_TESTPANIK_PFLICHTEN", &pfl)
        .env_remove("WB_EXPORT_TOR_TESTPANIK")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
        if panik {
            c.env("WB_EXPORT_TOR_TESTPANIK", "1");
        }
        let mut k = c.spawn().expect("child starts");
        let mut ein = k.stdin.take().expect("stdin");
        let _ = ein.write_all(stdin.as_bytes());
        drop(ein);
        let ausgabe = k.wait_with_output().expect("output");
        (
            ausgabe.status.code(),
            String::from_utf8_lossy(&ausgabe.stdout).into_owned(),
            String::from_utf8_lossy(&ausgabe.stderr).into_owned(),
        )
    }

    /// A panic after the input was read: rc 70, the answer `et.intern` on stdout and stderr, no part of the panic.
    #[test]
    fn panik_im_hauptfaden() {
        let r = kind(true, &eingabe("x\n"));
        assert_eq!(r.0, Some(70), "{r:?}");
        assert_eq!(
            r.1,
            "\nrunning 1 test\ntest programm::tests::panik_kind ... {\"entscheidung\":\"abgelehnt\",\"code\":\"et.intern\",\"grund\":\"Interner Fehler\",\"funde\":[],\"weitere\":0,\"ausgeschlossen\":null,\"uebernommen\":null,\"freigabe\":null}\n",
            "{r:?}"
        );
        assert_eq!(r.2, "wb-export-tor: et.intern\n", "{r:?}");
    }

    /// Without the variable the child ends normally, so the case above sees the hook and not the test runner.
    #[test]
    fn ohne_panik_kein_hook() {
        let r = kind(false, &eingabe("x\n"));
        assert_eq!(r.0, Some(0), "{r:?}");
        assert!(r.1.contains("ohne panik: rc 0"), "{r:?}");
        assert!(r.1.contains("\"entscheidung\":\"erlaubt\""), "{r:?}");
    }

    #[test]
    fn verbrauch_wird_eingetragen() {
        let o = Ordner::neu("eintragen");
        let pfad = o.0.join("verbraucht.json");
        // A missing list is no empty list (F2): the entry fails, and nothing is made.
        assert_eq!(verbrauch_eintragen(&pfad, "fg-1"), Err(Code::Intern));
        assert!(!pfad.exists());
        std::fs::write(&pfad, b"[]").expect("list");
        assert_eq!(verbrauch_eintragen(&pfad, "fg-1"), Ok(()));
        assert_eq!(verbraucht_lesen(&pfad), Some(vec!["fg-1".to_owned()]));
        assert_eq!(verbrauch_eintragen(&pfad, "fg-2"), Ok(()));
        // An identifier already in the list: the approval is used up, and the list stays.
        assert_eq!(
            verbrauch_eintragen(&pfad, "fg-1"),
            Err(Code::FreigabeVerbraucht)
        );
        assert_eq!(
            verbraucht_lesen(&pfad),
            Some(vec!["fg-1".to_owned(), "fg-2".to_owned()])
        );
        // A file `.neu` left over is replaced; the lock file stays.
        std::fs::write(o.0.join("verbraucht.json.neu"), b"alt").expect("left over");
        assert_eq!(verbrauch_eintragen(&pfad, "fg-3"), Ok(()));
        assert!(!o.0.join("verbraucht.json.neu").exists());
        assert!(o.0.join("verbraucht.json.sperre").is_file());
        assert_eq!(
            std::fs::read(&pfad).expect("list"),
            b"[\"fg-1\",\"fg-2\",\"fg-3\"]\n"
        );
        // A broken list stays as it is, and the entry fails (the hook then refuses).
        let kaputt = o.datei("kaputt.json", b"[1]");
        assert_eq!(verbrauch_eintragen(&kaputt, "fg-1"), Err(Code::Intern));
        assert_eq!(std::fs::read(&kaputt).expect("file"), b"[1]");
        // A folder is no list.
        assert_eq!(verbrauch_eintragen(&o.0, "fg-1"), Err(Code::Intern));
        // A dangling link: no list is made behind it.
        #[cfg(unix)]
        {
            let ziel = o.0.join("ziel.json");
            let link = o.0.join("link.json");
            std::os::unix::fs::symlink(&ziel, &link).expect("link");
            assert_eq!(verbrauch_eintragen(&link, "fg-1"), Err(Code::Intern));
            assert!(!ziel.exists());
        }
    }

    #[cfg(unix)]
    #[test]
    fn verbrauch_behaelt_den_modus() {
        // D5: the list after the rename has the mode of the list before, whatever the umask makes of a new file.
        use std::os::unix::fs::PermissionsExt as _;
        let o = Ordner::neu("modus");
        let pfad = o.0.join("verbraucht.json");
        for modus in [0o640, 0o604, 0o600, 0o444] {
            std::fs::write(&pfad, b"[]").expect("list");
            std::fs::set_permissions(&pfad, std::fs::Permissions::from_mode(modus)).expect("mode");
            assert_eq!(verbrauch_eintragen(&pfad, "fg-1"), Ok(()));
            let neu = std::fs::metadata(&pfad).expect("list").permissions().mode() & 0o777;
            assert_eq!(neu, modus, "{modus:o}");
            assert_eq!(verbraucht_lesen(&pfad), Some(vec!["fg-1".to_owned()]));
            std::fs::set_permissions(&pfad, std::fs::Permissions::from_mode(0o600)).expect("mode");
            std::fs::remove_file(&pfad).expect("remove");
        }
    }

    #[test]
    fn verbrauch_gleichzeitig() {
        // F3: two writers at once lose no entry, and of two pushes with the same approval exactly one passes.
        let o = Ordner::neu("gleichzeitig");
        let pfad = o.0.join("verbraucht.json");
        std::fs::write(&pfad, b"[]").expect("list");
        let faeden: Vec<_> = ["a", "b"]
            .into_iter()
            .map(|seite| {
                let p = pfad.clone();
                std::thread::spawn(move || {
                    (0..40)
                        .map(|n| verbrauch_eintragen(&p, &format!("fg-{seite}-{n}")))
                        .collect::<Vec<_>>()
                })
            })
            .collect();
        for f in faeden {
            assert!(f.join().expect("thread").iter().all(Result::is_ok));
        }
        let liste = verbraucht_lesen(&pfad).expect("list");
        assert_eq!(liste.len(), 80);
        let gleich: Vec<_> = (0..2)
            .map(|_| {
                let p = pfad.clone();
                std::thread::spawn(move || verbrauch_eintragen(&p, "fg-gleich"))
            })
            .collect();
        let mut ergebnisse: Vec<_> = gleich
            .into_iter()
            .map(|f| f.join().expect("thread"))
            .collect();
        ergebnisse.sort_by_key(Result::is_err);
        assert_eq!(ergebnisse, [Ok(()), Err(Code::FreigabeVerbraucht)]);
    }
}
