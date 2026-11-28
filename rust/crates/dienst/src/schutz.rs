//! The message `Schutzstand` (contract, Nachtrag "Seite Aufsicht: Schutzstand und Fristen", 27.11.2026): only in a run, to the new
//! viewer when it connects and to every viewer when it changes. It shows only what was measured, each with its date: the trial run of
//! the containment and the holder from the start file (the package writes them), the last start of a session in this run of the service (`gestartet` or the reason of `lauf`),
//! and the number of network targets per origin. The message `Fristen` of the same addendum gives the effective deadline of a release per
//! MCP server (`regelebenen::frist::wirksam`).
//!
//! SECURITY: a network target never leaves the service, only the count (`netzziele` carries numbers). The service reads no socket and
//! nothing else to find the state; a fact that is not in the start file is `null`.

use einstellungen::Routenart;
use serde_json::{Value, json};

use crate::dienst::Dienst;

/// What the service measured itself about the starts of this run.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Schutz {
    /// The identifier of the session of `Starten` started last in this run, never a continuation (`Fortsetzen`, `Wiederbeleben`) and
    /// never one of the Bestand.
    pub(crate) letzter_sid: Option<String>,
    /// The session whose line `laeuft` made `letzter_start` `gestartet` (once per session).
    gestartet_sid: Option<String>,
    /// The time (clock of the service, ms) and the result: `gestartet` once `lauf` sent the line `laeuft`, else the reason of the
    /// code line of `lauf` at the end of that session.
    pub(crate) letzter: Option<(i64, String)>,
    /// The list `fristen` of the last message `Fristen` sent to every viewer or to a new one; a new list after a change of the
    /// settings goes to every viewer.
    pub(crate) fristen: Option<Value>,
}

impl Schutz {
    /// `sid` is the session started last and its line `laeuft` has not been counted yet.
    pub(crate) fn noch_nicht_gestartet(&self, sid: Option<&str>) -> bool {
        sid.is_some() && sid == self.letzter_sid.as_deref() && sid != self.gestartet_sid.as_deref()
    }
}

/// The two keys of the catalogue with the deadlines of a release (regelebenen 15.1.2), each with its field in block `mcp` of contract 2.
const FRISTEN: [(&str, &str); 2] = [
    ("aufsicht.einloesefrist_ms", "einloesefrist_ms"),
    ("aufsicht.freigabefrist_ms", "frist_ms"),
];

/// The servers of block `mcp` of the settings file `pfad` in the order of the file, each with its own value of both deadlines as the
/// file writes it (`None`: the field is absent; the default of contract 2 is no own value). `None` when the file cannot be read or
/// the crate `einstellungen` refuses it. The bytes are read once and checked before their fields count.
fn mcp_eigen(pfad: &str) -> Option<Vec<(String, [Option<i64>; 2])>> {
    let roh = crate::starten::einstellungen_roh(pfad)?;
    let e = einstellungen::lesen(&roh).ok()?;
    let v: Value = serde_json::from_slice(&roh).ok()?;
    let eigen = |server: &str, feld: &str| {
        v.get("mcp")
            .and_then(|m| m.get(server))
            .and_then(|x| x.get(feld))
            .and_then(Value::as_i64)
    };
    Some(
        e.mcp()
            .iter()
            .map(|x| {
                let n = x.name();
                (n.to_owned(), FRISTEN.map(|(_, feld)| eigen(n, feld)))
            })
            .collect(),
    )
}

/// The number of network targets of the cloud routes of the settings file `pfad` (contract 2, read with the crate `einstellungen`);
/// `None` when the file cannot be read or is refused.
pub(crate) fn netzziele(pfad: &str) -> Option<usize> {
    let e = crate::starten::einstellungen_laden(pfad)?;
    Some(
        e.routen()
            .iter()
            .filter(|r| r.art() == Routenart::Cloud)
            .map(|r| r.netzziele().len())
            .sum(),
    )
}

impl Dienst {
    /// The message `Schutzstand`; `None` without `lauf`.
    pub(crate) fn schutzstand_nachricht(&mut self) -> Option<Value> {
        let lauf = self.cfg.lauf.as_ref()?;
        let mut ziele = Vec::new();
        for (herkunft, pfad) in [
            ("firma", lauf.firmendatei.as_deref()),
            ("nutzer", Some(lauf.einstellungen.as_str())),
        ] {
            if let Some(n) = pfad.and_then(netzziele) {
                ziele.push(json!({"herkunft": herkunft, "anzahl": n}));
            }
        }
        let letzter = self.schutz.letzter.as_ref().map_or(
            Value::Null,
            |(zeit, ergebnis)| json!({"zeit": zeit, "ergebnis": ergebnis}),
        );
        let (probelauf, halter) = (
            lauf.einschluss_probelauf.clone(),
            lauf.halter_eingerichtet.clone(),
        );
        Some(json!({
            "t": self.jetzt(),
            "art": "Schutzstand",
            "einschluss": {"probelauf": probelauf},
            "halter": {"eingerichtet": halter},
            "letzter_start": letzter,
            "netzziele": ziele,
        }))
    }

