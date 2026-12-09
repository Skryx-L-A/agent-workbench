//! The control pipe without the system: its name, its access list, the way each instance is made, and the course of one
//! connection (contract, section "Steuer-Pipe des Plattformdienstes").
//!
//! The service frame (`dienstrahmen`, under Windows called from `sys::windows`) makes the instances, waits for connections and
//! gives each connection a thread; what the service does with a connection is [`bedienen`]. So the order "read first, then impersonate", the read limit of 3 s per line and the
//! answer of every stage are the same code under every system, and the tests here check them without Windows.

use std::time::{Duration, Instant};

use crate::antwort::{Antwort, Code};
use crate::ereignis::Quelle;
use crate::form::{Anfrage, Op};
use crate::zeile::{Leser, Stand};

/// The name of the pipe.
pub const NAME: &str = r"\\.\pipe\wb-plattform";

/// The read limit of one line: past it the service closes the connection without an answer.
pub const LESEFRIST: Duration = Duration::from_secs(3);

/// The most connections served at the same time. One more waits in the pipe (the client sees `ERROR_PIPE_BUSY` and tries again
/// within its own deadline); the instance that waits stays open, so the name of the pipe never disappears while the service runs.
pub const VERBINDUNGEN_MAX: usize = 64;

// The open mode of an instance and the type of the pipe are those of the service frame (`dienstrahmen::pipe`, contract section
// "Dienstrahmen"). alt: they stood here with the same values.
pub use dienstrahmen::pipe::{
    FILE_FLAG_FIRST_PIPE_INSTANCE, FILE_FLAG_OVERLAPPED, PIPE_ACCESS_DUPLEX, PIPE_ART,
    PIPE_REJECT_REMOTE_CLIENTS, oeffnungsart,
};

/// The rights of an interactive user on the pipe: `FILE_GENERIC_READ | FILE_WRITE_DATA | FILE_WRITE_ATTRIBUTES | FILE_WRITE_EA`
/// (`0x0012019B`), that is read and write without `FILE_APPEND_DATA`, which on a pipe is `FILE_CREATE_PIPE_INSTANCE`. With that
/// right a user could add an own instance to the pipe of the service and answer its clients (the pattern of `peerkanal`,
/// `MASKE_ANDERE`). Measured in the Windows VM on 30.11.2026: with this list an interactive user opens the pipe with
/// `GENERIC_READ | FILE_WRITE_DATA` and also with `GENERIC_READ | GENERIC_WRITE` (the way of the starter), and fails to make a
/// further instance (error 5).
pub const RECHTE_NUTZER: u32 = 0x0012_019B;

/// `FILE_APPEND_DATA`, on a pipe `FILE_CREATE_PIPE_INSTANCE`: only `SYSTEM` and the service have it.
pub const FILE_CREATE_PIPE_INSTANCE: u32 = 0x0000_0004;

/// The security descriptor of the pipe in SDDL: owner and group are the account of the service (`eigen`, the SID of
/// `NT SERVICE\wb-plattform` when the service runs), the access list is protected (nothing inherited) and allows exactly
/// `SYSTEM`, the service and interactive users (`IU`, S-1-5-4). No package SID: neither `ALL APPLICATION PACKAGES` nor an
/// `AppContainer` SID, so an agent cannot open the pipe.
#[must_use]
pub fn sddl(eigen: &str) -> String {
    format!("O:{eigen}G:{eigen}D:P(A;;GA;;;SY)(A;;GA;;;{eigen})(A;;0x{RECHTE_NUTZER:x};;;IU)")
}

// The caller, a read and one connection are those of the service frame (`dienstrahmen::verbindung`): the frame implements
// `Verbindung` for each connection under Windows, [`bedienen`] is the course of a connection of this service. alt: the types
// stood here with the same form.
pub use dienstrahmen::{Aufrufer, Lesen, OhneAufrufer, Verbindung};

