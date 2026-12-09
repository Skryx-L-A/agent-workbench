//! Settings by levels in a run (contract, "L4 und L10 im Dienst", DI-E1 and DI-E2 of the Nachtrag 27.11.2026; contract `regelebenen`,
//! section 15). The rules are those of the crate `regelebenen`; this module holds what the service owns: the state of one run, the
//! mapping of accounts to pseudonyms, the stages 0 to 4 of the writing way and the account in `Einstellungen` for an admin (15.13).
//!
//! SECURITY: who is admin comes only from `stand.admins`, which the service builds from the list of accounts of the Firmenvorgabe through
//! the system and the decision point; an account without a pseudonym is no admin (fail closed). A viewer without a pseudonym changes
//! nothing. No account reaches `setzen`, `sicht`, a line or a message to a viewer who is no admin. The service never writes the
//! Firmenvorgabe: it hands the whole new content to the writing helper and takes it as its state only after an answer without a code.

use regelebenen::katalog::LESEKLASSEN;
use regelebenen::vorgabe::{self, Firmenvorgabe, Vorgabefehler};
use regelebenen::{Pruefung, Stand, Werte, Zeile};
use serde_json::{Map, Value, json};

/// Locked after an unknown outcome (stage 0a, DI-E2 point 4).
pub(crate) const ZUSTAND_UNKLAR: &str = "firmenvorgabe.zustand_unklar";
/// Stage 3: `connect` to the helper failed, nothing was sent.
pub(crate) const HELFER_NICHT_ERREICHBAR: &str = "firmenvorgabe.helfer_nicht_erreichbar";
/// Stage 1 (and a viewer without a pseudonym).
pub(crate) const NICHT_BEFUGT: &str = "ebenen.nicht_befugt";

/// The fields of `EinstellungSetzen` besides `art` (15.9): exactly these four.
pub(crate) const FELDER: [&str; 4] = ["schluessel", "wert", "bereich", "ebene"];

/// What the start found in `lauf.firmenvorgabe` (DI-E2 point 5): the sha256 of the loaded bytes or the code of the check.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Vorgabestand {
    /// The loaded file; [`Firmenvorgabe::fehlt`] when the check failed.
    pub(crate) geladen: Firmenvorgabe,
    /// The code of the check, `None` when loaded.
    pub(crate) code: Option<&'static str>,
    /// Locked after `firmenvorgabe.zustand_unklar` until the end of the service (DI-E2 point 4).
    pub(crate) gesperrt: bool,
}

/// The settings of one run of the service.
#[derive(Debug, Clone, Default)]
pub(crate) struct Ebenen {
    /// `None` without `lauf.firmenvorgabe`: then there is no Firmenvorgabe and no admin.
    pub(crate) vorgabe: Option<Vorgabestand>,
    /// The state that `setzen` and `sicht` see (15.3); the values live in the process only (`regelebenen` OPEN 1).
    pub(crate) stand: Stand,
    /// Account to pseudonym, as the service mapped them (15.2); used only for the account in `Einstellungen` of an admin (15.13).
    pub(crate) zuordnung: Vec<(String, String)>,
    /// The bytes of the settings file of `lauf.einstellungen`, for the notices of `pflichten::datei` (`regelebenen` 15.19.2, decision
    /// P3); `None` without the file.
    pub(crate) einstellungsdatei: Option<Vec<u8>>,
}

/// The outcome of a change for the viewer who sent it.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Ergebnis {
    /// The code of the refusal (`grund`), `None` when taken.
    pub(crate) grund: Option<String>,
    /// The audit line (15.6), `None` for a viewer without a pseudonym (there is no actor to name).
    pub(crate) zeile: Option<Value>,
}

/// A change of `leseklassen` at the level `firma` that passed the stages 0 to 2 and goes to the helper (stage 3 and 4).
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Ersetzen {
    /// The request of DI-E1 point 4 as bytes.
    pub(crate) anfrage: Vec<u8>,
    /// The content sent (the new state after an answer without a code).
    inhalt: Value,
    /// The check of `setzen` on a copy, with the line.
    pruefung: Pruefung,
    /// The copy of the state with the new value.
    neu: Stand,
}

