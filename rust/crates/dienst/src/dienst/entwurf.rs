//! The draft marking in operation (A78; contract `export-tor`, section 10.3; contract `dienst`, "Nachtrag 08.12.2026:
//! Entwurfsmarkierung", completed on 10.12.2026). With the duty `entwurfsmarkierung` on, every result of an agent carries the
//! first line `Entwurf, KI-unterstützt` until a human accepts it; the acceptance goes through the point (`entwurf.abnehmen`,
//! contract `stelle`, section 17), which writes the line `entwurf.abgenommen`.
//!
//! - The switch ([`schalter`], point 1): the delivered build reads only `/etc/werkbank/pflichten.json`, a regular file of the
//!   account of the service or of root that group and others cannot write; the test build (feature `pruefbau`) reads
//!   `lauf.pflichten` instead.
//! - At the start of a session ([`Dienst::entwurf_anfang`], points 1a and 2) the service writes the state `laeuft` into the
//!   folder of `lauf.entwurf` (module `zustand`) and keeps the sha256 of every file of the working folder that
//!   `exporttor::kennzeichnung::ort_von` names doku or quelltext. Without a usable state folder the session does not start.
//! - At the end of its child ([`Entwuerfe::ende`], `Kindende`, and at the end of the service for a child that still ran,
//!   point 3) every such file that is new or changed since the start gets the marking (`exporttor::kennzeichnung::markiere`).
//!   When every file carries it, the state file goes; otherwise it says `offen` with every reason, and the gate refuses every
//!   push from the session (stage 17, `et.entwurf_offen`) until a human accepts the whole folder.
//! - `Abnahme` of a viewer ([`Dienst::abnahme_ereignis`], points 4 to 6) of one file or, with `pfad` `.`, of the whole open
//!   folder: the service checks the sha256 the human saw, builds the proof and asks the point. Only after the answer
//!   `abgenommen` the marking or the state goes, and only while the file still has that sha256 ([`Dienst::abgenommen`]).
//!
//! SECURITY, fail closed: nothing of the walk at the end is skipped without a reason (a name that is not UTF-8, an entry that
//! does not open, every limit of [`crate::arbeitsordner::GRENZEN`]); every reason leaves the working folder open. A file with a
//! second hard link is replaced like any other, which breaks the link for its name. Every failure writes one fixed line
//! `wb-dienst: entwurf …` to stderr, never a path and never a content. The folder is read and written only through descriptors
//! (`O_NOFOLLOW`, every member relative to the folder opened before); a file is replaced through a side file in the same folder
//! and `renameat`, with the sha256 checked before and after. The service never calls `git` in the working folder: its
//! configuration belongs to the agent. The folder `.git` is no result and is not entered. Under other systems than Unix there
//! is no marking yet: no duty file is read there, and with the marking on a session does not start (contract `dienst`,
//! Nachtrag 08.12.2026, point 7).

use std::collections::{BTreeMap, BTreeSet};
use std::io::Write as _;
use std::path::{Path, PathBuf};

use exporttor::kennzeichnung::{markiere, ort_von};
use formate::kette::sha256_hex;
use serde_json::{Map, Value, json};

use super::Dienst;
use crate::starten::Abgelehnt;
use crate::stelle::{Auftrag, Fehlschlag, KONTO_OHNE_PERSON, NICHT_ERREICHBAR, SCHLUESSEL_FEHLT};

mod zustand;

/// The largest duty file that is read (the limit of the gate for the same file).
#[cfg_attr(
    not(unix),
    allow(
        dead_code,
        reason = "no duty file is read under other systems than Unix"
    )
)]
const PFLICHTEN_MAX: u64 = 1_048_576;
/// The fixed place of the duty file of the delivered build (point 1).
#[cfg_attr(
    feature = "pruefbau",
    allow(dead_code, reason = "the test build reads `lauf.pflichten` instead")
)]
pub(crate) const PFLICHTEN_ORT: &str = "/etc/werkbank/pflichten.json";
/// The `pfad` of an acceptance of the whole working folder (point 4).
pub(crate) const GANZ: &str = ".";
/// The code of a start without a usable state folder (point 1a).
pub(crate) const ZUSTAND_FEHLT: &str = "entwurf.zustand_fehlt";
/// The folder that is never entered: the repository data of git, no result.
const GIT: &str = ".git";

/// The form of an `Abnahme` is wrong.
pub(crate) const FORM_UNGUELTIG: &str = "ereignis_ungueltig";
/// The session is not known to the service.
pub(crate) const SITZUNG_UNBEKANNT: &str = "sitzung_unbekannt";
/// The viewer is not in the customer room of the session.
pub(crate) const FREMDER_KUNDENRAUM: &str = "fremder_kundenraum";
/// `pfad` is no path of a file the marking knows.
pub(crate) const PFAD_UNGUELTIG: &str = "pfad_ungueltig";
/// The file cannot be read, is a link or is no regular file.
pub(crate) const NICHT_LESBAR: &str = "nicht_lesbar";
/// The file no longer has the sha256 the human saw.
pub(crate) const INHALT_GEAENDERT: &str = "inhalt_geaendert";
/// The file is not UTF-8: the marking cannot be put in or taken out.
pub(crate) const KEIN_TEXT: &str = "kein_text";
/// Writing the file failed.
#[cfg_attr(
    not(unix),
    allow(
        dead_code,
        reason = "used by the marking of the file system, which exists only under Unix"
    )
)]
pub(crate) const NICHT_SCHREIBBAR: &str = "nicht_schreibbar";
/// A limit of [`crate::arbeitsordner::GRENZEN`] was reached.
#[cfg_attr(
    not(unix),
    allow(
        dead_code,
        reason = "used by the marking of the file system, which exists only under Unix"
    )
)]
pub(crate) const GRENZE: &str = "grenze";
/// No marking on this system.
#[cfg_attr(
    unix,
    allow(dead_code, reason = "the answer of the systems without a marking")
)]
pub(crate) const PLATTFORM: &str = "plattform";
/// An acceptance of the same file waits for the point.
pub(crate) const ABNAHME_OFFEN: &str = "abnahme_offen";
/// The name of an entry is not UTF-8: its kind is not known.
#[cfg_attr(
    not(unix),
    allow(
        dead_code,
        reason = "used by the marking of the file system, which exists only under Unix"
    )
)]
pub(crate) const NAME: &str = "name";
/// The working folder of the session is not known.
pub(crate) const ORDNER: &str = "ordner";
/// A service ended while the child of the session ran, without the marking.
pub(crate) const DIENSTENDE: &str = "dienstende";
/// The working folder of the session is open: only its whole acceptance helps.
pub(crate) const ENTWURF_OFFEN: &str = "entwurf_offen";
/// The child of the session still runs: the whole folder cannot be accepted yet.
pub(crate) const ENTWURF_LAEUFT: &str = "entwurf_laeuft";
/// After the acceptance the first line is still a marking that stage 17 of the gate sees.
#[cfg_attr(
    not(unix),
    allow(
        dead_code,
        reason = "used by the marking of the file system, which exists only under Unix"
    )
)]
pub(crate) const MARKE_BLEIBT: &str = "marke_bleibt";

