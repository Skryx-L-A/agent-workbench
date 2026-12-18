//! The cost watch in operation (contract `dienst`, Nachtrag "Kostenwache", DI-K1; contract `kosten-auswertung`, section 15).
//!
//! The thread `kostenwache` reads the chain of `lauf.protokoll` with [`kosten::betrieb::Wache`] every [`TAKT_MS`] and writes
//! the due lines `kosten.budget_ueberschritten` into the source `kosten` (contract 5, section 6.13). It reads and writes in its
//! own thread only; the loop of the service gets the content of the message `Budgetwarnungen` as [`Botschaft::Kosten`] over the
//! wake socket (DI-L11), only when it changed, and hands it on to the admins. The loop never reads the chain and never waits for
//! the thread, so a watch that hangs never holds the loop. The watch starts no process.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread::JoinHandle;
use std::time::Duration;

use serde_json::{Value, json};

use kosten::betrieb::{TAKT_MS, Wache};
use kosten::kern::aufruf::Monat;
use kosten::kern::betrieb::{WACHE_BEENDET, ZEILENART};

use crate::dienst::Dienst;
use crate::weck::{Botschaft, Wecker};

/// The source of the budget lines in the chain (contract 5, section 6.13).
const QUELLE: &str = "kosten";

/// The step of the wait between two beats: the thread sees the stop of the service within this time.
const SCHLAF_SCHRITT: Duration = Duration::from_millis(100);

/// What the loop knows of the watch.
#[derive(Debug, Default)]
pub(crate) struct Kostenstand {
    /// The content of the last message without `art` and `t`; `None` before the first one and without a thread.
    pub(crate) meldung: Option<Value>,
    /// The content before the first reading, for the message `ka.wache_beendet` when the thread ends before its first message.
    anfang: Option<Value>,
    /// Set when the service drops: the thread ends at its next step and sends nothing more.
    halt: Arc<AtomicBool>,
}

impl Drop for Kostenstand {
    fn drop(&mut self) {
        self.halt.store(true, Ordering::Relaxed);
    }
}

/// One beat of the watch: reads, writes the due lines and returns the content of the message (or `None`). A trait, so that a
/// test can put in a watch that hangs.
pub(crate) trait Schritt: Send {
    /// One beat at the time `jetzt_ms` of the service (ms since 1970, UTC).
    fn schritt(&mut self, jetzt_ms: i64) -> Option<Value>;
}

/// The watch over the folder of the chain.
struct Echt {
    wache: Wache,
    ordner: PathBuf,
    /// The month of the service at the last beat: the end of the window.
    bis: Monat,
    /// The budget lines of the source `kosten` that were found or written; a due line is looked up once and then kept here.
    vorhanden: Vec<Value>,
}

/// The variable of the switch that lengthens the watch in the test build (feature `pruefbau`): the wait in ms before each beat
/// computes, at most [`HAENGT_MAX_MS`]. The delivered build does not read it.
#[cfg(feature = "pruefbau")]
const HAENGT_VARIABLE: &str = "WB_PRUEF_KOSTENWACHE_HAENGT_MS";

/// The longest wait the switch allows.
#[cfg(feature = "pruefbau")]
const HAENGT_MAX_MS: u64 = 60_000;

/// The wait before a beat computes: only in the test build, from [`HAENGT_VARIABLE`]. It lengthens the watch and switches no check
/// off: the beat that follows reads, checks and writes as without it. For the outer case "the watch hangs 10 s, `Zustand` answers
/// in under 1 s" (DI-K1 point 2, `tests/kostenwache.rs`).
#[cfg(feature = "pruefbau")]
fn haengt() -> Option<Duration> {
    let ms: u64 = std::env::var(HAENGT_VARIABLE).ok()?.parse().ok()?;
    Some(Duration::from_millis(ms.min(HAENGT_MAX_MS)))
}

/// The delivered build has no switch and reads no variable for it.
#[cfg(not(feature = "pruefbau"))]
fn haengt() -> Option<Duration> {
    None
}

