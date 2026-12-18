//! The choice of the view per person (contract `rust/spec/regelebenen/README.md`, section 15.21; requirement A162).
//!
//! A person uses the app window, the browser or both. An admin sets this in the field `ansicht` of the company default, the
//! admin file (15.12); the person never sets it. The field is no key of the catalogue ([`crate::katalog`]): `setzen` refuses it
//! for everybody with `ebenen.einstellung_unbekannt`, and `sicht` does not show it.
//!
//! A pure library. The caller hands in the content of the company default and the person; it gets back the effective choice with
//! its origin. A missing person and a broken field give the strict answer, the window only (fail closed). A refusal has a fixed
//! code and a fixed sentence for the person; there is no silent fall back to the other view.

use serde_json::{Value, json};

use crate::katalog::{ist_kennung, ist_pseudonym};
use crate::vorgabe::ist_konto;

/// The name of the field in the company default.
pub const FELD: &str = "ansicht";
/// Most entries in `eintraege`.
pub const EINTRAEGE_MAX: usize = 4096;
/// The origin of the strict answer when the person is missing.
pub const PERSON_FEHLT: &str = "person_fehlt";
/// The origin of the strict answer when the field is broken.
pub const UNGUELTIG: &str = "ansicht_ungueltig";
/// The code of the refusal of the browser.
pub const CODE_BROWSER: &str = "ansicht.browser_nicht_zugelassen";
/// The code of the refusal of the window.
pub const CODE_FENSTER: &str = "ansicht.fenster_nicht_zugelassen";
/// The sentence for the person when the browser is refused.
pub const TEXT_BROWSER: &str =
    "Für Ihr Konto ist der Browser nicht freigegeben. Öffnen Sie die Werkbank als App-Fenster.";
/// The sentence for the person when the window is refused.
pub const TEXT_FENSTER: &str =
    "Für Ihr Konto ist das App-Fenster nicht freigegeben. Öffnen Sie die Werkbank im Browser.";

/// The two views.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ansicht {
    /// The app window.
    Fenster,
    /// The browser.
    Browser,
}

/// What a person may use.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Zugang {
    /// The window only; the strict answer and the default.
    Fenster,
    /// The browser only.
    Browser,
    /// Both views.
    Beide,
}

impl Zugang {
    /// The fixed text of the value, as the field carries it.
    #[must_use]
    pub fn text(self) -> &'static str {
        match self {
            Zugang::Fenster => "fenster",
            Zugang::Browser => "browser",
            Zugang::Beide => "beide",
        }
    }

    /// The value of a text: exactly `fenster`, `browser` or `beide`; anything else (also another case) is `None`.
    #[must_use]
    pub fn aus_text(t: &str) -> Option<Zugang> {
        match t {
            "fenster" => Some(Zugang::Fenster),
            "browser" => Some(Zugang::Browser),
            "beide" => Some(Zugang::Beide),
            _ => None,
        }
    }

    /// `true` if the person may use `ansicht`.
    #[must_use]
    pub fn erlaubt(self, ansicht: Ansicht) -> bool {
        matches!(
            (self, ansicht),
            (Zugang::Beide, _)
                | (Zugang::Fenster, Ansicht::Fenster)
                | (Zugang::Browser, Ansicht::Browser)
        )
    }

    /// The order of strictness: the window only is the strictest, both views the loosest.
    fn rang(self) -> u8 {
        match self {
            Zugang::Fenster => 0,
            Zugang::Browser => 1,
            Zugang::Beide => 2,
        }
    }
}

/// The refusal of a view: a fixed code and the fixed sentence for the person.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Ablehnung {
    /// The fixed code (`ansicht.browser_nicht_zugelassen` or `ansicht.fenster_nicht_zugelassen`).
    pub code: &'static str,
    /// The fixed sentence for the person.
    pub text: &'static str,
}

/// Checks that `zugang` allows `ansicht`.
///
/// # Errors
///
/// [`Ablehnung`] with the code and the sentence of the refused view.
pub fn pruefen(zugang: Zugang, ansicht: Ansicht) -> Result<(), Ablehnung> {
    if zugang.erlaubt(ansicht) {
        return Ok(());
    }
    Err(match ansicht {
        Ansicht::Browser => Ablehnung {
            code: CODE_BROWSER,
            text: TEXT_BROWSER,
        },
        Ansicht::Fenster => Ablehnung {
            code: CODE_FENSTER,
            text: TEXT_FENSTER,
        },
    })
}