/// What the service keeps of one session.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub(crate) struct Stand {
    /// The sha256 of each file at the start by its path below the working folder; `None` when the folder was above the limits or
    /// not readable (then every file counts as new).
    hashes: Option<BTreeMap<String, String>>,
    /// The sha256 of each file a human accepted while the child ran, by its path (point 3): exactly that content stays without
    /// the marking.
    abgenommen: BTreeMap<String, String>,
    /// The reasons of a state file of the same identifier that was there before the start; `None` without one. It stays open.
    vorher: Option<Vec<String>>,
}

/// An acceptance that waits for the point.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Wartend {
    nr: u64,
    sitzung: String,
    pfad: String,
}

/// The state of the draft marking in the service.
#[derive(Debug, Default)]
pub(crate) struct Entwuerfe {
    /// Sessions with the marking on, by identifier.
    staende: BTreeMap<String, Stand>,
    /// Acceptances sent to the point, by the sha256 of the content and the path.
    wartend: BTreeMap<(String, String), Wartend>,
    /// The folder of `lauf.entwurf` (point 1a); `None` without the key.
    ordner: Option<PathBuf>,
    /// The sessions whose working folder is open, by identifier: the field `"entwurf": "offen"` of the list.
    offen: BTreeSet<String>,
}

/// One fixed line on stderr: `wb-dienst: entwurf <text>`. Never a path, never a content.
fn melden(text: &str) {
    let _ = writeln!(std::io::stderr(), "wb-dienst: entwurf {text}");
}

/// Why a duty file does not give the switch.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Pflichtfehler {
    /// There is no file (`ENOENT`).
    Fehlt,
    /// The reason of the line `pflichten ungueltig <grund>`: `lesen`, `besitzer`, `rechte` or `form`.
    Grund(&'static str),
}

/// The duty file and whether a missing one switches the marking off (point 1): the delivered build reads only
/// [`PFLICHTEN_ORT`], the test build `lauf.pflichten`, where a named file that is missing is a failure.
pub(crate) fn pflichten_ort(lauf: Option<&str>) -> (Option<&str>, bool) {
    #[cfg(feature = "pruefbau")]
    {
        (lauf, false)
    }
    #[cfg(not(feature = "pruefbau"))]
    {
        let _ = lauf;
        (Some(PFLICHTEN_ORT), true)
    }
}

/// The switch of A78 (point 1): no file named is off; a missing file is off when `fehlt_ist_aus`; every other failure is on
/// (fail closed) with the line `pflichten ungueltig <grund>`.
pub(crate) fn schalter(pfad: Option<&str>, fehlt_ist_aus: bool) -> bool {
    let Some(pfad) = pfad else {
        return false;
    };
    let gelesen = pflichten_lesen(pfad).and_then(|roh| {
        exporttor::pflichten::Pflichten::laden(&roh).map_err(|_| Pflichtfehler::Grund("form"))
    });
    match gelesen {
        Ok(p) => p.entwurfsmarkierung,
        Err(Pflichtfehler::Fehlt) if fehlt_ist_aus => false,
        Err(f) => {
            let grund = match f {
                Pflichtfehler::Grund(g) => g,
                Pflichtfehler::Fehlt => "lesen",
            };
            melden(&format!("pflichten ungueltig {grund}"));
            true
        }
    }
}

/// The owner and the rights of a duty file (point 1): the account of the service (`ich`) or root, not writable for group and
/// others.
#[cfg(unix)]
pub(crate) fn pflichten_rechte(
    besitzer: u32,
    modus: rustix::fs::Mode,
    ich: u32,
) -> Result<(), &'static str> {
    if besitzer != ich && besitzer != 0 {
        return Err("besitzer");
    }
    // 0o022: written for group and others.
    if modus.intersects(rustix::fs::Mode::from_raw_mode(0o022)) {
        return Err("rechte");
    }
    Ok(())
}

/// The bytes of the duty file at `pfad`: opened with `O_NOFOLLOW`, checked with `fstat` on the open descriptor (a regular file
/// within [`PFLICHTEN_MAX`], [`pflichten_rechte`]). Under other systems than Unix no duty file is read (point 7).
fn pflichten_lesen(pfad: &str) -> Result<Vec<u8>, Pflichtfehler> {
    #[cfg(unix)]
    {
        use std::io::Read as _;

        use rustix::fs::{CWD, FileType, Mode, OFlags, fstat, openat};
        const LESEN: Pflichtfehler = Pflichtfehler::Grund("lesen");
        // no link is followed, and a FIFO does not block the start (read only, closed on exec)
        let flags = OFlags::NOFOLLOW
            .union(OFlags::NONBLOCK)
            .union(OFlags::CLOEXEC);
        let fd = openat(CWD, pfad, flags, Mode::empty()).map_err(|e| {
            if e == rustix::io::Errno::NOENT {
                Pflichtfehler::Fehlt
            } else {
                LESEN
            }
        })?;
        let st = fstat(&fd).map_err(|_| LESEN)?;
        let gross = u64::try_from(st.st_size)
            .ok()
            .is_none_or(|n| n > PFLICHTEN_MAX);
        if FileType::from_raw_mode(st.st_mode) != FileType::RegularFile || gross {
            return Err(LESEN);
        }
        pflichten_rechte(
            st.st_uid,
            Mode::from_raw_mode(st.st_mode),
            rustix::process::geteuid().as_raw(),
        )
        .map_err(Pflichtfehler::Grund)?;
        // a file that grows after the check is cut at the limit and is then no valid file
        let mut roh = Vec::new();
        std::fs::File::from(fd)
            .take(PFLICHTEN_MAX)
            .read_to_end(&mut roh)
            .map_err(|_| LESEN)?;
        Ok(roh)
    }
    #[cfg(not(unix))]
    {
        let _ = pfad;
        Err(Pflichtfehler::Fehlt)
    }
}

