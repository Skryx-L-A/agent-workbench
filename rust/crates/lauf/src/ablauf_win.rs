//! "Lauf starten" under Windows (contract 1, "Plattformen in Fassung 1"; contract windows-einschluss, "Ablauf in „Lauf
//! starten“ unter Windows"): step 0, step 1 with the report to the core service, step 2 with the start file, before step 3 the
//! drive of the system in the logon session and the places of stage 11 and step 6b, read once ([`orte_nehmen`]), step 3 with the
//! folder of the person (held open through step 6a, [`Personenordner`]), the own configuration and the settings file, steps 4 to 4b with the checks of [`crate::route_pruefung`] (the default of the firm
//! from [`vorgabe_lesen`], the list of a worker from [`WinSystem::modellliste`]), steps 5 to 6b with the chain
//! [`schritte_5_bis_6b`] (the working folder and its mark, the enclosure file, the working folder against the project roots and
//! the data folders), steps 6c and 6d up to the grants ([`steuer`]), the grants of step 6d and steps 7a to 8 ([`sitzung`]: the
//! search process, the model path, the argv and the environment of the starter), and the start of the starter of `wb-dienst`
//! in the form `geerbt` ([`uebergabe::uebergeben`]), whose exit code is the end. alt: the end at the grants of step 6d
//! (`crate::plattform::luecke`, 69).
//!
//! The order runs against the trait [`WinSystem`]: under Windows `sys::windows::Echt` with the calls of `winsys`, in the tests a
//! stand-in. So the order, the code of every refusal and each counter probe are tested on every machine. This module holds no
//! `unsafe` and no call of the system; every call of the system goes through the trait. Later steps add their calls to the
//! trait and their order here.

use std::ffi::{OsStr, OsString};
use std::io::Read;
use std::path::Path;
use std::time::Duration;

use crate::fehler::Fehler;

/// The time limit for writing the one line of the report. The line has at most 69 bytes and the service reads the socket at
/// the end of the child, so the write does not wait for the service (derived; the contract names no limit).
pub const MELDEN_FRIST: Duration = Duration::from_secs(2);

/// Why the start file could not be opened: the refusals of the check of step 2 that the step tells apart (under Windows the
/// errors of `winsys::eigen_oeffnen` with `Art::Datei`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Oeffnen {
    /// The owner is not the own user.
    Fremd,
    /// The access list is not protected or names someone but the own user and `SYSTEM` (the counterpart of mode 0600).
    Offen,
    /// The entry is a reparse point (link, junction), the counterpart of `O_NOFOLLOW`.
    Umgelenkt,
    /// The entry is no file on a disk (a folder, a device, a pipe).
    Art,
    /// The path has no form of a local Windows path (a share, a stream, a device path).
    Form,
    /// The entry is missing.
    Fehlt,
    /// The entry lies on another volume than the folder of Windows (`winsys::Fehler::Volume`, judged at the open handle; decision
    /// of the orchestrator, 02.12.2026).
    Volume,
    /// Any other error of the system.
    Os,
}

impl Oeffnen {
    /// The fault of step 2 (contract 1, table "Ablauf vor dem exec", step 2; contract windows-einschluss): every refusal of the
    /// rule is `lauf.datei_modus`, a file that cannot be opened is `lauf.datei_unlesbar`; both end with 66.
    #[must_use]
    pub fn fehler(self) -> Fehler {
        match self {
            Oeffnen::Fremd
            | Oeffnen::Offen
            | Oeffnen::Umgelenkt
            | Oeffnen::Art
            | Oeffnen::Form
            | Oeffnen::Volume => Fehler::DateiModus,
            Oeffnen::Fehlt | Oeffnen::Os => Fehler::DateiUnlesbar,
        }
    }

    /// The fault of an open below the level `%ProgramData%\agent-workbench` (steps 3 and 4a): a missing entry is `fehlt`, an entry
    /// on another volume than the folder of Windows is 78 `lauf.ort_fremd` (decision of the orchestrator, 02.12.2026), every other
    /// refusal is `sonst`.
    #[must_use]
    pub fn unter_der_ebene(self, fehlt: Fehler, sonst: Fehler) -> Fehler {
        match self {
            Oeffnen::Fehlt => fehlt,
            Oeffnen::Volume => Fehler::OrtFremd,
            _ => sonst,
        }
    }
}

/// Why the connection of step 1 to the socket of the service failed (`winsys::UnixKlient::verbinden`): a fixed word for the cause
/// of `lauf.meldung_fehlt`, never a path, a SID or a name. The parent folder of the socket is checked before the connection (own like
/// 0700, not redirected); the socket and the connection give the number of Winsock.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Verbindung {
    /// The path has no form of a socket path of `winsys` (not UTF-8, a NUL, too long for `sun_path`, no local Windows path).
    Form,
    /// The parent folder of the socket is not owned by the own user.
    ElternordnerFremd,
    /// The access list of the parent folder is not protected or names someone but the own user and `SYSTEM` (the counterpart of 0700).
    ElternordnerOffen,
    /// The parent folder is a reparse point or is redirected on the way.
    ElternordnerUmgelenkt,
    /// The parent folder is missing.
    ElternordnerFehlt,
    /// The parent is no folder on a disk.
    ElternordnerArt,
    /// The system gave this error number: Winsock for the socket and the connection (such as 10106 when the provider of Winsock
    /// cannot be loaded, 10061 when nobody listens), Win32 for the open of the parent folder.
    Os(u32),
    /// Any other refusal of `winsys`.
    Sonst,
}

impl Verbindung {
    /// The fault of step 1: always 69 `lauf.meldung_fehlt`, with the word of the cause and, for [`Verbindung::Os`], the number.
    #[must_use]
    pub fn fehler(self) -> Fehler {
        use crate::fehler::Schritt;
        let (schritt, os) = match self {
            Verbindung::Form => (Schritt::MeldungForm, None),
            Verbindung::ElternordnerFremd => (Schritt::MeldungElternordnerFremd, None),
            Verbindung::ElternordnerOffen => (Schritt::MeldungElternordnerOffen, None),
            Verbindung::ElternordnerUmgelenkt => (Schritt::MeldungElternordnerUmgelenkt, None),
            Verbindung::ElternordnerFehlt => (Schritt::MeldungElternordnerFehlt, None),
            Verbindung::ElternordnerArt => (Schritt::MeldungElternordnerArt, None),
            Verbindung::Os(n) => (Schritt::MeldungOs, Some(n)),
            Verbindung::Sonst => (Schritt::MeldungSonst, None),
        };
        Fehler::MeldungFehlt.mit_ursache(schritt, os)
    }

