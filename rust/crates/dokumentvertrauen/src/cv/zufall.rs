//! Nachbildung von `random.Random` aus CPython 3.14: Mersenne Twister MT19937, `seed`, `random`,
//! `getrandbits`, `randrange`, `choice`, `choices`, `shuffle` und `sample` mit derselben Ziehfolge.
//!
//! Quellen sind `Modules/_randommodule.c` (`init_by_array`, `genrand_uint32`, `random`, `getrandbits`) und
//! `Lib/random.py` (`_randbelow_with_getrandbits`, `randrange`, `shuffle`, `sample`, `choices`). Ein gleicher
//! Seed in einem anderen Zufallszahlengenerator genügt für die Bitgleichheit nicht, die Ziehfolge muss gleich sein.

use std::collections::HashSet;
use std::hint::black_box;

use crate::vertrag::{Ergebnis, Fehler};

const N: usize = 624;
const M: usize = 397;
const MATRIX_A: u32 = 0x9908_b0df;
const OBEN: u32 = 0x8000_0000;
const UNTEN: u32 = 0x7fff_ffff;

/// Zustand eines `random.Random`.
#[derive(Clone)]
pub struct Zufall {
    mt: Box<[u32; N]>,
    index: usize,
}

impl Zufall {
    fn init_genrand(start: u32) -> Self {
        let mut mt = Box::new([0_u32; N]);
        mt[0] = start;
        for i in 1..N {
            let vorher = mt[i - 1] ^ (mt[i - 1] >> 30);
            mt[i] = 1_812_433_253_u32
                .wrapping_mul(vorher)
                .wrapping_add(i as u32);
        }
        Self { mt, index: N }
    }

    fn aus_schluessel(schluessel: &[u32]) -> Self {
        let mut z = Self::init_genrand(19_650_218);
        let (mut i, mut j) = (1_usize, 0_usize);
        for _ in 0..N.max(schluessel.len()) {
            let vorher = z.mt[i - 1];
            z.mt[i] = (z.mt[i] ^ (vorher ^ (vorher >> 30)).wrapping_mul(1_664_525))
                .wrapping_add(schluessel[j])
                .wrapping_add(j as u32);
            i += 1;
            j += 1;
            if i >= N {
                z.mt[0] = z.mt[N - 1];
                i = 1;
            }
            if j >= schluessel.len() {
                j = 0;
            }
        }
        for _ in 0..N - 1 {
            let vorher = z.mt[i - 1];
            z.mt[i] = (z.mt[i] ^ (vorher ^ (vorher >> 30)).wrapping_mul(1_566_083_941))
                .wrapping_sub(i as u32);
            i += 1;
            if i >= N {
                z.mt[0] = z.mt[N - 1];
                i = 1;
            }
        }
        z.mt[0] = 0x8000_0000;
        z
    }

    /// `random.Random(betrag)` für die ganze Zahl mit dem Betrag `betrag_le` (Bytes, niedrigstes zuerst).
    pub fn aus_betrag_le(betrag_le: &[u8]) -> Self {
        let genutzt = betrag_le.iter().rposition(|b| *b != 0).map_or(0, |p| p + 1);
        let mut schluessel = vec![0_u32; genutzt.div_ceil(4).max(1)];
        for (i, byte) in betrag_le[..genutzt].iter().enumerate() {
            schluessel[i / 4] |= u32::from(*byte) << (8 * (i % 4));
        }
        Self::aus_schluessel(&schluessel)
    }

    /// `random.Random(seed)` für ein `int`; CPython nutzt den Betrag.
    pub fn aus_int(seed: i64) -> Self {
        Self::aus_betrag_le(&seed.unsigned_abs().to_le_bytes())
    }

    /// `random.Random(seed)` für `bytes` und `bytearray`: Version 2 hängt den SHA-512 an und liest alles als
    /// große ganze Zahl (Big Endian).
    pub fn aus_bytes(seed: &[u8]) -> Self {
        let mut alle = seed.to_vec();
        alle.extend_from_slice(&crate::python::sha512::sha512(&[seed]));
        alle.reverse();
        Self::aus_betrag_le(&alle)
    }

