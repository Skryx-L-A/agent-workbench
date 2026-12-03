//! The parts of the start that every system shares (contract 8, section 4): the codes of a failure before readiness, the
//! stderr lines, stage 0, the trial run of step 5 and the clock of the lines. The steps themselves stand in [`crate::start`],
//! which has one form for Unix and one for Windows.

use std::ffi::OsString;
use std::io::Write;
use std::time::{SystemTime, UNIX_EPOCH};

use crate::aufruf;
use crate::betrieb::Uhr;
use crate::probelauf::Zaehlung;
use crate::protokoll::{self, Probelauf};
use crate::schluessel::Schluesselfehler;

/// A failure before readiness: code, fixed reason and exit code of section 4.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Startfehler {
    /// `mw.umgebung_unsicher`, exit 78 (stage 0: a variable of OpenSSL is set).
    UmgebungUnsicher,
    /// `mw.aufruf`, exit 64.
    Aufruf,
    /// `mw.betriebsart_unbekannt`, exit 64.
    BetriebsartUnbekannt,
    /// `mw.probelauf_aufruf`, exit 64.
    ProbelaufAufruf,
    /// `mw.schluessel_datei`, exit 78.
    SchluesselDatei,
    /// `mw.schluessel_form`, exit 78.
    SchluesselForm,
    /// `mw.protokoll_ordner`, exit 78.
    ProtokollOrdner,
    /// `mw.zaehlung_fehler`, exit 74 (trial run: the count file cannot be written).
    ZaehlungFehler,
    /// `mw.protokoll_fehlt`, exit 74 (trial run: the start line cannot be appended).
    ProtokollFehlt,
    /// `mw.umgebung_rest`, exit 78 (section 3a, duty 3: after the emptying a name of the environment is still there,
    /// or the emptying itself failed).
    UmgebungRest,
    /// `mw.ziele_ungueltig`, exit 78 (mode 2: the target list).
    ZieleUngueltig,
    /// `mw.ziel_halter_name`, exit 78 (mode 2, section 3a, duty 1: a `halter_ziel` is not the `host` of its target).
    ZielHalterName,
    /// `mw.ca_nicht_zugelassen`, exit 78 (mode 2: the company has not approved the local CA).
    CaNichtZugelassen,
    /// `mw.ca_ungueltig`, exit 78 (mode 2: the throw-away CA).
    CaUngueltig,
    /// `mw.halter_fehlt`, exit 75 (mode 2, step 3: the fixed endpoint of the holder does not answer).
    HalterFehlt,
    /// `mw.halter_unecht`, exit 78 (mode 2, step 3: the check of the counterparty fails).
    HalterUnecht,
    /// `mw.halter_kein_schluessel`, exit 78 (mode 2, step 3: the holder holds no secret for a bound target, or does not
    /// know the target).
    HalterKeinSchluessel,
    /// `mw.halter_fehler`, exit 78 (mode 2, step 3: any other code of the holder, an unreadable line or a torn
    /// connection in answer to `schluessel.vorhanden`).
    HalterFehler,
    /// `mw.halter_frist`, exit 75 (mode 2, step 3: no answer to `schluessel.vorhanden` within `FRIST_START`).
    HalterFrist,
    /// `mw.ziel_unaufloesbar`, exit 69.
    ZielUnaufloesbar,
    /// `mw.ziel_oeffentlich`, exit 69 (mode 1, step 6: an address of the target outside the network of the firm).
    ZielOeffentlich,
    /// `mw.socket_belegt`, exit 74.
    SocketBelegt,
    /// `mw.intern`, exit 70.
    Intern,
    /// `mw.kind_verboten`, exit 70 (section 3a, duty 5: the process has a child).
    KindVerboten,
    /// `mw.kernabbild`, exit 5 (step 1: `kernabbild::abschirmen` refuses, default of the Werkbank, 21.11.2026; under Windows
    /// `winsys::kernabbild_abschirmen` refuses, decision of the orchestrator, 01.12.2026, E5).
    Kernabbild,
    /// `mw.eltern_weg`, exit 69 (step 1: the parent ended before the death signal was set, so no signal comes).
    ElternWeg,
}