    /// The word for an error of `winsys::UnixKlient::verbinden`. `Fremd`, `Offen`, `Umgelenkt`, `Fehlt` and `Art` arise only at the
    /// parent folder of the socket (`winsys::eigen_oeffnen` with `Art::Ordner`, `winsys::nicht_umgelenkt`); `Form` at the path; a
    /// number of the system as it comes, a negative one (never given by Windows) as [`Verbindung::Sonst`]. Under Windows the
    /// program, on every system the tests (`winsys` is a dependency of the tests there).
    #[cfg(any(windows, test))]
    #[must_use]
    pub fn von(f: winsys::Fehler) -> Verbindung {
        match f {
            winsys::Fehler::Form => Verbindung::Form,
            winsys::Fehler::Fremd => Verbindung::ElternordnerFremd,
            winsys::Fehler::Offen => Verbindung::ElternordnerOffen,
            winsys::Fehler::Umgelenkt => Verbindung::ElternordnerUmgelenkt,
            winsys::Fehler::Fehlt => Verbindung::ElternordnerFehlt,
            winsys::Fehler::Art => Verbindung::ElternordnerArt,
            winsys::Fehler::Os(n) => u32::try_from(n).map_or(Verbindung::Sonst, Verbindung::Os),
            _ => Verbindung::Sonst,
        }
    }
}

/// The connection of the report to the service.
pub trait Meldeweg {
    /// Writes `zeile` once within [`MELDEN_FRIST`]. Best effort: a service that is gone changes nothing about the code of the
    /// program.
    fn schreiben(&mut self, zeile: &[u8]);

    /// Reads at most `puffer.len()` bytes and waits at most `frist` (for the receipt, [`fehler_melden`]).
    fn lesen(&mut self, puffer: &mut [u8], frist: Duration) -> crate::meldezeile::Gelesen;
}

/// Writes the line of the fault `f` and waits for the receipt of the service, at most
/// [`crate::meldezeile::QUITTUNG_FRIST`] (contract `dienst`, section 18, addendum of 11.12.2026). Under Windows the service
/// checks at the `accept` that the program still runs; the wait keeps it running until the service has read the line. The code
/// of the program is the same with and without the receipt. Only the way of a fault calls this; after `laeuft` nothing waits.
#[must_use]
pub fn fehler_melden<K: Meldeweg>(k: &mut K, f: &Fehler) -> crate::meldezeile::Quittung {
    k.schreiben(crate::meldezeile::zeile(f).as_bytes());
    crate::meldezeile::quittung_abwarten(
        |puffer, frist| k.lesen(puffer, frist),
        crate::meldezeile::QUITTUNG_FRIST,
    )
}

/// The calls of the system the start needs under Windows. Every error is a refusal. Steps 5 to 6b add the calls of their
/// traits: [`crate::ordnerschritte::OrdnerSystem`] (through [`crate::arbeitsordner_win::ArbeitsordnerSystem`]) and
/// [`crate::einschlussdatei::EinschlussSystem`] with `einschluss::konfig_windows::Ordner`. Both have a type `Griff` and a call
/// `nicht_umgelenkt`, so the code of the order names them in full.
pub trait WinSystem:
    crate::arbeitsordner_win::ArbeitsordnerSystem
    + crate::einschlussdatei::EinschlussSystem
    + steuer::SteuerSystem
    + hilfe::HilfeSystem
    + modellweg::AusgangSystem
    + sitzung::SitzungSystem
    + uebergabe::StarterSystem
    + git::GitSystem
    + crate::gespraech_win::GespraechSystem
{
    /// The connection of the report.
    type Klient: Meldeweg;
    /// The open start file.
    type Datei: Read;
    /// The open folder of the person of step 3 ([`WinSystem::lauf_ordner_oeffnen`]), held up to the end of step 6a.
    type LaufOrdner;

    /// Connects to the socket of the service at `pfad` (`winsys::UnixKlient::verbinden`, which checks the parent folder of the
    /// socket first). Every refusal as [`Verbindung`], the cause of `lauf.meldung_fehlt`.
    ///
    /// # Errors
    /// The refusal as [`Verbindung`].
    fn verbinden(&self, pfad: &Path) -> Result<Self::Klient, Verbindung>;

    /// Opens the start file `pfad` for reading and checks it on the open handle (`winsys::eigen_oeffnen` with `Art::Datei`): a
    /// file without redirection, owned by the own user, with a protected list that names only the own user and `SYSTEM`.
    ///
    /// # Errors
    /// The refusal as [`Oeffnen`].
    fn startdatei_oeffnen(&self, pfad: &Path) -> Result<Self::Datei, Oeffnen>;

    /// Step 3: the folder `%ProgramData%` as the system names it (`winsys::programmdaten`), never from the environment. `None`
    /// for every error.
    fn programmdaten(&self) -> Option<String>;

    /// Step 3: the text of the SID of the own user (`winsys::eigene_sid`). `None` for every error.
    fn eigene_sid(&self) -> Option<String>;

    /// Before step 3: `true` only when the logon session has no own target for the drive of the system
    /// (`winsys::systemlaufwerk_eigen` is `Ok(false)`); an own target and every error give `false` (fail closed). The order ends
    /// then with 78 `lauf.ort_fremd` ([`orte_nehmen`]).
    fn systemlaufwerk_global(&self) -> bool;

    /// Step 3, before the first file below it: checks the level `%ProgramData%\agent-workbench` (`winsys::eltern_oeffnen`): no
    /// reparse point, not redirected, owner the administrators or `SYSTEM`, no right of another account to delete or to change
    /// list or owner. Nothing of it stays open after the return.
    ///
    /// # Errors
    /// The refusal as [`Oeffnen`].
    fn ebene_oeffnen(&self, pfad: &Path) -> Result<(), Oeffnen>;

    /// Step 3 and step 4a: opens a file that the administrators keep and the person with the SID `leser` only reads
    /// (`winsys::verwaltet_oeffnen` with `Art::Datei`): no redirection, owner the administrators or `SYSTEM`, a protected list
    /// that gives `leser` no right to write.
    ///
    /// # Errors
    /// The refusal as [`Oeffnen`]; a `leser` without the form of a SID is [`Oeffnen::Os`].
    fn verwaltet_oeffnen(&self, pfad: &Path, leser: &str) -> Result<Self::Datei, Oeffnen>;

    /// Step 3: opens the folder of the person `pfad` (`%ProgramData%\agent-workbench\lauf\<SID>`) as a folder that the
    /// administrators keep and `leser` only reads (`winsys::verwaltet_oeffnen` with `Art::Ordner`): no redirection, owner the
    /// administrators or `SYSTEM`, a protected list that gives `leser` no right to write, delete or change the list (a folder
    /// may give `FILE_ADD_SUBDIRECTORY`). The handle shares no deletion, so while it is held nobody renames or deletes the
    /// folder, and the person cannot replace a file in it between the check and the reading.
    ///
    /// # Errors
    /// The refusal as [`Oeffnen`]; a `leser` without the form of a SID is [`Oeffnen::Os`].
    fn lauf_ordner_oeffnen(&self, pfad: &Path, leser: &str) -> Result<Self::LaufOrdner, Oeffnen>;

    /// Step 3: opens the settings file for reading, as under Unix without a check of owner or list (`ablauf.rs`,
    /// `einstellungen_lesen`). `None` for every error.
    fn einstellungen_oeffnen(&self, pfad: &Path) -> Option<Self::Datei>;

    /// Step 4b: the company default at `pfad` (`%ProgramData%\agent-workbench\admin\firmenvorgabe.json`) through the reader of
    /// the crate `vorgabe-leser` with the owner of the delivered build (`vorgabe_leser::Eigner::helfer`): the level, the folder
    /// `admin\` and the file with a protected list, owned by the administrators or `SYSTEM`, read by the group of the users.
    ///
    /// `Ok(None)` ("fehlt") only when exactly the open of the file fails with `ERROR_FILE_NOT_FOUND` after the level and the
    /// folder passed their checks (`vorgabe_leser::pruefen_oder_fehlt`; decision of the orchestrator, 04.12.2026).
    ///
    /// # Errors
    /// `firmenvorgabe.datei_unsicher` for every other refusal of the open, `firmenvorgabe.ladefehler` for the bytes (H4).
    fn firmenvorgabe(
        &self,
        pfad: &str,
    ) -> Result<Option<regelebenen::vorgabe::Firmenvorgabe>, regelebenen::vorgabe::Vorgabefehler>;

    /// Step 4b: the clock of the choice in milliseconds since 1970. `None` when it cannot be read (then nothing is checked).
    fn jetzt_ms(&self) -> Option<i64>;

    /// Step 4b, only with `--worker`: the list of the harness `harness` for `route` after contract `modellwahl`
    /// (`modellwahl::liste_fuer` in its Windows form: for `copilot` the file of the holder below `%ProgramData%`, for `pi` and
    /// `opencode` the measurement of the target of the local route with the key file `schluessel`). `None` when there is none.
    fn modellliste(
        &self,
        harness: &str,
        route: &einstellungen::Route,
        schluessel: Option<&Path>,
        jetzt_ms: i64,
    ) -> Option<modellwahl::Liste>;
}

