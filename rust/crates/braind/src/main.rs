//! The program `braind --konfig <datei> --einstellungen <datei> --protokoll <ordner> [--adresse 127.0.0.1:<port>]`
//! (contract `braind`, section 10.1). Owned by part a.
//!
//! The first step is the shield against core images, then the configuration, the settings, the lock file and the listener.
//! The four parts (rights, write path, search, chat) are built by [`teile_bauen`]. The decision point is the client of the
//! channel `stelle-brain-mensch` (contract 6, section 14.1) with the uid of the point from the configuration; the write path
//! asks the gate of the crate `schreibtor` with the settings of every call: its block `schreiben` and the classes of its
//! places (`orte`) come from the settings of the call (contract 2, version 3). The proof `h1` for `mcp.anfragen` comes from the
//! own key file (`stelle.schluessel_h1_bm`); without the key or with a file that fails its check there is no giver of proofs,
//! `mcp.anfragen` stays silent and a lowering by a person ends with an error (fail closed). `frist_ms` of a request is
//! `frist_ms` of the server `brain` in the settings. A stand-in never stands in the program, only in tests.

use std::io::Write;
use std::process::ExitCode;
use std::sync::Arc;

use braind::chat::{Gespraech, modellwege_starten};
use braind::http::server::Halt;
use braind::rechte::ForgejoRaeume;
use braind::schreiben::stelle::{SchluesselH1, Stellenkanal, frist_ms_aus};
use braind::schreiben::tor::EchtesTor;
use braind::schreiben::{OrteDerEinstellungen, Stelle, Torweg};
use braind::suche::Stufen;
use braind::suche::sortierung::Sortierer;
use braind::weg::start::{
    Teile, abschirmen, bedienen, bereit_machen, einstellungen_lesen, optionen,
};
use braind::{Lage, Rechte, Schreibweg, Startfehler, Suche};

/// Builds the four parts for the settings. The rights of part b come from the configuration and ask the decision point
/// for pseudonyms; the write path goes through the gate and the decision point; the search and the chat of part c start
/// their processes from the configuration.
fn teile_bauen(lage: &Lage) -> Result<Teile, Startfehler> {
    let k = &lage.konfig;
    let mut kanal = Stellenkanal::neu(&k.stelle_kanal, k.stelle_uid);
    if let Some(schluessel) = k
        .stelle_schluessel_h1_bm
        .as_deref()
        .and_then(SchluesselH1::laden)
    {
        kanal = kanal.mit_nachweis(Box::new(schluessel));
    }
    // the settings passed their check of origin in the start already; read again here only for `frist_ms` of `brain`
    let frist = einstellungen_lesen(&k.einstellungen, &k.protokoll_ordner)
        .ok()
        .and_then(|b| frist_ms_aus(&b));
    if let Some(frist) = frist {
        kanal = kanal.mit_frist_ms(frist);
    }
    let stelle: Arc<dyn Stelle> = Arc::new(kanal);
    let rechte: Arc<ForgejoRaeume> = Arc::new(ForgejoRaeume::aus_konfig(
        &lage.konfig,
        Arc::clone(&stelle),
    )?);
    let schreibweg: Arc<dyn Schreibweg> = Arc::new(Torweg::neu(
        Box::new(EchtesTor::neu()),
        Arc::clone(&stelle),
        Arc::clone(&rechte),
        Box::new(OrteDerEinstellungen),
    ));
    let rechte_dyn: Arc<dyn Rechte> = rechte;
    // The model paths of the registry serve the chat and the LLM-Sortierung of the search alike (section 9, addendum
    // 18.12.2026); the option and its route come from the settings of every request.
    let wege = modellwege_starten(lage)?;
    let suche: Arc<dyn Suche> = Arc::new(
        Stufen::starten(lage, Arc::clone(&rechte_dyn)).mit_sortierer(Sortierer::neu(wege.clone())),
    );
    let chat = Gespraech::mit_wegen(
        Arc::clone(&rechte_dyn),
        Arc::clone(&suche),
        Arc::clone(&schreibweg),
        &wege,
    );
    Ok(Teile {
        rechte: rechte_dyn,
        schreibweg,
        suche,
        chat: Arc::new(chat),
        stelle,
    })
}

fn fehler_melden(f: Startfehler) -> ExitCode {
    let _ = writeln!(std::io::stderr(), "braind: {}", f.code());
    ExitCode::from(f.exit())
}

fn main() -> ExitCode {
    if let Err(f) = abschirmen() {
        return fehler_melden(f);
    }
    let args: Vec<String> = std::env::args_os()
        .skip(1)
        .map(|a| a.to_string_lossy().into_owned())
        .collect();
    let bereit = match optionen(&args).and_then(|o| bereit_machen(&o, &teile_bauen)) {
        Ok(b) => b,
        Err(f) => return fehler_melden(f),
    };
    let halt = Arc::new(Halt::neu());
    bedienen(&bereit, &halt);
    ExitCode::SUCCESS
}
