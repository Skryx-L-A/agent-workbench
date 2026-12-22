//! The company default (contract, sections 15.2, 15.11 and 15.12): its form (stage H4), the check of file, folder and
//! parents from the data of `fstat` (stage H3) and the part of the [`Stand`] that comes from it.
//!
//! The library reads no file. The caller opens folder and file through descriptors, measures them with `fstat` and
//! hands in the data ([`Angabe`]) and the bytes. The mapping of an account to a pseudonym belongs to the caller as well
//! (15.2, DI-L11 point 4); [`Firmenvorgabe::stand`] takes it as a function.

use serde_json::{Map, Value};

use crate::einstellung::{Stand, Werte};
use crate::identitaet::Abbildung;
use crate::json;
use crate::katalog::{self, Bereich, LESEKLASSEN, Platz};
use crate::routenfreigaben::Routenfreigaben;

/// Name of the list of the admin accounts.
pub const ADMINS: &str = "admins";
/// Name of the optional object of the values of the level `firma` (OPEN 32 b, section 15.12.4).
pub const WERTE: &str = "werte";
/// Most bytes of the file; a longer file is a load error (H4, DI-E2 point 1).
pub const GRENZE_DATEI: usize = 1_048_576;
/// Write permission for group or others (H3).
pub const UNSICHER: u32 = 0o022;
/// uid of root, the owner of every parent folder (H3).
pub const ROOT: u32 = 0;

/// The two codes of the company default that the library decides (15.12.3, H3 and H4; DI-E2 point 1).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Vorgabefehler {
    /// H3: the file, its folder or a parent is not in the required form.
    DateiUnsicher,
    /// H4: the file does not have the form, or an account in `leseklassen` has no pseudonym.
    Ladefehler,
}

impl Vorgabefehler {
    /// The fixed text of the code.
    #[must_use]
    pub fn text(self) -> &'static str {
        match self {
            Vorgabefehler::DateiUnsicher => "firmenvorgabe.datei_unsicher",
            Vorgabefehler::Ladefehler => "firmenvorgabe.ladefehler",
        }
    }
}

/// A notice of the loading of the company default (OPEN 11, decided 04.12.2026): the file stays valid, the caller passes the
/// fixed text on unchanged.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Vorgabehinweis {
    /// An account in `admins` begins with `_`: it is no admin. One notice per such account; the notice names no account.
    KontoUnterstrich,
}

impl Vorgabehinweis {
    /// The fixed text of the code.
    #[must_use]
    pub fn text(self) -> &'static str {
        match self {
            Vorgabehinweis::KontoUnterstrich => "firmenvorgabe.konto_unterstrich",
        }
    }
}

/// The kind of a directory entry, as `lstat` or `fstat` reports it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Art {
    /// A regular file.
    Datei,
    /// A folder.
    Ordner,
    /// A symbolic link.
    Verweis,
    /// Anything else (socket, FIFO, device).
    Andere,
}

/// What H3 needs of one entry: kind, owner and permission bits (`st_mode & 0o7777`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Angabe {
    /// The kind.
    pub art: Art,
    /// The uid of the owner.
    pub uid: u32,
    /// The permission bits.
    pub modus: u32,
}

/// `true` if the entry has the kind `art`, belongs to `eigner` and is writable neither for the group nor for others.
#[must_use]
pub fn sicher(a: &Angabe, art: Art, eigner: u32) -> bool {
    a.art == art && a.uid == eigner && a.modus & UNSICHER == 0
}

/// The data of H3 for one check. `None` stands for a call that failed (the entry is missing, `O_NOFOLLOW` met a
/// link, `fstat` failed); it counts as not safe.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Lage {
    /// Every parent of the folder up to `/`, from `lstat`.
    pub eltern: Vec<Option<Angabe>>,
    /// The folder, from `fstat` of its open descriptor.
    pub ordner: Option<Angabe>,
    /// The file, from `fstat` of its open descriptor.
    pub datei: Option<Angabe>,
    /// uid of the system user `werkbank-vorgabe`, owner of folder and file.
    pub helfer_uid: u32,
}

/// H3 (15.12.3, DI-E2 point 1) of the write helper: every parent is a folder of root without `& 022`, the folder is a folder
/// of the helper user without `& 022`, the file is a regular file of the helper user without `& 022`. A file of root is
/// not safe here (case `schreiben-datei-root-eigen`); the reader has its own rule, [`h3_leser`].
///
/// # Errors
/// [`Vorgabefehler::DateiUnsicher`] at the first entry that is not safe, in the order parents, folder, file.
pub fn h3(lage: &Lage) -> Result<(), Vorgabefehler> {
    h3_mit(lage, &[lage.helfer_uid])
}

/// H3 of the reader (15.12.3 and 15.12.4, OPEN 27): as [`h3`], but the file may belong to root or to the helper user. The
/// parents and the folder keep their rule: the folder belongs to the helper user (OPEN 28). Any other owner of the file is
/// not safe.
///
/// # Errors
/// [`Vorgabefehler::DateiUnsicher`] at the first entry that is not safe, in the order parents, folder, file.
pub fn h3_leser(lage: &Lage) -> Result<(), Vorgabefehler> {
    h3_mit(lage, &[ROOT, lage.helfer_uid])
}