/// The whole program under Windows against the system `sys`. `args` are the arguments without the program name, `namen` the
/// names of the own environment. Returns the end: a fault before the starter, or the exit code of the starter
/// ([`uebergabe::Ende`]). With `--meldung` and a connection, exactly one line goes to the service: the line of the fault, or
/// `laeuft` once the process of the starter is there ([`uebergabe::uebergeben`]); without a connection the fault is
/// `lauf.meldung_fehlt` and only the line on standard error remains (the caller writes the line of every fault).
#[must_use]
pub fn lauf<S, I, N>(sys: &S, args: &[OsString], namen: I) -> uebergabe::Ende
where
    S: WinSystem,
    I: IntoIterator<Item = N>,
    N: AsRef<OsStr>,
{
    use uebergabe::Ende;
    // step 0, before everything else
    if crate::tls_gesetzt(namen) {
        return Ende::Fehler(Fehler::TlsUmgebung);
    }
    // step 1: the arguments, before any file or connection
    let (meldung_pfad, worker, startdatei) = match crate::aufruf::aufruf_lesen(args) {
        Ok(a) => a,
        Err(f) => return Ende::Fehler(f),
    };
    // step 1: the report, the first step after the arguments
    let mut klient = match meldung_pfad {
        None => None,
        Some(p) => match sys.verbinden(p) {
            Ok(k) => Some(k),
            Err(art) => return Ende::Fehler(art.fehler()),
        },
    };
    match vorbereiten(sys, Path::new(startdatei), worker) {
        Err(fehler) => {
            // a fault before the starter: its one line, then the wait for the receipt
            if let Some(k) = klient.as_mut() {
                let _ = fehler_melden(k, &fehler);
            }
            Ende::Fehler(fehler)
        }
        Ok(mut bereit) => {
            // step 8: the starter in the working folder; the helpers, the connection of step 6c and the handles of steps 5
            // to 6b stay open until it ends
            let ladeprobe = bereit
                .gestartet
                .marke
                .as_ref()
                .map(|marke| uebergabe::Ladeprobe {
                    marke,
                    steuer: &mut bereit.steuer,
                });
            let (ende, job_leer) = uebergeben_oder_zurueck(
                sys,
                &bereit.gestartet.argv,
                Path::new(&bereit.bis.ordner.endpfad),
                &bereit.gestartet.umgebung,
                klient,
                ladeprobe,
                bereit.zurueck.as_ref(),
            );
            // the work of the agent comes to the person while the helpers of the session still run; the code of the agent stays
            if let Some(g) = &mut bereit.git {
                let kurz = git::Kurz::neu(sys, &bereit.gestartet, &bereit.bis.ordner.endpfad);
                sys.git_melden(&kurz.nach_harness(g, &ende, job_leer));
            }
            // the files of `pi` of the session, after the end of the starter (or after a starter that did not come into being), only
            // when no process of the job of the run can live any more; otherwise they stay and a line says so (a process of the
            // container could still change the tree while it is removed)
            if let Some(h) = &bereit.gestartet.harnessordner {
                if job_leer {
                    sitzung::raeumen(sys, h);
                } else {
                    sitzung::rest_melden(sys, h);
                }
            }
            // the end of the session: the helpers end first, then the folder of the exit of a cloud route and the copy of its
            // CA go (decision of the orchestrator, 11.12.2026); what stays does not change the end of the starter, and the next
            // cloud start removes the folder
            let reste = bereit.gestartet.reste.take();
            drop(bereit);
            if let Some(r) = reste {
                let _ = modellweg::sitzung_raeumen(sys, r);
            }
            ende
        }
    }
}

/// Step 8: starts the starter ([`uebergabe::uebergeben`]). When its process does not come into being (69 `lauf.harness_fehlt`
/// with the job empty), the conversation that step 8 renamed goes back to the predecessor ([`crate::gespraech_win::zurueck`]),
/// before the helpers end. Once the starter ran, nothing goes back, also not after 69 without the mark of loading (the job may
/// still hold a process): the conversation belongs to the new session.
fn uebergeben_oder_zurueck<S, K, W>(
    sys: &S,
    argv: &[String],
    ordner: &Path,
    umgebung: &[(String, String)],
    klient: Option<K>,
    ladeprobe: Option<uebergabe::Ladeprobe<'_, W>>,
    zurueck: Option<&Zurueck>,
) -> (uebergabe::Ende, bool)
where
    S: WinSystem,
    K: Meldeweg,
    W: steuer::Steuerweg,
{
    let (ende, job_leer) = uebergabe::uebergeben(sys, argv, ordner, umgebung, klient, ladeprobe);
    if let (uebergabe::Ende::Fehler(Fehler::HarnessFehlt), true, Some(z)) =
        (&ende, job_leer, zurueck)
    {
        z.zurueck(sys);
    }
    (ende, job_leer)
}

