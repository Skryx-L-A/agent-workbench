//! Datum aus ISO-8601-Text wie `schema.parse_datum` (`datetime.fromisoformat` von CPython 3.14).
//!
//! Gebildet ist die C-Fassung von CPython 3.14.4 (`_datetimemodule.c`) auf den UTF-8-Bytes des Textes, samt ihrer
//! Eigenheiten (etwa Reste zwischen Uhrzeit und Zeitzone, die sie überliest).

/// Zeitpunkt mit Zeitzone: Wanduhr-Datum für `d.date()` und Mikrosekunden seit der Epoche (UTC).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Datum {
    pub jahr: i32,
    pub monat: u32,
    pub tag: u32,
    pub utc_mikro: i128,
}

impl Datum {
    /// Wie `datetime.timestamp()` einer Zeit mit Zeitzone: exakt gerundeter Quotient aus Mikrosekunden.
    pub fn zeitstempel(&self) -> f64 {
        let negativ = self.utc_mikro < 0;
        let betrag = self.utc_mikro.unsigned_abs();
        let text = format!(
            "{}{}.{:06}",
            if negativ { "-" } else { "" },
            betrag / 1_000_000,
            betrag % 1_000_000
        );
        text.parse().unwrap_or(f64::NAN)
    }

    /// Wie `(spaeter - self).days` (abgerundet auf ganze Tage).
    pub fn tage_bis(&self, spaeter: &Datum) -> i128 {
        (spaeter.utc_mikro - self.utc_mikro).div_euclid(86_400_000_000)
    }
}

const TAG_MIKRO: i64 = 86_400_000_000;

fn schaltjahr(jahr: i32) -> bool {
    jahr % 4 == 0 && (jahr % 100 != 0 || jahr % 400 == 0)
}

fn tage_im_monat(jahr: i32, monat: i32) -> i32 {
    match monat {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        0 => 0,
        _ => 28 + i32::from(schaltjahr(jahr)),
    }
}

/// Tage vor dem 1. Januar des Jahres (proleptisch gregorianisch, 0001-01-01 hat die Ordnungszahl 1).
fn tage_vor_jahr(jahr: i32) -> i64 {
    let y = i64::from(jahr) - 1;
    y * 365 + y / 4 - y / 100 + y / 400
}

fn tage_vor_monat(jahr: i32, monat: i32) -> i64 {
    const KUMULIERT: [i64; 13] = [0, 0, 31, 59, 90, 120, 151, 181, 212, 243, 273, 304, 334];
    KUMULIERT[monat as usize] + i64::from(monat > 2 && schaltjahr(jahr))
}

fn ymd_zu_ordinal(jahr: i32, monat: i32, tag: i32) -> i64 {
    tage_vor_jahr(jahr) + tage_vor_monat(jahr, monat) + i64::from(tag)
}

fn ordinal_zu_ymd(ordinal: i64) -> (i32, i32, i32) {
    let mut jahr = (ordinal * 400 / 146_097) as i32 + 1;
    while tage_vor_jahr(jahr + 1) < ordinal {
        jahr += 1;
    }
    while tage_vor_jahr(jahr) >= ordinal {
        jahr -= 1;
    }
    let rest = ordinal - tage_vor_jahr(jahr);
    let mut monat = 1;
    while monat < 12 && tage_vor_monat(jahr, monat + 1) < rest {
        monat += 1;
    }
    (jahr, monat, (rest - tage_vor_monat(jahr, monat)) as i32)
}

/// Byte an der Stelle; hinter dem Ende liefert der C-Text das Endezeichen.
fn byte(b: &[u8], i: usize) -> u8 {
    b.get(i).copied().unwrap_or(0)
}

fn ist_ziffer(c: u8) -> bool {
    c.is_ascii_digit()
}

/// `parse_digits`: liest genau `n` Ziffern und rückt vor.
fn ziffern(b: &[u8], p: &mut usize, n: usize) -> Option<i32> {
    let mut wert = 0i32;
    for _ in 0..n {
        let c = byte(b, *p);
        *p += 1;
        if !ist_ziffer(c) {
            return None;
        }
        wert = wert * 10 + i32::from(c - b'0');
    }
    Some(wert)
}

