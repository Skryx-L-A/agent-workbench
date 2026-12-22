//! `werkbank-anmelden gateway [--neu]` (contract 9, note on the gateway): the personal key of the gateway of the firm goes into the
//! store of the holder as the file `anmeldung.gateway`. There is no device flow and no CLI: the value is read as exactly one
//! line from stdin and never from the arguments or the environment. The way of writing is the one of `anmeldung.copilot`.

use std::io::{Read, Write};

use rustix::termios::{LocalModes, OptionalActions, Termios, isatty, tcgetattr, tcsetattr};

use crate::fehler::Fehler;
use crate::form::{Token, nullen};
use crate::lauf::{
    Erfolg, GATEWAYDATEI, TempArt, Umgebung, ablage_suchen, ablegen, echtes_heim_pruefen,
    ziel_oeffnen,
};

/// The longest value in characters; a line feed after it is allowed.
pub const WERT_MAX: usize = 4096;

/// The form of the call: `Some(neu)` for `gateway` and `gateway --neu`, `None` for every other form (the caller then
/// reads the call as one of `copilot`, so a value in the arguments is refused as a wrong call).
#[must_use]
pub fn aufruf_lesen(args: &[&str]) -> Option<bool> {
    match args {
        ["gateway"] => Some(false),
        ["gateway", "--neu"] => Some(true),
        _ => None,
    }
}

/// Reads the value: at most `WERT_MAX` + 1 bytes, one line of 1 to `WERT_MAX` characters `\x21` to `\x7e`, with or without
/// the one line feed at the end. The buffer is overwritten with zeros before it is dropped, also on an error.
///
/// # Errors
/// `GatewayForm` for every other content, an empty input and a read error.
pub fn wert_lesen(leser: &mut impl Read) -> Result<Token, Fehler> {
    let grenze = u64::try_from(WERT_MAX + 2).unwrap_or(u64::MAX);
    let mut puffer = Vec::with_capacity(WERT_MAX + 2);
    let gelesen = leser.take(grenze).read_to_end(&mut puffer);
    let wert = puffer.strip_suffix(b"\n").unwrap_or(&puffer);
    let gut = gelesen.is_ok()
        && (1..=WERT_MAX).contains(&wert.len())
        && wert.iter().all(|b| (0x21..=0x7e).contains(b));
    if !gut {
        nullen(&mut puffer);
        return Err(Fehler::GatewayForm);
    }
    let laenge = wert.len();
    puffer.truncate(laenge);
    String::from_utf8(puffer)
        .map(Token::aus_text)
        .map_err(|_| Fehler::GatewayForm)
}

/// Before the value is asked for: an existing key file without `--neu` ends the call, so nobody types a key in vain.
///
/// # Errors
/// `DateiDa`.
pub fn vorab(umg: &Umgebung, neu: bool) -> Result<(), Fehler> {
    if !neu
        && ablage_suchen(&umg.heim).is_some_and(|fd| {
            rustix::fs::statat(&fd, GATEWAYDATEI, rustix::fs::AtFlags::SYMLINK_NOFOLLOW).is_ok()
        })
    {
        return Err(Fehler::DateiDa);
    }
    Ok(())
}

/// Writes the key into the store (the store is checked and made as for `copilot`), then checks the real home as contract 9,
/// section 4 says. The text of `token` is overwritten with zeros after the write, whatever the result.
///
/// # Errors
/// `DateiDa`, `ZielNichtSchreibbar`, `EchteAnmeldung`.
pub fn anlegen(umg: &Umgebung, token: &mut Token, neu: bool) -> Result<Erfolg, Fehler> {
    let ergebnis = ziel_oeffnen(&umg.heim, umg.uid, umg.gruppe)
        .and_then(|ablage| ablegen(&ablage, token, neu, TempArt::Gateway, GATEWAYDATEI));
    token.nullen();
    ergebnis?;
    echtes_heim_pruefen(umg)
}

/// The echo of a terminal, switched off while the value is typed and restored when this value drops.
struct EchoAus {
    alt: Termios,
}

impl EchoAus {
    /// `Ok(None)` when stdin is no terminal; `Err` when the echo of a terminal cannot be switched off.
    fn neu() -> Result<Option<EchoAus>, Fehler> {
        let stdin = std::io::stdin();
        if !isatty(&stdin) {
            return Ok(None);
        }
        let alt = tcgetattr(&stdin).map_err(|_| Fehler::Aufruf)?;
        let mut still = alt.clone();
        still.local_modes.remove(LocalModes::ECHO);
        tcsetattr(&stdin, OptionalActions::Flush, &still).map_err(|_| Fehler::Aufruf)?;
        Ok(Some(EchoAus { alt }))
    }
}

impl Drop for EchoAus {
    fn drop(&mut self) {
        let _ = tcsetattr(std::io::stdin(), OptionalActions::Flush, &self.alt);
    }
}

/// The value from stdin. On a terminal the echo is off and a fixed prompt stands on stderr.
///
/// # Errors
/// `GatewayForm`; `Aufruf` when the echo of a terminal cannot be switched off (the value is then not read).
pub fn wert_von_stdin() -> Result<Token, Fehler> {
    let echo = EchoAus::neu()?;
    if echo.is_some() {
        let _ = write!(std::io::stderr(), "Schluessel des Gateways: ");
    }
    let stdin = std::io::stdin();
    let wert = wert_lesen(&mut stdin.lock());
    if echo.is_some() {
        let _ = writeln!(std::io::stderr());
    }
    wert
}
