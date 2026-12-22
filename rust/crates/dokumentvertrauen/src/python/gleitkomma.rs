//! Gleitkomma-Verhalten von CPython: `sum`, `x ** 2`, `round(x, n)`, `repr(float)`, `math.exp`,
//! `math.log`, `math.sqrt`, `max`/`min` und die Divisionsfehler.
//!
//! `exp`, `log` und `sqrt` rufen die libm des Rechners auf, dieselbe wie CPython. Gleiche Bits gelten
//! daher nur, solange beide dieselbe libm nutzen; die Differentialtests in `evaluation/rust_pruefstand`
//! und der Selbsttest in `v25_ml.py` prüfen das.

use std::fmt::Write;
use std::hint::black_box;

/// Wie `sum()` über Floats: CPython ab 3.12 summiert kompensiert (Neumaier) und nicht naiv.
pub fn summe(werte: impl IntoIterator<Item = f64>) -> f64 {
    let mut ergebnis = 0.0_f64;
    let mut ausgleich = 0.0_f64;
    for x in werte {
        let t = ergebnis + x;
        if ergebnis.abs() >= x.abs() {
            ausgleich += (ergebnis - t) + x;
        } else {
            ausgleich += (x - t) + ergebnis;
        }
        ergebnis = t;
    }
    if ausgleich != 0.0 && ausgleich.is_finite() {
        ergebnis += ausgleich;
    }
    ergebnis
}

/// Wie `x ** 2` in Python: libm-`pow`, nicht `x * x` (`black_box` verhindert LLVMs Ersetzung).
pub fn quadrat(x: f64) -> f64 {
    x.abs().powf(black_box(2.0))
}

/// Wie `x ** 2` in Python, samt `OverflowError`: ein endliches `x` mit unendlichem Quadrat gibt `None`.
pub fn quadrat_geprueft(x: f64) -> Option<f64> {
    let q = quadrat(x);
    if q.is_infinite() && x.is_finite() {
        None
    } else {
        Some(q)
    }
}

/// Wie `math.exp(x)` für Werte ohne Überlauf (Python wirft dort `OverflowError`): libm-`exp`.
pub fn exp(x: f64) -> f64 {
    x.exp()
}

/// Wie `math.log(x)`: libm-`log` für `x > 0`; für `x <= 0` wirft Python `ValueError` (hier `None`).
pub fn log(x: f64) -> Option<f64> {
    if x.is_nan() {
        Some(x)
    } else if x > 0.0 {
        Some(x.ln())
    } else {
        None
    }
}

/// Wie `math.sqrt(x)`: für `x < 0` wirft Python `ValueError` (hier `None`).
pub fn wurzel(x: f64) -> Option<f64> {
    if x < 0.0 { None } else { Some(x.sqrt()) }
}

/// Wie `max(a, b)` in Python: `b` ersetzt `a` nur, wenn `b > a` (bei NaN bleibt `a`).
pub fn max2(a: f64, b: f64) -> f64 {
    if b > a { b } else { a }
}

/// Wie `min(a, b)` in Python: `b` ersetzt `a` nur, wenn `b < a` (bei NaN bleibt `a`).
pub fn min2(a: f64, b: f64) -> f64 {
    if b < a { b } else { a }
}

/// Wie `max(werte)` in Python; `None` für eine leere Folge.
pub fn maximum(werte: &[f64]) -> Option<f64> {
    let (erster, rest) = werte.split_first()?;
    Some(rest.iter().fold(*erster, |m, &x| max2(m, x)))
}

/// Wie `a / b` in Python: Teilen durch 0.0 wirft `ZeroDivisionError` (hier `None`).
pub fn teile(a: f64, b: f64) -> Option<f64> {
    if b == 0.0 { None } else { Some(a / b) }
}

/// Wie `round(x, stellen)`: dezimal korrekt gerundet (Gleichstand zur geraden Ziffer).
pub fn runde(x: f64, stellen: usize) -> f64 {
    if !x.is_finite() {
        return x;
    }
    format!("{x:.stellen$}").parse().unwrap_or(x)
}

