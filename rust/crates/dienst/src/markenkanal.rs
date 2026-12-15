//! The channel of the marker in the starter under Windows (Nachtrag "Kanal der Marke", `rust/spec/start/marke-kanal.md`, section
//! 5 point 2; contract `dienst`, section 21a, point 10 of the Nachtrag "Starter gebaut"). "Lauf starten" hands the starter the read
//! end of a pipe and names its handle in `WB_GATE_KANAL`. When the environment of the starter carries the variable, the starter
//! checks it before it makes the agent: a decimal number, not one of its own standard handles, a valid handle, of the type pipe;
//! otherwise it ends with 69 and `lauf.einschluss_fehlt`, and the agent never comes to be. The agent then inherits exactly this
//! handle through `PROC_THREAD_ATTRIBUTE_HANDLE_LIST`, nothing else. Without the variable nothing changes: no handle is inherited.
//!
//! This module holds the decisions only, so that their cases run under Linux too; `sys/windows.rs` asks the system and calls the
//! API. The starter never reads from the channel and never sees the value of the marker.
#![cfg_attr(
    unix,
    allow(
        dead_code,
        reason = "only the starter under Windows takes the channel; the cases run on every system"
    )
)]

use std::ffi::OsStr;

/// The variable that names the channel (section 3 point 3): the value of the handle as a decimal number, never the marker.
pub(crate) const VARIABLE: &str = "WB_GATE_KANAL";

/// What the system says about a handle of the starter.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Art {
    /// No open handle of this process (`GetHandleInformation` fails).
    Ungueltig,
    /// An open handle whose `GetFileType` is `FILE_TYPE_PIPE`; `vererbbar` when `GetHandleInformation` gives
    /// `HANDLE_FLAG_INHERIT`.
    Pipe {
        /// The handle carries `HANDLE_FLAG_INHERIT`.
        vererbbar: bool,
    },
    /// An open handle of another type.
    Andere,
}

/// The channel the starter hands on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Kanal {
    /// The environment carries no `WB_GATE_KANAL`: the start stays as before.
    Keiner,
    /// The value of the checked handle of the read end.
    Griff(usize),
}

/// The variable is there but names no pipe of the starter: the starter ends with 69 and the line of `lauf.einschluss_fehlt`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Abgelehnt {
    /// The value is not a decimal number of a handle (empty, a sign, a leading zero, another character, 0, out of
    /// range, or no multiple of 4).
    KeineZahl,
    /// The value is one of the standard handles of the starter (stdin, stdout or stderr): the starter would close it after the
    /// start and then write its own lines to a closed handle (Nachtrag "Kanal der Marke", section 9 point 8).
    Standardgriff,
    /// No open handle of the starter has this value.
    KeinGriff,
    /// The handle is open but no pipe.
    KeinePipe,
    /// The handle is an open pipe without `HANDLE_FLAG_INHERIT`: `CreateProcessW` would refuse the list, so the starter ends here,
    /// at the step of the channel, and not at the step of making the agent.
    NichtVererbbar,
}

/// The value of the variable as a handle: only the plain decimal form (digits only, no sign, no leading zero), not 0, not above
/// `isize::MAX` (a negative `HANDLE` is a pseudo handle such as the own process, never an inherited one), and a multiple of 4. The
/// kernel ignores the two low bits of a handle value (tag bits): 85, 86 and 87 name the handle 84, so they could pass the
/// comparison with the standard handles and still reach one of them.
pub(crate) fn griff_lesen(wert: &OsStr) -> Option<usize> {
    let text = wert.to_str()?;
    let ziffern = !text.is_empty() && text.bytes().all(|b| b.is_ascii_digit());
    if !ziffern || text.starts_with('0') {
        return None;
    }
    let zahl = text.parse::<usize>().ok()?;
    let grenze = usize::try_from(isize::MAX).unwrap_or(usize::MAX);
    (zahl <= grenze && zahl % 4 == 0).then_some(zahl)
}