/// A conversation step 8 renamed from `alt` to `neu` in `gespraeche`, to be renamed back when the starter does not start.
struct Zurueck {
    /// `gespraeche` of the own configuration.
    gespraeche: std::path::PathBuf,
    /// The new session.
    neu: String,
    /// The predecessor.
    alt: String,
    /// The way of the conversation between `neu` and the session folder.
    weg: Option<sitzung::Gespraechsweg>,
}

impl Zurueck {
    /// Brings the conversation back from the session folder, then renames it to the predecessor. When it cannot be brought back, the
    /// name stays: the match of a later start looks for its place at rest under the name of this session
    /// ([`sitzung::verwaiste_raeumen`]).
    fn zurueck<S: WinSystem>(&self, sys: &S) {
        if self
            .weg
            .as_ref()
            .is_none_or(|w| sitzung::gespraech_zurueckgeben(sys, w))
        {
            crate::gespraech_win::zurueck(sys, &self.gespraeche, &self.neu, &self.alt);
        }
    }
}

/// Step 8, the last part before the starter: the conversation of this session moves into the session folder with the rights of
/// the container `sid` ([`sitzung::gespraech_holen`]). After a fault everything goes back: the conversation, its name and the
/// session folder; the start never goes on with another conversation or with none. Nothing to do without a conversation.
///
/// # Errors
/// `lauf.fortsetzung_kaputt` (65) for a conversation of a predecessor, also when its folder `zustand` is missing (its session may
/// still hold it), redirected or open to others; `lauf.intern` (70) for the empty one of a new start.
fn gespraech_einziehen<S: WinSystem>(
    sys: &S,
    h: Option<&sitzung::Harnessordner>,
    sid: &str,
    zurueck: Option<&Zurueck>,
) -> Result<(), Fehler> {
    let Some(h) = h else { return Ok(()) };
    if h.gespraech
        .iter()
        .all(|w| sitzung::gespraech_holen(sys, w, sid))
    {
        return Ok(());
    }
    if let Some(z) = zurueck {
        z.zurueck(sys);
    }
    sitzung::raeumen(sys, h);
    Err(match zurueck {
        Some(_) => Fehler::FortsetzungKaputt,
        None => Fehler::Intern,
    })
}

/// After a short git call before the harness that refuses: every run of the short enclosure has ended with its job, so the files
/// of the session go; then the helpers end, and after them the rest of a cloud route goes.
fn abbrechen<S: WinSystem>(
    sys: &S,
    mut gestartet: sitzung::Gestartet<
        <S as hilfe::HilfeSystem>::Hilfe,
        <S as modellweg::AusgangSystem>::Marke,
    >,
) {
    if let Some(h) = &gestartet.harnessordner {
        sitzung::raeumen(sys, h);
    }
    let reste = gestartet.reste.take();
    drop(gestartet);
    if let Some(r) = reste {
        let _ = modellweg::sitzung_raeumen(sys, r);
    }
}

/// What the start holds while the starter runs: the conversation renamed in step 8, the helpers of steps 7a and 7b with the argv
/// and the environment of step 8, the connection of step 6c, and the open working folder and the open folders of the enclosure
/// file of steps 5 to 6b. The fields end in this order.
struct Bereit<S: WinSystem> {
    /// The git folder of the agent with its lock; `None` without the key `ausfuhrtor`.
    git: Option<crate::git_ordner::Einrichtung>,
    /// Step 8: the conversation of the predecessor, renamed.
    zurueck: Option<Zurueck>,
    /// Steps 7a to 8.
    gestartet: sitzung::Gestartet<
        <S as hilfe::HilfeSystem>::Hilfe,
        <S as modellweg::AusgangSystem>::Marke,
    >,
    /// The connection of step 6c; with it the start ends the run of `pi` without its mark of loading.
    steuer: <S as steuer::SteuerSystem>::Steuer,
    /// Steps 5 to 6b.
    bis: Bis6b<
        <S as crate::ordnerschritte::OrdnerSystem>::Griff,
        <S as einschluss::konfig_windows::Ordner>::Griff,
    >,
}

/// Steps 2 to 8 up to the start of the starter; with `worker` step 4b reads the list of the harness
/// ([`WinSystem::modellliste`]). After steps 2 to 6b ([`bis_6b`]) come steps 6c and 6d with the folder key of step 6b
/// ([`steuer::schritte_6c_6d`]), the grants of step 6d ([`sitzung::freigaben_setzen`]) for the SID of the project on the final
/// path of the working folder and the program folders of the enclosure file, and steps 7a to 8
/// ([`sitzung::schritte_7a_bis_8`]). The folder of the person of step 3 stays open up to the end of the grants, the last
/// check; the handles of steps 5 to 6b stay open with the answer.
///
/// # Errors
/// The fault of the first step that refuses.
fn vorbereiten<S: WinSystem>(
    sys: &S,
    startdatei: &Path,
    worker: bool,
) -> Result<Bereit<S>, Fehler> {
    let Lage {
        personenordner,
        konfig,
        gelesen,
        firma,
        geprueft,
        bis,
    } = bis_6b(sys, startdatei, worker)?;
    // steps 6c and 6d up to the grants
    let (steuer, projekt) = steuer::schritte_6c_6d(sys, &bis.schluessel)?;
    // step 6d, the grants
    sitzung::freigaben_setzen(
        sys,
        &projekt.sid,
        &bis.ordner.endpfad,
        &bis.einschluss.datei.programmordner,
    )?;
    // the git folder of the agent, after the grants so that the clone inherits the one of the working folder
    let mut git = git::einrichten(
        sys,
        &git::Eingabe {
            konfig: &konfig,
            angaben: geprueft.start.git(),
            arbeitsordner: Path::new(&bis.ordner.endpfad),
            sid: &projekt.sid,
        },
    )?;
    // the end of the checks
    drop(personenordner);
    let start = &geprueft.start;
    let route = {
        use start::Startform;
        gelesen.einst.route(start.route()).ok_or(Fehler::Intern)?
    };
    // steps 7a to 8; the randomness of the search pipe and of the mark of loading of `pi` comes from the source of the marks of
    // step 5b, drawn apart
    let marke = crate::ordnerschritte::OrdnerSystem::zufall(sys);
    let gespraech = crate::gespraech_win::wahl(start, bis.fortsetzung.as_ref(), || {
        crate::ordnerschritte::OrdnerSystem::zufall(sys)
    })?;
    let mut gestartet = sitzung::schritte_7a_bis_8(
        sys,
        &sitzung::Eingabe {
            konfig: &konfig,
            start,
            einst: &gelesen.einst,
            route,
            projekt: &projekt,
            arbeitsordner: &bis.ordner.endpfad,
            ordnerschluessel: &bis.schluessel,
            programmordner: &bis.einschluss.datei.programmordner,
            denkt: geprueft.denkt,
            marke: marke.as_deref(),
            // as under Linux only a loaded company default carries a price; every other state gives none
            firma: match &firma {
                crate::ziele::admin::Firmenstand::Da(stand) => Some(stand),
                _ => None,
            },
            gespraech: gespraech.as_ref(),
        },
        crate::ordnerschritte::OrdnerSystem::zufall(sys).as_deref(),
    )?;
    if let Some(g) = &mut git {
        gestartet.umgebung.extend(git::umgebung(g));
        let vorher = git::Kurz::neu(sys, &gestartet, &bis.ordner.endpfad).vor_harness(g);
        match vorher {
            Ok(text) => sys.git_melden(&text),
            Err(f) => {
                abbrechen(sys, gestartet);
                return Err(f);
            }
        }
    }
    // step 8, the conversation: the last step before the start of the starter; a fault here ends the helpers with `gestartet`
    let zurueck = crate::gespraech_win::bereitstellen(
        sys,
        &konfig.gespraeche,
        start,
        bis.fortsetzung.as_ref(),
        gespraech.as_ref().map(|g| g.kennung.as_str()),
    )
    .inspect_err(|_| {
        if let Some(h) = &gestartet.harnessordner {
            sitzung::raeumen(sys, h);
        }
    })?
    .map(|alt| Zurueck {
        gespraeche: konfig.gespraeche.clone(),
        neu: start.sitzung().to_owned(),
        alt,
        weg: gestartet
            .harnessordner
            .as_ref()
            .and_then(|h| h.gespraech.first().cloned()),
    });
    gespraech_einziehen(
        sys,
        gestartet.harnessordner.as_ref(),
        &projekt.sid,
        zurueck.as_ref(),
    )?;
    Ok(Bereit {
        git,
        zurueck,
        gestartet,
        steuer,
        bis,
    })
}

