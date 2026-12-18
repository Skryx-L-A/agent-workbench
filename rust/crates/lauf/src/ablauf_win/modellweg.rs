//! Step 7b of "Lauf starten" under Windows (contract windows-einschluss, step 7b and "Weiterleiter und Sitzungsports"; contract
//! `modellweg`, sections 17a.3 and 17a.10): the model path of the session in a job of its own, listening itself on its session
//! port, which it names in its ready line `{"bereit":true,"port":<n>}`. There is no forwarder under Windows.
//!
//! The local route starts the model path in mode `openai-lokal` ([`modellweg_starten`]). The cloud route starts the exit, the
//! model path in mode `kopf-einsetzen` (contract `modellweg`, 17a.10), through the same start of a helper
//! ([`super::hilfe::starten`] with [`super::hilfe::Bereitform::MitPort`]) in [`ausgang_starten`]: before it the target list of
//! the route and the certificate of the throw-away CA of this run, new files of the folder of the exit
//! ([`ausgangsordner`], `<sitzungen>\<sitzung>+ausgang`); the key of the CA goes only into the standard input of the exit. Every fault of either is 69
//! `lauf.einschluss_fehlt`; a cloud route never falls back to a start without the exit.
//!
//! The folder of the exit lies next to the session folder `<sitzungen>\<sitzung>`, which belongs to the files of the harness of
//! step 8 (`pi`, `opencode`; [`super::sitzung::harnessordner_anlegen`] makes it new and removes it): the exit never makes,
//! fills or removes that folder (decision of the orchestrator, 11.12.2026). The `+` of its name is in no session name
//! (`modellweg::aufruf::kennung_ok`: `a-z`, `0-9`, `.`, `_`, `-`), so it never meets the folder of a session.
//!
//! The folder of the exit goes again with the session (decision of the orchestrator, 11.12.2026): at its end and after every
//! fault from its creation on [`sitzung_raeumen`] removes its files, the folder and the copy of the CA for the harness. A
//! session that ended without that (a hard end of `lauf`, Ctrl+C) leaves its folder; the next cloud start of the same user
//! removes it ([`verwaiste_raeumen`]). The mark of a session ([`MARKE`]), held open while it runs, tells a living session from a
//! dead one.

use std::path::Path;

use einstellungen::{Route, Routenart, Schema, Ziel};

use super::hilfe::{Ausfall, Bereitform, HilfeSystem, starten};
use crate::fehler::{Fehler, Schritt};

/// The base address of the local route, as `--ziel` of the model path takes it (the same text as under Unix).
#[must_use]
pub fn ziel_text(ziel: &Ziel) -> String {
    let schema = match ziel.schema() {
        Schema::Http => "http",
        Schema::Https => "https",
    };
    format!("{schema}://{}:{}{}", ziel.host(), ziel.port(), ziel.pfad())
}

/// What step 7b needs from the checked start and the own configuration.
pub struct Modellweg<'a> {
    /// The program of the model path (`programme.modellweg` of `lauf.json`).
    pub programm: &'a Path,
    /// The route of the start file, as the settings name it.
    pub route: &'a Route,
    /// The key of the route in the start file.
    pub route_name: &'a str,
    /// The model of the start file (taken at a local route without a model of its own).
    pub start_modell: &'a str,
    /// The session of the start file.
    pub sitzung: &'a str,
    /// The protocol folder (`protokoll` of `lauf.json`).
    pub protokoll: &'a Path,
    /// The key file of the route (`schluessel` of `lauf.json` for the key of the route), if the configuration names one.
    pub schluessel: Option<&'a Path>,
    /// The ticket of the run ([`schein_ziehen`]), for `WB_MODELLWEG_SCHEIN` of the check part; never in argv.
    pub schein: &'a str,
    /// The state of the company default (level `firma`) of step 4b, if it was loaded: the price of the route and the model for
    /// the cost options ([`crate::kostenoptionen::optionen_der_firma`], contract `modellweg`, section 8a). `None` without a
    /// loaded company default; the run then writes no price.
    pub firma: Option<&'a regelebenen::Stand>,
    /// The project of the start file (`projekt`), for `--projekt`; `None` without one.
    pub projekt: Option<&'a str>,
}

