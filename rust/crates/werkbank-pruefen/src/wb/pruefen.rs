//! `wb pruefen`: the check command of Windows (contract `rust/spec/paket`, sections "Die sechs Prüfungen und ihre Zustände",
//! "Ausgabe und Codes", "Exitcodes"). Six checks in the order `halter`, `wfp`, `einstellungen`, `vault`, `paketstand`, `laufzeit`;
//! each state but `ok` gives one line with its fixed code and sentence. `nicht_pruefbar` is red, never quietly green. The check
//! `laufzeit` is the load check of the C runtime of the platform service (`plattform::sys::laufzeit_pruefen`; decision of the
//! orchestrator, 03.12.2026).
//!
//! The package state is judged on the level of the manifest and, with a valid manifest, by `testbau`, `version` and the lines per file
//! (`datei_*`); the readers of the machine stand in `sammeln_win` (contract, OPEN of the section "Das Programm wb unter Windows").

use crate::bewerte::{Ergebnis, MAX_DATEIZEILEN, STELLE, Strom, kuerzen};
use crate::lage::Abweichung;

/// The number of checks under Windows (6 since the check `laufzeit`, decision of the orchestrator, 03.12.2026; alt: 5).
pub const PRUEFUNGEN: u32 = 6;

/// The check `halter`: the service `wb-halter`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Halter {
    /// Registered, under `NT SERVICE\wb-halter`, started.
    Ok,
    /// Not registered.
    Fehlt,
    /// Another account.
    Konto,
    /// Not started.
    Gestoppt,
    /// Started with the start form of `halter.json` (holder contract, section 2.2a, "Startform"): no pipe, serves nobody. Red,
    /// never green.
    Unkonfiguriert,
    /// Started with the start form of `halter.json`, and no person has a run folder yet (before the first project): the holder
    /// serves nobody because nothing is set up. No finding; `wb pruefen` ends with 20 and the note [`HALTER_NOCH_NICHT_ANWENDBAR`]
    /// (decision of the orchestrator, 18.12.2026). With a run folder the same state is [`Halter::Unkonfiguriert`].
    NochNichtAnwendbar,
    /// Not checkable.
    NichtPruefbar,
}

/// The line of the state [`Halter::Unkonfiguriert`] (contract `rust/spec/paket`, "Ausgabe und Codes").
pub const HALTER_UNKONFIGURIERT: &str = "pruef.halter_unkonfiguriert: Der Dienst wb-halter laeuft mit der Startkonfiguration und bedient niemanden.";

/// The note of the state [`Halter::NochNichtAnwendbar`] (contract `rust/spec/paket`, "Ausgabe und Codes"; decision of the
/// orchestrator, 18.12.2026). No finding; it does not count in `pruef.rot`. Without a finding it makes the exit code 20.
pub const HALTER_NOCH_NICHT_ANWENDBAR: &str = "pruef.halter_noch_nicht_anwendbar: Noch kein Projekt; der Dienst wb-halter laeuft mit der Startkonfiguration.";

/// The check `wfp`: the filter service and its filters.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Wfp {
    /// Service and group in place, at least one container found, and every found one with its pair of blocks ([`WFP_GRENZE`]).
    Ok,
    /// The service `wb-plattform` does not run.
    DienstFehlt,
    /// The filter group of the workbench is missing.
    FilterFehlt,
    /// A container lacks its pair of blocks.
    SperreFehlt,
    /// Service and group in place, but the engine names no container yet: before the first project the blocks are not yet
    /// applicable. No finding; `wb pruefen` ends with 20 and the note [`WFP_NOCH_NICHT_ANWENDBAR`], never with 0 (decision of
    /// the orchestrator, 18.12.2026).
    NochNichtAnwendbar,
    /// Not checkable.
    NichtPruefbar,
}

/// The note of the state [`Wfp::NochNichtAnwendbar`] (contract `rust/spec/paket`, "Ausgabe und Codes"; decision of the
/// orchestrator, 18.12.2026). No finding; it does not count in `pruef.rot`. Without a finding it makes the exit code 20.
pub const WFP_NOCH_NICHT_ANWENDBAR: &str = "pruef.wfp_noch_nicht_anwendbar: Noch kein Agentencontainer; die Sperren prueft diese Pruefung ab dem ersten Projekt.";

/// The note of `wb pruefen` with the check `wfp` `ok` ([`mit_grenze`]): what this check cannot see (contract `rust/spec/paket`,
/// "Ausgabe und Codes"; decision of the orchestrator, 16.12.2026). No finding; it does not count and changes no exit code.
pub const WFP_GRENZE: &str =
    "pruef.wfp_grenze: Ein einzelnes Projekt ohne jede Sperre erkennt diese Pruefung nicht.";

/// The check `einstellungen`: the settings file after contract 2.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Einstellungen {
    /// Readable and valid.
    Ok,
    /// Missing or not readable.
    Fehlt,
    /// Invalid, with the `einst.*` code of `einstellungen::lesen`.
    Ungueltig(String),
    /// No person has a run folder yet (before the first project), so there is no settings file to check. No finding; `wb pruefen`
    /// ends with 20 and the note [`EINST_NOCH_NICHT_ANWENDBAR`] (decision of the orchestrator, 18.12.2026). With a run folder whose
    /// `lauf.json` cannot be read the state is [`Einstellungen::NichtPruefbar`].
    NochNichtAnwendbar,
    /// Not checkable.
    NichtPruefbar,
}