impl Schritt for Echt {
    fn schritt(&mut self, jetzt_ms: i64) -> Option<Value> {
        if let Some(wartezeit) = haengt() {
            std::thread::sleep(wartezeit);
        }
        let bis = monat(jetzt_ms).unwrap_or(self.bis);
        if bis == self.bis {
            self.wache.takt();
        } else {
            // the month of the service changed: the window moves and the whole source is checked again (section 15.2)
            self.bis = bis;
            self.wache.fenster(Monat(bis.0 - 1), bis);
        }
        self.zeilen_schreiben(jetzt_ms);
        self.wache.meldung()
    }
}

impl Echt {
    /// Writes each due line `kosten.budget_ueberschritten` once (section 15.4). A line already in the source is taken as it is;
    /// a line that cannot be looked up or written stays due and is tried again at the next beat (section 15.7).
    fn zeilen_schreiben(&mut self, jetzt_ms: i64) {
        for z in self.wache.kern().faellige_zeilen(&self.vorhanden) {
            let feld = |k: &str| z.get(k).cloned().unwrap_or(Value::Null);
            let filter = [
                ("aktionsname", json!(ZEILENART)),
                ("projekt", feld("projekt")),
                ("kunde", feld("kunde")),
                ("monat", feld("monat")),
            ];
            match formate::kette::letzte_zeile_der_art(
                &self.ordner,
                QUELLE,
                formate::kette::NULL_HASH,
                &filter,
            ) {
                Ok(Some(g)) => self.vorhanden.push(g.zeile),
                Ok(None) => {
                    if formate::kette::anhaengen_zeile(&self.ordner, QUELLE, jetzt_ms, &z).is_ok() {
                        self.vorhanden.push(z);
                    }
                }
                Err(_) => {}
            }
        }
    }
}

/// The month `JJJJ-MM` in UTC of the time `ms`, from the name of the month file of the chain (one source for the month).
pub(crate) fn monat(ms: i64) -> Option<Monat> {
    let name = formate::kette::abschnitt(QUELLE, ms).ok()?;
    Monat::lesen(name.strip_prefix("kosten-")?.strip_suffix(".jsonl")?)
}

/// Sends [`Botschaft::Kosten`] with `None` when the thread ends (also by a panic), unless the service stopped it.
struct Ende {
    wecker: Wecker,
    halt: Arc<AtomicBool>,
}

impl Drop for Ende {
    fn drop(&mut self) {
        if !self.halt.load(Ordering::Relaxed) {
            let _ = self.wecker.senden(Botschaft::Kosten(None));
        }
    }
}

/// Starts the thread `kostenwache`: one beat at once, then one every `takt`. Each content that differs from the one before goes to
/// the loop. The thread ends when `halt` is set or the loop is gone.
///
/// # Errors
/// The error of the system when the thread cannot be started.
pub(crate) fn faden(
    mut s: impl Schritt + 'static,
    wecker: Wecker,
    halt: Arc<AtomicBool>,
    takt: Duration,
) -> std::io::Result<JoinHandle<()>> {
    std::thread::Builder::new()
        .name("kostenwache".to_owned())
        .spawn(move || {
            let ende = Ende {
                wecker: wecker.clone(),
                halt: Arc::clone(&halt),
            };
            let mut letzte: Option<Value> = None;
            while !halt.load(Ordering::Relaxed) {
                let neu = s.schritt(crate::stelle::wanduhr_ms());
                if neu != letzte {
                    if let Some(m) = &neu
                        && wecker
                            .senden(Botschaft::Kosten(Some(Box::new(m.clone()))))
                            .is_err()
                    {
                        // the loop is gone: nobody is left to tell
                        ende.halt.store(true, Ordering::Relaxed);
                        return;
                    }
                    letzte = neu;
                }
                let mut geschlafen = Duration::ZERO;
                while geschlafen < takt && !halt.load(Ordering::Relaxed) {
                    std::thread::sleep(SCHLAF_SCHRITT.min(takt.saturating_sub(geschlafen)));
                    geschlafen += SCHLAF_SCHRITT;
                }
            }
        })
}

/// The viewers that get `Budgetwarnungen` (section 15.6): only a viewer of the local way whose pseudonym the service judges as admin.
/// `betrachter` gives the number, whether the viewer came over the local way, and its pseudonym.
pub(crate) fn empfaenger<'a>(
    betrachter: impl Iterator<Item = (u64, bool, Option<&'a str>)>,
    ist_admin: impl Fn(Option<&str>) -> bool,
) -> Vec<u64> {
    betrachter
        .filter(|(_, lokal, pseudonym)| *lokal && ist_admin(*pseudonym))
        .map(|(nr, ..)| nr)
        .collect()
}

