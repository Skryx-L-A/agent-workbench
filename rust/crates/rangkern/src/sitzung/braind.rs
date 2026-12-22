//! The service mode of `rangkern sitzung` for the brain service `braind` (addendum "Anfrage des Dienstes" to contract 4,
//! `rust/spec/such-socket/dienst/README.md`): the corpus of one stage (section 3), the measurement of the peer (section 4) and
//! the fields of the answer to the peer `braind` (section 6).
//!
//! The gate of contract 4 (`super::tor`) stays as it is. The corpus acts before it: a note of another customer is not in the
//! list, not in a reference, not in `gesperrt` and gets no log line. The fields `klasse`, `kunde` and `space` go only to the
//! peer that started the process; every other peer gets the answer of contract 4 over the same corpus, byte for byte.
//!
//! The rules are pure functions, so their tests run on any machine. Only the measurement of the peer calls the system: under
//! Linux `SO_PEERCRED`, under macOS `getpeereid` and `LOCAL_PEERPID`, both behind safe interfaces (this crate forbids
//! `unsafe`). Under Windows the service mode is a usage error (section 6), so the measurement exists for Unix alone.

use std::collections::HashMap;

use serde_json::{Map, Value, json};

use super::tor::Paar;
use crate::cli::hit_json;
use crate::hit::SearchHit;
use crate::notes::{NoteRec, Raw};
use crate::vault::Manifest;

/// Whether a note with the field `kunde` belongs to the corpus of the customer `korpus` (section 3). Without a customer only
/// a note without one (the field missing or `null`) belongs to it. With the customer `K` a note belongs to it when its field
/// is missing, `null` or exactly the text `K`; an empty text, a number and another customer do not.
#[must_use]
pub fn im_korpus(korpus: Option<&str>, kunde: &Raw) -> bool {
    match kunde {
        Raw::Missing | Raw::Null => true,
        Raw::Text(text) => korpus == Some(text.as_str()),
        Raw::Other => false,
    }
}

/// The decision about a peer (section 4): it is `braind` when the measurement worked, its pid is the parent pid of this
/// process at the time of the measurement, its (e)uid is the own euid, and the parent is not pid 1. `gemessen` is the pid and
/// the (e)uid of the peer, `None` when the measurement failed; `eltern` is `getppid()`, `None` when it is no pid.
#[must_use]
pub fn ist_braind(gemessen: Option<(i32, u32)>, eltern: Option<i32>, eigene_euid: u32) -> bool {
    match (gemessen, eltern) {
        (Some((pid, euid)), Some(eltern)) => eltern != 1 && pid == eltern && euid == eigene_euid,
        _ => false,
    }
}

/// The service mode of a process: the customer of its corpus and the class of a note without one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Dienst {
    /// The customer of the corpus (`--kunde`), none for a stage without customer data; the same as the customer of the
    /// session, whose [`Korpus`] filters the list.
    pub kunde: Option<String>,
    /// The `vorgabestufe` of the settings: the field `klasse` of a note without a class.
    pub vorgabestufe: String,
}

/// The corpus of a session (contract 4, "Kunde der Sitzung", addendum of 18.12.2026) and of a stage of `braind` (section 3):
/// the notes without a customer and, with the customer `kunde`, the notes of that customer. It acts before the gate, so a
/// note of another customer is in no list, no `gesperrt`, no reference and no log line.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Korpus<'k> {
    /// The customer of the session (`--kunde`), none for a session without a customer.
    pub kunde: Option<&'k str>,
}

impl Korpus<'_> {
    /// Whether the note at `rel` belongs to the corpus. A path that is not in the index is kept: the gate blocks it as
    /// contract 4 does (a note that vanished since the list was made).
    fn behalten(&self, rel: &str, notes: &HashMap<&str, &NoteRec>) -> bool {
        notes
            .get(rel)
            .is_none_or(|note| im_korpus(self.kunde, &note.kunde))
    }

    /// Whether the note at `rel` is a note of the index that does not belong to the corpus.
    fn ausgenommen(&self, rel: &str, notes: &HashMap<&str, &NoteRec>) -> bool {
        !self.behalten(rel, notes)
    }

    /// The list `L` without the notes outside the corpus, in its order.
    #[must_use]
    pub fn liste(&self, liste: Vec<SearchHit>, notes: &HashMap<&str, &NoteRec>) -> Vec<SearchHit> {
        liste
            .into_iter()
            .filter(|hit| self.behalten(&hit.rel, notes))
            .collect()
    }

    /// The open contradictions without a pair that names a note outside the corpus: such a note is no partner.
    #[must_use]
    pub fn paare(&self, paare: Vec<Paar>, notes: &HashMap<&str, &NoteRec>) -> Vec<Paar> {
        paare
            .into_iter()
            .filter(|(a, b)| {
                [a, b].iter().all(|rel| {
                    rel.as_deref()
                        .is_none_or(|rel| !self.ausgenommen(rel, notes))
                })
            })
            .collect()
    }

    /// Takes the successors outside the corpus out of the hits that the gate let through; the gate has already taken out
    /// the blocked ones. A successor that is not in the index never stays: the gate does not allow it.
    pub fn nachfolger_kuerzen(&self, hits: &mut [SearchHit], notes: &HashMap<&str, &NoteRec>) {
        for hit in hits {
            hit.superseded_by.retain(|rel| self.behalten(rel, notes));
            hit.superseded_by_rel
                .retain(|rel| self.behalten(rel, notes));
        }
    }
}