    /// `random.Random(seed)` für ein `str` (UTF-8, dann wie `bytes`).
    pub fn aus_text(seed: &str) -> Self {
        Self::aus_bytes(seed.as_bytes())
    }

    fn neu_mischen(&mut self) {
        let mag = |y: u32| if y & 1 == 0 { 0 } else { MATRIX_A };
        let mt = &mut self.mt;
        for kk in 0..N - M {
            let y = (mt[kk] & OBEN) | (mt[kk + 1] & UNTEN);
            mt[kk] = mt[kk + M] ^ (y >> 1) ^ mag(y);
        }
        for kk in N - M..N - 1 {
            let y = (mt[kk] & OBEN) | (mt[kk + 1] & UNTEN);
            mt[kk] = mt[kk - (N - M)] ^ (y >> 1) ^ mag(y);
        }
        let y = (mt[N - 1] & OBEN) | (mt[0] & UNTEN);
        mt[N - 1] = mt[M - 1] ^ (y >> 1) ^ mag(y);
        self.index = 0;
    }

    /// `genrand_uint32`: das nächste 32-Bit-Wort.
    pub fn wort(&mut self) -> u32 {
        if self.index >= N {
            self.neu_mischen();
        }
        let mut y = self.mt[self.index];
        self.index += 1;
        y ^= y >> 11;
        y ^= (y << 7) & 0x9d2c_5680;
        y ^= (y << 15) & 0xefc6_0000;
        y ^ (y >> 18)
    }

    /// `random.random()`: 53 Bit aus zwei Wörtern.
    pub fn zufallszahl(&mut self) -> f64 {
        let a = f64::from(self.wort() >> 5);
        let b = f64::from(self.wort() >> 6);
        (a * 67_108_864.0 + b) * (1.0 / 9_007_199_254_740_992.0)
    }

    /// `getrandbits(k)` für `k <= 128`.
    pub fn getrandbits(&mut self, k: u32) -> Ergebnis<u128> {
        if k > 128 {
            return Err(Fehler::neu("getrandbits: k über 128 Bit nicht abgebildet"));
        }
        if k == 0 {
            return Ok(0);
        }
        if k <= 32 {
            return Ok(u128::from(self.wort() >> (32 - k)));
        }
        let mut aus = 0_u128;
        let mut rest = k;
        for i in 0..(k - 1) / 32 + 1 {
            let mut r = self.wort();
            if rest < 32 {
                r >>= 32 - rest;
            }
            aus |= u128::from(r) << (32 * i);
            rest = rest.saturating_sub(32);
        }
        Ok(aus)
    }

    fn unter(&mut self, n: u128) -> u128 {
        let k = 128 - n.leading_zeros();
        loop {
            let r = self.getrandbits(k).unwrap_or(0);
            if r < n {
                return r;
            }
        }
    }

    /// `_randbelow(n)` für `n >= 1` als Index; Aufrufer garantieren `n >= 1`.
    pub fn unter_usize(&mut self, n: usize) -> usize {
        self.unter(n as u128) as usize
    }

    /// `_randbelow(n)`: eine Zahl aus `[0, n)`; Python käme für `n = 0` nicht zurück.
    pub fn randbelow(&mut self, n: u128) -> Ergebnis<u128> {
        if n == 0 {
            return Err(Fehler::neu("randbelow: n muss positiv sein"));
        }
        Ok(self.unter(n))
    }

