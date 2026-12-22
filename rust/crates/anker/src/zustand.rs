//! The states of the anchor service and of the rollout, in closed form. The platform keeps them after R-DIENST (service)
//! or root 0700 (rollout); the core reads and changes them.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Deserializer, Serialize};
use serde_json::Value;

/// A core version as the service knows it: package, version, hash of the anchor parts, build slip.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Stand {
    /// sha256 of the package.
    pub paket_sha256: String,
    /// `kern_fassung` of the build slip.
    pub kern_fassung: u64,
    /// `anker_teile_sha256` of the build slip.
    pub anker_teile_sha256: String,
    /// The build slip itself, as signed by the build service.
    pub bauschein: Value,
}

/// A challenge the service issued and nobody answered yet (section 5.3).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OffeneNonce {
    /// 32 lower hex.
    pub nonce: String,
    /// The operation it was issued for.
    pub art: String,
    /// The reference it was issued for.
    pub bezug: String,
    /// The account of the peer it was issued to, as the platform measured it (limit per account).
    pub konto: String,
    /// The time of issue.
    pub ausgestellt_ms: u64,
}

/// An approval (section 9.1). It never leaves the service.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Freigabe {
    /// The kind of approval.
    pub art: String,
    /// The digest the hook or guard computes from the call.
    pub digest: String,
    /// The end of its time (exclusive).
    pub bis_ms: u64,
    /// Used once already.
    pub verbraucht: bool,
}

/// A rollout slip the service issued (section 7.3), as it remembers it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Schein {
    /// `as-<laden_ms>-<n>`.
    pub kennung: String,
    /// `ausrollen` or `zurueck`.
    pub aktion: String,
    /// sha256 of the package.
    pub paket_sha256: String,
    /// The version.
    pub kern_fassung: u64,
    /// The end of the waiting time.
    pub ab_ms: u64,
    /// The end of the slip's validity (exclusive).
    pub bis_ms: u64,
    /// The build slip of the confirmed package; the service takes the running version from it after the rollout.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bauschein: Option<Value>,
    /// The slip set `bestaetigt_teile` (section 8.3); an abort gives the value back. Missing in an older state: sets
    /// nothing, so an abort frees nothing.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub setzt_teile: bool,
    /// `bestaetigt_teile` before this slip set it; `None` for `null` or for a slip that sets nothing.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub teile_vorher: Option<String>,
    /// The service took over the line `kern.ausgerollt` of this slip from the chain of the rollout (section 8.6). Only
    /// such a slip, or an aborted one, goes after its `bis_ms` (section 8.4). Missing in an older state: not taken over.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub uebernommen: bool,
}

/// The state of the anchor service.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Dienst {
    /// The highest version ever confirmed.
    pub hoechste_fassung: u64,
    /// The running version.
    pub laufend: Stand,
    /// The one predecessor (section 7.5), if any.
    pub vorgaenger: Option<Stand>,
    /// Earlier versions, for the record only: never a target of the way back (section 7.5).
    #[serde(default)]
    pub archiv: Vec<Stand>,
    /// Used nonces.
    pub nonces: Vec<String>,
    /// The last counter of each device.
    pub geraete_zaehler: BTreeMap<String, u64>,
    /// Approvals.
    pub freigaben: Vec<Freigabe>,
    /// The number of slips issued since the service was loaded.
    pub schein_zaehler: u64,
    /// Slips issued.
    pub scheine: Vec<Schein>,
    /// Ids of aborted slips.
    pub abbrueche: Vec<String>,
    /// The number of challenges issued.
    pub nonce_zaehler: u64,
    /// Challenges not yet answered.
    pub offene_nonces: Vec<OffeneNonce>,
    /// `anker_teile_sha256` of the last slip the service issued; `null` before the first one, then the running version
    /// counts. The field is required: a state without it is refused.
    #[serde(deserialize_with = "pflicht")]
    pub bestaetigt_teile: Option<String>,
    /// The sha256 of the last line of the chain `ausrollen` the service took over (R1, section 8.6); missing before the
    /// first one. The line must stay in the chain; only lines after it change the running version.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ausrollen_letzte: Option<String>,
}

/// A field that must be present and may be `null` (serde would read a missing `Option` as `None`).
fn pflicht<'de, D: Deserializer<'de>>(d: D) -> Result<Option<String>, D::Error> {
    Option::<String>::deserialize(d)
}

/// A version as the rollout keeps it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Kurzstand {
    /// sha256 of the package.
    pub paket_sha256: String,
    /// The version.
    pub kern_fassung: u64,
}

