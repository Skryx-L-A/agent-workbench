//! `wb vorgabe setzen route-lokal <konto> --ziel <url> --modell <name>` (Windows; contract `rust/spec/paket`, part "wb vorgabe"):
//! sets the route `lokal` in `%ProgramData%\agent-workbench\lauf\<SID>\vorgabe.json` of a person, the file that "Lauf starten"
//! reads in step 4a.
//!
//! Order, each step ends with its code and leaves the file byte for byte as it was: the form of the call; the elevated token; the
//! SID of the person and the place; the old file read with `winsys::verwaltet_lesen_genau` (owner, exact list, no redirection) and
//! judged with `einstellungen::lesen`, the reader of step 4a; the new content made from the old bytes so that only the values of the
//! route change ([`neuer_inhalt`]) and judged with the same reader; one replacement with `winsys::verwaltet_ersetzen`; at the end
//! the file is opened on the way of step 4a and judged once more.

use einstellungen::Routenart;
use einstellungen::json::{self, Wert};
use winsys::Sid;

use crate::bewerte::{Ergebnis, Strom};
use crate::wb::vorgabe::VORGABE_MAX;
use crate::wb::{Echt, Ende, System, laufordner};

/// The key of the route that the command sets.
pub const ROUTE: &str = "lokal";

/// The name of the file in the run folder of the person.
pub const DATEI: &str = "vorgabe.json";

/// The line on success.
pub const GESETZT: &str =
    "wb.vorgabe_gesetzt: Die Datei ist geschrieben und hat die Form ihres Vertrags (vorgabe).";

/// The second line on success when the file was written anew from its value tree ([`Neu::byte_genau`] is `false`).
pub const NEU_GESCHRIEBEN: &str = "wb.vorgabe_neu_geschrieben: Die Datei ist aus ihrem Inhalt neu geschrieben; die anderen Felder sind inhaltlich gleich, nicht byte-gleich (vorgabe).";