/// The ticket of the run (contract `modellweg`, 17a.3, "Herkunft des Scheins"): drawn once per run from 32 bytes of
/// randomness of the system ([`HilfeSystem::schein_zufall`]) and held only in memory. The model path gets it in
/// `WB_MODELLWEG_SCHEIN` ([`modellweg_starten`]), the harness in its variables ([`super::uebergabe::umgebung`]).
///
/// # Errors
/// `lauf.einschluss_fehlt` (69) when the system gives no randomness: without a ticket the check part refuses every request.
pub fn schein_ziehen<S: HilfeSystem>(sys: &S) -> Result<String, Fehler> {
    let zufall = sys
        .schein_zufall()
        .ok_or_else(|| Fehler::EinschlussFehlt.im_schritt(Schritt::Schein))?;
    Ok(crate::schein::aus_zufall(&zufall))
}

/// The arguments of the model path in mode `openai-lokal` under Windows (contract `modellweg`, section 4, and 17a.3): the Unix
/// form without `--socket` and `--socket-rechte`, with the same cost options as under Unix, from the same function
/// ([`crate::kostenoptionen::optionen_der_firma`], section 8a) and in the same place, after `--schluessel-datei`. `None` without
/// target, model or key file (the same check as step 4a), and for every route that is not local.
#[must_use]
pub fn modellweg_argumente(m: &Modellweg<'_>) -> Option<Vec<String>> {
    if m.route.art() != Routenart::Lokal {
        return None;
    }
    let (ziel, modell) = crate::route_pruefung::lokal_teile(m.route, m.start_modell).ok()?;
    let schluessel = m.schluessel?;
    let text = |p: &Path| p.to_string_lossy().into_owned();
    let mut args = vec![
        "--betriebsart".to_owned(),
        "openai-lokal".to_owned(),
        "--sitzung".to_owned(),
        m.sitzung.to_owned(),
        "--route".to_owned(),
        m.route_name.to_owned(),
        "--protokoll".to_owned(),
        text(m.protokoll),
        "--ziel".to_owned(),
        ziel_text(ziel),
        "--modell".to_owned(),
        modell.to_owned(),
        "--schluessel-datei".to_owned(),
        text(schluessel),
    ];
    args.extend(crate::kostenoptionen::optionen_der_firma(
        m.firma,
        m.route_name,
        modell,
        m.projekt,
    ));
    Some(args)
}

/// Step 7b: the model path in its job with the ticket of the run in `WB_MODELLWEG_SCHEIN`, ready with its session port within
/// 10 s. Returns the helper and the port.
///
/// # Errors
/// `lauf.einschluss_fehlt` (69) for every fault (contract windows-einschluss, step 7b): a cloud route (it takes
/// [`ausgang_starten`]), a route without target, model or key file, a ticket out of form, a missing program, no ready line with a port.
pub fn modellweg_starten<S: HilfeSystem>(
    sys: &S,
    m: &Modellweg<'_>,
) -> Result<(S::Hilfe, u16), Fehler> {
    let args = modellweg_argumente(m)
        .ok_or_else(|| Fehler::EinschlussFehlt.im_schritt(Schritt::Modellweg))?;
    let umgebung = crate::schein::modellweg_umgebung(m.schein)
        .ok_or_else(|| Fehler::EinschlussFehlt.im_schritt(Schritt::Modellweg))?;
    let g = starten(sys, m.programm, &args, &umgebung, None, Bereitform::MitPort)
        .map_err(|_| Fehler::EinschlussFehlt.im_schritt(Schritt::Modellweg))?;
    let port = g
        .port
        .ok_or_else(|| Fehler::EinschlussFehlt.im_schritt(Schritt::Modellweg))?;
    Ok((g.hilfe, port))
}

/// The throw-away CA of a cloud session as PEM: the private key (PKCS#8) and the certificate. The key is overwritten with zeros
/// when the value is dropped.
pub struct Ca {
    /// The key, PEM. It goes only into the standard input of the exit ([`ausgang_starten`]), never into a file; the harness
    /// never gets it.
    pub schluessel: Vec<u8>,
    /// The certificate, PEM.
    pub zertifikat: Vec<u8>,
}

impl Drop for Ca {
    fn drop(&mut self) {
        self.schluessel.fill(0);
    }
}