    /// The message `Fristen`; `None` without `lauf`, and when the file of the servers cannot be read or is refused (never a list made
    /// up without the file). The servers come from block `mcp` of `lauf.firmendatei`; without that key from the settings file
    /// `lauf.einstellungen`, each without an own value (origin `katalog`). The value of the catalogue is the effective value of the
    /// company level (both keys are `nur_firma`, so it is the same in every view). Sorted by `schluessel`, then `server` (bytes).
    pub(crate) fn fristen_nachricht(&mut self) -> Option<Value> {
        let lauf = self.cfg.lauf.as_ref()?;
        let (server, eigen) = match lauf.firmendatei.as_deref() {
            Some(p) => (mcp_eigen(p)?, true),
            None => (mcp_eigen(&lauf.einstellungen)?, false),
        };
        let sicht = regelebenen::sicht(&self.ebenen.stand, "");
        let mut fristen = Vec::new();
        for (i, (schluessel, _)) in FRISTEN.iter().enumerate() {
            let katalog = sicht.eintrag(schluessel)?.wert.as_i64()?;
            let liste: Vec<(&str, Option<i64>)> = server
                .iter()
                .map(|(n, w)| (n.as_str(), w[i].filter(|_| eigen)))
                .collect();
            for w in regelebenen::frist::wirksam(katalog, &liste) {
                fristen.push((schluessel, w));
            }
        }
        fristen.sort_by(|a, b| (a.0, a.1.server.as_bytes()).cmp(&(b.0, b.1.server.as_bytes())));
        let fristen: Vec<Value> = fristen
            .into_iter()
            .map(|(schluessel, w)| {
                json!({"schluessel": schluessel, "server": w.server, "wert": w.wert, "herkunft": w.herkunft.text()})
            })
            .collect();
        Some(json!({"t": self.jetzt(), "art": "Fristen", "fristen": fristen}))
    }

    /// `Fristen` to the new viewer `nr` (`Some`), or after a change of the settings to every viewer when the list changed (`None`).
    pub(crate) fn fristen_senden(&mut self, nur: Option<u64>) {
        let Some(m) = self.fristen_nachricht() else {
            return;
        };
        let nummern: Vec<u64> = match nur {
            Some(nr) => vec![nr],
            None if self.schutz.fristen.as_ref() == Some(&m["fristen"]) => return,
            None => self.betrachter.keys().copied().collect(),
        };
        self.schutz.fristen = Some(m["fristen"].clone());
        for nr in nummern {
            self.nachricht_an(nr, &m, None);
        }
    }

    /// `Schutzstand` to viewer `nr`, or to every viewer that can take it.
    pub(crate) fn schutzstand_senden(&mut self, nur: Option<u64>) {
        let nummern: Vec<u64> = match nur {
            Some(nr) => vec![nr],
            None => self.betrachter.keys().copied().collect(),
        };
        for nr in nummern {
            if let Some(m) = self.schutzstand_nachricht() {
                self.nachricht_an(nr, &m, None);
            }
        }
    }

    /// `lauf` of the session started last sent the line `laeuft`: `letzter_start` is `gestartet` with the time of the service, and
    /// every viewer gets the new `Schutzstand`. A later end of that session brings no code line, so nothing changes it again.
    pub(crate) fn schutz_gestartet(&mut self) {
        self.schutz
            .gestartet_sid
            .clone_from(&self.schutz.letzter_sid);
        self.schutz.letzter = Some((self.jetzt(), "gestartet".to_owned()));
        self.schutzstand_senden(None);
    }

