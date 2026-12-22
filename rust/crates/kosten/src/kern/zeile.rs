//! Reading one line of the chain as a cost line (contract `kosten-auswertung`, sections 3.2 and 3.3).

use serde_json::Value;

use super::aufruf::Monat;

/// The highest amount of a line: 2^53 - 1.
pub const KOSTEN_MAX: u64 = 9_007_199_254_740_991;

/// A counted cost line.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Satz {
    /// The file of the line, without folder.
    pub datei: String,
    /// The line, counted from 1 inside the file.
    pub zeile: u64,
    /// The field `zeit`.
    pub zeit: String,
    /// The month of `zeit`.
    pub monat: Monat,
    /// True on the first 2xx line of a session.
    pub startlast: bool,
    /// The session; it is the worker.
    pub sitzung: String,
    /// The project, or `None`.
    pub projekt: Option<String>,
    /// The route.
    pub route: String,
    /// The amount, or `None` when the line carries none.
    pub kosten: Option<Betrag>,
    /// True when `token_ein` and `token_aus` are both whole numbers: the use is known. Only read to tell the two kinds
    /// of a missing amount apart (section 7a); a missing or wrong token field only means "not known", never an error.
    pub verbrauch: bool,
}

/// Why a counted line carries no amount (section 7a).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Luecke {
    /// The use is missing: a token field is absent or `null` (the target gave no `usage`, or the line is from the tunnel).
    Verbrauch,
    /// The use is known, but the price is missing: no price for route and model reached the line.
    Preis,
}

impl Satz {
    /// The gap of the line, or `None` when it carries an amount.
    #[must_use]
    pub fn luecke(&self) -> Option<Luecke> {
        match (&self.kosten, self.verbrauch) {
            (Some(_), _) => None,
            (None, false) => Some(Luecke::Verbrauch),
            (None, true) => Some(Luecke::Preis),
        }
    }
}

/// An amount of a line with its currency and unit.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Betrag {
    /// The amount in 10^-`einheit` of the currency.
    pub wert: u64,
    /// The currency, `^[A-Z]{3}$`.
    pub waehrung: String,
    /// The unit, 0 to 9.
    pub einheit: u32,
}

/// What a line is for the evaluation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Lesung {
    /// Not a counted line: another kind, another result or another version.
    Ignoriert,
    /// A counted kind, but its month lies outside the period.
    Ausserhalb,
    /// A counted line in the period.
    Satz(Box<Satz>),
    /// A counted kind whose field has the wrong form; the name of the first wrong field.
    Fehler(&'static str),
}

/// True for a key `^[a-z0-9][a-z0-9._-]{0,63}$` without the prefixes `ps_`, `ft_` and `eh_`.
#[must_use]
pub fn kennung_ok(text: &str) -> bool {
    let b = text.as_bytes();
    let Some((erstes, rest)) = b.split_first() else {
        return false;
    };
    b.len() <= 64
        && (erstes.is_ascii_lowercase() || erstes.is_ascii_digit())
        && rest.iter().all(|z| {
            z.is_ascii_lowercase() || z.is_ascii_digit() || matches!(z, b'.' | b'_' | b'-')
        })
        && !["ps_", "ft_", "eh_"].iter().any(|v| text.starts_with(v))
}

/// True for a currency `^[A-Z]{3}$`.
#[must_use]
pub fn waehrung_ok(text: &str) -> bool {
    text.len() == 3 && text.bytes().all(|z| z.is_ascii_uppercase())
}

/// The month of a time `JJJJ-MM-TTThh:mm:ss.mmmZ`; `None` when the text has another form.
#[must_use]
pub fn zeit_monat(zeit: &str) -> Option<Monat> {
    const MUSTER: &[u8; 24] = b"0000-00-00T00:00:00.000Z";
    let b = zeit.as_bytes();
    let form = b.len() == MUSTER.len()
        && b.iter().zip(MUSTER).all(|(z, m)| {
            if *m == b'0' {
                z.is_ascii_digit()
            } else {
                z == m
            }
        });
    if form { Monat::lesen(&zeit[..7]) } else { None }
}