/// How the command ends when it does not succeed. In every case the file stays as it was.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Fehler {
    /// An end of `wb` (its code, its line).
    Ende(Ende),
    /// The run folder or the file is missing (exit 69).
    DateiFehlt,
    /// The file or a folder above it is redirected, of another art, or has another owner or list than the contract (exit 69).
    DateiUnsicher,
    /// The old file is larger than the bound or breaks contract 2, with the code of the reader where it has one (exit 69).
    DateiForm(Option<&'static str>),
    /// The route `lokal` of the old file is no local route (exit 65).
    RouteArt,
    /// The new content breaks contract 2 or does not carry the values of the call, with the code of the reader where it has one
    /// (exit 65).
    Wert(Option<&'static str>),
    /// The old file changed during the call (exit 75).
    Veraendert,
    /// Another call writes the file at the same time (exit 75).
    Belegt,
    /// The file written does not pass the reader of step 4a when read again (exit 70).
    Nachpruefung,
}

/// The sentence `satz` with the file and, where given, the code of the reader in brackets.
fn mit_code(satz: &str, code: Option<&str>) -> String {
    match code {
        Some(c) => format!("{satz} (vorgabe, {c})."),
        None => format!("{satz} (vorgabe)."),
    }
}

impl Fehler {
    /// The result: one line on stderr with the exit code.
    #[must_use]
    pub fn ergebnis(self) -> Ergebnis {
        let (rc, zeile) = match self {
            Fehler::Ende(e) => return e.ergebnis(),
            Fehler::DateiFehlt => (
                69,
                mit_code(
                    "wb.vorgabe_datei_fehlt: Der Laufordner oder die Datei vorgabe.json der Person fehlt; nichts ist geschrieben",
                    None,
                ),
            ),
            Fehler::DateiUnsicher => (
                69,
                mit_code(
                    "wb.vorgabe_datei_unsicher: Die Datei ist umgelenkt oder hat nicht Besitzer und Liste des Vertrags; nichts ist geschrieben",
                    None,
                ),
            ),
            Fehler::DateiForm(c) => (
                69,
                mit_code(
                    "wb.vorgabe_datei_form: Die alte Datei hat eine falsche Form; nichts ist geschrieben",
                    c,
                ),
            ),
            Fehler::RouteArt => (
                65,
                mit_code(
                    "wb.vorgabe_route_art: Die Route lokal ist keine lokale Route; nichts ist geschrieben",
                    None,
                ),
            ),
            Fehler::Wert(c) => (
                65,
                mit_code(
                    "wb.vorgabe_wert: Der neue Inhalt verletzt die Form des Vertrags; nichts ist geschrieben",
                    c,
                ),
            ),
            Fehler::Veraendert => (
                75,
                mit_code(
                    "wb.vorgabe_veraendert: Die Datei hat sich waehrend des Aufrufs geaendert; nichts ist geschrieben",
                    None,
                ),
            ),
            Fehler::Belegt => (
                75,
                mit_code(
                    "wb.vorgabe_belegt: Ein anderer Aufruf schreibt die Datei gerade; nichts ist geschrieben",
                    None,
                ),
            ),
            Fehler::Nachpruefung => (
                70,
                mit_code(
                    "wb.vorgabe_nachpruefung: Die geschriebene Datei besteht die Pruefung nicht",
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

/// What `wb vorgabe setzen route-lokal` reads from and writes to the machine. [`Echt`] is the real form; the tests use their own.
pub trait Schreiber {
    /// Whether the process runs elevated.
    ///
    /// # Errors
    /// [`Ende::System`] when the check fails.
    fn ist_erhoeht(&self) -> Result<bool, Ende>;
    /// The SID of the person `konto` (the way of `wb laufordner anlegen`, step 3).
    ///
    /// # Errors
    /// The ends of that step.
    fn person_sid(&self, konto: &str) -> Result<Sid, Ende>;
    /// The path of `vorgabe.json` in the run folder of the person `person`.
    ///
    /// # Errors
    /// The ends of the lookup of `%ProgramData%`; [`Ende::OrtFremd`] for a path without form.
    fn vorgabe_pfad(&self, person: &Sid) -> Result<String, Ende>;
    /// The bytes of the file `pfad` with exactly the owner and the list of a run file of `person`, at most [`VORGABE_MAX`].
    ///
    /// # Errors
    /// The ends of [`datei_fehler`].
    fn genau_lesen(&self, pfad: &str, person: &Sid) -> Result<Vec<u8>, Fehler>;
    /// Replaces the bytes `alt` of the file `pfad` by `neu` in one step, with the same owner and list.
    ///
    /// # Errors
    /// [`Fehler::Veraendert`] when the file no longer holds `alt`; the ends of [`ersetzen_fehler`].
    fn genau_ersetzen(
        &self,
        pfad: &str,
        person: &Sid,
        alt: &[u8],
        neu: &[u8],
    ) -> Result<(), Fehler>;
    /// The bytes of the file `pfad`, opened as step 4a of "Lauf starten" opens it (`winsys::verwaltet_oeffnen` with the person as
    /// reader), at most [`VORGABE_MAX`] and one more.
    ///
    /// # Errors
    /// The ends of [`datei_fehler`]; [`Ende::System`] when reading fails.
    fn wie_lauf_lesen(&self, pfad: &str, person: &Sid) -> Result<Vec<u8>, Fehler>;
}

/// The call after `setzen route-lokal`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Aufruf {
    /// The account or SID of the person.
    pub konto: String,
    /// The text of `ziel` (contract 2).
    pub ziel: String,
    /// The text of `modell` (contract 2).
    pub modell: String,
}

/// Reads the call `<konto> --ziel <url> --modell <name>`: both pairs in any order, each once.
///
/// # Errors
/// [`Ende::Aufruf`] for any other form.
pub fn aufruf(argumente: &[&str]) -> Result<Aufruf, Ende> {
    let [konto, rest @ ..] = argumente else {
        return Err(Ende::Aufruf);
    };
    if konto.starts_with("--") || rest.len() != 4 {
        return Err(Ende::Aufruf);
    }
    let mut ziel: Option<String> = None;
    let mut modell: Option<String> = None;
    for paar in rest.chunks(2) {
        let (platz, wert) = match paar {
            ["--ziel", w] if !w.starts_with("--") => (&mut ziel, *w),
            ["--modell", w] if !w.starts_with("--") => (&mut modell, *w),
            _ => return Err(Ende::Aufruf),
        };
        if platz.replace(wert.to_owned()).is_some() {
            return Err(Ende::Aufruf);
        }
    }
    match (ziel, modell) {
        (Some(ziel), Some(modell)) => Ok(Aufruf {
            konto: (*konto).to_owned(),
            ziel,
            modell,
        }),
        _ => Err(Ende::Aufruf),
    }
}

/// The new content of the file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Neu {
    /// The bytes.
    pub bytes: Vec<u8>,
    /// `true` when every byte outside the values of the route is the old one; `false` when the file is written anew from its
    /// value tree.
    pub byte_genau: bool,
}

/// The fields of the object of the route with `schluessel` [`ROUTE`] in the value tree of a settings file.
fn lokal_felder(wert: &mut Wert) -> Option<&mut Vec<(String, Wert)>> {
    routen(wert)?.iter_mut().find_map(|r| match r {
        Wert::Objekt(f) if json::feld(f, "schluessel") == Some(&Wert::Text(ROUTE.to_owned())) => {
            Some(f)
        }
        _ => None,
    })
}

/// The list `routen` in the value tree of a settings file.
fn routen(wert: &mut Wert) -> Option<&mut Vec<Wert>> {
    let Wert::Objekt(felder) = wert else {
        return None;
    };
    match felder.iter_mut().find(|(n, _)| n == "routen") {
        Some((_, Wert::Liste(l))) => Some(l),
        _ => None,
    }
}

/// `ziel` of the route [`ROUTE`] as written in `bytes`; `None` when it is not there as a text.
#[must_use]
pub fn lokal_ziel(bytes: &[u8]) -> Option<String> {
    let mut wert = json::lesen(bytes).ok()?;
    match json::feld(lokal_felder(&mut wert)?, "ziel") {
        Some(Wert::Text(z)) => Some(z.clone()),
        _ => None,
    }
}

/// The one candidate among `kandidaten` whose value tree is `soll`; `None` for none or more than one.
pub(super) fn eindeutig(soll: &Wert, kandidaten: impl Iterator<Item = Vec<u8>>) -> Option<Vec<u8>> {
    let mut treffer = kandidaten.filter(|k| json::lesen(k).as_ref() == Ok(soll));
    let erster = treffer.next()?;
    treffer.next().is_none().then_some(erster)
}

/// The positions where `muster` starts in `text`.
pub(super) fn stellen<'a>(text: &'a [u8], muster: &'a [u8]) -> impl Iterator<Item = usize> + 'a {
    (0..text.len()).filter(move |&i| text.get(i..).is_some_and(|r| r.starts_with(muster)))
}

/// `text` with the bytes `von..bis` replaced by `ersatz`.
pub(super) fn eingesetzt(text: &[u8], von: usize, bis: usize, ersatz: &[u8]) -> Vec<u8> {
    let mut k = Vec::with_capacity(text.len() + ersatz.len());
    k.extend_from_slice(text.get(..von).unwrap_or_default());
    k.extend_from_slice(ersatz);
    k.extend_from_slice(text.get(bis..).unwrap_or_default());
    k
}

/// `text` with the JSON text value `alt` replaced by `neu` at the one place that gives the tree `soll`.
pub(super) fn wert_ersetzt(text: &[u8], alt: &str, neu: &str, soll: &Wert) -> Option<Vec<u8>> {
    let muster = json::text_schreiben(alt);
    let ersatz = json::text_schreiben(neu);
    let m = muster.as_bytes();
    eindeutig(
        soll,
        stellen(text, m).map(|i| eingesetzt(text, i, i + m.len(), ersatz.as_bytes())),
    )
}

/// `text` with `einschub` put right after the JSON text value `nach` at the one place that gives the tree `soll`.
fn dahinter(text: &[u8], nach: &str, einschub: &str, soll: &Wert) -> Option<Vec<u8>> {
    let muster = json::text_schreiben(nach);
    let m = muster.as_bytes();
    eindeutig(
        soll,
        stellen(text, m).map(|i| eingesetzt(text, i + m.len(), i + m.len(), einschub.as_bytes())),
    )
}

/// `text` with the object text `objekt` as the last entry of a list: before each `]`, after the whitespace before it, with `, `
/// unless the list is empty; the one place that gives the tree `soll`.
fn angehaengt(text: &[u8], objekt: &str, soll: &Wert) -> Option<Vec<u8>> {
    let leer = |z: &u8| matches!(z, b' ' | b'\t' | b'\n' | b'\r');
    eindeutig(
        soll,
        stellen(text, b"]").map(|i| {
            let davor = text.get(..i).unwrap_or_default();
            let j = i - davor.iter().rev().take_while(|z| leer(z)).count();
            let einschub = if j > 0 && text.get(j - 1) == Some(&b'[') {
                objekt.to_owned()
            } else {
                format!(", {objekt}")
            };
            eingesetzt(text, j, j, einschub.as_bytes())
        }),
    )
}

/// The new line and indentation of the level `tiefe` (one space per level, as the template).
fn zeile(aus: &mut String, tiefe: usize) {
    aus.push('\n');
    aus.push_str(&" ".repeat(tiefe));
}

/// Writes `wert` as JSON text, in the order of its tree, one space of indentation per level.
fn schreiben(wert: &Wert, tiefe: usize, aus: &mut String) {
    match wert {
        Wert::Null => aus.push_str("null"),
        Wert::Bool(b) => aus.push_str(if *b { "true" } else { "false" }),
        Wert::Ganzzahl(t) | Wert::Kommazahl(t) => aus.push_str(t),
        Wert::Text(t) => aus.push_str(&json::text_schreiben(t)),
        Wert::Liste(l) if l.is_empty() => aus.push_str("[]"),
        Wert::Objekt(o) if o.is_empty() => aus.push_str("{}"),
        Wert::Liste(l) => {
            aus.push('[');
            for (i, w) in l.iter().enumerate() {
                if i > 0 {
                    aus.push(',');
                }
                zeile(aus, tiefe + 1);
                schreiben(w, tiefe + 1, aus);
            }
            zeile(aus, tiefe);
            aus.push(']');
        }
        Wert::Objekt(o) => {
            aus.push('{');
            for (i, (k, w)) in o.iter().enumerate() {
                if i > 0 {
                    aus.push(',');
                }
                zeile(aus, tiefe + 1);
                aus.push_str(&json::text_schreiben(k));
                aus.push_str(": ");
                schreiben(w, tiefe + 1, aus);
            }
            zeile(aus, tiefe);
            aus.push('}');
        }
    }
}

/// The text of the new route [`ROUTE`] with the class `klasse`, and its fields in the same order.
fn neue_route(klasse: &str, ziel: &str, modell: &str) -> (String, Vec<(String, Wert)>) {
    let felder = vec![
        ("schluessel".to_owned(), Wert::Text(ROUTE.to_owned())),
        ("art".to_owned(), Wert::Text("lokal".to_owned())),
        ("klasse".to_owned(), Wert::Text(klasse.to_owned())),
        ("ziel".to_owned(), Wert::Text(ziel.to_owned())),
        ("modell".to_owned(), Wert::Text(modell.to_owned())),
        ("netzziele".to_owned(), Wert::Liste(Vec::new())),
    ];
    let mut text = String::new();
    for (i, (k, w)) in felder.iter().enumerate() {
        text.push_str(if i == 0 { "{" } else { ", " });
        text.push_str(&json::text_schreiben(k));
        text.push_str(": ");
        schreiben(w, 0, &mut text);
    }
    text.push('}');
    (text, felder)
}

/// The text value of the field `name`, if it is a text.
fn text_feld(felder: &[(String, Wert)], name: &str) -> Option<String> {
    match json::feld(felder, name) {
        Some(Wert::Text(t)) => Some(t.clone()),
        _ => None,
    }
}

/// Sets the value of the field `name` to the text `wert`, where the field is there.
fn setze(felder: &mut [(String, Wert)], name: &str, wert: &str) {
    if let Some((_, w)) = felder.iter_mut().find(|(n, _)| n == name) {
        *w = Wert::Text(wert.to_owned());
    }
}

/// The new content on the bytes of `alt` (tree `baum`), one step per field: each step takes the one place that changes the tree
/// as wanted. Returns the bytes, or `None` when a step finds no such place (the caller then writes the tree anew), and the tree
/// of the new content.
fn gespleisst(
    alt: &[u8],
    baum: &Wert,
    klasse: &str,
    ziel: &str,
    modell: &str,
) -> (Option<Vec<u8>>, Wert) {
    // the tree after the first step: only `ziel` of the route changed
    let mut nach_ziel = baum.clone();
    let Some(felder) = lokal_felder(&mut nach_ziel) else {
        // the route is missing: it comes as the last entry of `routen`
        let mut soll = baum.clone();
        let (text, felder) = neue_route(klasse, ziel, modell);
        if let Some(l) = routen(&mut soll) {
            l.push(Wert::Objekt(felder));
        }
        return (angehaengt(alt, &text, &soll), soll);
    };
    let alt_ziel = text_feld(felder, "ziel");
    let alt_modell = text_feld(felder, "modell");
    setze(felder, "ziel", ziel);
    // the tree after the second step: `modell` replaced, or put right behind `ziel`
    let mut soll = nach_ziel.clone();
    if let Some(f) = lokal_felder(&mut soll) {
        if alt_modell.is_some() {
            setze(f, "modell", modell);
        } else {
            let stelle = f
                .iter()
                .position(|(n, _)| n == "ziel")
                .map_or(f.len(), |i| i + 1);
            f.insert(stelle, ("modell".to_owned(), Wert::Text(modell.to_owned())));
        }
    }
    // a local route without `ziel` breaks stage 18; the reader has refused it before
    let Some(alt_ziel) = alt_ziel else {
        return (None, soll);
    };
    let text = if alt_ziel == ziel {
        Some(alt.to_vec())
    } else {
        wert_ersetzt(alt, &alt_ziel, ziel, &nach_ziel)
    };
    let text = match alt_modell {
        Some(m) if m == modell => text,
        Some(m) => text.and_then(|t| wert_ersetzt(&t, &m, modell, &soll)),
        None => {
            let einschub = format!(", \"modell\": {}", json::text_schreiben(modell));
            text.and_then(|t| dahinter(&t, ziel, &einschub, &soll))
        }
    };
    (text, soll)
}

/// The new content: the bytes of `alt` with the route [`ROUTE`] set to `ziel` and `modell`, every other byte unchanged where the
/// place of each value is unique; otherwise the whole value tree written anew ([`Neu::byte_genau`] `false`). A missing route
/// comes as the last entry of `routen` with the highest class of `klassen`.
///
/// # Errors
/// [`Fehler::DateiForm`] when `alt` breaks contract 2; [`Fehler::RouteArt`] when the route is no local route.
pub fn neuer_inhalt(alt: &[u8], ziel: &str, modell: &str) -> Result<Neu, Fehler> {
    let e = einstellungen::lesen(alt).map_err(|f| Fehler::DateiForm(Some(f.code())))?;
    if e.route(ROUTE).is_some_and(|r| r.art() != Routenart::Lokal) {
        return Err(Fehler::RouteArt);
    }
    let klasse = e.klassen().last().ok_or(Fehler::DateiForm(None))?;
    let baum = json::lesen(alt).map_err(|_| Fehler::DateiForm(None))?;
    let (bytes, soll) = gespleisst(alt, &baum, klasse, ziel, modell);
    Ok(if let Some(bytes) = bytes {
        Neu {
            bytes,
            byte_genau: true,
        }
    } else {
        let mut text = String::new();
        schreiben(&soll, 0, &mut text);
        text.push('\n');
        Neu {
            bytes: text.into_bytes(),
            byte_genau: false,
        }
    })
}

/// The check of a content `bytes` for the call: at most [`VORGABE_MAX`] bytes, contract 2 by `einstellungen::lesen` (the reader of
/// step 4a), the route [`ROUTE`] local with exactly `ziel` and `modell`.
///
/// # Errors
/// The code of the reader where it has one.
pub fn pruefen(bytes: &[u8], ziel: &str, modell: &str) -> Result<(), Option<&'static str>> {
    if !u64::try_from(bytes.len()).is_ok_and(|n| n <= VORGABE_MAX) {
        return Err(None);
    }
    let e = einstellungen::lesen(bytes).map_err(|f| Some(f.code()))?;
    let route = e.route(ROUTE).ok_or(None)?;
    if route.art() != Routenart::Lokal
        || route.modell() != Some(modell)
        || lokal_ziel(bytes).as_deref() != Some(ziel)
    {
        return Err(None);
    }
    Ok(())
}

/// The whole command for `argumente` (after `setzen route-lokal`): `true` when the file kept every other byte.
///
/// # Errors
/// [`Fehler`] of the first step that fails.
pub fn setzen(argumente: &[&str], s: &impl Schreiber) -> Result<bool, Fehler> {
    let a = aufruf(argumente)?;
    if !s.ist_erhoeht()? {
        return Err(Ende::NichtErhoeht.into());
    }
    let person = s.person_sid(&a.konto)?;
    let pfad = s.vorgabe_pfad(&person)?;
    let alt = s.genau_lesen(&pfad, &person)?;
    let neu = neuer_inhalt(&alt, &a.ziel, &a.modell)?;
    pruefen(&neu.bytes, &a.ziel, &a.modell).map_err(Fehler::Wert)?;
    if neu.bytes != alt {
        s.genau_ersetzen(&pfad, &person, &alt, &neu.bytes)?;
    }
    match s.wie_lauf_lesen(&pfad, &person) {
        Ok(b) if pruefen(&b, &a.ziel, &a.modell).is_ok() => Ok(neu.byte_genau),
        _ => Err(Fehler::Nachpruefung),
    }
}

/// `wb vorgabe setzen route-lokal <argumente>`.
#[must_use]
pub fn ausfuehren(argumente: &[&str], s: &impl Schreiber) -> Ergebnis {
    match setzen(argumente, s) {
        Ok(genau) => {
            let mut zeilen = vec![GESETZT.to_owned()];
            if !genau {
                zeilen.push(NEU_GESCHRIEBEN.to_owned());
            }
            Ergebnis {
                rc: 0,
                strom: Strom::Stdout,
                zeilen,
            }
        }
        Err(f) => f.ergebnis(),
    }
}

/// The end of an error of `winsys` when the file or its folders are opened: missing is [`Fehler::DateiFehlt`]; a redirection, an
/// entry of another art, another owner and another list are [`Fehler::DateiUnsicher`]; a file over the bound is
/// [`Fehler::DateiForm`]; another volume and a path without form are [`Ende::OrtFremd`]; every other error is [`Ende::System`].
#[must_use]
pub fn datei_fehler(f: winsys::Fehler) -> Fehler {
    match f {
        winsys::Fehler::Fehlt => Fehler::DateiFehlt,
        winsys::Fehler::Umgelenkt
        | winsys::Fehler::Art
        | winsys::Fehler::Fremd
        | winsys::Fehler::Offen => Fehler::DateiUnsicher,
        winsys::Fehler::ZuLang => Fehler::DateiForm(None),
        winsys::Fehler::Volume | winsys::Fehler::Form => Ende::OrtFremd.into(),
        _ => Ende::System.into(),
    }
}

/// `ERROR_SHARING_VIOLATION`: the open `vorgabe.json.neu` of another call shares no deletion.
pub const BELEGT_OS: i32 = 32;

/// The end of an error of `winsys::verwaltet_ersetzen`: the sharing error of a second call is [`Fehler::Belegt`]; a list of the
/// new file read back as another one is [`Ende::System`]; every other error as [`datei_fehler`].
#[must_use]
pub fn ersetzen_fehler(f: winsys::Fehler) -> Fehler {
    match f {
        winsys::Fehler::Os(BELEGT_OS) => Fehler::Belegt,
        winsys::Fehler::Zurueckgelesen => Ende::System.into(),
        f => datei_fehler(f),
    }
}

/// The real machine through `winsys` (outside Windows each call fails, fail closed; the command is only called there).
impl Schreiber for Echt {
    fn ist_erhoeht(&self) -> Result<bool, Ende> {
        System::erhoeht(self)
    }

    fn person_sid(&self, konto: &str) -> Result<Sid, Ende> {
        laufordner::person(konto, self)
    }

    fn vorgabe_pfad(&self, person: &Sid) -> Result<String, Ende> {
        let programmdaten = System::programmdaten(self)?;
        let ordner = laufordner::pfad(&programmdaten, person).ok_or(Ende::OrtFremd)?;
        Ok(format!("{ordner}\\{DATEI}"))
    }

    fn genau_lesen(&self, pfad: &str, person: &Sid) -> Result<Vec<u8>, Fehler> {
        winsys::verwaltet_lesen_genau(
            std::path::Path::new(pfad),
            std::slice::from_ref(person),
            VORGABE_MAX,
        )
        .map_err(datei_fehler)
    }

    fn genau_ersetzen(
        &self,
        pfad: &str,
        person: &Sid,
        alt: &[u8],
        neu: &[u8],
    ) -> Result<(), Fehler> {
        match winsys::verwaltet_ersetzen(
            std::path::Path::new(pfad),
            std::slice::from_ref(person),
            alt,
            neu,
        ) {
            Ok(true) => Ok(()),
            Ok(false) => Err(Fehler::Veraendert),
            Err(f) => Err(ersetzen_fehler(f)),
        }
    }

    fn wie_lauf_lesen(&self, pfad: &str, person: &Sid) -> Result<Vec<u8>, Fehler> {
        use std::io::Read;
        // the way of step 4a: the person is the reader
        let griff =
            winsys::verwaltet_oeffnen(std::path::Path::new(pfad), winsys::Art::Datei, person)
                .map_err(datei_fehler)?;
        let mut bytes = Vec::new();
        griff
            .take(VORGABE_MAX + 1)
            .read_to_end(&mut bytes)
            .map_err(|_| Ende::System)?;
        Ok(bytes)
    }
}

#[cfg(test)]
mod tests;