    /// The end of session `k`: when it is the session started last and `lauf` wrote a code line (a valid one or not), its reason and
    /// the time become `letzter_start`, and every viewer gets the new `Schutzstand`. An end without a line changes nothing. When the
    /// line `laeuft` came only with the last read of the socket at the end (`laeuft_am_ende`), the start counts as `gestartet`.
    pub(crate) fn schutz_ende(&mut self, k: usize, laeuft_am_ende: bool) {
        let Some(s) = self.sitzungen.get(k) else {
            return;
        };
        if s.sid.is_none() || s.sid != self.schutz.letzter_sid {
            return;
        }
        // after `laeuft` there is no code line: the start counts once, and the end changes nothing else
        if laeuft_am_ende {
            if self.schutz.noch_nicht_gestartet(s.sid.as_deref()) {
                self.schutz_gestartet();
            }
            return;
        }
        let Some(grund) = s.grund.clone() else {
            return;
        };
        self.schutz.letzter = Some((self.jetzt(), grund));
        self.schutzstand_senden(None);
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::{mcp_eigen, netzziele};

    /// A settings file of contract 2 with `n` network targets on its cloud route (the form of the tests of the crate `einstellungen`).
    fn datei(name: &str, n: usize) -> std::path::PathBuf {
        let ziele: Vec<_> = (0..n)
            .map(|i| json!({"host": format!("z{i}.example"), "port": 443, "zugriff": "verbinden"}))
            .collect();
        let v = json!({
            "fassung": 2,
            "klassen": ["a", "b"],
            "routen": [
                {"schluessel": "c", "art": "cloud", "klasse": "a", "netzziele": ziele},
                {"schluessel": "l", "art": "lokal", "klasse": "b", "ziel": "http://127.0.0.1:11434/v1", "modell": "m", "netzziele": []}
            ],
            "kunden": [],
            "kundendaten_an_cloud": {"vorgabe": "nie", "freigaben": []}
        });
        let p =
            std::env::temp_dir().join(format!("dienst-schutz-{name}-{}.json", std::process::id()));
        std::fs::write(&p, v.to_string()).expect("file");
        p
    }

    #[test]
    fn nur_die_zahl_der_netzziele_der_cloud_routen() {
        for n in [0, 1, 3] {
            let p = datei(&format!("n{n}"), n);
            assert_eq!(netzziele(&p.to_string_lossy()), Some(n));
            let _ = std::fs::remove_file(&p);
        }
        let fehlt =
            std::env::temp_dir().join(format!("dienst-schutz-fehlt-{}.json", std::process::id()));
        assert_eq!(
            netzziele(&fehlt.to_string_lossy()),
            None,
            "an unreadable file gives no count"
        );
        let kaputt =
            std::env::temp_dir().join(format!("dienst-schutz-kaputt-{}.json", std::process::id()));
        std::fs::write(&kaputt, b"{}").expect("file");
        assert_eq!(
            netzziele(&kaputt.to_string_lossy()),
            None,
            "a refused file gives no count"
        );
        let _ = std::fs::remove_file(&kaputt);
    }

    #[test]
    fn die_server_mit_eigenem_wert_nur_wie_die_datei_ihn_schreibt() {
        let p = datei("mcp", 1);
        let grund = std::fs::read_to_string(&p).expect("read");
        // the block is written as text, so that the order of the servers is the order of the file
        let mit = |mcp: &str| format!("{},\"mcp\":{mcp}}}", grund.trim_end().trim_end_matches('}'));
        let block = r#"{"tickets": {"lesen": ["get"], "schreiben": ["update"], "frist_ms": 30000},
            "1archiv": {"lesen": [], "schreiben": [], "frist_ms": 60000, "einloesefrist_ms": 1},
            "notizen": {"lesen": [], "schreiben": ["anlegen"], "freigabe": false}}"#;
        std::fs::write(&p, mit(block)).expect("file");
        assert_eq!(
            mcp_eigen(&p.to_string_lossy()),
            Some(vec![
                ("tickets".to_owned(), [None, Some(30000)]),
                ("1archiv".to_owned(), [Some(1), Some(60000)]),
                ("notizen".to_owned(), [None, None]),
            ]),
            "the order of the file, a default of contract 2 is no own value"
        );
        std::fs::write(
            &p,
            mit(r#"{"notizen": {"lesen": [], "schreiben": [], "frist_ms": 0}}"#),
        )
        .expect("file");
        assert_eq!(
            mcp_eigen(&p.to_string_lossy()),
            None,
            "a refused file gives no servers"
        );
        std::fs::write(&p, &grund).expect("file");
        assert_eq!(
            mcp_eigen(&p.to_string_lossy()),
            Some(vec![]),
            "no block, no server"
        );
        let _ = std::fs::remove_file(&p);
        let fehlt = std::env::temp_dir().join(format!(
            "dienst-schutz-mcp-fehlt-{}.json",
            std::process::id()
        ));
        assert_eq!(mcp_eigen(&fehlt.to_string_lossy()), None);
    }
}