/// The note of the state [`Einstellungen::NochNichtAnwendbar`] (contract `rust/spec/paket`, "Ausgabe und Codes"; decision of the
/// orchestrator, 18.12.2026). No finding; it does not count in `pruef.rot`.
pub const EINST_NOCH_NICHT_ANWENDBAR: &str = "pruef.einstellungen_noch_nicht_anwendbar: Noch kein Projekt; die Einstellungsdatei prueft diese Pruefung ab dem ersten Projekt.";

/// The check `vault`: the vault folder.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Vault {
    /// Exists, is a folder, has the rights it should have.
    Ok,
    /// Missing.
    Fehlt,
    /// Not a folder.
    KeinOrdner,
    /// Wrong rights.
    Rechte,
    /// No person has a run folder yet (before the first project), so there is no vault folder to check. No finding; `wb pruefen`
    /// ends with 20 and the note [`VAULT_NOCH_NICHT_ANWENDBAR`] (decision of the orchestrator, 18.12.2026). With a run folder whose
    /// `lauf.json` cannot be read the state is [`Vault::NichtPruefbar`].
    NochNichtAnwendbar,
    /// Not checkable.
    NichtPruefbar,
}

/// The note of the state [`Vault::NochNichtAnwendbar`] (contract `rust/spec/paket`, "Ausgabe und Codes"; decision of the
/// orchestrator, 18.12.2026). No finding; it does not count in `pruef.rot`.
pub const VAULT_NOCH_NICHT_ANWENDBAR: &str = "pruef.vault_noch_nicht_anwendbar: Noch kein Projekt; den Vault-Ordner prueft diese Pruefung ab dem ersten Projekt.";

/// The check `paketstand` on the level of the manifest.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Paketstand {
    /// The manifest is valid.
    Ok,
    /// The manifest is missing.
    ManifestFehlt,
    /// The manifest is invalid.
    ManifestUngueltig,
    /// Not checkable.
    NichtPruefbar,
}

/// What the check `paketstand` finds besides the manifest (as `lage::Paketstand` under Ubuntu): kind of build, version and the files
/// that differ. It counts only when the manifest is `ok`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PaketDetail {
    /// `bau` is `test`.
    pub testbau: bool,
    /// The installed version differs from the version of the manifest.
    pub version_abweichend: bool,
    /// The files that differ, as `(path, kind)`.
    pub dateien: Vec<(String, Abweichung)>,
}

/// The check `laufzeit`: the load check of the C runtime of the process of `wb` (contract `windows-einschluss`, section "Ladeprüfung
/// der C-Laufzeit", point 8). Every state but `ok` is red, never green.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Laufzeit {
    /// `vcruntime140.dll` and `ucrtbase.dll` come from the system directory only (or are not loaded under gnu).
    Ok,
    /// A module is loaded from another folder.
    Fremd,
    /// A module is not loaded although the build needs it (msvc).
    Fehlt,
    /// A query of the system failed.
    NichtPruefbar,
}

/// The state of the check `laufzeit` for the result of `plattform::sys::laufzeit_pruefen`.
#[must_use]
pub fn laufzeit_aus(ergebnis: &Result<(), plattform::ladepfad::Befund>) -> Laufzeit {
    match ergebnis {
        Ok(()) => Laufzeit::Ok,
        Err(plattform::ladepfad::Befund::Fremd { .. }) => Laufzeit::Fremd,
        Err(plattform::ladepfad::Befund::Fehlt { .. }) => Laufzeit::Fehlt,
        Err(plattform::ladepfad::Befund::Abfrage { .. }) => Laufzeit::NichtPruefbar,
    }
}

/// The state of a Windows machine for the six checks and the two inputs `konten` and `stelle`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WinLage {
    /// The check `halter`.
    pub halter: Halter,
    /// The check `wfp`.
    pub wfp: Wfp,
    /// The check `einstellungen`.
    pub einstellungen: Einstellungen,
    /// The check `vault`.
    pub vault: Vault,
    /// The check `paketstand`.
    pub paketstand: Paketstand,
    /// Build, version and files of the check `paketstand`; read only with `paketstand` `ok`.
    pub paket: PaketDetail,
    /// The check `laufzeit`.
    pub laufzeit: Laufzeit,
    /// The number of human local accounts (at least 1).
    pub konten: u32,
    /// Whether the decision point of the machine is set up.
    pub stelle: bool,
}

impl WinLage {
    /// The state while nothing can be read: every check `nicht_pruefbar`, one account, no decision point.
    #[must_use]
    pub fn nicht_pruefbar() -> Self {
        WinLage {
            halter: Halter::NichtPruefbar,
            wfp: Wfp::NichtPruefbar,
            einstellungen: Einstellungen::NichtPruefbar,
            vault: Vault::NichtPruefbar,
            paketstand: Paketstand::NichtPruefbar,
            paket: PaketDetail::default(),
            laufzeit: Laufzeit::NichtPruefbar,
            konten: 1,
            stelle: false,
        }
    }
}

/// The state that `wb pruefen` collects today from the result of the load check: `laufzeit` from `ergebnis`, every other check
/// `nicht_pruefbar` (no reader yet), one account, no decision point.
#[must_use]
pub fn gesammelt(ergebnis: &Result<(), plattform::ladepfad::Befund>) -> WinLage {
    WinLage {
        laufzeit: laufzeit_aus(ergebnis),
        ..WinLage::nicht_pruefbar()
    }
}