/// The check of section 5 point 2: `wert` is the variable in the environment of the starter (`None` when it is not there),
/// `standard` gives the values of its standard handles (stdin, stdout, stderr), `art` asks the system about a handle. Without the
/// variable neither is asked, so the start stays as before; `standard` is asked only for a value of the right form, and `art` only
/// for a value of the right form that is none of the standard handles.
///
/// # Errors
///
/// [`Abgelehnt`] when the variable is there and does not name a pipe of the starter.
pub(crate) fn pruefen<S: AsRef<[usize]>>(
    wert: Option<&OsStr>,
    standard: impl FnOnce() -> S,
    art: impl FnOnce(usize) -> Art,
) -> Result<Kanal, Abgelehnt> {
    let Some(wert) = wert else {
        return Ok(Kanal::Keiner);
    };
    let griff = griff_lesen(wert).ok_or(Abgelehnt::KeineZahl)?;
    // the standard handles without their tag bits: `GetStdHandle` gives the value as it was set, and 87 names the handle 84
    if standard().as_ref().iter().any(|s| s & !3 == griff) {
        return Err(Abgelehnt::Standardgriff);
    }
    match art(griff) {
        Art::Pipe { vererbbar: true } => Ok(Kanal::Griff(griff)),
        Art::Pipe { vererbbar: false } => Err(Abgelehnt::NichtVererbbar),
        Art::Andere => Err(Abgelehnt::KeinePipe),
        Art::Ungueltig => Err(Abgelehnt::KeinGriff),
    }
}

/// How `CreateProcessW` makes the agent in the enclosure. Only [`plan`] makes one: the fields are private, and the number of
/// attributes follows from the handles.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Plan {
    /// The handles of `PROC_THREAD_ATTRIBUTE_HANDLE_LIST`: empty without a channel, otherwise exactly the read end.
    griffe: Vec<usize>,
    /// `bInheritHandles`.
    erben: bool,
}

impl Plan {
    /// The number of entries of the attribute list: `SECURITY_CAPABILITIES` alone, or with `PROC_THREAD_ATTRIBUTE_HANDLE_LIST`
    /// when there are handles.
    pub(crate) fn attribute(&self) -> u32 {
        1 + u32::from(!self.griffe.is_empty())
    }

    /// The handles of `PROC_THREAD_ATTRIBUTE_HANDLE_LIST`.
    pub(crate) fn griffe(&self) -> &[usize] {
        &self.griffe
    }

    /// `bInheritHandles`.
    pub(crate) fn erben(&self) -> bool {
        self.erben
    }
}

/// The plan for `kanal`. With a channel the agent inherits exactly its handle; without one, nothing (`bInheritHandles` 0, as
/// before). `ohne_liste` is the counter check of case W1 in the test build only: `bInheritHandles` 1 without the list, so the agent
/// inherits every inheritable handle of the starter; the delivered build passes `false`.
pub(crate) fn plan(kanal: Kanal, ohne_liste: bool) -> Plan {
    match kanal {
        Kanal::Keiner => Plan {
            griffe: Vec::new(),
            erben: false,
        },
        Kanal::Griff(_) if ohne_liste => Plan {
            griffe: Vec::new(),
            erben: true,
        },
        Kanal::Griff(griff) => Plan {
            griffe: vec![griff],
            erben: true,
        },
    }
}

/// The variable of the switches of the starter in the test build (a list with `,`).
pub(crate) const PRUEF_VARIABLE: &str = "WB_PRUEF_STARTER";
/// The switch of the counter check of W1 in that list.
pub(crate) const OHNE_GRIFFLISTE: &str = "ohne_griffliste";

/// Whether this is the test build (the feature `pruefbau`).
const PRUEFBAU: bool = cfg!(feature = "pruefbau");

