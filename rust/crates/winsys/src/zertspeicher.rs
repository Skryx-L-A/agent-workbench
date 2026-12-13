//! The certificate stores of the person for the app container (contract windows-einschluss, addendum "Zertifikatsspeicher der
//! Person"; Entscheid des Orchestrators, 12.12.2026), without the system: which keys get the entry, the new list of a key, and
//! the checks after setting and after removing. The module `sys::windows` opens the keys, reads and writes their lists and
//! walks the keys below them ([`System`]).
//!
//! The chain engine of a harness in the container (`copilot`) reads the public certificates of the stores of the person below
//! `HKCU\Software\Microsoft\SystemCertificates`; without reading them it builds no chain and reaches no exit. Step 6d gives the
//! app container SID `KEY_READ`, handed down to the keys below (`CI`), on exactly the keys of [`SPEICHER`] that exist. A missing
//! key is skipped and never made. The parent key and every other key (`My`, `Request`, `AddressBook`, ...) stay as they are:
//! `My` holds the references to the private keys of the person.
//!
//! The head of the list (decision recorded in the contract): the system writes a list with inheritance (`SetSecurityInfo`) in
//! the form of automatic inheritance. A key whose head was `D:` (without `AI`) with own copies of the entries its parent hands
//! down has after the write the head `D:AI`, and those copies stand as inherited entries (`ID`), with the same SIDs, rights and
//! inheritance flags; removing leaves this form. The rights in effect are the same. The old form is not written back: that
//! needs a write without inheritance on the key and on every key below it (each certificate is a key), while taking the entry
//! out of the keys below needs the write with inheritance, which always leaves the new form. So the checks compare the set of
//! entries of every other SID, each as its bytes with the flag `ID` cleared (SID, rights, inheritance flags without `ID`, and
//! the type), and the protection of the list (`P`), which must never change; the bit `AI` is not compared.

use crate::Fehler;
use crate::freigabe::{self, Freigabe};
use crate::liste::{self, ERLAUBT, GEERBT, Liste, Sicherheit};
use crate::sid::Sid;

/// The parent key of the stores below `HKEY_CURRENT_USER`. It is never written.
pub(crate) const WURZEL: &str = r"Software\Microsoft\SystemCertificates";

/// The stores whose keys get the entry, in this order: the certificates of authorities and roots, the list of refused
/// certificates and the trusted people. Only these (Entscheid des Orchestrators, 12.12.2026).
pub(crate) const SPEICHER: [&str; 7] = [
    "CA",
    "Root",
    "AuthRoot",
    "Disallowed",
    "TrustedPeople",
    "trust",
    "SmartCardRoot",
];

/// `KEY_READ` of `winnt.h`: `READ_CONTROL`, `KEY_QUERY_VALUE`, `KEY_ENUMERATE_SUB_KEYS` and `KEY_NOTIFY`.
pub(crate) const KEY_READ: u32 = 0x0002_0019;
/// `CONTAINER_INHERIT_ACE`: the keys below take the entry (a key has no objects that are not containers).
pub(crate) const UNTERSCHLUESSEL_ERBEN: u8 = 0x02;

/// The entry of the app container SID on a key of [`SPEICHER`]: `KEY_READ`, handed down to every key below.
pub(crate) const LESEN: Freigabe = Freigabe {
    maske: KEY_READ,
    flags: UNTERSCHLUESSEL_ERBEN,
};

/// The calls of the system for the stores: implemented by `sys::windows`, and by a stand-in in the tests.
pub(crate) trait System {
    /// An open key.
    type Schluessel;

    /// Opens the key of the store `name` below [`WURZEL`] of the person, for reading and for writing its list; never makes it.
    ///
    /// # Errors
    /// [`Fehler::Fehlt`] for a missing key; every other error of the system.
    fn oeffnen(&self, name: &str) -> Result<Self::Schluessel, Fehler>;

    /// The security descriptor of the open key.
    ///
    /// # Errors
    /// Every error of the system.
    fn lesen(&self, k: &Self::Schluessel) -> Result<Sicherheit, Fehler>;

    /// Writes the list `acl` of the key with inheritance to the keys below it, with the protection of the control word `alt`.
    ///
    /// # Errors
    /// Every error of the system.
    fn schreiben(&self, k: &Self::Schluessel, acl: &[u8], alt: u16) -> Result<(), Fehler>;

