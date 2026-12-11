//! The rollout `werkbank-ausrollen` (section 7.4): steps A1 to A12 as a state machine against the trait [`Plattform`],
//! and the way back (section 7.5). It trusts the anchor service only through its signature and checks everything it
//! can check itself. Fail closed: every break ends the run with one code and changes nothing, except that the id of the
//! slip is used once the installer has started (step A10), also when the run ends red.

use std::ffi::OsString;

use serde_json::{Map, Value};

use crate::codes::Code;
use crate::dienst::{Bauschein, bauschein_form};
use crate::json::{ist_hex64, lies_streng};
use crate::orte::{self, Wert};
use crate::signatur::{Verifizierer, signiert};
use crate::stamm::{self, Ablage, Stamm};
use crate::zeilen::{Stelle, Zeile};
use crate::zustand::{Ausroller, Kurzstand};

/// The largest slip in bytes (step A3).
pub const SCHEIN_GRENZE: u64 = 65_536;

/// The slip file as the platform opened it (with `O_NOFOLLOW`, under Windows without a reparse point).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScheinDatei {
    /// The owner.
    pub besitzer: String,
    /// A regular file.
    pub regulaer: bool,
    /// A link or reparse point.
    pub verweis: bool,
    /// The size in bytes.
    pub groesse: u64,
    /// The content (at most `SCHEIN_GRENZE + 1` bytes; step A3 checks the length of what was read).
    pub bytes: Vec<u8>,
}

/// A program the rollout starts: fixed path, fixed arguments, fixed environment (section 4).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Aufruf {
    /// The absolute path from [`orte`].
    pub programm: &'static str,
    /// The arguments.
    pub argumente: Vec<String>,
    /// The whole environment; nothing comes from the trigger.
    pub umgebung: &'static [(&'static str, Wert)],
}

/// What the rollout needs from its platform.
pub trait Plattform: Ablage {
    /// Now.
    fn jetzt_ms(&self) -> u64;
    /// The slip in the folder `ausrollen/`, opened without following a link; `None` if there is none or it cannot be
    /// opened.
    fn schein_oeffnen(&mut self) -> Option<ScheinDatei>;
    /// The service aborted the slip `kennung`.
    fn abgebrochen(&self, kennung: &str) -> bool;
    /// Copies the package next to the slip into the own folder and returns the sha256 of the copy (step A6).
    fn paket_kopieren(&mut self, paket_sha256: &str) -> Option<String>;
    /// The path of the own copy of the package `paket_sha256`, for the installer.
    fn kopie_pfad(&self, paket_sha256: &str) -> String;
    /// Starts `a` and waits for it; its exit code (any failure to start is not 0).
    fn starte(&mut self, a: &Aufruf) -> i32;
}

/// The steps of section 7.4.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
#[allow(missing_docs, reason = "named like the steps of section 7.4")]
pub enum Schritt {
    A1,
    A2,
    A3,
    A4,
    A5,
    A6,
    A7,
    A8,
    A9,
    A10,
    A11,
    A12,
    Fertig,
}

/// The result of one run.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ergebnis {
    /// The exit of the program.
    pub exit: u8,
    /// The code, `None` for exit 0.
    pub code: Option<Code>,
    /// The step the run ended in.
    pub schritt: Schritt,
    /// The lines for the chain of the rollout (from A3 on; A1 and A2 only go to the system log).
    pub zeilen: Vec<Zeile>,
    /// The state after the run, `None` exactly when the run had no state before. It differs from the state before
    /// after A12, and in the used ids once A10 started the installer.
    pub zustand: Option<Ausroller>,
}

/// The data of a slip in its closed form (section 7.3).
#[derive(Debug, Clone, PartialEq, Eq)]
struct Daten {
    kennung: String,
    aktion: Aktion,
    paket_sha256: String,
    kern_fassung: u64,
    ab_ms: u64,
    bis_ms: u64,
    bauschein: Value,
    /// `zurueck` only: the running version the way back starts from (section 7.5).
    von_paket_sha256: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Aktion {
    Ausrollen,
    Zurueck,
}

impl Aktion {
    fn text(self) -> &'static str {
        match self {
            Aktion::Ausrollen => "ausrollen",
            Aktion::Zurueck => "zurueck",
        }
    }
}

