//! Sichert geplante Änderungen dauerhaft, bevor der Vektorindex sie erhält.

use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use dokumentvertrauen::vertrag::{Ergebnis, Fehler};
use serde_json::json;

use crate::vektorindex::{Aenderung, Vektorindex, pruefe_aenderungen, pruefe_collection};

static FOLGE: AtomicU64 = AtomicU64::new(0);

fn io(f: std::io::Error) -> Fehler {
    Fehler::neu(f.to_string())
}

/// Neue Sicherungsdatei: nur der Eigentümer liest und schreibt (unter Unix Modus 0600).
fn optionen() -> OpenOptions {
    let mut optionen = OpenOptions::new();
    optionen.write(true).create_new(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut optionen, 0o600);
    optionen
}

/// Sichert den Eintrag der Datei im Ordner (unter Unix; Windows kennt kein `fsync` eines Ordners).
fn ordner_sichern(ordner: &Path) -> Ergebnis<()> {
    #[cfg(unix)]
    std::fs::File::open(ordner)
        .and_then(|d| d.sync_all())
        .map_err(io)?;
    #[cfg(not(unix))]
    let _ = ordner;
    Ok(())
}

fn sichere(ordner: &Path, collection: &str, aenderungen: &[Aenderung]) -> Ergebnis<PathBuf> {
    let zeit = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(|f| Fehler::neu(f.to_string()))?;
    let mut datei;
    let pfad = loop {
        let nummer = FOLGE.fetch_add(1, Ordering::Relaxed);
        let pfad = ordner.join(format!(
            "dokumentvertrauen-{}-{}-{nummer}.json",
            std::process::id(),
            zeit.as_nanos()
        ));
        match optionen().open(&pfad) {
            Ok(f) => {
                datei = f;
                break pfad;
            }
            Err(f) if f.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(f) => return Err(io(f)),
        }
    };
    let zeilen: Vec<_> = aenderungen
        .iter()
        .map(|a| {
            json!({
                "id": &a.id, "alt_vorhanden": a.alt_vorhanden, "alt": &a.alt, "neu": &a.neu
            })
        })
        .collect();
    serde_json::to_writer(
        &mut datei,
        &json!({"collection": collection, "aenderungen": zeilen}),
    )
    .map_err(|f| Fehler::neu(f.to_string()))?;
    datei.flush().map_err(io)?;
    datei.sync_all().map_err(io)?;
    ordner_sichern(ordner)?;
    Ok(pfad)
}

/// Führt einen fertigen Plan aus. Trockenlauf braucht weder Sicherungsverzeichnis noch Schreibzugriff.
pub fn anwenden(
    index: &Vektorindex,
    collection: &str,
    aenderungen: &[Aenderung],
    inbox: &Path,
    sicherung: Option<&Path>,
    trocken: bool,
) -> Ergebnis<Option<PathBuf>> {
    pruefe_collection(collection)?;
    pruefe_aenderungen(aenderungen)?;
    if trocken || aenderungen.is_empty() {
        return Ok(None);
    }
    let ordner = sicherung
        .filter(|p| p.is_dir())
        .ok_or_else(|| Fehler::neu("Vorhandenes Sicherungsverzeichnis erforderlich"))?;
    let ordner = fs::canonicalize(ordner).map_err(io)?;
    let inbox = fs::canonicalize(inbox).map_err(io)?;
    if ordner.starts_with(&inbox) {
        return Err(Fehler::neu(
            "Sicherungsverzeichnis muss außerhalb der Inbox liegen",
        ));
    }
    let pfad = sichere(&ordner, collection, aenderungen)?;
    index.ersetze(collection, aenderungen)?;
    Ok(Some(pfad))
}