    /// `randrange(start, stop, step)`; `stop = None` heißt `randrange(start)` (dann ist nur `step == 1` erlaubt).
    pub fn randrange(&mut self, start: i128, stop: Option<i128>, step: i128) -> Ergebnis<i128> {
        let Some(stop) = stop else {
            if step != 1 {
                return Err(Fehler::neu("randrange: stop fehlt"));
            }
            if start > 0 {
                return Ok(self.unter(start as u128) as i128);
            }
            return Err(Fehler::neu("randrange: leerer Bereich"));
        };
        let breite = stop
            .checked_sub(start)
            .ok_or_else(|| Fehler::neu("randrange: Überlauf"))?;
        if step == 1 {
            if breite > 0 {
                return Ok(start + self.unter(breite as u128) as i128);
            }
            return Err(Fehler::neu("randrange: leerer Bereich"));
        }
        let anzahl = match step.cmp(&0) {
            std::cmp::Ordering::Greater => floor_div(breite + step - 1, step),
            std::cmp::Ordering::Less => floor_div(breite + step + 1, step),
            std::cmp::Ordering::Equal => return Err(Fehler::neu("randrange: Schritt 0")),
        };
        if anzahl <= 0 {
            return Err(Fehler::neu("randrange: leerer Bereich"));
        }
        let zug = self.unter(anzahl as u128) as i128;
        step.checked_mul(zug)
            .and_then(|s| start.checked_add(s))
            .ok_or_else(|| Fehler::neu("randrange: Überlauf"))
    }

    /// `choice(seq)`: der Index des gezogenen Elements.
    pub fn choice(&mut self, laenge: usize) -> Ergebnis<usize> {
        if laenge == 0 {
            return Err(Fehler::neu("choice: leere Folge"));
        }
        Ok(self.unter(laenge as u128) as usize)
    }

    /// `choices(population, k=k)` ohne Gewichte: die Indizes `floor(random() * n)`.
    pub fn choices(&mut self, n: usize, k: usize) -> Ergebnis<Vec<usize>> {
        let n_float = n as f64;
        let mut aus = Vec::with_capacity(k);
        for _ in 0..k {
            let index = (self.zufallszahl() * n_float).floor() as usize;
            if index >= n {
                return Err(Fehler::neu("choices: Index außerhalb der Population"));
            }
            aus.push(index);
        }
        Ok(aus)
    }

    /// `choices(population, cum_weights=kumuliert, k=k)`: die Indizes über `bisect` auf den Summen.
    pub fn choices_gewichtet(&mut self, kumuliert: &[f64], k: usize) -> Ergebnis<Vec<usize>> {
        let Some(letzte) = kumuliert.last() else {
            return Err(Fehler::neu("choices: keine Gewichte"));
        };
        let gesamt = letzte + 0.0;
        if gesamt <= 0.0 || !gesamt.is_finite() {
            return Err(Fehler::neu("choices: Summe der Gewichte ungültig"));
        }
        let hi = kumuliert.len() - 1;
        Ok((0..k)
            .map(|_| {
                let x = self.zufallszahl() * gesamt;
                let (mut lo, mut hi) = (0, hi);
                while lo < hi {
                    let mitte = (lo + hi) / 2;
                    if x < kumuliert[mitte] {
                        hi = mitte;
                    } else {
                        lo = mitte + 1;
                    }
                }
                lo
            })
            .collect())
    }

    /// `shuffle(x)`: Fisher-Yates von hinten wie in CPython.
    pub fn shuffle<T>(&mut self, x: &mut [T]) {
        for i in (1..x.len()).rev() {
            let j = self.unter(i as u128 + 1) as usize;
            x.swap(i, j);
        }
    }

    /// `sample(population, k)`: Pool-Verfahren für kleine Populationen, sonst Auswahlmenge.
    pub fn sample<T: Clone>(&mut self, population: &[T], k: usize) -> Ergebnis<Vec<T>> {
        let n = population.len();
        if k > n {
            return Err(Fehler::neu("sample: Stichprobe größer als die Population"));
        }
        let mut setgroesse: usize = 21;
        if k > 5 {
            let exponent = (black_box((k * 3) as f64).ln() / black_box(4.0_f64).ln()).ceil();
            setgroesse += 4_usize
                .checked_pow(exponent as u32)
                .ok_or_else(|| Fehler::neu("sample: Überlauf"))?;
        }
        let mut aus = Vec::with_capacity(k);
        if n <= setgroesse {
            let mut pool = population.to_vec();
            for i in 0..k {
                let j = self.unter((n - i) as u128) as usize;
                aus.push(pool[j].clone());
                pool[j] = pool[n - i - 1].clone();
            }
        } else {
            let mut gewaehlt = HashSet::with_capacity(k);
            for _ in 0..k {
                let mut j = self.unter(n as u128) as usize;
                while gewaehlt.contains(&j) {
                    j = self.unter(n as u128) as usize;
                }
                gewaehlt.insert(j);
                aus.push(population[j].clone());
            }
        }
        Ok(aus)
    }
}

