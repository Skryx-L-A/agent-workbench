//! The key of a local route for the measurement (contract `modellwahl`, section 3; decision of the orchestrator, 29.11.2026):
//! the same file and the same rule as the model path (contract 8, section 5.2), read only when the server asked for a key.
//! The file is opened with `O_NOFOLLOW`; it must be a regular file of the own user with mode exactly 0600 and hold one
//! line of printable ASCII. The key has no `Debug` and no `Display`, and every buffer that held it is zeroed.

use std::path::Path;

/// Largest content of the file in bytes (4096 bytes of key and a line feed), as in the model path.
pub const INHALT_MAX: usize = 4097;

#[cfg(test)]
thread_local! {
    /// How often a buffer of a key was zeroed in this thread (a test sees the zeroing happen).
    pub(crate) static GELOESCHT: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// Overwrites `bytes` with zeros.
pub(crate) fn loeschen(bytes: &mut [u8]) {
    bytes.fill(0);
    std::hint::black_box(&*bytes);
    #[cfg(test)]
    GELOESCHT.with(|n| n.set(n.get() + 1));
}

/// Bytes that hold a key: the key itself or a request with it. Zeroed on drop; no `Debug`, no `Display`, no `Clone`.
pub(crate) struct Geheim(Vec<u8>);

impl Geheim {
    /// The bytes. The capacity is set once, so nothing is copied while the bytes are written.
    pub(crate) fn mit_kapazitaet(n: usize) -> Geheim {
        Geheim(Vec::with_capacity(n))
    }

    /// Appends `b`.
    pub(crate) fn anhaengen(&mut self, b: &[u8]) {
        self.0.extend_from_slice(b);
    }

    /// The bytes.
    pub(crate) fn bytes(&self) -> &[u8] {
        &self.0
    }

    /// The capacity of the buffer (a test sees that it never grew).
    #[cfg(test)]
    pub(crate) fn kapazitaet(&self) -> usize {
        self.0.capacity()
    }
}

impl Drop for Geheim {
    fn drop(&mut self) {
        loeschen(&mut self.0);
    }
}

/// A regular file of `eigene_uid` with the permission bits exactly 0600 (no setuid, setgid or sticky bit either).
#[must_use]
pub fn datei_ok(ist_datei: bool, uid: u32, modus: u32, eigene_uid: u32) -> bool {
    ist_datei && uid == eigene_uid && modus & 0o7777 == 0o600
}

/// The key in `inhalt`: at most [`INHALT_MAX`] bytes, one line `^[\x21-\x7e]{1,4096}$` with or without a final line feed.
#[must_use]
pub fn form(inhalt: &[u8]) -> Option<&[u8]> {
    if inhalt.len() > INHALT_MAX {
        return None;
    }
    let zeile = inhalt.strip_suffix(b"\n").unwrap_or(inhalt);
    ((1..INHALT_MAX).contains(&zeile.len()) && zeile.iter().all(|c| (0x21..=0x7e).contains(c)))
        .then_some(zeile)
}

/// Reads the key file at `pfad` for the user `eigene_uid`; `None` for every fault (the measurement then stays without a
/// key, so "nicht geprueft"). Without Unix there is no key file of this form. One function with a `cfg` in its body, so
/// the function a test of a Unix build runs is the one a mutation changes.
pub(crate) fn lesen(pfad: &Path, eigene_uid: u32) -> Option<Geheim> {
    #[cfg(not(unix))]
    let k = {
        let _ = (pfad, eigene_uid);
        None
    };
    #[cfg(unix)]
    let k = lesen_unix(pfad, eigene_uid);
    k
}

/// [`lesen`] under Unix.
#[cfg(unix)]
fn lesen_unix(pfad: &Path, eigene_uid: u32) -> Option<Geheim> {
    use std::io::Read;
    use std::os::unix::fs::MetadataExt;

    use rustix::fs::{Mode, OFlags};

    // read only; a link is refused; a FIFO does not block
    let flags = OFlags::RDONLY
        .union(OFlags::NOFOLLOW)
        .union(OFlags::CLOEXEC)
        .union(OFlags::NONBLOCK);
    let mut datei = std::fs::File::from(rustix::fs::open(pfad, flags, Mode::empty()).ok()?);
    let meta = datei.metadata().ok()?;
    if !datei_ok(meta.is_file(), meta.uid(), meta.mode(), eigene_uid) {
        return None;
    }
    // a fixed buffer one byte above the limit: nothing grows, so no copy is left behind; a read into the full buffer
    // gives 0 and ends the loop
    let mut puffer = [0_u8; INHALT_MAX + 1];
    let mut n = 0;
    let gelesen = loop {
        match datei.read(&mut puffer[n..]) {
            Ok(0) => break true,
            Ok(k) => n += k,
            Err(_) => break false,
        }
    };
    let schluessel = form(&puffer[..n]).filter(|_| gelesen).map(|k| {
        let mut g = Geheim::mit_kapazitaet(k.len());
        g.anhaengen(k);
        g
    });
    loeschen(&mut puffer);
    schluessel
}

#[cfg(test)]
mod tests {
    use super::*;

    fn geloescht() -> usize {
        GELOESCHT.with(std::cell::Cell::get)
    }

    #[test]
    fn every_buffer_of_a_key_is_zeroed() {
        let mut b = b"MARKE7q2x9w4".to_vec();
        loeschen(&mut b);
        assert_eq!(b, vec![0; 12]);
        let vorher = geloescht();
        let mut g = Geheim::mit_kapazitaet(5);
        g.anhaengen(b"MAR");
        g.anhaengen(b"KE");
        assert_eq!(g.bytes(), b"MARKE");
        drop(g);
        assert_eq!(geloescht(), vorher + 1);
    }

    #[test]
    fn the_form_of_the_key_is_the_one_of_the_model_path() {
        assert_eq!(form(b"a\n"), Some(&b"a"[..]));
        assert_eq!(form(b"a"), Some(&b"a"[..]));
        assert_eq!(form(b"!~"), Some(&b"!~"[..]));
        for schlecht in [
            &b""[..],
            b"\n",
            b"a\n\n",
            b"a b",
            b"a\x7f",
            b"a\r\n",
            b"a\x20",
            b"\x21\x00",
        ] {
            assert_eq!(form(schlecht), None, "{schlecht:?}");
        }
        let lang = vec![b'a'; 4096];
        assert_eq!(form(&lang), Some(&lang[..]));
        let mut mit_lf = lang.clone();
        mit_lf.push(b'\n');
        assert_eq!(form(&mit_lf), Some(&lang[..]));
        assert_eq!(form(&[b'a'; 4097]), None);
        mit_lf.push(b'\n');
        assert_eq!(form(&mit_lf), None);
    }

    #[test]
    fn only_an_own_regular_file_with_0600() {
        assert!(datei_ok(true, 7, 0o100_600, 7));
        assert!(!datei_ok(false, 7, 0o600, 7));
        assert!(!datei_ok(true, 8, 0o600, 7));
        assert!(!datei_ok(true, 7, 0o640, 7));
        assert!(!datei_ok(true, 7, 0o400, 7));
        assert!(!datei_ok(true, 7, 0o4600, 7));
        assert!(!datei_ok(true, 7, 0o1600, 7));
        assert!(!datei_ok(true, 7, 0o700, 7));
    }

    #[cfg(unix)]
    #[test]
    fn the_file_is_read_with_the_rule_and_its_buffer_is_zeroed() {
        use std::os::unix::fs::PermissionsExt;
        let p =
            std::env::temp_dir().join(format!("modellwahl-schluessel-unit-{}", std::process::id()));
        let uid = rustix::process::geteuid().as_raw();
        let schreiben = |inhalt: &[u8], modus: u32| {
            std::fs::write(&p, inhalt).expect("write");
            std::fs::set_permissions(&p, std::fs::Permissions::from_mode(modus)).expect("mode");
        };
        schreiben(b"MARKE7q2x9w4\n", 0o600);
        let vorher = geloescht();
        let k = lesen(&p, uid).expect("key");
        assert_eq!(k.bytes(), b"MARKE7q2x9w4");
        // the read buffer was zeroed; the key on its drop
        assert_eq!(geloescht(), vorher + 1);
        drop(k);
        assert_eq!(geloescht(), vorher + 2);
        // the longest key and one byte more
        let mut inhalt = vec![b'a'; 4096];
        inhalt.push(b'\n');
        schreiben(&inhalt, 0o600);
        assert_eq!(lesen(&p, uid).map(|k| k.bytes().len()), Some(4096));
        inhalt.push(b'b');
        schreiben(&inhalt, 0o600);
        let vorher = geloescht();
        assert!(lesen(&p, uid).is_none());
        assert_eq!(
            geloescht(),
            vorher + 1,
            "the buffer of a refused file is zeroed too"
        );
        schreiben(b"MARKE7q2x9w4", 0o640);
        assert!(lesen(&p, uid).is_none());
        schreiben(b"MARKE7q2x9w4", 0o600);
        assert!(lesen(&p, uid + 1).is_none());
        let _ = std::fs::remove_file(&p);
        assert!(lesen(&p, uid).is_none());
    }
}