/// The calls of the system of the exit (step 7b of a cloud route) and of its CA in step 8.
pub trait AusgangSystem {
    /// The throw-away CA of the session `sitzung` for exactly the hosts `hosts` (contract 1, "Wegwerf-CA"; contract `modellweg`,
    /// section 12): EC P-256, `CA:TRUE` with `pathlen` 0, name constraints with a permitted DNS name for each host and the
    /// excluded IP ranges `0.0.0.0/0` and `::/0`, valid from one minute before now for 23 hours, a new key for every call.
    /// `None` for every error.
    fn ca_erzeugen(&self, hosts: &[&str], sitzung: &str) -> Option<Ca>;

    /// Makes the folder `pfad` new, never over an existing entry, owned by the own user with a protected list that names only
    /// the own user (`winsys::eigen_anlegen` with `Art::Ordner`). `false` for every error, also when the entry exists.
    fn ordner_anlegen(&self, pfad: &Path) -> bool;

    /// Makes the file `pfad` new with `inhalt`, never over an existing entry, owned by the own user with a protected list that
    /// names only the own user (`winsys::eigen_anlegen` with `Art::Datei`), and with `leser` the SID of one reader that may only
    /// read it (`winsys::eigen_anlegen_mit_leser`). `false` for every error, also when the entry exists.
    fn datei_anlegen(&self, pfad: &Path, inhalt: &[u8], leser: Option<&str>) -> bool;

    /// Removes the file `pfad`. `true` when it is gone afterwards, also when it was never there; `false` for every other error,
    /// also for a file that a living process holds open without sharing its deletion.
    fn datei_loeschen(&self, pfad: &Path) -> bool;

    /// The mark of a running session, held open until it is dropped.
    type Marke;

    /// Makes the file `pfad` new as with [`AusgangSystem::datei_anlegen`], empty, and holds it open without sharing its
    /// deletion: while the returned mark lives, [`AusgangSystem::datei_loeschen`] fails on it; after any end of the process,
    /// also a hard one, the system closes it. `None` for every error, also when the entry exists.
    fn marke_anlegen(&self, pfad: &Path) -> Option<Self::Marke>;

    /// Removes the empty folder `pfad`, never its content. `true` when it is gone afterwards, also when it was never there;
    /// `false` for every other error, also for a folder that is not empty.
    fn ordner_loeschen(&self, pfad: &Path) -> bool;

    /// The names of the entries of the folder `pfad`, without `.` and `..` and without names that are not Unicode. `None` when
    /// the folder cannot be read.
    fn eintraege(&self, pfad: &Path) -> Option<Vec<String>>;

    /// What stands at `pfad` ([`Bestand`]), judged without following a reparse point: [`Bestand::Keiner`] when nothing stands
    /// there, [`Bestand::EigeneDatei`] only for a regular file whose owner is the own user and that is no reparse point, and
    /// [`Bestand::Anderes`] for everything else, also for an entry that cannot be judged.
    fn bestand(&self, pfad: &Path) -> Bestand;
}

/// What stands at a path ([`AusgangSystem::bestand`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Bestand {
    /// Nothing.
    Keiner,
    /// A regular file of the own user, no reparse point.
    EigeneDatei,
    /// Anything else: a folder, a reparse point, an entry of another owner, an entry that cannot be judged.
    Anderes,
}

/// The mark of a running session in its folder: made new right after the folder and held open by `lauf` up to the end of the
/// session ([`AusgangSystem::marke_anlegen`]), so a session whose mark can be removed has ended.
pub const MARKE: &str = "lauf.marke";

/// The end of the name of the folder of the exit ([`ausgangsordner`]): a character that no session name has, then `ausgang`.
pub const AUSGANG_ENDUNG: &str = "+ausgang";

/// The files of the folder of the exit in the order of their removal, the mark last, so a removal that stops half-way leaves a
/// folder that the next start still finds by its mark. The key of the CA is no file (it goes over the standard input).
const SITZUNGSDATEIEN: [&str; 3] = ["ca.crt", "zielliste.json", MARKE];

/// The value of `--ca-schluessel` for the key from the standard input of the exit (contract `modellweg`, 13.5 and 17a.10,
/// point 1; decision of the orchestrator, 11.12.2026).
pub const SCHLUESSEL_EINGABE: &str = "-";

