//! `wb vorgabe zeigen --alle` (A30, A134; package contract, part "wb vorgabe"; `regelebenen` 15.1): one line per key of the
//! catalogue of the product (`regelebenen::katalog::KATALOG`, no second list in `wb`), in its order, with the default, the value of
//! the company, the effective value of the level `firma` with its origin, and the value with which the service works.
//!
//! - The value of the company comes from the company default as its reader gives it (`werte`, and `leseklassen` from its own
//!   field). A value that does not have the form of its line is shown as [`UNGUELTIG`] and makes rc 1; it never counts.
//! - `wirksam` is the value of the company, else the default; `herkunft` is `firma`, `vorgabe` or, for a key of the direction `fest`,
//!   `fest` (the default always counts). The levels of groups and persons only narrow; their values are not in the company default.
//! - `dienst` is the value of the key in `sicht` of the service, where `wb` reaches it; otherwise the fixed code [`DIENST_FEHLT`].
//!
//! Nothing is written; no secret is shown (a key after `super::verborgen` stands as `(verborgen)`).

use regelebenen::katalog::{self, KATALOG, Richtung};
use serde_json::{Map, Value};

use super::{Befund, VERBORGEN_WERT, ascii, verborgen};
use crate::bewerte::{Ergebnis, Strom};

/// The code of the column `dienst` when `wb` does not reach `sicht` of the service.
pub const DIENST_FEHLT: &str = "wb.dienst_nicht_erreichbar";

/// The text of a value of the company that does not have the form of its line in the catalogue.
pub const UNGUELTIG: &str = "(ungueltig)";

/// The text of a missing value of the company.
pub const KEINER: &str = "-";

/// The closing line with the number of keys.
#[must_use]
pub fn schluss(n: usize, rot: usize) -> String {
    if rot == 0 {
        format!("wb.vorgabe_alle: {n} Schluessel.")
    } else {
        format!("wb.vorgabe_alle_rot: {n} Schluessel, {rot} Befunde.")
    }
}

/// The values of the level `firma` in the content of the company default: `werte`, and `leseklassen` from its own field.
fn firmenwerte(inhalt: &Value) -> Map<String, Value> {
    let mut m = inhalt
        .get(regelebenen::vorgabe::WERTE)
        .and_then(Value::as_object)
        .cloned()
        .unwrap_or_default();
    if let Some(l) = inhalt.get(katalog::LESEKLASSEN) {
        m.insert(katalog::LESEKLASSEN.to_owned(), l.clone());
    }
    m
}

/// A value as compact JSON in ASCII, or [`VERBORGEN_WERT`] for a hidden key.
fn text(schluessel: &str, wert: &Value) -> String {
    if verborgen(schluessel) {
        VERBORGEN_WERT.to_owned()
    } else {
        ascii(&wert.to_string())
    }
}

/// The lines and the exit code of `wb vorgabe zeigen --alle`: `firmenvorgabe` is the answer of the reader of the company default
/// (`Ok(None)` when it is missing), `dienst` the effective values of `sicht` of the service by key, or the code why it is not
/// reached. rc 0 when the company default is good or missing and every value of the company has its form, rc 1 otherwise.
#[must_use]
pub fn zeigen(
    firmenvorgabe: Result<Option<Value>, Befund>,
    dienst: &Result<Map<String, Value>, &'static str>,
) -> Ergebnis {
    let (werte, fehler) = match firmenvorgabe {
        Ok(Some(inhalt)) => (firmenwerte(&inhalt), None),
        Ok(None) => (Map::new(), None),
        Err(b) => (Map::new(), Some(b.code())),
    };
    let mut zeilen = Vec::new();
    let mut rot = usize::from(fehler.is_some());
    if let Some(code) = fehler {
        zeilen.push(format!("firmenvorgabe = {code}"));
    }
    for e in &KATALOG {
        let k = e.schluessel;
        let vorgabe = e.vorgabe.wert();
        let firma = werte.get(k);
        let gut = firma.is_none_or(|w| katalog::wert_der_form(e, w));
        rot += usize::from(!gut);
        let (wirksam, herkunft) = match firma {
            _ if e.richtung == Richtung::Fest => (text(k, &vorgabe), "fest"),
            Some(_) if !gut => (UNGUELTIG.to_owned(), "firma"),
            Some(w) => (text(k, w), "firma"),
            None if fehler.is_some() => (fehler.unwrap_or_default().to_owned(), "firma"),
            None => (text(k, &vorgabe), "vorgabe"),
        };
        let firma = match firma {
            Some(_) if !gut => UNGUELTIG.to_owned(),
            Some(w) => text(k, w),
            None => fehler.unwrap_or(KEINER).to_owned(),
        };
        let im_dienst = match dienst {
            Ok(m) => m
                .get(k)
                .and_then(|x| x.get("wert"))
                .map_or_else(|| DIENST_FEHLT.to_owned(), |w| text(k, w)),
            Err(code) => (*code).to_owned(),
        };
        zeilen.push(format!(
            "{k} vorgabe={} firma={firma} wirksam={wirksam} herkunft={herkunft} dienst={im_dienst}",
            text(k, &vorgabe)
        ));
    }
    zeilen.push(schluss(KATALOG.len(), rot));
    Ergebnis {
        rc: u8::from(rot > 0),
        strom: Strom::Stdout,
        zeilen,
    }
}

#[cfg(test)]
mod tests {
    use serde_json::{Map, Value, json};

    use super::{DIENST_FEHLT, KATALOG, UNGUELTIG, zeigen};
    use crate::wb::vorgabe::Befund;