/// What a change does next.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Schritt {
    /// Decided in the service.
    Fertig(Ergebnis),
    /// The way to the helper.
    Helfer(Box<Ersetzen>),
}

/// What came back from the helper (DI-E1 point 5). Under Windows there is no helper: only [`Ausgang::NichtErreichbar`] occurs.
#[cfg_attr(not(unix), allow(dead_code))]
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Ausgang {
    /// `connect` failed; nothing was sent (stage 3).
    NichtErreichbar,
    /// One JSON object came back.
    Antwort(Value),
    /// No answer in time or the connection broke after sending.
    Unklar,
}

/// `wer` of an entry of `leseklassen` with `ebene` `nutzer`.
fn nutzer(x: &Value) -> Option<&str> {
    if x.get("ebene").and_then(Value::as_str) == Some("nutzer") {
        x.get("wer").and_then(Value::as_str)
    } else {
        None
    }
}

/// `true` for a code of the form `firmenvorgabe.<name>` with `name` from `[a-z_]`.
fn helfercode(c: &str) -> bool {
    c.strip_prefix("firmenvorgabe.")
        .is_some_and(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_lowercase() || b == b'_'))
}

/// `true` for a sha256 as 64 lower case hex digits.
fn sha_form(s: &str) -> bool {
    s.len() == 64
        && s.bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

/// The answer of the helper: `Ok(sha256)` for exactly `{"code": null, "sha256": <hex>}`, `Err(code)` for exactly
/// `{"code": "firmenvorgabe.<name>", "sha256": null}`, `None` for any other form (DI-E1 point 5).
fn antwort_lesen(v: &Value) -> Option<Result<String, String>> {
    let o = v.as_object()?;
    if o.len() != 2 || !o.contains_key("code") || !o.contains_key("sha256") {
        return None;
    }
    match (&o["code"], &o["sha256"]) {
        (Value::Null, Value::String(s)) if sha_form(s) => Some(Ok(s.clone())),
        (Value::String(c), Value::Null) if helfercode(c) => Some(Err(c.clone())),
        _ => None,
    }
}

impl Ebenen {
    /// The state of a run: `klassen` from the settings file (contract 2), `gruppen` (the service passes none: the stored company file of
    /// `regelebenen` 3.1 has no place in the service yet, so an entry of a group in `leseklassen` is a load error), no stored values,
    /// and the Firmenvorgabe of the start. `pseudonym` maps an account to the
    /// pseudonym of its person (system, then the decision point); an account without one is no admin, and an account in `leseklassen`
    /// without one is `firmenvorgabe.ladefehler` when `zuordnen` is true. Without `zuordnen` (no decision point, `lauf.stelle`
    /// missing) nothing maps: no admin, nobody reads (Nachtrag 27.11.2026 in DI-E2). The values of the field `werte` reach the state
    /// all the same, checked as with `zuordnen`; an invalid value is `firmenvorgabe.ladefehler` (Nachtrag "Arbeitskopie nach E4"
    /// point 3a). alt: "and the code stays that of the file", the state stayed empty without `zuordnen`.
    pub(crate) fn laden(
        geprueft: Option<Result<Firmenvorgabe, Vorgabefehler>>,
        klassen: Vec<String>,
        gruppen: Vec<(String, Vec<String>)>,
        zuordnen: bool,
        mut pseudonym: impl FnMut(&str) -> Option<String>,
    ) -> Self {
        let leer = Stand {
            klassen: klassen.clone(),
            gruppen: gruppen.clone(),
            ..Stand::default()
        };
        let Some(geprueft) = geprueft else {
            return Self {
                vorgabe: None,
                stand: leer,
                zuordnung: Vec::new(),
                einstellungsdatei: None,
            };
        };
        let (geladen, mut code) = match geprueft {
            Ok(fv) => (fv, None),
            Err(f) => (Firmenvorgabe::fehlt(), Some(f.text())),
        };
        let mut zuordnung = Vec::new();
        let mut stand = leer.clone();
        if code.is_none() && zuordnen {
            for k in geladen.konten() {
                if let Some(p) = pseudonym(k) {
                    zuordnung.push((k.to_owned(), p));
                }
            }
            let nach = |k: &str| {
                zuordnung
                    .iter()
                    .find(|(x, _)| x == k)
                    .map(|(_, p)| p.clone())
            };
            match geladen.stand(klassen, gruppen, Werte::default(), nach) {
                Ok(s) => stand = s,
                Err(f) => {
                    code = Some(f.text());
                    zuordnung.clear();
                }
            }
        } else if code.is_none() {
            // only `werte`: admins and `leseklassen` need the mapping to a pseudonym; without it no admin gets one
            let nur_werte = Firmenvorgabe {
                leseklassen: Vec::new(),
                ..geladen.clone()
            };
            match nur_werte.stand(klassen, gruppen, Werte::default(), |_| None) {
                Ok(mut s) => {
                    // nobody reads without the mapping, as before: no entry `leseklassen` at all
                    s.werte.firma.remove(LESEKLASSEN);
                    stand = s;
                }
                Err(f) => code = Some(f.text()),
            }
        }
        let geladen = if code.is_none() {
            geladen
        } else {
            Firmenvorgabe::fehlt()
        };
        Self {
            vorgabe: Some(Vorgabestand {
                geladen,
                code,
                gesperrt: false,
            }),
            stand,
            zuordnung,
            einstellungsdatei: None,
        }
    }

    /// The state when the line of the chain cannot be written or the chain cannot be read (contract, Nachtrag 04.12.2026, DI-P3;
    /// contract 5, section 6.10): the Firmenvorgabe does not count, as after a failed check at the start. No admin, no value of the
    /// company, the code `firmenvorgabe.protokoll`.
    pub(crate) fn protokoll_fehlt(klassen: Vec<String>) -> Self {
        Self {
            vorgabe: Some(Vorgabestand {
                geladen: Firmenvorgabe::fehlt(),
                code: Some(crate::vorgabezeile::PROTOKOLL),
                gesperrt: false,
            }),
            stand: Stand {
                klassen,
                ..Stand::default()
            },
            zuordnung: Vec::new(),
            einstellungsdatei: None,
        }
    }

    /// The field `dienst.firmenvorgabe` of the answer to `Zustand` (DI-E2 point 5); `None` without `lauf.firmenvorgabe`.
    pub(crate) fn zustand(&self) -> Option<Value> {
        self.vorgabe.as_ref().map(|v| {
            json!({
                "sha256": if v.code.is_none() { v.geladen.sha256.clone() } else { None },
                "code": v.code,
                "gesperrt": v.gesperrt,
            })
        })
    }

    /// The code of the check at the start, for the line `wb-dienst: firmenvorgabe nicht geladen: <code>` (DI-E2 point 2).
    pub(crate) fn startcode(&self) -> Option<&'static str> {
        self.vorgabe.as_ref().and_then(|v| v.code)
    }

    /// The fixed codes of the notices of the loaded Firmenvorgabe, unchanged from `regelebenen` (OPEN 11), for one line each on stderr;
    /// empty without a loaded file.
    pub(crate) fn hinweise(&self) -> Vec<&'static str> {
        self.vorgabe
            .as_ref()
            .map(|v| v.geladen.hinweise.iter().map(|h| h.text()).collect())
            .unwrap_or_default()
    }

    /// `true` if `wer` is an admin (15.2); never without a pseudonym.
    pub(crate) fn ist_admin(&self, wer: Option<&str>) -> bool {
        wer.is_some_and(|w| self.stand.ist_admin(w))
    }

    /// The message `Einstellungen` of version 2 for `wer` (15.10). For an admin every pseudonym of an entry of `leseklassen` with
    /// `ebene` `nutzer` becomes the account of the mapping (15.13); a pseudonym without an account stays. For anyone else nothing is
    /// replaced. A viewer without a pseudonym sees the view of nobody: only the values of the company and the defaults.
    pub(crate) fn nachricht(&self, wer: Option<&str>) -> Value {
        let admin = self.ist_admin(wer);
        let mut werte = regelebenen::sicht(&self.stand, wer.unwrap_or_default()).als_wert();
        if admin
            && let Some(liste) = werte
                .get_mut(LESEKLASSEN)
                .and_then(|e| e.get_mut("wert"))
                .and_then(Value::as_array_mut)
        {
            for x in liste.iter_mut() {
                if x.get("ebene").and_then(Value::as_str) != Some("nutzer") {
                    continue;
                }
                let ps = x.get("wer").and_then(Value::as_str).unwrap_or_default();
                if let Some((konto, _)) = self.zuordnung.iter().find(|(_, p)| p == ps) {
                    x["wer"] = Value::String(konto.clone());
                }
            }
        }
        let mut m = json!({"art": "Einstellungen", "fassung": 2, "admin": admin, "werte": werte});
        if admin {
            let hinweise = self.pflichtenhinweise();
            if !hinweise.is_empty() {
                m["pflichtenhinweise"] = Value::Array(hinweise);
            }
        }
        m
    }

    /// The notices of the duty file for the field `pflichtenhinweise` of `Einstellungen` (contract `dienst`, Nachtrag 04.12.2026:
    /// Hinweise der Pflichtendatei): `{"code": "ebenen.kunde_unbekannt", "index": i}` per customer without a counterpart, in the order of
    /// `pflichten::datei`. Empty without the settings file and when the duty file fails: an error is no notice.
    pub(crate) fn pflichtenhinweise(&self) -> Vec<Value> {
        let Some(datei) = self.einstellungsdatei.as_deref() else {
            return Vec::new();
        };
        regelebenen::pflichten::datei(datei, &self.stand)
            .map(|p| {
                p.kunde_unbekannt
                    .into_iter()
                    .map(|i| json!({"code": regelebenen::pflichten::KUNDE_UNBEKANNT, "index": i}))
                    .collect()
            })
            .unwrap_or_default()
    }

    /// `true` for the writing way of DI-E1 (`ebene` `firma`, `schluessel` `leseklassen`).
    pub(crate) fn schreibweg(e: &Map<String, Value>) -> bool {
        e.get("ebene").and_then(Value::as_str) == Some("firma")
            && e.get("schluessel").and_then(Value::as_str) == Some(LESEKLASSEN)
    }

    /// `EinstellungSetzen` of the viewer with pseudonym `wer` ("L4 und L10 im Dienst" point 1, DI-E1 point 3). The form (exactly the
    /// four fields of 15.9) is checked before. `wert_ps` is the value with every account mapped (stage 0), only for the writing way.
    ///
    /// - Another key or level: `setzen` on the state; a viewer without a pseudonym gets `ebenen.nicht_befugt` and changes nothing.
    /// - The writing way: 0a locked, 1 no admin, 2 `setzen` on a copy, then the request to the helper.
    pub(crate) fn setzen(
        &mut self,
        wer: Option<&str>,
        e: &Map<String, Value>,
        wert_ps: &Value,
    ) -> Schritt {
        let feld = |k: &str| e.get(k).cloned().unwrap_or(Value::Null);
        let (bereich, ebene, schluessel, wert) = (
            feld("bereich"),
            feld("ebene"),
            feld("schluessel"),
            feld("wert"),
        );
        if !Self::schreibweg(e) {
            let Some(w) = wer else {
                return Schritt::Fertig(Ergebnis {
                    grund: Some(NICHT_BEFUGT.to_owned()),
                    zeile: None,
                });
            };
            let p = regelebenen::setzen(&mut self.stand, w, &bereich, &ebene, &schluessel, &wert);
            return Schritt::Fertig(Ergebnis {
                grund: p.code.map(|c| c.text().to_owned()),
                zeile: Some(p.zeile.als_wert()),
            });
        }
        let gesperrt = self.vorgabe.as_ref().is_some_and(|v| v.gesperrt);
        let Some(w) = wer else {
            return Schritt::Fertig(Ergebnis {
                grund: Some(
                    if gesperrt {
                        ZUSTAND_UNKLAR
                    } else {
                        NICHT_BEFUGT
                    }
                    .to_owned(),
                ),
                zeile: None,
            });
        };
        let mut neu = self.stand.clone();
        let pruefung = regelebenen::setzen(&mut neu, w, &bereich, &ebene, &schluessel, wert_ps);
        let abgelehnt = |zeile: Zeile, code: &'static str| {
            Schritt::Fertig(Ergebnis {
                grund: Some(code.to_owned()),
                zeile: Some(zeile.mit_code(code).als_wert()),
            })
        };
        if gesperrt {
            return abgelehnt(pruefung.zeile, ZUSTAND_UNKLAR);
        }
        if !self.stand.ist_admin(w) {
            return abgelehnt(pruefung.zeile, NICHT_BEFUGT);
        }
        if let Some(c) = pruefung.code {
            return Schritt::Fertig(Ergebnis {
                grund: Some(c.text().to_owned()),
                zeile: Some(pruefung.zeile.als_wert()),
            });
        }
        let geladen = self.vorgabe.as_ref().map(|v| &v.geladen);
        let (Some(inhalt), Some(basis)) = (
            geladen.and_then(|g| vorgabe::inhalt_mit(&g.inhalt, &wert)),
            geladen.and_then(|g| g.sha256.clone()),
        ) else {
            // an admin exists only with a loaded file; without one this is stage 1
            return abgelehnt(pruefung.zeile, NICHT_BEFUGT);
        };
        let anfrage = json!({"art": "Ersetzen", "fassung": 1, "basis": basis, "inhalt": inhalt});
        Schritt::Helfer(Box::new(Ersetzen {
            anfrage: serde_json::to_vec(&anfrage).unwrap_or_default(),
            inhalt,
            pruefung,
            neu,
        }))
    }

    /// Stage 3 and 4 (DI-E1 point 5): the outcome of the helper. An answer without a code makes the sent content the new state and its
    /// sha256 the new basis; a code of the helper goes on unchanged; no answer, a broken connection or another form is
    /// `firmenvorgabe.zustand_unklar` and locks. `firmenvorgabe.zustand_unklar` of the helper locks as well.
    pub(crate) fn helfer_ausgang(&mut self, e: Ersetzen, ausgang: &Ausgang) -> Ergebnis {
        let Ersetzen {
            inhalt,
            pruefung,
            neu,
            ..
        } = e;
        let code = match ausgang {
            Ausgang::NichtErreichbar => Err(HELFER_NICHT_ERREICHBAR.to_owned()),
            Ausgang::Unklar => Err(ZUSTAND_UNKLAR.to_owned()),
            Ausgang::Antwort(v) => {
                antwort_lesen(v).unwrap_or_else(|| Err(ZUSTAND_UNKLAR.to_owned()))
            }
        };
        match code {
            Ok(sha) => {
                // the accounts the admin typed join the mapping: the sent list (accounts) and the new state (pseudonyms) stand in the
                // same order, entry by entry (stage 0 maps one entry to one entry)
                let konten = inhalt.get(LESEKLASSEN).and_then(Value::as_array);
                let pseudonyme = neu.werte.firma.get(LESEKLASSEN).and_then(Value::as_array);
                if let (Some(k), Some(p)) = (konten, pseudonyme) {
                    for (k, p) in k.iter().zip(p) {
                        if let (Some(k), Some(p)) = (nutzer(k), nutzer(p))
                            && !self.zuordnung.iter().any(|(x, _)| x == k)
                        {
                            self.zuordnung.push((k.to_owned(), p.to_owned()));
                        }
                    }
                }
                self.stand = neu;
                if let Some(v) = self.vorgabe.as_mut() {
                    v.geladen.leseklassen = inhalt
                        .get(LESEKLASSEN)
                        .and_then(Value::as_array)
                        .cloned()
                        .unwrap_or_default();
                    v.geladen.inhalt = inhalt;
                    v.geladen.sha256 = Some(sha);
                }
                Ergebnis {
                    grund: None,
                    zeile: Some(pruefung.zeile.als_wert()),
                }
            }
            Err(c) => {
                if c == ZUSTAND_UNKLAR
                    && let Some(v) = self.vorgabe.as_mut()
                {
                    v.gesperrt = true;
                }
                let mut zeile = pruefung.zeile.als_wert();
                zeile["aktionsname"] = json!("regel.abgelehnt");
                zeile["ergebnis"] = json!("abgelehnt");
                zeile["code"] = json!(c);
                Ergebnis {
                    grund: Some(c),
                    zeile: Some(zeile),
                }
            }
        }
    }

    /// The accounts of `wert` (a value of `leseklassen` as the admin typed it) mapped with `pseudonym` (stage 0): every `wer` of an
    /// entry with `ebene` `nutzer` becomes its pseudonym; an account without one and a pseudonym in its place become `null`, which
    /// `setzen` refuses. Anything that is no list stays as it is.
    pub(crate) fn wert_zuordnen(
        wert: &Value,
        mut pseudonym: impl FnMut(&str) -> Option<String>,
    ) -> Value {
        let Some(liste) = wert.as_array() else {
            return wert.clone();
        };
        Value::Array(
            liste
                .iter()
                .map(|x| {
                    let mut x = x.clone();
                    if let Some(o) = x.as_object_mut()
                        && o.get("ebene").and_then(Value::as_str) == Some("nutzer")
                    {
                        let p = o
                            .get("wer")
                            .and_then(Value::as_str)
                            .filter(|k| vorgabe::ist_konto(k))
                            .and_then(&mut pseudonym);
                        o.insert("wer".to_owned(), p.map_or(Value::Null, Value::String));
                    }
                    x
                })
                .collect(),
        )
    }
}