/// What a cloud session leaves until its end: its folder with the held mark, and from step 8 on the copy of the CA for the
/// harness. [`sitzung_raeumen`] removes it.
pub struct Sitzungsreste<M> {
    /// The folder of the exit ([`ausgangsordner`]).
    pub ordner: String,
    /// The held mark of the folder of the exit.
    marke: M,
    /// The copy of the CA for the harness ([`ca_kopie_anlegen`]), once it exists.
    pub ca_kopie: Option<String>,
}

/// Removes the files of the folder of the exit `ordner` ([`SITZUNGSDATEIEN`], the mark last) and then the folder. `false` when one
/// of them stays; the folder is then not tried.
fn ordner_raeumen<S: AusgangSystem>(sys: &S, ordner: &str) -> bool {
    SITZUNGSDATEIEN
        .iter()
        .all(|name| sys.datei_loeschen(Path::new(&format!(r"{ordner}\{name}"))))
        && sys.ordner_loeschen(Path::new(ordner))
}

/// The end of a cloud session, normal or after a fault from the creation of its folder on: releases the mark, removes the files
/// of the folder of the exit, the folder and the copy of the CA for the harness. `false` when anything stays; the copy is tried
/// all the same. The helpers of the session end before (the exit with its job).
pub fn sitzung_raeumen<S: AusgangSystem>(sys: &S, reste: Sitzungsreste<S::Marke>) -> bool {
    let Sitzungsreste {
        ordner,
        marke,
        ca_kopie,
    } = reste;
    drop(marke);
    let ordner_weg = ordner_raeumen(sys, &ordner);
    let kopie_weg = ca_kopie.is_none_or(|p| sys.datei_loeschen(Path::new(&p)));
    ordner_weg && kopie_weg
}

/// Removes the folders of the exit below `sitzungen` that a session of the same user left when it ended without
/// [`sitzung_raeumen`] (a hard end of `lauf`, Ctrl+C): only an entry whose name ends with [`AUSGANG_ENDUNG`] counts, never a
/// session folder of a harness; such a folder counts only with its mark, and only a mark that can be removed belongs to an
/// ended session, since a living session holds its mark open. A folder without a mark (another kind of entry, or a session
/// between its folder and its mark) stays. Every error leaves the entry as it is; the start goes on. The copy of
/// the CA for the harness of such a session stays in the folder of its container, since the project of the ended session is not
/// known here; it carries no key. The next start of the same session number in the same project replaces it
/// ([`ca_kopie_anlegen`]).
pub fn verwaiste_raeumen<S: AusgangSystem>(sys: &S, sitzungen: &Path) {
    let Some(namen) = sys.eintraege(sitzungen) else {
        return;
    };
    for name in namen {
        if name.len() <= AUSGANG_ENDUNG.len() || !name.ends_with(AUSGANG_ENDUNG) {
            continue;
        }
        let ordner = format!(r"{}\{name}", sitzungen.to_string_lossy());
        let hat_marke = sys
            .eintraege(Path::new(&ordner))
            .is_some_and(|inhalt| inhalt.iter().any(|n| n == MARKE));
        if hat_marke && sys.datei_loeschen(Path::new(&format!(r"{ordner}\{MARKE}"))) {
            let _ = ordner_raeumen(sys, &ordner);
        }
    }
}

/// What step 7b of a cloud route needs from the checked start and the own configuration.
pub struct Ausgang<'a> {
    /// The program of the model path (`programme.modellweg` of `lauf.json`); the exit is the same program.
    pub programm: &'a Path,
    /// The route of the start file, as the settings name it.
    pub route: &'a Route,
    /// The key of the route in the start file.
    pub route_name: &'a str,
    /// The session of the start file.
    pub sitzung: &'a str,
    /// The protocol folder (`protokoll` of `lauf.json`).
    pub protokoll: &'a Path,
    /// The folder of the session folders (`sitzungen` of `lauf.json`); the folder of the exit of this session is made new below
    /// it ([`ausgangsordner`]).
    pub sitzungen: &'a Path,
    /// The approval of the CA (`ca_zulassung` of `lauf.json`), written into the target list.
    pub ca_zulassung: &'a str,
    /// The ticket of the run ([`schein_ziehen`]), for `WB_MODELLWEG_SCHEIN` of the exit; never in argv, never in a file.
    pub schein: &'a str,
}