impl Startfehler {
    /// The code.
    #[must_use]
    pub fn code(self) -> &'static str {
        match self {
            Self::UmgebungUnsicher => "mw.umgebung_unsicher",
            Self::Aufruf => "mw.aufruf",
            Self::BetriebsartUnbekannt => "mw.betriebsart_unbekannt",
            Self::ProbelaufAufruf => "mw.probelauf_aufruf",
            Self::ZaehlungFehler => "mw.zaehlung_fehler",
            Self::ProtokollFehlt => "mw.protokoll_fehlt",
            Self::SchluesselDatei => "mw.schluessel_datei",
            Self::SchluesselForm => "mw.schluessel_form",
            Self::ProtokollOrdner => "mw.protokoll_ordner",
            Self::UmgebungRest => "mw.umgebung_rest",
            Self::ZieleUngueltig => "mw.ziele_ungueltig",
            Self::ZielHalterName => "mw.ziel_halter_name",
            Self::CaNichtZugelassen => "mw.ca_nicht_zugelassen",
            Self::CaUngueltig => "mw.ca_ungueltig",
            Self::HalterFehlt => "mw.halter_fehlt",
            Self::HalterUnecht => "mw.halter_unecht",
            Self::HalterKeinSchluessel => "mw.halter_kein_schluessel",
            Self::HalterFehler => "mw.halter_fehler",
            Self::HalterFrist => "mw.halter_frist",
            Self::ZielUnaufloesbar => "mw.ziel_unaufloesbar",
            Self::ZielOeffentlich => "mw.ziel_oeffentlich",
            Self::SocketBelegt => "mw.socket_belegt",
            Self::Intern => "mw.intern",
            Self::KindVerboten => "mw.kind_verboten",
            Self::Kernabbild => "mw.kernabbild",
            Self::ElternWeg => "mw.eltern_weg",
        }
    }

    /// The fixed reason (ASCII).
    #[must_use]
    pub fn grund(self) -> &'static str {
        match self {
            Self::UmgebungUnsicher => "Umgebung unsicher",
            Self::Aufruf => "Aufruf ungueltig",
            Self::BetriebsartUnbekannt => "Betriebsart unbekannt oder nicht gebaut",
            Self::ProbelaufAufruf => "Probelauf-Optionen ungueltig",
            Self::ZaehlungFehler => "Zaehldatei nicht schreibbar",
            Self::ProtokollFehlt => "Protokoll nicht schreibbar",
            Self::SchluesselDatei => "Schluesseldatei nicht eigen, nicht 0600 oder keine Datei",
            Self::SchluesselForm => "Schluessel hat falsche Form",
            Self::ProtokollOrdner => "Protokollordner fehlt oder ist kein Ordner",
            Self::UmgebungRest => "Umgebung nicht geleert",
            Self::ZieleUngueltig => "Zielliste ungueltig",
            Self::ZielHalterName => "Halterziel nicht der Host",
            Self::CaNichtZugelassen => "Lokale CA nicht zugelassen",
            Self::CaUngueltig => "CA-Datei ungueltig",
            Self::HalterFehlt => "Halter nicht erreichbar",
            Self::HalterUnecht => "Halter nicht echt",
            Self::HalterKeinSchluessel => "kein Schluessel beim Halter",
            Self::HalterFehler => "Halter lehnte ab",
            Self::HalterFrist => "Halter antwortete nicht",
            Self::ZielUnaufloesbar => "Ziel nicht aufloesbar",
            Self::ZielOeffentlich => "Ziel ausserhalb des Firmennetzes",
            Self::SocketBelegt => "Socket belegt oder nicht anlegbar",
            Self::Intern => "interner Fehler",
            Self::KindVerboten => "Kindprozess verboten",
            Self::Kernabbild => "Kernabbild nicht abschirmbar",
            Self::ElternWeg => "Elternprozess beendet",
        }
    }

    /// The exit code.
    #[must_use]
    pub fn exit(self) -> u8 {
        match self {
            Self::Aufruf | Self::BetriebsartUnbekannt | Self::ProbelaufAufruf => 64,
            Self::UmgebungUnsicher
            | Self::SchluesselDatei
            | Self::SchluesselForm
            | Self::ProtokollOrdner
            | Self::UmgebungRest
            | Self::ZieleUngueltig
            | Self::ZielHalterName
            | Self::CaNichtZugelassen
            | Self::CaUngueltig
            | Self::HalterUnecht
            | Self::HalterKeinSchluessel
            | Self::HalterFehler => 78,
            // The holder is missing or silent (section 5.1, table of the holder way): an exit of its own, so that "Lauf
            // starten" can name the holder without reading stderr (Projektentscheid, 27.11.2026).
            Self::HalterFehlt | Self::HalterFrist => 75,
            Self::ZielUnaufloesbar | Self::ZielOeffentlich | Self::ElternWeg => 69,
            Self::SocketBelegt | Self::ZaehlungFehler | Self::ProtokollFehlt => 74,
            Self::Intern | Self::KindVerboten => 70,
            Self::Kernabbild => 5,
        }
    }

    /// The line on stderr: `<code>: <grund>` and a line feed.
    #[must_use]
    pub fn zeile(self) -> String {
        format!("{}: {}\n", self.code(), self.grund())
    }
}