/// The state of the rollout (root 0700 or SYSTEM only).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Ausroller {
    /// The highest version ever rolled out. It never sinks (section 7.5).
    pub hoechste_fassung: u64,
    /// The running version.
    pub laufend: Kurzstand,
    /// The one predecessor, if any.
    pub vorgaenger: Option<Kurzstand>,
    /// Earlier versions, for the record only: never a target of the way back.
    #[serde(default)]
    pub archiv: Vec<Kurzstand>,
    /// Ids of slips already used.
    pub verbraucht: Vec<String>,
}

/// The report of the rollout after step A12 (file `stand.json` in the folder `rueckmeldung/`, owned by root): the running
/// version, the one predecessor and the highest version, as the rollout keeps them.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Rueckmeldung {
    /// The highest version ever rolled out.
    pub hoechste_fassung: u64,
    /// The running version.
    pub laufend: Kurzstand,
    /// The one predecessor, if any.
    pub vorgaenger: Option<Kurzstand>,
}

impl Ausroller {
    /// The report of this state for the service.
    #[must_use]
    pub fn rueckmeldung(&self) -> Rueckmeldung {
        Rueckmeldung {
            hoechste_fassung: self.hoechste_fassung,
            laufend: self.laufend.clone(),
            vorgaenger: self.vorgaenger.clone(),
        }
    }
}

impl Dienst {
    /// After an abort (section 8.3, R1): from the youngest slip on, each aborted slip that set the confirmed parts gives
    /// back the value before it and sets nothing any more; the first slip that set them and is not aborted ends the walk.
    /// An aborted slip never rolls out (A5), so this loosens nothing.
    pub fn teile_freigeben(&mut self) {
        for s in self.scheine.iter_mut().rev() {
            if !s.setzt_teile {
                continue;
            }
            if !self.abbrueche.contains(&s.kennung) {
                return;
            }
            self.bestaetigt_teile = s.teile_vorher.take();
            s.setzt_teile = false;
        }
    }

    /// The sha256 of every package copy the service still needs (section 8.4, OPEN 25): the running version, the
    /// predecessor and the package of every slip it holds. The archive is never a target of the way back.
    #[must_use]
    pub fn pakete_behalten(&self) -> BTreeSet<String> {
        std::iter::once(&self.laufend.paket_sha256)
            .chain(self.vorgaenger.iter().map(|v| &v.paket_sha256))
            .chain(self.scheine.iter().map(|s| &s.paket_sha256))
            .cloned()
            .collect()
    }

    /// Every version the service knows with its build slip: running, predecessor, archive, and the slips it issued.
    fn bekannt(&self, paket_sha256: &str) -> Option<Stand> {
        let staende = std::iter::once(&self.laufend)
            .chain(self.vorgaenger.iter())
            .chain(self.archiv.iter());
        if let Some(s) = staende.into_iter().find(|s| s.paket_sha256 == paket_sha256) {
            return Some(s.clone());
        }
        self.scheine
            .iter()
            .filter_map(|s| s.bauschein.as_ref())
            .find_map(|roh| {
                let b = crate::dienst::bauschein_form(roh)?;
                (b.paket_sha256 == paket_sha256).then(|| Stand {
                    paket_sha256: b.paket_sha256,
                    kern_fassung: b.kern_fassung,
                    anker_teile_sha256: b.anker_teile_sha256,
                    bauschein: roh.clone(),
                })
            })
    }

    /// Takes running version and predecessor from the report of the rollout (the rollout keeps the truth, section 7.4,
    /// A12). A version the service does not know changes nothing. Versions that leave go to the archive; the highest
    /// version never sinks. True if the state changed.
    pub fn uebernehmen(&mut self, m: &Rueckmeldung) -> bool {
        let Some(laufend) = self.bekannt(&m.laufend.paket_sha256) else {
            return false;
        };
        let vorgaenger = match &m.vorgaenger {
            None => None,
            Some(v) => match self.bekannt(&v.paket_sha256) {
                Some(s) => Some(s),
                None => return false,
            },
        };
        if laufend == self.laufend && vorgaenger == self.vorgaenger {
            return false;
        }
        // the old versions go to the archive; the new running version and predecessor leave it again below
        let alt = [Some(self.laufend.clone()), self.vorgaenger.take()];
        for s in alt.into_iter().flatten() {
            if !self.archiv.contains(&s) {
                self.archiv.push(s);
            }
        }
        self.archiv
            .retain(|s| *s != laufend && vorgaenger.as_ref() != Some(s));
        self.laufend = laufend;
        self.vorgaenger = vorgaenger;
        self.hoechste_fassung = self.hoechste_fassung.max(m.hoechste_fassung);
        true
    }
}