/// The exit that runs: the helper in its job, its session port and the certificate of the CA of this run, which step 8 copies
/// for the harness ([`ca_kopie_anlegen`]), and the folder of the exit with its held mark, which [`sitzung_raeumen`] removes at the
/// end of the session.
pub struct AusgangGestartet<H, M> {
    /// The exit, held in its job.
    pub hilfe: H,
    /// The session port of the ready line.
    pub port: u16,
    /// The certificate of the CA, PEM.
    pub ca_zertifikat: Vec<u8>,
    /// The folder of the exit, held by its mark.
    pub reste: Sitzungsreste<M>,
}

/// The folder of the exit of the session below `sitzungen`: `<sitzungen>\<sitzung>+ausgang` ([`AUSGANG_ENDUNG`]), next to the
/// session folder `<sitzungen>\<sitzung>` of the harness, never in it.
#[must_use]
pub fn ausgangsordner(sitzungen: &Path, sitzung: &str) -> String {
    format!(r"{}\{sitzung}{AUSGANG_ENDUNG}", sitzungen.to_string_lossy())
}

/// The arguments of the exit under Windows (contract `modellweg`, 17a.10, point 1): the options of section 13.5 without
/// `--socket` and `--socket-rechte`.
#[must_use]
pub fn ausgang_argumente(
    a: &Ausgang<'_>,
    zielliste: &str,
    ca_schluessel: &str,
    ca_zertifikat: &str,
) -> Vec<String> {
    vec![
        "--betriebsart".to_owned(),
        "kopf-einsetzen".to_owned(),
        "--sitzung".to_owned(),
        a.sitzung.to_owned(),
        "--route".to_owned(),
        a.route_name.to_owned(),
        "--protokoll".to_owned(),
        a.protokoll.to_string_lossy().into_owned(),
        "--zielliste".to_owned(),
        zielliste.to_owned(),
        "--ca-schluessel".to_owned(),
        ca_schluessel.to_owned(),
        "--ca-zertifikat".to_owned(),
        ca_zertifikat.to_owned(),
    ]
}

/// Step 7b of a cloud route: the target list of the route and the certificate of the throw-away CA of this run as new files of
/// the new folder of the exit ([`ausgangsordner`]: `zielliste.json`, `ca.crt`), then the exit in its job with the ticket of the run
/// in `WB_MODELLWEG_SCHEIN` and the key of the CA in its standard input (`--ca-schluessel -`), which is closed after the key,
/// ready with its session port within 10 s. The key never lies on the disk, so no end of `lauf`, also a hard one, leaves it
/// there (decision of the orchestrator, 11.12.2026).
///
/// The targets are those of [`crate::ziele::ziele`], as under Unix: a target with `kopf-einsetzen` in the subdomain form, no
/// target, or more than [`crate::ziele::ZIELE_MAX`] end the start before any file; a CA without a DNS name in its constraints
/// would allow every name.
///
/// Before its own folder the start removes the folders of ended sessions of the same user ([`verwaiste_raeumen`]); then it makes
/// the folder of the exit new and its mark ([`MARKE`]), held until the end of the session. After every fault from the creation of
/// the folder on, the exit has ended and [`sitzung_raeumen`] has removed the folder.
///
/// # Errors
/// `lauf.einschluss_fehlt` (69) for every fault (contract windows-einschluss, step 7b): a route that is not a cloud route, a
/// target list out of bounds, a ticket out of form, a folder of the exit, mark or file that cannot be made new, no CA, a missing
/// program, a key that cannot be written into the standard input, no ready line with a port. An exit that ended before its
/// ready line adds its exit code to the place `bereit` ([`stelle_nach_ende`]).
pub fn ausgang_starten<S: HilfeSystem + AusgangSystem>(
    sys: &S,
    a: &Ausgang<'_>,
) -> Result<AusgangGestartet<S::Hilfe, S::Marke>, Fehler> {
    if a.route.art() != Routenart::Cloud {
        return Err(stelle("route"));
    }
    if crate::ziele::hat_unterdomaene(a.route) {
        return Err(stelle("ziele"));
    }
    let ziele = crate::ziele::ziele(a.route);
    if ziele.is_empty() || ziele.len() > crate::ziele::ZIELE_MAX {
        return Err(stelle("ziele"));
    }
    let umgebung = crate::schein::modellweg_umgebung(a.schein).ok_or_else(|| stelle("schein"))?;
    verwaiste_raeumen(sys, a.sitzungen);
    let ordner = ausgangsordner(a.sitzungen, a.sitzung);
    if !sys.ordner_anlegen(Path::new(&ordner)) {
        return Err(stelle("ordner"));
    }
    let Some(marke) = sys.marke_anlegen(Path::new(&format!(r"{ordner}\{MARKE}"))) else {
        let _ = sys.ordner_loeschen(Path::new(&ordner));
        return Err(stelle("marke"));
    };
    let reste = Sitzungsreste {
        ordner,
        marke,
        ca_kopie: None,
    };
    match ausgang_im_ordner(sys, a, &ziele, &umgebung, &reste.ordner) {
        Ok((hilfe, port, ca_zertifikat)) => Ok(AusgangGestartet {
            hilfe,
            port,
            ca_zertifikat,
            reste,
        }),
        Err(fehler) => {
            let _ = sitzung_raeumen(sys, reste);
            Err(fehler)
        }
    }
}