    /// The security descriptors of every key below the open key, the key itself left out.
    ///
    /// # Errors
    /// Every error of the system; a tree beyond the limit of the system layer.
    fn darunter(&self, k: &Self::Schluessel) -> Result<Vec<Sicherheit>, Fehler>;
}

/// Whether `e` is an entry of `sid`, of any type.
fn von(e: &liste::Eintrag, sid: &Sid) -> bool {
    e.sid.as_ref() == Some(sid)
}

/// The entries of every SID but `sid`, each as its bytes with the flag `ID` cleared, sorted and without repeats: SID, rights,
/// inheritance flags without `ID`, and the type. Two lists with the same set have the same rights in effect for every other
/// SID, also when the system turned an own copy of an entry of the parent into an inherited entry.
pub(crate) fn menge(l: &Liste, sid: &Sid) -> Vec<Vec<u8>> {
    let mut m: Vec<Vec<u8>> = l
        .eintraege
        .iter()
        .filter(|e| !von(e, sid))
        .map(|e| {
            let mut roh = e.roh.clone();
            if let Some(f) = roh.get_mut(1) {
                *f &= !GEERBT;
            }
            roh
        })
        .collect();
    m.sort();
    m.dedup();
    m
}

/// The new list of a key of a store: with the entry [`LESEN`] of `sid` (`setzen`), or without every own entry of `sid`. `None`
/// when the list stands so already.
///
/// # Errors
/// [`Fehler::Offen`] when the new list does not fit the size of a list.
pub(crate) fn neue_liste(l: &Liste, sid: &Sid, setzen: bool) -> Result<Option<Vec<u8>>, Fehler> {
    if setzen {
        return freigabe::setzen(l, sid, LESEN);
    }
    if !l
        .eintraege
        .iter()
        .any(|e| von(e, sid) && e.flags & GEERBT == 0)
    {
        return Ok(None);
    }
    let rest = l
        .eintraege
        .iter()
        .filter(|e| !von(e, sid) || e.flags & GEERBT != 0)
        .map(|e| e.roh.as_slice());
    liste::liste_bauen(l.revision, rest)
        .map(Some)
        .ok_or(Fehler::Offen)
}

/// Whether the key stands as asked after the write: the protection of its list is the old one, the entries of every other SID
/// are the old set ([`menge`]), and the entry [`LESEN`] of `sid` stands (`setzen`) or no entry of `sid` stands at all, own or
/// inherited.
pub(crate) fn schluessel_fertig(
    vorher: &Sicherheit,
    nachher: &Sicherheit,
    sid: &Sid,
    setzen: bool,
) -> bool {
    let (Some(alt), Some(neu)) = (vorher.liste.as_ref(), nachher.liste.as_ref()) else {
        return false;
    };
    let sid_recht = if setzen {
        freigabe::hat(neu, sid, LESEN)
    } else {
        !neu.eintraege.iter().any(|e| von(e, sid))
    };
    vorher.geschuetzt() == nachher.geschuetzt() && menge(alt, sid) == menge(neu, sid) && sid_recht
}

/// Whether a key below a key of a store stands as asked: after setting, a key whose list takes entries from its parent holds an
/// inherited allowing entry of `sid` with at least `KEY_READ` (a protected key takes nothing and is not judged); after removing,
/// no entry of `sid` stands, own or inherited, also on a protected key.
pub(crate) fn darunter_fertig(s: &Sicherheit, sid: &Sid, setzen: bool) -> bool {
    let Some(l) = s.liste.as_ref() else {
        return !setzen || s.geschuetzt();
    };
    if setzen {
        s.geschuetzt()
            || l.eintraege.iter().any(|e| {
                von(e, sid)
                    && e.typ == ERLAUBT
                    && e.flags & GEERBT != 0
                    && e.maske & KEY_READ == KEY_READ
            })
    } else {
        !l.eintraege.iter().any(|e| von(e, sid))
    }
}