/// Ganzzahldivision wie Pythons `//` (Abrunden).
fn floor_div(a: i128, b: i128) -> i128 {
    let q = a / b;
    if a % b != 0 && ((a < 0) != (b < 0)) {
        q - 1
    } else {
        q
    }
}

/// `itertools.accumulate(gewichte)` über Floats (einfache Addition).
pub fn kumuliere(gewichte: &[f64]) -> Vec<f64> {
    let mut summe = 0.0;
    gewichte
        .iter()
        .enumerate()
        .map(|(i, g)| {
            summe = if i == 0 { *g } else { summe + g };
            summe
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn zahlen_folgen_cpython() {
        let mut z = Zufall::aus_int(1);
        assert_eq!(z.zufallszahl(), 0.134_364_244_112_401_22);
        assert_eq!(z.getrandbits(32).unwrap(), 3_639_700_191);
        assert_eq!(z.getrandbits(40).unwrap(), 840_964_324_912);
        assert_eq!(z.getrandbits(64).unwrap(), 4_705_193_143_269_049_553);
        let mut z = Zufall::aus_int(0);
        assert_eq!(z.getrandbits(32).unwrap(), 3_626_764_237);
        assert_eq!(z.zufallszahl(), 0.385_245_306_476_610_8);
        assert_eq!(
            Zufall::aus_int((1 << 40) + 3).getrandbits(32).unwrap(),
            943_978_446
        );
        assert_eq!(Zufall::aus_int(-7).getrandbits(32).unwrap(), 1_390_851_128);
        assert_eq!(
            Zufall::aus_text("abc").getrandbits(32).unwrap(),
            3_315_820_543
        );
    }

    #[test]
    fn randrange_shuffle_sample_und_choices_folgen_cpython() {
        let mut z = Zufall::aus_int(20_261_125);
        let zuege: Vec<i128> = (0..5).map(|_| z.randrange(587, None, 1).unwrap()).collect();
        assert_eq!(zuege, [9, 322, 463, 574, 250]);
        let mut x: Vec<usize> = (0..10).collect();
        Zufall::aus_int(20_261_124).shuffle(&mut x);
        assert_eq!(x, [9, 7, 4, 3, 1, 6, 5, 8, 0, 2]);
        let mut z = Zufall::aus_int(5);
        let klein: Vec<usize> = (0..10).collect();
        let gross: Vec<usize> = (0..100).collect();
        assert_eq!(z.sample(&klein, 4).unwrap(), [9, 4, 5, 6]);
        assert_eq!(z.sample(&gross, 30).unwrap()[..6], [88, 94, 83, 67, 3, 59]);
        assert_eq!(z.choices(7, 5).unwrap(), [0, 6, 0, 5, 6]);
        let summen = kumuliere(&[1.5, 0.5, 2.0]);
        assert_eq!(z.choices_gewichtet(&summen, 6).unwrap(), [0, 0, 0, 0, 2, 2]);
    }

    #[test]
    fn ungueltige_aufrufe_scheitern() {
        let mut z = Zufall::aus_int(3);
        assert!(z.randbelow(0).is_err());
        assert!(z.randrange(0, None, 1).is_err());
        assert!(z.randrange(3, Some(3), 1).is_err());
        assert!(z.randrange(0, Some(5), 0).is_err());
        assert!(z.randrange(0, None, 2).is_err());
        assert!(z.choice(0).is_err());
        assert!(z.sample(&[1, 2], 3).is_err());
        assert!(z.choices_gewichtet(&[0.0, 0.0], 1).is_err());
        assert_eq!(z.randrange(10, Some(0), -3).unwrap() % 3, 1);
    }
}