/// Stage 3 and 4 on the socket of the helper (DI-E1 point 4 and 5): one connection, the request, `shutdown(SHUT_WR)`, then at most
/// 10 s from the connect for exactly one JSON object. Under Windows there is no helper: always [`Ausgang::NichtErreichbar`].
pub(crate) fn helfer_fragen(
    pfad: Option<&str>,
    anfrage: &[u8],
    frist: std::time::Duration,
) -> Ausgang {
    #[cfg(unix)]
    {
        helfer_unix(pfad, anfrage, frist)
    }
    #[cfg(not(unix))]
    {
        let _ = (pfad, anfrage, frist);
        Ausgang::NichtErreichbar
    }
}

#[cfg(unix)]
fn helfer_unix(pfad: Option<&str>, anfrage: &[u8], frist: std::time::Duration) -> Ausgang {
    use std::io::{Read, Write};
    use std::os::unix::net::UnixStream;
    let Some(pfad) = pfad else {
        return Ausgang::NichtErreichbar;
    };
    let ab = std::time::Instant::now();
    let Ok(mut s) = UnixStream::connect(pfad) else {
        return Ausgang::NichtErreichbar;
    };
    let rest = |ab: std::time::Instant| frist.checked_sub(ab.elapsed()).filter(|d| !d.is_zero());
    let Some(d) = rest(ab) else {
        return Ausgang::Unklar;
    };
    // the time to read is set before the writing side closes: macOS refuses `SO_RCVTIMEO` on a socket after `shutdown` (measured
    // 28.11.2026, the test `antwort_ohne_code_und_mit_code`); later the remaining time is set again where the system allows it
    if s.set_write_timeout(Some(d)).is_err()
        || s.set_read_timeout(Some(d)).is_err()
        || s.write_all(anfrage).is_err()
        || s.shutdown(std::net::Shutdown::Write).is_err()
    {
        return Ausgang::Unklar;
    }
    let mut roh = Vec::new();
    let mut stueck = [0u8; 4096];
    // every read through `frist` until the end `ab + frist`, again after `EINTR`; the end of the time is `TimedOut`. Where the
    // system refuses the remaining time (after `shutdown`, see above), the limit set before stays
    let mut leser = frist::Strom::neu(&s, ab + frist);
    loop {
        match leser.read(&mut stueck) {
            Ok(0) => break,
            Ok(n) if roh.len() + n <= 4096 => roh.extend_from_slice(&stueck[..n]),
            _ => return Ausgang::Unklar,
        }
    }
    // exactly one JSON object and one line end (`regelebenen` 15.12.2)
    let Some(ohne) = roh.strip_suffix(b"\n") else {
        return Ausgang::Unklar;
    };
    regelebenen::json::streng_lesen(ohne).map_or(Ausgang::Unklar, Ausgang::Antwort)
}

