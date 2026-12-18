//! The client of the decision point for the kind `brain_mensch` (contract 6, section 14.1 point 1a; version 2, sections 3 to
//! 5; addendum `fassung2/pseudonym`; contract `braind`, sections 3.1, 7 and 10.3).
//!
//! Every call opens one connection of `peerkanal` to the channel `stelle-brain-mensch`, checks the uid of the server before
//! any byte (contract 6, section 14.2), sends one frame `{"vorgang", "eingabe"}` and reads one answer line (section 13.3).
//!
//! SECURITY: fail closed. No connection, a time limit that passed, a frame or an answer too large, an answer that is not one
//! line of RFC 8785, an unknown `ergebnis`, a pseudonym outside of `^ps_[0-9a-f]{32}$` or an answer to another request give
//! `braind.stelle_stumm` (or `nicht_gefunden` where the trait names it), never a pseudonym and never `ohne_freigabe`. No
//! error and no line of this module names a key of a person, a pseudonym or a proof (A104, A12): this module writes no line at
//! all. Outside of Unix there is no channel of this kind, and every call is silent.

#[cfg(test)]
mod tests;

use std::collections::HashMap;
#[cfg(unix)]
use std::io::{BufRead, BufReader, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use serde_json::{Map, Value, json};

use super::{Stelle, Stellenantwort};
use crate::rechte;
use crate::{Fehlercode, Freigabestand};

/// The name of the channel (contract 6, section 14.1 point 1a; `stelle::huelle::KANAL_BRAIN_MENSCH`).
pub const KANAL: &str = "stelle-brain-mensch";

/// The server of the brain at the decision point (version 2, section 4.4).
const SERVER: &str = "brain";

/// The largest frame and answer in bytes (contract 6, section 13.3).
pub const RAHMEN_MAX: usize = 2_097_152;

/// The time of a whole call: connection, hello, frame and answer.
pub const AUFRUF: Duration = Duration::from_secs(10);

/// The time for the connection and the hello of `peerkanal` (the server waits 2 s for the hello).
#[cfg(unix)]
const VERBINDEN: Duration = Duration::from_secs(2);

/// The time limit of a request to a second person (`frist_ms`, contract 6, section 4, stage 3: 1 to 86 400 000). The
/// decision point refuses a value above `frist_ms` of the server in its settings; [`Stellenkanal::mit_frist_ms`] sets
/// another one.
pub const FRIST_MS: u64 = 3_600_000;

/// How long `braind` keeps the call of an open request for `mcp.einloesen` (as long as the write path keeps the request).
const MERKEN: Duration = Duration::from_hours(24);

/// The most calls kept at the same time.
const MERKEN_MAX: usize = 4096;

/// Gives the proof of a person for a challenge (contract 6, section 6; version 2, section 5): the text `h1:<pseudonym>:<hex>`
/// or `None`. Without it the client asks no `mcp.anfragen` (the decision point demands the proof of `brain_mensch`).
pub trait Nachweisgeber: Send + Sync {
    /// The proof of `person` over the bytes of `herausforderung`, or `None` when there is none.
    fn nachweis(&self, person: &str, herausforderung: &[u8]) -> Option<String>;
}

/// The giver of the proofs of `braind` itself: the key `h1` from its own key file (configuration `stelle.schluessel_h1_bm`,
/// contract `braind`, section 10.2). The decision point checks the proof with its own copy of the key (contract 6, section 6;
/// version 2, section 5). The key never leaves this value; `Debug` hides it.
pub struct SchluesselH1([u8; 32]);

impl SchluesselH1 {
    /// Reads the key file as the decision point reads its own (`stelle::schluessel_h1`): a plain file, no link (opened with
    /// `O_NOFOLLOW`), of the own effective uid, mode exactly 0600, exactly 32 bytes. Any other file gives `None`, and then
    /// there is no giver of proofs (fail closed). Outside of Unix always `None`.
    #[must_use]
    pub fn laden(pfad: &Path) -> Option<Self> {
        stelle::schluessel_h1(pfad).map(Self)
    }
}

impl std::fmt::Debug for SchluesselH1 {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("SchluesselH1(<verdeckt>)")
    }
}

impl Nachweisgeber for SchluesselH1 {
    /// `h1:<pseudonym>:<hex>` over the challenge (`stelle::nachweis_h1`), only for a pseudonym of the form `ps_<32 hex>`.
    fn nachweis(&self, person: &str, herausforderung: &[u8]) -> Option<String> {
        rechte::pseudonym_form(person)
            .then(|| stelle::nachweis_h1(&self.0, person, herausforderung))
    }
}