    fn zeile<'a>(zeilen: &'a [String], schluessel: &str) -> &'a str {
        let kopf = format!("{schluessel} ");
        zeilen
            .iter()
            .find(|z| z.starts_with(&kopf))
            .map_or("", String::as_str)
    }

    #[test]
    fn every_key_of_the_catalogue_stands_once_in_its_order() {
        let e = zeigen(Ok(None), &Err(DIENST_FEHLT));
        assert_eq!(e.rc, 0);
        assert_eq!(e.zeilen.len(), KATALOG.len() + 1);
        for (z, k) in e.zeilen.iter().zip(KATALOG.iter()) {
            assert!(z.starts_with(&format!("{} vorgabe=", k.schluessel)), "{z}");
            assert!(z.ends_with(&format!("dienst={DIENST_FEHLT}")), "{z}");
            assert!(z.is_ascii(), "{z}");
        }
        assert_eq!(
            e.zeilen.last().map(String::as_str),
            Some(format!("wb.vorgabe_alle: {} Schluessel.", KATALOG.len()).as_str())
        );
        assert_eq!(
            zeile(&e.zeilen, "protokoll.aufbewahrung_tage"),
            "protokoll.aufbewahrung_tage vorgabe=365 firma=- wirksam=365 herkunft=vorgabe dienst=wb.dienst_nicht_erreichbar"
        );
        assert_eq!(
            zeile(&e.zeilen, "optionen.herstellerzugang"),
            "optionen.herstellerzugang vorgabe=false firma=- wirksam=false herkunft=fest dienst=wb.dienst_nicht_erreichbar"
        );
    }

    #[test]
    fn a_value_of_the_company_counts_and_the_default_stays_visible() {
        let inhalt = json!({
            "admins": ["konto-admin"],
            "leseklassen": [],
            "werte": {"protokoll.aufbewahrung_tage": 30, "optionen.lokale_ca": true, "optionen.herstellerzugang": true}
        });
        let mut dienst = Map::new();
        dienst.insert(
            "protokoll.aufbewahrung_tage".to_owned(),
            json!({"wert": 30, "herkunft": "firma", "aenderbar": true, "grund": null}),
        );
        let e = zeigen(Ok(Some(inhalt)), &Ok(dienst));
        assert_eq!(e.rc, 0);
        assert_eq!(
            zeile(&e.zeilen, "protokoll.aufbewahrung_tage"),
            "protokoll.aufbewahrung_tage vorgabe=365 firma=30 wirksam=30 herkunft=firma dienst=30"
        );
        assert_eq!(
            zeile(&e.zeilen, "optionen.lokale_ca"),
            format!(
                "optionen.lokale_ca vorgabe=false firma=true wirksam=true herkunft=firma dienst={DIENST_FEHLT}"
            )
        );
        // a fixed key never takes the value of the company
        assert!(
            zeile(&e.zeilen, "optionen.herstellerzugang")
                .contains("firma=true wirksam=false herkunft=fest")
        );
        assert!(zeile(&e.zeilen, "leseklassen").contains("firma=[] wirksam=[] herkunft=firma"));
    }

    #[test]
    fn a_value_outside_its_form_is_a_finding_and_never_counts() {
        let inhalt = json!({"admins": [], "leseklassen": [], "werte": {"protokoll.aufbewahrung_tage": 36_501}});
        let e = zeigen(Ok(Some(inhalt)), &Err(DIENST_FEHLT));
        assert_eq!(e.rc, 1);
        assert!(
            zeile(&e.zeilen, "protokoll.aufbewahrung_tage").contains(&format!(
                "firma={UNGUELTIG} wirksam={UNGUELTIG} herkunft=firma"
            ))
        );
        assert_eq!(
            e.zeilen.last().map(String::as_str),
            Some(
                format!(
                    "wb.vorgabe_alle_rot: {} Schluessel, 1 Befunde.",
                    KATALOG.len()
                )
                .as_str()
            )
        );
    }

    #[test]
    fn an_unreadable_company_default_gives_its_code_in_place_of_every_value() {
        let e = zeigen(Err(Befund::Unsicher), &Err(DIENST_FEHLT));
        assert_eq!(e.rc, 1);
        assert_eq!(e.zeilen[0], "firmenvorgabe = wb.vorgabe_unsicher");
        assert_eq!(
            zeile(&e.zeilen, "kosten.mitschreiben"),
            format!(
                "kosten.mitschreiben vorgabe=true firma=wb.vorgabe_unsicher wirksam=wb.vorgabe_unsicher herkunft=firma dienst={DIENST_FEHLT}"
            )
        );
    }

    #[test]
    fn a_text_outside_ascii_and_a_key_missing_in_the_service() {
        let inhalt =
            json!({"admins": [], "leseklassen": [], "werte": {"sitzung.modell": "m\u{e4}"}});
        let mut dienst = Map::new();
        dienst.insert("aussehen.thema".to_owned(), json!({"wert": "hell"}));
        let e = zeigen(Ok(Some(inhalt)), &Ok(dienst));
        // `sitzung.modell` allows no `ä`: not of its form
        assert!(zeile(&e.zeilen, "sitzung.modell").contains(UNGUELTIG));
        assert!(zeile(&e.zeilen, "aussehen.thema").ends_with("dienst=\"hell\""));
        assert!(zeile(&e.zeilen, "aussehen.farbsatz").ends_with(&format!("dienst={DIENST_FEHLT}")));
        let v: Value = json!("m\u{e4}");
        assert_eq!(super::text("x", &v), "\"m\\u{e4}\"");
        assert_eq!(super::text("geheim", &v), "(verborgen)");
    }
}