/// Sets (`setzen`) or removes the entry of the app container SID `sid` on the keys of [`SPEICHER`] that exist. Every key is
/// opened before the first change; a missing key ([`Fehler::Fehlt`]) is skipped and never made. Each key: its list is read, the
/// new one written with inheritance (only when it changes), read back and judged ([`schluessel_fertig`]), and every key below
/// it judged ([`darunter_fertig`]). Repeatable in both directions.
///
/// # Errors
/// [`Fehler::Form`] for a SID that is no app container SID; [`Fehler::Offen`] for a key without a list;
/// [`Fehler::Zurueckgelesen`] when a key or a key below it does not stand as asked; every other error of the system. Nothing
/// falls back.
pub(crate) fn ausfuehren<S: System>(sys: &S, sid: &Sid, setzen: bool) -> Result<(), Fehler> {
    if !sid.ist_appcontainer() {
        return Err(Fehler::Form);
    }
    let mut offen = Vec::new();
    for name in SPEICHER {
        match sys.oeffnen(name) {
            Ok(k) => offen.push(k),
            Err(Fehler::Fehlt) => {}
            Err(e) => return Err(e),
        }
    }
    for k in &offen {
        let vorher = sys.lesen(k)?;
        let liste = vorher.liste.as_ref().ok_or(Fehler::Offen)?;
        if let Some(neu) = neue_liste(liste, sid, setzen)? {
            sys.schreiben(k, &neu, vorher.steuerung)?;
        }
        let nachher = sys.lesen(k)?;
        if !schluessel_fertig(&vorher, &nachher, sid, setzen) {
            return Err(Fehler::Zurueckgelesen);
        }
        if !sys
            .darunter(k)?
            .iter()
            .all(|s| darunter_fertig(s, sid, setzen))
        {
            return Err(Fehler::Zurueckgelesen);
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;
    use std::collections::BTreeMap;

    use super::*;
    use crate::liste::SE_DACL_PROTECTED;
    use crate::liste::tests::{acl, eintrag, nutzer, sd};
    use crate::liste::{VERBOTEN, beschreibung_lesen};

    /// Stores that stay closed to the container: `My` (the certificates of the person with the references to their private
    /// keys), `Request` and `AddressBook`. No key of this list may ever stand in [`SPEICHER`].
    const ZU: [&str; 3] = ["My", "Request", "AddressBook"];

    /// `SE_DACL_AUTO_INHERITED`: the head `AI`.
    const AI: u16 = 0x0400;
    /// `OBJECT_INHERIT_ACE | CONTAINER_INHERIT_ACE`.
    const OICI: u8 = 0x03;
    /// `KEY_ALL_ACCESS`.
    const ALLES: u32 = 0x000F_003F;

    fn ac() -> Sid {
        Sid::aus_text("S-1-15-2-1-2-3-4-5-6-7").expect("form")
    }

    fn anderer_ac() -> Sid {
        Sid::aus_text("S-1-15-2-9-9-9-9-9-9-9").expect("form")
    }

    fn system() -> Sid {
        Sid::system()
    }

    /// The entries a key of a store holds before: the person and `SYSTEM` with full rights, handed down, as own copies of the
    /// entries of the parent (head `D:`, measured on the keys of the stores of a person).
    fn alt_eintraege(geerbt: bool) -> Vec<Vec<u8>> {
        let id = if geerbt { GEERBT } else { 0 };
        vec![
            eintrag(ERLAUBT, OICI | id, ALLES, &nutzer()),
            eintrag(ERLAUBT, OICI | id, ALLES, &system()),
        ]
    }

    fn sicherheit(steuerung: u16, eintraege: &[Vec<u8>]) -> Sicherheit {
        beschreibung_lesen(&sd(Some(&nutzer()), steuerung, Some(&acl(eintraege)))).expect("form")
    }

    /// One key of the stand-in: its list and the keys below it.
    #[derive(Clone)]
    struct Schl {
        steuerung: u16,
        eintraege: Vec<Vec<u8>>,
        kinder: Vec<(u16, Vec<Vec<u8>>)>,
    }

    /// How the stand-in system writes.
    #[derive(Clone, Copy, PartialEq, Eq)]
    enum Schreibart {
        /// As Windows: the head gets `AI`, own copies of the entries of the parent become inherited, every handed-down entry of
        /// the key reaches the keys below it that take entries.
        Windows,
        /// The write reports success but changes nothing.
        Nichts,
        /// The write is the one of Windows, but takes the protection off the list.
        OhneSchutz,
        /// The write fails with `ERROR_ACCESS_DENIED`.
        Verweigert,
        /// The write hands nothing down to the keys below.
        OhneWeitergabe,
    }

    struct Attrappe {
        schluessel: RefCell<BTreeMap<String, Schl>>,
        art: Schreibart,
        geoeffnet: RefCell<Vec<String>>,
        geschrieben: RefCell<Vec<String>>,
    }

    impl Attrappe {
        fn neu(namen: &[&str], art: Schreibart) -> Self {
            let mut m = BTreeMap::new();
            for n in namen.iter().chain([&ELTERN]) {
                m.insert(
                    (*n).to_owned(),
                    Schl {
                        steuerung: 0,
                        eintraege: alt_eintraege(false),
                        kinder: vec![(0, alt_eintraege(false)), (0, alt_eintraege(false))],
                    },
                );
            }
            Self {
                schluessel: RefCell::new(m),
                art,
                geoeffnet: RefCell::new(Vec::new()),
                geschrieben: RefCell::new(Vec::new()),
            }
        }

        /// A key that holds `sid` on every key below it, inherited.
        fn eintrag_bleibt_darunter(&self, name: &str, sid: &Sid) {
            let mut m = self.schluessel.borrow_mut();
            let k = m.get_mut(name).expect("key");
            for (_, e) in &mut k.kinder {
                e.push(eintrag(
                    ERLAUBT,
                    UNTERSCHLUESSEL_ERBEN | GEERBT,
                    KEY_READ,
                    sid,
                ));
            }
        }
    }

    /// The own entries of the parent that hand down, with `ID`: what a key below takes.
    fn weitergabe(eintraege: &[Vec<u8>]) -> Vec<Vec<u8>> {
        eintraege
            .iter()
            .filter(|e| e[1] & UNTERSCHLUESSEL_ERBEN != 0)
            .map(|e| {
                let mut e = e.clone();
                e[1] |= GEERBT;
                e
            })
            .collect()
    }

    /// The list of a key that takes entries, as the system writes it with automatic inheritance: an own copy of an entry the
    /// parent hands down goes (it stands inherited now), every other own entry stays, the old inherited entries go, and the
    /// entries the parent hands down `erbe` come in.
    fn umformen(eintraege: &[Vec<u8>], erbe: &[Vec<u8>]) -> Vec<Vec<u8>> {
        let mut aus: Vec<Vec<u8>> = eintraege
            .iter()
            .filter(|e| {
                let mut g = (*e).clone();
                g[1] |= GEERBT;
                e[1] & GEERBT == 0 && !erbe.contains(&g)
            })
            .cloned()
            .collect();
        aus.extend(erbe.iter().cloned());
        aus
    }

    impl System for Attrappe {
        type Schluessel = String;

        fn oeffnen(&self, name: &str) -> Result<String, Fehler> {
            self.geoeffnet.borrow_mut().push(name.to_owned());
            if self.schluessel.borrow().contains_key(name) {
                Ok(name.to_owned())
            } else {
                Err(Fehler::Fehlt)
            }
        }

        fn lesen(&self, k: &String) -> Result<Sicherheit, Fehler> {
            let m = self.schluessel.borrow();
            let s = m.get(k).ok_or(Fehler::Fehlt)?;
            Ok(sicherheit(s.steuerung, &s.eintraege))
        }

        fn schreiben(&self, k: &String, neu: &[u8], alt: u16) -> Result<(), Fehler> {
            self.geschrieben.borrow_mut().push(k.clone());
            let mut m = self.schluessel.borrow_mut();
            let s = m.get_mut(k).ok_or(Fehler::Fehlt)?;
            let l = liste::liste_lesen(neu)?;
            let neu: Vec<Vec<u8>> = l.eintraege.iter().map(|e| e.roh.clone()).collect();
            match self.art {
                Schreibart::Nichts => {}
                Schreibart::Verweigert => return Err(Fehler::Os(5)),
                Schreibart::Windows | Schreibart::OhneWeitergabe | Schreibart::OhneSchutz => {
                    // `OhneSchutz` writes as Windows, but the list loses its protection
                    let schutz = if self.art == Schreibart::OhneSchutz {
                        0
                    } else {
                        alt & SE_DACL_PROTECTED
                    };
                    s.eintraege = if schutz != 0 {
                        neu
                    } else {
                        umformen(&neu, &weitergabe(&alt_eintraege(false)))
                    };
                    s.steuerung = schutz | AI;
                    if self.art != Schreibart::OhneWeitergabe {
                        let erbe = weitergabe(&s.eintraege);
                        for (st, e) in &mut s.kinder {
                            if *st & SE_DACL_PROTECTED == 0 {
                                *st |= AI;
                                *e = umformen(e, &erbe);
                            }
                        }
                    }
                }
            }
            Ok(())
        }

        fn darunter(&self, k: &String) -> Result<Vec<Sicherheit>, Fehler> {
            let m = self.schluessel.borrow();
            let s = m.get(k).ok_or(Fehler::Fehlt)?;
            Ok(s.kinder.iter().map(|(st, e)| sicherheit(*st, e)).collect())
        }
    }

    /// The stand-in with an open of `Disallowed` that the system refuses.
    struct Kaputt(Attrappe);
    impl System for Kaputt {
        type Schluessel = String;
        fn oeffnen(&self, name: &str) -> Result<String, Fehler> {
            if name == "Disallowed" {
                return Err(Fehler::Os(5));
            }
            self.0.oeffnen(name)
        }
        fn lesen(&self, k: &String) -> Result<Sicherheit, Fehler> {
            self.0.lesen(k)
        }
        fn schreiben(&self, k: &String, acl: &[u8], alt: u16) -> Result<(), Fehler> {
            self.0.schreiben(k, acl, alt)
        }
        fn darunter(&self, k: &String) -> Result<Vec<Sicherheit>, Fehler> {
            self.0.darunter(k)
        }
    }

    /// The stand-in of the parent key [`WURZEL`]: always in the stand-in, never to be opened or written.
    const ELTERN: &str = "";

    const VORHANDEN: [&str; 9] = [
        "CA",
        "Root",
        "Disallowed",
        "TrustedPeople",
        "trust",
        "SmartCardRoot",
        "My",
        "Request",
        "AddressBook",
    ];

    /// The list holds exactly the seven stores, and none that stays closed.
    #[test]
    fn nur_die_sieben_speicher() {
        assert_eq!(
            SPEICHER,
            [
                "CA",
                "Root",
                "AuthRoot",
                "Disallowed",
                "TrustedPeople",
                "trust",
                "SmartCardRoot"
            ]
        );
        for z in ZU {
            assert!(
                !SPEICHER.iter().any(|s| s.eq_ignore_ascii_case(z)),
                "{z} must stay closed"
            );
        }
        assert_eq!(WURZEL, r"Software\Microsoft\SystemCertificates");
        assert!(!SPEICHER.iter().any(|s| s.is_empty() || s.contains('\\')));
        assert_eq!(LESEN.maske, 0x0002_0019);
        assert_eq!(LESEN.flags, 0x02);
    }

    /// Setting opens only the seven stores, skips the missing one without making it, writes each present store once, never the
    /// parent and never `My`, `Request` or `AddressBook`; every key below takes the entry. Setting again writes nothing.
    #[test]
    fn setzen_nur_vorhandene_speicher() {
        let a = Attrappe::neu(&VORHANDEN, Schreibart::Windows);
        assert_eq!(ausfuehren(&a, &ac(), true), Ok(()));
        assert_eq!(*a.geoeffnet.borrow(), SPEICHER.to_vec());
        let geschrieben = a.geschrieben.borrow().clone();
        assert_eq!(
            geschrieben,
            [
                "CA",
                "Root",
                "Disallowed",
                "TrustedPeople",
                "trust",
                "SmartCardRoot"
            ]
        );
        assert!(
            !a.schluessel.borrow().contains_key("AuthRoot"),
            "a missing store is never made"
        );
        for zu in ZU {
            assert!(!geschrieben.iter().any(|g| g == zu));
            let m = a.schluessel.borrow();
            let k = m.get(zu).expect("key");
            assert!(
                k.eintraege.iter().all(|e| !e.ends_with(ac().bytes())),
                "{zu} untouched"
            );
        }
        assert!(
            !a.geoeffnet
                .borrow()
                .iter()
                .any(|g| g == ELTERN || g == WURZEL),
            "the parent is never opened"
        );
        assert!(
            !geschrieben.iter().any(|g| g == ELTERN || g == WURZEL),
            "the parent is never written"
        );
        let eltern = a.schluessel.borrow().get(ELTERN).expect("key").clone();
        assert_eq!(
            (eltern.steuerung, eltern.eintraege),
            (0, alt_eintraege(false))
        );
        for name in &geschrieben {
            let m = a.schluessel.borrow();
            let k = m.get(name).expect("key");
            let s = sicherheit(k.steuerung, &k.eintraege);
            assert!(freigabe::hat(s.liste.as_ref().expect("list"), &ac(), LESEN));
            for (st, e) in &k.kinder {
                assert!(darunter_fertig(&sicherheit(*st, e), &ac(), true));
            }
        }
        a.geschrieben.borrow_mut().clear();
        assert_eq!(ausfuehren(&a, &ac(), true), Ok(()));
        assert!(
            a.geschrieben.borrow().is_empty(),
            "setting again writes nothing"
        );
    }

    /// Removing after setting leaves no entry of the SID on the stores and the keys below; the head stays `AI`, the entries of
    /// the person and of `SYSTEM` stand inherited, the set compares equal. Removing again writes nothing.
    #[test]
    fn entfernen_laesst_keinen_eintrag() {
        let a = Attrappe::neu(&VORHANDEN, Schreibart::Windows);
        let vorher = a
            .schluessel
            .borrow()
            .get("CA")
            .expect("key")
            .eintraege
            .clone();
        assert_eq!(ausfuehren(&a, &ac(), true), Ok(()));
        assert_eq!(ausfuehren(&a, &ac(), false), Ok(()));
        let m = a.schluessel.borrow();
        for name in SPEICHER.iter().filter(|n| m.contains_key(**n)) {
            let k = m.get(*name).expect("key");
            let s = sicherheit(k.steuerung, &k.eintraege);
            assert!(
                s.liste
                    .as_ref()
                    .expect("list")
                    .eintraege
                    .iter()
                    .all(|e| e.sid != Some(ac()))
            );
            assert!(k.kinder.iter().all(|(st, e)| darunter_fertig(
                &sicherheit(*st, e),
                &ac(),
                false
            )));
            // the known change of form: AI in the head, the copies now inherited; the set of the other SIDs is the old one
            assert_eq!(k.steuerung & AI, AI);
            assert_ne!(k.eintraege, vorher);
            assert_eq!(
                menge(s.liste.as_ref().expect("list"), &ac()),
                menge(sicherheit(0, &vorher).liste.as_ref().expect("list"), &ac())
            );
        }
        drop(m);
        a.geschrieben.borrow_mut().clear();
        assert_eq!(ausfuehren(&a, &ac(), false), Ok(()));
        assert!(a.geschrieben.borrow().is_empty());
    }

    /// Removing is repeatable without any state of a setting: with none of the stores (only the parent exists), and on stores that
    /// never held the entry, with a protected key below that the write with inheritance never reached (as `Root\ProtectedRoots`,
    /// whose list the person may read but not write), removing ends with success and writes nothing, also a second time.
    #[test]
    fn entfernen_ohne_speicher_und_auf_sauberem_speicher() {
        let leer = Attrappe::neu(&[], Schreibart::Verweigert);
        assert_eq!(ausfuehren(&leer, &ac(), false), Ok(()));
        assert_eq!(ausfuehren(&leer, &ac(), false), Ok(()));
        assert_eq!(
            *leer.geoeffnet.borrow(),
            [SPEICHER.to_vec(), SPEICHER.to_vec()].concat()
        );
        assert!(leer.geschrieben.borrow().is_empty());

        let a = Attrappe::neu(&VORHANDEN, Schreibart::Verweigert);
        a.schluessel
            .borrow_mut()
            .get_mut("Root")
            .expect("key")
            .kinder
            .push((
                SE_DACL_PROTECTED,
                vec![eintrag(ERLAUBT, 0, KEY_READ, &nutzer())],
            ));
        for _ in 0..2 {
            assert_eq!(ausfuehren(&a, &ac(), false), Ok(()));
        }
        assert!(
            a.geschrieben.borrow().is_empty(),
            "a clean store is never written"
        );
    }

    /// Removing takes out every own entry of the SID (also an old one with other rights), keeps the entries of another app
    /// container, and never the entries of the person.
    #[test]
    fn entfernen_nimmt_jeden_eigenen_eintrag_der_sid() {
        let mut e = alt_eintraege(false);
        e.insert(0, eintrag(ERLAUBT, 0, 0x1, &ac()));
        e.insert(0, eintrag(VERBOTEN, 0, 0x2, &ac()));
        e.push(eintrag(
            ERLAUBT,
            UNTERSCHLUESSEL_ERBEN,
            KEY_READ,
            &anderer_ac(),
        ));
        let l = sicherheit(0, &e).liste.expect("list");
        let neu = neue_liste(&l, &ac(), false)
            .expect("size")
            .expect("changes");
        let neu = liste::liste_lesen(&neu).expect("form");
        assert!(neu.eintraege.iter().all(|x| x.sid != Some(ac())));
        assert_eq!(menge(&neu, &ac()), menge(&l, &ac()));
        assert_eq!(neu.eintraege.len(), 3);
    }

    /// Counter probe: an entry of the SID that stays on a key below makes removing fail.
    #[test]
    fn gegenprobe_rest_darunter() {
        let a = Attrappe::neu(&VORHANDEN, Schreibart::Windows);
        a.eintrag_bleibt_darunter("trust", &ac());
        assert_eq!(ausfuehren(&a, &ac(), false), Err(Fehler::Zurueckgelesen));
    }

    /// Counter probe: a write that reports success but leaves the entry makes removing fail; one that does not put it in makes
    /// setting fail.
    #[test]
    fn gegenprobe_eintrag_bleibt() {
        let a = Attrappe::neu(&VORHANDEN, Schreibart::Windows);
        assert_eq!(ausfuehren(&a, &ac(), true), Ok(()));
        let b = Attrappe {
            schluessel: RefCell::new(a.schluessel.borrow().clone()),
            art: Schreibart::Nichts,
            geoeffnet: RefCell::new(Vec::new()),
            geschrieben: RefCell::new(Vec::new()),
        };
        assert_eq!(ausfuehren(&b, &ac(), false), Err(Fehler::Zurueckgelesen));
        let c = Attrappe::neu(&VORHANDEN, Schreibart::Nichts);
        assert_eq!(ausfuehren(&c, &ac(), true), Err(Fehler::Zurueckgelesen));
    }

    /// Counter probe: a write that does not reach the keys below makes setting fail.
    #[test]
    fn gegenprobe_ohne_weitergabe() {
        let a = Attrappe::neu(&VORHANDEN, Schreibart::OhneWeitergabe);
        assert_eq!(ausfuehren(&a, &ac(), true), Err(Fehler::Zurueckgelesen));
    }

    /// The protection of the list never changes: a write that takes it off fails, and a protected key keeps it.
    #[test]
    fn schutz_bleibt() {
        let a = Attrappe::neu(&["CA"], Schreibart::OhneSchutz);
        a.schluessel
            .borrow_mut()
            .get_mut("CA")
            .expect("key")
            .steuerung = SE_DACL_PROTECTED;
        assert_eq!(ausfuehren(&a, &ac(), true), Err(Fehler::Zurueckgelesen));
        let b = Attrappe::neu(&["CA"], Schreibart::Windows);
        b.schluessel
            .borrow_mut()
            .get_mut("CA")
            .expect("key")
            .steuerung = SE_DACL_PROTECTED;
        assert_eq!(ausfuehren(&b, &ac(), true), Ok(()));
        assert_eq!(ausfuehren(&b, &ac(), false), Ok(()));
        let st = b.schluessel.borrow().get("CA").expect("key").steuerung;
        assert_eq!(st & SE_DACL_PROTECTED, SE_DACL_PROTECTED);
    }

    /// The head: `AI` and inherited copies compare equal to the old form; another SID, another right, another inheritance flag
    /// or the protection do not.
    #[test]
    fn kopf_und_menge() {
        let vorher = sicherheit(0, &alt_eintraege(false));
        let mut neu_e = alt_eintraege(true);
        neu_e.insert(0, eintrag(ERLAUBT, UNTERSCHLUESSEL_ERBEN, KEY_READ, &ac()));
        let nachher = sicherheit(AI, &neu_e);
        assert!(schluessel_fertig(&vorher, &nachher, &ac(), true));
        assert!(
            !schluessel_fertig(&vorher, &nachher, &ac(), false),
            "the entry of the SID stands"
        );
        let ohne = sicherheit(AI, &alt_eintraege(true));
        assert!(schluessel_fertig(&nachher, &ohne, &ac(), false));
        // the protection changed
        assert!(!schluessel_fertig(
            &vorher,
            &sicherheit(AI | SE_DACL_PROTECTED, &neu_e),
            &ac(),
            true
        ));
        // another right of the person, another inheritance flag, an entry of another SID more
        for (i, anders) in [
            eintrag(ERLAUBT, OICI | GEERBT, KEY_READ, &nutzer()),
            eintrag(ERLAUBT, UNTERSCHLUESSEL_ERBEN | GEERBT, ALLES, &nutzer()),
            eintrag(VERBOTEN, OICI | GEERBT, ALLES, &nutzer()),
        ]
        .into_iter()
        .enumerate()
        {
            let mut e = neu_e.clone();
            e[1] = anders;
            assert!(
                !schluessel_fertig(&vorher, &sicherheit(AI, &e), &ac(), true),
                "{i}"
            );
        }
        let mut mehr = neu_e.clone();
        mehr.push(eintrag(ERLAUBT, 0, KEY_READ, &anderer_ac()));
        assert!(!schluessel_fertig(
            &vorher,
            &sicherheit(AI, &mehr),
            &ac(),
            true
        ));
        // an inherited entry of the SID on the key itself stays after removing: not done
        let mut geerbt = alt_eintraege(true);
        geerbt.push(eintrag(
            ERLAUBT,
            UNTERSCHLUESSEL_ERBEN | GEERBT,
            KEY_READ,
            &ac(),
        ));
        assert!(!schluessel_fertig(
            &nachher,
            &sicherheit(AI, &geerbt),
            &ac(),
            false
        ));
        // a key without a list is never done
        let leer = Sicherheit {
            besitzer: None,
            steuerung: 0,
            liste: None,
        };
        assert!(!schluessel_fertig(&vorher, &leer, &ac(), true));
        assert!(!schluessel_fertig(&leer, &nachher, &ac(), true));
    }

    /// A key below: after setting it needs the inherited entry with `KEY_READ` unless it is protected; after removing no entry
    /// of the SID may stand on it, protected or not.
    #[test]
    fn schluessel_darunter() {
        let mit = |flags, maske| {
            let mut e = alt_eintraege(true);
            e.push(eintrag(ERLAUBT, flags, maske, &ac()));
            e
        };
        assert!(darunter_fertig(
            &sicherheit(AI, &mit(UNTERSCHLUESSEL_ERBEN | GEERBT, KEY_READ)),
            &ac(),
            true
        ));
        assert!(!darunter_fertig(
            &sicherheit(AI, &alt_eintraege(true)),
            &ac(),
            true
        ));
        assert!(
            !darunter_fertig(
                &sicherheit(AI, &mit(UNTERSCHLUESSEL_ERBEN, KEY_READ)),
                &ac(),
                true
            ),
            "own, not inherited"
        );
        assert!(
            !darunter_fertig(
                &sicherheit(AI, &mit(UNTERSCHLUESSEL_ERBEN | GEERBT, 0x1)),
                &ac(),
                true
            ),
            "too few rights"
        );
        assert!(darunter_fertig(
            &sicherheit(SE_DACL_PROTECTED, &alt_eintraege(false)),
            &ac(),
            true
        ));
        assert!(darunter_fertig(
            &sicherheit(AI, &alt_eintraege(true)),
            &ac(),
            false
        ));
        for p in [0, SE_DACL_PROTECTED] {
            assert!(!darunter_fertig(
                &sicherheit(p, &mit(UNTERSCHLUESSEL_ERBEN | GEERBT, KEY_READ)),
                &ac(),
                false
            ));
            assert!(!darunter_fertig(&sicherheit(p, &mit(0, 0x1)), &ac(), false));
        }
    }

    /// Every error ends at once, nothing falls back: a refused write is the error of the system (step 6d names its number), an
    /// error of an open stops before the first change, a SID of no app container never opens a key.
    #[test]
    fn fehler_enden_sofort() {
        let a = Attrappe::neu(&VORHANDEN, Schreibart::Verweigert);
        assert_eq!(ausfuehren(&a, &ac(), true), Err(Fehler::Os(5)));
        assert_eq!(a.geschrieben.borrow().len(), 1);

        let b = Kaputt(Attrappe::neu(&VORHANDEN, Schreibart::Windows));
        assert_eq!(ausfuehren(&b, &ac(), true), Err(Fehler::Os(5)));
        assert!(
            b.0.geschrieben.borrow().is_empty(),
            "no change before every key is open"
        );

        let c = Attrappe::neu(&VORHANDEN, Schreibart::Windows);
        assert_eq!(ausfuehren(&c, &nutzer(), true), Err(Fehler::Form));
        assert!(c.geoeffnet.borrow().is_empty());
    }
}
