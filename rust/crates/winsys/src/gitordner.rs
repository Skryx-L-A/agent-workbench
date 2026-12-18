//! The calls for the git folder of an agent under Windows (contract windows-einschluss, addendum "Eigener Git-Ordner des Agenten",
//! points 1, 6 and 12): the one grant of the app container on the object folder of the person, the open of the bundle the agent
//! wrote, and the question who may write the configuration of the person. The order and every verdict run against [`Schicht`], under
//! Windows the calls of `sys`, in the tests a stand-in, so they are checked on every system.

use std::fs::File;
use std::path::Path;

use crate::deskriptor::Deskriptor;
use crate::freigabe::{self, Freigabe};
use crate::schreibrecht::SCHREIBEN_EINTRAG;
use crate::{Art, Fehler, Sid, pfad};

/// The name of the object folder in a git folder; the grant goes on no other folder.
const OBJEKTE: &str = "objects";

/// `GENERIC_WRITE` and `GENERIC_ALL`: a list may hold them unmapped.
const GENERISCH: u32 = 0x5000_0000;

/// `INHERIT_ONLY_ACE`: the entry does not count for the folder itself.
const NUR_VERERBEN: u8 = 0x08;

/// The calls of the system this module needs.
trait Schicht {
    /// An open file.
    type Griff;
    /// Sets or removes exactly one entry on the folder `pfad`, which is not redirected, and reads the list back.
    fn freigabe(&self, pfad: &Path, sid: &Sid, f: Freigabe, setzen: bool) -> Result<(), Fehler>;
    /// Opens a file as [`crate::ungefolgt_oeffnen`] does: no reparse point, no sharing of writing or deletion.
    fn datei(&self, pfad: &Path) -> Result<Self::Griff, Fehler>;
    /// The number of names of the open file.
    fn verweise(&self, griff: &Self::Griff) -> Result<u32, Fehler>;
    /// The final path of the open handle is `pfad` without a redirection ([`crate::nicht_umgelenkt`]).
    fn am_ort(&self, pfad: &Path, griff: &Self::Griff) -> Result<(), Fehler>;
    /// Owner and list of the entry `pfad` of the art `art`, which is not redirected.
    fn liste(&self, pfad: &Path, art: Art) -> Result<Deskriptor, Fehler>;
    /// The own user.
    fn person(&self) -> Result<Sid, Fehler>;
}

/// The system.
struct Echt;

impl Schicht for Echt {
    type Griff = File;

    fn freigabe(&self, pfad: &Path, sid: &Sid, f: Freigabe, setzen: bool) -> Result<(), Fehler> {
        crate::sys::ordner_freigabe(pfad, sid, f, setzen)
    }

    fn datei(&self, pfad: &Path) -> Result<File, Fehler> {
        crate::sys::ungefolgt_oeffnen(pfad, Art::Datei)
    }

    fn verweise(&self, griff: &File) -> Result<u32, Fehler> {
        crate::sys::link_zahl(griff)
    }

    fn am_ort(&self, pfad: &Path, griff: &File) -> Result<(), Fehler> {
        crate::sys::nicht_umgelenkt(pfad, griff)
    }

    fn liste(&self, pfad: &Path, art: Art) -> Result<Deskriptor, Fehler> {
        crate::deskriptor(&crate::sys::nicht_umgelenkt_oeffnen(pfad, art)?)
    }

    fn person(&self) -> Result<Sid, Fehler> {
        crate::sys::eigene_sid()
    }
}

/// Gives the app container `sid` "read and execute", handed down `(OI)(CI)`, on the object folder `objekte` of the person, and on
/// nothing else: no entry goes on the git folder above it or on any other parent. The folder must be named `objects` and must not be
/// redirected. The list is read back.
///
/// # Errors
/// [`Fehler::Form`] for a SID that is no app container SID and for a path without the form or of another name; [`Fehler::System`]
/// outside Windows; [`Fehler::Fehlt`], [`Fehler::Art`], [`Fehler::Umgelenkt`], [`Fehler::Offen`], [`Fehler::Zurueckgelesen`],
/// [`Fehler::Os`].
pub fn objekte_freigeben(sid: &Sid, objekte: &Path) -> Result<(), Fehler> {
    objekte_mit(&Echt, sid, objekte, true)
}

