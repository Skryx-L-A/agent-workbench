//! The draft marking in operation (A78; contract `export-tor`, section 10.3; contract `dienst`, "Nachtrag 08.12.2026:
//! Entwurfsmarkierung"). With the duty `entwurfsmarkierung` on, every result of an agent carries the first line
//! `Entwurf, KI-unterstützt` until a human accepts it; the acceptance goes through the point (`entwurf.abnehmen`, contract
//! `stelle`, section 17), which writes the line `entwurf.abgenommen`.
//!
//! - At the start of a session ([`Dienst::entwurf_anfang`]) the service reads the switch from the duty file (`lauf.pflichten`)
//!   and keeps the sha256 of every file of the working folder that `exporttor::kennzeichnung::ort_von` names doku or quelltext.
//!   Only in memory, never in a file of the working folder.
//! - At the end of its child ([`Entwuerfe::ende`], `Kindende`, before the clean-up) every such file that is new or changed
//!   since the start gets the marking (`exporttor::kennzeichnung::markiere`). Every end of a child goes there: the end by itself,
//!   `Beenden` and every other state that ends the harness.
//! - `Abnahme` of a viewer ([`Dienst::abnahme_ereignis`]) reads the file, checks that it still has the sha256 the human saw,
//!   builds the proof of the service and asks the point. Only after the answer `abgenommen` the marking goes, and only while the
//!   file still has that sha256 ([`Dienst::abgenommen`]).
//!
//! SECURITY, fail closed: a working folder above the limits of [`crate::arbeitsordner::GRENZEN`] marks every file of the two
//! kinds at the end; a duty file that is named but not valid switches the marking on. Every failure writes one fixed line
//! `wb-dienst: entwurf …` to stderr, never a path and never a content. The folder is read and written only through descriptors
//! (`O_NOFOLLOW`, every member relative to the folder opened before); a file is replaced through a side file in the same folder
//! and `renameat`, with the sha256 checked before and after. The service never calls `git` in the working folder: its
//! configuration belongs to the agent. The folder `.git` is no result and is not entered.
//! Under other systems than Unix there is no marking yet: the end writes `wb-dienst: entwurf nicht markiert plattform`
//! (contract `dienst`, OPEN of the Nachtrag).

use std::collections::BTreeMap;
use std::io::Write as _;
use std::path::Path;

use exporttor::kennzeichnung::{markiere, ort_von};
use formate::kette::sha256_hex;
use serde_json::{Map, Value, json};

use super::Dienst;
use crate::stelle::{Auftrag, Fehlschlag, KONTO_OHNE_PERSON, NICHT_ERREICHBAR, SCHLUESSEL_FEHLT};

/// The largest duty file that is read (the limit of the gate for the same file).
const PFLICHTEN_MAX: u64 = 1_048_576;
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

/// What the service keeps of one session.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Stand {
    /// The sha256 of each file at the start by its path below the working folder; `None` when the folder was above the limits or
    /// not readable (then every file counts as new).
    hashes: Option<BTreeMap<String, String>>,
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
}

/// One fixed line on stderr: `wb-dienst: entwurf <text>`. Never a path, never a content.
fn melden(text: &str) {
    let _ = writeln!(std::io::stderr(), "wb-dienst: entwurf {text}");
}

