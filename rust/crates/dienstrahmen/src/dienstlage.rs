//! The state of one service as `wb pruefen` reads it (contract `paket`, section "Leser unter Windows"): the state and the account
//! of the service at the service control manager, and whether a named pipe exists. Everything here is pure or plain `std` and
//! built on every system; the two Win32 queries stand in `sys/windows.rs` ([`crate::sys::dienst_lesen`]) and hand their raw
//! answers to the functions below, which decide whether the answer has the expected form. An answer of another form is `None`
//! (fail closed): the caller then takes the check as not possible.

use std::io;

use crate::zustand::{SERVICE_RUNNING, SERVICE_STOPPED};

/// What the service control manager says about one registered service.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DienstLage {
    /// `dwCurrentState` of the status: `SERVICE_STOPPED` (1) to `SERVICE_PAUSED` (7).
    pub zustand: u32,
    /// `lpServiceStartName` of the configuration: the account the service runs under, for example `NT SERVICE\wb-halter`.
    pub konto: String,
}

impl DienstLage {
    /// `Some(true)` for `SERVICE_RUNNING`, `Some(false)` for `SERVICE_STOPPED`, `None` for every other state: a pending start or
    /// stop, a pause. The check does not guess what such a state will become.
    #[must_use]
    pub const fn laeuft(&self) -> Option<bool> {
        match self.zustand {
            SERVICE_RUNNING => Some(true),
            SERVICE_STOPPED => Some(false),
            _ => None,
        }
    }
}

/// The number of 32-bit words of `SERVICE_STATUS_PROCESS` (nine fields of `DWORD`, 36 bytes).
pub const STATUS_WOERTER: usize = 9;

/// The size of the buffer for `QueryServiceConfigW`: the documented maximum of the answer is 8 KiB.
pub const KONFIG_PUFFER: usize = 8192;

/// The longest account name taken in UTF-16 units (`DOMAIN\user` is at most 256 characters long).
const KONTO_MAX: usize = 256;

/// The state out of the nine words of `SERVICE_STATUS_PROCESS`. `None` when the answer is not the status of a service of its own
/// or a shared process (`dwServiceType` of word 0) or when the state (word 1) is not one of the seven the system defines.
#[must_use]
pub fn zustand_aus_status(woerter: &[u32; STATUS_WOERTER]) -> Option<u32> {
    // SERVICE_WIN32_OWN_PROCESS 0x10, SERVICE_WIN32_SHARE_PROCESS 0x20 (with or without SERVICE_INTERACTIVE_PROCESS 0x100)
    let art_ok = woerter[0] & 0x30 != 0 && woerter[0] & !0x130 == 0;
    (art_ok && (1..=7).contains(&woerter[1])).then_some(woerter[1])
}

/// The byte `i` of the buffer as the system wrote it (memory order of this machine).
fn byte(puffer: &[u64], i: usize) -> Option<u8> {
    puffer.get(i / 8).map(|w| w.to_ne_bytes()[i % 8])
}

/// The pointer stored at the byte offset `von` of the buffer.
fn zeiger(puffer: &[u64], von: usize) -> Option<usize> {
    let mut roh = [0_u8; size_of::<usize>()];
    for (k, b) in roh.iter_mut().enumerate() {
        *b = byte(puffer, von.checked_add(k)?)?;
    }
    Some(usize::from_ne_bytes(roh))
}

/// Rounds `n` up to a multiple of `a` (a power of two).
const fn aufrunden(n: usize, a: usize) -> usize {
    n.div_ceil(a) * a
}

/// The account name out of the buffer `QueryServiceConfigW` filled (`QUERY_SERVICE_CONFIGW`: three `DWORD`, `lpBinaryPathName`,
/// `lpLoadOrderGroup`, a `DWORD`, `lpDependencies`, `lpServiceStartName`, `lpDisplayName`; the strings stand behind the
/// structure in the same buffer). `anfang` is the address of the first word of `puffer`: the pointers of the answer are
/// addresses in it. `None` when a pointer is null, lies outside the strings part of the buffer or is odd, when the name has no
/// end in the buffer, is empty or too long, or is no UTF-16. The function reads the buffer through its bytes and holds no `unsafe`.
#[must_use]
pub fn konto_aus_puffer(puffer: &[u64], anfang: usize) -> Option<String> {
    let p = size_of::<usize>();
    // the offsets follow the alignment of the pointers: 28 on 32 bit, 48 on 64 bit
    let pfad = aufrunden(12, p);
    let tag = pfad + 2 * p;
    let abhaengig = aufrunden(tag + 4, p);
    let startname = abhaengig + p;
    let strukturende = startname + 2 * p;
    let von = zeiger(puffer, startname)?
        .checked_sub(anfang)
        .filter(|v| *v >= strukturende && v % 2 == 0)?;
    let mut einheiten = Vec::new();
    for k in 0..=KONTO_MAX {
        let lo = byte(puffer, von.checked_add(2 * k)?)?;
        let hi = byte(puffer, von.checked_add(2 * k + 1)?)?;
        let e = u16::from_ne_bytes([lo, hi]);
        if e == 0 {
            return if einheiten.is_empty() {
                None
            } else {
                String::from_utf16(&einheiten).ok()
            };
        }
        einheiten.push(e);
    }
    None
}

