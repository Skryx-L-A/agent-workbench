//! Part a: the log line `braind.zugriff` (contract `braind`, section 5.2) over the chain of contract 5, source `brain`.
//!
//! The kind is not in the register of contract 5 yet (contract, section 14, need 1); until then the chain refuses it and
//! every route answers `braind.protokoll` (fail closed).

use std::path::{Path, PathBuf};
use std::sync::Mutex;

use crate::Fehlercode;
use crate::typen::{Sperre, Zugriff};

/// The source of the line in the chain of contract 5.
pub const QUELLE: &str = "brain";

/// The line without `fassung`, `vorher` and `zeit` as a JSON object; the chain library adds the three (version 2, the hash
/// of the line before, the time) and writes it in the canonical form of RFC 8785. Pure.
#[must_use]
pub fn felder(z: &Zugriff) -> serde_json::Value {
    let ergebnis = if (200..=299).contains(&z.status) {
        "geliefert"
    } else {
        "abgelehnt"
    };
    serde_json::json!({
        "aktionsname": "braind.zugriff",
        "anzahl": z.anzahl,
        "ergebnis": ergebnis,
        "gesperrt": z.gesperrt,
        "handelnd": z.handelnd,
        "status": z.status,
        "weg": z.weg.schluessel(),
    })
}

/// Appends the line to the chain in `ordner` with the time `zeit_ms`.
///
/// # Errors
///
/// [`Fehlercode::Protokoll`] when the line cannot be written, the chain refuses it included.
pub fn anhaengen(ordner: &Path, z: &Zugriff, zeit_ms: i64) -> Result<(), Fehlercode> {
    formate::kette::anhaengen_zeile(ordner, QUELLE, zeit_ms, &felder(z))
        .map(|_| ())
        .map_err(|_| Fehlercode::Protokoll)
}

/// One line `ausgabe.gesperrt` of a chat (contract 5, section 1): a group of outputs R blocked, with the route of the chat
/// and the key of the conversation as `sitzung`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Sperrzeile {
    /// The route of the chat.
    pub route: String,
    /// The key of the conversation.
    pub sitzung: String,
    /// The group: reason, class, customer and count.
    pub sperre: Sperre,
}

/// The time of now in milliseconds since 1970.
fn jetzt_ms() -> Result<i64, Fehlercode> {
    let ms = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_err(|_| Fehlercode::Protokoll)?
        .as_millis();
    i64::try_from(ms).map_err(|_| Fehlercode::Protokoll)
}

/// Appends the line `ausgabe.gesperrt` to the chain in `ordner` with the time `zeit_ms`.
///
/// # Errors
///
/// [`Fehlercode::Protokoll`] when the line cannot be written.
pub fn anhaengen_gesperrt(ordner: &Path, z: &Sperrzeile, zeit_ms: i64) -> Result<(), Fehlercode> {
    let g = formate::kette::Gesperrt {
        zeit_ms,
        route: z.route.clone(),
        sitzung: z.sitzung.clone(),
        grund: z.sperre.grund.clone(),
        klasse: z.sperre.klasse.clone(),
        kunde: z.sperre.kunde.clone(),
        anzahl: z.sperre.anzahl,
    };
    formate::kette::anhaengen_gesperrt_in(ordner, QUELLE, &g)
        .map(|_| ())
        .map_err(|_| Fehlercode::Protokoll)
}

/// Where the lines go. The service writes every line before the answer leaves; an error ends the request with
/// `braind.protokoll` and no content.
pub trait Zeilenschreiber: Send + Sync {
    /// Writes one line `braind.zugriff`.
    ///
    /// # Errors
    ///
    /// [`Fehlercode::Protokoll`].
    fn anhaengen(&self, z: &Zugriff) -> Result<(), Fehlercode>;

    /// Writes one line `ausgabe.gesperrt`.
    ///
    /// # Errors
    ///
    /// [`Fehlercode::Protokoll`].
    fn gesperrt(&self, z: &Sperrzeile) -> Result<(), Fehlercode>;
}

/// The writer of the service: the chain of contract 5 in the folder of the log.
#[derive(Clone, Debug)]
pub struct Kette {
    /// The folder `--protokoll`.
    pub ordner: PathBuf,
}

impl Zeilenschreiber for Kette {
    fn anhaengen(&self, z: &Zugriff) -> Result<(), Fehlercode> {
        anhaengen(&self.ordner, z, jetzt_ms()?)
    }

    fn gesperrt(&self, z: &Sperrzeile) -> Result<(), Fehlercode> {
        anhaengen_gesperrt(&self.ordner, z, jetzt_ms()?)
    }
}