const SCHEIN_FELDER: [&str; 10] = [
    "art",
    "fassung",
    "kid",
    "kennung",
    "aktion",
    "paket_sha256",
    "kern_fassung",
    "ab_ms",
    "bis_ms",
    "bauschein",
];

/// The one more field of a slip of the way back (section 7.3).
const VON: &str = "von_paket_sha256";

fn schein_form(d: &Map<String, Value>) -> Option<Daten> {
    let s = |f: &str| d.get(f).and_then(Value::as_str);
    let n = |f: &str| d.get(f).and_then(Value::as_u64);
    let aktion = match s("aktion")? {
        "ausrollen" => Aktion::Ausrollen,
        "zurueck" => Aktion::Zurueck,
        _ => return None,
    };
    let mehr = usize::from(aktion == Aktion::Zurueck);
    if d.len() != SCHEIN_FELDER.len() + mehr || !SCHEIN_FELDER.iter().all(|f| d.contains_key(*f)) {
        return None;
    }
    let von_paket_sha256 = match aktion {
        Aktion::Ausrollen => None,
        Aktion::Zurueck => Some(s(VON).filter(|v| ist_hex64(v))?.to_owned()),
    };
    if s("art")? != "ausrollschein" || n("fassung")? != 1 || !ist_hex64(s("paket_sha256")?) {
        return None;
    }
    Some(Daten {
        kennung: s("kennung")?.to_owned(),
        aktion,
        paket_sha256: s("paket_sha256")?.to_owned(),
        kern_fassung: n("kern_fassung")?,
        ab_ms: n("ab_ms")?,
        bis_ms: n("bis_ms")?,
        bauschein: d.get("bauschein")?.clone(),
        von_paket_sha256,
    })
}

struct Lauf<'p> {
    p: &'p mut dyn Plattform,
    signaturen: &'p dyn Verifizierer,
    argumente: &'p [OsString],
    /// The state before the run; without one the run ends after A2 with `anker.intern` (there is no stand-in state).
    z: Option<Ausroller>,
    stamm: Option<Stamm>,
    bytes: Vec<u8>,
    daten: Option<Daten>,
    /// A10 started the installer: the id of the slip is used whatever follows.
    installiert: bool,
}

