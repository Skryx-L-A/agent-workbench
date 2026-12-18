//! `wb vorgabe setzen zielrepo <konto> <url>` (Linux; contract `rust/spec/paket`, part "wb vorgabe"): enters one target repository
//! into `push_tor.zielrepos` of the options file of the export gate of a person, the file the hook `pre-push` reads.
//!
//! Order, each step ends with its code and leaves the file byte for byte as it was: the form of the call; the URL by the rule of the
//! gate (`exporttor::zielrepo::normalform`, contract `export-tor` section 7), before anything is read; the effective uid 0; the uid
//! of the person; `hook.json` in the hook folder of the person read and judged by the reader of the hook
//! (`exporttor::hook::optionen_pfad`), which must name exactly `<BASIS>/<uid>/optionen.json`; the old options file read with owner root, group root, mode
//! exactly 0644, no link, its folder root:root 0755, and judged with `exporttor::optionen::Optionen::laden`, the reader of the hook;
//! the new content made from the old bytes so that only the new entry comes in ([`neuer_inhalt`]) and judged with the same reader;
//! one replacement (new file, then rename); at the end `hook.json` and the options file are read again on the way of the hook and
//! the URL must be a target repository by the comparison of stage 8. An entry that is there already writes nothing.
//!
//! The steps from the elevation on ([`schreiben`]) are shared with `wb vorgabe setzen repo-projekt` ([`super::repo_projekt`]), which
//! writes the same file on the same way.

use exporttor::optionen::Optionen;
use exporttor::programm::DATEI_GRENZE;
use exporttor::zielrepo::{eintrag_gueltig, normalform};
use serde_json::Value;

use crate::bewerte::{Ergebnis, Strom};
use crate::wb::{Echt, Ende};

/// The folder of the hook folders under Linux; the hook folder of a person is `<BASIS>/<uid>` (package contract, part
/// "Ausfuhrtor").
pub const BASIS: &str = "/var/lib/werkbank/ausfuhrtor";

/// The name of the file of the hook folder that names the options file.
pub const HOOK_JSON: &str = "hook.json";

/// The name of the options file in the hook folder.
pub const OPTIONEN_JSON: &str = "optionen.json";

/// The name of the new file next to the options file until it replaces it.
pub const NEU: &str = ".neu";

/// The exact mode of the options file and the exact mode of its folder (package contract, part "Ausfuhrtor").
pub const MODUS_DATEI: u32 = 0o644;

/// The exact mode of the folder of the options file.
pub const MODUS_ORDNER: u32 = 0o755;

/// The line on success.
pub const GESETZT: &str =
    "wb.vorgabe_gesetzt: Die Datei ist geschrieben und hat die Form ihres Vertrags (optionen).";

/// The line when the target repository is there already.
pub const SCHON: &str = "wb.vorgabe_schon_eingetragen: Das Zielrepo steht schon in der Datei; nichts ist geschrieben (optionen).";

/// The second line on success when the file was written anew from its value tree ([`Neu::byte_genau`] is `false`).
pub const NEU_GESCHRIEBEN: &str = "wb.vorgabe_neu_geschrieben: Die Datei ist aus ihrem Inhalt neu geschrieben; die anderen Felder sind inhaltlich gleich, nicht byte-gleich (optionen).";

/// The file a line speaks of.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Datei {
    /// `hook.json` of the hook folder.
    Hook,
    /// The options file named by `hook.json`.
    Optionen,
}

impl Datei {
    /// The fixed name in the lines (ASCII, no path).
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Datei::Hook => "hook",
            Datei::Optionen => "optionen",
        }
    }
}