/// `frist_ms` of the server `brain` in the settings of contract 2 (block `mcp`), the time limit `braind` asks for; `None`
/// when the file is no valid settings file or has no server `brain`.
#[must_use]
pub fn frist_ms_aus(einstellungen: &[u8]) -> Option<u64> {
    let e = einstellungen::lesen(einstellungen).ok()?;
    e.mcp_server(SERVER).map(einstellungen::McpServer::frist_ms)
}

/// The call of an open request, for `mcp.einloesen`: the decision point binds the release to its `digest`.
struct Aufruf {
    werkzeug: String,
    argumente: Value,
    digest: String,
    seit: Instant,
}

/// The decision point over the channel `stelle-brain-mensch`.
pub struct Stellenkanal {
    /// The path of the channel and the expected uid of the server (the account of the point from the configuration), `None`
    /// when the path of the configuration is not a channel of this kind: then every call is silent.
    ziel: Option<(PathBuf, u32)>,
    frist_ms: u64,
    aufruf: Duration,
    nachweis: Option<Box<dyn Nachweisgeber>>,
    offene: Mutex<HashMap<String, Aufruf>>,
}

impl Stellenkanal {
    /// The client for the path of the channel and the uid of the account of the point from the configuration (`stelle.kanal`
    /// and `stelle.uid`, contract `braind`, section 10.2): the path must end in `stelle-brain-mensch.sock`, else every call is
    /// silent. The client expects `uid` at the server and as the owner of the folder of the channel.
    #[must_use]
    pub fn neu(kanal: &Path, uid: u32) -> Self {
        let gut = kanal.is_absolute()
            && kanal.file_name().and_then(|n| n.to_str()) == Some(&format!("{KANAL}.sock"))
            && kanal.parent().is_some();
        Self {
            ziel: gut.then(|| (kanal.to_path_buf(), uid)),
            frist_ms: FRIST_MS,
            aufruf: AUFRUF,
            nachweis: None,
            offene: Mutex::new(HashMap::new()),
        }
    }

    /// Sets the giver of the proofs of persons; without one, `anfragen` is silent.
    #[must_use]
    pub fn mit_nachweis(mut self, geber: Box<dyn Nachweisgeber>) -> Self {
        self.nachweis = Some(geber);
        self
    }

    /// Sets `frist_ms` of a request (1 to 86 400 000; another value makes `anfragen` silent).
    #[must_use]
    pub fn mit_frist_ms(mut self, frist_ms: u64) -> Self {
        self.frist_ms = frist_ms;
        self
    }

    /// Sets the time of a whole call; the tests of the time limit use it.
    #[cfg(all(test, unix))]
    fn mit_aufruf(mut self, aufruf: Duration) -> Self {
        self.aufruf = aufruf;
        self
    }

    fn sperre(&self) -> MutexGuard<'_, HashMap<String, Aufruf>> {
        self.offene.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Keeps the call of an open request; the oldest goes when the store is full.
    fn merken(&self, kennung: &str, aufruf: Aufruf) {
        let mut o = self.sperre();
        let jetzt = Instant::now();
        o.retain(|_, a| jetzt.saturating_duration_since(a.seit) < MERKEN);
        if o.len() >= MERKEN_MAX
            && let Some(alt) = o.iter().min_by_key(|(_, a)| a.seit).map(|(k, _)| k.clone())
        {
            o.remove(&alt);
        }
        o.insert(kennung.to_owned(), aufruf);
    }

    /// The kept call of a request, if it is not too old.
    fn gemerkt(&self, kennung: &str) -> Option<(String, Value, String)> {
        let mut o = self.sperre();
        let jetzt = Instant::now();
        o.retain(|_, a| jetzt.saturating_duration_since(a.seit) < MERKEN);
        o.get(kennung)
            .map(|a| (a.werkzeug.clone(), a.argumente.clone(), a.digest.clone()))
    }

    fn vergessen(&self, kennung: &str) {
        self.sperre().remove(kennung);
    }

    /// One call: the frame of `vorgang` with `eingabe`, the answer as a JSON object. Every failure is silent.
    fn rufen(&self, vorgang: &str, eingabe: &Value) -> Result<Map<String, Value>, Fehlercode> {
        let (ziel, uid) = self.ziel.as_ref().ok_or(Fehlercode::StelleStumm)?;
        let mut rahmen =
            formate::kette::kanonisch(&json!({ "vorgang": vorgang, "eingabe": eingabe }))
                .map_err(|_| Fehlercode::StelleStumm)?
                .into_bytes();
        rahmen.push(b'\n');
        if rahmen.len() > RAHMEN_MAX {
            return Err(Fehlercode::StelleStumm);
        }
        let zeile = austauschen(ziel, *uid, &rahmen, self.aufruf)?;
        antwort_lesen(&zeile).ok_or(Fehlercode::StelleStumm)
    }
}