/// The common check of [`h3`] and [`h3_leser`]: `datei_eigner` lists the uids that may own the file.
fn h3_mit(lage: &Lage, datei_eigner: &[u32]) -> Result<(), Vorgabefehler> {
    let gut = |a: &Option<Angabe>, art, eigner| a.as_ref().is_some_and(|a| sicher(a, art, eigner));
    if lage.eltern.iter().all(|e| gut(e, Art::Ordner, ROOT))
        && gut(&lage.ordner, Art::Ordner, lage.helfer_uid)
        && datei_eigner
            .iter()
            .any(|&eigner| gut(&lage.datei, Art::Datei, eigner))
    {
        Ok(())
    } else {
        Err(Vorgabefehler::DateiUnsicher)
    }
}

/// `true` for an account name of the form `^[a-z_][a-z0-9._-]{0,63}(@[a-z0-9.-]{1,190})?$`, without a line end: an account of a directory
/// service is `first.last`, possibly with the domain (decision of the orchestrator, 18.12.2026; the same form as the person of the package).
/// The first character is never a dot and the name has no slash, so the name is no part `.` or `..` of a path.
#[must_use]
pub fn ist_konto(s: &str) -> bool {
    let (lokal, domaene) = match s.split_once('@') {
        Some((lokal, domaene)) => (lokal.as_bytes(), Some(domaene.as_bytes())),
        None => (s.as_bytes(), None),
    };
    let Some((&erstes, rest)) = lokal.split_first() else {
        return false;
    };
    (erstes.is_ascii_lowercase() || erstes == b'_')
        && lokal.len() <= 64
        && rest.iter().all(|&b| {
            b.is_ascii_lowercase() || b.is_ascii_digit() || matches!(b, b'.' | b'_' | b'-')
        })
        && domaene.is_none_or(|d| {
            (1..=190).contains(&d.len())
                && d.iter().all(|&b| {
                    b.is_ascii_lowercase() || b.is_ascii_digit() || matches!(b, b'.' | b'-')
                })
        })
}

fn liste_der_admins(a: &Value) -> Option<Vec<&str>> {
    let liste = a.as_array()?;
    let mut namen: Vec<&str> = Vec::with_capacity(liste.len());
    for k in liste {
        let k = k.as_str()?;
        if !ist_konto(k) || namen.contains(&k) {
            return None;
        }
        namen.push(k);
    }
    Some(namen)
}

fn leseklassen_der_form(l: &Value) -> bool {
    let Some(liste) = l.as_array() else {
        return false;
    };
    if liste.len() > katalog::LESEKLASSEN_MAX {
        return false;
    }
    let mut paare: Vec<(&str, &str)> = Vec::with_capacity(liste.len());
    for e in liste {
        let Some(e) = e.as_object() else {
            return false;
        };
        if e.len() != 3 {
            return false;
        }
        let (Some(ebene), Some(wer), Some(_)) = (
            e.get("ebene").and_then(Value::as_str),
            e.get("wer").and_then(Value::as_str),
            e.get("klasse").and_then(Value::as_str),
        ) else {
            return false;
        };
        if !matches!(ebene, "nutzer" | "gruppe") || paare.contains(&(ebene, wer)) {
            return false;
        }
        paare.push((ebene, wer));
    }
    true
}

/// `true` if `schluessel` may stand in `werte` of the company default: a key of the catalogue in the area `admin`
/// that may stand on the level `firma`, other than `leseklassen` (that has its own field).
#[must_use]
pub fn ist_firmenwert(schluessel: &str) -> bool {
    schluessel != LESEKLASSEN
        && katalog::eintrag(schluessel)
            .is_some_and(|e| e.bereich == Bereich::Admin && e.erlaubt_auf(Platz::Firma))
}

/// The form of `werte` (OPEN 32 b): an object whose keys pass [`ist_firmenwert`] and whose values are not `null`.
/// Type, values and limits need the classes and groups of the company file; [`Firmenvorgabe::stand`] checks them.
fn werte_der_form(w: &Value) -> bool {
    w.as_object()
        .is_some_and(|o| o.iter().all(|(k, v)| ist_firmenwert(k) && !v.is_null()))
}

/// The accounts of the list `admins` of `inhalt`, in the order of the file, if it has the form of the company default
/// (H4, H8): an object with at least `admins` (distinct accounts) and `leseklassen` (at most 4096 objects with exactly `ebene` `nutzer` or `gruppe`,
/// `wer` and `klasse` as texts, each pair of `ebene` and `wer` once), and, if present, `werte` in the form of
/// [`werte_der_form`]. Further keys are allowed. Classes and groups are not checked here; [`Firmenvorgabe::stand`]
/// does that. `None` otherwise. An account with `_` at the start has the form; [`laden`] leaves it out of the admins
/// (OPEN 11).
#[must_use]
pub fn admins_der_form(inhalt: &Value) -> Option<Vec<&str>> {
    let o = inhalt.as_object()?;
    let admins = liste_der_admins(o.get(ADMINS)?)?;
    (leseklassen_der_form(o.get(LESEKLASSEN)?) && o.get(WERTE).is_none_or(werte_der_form))
        .then_some(admins)
}