/// How the command ends when it does not succeed. In every case the options file stays as it was.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Fehler {
    /// An end of `wb` (its code, its line).
    Ende(Ende),
    /// The URL has no normal form of the gate, or the normal form is no valid entry (exit 65).
    Url,
    /// The project is no key of the gate (`exporttor::optionen::schluessel_gueltig`; exit 65).
    Projekt,
    /// The file or a folder above it is missing (exit 69).
    DateiFehlt(Datei),
    /// The file or a folder above it is a link, of another art, or has another owner or mode than the contract (exit 69).
    DateiUnsicher(Datei),
    /// The old file is larger than the bound or fails the reader of the hook, with the code of the gate where it has one; for
    /// `hook.json` also another account (exit 69).
    DateiForm(Datei, Option<&'static str>),
    /// The new content fails the reader of the hook or does not carry the entry, with the code of the gate where it has one (exit
    /// 65).
    Wert(Option<&'static str>),
    /// The options file changed during the call (exit 75).
    Veraendert,
    /// The new file of another call lies next to the options file (exit 75).
    Belegt,
    /// The file written does not pass the reader of the hook when read again, or the URL is no target repository there (exit 70).
    Nachpruefung,
}

/// The sentence `satz` with the file and, where given, the code of the gate in brackets.
fn mit_code(satz: &str, datei: Datei, code: Option<&str>) -> String {
    match code {
        Some(c) => format!("{satz} ({}, {c}).", datei.name()),
        None => format!("{satz} ({}).", datei.name()),
    }
}

impl Fehler {
    /// The result: one line on stderr with the exit code.
    #[must_use]
    pub fn ergebnis(self) -> Ergebnis {
        let o = Datei::Optionen;
        let (rc, zeile) = match self {
            Fehler::Ende(e) => return e.ergebnis(),
            Fehler::Url => (
                65,
                mit_code(
                    "wb.vorgabe_url: Die URL hat keine Normalform des Ausfuhrtors; nichts ist gelesen oder geschrieben",
                    o,
                    None,
                ),
            ),
            Fehler::Projekt => (
                65,
                mit_code(
                    "wb.vorgabe_projekt: Das Projekt hat nicht die Form eines Schluessels des Ausfuhrtors; nichts ist gelesen oder geschrieben",
                    o,
                    None,
                ),
            ),
            Fehler::DateiFehlt(d) => (
                69,
                mit_code(
                    "wb.vorgabe_datei_fehlt: Der Hookordner oder die Datei fehlt; nichts ist geschrieben",
                    d,
                    None,
                ),
            ),
            Fehler::DateiUnsicher(d) => (
                69,
                mit_code(
                    "wb.vorgabe_datei_unsicher: Die Datei oder ein Ordner darueber ist eine Verknuepfung oder hat nicht Besitzer und Modus des Vertrags; nichts ist geschrieben",
                    d,
                    None,
                ),
            ),
            Fehler::DateiForm(d, c) => (
                69,
                mit_code(
                    "wb.vorgabe_datei_form: Die alte Datei hat eine falsche Form; nichts ist geschrieben",
                    d,
                    c,
                ),
            ),
            Fehler::Wert(c) => (
                65,
                mit_code(
                    "wb.vorgabe_wert: Der neue Inhalt verletzt die Form des Vertrags; nichts ist geschrieben",
                    o,
                    c,
                ),
            ),
            Fehler::Veraendert => (
                75,
                mit_code(
                    "wb.vorgabe_veraendert: Die Datei hat sich waehrend des Aufrufs geaendert; nichts ist geschrieben",
                    o,
                    None,
                ),
            ),
            Fehler::Belegt => (
                75,
                mit_code(
                    "wb.vorgabe_belegt: Ein anderer Aufruf schreibt die Datei gerade, oder seine neue Datei liegt noch im Ordner; nichts ist geschrieben",
                    o,
                    None,
                ),
            ),
            Fehler::Nachpruefung => (
                70,
                mit_code(
                    "wb.vorgabe_nachpruefung: Die geschriebene Datei besteht die Pruefung nicht",
                    o,
                    None,
                ),
            ),
        };
        Ergebnis {
            rc,
            strom: Strom::Stderr,
            zeilen: vec![zeile],
        }
    }
}

impl From<Ende> for Fehler {
    fn from(e: Ende) -> Self {
        Fehler::Ende(e)
    }
}

/// What `wb vorgabe setzen zielrepo` and `wb vorgabe setzen repo-projekt` read from and write to the machine. [`Echt`] is the real form; the tests use their own.
pub trait Schreiber {
    /// Whether the process runs with the effective uid 0.
    ///
    /// # Errors
    /// [`Ende::System`] when the check fails.
    fn als_root(&self) -> Result<bool, Ende>;
    /// The uid of the person `konto`: a user id in decimal form, or the name of an account of `/etc/passwd`.
    ///
    /// # Errors
    /// [`Ende::KontoUnbekannt`] for a name that is not there; [`Ende::KontoNichtPruefbar`] when `/etc/passwd` cannot be read.
    fn uid_von(&self, konto: &str) -> Result<u32, Ende>;
    /// The bytes of `hook.json` at `pfad`, at most [`DATEI_GRENZE`] and one more: a file, no link, owner root, not writable for
    /// group and others; every folder above it the same.
    ///
    /// # Errors
    /// [`Fehler::DateiFehlt`], [`Fehler::DateiUnsicher`] with [`Datei::Hook`]; [`Ende::System`] when reading fails.
    fn hook_lesen(&self, pfad: &str) -> Result<Vec<u8>, Fehler>;
    /// The bytes of the options file `pfad`, at most [`DATEI_GRENZE`] and one more: a file, no link, root:root, mode exactly
    /// [`MODUS_DATEI`]; its folder root:root, mode exactly [`MODUS_ORDNER`]; every folder above it owned by root and not
    /// writable for group and others.
    ///
    /// # Errors
    /// [`Fehler::DateiFehlt`], [`Fehler::DateiUnsicher`] with [`Datei::Optionen`]; [`Ende::System`] when reading fails.
    fn optionen_lesen(&self, pfad: &str) -> Result<Vec<u8>, Fehler>;
    /// Replaces the bytes `alt` of the options file `pfad` by `neu` in one step: a new file `<pfad>.neu` root:root
    /// [`MODUS_DATEI`], then one rename.
    ///
    /// # Errors
    /// [`Fehler::Veraendert`] when the file no longer holds `alt`; [`Fehler::Belegt`] when `<pfad>.neu` exists; the ends of
    /// [`Schreiber::optionen_lesen`]; [`Ende::System`].
    fn optionen_tauschen(&self, pfad: &str, alt: &[u8], neu: &[u8]) -> Result<(), Fehler>;
    /// The bytes of the file `pfad` as the hook reads its options (`exporttor::programm`, `datei_lesen`): opened, a file, at most
    /// [`DATEI_GRENZE`] and one more.
    ///
    /// # Errors
    /// [`Fehler::Nachpruefung`] when it cannot be read.
    fn wie_hook_lesen(&self, pfad: &str) -> Result<Vec<u8>, Fehler>;
}

/// The call after `setzen zielrepo`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Aufruf {
    /// The account or uid of the person.
    pub konto: String,
    /// The URL as given.
    pub url: String,
    /// The entry: the normal form of the URL by the rule of the gate.
    pub eintrag: String,
}

