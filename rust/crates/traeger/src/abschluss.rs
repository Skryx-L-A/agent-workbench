//! A64: the end of a child under `ConPTY`. The logic is the same on every system and is tested under Linux; only Windows needs it.
//!
//! Under `ConPTY` the output of a child does not end when the child ends: the pipe closes only with `ClosePseudoConsole` (measured in the Windows
//! VM, 20.11.2026: the child ended, but no case got `Kindende`; the reading of the output waits for its end, see `Kind::lies`). So, where the
//! output stays open, the session watches the process itself. When the process has ended and the output has not, it closes the pseudo console
//! once (in `portable-pty` 0.9.0 the pseudo console closes when the master of the PTY is dropped: `win/psuedocon.rs:73-77`, `Drop for
//! PsuedoCon`, and `win/conpty.rs:26-33`, the master holds it), keeps reading the rest of the output until the pipe ends, and only then reports
//! `Kindende` (TR2: the output comes first, then `Kindende`). The process is asked without waiting whether its process object is signaled
//! (`winsys::prozess_signalisiert` with no wait, `src/sys/windows.rs`). Nachtrag 02.12.2026: before, `Child::try_wait` (`GetExitCodeProcess`) was
//! asked; it gives the code already while `ExitProcess` runs, and the close event of the pseudo console then ended the child with
//! `0xC000013A` (`tr12_kind_zeilen`, 1 of 220 runs in the Windows VM). Closing sends `CTRL_CLOSE_EVENT` "to each client application that
//! is still connected" (Microsoft Learn, `ClosePseudoConsole`, Remarks).
//!
//! Second step of the Nachtrag (VM run of 02.12.2026): in 1 of 220 runs of `tr12_kind_zeilen` the process object did not get signaled
//! within the deadline of the case (3 s without progress) after all of its output; the child stayed in `ExitProcess` while its pseudo console was open (before, the early close
//! ended exactly such a child with `0xC000013A`). So the wait has a deadline: is the exit code set and the process object still not
//! signaled after [`NACHLAUF_FRIST`], the pseudo console closes anyway, and `Kindende` carries the code the program set itself (the value
//! it gave `ExitProcess`, read before the close), not the code the close event leaves.

use std::time::{Duration, Instant};

/// How long the session waits, after the exit code of the process is set, for its process object to get signaled before it closes the
/// pseudo console anyway.
pub(crate) const NACHLAUF_FRIST: Duration = Duration::from_secs(1);

/// What the session does next.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Aktion {
    /// Wait for output or for the end of the process.
    Warten,
    /// The process has ended (or its deadline after the exit code passed) and the output has not: the pseudo console was closed just now;
    /// the rest of the output follows, then the end.
    Schliessen,
    /// The output has ended: wait for the process and report `Kindende`.
    Melden,
}

/// The side of the session that the logic asks and tells.
pub(crate) trait Prozessende {
    /// `true` once the process has ended for good (asked without waiting): under Windows its process object is signaled, a set exit code
    /// alone is not enough.
    fn beendet(&mut self) -> bool;
    /// The exit code, once the process has set it (asked without waiting; under Windows `GetExitCodeProcess`, also while `ExitProcess`
    /// still runs).
    fn code(&mut self) -> Option<u32>;
    /// Closes the pseudo console.
    fn schliessen(&mut self);
}

/// The state of the end logic of one session.
#[derive(Debug, Default)]
pub(crate) struct Abschluss {
    geschlossen: bool,
    /// When the exit code was first seen while the process had not ended for good.
    code_seit: Option<Instant>,
    /// The code the program set, when the pseudo console was closed before the process ended for good.
    vor_dem_ende: Option<u32>,
}