/// A failure before readiness with, for step 3 of mode 2, the code the holder answered. [`Startfehler`] stays a plain
/// code; only a refusal of the holder carries the second part.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Abbruch {
    /// The failure.
    pub fehler: Startfehler,
    /// The code of the holder in the form `^halter\.[a-z_]{1,40}$`, only for [`Startfehler::HalterFehler`] and
    /// [`Startfehler::HalterKeinSchluessel`]; never any other part of the answer.
    pub halter_code: Option<String>,
}

impl From<Startfehler> for Abbruch {
    fn from(fehler: Startfehler) -> Self {
        Self {
            fehler,
            halter_code: None,
        }
    }
}

impl Abbruch {
    /// The second line on stderr, `mw.halter_grund: <halter-code>` and a line feed, if there is a code of the holder
    /// that fits the failure and the closed form; else `None`. The check stands here again, so a field set by hand
    /// cannot bring any other text to stderr.
    #[must_use]
    pub fn grundzeile(&self) -> Option<String> {
        let code = self.halter_code.as_deref()?;
        (matches!(
            self.fehler,
            Startfehler::HalterFehler | Startfehler::HalterKeinSchluessel
        ) && crate::halter::halter_code_form(code))
        .then(|| format!("mw.halter_grund: {code}\n"))
    }
}

/// The variables of the environment that OpenSSL follows (section 3, F1); stage 0 refuses the start if one is set.
pub const UMGEBUNG_UNSICHER: [&str; 3] = ["SSL_CERT_FILE", "SSL_CERT_DIR", "OPENSSL_CONF"];