/// The switch `ohne_griffliste`: only in the test build, when [`PRUEF_VARIABLE`] names [`OHNE_GRIFFLISTE`]. The delivered build
/// knows no switch: `&&` stops before the variable is read, and the list of handles is never left out, so no agent or worker can
/// turn it off by setting [`PRUEF_VARIABLE`]. One function for both builds (no `cfg` on it), so both runs of the mutation gate
/// judge the same code.
pub(crate) fn ohne_griffliste() -> bool {
    PRUEFBAU && schalter_an(std::env::var(PRUEF_VARIABLE).ok().as_deref())
}

/// Whether the list of switches `liste` names [`OHNE_GRIFFLISTE`] as one of its entries.
pub(crate) fn schalter_an(liste: Option<&str>) -> bool {
    liste.is_some_and(|l| l.split(',').any(|x| x == OHNE_GRIFFLISTE))
}

#[cfg(test)]
mod tests {
    use std::ffi::OsString;

    use super::*;

    fn wert(s: &str) -> OsString {
        OsString::from(s)
    }

    /// An `art` that must not be asked.
    fn nie(_: usize) -> Art {
        panic!("the system is asked although the form is wrong")
    }

    /// Standard handles that must not be asked.
    fn nie_standard() -> [usize; 3] {
        panic!("the standard handles are asked although there is no value of the right form")
    }

    /// A starter without standard handles.
    fn keine() -> [usize; 0] {
        []
    }

    /// The start of the starter before the channel (contract `dienst`, Nachtrag "Starter gebaut", point 3): the attribute list
    /// holds only `SECURITY_CAPABILITIES`, and `CreateProcessW` gets `bInheritHandles` 0.
    const HEUTE: Plan = Plan {
        griffe: Vec::new(),
        erben: false,
    };

    /// The case of section 5 point 2, without the variable: `lauf` under Windows hands on no `WB_GATE_KANAL` today, and without it
    /// the starter starts as before: the check asks the system nothing (neither the standard handles nor a handle) and never
    /// refuses, so the exit code 69 of the channel never comes; the plan is the one of today, with and without the switch of the
    /// counter check. The counter check: with the variable and a pipe, the plan differs in all three parts.
    #[test]
    fn ohne_variable_wie_heute_mit_gegenprobe() {
        let kanal = pruefen(None, nie_standard, nie);
        assert_eq!(kanal, Ok(Kanal::Keiner));
        assert_eq!(plan(Kanal::Keiner, false), HEUTE);
        assert_eq!(plan(Kanal::Keiner, true), HEUTE);
        // counter check
        let mit = pruefen(
            Some(&wert("1232")),
            || [84, 88, 92],
            |_| Art::Pipe { vererbbar: true },
        );
        assert_eq!(mit, Ok(Kanal::Griff(1232)));
        let p = plan(Kanal::Griff(1232), false);
        assert_ne!(p.attribute(), HEUTE.attribute());
        assert_ne!(p.griffe(), HEUTE.griffe());
        assert_ne!(p.erben(), HEUTE.erben());
    }

    #[test]
    fn eine_pipe_gibt_genau_diesen_griff() {
        let mut gefragt = None;
        let k = pruefen(Some(&wert("1232")), keine, |g| {
            gefragt = Some(g);
            Art::Pipe { vererbbar: true }
        });
        assert_eq!(gefragt, Some(1232));
        assert_eq!(k, Ok(Kanal::Griff(1232)));
        let p = plan(Kanal::Griff(1232), false);
        assert_eq!(p.attribute(), 2);
        assert_eq!(p.griffe(), vec![1232]);
        assert!(p.erben());
    }

    #[test]
    fn kein_griff_und_keine_pipe_werden_abgelehnt() {
        assert_eq!(
            pruefen(Some(&wert("1232")), keine, |_| Art::Ungueltig),
            Err(Abgelehnt::KeinGriff)
        );
        assert_eq!(
            pruefen(Some(&wert("1232")), keine, |_| Art::Andere),
            Err(Abgelehnt::KeinePipe)
        );
    }