impl Lauf<'_> {
    fn stamm(&self) -> Result<&Stamm, Code> {
        self.stamm.as_ref().ok_or(Code::Intern)
    }

    fn daten(&self) -> Result<&Daten, Code> {
        self.daten.as_ref().ok_or(Code::Intern)
    }

    fn z(&self) -> Result<&Ausroller, Code> {
        self.z.as_ref().ok_or(Code::Intern)
    }

    fn installer(&self, paket_sha256: &str) -> Result<Aufruf, Code> {
        let s = self.stamm()?.plattform;
        Ok(Aufruf {
            programm: orte::installer(s),
            argumente: orte::installer_argumente(s, &self.p.kopie_pfad(paket_sha256)),
            umgebung: orte::umgebung(s),
        })
    }

    /// One step; the next step, or the code that ends the run.
    #[allow(
        clippy::too_many_lines,
        reason = "one arm per step A1 to A12 of section 7.4, in the order of the contract"
    )]
    fn schritt(&mut self, s: Schritt) -> Result<Schritt, Code> {
        match s {
            Schritt::A1 => {
                if !self.argumente.is_empty() {
                    return Err(Code::Aufruf);
                }
                Ok(Schritt::A2)
            }
            Schritt::A2 => {
                self.stamm = Some(stamm::laden(&*self.p)?);
                // past A1 and A2 a missing state is an internal error
                self.z()?;
                Ok(Schritt::A3)
            }
            Schritt::A3 => {
                let datei = self.p.schein_oeffnen().ok_or(Code::ScheinForm)?;
                let gelesen = u64::try_from(datei.bytes.len()).unwrap_or(u64::MAX);
                let zu_gross = datei.groesse > SCHEIN_GRENZE || gelesen > SCHEIN_GRENZE;
                if datei.verweis || !datei.regulaer || zu_gross {
                    return Err(Code::ScheinForm);
                }
                if datei.besitzer != self.stamm()?.anker_konto {
                    return Err(Code::Besitzer);
                }
                self.bytes = datei.bytes;
                Ok(Schritt::A4)
            }
            Schritt::A4 => {
                let wert = lies_streng(&self.bytes).ok_or(Code::ScheinForm)?;
                if !signiert(&wert, &self.stamm()?.schluessel_anker, self.signaturen) {
                    return Err(Code::Signatur);
                }
                let d = wert
                    .get("daten")
                    .and_then(Value::as_object)
                    .ok_or(Code::ScheinForm)?;
                self.daten = Some(schein_form(d).ok_or(Code::ScheinForm)?);
                Ok(Schritt::A5)
            }
            Schritt::A5 => {
                let d = self.daten()?;
                let jetzt = self.p.jetzt_ms();
                if self.z()?.verbraucht.contains(&d.kennung) {
                    return Err(Code::ScheinVerbraucht);
                }
                if self.p.abgebrochen(&d.kennung) {
                    return Err(Code::Abgebrochen);
                }
                if jetzt < d.ab_ms {
                    return Err(Code::Wartet);
                }
                if jetzt >= d.bis_ms {
                    return Err(Code::ScheinAbgelaufen);
                }
                Ok(Schritt::A6)
            }
            Schritt::A6 => {
                let paket = self.daten()?.paket_sha256.clone();
                let kopie = self.p.paket_kopieren(&paket).ok_or(Code::PaketAbweichend)?;
                if kopie != paket {
                    return Err(Code::PaketAbweichend);
                }
                Ok(Schritt::A7)
            }
            Schritt::A7 => {
                let stamm = self.stamm()?;
                let d = self.daten()?;
                let b: Bauschein = bauschein_form(&d.bauschein).ok_or(Code::ScheinForm)?;
                if !signiert(&d.bauschein, &stamm.schluessel_bau, self.signaturen) {
                    return Err(Code::Signatur);
                }
                if b.paket_sha256 != d.paket_sha256 || b.kern_fassung != d.kern_fassung {
                    return Err(Code::PaketAbweichend);
                }
                if b.zweig != stamm.hauptzweig {
                    return Err(Code::Zweig);
                }
                if b.plattform != stamm.plattform.text() {
                    return Err(Code::Plattform);
                }
                Ok(Schritt::A8)
            }
            Schritt::A8 => {
                let d = self.daten()?;
                match d.aktion {
                    Aktion::Ausrollen => {
                        if d.kern_fassung <= self.z()?.hoechste_fassung {
                            return Err(Code::Rueckschritt);
                        }
                    }
                    Aktion::Zurueck => {
                        let z = self.z()?;
                        let vor = z.vorgaenger.as_ref();
                        if vor.is_none_or(|v| v.paket_sha256 != d.paket_sha256) {
                            return Err(Code::Rueckweg);
                        }
                        // the slip starts from the running version it names, else it is stale
                        if d.von_paket_sha256.as_deref() != Some(z.laufend.paket_sha256.as_str()) {
                            return Err(Code::Rueckweg);
                        }
                    }
                }
                Ok(Schritt::A9)
            }
            Schritt::A9 => {
                if self.stamm()?.gesperrt.contains(&self.daten()?.paket_sha256) {
                    return Err(Code::Gesperrt);
                }
                Ok(Schritt::A10)
            }
            Schritt::A10 => {
                let a = self.installer(&self.daten()?.paket_sha256)?;
                self.installiert = true;
                if self.p.starte(&a) != 0 {
                    return Err(Code::Installation);
                }
                Ok(Schritt::A11)
            }
            Schritt::A11 => {
                let s = self.stamm()?.plattform;
                let a = Aufruf {
                    programm: orte::nachpruefung(s),
                    argumente: Vec::new(),
                    umgebung: orte::umgebung(s),
                };
                if self.p.starte(&a) != 0 {
                    // the running version again; the state stays as it was. If that fails as well, the system holds a
                    // version that failed its check: exit 70 (section 7.4).
                    let alt = self.installer(&self.z()?.laufend.paket_sha256)?;
                    if self.p.starte(&alt) != 0 {
                        return Err(Code::Intern);
                    }
                    return Err(Code::Nachpruefung);
                }
                Ok(Schritt::A12)
            }
            Schritt::A12 => {
                let d = self.daten()?.clone();
                let mut z = self.z()?.clone();
                let alt = z.laufend.clone();
                match d.aktion {
                    Aktion::Ausrollen => {
                        z.hoechste_fassung = d.kern_fassung;
                        z.archiv.extend(z.vorgaenger.take());
                        z.vorgaenger = Some(alt);
                    }
                    Aktion::Zurueck => z.vorgaenger = None,
                }
                z.laufend = Kurzstand {
                    paket_sha256: d.paket_sha256.clone(),
                    kern_fassung: d.kern_fassung,
                };
                z.verbraucht.push(d.kennung);
                self.z = Some(z);
                Ok(Schritt::Fertig)
            }
            Schritt::Fertig => Ok(Schritt::Fertig),
        }
    }
}