/// Reads the call `<konto> <url>`: exactly two values, none starting with `--`; the URL must have a normal form of the gate that is
/// a valid entry of `push_tor.zielrepos`.
///
/// # Errors
/// [`Ende::Aufruf`] for any other form; [`Fehler::Url`] for a URL the gate refuses.
pub fn aufruf(argumente: &[&str]) -> Result<Aufruf, Fehler> {
    let [konto, url] = argumente else {
        return Err(Ende::Aufruf.into());
    };
    if konto.is_empty() || konto.starts_with("--") || url.starts_with("--") {
        return Err(Ende::Aufruf.into());
    }
    let eintrag = normalform(url)
        .map(|n| n.als_str().to_owned())
        .filter(|e| eintrag_gueltig(e))
        .ok_or(Fehler::Url)?;
    Ok(Aufruf {
        konto: (*konto).to_owned(),
        url: (*url).to_owned(),
        eintrag,
    })
}

/// The path of `hook.json` of the person with the uid `uid`.
#[must_use]
pub fn hook_pfad(uid: u32) -> String {
    format!("{BASIS}/{uid}/{HOOK_JSON}")
}

/// Whether `url` is a target repository of `optionen` by the comparison of stage 8 of the gate (`exporttor::entscheid`): its
/// normal form equals an entry without ASCII case. A URL without normal form is none here.
#[must_use]
pub fn erlaubtes_ziel(optionen: &Optionen, url: &str) -> bool {
    normalform(url).is_some_and(|n| optionen.zielrepos.iter().any(|e| n.gleich(e)))
}

/// The new content of the file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Neu {
    /// The bytes.
    pub bytes: Vec<u8>,
    /// `true` when every old byte stands unchanged around the new text; `false` when the file is written anew from its value
    /// tree.
    pub byte_genau: bool,
}