impl Dienst {
    /// Starts the watch after the levels are loaded (section 15.2): only in a run with `lauf.protokoll`, only when the option is on
    /// and a budget exists (the core then has a message). Without that there is no thread and no message.
    pub(crate) fn kostenwache_starten(&mut self) {
        let Some(ordner) = self.cfg.lauf.as_ref().and_then(|l| l.protokoll.clone()) else {
            return;
        };
        let Some(bis) = monat(crate::stelle::wanduhr_ms()) else {
            return;
        };
        let einstellung = kosten::anschluss::aus_stand(&self.ebenen.stand);
        let wache = Wache::neu(Path::new(&ordner), "", einstellung, Monat(bis.0 - 1), bis);
        let Some(anfang) = wache.meldung() else {
            return;
        };
        let echt = Echt {
            wache,
            ordner: PathBuf::from(ordner),
            bis,
            vorhanden: Vec::new(),
        };
        let takt = Duration::from_millis(TAKT_MS);
        if faden(
            echt,
            self.wecker.clone(),
            Arc::clone(&self.kosten.halt),
            takt,
        )
        .is_ok()
        {
            self.kosten.anfang = Some(anfang);
        }
    }

    /// A message of the thread: the new content, or `None` when the thread ended (section 15.7: the last content with the
    /// disturbance `ka.wache_beendet`). Every admin gets it.
    pub(crate) fn kosten_da(&mut self, inhalt: Option<Value>) {
        let neu = if let Some(m) = inhalt {
            m
        } else {
            let Some(mut m) = self
                .kosten
                .meldung
                .clone()
                .or_else(|| self.kosten.anfang.clone())
            else {
                return;
            };
            if let Some(o) = m.as_object_mut() {
                o.insert("stoerung".to_owned(), json!({"code": WACHE_BEENDET}));
            }
            m
        };
        self.kosten.meldung = Some(neu);
        self.budget_senden(None);
    }

    /// Sends the current `Budgetwarnungen` to viewer `nur` or to every viewer, each only if it is an admin (section 15.6).
    pub(crate) fn budget_senden(&mut self, nur: Option<u64>) {
        let Some(mut m) = self.kosten.meldung.clone() else {
            return;
        };
        let t = self.jetzt();
        if let Some(o) = m.as_object_mut() {
            o.insert("art".to_owned(), json!("Budgetwarnungen"));
            o.insert("t".to_owned(), json!(t));
        }
        let ebenen = &self.ebenen;
        let alle = self
            .betrachter
            .iter()
            .filter(|(nr, _)| nur.is_none_or(|n| n == **nr))
            .map(|(nr, b)| (*nr, b.wer.is_some(), b.pseudonym.as_deref()));
        let nummern = empfaenger(alle, |p| ebenen.ist_admin(p));
        for nr in nummern {
            self.nachricht_an(nr, &m, None);
        }
    }

    /// The pseudonym of viewer `nr` came from the decision point (`einstellen.rs`); an admin then gets `Budgetwarnungen` too.
    pub(crate) fn pseudonym_mit_budget(&mut self, nr: u64, pseudonym: Option<String>) {
        self.pseudonym_da(nr, pseudonym);
        self.budget_senden(Some(nr));
    }
}

// `cfg(test)` on its own line: cargo-mutants leaves a module with it out, but not one with `cfg(all(test, ..))`
#[cfg(test)]
#[cfg(unix)]
mod tests {
    use super::*;
    use std::sync::mpsc::{Receiver, channel};
    use std::time::Instant;

    /// A watch that hangs in its beat until the test lets it go, at most 10 s.
    struct Haengt(Receiver<()>);

    impl Schritt for Haengt {
        fn schritt(&mut self, _: i64) -> Option<Value> {
            let _ = self.0.recv_timeout(Duration::from_secs(10));
            Some(json!({"bis": "2026-12", "stoerung": null, "von": "2026-11", "warnungen": []}))
        }
    }

    /// A watch whose beat panics: the thread ends.
    struct Platzt;