/// Whether a file of the end is new or changed against the start. Without hashes of the start every file counts.
#[cfg_attr(
    not(unix),
    allow(
        dead_code,
        reason = "used by the marking of the file system, which exists only under Unix"
    )
)]
pub(crate) fn zu_markieren(
    start: Option<&BTreeMap<String, String>>,
    pfad: &str,
    hash: &str,
) -> bool {
    start.is_none_or(|h| h.get(pfad).is_none_or(|alt| alt != hash))
}

/// Whether a path below the working folder is one the marking knows: members of [`crate::loeschen::name_gut`], none of them
/// `.git`, within the limits of `pfad`, and a file of doku or quelltext.
pub(crate) fn pfad_gut(pfad: &str) -> bool {
    let g = &crate::arbeitsordner::GRENZEN;
    let glieder: Vec<&str> = pfad.split('/').collect();
    !pfad.is_empty()
        && pfad.len() <= g.pfad_bytes
        && glieder.len() <= g.glieder
        && glieder
            .iter()
            .all(|x| crate::loeschen::name_gut(x) && *x != GIT)
        && ort_von(pfad).is_some()
}

/// The form of `Abnahme`: exactly `art`, `sitzung`, `pfad` and `inhalt` (sha256, 64 lower-case hex digits); `pfad` is a path of
/// [`pfad_gut`] or [`GANZ`].
pub(crate) fn form(e: &Map<String, Value>) -> Result<(String, String, String), &'static str> {
    let text = |k: &str| e.get(k).and_then(Value::as_str);
    let felder = ["art", "sitzung", "pfad", "inhalt"];
    let (Some(sitzung), Some(pfad), Some(inhalt)) = (text("sitzung"), text("pfad"), text("inhalt"))
    else {
        return Err(FORM_UNGUELTIG);
    };
    if e.len() != felder.len() || !felder.iter().all(|k| e.contains_key(*k)) || !hex64(inhalt) {
        return Err(FORM_UNGUELTIG);
    }
    if pfad != GANZ && !pfad_gut(pfad) {
        return Err(PFAD_UNGUELTIG);
    }
    Ok((sitzung.to_owned(), pfad.to_owned(), inhalt.to_owned()))
}

fn hex64(t: &str) -> bool {
    t.len() == 64 && t.bytes().all(|c| matches!(c, b'0'..=b'9' | b'a'..=b'f'))
}

/// The answer of the point to `entwurf.abnehmen` (contract `stelle`, section 17.1): exactly `ok`, `ergebnis` `abgenommen` and the
/// sent `inhalt`; a refusal of the point with its code; anything else is no valid answer.
pub(crate) fn antwort_lesen(o: &Map<String, Value>, inhalt: &str) -> Result<(), Fehlschlag> {
    if o.len() == 3
        && o.get("ok") == Some(&json!(true))
        && o.get("ergebnis") == Some(&json!("abgenommen"))
        && o.get("inhalt").and_then(Value::as_str) == Some(inhalt)
    {
        return Ok(());
    }
    let code = o.get("code").and_then(Value::as_str);
    match code {
        Some(c)
            if o.len() == 3
                && o.get("ok") == Some(&json!(false))
                && o.get("grund").is_some_and(Value::is_string)
                && c.starts_with("stelle.") =>
        {
            Err(Fehlschlag::Stelle(c.to_owned()))
        }
        _ => Err(Fehlschlag::Dienst(crate::stelle::ANTWORT_UNGUELTIG)),
    }
}

/// `entwurf.abnehmen` on the channel of the human, with exactly `inhalt` and `nachweis`.
pub(crate) fn abnehmen(
    ort: &crate::stelle::Ort,
    inhalt: &str,
    nachweis: &str,
) -> Result<(), Fehlschlag> {
    let eingabe = json!({"inhalt": inhalt, "nachweis": nachweis});
    let o = crate::stelle::fragen(
        ort,
        crate::stelle::KANAL_MENSCH,
        "entwurf.abnehmen",
        &eingabe,
    )
    .map_err(Fehlschlag::Dienst)?;
    antwort_lesen(&o, inhalt)
}

/// The proof of the service for an acceptance: the pseudonym of the measured account and `h1` over the challenge of contract
/// `stelle`, section 17.2. The key lives only in this call.
pub(crate) fn nachweis_bilden(
    ort: Option<&crate::stelle::Nachweisort>,
    konto: &str,
    inhalt: &str,
) -> Result<String, &'static str> {
    let ps = ort
        .and_then(|n| n.konten.get(konto))
        .ok_or(KONTO_OHNE_PERSON)?;
    let schluessel = ort
        .and_then(|n| ::stelle::schluessel_h1(&n.schluessel))
        .ok_or(SCHLUESSEL_FEHLT)?;
    Ok(::stelle::nachweis_h1(
        &schluessel,
        ps,
        &::stelle::herausforderung_abnahme(inhalt),
    ))
}