/// The person as the service knows it (15.2, DI-L11 point 4): the pseudonym and the key of its group, if it has one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Person<'a> {
    /// The pseudonym of the person (`^ps_[0-9a-f]{32}$`).
    pub pseudonym: &'a str,
    /// The key of the group of the person (`Stand::gruppe_des`).
    pub gruppe: Option<&'a str>,
}

/// The effective choice and where it comes from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Wirksam {
    /// What the person may use.
    pub zugang: Zugang,
    /// `firma`, `gruppe <schluessel>` or `nutzer`; for the strict answers [`PERSON_FEHLT`] or [`UNGUELTIG`].
    pub herkunft: String,
}

impl Wirksam {
    fn streng(herkunft: &str) -> Wirksam {
        Wirksam {
            zugang: Zugang::Fenster,
            herkunft: herkunft.to_owned(),
        }
    }

    /// What the console shows: `{"wert", "herkunft"}`.
    #[must_use]
    pub fn als_wert(&self) -> Value {
        json!({"wert": self.zugang.text(), "herkunft": self.herkunft})
    }
}

/// The checked field: the value of the company and the entries as (`ebene`, `wer`, value).
struct Feld<'a> {
    vorgabe: Zugang,
    eintraege: Vec<(&'a str, &'a str, Zugang)>,
}

/// The field in the form of 15.21: an object with at most the keys `vorgabe` and `eintraege`; `eintraege` holds at most
/// [`EINTRAEGE_MAX`] objects with exactly `ebene` (`gruppe` or `nutzer`), `wer` and `zugang`, each pair of `ebene` and `wer`
/// once. `wer` is a key of a group or an account.
fn feld_lesen(f: &Value) -> Option<Feld<'_>> {
    let o = f.as_object()?;
    if o.keys().any(|k| k != "vorgabe" && k != "eintraege") {
        return None;
    }
    let vorgabe = match o.get("vorgabe") {
        None => Zugang::Fenster,
        Some(v) => Zugang::aus_text(v.as_str()?)?,
    };
    let liste: &[Value] = match o.get("eintraege") {
        None => &[],
        Some(l) => l.as_array()?.as_slice(),
    };
    if liste.len() > EINTRAEGE_MAX {
        return None;
    }
    let mut eintraege: Vec<(&str, &str, Zugang)> = Vec::with_capacity(liste.len());
    for e in liste {
        let e = e.as_object()?;
        if e.len() != 3 {
            return None;
        }
        let ebene = e.get("ebene")?.as_str()?;
        let wer = e.get("wer")?.as_str()?;
        let zugang = Zugang::aus_text(e.get("zugang")?.as_str()?)?;
        let form = match ebene {
            "gruppe" => ist_kennung(wer),
            "nutzer" => ist_konto(wer),
            _ => false,
        };
        if !form || eintraege.iter().any(|&(b, w, _)| b == ebene && w == wer) {
            return None;
        }
        eintraege.push((ebene, wer, zugang));
    }
    Some(Feld { vorgabe, eintraege })
}

/// The stricter of an earlier value and a new one.
fn strenger(alt: Option<Zugang>, neu: Zugang) -> Zugang {
    match alt {
        Some(a) if a.rang() <= neu.rang() => a,
        _ => neu,
    }
}