    impl Schritt for Platzt {
        fn schritt(&mut self, _: i64) -> Option<Value> {
            panic!("the watch ends")
        }
    }

    /// The content of one message of the thread, or `Ok(None)` for its end; an error when nothing came within 10 s.
    fn warten(post: &mut crate::weck::Post) -> Result<Option<Value>, &'static str> {
        let bis = Instant::now() + Duration::from_secs(10);
        while Instant::now() < bis {
            for b in post.abholen() {
                if let Botschaft::Kosten(m) = b {
                    return Ok(m.map(|m| *m));
                }
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        Err("no message within 10 s")
    }

    /// DI-K1 point 2: while the watch hangs (up to 10 s), the start of the thread and the turn of the loop on the wake socket
    /// return in under 1 s; the message comes when the watch goes on.
    #[test]
    fn eine_haengende_wache_haelt_die_schleife_nicht() {
        let (wecker, mut post, _schreib) = crate::weck::paar().expect("pair");
        let (los, warte) = channel();
        let halt = Arc::new(AtomicBool::new(false));
        let start = Instant::now();
        let faden = faden(
            Haengt(warte),
            wecker,
            Arc::clone(&halt),
            Duration::from_millis(10),
        )
        .expect("thread");
        for _ in 0..5 {
            assert!(post.abholen().is_empty());
        }
        assert!(
            start.elapsed() < Duration::from_secs(1),
            "the loop waited for the watch"
        );
        assert!(los.send(()).is_ok());
        let m = warten(&mut post).expect("a message").expect("a content");
        assert_eq!(m["von"], json!("2026-11"));
        halt.store(true, Ordering::Relaxed);
        drop(los);
        assert!(faden.join().is_ok());
        assert!(
            post.abholen().is_empty(),
            "a stop by the service sends no end"
        );
    }

    /// DI-K1 point 5: a thread that ends by itself (here by a panic) sends its end.
    #[test]
    fn das_ende_des_fadens_kommt_an() {
        let (wecker, mut post, _schreib) = crate::weck::paar().expect("pair");
        let halt = Arc::new(AtomicBool::new(false));
        let faden = faden(Platzt, wecker, halt, Duration::from_millis(10)).expect("thread");
        assert!(faden.join().is_err());
        assert_eq!(warten(&mut post), Ok(None));
    }

    /// DI-K1 point 3: only a viewer of the local way whose pseudonym is admin gets the message; a viewer of the bridge never,
    /// even with the pseudonym of an admin, and a viewer without a pseudonym never.
    #[test]
    fn nur_admins_des_lokalen_wegs() {
        let admin = |p: Option<&str>| p == Some("ps_admin");
        let liste = vec![
            (1, true, Some("ps_admin")),
            (2, true, Some("ps_andere")),
            (3, false, Some("ps_admin")),
            (4, true, None),
        ];
        assert_eq!(empfaenger(liste.into_iter(), admin), vec![1]);
    }

    /// The counter-check of `eine_haengende_wache_haelt_die_schleife_nicht` and of the outer case in `tests/kostenwache.rs`: the same
    /// watch that hangs, called in the thread of the loop (here the thread of the test) instead of in its own thread, holds that thread
    /// for the whole hang, so the limit of 1 s of both checks would break. It shows that the measurement can fail. The hang ends after
    /// 1.2 s here, so the case stays short.
    #[test]
    fn eine_wache_im_faden_der_schleife_hielte_die_schleife() {
        let (los, warte) = channel();
        let mut wache = Haengt(warte);
        let start = Instant::now();
        let freigabe = std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(1200));
            los.send(())
        });
        assert!(wache.schritt(0).is_some());
        assert!(
            start.elapsed() >= Duration::from_secs(1),
            "a watch in the thread of the loop must hold it for the hang: {:?}",
            start.elapsed()
        );
        assert!(freigabe.join().is_ok_and(|r| r.is_ok()));
    }

    /// The month of the service in UTC, from the name of the month file.
    #[test]
    fn der_monat_der_uhr() {
        assert_eq!(monat(1_795_179_600_000), Monat::lesen("2026-11"));
        assert_eq!(monat(1_796_083_200_000), Monat::lesen("2026-12"));
    }
}
