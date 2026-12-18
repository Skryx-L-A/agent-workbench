//! The pure core: the call, the order of the checks, the codes and exit codes (contract `kosten-auswertung`, section 9).
//!
//! The core opens no file and reads no clock. The setting, the lines of the chain and the export go through
//! [`Umgebung`].

pub mod aufruf;
pub mod betrieb;
pub mod budget;
pub mod einstellung;
pub mod rechnung;
pub mod zeile;

use serde_json::{Value, json};

pub use einstellung::{Budget, Einstellung, Ziel};
pub use zeile::Satz;

use aufruf::{Aufruf, Befehl};
use zeile::Lesung;

/// The reason of `ka.vorgabe` when the setting breaks the bounds of the contract.
pub const EINSTELLUNG_UNGUELTIG: &str = "kosten.einstellung_ungueltig";

/// Why the chain gives no lines.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Kettenfehler {
    /// The folder is missing or cannot be read (`ka.protokoll_fehlt`).
    OrdnerFehlt,
    /// A break of the chain (`ka.kette_bruch`), with the fields of contract 5.
    Bruch {
        /// The name of the file, without folder.
        datei: String,
        /// The code of the reason.
        grund: String,
        /// The line, or `None`.
        zeile: Option<u64>,
    },
}

/// What the core needs from outside.
pub trait Umgebung {
    /// The setting, or the code of the loader that failed.
    ///
    /// # Errors
    /// The code of the loader.
    fn einstellung(&mut self) -> Result<Einstellung, String>;
    /// True when the export file exists already.
    fn export_vorhanden(&mut self, pfad: &str) -> bool;
    /// Checks the chain in `ordner` and shows every line to `sicht` with its file, its line number and its value, in
    /// the order of the chain.
    ///
    /// # Errors
    /// A missing folder or a break; lines shown before an error do not count.
    fn kette(
        &mut self,
        ordner: &str,
        sicht: &mut dyn FnMut(&str, u64, &Value),
    ) -> Result<(), Kettenfehler>;
    /// Writes the export as a new file; false when it could not, and then no file remains.
    fn export_schreiben(&mut self, pfad: &str, inhalt: &str) -> bool;
}

/// The end of a run.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ausgang {
    /// The exit code.
    pub exit: u8,
    /// The bytes for stdout.
    pub stdout: String,
    /// The bytes for stderr.
    pub stderr: String,
}

/// One JSON line in RFC 8785 with a line feed.
fn zeile_text(wert: &Value) -> String {
    formate::kette::kanonisch(wert).map_or_else(|_| String::new(), |t| t + "\n")
}

/// An end with one line on stdout.
fn ende(exit: u8, wert: &Value) -> Ausgang {
    Ausgang {
        exit,
        stdout: zeile_text(wert),
        stderr: String::new(),
    }
}

/// An end with only a code.
fn code(exit: u8, code: &str) -> Ausgang {
    ende(exit, &json!({"code": code, "ok": false}))
}

/// Collects the counted lines and the first wrong line of each kind while the chain is read.
struct Leser<'a> {
    aufruf: &'a Aufruf,
    waehrung: Option<String>,
    saetze: Vec<Satz>,
    form: Option<(String, u64, &'static str)>,
    gemischt: Option<(String, u64)>,
}

impl Leser<'_> {
    fn sicht(&mut self, datei: &str, nummer: u64, wert: &Value) {
        match zeile::lesen(wert, datei, nummer, self.aufruf.von, self.aufruf.bis) {
            Lesung::Ignoriert | Lesung::Ausserhalb => {}
            Lesung::Fehler(feld) => {
                if self.form.is_none() {
                    self.form = Some((datei.to_owned(), nummer, feld));
                }
            }
            Lesung::Satz(satz) => {
                if let Some(b) = &satz.kosten {
                    match &self.waehrung {
                        Some(w) if *w != b.waehrung => {
                            if self.gemischt.is_none() {
                                self.gemischt = Some((datei.to_owned(), nummer));
                            }
                        }
                        Some(_) => {}
                        None => self.waehrung = Some(b.waehrung.clone()),
                    }
                }
                self.saetze.push(*satz);
            }
        }
    }
}

/// One run of the program: `args` are the arguments after the program name.
pub fn lauf(args: &[String], umgebung: &mut dyn Umgebung) -> Ausgang {
    let Some(aufruf) = aufruf::lesen(args) else {
        return Ausgang {
            exit: 64,
            stdout: String::new(),
            stderr: "ka.aufruf\n".to_owned(),
        };
    };
    let einstellung = match umgebung.einstellung() {
        Ok(e) if e.gueltig() => e,
        Ok(_) => {
            return ende(
                78,
                &json!({"code": "ka.vorgabe", "grund": EINSTELLUNG_UNGUELTIG, "ok": false}),
            );
        }
        Err(grund) => {
            return ende(
                78,
                &json!({"code": "ka.vorgabe", "grund": grund, "ok": false}),
            );
        }
    };
    if !einstellung.budgets.is_empty() && einstellung.waehrung.is_none() {
        return code(78, "ka.budget_ohne_preise");
    }
    if !einstellung.an {
        return code(2, "ka.aus");
    }
    if let Some(pfad) = &aufruf.export
        && umgebung.export_vorhanden(pfad)
    {
        return code(73, "ka.export_vorhanden");
    }
    let mut leser = Leser {
        aufruf: &aufruf,
        waehrung: einstellung.waehrung.clone(),
        saetze: Vec::new(),
        form: None,
        gemischt: None,
    };
    match umgebung.kette(&aufruf.protokoll, &mut |d, n, w| leser.sicht(d, n, w)) {
        Ok(()) => {}
        Err(Kettenfehler::OrdnerFehlt) => return code(66, "ka.protokoll_fehlt"),
        Err(Kettenfehler::Bruch {
            datei,
            grund,
            zeile,
        }) => {
            return ende(
                65,
                &json!({"bruch": {"datei": datei, "grund": grund, "zeile": zeile}, "code": "ka.kette_bruch", "ok": false}),
            );
        }
    }
    if let Some((datei, zeile, feld)) = leser.form {
        return ende(
            65,
            &json!({"code": "ka.zeile_form", "datei": datei, "feld": feld, "ok": false, "zeile": zeile}),
        );
    }
    if let Some((datei, zeile)) = leser.gemischt {
        return ende(
            65,
            &json!({"code": "ka.waehrung_gemischt", "datei": datei, "ok": false, "zeile": zeile}),
        );
    }
    let waehrung = leser.waehrung.as_deref();
    match aufruf.befehl {
        Befehl::Aufrufe => Ausgang {
            exit: 0,
            stdout: rechnung::aufrufe(&einstellung, &leser.saetze, waehrung)
                .iter()
                .map(zeile_text)
                .collect(),
            stderr: String::new(),
        },
        Befehl::Auswertung => {
            let mut a = rechnung::auswertung(&einstellung, &aufruf, &leser.saetze, waehrung);
            if let Some(pfad) = &aufruf.export {
                if !umgebung.export_schreiben(pfad, &a.csv) {
                    return code(73, "ka.export_schreiben");
                }
                a.ausgabe["export"] = json!({"zeilen": a.csv_zeilen});
            }
            ende(0, &a.ausgabe)
        }
    }
}