/// Wie `repr(x)` in Python (kürzeste Darstellung, Exponent ab 1e16 und unter 1e-4).
pub fn darstellung(x: f64) -> String {
    if x.is_nan() {
        return "nan".to_owned();
    }
    if x.is_infinite() {
        return if x > 0.0 { "inf" } else { "-inf" }.to_owned();
    }
    let kurz = format!("{x:e}");
    let (mantisse, exponent) = kurz.split_once('e').unwrap_or((&kurz, "0"));
    let exponent: i32 = exponent.parse().unwrap_or(0);
    let (vorzeichen, mantisse) = match mantisse.strip_prefix('-') {
        Some(rest) => ("-", rest),
        None => ("", mantisse),
    };
    let ziffern: String = mantisse.chars().filter(|c| *c != '.').collect();
    let komma = exponent + 1;
    let mut aus = String::from(vorzeichen);
    if (-3..=16).contains(&komma) {
        if komma <= 0 {
            aus.push_str("0.");
            aus.extend(std::iter::repeat_n('0', komma.unsigned_abs() as usize));
            aus.push_str(&ziffern);
        } else if (komma as usize) >= ziffern.len() {
            aus.push_str(&ziffern);
            aus.extend(std::iter::repeat_n('0', komma as usize - ziffern.len()));
            aus.push_str(".0");
        } else {
            aus.push_str(&ziffern[..komma as usize]);
            aus.push('.');
            aus.push_str(&ziffern[komma as usize..]);
        }
    } else {
        aus.push_str(&ziffern[..1]);
        if ziffern.len() > 1 {
            aus.push('.');
            aus.push_str(&ziffern[1..]);
        }
        let _ = write!(
            aus,
            "e{}{:02}",
            if exponent < 0 { '-' } else { '+' },
            exponent.abs()
        );
    }
    aus
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn summe_ist_kompensiert() {
        assert_eq!(summe([0.1, 0.2, 0.3]), 0.6);
        assert_eq!(0.1 + 0.2 + 0.3, 0.6000000000000001);
        assert_eq!(summe([1e100, 1.0, -1e100]), 1.0);
        assert_eq!(summe(std::iter::empty()), 0.0);
    }

    #[test]
    fn darstellung_folgt_python() {
        for (x, soll) in [
            (0.0, "0.0"),
            (-0.0, "-0.0"),
            (1.0, "1.0"),
            (4.5, "4.5"),
            (0.0001, "0.0001"),
            (0.00001, "1e-05"),
            (1.5e-7, "1.5e-07"),
            (1e15, "1000000000000000.0"),
            (1e16, "1e+16"),
            (1.2345e20, "1.2345e+20"),
            (123456.789, "123456.789"),
            (1e-100, "1e-100"),
            (f64::NAN, "nan"),
        ] {
            assert_eq!(darstellung(x), soll, "{x:e}");
        }
    }

    #[test]
    fn runden_geht_zur_geraden_ziffer() {
        assert_eq!(runde(0.0078125, 6), 0.007812);
        assert_eq!(runde(0.0234375, 6), 0.023438);
        assert_eq!(runde(2.5, 0), 2.0);
        assert!(runde(-1e-9, 6).is_sign_negative());
        assert_eq!(runde(4.5671234, 6), 4.567123);
    }

    #[test]
    fn max_und_min_folgen_python_auch_mit_nan() {
        assert_eq!(max2(1.0, f64::NAN), 1.0);
        assert!(max2(f64::NAN, 1.0).is_nan());
        assert_eq!(min2(8.0, f64::NAN), 8.0);
        assert!(max2(-0.0, 0.0).is_sign_negative());
        assert_eq!(maximum(&[1.0, f64::NAN, 5.0]), Some(5.0));
        assert!(maximum(&[f64::NAN, 5.0]).is_some_and(f64::is_nan));
        assert_eq!(maximum(&[]), None);
    }

    #[test]
    fn fehlerfaelle_von_python_werden_erkannt() {
        assert_eq!(quadrat_geprueft(3.0), Some(9.0));
        assert_eq!(quadrat_geprueft(1e200), None);
        assert_eq!(quadrat_geprueft(f64::INFINITY), Some(f64::INFINITY));
        assert_eq!(quadrat_geprueft(1e-200), Some(0.0));
        assert_eq!((log(0.0), log(-1.0), wurzel(-1.0)), (None, None, None));
        assert_eq!(teile(1.0, 0.0), None);
        assert_eq!(exp(0.0), 1.0);
        assert_eq!(log(1.0), Some(0.0));
    }
}