/// The loaded company default: the accounts as the file names them.
#[derive(Debug, Clone, PartialEq)]
pub struct Firmenvorgabe {
    /// The list of the admin accounts, in the order of the file, without an account with `_` at the start (OPEN 11).
    pub admins: Vec<String>,
    /// The notices of the loading, in the order of the file: one [`Vorgabehinweis::KontoUnterstrich`] per account of
    /// `admins` with `_` at the start. Empty without such an account.
    pub hinweise: Vec<Vorgabehinweis>,
    /// `leseklassen` as in the file: at `ebene` `nutzer`, `wer` is an account.
    pub leseklassen: Vec<Value>,
    /// `werte` as in the file: the values of the level `firma` other than `leseklassen`; empty without the field.
    pub werte: Map<String, Value>,
    /// The whole content of the file; the service builds the request to the write helper from it (DI-E1 point 4).
    pub inhalt: Value,
    /// sha256 (hex, lower case) of the loaded bytes, the `basis` of a request; `None` without a file.
    pub sha256: Option<String>,
    /// The mapping of groups of the identity service (field `identitaet`, 15.23.3); `None` without the field or with
    /// `datei: false`.
    pub identitaet: Option<Box<Abbildung>>,
    /// The route releases per account (field `routenfreigaben`, 15.24); `None` without the field: every route for every account.
    pub routenfreigaben: Option<Box<Routenfreigaben>>,
}

/// H4 for the bytes of the file (DI-E2 point 1): at most 1048576 bytes, one JSON value read strictly
/// ([`json::streng_lesen`]), and the form of [`admins_der_form`]. An account of `admins` with `_` at the start is no admin;
/// the file stays valid and gets one [`Vorgabehinweis::KontoUnterstrich`] for it (OPEN 11). A duplicate or another invalid
/// account stays a load error. The optional field `identitaet` must have the form of [`Abbildung::aus_vorgabe`] (15.23.3), the
/// optional field `routenfreigaben` that of [`Routenfreigaben::aus_vorgabe`] (15.24).
///
/// # Errors
/// [`Vorgabefehler::Ladefehler`].
pub fn laden(bytes: &[u8]) -> Result<Firmenvorgabe, Vorgabefehler> {
    if bytes.len() > GRENZE_DATEI {
        return Err(Vorgabefehler::Ladefehler);
    }
    let inhalt = json::streng_lesen(bytes).ok_or(Vorgabefehler::Ladefehler)?;
    let mut admins = Vec::new();
    let mut hinweise = Vec::new();
    for k in admins_der_form(&inhalt).ok_or(Vorgabefehler::Ladefehler)? {
        if k.starts_with('_') {
            hinweise.push(Vorgabehinweis::KontoUnterstrich);
        } else {
            admins.push(k.to_owned());
        }
    }
    let leseklassen = inhalt[LESEKLASSEN].as_array().cloned().unwrap_or_default();
    let werte = inhalt
        .get(WERTE)
        .and_then(Value::as_object)
        .cloned()
        .unwrap_or_default();
    let identitaet = Abbildung::aus_vorgabe(&inhalt)
        .map_err(|()| Vorgabefehler::Ladefehler)?
        .map(Box::new);
    let routenfreigaben = Routenfreigaben::aus_vorgabe(&inhalt)
        .map_err(|()| Vorgabefehler::Ladefehler)?
        .map(Box::new);
    Ok(Firmenvorgabe {
        admins,
        hinweise,
        leseklassen,
        werte,
        sha256: Some(formate::kette::sha256_hex(bytes)),
        inhalt,
        identitaet,
        routenfreigaben,
    })
}

impl Firmenvorgabe {
    /// No company default: the file is missing (15.12.4, "Fehlende Firmenvorgabe"). Nobody is admin, nobody reads.
    #[must_use]
    pub fn fehlt() -> Firmenvorgabe {
        Firmenvorgabe {
            admins: Vec::new(),
            hinweise: Vec::new(),
            leseklassen: Vec::new(),
            werte: Map::new(),
            inhalt: Value::Null,
            sha256: None,
            identitaet: None,
            routenfreigaben: None,
        }
    }

    /// Every account of the file once, in the order of the file: the admins first, then `wer` of the entries of
    /// `leseklassen` with `ebene` `nutzer`. The service maps these accounts to pseudonyms (15.2).
    #[must_use]
    pub fn konten(&self) -> Vec<&str> {
        let mut aus: Vec<&str> = Vec::new();
        let nutzer = self.leseklassen.iter().filter_map(|x| {
            (x.get("ebene").and_then(Value::as_str) == Some("nutzer"))
                .then(|| x.get("wer").and_then(Value::as_str))
                .flatten()
        });
        for k in self.admins.iter().map(String::as_str).chain(nutzer) {
            if !aus.contains(&k) {
                aus.push(k);
            }
        }
        aus
    }

