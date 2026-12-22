//! Route releases per account (contract, section 15.24, addendum 18.12.2026).
//!
//! The IT writes in the company default which account may use which route (field `routenfreigaben`). Without the field every
//! route is open to every account, as before. With the field it is an allowlist: a route without a release for the account is
//! blocked, a local one as well. A release names the route and `alle`, accounts (`konten`) or groups of the identity service
//! (`gruppen`, the pair of source and identifier of 15.23). This module reads the field ([`Routenfreigaben::aus_vorgabe`]) and
//! decides ([`darf`], [`gruppen_des`]). It opens no file and reads no clock: the caller hands in the bytes of `identitaet.json`
//! and the time.
//!
//! SECURITY (fail closed): a group counts only with a valid file of the identity service and a mapping with `datei: true`; a
//! missing, invalid or expired file gives no group. A start without an account gets only the routes with `alle`. No account and
//! no group of a release reaches a line.

use serde_json::Value;

use crate::identitaet::{self, Gruppe};
use crate::katalog::ist_kennung;
use crate::vorgabe::{Firmenvorgabe, ist_konto};

/// The key of the field in the company default.
pub const FELD: &str = "routenfreigaben";
/// At most this many entries (one per route).
pub const EINTRAEGE_MAX: usize = 64;
/// At most this many accounts per entry.
pub const KONTEN_MAX: usize = 4096;

/// One release: the route and who may use it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Freigabe {
    /// The key of the route in the settings file.
    pub route: String,
    /// `true`: every account, also a start without a person.
    pub alle: bool,
    /// The accounts, in the form of the list of admin accounts; an account with `_` at the start gets nothing.
    pub konten: Vec<String>,
    /// The groups of the identity service; `name` never decides.
    pub gruppen: Vec<Gruppe>,
}

/// The field `routenfreigaben`: one release per route, in the order of the file.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Routenfreigaben {
    /// The releases.
    pub eintraege: Vec<Freigabe>,
}

impl Routenfreigaben {
    /// The field of the company default (15.24): `None` without it. A list of at most [`EINTRAEGE_MAX`] objects with
    /// `route` (identifier form, each route once) and, each optional, `alle` (a boolean), `konten` (at most [`KONTEN_MAX`]
    /// accounts, none twice) and `gruppen` (the group form of 15.23.3, each pair once); no other key.
    ///
    /// # Errors
    /// `Err(())` for any other form; the loader makes it `firmenvorgabe.ladefehler`.
    #[allow(clippy::result_unit_err)]
    pub fn aus_vorgabe(inhalt: &Value) -> Result<Option<Routenfreigaben>, ()> {
        let Some(feld) = inhalt.get(FELD) else {
            return Ok(None);
        };
        let liste = feld.as_array().ok_or(())?;
        if liste.len() > EINTRAEGE_MAX {
            return Err(());
        }
        let mut eintraege: Vec<Freigabe> = Vec::with_capacity(liste.len());
        for x in liste {
            let f = freigabe(x).ok_or(())?;
            if eintraege.iter().any(|e| e.route == f.route) {
                return Err(());
            }
            eintraege.push(f);
        }
        Ok(Some(Routenfreigaben { eintraege }))
    }
}

fn freigabe(x: &Value) -> Option<Freigabe> {
    let o = x.as_object()?;
    if o.keys()
        .any(|k| !matches!(k.as_str(), "route" | "alle" | "konten" | "gruppen"))
    {
        return None;
    }
    let route = o.get("route")?.as_str().filter(|r| ist_kennung(r))?;
    let alle = match o.get("alle") {
        None => false,
        Some(w) => w.as_bool()?,
    };
    let mut konten: Vec<String> = Vec::new();
    if let Some(w) = o.get("konten") {
        let l = w.as_array()?;
        if l.len() > KONTEN_MAX {
            return None;
        }
        for k in l {
            let k = k.as_str().filter(|k| ist_konto(k))?;
            if konten.iter().any(|a| a == k) {
                return None;
            }
            konten.push(k.to_owned());
        }
    }
    let gruppen = match o.get("gruppen") {
        None => Vec::new(),
        Some(w) => identitaet::gruppen(w)?,
    };
    Some(Freigabe {
        route: route.to_owned(),
        alle,
        konten,
        gruppen,
    })
}