/// A field that may be absent or `null`; `Some(None)` then, `Some(Some(v))` for any other value.
fn wahlweise<'a>(wert: &'a Value, feld: &str) -> Option<&'a Value> {
    wert.get(feld).filter(|v| !v.is_null())
}

/// A key field; absent or `null` is `Ok(None)`.
fn kennung(wert: &Value, feld: &'static str) -> Result<Option<String>, &'static str> {
    match wahlweise(wert, feld) {
        None => Ok(None),
        Some(Value::String(t)) if kennung_ok(t) => Ok(Some(t.clone())),
        Some(_) => Err(feld),
    }
}

/// The three cost fields: all set or all `None`.
fn betrag(wert: &Value) -> Result<Option<Betrag>, &'static str> {
    let kosten = match wahlweise(wert, "kosten") {
        None => None,
        Some(v) => Some(v.as_u64().filter(|k| *k <= KOSTEN_MAX).ok_or("kosten")?),
    };
    let waehrung = match wahlweise(wert, "waehrung") {
        None => None,
        Some(Value::String(t)) if waehrung_ok(t) => Some(t.clone()),
        Some(_) => return Err("waehrung"),
    };
    let einheit = match wahlweise(wert, "einheit") {
        None => None,
        Some(v) => Some(
            v.as_u64()
                .filter(|e| *e <= 9)
                .and_then(|e| u32::try_from(e).ok())
                .ok_or("einheit")?,
        ),
    };
    match (kosten, waehrung, einheit) {
        (None, None, None) => Ok(None),
        (Some(wert), Some(waehrung), Some(einheit)) => Ok(Some(Betrag {
            wert,
            waehrung,
            einheit,
        })),
        _ => Err("kosten"),
    }
}

/// True when the line is a counted kind: version 2, `modellweg.aufruf` or `modell.aufruf`, a result that reached the
/// target.
fn gezaehlt(wert: &Value) -> bool {
    let text = |feld: &str| wert.get(feld).and_then(Value::as_str);
    wert.get("fassung").and_then(Value::as_u64) == Some(2)
        && matches!(
            text("aktionsname"),
            Some("modellweg.aufruf" | "modell.aufruf")
        )
        && matches!(
            text("ergebnis"),
            Some("weitergereicht" | "ok" | "ohne_angabe")
        )
}

/// Reads one line. The fields are checked in the order `zeit`, `startlast`, `sitzung`, `projekt`, `route`, `kosten`,
/// `waehrung`, `einheit`; the coupling of the three cost fields counts as `kosten`.
#[must_use]
pub fn lesen(wert: &Value, datei: &str, zeile: u64, von: Monat, bis: Monat) -> Lesung {
    if !gezaehlt(wert) {
        return Lesung::Ignoriert;
    }
    let Some(zeit) = wert.get("zeit").and_then(Value::as_str) else {
        return Lesung::Fehler("zeit");
    };
    let Some(monat) = zeit_monat(zeit) else {
        return Lesung::Fehler("zeit");
    };
    if monat < von || monat > bis {
        return Lesung::Ausserhalb;
    }
    match satz(wert, datei, zeile, zeit, monat) {
        Ok(s) => Lesung::Satz(Box::new(s)),
        Err(feld) => Lesung::Fehler(feld),
    }
}