impl Dienst {
    /// The field `klasse` of a note: the text of `datenklasse`, without a value the `vorgabestufe`. A note with another type
    /// or no note at all never passes the gate (`einheit-ohne-klasse`); should it all the same, its class is the empty text,
    /// which no class has, so that `braind` blocks it (fail closed).
    fn klasse(&self, note: Option<&NoteRec>) -> Value {
        match note.map(|note| &note.datenklasse) {
            Some(Raw::Text(text)) => json!(text),
            Some(Raw::Missing | Raw::Null) => json!(self.vorgabestufe),
            Some(Raw::Other) | None => json!(""),
        }
    }

    /// The field `kunde` of a note: the key of the customer, or `null`. Another type is not in the corpus; should it come
    /// here all the same, it is the empty text, which no customer has (fail closed).
    fn kunde(note: Option<&NoteRec>) -> Value {
        match note.map(|note| &note.kunde) {
            Some(Raw::Text(text)) => json!(text),
            Some(Raw::Missing | Raw::Null) => Value::Null,
            Some(Raw::Other) | None => json!(""),
        }
    }

    /// The fields `klasse`, `kunde` and `space` of the note at `rel`; `space` always, also `kern`.
    fn felder(
        &self,
        rel: &str,
        notes: &HashMap<&str, &NoteRec>,
        manifest: &Manifest,
    ) -> Map<String, Value> {
        let note = notes.get(rel).copied();
        let mut felder = Map::new();
        felder.insert("klasse".to_owned(), self.klasse(note));
        felder.insert("kunde".to_owned(), Self::kunde(note));
        felder.insert("space".to_owned(), json!(manifest.space_for(rel)));
        felder
    }

    /// One hit for the peer `braind` (section 6): the hit of contract 4 with `klasse`, `kunde` and `space`, and
    /// `abgeloest_durch` as a list of objects with exactly `rel`, `klasse`, `kunde` and `space`, in the order of contract 4.
    #[must_use]
    pub fn treffer_json(
        &self,
        hit: &SearchHit,
        notes: &HashMap<&str, &NoteRec>,
        manifest: &Manifest,
    ) -> Value {
        let mut objekt = match hit_json(hit) {
            Value::Object(objekt) => objekt,
            anders => return anders,
        };
        objekt.extend(self.felder(&hit.rel, notes, manifest));
        if objekt.contains_key("abgeloest_durch") {
            let gezeigt = if hit.superseded_by_rel.is_empty() {
                &hit.superseded_by
            } else {
                &hit.superseded_by_rel
            };
            let nachfolger: Vec<Value> = gezeigt
                .iter()
                .map(|rel| {
                    let mut felder = self.felder(rel, notes, manifest);
                    felder.insert("rel".to_owned(), json!(rel));
                    Value::Object(felder)
                })
                .collect();
            objekt.insert("abgeloest_durch".to_owned(), Value::Array(nachfolger));
        }
        Value::Object(objekt)
    }
}

/// The measurement of the peer of a connection (section 4) with its seams for the tests: the measurement, the parent pid and
/// the own euid.
#[cfg(unix)]
pub(crate) struct Peermessung {
    pub(crate) messen: fn(&std::os::unix::net::UnixStream) -> std::io::Result<(i32, u32)>,
    pub(crate) eltern: fn() -> Option<i32>,
    pub(crate) euid: u32,
}

#[cfg(unix)]
impl Peermessung {
    /// The measurement of this program: the system call of its platform, `getppid()` and its own euid.
    pub(crate) fn eigene() -> Self {
        Self {
            messen: gemessen,
            eltern: eltern_pid,
            euid: rustix::process::geteuid().as_raw(),
        }
    }

    /// Whether the peer of `strom` is `braind`. The parent pid is read after the measurement, at the time of the decision.
    pub(crate) fn ist_braind(&self, strom: &std::os::unix::net::UnixStream) -> bool {
        let gemessen = (self.messen)(strom).ok();
        ist_braind(gemessen, (self.eltern)(), self.euid)
    }
}

/// The parent pid of this process, `None` when it has none (0).
#[cfg(unix)]
#[must_use]
pub fn eltern_pid() -> Option<i32> {
    rustix::process::getppid().map(rustix::process::Pid::as_raw_pid)
}

/// The pid and the uid of the peer through `SO_PEERCRED`, as the kernel took them at `connect`.
///
/// # Errors
/// The socket option cannot be read.
#[cfg(target_os = "linux")]
pub fn gemessen(strom: &std::os::unix::net::UnixStream) -> std::io::Result<(i32, u32)> {
    let kennung = rustix::net::sockopt::socket_peercred(strom).map_err(std::io::Error::from)?;
    Ok((kennung.pid.as_raw_pid(), kennung.uid.as_raw()))
}

/// The pid of the peer through `LOCAL_PEERPID` and its euid through `getpeereid`.
///
/// # Errors
/// One of the two calls fails.
#[cfg(target_os = "macos")]
pub fn gemessen(strom: &std::os::unix::net::UnixStream) -> std::io::Result<(i32, u32)> {
    let pid = nix::sys::socket::getsockopt(strom, nix::sys::socket::sockopt::LocalPeerPid)
        .map_err(std::io::Error::from)?;
    let (euid, _gid) = nix::unistd::getpeereid(strom).map_err(std::io::Error::from)?;
    Ok((pid, euid.as_raw()))
}

/// Other Unix systems have no measurement in this version: the peer is never `braind` (fail closed).
///
/// # Errors
/// Always: the measurement is not supported.
#[cfg(all(unix, not(any(target_os = "linux", target_os = "macos"))))]
pub fn gemessen(_strom: &std::os::unix::net::UnixStream) -> std::io::Result<(i32, u32)> {
    Err(std::io::Error::from(std::io::ErrorKind::Unsupported))
}

#[cfg(all(test, unix))]
#[path = "braind_test.rs"]
mod tests;