/// How a connection ended.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Ausgang {
    /// The answer was written (or writing failed, `geschrieben` `false`).
    Beantwortet {
        /// The answer.
        antwort: Antwort,
        /// The op of the request once stage 3 passed ([`crate::form::pruefen_mit_op`]); `None` before, and when the caller could
        /// not be measured. Only for the protocol line of a refusal ([`crate::ereignis`]).
        op: Option<Op>,
        /// Where a `dienst.intern` of the core came from ([`Bediener::antworten_mit_quelle`]); `None` for a request that ended
        /// before the core. Only for the protocol line of event 118 ([`crate::ereignis::zeile_mit`]).
        quelle: Option<Quelle>,
        /// The caller, if it could be measured.
        aufrufer: Option<Aufrufer>,
        /// Whether writing succeeded.
        geschrieben: bool,
    },
    /// No line within [`LESEFRIST`]: closed without an answer.
    Frist,
    /// The person of the caller holds its share of the places ([`VERBINDUNGEN_JE_PERSON`]): closed without an answer.
    Person,
    /// The client closed before the LF, or a read failed: closed without an answer.
    Abbruch,
}

/// Who answers a request that passed the stages 1 to 8 (stage 9 and later): the core of the service ([`crate::kern::Kern`]).
pub trait Bediener {
    /// The answer to `anfrage` of `aufrufer`.
    fn antworten(&self, anfrage: &Anfrage, aufrufer: &Aufrufer) -> Antwort;
    /// [`Bediener::antworten`] with the source of a `dienst.intern` for the protocol line of event 118 (finding W16, 09.12.2026);
    /// by default no source.
    fn antworten_mit_quelle(
        &self,
        anfrage: &Anfrage,
        aufrufer: &Aufrufer,
    ) -> (Antwort, Option<Quelle>) {
        (self.antworten(anfrage, aufrufer), None)
    }
    /// Called by the frame after a panic of a connection was caught; by default nothing.
    fn nach_panik(&self) {}
}

/// The most connections of one session of clients at the same time (Nachtrag 30.11.2026): the session id of the client
/// (`GetNamedPipeClientSessionId`) is known right after the connection, before anything is read and without impersonation. So
/// one person with silent connections holds at most these places, and another session is still served. 8 since the decision
/// of the orchestrator of 01.12.2026 (finding W5 with several sessions; before 16): a person with four interactive sessions would
/// otherwise hold all 64 places.
pub const VERBINDUNGEN_JE_SITZUNG: usize = 8;

/// The most connections of one person that are served at the same time after their line was read (finding W5, decision of the
/// orchestrator, 01.12.2026): the user SID of the caller is known only after the read (the impersonation needs a read before),
/// so this limit holds from then on, until the connection ends. A person whose requests are slow (`lauf_zustand` waits up to
/// 1 s) thus holds at most 8 of the 64 places, also over several sessions of clients.
pub const VERBINDUNGEN_JE_PERSON: usize = 8;

/// The places of the connections: at most [`VERBINDUNGEN_MAX`] in all and [`VERBINDUNGEN_JE_SITZUNG`] per session of clients,
/// and after the read at most [`VERBINDUNGEN_JE_PERSON`] per user SID.
#[derive(Debug, Default)]
pub struct Plaetze {
    belegt: std::sync::Mutex<std::collections::BTreeMap<u32, usize>>,
    personen: std::sync::Mutex<std::collections::BTreeMap<String, usize>>,
}

/// One place of a person taken after the read; it is given back when dropped.
#[derive(Debug)]
pub struct PersonPlatz<'a> {
    plaetze: &'a Plaetze,
    sid: String,
}

/// One taken place; it is given back when dropped (also when the thread of the connection panics).
#[derive(Debug)]
pub struct Platz<'a> {
    plaetze: &'a Plaetze,
    sitzung: u32,
}

impl Plaetze {
    fn belegt(&self) -> std::sync::MutexGuard<'_, std::collections::BTreeMap<u32, usize>> {
        self.belegt
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    /// The number of places taken.
    #[must_use]
    pub fn zahl(&self) -> usize {
        self.belegt().values().sum()
    }

    /// Whether the session `sitzung` holds its share of the places.
    #[must_use]
    pub fn sitzung_voll(&self, sitzung: u32) -> bool {
        self.belegt().get(&sitzung).copied().unwrap_or(0) >= VERBINDUNGEN_JE_SITZUNG
    }