/// Reads one answer line: one JSON object exactly in the form of RFC 8785 (contract 6, section 13.3), so no key twice, no
/// text around it.
fn antwort_lesen(zeile: &[u8]) -> Option<Map<String, Value>> {
    let v: Value = serde_json::from_slice(zeile).ok()?;
    let kanonisch = formate::kette::kanonisch(&v).ok()?;
    if kanonisch.as_bytes() != zeile {
        return None;
    }
    match v {
        Value::Object(o) => Some(o),
        _ => None,
    }
}

/// Whether the answer is `{"ok": true, "ergebnis": <ergebnis>, …}`.
fn ist_ergebnis(o: &Map<String, Value>, ergebnis: &str) -> bool {
    o.get("ok") == Some(&Value::Bool(true))
        && o.get("ergebnis").and_then(Value::as_str) == Some(ergebnis)
}

/// The code of a refusal `{"ok": false, "code": "stelle.…", "grund": …}`, or `None` for any other answer.
fn ablehnung(o: &Map<String, Value>) -> Option<&str> {
    if o.get("ok") != Some(&Value::Bool(false)) || !o.get("grund").is_some_and(Value::is_string) {
        return None;
    }
    let code = o.get("code")?.as_str()?;
    let name = code.strip_prefix("stelle.")?;
    (!name.is_empty() && name.bytes().all(|c| c.is_ascii_lowercase() || c == b'_')).then_some(code)
}

/// The form of a request key `^mf-[0-9]{1,15}-[1-9][0-9]{0,9}$` (contract 6, section 4, stage 3).
#[must_use]
pub fn anfrage_form(s: &str) -> bool {
    let Some(rest) = s.strip_prefix("mf-") else {
        return false;
    };
    let Some((laden, n)) = rest.split_once('-') else {
        return false;
    };
    (1..=15).contains(&laden.len())
        && laden.bytes().all(|c| c.is_ascii_digit())
        && (1..=10).contains(&n.len())
        && n.bytes().all(|c| c.is_ascii_digit())
        && !n.starts_with('0')
}

/// The wall clock in ms since 1970, `None` before 1970 or past `i64`.
fn jetzt_ms() -> Option<i64> {
    let d = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .ok()?;
    i64::try_from(d.as_millis()).ok()
}

/// `digest` (contract 6, section 6): sha256 over RFC 8785 of `{"argumente", "server", "werkzeug"}`.
fn digest(werkzeug: &str, argumente: &Value) -> Option<String> {
    let k = formate::kette::kanonisch(
        &json!({ "argumente": argumente, "server": SERVER, "werkzeug": werkzeug }),
    )
    .ok()?;
    Some(formate::kette::sha256_hex(k.as_bytes()))
}

/// The text of a field, if it is one.
fn text<'a>(o: &'a Map<String, Value>, feld: &str) -> Option<&'a str> {
    o.get(feld).and_then(Value::as_str)
}

impl Stelle for Stellenkanal {
    fn pseudonym(&self, kennung: &str) -> Result<String, Fehlercode> {
        let o = self.rufen("person.pseudonym", &json!({ "kennung": kennung }))?;
        // the answer carries only the pseudonym (addendum `fassung2/pseudonym`, section 1)
        if o.len() != 3 || !ist_ergebnis(&o, "pseudonym") {
            return Err(Fehlercode::StelleStumm);
        }
        match text(&o, "pseudonym") {
            Some(p) if rechte::pseudonym_form(p) => Ok(p.to_owned()),
            _ => Err(Fehlercode::StelleStumm),
        }
    }