/// The groups of the account `konto` with the platform id `konto_id` (`uid-<uid>` or `sid-<SID>`, measured by the caller) from
/// the file of the identity service at `jetzt_ms` (15.23.2), only when the company default maps groups (`identitaet.datei`
/// true). The entry of the file must name both, the account and its platform id. Empty without the mapping, without the file,
/// with an invalid or expired file, or for an account the file does not name with this id (fail closed). The check of the file
/// is [`identitaet::pruefen`].
#[must_use]
pub fn gruppen_des(
    vorgabe: &Firmenvorgabe,
    datei: Option<&[u8]>,
    jetzt_ms: i64,
    konto: &str,
    konto_id: &str,
) -> Vec<Gruppe> {
    if vorgabe.identitaet.is_none() {
        return Vec::new();
    }
    identitaet::pruefen(datei, jetzt_ms)
        .ok()
        .and_then(|d| {
            d.konten
                .into_iter()
                .find(|k| k.konto == konto && k.konto_id == konto_id)
        })
        .map(|k| k.gruppen)
        .unwrap_or_default()
}

/// Whether `konto` may use `route` (15.24.3): `freigaben` `None` (no field) frees every route; a route without an entry is
/// blocked; an entry with `alle` frees it; without an account nothing else frees; then the account in `konten` (byte for
/// byte, never one with `_` at the start) or one of `gruppen` (the groups of the account, see [`gruppen_des`]) in the entry.
#[must_use]
pub fn darf(
    freigaben: Option<&Routenfreigaben>,
    route: &str,
    konto: Option<&str>,
    gruppen: &[Gruppe],
) -> bool {
    let Some(f) = freigaben else {
        return true;
    };
    let Some(e) = f.eintraege.iter().find(|e| e.route == route) else {
        return false;
    };
    if e.alle {
        return true;
    }
    let Some(konto) = konto.filter(|k| !k.starts_with('_')) else {
        return false;
    };
    e.konten.iter().any(|k| k == konto)
        || e.gruppen
            .iter()
            .any(|g| gruppen.iter().any(|h| h.gleich(g)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn g(quelle: &str, kennung: &str) -> Gruppe {
        Gruppe {
            quelle: quelle.to_owned(),
            kennung: kennung.to_owned(),
            name: None,
        }
    }

    fn freigaben() -> Routenfreigaben {
        Routenfreigaben::aus_vorgabe(&json!({"routenfreigaben": [
            {"route": "firma", "alle": true},
            {"route": "cloud", "konten": ["konto-p", "_dienst"],
             "gruppen": [{"quelle": "ad-firma", "kennung": "S-1", "name": "ki-cloud"}]},
            {"route": "leer"}
        ]}))
        .expect("valid")
        .expect("present")
    }

    #[test]
    fn without_the_field_every_route_is_free() {
        assert_eq!(
            Routenfreigaben::aus_vorgabe(&json!({"admins": []})),
            Ok(None)
        );
        assert!(darf(None, "cloud", None, &[]));
    }

    #[test]
    fn the_allowlist_decides() {
        let f = freigaben();
        assert!(darf(Some(&f), "firma", None, &[]));
        assert!(darf(Some(&f), "firma", Some("konto-q"), &[]));
        assert!(darf(Some(&f), "cloud", Some("konto-p"), &[]));
        assert!(!darf(Some(&f), "cloud", Some("konto-q"), &[]));
        assert!(!darf(Some(&f), "cloud", None, &[]));
        // an account with `_` at the start gets nothing, as in the list of admins
        assert!(!darf(Some(&f), "cloud", Some("_dienst"), &[]));
        // the group counts by source and identifier, never by name
        assert!(darf(
            Some(&f),
            "cloud",
            Some("konto-q"),
            &[g("ad-firma", "S-1")]
        ));
        assert!(!darf(
            Some(&f),
            "cloud",
            Some("konto-q"),
            &[g("oidc-firma", "S-1")]
        ));
        assert!(!darf(Some(&f), "cloud", None, &[g("ad-firma", "S-1")]));
        // an entry without anybody and a route without an entry block
        assert!(!darf(Some(&f), "leer", Some("konto-p"), &[]));
        assert!(!darf(Some(&f), "laptop", Some("konto-p"), &[]));
        let leer = Routenfreigaben::aus_vorgabe(&json!({"routenfreigaben": []}))
            .expect("valid")
            .expect("present");
        assert!(!darf(Some(&leer), "firma", Some("konto-p"), &[]));
    }

    #[test]
    fn every_form_error_is_a_load_error() {
        let gruppe = json!({"quelle": "q", "kennung": "k"});
        for schlecht in [
            json!({"routenfreigaben": {}}),
            json!({"routenfreigaben": null}),
            json!({"routenfreigaben": [1]}),
            json!({"routenfreigaben": [{"alle": true}]}),
            json!({"routenfreigaben": [{"route": "Cloud"}]}),
            json!({"routenfreigaben": [{"route": "a"}, {"route": "a"}]}),
            json!({"routenfreigaben": [{"route": "a", "alle": "ja"}]}),
            json!({"routenfreigaben": [{"route": "a", "konten": ["Konto"]}]}),
            json!({"routenfreigaben": [{"route": "a", "konten": ["k", "k"]}]}),
            json!({"routenfreigaben": [{"route": "a", "konten": "k"}]}),
            json!({"routenfreigaben": [{"route": "a", "gruppen": [{"name": "nur-name"}]}]}),
            json!({"routenfreigaben": [{"route": "a", "gruppen": [gruppe, gruppe]}]}),
            json!({"routenfreigaben": [{"route": "a", "zone": "z"}]}),
        ] {
            assert_eq!(
                Routenfreigaben::aus_vorgabe(&schlecht),
                Err(()),
                "{schlecht}"
            );
        }
        let viele: Vec<Value> = (0..=EINTRAEGE_MAX)
            .map(|i| json!({"route": format!("r{i}")}))
            .collect();
        assert_eq!(
            Routenfreigaben::aus_vorgabe(&json!({ "routenfreigaben": viele })),
            Err(())
        );
        let gerade: Vec<Value> = (0..EINTRAEGE_MAX)
            .map(|i| json!({"route": format!("r{i}")}))
            .collect();
        assert!(Routenfreigaben::aus_vorgabe(&json!({ "routenfreigaben": gerade })).is_ok());
    }

    #[test]
    fn the_loader_takes_the_field() {
        let v = crate::vorgabe::laden(
            br#"{"admins": ["anna"], "leseklassen": [], "routenfreigaben": [{"route": "firma", "alle": true}]}"#,
        )
        .expect("valid");
        assert_eq!(
            v.routenfreigaben.as_deref().map(|f| f.eintraege.len()),
            Some(1)
        );
        assert!(
            crate::vorgabe::laden(br#"{"admins": [], "leseklassen": [], "routenfreigaben": [{"route": "x", "y": 1}]}"#)
                .is_err()
        );
        assert!(
            crate::vorgabe::laden(br#"{"admins": [], "leseklassen": []}"#)
                .expect("valid")
                .routenfreigaben
                .is_none()
        );
    }

    #[test]
    fn groups_need_mapping_and_valid_file() {
        let ohne = crate::vorgabe::laden(br#"{"admins": [], "leseklassen": []}"#).expect("valid");
        let datei = serde_json::to_vec(&json!({"fassung": 1, "anschluss": "verzeichnis",
            "erstellt": "2026-12-18T08:00:00Z", "gueltig_bis": "2026-12-18T08:15:00Z",
            "konten": [{"konto": "konto-p", "konto_id": "uid-1001",
                        "person": {"aussteller": "https://anmeldung.example/firma", "subjekt": "p"},
                        "gruppen": [{"quelle": "ad-firma", "kennung": "S-1"}]}]}))
        .expect("bytes");
        let jetzt = identitaet::zeit_ms("2026-12-18T08:05:00Z").expect("time");
        let spaeter = identitaet::zeit_ms("2026-12-18T08:15:00Z").expect("time");
        assert_eq!(
            gruppen_des(&ohne, Some(&datei), jetzt, "konto-p", "uid-1001"),
            Vec::<Gruppe>::new()
        );
        let mit = crate::vorgabe::laden(
            br#"{"admins": [], "leseklassen": [], "identitaet": {"datei": true}}"#,
        )
        .expect("valid");
        assert_eq!(
            gruppen_des(&mit, Some(&datei), jetzt, "konto-p", "uid-1001"),
            vec![g("ad-firma", "S-1")]
        );
        // another platform id, another account, an expired file, no file, a broken file: no group
        assert_eq!(
            gruppen_des(&mit, Some(&datei), jetzt, "konto-p", "uid-1002"),
            Vec::<Gruppe>::new()
        );
        assert_eq!(
            gruppen_des(&mit, Some(&datei), jetzt, "konto-q", "uid-1001"),
            Vec::<Gruppe>::new()
        );
        assert_eq!(
            gruppen_des(&mit, Some(&datei), spaeter, "konto-p", "uid-1001"),
            Vec::<Gruppe>::new()
        );
        assert_eq!(
            gruppen_des(&mit, None, jetzt, "konto-p", "uid-1001"),
            Vec::<Gruppe>::new()
        );
        assert_eq!(
            gruppen_des(&mit, Some(b"kein json"), jetzt, "konto-p", "uid-1001"),
            Vec::<Gruppe>::new()
        );
    }
}
