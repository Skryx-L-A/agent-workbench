//! The states of the anchor service and of the rollout, in closed form. The platform keeps them after R-DIENST (service)
//! or root 0700 (rollout); the core reads and changes them.

use std::collections::BTreeMap;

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