/// Whether `code` has the form of a code of the settings: `einst.` and 1 to 48 characters of `[a-z0-9_]`.
fn einst_code(code: &str) -> bool {
    code.strip_prefix("einst.").is_some_and(|r| {
        !r.is_empty()
            && r.len() <= 48
            && r.chars()
                .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_')
    })
}

/// The line of the state [`Laufzeit::Fremd`] (contract `rust/spec/paket`, "Ausgabe und Codes").
pub const LAUFZEIT_FREMD: &str =
    "pruef.laufzeit_fremd: Die C-Laufzeit wird nicht aus dem Systemverzeichnis geladen.";

const EINST_NICHT_PRUEFBAR: &str =
    "pruef.einstellungen_nicht_pruefbar: Die Einstellungsdatei war nicht pruefbar.";

/// The lines of a valid manifest (contract, "Ausgabe und Codes": first `testbau`, `version`, then the files by path, bytewise, and at the same
/// path by kind; at most 20 lines of files, then `paketstand_weitere`). The same lines and order as under Ubuntu.
fn paket_zeilen(p: &PaketDetail) -> Vec<String> {
    let mut z = Vec::new();
    if p.testbau {
        z.push("pruef.paketstand_testbau: Das Paket ist ein Testbau.".to_owned());
    }
    if p.version_abweichend {
        z.push(
            "pruef.paketstand_version: Die installierte Version weicht vom Manifest ab.".to_owned(),
        );
    }
    let mut dateien: Vec<&(String, Abweichung)> = p.dateien.iter().collect();
    dateien.sort_by(|x, y| (x.0.as_bytes(), x.1).cmp(&(y.0.as_bytes(), y.1)));
    for (pfad, art) in dateien.iter().take(MAX_DATEIZEILEN).copied() {
        z.push(art.satz(pfad));
    }
    if dateien.len() > MAX_DATEIZEILEN {
        z.push(format!(
            "pruef.paketstand_weitere: {} weitere Dateien weichen ab.",
            dateien.len() - MAX_DATEIZEILEN
        ));
    }
    z
}

/// The findings of `lage`, one line each, in the order of the contract.
#[must_use]
pub fn befunde(lage: &WinLage) -> Vec<String> {
    let mut b: Vec<String> = Vec::new();
    let halter = match lage.halter {
        Halter::Ok | Halter::NochNichtAnwendbar => None,
        Halter::Fehlt => Some("pruef.halter_fehlt: Der Dienst wb-halter ist nicht eingetragen."),
        Halter::Konto => Some(
            "pruef.halter_konto: Der Dienst wb-halter laeuft nicht unter dem Konto NT SERVICE\\wb-halter.",
        ),
        Halter::Gestoppt => {
            Some("pruef.halter_gestoppt: Der Dienst wb-halter ist nicht gestartet.")
        }
        Halter::Unkonfiguriert => Some(HALTER_UNKONFIGURIERT),
        Halter::NichtPruefbar => {
            Some("pruef.halter_nicht_pruefbar: Der Dienst wb-halter war nicht pruefbar.")
        }
    };
    let wfp = match lage.wfp {
        Wfp::Ok | Wfp::NochNichtAnwendbar => None,
        Wfp::DienstFehlt => {
            Some("pruef.wfp_dienst_fehlt: Der Filterdienst wb-plattform laeuft nicht.")
        }
        Wfp::FilterFehlt => Some(
            "pruef.wfp_filter_fehlt: Die Filtergruppe der Werkbank fehlt in der Filterplattform.",
        ),
        Wfp::SperreFehlt => Some(
            "pruef.wfp_sperre_fehlt: Fuer einen Agentencontainer fehlt die Sperre fuer 127.0.0.0/8 und ::1.",
        ),
        Wfp::NichtPruefbar => {
            Some("pruef.wfp_nicht_pruefbar: Die Filter der Werkbank waren nicht pruefbar.")
        }
    };
    b.extend(halter.into_iter().chain(wfp).map(str::to_owned));
    match &lage.einstellungen {
        Einstellungen::Ok | Einstellungen::NochNichtAnwendbar => {}
        Einstellungen::Fehlt => b.push(
            "pruef.einstellungen_fehlt: Die Einstellungsdatei fehlt oder ist nicht lesbar."
                .to_owned(),
        ),
        // A code without its form is no code of the settings: the check was not possible (fail closed).
        Einstellungen::Ungueltig(code) if einst_code(code) => b.push(format!(
            "pruef.einstellungen_ungueltig: Die Einstellungsdatei ist ungueltig ({code})."
        )),
        Einstellungen::Ungueltig(_) | Einstellungen::NichtPruefbar => {
            b.push(EINST_NICHT_PRUEFBAR.to_owned());
        }
    }
    b.extend(
        match lage.vault {
            Vault::Ok | Vault::NochNichtAnwendbar => None,
            Vault::Fehlt => Some("pruef.vault_fehlt: Der Vault-Ordner fehlt."),
            Vault::KeinOrdner => Some("pruef.vault_kein_ordner: Der Vault-Pfad ist kein Ordner."),
            Vault::Rechte => Some("pruef.vault_rechte: Der Vault-Ordner hat falsche Rechte."),
            Vault::NichtPruefbar => {
                Some("pruef.vault_nicht_pruefbar: Der Vault-Ordner war nicht pruefbar.")
            }
        }
        .map(str::to_owned),
    );
    match lage.paketstand {
        Paketstand::Ok => b.extend(paket_zeilen(&lage.paket)),
        Paketstand::ManifestFehlt => {
            b.push("pruef.paketstand_manifest_fehlt: Das Manifest des Pakets fehlt.".to_owned());
        }
        Paketstand::ManifestUngueltig => b.push(
            "pruef.paketstand_manifest_ungueltig: Das Manifest des Pakets ist ungueltig."
                .to_owned(),
        ),
        Paketstand::NichtPruefbar => {
            b.push(
                "pruef.paketstand_nicht_pruefbar: Der Paketstand war nicht pruefbar.".to_owned(),
            );
        }
    }
    b.extend(
        match lage.laufzeit {
            Laufzeit::Ok => None,
            Laufzeit::Fremd => Some(LAUFZEIT_FREMD),
            Laufzeit::Fehlt => Some("pruef.laufzeit_fehlt: Die C-Laufzeit ist nicht geladen."),
            Laufzeit::NichtPruefbar => Some(
                "pruef.laufzeit_nicht_pruefbar: Die Ladepruefung der C-Laufzeit war nicht pruefbar.",
            ),
        }
        .map(str::to_owned),
    );
    b
}