/// A writer that keeps the lines in memory: for the runner of the contract cases and for tests. It is not a way of the
/// service; `fehler` makes every write fail.
#[derive(Debug, Default)]
pub struct Speicher {
    /// The lines `braind.zugriff` written so far.
    pub zeilen: Mutex<Vec<Zugriff>>,
    /// The lines `ausgabe.gesperrt` written so far.
    pub gesperrt: Mutex<Vec<Sperrzeile>>,
    /// Whether every write fails.
    pub fehler: bool,
}

impl Zeilenschreiber for Speicher {
    fn anhaengen(&self, z: &Zugriff) -> Result<(), Fehlercode> {
        if self.fehler {
            return Err(Fehlercode::Protokoll);
        }
        self.zeilen
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .push(z.clone());
        Ok(())
    }

    fn gesperrt(&self, z: &Sperrzeile) -> Result<(), Fehlercode> {
        if self.fehler {
            return Err(Fehlercode::Protokoll);
        }
        self.gesperrt
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .push(z.clone());
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::{Speicher, Sperrzeile, Zeilenschreiber, anhaengen, anhaengen_gesperrt, felder};
    use crate::Fehlercode;
    use crate::typen::{Sperre, Weg, Zugriff};
    use std::path::Path;

    fn zugriff(status: u16) -> Zugriff {
        Zugriff {
            weg: Weg::Suche,
            status,
            anzahl: 3,
            gesperrt: 1,
            handelnd: Some("ps_0123456789abcdef0123456789abcdef".to_string()),
        }
    }

    #[test]
    fn the_line_names_no_room_no_path_no_name() {
        let v = felder(&zugriff(200));
        let o = v.as_object().expect("object");
        // the chain adds `fassung`, `vorher` and `zeit`: ten fields in all
        assert_eq!(o.len() + 3, 10);
        assert_eq!(o["aktionsname"], "braind.zugriff");
        assert_eq!(o["ergebnis"], "geliefert");
        assert_eq!(o["weg"], "suche");
        assert_eq!(o["status"], 200);
        assert_eq!(o["anzahl"], 3);
        assert_eq!(o["gesperrt"], 1);
        assert!(!o.contains_key("raum") && !o.contains_key("pfad") && !o.contains_key("kennung"));
        assert!(!o.contains_key("fassung") && !o.contains_key("vorher") && !o.contains_key("zeit"));
    }

    #[test]
    fn the_result_follows_the_status() {
        for (status, ergebnis) in [
            (199, "abgelehnt"),
            (200, "geliefert"),
            (299, "geliefert"),
            (300, "abgelehnt"),
            (503, "abgelehnt"),
        ] {
            assert_eq!(felder(&zugriff(status))["ergebnis"], ergebnis, "{status}");
        }
        let mut z = zugriff(401);
        z.handelnd = None;
        assert!(felder(&z)["handelnd"].is_null());
    }

    #[test]
    fn a_line_that_cannot_be_written_is_the_error_protokoll() {
        let weg = Path::new("/nicht/vorhanden/braind-test");
        assert_eq!(
            anhaengen(weg, &zugriff(200), 1_800_000_000_000),
            Err(Fehlercode::Protokoll)
        );
    }

    #[test]
    fn a_blocked_line_that_cannot_be_written_is_the_error_protokoll() {
        let z = Sperrzeile {
            route: "lokal-l".to_string(),
            sitzung: "u-1".to_string(),
            sperre: Sperre {
                anzahl: 2,
                grund: "klasse-ueber-person".to_string(),
                klasse: Some("vertraulich".to_string()),
                kunde: None,
            },
        };
        let weg = Path::new("/nicht/vorhanden/braind-test");
        assert_eq!(
            anhaengen_gesperrt(weg, &z, 1_800_000_000_000),
            Err(Fehlercode::Protokoll)
        );
        let s = Speicher::default();
        assert!(s.gesperrt(&z).is_ok());
        assert_eq!(s.gesperrt.lock().expect("lock").len(), 1);
        let f = Speicher {
            fehler: true,
            ..Speicher::default()
        };
        assert_eq!(f.gesperrt(&z), Err(Fehlercode::Protokoll));
    }

    #[test]
    fn the_memory_writer_keeps_lines_or_fails() {
        let s = Speicher::default();
        assert!(s.anhaengen(&zugriff(200)).is_ok());
        assert_eq!(s.zeilen.lock().expect("lock").len(), 1);
        let f = Speicher {
            fehler: true,
            ..Speicher::default()
        };
        assert_eq!(f.anhaengen(&zugriff(200)), Err(Fehlercode::Protokoll));
        assert!(f.zeilen.lock().expect("lock").is_empty());
    }
}
