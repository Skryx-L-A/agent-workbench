//! The state of the connection of each source (rules Q13, Q20 and Q21, section 5).
//!
//! The probe itself needs access that this crate does not have (no network): the adapter of a kind makes it and hands the
//! result in as a [`Probe`]. This module only decides the state from it. Two more inputs come from outside: the sources whose
//! tool the hub blocks, and the root commits of each git source (`ursprung`), so that two addresses of one repository show up.

use std::collections::{BTreeMap, BTreeSet};

use crate::form::commit_form;
use crate::quellen::{Quellendatei, Zugang, abdeckung, ueberlappt};

/// The result of a probe of one source; a value that is not stated counts as `false`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Probe {
    /// The location can be reached.
    pub erreichbar: bool,
    /// The probe can read.
    pub lesbar: bool,
    /// The probe can write.
    pub schreibbar: bool,
}

/// The state of a source, the first line that applies.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Status {
    /// `an: false`.
    Aus,
    /// A source over MCP names a server that the hub of the session does not run.
    ServerUnbekannt,
    /// The hub blocks a tool that the source needs for reading (a source over MCP).
    WerkzeugGesperrt,
    /// The probe does not reach the location.
    NichtErreichbar,
    /// The probe cannot read.
    KeineLeserechte,
    /// Another source with a smaller key has the same root commits and an overlapping coverage; that one stays ready.
    DoppelterUrsprung,
    /// Otherwise.
    Bereit,
}

impl Status {
    /// The code in the output.
    #[must_use]
    pub fn code(self) -> &'static str {
        match self {
            Self::Aus => "aus",
            Self::ServerUnbekannt => "server-unbekannt",
            Self::WerkzeugGesperrt => "werkzeug-gesperrt",
            Self::NichtErreichbar => "nicht-erreichbar",
            Self::KeineLeserechte => "keine-leserechte",
            Self::DoppelterUrsprung => "doppelter-ursprung",
            Self::Bereit => "bereit",
        }
    }
}

/// The state and the effective writing of one source.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Verbunden {
    /// The state.
    pub status: Status,
    /// State `bereit`, `schreiben: true` and a probe that can write.
    pub schreiben: bool,
}

/// The states of all sources; a source fails alone.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Verbindung {
    /// The state per source.
    pub quellen: BTreeMap<String, Verbunden>,
    /// The keys of the ready sources, in the byte order of the keys.
    pub bereit: Vec<String>,
    /// For each source in the state `doppelter-ursprung`, the source that stays ready.
    pub doppelt_von: BTreeMap<String, String>,
}

/// What the decision needs besides the source file.
#[derive(Clone, Copy, Debug)]
pub struct Lage<'a> {
    /// The keys of the servers that the hub of the session runs.
    pub hub_server: &'a BTreeSet<String>,
    /// The keys of the sources whose tool the hub blocks; it counts for sources over MCP only.
    pub gesperrt: &'a BTreeSet<String>,
    /// The result of the probe per source.
    pub proben: &'a BTreeMap<String, Probe>,
    /// The root commits of the repository per git source. An empty set, a missing entry and an entry with a value that is not a
    /// full commit mean: not known, not compared.
    pub ursprung: &'a BTreeMap<String, BTreeSet<String>>,
}

/// Decides the state of every source from the probes and the servers of the hub; no tool is blocked and no origin is known.
#[must_use]
pub fn verbindung(
    quellen: &Quellendatei,
    hub_server: &BTreeSet<String>,
    proben: &BTreeMap<String, Probe>,
) -> Verbindung {
    let leer = BTreeSet::new();
    let keine = BTreeMap::new();
    verbindung_lage(
        quellen,
        &Lage {
            hub_server,
            gesperrt: &leer,
            proben,
            ursprung: &keine,
        },
    )
}

/// The root commits of a probe if they are known: not empty and all full commits.
fn ursprung_bekannt(u: Option<&BTreeSet<String>>) -> Option<&BTreeSet<String>> {
    u.filter(|u| !u.is_empty() && u.iter().all(|c| commit_form(c)))
}

/// Decides the state of every source (section 5). The sources are taken in the byte order of their keys.
#[must_use]
pub fn verbindung_lage(quellen: &Quellendatei, lage: &Lage<'_>) -> Verbindung {
    let mut status: BTreeMap<&str, Status> = BTreeMap::new();
    for (s, q) in &quellen.quellen {
        let p = lage.proben.get(s).copied().unwrap_or_default();
        let mcp = q.art.zugang() == Zugang::Mcp;
        let st = if !q.an {
            Status::Aus
        } else if mcp && !lage.hub_server.contains(q.ort_feld("server")) {
            Status::ServerUnbekannt
        } else if mcp && lage.gesperrt.contains(s) {
            Status::WerkzeugGesperrt
        } else if !p.erreichbar {
            Status::NichtErreichbar
        } else if !p.lesbar {
            Status::KeineLeserechte
        } else {
            Status::Bereit
        };
        status.insert(s, st);
    }
    let mut doppelt_von = BTreeMap::new();
    let mut behalten: Vec<&str> = Vec::new();
    for (s, q) in &quellen.quellen {
        let Some(u) = ursprung_bekannt(lage.ursprung.get(s)) else {
            continue;
        };
        if status[s.as_str()] != Status::Bereit || q.art.zugang() != Zugang::Git {
            continue;
        }
        let abd = abdeckung(q).1;
        let erste = behalten
            .iter()
            .find(|t| {
                ursprung_bekannt(lage.ursprung.get(**t)) == Some(u)
                    && ueberlappt(&abdeckung(&quellen.quellen[**t]).1, &abd)
            })
            .map(|t| (*t).to_owned());
        match erste {
            None => behalten.push(s),
            Some(t) => {
                doppelt_von.insert(s.clone(), t);
                status.insert(s, Status::DoppelterUrsprung);
            }
        }
    }
    let mut aus = BTreeMap::new();
    for (s, q) in &quellen.quellen {
        let st = status[s.as_str()];
        let schreibbar = lage.proben.get(s).is_some_and(|p| p.schreibbar);
        aus.insert(
            s.clone(),
            Verbunden {
                status: st,
                schreiben: st == Status::Bereit && q.schreiben && schreibbar,
            },
        );
    }
    let bereit = aus
        .iter()
        .filter(|(_, v)| v.status == Status::Bereit)
        .map(|(s, _)| s.clone())
        .collect();
    Verbindung {
        quellen: aus,
        bereit,
        doppelt_von,
    }
}