/// Whether `name` stands among the names of a listing of the pipe folder (names of pipes compare without case). A failed entry of
/// the listing ends the search with its error: a name not seen is no proof that the pipe is missing.
///
/// # Errors
/// The error of the first entry that could not be read, if the name has not been found before it.
pub fn pipe_in<I>(namen: I, name: &str) -> io::Result<bool>
where
    I: IntoIterator<Item = io::Result<String>>,
{
    for n in namen {
        if n?.eq_ignore_ascii_case(name) {
            return Ok(true);
        }
    }
    Ok(false)
}

/// Whether the pipe `name` (the part after `\\.\pipe\`) exists. The folder of the pipes is listed; no pipe is opened, so no
/// instance is taken and no server sees a client. Outside Windows the folder does not exist, and the answer is the error.
///
/// # Errors
/// The folder cannot be listed, or an entry of it cannot be read.
pub fn pipe_da(name: &str) -> io::Result<bool> {
    let liste = std::fs::read_dir(r"\\.\pipe\")?;
    pipe_in(
        liste.map(|e| e.map(|e| e.file_name().to_string_lossy().into_owned())),
        name,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The words of a status of a service of its own with the state `zustand`.
    fn status(art: u32, zustand: u32) -> [u32; STATUS_WOERTER] {
        [art, zustand, 1, 0, 0, 0, 0, 4242, 0]
    }

    #[test]
    fn der_zustand_aus_dem_status() {
        for z in 1..=7 {
            assert_eq!(zustand_aus_status(&status(0x10, z)), Some(z));
        }
        assert_eq!(zustand_aus_status(&status(0x20, 4)), Some(4));
        assert_eq!(zustand_aus_status(&status(0x110, 4)), Some(4));
    }

    /// Counter-checks: a state outside 1 to 7 and a type that is no service of a process are no answer.
    #[test]
    fn ein_fremder_status_gibt_keinen_zustand() {
        assert_eq!(zustand_aus_status(&status(0x10, 0)), None);
        assert_eq!(zustand_aus_status(&status(0x10, 8)), None);
        assert_eq!(zustand_aus_status(&status(0x10, u32::MAX)), None);
        // a driver (SERVICE_KERNEL_DRIVER 0x1), no type at all, and a type with a bit that is none of the known
        assert_eq!(zustand_aus_status(&status(0x1, 4)), None);
        assert_eq!(zustand_aus_status(&status(0, 4)), None);
        assert_eq!(zustand_aus_status(&status(0x10 | 0x1000, 4)), None);
    }

    #[test]
    fn laeuft_nur_bei_laufend_und_gestoppt() {
        let lage = |zustand| DienstLage {
            zustand,
            konto: "NT SERVICE\\wb-halter".to_owned(),
        };
        assert_eq!(lage(SERVICE_RUNNING).laeuft(), Some(true));
        assert_eq!(lage(SERVICE_STOPPED).laeuft(), Some(false));
        // start pending, stop pending, continue pending, pause pending, paused
        for z in [2, 3, 5, 6, 7] {
            assert_eq!(lage(z).laeuft(), None, "{z}");
        }
    }

    /// A buffer as `QueryServiceConfigW` fills it: the structure, then the strings behind it. `anfang` is a made-up address, so
    /// that the pointers of the answer are checked against it. `konto` is the offset of the name behind the structure, 0 for a
    /// null pointer.
    fn puffer(anfang: usize, konto: Option<usize>, text: &[u16]) -> Vec<u64> {
        let p = size_of::<usize>();
        let startname = aufrunden(aufrunden(12, p) + 2 * p + 4, p) + p;
        let mut bytes = vec![0_u8; 1024];
        let ende = startname + 2 * p;
        let stelle = konto.map_or(0, |k| anfang + ende + k);
        bytes[startname..startname + p].copy_from_slice(&stelle.to_ne_bytes()[..p]);
        let mut at = ende + konto.unwrap_or(0);
        for e in text.iter().copied().chain(Some(0)) {
            if at + 2 > bytes.len() {
                break;
            }
            bytes[at..at + 2].copy_from_slice(&e.to_ne_bytes());
            at += 2;
        }
        bytes
            .chunks(8)
            .map(|c| u64::from_ne_bytes(c.try_into().expect("8 bytes")))
            .collect()
    }

    fn utf16(s: &str) -> Vec<u16> {
        s.encode_utf16().collect()
    }

    const ANFANG: usize = 0x1000_0000;

    #[test]
    fn das_konto_aus_dem_puffer() {
        for text in [
            "NT SERVICE\\wb-halter",
            "LocalSystem",
            "NT AUTHORITY\\LocalService",
        ] {
            let b = puffer(ANFANG, Some(16), &utf16(text));
            assert_eq!(konto_aus_puffer(&b, ANFANG).as_deref(), Some(text));
        }
        // the name comes through with its case; the decision about the case is the caller's
        let b = puffer(ANFANG, Some(0), &utf16("nt service\\WB-HALTER"));
        assert_eq!(
            konto_aus_puffer(&b, ANFANG).as_deref(),
            Some("nt service\\WB-HALTER")
        );
    }

    /// Counter-checks: every form other than a name behind the structure in the buffer is no answer.
    #[test]
    fn ein_falscher_puffer_gibt_kein_konto() {
        let text = utf16("NT SERVICE\\wb-halter");
        // a null pointer
        assert_eq!(konto_aus_puffer(&puffer(ANFANG, None, &text), ANFANG), None);
        // a pointer before the buffer, past the end, an odd one, and one into the structure
        let gut = puffer(ANFANG, Some(16), &text);
        assert_eq!(konto_aus_puffer(&gut, ANFANG + 4096), None);
        assert_eq!(konto_aus_puffer(&gut, ANFANG - 8192), None);
        assert_eq!(konto_aus_puffer(&gut, ANFANG + 1), None);
        let p = size_of::<usize>();
        let startname = aufrunden(aufrunden(12, p) + 2 * p + 4, p) + p;
        let mut innen = gut.clone();
        let stelle = (ANFANG + startname).to_ne_bytes();
        for (k, b) in stelle.iter().take(p).enumerate() {
            let mut w = innen[(startname + k) / 8].to_ne_bytes();
            w[(startname + k) % 8] = *b;
            innen[(startname + k) / 8] = u64::from_ne_bytes(w);
        }
        assert_eq!(konto_aus_puffer(&innen, ANFANG), None, "into the structure");
        // an empty name
        assert_eq!(
            konto_aus_puffer(&puffer(ANFANG, Some(0), &[]), ANFANG),
            None
        );
        // no end of the name in the buffer: the pointer lies at the end of a buffer that has no NUL there
        let kurz: Vec<u64> = gut.iter().take(8).copied().collect();
        assert_eq!(konto_aus_puffer(&kurz, ANFANG), None);
        // a name longer than the limit
        let lang = vec![u16::from(b'a'); KONTO_MAX + 1];
        assert_eq!(
            konto_aus_puffer(&puffer(ANFANG, Some(0), &lang), ANFANG),
            None
        );
        // a lone surrogate is no UTF-16
        assert_eq!(
            konto_aus_puffer(&puffer(ANFANG, Some(0), &[0xd800]), ANFANG),
            None
        );
        // a buffer shorter than the structure
        assert_eq!(konto_aus_puffer(&[0, 0], ANFANG), None);
    }

    fn eintraege(namen: &[&str]) -> Vec<io::Result<String>> {
        namen.iter().map(|n| Ok((*n).to_owned())).collect()
    }

    #[test]
    fn die_pipe_in_der_liste() {
        let liste = || eintraege(&["lsass", "wb-plattform", "WB-Halter"]);
        assert_eq!(pipe_in(liste(), "wb-halter").ok(), Some(true));
        assert_eq!(pipe_in(liste(), "wb-modellweg").ok(), Some(false));
        assert_eq!(pipe_in(eintraege(&[]), "wb-halter").ok(), Some(false));
        // a name that only contains it is not it
        assert_eq!(
            pipe_in(eintraege(&["wb-halter2"]), "wb-halter").ok(),
            Some(false)
        );
    }

    /// Counter-check: an entry that cannot be read before the name is found is an error, never "missing"; after the name it does
    /// not matter.
    #[test]
    fn ein_defekter_eintrag_ist_kein_fehlen() {
        let kaputt = || io::Error::other("entry");
        let vorher = vec![Err(kaputt()), Ok("wb-halter".to_owned())];
        assert!(pipe_in(vorher, "wb-halter").is_err());
        let nachher = vec![Ok("wb-halter".to_owned()), Err(kaputt())];
        assert_eq!(pipe_in(nachher, "wb-halter").ok(), Some(true));
        let ohne = vec![Ok("lsass".to_owned()), Err(kaputt())];
        assert!(pipe_in(ohne, "wb-halter").is_err());
    }

    /// Outside Windows the folder of the pipes does not exist: the answer is an error, never "missing".
    #[cfg(not(windows))]
    #[test]
    fn ausserhalb_von_windows_gibt_es_keine_antwort() {
        assert!(pipe_da("wb-halter").is_err());
    }
}