/// Step 7b of a cloud route in the folder of the exit `ordner`: the target list, the CA and its certificate, then the exit with the
/// key in its standard input. The exit of a fault has ended when this returns (its helper is dropped here).
fn ausgang_im_ordner<S: HilfeSystem + AusgangSystem>(
    sys: &S,
    a: &Ausgang<'_>,
    ziele: &[crate::ziele::Ziel],
    umgebung: &[(String, String)],
    ordner: &str,
) -> Result<(S::Hilfe, u16, Vec<u8>), Fehler> {
    let zielliste = format!(r"{ordner}\zielliste.json");
    let ca_zertifikat = format!(r"{ordner}\ca.crt");
    let anlegen = |pfad: &str, inhalt: &[u8], wort: &'static str| {
        sys.datei_anlegen(Path::new(pfad), inhalt, None)
            .then_some(())
            .ok_or_else(|| stelle(wort))
    };
    anlegen(
        &zielliste,
        crate::ziele::text(ziele, a.ca_zulassung).as_bytes(),
        "zielliste",
    )?;
    let hosts: Vec<&str> = ziele.iter().map(|z| z.host.as_str()).collect();
    let mut ca = sys
        .ca_erzeugen(&hosts, a.sitzung)
        .ok_or_else(|| stelle("ca"))?;
    anlegen(&ca_zertifikat, &ca.zertifikat, "ca_datei")?;
    // the exit reads the key from its standard input before its ready line and holds it in memory; the start writes it there
    // and closes the pipe, and keeps no copy on the disk
    let args = ausgang_argumente(a, &zielliste, SCHLUESSEL_EINGABE, &ca_zertifikat);
    let g = starten(
        sys,
        a.programm,
        &args,
        umgebung,
        Some(&ca.schluessel),
        Bereitform::MitPort,
    )
    .map_err(|a| match a {
        Ausfall::Fehlt => stelle("programm"),
        Ausfall::NichtBereit => stelle("bereit"),
        // the exit ended before its ready line (in step 3 it refuses fail closed, e.g. without a holder): its exit code is the
        // cause; its standard error stays discarded
        Ausfall::Beendet(rc) => stelle_nach_ende("bereit", rc),
    })?;
    let port = g.port.ok_or_else(|| stelle("bereit"))?;
    Ok((g.hilfe, port, std::mem::take(&mut ca.zertifikat)))
}

/// The places of step 7b of a cloud route, in the order of the start (contract windows-einschluss, addendum "Stelle in Schritt
/// 7b"; decision of the orchestrator, 12.12.2026): the route is no cloud route; a target in the subdomain form, no target or too
/// many; the ticket out of form; the folder of the exit, its mark, the target list, the CA, the file of its certificate; the
/// program missing; no ready line with a port within the limit (also a key that cannot be written into the standard input, since
/// the start of the helper reports that as no ready line). The word goes after `stelle=` in the line; the code stays 69. An exit
/// that ended before its ready line adds `rc=<exit code>` after `stelle=bereit` (decision of the orchestrator, 12.12.2026); an
/// exit that still ran at the limit does not.
pub const AUSGANG_STELLEN: [&str; 10] = [
    "route",
    "ziele",
    "schein",
    "ordner",
    "marke",
    "zielliste",
    "ca",
    "ca_datei",
    "programm",
    "bereit",
];