/// The switch of A78 from the duty file: no file named is off (default of A78); a named file that cannot be read or is not
/// valid is on (fail closed) with the line `pflichten ungueltig`.
pub(crate) fn schalter(pflichten: Option<&str>) -> bool {
    let Some(pfad) = pflichten else {
        return false;
    };
    // a file above the limit is not read; one that grows after the check is cut at the limit and is then no valid file
    let gelesen = std::fs::File::open(pfad).and_then(|f| {
        if f.metadata()?.len() > PFLICHTEN_MAX {
            return Err(std::io::Error::other("zu gross"));
        }
        let mut roh = Vec::new();
        std::io::Read::read_to_end(&mut std::io::Read::take(f, PFLICHTEN_MAX), &mut roh)
            .map(|_| roh)
    });
    let Some(p) = gelesen
        .ok()
        .and_then(|roh| exporttor::pflichten::Pflichten::laden(&roh).ok())
    else {
        melden("pflichten ungueltig");
        return true;
    };
    p.entwurfsmarkierung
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

/// The form of `Abnahme`: exactly `art`, `sitzung`, `pfad` and `inhalt` (sha256, 64 lower-case hex digits).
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
    if !pfad_gut(pfad) {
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
    /// The start of a session `kennung` in `ordner`: with the marking on, the sha256 of its files; else nothing is kept.
    pub(crate) fn entwurf_anfang(&mut self, kennung: &str, ordner: &str) {
        let pflichten = self.cfg.lauf.as_ref().and_then(|l| l.pflichten.as_deref());
        if !schalter(pflichten) {
            self.entwurf.staende.remove(kennung);
            return;
        }
        let hashes = stand(Path::new(ordner))
            .inspect_err(|grund| melden(grund))
            .ok();
        self.entwurf
            .staende
            .insert(kennung.to_owned(), Stand { hashes });
    }
}

impl Entwuerfe {
    /// The end of the child of the session `kennung` with the working folder `ordner`: every new or changed file gets the marking.
    /// A function of the state alone, so the loop calls it while it holds the session.
    pub(crate) fn ende(&mut self, kennung: Option<&str>, ordner: Option<&Path>) {
        let Some(stand) = kennung.and_then(|k| self.staende.remove(k)) else {
            return;
        };
        let Some(ordner) = ordner else {
            return melden("nicht markiert ordner");
        };
        match markieren(ordner, stand.hashes.as_ref()) {
            Ok(fehler) => {
                for f in fehler {
                    melden(&format!("nicht markiert {f}"));
                }
            }
            Err(f) => melden(&format!("nicht markiert {f}")),
        }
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

    /// `Abnahme` of viewer `nr`: the form, the session and its room, the file with the sha256 the human saw, the proof; then
    /// `entwurf.abnehmen` on the thread of the channel. Every refusal goes to the sender only.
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
        let ordner = self.sitzungen[k]
            .arbeitsordner
            .clone()
            .ok_or(NICHT_LESBAR)?;
        let daten = lesen(&ordner, &pfad)?;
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
        let nachweis = nachweis_bilden(faden.nachweis.as_ref(), &konto, &inhalt)?;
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

    /// The answer of the point to an acceptance: on `abgenommen` the marking goes, while the file still has the sha256; then
    /// `Abgenommen` to the sender. A failure is the refusal to the sender. An answer without a waiting acceptance is dropped.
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
        let ordner = self
            .finde(&w.sitzung)
            .and_then(|k| self.sitzungen[k].arbeitsordner.clone());
        let entfernt = ordner
            .ok_or(NICHT_LESBAR)
            .and_then(|o| entmarkieren(&o, &w.pfad, inhalt));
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

    use exporttor::kennzeichnung::ort_von;
    use formate::kette::sha256_hex;
    use rustix::fs::{
        AtFlags, CWD, Dir, FileType, Mode, OFlags, Stat, fstat, fsync, openat, renameat, statat,
        unlinkat,
    };

    use super::{
        GIT, GRENZE, INHALT_GEAENDERT, NICHT_LESBAR, NICHT_SCHREIBBAR, neuer_text, zu_markieren,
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

    /// One file of the walk: its folder, its name, its path, its bytes (or why they could not be read) and its rights.
    struct Fund<'a> {
        dir: BorrowedFd<'a>,
        name: &'a CStr,
        pfad: &'a str,
        daten: Result<Vec<u8>, &'static str>,
        rechte: Mode,
    }

    /// The walk below a working folder with the limits of the service: counts the files of the two kinds and their bytes.
    struct Gang {
        dateien: usize,
        bytes: usize,
        grenze: bool,
    }

    impl Gang {
        fn neu() -> Self {
            Self {
                dateien: 0,
                bytes: 0,
                grenze: false,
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
            let Some(namen) = namen_lesen(dir) else {
                self.grenze = true;
                return;
            };
            for name in namen {
                let Ok(text) = name.to_str() else {
                    continue;
                };
                let pfad = if vorn.is_empty() {
                    text.to_owned()
                } else {
                    format!("{vorn}/{text}")
                };
                let Ok(st) = statat(dir, &name, AtFlags::SYMLINK_NOFOLLOW) else {
                    continue;
                };
                match FileType::from_raw_mode(st.st_mode) {
                    FileType::Directory if text != GIT => {
                        if tiefe >= GRENZEN.tiefe {
                            self.grenze = true;
                            continue;
                        }
                        let Ok(sub) = openat(dir, &name, ORDNER_OFFEN, Mode::empty()) else {
                            continue;
                        };
                        if fstat(&sub).is_ok_and(|s| gleich(&s, &st)) {
                            self.ordner(sub.as_fd(), &pfad, tiefe + 1, besuch);
                        }
                    }
                    FileType::RegularFile if ort_von(&pfad).is_some() => {
                        if self.dateien >= GRENZEN.dateien || self.bytes >= GRENZEN.gesamt_bytes {
                            self.grenze = true;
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

    /// At most `GRENZEN.eintraege` names in byte order without `.` and `..`; `None` when the folder cannot be listed or has more.
    fn namen_lesen(dir: BorrowedFd<'_>) -> Option<Vec<CString>> {
        let mut namen = Vec::new();
        for e in Dir::read_from(dir).ok()? {
            let name = e.ok()?.file_name().to_owned();
            if matches!(name.to_bytes(), b"." | b"..") {
                continue;
            }
            if namen.len() >= GRENZEN.eintraege {
                return None;
            }
            namen.push(name);
        }
        namen.sort();
        Some(namen)
    }

    /// The rights of a file for its replacement: read, write and execute of owner, group and others; nothing else.
    fn rechte_von(st: &Stat) -> Mode {
        Mode::from_raw_mode(st.st_mode & 0o777)
    }

    fn gleich(a: &Stat, b: &Stat) -> bool {
        (a.st_dev, a.st_ino) == (b.st_dev, b.st_ino)
    }

    /// The bytes of a regular file with one link that is the entry `statat` saw, at most `GRENZEN.datei_bytes`.
    pub(super) fn datei_lesen(
        dir: BorrowedFd<'_>,
        name: &CStr,
        st: &Stat,
    ) -> Result<Vec<u8>, &'static str> {
        let fd = openat(dir, name, DATEI_OFFEN, Mode::empty()).map_err(|_| NICHT_LESBAR)?;
        let st2 = fstat(&fd).map_err(|_| NICHT_LESBAR)?;
        if FileType::from_raw_mode(st2.st_mode) != FileType::RegularFile
            || st2.st_nlink != 1
            || !gleich(&st2, st)
        {
            return Err(NICHT_LESBAR);
        }
        let mut daten = Vec::new();
        let grenze = u64::try_from(GRENZEN.datei_bytes).unwrap_or(u64::MAX) + 1;
        std::fs::File::from(fd)
            .take(grenze)
            .read_to_end(&mut daten)
            .map_err(|_| NICHT_LESBAR)?;
        if daten.len() > GRENZEN.datei_bytes {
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
        if gang.grenze {
            return Err(GRENZE);
        }
        Ok(hashes)
    }

    /// Puts the marking into every new or changed file below `wurzel`. The reasons of the files that stayed without it, and
    /// [`GRENZE`] once when a limit cut the walk; `Err` when the folder does not open.
    pub(super) fn markieren(
        wurzel: &Path,
        start: Option<&BTreeMap<String, String>>,
    ) -> Result<Vec<&'static str>, &'static str> {
        let dir = openat(CWD, wurzel, ORDNER_OFFEN, Mode::empty()).map_err(|_| NICHT_LESBAR)?;
        let mut fehler = Vec::new();
        let mut gang = Gang::neu();
        gang.ordner(dir.as_fd(), "", 0, &mut |f| {
            let ergebnis = f.daten.and_then(|daten| {
                if !zu_markieren(start, f.pfad, &sha256_hex(&daten)) {
                    return Ok(());
                }
                match neuer_text(&daten, false)? {
                    Some(neu) => ersetzen(f.dir, f.name, &daten, neu.as_bytes(), f.rechte),
                    None => Ok(()),
                }
            });
            if let Err(grund) = ergebnis {
                fehler.push(grund);
            }
        });
        if gang.grenze {
            fehler.push(GRENZE);
        }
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

    /// Takes the marking out of the file `pfad` while it still has the sha256 `inhalt`.
    pub(super) fn entmarkieren(
        wurzel: &Path,
        pfad: &str,
        inhalt: &str,
    ) -> Result<(), &'static str> {
        let (dir, name) = oeffnen(wurzel, pfad)?;
        let st = statat(dir.as_fd(), &name, AtFlags::SYMLINK_NOFOLLOW).map_err(|_| NICHT_LESBAR)?;
        let daten = datei_lesen(dir.as_fd(), &name, &st)?;
        if sha256_hex(&daten) != inhalt {
            return Err(INHALT_GEAENDERT);
        }
        match neuer_text(&daten, true)? {
            Some(neu) => ersetzen(dir.as_fd(), &name, &daten, neu.as_bytes(), rechte_von(&st)),
            None => Ok(()),
        }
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
) -> Result<Vec<&'static str>, &'static str> {
    #[cfg(unix)]
    {
        fs::markieren(wurzel, start)
    }
    #[cfg(not(unix))]
    {
        let _ = (wurzel, start);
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
fn entmarkieren(wurzel: &Path, pfad: &str, inhalt: &str) -> Result<(), &'static str> {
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