/// The most places of a closing bracket that are tried before the file is written anew ([`Neu::byte_genau`] `false`).
pub const STELLEN_MAX: usize = 4096;

/// The one candidate among `kandidaten` whose value tree is `soll`; `None` for none or more than one.
pub(super) fn eindeutig(
    soll: &Value,
    kandidaten: impl Iterator<Item = Vec<u8>>,
) -> Option<Vec<u8>> {
    let mut treffer =
        kandidaten.filter(|k| serde_json::from_slice::<Value>(k).ok().as_ref() == Some(soll));
    let erster = treffer.next()?;
    treffer.next().is_none().then_some(erster)
}

/// `text` with `einschub` as the last entry of a list or object: before a closing `schliesser`, after the whitespace before it,
/// with `, ` unless the list or object is empty (`oeffner` right before); the one place that gives the tree `soll`. `None` when
/// there is no such place, more than one, or more than [`STELLEN_MAX`] places to try.
pub(super) fn angehaengt(
    text: &[u8],
    oeffner: u8,
    schliesser: u8,
    einschub: &str,
    soll: &Value,
) -> Option<Vec<u8>> {
    let leer = |z: &u8| matches!(z, b' ' | b'\t' | b'\n' | b'\r');
    let stellen: Vec<usize> = text
        .iter()
        .enumerate()
        .filter(|(_, z)| **z == schliesser)
        .map(|(i, _)| i)
        .collect();
    if stellen.len() > STELLEN_MAX {
        return None;
    }
    eindeutig(
        soll,
        stellen.into_iter().map(|i| {
            let davor = text.get(..i).unwrap_or_default();
            let j = i - davor.iter().rev().take_while(|z| leer(z)).count();
            let einschub = if j > 0 && text.get(j - 1) == Some(&oeffner) {
                einschub.to_owned()
            } else {
                format!(", {einschub}")
            };
            let mut k = Vec::with_capacity(text.len() + einschub.len());
            k.extend_from_slice(text.get(..j).unwrap_or_default());
            k.extend_from_slice(einschub.as_bytes());
            k.extend_from_slice(text.get(j..).unwrap_or_default());
            k
        }),
    )
}

/// The value tree `baum` with `eintrag` as the last entry of `push_tor.zielrepos`, the block and the list made where missing.
/// `None` when the tree has not the form the reader of the hook accepted.
fn mit_eintrag(baum: &Value, eintrag: &str) -> Option<Value> {
    let mut soll = baum.clone();
    let tor = soll
        .as_object_mut()?
        .entry("push_tor")
        .or_insert_with(|| Value::Object(serde_json::Map::new()));
    let liste = tor
        .as_object_mut()?
        .entry("zielrepos")
        .or_insert_with(|| Value::Array(Vec::new()));
    liste
        .as_array_mut()?
        .push(Value::String(eintrag.to_owned()));
    Some(soll)
}

/// The new content: `None` when `eintrag` stands in `push_tor.zielrepos` already (compared without ASCII case, as stage 8);
/// otherwise the bytes of `alt` with `eintrag` as the last entry of the list, every other byte unchanged where the place is unique,
/// else the whole value tree written anew ([`Neu::byte_genau`] `false`). A missing list or block is made.
///
/// # Errors
/// [`Fehler::DateiForm`] when `alt` fails the reader of the hook.
pub fn neuer_inhalt(alt: &[u8], eintrag: &str) -> Result<Option<Neu>, Fehler> {
    let form = |c: Option<&'static str>| Fehler::DateiForm(Datei::Optionen, c);
    let optionen = Optionen::laden(alt).map_err(|c| form(Some(c.text())))?;
    if optionen
        .zielrepos
        .iter()
        .any(|e| e.eq_ignore_ascii_case(eintrag))
    {
        return Ok(None);
    }
    let baum: Value = serde_json::from_slice(alt).map_err(|_| form(None))?;
    let soll = mit_eintrag(&baum, eintrag).ok_or_else(|| form(None))?;
    let text = serde_json::to_string(&Value::String(eintrag.to_owned())).map_err(|_| form(None))?;
    let tor = baum.get("push_tor");
    let bytes = match tor.and_then(|t| t.get("zielrepos")) {
        Some(_) => angehaengt(alt, b'[', b']', &text, &soll),
        None if tor.is_some() => {
            angehaengt(alt, b'{', b'}', &format!("\"zielrepos\": [{text}]"), &soll)
        }
        None => angehaengt(
            alt,
            b'{',
            b'}',
            &format!("\"push_tor\": {{\"zielrepos\": [{text}]}}"),
            &soll,
        ),
    };
    fertig(bytes, &soll).map(Some)
}

