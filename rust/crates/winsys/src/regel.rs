//! The rules of the access lists of the decision point under Windows by their names (contract 6, `rust/spec/stelle/`, section
//! 16.5), over the bytes of a self-relative security descriptor: the five rules of this crate (`eigen_datei`, `eigen_ordner`,
//! `verwaltet_datei`, `verwaltet_ordner`, `eltern`) and the new rule `kette_datei` for a file of the chain that takes its list
//! from its own folder. Pure functions on every system; how the bytes come from an open handle is not part of this module.
//!
//! Every error refuses, and no error names a SID.

use crate::Fehler;
use crate::liste::{self, Art, ERLAUBT, LESEN_SCHREIBEN, Sicherheit, VERBOTEN};
use crate::sid::Sid;

/// `INHERIT_ONLY_ACE`: the entry is only handed down and does not count for the entry itself.
const NUR_VERERBEN: u8 = 0x08;

/// A rule of section 16.5 of contract 6, by the name the cases use (`faelle-windows/rechte.json`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Regel {
    /// An own file (the key of `h1`, the files of the store): the check "own list" of a file.
    EigenDatei,
    /// An own folder (chain, store, the folder of the key): the check "own list" of a folder.
    EigenOrdner,
    /// A file of the chain: owner the own account, every allowing entry the own account or `SYSTEM`, also an inherited one, and
    /// the own account reads and writes ([`kette_datei`]).
    KetteDatei,
    /// A file kept by the administrators with the own account as its reader.
    VerwaltetDatei,
    /// A folder kept by the administrators with the own account as its reader.
    VerwaltetOrdner,
    /// The level above a folder kept by the administrators (`%ProgramData%\agent-workbench`).
    Eltern,
}

impl Regel {
    /// The rule of the name `name`, or `None`.
    #[must_use]
    pub fn aus_name(name: &str) -> Option<Self> {
        match name {
            "eigen_datei" => Some(Self::EigenDatei),
            "eigen_ordner" => Some(Self::EigenOrdner),
            "kette_datei" => Some(Self::KetteDatei),
            "verwaltet_datei" => Some(Self::VerwaltetDatei),
            "verwaltet_ordner" => Some(Self::VerwaltetOrdner),
            "eltern" => Some(Self::Eltern),
            _ => None,
        }
    }
}

/// The rule `kette_datei` over a descriptor that was read: the owner is `eigen`; the list exists; every entry is an allowing or
/// denying one; every allowing entry names `eigen` or `SYSTEM`, also an inherited one; and one allowing entry of `eigen` that
/// counts for the file itself holds read and write. Unlike the check "own list" the list need not be protected and may hold
/// inherited entries: a new file of the chain takes the protected list of its own folder (section 16.6). A denying entry only
/// takes away and may name anyone.
fn kette_pruefen(s: &Sicherheit, eigen: &Sid) -> Result<(), Fehler> {
    if s.besitzer.as_ref() != Some(eigen) {
        return Err(Fehler::Fremd);
    }
    let liste = s.liste.as_ref().ok_or(Fehler::Offen)?;
    let system = Sid::system();
    let jeder_gut = liste
        .eintraege
        .iter()
        .all(|e| match (e.typ, e.sid.as_ref()) {
            (VERBOTEN, Some(_)) => true,
            (ERLAUBT, Some(sid)) => sid == eigen || *sid == system,
            _ => false,
        });
    let eigen_darf = liste.eintraege.iter().any(|e| {
        e.typ == ERLAUBT
            && e.flags & NUR_VERERBEN == 0
            && e.sid.as_ref() == Some(eigen)
            && e.maske & LESEN_SCHREIBEN == LESEN_SCHREIBEN
    });
    if jeder_gut && eigen_darf {
        Ok(())
    } else {
        Err(Fehler::Offen)
    }
}

/// The rule `kette_datei` (see [`Regel::KetteDatei`]) over the bytes of a self-relative descriptor with owner and list, as
/// `GetSecurityInfo` gives them; `eigen` is the SID of the own account.
///
/// # Errors
/// [`Fehler::Fremd`] for another owner (also none); [`Fehler::Offen`] for every other breach and for bytes without the whole
/// form of a descriptor.
pub fn kette_datei(bytes: &[u8], eigen: &Sid) -> Result<(), Fehler> {
    kette_pruefen(&liste::beschreibung_lesen(bytes)?, eigen)
}