    /// The state for `setzen` and `sicht` (15.3) from the company file (`klassen`, `gruppen`), the stored `werte`
    /// and this company default, with `pseudonym` as the mapping of an account to the pseudonym of the person.
    ///
    /// - `admins` holds the pseudonym of every admin account that `pseudonym` maps to a pseudonym, once each. An account
    ///   without one is no admin (fail closed, DI-L11 point 4).
    /// - `werte.firma.leseklassen` is the list of the file with the pseudonym in place of each account. It replaces a
    ///   stored value of that key.
    /// - Every key of `werte` of the file goes into `werte.firma` and replaces a stored value of that key (OPEN 32 b).
    ///   Without the field the stored values stay as they are.
    ///
    /// # Errors
    /// [`Vorgabefehler::Ladefehler`] if an account in `leseklassen` has no pseudonym, if the list with pseudonyms
    /// is not valid after 15.11 (a class not in `klassen`, a group not in `gruppen`), or if a value of `werte` does not
    /// have type, values and limits of its line of the catalogue (stage 7 of 15.4); no gate comes into being
    /// (15.12.3, "Ladefehler").
    pub fn stand(
        &self,
        klassen: Vec<String>,
        gruppen: Vec<(String, Vec<String>)>,
        mut werte: Werte,
        mut pseudonym: impl FnMut(&str) -> Option<String>,
    ) -> Result<Stand, Vorgabefehler> {
        let mut admins: Vec<String> = Vec::new();
        for k in &self.admins {
            if let Some(p) = pseudonym(k).filter(|p| katalog::ist_pseudonym(p))
                && !admins.contains(&p)
            {
                admins.push(p);
            }
        }
        let mut liste = Vec::with_capacity(self.leseklassen.len());
        for x in &self.leseklassen {
            let mut x = x.clone();
            if let Some(o) = x.as_object_mut()
                && o.get("ebene").and_then(Value::as_str) == Some("nutzer")
            {
                let konto = o.get("wer").and_then(Value::as_str).unwrap_or_default();
                let p = pseudonym(konto).ok_or(Vorgabefehler::Ladefehler)?;
                o.insert("wer".to_owned(), Value::String(p));
            }
            liste.push(x);
        }
        let liste = Value::Array(liste);
        if !katalog::leseklassen_gut(&liste, &klassen, &gruppen) {
            return Err(Vorgabefehler::Ladefehler);
        }
        for (k, v) in &self.werte {
            let gut = katalog::eintrag(k).is_some_and(|e| {
                ist_firmenwert(k) && katalog::wert_gueltig(e, v, &klassen, &gruppen)
            });
            if !gut {
                return Err(Vorgabefehler::Ladefehler);
            }
        }
        werte.firma.extend(self.werte.clone());
        werte.firma.insert(LESEKLASSEN.to_owned(), liste);
        Ok(Stand {
            klassen,
            admins,
            gruppen,
            gruppennamen: Vec::new(),
            werte,
        })
    }
}