/// The new content from `bytes`, the old file with the one change at its unique place; for `None` the value tree `soll` written
/// anew ([`Neu::byte_genau`] `false`).
///
/// # Errors
/// [`Fehler::DateiForm`] when `soll` cannot be written.
pub(super) fn fertig(bytes: Option<Vec<u8>>, soll: &Value) -> Result<Neu, Fehler> {
    Ok(if let Some(bytes) = bytes {
        Neu {
            bytes,
            byte_genau: true,
        }
    } else {
        let mut bytes = serde_json::to_vec_pretty(soll)
            .map_err(|_| Fehler::DateiForm(Datei::Optionen, None))?;
        bytes.push(b'\n');
        Neu {
            bytes,
            byte_genau: false,
        }
    })
}

/// The check of a content `bytes` for the call: at most [`DATEI_GRENZE`] bytes, the reader of the hook
/// (`Optionen::laden`), and `url` a target repository by the comparison of stage 8 ([`erlaubtes_ziel`]).
///
/// # Errors
/// The code of the gate where it has one.
pub fn pruefen(bytes: &[u8], url: &str) -> Result<(), Option<&'static str>> {
    if bytes.len() > DATEI_GRENZE {
        return Err(None);
    }
    let optionen = Optionen::laden(bytes).map_err(|c| Some(c.text()))?;
    if !erlaubtes_ziel(&optionen, url) {
        return Err(None);
    }
    Ok(())
}

/// The path of the options file of the uid `uid` fixed by the package: `<BASIS>/<uid>/optionen.json`.
#[must_use]
pub fn optionen_pfad(uid: u32) -> String {
    format!("{BASIS}/{uid}/{OPTIONEN_JSON}")
}

/// The path of the options file named by the bytes `roh` of `hook.json` for the uid `uid`, by the reader of the hook. It must be
/// exactly [`optionen_pfad`]: the command writes no other file, and the hook reads no other one.
///
/// # Errors
/// [`Fehler::DateiForm`] with [`Datei::Hook`] when the bytes fail that reader, name another account or another path.
pub fn optionen_ort(roh: &[u8], uid: u32) -> Result<String, Fehler> {
    let form = Fehler::DateiForm(Datei::Hook, None);
    if roh.len() > DATEI_GRENZE {
        return Err(form);
    }
    let soll = optionen_pfad(uid);
    exporttor::hook::optionen_pfad(roh, &uid.to_string())
        .filter(|p| p.to_str() == Some(soll.as_str()))
        .map(|_| soll)
        .ok_or(form)
}

/// What [`schreiben`] ends with.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Stand {
    /// The bytes of the options file as they were read before the change; they passed the reader of the hook.
    pub alt: Vec<u8>,
    /// `None` when nothing was written, else `Some(_)` with `true` when the file kept every other byte.
    pub geschrieben: Option<bool>,
}

/// The shared way of writing after the call is read, for `setzen zielrepo` and `setzen repo-projekt`: the effective uid 0; the uid
/// of `konto`; `hook.json` and the path it names ([`optionen_ort`]); the old options file; `neu` makes the new content from the
/// old bytes, `None` when nothing changes; `pruefe` judges the new content before the replacement; one replacement; at the end
/// the counter check on the way of the hook, where `pruefe` judges the file read again.
///
/// # Errors
/// [`Fehler`] of the first step that fails; [`Fehler::Wert`] with the code of `pruefe` before the replacement;
/// [`Fehler::Nachpruefung`] when the counter check fails.
pub fn schreiben(
    konto: &str,
    s: &impl Schreiber,
    neu: impl FnOnce(&[u8]) -> Result<Option<Neu>, Fehler>,
    pruefe: impl Fn(&[u8]) -> Result<(), Option<&'static str>>,
) -> Result<Stand, Fehler> {
    if !s.als_root()? {
        return Err(Ende::NichtErhoeht.into());
    }
    let uid = s.uid_von(konto)?;
    let hook = hook_pfad(uid);
    let pfad = optionen_ort(&s.hook_lesen(&hook)?, uid)?;
    let alt = s.optionen_lesen(&pfad)?;
    if alt.len() > DATEI_GRENZE {
        return Err(Fehler::DateiForm(Datei::Optionen, None));
    }
    let neu = neu(&alt)?;
    if let Some(n) = &neu {
        pruefe(&n.bytes).map_err(Fehler::Wert)?;
        s.optionen_tauschen(&pfad, &alt, &n.bytes)?;
    }
    // the counter check on the way of the hook: hook.json names the file, the file passes the reader and the check of the call
    let gegenprobe = s
        .hook_lesen(&hook)
        .ok()
        .and_then(|roh| optionen_ort(&roh, uid).ok())
        .filter(|p| *p == pfad)
        .and_then(|p| s.wie_hook_lesen(&p).ok());
    match gegenprobe {
        Some(b) if pruefe(&b).is_ok() => Ok(Stand {
            alt,
            geschrieben: neu.map(|n| n.byte_genau),
        }),
        _ => Err(Fehler::Nachpruefung),
    }
}