/// The judgement of the rule `regel` over the bytes of a self-relative descriptor; `eigen` is the SID of the own account, which
/// is the owner of an own entry and the reader of an entry kept by the administrators.
///
/// # Errors
/// [`Fehler::Fremd`] for an owner the rule does not take (also none); [`Fehler::Offen`] for every other breach and for bytes
/// without the whole form of a descriptor.
pub fn urteil(regel: Regel, bytes: &[u8], eigen: &Sid) -> Result<(), Fehler> {
    let s = liste::beschreibung_lesen(bytes)?;
    match regel {
        Regel::EigenDatei => liste::eigen_pruefen(&s, eigen, Art::Datei),
        Regel::EigenOrdner => liste::eigen_pruefen(&s, eigen, Art::Ordner),
        Regel::KetteDatei => kette_pruefen(&s, eigen),
        Regel::VerwaltetDatei => liste::verwaltet_pruefen(&s, eigen, Art::Datei),
        Regel::VerwaltetOrdner => liste::verwaltet_pruefen(&s, eigen, Art::Ordner),
        Regel::Eltern => liste::eltern_pruefen(&s),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::liste::tests::{acl, eintrag, fremd, nutzer, sd};
    use crate::liste::{ALLES, GEERBT, SE_DACL_PROTECTED, VERERBEN};

    /// `FILE_GENERIC_READ`.
    const LESEN: u32 = 0x0012_0089;

    fn kette(
        besitzer: Option<&Sid>,
        steuerung: u16,
        eintraege: Option<&[Vec<u8>]>,
    ) -> Result<(), Fehler> {
        let liste = eintraege.map(acl);
        kette_datei(&sd(besitzer, steuerung, liste.as_deref()), &nutzer())
    }

    #[test]
    fn eine_datei_der_kette_darf_ihre_liste_erben() {
        let n = nutzer();
        let s = Sid::system();
        let geerbt = [
            eintrag(ERLAUBT, GEERBT, ALLES, &n),
            eintrag(ERLAUBT, GEERBT, ALLES, &s),
        ];
        assert_eq!(kette(Some(&n), 0, Some(&geerbt)), Ok(()));
        assert_eq!(kette(Some(&n), SE_DACL_PROTECTED, Some(&geerbt)), Ok(()));
        // exactly read and write is enough; one bit less is not
        let genau = [eintrag(ERLAUBT, 0, LESEN_SCHREIBEN, &n)];
        assert_eq!(kette(Some(&n), 0, Some(&genau)), Ok(()));
        let knapp = [eintrag(ERLAUBT, 0, LESEN_SCHREIBEN & !0x2, &n)];
        assert_eq!(kette(Some(&n), 0, Some(&knapp)), Err(Fehler::Offen));
        let lesen = [eintrag(ERLAUBT, 0, LESEN, &n)];
        assert_eq!(kette(Some(&n), 0, Some(&lesen)), Err(Fehler::Offen));
        // a denying entry of anyone only takes away
        let verboten = [
            eintrag(ERLAUBT, GEERBT, ALLES, &n),
            eintrag(VERBOTEN, 0, ALLES, &fremd()),
        ];
        assert_eq!(kette(Some(&n), 0, Some(&verboten)), Ok(()));
    }

    #[test]
    fn eine_datei_der_kette_hat_keinen_fremden_schreiber() {
        let n = nutzer();
        // another owner, or none
        let gut = [eintrag(ERLAUBT, 0, ALLES, &n)];
        assert_eq!(kette(Some(&fremd()), 0, Some(&gut)), Err(Fehler::Fremd));
        assert_eq!(kette(None, 0, Some(&gut)), Err(Fehler::Fremd));
        // no list at all is open to everyone
        assert_eq!(kette(Some(&n), 0, None), Err(Fehler::Offen));
        // an allowing entry of another account, own or inherited, even one that only reads
        for flags in [0, GEERBT, NUR_VERERBEN] {
            let liste = [
                eintrag(ERLAUBT, 0, ALLES, &n),
                eintrag(ERLAUBT, flags, LESEN, &fremd()),
            ];
            assert_eq!(
                kette(Some(&n), 0, Some(&liste)),
                Err(Fehler::Offen),
                "{flags}"
            );
        }
        // an entry of another type (an audit or object entry) is refused
        let anders = [eintrag(ERLAUBT, 0, ALLES, &n), eintrag(5, 0, ALLES, &n)];
        assert_eq!(kette(Some(&n), 0, Some(&anders)), Err(Fehler::Offen));
        // the right of the own account must count for the file itself, not only be handed down
        let vererbt = [eintrag(ERLAUBT, NUR_VERERBEN | VERERBEN, ALLES, &n)];
        assert_eq!(kette(Some(&n), 0, Some(&vererbt)), Err(Fehler::Offen));
        // a right of SYSTEM alone is no right of the own account; a denying entry of the own account neither
        let system = [eintrag(ERLAUBT, 0, ALLES, &Sid::system())];
        assert_eq!(kette(Some(&n), 0, Some(&system)), Err(Fehler::Offen));
        let nein = [eintrag(VERBOTEN, 0, ALLES, &n)];
        assert_eq!(kette(Some(&n), 0, Some(&nein)), Err(Fehler::Offen));
        // bytes without the form of a descriptor
        assert_eq!(kette_datei(&[1, 0], &n), Err(Fehler::Offen));
    }

    #[test]
    fn jeder_name_hat_seine_regel() {
        for (name, regel) in [
            ("eigen_datei", Regel::EigenDatei),
            ("eigen_ordner", Regel::EigenOrdner),
            ("kette_datei", Regel::KetteDatei),
            ("verwaltet_datei", Regel::VerwaltetDatei),
            ("verwaltet_ordner", Regel::VerwaltetOrdner),
            ("eltern", Regel::Eltern),
        ] {
            assert_eq!(Regel::aus_name(name), Some(regel));
        }
        assert_eq!(Regel::aus_name("kette"), None);
        assert_eq!(Regel::aus_name(""), None);
    }

    #[test]
    fn das_urteil_nimmt_die_regel_des_namens() {
        let n = nutzer();
        let admins = Sid::administratoren();
        let s = Sid::system();
        // an own protected list with full access for a file: own file, own folder and file of the chain pass; the rules of the
        // administrators see another owner
        let eigen = sd(
            Some(&n),
            SE_DACL_PROTECTED,
            Some(&acl(&[eintrag(ERLAUBT, 0, ALLES, &n)])),
        );
        for regel in [Regel::EigenDatei, Regel::EigenOrdner, Regel::KetteDatei] {
            assert_eq!(urteil(regel, &eigen, &n), Ok(()), "{regel:?}");
        }
        for regel in [Regel::VerwaltetDatei, Regel::VerwaltetOrdner, Regel::Eltern] {
            assert_eq!(urteil(regel, &eigen, &n), Err(Fehler::Fremd), "{regel:?}");
        }
        // read and write only: a file passes, a folder needs full access
        let datei = sd(
            Some(&n),
            SE_DACL_PROTECTED,
            Some(&acl(&[eintrag(ERLAUBT, 0, LESEN_SCHREIBEN, &n)])),
        );
        assert_eq!(urteil(Regel::EigenDatei, &datei, &n), Ok(()));
        assert_eq!(urteil(Regel::EigenOrdner, &datei, &n), Err(Fehler::Offen));
        // an inherited list: only the file of the chain takes it
        let geerbt = sd(
            Some(&n),
            0,
            Some(&acl(&[eintrag(ERLAUBT, GEERBT, ALLES, &n)])),
        );
        assert_eq!(urteil(Regel::KetteDatei, &geerbt, &n), Ok(()));
        assert_eq!(urteil(Regel::EigenDatei, &geerbt, &n), Err(Fehler::Offen));
        // kept by the administrators, the own account reads; it may add a folder (FILE_ADD_SUBDIRECTORY) in a folder only
        let verwaltet = |leser: u32| {
            sd(
                Some(&admins),
                SE_DACL_PROTECTED,
                Some(&acl(&[
                    eintrag(ERLAUBT, 0, ALLES, &admins),
                    eintrag(ERLAUBT, 0, ALLES, &s),
                    eintrag(ERLAUBT, 0, leser, &n),
                ])),
            )
        };
        assert_eq!(urteil(Regel::VerwaltetDatei, &verwaltet(LESEN), &n), Ok(()));
        assert_eq!(
            urteil(Regel::VerwaltetOrdner, &verwaltet(0x0012_00ad), &n),
            Ok(())
        );
        assert_eq!(
            urteil(Regel::VerwaltetDatei, &verwaltet(0x0012_00ad), &n),
            Err(Fehler::Offen)
        );
        assert_eq!(urteil(Regel::Eltern, &verwaltet(0x0012_00ad), &n), Ok(()));
        assert_eq!(
            urteil(Regel::KetteDatei, &verwaltet(LESEN), &n),
            Err(Fehler::Fremd)
        );
        // the level above: the own account may not delete inside it
        assert_eq!(
            urteil(Regel::Eltern, &verwaltet(0x0040), &n),
            Err(Fehler::Offen)
        );
        assert_eq!(
            urteil(Regel::VerwaltetOrdner, &verwaltet(0x0012_00a9), &n),
            Ok(())
        );
        // the level above needs no protected list; a folder kept by the administrators does
        let offen = sd(
            Some(&admins),
            0,
            Some(&acl(&[eintrag(ERLAUBT, 0, ALLES, &admins)])),
        );
        assert_eq!(urteil(Regel::Eltern, &offen, &n), Ok(()));
        assert_eq!(
            urteil(Regel::VerwaltetOrdner, &offen, &n),
            Err(Fehler::Offen)
        );
        // bytes without the form refuse under every rule
        assert_eq!(urteil(Regel::Eltern, &[0; 4], &n), Err(Fehler::Offen));
    }
}