/// Takes the entry of [`objekte_freigeben`] out again. Every other entry stays; a missing entry and a missing folder are a success
/// (repeatable).
///
/// # Errors
/// As [`objekte_freigeben`], without [`Fehler::Fehlt`].
pub fn objekte_entziehen(sid: &Sid, objekte: &Path) -> Result<(), Fehler> {
    match objekte_mit(&Echt, sid, objekte, false) {
        Err(Fehler::Fehlt) => Ok(()),
        r => r,
    }
}

fn objekte_mit<S: Schicht>(s: &S, sid: &Sid, objekte: &Path, setzen: bool) -> Result<(), Fehler> {
    let text = pfad::form(objekte)?;
    // the last segment by the rule of Windows on every system
    if !sid.ist_appcontainer() || text.rsplit('\\').next() != Some(OBJEKTE) {
        return Err(Fehler::Form);
    }
    s.freigabe(objekte, sid, freigabe::LESEN, setzen)
}

/// Opens the bundle `pfad` the agent wrote: a file on a disk, no reparse point of any kind, with exactly one name, judged at the
/// open handle. The handle shares neither writing nor deletion, so a process of the agent that still runs cannot change the file
/// while the caller copies it from the handle, and a process that holds it open for writing makes the open fail.
///
/// The open does not follow a reparse point at the last segment alone. So the final path of the handle must be `pfad` itself
/// ([`crate::nicht_umgelenkt`]): a folder on the way that became a junction after the caller checked it (the folder for the bundle,
/// which the app container may write) leads elsewhere and is refused. Opening relative to the checked handle of the folder
/// (`NtCreateFile` with `RootDirectory`) would need a new call of the system; this check needs none.
///
/// The second value is `false` when the file has more than one name.
///
/// # Errors
/// As [`crate::ungefolgt_oeffnen`] and [`crate::link_zahl`]; [`Fehler::Umgelenkt`] when the handle is not at `pfad`.
pub fn buendel_oeffnen(pfad: &Path) -> Result<(File, bool), Fehler> {
    pfad::form(pfad)?;
    buendel_mit(&Echt, pfad)
}

fn buendel_mit<S: Schicht>(s: &S, pfad: &Path) -> Result<(S::Griff, bool), Fehler> {
    let griff = s.datei(pfad)?;
    // at the handle, after the open: nothing can move it any more
    s.am_ort(pfad, &griff)?;
    let einer = s.verweise(&griff)? == 1;
    Ok((griff, einer))
}

/// The owner of the entry `pfad` is the own user, `SYSTEM` or the administrators.
///
/// # Errors
/// As [`crate::nicht_umgelenkt_oeffnen`] and [`crate::deskriptor`]; the caller counts an error as "no".
pub fn eigner_vertraut(pfad: &Path, art: Art) -> Result<bool, Fehler> {
    pfad::form(pfad)?;
    let person = Echt.person()?;
    Ok(vertraut(&Echt.liste(pfad, art)?.besitzer, &person))
}

/// Only the own user, `SYSTEM` and the administrators may write the entry `pfad`: they own it, and no allowing entry of the list
/// that counts for the entry itself gives another SID one of the rights [`crate::SCHREIBEN_EINTRAG`] or a generic right to write.
/// A denying entry is not taken into account: it only takes rights away.
///
/// # Errors
/// As [`eigner_vertraut`].
pub fn nur_person_schreibt(pfad: &Path, art: Art) -> Result<bool, Fehler> {
    pfad::form(pfad)?;
    nur_person_mit(&Echt, pfad, art)
}