    fn anfragen(
        &self,
        person: &str,
        werkzeug: &str,
        argumente: &Value,
    ) -> Result<Stellenantwort, Fehlercode> {
        let stumm = Fehlercode::StelleStumm;
        let geber = self.nachweis.as_deref().ok_or(stumm)?;
        if !rechte::pseudonym_form(person)
            || !argumente.is_object()
            || !(1..=86_400_000).contains(&self.frist_ms)
        {
            return Err(stumm);
        }
        let digest = digest(werkzeug, argumente).ok_or(stumm)?;
        let nonce = crate::chat::vorschlag::zufall_hex(16).map_err(|_| stumm)?;
        // the proof holds until `bis_ms`, one window from now (contract 6, version 2, section 5, addendum 17.12.2026); the
        // challenge binds every field of the frame, built by the same function the point uses
        let bis_ms = jetzt_ms()
            .and_then(|t| t.checked_add(stelle::HANDELN_FENSTER_MS))
            .ok_or(stumm)?;
        let mut rahmen = json!({
            "server": SERVER, "werkzeug": werkzeug, "argumente": argumente, "vorschau": null,
            "frist_ms": self.frist_ms, "sitzung": null, "person": person,
            "nonce": nonce, "bis_ms": bis_ms,
        });
        let herausforderung = stelle::herausforderung_handeln(&rahmen, &digest);
        let nachweis = geber.nachweis(person, &herausforderung).ok_or(stumm)?;
        rahmen["nachweis"] = json!(nachweis);
        let o = self.rufen("mcp.anfragen", &rahmen)?;
        if let Some(code) = ablehnung(&o) {
            return match code {
                // the point did not decide: its chain or its clock failed
                "stelle.protokoll_fehler" | "stelle.zeit_ungueltig" => Err(stumm),
                _ => Ok(Stellenantwort::Abgelehnt(code.to_owned())),
            };
        }
        // the answer belongs to this call: the same digest and tool, a request key in its form
        let gehoert = text(&o, "digest") == Some(digest.as_str())
            && text(&o, "werkzeug") == Some(werkzeug)
            && text(&o, "anfrage").is_some_and(anfrage_form);
        if !gehoert {
            return Err(stumm);
        }
        let kennung = text(&o, "anfrage").unwrap_or_default().to_owned();
        if ist_ergebnis(&o, "ohne_freigabe") {
            // without a release the person herself decides (version 2, section 4.3)
            return match text(&o, "entscheidend") {
                Some(e) if e == person && rechte::pseudonym_form(e) => {
                    Ok(Stellenantwort::OhneFreigabe {
                        entscheidend: e.to_owned(),
                    })
                }
                _ => Err(stumm),
            };
        }
        if ist_ergebnis(&o, "offen") {
            self.merken(
                &kennung,
                Aufruf {
                    werkzeug: werkzeug.to_owned(),
                    argumente: argumente.clone(),
                    digest,
                    seit: Instant::now(),
                },
            );
            return Ok(Stellenantwort::Offen { kennung });
        }
        // `lesend` or any other result is no answer for a write
        Err(stumm)
    }

    fn stand(&self, kennung: &str) -> Result<Freigabestand, Fehlercode> {
        if !anfrage_form(kennung) {
            return Err(Fehlercode::NichtGefunden);
        }
        let o = self.rufen("mcp.stand", &json!({ "anfrage": kennung }))?;
        if ablehnung(&o) == Some("stelle.anfrage_unbekannt") {
            return Err(Fehlercode::NichtGefunden);
        }
        if !ist_ergebnis(&o, "stand") || text(&o, "anfrage") != Some(kennung) {
            return Err(Fehlercode::StelleStumm);
        }
        match text(&o, "zustand") {
            Some("offen" | "erste_freigabe") => Ok(Freigabestand::Offen),
            Some("erteilt") => Ok(Freigabestand::Erteilt),
            Some("abgelehnt") => Ok(Freigabestand::Abgelehnt),
            Some("abgelaufen") => Ok(Freigabestand::Abgelaufen),
            // redeemed: there is nothing left to wait for
            Some("eingeloest") => Err(Fehlercode::NichtGefunden),
            _ => Err(Fehlercode::StelleStumm),
        }
    }

    fn einloesen(&self, kennung: &str) -> Result<(Value, String), Fehlercode> {
        if !anfrage_form(kennung) {
            return Err(Fehlercode::NichtGefunden);
        }
        let (werkzeug, argumente, digest) =
            self.gemerkt(kennung).ok_or(Fehlercode::NichtGefunden)?;
        let o = self.rufen(
            "mcp.einloesen",
            &json!({ "anfrage": kennung, "server": SERVER, "werkzeug": werkzeug, "argumente": argumente }),
        )?;
        if let Some(code) = ablehnung(&o) {
            return Err(match code {
                "stelle.anfrage_unbekannt"
                | "stelle.anfrage_abgelehnt"
                | "stelle.anfrage_abgelaufen"
                | "stelle.bereits_eingeloest" => {
                    self.vergessen(kennung);
                    Fehlercode::NichtGefunden
                }
                _ => Fehlercode::StelleStumm,
            });
        }
        let gehoert = ist_ergebnis(&o, "eingeloest")
            && text(&o, "anfrage") == Some(kennung)
            && text(&o, "digest") == Some(digest.as_str())
            && text(&o, "werkzeug") == Some(werkzeug.as_str())
            && o.get("zweite_person").is_some_and(Value::is_boolean);
        let entscheidend = text(&o, "entscheidend").filter(|e| rechte::pseudonym_form(e));
        match entscheidend {
            Some(e) if gehoert => {
                let e = e.to_owned();
                self.vergessen(kennung);
                Ok((Value::Object(o), e))
            }
            _ => Err(Fehlercode::StelleStumm),
        }
    }
}