/// The company default as the service sends it to the write helper (DI-E1 point 4): the loaded content in which only
/// `leseklassen` carries `neu` (in the account form the admin typed). `None` without a loaded object.
#[must_use]
pub fn inhalt_mit(geladen: &Value, neu: &Value) -> Option<Value> {
    let mut o: Map<String, Value> = geladen.as_object()?.clone();
    o.insert(LESEKLASSEN.to_owned(), neu.clone());
    Some(Value::Object(o))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn le(ebene: &str, wer: &str) -> Value {
        json!({"ebene": ebene, "wer": wer, "klasse": "intern"})
    }

    #[allow(clippy::unnecessary_wraps)]
    fn a(art: Art, uid: u32, modus: u32) -> Option<Angabe> {
        Some(Angabe { art, uid, modus })
    }

    fn lage() -> Lage {
        Lage {
            eltern: vec![a(Art::Ordner, 0, 0o755), a(Art::Ordner, 0, 0o755)],
            ordner: a(Art::Ordner, 990, 0o755),
            datei: a(Art::Datei, 990, 0o644),
            helfer_uid: 990,
        }
    }

    #[test]
    fn codes() {
        assert_eq!(
            [Vorgabefehler::DateiUnsicher, Vorgabefehler::Ladefehler].map(Vorgabefehler::text),
            ["firmenvorgabe.datei_unsicher", "firmenvorgabe.ladefehler"]
        );
        assert_eq!((GRENZE_DATEI, UNSICHER, ROOT), (1_048_576, 0o022, 0));
    }

    #[test]
    fn hinweis_code() {
        assert_eq!(
            Vorgabehinweis::KontoUnterstrich.text(),
            "firmenvorgabe.konto_unterstrich"
        );
    }

    #[test]
    fn konto_mit_unterstrich_ist_kein_admin() {
        let v = laden(br#"{"admins": ["_svc", "anna"], "leseklassen": []}"#).expect("valid");
        assert_eq!(v.admins, vec!["anna"]);
        assert_eq!(v.hinweise, vec![Vorgabehinweis::KontoUnterstrich]);
        assert_eq!(v.konten(), vec!["anna"], "the account maps to no pseudonym");
        let ohne = laden(br#"{"admins": ["anna", "konto-b"], "leseklassen": []}"#).expect("valid");
        assert_eq!(ohne.admins, vec!["anna", "konto-b"]);
        assert_eq!(
            ohne.hinweise,
            Vec::<Vorgabehinweis>::new(),
            "no notice without such an account"
        );
        assert_eq!(
            Firmenvorgabe::fehlt().hinweise,
            Vec::<Vorgabehinweis>::new()
        );
        for schlecht in [
            &br#"{"admins": ["_svc", "_svc"], "leseklassen": []}"#[..],
            br#"{"admins": ["_svc", "_Svc"], "leseklassen": []}"#,
            br#"{"admins": ["_svc", "-x"], "leseklassen": []}"#,
        ] {
            assert_eq!(
                laden(schlecht),
                Err(Vorgabefehler::Ladefehler),
                "{}",
                String::from_utf8_lossy(schlecht)
            );
        }
    }

    #[test]
    fn konto_mit_unterstrich_in_leseklassen_bleibt_ladefehler() {
        // OPEN 25: the service maps no account with `_` at the start to a pseudonym, so the load fails
        let v = laden(
            br#"{"admins": ["anna"], "leseklassen": [{"ebene": "nutzer", "wer": "_svc", "klasse": "intern"}]}"#,
        )
        .expect("the form is valid");
        assert_eq!(v.hinweise, Vec::<Vorgabehinweis>::new());
        assert_eq!(
            v.stand(
                vec!["intern".to_owned()],
                Vec::new(),
                Werte::default(),
                |k| { (!k.starts_with('_')).then(|| format!("ps_{:032x}", 1)) }
            ),
            Err(Vorgabefehler::Ladefehler)
        );
    }

    #[test]
    fn h3_je_ort() {
        assert_eq!(h3(&lage()), Ok(()));
        let mut ohne_eltern = lage();
        ohne_eltern.eltern.clear();
        assert_eq!(h3(&ohne_eltern), Ok(()));
        let schlecht: [fn(&mut Lage); 13] = [
            |l| l.eltern[1] = None,
            |l| l.eltern[0] = a(Art::Ordner, 5, 0o755),
            |l| l.eltern[1] = a(Art::Ordner, 0, 0o775),
            |l| l.eltern[0] = a(Art::Verweis, 0, 0o755),
            |l| l.ordner = None,
            |l| l.ordner = a(Art::Ordner, 0, 0o755),
            |l| l.ordner = a(Art::Ordner, 990, 0o757),
            |l| l.ordner = a(Art::Verweis, 990, 0o755),
            |l| l.datei = None,
            |l| l.datei = a(Art::Datei, 1001, 0o644),
            |l| l.datei = a(Art::Datei, 990, 0o664),
            |l| l.datei = a(Art::Ordner, 990, 0o644),
            |l| l.datei = a(Art::Andere, 990, 0o644),
        ];
        for (i, f) in schlecht.iter().enumerate() {
            let mut l = lage();
            f(&mut l);
            assert_eq!(h3(&l), Err(Vorgabefehler::DateiUnsicher), "{i}");
        }
    }

    /// The three owners of the file for the reader (OPEN 27): root and the helper user are accepted, any other owner is
    /// `datei_unsicher`. The writer rule [`h3`] stays as it was: root is not safe for it (alt: the reader refused root too).
    #[test]
    fn h3_leser_nimmt_root_und_helfer_als_besitzer_der_datei() {
        let mit = |uid, modus| {
            let mut l = lage();
            l.datei = a(Art::Datei, uid, modus);
            l
        };
        assert_eq!(h3_leser(&mit(0, 0o644)), Ok(()), "root");
        assert_eq!(h3_leser(&mit(990, 0o644)), Ok(()), "helper user");
        assert_eq!(
            h3_leser(&mit(1001, 0o644)),
            Err(Vorgabefehler::DateiUnsicher),
            "other owner"
        );
        // the writer rule does not change
        assert_eq!(
            h3(&mit(0, 0o644)),
            Err(Vorgabefehler::DateiUnsicher),
            "writer, root"
        );
        assert_eq!(h3(&mit(990, 0o644)), Ok(()), "writer, helper user");
        assert_eq!(
            h3(&mit(1001, 0o644)),
            Err(Vorgabefehler::DateiUnsicher),
            "writer, other owner"
        );
    }

    /// Only the owner of the file widens for the reader: a root file still needs mode, kind, folder and parents.
    #[test]
    fn h3_leser_lockert_nur_den_besitzer_der_datei() {
        let schlecht: [fn(&mut Lage); 10] = [
            |l| l.datei = a(Art::Datei, 0, 0o664),
            |l| l.datei = a(Art::Datei, 0, 0o646),
            |l| l.datei = a(Art::Verweis, 0, 0o644),
            |l| l.datei = a(Art::Ordner, 0, 0o644),
            |l| l.datei = None,
            |l| l.ordner = a(Art::Ordner, 0, 0o755),
            |l| l.ordner = a(Art::Ordner, 1001, 0o755),
            |l| l.ordner = a(Art::Ordner, 990, 0o757),
            |l| l.eltern[1] = a(Art::Ordner, 990, 0o755),
            |l| l.eltern[0] = a(Art::Ordner, 0, 0o775),
        ];
        for (i, f) in schlecht.iter().enumerate() {
            let mut l = lage();
            l.datei = a(Art::Datei, 0, 0o644);
            f(&mut l);
            assert_eq!(h3_leser(&l), Err(Vorgabefehler::DateiUnsicher), "{i}");
        }
    }

    #[test]
    fn sicher_verlangt_art_eigner_und_modus() {
        let m = |art, uid, modus| Angabe { art, uid, modus };
        assert!(sicher(&m(Art::Datei, 5, 0o644), Art::Datei, 5));
        assert!(sicher(&m(Art::Datei, 5, 0o755), Art::Datei, 5));
        assert!(!sicher(&m(Art::Datei, 5, 0o664), Art::Datei, 5), "group");
        assert!(!sicher(&m(Art::Datei, 5, 0o646), Art::Datei, 5), "others");
        assert!(!sicher(&m(Art::Datei, 6, 0o644), Art::Datei, 5), "owner");
        assert!(!sicher(&m(Art::Verweis, 5, 0o644), Art::Datei, 5), "link");
    }

    #[test]
    fn konto() {
        for gut in [
            "a",
            "_",
            "konto-admin",
            "k0_9-x",
            "_a",
            "max.muster",
            "max.muster@firma.example",
            "a.",
            "a..b",
        ] {
            assert!(ist_konto(gut), "{gut}");
        }
        for schlecht in [
            "",
            "-a",
            "0a",
            "A",
            "Max.Muster",
            "konto admin",
            "konto\n",
            "kö",
            "a/b",
            ".a",
            ".",
            "..",
            "a@",
            "@a",
            "a@b@c",
            "a@b_c",
            "a@B.example",
        ] {
            assert!(!ist_konto(schlecht), "{schlecht:?}");
        }
        assert!(ist_konto(&format!("a{}", "b".repeat(63))));
        assert!(!ist_konto(&format!("a{}", "b".repeat(64))));
        assert!(ist_konto(&format!("a@{}", "d".repeat(190))));
        assert!(!ist_konto(&format!("a@{}", "d".repeat(191))));
    }

    #[test]
    fn form() {
        let gut = json!({"admins": ["konto-a", "konto-b"], "leseklassen": [le("nutzer", "x"), le("gruppe", "x")]});
        assert_eq!(admins_der_form(&gut), Some(vec!["konto-a", "konto-b"]));
        assert_eq!(
            admins_der_form(&json!({"admins": [], "leseklassen": [], "weiteres": 1})),
            Some(vec![])
        );
        for schlecht in [
            json!([]),
            json!({"admins": []}),
            json!({"leseklassen": []}),
            json!({"admins": "konto-a", "leseklassen": []}),
            json!({"admins": ["konto-a", "konto-a"], "leseklassen": []}),
            json!({"admins": ["Konto"], "leseklassen": []}),
            json!({"admins": [1], "leseklassen": []}),
            json!({"admins": [], "leseklassen": {}}),
            json!({"admins": [], "leseklassen": [1]}),
            json!({"admins": [], "leseklassen": [le("nutzer", "x"), le("nutzer", "x")]}),
            json!({"admins": [], "leseklassen": [le("firma", "x")]}),
            json!({"admins": [], "leseklassen": [{"ebene": "nutzer", "wer": "x"}]}),
            json!({"admins": [], "leseklassen": [{"ebene": "nutzer", "wer": "x", "klasse": 1}]}),
            json!({"admins": [], "leseklassen": [{"ebene": "nutzer", "wer": 1, "klasse": "a"}]}),
            json!({"admins": [], "leseklassen": [{"ebene": 1, "wer": "x", "klasse": "a"}]}),
            json!({"admins": [], "leseklassen": [{"ebene": "nutzer", "wer": "x", "klasse": "a", "k": []}]}),
        ] {
            assert_eq!(admins_der_form(&schlecht), None, "{schlecht}");
        }
        let liste: Vec<Value> = (0..katalog::LESEKLASSEN_MAX)
            .map(|i| le("nutzer", &format!("k{i}")))
            .collect();
        let mut v = json!({"admins": [], "leseklassen": liste});
        assert!(admins_der_form(&v).is_some(), "4096 entries");
        v[LESEKLASSEN]
            .as_array_mut()
            .expect("list")
            .push(le("nutzer", "eins-mehr"));
        assert!(admins_der_form(&v).is_none(), "4097 entries");
    }

    #[test]
    fn laden_grenze_und_pruefsumme() {
        let bytes = br#"{"admins": ["konto-a"], "leseklassen": [{"ebene": "nutzer", "wer": "konto-n", "klasse": "intern"}]}"#;
        let v = laden(bytes).expect("valid");
        assert_eq!(v.admins, vec!["konto-a"]);
        assert_eq!(v.leseklassen.len(), 1);
        assert_eq!(
            v.sha256.as_deref(),
            Some(formate::kette::sha256_hex(bytes).as_str())
        );
        assert_eq!(v.konten(), vec!["konto-a", "konto-n"]);
        assert_eq!(
            laden(br#"{"admins": [], "admins": [], "leseklassen": []}"#),
            Err(Vorgabefehler::Ladefehler)
        );
        assert_eq!(laden(b"[]"), Err(Vorgabefehler::Ladefehler));
        let mut gross = br#"{"admins": [], "leseklassen": []}"#.to_vec();
        gross.resize(GRENZE_DATEI, b' ');
        assert!(laden(&gross).is_ok(), "1048576 bytes");
        gross.push(b' ');
        assert_eq!(
            laden(&gross),
            Err(Vorgabefehler::Ladefehler),
            "1048577 bytes"
        );
        assert_eq!(Firmenvorgabe::fehlt().konten(), Vec::<&str>::new());
    }

    #[test]
    fn stand_mit_zuordnung() {
        let p = |n: u8| format!("ps_{n:032x}");
        let v = laden(
            br#"{"admins": ["konto-a", "konto-x", "konto-a2"], "leseklassen": [
                {"ebene": "gruppe", "wer": "g-eins", "klasse": "intern"},
                {"ebene": "nutzer", "wer": "konto-n", "klasse": "oeffentlich"}]}"#,
        )
        .expect("valid");
        let zu = |k: &str| match k {
            "konto-a" => Some(p(1)),
            "konto-a2" => Some("kein-pseudonym".to_owned()),
            "konto-n" => Some(p(3)),
            _ => None,
        };
        let klassen = vec!["oeffentlich".to_owned(), "intern".to_owned()];
        let gruppen = vec![("g-eins".to_owned(), vec![p(3)])];
        let mut werte = Werte::default();
        werte.firma.insert(LESEKLASSEN.to_owned(), json!("alt"));
        let s = v
            .stand(klassen.clone(), gruppen.clone(), werte, zu)
            .expect("state");
        assert_eq!(s.admins, vec![p(1)], "konto-x and konto-a2 are no admins");
        assert_eq!(
            s.werte.firma[LESEKLASSEN],
            json!([{"ebene": "gruppe", "wer": "g-eins", "klasse": "intern"},
                   {"ebene": "nutzer", "wer": p(3), "klasse": "oeffentlich"}])
        );
        assert_eq!(
            v.stand(klassen.clone(), gruppen.clone(), Werte::default(), |k| (k
                != "konto-n")
                .then(|| p(1))),
            Err(Vorgabefehler::Ladefehler),
            "an account in leseklassen without a pseudonym"
        );
        assert_eq!(
            v.stand(klassen.clone(), Vec::new(), Werte::default(), zu),
            Err(Vorgabefehler::Ladefehler),
            "unknown group"
        );
        assert_eq!(
            v.stand(
                vec!["oeffentlich".to_owned()],
                gruppen.clone(),
                Werte::default(),
                zu
            ),
            Err(Vorgabefehler::Ladefehler),
            "unknown class"
        );
        let doppelt =
            laden(br#"{"admins": ["konto-a", "konto-b"], "leseklassen": []}"#).expect("valid");
        let s = doppelt
            .stand(klassen.clone(), gruppen.clone(), Werte::default(), |_| {
                Some(p(1))
            })
            .expect("state");
        assert_eq!(s.admins, vec![p(1)], "one pseudonym once");
        let leer = Firmenvorgabe::fehlt()
            .stand(klassen, gruppen, Werte::default(), zu)
            .expect("state");
        assert_eq!(leer.admins, Vec::<String>::new());
        assert_eq!(leer.werte.firma[LESEKLASSEN], json!([]));
    }

    #[test]
    fn firmenwerte_nur_adminschluessel_der_firma() {
        for gut in [
            "harnesses",
            "modelle",
            "effort.grenzen",
            "optionen.copilot_ohne_rueckfrage",
            "optionen.lokale_ca",
            "optionen.copilot_eingeschraenktes_token",
            "aufsicht.freigabefrist_ms",
        ] {
            assert!(ist_firmenwert(gut), "{gut}");
        }
        for schlecht in [
            LESEKLASSEN,
            "aussehen.thema",
            "sitzung.modell",
            "optionen.herstellerzugang",
            "optionen.unbekannt",
            "",
        ] {
            assert!(!ist_firmenwert(schlecht), "{schlecht}");
        }
    }

    #[test]
    fn werte_form() {
        let mit = |w: Value| json!({"admins": [], "leseklassen": [], "werte": w});
        assert!(admins_der_form(&mit(json!({}))).is_some());
        assert!(
            admins_der_form(&mit(
                json!({"optionen.lokale_ca": true, "effort.grenzen": []})
            ))
            .is_some()
        );
        assert!(
            admins_der_form(&mit(json!({"optionen.lokale_ca": "ja"}))).is_some(),
            "the type is checked by stand"
        );
        for schlecht in [
            json!([]),
            json!(null),
            json!("x"),
            json!({"optionen.unbekannt": true}),
            json!({"aussehen.thema": "hell"}),
            json!({"optionen.herstellerzugang": false}),
            json!({"leseklassen": []}),
            json!({"optionen.lokale_ca": null}),
        ] {
            assert_eq!(admins_der_form(&mit(schlecht.clone())), None, "{schlecht}");
        }
        assert_eq!(
            laden(br#"{"admins": [], "leseklassen": [], "werte": {"aussehen.thema": "hell"}}"#),
            Err(Vorgabefehler::Ladefehler)
        );
        let v =
            laden(br#"{"admins": [], "leseklassen": [], "werte": {"optionen.lokale_ca": true}}"#)
                .expect("valid");
        assert_eq!(v.werte.get("optionen.lokale_ca"), Some(&json!(true)));
        assert!(
            laden(br#"{"admins": [], "leseklassen": []}"#)
                .expect("valid")
                .werte
                .is_empty()
        );
        assert!(Firmenvorgabe::fehlt().werte.is_empty());
    }

    #[test]
    fn stand_legt_die_werte_in_die_firma() {
        let klassen = vec!["oeffentlich".to_owned(), "intern".to_owned()];
        let gruppen = vec![("g-eins".to_owned(), Vec::new())];
        let gespeichert = || {
            let mut w = Werte::default();
            w.firma
                .insert("optionen.lokale_ca".to_owned(), json!(false));
            w.firma
                .insert("aufsicht.einloesefrist_ms".to_owned(), json!(600_000));
            w
        };
        let grenzen = json!([{"harness": "copilot", "klasse": "intern", "erlaubt": ["low"]}]);
        let v = laden(
            serde_json::to_vec(&json!({"admins": [], "leseklassen": [], "werte": {
                "optionen.lokale_ca": true, "effort.grenzen": grenzen, "harnesses": {"intern": ["claude"]}}}))
            .expect("bytes")
            .as_slice(),
        )
        .expect("valid");
        let s = v
            .stand(klassen.clone(), gruppen.clone(), gespeichert(), |_| None)
            .expect("state");
        assert_eq!(
            s.werte.firma["optionen.lokale_ca"],
            json!(true),
            "replaces the stored value"
        );
        assert_eq!(s.werte.firma["effort.grenzen"], grenzen);
        assert_eq!(s.werte.firma["harnesses"], json!({"intern": ["claude"]}));
        assert_eq!(
            s.werte.firma["aufsicht.einloesefrist_ms"],
            json!(600_000),
            "a key the file does not name stays"
        );
        assert_eq!(s.werte.firma[LESEKLASSEN], json!([]));
        let ohne = laden(br#"{"admins": [], "leseklassen": []}"#).expect("valid");
        let s = ohne
            .stand(klassen.clone(), gruppen.clone(), gespeichert(), |_| None)
            .expect("state");
        assert_eq!(
            s.werte.firma.len(),
            3,
            "without the field nothing changes but leseklassen"
        );
        assert_eq!(s.werte.firma["optionen.lokale_ca"], json!(false));
        for schlecht in [
            json!({"optionen.lokale_ca": "ja"}),
            json!({"aufsicht.freigabefrist_ms": 0}),
            json!({"effort.grenzen": [{"harness": "copilot", "klasse": "geheim", "erlaubt": ["low"]}]}),
            json!({"harnesses": {"geheim": ["claude"]}}),
        ] {
            let v = laden(
                serde_json::to_vec(&json!({"admins": [], "leseklassen": [], "werte": schlecht}))
                    .expect("bytes")
                    .as_slice(),
            )
            .expect("the form is valid");
            assert_eq!(
                v.stand(klassen.clone(), gruppen.clone(), gespeichert(), |_| None),
                Err(Vorgabefehler::Ladefehler),
                "{schlecht}"
            );
        }
        let mut handgebaut = Firmenvorgabe::fehlt();
        handgebaut
            .werte
            .insert("aussehen.thema".to_owned(), json!("hell"));
        assert_eq!(
            handgebaut.stand(klassen, gruppen, Werte::default(), |_| None),
            Err(Vorgabefehler::Ladefehler),
            "a key of the user area never reaches the level firma"
        );
    }

    #[test]
    fn inhalt_fuer_den_helfer() {
        let geladen = json!({"admins": ["konto-a"], "leseklassen": [], "x": 1});
        assert_eq!(
            inhalt_mit(&geladen, &json!([le("nutzer", "konto-n")])),
            Some(json!({"admins": ["konto-a"], "leseklassen": [le("nutzer", "konto-n")], "x": 1}))
        );
        assert_eq!(inhalt_mit(&Value::Null, &json!([])), None);
    }
}