fn nur_person_mit<S: Schicht>(s: &S, pfad: &Path, art: Art) -> Result<bool, Fehler> {
    let person = s.person()?;
    let d = s.liste(pfad, art)?;
    Ok(vertraut(&d.besitzer, &person)
        && d.eintraege.iter().all(|e| {
            !e.erlaubt
                || e.flags & NUR_VERERBEN != 0
                || e.maske & (SCHREIBEN_EINTRAG | GENERISCH) == 0
                || vertraut(&e.sid, &person)
        }))
}

/// Only `SYSTEM` and the administrators own and may write the entry `pfad`, as a file the installer laid into the product folder
/// (the empty configuration of git for the calls of the host): its owner is one of them, and no allowing entry that counts for the
/// entry itself gives another SID, the own user included, one of the rights [`crate::SCHREIBEN_EINTRAG`] or a generic right to
/// write. A denying entry only takes rights away. Whether the list of the entry itself is protected is not asked: a file of the
/// product inherits the protected list of the product folder (contract windows-einschluss, addendum 11.12.2026).
///
/// # Errors
/// As [`eigner_vertraut`].
pub fn nur_verwaltung_schreibt(pfad: &Path, art: Art) -> Result<bool, Fehler> {
    pfad::form(pfad)?;
    nur_verwaltung_mit(&Echt, pfad, art)
}

fn nur_verwaltung_mit<S: Schicht>(s: &S, pfad: &Path, art: Art) -> Result<bool, Fehler> {
    let d = s.liste(pfad, art)?;
    let verwaltung = |sid: &Sid| *sid == Sid::system() || *sid == Sid::administratoren();
    Ok(verwaltung(&d.besitzer)
        && d.eintraege.iter().all(|e| {
            !e.erlaubt
                || e.flags & NUR_VERERBEN != 0
                || e.maske & (SCHREIBEN_EINTRAG | GENERISCH) == 0
                || verwaltung(&e.sid)
        }))
}