/// The whole command for `argumente` (after `setzen zielrepo`): `Ok(None)` when the entry was there already, else `Ok(Some(_))`
/// with `true` when the file kept every other byte.
///
/// # Errors
/// [`Fehler`] of the first step that fails.
pub fn setzen(argumente: &[&str], s: &impl Schreiber) -> Result<Option<bool>, Fehler> {
    let a = aufruf(argumente)?;
    schreiben(
        &a.konto,
        s,
        |alt| neuer_inhalt(alt, &a.eintrag),
        |b| pruefen(b, &a.url),
    )
    .map(|stand| stand.geschrieben)
}

/// `wb vorgabe setzen zielrepo <argumente>`.
#[must_use]
pub fn ausfuehren(argumente: &[&str], s: &impl Schreiber) -> Ergebnis {
    match setzen(argumente, s) {
        Ok(stand) => {
            let zeilen = match stand {
                None => vec![SCHON.to_owned()],
                Some(true) => vec![GESETZT.to_owned()],
                Some(false) => vec![GESETZT.to_owned(), NEU_GESCHRIEBEN.to_owned()],
            };
            Ergebnis {
                rc: 0,
                strom: Strom::Stdout,
                zeilen,
            }
        }
        Err(f) => f.ergebnis(),
    }
}

/// The rule of a folder above the options file or `hook.json`, and of `hook.json` itself, after `lstat`: the art (a folder or a
/// regular file, no link), owner root, not writable for group and others (the rule of `wb vorgabe pruefen` under Linux).
#[must_use]
pub fn oben_gut(art_gut: bool, uid: u32, modus: u32) -> bool {
    art_gut && uid == 0 && modus & 0o022 == 0
}

/// The rule of the options file or its folder after `lstat`: the art (a regular file or a folder, no link), owner root, group root,
/// the permission bits exactly `soll` (no setuid, setgid or sticky bit).
#[must_use]
pub fn genau_gut(art_gut: bool, uid: u32, gid: u32, modus: u32, soll: u32) -> bool {
    art_gut && uid == 0 && gid == 0 && modus & 0o7777 == soll
}

/// The uid in `status` (the text of `/proc/self/status`) at `feld` of the line `Uid:` (0 real, 1 effective).
#[must_use]
pub fn uid_aus_status(status: &str, feld: usize) -> Option<u32> {
    status
        .lines()
        .find_map(|z| z.strip_prefix("Uid:"))?
        .split_whitespace()
        .nth(feld)?
        .parse()
        .ok()
}

/// The uid of `konto` in `passwd` (the text of `/etc/passwd`): a user id in decimal form (no sign, no leading zero) stands for
/// itself; a name is looked up in field 1 and gives field 3. `None` for a name that is not there.
#[must_use]
pub fn uid_aus_passwd(passwd: &str, konto: &str) -> Option<u32> {
    if !konto.is_empty() && konto.bytes().all(|b| b.is_ascii_digit()) {
        if konto == "0" || !konto.starts_with('0') {
            return konto.parse().ok();
        }
        return None;
    }
    passwd.lines().find_map(|z| {
        let mut f = z.split(':');
        if f.next() == Some(konto) {
            f.nth(1).and_then(|u| u.parse().ok())
        } else {
            None
        }
    })
}