/// 69 `lauf.einschluss_fehlt` in step 7b of a cloud route at the place `wort` of [`AUSGANG_STELLEN`].
pub(crate) fn stelle(wort: &'static str) -> Fehler {
    debug_assert!(AUSGANG_STELLEN.contains(&wort), "{wort}");
    Fehler::EinschlussFehlt.an_stelle(Schritt::Ausgang, wort)
}

/// 69 `lauf.einschluss_fehlt` in step 7b of a cloud route at the place `wort` of [`AUSGANG_STELLEN`], where the exit ended with
/// the exit code `rc` before its ready line: `stelle=<wort>, rc=<rc>` in the line. Only the number, never its standard error.
pub(crate) fn stelle_nach_ende(wort: &'static str, rc: u32) -> Fehler {
    debug_assert!(AUSGANG_STELLEN.contains(&wort), "{wort}");
    Fehler::EinschlussFehlt.an_stelle_mit_rc(Schritt::Ausgang, wort, Some(rc))
}

/// The copy of the CA certificate for the harness in the folder of the app container: `<container>\wb-ca-<sitzung>.pem`. The
/// container reads its own folder; the copy carries no key.
#[must_use]
pub fn ca_kopie_pfad(container: &str, sitzung: &str) -> String {
    format!(r"{container}\wb-ca-{sitzung}.pem")
}

/// Whether `sitzung` can be the middle of the name `wb-ca-<sitzung>.pem` of a single file: not empty, only the characters of a
/// session name (`a-z`, `0-9`, `.`, `_`, `-`), so no separator, no `:` of a stream and no `+` of a folder of an exit.
fn kopie_name_ok(sitzung: &str) -> bool {
    !sitzung.is_empty()
        && sitzung.bytes().all(|b| {
            b.is_ascii_lowercase() || b.is_ascii_digit() || matches!(b, b'.' | b'_' | b'-')
        })
}

/// Step 8 of a cloud route: the copy of the CA certificate for `NODE_EXTRA_CA_CERTS` (contract `modellweg`, 17a.10, point 10),
/// a new file owned by the own user that the app container `paket_sid` only reads. Returns its path.
///
/// A copy of the same session number that a session left behind (a hard end of `lauf`, which [`verwaiste_raeumen`] does not
/// reach, or a number given again after a restart of the service) is replaced, never written into: the folder of the container
/// is writable for the agent, so the old file is removed and the new one is made with the same call as every new copy
/// ([`AusgangSystem::datei_anlegen`], never over an existing entry) and the list of the product. It is replaced only when
/// the name is exactly `wb-ca-<sitzung>.pem` and [`AusgangSystem::bestand`] says [`Bestand::EigeneDatei`]; a folder, a reparse
/// point and an entry of another owner stay and give 69, as does a file that appears between the removal and the new file. A
/// living session of the same number cannot stand here: step 7b holds the mark of its folder of the exit, and without that
/// mark the start has already ended.
///
/// # Errors
/// `lauf.einschluss_fehlt` (69) when the file cannot be made new: an entry that is not replaceable stands there, the old
/// file cannot be removed, or a file appears again before the new one.
pub fn ca_kopie_anlegen<S: AusgangSystem>(
    sys: &S,
    container: &str,
    sitzung: &str,
    paket_sid: &str,
    zertifikat: &[u8],
) -> Result<String, Fehler> {
    let fehler = || Fehler::EinschlussFehlt.im_schritt(Schritt::CaKopie);
    let pfad = ca_kopie_pfad(container, sitzung);
    let datei = Path::new(&pfad);
    if sys.datei_anlegen(datei, zertifikat, Some(paket_sid)) {
        return Ok(pfad);
    }
    // an entry stands there, or the file cannot be made for another reason: only the file of the own user is replaced
    if !kopie_name_ok(sitzung)
        || sys.bestand(datei) != Bestand::EigeneDatei
        || !sys.datei_loeschen(datei)
        || !sys.datei_anlegen(datei, zertifikat, Some(paket_sid))
    {
        return Err(fehler());
    }
    Ok(pfad)
}

#[cfg(test)]
mod tests;
