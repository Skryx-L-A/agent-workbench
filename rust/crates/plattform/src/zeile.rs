//! Stage 1: one line of at most [`GRENZE`] bytes before its LF, and nothing after the LF.

use crate::antwort::Code;

/// The most bytes of a line before its LF (stage 1: more is `dienst.zu_gross`).
pub const GRENZE: usize = 4096;

/// What the bytes received so far give.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Zeile<'a> {
    /// One line, without its LF.
    Ganz(&'a [u8]),
    /// No LF yet, and not too long.
    Unvollstaendig,
    /// `dienst.zu_gross` (stage 1), or `dienst.json_ungueltig` (stage 2) for bytes after the LF.
    Fehler(Code),
}

/// Reads the line from the complete bytes of a connection.
///
/// More than [`GRENZE`] bytes before the LF, or without a LF, is `dienst.zu_gross`: the service does not wait for the LF
/// of a line that is too long already. Bytes after the LF are text after the object (stage 2).
#[must_use]
pub fn zeile(roh: &[u8]) -> Zeile<'_> {
    match roh.iter().position(|b| *b == b'\n') {
        Some(i) if i > GRENZE => Zeile::Fehler(Code::ZuGross),
        Some(i) if i + 1 != roh.len() => Zeile::Fehler(Code::JsonUngueltig),
        Some(i) => Zeile::Ganz(&roh[..i]),
        None if roh.len() > GRENZE => Zeile::Fehler(Code::ZuGross),
        None => Zeile::Unvollstaendig,
    }
}

/// The reader of one connection: it collects pieces until the line is complete or too long.
///
/// It holds at most [`GRENZE`] bytes plus one piece. After [`Stand::Fertig`] or [`Stand::Fehler`] the connection is done; the
/// service answers once and closes it.
#[derive(Debug)]
pub struct Leser {
    puffer: Vec<u8>,
}

/// The state of a [`Leser`] after a piece.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Stand {
    /// No LF yet; read on (within the read limit of 3 s).
    Weiter,
    /// The line, without its LF.
    Fertig(Vec<u8>),
    /// The code to answer with.
    Fehler(Code),
}

impl Leser {
    /// A reader with nothing read.
    #[must_use]
    pub fn neu() -> Self {
        Self { puffer: Vec::new() }
    }

    /// Adds one piece of the connection.
    pub fn lesen(&mut self, stueck: &[u8]) -> Stand {
        self.puffer.extend_from_slice(stueck);
        match zeile(&self.puffer) {
            Zeile::Ganz(z) => Stand::Fertig(z.to_vec()),
            Zeile::Unvollstaendig => Stand::Weiter,
            Zeile::Fehler(code) => Stand::Fehler(code),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mit_lf(n: usize) -> Vec<u8> {
        let mut v = vec![b' '; n];
        v.push(b'\n');
        v
    }

    #[test]
    fn die_grenze_gilt_fuer_die_bytes_vor_dem_lf() {
        assert_eq!(zeile(&mit_lf(GRENZE)), Zeile::Ganz(&[b' '; GRENZE][..]));
        assert_eq!(zeile(&mit_lf(GRENZE + 1)), Zeile::Fehler(Code::ZuGross));
    }

    #[test]
    fn ohne_lf_wartet_der_leser_bis_zur_grenze() {
        assert_eq!(zeile(&[b' '; GRENZE]), Zeile::Unvollstaendig);
        assert_eq!(zeile(&[b' '; GRENZE + 1]), Zeile::Fehler(Code::ZuGross));
        assert_eq!(zeile(b""), Zeile::Unvollstaendig);
    }

    #[test]
    fn nach_dem_lf_steht_nichts() {
        assert_eq!(zeile(b"{}\n"), Zeile::Ganz(b"{}"));
        assert_eq!(zeile(b"{}\n "), Zeile::Fehler(Code::JsonUngueltig));
        assert_eq!(zeile(b"{}\n\n"), Zeile::Fehler(Code::JsonUngueltig));
        assert_eq!(zeile(b"\n"), Zeile::Ganz(b""));
    }

    #[test]
    fn eine_zu_lange_zeile_mit_spaeterem_lf_bleibt_zu_gross() {
        let mut v = mit_lf(GRENZE + 1);
        v.extend_from_slice(b"x");
        assert_eq!(zeile(&v), Zeile::Fehler(Code::ZuGross));
    }

    #[test]
    fn der_leser_sammelt_stuecke() {
        let mut l = Leser::neu();
        assert_eq!(l.lesen(b"{\"op\""), Stand::Weiter);
        assert_eq!(l.lesen(b": 1}"), Stand::Weiter);
        assert_eq!(l.lesen(b"\n"), Stand::Fertig(b"{\"op\": 1}".to_vec()));
    }

    #[test]
    fn der_leser_bricht_an_der_grenze_ab_ohne_lf() {
        let mut l = Leser::neu();
        assert_eq!(l.lesen(&[b' '; GRENZE]), Stand::Weiter);
        assert_eq!(l.lesen(b" "), Stand::Fehler(Code::ZuGross));
    }

    #[test]
    fn der_leser_meldet_bytes_nach_dem_lf() {
        let mut l = Leser::neu();
        assert_eq!(l.lesen(b"{}\n{}"), Stand::Fehler(Code::JsonUngueltig));
    }
}