#[cfg(test)]
mod tests {
    use super::{Dienst, Kurzstand, Rueckmeldung, Schein, Stand};
    use crate::signatur::{Ed25519Signierer, unterschreiben};
    use serde_json::{Map, Value, json};

    fn sha(n: u64) -> String {
        format!("{n:064x}")
    }

    fn bauschein(n: u64) -> Value {
        let mut d = Map::new();
        for (k, v) in [
            ("art", json!("bauschein")),
            ("fassung", json!(1)),
            ("quelle", json!("12563345c1b77295454eb52fdd89282c215cf4fc")),
            ("zweig", json!("main")),
            ("plattform", json!("linux")),
            ("kern_fassung", json!(n)),
            ("paket_sha256", json!(sha(n))),
            ("anker_teile_sha256", json!(sha(999))),
        ] {
            d.insert(k.to_owned(), v);
        }
        unterschreiben(d, &Ed25519Signierer::aus_seed("bau-1", [7; 32])).expect("signed")
    }

    fn stand(n: u64) -> Stand {
        Stand {
            paket_sha256: sha(n),
            kern_fassung: n,
            anker_teile_sha256: sha(999),
            bauschein: bauschein(n),
        }
    }

    fn kurz(n: u64) -> Kurzstand {
        Kurzstand {
            paket_sha256: sha(n),
            kern_fassung: n,
        }
    }

    fn rueck(hoechste: u64, laufend: u64, vorgaenger: Option<u64>) -> Rueckmeldung {
        Rueckmeldung {
            hoechste_fassung: hoechste,
            laufend: kurz(laufend),
            vorgaenger: vorgaenger.map(kurz),
        }
    }

    fn dienst() -> Dienst {
        Dienst {
            hoechste_fassung: 41,
            laufend: stand(41),
            vorgaenger: Some(stand(40)),
            archiv: vec![stand(39)],
            nonces: Vec::new(),
            geraete_zaehler: std::collections::BTreeMap::new(),
            freigaben: Vec::new(),
            schein_zaehler: 0,
            scheine: Vec::new(),
            abbrueche: Vec::new(),
            nonce_zaehler: 0,
            offene_nonces: Vec::new(),
            bestaetigt_teile: None,
            ausrollen_letzte: None,
        }
    }

    fn schein(n: u64, bauschein: Option<Value>) -> Schein {
        Schein {
            kennung: format!("as-1-{n}"),
            aktion: "ausrollen".into(),
            paket_sha256: sha(n),
            kern_fassung: n,
            ab_ms: 0,
            bis_ms: 1,
            bauschein,
            setzt_teile: false,
            teile_vorher: None,
            uebernommen: false,
        }
    }

    #[test]
    fn the_report_of_the_rollout() {
        let mut d = dienst();
        // unchanged and unknown change nothing
        assert!(!d.uebernehmen(&rueck(41, 41, Some(40))));
        assert!(!d.uebernehmen(&rueck(50, 42, Some(41))));
        assert!(!d.uebernehmen(&rueck(50, 41, Some(42))));
        assert_eq!(d, dienst());
        // a version known only from an issued slip
        d.scheine.push(schein(42, Some(bauschein(42))));
        d.scheine.push(schein(43, None));
        d.scheine.push(schein(44, Some(json!({"x": 1}))));
        assert!(!d.uebernehmen(&rueck(43, 43, Some(41))));
        assert!(!d.uebernehmen(&rueck(44, 44, Some(41))));
        assert!(d.uebernehmen(&rueck(42, 42, Some(41))));
        assert_eq!(
            (d.laufend.clone(), d.vorgaenger.clone()),
            (stand(42), Some(stand(41)))
        );
        assert_eq!(d.archiv, [stand(39), stand(40)]);
        assert_eq!(d.hoechste_fassung, 42);
        // the way back: the archive gives the predecessor and loses it
        assert!(d.uebernehmen(&rueck(42, 41, Some(40))));
        assert_eq!(
            (d.laufend.clone(), d.vorgaenger.clone()),
            (stand(41), Some(stand(40)))
        );
        assert_eq!(d.archiv, [stand(39), stand(42)]);
        assert_eq!(d.hoechste_fassung, 42);
        // the highest version never sinks; no predecessor
        assert!(d.uebernehmen(&rueck(7, 39, None)));
        assert_eq!((d.laufend.clone(), d.vorgaenger.clone()), (stand(39), None));
        assert_eq!(d.archiv, [stand(42), stand(41), stand(40)]);
        assert_eq!(d.hoechste_fassung, 42);
        assert!(d.uebernehmen(&rueck(60, 39, Some(42))));
        assert_eq!(d.hoechste_fassung, 60);
        assert_eq!(d.archiv, [stand(41), stand(40)]);
    }