/// `_find_isoformat_datetime_separator`: Byteposition des Trennzeichens (`None`: ungültig).
fn trennstelle(b: &[u8], len: usize) -> Option<usize> {
    if len == 7 {
        return Some(7);
    }
    if byte(b, 4) == b'-' {
        if byte(b, 5) == b'W' {
            if len < 8 {
                return None;
            }
            if len > 8 && byte(b, 8) == b'-' {
                if len == 9 {
                    return None;
                }
                if len > 10 && ist_ziffer(byte(b, 10)) {
                    return Some(8);
                }
                return Some(10);
            }
            return Some(8);
        }
        return Some(10);
    }
    if byte(b, 4) == b'W' {
        let mut i = 7;
        while i < len && ist_ziffer(byte(b, i)) {
            i += 1;
        }
        if i < 9 {
            return Some(i);
        }
        return Some(if i % 2 == 0 { 7 } else { 8 });
    }
    Some(8)
}

/// `iso_to_ymd`.
fn iso_zu_ymd(jahr: i32, woche: i32, tag: i32) -> Option<(i32, i32, i32)> {
    if !(1..=9999).contains(&jahr) {
        return None;
    }
    if woche <= 0 || woche >= 53 {
        let wochentag = (ymd_zu_ordinal(jahr, 1, 1) + 6) % 7;
        let lang = woche == 53 && (wochentag == 3 || (wochentag == 2 && schaltjahr(jahr)));
        if !lang {
            return None;
        }
    }
    if tag <= 0 || tag >= 8 {
        return None;
    }
    let erster = ymd_zu_ordinal(jahr, 1, 1);
    let wochentag = (erster + 6) % 7;
    let mut montag1 = erster - wochentag;
    if wochentag > 3 {
        montag1 += 7;
    }
    let ordinal = montag1 + i64::from(woche - 1) * 7 + i64::from(tag) - 1;
    if !(1..=3_652_059).contains(&ordinal) {
        return None;
    }
    Some(ordinal_zu_ymd(ordinal))
}

/// `parse_isoformat_date`: Jahr, Monat, Tag eines Datumsteils der Länge `len`.
fn datum_teil(b: &[u8], len: usize) -> Option<(i32, i32, i32)> {
    let mut p = 0;
    let jahr = ziffern(b, &mut p, 4)?;
    let mit_strich = byte(b, p) == b'-';
    if mit_strich {
        p += 1;
    }
    if byte(b, p) == b'W' {
        p += 1;
        let woche = ziffern(b, &mut p, 2)?;
        let tag = if p < len {
            if mit_strich {
                let c = byte(b, p);
                p += 1;
                if c != b'-' {
                    return None;
                }
            }
            ziffern(b, &mut p, 1)?
        } else {
            1
        };
        return iso_zu_ymd(jahr, woche, tag);
    }
    let monat = ziffern(b, &mut p, 2)?;
    if mit_strich {
        let c = byte(b, p);
        p += 1;
        if c != b'-' {
            return None;
        }
    }
    let tag = ziffern(b, &mut p, 2)?;
    Some((jahr, monat, tag))
}

/// `parse_hh_mm_ss_ff` über `b[von..ende]`: Rückgabecode (`false`: Rest vorhanden) und die Teile (h, m, s, µs).
fn zeit_teile(b: &[u8], von: usize, ende: usize) -> Option<(bool, [i32; 4])> {
    let mut p = von;
    let mut komp = [0i32; 4];
    let mut mit_doppelpunkt = true;
    let mut i = 0;
    while i < 3 {
        komp[i] = ziffern(b, &mut p, 2)?;
        let c = byte(b, p);
        p += 1;
        if i == 0 {
            mit_doppelpunkt = c == b':';
        }
        if p >= ende {
            return Some((c != 0, komp));
        } else if mit_doppelpunkt && c == b':' {
            if i == 2 {
                return None;
            }
            i += 1;
            continue;
        } else if c == b'.' || c == b',' {
            if i < 2 {
                return None;
            }
            break;
        } else if !mit_doppelpunkt {
            p -= 1;
        } else {
            return None;
        }
        i += 1;
    }
    let rest = ende.saturating_sub(p);
    let zu_lesen = rest.min(6);
    let mut mikro = ziffern(b, &mut p, zu_lesen)?;
    if zu_lesen < 6 {
        let faktor = [100_000, 10_000, 1000, 100, 10];
        mikro *= faktor.get(zu_lesen.wrapping_sub(1)).copied().unwrap_or(1);
    }
    komp[3] = mikro;
    while ist_ziffer(byte(b, p)) {
        p += 1;
    }
    Some((byte(b, p) != 0, komp))
}