impl Dienst {
    /// The start of a session `kennung` in `ordner` (points 1, 1a and 2): with the marking on, the state `laeuft` and the sha256
    /// of its files; else nothing is kept. Without a usable state folder the session does not start (`entwurf.zustand_fehlt`).
    pub(crate) fn entwurf_anfang(&mut self, kennung: &str, ordner: &str) -> Result<(), Abgelehnt> {
        let lauf = self.cfg.lauf.as_ref().and_then(|l| l.pflichten.as_deref());
        let (pfad, fehlt_ist_aus) = pflichten_ort(lauf);
        if !schalter(pfad, fehlt_ist_aus) {
            self.entwurf.staende.remove(kennung);
            return Ok(());
        }
        let Some(vorher) = self.entwurf.anfang(kennung) else {
            melden("zustand fehlt");
            return Err(Abgelehnt {
                grund: ZUSTAND_FEHLT.to_owned(),
                code: ZUSTAND_FEHLT.to_owned(),
                text: "Zustand des Entwurfs fehlt".to_owned(),
            });
        };
        let hashes = stand(Path::new(ordner))
            .inspect_err(|grund| melden(grund))
            .ok();
        let neu = Stand {
            hashes,
            abgenommen: BTreeMap::new(),
            vorher: vorher.vorher(),
        };
        self.entwurf.staende.insert(kennung.to_owned(), neu);
        Ok(())
    }
}

/// The state file of a session before its child starts.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Vorher {
    /// There was none: the service wrote `laeuft`.
    Neu,
    /// One was there; it stays, with its reasons.
    Offen(Vec<String>),
}

impl Vorher {
    fn vorher(self) -> Option<Vec<String>> {
        match self {
            Self::Neu => None,
            Self::Offen(g) => Some(g),
        }
    }
}

/// Writes the state file of `kennung` (point 1a); a failure is the line `zustand nicht schreibbar`.
fn akte_schreiben(z: &Path, kennung: &str, zustand: &str, gruende: &[String]) -> bool {
    let geschrieben = zustand::schreiben(z, kennung, &zustand::text(kennung, zustand, gruende));
    if !geschrieben {
        melden("zustand nicht schreibbar");
    }
    geschrieben
}

/// Adds `grund` to `gruende` unless it is there.
fn dazu(gruende: &mut Vec<String>, grund: &str) {
    if !gruende.iter().any(|g| g == grund) {
        gruende.push(grund.to_owned());
    }
}

impl Entwuerfe {
    /// The state of the marking at the start of the service (point 1a): every file of the folder of `lauf.entwurf` is an open
    /// session; one that says `laeuft` comes from a service that ended without the marking and is written as `offen` with the
    /// reason `dienstende`.
    pub(crate) fn laden(ordner: Option<&str>) -> Self {
        let mut e = Self {
            ordner: ordner.map(PathBuf::from),
            ..Self::default()
        };
        let Some(z) = e.ordner.clone() else {
            return e;
        };
        let Some(kennungen) = zustand::kennungen(&z) else {
            melden("zustand nicht lesbar");
            return e;
        };
        for k in kennungen {
            if let zustand::Akte::Da(roh) = zustand::lesen(&z, &k)
                && let Some((true, mut gruende)) = zustand::form(&roh, &k)
            {
                dazu(&mut gruende, DIENSTENDE);
                akte_schreiben(&z, &k, zustand::OFFEN, &gruende);
            }
            e.offen.insert(k);
        }
        e
    }

    /// The field `"entwurf": "offen"` of the entry of `kennung` in the list, while its working folder is open.
    pub(crate) fn listenfeld(&self, kennung: &str, eintrag: &mut Value) {
        if self.offen.contains(kennung) {
            eintrag["entwurf"] = json!(zustand::OFFEN);
        }
    }

    /// The state file of `kennung` before its child starts: `laeuft` when there is none; an earlier one stays open with its
    /// reasons (one that is not of its form with `nicht_lesbar`, one that says `laeuft` with `dienstende`). `None` when the
    /// folder cannot be used.
    fn anfang(&mut self, kennung: &str) -> Option<Vorher> {
        let z = self.ordner.clone()?;
        match zustand::lesen(&z, kennung) {
            zustand::Akte::Fehlt => {
                akte_schreiben(&z, kennung, zustand::LAEUFT, &[]).then_some(Vorher::Neu)
            }
            zustand::Akte::Da(roh) => {
                let gruende = match zustand::form(&roh, kennung) {
                    Some((true, mut g)) => {
                        dazu(&mut g, DIENSTENDE);
                        g
                    }
                    Some((false, g)) => g,
                    None => vec![NICHT_LESBAR.to_owned()],
                };
                self.offen.insert(kennung.to_owned());
                Some(Vorher::Offen(gruende))
            }
            zustand::Akte::Unlesbar => None,
        }
    }

    /// The end of the child of the session `kennung` with the working folder `ordner` (point 3): every new or changed file gets
    /// the marking; then the state file goes, or it says `offen` with every reason. A function of the state alone, so the loop
    /// calls it while it holds the session.
    pub(crate) fn ende(&mut self, kennung: Option<&str>, ordner: Option<&Path>) {
        let Some((kennung, stand)) = kennung.and_then(|k| self.staende.remove_entry(k)) else {
            return;
        };
        let neu = match ordner {
            None => vec![ORDNER],
            Some(o) => {
                markieren(o, stand.hashes.as_ref(), &stand.abgenommen).unwrap_or_else(|f| vec![f])
            }
        };
        let mut gruende = stand.vorher;
        for f in neu {
            melden(&format!("nicht markiert {f}"));
            dazu(gruende.get_or_insert_with(Vec::new), f);
        }
        self.abschliessen(&kennung, gruende);
    }

    /// The state file of `kennung` after the end of its child: without reasons it goes, else it says `offen`. A failure keeps
    /// the session open (fail closed); the file then still says `laeuft`, which the gate refuses as well.
    fn abschliessen(&mut self, kennung: &str, gruende: Option<Vec<String>>) {
        let z = self.ordner.clone().unwrap_or_default();
        match gruende {
            None if zustand::loeschen(&z, kennung) => {
                self.offen.remove(kennung);
                return;
            }
            None => melden("zustand nicht schreibbar"),
            Some(g) => {
                akte_schreiben(&z, kennung, zustand::OFFEN, &g);
            }
        }
        self.offen.insert(kennung.to_owned());
    }

