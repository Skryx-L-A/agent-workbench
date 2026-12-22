//! The look into the audit chain in the core (contract 6, version 2, section 4.6; model `fassung2/bau-faelle.mjs`):
//! `einsicht.anfragen`, `antrag.bestaetigen`, `antrag.offene`, `antrag.ergebnis` and the deadlines of the requests in stage 1.
//!
//! The kind `konsole` (addendum 18.12.2026) asks and picks up without a proof `h1`: its person is the pseudonym the store of
//! contract 9 keeps under `bm-<account>` for the account the shell measured. The account never goes into a line or an answer.

use formate::kette::{kanonisch, sha256_hex};
use serde_json::{Value, json};

use super::{
    ANFRAGE_MAX, Lauf, NONCES_MAX, Pruefung, Schritt, VORSILBE_MENSCH, feld, ist_nachweis,
};
use crate::einsicht::{Antrag, AntragEintrag, Antragszustand, Einsichtregel, Rolle};
use crate::start::Sicht;
use crate::zeile::Einsichtzeile;
use crate::{Antwort, Aufrufer, Code, Protokollzeile, form};

/// The sources of the chain a look may name (contract 5).
const QUELLEN: [&str; 4] = ["gateway", "stelle", "brain", "halter"];

/// The longest account name that fits a key of the store with the prefix `bm-` (contract 9: 64 characters).
const KONTO_MAX: usize = 61;

fn ist_monat(v: &Value) -> bool {
    v.as_str().is_some_and(form::monat)
}

fn ist_quelle(v: &Value) -> bool {
    v.as_str().is_some_and(|q| QUELLEN.contains(&q))
}

fn ist_zweck(v: &Value) -> bool {
    v.is_null() || v.as_str().is_some_and(form::kennung)
}

pub(super) fn ist_nonce(v: &Value) -> bool {
    v.as_str().is_some_and(|t| form::hex(t, 32))
}

fn ist_antrag(v: &Value) -> bool {
    v.as_str().is_some_and(form::antrag)
}

/// The input of `antrag.bestaetigen`.
pub(super) const BESTAETIGEN: [(&str, Pruefung); 2] =
    [("antrag", ist_antrag), ("nachweis", ist_nachweis)];

/// The input of `einsicht.anfragen` (version 2, section 4, stage 3): `monat`, `nachweis`, `nonce`, `quelle` and `zweck` (a key
/// or `null`); for `konsole` the same without `nachweis`.
pub(super) fn anfragen_eingabe(aufrufer: Aufrufer, eingabe: &Value) -> bool {
    const MENSCH: [(&str, Pruefung); 5] = [
        ("monat", ist_monat),
        ("nachweis", ist_nachweis),
        ("nonce", ist_nonce),
        ("quelle", ist_quelle),
        ("zweck", ist_zweck),
    ];
    const KONSOLE: [(&str, Pruefung); 4] = [
        ("monat", ist_monat),
        ("nonce", ist_nonce),
        ("quelle", ist_quelle),
        ("zweck", ist_zweck),
    ];
    if aufrufer == Aufrufer::Konsole {
        super::felder(eingabe, &KONSOLE)
    } else {
        super::felder(eingabe, &MENSCH)
    }
}

/// The input of `antrag.ergebnis`: `antrag` and `nachweis`; for `konsole` only `antrag`.
pub(super) fn ergebnis_eingabe(aufrufer: Aufrufer, eingabe: &Value) -> bool {
    const KONSOLE: [(&str, Pruefung); 1] = [("antrag", ist_antrag)];
    if aufrufer == Aufrufer::Konsole {
        super::felder(eingabe, &KONSOLE)
    } else {
        super::felder(eingabe, &BESTAETIGEN)
    }
}

/// RFC 8785 of a challenge (version 2, section 5) as bytes.
fn bytes(wert: &Value) -> Vec<u8> {
    kanonisch(wert).unwrap_or_default().into_bytes()
}

/// sha256 over RFC 8785 of a value.
pub(super) fn sha(wert: &Value) -> String {
    sha256_hex(kanonisch(wert).unwrap_or_default().as_bytes())
}

/// The line `protokoll.einsicht` of a request.
fn zeile(kennung: Option<String>, a: &Antrag, ergebnis: &'static str) -> Protokollzeile {
    Protokollzeile::Einsicht(Einsichtzeile {
        antrag: kennung,
        ergebnis,
        monat: a.monat.clone(),
        person: a.antragsteller.clone(),
        quelle: a.quelle.clone(),
        zweck: a.zweck.clone(),
        zweiter: a.zweiter.clone(),
    })
}