/// `parse_isoformat_time`: Uhrzeit ab `von` bis zum Ende; liefert Teile und den Zonenversatz in Mikrosekunden.
fn zeit_mit_zone(b: &[u8], von: usize) -> Option<([i32; 4], i64)> {
    let ende = b.len();
    let mut zone = von;
    loop {
        if matches!(byte(b, zone), b'Z' | b'+' | b'-') {
            break;
        }
        zone += 1;
        if zone >= ende {
            break;
        }
    }
    let (rest, komp) = zeit_teile(b, von, zone)?;
    if zone == ende {
        return if rest { None } else { Some((komp, 0)) };
    }
    if byte(b, zone) == b'Z' {
        return (byte(b, zone + 1) == 0).then_some((komp, 0));
    }
    let vorzeichen: i64 = if byte(b, zone) == b'-' { -1 } else { 1 };
    let (tz_rest, tz) = zeit_teile(b, zone + 1, ende)?;
    if tz_rest {
        return None;
    }
    let sekunden =
        vorzeichen * (i64::from(tz[0]) * 3600 + i64::from(tz[1]) * 60 + i64::from(tz[2]));
    if sekunden == 0 {
        // Null Sekunden Versatz gelten als UTC, auch mit Mikrosekunden.
        return Some((komp, 0));
    }
    let versatz = sekunden * 1_000_000 + vorzeichen * i64::from(tz[3]);
    (versatz.abs() < TAG_MIKRO).then_some((komp, versatz))
}

/// `datetime.fromisoformat` auf den UTF-8-Bytes; `None` bei jedem Fehler.
fn von_iso(text: &str) -> Option<Datum> {
    let b = text.as_bytes();
    let len = b.len();
    if len < 7 {
        return None;
    }
    let sep = trennstelle(b, len)?;
    let (mut jahr, mut monat, mut tag) = datum_teil(b, sep)?;
    let (mut komp, versatz) = if len > sep {
        let c = b[sep];
        let breite = if c & 0x80 == 0 {
            1
        } else {
            match c & 0xf0 {
                0xe0 => 3,
                0xf0 => 4,
                _ => 2,
            }
        };
        zeit_mit_zone(b, sep + breite)?
    } else {
        ([0; 4], 0)
    };
    // 3.14.4 prüft hier nur die Obergrenzen; Monat 0 hat in der Tabelle von CPython 0 Tage.
    if komp[0] == 24 && (0..=12).contains(&monat) {
        let in_monat = tage_im_monat(jahr, monat);
        if tag <= in_monat {
            if komp[1] != 0 || komp[2] != 0 || komp[3] != 0 {
                return None;
            }
            komp[0] = 0;
            tag += 1;
            if tag > in_monat {
                tag = 1;
                monat += 1;
                if monat > 12 {
                    monat = 1;
                    jahr += 1;
                }
            }
        }
    }
    if !(1..=9999).contains(&jahr)
        || !(1..=12).contains(&monat)
        || tag < 1
        || tag > tage_im_monat(jahr, monat)
    {
        return None;
    }
    let [stunde, minute, sekunde, mikro] = komp;
    if !(0..=23).contains(&stunde) || !(0..=59).contains(&minute) || !(0..=59).contains(&sekunde) {
        return None;
    }
    let tage = ymd_zu_ordinal(jahr, monat, tag) - 719_163;
    let uhr = (i64::from(stunde) * 3600 + i64::from(minute) * 60 + i64::from(sekunde)) * 1_000_000
        + i64::from(mikro);
    let utc_mikro =
        i128::from(tage) * i128::from(TAG_MIKRO) + i128::from(uhr) - i128::from(versatz);
    Some(Datum {
        jahr,
        monat: monat as u32,
        tag: tag as u32,
        utc_mikro,
    })
}

/// Wie `schema.parse_datum`: ISO-8601 mit UTC als Ersatzzeitzone; bei ungültiger Eingabe `None`.
pub fn parse_datum(wert: &str) -> Option<Datum> {
    let text = crate::python::text::strip(wert).replace('Z', "+00:00");
    von_iso(&text)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn iso_formen_wie_python() {
        let d = parse_datum("2025-03-17").unwrap();
        assert_eq!((d.jahr, d.monat, d.tag), (2025, 3, 17));
        assert_eq!(d.zeitstempel(), 1_742_169_600.0);
        assert_eq!(parse_datum("2025-W01-1").unwrap().tag, 30);
        assert_eq!(parse_datum("2025-12-31T24:00").unwrap().jahr, 2026);
        assert_eq!(
            parse_datum("2025-01-01T10:00:00Z"),
            parse_datum("2025-01-01T11:00:00+01:00")
        );
        assert!(parse_datum("2025-01-01T").is_none());
        assert!(parse_datum("2025-02-30").is_none());
        assert!(parse_datum("").is_none());
    }
}