    fn personen(&self) -> std::sync::MutexGuard<'_, std::collections::BTreeMap<String, usize>> {
        self.personen
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    /// Takes a place of the person `sid` for a connection whose line was read; `None` when the person holds its share.
    #[must_use]
    pub fn person_nehmen(&self, sid: &str) -> Option<PersonPlatz<'_>> {
        let mut b = self.personen();
        let eigene = b.get(sid).copied().unwrap_or(0);
        if eigene >= VERBINDUNGEN_JE_PERSON {
            return None;
        }
        b.insert(sid.to_owned(), eigene + 1);
        Some(PersonPlatz {
            plaetze: self,
            sid: sid.to_owned(),
        })
    }

    /// Takes a place for a connection of the session `sitzung`; `None` when the session holds its share or all are taken.
    #[must_use]
    pub fn nehmen(&self, sitzung: u32) -> Option<Platz<'_>> {
        let mut b = self.belegt();
        let alle: usize = b.values().sum();
        let eigene = b.get(&sitzung).copied().unwrap_or(0);
        if alle >= VERBINDUNGEN_MAX || eigene >= VERBINDUNGEN_JE_SITZUNG {
            return None;
        }
        b.insert(sitzung, eigene + 1);
        Some(Platz {
            plaetze: self,
            sitzung,
        })
    }
}

impl Drop for Platz<'_> {
    fn drop(&mut self) {
        let mut b = self.plaetze.belegt();
        if let Some(n) = b.get_mut(&self.sitzung) {
            *n -= 1;
            if *n == 0 {
                b.remove(&self.sitzung);
            }
        }
    }
}

impl Drop for PersonPlatz<'_> {
    fn drop(&mut self) {
        let mut b = self.plaetze.personen();
        if let Some(n) = b.get_mut(&self.sid) {
            *n -= 1;
            if *n == 0 {
                b.remove(&self.sid);
            }
        }
    }
}