impl Lauf<'_> {
    /// Stage 1 for the requests of a look and of a duty, by number over both (they share the counter): an open one whose
    /// deadline came runs out (`abgelaufen`), a confirmed look that nobody picked up lapses (`verfallen`); each with its line.
    /// Returns their number.
    pub(super) fn antraege_fristen(&mut self) -> u64 {
        let jetzt = self.jetzt;
        let pflichten: Vec<u64> = self
            .z
            .pflicht_antraege
            .iter()
            .filter(|(_, a)| a.zustand == Antragszustand::Offen && jetzt >= a.bis)
            .map(|(n, _)| *n)
            .collect();
        let mut faellig: Vec<(u64, Option<Antragszustand>)> = self
            .z
            .antraege
            .iter()
            .filter(|(_, a)| jetzt >= a.bis)
            .filter_map(|(n, a)| match a.zustand {
                Antragszustand::Offen => Some((*n, Some(Antragszustand::Abgelaufen))),
                Antragszustand::Bestaetigt => Some((*n, Some(Antragszustand::Verfallen))),
                _ => None,
            })
            .chain(pflichten.into_iter().map(|n| (n, None)))
            .collect();
        faellig.sort_unstable_by_key(|(n, _)| *n);
        for &(n, ende) in &faellig {
            let kennung = self.z.antrag_kennung(n);
            let Some(ende) = ende else {
                self.pflicht_ablaufen(n, kennung);
                continue;
            };
            self.merke_antrag(n);
            if let Some(a) = self.z.antraege.get_mut(&n) {
                a.zustand = ende;
                self.zeilen.push(zeile(Some(kennung), a, ende.text()));
            }
        }
        u64::try_from(faellig.len()).unwrap_or(u64::MAX)
    }

    /// The person of the event: for `konsole` the pseudonym of the store under `bm-<account>`, else the pseudonym of a valid
    /// proof over `herausforderung`. `Err` with the code of the refusal.
    pub(super) fn person(&self, eingabe: &Value, herausforderung: &Value) -> Result<String, Code> {
        if self.ereignis.aufrufer == Aufrufer::Konsole {
            let ablage = self
                .konto
                .filter(|k| k.len() <= KONTO_MAX && form::kennung(k))
                .map(|k| format!("{VORSILBE_MENSCH}{k}"));
            return ablage
                .and_then(|a| {
                    self.z
                        .personen
                        .as_ref()
                        .and_then(|p| p.pseudonym(&a, self.jetzt))
                })
                .filter(|p| form::pseudonym(p))
                .ok_or(Code::PersonFehler);
        }
        self.z
            .pruefer
            .pruefe(&bytes(herausforderung), feld(eingabe, "nachweis"))
            .ok()
            .filter(|p| form::pseudonym(p))
            .ok_or(Code::NachweisUngueltig)
    }

    /// Takes the nonce of a valid proof (version 2, section 5): `Err` with `stelle.nonce_benutzt` for a nonce seen before, with
    /// `stelle.anfragen_erschoepft` when the store of nonces is full. A proof without an end of its own keeps its nonce until a
    /// restart; the clock never drops it.
    pub(super) fn nonce_nehmen(&mut self, nonce: &str) -> Result<(), Code> {
        if self.z.nonces.contains_key(nonce) {
            return Err(Code::NONCE_BENUTZT);
        }
        if self.z.nonces.len() >= NONCES_MAX {
            return Err(Code::AnfragenErschoepft);
        }
        self.merke_nonce(nonce);
        self.z.nonces.insert(nonce.to_owned(), i64::MAX);
        Ok(())
    }

    /// The number n of an identifier `an-` of this state, or `None`.
    fn antrag_nummer(&self, kennung: &str) -> Option<u64> {
        let n: u64 = kennung.rsplit('-').next()?.parse().ok()?;
        (self.z.antrag_kennung(n) == kennung && self.z.antraege.contains_key(&n)).then_some(n)
    }

    /// `einsicht.anfragen`, stage 4 (version 2, section 4.6): 0. rule `niemand`; 1. proof (for `konsole` the person of the
    /// account); 2. nonce once; 3. role `einsicht` (`admin` alone is not enough); 4. purpose; 5. with `rolle` the look is
    /// allowed, with `rolle-vier-augen` a request waits for a second person, without a line.
    pub(super) fn einsicht_anfragen(mut self, eingabe: &Value) -> Schritt {
        let regeln = self.z.einsicht.clone();
        if regeln.regel == Einsichtregel::Niemand {
            return self.nein(Code::EINSICHT_AUS, Sicht::default());
        }
        let zweck = eingabe
            .get("zweck")
            .and_then(Value::as_str)
            .map(str::to_owned);
        let (monat, nonce, quelle) = (
            feld(eingabe, "monat").to_owned(),
            feld(eingabe, "nonce").to_owned(),
            feld(eingabe, "quelle").to_owned(),
        );
        let herausforderung = json!({
            "art": "einsicht.anfragen", "monat": monat, "nonce": nonce, "quelle": quelle, "zweck": zweck,
        });
        let person = match self.person(eingabe, &herausforderung) {
            Ok(p) => p,
            Err(code) => return self.nein(code, Sicht::default()),
        };
        if self.z.nonces.contains_key(&nonce) {
            return self.nein(Code::NONCE_BENUTZT, Sicht::default());
        }
        if self.z.nonces.len() >= NONCES_MAX {
            return self.nein(Code::AnfragenErschoepft, Sicht::default());
        }
        // a proof of a look has no end of its own: its nonce stays until a restart, the clock never drops it
        self.merke_nonce(&nonce);
        self.z.nonces.insert(nonce, i64::MAX);
        if !self.z.rollen.hat(&person, &[Rolle::Einsicht]) {
            return self.nein(Code::ROLLE_FEHLT, Sicht::default());
        }
        let vier = regeln.regel == Einsichtregel::RolleVierAugen;
        let zweck_gut = zweck
            .as_ref()
            .map_or(!vier, |z| regeln.zwecke.iter().any(|x| x == z));
        if !zweck_gut {
            return self.nein(Code::ZWECK_UNGUELTIG, Sicht::default());
        }
        let antrag = Antrag {
            antragsteller: person,
            quelle,
            monat,
            zweck,
            zweiter: None,
            zustand: Antragszustand::Offen,
            bis: self.jetzt.saturating_add(regeln.antrag_frist_ms),
        };
        if !vier {
            self.zeilen.push(zeile(None, &antrag, "erlaubt"));
            return self.fertig(Antwort::EinsichtErlaubt {
                antrag: None,
                monat: antrag.monat,
                quelle: antrag.quelle,
            });
        }
        if self.z.antrag_zaehler >= ANFRAGE_MAX {
            return self.nein(Code::AnfragenErschoepft, Sicht::default());
        }
        self.z.antrag_zaehler += 1;
        let n = self.z.antrag_zaehler;
        let antwort = Antwort::AntragOffen {
            antrag: self.z.antrag_kennung(n),
            frist_bis_ms: antrag.bis,
        };
        self.merke_antrag(n);
        self.z.antraege.insert(n, antrag);
        self.fertig(antwort)
    }

    /// `antrag.bestaetigen`, stage 4 (version 2, section 4.5): 1. unknown; 2. run out, or no longer open; 3. proof over the
    /// request and its content; 4. not the requester; 5. role `einsicht` or `admin`. Then the line `protokoll.einsicht` with
    /// `erlaubt` and both persons, and the pick-up deadline starts. The answer carries no line of the chain.
    pub(super) fn antrag_bestaetigen(mut self, eingabe: &Value) -> Schritt {
        if let Some(n) = self.pflicht_nummer(feld(eingabe, "antrag")) {
            return self.pflicht_bestaetigen(eingabe, n);
        }
        let Some(n) = self.antrag_nummer(feld(eingabe, "antrag")) else {
            return self.nein(Code::ANTRAG_UNBEKANNT, Sicht::default());
        };
        let kennung = self.z.antrag_kennung(n);
        let Some((zustand, inhalt, antragsteller)) = self
            .z
            .antraege
            .get(&n)
            .map(|a| (a.zustand, a.inhalt(), a.antragsteller.clone()))
        else {
            return self.nein(Code::ANTRAG_UNBEKANNT, Sicht::default());
        };
        match zustand {
            Antragszustand::Offen => {}
            Antragszustand::Abgelaufen => {
                return self.nein(Code::ANTRAG_ABGELAUFEN, Sicht::default());
            }
            _ => return self.nein(Code::BereitsEntschieden, Sicht::default()),
        }
        let herausforderung = json!({
            "antrag": kennung, "art": "antrag.bestaetigen", "inhalt_sha256": sha(&inhalt),
        });
        let person = match self.person(eingabe, &herausforderung) {
            Ok(p) => p,
            Err(code) => return self.nein(code, Sicht::default()),
        };
        if person == antragsteller {
            return self.nein(Code::SELBE_PERSON, Sicht::default());
        }
        if !self.z.rollen.hat(&person, &[Rolle::Einsicht, Rolle::Admin]) {
            return self.nein(Code::ROLLE_FEHLT, Sicht::default());
        }
        let frist = self.z.einsicht.antrag_frist_ms;
        let jetzt = self.jetzt;
        self.merke_antrag(n);
        let Some(a) = self.z.antraege.get_mut(&n) else {
            return self.nein(Code::ANTRAG_UNBEKANNT, Sicht::default());
        };
        a.zweiter = Some(person);
        a.zustand = Antragszustand::Bestaetigt;
        a.bis = jetzt.saturating_add(frist);
        let zeile = zeile(Some(kennung.clone()), a, "erlaubt");
        let abholen_bis_ms = a.bis;
        self.zeilen.push(zeile);
        self.fertig(Antwort::Bestaetigt {
            antrag: kennung,
            abholen_bis_ms,
        })
    }

    /// `antrag.offene` (version 2, sections 4.5 and 4.6): the open requests of a look and of a duty by number, with what is to
    /// be seen, never the lines; no line.
    pub(super) fn antrag_offene(self) -> Schritt {
        let eintrag = |n: u64, art: &'static str, antragsteller: &str, bis: i64, inhalt: Value| {
            AntragEintrag {
                antrag: self.z.antrag_kennung(n),
                art,
                antragsteller: antragsteller.to_owned(),
                frist_bis_ms: bis,
                inhalt_sha256: sha(&inhalt),
                inhalt,
            }
        };
        let mut liste: Vec<(u64, AntragEintrag)> = self
            .z
            .antraege
            .iter()
            .filter(|(_, a)| a.zustand == Antragszustand::Offen)
            .map(|(n, a)| {
                (
                    *n,
                    eintrag(*n, "einsicht", &a.antragsteller, a.bis, a.inhalt()),
                )
            })
            .chain(
                self.z
                    .pflicht_antraege
                    .iter()
                    .filter(|(_, a)| a.zustand == Antragszustand::Offen)
                    .map(|(n, a)| {
                        (
                            *n,
                            eintrag(*n, "pflicht", &a.antragsteller, a.bis, a.inhalt()),
                        )
                    }),
            )
            .collect();
        liste.sort_unstable_by_key(|(n, _)| *n);
        let liste = liste.into_iter().map(|(_, e)| e).collect();
        self.fertig(Antwort::Antraege(liste))
    }

    /// `antrag.ergebnis`, stage 4 (version 2, section 4.6): 1. unknown; 2. proof (for `konsole` the person of the account);
    /// 3. only the requester; 4. the state. Then the line `protokoll.einsicht` with `abgeholt`, before the shell adds the lines;
    /// the permission is used up.
    pub(super) fn antrag_ergebnis(mut self, eingabe: &Value) -> Schritt {
        let Some(n) = self.antrag_nummer(feld(eingabe, "antrag")) else {
            return self.nein(Code::ANTRAG_UNBEKANNT, Sicht::default());
        };
        let kennung = self.z.antrag_kennung(n);
        let herausforderung = json!({"antrag": kennung, "art": "antrag.ergebnis"});
        let person = match self.person(eingabe, &herausforderung) {
            Ok(p) => p,
            Err(code) => return self.nein(code, Sicht::default()),
        };
        let Some((zustand, antragsteller)) = self
            .z
            .antraege
            .get(&n)
            .map(|a| (a.zustand, a.antragsteller.clone()))
        else {
            return self.nein(Code::ANTRAG_UNBEKANNT, Sicht::default());
        };
        if person != antragsteller {
            return self.nein(Code::NICHT_ANTRAGSTELLER, Sicht::default());
        }
        let stopp = match zustand {
            Antragszustand::Bestaetigt => None,
            Antragszustand::Offen => Some(Code::ANTRAG_NICHT_BESTAETIGT),
            Antragszustand::Abgelaufen | Antragszustand::Verfallen => Some(Code::ANTRAG_ABGELAUFEN),
            Antragszustand::Abgeholt => Some(Code::BEREITS_ABGEHOLT),
        };
        if let Some(code) = stopp {
            return self.nein(code, Sicht::default());
        }
        self.merke_antrag(n);
        let Some(a) = self.z.antraege.get_mut(&n) else {
            return self.nein(Code::ANTRAG_UNBEKANNT, Sicht::default());
        };
        a.zustand = Antragszustand::Abgeholt;
        let zeile = zeile(Some(kennung.clone()), a, "abgeholt");
        let antwort = Antwort::EinsichtErlaubt {
            antrag: Some(kennung),
            monat: a.monat.clone(),
            quelle: a.quelle.clone(),
        };
        self.zeilen.push(zeile);
        self.fertig(antwort)
    }
}