pub mod git;
pub mod hilfe;
pub mod modellweg;
pub mod sitzung;
pub mod steuer;
pub mod uebergabe;

/// What steps 2 to 6b leave: the folder of the person of step 3, held open, the own configuration, the settings, the checked
/// start, and the answer of steps 5 to 6b.
struct Lage<S: WinSystem> {
    /// The folder of the person of step 3.
    personenordner: Personenordner<<S as WinSystem>::LaufOrdner>,
    /// The own configuration of step 3.
    konfig: crate::konfig_form::Konfig,
    /// The settings of step 3.
    gelesen: crate::konfig_form::GeleseneEinstellungen,
    /// The state of the company default of step 4b, read once; step 7b takes the price of the local route from it.
    firma: crate::ziele::admin::Firmenstand,
    /// The start of steps 4 to 4b.
    geprueft: crate::route_pruefung::Geprueft,
    /// Steps 5 to 6b.
    bis: Bis6b<
        <S as crate::ordnerschritte::OrdnerSystem>::Griff,
        <S as einschluss::konfig_windows::Ordner>::Griff,
    >,
}

/// Steps 2 to 6b in order: the start file, the folder of the person, the own configuration and the settings file, steps 4 to
/// 4b, then the chain [`schritte_5_bis_6b`] with the input of step 5 from the checked start. The folder of the person stays
/// open through step 6a, which reads `einschluss.json` from it.
fn bis_6b<S: WinSystem>(sys: &S, startdatei: &Path, worker: bool) -> Result<Lage<S>, Fehler> {
    use start::Startform;
    // step 2
    let text = startdatei_lesen(sys, startdatei)?;
    // before step 3: the drive of the system in the session, then the places of stage 11 and step 6b, taken once for the run
    let orte = orte_nehmen(sys)?;
    // step 3: first the folder of the person and the own configuration, then the settings file, whose path stands in it
    let (personenordner, konfig, gelesen) = konfig_und_einstellungen(sys)?;
    let ort = &personenordner.ort;
    // steps 4, the lock of auto, 4a and 4b
    // the company default below the level from `winsys::programmdaten` (contract 2, "Bezug"), read once for the whole run
    let firma = firma_lesen(sys, ort, &gelesen);
    let geprueft = route_pruefen_mit(sys, &text, ort, &konfig, &gelesen, &firma, worker)?;
    let einst = &gelesen.einst;
    let start = &geprueft.start;
    let route = einst.route(start.route()).ok_or(Fehler::Intern)?;
    // the folder of step 5c: the parent folder of the start file, without `canonicalize`, since the path has the form of
    // step 2; a start file without one fails the check of 5c (unreachable in practice: step 2 opens only a local file path)
    let startordner = startordner(startdatei).ok_or(Fehler::StartordnerBelegt)?;
    let startordner = startordner.as_path();
    // steps 5 to 6b
    let bis = schritte_5_bis_6b(
        sys,
        &crate::ordnerschritte::Eingabe {
            arbeitsordner: start.arbeitsordner(),
            marker: start.marker().is_some(),
            kunde: start.kunde(),
            klasse: route.klasse(),
            klassen: einst.klassen(),
            zustand: &konfig.zustand,
            startordner,
        },
        crate::marke_win::SPERR_FRIST,
        &orte,
        // step 5d, at its place of the contract: after 5c, before 6a and before any child
        || {
            crate::gespraech_win::pruefen(
                sys,
                &crate::gespraech_win::Eingabe {
                    gespraeche: &konfig.gespraeche,
                    start,
                    fortsetzbar: crate::gespraech_win::fortsetzbar(start.harness()),
                },
            )
        },
    )?;
    Ok(Lage {
        personenordner,
        konfig,
        gelesen,
        firma,
        geprueft,
        bis,
    })
}

// ---- Before step 3: the drive of the system and the places of stage 11 and step 6b ------------------------------------------

/// The places of stage 11 and step 6b, read once per run before step 3 and held for it (decision of the orchestrator,
/// 02.12.2026, condition 2): both forms of the protected folders ([`crate::einschlussdatei::schutzordner`]) and the data folders
/// of the workbench ([`crate::arbeitsordner_win::ArbeitsordnerSystem::datenordner`]). Their final paths come from handles opened
/// through the global DOS devices (`winsys::global_ordner_oeffnen`). A fault of the reading is kept and ends the start at the
/// step that uses the place, as before: 6a or 6b (b), 69 `lauf.einschluss_fehlt`. So the codes and the order of the refusals stay,
/// and no place is opened a second time. alt: each place opened in its step, through the DOS devices of the logon session.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Orte {
    /// Stage 11: the protected folders, in both forms.
    pub schutz: Result<einschluss::konfig_windows::Schutzordner, crate::einschlussdatei::Grund>,
    /// Step 6b (b): the two data folders of the workbench.
    pub daten: Result<[String; 2], crate::datenordner::DatenordnerFehler>,
}

impl Orte {
    /// Reads the places from the system: the protected folders first, then the data folders; each once.
    pub fn nehmen<S>(sys: &S) -> Orte
    where
        S: crate::arbeitsordner_win::ArbeitsordnerSystem + crate::einschlussdatei::EinschlussSystem,
    {
        Orte {
            schutz: crate::einschlussdatei::schutzordner(sys),
            daten: sys.datenordner(),
        }
    }
}

