//! The ticket of a run under Windows, the pure parts (contract `modellweg`, section 17a.3, points "Herkunft des Scheins" and
//! "Schein je Anfrage"): its form from 32 bytes of randomness of the system, and the variables that carry it to the check part
//! of the model path and to the harness.
//!
//! - **Form:** `wbs_` and 43 characters of Base64url without padding from 32 bytes, exactly `^wbs_[A-Za-z0-9_-]{43}$`, the
//!   form of the run ticket of contract `gateway` (section 4). The starter draws a new ticket for every run.
//! - **Check part:** the ticket goes in `WB_MODELLWEG_SCHEIN` of its environment, never in argv and never in a file.
//! - **Harness:** the same value goes in `ANTHROPIC_AUTH_TOKEN`, `ANTHROPIC_API_KEY` and the key of the `OpenAI` route
//!   ([`harness_umgebung`]); copilot gets it only without an account.
//!
//! Nothing here draws randomness, opens a file or calls the system; the bytes come in as a value. The same on every system,
//! so the rules are tested on every machine.

/// The prefix of a ticket.
pub const VORSATZ: &str = "wbs_";

/// The number of random bytes of a ticket.
pub const ZUFALL_BYTES: usize = 32;

/// The length of a ticket: the prefix and 43 characters of Base64url.
pub const LAENGE: usize = VORSATZ.len() + 43;

/// The variable of the check part of the model path that carries the ticket (read in its stage 0).
pub const MODELLWEG_VARIABLE: &str = "WB_MODELLWEG_SCHEIN";

/// The variable that carries the key of the `OpenAI` route of `pi` and `opencode`. The provider file of `pi` names it as
/// [`PI_SCHLUESSEL`], so the ticket never stands in the file.
pub const OPENAI_VARIABLE: &str = "OPENAI_API_KEY";

/// The key of the provider file of `pi` under Windows: a reference to [`OPENAI_VARIABLE`], which pi resolves from its
/// environment (`$NAME`, `resolveConfigValue` of pi 1.6.1).
pub const PI_SCHLUESSEL: &str = "$OPENAI_API_KEY";

/// The variable of the key of a provider of its own for `copilot` without an account (BYOK, `copilot help environment`).
pub const COPILOT_VARIABLE: &str = "COPILOT_PROVIDER_API_KEY";

/// The two variables of an Anthropic route: pi sends `ANTHROPIC_AUTH_TOKEN` as `Authorization: Bearer`, opencode sends
/// `ANTHROPIC_API_KEY` as `x-api-key` (measured 04.12.2026, contract `modellweg`, 17a.3).
pub const ANTHROPIC_VARIABLEN: [&str; 2] = ["ANTHROPIC_AUTH_TOKEN", "ANTHROPIC_API_KEY"];

/// The alphabet of Base64url (RFC 4648, section 5).
const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";

/// The ticket of the bytes `zufall`: [`VORSATZ`] and their Base64url without padding.
#[must_use]
pub fn aus_zufall(zufall: &[u8; ZUFALL_BYTES]) -> String {
    let mut s = String::with_capacity(LAENGE);
    s.push_str(VORSATZ);
    for block in zufall.chunks(3) {
        let b0 = usize::from(block[0]);
        let b1 = block.get(1).copied().map_or(0, usize::from);
        let b2 = block.get(2).copied().map_or(0, usize::from);
        // the three bytes do not overlap, so the sum is their 24 bits side by side. No overflow: the largest sum is
        // 0xFF0000 + 0xFF00 + 0xFF = 0xFFFFFF (24 bits), and `usize` has 64 bits on every target of the workspace (x86_64,
        // aarch64); the same sum with `|` gave mutants that no test can tell apart
        let n = (b0 << 16) + (b1 << 8) + b2;
        // a block of k bytes gives k + 1 characters
        for i in 0..=block.len() {
            let stelle = (n >> (18 - 6 * i)) & 0x3f;
            s.push(char::from(ALPHABET[stelle]));
        }
    }
    s
}

/// Whether `text` has the form of a ticket: exactly `^wbs_[A-Za-z0-9_-]{43}$`.
#[must_use]
pub fn form(text: &str) -> bool {
    text.len() == LAENGE
        && text.strip_prefix(VORSATZ).is_some_and(|rest| {
            rest.bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
        })
}

/// The variables of the check part of the model path: exactly `WB_MODELLWEG_SCHEIN` with the ticket. `None` for a ticket
/// out of form.
#[must_use]
pub fn modellweg_umgebung(schein: &str) -> Option<Vec<(String, String)>> {
    form(schein).then(|| vec![(MODELLWEG_VARIABLE.to_owned(), schein.to_owned())])
}

/// The variables of the harness `harness` that carry the ticket (contract `modellweg`, 17a.3, "Vorgabe für den Bau"):
///
/// - `pi` and `opencode`: `ANTHROPIC_AUTH_TOKEN`, `ANTHROPIC_API_KEY` and `OPENAI_API_KEY`. `konto` has no meaning for them.
/// - `copilot` without an account (`konto` false): `ANTHROPIC_AUTH_TOKEN`, `ANTHROPIC_API_KEY` and `COPILOT_PROVIDER_API_KEY`.
/// - `copilot` with an account: no variable. Its requests then carry no ticket, and the check part refuses each of them
///   with 403 `mw.schein_falsch`.
///
/// `None` for a ticket out of form and for every other harness.
#[must_use]
pub fn harness_umgebung(harness: &str, konto: bool, schein: &str) -> Option<Vec<(String, String)>> {
    if !form(schein) {
        return None;
    }
    let route = match harness {
        "pi" | "opencode" => OPENAI_VARIABLE,
        "copilot" if konto => return Some(Vec::new()),
        "copilot" => COPILOT_VARIABLE,
        _ => return None,
    };
    Some(
        ANTHROPIC_VARIABLEN
            .iter()
            .chain([&route])
            .map(|n| ((*n).to_owned(), schein.to_owned()))
            .collect(),
    )
}

#[cfg(test)]
mod tests;