/// The folder of the socket, if it is a folder (no link, `lstat`) of the account of the point (contract 6, section 14.1 point
/// 3 and point 3a: the folder belongs to the account of the point). The uid comes from the configuration, never from the
/// folder: a folder of another owner gives `None`, and the call is silent.
#[cfg(unix)]
fn ordner_der_stelle(kanal: &Path, uid: u32) -> Option<PathBuf> {
    use std::os::unix::fs::MetadataExt;
    let ordner = kanal.parent()?;
    let m = std::fs::symlink_metadata(ordner).ok()?;
    (m.file_type().is_dir() && m.uid() == uid).then(|| ordner.to_path_buf())
}

/// Sends the frame and reads one answer line, all within `aufruf`. A failure of `peerkanal` (no server, another uid, no
/// hello) is silent.
#[cfg(unix)]
fn austauschen(
    kanal: &Path,
    uid: u32,
    rahmen: &[u8],
    aufruf: Duration,
) -> Result<Vec<u8>, Fehlercode> {
    let ordner = ordner_der_stelle(kanal, uid).ok_or(Fehlercode::StelleStumm)?;
    let ende = Instant::now() + aufruf;
    let v = peerkanal::ClientVorgabe {
        name: peerkanal::Kennung::neu(KANAL).map_err(stumm)?,
        erwartet: peerkanal::Erwartet::Unix { uid },
        frist: VERBINDEN.min(aufruf),
        unix_ordner: Some(ordner),
    };
    let verbindung = peerkanal::verbinden(&v).map_err(stumm)?;
    let mut strom = frist::Strom::neu(Leitung(std::cell::RefCell::new(verbindung)), ende);
    strom.write_all(rahmen).map_err(stumm)?;
    strom.flush().map_err(stumm)?;
    let grenze = u64::try_from(RAHMEN_MAX).map_err(stumm)? + 1;
    let mut leser = BufReader::new((&mut strom).take(grenze));
    let mut zeile = Vec::new();
    leser.read_until(b'\n', &mut zeile).map_err(stumm)?;
    if zeile.pop() != Some(b'\n') {
        return Err(Fehlercode::StelleStumm);
    }
    Ok(zeile)
}

/// Any failure of the transport is silent.
#[cfg(unix)]
fn stumm<E>(_: E) -> Fehlercode {
    Fehlercode::StelleStumm
}

/// There is no channel of this kind outside of Unix (contract 6, section 14.1 point 1a): the point stays silent.
#[cfg(not(unix))]
fn austauschen(
    _kanal: &Path,
    _uid: u32,
    _rahmen: &[u8],
    _aufruf: Duration,
) -> Result<Vec<u8>, Fehlercode> {
    Err(Fehlercode::StelleStumm)
}

/// A connection of `peerkanal` as a [`frist::Sockel`]: the time limit of the reads is the one of the connection. A write has
/// no limit of its own in `peerkanal`; the point reads every frame at once and closes a connection without a whole frame
/// after 30 s (contract 6, section 14.1 point 5), and a frame is at most 2 MiB.
#[cfg(unix)]
struct Leitung(std::cell::RefCell<peerkanal::Verbindung>);

#[cfg(unix)]
impl Read for Leitung {
    fn read(&mut self, puffer: &mut [u8]) -> std::io::Result<usize> {
        self.0.get_mut().read(puffer)
    }
}

#[cfg(unix)]
impl Write for Leitung {
    fn write(&mut self, daten: &[u8]) -> std::io::Result<usize> {
        self.0.get_mut().write(daten)
    }

    fn flush(&mut self) -> std::io::Result<()> {
        self.0.get_mut().flush()
    }
}

#[cfg(unix)]
impl frist::Sockel for Leitung {
    fn frist_setzen(&self, lesen: bool, d: Duration) -> std::io::Result<()> {
        if lesen {
            self.0
                .try_borrow_mut()
                .map_err(std::io::Error::other)?
                .lesefrist(Some(d));
        }
        Ok(())
    }
}