/// The notes of `lage` (states "not yet applicable", no finding), in the order of the checks `halter`, `wfp`, `einstellungen`,
/// `vault`. They stand after the findings and before `pruef.rot`; they are never counted.
fn hinweise(lage: &WinLage) -> Vec<&'static str> {
    let mut h = Vec::new();
    if lage.halter == Halter::NochNichtAnwendbar {
        h.push(HALTER_NOCH_NICHT_ANWENDBAR);
    }
    if lage.wfp == Wfp::NochNichtAnwendbar {
        h.push(WFP_NOCH_NICHT_ANWENDBAR);
    }
    if lage.einstellungen == Einstellungen::NochNichtAnwendbar {
        h.push(EINST_NOCH_NICHT_ANWENDBAR);
    }
    if lage.vault == Vault::NochNichtAnwendbar {
        h.push(VAULT_NOCH_NICHT_ANWENDBAR);
    }
    h
}

/// The output of `wb pruefen` for `lage`: rc 1 with `pruef.rot` after any finding; otherwise rc 20 when a check is not yet
/// applicable (`halter`, `wfp`, `einstellungen` or `vault` before the first project: its note, in the order of the checks, then the
/// line of the decision point if it is due) or when the decision point is missing on a machine with at least two accounts (its line
/// only); otherwise rc 0 with `pruef.ok`. The notes stand also before `pruef.rot` and are never counted.
#[must_use]
pub fn bewerte(lage: &WinLage) -> Ergebnis {
    let mut zeilen = befunde(lage);
    let n = zeilen.len();
    let hinweise = hinweise(lage);
    let noch_nicht = !hinweise.is_empty();
    zeilen.extend(hinweise.into_iter().map(str::to_owned));
    let stelle_fehlt = !lage.stelle && lage.konten >= 2;
    let rc = if n > 0 {
        zeilen.push(format!("pruef.rot: {n} Befunde."));
        1
    } else if noch_nicht || stelle_fehlt {
        if stelle_fehlt {
            zeilen.push(STELLE.to_owned());
        }
        20
    } else {
        zeilen.push(format!("pruef.ok: Alle {PRUEFUNGEN} Pruefungen bestanden."));
        0
    };
    Ergebnis {
        rc,
        strom: Strom::Stdout,
        zeilen: zeilen.iter().map(|z| kuerzen(z)).collect(),
    }
}