/// Before step 3: the logon session must have no own target for the drive of the system ([`WinSystem::systemlaufwerk_global`]),
/// then the places of stage 11 and step 6b are read once ([`Orte::nehmen`]). An own target, or a check that fails, ends the start
/// with 78 `lauf.ort_fremd` before step 3, before any place is opened (decision of the orchestrator, 02.12.2026, condition 2).
///
/// # Errors
/// `lauf.ort_fremd` (78).
pub fn orte_nehmen<S: WinSystem>(sys: &S) -> Result<Orte, Fehler> {
    if !sys.systemlaufwerk_global() {
        return Err(Fehler::OrtFremd);
    }
    Ok(Orte::nehmen(sys))
}

/// The folder of step 5c: the parent folder of the start file `startdatei` by the path rule of Windows, cut at the last `\`
/// without `canonicalize` (a drive root keeps its `\`). The same on every system, since `Path::parent` knows `\` only under
/// Windows. `None` when the start file has no parent folder of the form of a local Windows path.
#[must_use]
pub fn startordner(startdatei: &Path) -> Option<std::path::PathBuf> {
    let (eltern, name) = startdatei.to_str()?.rsplit_once('\\')?;
    if name.is_empty() {
        return None;
    }
    let eltern = if eltern.len() == 2 && eltern.ends_with(':') {
        format!("{eltern}\\")
    } else {
        eltern.to_owned()
    };
    (winpfad::ist_windows_pfad(&eltern) || winpfad::ist_laufwerkswurzel(&eltern))
        .then(|| std::path::PathBuf::from(eltern))
}

/// Step 2: opens the start file with the check of [`WinSystem::startdatei_oeffnen`] and reads at most
/// [`crate::START_LESEN_MAX`] bytes (a longer file is cut there and stage 1 of contract 1 refuses it).
///
/// # Errors
/// The fault of [`Oeffnen::fehler`]; `lauf.datei_unlesbar` when the file cannot be read.
pub fn startdatei_lesen<S: WinSystem>(sys: &S, pfad: &Path) -> Result<Vec<u8>, Fehler> {
    let datei = sys.startdatei_oeffnen(pfad).map_err(Oeffnen::fehler)?;
    let mut text = Vec::new();
    datei
        .take(crate::START_LESEN_MAX)
        .read_to_end(&mut text)
        .map_err(|_| Fehler::DateiUnlesbar)?;
    Ok(text)
}

// ---- Step 3: the own configuration and the settings file; the reader of the default of the firm for step 4a ---------------

/// The place of the own files of the person under Windows (decision of the orchestrator, 01.12.2026, F1): the folder
/// `%ProgramData%\agent-workbench\lauf\<SID>` ([`crate::konfig_form::ordner_windows`]) and the SID that reads its files.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ort {
    /// The level `%ProgramData%\agent-workbench` above it ([`crate::konfig_form::ebene_windows`]).
    pub ebene: String,
    /// The folder of `lauf.json` and `vorgabe.json`.
    pub ordner: String,
    /// The text of the own SID, the one reader of the files.
    pub sid: String,
}

impl Ort {
    /// The own configuration, `<ordner>\lauf.json`.
    #[must_use]
    pub fn konfig(&self) -> std::path::PathBuf {
        crate::konfig_form::datei_windows(&self.ordner, crate::konfig_form::KONFIG_NAME)
    }

    /// The default of the firm, `<ordner>\vorgabe.json`.
    #[must_use]
    pub fn vorgabe(&self) -> std::path::PathBuf {
        crate::konfig_form::datei_windows(&self.ordner, crate::konfig_form::VORGABE_NAME)
    }
}

/// The place of the own files from the system: `%ProgramData%` and the own SID, never the environment. `None` when either
/// call fails or the folder has no form of a Windows path; the order ends then with 78 `lauf.ort_fremd` (decision of the
/// orchestrator, 02.12.2026; alt: 78 `lauf.konfig_fehlt`).
#[must_use]
pub fn ort<S: WinSystem>(sys: &S) -> Option<Ort> {
    let programmdaten = sys.programmdaten()?;
    let sid = sys.eigene_sid()?;
    let ebene = crate::konfig_form::ebene_windows(&programmdaten)?;
    let ordner = crate::konfig_form::ordner_windows(&programmdaten, &sid)?;
    Some(Ort { ebene, ordner, sid })
}

/// Step 3, the own configuration: `lauf.json` in the folder of [`ort`], kept by the administrators and only read by the person,
/// at most [`crate::konfig_form::KONFIG_MAX`] bytes, with the keys and checks of the Unix form and every path after
/// `winpfad::ist_windows_pfad`.
///
/// # Errors
/// `lauf.konfig_fehlt` (78) when the file or a folder above it is missing; `lauf.ort_fremd` (78) when the level or the file lies
/// on another volume than the folder of Windows ([`Oeffnen::unter_der_ebene`]); `lauf.konfig_kaputt` (78) for every other refusal: an owner who is not the
/// administrators or `SYSTEM` (also the person), a right of the person to write, an unknown entry of the list, a junction or link,
/// no file, an error of the system, a file over the limit, a text that breaks the form. Before the file the level
/// [`Ort::ebene`] is checked with [`WinSystem::ebene_oeffnen`] (decision of the orchestrator, 01.12.2026): a missing level is
/// `lauf.konfig_fehlt`, every other refusal (a reparse point or a redirection, another owner than the administrators or
/// `SYSTEM`, an open list) `lauf.konfig_kaputt`; both 78.
pub fn konfig_lesen<S: WinSystem>(
    sys: &S,
    ort: &Ort,
) -> Result<crate::konfig_form::Konfig, Fehler> {
    sys.ebene_oeffnen(Path::new(&ort.ebene))
        .map_err(|e| e.unter_der_ebene(Fehler::KonfigFehlt, Fehler::KonfigKaputt))?;
    let datei = sys
        .verwaltet_oeffnen(&ort.konfig(), &ort.sid)
        .map_err(|e| e.unter_der_ebene(Fehler::KonfigFehlt, Fehler::KonfigKaputt))?;
    let text = crate::konfig_form::begrenzt_lesen(datei, crate::konfig_form::KONFIG_MAX)
        .ok_or(Fehler::KonfigKaputt)?;
    crate::konfig_form::lesen_text_windows(&text).ok_or(Fehler::KonfigKaputt)
}

/// Right after the own configuration is read (step 3), before the settings file and before every process, profile, right and
/// folder: the key `ausfuhrtor` ends the start under Windows, in every form that [`crate::konfig_form`] takes. The git folder of
/// the agent (contract windows-einschluss, addendum 15.12.2026) is not built under Windows yet; without this refusal a project with
/// the gate would start like one without it, with no gate and no hint. Only a green VM with the git folder of the agent lifts
/// it.
///
/// # Errors
/// `lauf.ausfuhrtor_windows` (69) when the configuration holds the key and the way is not `offen` ([`git::offen`]).
pub fn ausfuhrtor_absagen(konfig: &crate::konfig_form::Konfig, offen: bool) -> Result<(), Fehler> {
    if konfig.ausfuhrtor.is_some() && !offen {
        return Err(Fehler::AusfuhrtorWindows);
    }
    Ok(())
}