/// The art of a check on the way of a file.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Regel {
    /// [`oben_gut`] for a folder.
    Oben,
    /// [`oben_gut`] for a file.
    ObenDatei,
    /// [`genau_gut`] for a folder with [`MODUS_ORDNER`].
    GenauOrdner,
    /// [`genau_gut`] for a file with [`MODUS_DATEI`].
    GenauDatei,
}

/// Under Linux: every folder from `/` to the folder of `pfad` and `pfad` itself after `lstat` by its rule (the folder of `pfad`
/// with `ordner`, the file with `datei`), then the file opened, its `fstat` the same entry as the `lstat`, and at most
/// [`DATEI_GRENZE`] and one more bytes. Every folder on the way belongs to root and is not writable for others, so only root can
/// swap an entry between the check and the opening.
#[cfg(unix)]
fn sicher_lesen(pfad: &str, ordner: Regel, datei: Regel, wer: Datei) -> Result<Vec<u8>, Fehler> {
    use std::io::Read;
    use std::os::unix::fs::MetadataExt;
    let p = std::path::Path::new(pfad);
    if !p.is_absolute() {
        return Err(Fehler::DateiForm(wer, None));
    }
    let gut = |m: &std::fs::Metadata, regel: Regel| {
        let t = m.file_type();
        match regel {
            Regel::Oben => oben_gut(t.is_dir(), m.uid(), m.mode()),
            Regel::ObenDatei => oben_gut(t.is_file(), m.uid(), m.mode()),
            Regel::GenauOrdner => genau_gut(t.is_dir(), m.uid(), m.gid(), m.mode(), MODUS_ORDNER),
            Regel::GenauDatei => genau_gut(t.is_file(), m.uid(), m.gid(), m.mode(), MODUS_DATEI),
        }
    };
    let pruefe = |q: &std::path::Path, regel: Regel| match std::fs::symlink_metadata(q) {
        Ok(m) if gut(&m, regel) => Ok(m),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Err(Fehler::DateiFehlt(wer)),
        _ => Err(Fehler::DateiUnsicher(wer)),
    };
    let elter = p.parent().ok_or(Fehler::DateiForm(wer, None))?;
    let mut ahnen: Vec<&std::path::Path> = elter.ancestors().skip(1).collect();
    ahnen.reverse();
    for a in ahnen {
        pruefe(a, Regel::Oben)?;
    }
    pruefe(elter, ordner)?;
    let vorher = pruefe(p, datei)?;
    let griff = std::fs::File::open(p).map_err(|_| Fehler::DateiUnsicher(wer))?;
    let jetzt = griff.metadata().map_err(|_| Ende::System)?;
    if jetzt.dev() != vorher.dev() || jetzt.ino() != vorher.ino() || !gut(&jetzt, datei) {
        return Err(Fehler::DateiUnsicher(wer));
    }
    let mut bytes = Vec::new();
    griff
        .take(DATEI_GRENZE as u64 + 1)
        .read_to_end(&mut bytes)
        .map_err(|_| Ende::System)?;
    Ok(bytes)
}

/// On a system without Unix owners nothing is read (fail closed).
#[cfg(not(unix))]
fn sicher_lesen(
    _pfad: &str,
    _ordner: Regel,
    _datei: Regel,
    _wer: Datei,
) -> Result<Vec<u8>, Fehler> {
    Err(Ende::System.into())
}

/// Under Linux: the replacement of [`Schreiber::optionen_tauschen`]. The file is read again by its rule right before the new file
/// is made and right before the rename; another content is [`Fehler::Veraendert`]. The new file is made with `O_EXCL`, so a second
/// call meets [`Fehler::Belegt`]; on every failure after that it is removed.
#[cfg(unix)]
fn tauschen(pfad: &str, alt: &[u8], neu: &[u8]) -> Result<(), Fehler> {
    use std::os::unix::fs::OpenOptionsExt;
    let gleich = || -> Result<(), Fehler> {
        let jetzt = sicher_lesen(pfad, Regel::GenauOrdner, Regel::GenauDatei, Datei::Optionen)?;
        if jetzt == alt {
            Ok(())
        } else {
            Err(Fehler::Veraendert)
        }
    };
    gleich()?;
    let neu_pfad = format!("{pfad}{NEU}");
    let mut datei = match std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(MODUS_DATEI)
        .open(&neu_pfad)
    {
        Ok(d) => d,
        Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => return Err(Fehler::Belegt),
        Err(_) => return Err(Ende::System.into()),
    };
    let fertig = fuellen(&mut datei, neu)
        .and_then(|()| gleich())
        .and_then(|()| std::fs::rename(&neu_pfad, pfad).map_err(|_| Fehler::Ende(Ende::System)));
    drop(datei);
    if let Err(f) = fertig {
        let _ = std::fs::remove_file(&neu_pfad);
        return Err(f);
    }
    // the rename is made durable with the folder; the file is replaced already, so a failure here changes nothing
    if let Some(ordner) = std::path::Path::new(pfad).parent()
        && let Ok(o) = std::fs::File::open(ordner)
    {
        let _ = o.sync_all();
    }
    Ok(())
}