impl Abschluss {
    /// One step at the time `jetzt`. `ausgabe_zu_ende`: the reading thread has reported the end of the output.
    ///
    /// - The output has ended: [`Aktion::Melden`]; the process is not asked and nothing is closed (the output had all of its bytes).
    /// - The output goes on, the pseudo console is not closed yet and the process has ended for good: close it once, [`Aktion::Schliessen`].
    /// - The same, when the exit code is set and [`NACHLAUF_FRIST`] has passed since it was first seen: close it once and keep the code.
    /// - Otherwise [`Aktion::Warten`]. After closing, the process is not asked again.
    pub(crate) fn schritt(
        &mut self,
        ausgabe_zu_ende: bool,
        jetzt: Instant,
        quelle: &mut impl Prozessende,
    ) -> Aktion {
        if ausgabe_zu_ende {
            return Aktion::Melden;
        }
        if self.geschlossen {
            return Aktion::Warten;
        }
        if quelle.beendet() {
            self.geschlossen = true;
            quelle.schliessen();
            return Aktion::Schliessen;
        }
        if let Some(code) = quelle.code() {
            let seit = *self.code_seit.get_or_insert(jetzt);
            if jetzt.duration_since(seit) >= NACHLAUF_FRIST {
                self.geschlossen = true;
                self.vor_dem_ende = Some(code);
                quelle.schliessen();
                return Aktion::Schliessen;
            }
        }
        Aktion::Warten
    }

    /// The code for `Kindende`: the code the program set, if the pseudo console was closed before the process ended for good (the close
    /// event may have replaced it); otherwise `endcode`, the code of the ended process.
    pub(crate) fn kindende_code(&self, endcode: u32) -> u32 {
        self.vor_dem_ende.unwrap_or(endcode)
    }

    /// The state after the deadline closed the pseudo console with `code` (for the tests of the wiring in `kind.rs`, which run under Unix).
    #[cfg(all(test, unix))]
    pub(crate) fn nach_frist(code: u32) -> Self {
        Self {
            geschlossen: true,
            code_seit: None,
            vor_dem_ende: Some(code),
        }
    }

