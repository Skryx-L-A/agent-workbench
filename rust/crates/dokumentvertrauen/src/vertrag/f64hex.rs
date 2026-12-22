//! Fließkommazahlen als 16 hexadezimale Big-Endian-Ziffern (IEEE 754, mit Vorzeichen von Null).

use super::{Ergebnis, Fehler};

pub fn zu_hex(x: f64) -> String {
    format!("{:016x}", x.to_bits())
}

pub fn aus_hex(hex: &str) -> Ergebnis<f64> {
    if hex.len() != 16 || !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err(Fehler::neu(format!("Ungültiges f64-Hex: {hex}")));
    }
    u64::from_str_radix(hex, 16)
        .map(f64::from_bits)
        .map_err(|e| Fehler::neu(e.to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hin_und_zurueck_erhaelt_jedes_bitmuster() {
        for bits in [
            0u64,
            1 << 63,
            0x7ff8_0000_0000_0001,
            0x3ff0_0000_0000_0001,
            u64::MAX,
        ] {
            let hex = format!("{bits:016x}");
            assert_eq!(zu_hex(aus_hex(&hex).unwrap()), hex);
        }
        assert!(aus_hex("3ff").is_err() && aus_hex("zzzzzzzzzzzzzzzz").is_err());
    }
}