fn vertraut(sid: &Sid, person: &Sid) -> bool {
    *sid == *person || *sid == Sid::system() || *sid == Sid::administratoren()
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;

    use super::*;
    use crate::deskriptor::Ace;

    const OBJEKTORDNER: &str = r"C:\Users\beispiel\repo\.git\objects";
    const CONFIG: &str = r"C:\Users\beispiel\repo\.git\config";

    fn sid(t: &str) -> Sid {
        Sid::aus_text(t).expect("form")
    }

    fn person() -> Sid {
        sid("S-1-5-21-11-22-33-1001")
    }

    fn container() -> Sid {
        sid("S-1-15-2-1-2-3-4-5-6-7")
    }

    /// The stand-in: every call by its line, with fixed answers.
    struct Attrappe {
        spur: RefCell<Vec<String>>,
        freigabe: Result<(), Fehler>,
        datei: Result<(), Fehler>,
        verweise: Result<u32, Fehler>,
        am_ort: Result<(), Fehler>,
        liste: Result<Deskriptor, Fehler>,
    }

    impl Attrappe {
        fn neu() -> Self {
            Attrappe {
                spur: RefCell::default(),
                freigabe: Ok(()),
                datei: Ok(()),
                verweise: Ok(1),
                am_ort: Ok(()),
                liste: Ok(Deskriptor {
                    besitzer: person(),
                    geschuetzt: false,
                    eintraege: vec![ace(&person(), 0x001F_01FF, 0x10)],
                }),
            }
        }
    }

    impl Schicht for Attrappe {
        type Griff = ();
        fn freigabe(&self, p: &Path, s: &Sid, f: Freigabe, setzen: bool) -> Result<(), Fehler> {
            self.spur.borrow_mut().push(format!(
                "{} {} {:#x} {:#x} {setzen}",
                p.display(),
                s.text(),
                f.maske,
                f.flags
            ));
            self.freigabe
        }
        fn datei(&self, p: &Path) -> Result<(), Fehler> {
            self.spur
                .borrow_mut()
                .push(format!("datei {}", p.display()));
            self.datei
        }
        fn verweise(&self, (): &()) -> Result<u32, Fehler> {
            self.verweise
        }
        fn am_ort(&self, p: &Path, (): &()) -> Result<(), Fehler> {
            self.spur
                .borrow_mut()
                .push(format!("am_ort {}", p.display()));
            self.am_ort
        }
        fn liste(&self, _: &Path, _: Art) -> Result<Deskriptor, Fehler> {
            self.liste.clone()
        }
        fn person(&self) -> Result<Sid, Fehler> {
            Ok(person())
        }
    }

    fn ace(s: &Sid, maske: u32, flags: u8) -> Ace {
        Ace {
            erlaubt: true,
            verboten: false,
            flags,
            maske,
            sid: s.clone(),
        }
    }

    /// Exactly one entry, RX with `(OI)(CI)`, on exactly the object folder, set and taken out.
    #[test]
    fn the_grant_goes_on_the_objects_alone() {
        for setzen in [true, false] {
            let a = Attrappe::neu();
            let r = objekte_mit(&a, &container(), Path::new(OBJEKTORDNER), setzen);
            assert_eq!(r, Ok(()));
            assert_eq!(
                *a.spur.borrow(),
                [format!(
                    "{OBJEKTORDNER} {} 0x1200a9 0x3 {setzen}",
                    container().text()
                )]
            );
        }
    }

    /// Another folder, the git folder itself, a path without the form and a SID of a person get nothing.
    #[test]
    fn no_other_place_and_no_other_sid_gets_a_grant() {
        let a = Attrappe::neu();
        let nein = |s: &Sid, p: &str| {
            assert_eq!(
                objekte_mit(&a, s, Path::new(p), true),
                Err(Fehler::Form),
                "{p}"
            );
        };
        for p in [
            r"C:\Users\beispiel\repo\.git",
            r"C:\Users\beispiel\repo\.git\objects\pack",
            r"C:\Users\beispiel\repo\.git\xobjects",
            r"\\server\freigabe\objects",
            "/srv/repo/.git/objects",
        ] {
            nein(&container(), p);
        }
        nein(&person(), OBJEKTORDNER);
        assert_eq!(a.spur.borrow().len(), 0);
    }

    #[test]
    fn a_fault_of_the_grant_is_the_answer() {
        let mut a = Attrappe::neu();
        a.freigabe = Err(Fehler::Os(5));
        assert_eq!(
            objekte_mit(&a, &container(), Path::new(OBJEKTORDNER), true),
            Err(Fehler::Os(5))
        );
    }

    /// One name is good; two names are said, and every fault of the open or of the count is the answer.
    #[test]
    fn the_bundle_has_one_name_at_the_open_handle() {
        let p = Path::new(r"C:\z\agenten\a\ausgabe\agent-1.bundle");
        let mut a = Attrappe::neu();
        assert_eq!(buendel_mit(&a, p), Ok(((), true)));
        for n in [0, 2, 3] {
            a.verweise = Ok(n);
            assert_eq!(buendel_mit(&a, p), Ok(((), false)), "{n}");
        }
        a.verweise = Err(Fehler::Os(6));
        assert_eq!(buendel_mit(&a, p), Err(Fehler::Os(6)));
        for f in [Fehler::Umgelenkt, Fehler::Art, Fehler::Os(32)] {
            a.datei = Err(f);
            assert_eq!(buendel_mit(&a, p), Err(f));
        }
    }

    /// `win-g-ausgabe-junction` here: the folder for the bundle became a junction after its check, so the final path of the open
    /// handle is another one. The open is refused before the count of the names; the check runs at the path of the bundle.
    #[test]
    fn a_bundle_behind_a_junction_is_refused_at_the_handle() {
        let p = Path::new(r"C:\z\agenten\a\ausgabe\agent-1.bundle");
        let mut a = Attrappe::neu();
        assert_eq!(buendel_mit(&a, p), Ok(((), true)));
        assert_eq!(
            *a.spur.borrow(),
            [
                format!("datei {}", p.display()),
                format!("am_ort {}", p.display())
            ]
        );
        for f in [Fehler::Umgelenkt, Fehler::Os(5)] {
            a.am_ort = Err(f);
            a.verweise = Err(Fehler::Os(6));
            assert_eq!(buendel_mit(&a, p), Err(f));
        }
    }

    /// `win-g-ausgabe-junction` with the system: the folder for the bundle is checked, then it becomes a junction on a folder with a
    /// file of the same name. The open by the path of the bundle is refused at the handle; the counter-probe is the real folder.
    #[cfg(windows)]
    #[test]
    fn a_folder_that_became_a_junction_after_its_check_is_refused() {
        use std::process::Command;
        let wurzel = std::env::temp_dir().join(format!("winsys-buendel-{}", std::process::id()));
        std::fs::create_dir_all(&wurzel).expect("folder");
        // the final path, without a short name and without the prefix
        let wurzel = std::fs::canonicalize(&wurzel).expect("canonical");
        let wurzel = std::path::PathBuf::from(
            wurzel
                .to_str()
                .and_then(|t| t.strip_prefix(r"\\?\"))
                .expect("local path"),
        );
        let (ausgabe, fremd) = (wurzel.join("ausgabe"), wurzel.join("fremd"));
        for o in [&ausgabe, &fremd] {
            std::fs::create_dir(o).expect("folder");
            std::fs::write(o.join("agent-1.bundle"), "x").expect("file");
        }
        let buendel = ausgabe.join("agent-1.bundle");
        // counter-probe: the real folder
        assert!(matches!(buendel_oeffnen(&buendel), Ok((_, true))));
        assert!(crate::nicht_umgelenkt_oeffnen(&ausgabe, Art::Ordner).is_ok());
        // after the check: the folder goes, a junction takes its name
        std::fs::remove_dir_all(&ausgabe).expect("remove");
        let st = Command::new("cmd")
            .args(["/c", "mklink", "/J"])
            .arg(&ausgabe)
            .arg(&fremd)
            .status()
            .expect("mklink");
        assert!(st.success(), "mklink /J");
        assert_eq!(buendel_oeffnen(&buendel).err(), Some(Fehler::Umgelenkt));
        let _ = std::fs::remove_dir(&ausgabe);
        let _ = std::fs::remove_dir_all(&wurzel);
    }

    /// The three trusted SIDs may write; every right of the mask for another one is a "no", reading and an entry that only hands
    /// down are none.
    #[test]
    fn only_the_person_the_system_and_the_administrators_write_the_configuration() {
        let urteil = |besitzer: Sid, e: Ace| {
            let mut a = Attrappe::neu();
            a.liste = Ok(Deskriptor {
                besitzer,
                geschuetzt: false,
                eintraege: vec![ace(&person(), 0x001F_01FF, 0), e],
            });
            nur_person_mit(&a, Path::new(CONFIG), Art::Datei)
        };
        let benutzer = sid("S-1-5-32-545");
        for s in [person(), Sid::system(), Sid::administratoren()] {
            assert_eq!(urteil(s.clone(), ace(&s, 0x001F_01FF, 0)), Ok(true));
        }
        // read and execute for the users
        assert_eq!(
            urteil(person(), ace(&benutzer, 0x0012_00A9, 0x10)),
            Ok(true)
        );
        for recht in [
            0x2,
            0x4,
            0x10,
            0x40,
            0x100,
            0x1_0000,
            0x4_0000,
            0x8_0000,
            0x1000_0000,
            0x4000_0000,
        ] {
            for s in [&benutzer, &container()] {
                assert_eq!(urteil(person(), ace(s, recht, 0)), Ok(false), "{recht:#x}");
            }
            // only handed down
            assert_eq!(urteil(person(), ace(&benutzer, recht, 0x0B)), Ok(true));
        }
        let mut verbot = ace(&benutzer, 0x001F_01FF, 0);
        (verbot.erlaubt, verbot.verboten) = (false, true);
        assert_eq!(urteil(person(), verbot), Ok(true));
        // a foreign owner may change the list
        assert_eq!(
            urteil(benutzer.clone(), ace(&person(), 0x001F_01FF, 0)),
            Ok(false)
        );
        let mut a = Attrappe::neu();
        a.liste = Err(Fehler::Offen);
        assert_eq!(
            nur_person_mit(&a, Path::new(CONFIG), Art::Datei),
            Err(Fehler::Offen)
        );
    }

    /// A file of the product: owned by `SYSTEM` or the administrators, which alone may write it; the person, the users and the owner
    /// rights read. The person as owner, and a right to write for the person or the users, is a "no".
    #[test]
    fn only_the_system_and_the_administrators_write_a_file_of_the_product() {
        let urteil = |besitzer: Sid, e: Ace| {
            let mut a = Attrappe::neu();
            a.liste = Ok(Deskriptor {
                besitzer,
                geschuetzt: false,
                eintraege: vec![ace(&Sid::administratoren(), 0x001F_01FF, 0x10), e],
            });
            nur_verwaltung_mit(&a, Path::new(CONFIG), Art::Datei)
        };
        let (benutzer, eigner_rechte) = (sid("S-1-5-32-545"), sid("S-1-3-4"));
        for b in [Sid::system(), Sid::administratoren()] {
            for s in [&person(), &benutzer, &eigner_rechte] {
                assert_eq!(urteil(b.clone(), ace(s, 0x0012_00A9, 0x10)), Ok(true));
            }
            assert_eq!(
                urteil(b.clone(), ace(&Sid::system(), 0x001F_01FF, 0)),
                Ok(true)
            );
            for s in [&person(), &benutzer, &eigner_rechte] {
                for recht in [0x2, 0x4, 0x4_0000, 0x8_0000, 0x1000_0000, 0x4000_0000] {
                    assert_eq!(urteil(b.clone(), ace(s, recht, 0)), Ok(false), "{recht:#x}");
                }
            }
        }
        // the person owns it
        assert_eq!(urteil(person(), ace(&benutzer, 0x0012_00A9, 0)), Ok(false));
        let mut a = Attrappe::neu();
        a.liste = Err(Fehler::Offen);
        assert_eq!(
            nur_verwaltung_mit(&a, Path::new(CONFIG), Art::Datei),
            Err(Fehler::Offen)
        );
    }

    /// Outside Windows every call refuses, a wrong form on every system.
    #[test]
    fn the_public_calls_refuse_without_the_system() {
        assert_eq!(buendel_oeffnen(Path::new("/x")).err(), Some(Fehler::Form));
        assert_eq!(
            nur_person_schreibt(Path::new("/x"), Art::Datei),
            Err(Fehler::Form)
        );
        assert_eq!(
            eigner_vertraut(Path::new("/x"), Art::Datei),
            Err(Fehler::Form)
        );
        assert_eq!(
            nur_verwaltung_schreibt(Path::new("/x"), Art::Datei),
            Err(Fehler::Form)
        );
        if cfg!(not(windows)) {
            let (o, c) = (Path::new(OBJEKTORDNER), Path::new(CONFIG));
            assert_eq!(objekte_freigeben(&container(), o), Err(Fehler::System));
            assert_eq!(objekte_entziehen(&container(), o), Err(Fehler::System));
            assert_eq!(buendel_oeffnen(c).err(), Some(Fehler::System));
            assert_eq!(nur_person_schreibt(c, Art::Datei), Err(Fehler::System));
            assert_eq!(eigner_vertraut(c, Art::Datei), Err(Fehler::System));
            assert_eq!(nur_verwaltung_schreibt(c, Art::Datei), Err(Fehler::System));
        }
    }
}