/// Serves one connection: reads one line within [`LESEFRIST`], then measures the caller, then answers once.
///
/// The order is fixed: the caller is measured only after the bytes of the request are read (under Windows the impersonation
/// fails before, error 1368). A line that breaks stage 1 or 2 while it is read is answered with its code as well; the caller is
/// measured first in that case too, so every answer comes after the measurement. Without a byte, or without a LF before the end
/// of the connection or the deadline, there is no answer. A caller whose person holds [`VERBINDUNGEN_JE_PERSON`] places of
/// `plaetze` gets no answer either (finding W5); its place is held until the answer is written.
pub fn bedienen<V: Verbindung, B: Bediener + ?Sized>(
    v: &mut V,
    bediener: &B,
    beginn: Instant,
    plaetze: &Plaetze,
) -> Ausgang {
    let bis = beginn + LESEFRIST;
    let mut leser = Leser::neu();
    let mut puffer = [0_u8; 1024];
    let gelesen = loop {
        match v.lesen(&mut puffer, bis) {
            Lesen::Stueck(n) => match leser.lesen(&puffer[..n.min(puffer.len())]) {
                Stand::Weiter => {}
                Stand::Fertig(z) => break Ok(z),
                Stand::Fehler(code) => break Err(code),
            },
            Lesen::Frist => return Ausgang::Frist,
            Lesen::Ende | Lesen::Fehler => return Ausgang::Abbruch,
        }
    };
    let aufrufer = v.aufrufer().ok();
    let _platz = match &aufrufer {
        Some(a) => match plaetze.person_nehmen(&a.sid) {
            Some(p) => Some(p),
            None => return Ausgang::Person,
        },
        None => None,
    };
    let (op, antwort, quelle) = match (&aufrufer, gelesen) {
        (None, _) => (None, Antwort::Fehler(Code::Intern), None),
        (Some(_), Err(code)) => (None, Antwort::Fehler(code), None),
        (Some(a), Ok(z)) => match crate::form::pruefen_mit_op(&z) {
            (op, Ok(anfrage)) => {
                let (antwort, quelle) = bediener.antworten_mit_quelle(&anfrage, a);
                (op, antwort, quelle)
            }
            (op, Err(code)) => (op, Antwort::Fehler(code), None),
        },
    };
    let geschrieben = v.schreiben(&antwort.zeile());
    Ausgang::Beantwortet {
        antwort,
        op,
        quelle,
        aufrufer,
        geschrieben,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A connection that replays pieces and behaves like an instance under Windows: the caller exists only once a byte was read.
    struct Attrappe {
        stuecke: Vec<Lesen>,
        daten: Vec<Vec<u8>>,
        gelesen: usize,
        schritte: Vec<&'static str>,
        geschrieben: Vec<u8>,
        aufrufer_fehlt: bool,
    }

    impl Attrappe {
        fn neu(stuecke: &[&[u8]]) -> Self {
            Self {
                stuecke: stuecke.iter().map(|s| Lesen::Stueck(s.len())).collect(),
                daten: stuecke.iter().map(|s| s.to_vec()).collect(),
                gelesen: 0,
                schritte: Vec::new(),
                geschrieben: Vec::new(),
                aufrufer_fehlt: false,
            }
        }

        fn mit_ende(mut self, l: Lesen) -> Self {
            self.stuecke.push(l);
            self.daten.push(Vec::new());
            self
        }
    }

    impl Verbindung for Attrappe {
        fn lesen(&mut self, puffer: &mut [u8], _bis: Instant) -> Lesen {
            self.schritte.push("lesen");
            if self.stuecke.is_empty() {
                return Lesen::Ende;
            }
            let l = self.stuecke.remove(0);
            let d = self.daten.remove(0);
            puffer[..d.len()].copy_from_slice(&d);
            if let Lesen::Stueck(n) = l {
                self.gelesen += n;
            }
            l
        }

        fn aufrufer(&mut self) -> Result<Aufrufer, OhneAufrufer> {
            self.schritte.push("aufrufer");
            // Windows: `ImpersonateNamedPipeClient` before the first read fails with error 1368
            if self.gelesen == 0 || self.aufrufer_fehlt {
                return Err(OhneAufrufer);
            }
            Ok(Aufrufer {
                sid: "S-1-5-21-1-2-3-1001".to_owned(),
                pid: 4242,
            })
        }

        fn schreiben(&mut self, zeile: &[u8]) -> bool {
            self.schritte.push("schreiben");
            self.geschrieben.extend_from_slice(zeile);
            true
        }
    }

    fn jetzt() -> Instant {
        Instant::now()
    }

    /// A core that answers every valid request with `dienst.intern`.
    struct Intern;

    impl Bediener for Intern {
        fn antworten(&self, _anfrage: &Anfrage, _aufrufer: &Aufrufer) -> Antwort {
            Antwort::Fehler(Code::Intern)
        }
    }

    #[test]
    fn der_name_der_pipe() {
        assert_eq!(NAME, r"\\.\pipe\wb-plattform");
        assert_eq!(LESEFRIST, Duration::from_secs(3));
    }

    #[test]
    fn dacl_nur_system_dienst_und_interaktive_nutzer() {
        let d = sddl("S-1-5-80-1-2-3-4-5");
        assert_eq!(
            d,
            "O:S-1-5-80-1-2-3-4-5G:S-1-5-80-1-2-3-4-5D:P(A;;GA;;;SY)(A;;GA;;;S-1-5-80-1-2-3-4-5)(A;;0x12019b;;;IU)"
        );
        // protected, three entries, all allowing, none for a package
        let dacl = d.split_once("D:").expect("DACL").1;
        assert!(dacl.starts_with("P("), "{dacl}");
        let eintraege: Vec<&str> = dacl[1..]
            .split(')')
            .filter(|e| !e.is_empty())
            .map(|e| e.trim_start_matches('('))
            .collect();
        assert_eq!(eintraege.len(), 3, "{eintraege:?}");
        let wem: Vec<&str> = eintraege
            .iter()
            .map(|e| e.rsplit(';').next().expect("SID"))
            .collect();
        assert_eq!(wem, ["SY", "S-1-5-80-1-2-3-4-5", "IU"]);
        for e in &eintraege {
            assert!(e.starts_with("A;;"), "{e}");
        }
        // no package SID: neither ALL APPLICATION PACKAGES (AC, S-1-15-2-1), nor ALL RESTRICTED APPLICATION PACKAGES (S-1-15-2-2),
        // nor an AppContainer SID (S-1-15-2-…), nor a capability (S-1-15-3-…)
        for e in &eintraege {
            let sid = e.rsplit(';').next().expect("SID");
            assert!(sid != "AC" && !sid.starts_with("S-1-15-"), "{e}");
        }
    }

    #[test]
    fn die_rechte_der_nutzer_ohne_neue_instanz() {
        // FILE_GENERIC_READ 0x00120089 | FILE_GENERIC_WRITE 0x00120116 without FILE_APPEND_DATA (FILE_CREATE_PIPE_INSTANCE)
        assert_eq!(
            RECHTE_NUTZER,
            (0x0012_0089 | 0x0012_0116) & !FILE_CREATE_PIPE_INSTANCE
        );
        assert_eq!(RECHTE_NUTZER & FILE_CREATE_PIPE_INSTANCE, 0);
        // no WRITE_DAC, WRITE_OWNER or DELETE
        assert_eq!(RECHTE_NUTZER & (0x0004_0000 | 0x0008_0000 | 0x0001_0000), 0);
        assert!(sddl("S-1-5-80-1").ends_with("(A;;0x12019b;;;IU)"));
    }

    #[test]
    fn nur_die_erste_instanz_traegt_first_pipe_instance() {
        assert_eq!(oeffnungsart(true), 0x4008_0003);
        assert_eq!(oeffnungsart(false), 0x4000_0003);
        assert_ne!(oeffnungsart(true) & FILE_FLAG_FIRST_PIPE_INSTANCE, 0);
        assert_eq!(oeffnungsart(false) & FILE_FLAG_FIRST_PIPE_INSTANCE, 0);
        assert_eq!(PIPE_ART, 8);
    }

    #[test]
    fn erst_lesen_dann_der_aufrufer() {
        let mut v = Attrappe::neu(&[b"{\"op\":\"lauf_ende\",", b"\"sitzung\":\"s-1\"}\n"]);
        let aus = bedienen(&mut v, &Intern, jetzt(), &Plaetze::default());
        assert_eq!(v.schritte, ["lesen", "lesen", "aufrufer", "schreiben"]);
        assert_eq!(
            aus,
            Ausgang::Beantwortet {
                antwort: Antwort::Fehler(Code::Intern),
                op: Some(Op::LaufEnde),
                quelle: None,
                aufrufer: Some(Aufrufer {
                    sid: "S-1-5-21-1-2-3-1001".to_owned(),
                    pid: 4242
                }),
                geschrieben: true,
            }
        );
        assert_eq!(
            v.geschrieben,
            b"{\"ok\":false,\"code\":\"dienst.intern\"}\n"
        );
    }

    /// A core that answers `dienst.intern` and names its source (finding W16).
    struct MitQuelle;

    impl Bediener for MitQuelle {
        fn antworten(&self, _anfrage: &Anfrage, _aufrufer: &Aufrufer) -> Antwort {
            unreachable!("the frame asks for the source")
        }
        fn antworten_mit_quelle(
            &self,
            _anfrage: &Anfrage,
            _aufrufer: &Aufrufer,
        ) -> (Antwort, Option<Quelle>) {
            (Antwort::Fehler(Code::Intern), Some(Quelle::ProjektSid))
        }
    }

    /// The source of the core reaches the outcome of the connection; the answer on the pipe stays the one without it. A core
    /// without its own source gives none, and neither does a request that ends before the core.
    #[test]
    fn der_ausgang_traegt_die_quelle_des_kerns() {
        let quelle = |b: &dyn Bediener, roh: &[u8]| {
            let mut v = Attrappe::neu(&[roh]);
            let aus = bedienen(&mut v, b, jetzt(), &Plaetze::default());
            match aus {
                Ausgang::Beantwortet {
                    quelle, antwort, ..
                } => {
                    // the line on the pipe never carries the source
                    assert_eq!(v.geschrieben, antwort.zeile());
                    (antwort, quelle)
                }
                anders => panic!("{anders:?}"),
            }
        };
        let gut = b"{\"op\":\"lauf_ende\",\"sitzung\":\"s-1\"}\n";
        assert_eq!(
            quelle(&MitQuelle, gut),
            (Antwort::Fehler(Code::Intern), Some(Quelle::ProjektSid))
        );
        assert_eq!(quelle(&Intern, gut), (Antwort::Fehler(Code::Intern), None));
        // stage 3 before the core: no source
        assert_eq!(
            quelle(&MitQuelle, b"{\"op\":\"setze\"}\n"),
            (Antwort::Fehler(Code::OpUnbekannt), None)
        );
    }

    #[test]
    fn die_stufen_1_bis_8_kommen_aus_dem_kern() {
        for (roh, code) in [
            (&b"{\"op\":\"setze\"}\n"[..], "dienst.op_unbekannt"),
            (
                b"{\"op\":\"lauf_ende\",\"sitzung\":\"s-1\",\"sid\":\"x\"}\n",
                "dienst.schluessel_unbekannt",
            ),
            (b"{\"op\":\"lauf_ende\"}\n", "dienst.schluessel_fehlt"),
            (b"{\"op\":\"peer\",\"pid\":0}\n", "dienst.grenze"),
            (b"{\"op\":\"peer\"}\n{}", "dienst.json_ungueltig"),
        ] {
            let mut v = Attrappe::neu(&[roh]);
            bedienen(&mut v, &Intern, jetzt(), &Plaetze::default());
            let soll = format!("{{\"ok\":false,\"code\":\"{code}\"}}\n");
            assert_eq!(String::from_utf8_lossy(&v.geschrieben), soll);
            assert_eq!(v.schritte, ["lesen", "aufrufer", "schreiben"]);
        }
    }

    #[test]
    fn der_ausgang_traegt_die_op_ab_stufe_4() {
        let op = |roh: &[u8], fehlt: bool| {
            let mut v = Attrappe::neu(&[roh]);
            v.aufrufer_fehlt = fehlt;
            match bedienen(&mut v, &Intern, jetzt(), &Plaetze::default()) {
                Ausgang::Beantwortet { op, antwort, .. } => (op, antwort),
                anders => panic!("{anders:?}"),
            }
        };
        let f = Antwort::Fehler;
        assert_eq!(op(b"{\n", false), (None, f(Code::JsonUngueltig)));
        assert_eq!(
            op(b"{\"op\":\"setze\"}\n", false),
            (None, f(Code::OpUnbekannt))
        );
        assert_eq!(
            op(b"{\"op\":\"lauf_ende\"}\n", false),
            (Some(Op::LaufEnde), f(Code::SchluesselFehlt))
        );
        // a valid request: the op, and the answer of the core
        assert_eq!(
            op(b"{\"op\":\"peer\",\"pid\":7}\n", false),
            (Some(Op::Peer), f(Code::Intern))
        );
        // without the caller: no op
        assert_eq!(
            op(b"{\"op\":\"peer\",\"pid\":7}\n", true),
            (None, f(Code::Intern))
        );
    }

    #[test]
    fn eine_zu_lange_zeile_endet_ohne_auf_das_lf_zu_warten() {
        let stueck = [b' '; 1000];
        let mut v = Attrappe::neu(&[&stueck, &stueck, &stueck, &stueck, &stueck, &stueck]);
        bedienen(&mut v, &Intern, jetzt(), &Plaetze::default());
        assert_eq!(
            v.geschrieben,
            b"{\"ok\":false,\"code\":\"dienst.zu_gross\"}\n"
        );
        // 4096 bytes are allowed before the LF; the fifth piece passes the limit
        assert_eq!(
            v.schritte,
            [
                "lesen",
                "lesen",
                "lesen",
                "lesen",
                "lesen",
                "aufrufer",
                "schreiben"
            ]
        );
    }

    #[test]
    fn genau_4096_byte_vor_dem_lf_bestehen_stufe_1() {
        let mut zeile = b"{\"op\":\"setze\"".to_vec();
        zeile.resize(4095, b' ');
        zeile.extend_from_slice(b"}\n");
        assert_eq!(zeile.len(), 4097);
        let stuecke: Vec<&[u8]> = zeile.chunks(1000).collect();
        let mut v = Attrappe::neu(&stuecke);
        bedienen(&mut v, &Intern, jetzt(), &Plaetze::default());
        assert_eq!(
            v.geschrieben,
            b"{\"ok\":false,\"code\":\"dienst.op_unbekannt\"}\n"
        );
    }

    #[test]
    fn ohne_zeile_keine_antwort_und_kein_aufrufer() {
        for ende in [Lesen::Frist, Lesen::Ende, Lesen::Fehler] {
            let mut v = Attrappe::neu(&[]).mit_ende(ende);
            let aus = bedienen(&mut v, &Intern, jetzt(), &Plaetze::default());
            assert_eq!(
                aus,
                if ende == Lesen::Frist {
                    Ausgang::Frist
                } else {
                    Ausgang::Abbruch
                }
            );
            assert_eq!(v.schritte, ["lesen"]);
            assert_eq!(v.geschrieben, Vec::<u8>::new());
        }
        // a part of a line, then the deadline: still no answer
        let mut v = Attrappe::neu(&[b"{\"op\":"]).mit_ende(Lesen::Frist);
        assert_eq!(
            bedienen(&mut v, &Intern, jetzt(), &Plaetze::default()),
            Ausgang::Frist
        );
        assert_eq!(v.schritte, ["lesen", "lesen"]);
        assert_eq!(v.geschrieben, Vec::<u8>::new());
    }

    #[test]
    fn ohne_aufrufer_fail_closed() {
        let mut v = Attrappe::neu(&[b"{\"op\":\"peer\",\"pid\":7}\n"]);
        v.aufrufer_fehlt = true;
        let aus = bedienen(&mut v, &Intern, jetzt(), &Plaetze::default());
        assert_eq!(
            v.geschrieben,
            b"{\"ok\":false,\"code\":\"dienst.intern\"}\n"
        );
        assert!(matches!(aus, Ausgang::Beantwortet { aufrufer: None, .. }));
        // also a line with an early code: without the caller the service answers nothing but dienst.intern
        let mut v = Attrappe::neu(&[b"{\"op\":\"setze\"}\n"]);
        v.aufrufer_fehlt = true;
        bedienen(&mut v, &Intern, jetzt(), &Plaetze::default());
        assert_eq!(
            v.geschrieben,
            b"{\"ok\":false,\"code\":\"dienst.intern\"}\n"
        );
    }

    #[test]
    fn die_frist_gilt_fuer_die_ganze_zeile() {
        struct Uhrprobe(Vec<Instant>);
        impl Verbindung for Uhrprobe {
            fn lesen(&mut self, _p: &mut [u8], bis: Instant) -> Lesen {
                self.0.push(bis);
                if self.0.len() < 3 {
                    Lesen::Stueck(0)
                } else {
                    Lesen::Frist
                }
            }
            fn aufrufer(&mut self) -> Result<Aufrufer, OhneAufrufer> {
                Err(OhneAufrufer)
            }
            fn schreiben(&mut self, _z: &[u8]) -> bool {
                true
            }
        }
        let beginn = jetzt();
        let mut v = Uhrprobe(Vec::new());
        assert_eq!(
            bedienen(&mut v, &Intern, beginn, &Plaetze::default()),
            Ausgang::Frist
        );
        // every read waits until the same end: 3 s after the beginning of the connection, not 3 s per piece
        assert_eq!(v.0, vec![beginn + LESEFRIST; 3]);
    }

    #[test]
    fn die_gueltige_anfrage_geht_an_den_bediener() {
        struct Echo;
        impl Bediener for Echo {
            fn antworten(&self, anfrage: &Anfrage, aufrufer: &Aufrufer) -> Antwort {
                assert_eq!(aufrufer.pid, 4242);
                assert!(matches!(anfrage, Anfrage::LaufEnde { .. }));
                Antwort::Ok
            }
        }
        let mut v = Attrappe::neu(&[b"{\"op\":\"lauf_ende\",\"sitzung\":\"s-1\"}\n"]);
        bedienen(&mut v, &Echo, jetzt(), &Plaetze::default());
        assert_eq!(v.geschrieben, b"{\"ok\":true}\n");
        // a request that breaks a stage 1 to 8 never reaches it
        let mut v = Attrappe::neu(&[b"{\"op\":\"lauf_ende\"}\n"]);
        bedienen(&mut v, &Echo, jetzt(), &Plaetze::default());
        assert_eq!(
            v.geschrieben,
            b"{\"ok\":false,\"code\":\"dienst.schluessel_fehlt\"}\n"
        );
    }

    #[test]
    fn plaetze_je_sitzung_und_insgesamt() {
        let p = Plaetze::default();
        let eins: Vec<_> = (0..VERBINDUNGEN_JE_SITZUNG)
            .map(|_| p.nehmen(1).expect("Platz"))
            .collect();
        assert!(p.nehmen(1).is_none());
        assert!(p.sitzung_voll(1));
        assert!(!p.sitzung_voll(2));
        assert_eq!(p.zahl(), VERBINDUNGEN_JE_SITZUNG);
        // a place given back is free again, one by one
        let mut eins = eins;
        eins.pop();
        assert_eq!(p.zahl(), VERBINDUNGEN_JE_SITZUNG - 1);
        assert!(!p.sitzung_voll(1));
        assert!(p.nehmen(1).is_some());
        drop(eins);
        assert_eq!(p.zahl(), 0);
        let mut alle = Vec::new();
        for s in 0..u32::try_from(VERBINDUNGEN_MAX / VERBINDUNGEN_JE_SITZUNG).expect("klein") {
            alle.extend((0..VERBINDUNGEN_JE_SITZUNG).map(|_| p.nehmen(s).expect("Platz")));
        }
        assert_eq!(p.zahl(), VERBINDUNGEN_MAX);
        // all 64 taken: also a new session waits, though its share is free
        assert!(p.nehmen(99).is_none());
        assert!(!p.sitzung_voll(99));
        alle.pop();
        assert!(p.nehmen(99).is_some());
    }

    /// Counter check `sitzung_haelt_alle_plaetze`: one session of clients with silent connections cannot hold all places; a
    /// connection of a second session still gets one.
    #[test]
    fn sitzung_haelt_alle_plaetze() {
        let p = Plaetze::default();
        let mut still = Vec::new();
        while let Some(platz) = p.nehmen(1) {
            still.extend([platz]);
            assert!(still.len() <= VERBINDUNGEN_MAX);
        }
        assert!(still.len() < VERBINDUNGEN_MAX, "{}", still.len());
        // the number of the contract (Nachtrag 01.12.2026, W5 with several sessions; before 16)
        assert_eq!(still.len(), 8);
        assert!(p.nehmen(2).is_some());
    }

    /// Counter check `person_haelt_alle_plaetze` (finding W5): after the read one person holds at most
    /// `VERBINDUNGEN_JE_PERSON` places; its next connection ends without an answer, another person is still served, and a place
    /// given back is free again.
    #[test]
    fn person_haelt_alle_plaetze() {
        let p = Plaetze::default();
        let a = "S-1-5-21-1-2-3-1001";
        let mut gehalten = Vec::new();
        while let Some(platz) = p.person_nehmen(a) {
            gehalten.push(platz);
            assert!(gehalten.len() <= VERBINDUNGEN_MAX);
        }
        // the number of the contract (Nachtrag 01.12.2026, W5), not above the share of one session
        assert_eq!(gehalten.len(), 8);
        // the caller of the dummy is the person `a`: no answer, nothing written
        let mut v = Attrappe::neu(&[b"{\"op\":\"peer\",\"pid\":1}\n"]);
        assert_eq!(bedienen(&mut v, &Intern, jetzt(), &p), Ausgang::Person);
        assert_eq!(v.geschrieben, Vec::<u8>::new());
        assert_eq!(v.schritte, ["lesen", "aufrufer"]);
        // another person is served
        assert!(p.person_nehmen("S-1-5-21-1-2-3-1002").is_some());
        gehalten.pop();
        let mut v = Attrappe::neu(&[b"{\"op\":\"peer\",\"pid\":1}\n"]);
        assert!(matches!(
            bedienen(&mut v, &Intern, jetzt(), &p),
            Ausgang::Beantwortet { .. }
        ));
        // the place of that connection went back when it ended
        let wieder = p.person_nehmen(a);
        assert!(wieder.is_some());
        assert!(p.person_nehmen(a).is_none());
    }
}