/// A job of the thread of the writing way: the stage 0 (accounts to pseudonyms over the system and the decision point) and the
/// stages 3 and 4 (the helper). The loop never waits for either.
pub(crate) enum Auftrag {
    /// Stage 0 for the change `ereignis` of viewer `nr`.
    Zuordnen {
        nr: u64,
        ereignis: Map<String, Value>,
    },
    /// Stages 3 and 4 for the change of viewer `nr`.
    Ersetzen { nr: u64, ersetzen: Box<Ersetzen> },
}

/// What the thread hands back to the loop.
pub(crate) enum Rueck {
    /// Stage 0 done: the value with pseudonyms.
    Zugeordnet {
        nr: u64,
        ereignis: Map<String, Value>,
        wert_ps: Value,
    },
    /// Stages 3 and 4 done.
    Ersetzt {
        nr: u64,
        ersetzen: Box<Ersetzen>,
        ausgang: Ausgang,
    },
}

/// Most time from the connect to the answer of the helper (DI-E1 point 5).
pub(crate) const HELFER_FRIST: std::time::Duration = std::time::Duration::from_secs(10);

/// The thread of the writing way: jobs in, answers into a queue that the loop takes in each turn (like `stelle::Faden`).
pub(crate) struct Faden {
    tx: std::sync::mpsc::Sender<Auftrag>,
    eingang: std::sync::Arc<std::sync::Mutex<std::collections::VecDeque<Rueck>>>,
}