/// Step 3, the settings file named by the own configuration, read like under Unix (`ablauf.rs`, `einstellungen_lesen`).
///
/// # Errors
/// `lauf.einst_unlesbar` (78) when it cannot be opened or read; the `einst.*` code of contract 2 otherwise.
pub fn einstellungen_lesen<S: WinSystem>(
    sys: &S,
    pfad: &Path,
) -> Result<crate::konfig_form::GeleseneEinstellungen, Fehler> {
    let datei = sys
        .einstellungen_oeffnen(pfad)
        .ok_or(Fehler::EinstUnlesbar)?;
    crate::konfig_form::einstellungen_aus(datei)
}

/// The folder of the person after step 3 (decision of the orchestrator, 01.12.2026): its place and its open handle from
/// [`WinSystem::lauf_ordner_oeffnen`]. The order keeps this value next to the answer of steps 5 to 6b until the end of the
/// checks, so the handle is held while `lauf.json` (step 3), `vorgabe.json` (step 4a) and `einschluss.json` (step 6a) are
/// opened and read, and nobody renames or replaces the folder in between.
#[derive(Debug)]
pub struct Personenordner<L> {
    /// The place: the folder and the own SID.
    pub ort: Ort,
    /// The open folder, held as long as this value lives.
    pub griff: L,
}

/// Step 3, the folder of the person: opens it once with [`WinSystem::lauf_ordner_oeffnen`] and the own SID as the reader,
/// before any file in it is read.
///
/// # Errors
/// As for `lauf.json`: `lauf.konfig_fehlt` (78) when the folder or a folder above it is missing; `lauf.ort_fremd` (78) when it
/// lies on another volume than the folder of Windows; `lauf.konfig_kaputt` (78) for every other refusal (an owner who is not the
/// administrators or `SYSTEM`, a right of the person to write or delete, an unknown entry of the list, a junction or link, no
/// folder, an error of the system).
pub fn personenordner_oeffnen<S: WinSystem>(
    sys: &S,
    ort: Ort,
) -> Result<Personenordner<S::LaufOrdner>, Fehler> {
    let griff = sys
        .lauf_ordner_oeffnen(Path::new(&ort.ordner), &ort.sid)
        .map_err(|e| e.unter_der_ebene(Fehler::KonfigFehlt, Fehler::KonfigKaputt))?;
    Ok(Personenordner { ort, griff })
}

/// Step 3 as a whole: the place, the folder of the person held open, the own configuration and the settings file.
///
/// # Errors
/// As [`personenordner_oeffnen`], [`konfig_lesen`] and [`einstellungen_lesen`]; without a place ([`ort`]) 78 `lauf.ort_fremd`.
pub fn konfig_und_einstellungen<S: WinSystem>(
    sys: &S,
) -> Result<
    (
        Personenordner<S::LaufOrdner>,
        crate::konfig_form::Konfig,
        crate::konfig_form::GeleseneEinstellungen,
    ),
    Fehler,
> {
    let ort = ort(sys).ok_or(Fehler::OrtFremd)?;
    let ordner = personenordner_oeffnen(sys, ort)?;
    let konfig = konfig_lesen(sys, &ordner.ort)?;
    ausfuhrtor_absagen(&konfig, sys.tor_offen())?;
    let einst = einstellungen_lesen(sys, &konfig.einstellungen)?;
    Ok((ordner, konfig, einst))
}

/// The default of the firm under Windows for step 4a: `vorgabe.json` in the folder of [`ort`], kept by the administrators and
/// only read by the person, at most [`crate::konfig_form::VORGABE_MAX`] bytes, as settings of contract 2. Step 4a calls it once
/// its Windows form is there; the intersection rule (`ziele::vorgabe::pruefen`) is the same as under Unix.
///
/// # Errors
/// `lauf.vorgabe_fehlt` (78) when the file or a folder above it is missing; `lauf.ort_fremd` (78) when it lies on another volume
/// than the folder of Windows; `lauf.vorgabe_unsicher` (78) for every other
/// refusal of the open (owner, list, redirection, no file, an error of the system) and for a file over the limit or one that
/// cannot be read; `lauf.vorgabe_kaputt` (78) when the text breaks contract 2.
pub fn vorgabe_lesen<S: WinSystem>(
    sys: &S,
    ort: &Ort,
) -> Result<einstellungen::Einstellungen, Fehler> {
    let datei = sys
        .verwaltet_oeffnen(&ort.vorgabe(), &ort.sid)
        .map_err(|e| e.unter_der_ebene(Fehler::VorgabeFehlt, Fehler::VorgabeUnsicher))?;
    let text = crate::konfig_form::begrenzt_lesen(datei, crate::konfig_form::VORGABE_MAX)
        .ok_or(Fehler::VorgabeUnsicher)?;
    einstellungen::lesen(&text).map_err(|_| Fehler::VorgabeKaputt)
}

// ---- Steps 4, the lock of auto, 4a and 4b: the checks of `route_pruefung` with the readers of Windows -----------------------

/// Steps 4 to 4b under Windows: the same checks in the same order as under Unix ([`crate::route_pruefung::pruefen`]), with the
/// path rule of Windows for `arbeitsordner` (a POSIX path is 65 `start.ordner_ungueltig`), the default of the firm from
/// [`vorgabe_lesen`], the company default from [`WinSystem::firmenvorgabe`] below the level of `ort` for the values of the
/// admins and, only with `worker`, the list of [`WinSystem::modellliste`] at the clock of [`WinSystem::jetzt_ms`].
/// Without `worker` no list is read and the clock is not asked.
///
/// # Errors
/// The codes of [`crate::route_pruefung::pruefen`] and of [`vorgabe_lesen`].
pub fn route_pruefen<S: WinSystem>(
    sys: &S,
    text: &[u8],
    ort: &Ort,
    konfig: &crate::konfig_form::Konfig,
    gelesen: &crate::konfig_form::GeleseneEinstellungen,
    worker: bool,
) -> Result<crate::route_pruefung::Geprueft, Fehler> {
    let firma = firma_lesen(sys, ort, gelesen);
    route_pruefen_mit(sys, text, ort, konfig, gelesen, &firma, worker)
}

/// The state of the company default below the level of `ort` ([`WinSystem::firmenvorgabe`] at `<ebene>\admin\firmenvorgabe.json`),
/// mapped with the classes of the settings ([`crate::ziele::firma::abbilden`]). The run reads it once: step 4b takes the values of
/// the admins from it ([`route_pruefen_mit`]) and step 7b the price of the local route (contract `modellweg`, section 8a).
#[must_use]
pub fn firma_lesen<S: WinSystem>(
    sys: &S,
    ort: &Ort,
    gelesen: &crate::konfig_form::GeleseneEinstellungen,
) -> crate::ziele::admin::Firmenstand {
    crate::ziele::firma::abbilden(
        sys.firmenvorgabe(&crate::ziele::firma::pfad_windows(&ort.ebene)),
        gelesen.einst.klassen(),
    )
}