/// The effective choice of `person` over the content `inhalt` of the company default (15.21).
///
/// The entry of the person counts first, in both directions; then the entry of its group; then `vorgabe` of the company, which
/// is `fenster` without a value. `pseudonym` maps the account of an entry with `ebene` `nutzer` to the pseudonym of its person,
/// as the service does for `leseklassen` (15.2); an account without a pseudonym matches nobody. Two entries that name the same
/// person give the stricter value.
///
/// Fail closed: a field that is not in the form of 15.21 gives the window only to everybody ([`UNGUELTIG`]); so does a missing
/// person, and a pseudonym that is not in its form ([`PERSON_FEHLT`]). The window is the view of the local way with a measured
/// partner; the browser has none (contract `dienst`, DI-L11 point 7 and DI2 point 8).
#[must_use]
pub fn wirksam(
    inhalt: &Value,
    person: Option<Person<'_>>,
    mut pseudonym: impl FnMut(&str) -> Option<String>,
) -> Wirksam {
    let feld = match inhalt.get(FELD).map(feld_lesen) {
        None => Feld {
            vorgabe: Zugang::Fenster,
            eintraege: Vec::new(),
        },
        Some(Some(f)) => f,
        Some(None) => return Wirksam::streng(UNGUELTIG),
    };
    let Some(p) = person.filter(|p| ist_pseudonym(p.pseudonym)) else {
        return Wirksam::streng(PERSON_FEHLT);
    };
    let mut eigen: Option<Zugang> = None;
    let mut gruppe: Option<(&str, Zugang)> = None;
    for &(ebene, wer, zugang) in &feld.eintraege {
        match ebene {
            "nutzer" if pseudonym(wer).as_deref() == Some(p.pseudonym) => {
                eigen = Some(strenger(eigen, zugang));
            }
            "gruppe" if p.gruppe == Some(wer) => gruppe = Some((wer, zugang)),
            _ => {}
        }
    }
    if let Some(zugang) = eigen {
        return Wirksam {
            zugang,
            herkunft: "nutzer".to_owned(),
        };
    }
    if let Some((g, zugang)) = gruppe {
        return Wirksam {
            zugang,
            herkunft: format!("gruppe {g}"),
        };
    }
    Wirksam {
        zugang: feld.vorgabe,
        herkunft: "firma".to_owned(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::einstellung::{Code, Stand};
    use crate::{katalog, setzen, sicht, vorgabe};

    const ANNA: &str = "ps_00000000000000000000000000000c01";
    const BERT: &str = "ps_00000000000000000000000000000c02";

    fn konten(k: &str) -> Option<String> {
        match k {
            "konto-anna" => Some(ANNA.to_owned()),
            "konto-bert" => Some(BERT.to_owned()),
            _ => None,
        }
    }

    #[allow(clippy::unnecessary_wraps)] // the argument of `wirksam` is an Option; every case passes this one
    fn anna(gruppe: Option<&str>) -> Option<Person<'_>> {
        Some(Person {
            pseudonym: ANNA,
            gruppe,
        })
    }

    fn eintrag(ebene: &str, wer: &str, zugang: &str) -> Value {
        json!({"ebene": ebene, "wer": wer, "zugang": zugang})
    }

    fn wert(inhalt: &Value, person: Option<Person<'_>>) -> (String, String) {
        let w = wirksam(inhalt, person, konten);
        (w.zugang.text().to_owned(), w.herkunft)
    }

    fn paar(zugang: &str, herkunft: &str) -> (String, String) {
        (zugang.to_owned(), herkunft.to_owned())
    }

    #[test]
    fn without_a_field_the_default_is_the_window() {
        assert_eq!(wert(&json!({}), anna(None)), paar("fenster", "firma"));
        assert_eq!(wert(&Value::Null, anna(None)), paar("fenster", "firma"));
        assert_eq!(
            wert(&json!({"ansicht": {}}), anna(None)),
            paar("fenster", "firma")
        );
    }

    #[test]
    fn the_company_value_counts() {
        let i = json!({"ansicht": {"vorgabe": "beide"}});
        assert_eq!(wert(&i, anna(None)), paar("beide", "firma"));
        let i = json!({"ansicht": {"vorgabe": "browser"}});
        assert_eq!(wert(&i, anna(Some("g-eins"))), paar("browser", "firma"));
    }

    #[test]
    fn a_group_entry_beats_the_company_and_another_group_does_not_count() {
        let i = json!({"ansicht": {"vorgabe": "fenster",
                                    "eintraege": [eintrag("gruppe", "g-eins", "beide"),
                                                  eintrag("gruppe", "g-zwei", "browser")]}});
        assert_eq!(
            wert(&i, anna(Some("g-eins"))),
            paar("beide", "gruppe g-eins")
        );
        assert_eq!(wert(&i, anna(None)), paar("fenster", "firma"));
        assert_eq!(wert(&i, anna(Some("g-drei"))), paar("fenster", "firma"));
    }

    #[test]
    fn a_person_entry_beats_the_group_in_both_directions() {
        let nach_oben = json!({"ansicht": {"vorgabe": "fenster",
                                    "eintraege": [eintrag("gruppe", "g-eins", "fenster"),
                                                  eintrag("nutzer", "konto-anna", "browser")]}});
        assert_eq!(
            wert(&nach_oben, anna(Some("g-eins"))),
            paar("browser", "nutzer")
        );
        let nach_unten = json!({"ansicht": {"vorgabe": "beide",
                                    "eintraege": [eintrag("gruppe", "g-eins", "beide"),
                                                  eintrag("nutzer", "konto-anna", "fenster")]}});
        assert_eq!(
            wert(&nach_unten, anna(Some("g-eins"))),
            paar("fenster", "nutzer")
        );
    }

    #[test]
    fn two_persons_see_only_their_own_choice() {
        let i = json!({"ansicht": {"vorgabe": "fenster",
                                    "eintraege": [eintrag("nutzer", "konto-anna", "fenster"),
                                                  eintrag("nutzer", "konto-bert", "browser")]}});
        let bert = Some(Person {
            pseudonym: BERT,
            gruppe: None,
        });
        assert_eq!(wert(&i, anna(None)), paar("fenster", "nutzer"));
        assert_eq!(wert(&i, bert), paar("browser", "nutzer"));
        assert!(pruefen(Zugang::Fenster, Ansicht::Browser).is_err());
        assert!(pruefen(Zugang::Browser, Ansicht::Fenster).is_err());
    }

    #[test]
    fn an_account_without_a_pseudonym_matches_nobody() {
        let i = json!({"ansicht": {"vorgabe": "fenster",
                                    "eintraege": [eintrag("nutzer", "konto-fremd", "beide")]}});
        assert_eq!(wert(&i, anna(None)), paar("fenster", "firma"));
    }

    #[test]
    fn two_entries_for_one_person_give_the_stricter() {
        let i = json!({"ansicht": {"vorgabe": "beide",
                                    "eintraege": [eintrag("nutzer", "konto-anna", "beide"),
                                                  eintrag("nutzer", "konto-anna2", "browser")]}});
        let doppelt = |k: &str| k.starts_with("konto-anna").then(|| ANNA.to_owned());
        let w = wirksam(&i, anna(None), doppelt);
        assert_eq!(w.zugang, Zugang::Browser);
        let i = json!({"ansicht": {"vorgabe": "beide",
                                    "eintraege": [eintrag("nutzer", "konto-anna", "fenster"),
                                                  eintrag("nutzer", "konto-anna2", "browser")]}});
        let w = wirksam(&i, anna(None), doppelt);
        assert_eq!(w.zugang, Zugang::Fenster);
    }

    #[test]
    fn a_missing_person_gets_the_window() {
        let i = json!({"ansicht": {"vorgabe": "beide"}});
        assert_eq!(wert(&i, None), paar("fenster", PERSON_FEHLT));
        for schlecht in [
            "",
            "konto-anna",
            "ps_0123",
            "PS_00000000000000000000000000000c01",
        ] {
            let p = Some(Person {
                pseudonym: schlecht,
                gruppe: None,
            });
            assert_eq!(wert(&i, p), paar("fenster", PERSON_FEHLT), "{schlecht}");
        }
    }

    #[test]
    fn a_broken_field_gives_the_window_to_everybody() {
        let gut = eintrag("nutzer", "konto-anna", "beide");
        let viele: Vec<Value> = (0..=EINTRAEGE_MAX)
            .map(|n| eintrag("gruppe", &format!("g-{n}"), "beide"))
            .collect();
        let kaputt = [
            json!("beide"),
            json!([]),
            json!(null),
            json!({"vorgabe": "Beide"}),
            json!({"vorgabe": "alle"}),
            json!({"vorgabe": null}),
            json!({"vorgabe": 1}),
            json!({"vorgabe": "beide", "extra": true}),
            json!({"eintraege": {}}),
            json!({"eintraege": [gut, eintrag("nutzer", "konto-anna", "fenster")]}),
            json!({"eintraege": [gut, {"ebene": "nutzer", "wer": "konto-anna"}]}),
            json!({"eintraege": [{"ebene": "nutzer", "wer": "konto-bert", "zugang": "beide", "x": 1}]}),
            json!({"eintraege": [eintrag("firma", "x", "beide")]}),
            json!({"eintraege": [eintrag("rolle", "x", "beide")]}),
            json!({"eintraege": [eintrag("nutzer", "Konto-Anna", "beide")]}),
            json!({"eintraege": [eintrag("nutzer", "konto-bert", "alle")]}),
            json!({"eintraege": [eintrag("gruppe", "G-Eins", "beide")]}),
            json!({"eintraege": [{"ebene": "gruppe", "wer": "g-eins", "zugang": null}]}),
            json!({"eintraege": [1]}),
            json!({"eintraege": viele}),
        ];
        for (n, feld) in kaputt.iter().enumerate() {
            let i = json!({"ansicht": feld});
            for p in [anna(None), None] {
                let w = wirksam(&i, p, konten);
                assert_eq!(
                    (w.zugang, w.herkunft.as_str()),
                    (Zugang::Fenster, UNGUELTIG),
                    "{n}"
                );
            }
        }
        let genau: Vec<Value> = (0..EINTRAEGE_MAX)
            .map(|n| eintrag("gruppe", &format!("g-{n}"), "beide"))
            .collect();
        let i = json!({"ansicht": {"eintraege": genau}});
        assert_eq!(
            wert(&i, anna(Some("g-4095"))),
            paar("beide", "gruppe g-4095")
        );
    }

    #[test]
    fn a_refusal_has_a_fixed_code_and_sentence() {
        for z in [Zugang::Fenster, Zugang::Browser, Zugang::Beide] {
            assert_eq!(z.text(), format!("{z:?}").to_lowercase());
            assert_eq!(Zugang::aus_text(z.text()), Some(z));
        }
        assert_eq!(Zugang::aus_text("Fenster"), None);
        assert_eq!(Zugang::aus_text(""), None);
        assert_eq!(pruefen(Zugang::Fenster, Ansicht::Fenster), Ok(()));
        assert_eq!(pruefen(Zugang::Browser, Ansicht::Browser), Ok(()));
        assert_eq!(pruefen(Zugang::Beide, Ansicht::Fenster), Ok(()));
        assert_eq!(pruefen(Zugang::Beide, Ansicht::Browser), Ok(()));
        let a = pruefen(Zugang::Fenster, Ansicht::Browser).expect_err("refused");
        assert_eq!(a.code, "ansicht.browser_nicht_zugelassen");
        assert_eq!(
            a.text,
            "Für Ihr Konto ist der Browser nicht freigegeben. Öffnen Sie die Werkbank als App-Fenster."
        );
        let a = pruefen(Zugang::Browser, Ansicht::Fenster).expect_err("refused");
        assert_eq!(a.code, "ansicht.fenster_nicht_zugelassen");
        assert_eq!(
            a.text,
            "Für Ihr Konto ist das App-Fenster nicht freigegeben. Öffnen Sie die Werkbank im Browser."
        );
    }

    #[test]
    fn the_console_shows_value_and_origin() {
        let i = json!({"ansicht": {"eintraege": [eintrag("gruppe", "g-eins", "browser")]}});
        let w = wirksam(&i, anna(Some("g-eins")), konten);
        assert_eq!(
            w.als_wert(),
            json!({"wert": "browser", "herkunft": "gruppe g-eins"})
        );
    }

    #[test]
    fn the_field_is_no_key_of_the_catalogue_and_nobody_sets_it() {
        assert!(katalog::eintrag(FELD).is_none());
        let stand = Stand {
            admins: vec![ANNA.to_owned()],
            ..Stand::default()
        };
        assert!(sicht(&stand, ANNA).eintrag(FELD).is_none());
        for wer in [ANNA, BERT] {
            let mut s = stand.clone();
            let p = setzen(
                &mut s,
                wer,
                &json!("admin"),
                &json!("firma"),
                &json!(FELD),
                &json!({"vorgabe": "beide"}),
            );
            assert_eq!(p.code, Some(Code::EinstellungUnbekannt));
            assert_eq!(s, stand);
        }
    }

    #[test]
    fn the_company_default_loads_with_the_field() {
        let bytes = br#"{"admins": [], "leseklassen": [],
            "ansicht": {"vorgabe": "fenster", "eintraege": [{"ebene": "nutzer", "wer": "konto-anna", "zugang": "browser"}]}}"#;
        let v = vorgabe::laden(bytes).expect("loads");
        assert_eq!(
            wert(&v.inhalt, anna(None)),
            paar("browser", "nutzer"),
            "the field passes the form check of the file"
        );
        assert_eq!(
            wert(&vorgabe::Firmenvorgabe::fehlt().inhalt, anna(None)).0,
            "fenster"
        );
    }
}