impl Faden {
    /// Starts the thread with the decision point (for stage 0; without it no account maps) and the socket of the helper.
    pub(crate) fn starten(stelle: Option<crate::stelle::Ort>, helfer: Option<String>) -> Self {
        let (tx, rx) = std::sync::mpsc::channel::<Auftrag>();
        let eingang = std::sync::Arc::new(std::sync::Mutex::new(std::collections::VecDeque::new()));
        let ziel = std::sync::Arc::clone(&eingang);
        std::thread::spawn(move || {
            for a in rx {
                let r = match a {
                    Auftrag::Zuordnen { nr, ereignis } => {
                        let wert = ereignis.get("wert").cloned().unwrap_or(Value::Null);
                        let wert_ps = Ebenen::wert_zuordnen(&wert, |konto| {
                            let kennung = crate::firmenvorgabe::kennung_von(konto)?;
                            crate::stelle::pseudonym(stelle.as_ref()?, &kennung)
                        });
                        Rueck::Zugeordnet {
                            nr,
                            ereignis,
                            wert_ps,
                        }
                    }
                    Auftrag::Ersetzen { nr, ersetzen } => {
                        let ausgang =
                            helfer_fragen(helfer.as_deref(), &ersetzen.anfrage, HELFER_FRIST);
                        Rueck::Ersetzt {
                            nr,
                            ersetzen,
                            ausgang,
                        }
                    }
                };
                if let Ok(mut q) = ziel.lock() {
                    q.push_back(r);
                }
            }
        });
        Self { tx, eingang }
    }

    /// Hands a job to the thread; `false` when the thread is gone.
    pub(crate) fn auftrag(&self, a: Auftrag) -> bool {
        self.tx.send(a).is_ok()
    }

    /// Every answer that came in, in order.
    pub(crate) fn abholen(&self) -> Vec<Rueck> {
        self.eingang
            .lock()
            .map(|mut q| q.drain(..).collect())
            .unwrap_or_default()
    }
}

#[cfg(test)]
mod tests;