    /// The bytes of the state file of the open session `kennung`, for the acceptance of the whole folder (point 5):
    /// [`ENTWURF_LAEUFT`] while its child runs, [`NICHT_LESBAR`] without a file.
    fn akte(&self, kennung: &str) -> Result<Vec<u8>, &'static str> {
        if self.staende.contains_key(kennung) {
            return Err(ENTWURF_LAEUFT);
        }
        let z = self.ordner.as_deref().ok_or(NICHT_LESBAR)?;
        match zustand::lesen(z, kennung) {
            zustand::Akte::Da(roh) => Ok(roh),
            zustand::Akte::Fehlt | zustand::Akte::Unlesbar => Err(NICHT_LESBAR),
        }
    }

    /// The whole folder of `kennung` is accepted (point 6): the state file goes while it still has the sha256 `inhalt`.
    fn ganz_abgenommen(&mut self, kennung: &str, inhalt: &str) -> Result<(), &'static str> {
        let roh = self.akte(kennung)?;
        if sha256_hex(&roh) != inhalt {
            return Err(INHALT_GEAENDERT);
        }
        let z = self.ordner.clone().unwrap_or_default();
        if !zustand::loeschen(&z, kennung) {
            return Err(NICHT_SCHREIBBAR);
        }
        self.offen.remove(kennung);
        Ok(())
    }
}

impl Dienst {
    /// `Freigabe` or `Abnahme` of viewer `nr`: both go to the point on the local way (DI-E5 point 4).
    pub(crate) fn an_die_stelle(&mut self, art: &str, nr: u64, e: &Map<String, Value>) {
        if art == "Abnahme" {
            self.abnahme_ereignis(nr, e);
        } else {
            self.freigabe_ereignis(nr, e);
        }
    }

    /// `Abnahme` of viewer `nr` (the fields that would name who decides are `feld_verboten` in the loop before, as for every
    /// event): the form, the session and its room, the file (or the state file
    /// of the whole folder) with the sha256 the human saw, the proof; then `entwurf.abnehmen` on the thread of the channel. Every
    /// refusal goes to the sender only.
    pub(crate) fn abnahme_ereignis(&mut self, nr: u64, e: &Map<String, Value>) {
        if let Err(grund) = self.abnahme_pruefen(nr, e) {
            self.ablehnen(nr, &json!({"grund": grund}));
        }
    }

    fn abnahme_pruefen(&mut self, nr: u64, e: &Map<String, Value>) -> Result<(), &'static str> {
        let (sitzung, pfad, inhalt) = form(e)?;
        let k = self.finde(&sitzung).ok_or(SITZUNG_UNBEKANNT)?;
        if !self.im_raum(nr, k) {
            return Err(FREMDER_KUNDENRAUM);
        }
        let daten = if pfad == GANZ {
            self.entwurf.akte(&sitzung)?
        } else {
            if self.entwurf.offen.contains(&sitzung) {
                return Err(ENTWURF_OFFEN);
            }
            let ordner = self.sitzungen[k]
                .arbeitsordner
                .clone()
                .ok_or(NICHT_LESBAR)?;
            lesen(&ordner, &pfad)?
        };
        if sha256_hex(&daten) != inhalt {
            return Err(INHALT_GEAENDERT);
        }
        let schluessel = (inhalt.clone(), pfad.clone());
        if self.entwurf.wartend.contains_key(&schluessel) {
            return Err(ABNAHME_OFFEN);
        }
        let Some(faden) = &self.stelle else {
            return Err(NICHT_ERREICHBAR);
        };
        let konto = self.konto_von(nr).ok_or(KONTO_OHNE_PERSON)?;
        // `"konten": "eigenes"` (Nachtrag 19.12.2026), as in `freigabe_lokal`
        let eigenes_konto = crate::arbeitskopie::eigenes_konto()
            .and_then(|k| crate::firmenvorgabe::kennung_von(&k));
        let ort = self.cfg.lauf.as_ref().and_then(|l| l.stelle.as_ref());
        let ort_nachweis = crate::stelle::nachweis_fuer(
            faden.nachweis.as_ref(),
            &konto,
            eigenes_konto.as_deref(),
            || crate::stelle::pseudonym(ort?, &konto),
        );
        let nachweis = nachweis_bilden(ort_nachweis.as_ref(), &konto, &inhalt)?;
        if !faden.auftrag(Auftrag::Abnehmen {
            inhalt,
            pfad: pfad.clone(),
            nachweis,
        }) {
            return Err(NICHT_ERREICHBAR);
        }
        self.entwurf
            .wartend
            .insert(schluessel, Wartend { nr, sitzung, pfad });
        Ok(())
    }

    /// The answer of the point to an acceptance: on `abgenommen` the marking goes (or, for the whole folder, the state file),
    /// while the file still has the sha256; then `Abgenommen` to the sender. A failure is the refusal to the sender, with
    /// `"abgenommen": true` once the point has written the line. An answer without a waiting acceptance is dropped.
    pub(crate) fn abgenommen(
        &mut self,
        inhalt: &str,
        pfad: &str,
        ergebnis: Result<(), Fehlschlag>,
    ) {
        let Some(w) = self
            .entwurf
            .wartend
            .remove(&(inhalt.to_owned(), pfad.to_owned()))
        else {
            return;
        };
        if let Err(f) = ergebnis {
            return self.ablehnen(w.nr, &crate::stelle::ablehnung(&f));
        }
        let entfernt = if w.pfad == GANZ {
            let r = self.entwurf.ganz_abgenommen(&w.sitzung, inhalt);
            // the field `entwurf` of the list goes with the state file
            self.liste_senden();
            r
        } else {
            let ordner = self
                .finde(&w.sitzung)
                .and_then(|k| self.sitzungen[k].arbeitsordner.clone());
            ordner
                .ok_or(NICHT_LESBAR)
                .and_then(|o| entmarkieren(&o, &w.pfad, inhalt))
                .map(|neu| {
                    // point 3: while the child runs, exactly this content stays without the marking at its end
                    if let Some(s) = self.entwurf.staende.get_mut(&w.sitzung) {
                        s.abgenommen.insert(w.pfad.clone(), neu);
                    }
                })
        };
        match entfernt {
            Ok(()) => {
                let m = json!({"t": self.jetzt(), "art": "Abgenommen", "sitzung": w.sitzung, "pfad": w.pfad, "inhalt": inhalt});
                self.nachricht_an(w.nr, &m, None);
            }
            // the line is written: the acceptance stands, only the marking could not go
            Err(grund) => self.ablehnen(w.nr, &json!({"grund": grund, "abgenommen": true})),
        }
    }
}