    #[test]
    fn ein_standardgriff_wird_abgelehnt_ohne_das_system_zu_fragen() {
        let standard = [84, 88, 92];
        for g in ["84", "88", "92"] {
            assert_eq!(
                pruefen(Some(&wert(g)), || standard, nie),
                Err(Abgelehnt::Standardgriff),
                "{g:?}"
            );
        }
        // the counter check: a pipe that is no standard handle passes, with the same list
        assert_eq!(
            pruefen(
                Some(&wert("96")),
                || standard,
                |_| Art::Pipe { vererbbar: true }
            ),
            Ok(Kanal::Griff(96))
        );
        // without the variable the standard handles are never asked
        assert_eq!(pruefen(None, nie_standard, nie), Ok(Kanal::Keiner));
        // a wrong form is `KeineZahl` before the standard handles are asked (a missing one is null, 0)
        assert_eq!(
            pruefen(Some(&wert("0")), nie_standard, nie),
            Err(Abgelehnt::KeineZahl)
        );
    }

    #[test]
    fn falsche_formen_fragen_das_system_nie() {
        let zu_gross = (u128::from(u64::MAX) + 1).to_string();
        let ueber_isize = (u64::try_from(isize::MAX).unwrap_or(0) + 1).to_string();
        for f in [
            "",
            "0",
            "00",
            "012",
            "+12",
            "-12",
            " 12",
            "12 ",
            "12\n",
            "0x1c",
            "1_2",
            "١٢",
            zu_gross.as_str(),
            ueber_isize.as_str(),
        ] {
            assert_eq!(
                pruefen(Some(&wert(f)), nie_standard, nie),
                Err(Abgelehnt::KeineZahl),
                "{f:?}"
            );
        }
    }

    #[test]
    fn die_grenzen_der_zahl() {
        assert_eq!(griff_lesen(&wert("4")), Some(4));
        assert_eq!(griff_lesen(&wert("1")), None);
        // the largest multiple of 4 up to `isize::MAX`, and `isize::MAX` itself, which carries tag bits
        let max = isize::MAX - 3;
        assert_eq!(
            griff_lesen(&wert(&max.to_string())),
            usize::try_from(max).ok()
        );
        assert_eq!(griff_lesen(&wert(&isize::MAX.to_string())), None);
    }

    /// Section 9 point 8: the kernel ignores the two tag bits of a handle value, and 85, 86 and 87 reach the standard handle 84
    /// past the comparison. They are `KeineZahl` before the standard handles or the system are asked. The counter check: 84 has the
    /// form and goes on to the check of the standard handles (refused there), and 88 that is no standard handle passes as a pipe.
    #[test]
    fn tag_bits_sind_keine_zahl() {
        for g in ["85", "86", "87"] {
            assert_eq!(
                pruefen(Some(&wert(g)), nie_standard, nie),
                Err(Abgelehnt::KeineZahl),
                "{g:?}"
            );
        }
        assert_eq!(
            pruefen(Some(&wert("84")), || [84], nie),
            Err(Abgelehnt::Standardgriff)
        );
        assert_eq!(
            pruefen(
                Some(&wert("88")),
                || [84],
                |_| Art::Pipe { vererbbar: true }
            ),
            Ok(Kanal::Griff(88))
        );
    }

    /// Section 5 point 2: an open pipe without `HANDLE_FLAG_INHERIT` ends at the step of the channel (`8a.kanal`), not later by
    /// `CreateProcessW` (`8a.erzeugen`). The counter check: the same pipe with the flag passes.
    #[test]
    fn standardgriffe_ohne_tag_bits() {
        // a standard handle 87 names the handle 84: the channel 84 is refused as a standard handle, before the system is asked
        assert_eq!(
            pruefen(Some(&wert("84")), || [87], nie),
            Err(Abgelehnt::Standardgriff)
        );
        // the counter check: 88 is another handle and passes as a pipe
        assert_eq!(
            pruefen(
                Some(&wert("88")),
                || [87],
                |_| Art::Pipe { vererbbar: true }
            ),
            Ok(Kanal::Griff(88))
        );
    }