/// The fields after `zeit`.
fn satz(
    wert: &Value,
    datei: &str,
    zeile: u64,
    zeit: &str,
    monat: Monat,
) -> Result<Satz, &'static str> {
    let startlast = match wahlweise(wert, "startlast") {
        None => false,
        Some(v) => v.as_bool().ok_or("startlast")?,
    };
    let sitzung = kennung(wert, "sitzung")?.ok_or("sitzung")?;
    let projekt = kennung(wert, "projekt")?;
    let route = kennung(wert, "route")?.ok_or("route")?;
    let kosten = betrag(wert)?;
    let verbrauch = ["token_ein", "token_aus"]
        .iter()
        .all(|f| wert.get(*f).and_then(Value::as_u64).is_some());
    Ok(Satz {
        datei: datei.to_owned(),
        zeile,
        zeit: zeit.to_owned(),
        monat,
        startlast,
        sitzung,
        projekt,
        route,
        kosten,
        verbrauch,
    })
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::{Lesung, Luecke, Monat, kennung_ok, lesen, waehrung_ok, zeit_monat};

    #[test]
    fn kennungen() {
        assert!(kennung_ok("p-eins"));
        assert!(kennung_ok("0.a_b-c"));
        assert!(kennung_ok(&"a".repeat(64)));
        assert!(!kennung_ok(&"a".repeat(65)));
        assert!(!kennung_ok(""));
        assert!(!kennung_ok("-a"));
        assert!(!kennung_ok(".a"));
        assert!(!kennung_ok("_a"));
        assert!(!kennung_ok("aB"));
        assert!(!kennung_ok("a b"));
        assert!(!kennung_ok("a/b"));
        assert!(!kennung_ok("ps_1"));
        assert!(!kennung_ok("ft_1"));
        assert!(!kennung_ok("eh_1"));
        assert!(kennung_ok("ps-1"));
        assert!(kennung_ok("9"));
    }

    #[test]
    fn waehrungen() {
        assert!(waehrung_ok("EUR"));
        assert!(!waehrung_ok("EU"));
        assert!(!waehrung_ok("EURO"));
        assert!(!waehrung_ok("EuR"));
        assert!(!waehrung_ok("E1R"));
    }

    #[test]
    fn zeiten() {
        assert_eq!(
            zeit_monat("2026-12-01T00:00:01.000Z"),
            Some(Monat(2026 * 12 + 11))
        );
        assert_eq!(zeit_monat("2026-12-01T00:00:01.000"), None);
        assert_eq!(zeit_monat("2026-12-01T00:00:01.0000"), None);
        assert_eq!(zeit_monat("2026-12-01 00:00:01.000Z"), None);
        assert_eq!(zeit_monat("2026-12-0xT00:00:01.000Z"), None);
        assert_eq!(zeit_monat("2026-13-01T00:00:01.000Z"), None);
    }

    fn zeile(feld: &str, wert: serde_json::Value) -> serde_json::Value {
        let mut z = json!({"aktionsname": "modellweg.aufruf", "fassung": 2, "ergebnis": "weitergereicht",
            "startlast": false, "zeit": "2026-12-01T00:00:01.000Z", "sitzung": "s-1", "projekt": "p-eins",
            "route": "r", "kosten": 3, "waehrung": "EUR", "einheit": 9});
        z[feld] = wert;
        z
    }

    fn fehler(z: &serde_json::Value) -> Option<&'static str> {
        let m = Monat(2026 * 12 + 11);
        match lesen(z, "d", 1, m, m) {
            Lesung::Fehler(f) => Some(f),
            _ => None,
        }
    }

    #[test]
    fn gezaehlte_arten() {
        let m = Monat(2026 * 12 + 11);
        for (feld, wert) in [
            ("fassung", json!(1)),
            ("fassung", json!("2")),
            ("aktionsname", json!("kanal.abgewiesen")),
            ("ergebnis", json!("abgelehnt")),
            ("ergebnis", json!("anbieter_fehler")),
        ] {
            assert_eq!(
                lesen(&zeile(feld, wert.clone()), "d", 1, m, m),
                Lesung::Ignoriert,
                "{feld} {wert}"
            );
        }
        for ergebnis in ["weitergereicht", "ok", "ohne_angabe"] {
            assert!(matches!(
                lesen(&zeile("ergebnis", json!(ergebnis)), "d", 1, m, m),
                Lesung::Satz(_)
            ));
        }
        assert!(matches!(
            lesen(&zeile("aktionsname", json!("modell.aufruf")), "d", 1, m, m),
            Lesung::Satz(_)
        ));
        let vorher = Monat(2026 * 12 + 10);
        assert_eq!(
            lesen(&zeile("ergebnis", json!("ok")), "d", 1, vorher, vorher),
            Lesung::Ausserhalb
        );
        let nachher = Monat(2027 * 12);
        assert_eq!(
            lesen(&zeile("ergebnis", json!("ok")), "d", 1, nachher, nachher),
            Lesung::Ausserhalb
        );
    }

    #[test]
    fn felder() {
        assert_eq!(fehler(&zeile("zeit", json!(1))), Some("zeit"));
        assert_eq!(fehler(&zeile("zeit", json!("2026-12"))), Some("zeit"));
        assert_eq!(fehler(&zeile("sitzung", json!(null))), Some("sitzung"));
        assert_eq!(fehler(&zeile("route", json!(null))), Some("route"));
        assert_eq!(fehler(&zeile("projekt", json!(3))), Some("projekt"));
        assert_eq!(fehler(&zeile("einheit", json!(-1))), Some("einheit"));
        assert_eq!(fehler(&zeile("einheit", json!(9.5))), Some("einheit"));
        assert_eq!(fehler(&zeile("waehrung", json!(1))), Some("waehrung"));
        assert_eq!(
            fehler(&zeile("kosten", json!(9_007_199_254_740_991_u64))),
            None
        );
        assert_eq!(fehler(&zeile("startlast", json!(null))), None);
        assert_eq!(fehler(&zeile("projekt", json!(null))), None);
    }

    fn satz(z: &serde_json::Value) -> super::Satz {
        let m = Monat(2026 * 12 + 11);
        match lesen(z, "d", 1, m, m) {
            Lesung::Satz(s) => *s,
            andere => panic!("kein Satz: {andere:?}"),
        }
    }

    #[test]
    fn luecke_unterscheidet_verbrauch_und_preis() {
        let mit_tokens = |z: serde_json::Value| {
            let mut z = z;
            z["token_ein"] = json!(10);
            z["token_aus"] = json!(5);
            z
        };
        let ohne_betrag = |z: serde_json::Value| {
            let mut z = z;
            z["kosten"] = json!(null);
            z["waehrung"] = json!(null);
            z["einheit"] = json!(null);
            z
        };
        // an amount: no gap, whatever the tokens say
        assert_eq!(satz(&zeile("kosten", json!(3))).luecke(), None);
        assert_eq!(satz(&mit_tokens(zeile("kosten", json!(3)))).luecke(), None);
        // no amount, tokens known: the price is missing
        assert_eq!(
            satz(&mit_tokens(ohne_betrag(zeile("kosten", json!(3))))).luecke(),
            Some(Luecke::Preis)
        );
        // no amount, no tokens: the use is missing
        assert_eq!(
            satz(&ohne_betrag(zeile("kosten", json!(3)))).luecke(),
            Some(Luecke::Verbrauch)
        );
        // one token field is not enough; `null`, a wrong form and a missing field all count as unknown
        for (feld, wert) in [
            ("token_ein", json!(null)),
            ("token_aus", json!(null)),
            ("token_aus", json!("5")),
            ("token_ein", json!(-1)),
            ("token_ein", json!(1.5)),
        ] {
            let mut z = mit_tokens(ohne_betrag(zeile("kosten", json!(3))));
            z[feld] = wert.clone();
            assert_eq!(satz(&z).luecke(), Some(Luecke::Verbrauch), "{feld} {wert}");
        }
        let mut z = mit_tokens(ohne_betrag(zeile("kosten", json!(3))));
        z.as_object_mut().expect("Objekt").remove("token_aus");
        assert_eq!(satz(&z).luecke(), Some(Luecke::Verbrauch));
        // zero tokens are known
        let mut z = ohne_betrag(zeile("kosten", json!(3)));
        z["token_ein"] = json!(0);
        z["token_aus"] = json!(0);
        assert_eq!(satz(&z).luecke(), Some(Luecke::Preis));
    }
}