/// The result of [`bewerte`] for `lage` as `wb pruefen` prints it: with the check `wfp` `ok` the note [`WFP_GRENZE`] stands right
/// before the last line. The findings, their number, the last line and the exit code stay as they are.
#[must_use]
pub fn mit_grenze(lage: &WinLage) -> Ergebnis {
    let mut e = bewerte(lage);
    if lage.wfp == Wfp::Ok {
        e.zeilen
            .insert(e.zeilen.len().saturating_sub(1), WFP_GRENZE.to_owned());
    }
    e
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The note stands before the last line with `wfp` `ok` only; the rest of the result is the one of [`bewerte`].
    #[test]
    fn the_limit_of_the_filter_check_is_said_only_when_it_is_green() {
        assert!(WFP_GRENZE.is_ascii() && WFP_GRENZE.len() <= 200);
        let gut = mit_grenze(&gruen());
        assert_eq!(gut.rc, 0);
        assert_eq!(
            gut.zeilen,
            vec![
                WFP_GRENZE.to_owned(),
                "pruef.ok: Alle 6 Pruefungen bestanden.".to_owned()
            ]
        );
        // another check is red: the note still stands before the last line and is not counted
        let rot = mit_grenze(&WinLage {
            vault: Vault::Fehlt,
            ..gruen()
        });
        assert_eq!(rot.rc, 1);
        assert_eq!(
            rot.zeilen[1..],
            [WFP_GRENZE.to_owned(), "pruef.rot: 1 Befunde.".to_owned()]
        );
        // every other state of `wfp`: no note
        for wfp in [
            Wfp::DienstFehlt,
            Wfp::FilterFehlt,
            Wfp::SperreFehlt,
            Wfp::NichtPruefbar,
            Wfp::NochNichtAnwendbar,
        ] {
            let l = WinLage { wfp, ..gruen() };
            assert_eq!(mit_grenze(&l).zeilen, bewerte(&l).zeilen, "{wfp:?}");
            let rc = if wfp == Wfp::NochNichtAnwendbar {
                20
            } else {
                1
            };
            assert_eq!(mit_grenze(&l).rc, rc, "{wfp:?}");
        }
    }

    fn gruen() -> WinLage {
        WinLage {
            halter: Halter::Ok,
            wfp: Wfp::Ok,
            einstellungen: Einstellungen::Ok,
            vault: Vault::Ok,
            paketstand: Paketstand::Ok,
            paket: PaketDetail::default(),
            laufzeit: Laufzeit::Ok,
            konten: 1,
            stelle: true,
        }
    }

    #[test]
    fn green_is_rc_0_with_six_checks() {
        let e = bewerte(&gruen());
        assert_eq!(e.rc, 0);
        assert_eq!(e.strom, Strom::Stdout);
        assert_eq!(
            e.zeilen,
            vec!["pruef.ok: Alle 6 Pruefungen bestanden.".to_owned()]
        );
    }

    #[test]
    fn the_decision_point_gives_20_only_with_two_accounts_and_no_finding() {
        let mut l = gruen();
        l.stelle = false;
        assert_eq!(bewerte(&l).rc, 0, "one account: counter-check 1");
        l.konten = 2;
        let e = bewerte(&l);
        assert_eq!(e.rc, 20);
        assert_eq!(e.zeilen, vec![STELLE.to_owned()]);
        l.vault = Vault::Rechte;
        let e = bewerte(&l);
        assert_eq!(e.rc, 1, "a finding: counter-check 2");
        assert!(!e.zeilen.contains(&STELLE.to_owned()));
    }

    /// Before the first project `wfp` is not yet applicable: rc 20 with its note and never 0; a real finding stays rc 1 and the
    /// note is not counted; with a container and green the result is rc 0 again (decision of the orchestrator, 18.12.2026).
    #[test]
    fn the_filters_before_the_first_project_give_20_never_0() {
        assert!(WFP_NOCH_NICHT_ANWENDBAR.is_ascii() && WFP_NOCH_NICHT_ANWENDBAR.len() <= 200);
        let vorher = WinLage {
            wfp: Wfp::NochNichtAnwendbar,
            ..gruen()
        };
        let e = mit_grenze(&vorher);
        assert_eq!(e.rc, 20);
        assert_eq!(e.zeilen, vec![WFP_NOCH_NICHT_ANWENDBAR.to_owned()]);
        assert_eq!(befunde(&vorher), Vec::<String>::new());
        // a real finding: rc 1, one finding counted, the note before the last line
        let rot = mit_grenze(&WinLage {
            vault: Vault::Fehlt,
            ..vorher.clone()
        });
        assert_eq!(rot.rc, 1);
        assert_eq!(
            rot.zeilen,
            vec![
                "pruef.vault_fehlt: Der Vault-Ordner fehlt.".to_owned(),
                WFP_NOCH_NICHT_ANWENDBAR.to_owned(),
                "pruef.rot: 1 Befunde.".to_owned()
            ]
        );
        // the decision point is due as well: both lines, the one of the decision point last, still 20
        let beide = mit_grenze(&WinLage {
            stelle: false,
            konten: 2,
            ..vorher
        });
        assert_eq!(beide.rc, 20);
        assert_eq!(
            beide.zeilen,
            vec![WFP_NOCH_NICHT_ANWENDBAR.to_owned(), STELLE.to_owned()]
        );
        // counter-check: with a container and green it is 0, with a container red it is 1
        assert_eq!(mit_grenze(&gruen()).rc, 0);
        let sperre = mit_grenze(&WinLage {
            wfp: Wfp::SperreFehlt,
            ..gruen()
        });
        assert_eq!(sperre.rc, 1);
        assert!(!sperre.zeilen.contains(&WFP_NOCH_NICHT_ANWENDBAR.to_owned()));
    }

    /// Before the first project `halter`, `einstellungen` and `vault` are notes (decision of the orchestrator, 18.12.2026): each alone
    /// gives rc 20 and its line, the notes keep the order of the checks and come before the line of the decision point; a finding
    /// makes rc 1 and the notes are not counted; the same checks with a real state stay findings.
    #[test]
    fn the_holder_settings_and_vault_before_the_first_project_give_20_never_0() {
        for (note, lage) in [
            (
                HALTER_NOCH_NICHT_ANWENDBAR,
                WinLage {
                    halter: Halter::NochNichtAnwendbar,
                    ..gruen()
                },
            ),
            (
                EINST_NOCH_NICHT_ANWENDBAR,
                WinLage {
                    einstellungen: Einstellungen::NochNichtAnwendbar,
                    ..gruen()
                },
            ),
            (
                VAULT_NOCH_NICHT_ANWENDBAR,
                WinLage {
                    vault: Vault::NochNichtAnwendbar,
                    ..gruen()
                },
            ),
        ] {
            assert!(note.is_ascii() && note.len() <= 200, "{note}");
            assert_eq!(befunde(&lage), Vec::<String>::new(), "{note}");
            let e = bewerte(&lage);
            assert_eq!(e.rc, 20, "{note}");
            assert_eq!(e.zeilen[..], [note.to_owned()], "{note}");
        }
        // all four notes, the decision point due as well: the order of the checks, the line of the decision point last, still 20
        let alle = WinLage {
            halter: Halter::NochNichtAnwendbar,
            wfp: Wfp::NochNichtAnwendbar,
            einstellungen: Einstellungen::NochNichtAnwendbar,
            vault: Vault::NochNichtAnwendbar,
            stelle: false,
            konten: 2,
            ..gruen()
        };
        let e = mit_grenze(&alle);
        assert_eq!(e.rc, 20);
        assert_eq!(
            e.zeilen,
            vec![
                HALTER_NOCH_NICHT_ANWENDBAR.to_owned(),
                WFP_NOCH_NICHT_ANWENDBAR.to_owned(),
                EINST_NOCH_NICHT_ANWENDBAR.to_owned(),
                VAULT_NOCH_NICHT_ANWENDBAR.to_owned(),
                STELLE.to_owned(),
            ]
        );
        // a test build is a finding: rc 1, one finding counted, the notes before the last line
        let testbau = WinLage {
            paket: PaketDetail {
                testbau: true,
                ..PaketDetail::default()
            },
            ..alle
        };
        let e = mit_grenze(&testbau);
        assert_eq!(e.rc, 1);
        assert_eq!(
            e.zeilen,
            vec![
                "pruef.paketstand_testbau: Das Paket ist ein Testbau.".to_owned(),
                HALTER_NOCH_NICHT_ANWENDBAR.to_owned(),
                WFP_NOCH_NICHT_ANWENDBAR.to_owned(),
                EINST_NOCH_NICHT_ANWENDBAR.to_owned(),
                VAULT_NOCH_NICHT_ANWENDBAR.to_owned(),
                "pruef.rot: 1 Befunde.".to_owned(),
            ]
        );
        // counter-checks: the states with a run folder are findings, no note
        let befund = WinLage {
            halter: Halter::Unkonfiguriert,
            einstellungen: Einstellungen::NichtPruefbar,
            vault: Vault::NichtPruefbar,
            ..gruen()
        };
        let e = bewerte(&befund);
        assert_eq!(e.rc, 1);
        assert_eq!(e.zeilen.len(), 4, "{:?}", e.zeilen);
        assert_eq!(e.zeilen[0], HALTER_UNKONFIGURIERT);
        assert_eq!(e.zeilen[3], "pruef.rot: 3 Befunde.");
    }

    /// The four codes of the check package for a complete package (contract `rust/spec/paket`, "Ausgabe und Codes"): before the
    /// first project 20, set up and green 0, a test build 1, and a broken mandatory component 1 also before the first project. A
    /// broken service never turns into a note: the notes of the other checks stay, the finding counts.
    #[test]
    fn a_broken_mandatory_component_before_the_first_project_stays_a_finding() {
        let vorher = WinLage {
            halter: Halter::NochNichtAnwendbar,
            wfp: Wfp::NochNichtAnwendbar,
            einstellungen: Einstellungen::NochNichtAnwendbar,
            vault: Vault::NochNichtAnwendbar,
            ..gruen()
        };
        assert_eq!(bewerte(&vorher).rc, 20);
        assert_eq!(bewerte(&gruen()).rc, 0);
        let testbau = WinLage {
            paket: PaketDetail {
                testbau: true,
                ..PaketDetail::default()
            },
            ..vorher.clone()
        };
        assert_eq!(bewerte(&testbau).rc, 1);
        let defekt = [
            WinLage {
                halter: Halter::Gestoppt,
                ..vorher.clone()
            },
            WinLage {
                halter: Halter::Fehlt,
                ..vorher.clone()
            },
            WinLage {
                halter: Halter::Konto,
                ..vorher.clone()
            },
            WinLage {
                halter: Halter::NichtPruefbar,
                ..vorher.clone()
            },
            WinLage {
                wfp: Wfp::DienstFehlt,
                ..vorher.clone()
            },
            WinLage {
                wfp: Wfp::FilterFehlt,
                ..vorher.clone()
            },
            WinLage {
                wfp: Wfp::SperreFehlt,
                ..vorher.clone()
            },
            WinLage {
                laufzeit: Laufzeit::Fehlt,
                ..vorher.clone()
            },
            WinLage {
                laufzeit: Laufzeit::Fremd,
                ..vorher.clone()
            },
            WinLage {
                paketstand: Paketstand::ManifestFehlt,
                ..vorher.clone()
            },
            WinLage {
                paketstand: Paketstand::ManifestUngueltig,
                ..vorher.clone()
            },
        ];
        for lage in defekt {
            let e = bewerte(&lage);
            assert_eq!(e.rc, 1, "{lage:?}");
            assert_eq!(befunde(&lage).len(), 1, "{lage:?}");
            assert_eq!(
                e.zeilen.last().map(String::as_str),
                Some("pruef.rot: 1 Befunde."),
                "{lage:?}"
            );
            assert!(
                e.zeilen.contains(&VAULT_NOCH_NICHT_ANWENDBAR.to_owned()),
                "{lage:?}"
            );
        }
    }

    #[test]
    fn nothing_readable_is_red_in_the_order_of_the_contract() {
        let e = bewerte(&WinLage::nicht_pruefbar());
        assert_eq!(e.rc, 1);
        assert_eq!(
            e.zeilen,
            vec![
                "pruef.halter_nicht_pruefbar: Der Dienst wb-halter war nicht pruefbar.",
                "pruef.wfp_nicht_pruefbar: Die Filter der Werkbank waren nicht pruefbar.",
                "pruef.einstellungen_nicht_pruefbar: Die Einstellungsdatei war nicht pruefbar.",
                "pruef.vault_nicht_pruefbar: Der Vault-Ordner war nicht pruefbar.",
                "pruef.paketstand_nicht_pruefbar: Der Paketstand war nicht pruefbar.",
                "pruef.laufzeit_nicht_pruefbar: Die Ladepruefung der C-Laufzeit war nicht pruefbar.",
                "pruef.rot: 6 Befunde.",
            ]
        );
    }

    /// Each case is one finding: rc 1, its line with the expected start, then `pruef.rot`.
    fn je_ein_befund(faelle: Vec<(WinLage, &str)>) {
        for (l, anfang) in faelle {
            let e = bewerte(&l);
            assert_eq!(e.rc, 1, "{anfang}");
            assert_eq!(e.zeilen.len(), 2, "{anfang}");
            assert!(e.zeilen[0].starts_with(anfang), "{:?}", e.zeilen);
            assert_eq!(e.zeilen[1], "pruef.rot: 1 Befunde.");
            assert!(e.zeilen.iter().all(|z| z.is_ascii() && z.len() <= 200));
        }
    }

    #[test]
    fn every_state_of_holder_filters_and_settings_has_its_code() {
        je_ein_befund(vec![
            (
                WinLage {
                    halter: Halter::Fehlt,
                    ..gruen()
                },
                "pruef.halter_fehlt: ",
            ),
            (
                WinLage {
                    halter: Halter::Konto,
                    ..gruen()
                },
                "pruef.halter_konto: ",
            ),
            (
                WinLage {
                    halter: Halter::Gestoppt,
                    ..gruen()
                },
                "pruef.halter_gestoppt: ",
            ),
            (
                WinLage {
                    halter: Halter::Unkonfiguriert,
                    ..gruen()
                },
                HALTER_UNKONFIGURIERT,
            ),
            (
                WinLage {
                    wfp: Wfp::DienstFehlt,
                    ..gruen()
                },
                "pruef.wfp_dienst_fehlt: ",
            ),
            (
                WinLage {
                    wfp: Wfp::FilterFehlt,
                    ..gruen()
                },
                "pruef.wfp_filter_fehlt: ",
            ),
            (
                WinLage {
                    wfp: Wfp::SperreFehlt,
                    ..gruen()
                },
                "pruef.wfp_sperre_fehlt: ",
            ),
            (
                WinLage {
                    einstellungen: Einstellungen::Fehlt,
                    ..gruen()
                },
                "pruef.einstellungen_fehlt: ",
            ),
            (
                WinLage {
                    einstellungen: Einstellungen::Ungueltig("einst.form".to_owned()),
                    ..gruen()
                },
                "pruef.einstellungen_ungueltig: Die Einstellungsdatei ist ungueltig (einst.form).",
            ),
            (
                WinLage {
                    einstellungen: Einstellungen::Ungueltig("Pfad C:\\x".to_owned()),
                    ..gruen()
                },
                "pruef.einstellungen_nicht_pruefbar: ",
            ),
            (
                WinLage {
                    einstellungen: Einstellungen::Ungueltig("einst.".to_owned()),
                    ..gruen()
                },
                "pruef.einstellungen_nicht_pruefbar: ",
            ),
        ]);
    }

    /// The start form of the holder is red in every state of the other inputs, also where rc 20 or 0 would follow otherwise.
    #[test]
    fn the_start_form_is_never_green() {
        for (konten, stelle) in [(1, true), (1, false), (2, false), (2, true)] {
            let e = bewerte(&WinLage {
                halter: Halter::Unkonfiguriert,
                konten,
                stelle,
                ..gruen()
            });
            assert_eq!(e.rc, 1, "{konten} {stelle}");
            assert_eq!(
                e.zeilen,
                vec![
                    HALTER_UNKONFIGURIERT.to_owned(),
                    "pruef.rot: 1 Befunde.".to_owned()
                ]
            );
        }
        assert_eq!(
            HALTER_UNKONFIGURIERT,
            "pruef.halter_unkonfiguriert: Der Dienst wb-halter laeuft mit der Startkonfiguration und bedient niemanden."
        );
    }

    #[test]
    fn every_state_of_vault_and_package_has_its_code() {
        je_ein_befund(vec![
            (
                WinLage {
                    vault: Vault::Fehlt,
                    ..gruen()
                },
                "pruef.vault_fehlt: ",
            ),
            (
                WinLage {
                    vault: Vault::KeinOrdner,
                    ..gruen()
                },
                "pruef.vault_kein_ordner: ",
            ),
            (
                WinLage {
                    vault: Vault::Rechte,
                    ..gruen()
                },
                "pruef.vault_rechte: ",
            ),
            (
                WinLage {
                    paketstand: Paketstand::ManifestFehlt,
                    ..gruen()
                },
                "pruef.paketstand_manifest_fehlt: ",
            ),
            (
                WinLage {
                    paketstand: Paketstand::ManifestUngueltig,
                    ..gruen()
                },
                "pruef.paketstand_manifest_ungueltig: ",
            ),
        ]);
    }

    #[test]
    fn every_state_of_the_runtime_has_its_code() {
        je_ein_befund(vec![
            (
                WinLage {
                    laufzeit: Laufzeit::Fremd,
                    ..gruen()
                },
                LAUFZEIT_FREMD,
            ),
            (
                WinLage {
                    laufzeit: Laufzeit::Fehlt,
                    ..gruen()
                },
                "pruef.laufzeit_fehlt: Die C-Laufzeit ist nicht geladen.",
            ),
            (
                WinLage {
                    laufzeit: Laufzeit::NichtPruefbar,
                    ..gruen()
                },
                "pruef.laufzeit_nicht_pruefbar: Die Ladepruefung der C-Laufzeit war nicht pruefbar.",
            ),
        ]);
        assert_eq!(
            LAUFZEIT_FREMD,
            "pruef.laufzeit_fremd: Die C-Laufzeit wird nicht aus dem Systemverzeichnis geladen."
        );
    }

    /// A finding of the runtime is red in every state of the other inputs, also where rc 20 or 0 would follow otherwise; the
    /// counter-check is the same state with `Laufzeit::Ok`.
    #[test]
    fn a_finding_of_the_runtime_is_never_green() {
        for laufzeit in [Laufzeit::Fremd, Laufzeit::Fehlt, Laufzeit::NichtPruefbar] {
            for (konten, stelle) in [(1, true), (1, false), (2, false), (2, true)] {
                let l = WinLage {
                    laufzeit,
                    konten,
                    stelle,
                    ..gruen()
                };
                let e = bewerte(&l);
                assert_eq!(e.rc, 1, "{laufzeit:?} {konten} {stelle}");
                assert_eq!(
                    e.zeilen.last().map(String::as_str),
                    Some("pruef.rot: 1 Befunde.")
                );
                let gegen = bewerte(&WinLage {
                    laufzeit: Laufzeit::Ok,
                    ..l
                });
                assert_ne!(gegen.rc, 1, "counter-check {konten} {stelle}");
            }
        }
    }

    /// The line of the runtime stands after the package state, last before `pruef.rot` (order of the contract).
    #[test]
    fn the_runtime_comes_after_the_package_state() {
        let e = bewerte(&WinLage {
            paketstand: Paketstand::ManifestFehlt,
            laufzeit: Laufzeit::Fremd,
            ..gruen()
        });
        assert_eq!(
            e.zeilen,
            vec![
                "pruef.paketstand_manifest_fehlt: Das Manifest des Pakets fehlt.".to_owned(),
                LAUFZEIT_FREMD.to_owned(),
                "pruef.rot: 2 Befunde.".to_owned(),
            ]
        );
    }

    #[test]
    fn each_finding_of_the_load_check_has_its_state() {
        use plattform::ladepfad::Befund;
        assert_eq!(laufzeit_aus(&Ok(())), Laufzeit::Ok);
        assert_eq!(
            laufzeit_aus(&Err(Befund::Fremd {
                modul: "vcruntime140.dll"
            })),
            Laufzeit::Fremd
        );
        assert_eq!(
            laufzeit_aus(&Err(Befund::Fehlt {
                modul: "ucrtbase.dll"
            })),
            Laufzeit::Fehlt
        );
        assert_eq!(
            laufzeit_aus(&Err(Befund::Abfrage {
                schritt: "windows",
                code: 0
            })),
            Laufzeit::NichtPruefbar
        );
        // Outside Windows the real check is not possible, and the state is red.
        #[cfg(not(windows))]
        assert_eq!(
            laufzeit_aus(&plattform::sys::laufzeit_pruefen()),
            Laufzeit::NichtPruefbar
        );
    }

    /// The collected state takes the load check and nothing else; counter-check: a green load check leaves five checks red.
    #[test]
    fn the_collected_state_carries_the_load_check() {
        use plattform::ladepfad::Befund;
        let rot = gesammelt(&Err(Befund::Fremd {
            modul: "vcruntime140.dll",
        }));
        assert_eq!(rot.laufzeit, Laufzeit::Fremd);
        assert_eq!(
            WinLage {
                laufzeit: Laufzeit::NichtPruefbar,
                ..rot
            },
            WinLage::nicht_pruefbar()
        );
        let gruen = gesammelt(&Ok(()));
        assert_eq!(gruen.laufzeit, Laufzeit::Ok);
        let e = bewerte(&gruen);
        assert_eq!(e.rc, 1);
        assert_eq!(
            e.zeilen.last().map(String::as_str),
            Some("pruef.rot: 5 Befunde.")
        );
        assert!(e.zeilen.iter().all(|z| !z.starts_with("pruef.laufzeit_")));
    }

    #[test]
    fn the_code_of_the_settings_needs_its_form() {
        assert!(einst_code("einst.schema_fehlt"));
        assert!(einst_code(&format!("einst.{}", "a".repeat(48))));
        assert!(!einst_code(&format!("einst.{}", "a".repeat(49))));
        assert!(!einst_code("einst."));
        assert!(!einst_code("einst.Gross"));
        assert!(!einst_code("pruef.x"));
    }
}