/// One run of the rollout with the state `zustand` before it; `None` when the platform could not read one.
pub fn ausrollen(
    p: &mut dyn Plattform,
    signaturen: &dyn Verifizierer,
    argumente: &[OsString],
    zustand: Option<&Ausroller>,
) -> Ergebnis {
    let mut lauf = Lauf {
        p,
        signaturen,
        argumente,
        z: zustand.cloned(),
        stamm: None,
        bytes: Vec::new(),
        daten: None,
        installiert: false,
    };
    let mut s = Schritt::A1;
    while s != Schritt::Fertig {
        match lauf.schritt(s) {
            Ok(weiter) => s = weiter,
            Err(code) => {
                let mut zeilen = Vec::new();
                if s >= Schritt::A3 && code != Code::Wartet {
                    zeilen.push(Zeile::Abgelehnt {
                        code,
                        kennung: lauf.daten.as_ref().map(|d| d.kennung.clone()),
                        stelle: Stelle::Ausroller,
                        vorgang: "ausrollen".to_owned(),
                    });
                }
                let mut nachher = zustand.cloned();
                if lauf.installiert
                    && let Some(d) = lauf.daten.as_ref()
                    && let Some(nachher) = nachher.as_mut()
                {
                    nachher.verbraucht.push(d.kennung.clone());
                }
                return Ergebnis {
                    exit: code.programm_exit(),
                    code: Some(code),
                    schritt: s,
                    zeilen,
                    zustand: nachher,
                };
            }
        }
    }
    let d = lauf.daten.as_ref();
    let laufend = lauf.z.as_ref().map(|z| &z.laufend);
    let zeile = Zeile::Ausgerollt {
        aktion: d.map_or("", |d| d.aktion.text()).to_owned(),
        alt_paket_sha256: zustand.map_or(String::new(), |z| z.laufend.paket_sha256.clone()),
        kennung: d.map_or(String::new(), |d| d.kennung.clone()),
        kern_fassung: laufend.map_or(0, |l| l.kern_fassung),
        paket_sha256: laufend.map_or(String::new(), |l| l.paket_sha256.clone()),
    };
    Ergebnis {
        exit: 0,
        code: None,
        schritt: Schritt::Fertig,
        zeilen: vec![zeile],
        zustand: lauf.z,
    }
}