/// The text of a file with the marking (`abgenommen` false) or without it (`abgenommen` true); `None` when nothing changes.
/// [`KEIN_TEXT`] for bytes that are not UTF-8.
#[cfg_attr(
    not(unix),
    allow(
        dead_code,
        reason = "used by the marking of the file system, which exists only under Unix"
    )
)]
pub(crate) fn neuer_text(daten: &[u8], abgenommen: bool) -> Result<Option<String>, &'static str> {
    let text = std::str::from_utf8(daten).map_err(|_| KEIN_TEXT)?;
    let neu = markiere(true, abgenommen, text);
    Ok((neu != text).then_some(neu))
}

#[cfg(unix)]
mod fs {
    //! The file system part under Unix: only descriptors, never a path put together from text.

    use std::collections::BTreeMap;
    use std::ffi::{CStr, CString};
    use std::io::{Read, Write};
    use std::os::fd::{AsFd, BorrowedFd, OwnedFd};
    use std::path::Path;
    use std::sync::atomic::{AtomicU64, Ordering};

    use exporttor::kennzeichnung::{MARKE, erste_zeile_ist_marke, ort_von};
    use formate::kette::sha256_hex;
    use rustix::fs::{
        AtFlags, CWD, Dir, FileType, Mode, OFlags, Stat, fstat, fsync, openat, renameat, statat,
        unlinkat,
    };

    use super::{
        GIT, GRENZE, INHALT_GEAENDERT, KEIN_TEXT, MARKE_BLEIBT, NAME, NICHT_LESBAR,
        NICHT_SCHREIBBAR, neuer_text, zu_markieren,
    };
    use crate::arbeitsordner::GRENZEN;
    use crate::loeschen::ORDNER_OFFEN;

    const DATEI_OFFEN: OFlags = OFlags::RDONLY
        .union(OFlags::NOFOLLOW)
        .union(OFlags::NONBLOCK)
        .union(OFlags::CLOEXEC);
    const NEU_OFFEN: OFlags = OFlags::WRONLY
        .union(OFlags::CREATE)
        .union(OFlags::EXCL)
        .union(OFlags::NOFOLLOW)
        .union(OFlags::CLOEXEC);

    /// The counter of the side files of this process.
    static ZAEHLER: AtomicU64 = AtomicU64::new(0);

    /// The most bytes of a file that is read: the limit of a file plus the marking with its line end, so a file at the limit
    /// can still be accepted after it got the marking (point 5). Only a file without the marking is held to the limit itself.
    pub(super) const LESE_MAX: usize = GRENZEN.datei_bytes + MARKE.len() + 1;