/// [`route_pruefen`] with the state of the company default `firma` that the caller read ([`firma_lesen`]), so the run reads the
/// file once and uses the same state in step 4b and in step 7b.
///
/// # Errors
/// The codes of [`crate::route_pruefung::pruefen`] and of [`vorgabe_lesen`].
pub fn route_pruefen_mit<S: WinSystem>(
    sys: &S,
    text: &[u8],
    ort: &Ort,
    konfig: &crate::konfig_form::Konfig,
    gelesen: &crate::konfig_form::GeleseneEinstellungen,
    firma: &crate::ziele::admin::Firmenstand,
    worker: bool,
) -> Result<crate::route_pruefung::Geprueft, Fehler> {
    let quelle = |start: &start::Startdatei,
                  route: &einstellungen::Route,
                  konfig: &crate::konfig_form::Konfig,
                  jetzt: i64| {
        use start::Startform;
        let schluessel = konfig
            .schluessel
            .get(route.schluessel())
            .map(std::path::PathBuf::as_path);
        sys.modellliste(start.harness(), route, schluessel, jetzt)
    };
    crate::route_pruefung::pruefen(
        text,
        start::Pfadform::Windows,
        &gelesen.einst,
        konfig,
        || vorgabe_lesen(sys, ort),
        // the values of the admins against the Soll of the loader, with the bytes step 3 read and checked
        Some(crate::ziele::admin::Bezug {
            datei: &gelesen.bytes,
            firma,
        }),
        worker.then_some(&quelle),
        || sys.jetzt_ms(),
    )
}

// ---- Step 6a: the enclosure file -------------------------------------------------------------------------------------------

/// Step 6a (contract windows-einschluss): the enclosure file of the person through stages 1 to 13 by
/// [`crate::einschlussdatei::pruefen`], with the protected folders `schutz` read before step 3 ([`Orte::schutz`]).
/// [`schritte_5_bis_6b`] calls it right after step 5 and keeps the answer, whose open folders it holds until the enclosure stands.
///
/// # Errors
/// `lauf.einschluss_fehlt` (69) for every fault; the reason ([`crate::einschlussdatei::Grund`]) is not shown.
pub fn einschluss_lesen<S: crate::einschlussdatei::EinschlussSystem>(
    sys: &S,
    schutz: &Result<einschluss::konfig_windows::Schutzordner, crate::einschlussdatei::Grund>,
) -> Result<crate::einschlussdatei::Einschluss<S::Griff>, Fehler> {
    crate::einschlussdatei::pruefen(sys, schutz).map_err(crate::einschlussdatei::Grund::fehler)
}

// ---- Steps 5 to 6b: the working folder, the enclosure file and the working folder against the project roots ---------------

/// Step 6b (contract windows-einschluss): the open working folder of step 5 against the project roots of step 6a and the data
/// folders `daten` of the workbench read before step 3 ([`Orte::daten`]), and its folder key, by
/// [`crate::arbeitsordner_win::pruefen`].
///
/// # Errors
/// `lauf.einschluss_fehlt` (69) for every fault; the reason ([`crate::arbeitsordner_win::Grund`]) is not shown.
pub fn arbeitsordner_pruefen<S, W>(
    sys: &S,
    ordner: &crate::ordnerschritte::Ordner<<S as crate::ordnerschritte::OrdnerSystem>::Griff>,
    wurzeln: &[W],
    daten: &Result<[String; 2], crate::datenordner::DatenordnerFehler>,
) -> Result<String, Fehler>
where
    S: crate::arbeitsordner_win::ArbeitsordnerSystem,
    W: AsRef<str>,
{
    crate::arbeitsordner_win::pruefen(sys, ordner, wurzeln, daten)
        .map_err(crate::arbeitsordner_win::Grund::fehler)
}

/// What steps 5 to 6b leave for steps 6c and 6d: the open working folder, the enclosure file with its open folders, and the
/// folder key. The handles stay open as long as this value lives; 6d gives the program folders their rights through them.
#[derive(Debug)]
pub struct Bis6b<O, E> {
    /// The open working folder of step 5 with its final path.
    pub ordner: crate::ordnerschritte::Ordner<O>,
    /// The checked enclosure file of step 6a, its folders held open.
    pub einschluss: crate::einschlussdatei::Einschluss<E>,
    /// The folder key of step 6b, 64 lower-case hex characters.
    pub schluessel: String,
    /// Step 5d: the conversation of the predecessor, `None` for a new start.
    pub fortsetzung: Option<crate::gespraech_form::Fortsetzung>,
}

/// Steps 5 to 6b in order: steps 5 to 5c ([`crate::ordnerschritte::pruefen`] with the time limit `frist` of the lock of the
/// mark), step 5d (`schritt_5d`, in the order [`crate::gespraech_win::pruefen`]), step 6a ([`einschluss_lesen`]) and step 6b ([`arbeitsordner_pruefen`]) with the project roots of 6a and the places
/// `orte` read before step 3 ([`orte_nehmen`]). The first fault ends the chain; the handles opened up to it are closed then.
///
/// After step 4b, the order calls it with the input of step 5 (`startordner`: the parent folder of the start file, without
/// `canonicalize`, since the path has the form of step 2) and gets the start to step 6c ([`steuer::schritte_6c_6d`]).
///
/// # Errors
/// The codes of [`crate::ordnerschritte::pruefen`] and of `schritt_5d`; `lauf.einschluss_fehlt` (69) for every fault of 6a and 6b.
pub fn schritte_5_bis_6b<S>(
    sys: &S,
    eingabe: &crate::ordnerschritte::Eingabe<'_>,
    frist: Duration,
    orte: &Orte,
    schritt_5d: impl FnOnce() -> Result<Option<crate::gespraech_form::Fortsetzung>, Fehler>,
) -> Result<
    Bis6b<
        <S as crate::ordnerschritte::OrdnerSystem>::Griff,
        <S as einschluss::konfig_windows::Ordner>::Griff,
    >,
    Fehler,
>
where
    S: crate::arbeitsordner_win::ArbeitsordnerSystem + crate::einschlussdatei::EinschlussSystem,
{
    let ordner = crate::ordnerschritte::pruefen(sys, eingabe, frist)?;
    let fortsetzung = schritt_5d()?;
    let einschluss = einschluss_lesen(sys, &orte.schutz)?;
    let schluessel =
        arbeitsordner_pruefen(sys, &ordner, &einschluss.datei.projektwurzeln, &orte.daten)?;
    Ok(Bis6b {
        ordner,
        einschluss,
        schluessel,
        fortsetzung,
    })
}

#[cfg(test)]
mod tests;