/// Stage 0 (section 3, F1): whether none of [`UMGEBUNG_UNSICHER`] is set, also not empty. `wert` reads one variable of
/// the own environment; neither name nor value goes anywhere else.
#[must_use]
pub fn umgebung_sicher(wert: impl Fn(&'static str) -> Option<OsString>) -> bool {
    UMGEBUNG_UNSICHER.iter().all(|n| wert(n).is_none())
}

/// Step 1 under Windows (section 17a.2, decision of the orchestrator, 01.12.2026, E5): the result of
/// `winsys::kernabbild_abschirmen` (exclusion from Windows Error Reporting, key `LocalDumps\modellweg.exe` with `DumpCount` 0)
/// as the behaviour of the start. A refusal writes the line of [`Startfehler::Kernabbild`] and a second line
/// `mw.kernabbild_grund: <code of winsys>` and returns exit 5 (fail closed), as under Linux. Success writes nothing.
///
/// # Errors
/// The exit code 5.
pub fn abschirmen_windows(
    ergebnis: Result<(), winsys::Kernabbildfehler>,
    stderr: &mut dyn Write,
) -> Result<(), u8> {
    let Err(grund) = ergebnis else {
        return Ok(());
    };
    let exit = fehler(stderr, Startfehler::Kernabbild);
    let _ = writeln!(stderr, "mw.kernabbild_grund: {}", grund.code());
    let _ = stderr.flush();
    Err(exit)
}

/// The beginning of the start under Windows, before the call is read: stage 0 (`wert` reads one variable of the own
/// environment) and then step 1 (`schritt_1`, the core image step). `schritt_1` runs only after stage 0 has passed, and the
/// caller goes on to the call, the key file and the port only after `Ok`. Nothing here reads a file or opens a port.
///
/// # Errors
/// The exit code of stage 0 (78) or of step 1 (5), after its stderr lines.
pub fn anfang_windows(
    wert: impl Fn(&'static str) -> Option<OsString>,
    schritt_1: impl FnOnce() -> Result<(), winsys::Kernabbildfehler>,
    stderr: &mut dyn Write,
) -> Result<(), u8> {
    if !umgebung_sicher(wert) {
        return Err(fehler(stderr, Startfehler::UmgebungUnsicher));
    }
    abschirmen_windows(schritt_1(), stderr)
}

/// The name of the program in the start line of a trial run.
pub const PROGRAMM: &str = "modellweg";
/// The line on stderr before readiness in a trial run (step 8).
pub const PROBELAUF_ZEILE: &str = "mw.probelauf: Marker werden gezählt\n";

/// Step 5 of a trial run: the count file with its first state, then the start line.
pub(crate) fn probelauf_starten(
    a: &aufruf::Aufruf,
    uhr: &Uhr,
) -> Result<Option<Zaehlung>, Startfehler> {
    let Some(p) = &a.probelauf else {
        return Ok(None);
    };
    let z = Zaehlung::neu(p.marker.clone(), p.datei.clone(), a.sitzung.clone());
    z.anfang().map_err(|_| Startfehler::ZaehlungFehler)?;
    let zeile = Probelauf {
        zeit_ms: uhr(),
        programm: PROGRAMM.to_owned(),
        sitzung: a.sitzung.clone(),
        anzahl: u32::try_from(z.anzahl()).map_err(|_| Startfehler::Intern)?,
    };
    protokoll::anhaengen_probelauf(&a.protokoll, &zeile)
        .map_err(|_| Startfehler::ProtokollFehlt)?;
    Ok(Some(z))
}

pub(crate) fn schluesselfehler(f: Schluesselfehler) -> Startfehler {
    match f {
        Schluesselfehler::Datei => Startfehler::SchluesselDatei,
        Schluesselfehler::Form => Startfehler::SchluesselForm,
    }
}

/// The system time in milliseconds since 1970; `i64::MIN` (no valid time, so the line fails closed) if the clock
/// cannot be read.
#[must_use]
pub fn jetzt_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .ok()
        .and_then(|d| i64::try_from(d.as_millis()).ok())
        .unwrap_or(i64::MIN)
}

/// Writes the stderr line of a failure and returns its exit code.
pub(crate) fn fehler(stderr: &mut dyn Write, f: Startfehler) -> u8 {
    let _ = stderr.write_all(f.zeile().as_bytes());
    let _ = stderr.flush();
    f.exit()
}

/// Writes the stderr lines of a failure of the start and returns its exit code: the line `<code>: <grund>` and, if the
/// holder refused in step 3 with a code of the closed form, the second line `mw.halter_grund: <halter-code>`. The exit
/// code and the first line are those of [`fehler`].
pub fn abbruch_melden(stderr: &mut dyn Write, a: &Abbruch) -> u8 {
    let exit = fehler(stderr, a.fehler);
    if let Some(z) = a.grundzeile() {
        let _ = stderr.write_all(z.as_bytes());
        let _ = stderr.flush();
    }
    exit
}

#[cfg(test)]
mod tests {
    use super::*;
    use winsys::Kernabbildfehler;

    /// Step 1 under Windows: success writes nothing; each reason of winsys ends with exit 5, the line of `mw.kernabbild` and
    /// the line with the code of winsys, as under Linux.
    #[test]
    fn schritt_1_unter_windows_endet_mit_5_und_dem_grund_von_winsys() {
        let mut err = Vec::new();
        assert_eq!(abschirmen_windows(Ok(()), &mut err), Ok(()));
        assert!(err.is_empty(), "no line on success");
        for grund in [
            Kernabbildfehler::WerAusschluss,
            Kernabbildfehler::LocaldumpsFehlt,
            Kernabbildfehler::LocaldumpsTyp,
            Kernabbildfehler::LocaldumpsWert,
        ] {
            let mut err = Vec::new();
            assert_eq!(abschirmen_windows(Err(grund), &mut err), Err(5));
            assert_eq!(
                String::from_utf8(err).expect("utf-8"),
                format!(
                    "mw.kernabbild: Kernabbild nicht abschirmbar\nmw.kernabbild_grund: {}\n",
                    grund.code()
                )
            );
        }
        assert_eq!(winsys::KERNABBILD_EXIT, Startfehler::Kernabbild.exit());
    }

    /// The order of the beginning under Windows: stage 0 before step 1, and step 1 is the only thing that runs after it. A
    /// variable of OpenSSL ends with 78 before the core image step runs; a refusal of step 1 ends with 5; only success lets the
    /// caller go on to the call, the key file and the port.
    #[test]
    fn unter_windows_kommt_stufe_0_vor_schritt_1() {
        let mut lief = false;
        let mut err = Vec::new();
        let r = anfang_windows(
            |n| (n == "SSL_CERT_FILE").then(OsString::new),
            || {
                lief = true;
                Ok(())
            },
            &mut err,
        );
        assert_eq!(r, Err(78));
        assert!(!lief, "step 1 must not run after a failed stage 0");
        assert_eq!(err, b"mw.umgebung_unsicher: Umgebung unsicher\n");

        let mut err = Vec::new();
        let r = anfang_windows(
            |_| None,
            || Err(Kernabbildfehler::LocaldumpsFehlt),
            &mut err,
        );
        assert_eq!(r, Err(5));
        assert_eq!(
            err,
            b"mw.kernabbild: Kernabbild nicht abschirmbar\nmw.kernabbild_grund: kernabbild.localdumps_fehlt\n"
        );

        let mut lief = false;
        let mut err = Vec::new();
        let r = anfang_windows(
            |_| None,
            || {
                lief = true;
                Ok(())
            },
            &mut err,
        );
        assert_eq!(r, Ok(()));
        assert!(lief);
        assert!(err.is_empty(), "no line on success");
    }
}