    /// One file of the walk: its folder, its name, its path, its bytes (or why they could not be read) and its rights.
    struct Fund<'a> {
        dir: BorrowedFd<'a>,
        name: &'a CStr,
        pfad: &'a str,
        daten: Result<Vec<u8>, &'static str>,
        rechte: Mode,
    }

    /// The walk below a working folder with the limits of the service: counts the files of the two kinds and their bytes, and
    /// keeps the reason of every entry it could not look at (point 3: no silent skip).
    struct Gang {
        dateien: usize,
        bytes: usize,
        gruende: Vec<&'static str>,
    }

    impl Gang {
        fn neu() -> Self {
            Self {
                dateien: 0,
                bytes: 0,
                gruende: Vec::new(),
            }
        }

        /// Every file of doku or quelltext below `dir`, depth first in byte order of the names; `besuch` gets each one.
        fn ordner(
            &mut self,
            dir: BorrowedFd<'_>,
            vorn: &str,
            tiefe: usize,
            besuch: &mut dyn FnMut(Fund<'_>),
        ) {
            let namen = match namen_lesen(dir) {
                Ok(n) => n,
                Err(grund) => {
                    self.gruende.push(grund);
                    return;
                }
            };
            for name in namen {
                // the kind of an entry with such a name is not known
                let Ok(text) = name.to_str() else {
                    self.gruende.push(NAME);
                    continue;
                };
                let pfad = if vorn.is_empty() {
                    text.to_owned()
                } else {
                    format!("{vorn}/{text}")
                };
                let Ok(st) = statat(dir, &name, AtFlags::SYMLINK_NOFOLLOW) else {
                    self.gruende.push(NICHT_LESBAR);
                    continue;
                };
                match FileType::from_raw_mode(st.st_mode) {
                    FileType::Directory if text != GIT => {
                        if tiefe >= GRENZEN.tiefe {
                            self.gruende.push(GRENZE);
                            continue;
                        }
                        let sub = openat(dir, &name, ORDNER_OFFEN, Mode::empty())
                            .ok()
                            .filter(|sub| fstat(sub).is_ok_and(|s| gleich(&s, &st)));
                        match sub {
                            Some(sub) => self.ordner(sub.as_fd(), &pfad, tiefe + 1, besuch),
                            None => self.gruende.push(NICHT_LESBAR),
                        }
                    }
                    FileType::RegularFile if ort_von(&pfad).is_some() => {
                        if self.dateien >= GRENZEN.dateien || self.bytes >= GRENZEN.gesamt_bytes {
                            self.gruende.push(GRENZE);
                            continue;
                        }
                        self.dateien += 1;
                        let daten = datei_lesen(dir, &name, &st);
                        self.bytes += daten.as_ref().map_or(0, Vec::len);
                        besuch(Fund {
                            dir,
                            name: &name,
                            pfad: &pfad,
                            daten,
                            rechte: rechte_von(&st),
                        });
                    }
                    // links, FIFOs, sockets, devices and `.git`: no result, never opened, never followed
                    _ => {}
                }
            }
        }
    }

    /// At most `GRENZEN.eintraege` names in byte order without `.` and `..`; [`NICHT_LESBAR`] when the folder cannot be
    /// listed, [`GRENZE`] when it has more.
    fn namen_lesen(dir: BorrowedFd<'_>) -> Result<Vec<CString>, &'static str> {
        let mut namen = Vec::new();
        for e in Dir::read_from(dir).map_err(|_| NICHT_LESBAR)? {
            let name = e.map_err(|_| NICHT_LESBAR)?.file_name().to_owned();
            if matches!(name.to_bytes(), b"." | b"..") {
                continue;
            }
            if namen.len() >= GRENZEN.eintraege {
                return Err(GRENZE);
            }
            namen.push(name);
        }
        namen.sort();
        Ok(namen)
    }

    /// The rights of a file for its replacement: read, write and execute of owner, group and others; nothing else.
    fn rechte_von(st: &Stat) -> Mode {
        Mode::from_raw_mode(st.st_mode & 0o777)
    }

    fn gleich(a: &Stat, b: &Stat) -> bool {
        (a.st_dev, a.st_ino) == (b.st_dev, b.st_ino)
    }

    /// The bytes of a regular file that is the entry `statat` saw, at most [`LESE_MAX`]. A second hard link does not matter: the
    /// file is only ever replaced through a side file, which breaks the link for this name (point 3).
    pub(super) fn datei_lesen(
        dir: BorrowedFd<'_>,
        name: &CStr,
        st: &Stat,
    ) -> Result<Vec<u8>, &'static str> {
        let fd = openat(dir, name, DATEI_OFFEN, Mode::empty()).map_err(|_| NICHT_LESBAR)?;
        let st2 = fstat(&fd).map_err(|_| NICHT_LESBAR)?;
        if FileType::from_raw_mode(st2.st_mode) != FileType::RegularFile || !gleich(&st2, st) {
            return Err(NICHT_LESBAR);
        }
        let mut daten = Vec::new();
        let grenze = u64::try_from(LESE_MAX).unwrap_or(u64::MAX) + 1;
        std::fs::File::from(fd)
            .take(grenze)
            .read_to_end(&mut daten)
            .map_err(|_| NICHT_LESBAR)?;
        if daten.len() > LESE_MAX {
            return Err(GRENZE);
        }
        Ok(daten)
    }

    /// The sha256 of every file of the two kinds below `wurzel`; [`GRENZE`] above the limits.
    pub(super) fn stand(wurzel: &Path) -> Result<BTreeMap<String, String>, &'static str> {
        let dir = openat(CWD, wurzel, ORDNER_OFFEN, Mode::empty()).map_err(|_| NICHT_LESBAR)?;
        let mut hashes = BTreeMap::new();
        let mut gang = Gang::neu();
        // an unreadable file has no hash: at the end it counts as new
        gang.ordner(dir.as_fd(), "", 0, &mut |f| {
            if let Ok(daten) = &f.daten {
                hashes.insert(f.pfad.to_owned(), sha256_hex(daten));
            }
        });
        // the other reasons need no start: such a file has no hash and counts as new, and the end names it again
        if gang.gruende.contains(&GRENZE) {
            return Err(GRENZE);
        }
        Ok(hashes)
    }

    /// Puts the marking into every new or changed file below `wurzel`, except a file with exactly the content a human accepted
    /// (`abgenommen`). The reasons of the files that stayed without it, then the reasons of the walk; `Err` when the folder does
    /// not open.
    pub(super) fn markieren(
        wurzel: &Path,
        start: Option<&BTreeMap<String, String>>,
        abgenommen: &BTreeMap<String, String>,
    ) -> Result<Vec<&'static str>, &'static str> {
        let dir = openat(CWD, wurzel, ORDNER_OFFEN, Mode::empty()).map_err(|_| NICHT_LESBAR)?;
        let mut fehler = Vec::new();
        let mut gang = Gang::neu();
        gang.ordner(dir.as_fd(), "", 0, &mut |f| {
            let ergebnis = f.daten.and_then(|daten| {
                let hash = sha256_hex(&daten);
                if !zu_markieren(start, f.pfad, &hash) || abgenommen.get(f.pfad) == Some(&hash) {
                    return Ok(());
                }
                match neuer_text(&daten, false)? {
                    // a file without the marking is held to the limit of a file
                    Some(_) if daten.len() > GRENZEN.datei_bytes => Err(GRENZE),
                    Some(neu) => ersetzen(f.dir, f.name, &daten, neu.as_bytes(), f.rechte),
                    None => Ok(()),
                }
            });
            if let Err(grund) = ergebnis {
                fehler.push(grund);
            }
        });
        fehler.extend(gang.gruende);
        Ok(fehler)
    }

    /// Opens the folder of `pfad` below `wurzel` member by member and the name of the file.
    fn oeffnen(wurzel: &Path, pfad: &str) -> Result<(OwnedFd, CString), &'static str> {
        let mut dir = openat(CWD, wurzel, ORDNER_OFFEN, Mode::empty()).map_err(|_| NICHT_LESBAR)?;
        let glieder: Vec<&str> = pfad.split('/').collect();
        let (datei, ordner) = glieder.split_last().ok_or(NICHT_LESBAR)?;
        for glied in ordner {
            let name = CString::new(*glied).map_err(|_| NICHT_LESBAR)?;
            dir = openat(dir.as_fd(), &name, ORDNER_OFFEN, Mode::empty())
                .map_err(|_| NICHT_LESBAR)?;
        }
        Ok((dir, CString::new(*datei).map_err(|_| NICHT_LESBAR)?))
    }

    /// The bytes of the file `pfad` below `wurzel` (checked by [`super::pfad_gut`] before).
    pub(super) fn lesen(wurzel: &Path, pfad: &str) -> Result<Vec<u8>, &'static str> {
        let (dir, name) = oeffnen(wurzel, pfad)?;
        let st = statat(dir.as_fd(), &name, AtFlags::SYMLINK_NOFOLLOW).map_err(|_| NICHT_LESBAR)?;
        datei_lesen(dir.as_fd(), &name, &st)
    }

    /// Takes the marking out of the file `pfad` while it still has the sha256 `inhalt`; the sha256 of the content after it.
    /// [`MARKE_BLEIBT`] when the first line is still a marking that stage 17 of the gate sees (point 6).
    pub(super) fn entmarkieren(
        wurzel: &Path,
        pfad: &str,
        inhalt: &str,
    ) -> Result<String, &'static str> {
        let (dir, name) = oeffnen(wurzel, pfad)?;
        let st = statat(dir.as_fd(), &name, AtFlags::SYMLINK_NOFOLLOW).map_err(|_| NICHT_LESBAR)?;
        let daten = datei_lesen(dir.as_fd(), &name, &st)?;
        if sha256_hex(&daten) != inhalt {
            return Err(INHALT_GEAENDERT);
        }
        let neu = match neuer_text(&daten, true)? {
            Some(neu) => {
                ersetzen(dir.as_fd(), &name, &daten, neu.as_bytes(), rechte_von(&st))?;
                neu
            }
            None => String::from_utf8(daten).map_err(|_| KEIN_TEXT)?,
        };
        if erste_zeile_ist_marke(&neu) {
            return Err(MARKE_BLEIBT);
        }
        Ok(sha256_hex(neu.as_bytes()))
    }

    /// The steps of [`ersetzen`] after the side file `seite` (open as `fd`) is made: write, `fsync`, the check of `alt`, `renameat`.
    fn umbenennen(
        dir: BorrowedFd<'_>,
        fd: OwnedFd,
        seite: &CStr,
        name: &CStr,
        alt: &[u8],
        neu: &[u8],
    ) -> Result<(), &'static str> {
        let mut datei = std::fs::File::from(fd);
        datei.write_all(neu).map_err(|_| NICHT_SCHREIBBAR)?;
        fsync(&datei).map_err(|_| NICHT_SCHREIBBAR)?;
        let st = statat(dir, name, AtFlags::SYMLINK_NOFOLLOW).map_err(|_| NICHT_LESBAR)?;
        if sha256_hex(&datei_lesen(dir, name, &st)?) != sha256_hex(alt) {
            return Err(INHALT_GEAENDERT);
        }
        renameat(dir, seite, dir, name).map_err(|_| NICHT_SCHREIBBAR)
    }

    /// Replaces the file `name` of `dir` whose bytes were `alt` by `neu`: a side file made exclusively with the mode of the file,
    /// `fsync`, a check that the file still has the sha256 of `alt`, `renameat`, and a check that it now has the sha256 of `neu`.
    /// A failed step removes the side file.
    fn ersetzen(
        dir: BorrowedFd<'_>,
        name: &CStr,
        alt: &[u8],
        neu: &[u8],
        rechte: Mode,
    ) -> Result<(), &'static str> {
        let n = ZAEHLER.fetch_add(1, Ordering::Relaxed);
        let seite = CString::new(format!(".wb-entwurf-{}-{n}", std::process::id()))
            .map_err(|_| NICHT_SCHREIBBAR)?;
        let fd = openat(dir, &seite, NEU_OFFEN, rechte).map_err(|_| NICHT_SCHREIBBAR)?;
        if let Err(grund) = umbenennen(dir, fd, &seite, name, alt, neu) {
            let _ = unlinkat(dir, &seite, AtFlags::empty());
            return Err(grund);
        }
        let st = statat(dir, name, AtFlags::SYMLINK_NOFOLLOW).map_err(|_| NICHT_LESBAR)?;
        if sha256_hex(&datei_lesen(dir, name, &st)?) != sha256_hex(neu) {
            return Err(INHALT_GEAENDERT);
        }
        let _ = fsync(dir);
        Ok(())
    }
}