/// Under Linux: the new file `datei` with the mode exactly [`MODUS_DATEI`] (the umask may have taken bits away), checked as
/// root:root, then `neu` written and synced.
#[cfg(unix)]
fn fuellen(datei: &mut std::fs::File, neu: &[u8]) -> Result<(), Fehler> {
    use std::io::Write;
    use std::os::unix::fs::{MetadataExt, PermissionsExt};
    datei
        .set_permissions(std::fs::Permissions::from_mode(MODUS_DATEI))
        .map_err(|_| Ende::System)?;
    let m = datei.metadata().map_err(|_| Ende::System)?;
    if !genau_gut(m.is_file(), m.uid(), m.gid(), m.mode(), MODUS_DATEI) {
        return Err(Ende::System.into());
    }
    datei
        .write_all(neu)
        .and_then(|()| datei.sync_all())
        .map_err(|_| Ende::System)?;
    Ok(())
}

/// On a system without Unix owners nothing is written (fail closed).
#[cfg(not(unix))]
fn tauschen(_pfad: &str, _alt: &[u8], _neu: &[u8]) -> Result<(), Fehler> {
    Err(Ende::System.into())
}

/// The real machine. Under Linux through the owners and modes of the files; on every other system each call fails (fail closed;
/// the command is only called under Linux).
impl Schreiber for Echt {
    fn als_root(&self) -> Result<bool, Ende> {
        if !cfg!(target_os = "linux") {
            return Err(Ende::System);
        }
        let status = std::fs::read_to_string("/proc/self/status").map_err(|_| Ende::System)?;
        uid_aus_status(&status, 1)
            .map(|euid| euid == 0)
            .ok_or(Ende::System)
    }

    fn uid_von(&self, konto: &str) -> Result<u32, Ende> {
        let passwd =
            std::fs::read_to_string("/etc/passwd").map_err(|_| Ende::KontoNichtPruefbar)?;
        uid_aus_passwd(&passwd, konto).ok_or(Ende::KontoUnbekannt)
    }

    fn hook_lesen(&self, pfad: &str) -> Result<Vec<u8>, Fehler> {
        sicher_lesen(pfad, Regel::Oben, Regel::ObenDatei, Datei::Hook)
    }

    fn optionen_lesen(&self, pfad: &str) -> Result<Vec<u8>, Fehler> {
        sicher_lesen(pfad, Regel::GenauOrdner, Regel::GenauDatei, Datei::Optionen)
    }

    fn optionen_tauschen(&self, pfad: &str, alt: &[u8], neu: &[u8]) -> Result<(), Fehler> {
        tauschen(pfad, alt, neu)
    }

    fn wie_hook_lesen(&self, pfad: &str) -> Result<Vec<u8>, Fehler> {
        use std::io::Read;
        // the way of the hook (`exporttor::programm`, `datei_lesen`): open, a file, the bound and one more
        let griff = std::fs::File::open(pfad).map_err(|_| Fehler::Nachpruefung)?;
        let ist_datei = griff
            .metadata()
            .map_err(|_| Fehler::Nachpruefung)?
            .is_file();
        if !ist_datei {
            return Err(Fehler::Nachpruefung);
        }
        let mut bytes = Vec::new();
        griff
            .take(DATEI_GRENZE as u64 + 1)
            .read_to_end(&mut bytes)
            .map_err(|_| Fehler::Nachpruefung)?;
        Ok(bytes)
    }
}

#[cfg(test)]
mod tests;