    #[test]
    fn eine_pipe_ohne_vererbung_wird_abgelehnt() {
        assert_eq!(
            pruefen(Some(&wert("96")), keine, |_| Art::Pipe { vererbbar: false }),
            Err(Abgelehnt::NichtVererbbar)
        );
        assert_eq!(
            pruefen(Some(&wert("96")), keine, |_| Art::Pipe { vererbbar: true }),
            Ok(Kanal::Griff(96))
        );
    }

    #[test]
    fn die_gegenprobe_ohne_liste_erbt_alles() {
        // the counter check of W1: without the list the agent would inherit every inheritable handle of the starter
        let p = plan(Kanal::Griff(8), true);
        assert!(p.erben());
        assert_eq!(p.griffe(), Vec::<usize>::new());
        assert_eq!(p.attribute(), 1);
        // without a channel the switch changes nothing
        assert_eq!(plan(Kanal::Keiner, true), plan(Kanal::Keiner, false));
    }

    #[test]
    fn die_liste_der_schalter() {
        assert!(schalter_an(Some(OHNE_GRIFFLISTE)));
        assert!(schalter_an(Some("ohne_pruefung,ohne_griffliste")));
        assert!(!schalter_an(None));
        assert!(!schalter_an(Some("")));
        assert!(!schalter_an(Some("ohne_pruefung")));
        assert!(!schalter_an(Some("ohne_griffliste_x")));
        assert!(!schalter_an(Some("ohne_griffliste ")));
    }

    /// Marks the run of [`schalter_innen`] in a child of [`ohne_pruefbau_kein_schalter`]: `mit` with the variable, `ohne` without.
    const INNEN: &str = "WB_MARKENKANAL_INNEN";

    /// The case of the delivered build (section 7, counter check of W1): with `WB_PRUEF_STARTER=ohne_griffliste` in the
    /// environment the build without `pruefbau` still makes the list with exactly the handle; the test build with `pruefbau` leaves
    /// it out (the counter check). Without the variable no build leaves it out. The variable is set in a child of this test program
    /// (no `set_var`, no `unsafe`), which runs [`schalter_innen`] alone.
    #[test]
    fn ohne_pruefbau_kein_schalter() {
        for innen in ["mit", "ohne"] {
            let programm = std::env::current_exe().expect("current_exe");
            let mut kind = std::process::Command::new(programm);
            kind.args([
                "--exact",
                "markenkanal::tests::schalter_innen",
                "--test-threads=1",
            ])
            .env(INNEN, innen);
            if innen == "mit" {
                kind.env(PRUEF_VARIABLE, format!("ohne_pruefung,{OHNE_GRIFFLISTE}"));
            } else {
                kind.env_remove(PRUEF_VARIABLE);
            }
            let aus = kind.output().expect("child");
            let text = String::from_utf8_lossy(&aus.stdout);
            assert!(aus.status.success(), "{innen}: {text}");
            // the inner case ran, it was not filtered out
            assert!(text.contains("1 passed"), "{innen}: {text}");
        }
    }

    /// The inner part of [`ohne_pruefbau_kein_schalter`]; without [`INNEN`] it does nothing.
    #[test]
    fn schalter_innen() {
        let Some(innen) = std::env::var_os(INNEN) else {
            return;
        };
        let mit_variable = innen == "mit";
        assert_eq!(std::env::var_os(PRUEF_VARIABLE).is_some(), mit_variable);
        // only the test build with the variable leaves the list out
        let erwartet = mit_variable && cfg!(feature = "pruefbau");
        assert_eq!(ohne_griffliste(), erwartet);
        let p = plan(Kanal::Griff(8), ohne_griffliste());
        if erwartet {
            assert_eq!(p.griffe(), Vec::<usize>::new());
        } else {
            assert_eq!(p.griffe(), vec![8]);
            assert_eq!(p.attribute(), 2);
        }
    }
}