    /// `true` if the deadline closed the pseudo console before the process ended for good (`Kind::konsole_frist`).
    pub(crate) fn frist_gegriffen(&self) -> bool {
        self.vor_dem_ende.is_some()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// One millisecond less than the deadline is still before it.
    const VOR_DER_FRIST: Duration = NACHLAUF_FRIST.saturating_sub(Duration::from_millis(1));

    /// A stand-in for the session: it says whether the process has ended for good and which code it has set, and counts what it was asked
    /// and told.
    #[derive(Default)]
    struct Attrappe {
        beendet: bool,
        code: Option<u32>,
        gefragt: usize,
        geschlossen: usize,
    }

    impl Prozessende for Attrappe {
        fn beendet(&mut self) -> bool {
            self.gefragt += 1;
            self.beendet
        }

        fn code(&mut self) -> Option<u32> {
            self.code
        }

        fn schliessen(&mut self) {
            self.geschlossen += 1;
        }
    }

    #[test]
    fn solange_der_prozess_laeuft_wird_gewartet_und_nichts_geschlossen() {
        let mut abschluss = Abschluss::default();
        let mut quelle = Attrappe::default();
        let t0 = Instant::now();
        for i in 0..3 {
            let jetzt = t0 + NACHLAUF_FRIST * (i * 5);
            assert_eq!(abschluss.schritt(false, jetzt, &mut quelle), Aktion::Warten);
        }
        assert_eq!((quelle.gefragt, quelle.geschlossen), (3, 0));
        assert_eq!(abschluss.kindende_code(7), 7);
    }

    #[test]
    fn ist_der_prozess_zu_ende_und_die_ausgabe_nicht_wird_einmal_geschlossen_und_nicht_gemeldet() {
        let mut abschluss = Abschluss::default();
        let mut quelle = Attrappe {
            beendet: true,
            code: Some(0),
            ..Attrappe::default()
        };
        let t0 = Instant::now();
        assert_eq!(
            abschluss.schritt(false, t0, &mut quelle),
            Aktion::Schliessen
        );
        assert_eq!(quelle.geschlossen, 1);
        // the rest of the output is still on its way: wait, close nothing more, ask no more
        for _ in 0..3 {
            assert_eq!(abschluss.schritt(false, t0, &mut quelle), Aktion::Warten);
        }
        assert_eq!((quelle.gefragt, quelle.geschlossen), (1, 1));
        // the process ended for good: its own code counts
        assert_eq!(abschluss.kindende_code(5), 5);
    }

    /// The order of the Nachtrag of 02.12.2026: a set exit code alone does not close the pseudo console before the deadline.
    #[test]
    fn ein_gesetzter_code_schliesst_erst_nach_der_frist_und_vorher_schliesst_nur_das_ende() {
        let t0 = Instant::now();
        let fast = VOR_DER_FRIST;
        // the code is set, the process object is not signaled yet: wait up to just before the deadline
        let mut abschluss = Abschluss::default();
        let mut quelle = Attrappe {
            code: Some(0),
            ..Attrappe::default()
        };
        assert_eq!(abschluss.schritt(false, t0, &mut quelle), Aktion::Warten);
        assert_eq!(
            abschluss.schritt(false, t0 + fast, &mut quelle),
            Aktion::Warten
        );
        assert_eq!(quelle.geschlossen, 0);
        // then the process ends for good: it closes now, and the code of the ended process counts
        quelle.beendet = true;
        assert_eq!(
            abschluss.schritt(false, t0 + fast, &mut quelle),
            Aktion::Schliessen
        );
        assert_eq!(quelle.geschlossen, 1);
        assert_eq!(abschluss.kindende_code(0xC000_013A), 0xC000_013A);
        assert!(!abschluss.frist_gegriffen());
    }

    /// A process that stays in its end: after the deadline the pseudo console closes once, and `Kindende` carries the code the program
    /// set, not the code the close event leaves. The deadline counts from the first time the code was seen.
    #[test]
    fn bleibt_der_prozess_im_ende_schliesst_die_frist_und_der_eigene_code_bleibt() {
        let t0 = Instant::now();
        let mut abschluss = Abschluss::default();
        let mut quelle = Attrappe::default();
        // still running at t0: the deadline does not start
        assert_eq!(abschluss.schritt(false, t0, &mut quelle), Aktion::Warten);
        // the code is set from t1 on
        quelle.code = Some(0);
        let t1 = t0 + NACHLAUF_FRIST;
        assert_eq!(abschluss.schritt(false, t1, &mut quelle), Aktion::Warten);
        assert_eq!(
            abschluss.schritt(false, t1 + VOR_DER_FRIST, &mut quelle),
            Aktion::Warten
        );
        assert_eq!(quelle.geschlossen, 0);
        assert_eq!(
            abschluss.schritt(false, t1 + NACHLAUF_FRIST, &mut quelle),
            Aktion::Schliessen
        );
        assert_eq!(quelle.geschlossen, 1);
        assert_eq!(
            abschluss.schritt(false, t1 + NACHLAUF_FRIST * 3, &mut quelle),
            Aktion::Warten
        );
        assert_eq!(quelle.geschlossen, 1);
        assert_eq!(abschluss.kindende_code(0xC000_013A), 0);
        assert!(abschluss.frist_gegriffen());
        assert_eq!(
            abschluss.schritt(true, t1 + NACHLAUF_FRIST * 3, &mut quelle),
            Aktion::Melden
        );
    }

    #[test]
    fn kindende_kommt_erst_nach_dem_ende_der_ausgabe() {
        let mut abschluss = Abschluss::default();
        let mut quelle = Attrappe::default();
        let t0 = Instant::now();
        // the process runs, then ends; at no step before the end of the output is `Melden` the answer
        let mut aktionen = vec![abschluss.schritt(false, t0, &mut quelle)];
        quelle.beendet = true;
        aktionen.push(abschluss.schritt(false, t0, &mut quelle));
        aktionen.push(abschluss.schritt(false, t0, &mut quelle));
        assert_eq!(
            aktionen,
            [Aktion::Warten, Aktion::Schliessen, Aktion::Warten]
        );
        // the output ends after the closing: now, and only now, the end is reported
        assert_eq!(abschluss.schritt(true, t0, &mut quelle), Aktion::Melden);
        assert_eq!(quelle.geschlossen, 1);
    }

    #[test]
    fn endet_die_ausgabe_von_selbst_wird_gemeldet_ohne_den_prozess_zu_fragen_und_ohne_zu_schliessen()
     {
        // Linux and macOS: the output ends with the child
        let mut abschluss = Abschluss::default();
        let mut quelle = Attrappe {
            beendet: true,
            ..Attrappe::default()
        };
        assert_eq!(
            abschluss.schritt(true, Instant::now(), &mut quelle),
            Aktion::Melden
        );
        assert_eq!((quelle.gefragt, quelle.geschlossen), (0, 0));
    }
}