    fn setzt(n: u64, vorher: Option<u64>) -> Schein {
        Schein {
            setzt_teile: true,
            teile_vorher: vorher.map(sha),
            ..schein(n, None)
        }
    }

    #[test]
    fn an_abort_gives_the_parts_back() {
        let mut d = dienst();
        d.bestaetigt_teile = Some(sha(3));
        // youngest first: slip 3 set the parts after slip 2, slip 1 set nothing
        d.scheine = vec![schein(1, None), setzt(2, Some(1)), setzt(3, Some(2))];
        // nothing aborted: nothing changes
        d.teile_freigeben();
        assert_eq!(d.bestaetigt_teile, Some(sha(3)));
        // the older slip aborted: the younger one still holds the parts
        d.abbrueche = vec!["as-1-2".into()];
        d.teile_freigeben();
        assert_eq!(d.bestaetigt_teile, Some(sha(3)));
        assert!(d.scheine[1].setzt_teile);
        // the younger one aborted too: both give back, down to the value before the older one
        d.abbrueche.push("as-1-3".into());
        d.teile_freigeben();
        assert_eq!(d.bestaetigt_teile, Some(sha(1)));
        assert!(!d.scheine[1].setzt_teile && !d.scheine[2].setzt_teile);
        assert_eq!(d.scheine[2].teile_vorher, None);
        // a slip without a value before gives back null; a slip that set nothing changes nothing
        d.scheine = vec![setzt(4, None), schein(5, None)];
        d.abbrueche = vec!["as-1-5".into()];
        d.teile_freigeben();
        assert_eq!(d.bestaetigt_teile, Some(sha(1)));
        d.abbrueche.push("as-1-4".into());
        d.teile_freigeben();
        assert_eq!(d.bestaetigt_teile, None);
    }

    #[test]
    fn a_slip_reads_without_the_new_fields() {
        let alt = json!({"kennung": "as-1-1", "aktion": "ausrollen", "paket_sha256": sha(1), "kern_fassung": 1,
            "ab_ms": 0, "bis_ms": 1});
        let s: Schein = serde_json::from_value(alt.clone()).expect("slip");
        assert!(!s.setzt_teile);
        assert_eq!(s.teile_vorher, None);
        // a slip that sets nothing writes no new field
        assert_eq!(serde_json::to_value(&s).expect("json"), alt);
        let neu = serde_json::to_value(setzt(2, Some(1))).expect("json");
        assert_eq!(neu["setzt_teile"], json!(true));
        assert_eq!(neu["teile_vorher"], json!(sha(1)));
    }

    #[test]
    fn the_copies_to_keep() {
        let mut d = dienst();
        let soll = |n: &[u64]| {
            n.iter()
                .map(|&n| sha(n))
                .collect::<std::collections::BTreeSet<_>>()
        };
        // running and predecessor, never the archive
        assert_eq!(d.pakete_behalten(), soll(&[40, 41]));
        d.scheine = vec![schein(42, None), schein(43, None)];
        d.vorgaenger = None;
        assert_eq!(d.pakete_behalten(), soll(&[41, 42, 43]));
    }

    #[test]
    fn the_report_of_a_state() {
        let mut a = super::Ausroller {
            hoechste_fassung: 5,
            laufend: kurz(4),
            vorgaenger: Some(kurz(3)),
            archiv: vec![kurz(2)],
            verbraucht: vec!["as-1-1".into()],
        };
        assert_eq!(a.rueckmeldung(), rueck(5, 4, Some(3)));
        a.vorgaenger = None;
        assert_eq!(a.rueckmeldung(), rueck(5, 4, None));
        let text = serde_json::to_string(&a.rueckmeldung()).expect("json");
        assert_eq!(
            serde_json::from_str::<Rueckmeldung>(&text).expect("json"),
            a.rueckmeldung()
        );
        assert!(serde_json::from_str::<Rueckmeldung>(&text.replace('{', "{\"x\":1,")).is_err());
    }
}