// The four steps of the file system for the rest of the module. Under other systems than Unix each one is [`PLATTFORM`]; that
// branch stands in the same function, so there is no function of its own that the Linux gate never compiles (its mutants
// would survive).

/// The sha256 of every file of the two kinds below `wurzel`, see `fs::stand`.
fn stand(wurzel: &Path) -> Result<BTreeMap<String, String>, &'static str> {
    #[cfg(unix)]
    {
        fs::stand(wurzel)
    }
    #[cfg(not(unix))]
    {
        let _ = wurzel;
        Err(PLATTFORM)
    }
}

/// The marking of every new or changed file below `wurzel`, see `fs::markieren`.
fn markieren(
    wurzel: &Path,
    start: Option<&BTreeMap<String, String>>,
    abgenommen: &BTreeMap<String, String>,
) -> Result<Vec<&'static str>, &'static str> {
    #[cfg(unix)]
    {
        fs::markieren(wurzel, start, abgenommen)
    }
    #[cfg(not(unix))]
    {
        let _ = (wurzel, start, abgenommen);
        Err(PLATTFORM)
    }
}

/// The bytes of the file `pfad` below `wurzel`, see `fs::lesen`.
fn lesen(wurzel: &Path, pfad: &str) -> Result<Vec<u8>, &'static str> {
    #[cfg(unix)]
    {
        fs::lesen(wurzel, pfad)
    }
    #[cfg(not(unix))]
    {
        let _ = (wurzel, pfad);
        Err(PLATTFORM)
    }
}

/// The removal of the marking from `pfad` while it has the sha256 `inhalt`, see `fs::entmarkieren`.
fn entmarkieren(wurzel: &Path, pfad: &str, inhalt: &str) -> Result<String, &'static str> {
    #[cfg(unix)]
    {
        fs::entmarkieren(wurzel, pfad, inhalt)
    }
    #[cfg(not(unix))]
    {
        let _ = (wurzel, pfad, inhalt);
        Err(PLATTFORM)
    }
}

#[cfg(test)]
mod tests;
