//! The model list of the target `copilot` (contract `rust/spec/modellwahl`, sections 1 to 3; contract `halter`, section 4,
//! "Modellliste ablegen"; decision of the orchestrator, 28.11.2026): the holder measures every answer of `GET /models` at a
//! target that holds `anmeldung.copilot`, with or without the switch `erststart_antwortform`, and lays the list down as a
//! file. Next to it lies the model of the last request ("zuletzt angefragt"). Each target has its own list and its own
//! file "zuletzt" (`copilot-<ziel>.json`, `copilot-<ziel>.zuletzt.json`; decision of the orchestrator, 29.11.2026); a target
//! whose name breaks [`ziel_gilt`] gets no file.
//!
//! The list is built only from the values the line of the answer form already let through ([`crate::antwortform::werte`]:
//! the token check first, then the word form), then the name rule of contract `modellwahl` (section 2) once more. Every
//! other value is a word of a fixed list. No key, no token, no head and no text of the answer stand in a file.
//!
//! The files are written atomically (a new file with a dot at the start, `fsync`, `renameat`, `fsync` of the folder) in the
//! folder `modellwahl` next to the folder of the chain, 0700, each file 0600. A failed write gives the caller a class of a
//! fixed list; the holder then writes a journal line and goes on (fail closed: without a file the readers see
//! `nicht_geprueft`).

use std::collections::BTreeMap;

use serde_json::{Value, json};

use crate::antwortform::{Modell, STUFEN, Stufen, TEIL_MAX, TOKEN_PRAEFIXE, WOERTER};

/// The name of the secret of a target whose `GET /models` the holder measures.
pub const SCHLUESSEL: &str = "anmeldung.copilot";
/// The harness and the provider of the list.
pub const ANBIETER: &str = "copilot";
/// The source of the list.
pub const QUELLE: &str = "halter-get-models";
/// The folder of the files, next to the folder of the chain.
pub const ORDNER: &str = "modellwahl";
/// The end of the name of the file "zuletzt angefragt"; a target name never ends with it (see [`ziel_gilt`]).
pub const ZULETZT_ENDE: &str = ".zuletzt";
/// The class of a failed write for a target whose name breaks [`ziel_gilt`] (or holds a held value): no file.
pub const NAME_UNGUELTIG: &str = "name";

/// `true` if `ziel` (a name of a target in `halter.json`) may stand in a file name (contract `modellwahl`, section 1,
/// "Ort"; decision of the orchestrator, 29.11.2026): the form `^[a-z0-9][a-z0-9._-]{0,63}$` (so no `/`, no NUL, no capital and
/// no dot at the start), no `..`, no end [`ZULETZT_ENDE`] (the list of `x.zuletzt` would hit the file "zuletzt" of `x`),
/// no start of [`TOKEN_PRAEFIXE`], no word of [`WOERTER`] and no part between two of `.`, `_`, `-` longer than
/// [`TEIL_MAX`].
#[must_use]
pub fn ziel_gilt(ziel: &str) -> bool {
    crate::form::ist_kennung(ziel)
        && !ziel.contains("..")
        && !ziel.ends_with(ZULETZT_ENDE)
        && !TOKEN_PRAEFIXE.iter().any(|p| ziel.starts_with(p))
        && !WOERTER.iter().any(|w| ziel.contains(w))
        && ziel.split(['.', '_', '-']).all(|t| t.len() <= TEIL_MAX)
}

/// The file of the list of `ziel` (`copilot-<ziel>.json`), `None` if the name breaks [`ziel_gilt`].
#[must_use]
pub fn liste_datei(ziel: &str) -> Option<String> {
    ziel_gilt(ziel).then(|| format!("{ANBIETER}-{ziel}.json"))
}

/// The file "zuletzt angefragt" of `ziel` (`copilot-<ziel>.zuletzt.json`), `None` if the name breaks [`ziel_gilt`].
#[must_use]
pub fn zuletzt_datei(ziel: &str) -> Option<String> {
    ziel_gilt(ziel).then(|| format!("{ANBIETER}-{ziel}{ZULETZT_ENDE}.json"))
}
/// Most entries of a list.
pub const MODELLE_MAX: usize = 200;
/// Most bytes of a name (the form of `modell` in contract 1).
pub const NAME_MAX: usize = 128;
/// The separators of a name besides letters and digits.
pub const TRENNER: &[u8] = b"._:/@+-";
/// The reason of a list without a usable answer: the target failed before its head.
pub const NICHT_ERREICHBAR: &str = "quelle_nicht_erreichbar";
/// The reason of a list without a usable answer: status, form, leak hit or a broken body.
pub const UNGUELTIG: &str = "antwort_ungueltig";
/// The reason of a list whose target answered 401 or 403 (decision of the orchestrator, 29.11.2026; measured in the run with
/// an account of 29.11.2026).
pub const NICHT_BERECHTIGT: &str = "nicht_berechtigt";
/// The statuses of [`NICHT_BERECHTIGT`].
pub const STATUS_NICHT_BERECHTIGT: [u16; 2] = [401, 403];

/// The reason of a list `nicht_geprueft` for an answer with `status` that the holder read to its end:
/// [`NICHT_BERECHTIGT`] for 401 and 403, else [`UNGUELTIG`].
#[must_use]
pub fn grund_ohne_liste(status: u16) -> &'static str {
    if STATUS_NICHT_BERECHTIGT.contains(&status) {
        NICHT_BERECHTIGT
    } else {
        UNGUELTIG
    }
}

/// `true` if `name` passes the name rule of contract `modellwahl` (section 2): 1 to [`NAME_MAX`] bytes of
/// `[A-Za-z0-9._:/@+-]`, no start of [`TOKEN_PRAEFIXE`] and no word of [`WOERTER`] (any case), no part between two
/// separators longer than [`TEIL_MAX`].
#[must_use]
pub fn name_gilt(name: &str) -> bool {
    let klein = name.to_ascii_lowercase();
    (1..=NAME_MAX).contains(&name.len())
        && name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || TRENNER.contains(&b))
        && !TOKEN_PRAEFIXE.iter().any(|p| klein.starts_with(p))
        && !WOERTER.iter().any(|w| klein.contains(w))
        && name
            .as_bytes()
            .split(|b| TRENNER.contains(b))
            .all(|t| t.len() <= TEIL_MAX)
}

/// `verfuegbar` and `grund` of one model (contract `modellwahl`, section 3, "Abbildung", and the table of reasons).
#[must_use]
pub fn verfuegbar(m: &Modell) -> (&'static str, Option<&'static str>) {
    match (m.zustand, m.picker) {
        (None, _) => ("nicht_geprueft", Some("policy_fehlt")),
        (Some("disabled"), _) => ("nein", Some("policy_disabled")),
        (Some("enabled"), None) => ("nicht_geprueft", Some("picker_fehlt")),
        (Some("enabled"), Some(false)) => ("nein", Some("picker_aus")),
        (Some("enabled"), Some(true)) => ("ja", None),
        (Some(_), _) => ("nein", Some("policy_anderer")),
    }
}

/// `efforts` of one model: `[]` if the field is missing, `null` for another form, else the levels of the holder in their
/// order; [`crate::antwortform::ANDERER`] never stands in the list.
#[must_use]
pub fn efforts(m: &Modell) -> Value {
    match &m.stufen {
        Stufen::Fehlt => json!([]),
        Stufen::Anders => Value::Null,
        Stufen::Liste(l) => json!(
            STUFEN
                .iter()
                .copied()
                .filter(|s| l.contains(s))
                .collect::<Vec<_>>()
        ),
    }
}

/// The name of the secret of the gateway of the company (contract `halter`, addendum "Gateway-Schlüssel im Halter",
/// 18.12.2026). Its own query asks `GET <praefix>/v1/models`, and its list has the form of a local measurement.
pub const GATEWAY_SCHLUESSEL: &str = "anmeldung.gateway";
/// The path of the own query at the gateway; no other is ever sent there.
pub const GATEWAY_PFAD: &str = "/v1/models";
/// The harness of a list of the gateway (contract `modellwahl`, section 3, "Gateway über den Halter").
pub const GATEWAY_HARNESS: &str = "pi";
/// The provider of a list of the gateway.
pub const GATEWAY_ANBIETER: &str = "wb-lokal";
/// The source of a list of the gateway: the answer of `GET /v1/models`.
pub const GATEWAY_QUELLE: &str = "lokal-v1-models";

/// The file of the list of the gateway `ziel` (`pi-<ziel>.json`), `None` if the name breaks [`ziel_gilt`].
#[must_use]
pub fn gateway_liste_datei(ziel: &str) -> Option<String> {
    ziel_gilt(ziel).then(|| format!("{GATEWAY_HARNESS}-{ziel}.json"))
}

/// A list of the gateway `nicht_geprueft` with `grund` at `gemessen_ms`.
#[must_use]
pub fn gateway_ohne_messung(grund: &str, gemessen_ms: Option<i64>) -> Value {
    json!({
        "fassung": 1, "harness": GATEWAY_HARNESS, "anbieter": GATEWAY_ANBIETER, "quelle": GATEWAY_QUELLE,
        "stand": "nicht_geprueft", "grund": grund, "gemessen_ms": gemessen_ms, "verworfen": 0, "abgeschnitten": false,
        "modelle": [],
    })
}

/// The list of the gateway from one answer of `GET /v1/models` with `status` and the whole `koerper`, measured at
/// `gemessen_ms` (the rule of a local measurement, contract `modellwahl`, section 3, "Abbildung"): 401 and 403 are
/// [`NICHT_BERECHTIGT`]; another status than 200, a body that is no strict JSON object or has no list `data` is
/// [`UNGUELTIG`]. Each entry with a text `id` that passes [`name_gilt`] and stands there the first time is a model with
/// `verfuegbar` `ja` and no efforts; every other entry counts in `verworfen`; after [`MODELLE_MAX`] models the list is
/// cut.
#[must_use]
pub fn gateway_liste(status: u16, koerper: &[u8], gemessen_ms: i64) -> Value {
    if STATUS_NICHT_BERECHTIGT.contains(&status) {
        return gateway_ohne_messung(NICHT_BERECHTIGT, Some(gemessen_ms));
    }
    let daten = (status == 200)
        .then(|| crate::json::streng_lesen(koerper))
        .flatten()
        .and_then(|v| v.get("data").and_then(Value::as_array).cloned());
    let Some(daten) = daten else {
        return gateway_ohne_messung(UNGUELTIG, Some(gemessen_ms));
    };
    let mut namen: Vec<&str> = Vec::new();
    let (mut verworfen, mut abgeschnitten) = (0_u64, false);
    for e in &daten {
        let Some(name) = e
            .get("id")
            .and_then(Value::as_str)
            .filter(|n| name_gilt(n) && !namen.contains(n))
        else {
            verworfen += 1;
            continue;
        };
        if namen.len() == MODELLE_MAX {
            abgeschnitten = true;
            break;
        }
        namen.push(name);
    }
    let modelle: Vec<Value> = namen
        .iter()
        .map(|n| json!({"modell": n, "verfuegbar": "ja", "grund": null, "efforts": null}))
        .collect();
    json!({
        "fassung": 1, "harness": GATEWAY_HARNESS, "anbieter": GATEWAY_ANBIETER, "quelle": GATEWAY_QUELLE,
        "stand": "gemessen", "grund": null, "gemessen_ms": gemessen_ms, "verworfen": verworfen,
        "abgeschnitten": abgeschnitten, "modelle": modelle,
    })
}

/// A list `nicht_geprueft` with `grund` at `gemessen_ms` (`null` only for `keine_messung`).
#[must_use]
pub fn ohne_messung(grund: &str, gemessen_ms: Option<i64>) -> Value {
    json!({
        "fassung": 1, "harness": ANBIETER, "anbieter": ANBIETER, "quelle": QUELLE, "stand": "nicht_geprueft",
        "grund": grund, "gemessen_ms": gemessen_ms, "verworfen": 0, "abgeschnitten": false, "modelle": [],
    })
}

/// The answer of one `GET /models` as the holder read it: the status, the form of the line and, only for the form
/// `json`, the models with their values, how many names the holder dropped already (`wert_verworfen` and doubles) and
/// whether it cut the names at 200.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Antwort<'a> {
    /// HTTP status of the target.
    pub status: u16,
    /// `json`, `kein_json`, `zu_gross` or `geheimnis`.
    pub form: &'a str,
    /// The models of the line in byte order.
    pub modelle: &'a BTreeMap<String, Modell>,
    /// Names the holder dropped before the list.
    pub verworfen: u64,
    /// More than 200 names passed the holder.
    pub abgeschnitten: bool,
}

/// The list of contract `modellwahl` (section 1) for `antwort`, measured at `gemessen_ms`. A status other than 200 or a
/// form other than `json` gives `nicht_geprueft` with the reason of [`grund_ohne_liste`]. A name that breaks the name rule falls out whole
/// and counts in `verworfen`; after [`MODELLE_MAX`] entries the list is `abgeschnitten` and no further name counts.
#[must_use]
pub fn liste(antwort: &Antwort<'_>, gemessen_ms: i64) -> Value {
    if antwort.status != 200 || antwort.form != "json" {
        return ohne_messung(grund_ohne_liste(antwort.status), Some(gemessen_ms));
    }
    let mut verworfen = antwort.verworfen;
    let mut abgeschnitten = antwort.abgeschnitten;
    let mut modelle = Vec::new();
    for (name, m) in antwort.modelle {
        if !name_gilt(name) {
            verworfen += 1;
            continue;
        }
        if modelle.len() == MODELLE_MAX {
            abgeschnitten = true;
            break;
        }
        let (v, grund) = verfuegbar(m);
        modelle
            .push(json!({"modell": name, "verfuegbar": v, "grund": grund, "efforts": efforts(m)}));
    }
    json!({
        "fassung": 1, "harness": ANBIETER, "anbieter": ANBIETER, "quelle": QUELLE, "stand": "gemessen", "grund": null,
        "gemessen_ms": gemessen_ms, "verworfen": verworfen, "abgeschnitten": abgeschnitten, "modelle": modelle,
    })
}

/// The list of [`liste`] for what the holder read of the copy of one answer of `GET /models` with `status`
/// ([`crate::antwortform::Sammler::lesen`]), the same for a measurement of the CLI and the own query: `verworfen` starts
/// with the values the holder dropped and every double name.
#[must_use]
pub fn liste_aus(g: &crate::antwortform::Gelesen, status: u16, gemessen_ms: i64) -> Value {
    let w = &g.werte;
    let antwort = Antwort {
        status,
        form: g.form,
        modelle: &w.modelle,
        verworfen: w.verworfen + w.doppelt,
        abgeschnitten: w.abgeschnitten,
    };
    liste(&antwort, gemessen_ms)
}

/// The file "zuletzt angefragt" of the target `ziel` (a name that passed [`ziel_gilt`]): `modell` is an entry of the
/// measured list or [`crate::antwortform::ANDERER`] (contract `halter`, section 4, "Modell der Anfrage"), never a text of
/// the request.
#[must_use]
pub fn zuletzt(ziel: &str, modell: &str, gemessen_ms: i64) -> Value {
    json!({"fassung": 1, "ziel": ziel, "modell": modell, "gemessen_ms": gemessen_ms})
}

/// The bytes of a file: the canonical JSON (RFC 8785) and one LF.
#[must_use]
pub fn inhalt(wert: &Value) -> Vec<u8> {
    let mut b = crate::json::kanonisch(wert)
        .unwrap_or_default()
        .into_bytes();
    b.push(b'\n');
    b
}

/// The journal line of a failed write.
pub const FEHLER_PRAEFIX: &str = "halter.modellwahl_fehler: ";

/// The journal line of a failed write of `datei` (`liste` or `zuletzt`) with the class `klasse` (`ordner`, `ein_ausgabe`
/// or [`NAME_UNGUELTIG`]): [`FEHLER_PRAEFIX`] and the canonical JSON object with exactly these two, then LF. No path, no
/// name, no content.
#[must_use]
pub fn fehler_zeile(datei: &str, klasse: &str) -> String {
    let w = json!({ "datei": datei, "klasse": klasse });
    format!(
        "{FEHLER_PRAEFIX}{}\n",
        crate::json::kanonisch(&w).unwrap_or_default()
    )
}

/// The rule of the folder `modellwahl` after `fstat`: a folder of `uid` with exactly 0700.
#[cfg(unix)]
#[must_use]
pub fn ordner_ok(modus: rustix::fs::RawMode, eigner: u32, uid: u32) -> bool {
    rustix::fs::FileType::from_raw_mode(modus) == rustix::fs::FileType::Directory
        && eigner == uid
        && modus & 0o7777 == 0o700
}

/// The rule of a file of the readers after `fstat` (section 4, "Leser"): a regular file of `uid` with exactly 0600.
#[cfg(unix)]
#[must_use]
pub fn datei_ok(modus: rustix::fs::RawMode, eigner: u32, uid: u32) -> bool {
    rustix::fs::FileType::from_raw_mode(modus) == rustix::fs::FileType::RegularFile
        && eigner == uid
        && modus & 0o7777 == 0o600
}

/// Most bytes the holder reads of a file of the list (a list of 200 entries has about 50 KB).
pub const LESEN_MAX: usize = 262_144;

#[cfg(unix)]
pub use ablage::Ablage;

#[cfg(unix)]
mod ablage {
    use std::io::{Read, Write};
    use std::path::{Path, PathBuf};
    use std::sync::Mutex;

    use rustix::fd::OwnedFd;
    use rustix::fs::{
        AtFlags, Mode, OFlags, fchmod, fstat, fsync, mkdirat, openat, renameat, unlinkat,
    };
    use rustix::io::Errno;

    use super::{LESEN_MAX, ORDNER, datei_ok, ordner_ok};

    /// The class of a failed write: the folder is missing, a link, of another owner or of another mode.
    pub const ORDNER_FEHLT: &str = "ordner";
    /// The class of a failed write: making, writing, syncing or renaming the file failed.
    pub const EIN_AUSGABE: &str = "ein_ausgabe";

    /// The folder `modellwahl` of the holder and the lock that orders the writes of all connections.
    #[derive(Debug)]
    pub struct Ablage {
        oben: Option<PathBuf>,
        uid: u32,
        sperre: Mutex<()>,
    }

    impl Ablage {
        /// The folder `modellwahl` next to the folder of the chain `kette` (the same parent), of `uid`.
        #[must_use]
        pub fn neben(kette: &Path, uid: u32) -> Self {
            Ablage {
                oben: kette.parent().map(Path::to_path_buf),
                uid,
                sperre: Mutex::new(()),
            }
        }

        /// The path of the folder, `None` if the chain has no parent.
        #[must_use]
        pub fn ordner(&self) -> Option<PathBuf> {
            self.oben.as_ref().map(|o| o.join(ORDNER))
        }

        /// The folder, made with 0700 if missing; then no link, of the own uid, exactly 0700.
        fn oeffnen(&self, anlegen: bool) -> Result<OwnedFd, &'static str> {
            let ordner = OFlags::RDONLY
                .union(OFlags::DIRECTORY)
                .union(OFlags::NOFOLLOW)
                .union(OFlags::CLOEXEC);
            let oben = self.oben.as_ref().ok_or(ORDNER_FEHLT)?;
            let oben =
                openat(rustix::fs::CWD, oben, ordner, Mode::empty()).map_err(|_| ORDNER_FEHLT)?;
            if anlegen {
                match mkdirat(&oben, ORDNER, Mode::from_raw_mode(0o700)) {
                    Ok(()) | Err(Errno::EXIST) => {}
                    Err(_) => return Err(ORDNER_FEHLT),
                }
            }
            let d = openat(&oben, ORDNER, ordner, Mode::empty()).map_err(|_| ORDNER_FEHLT)?;
            let st = fstat(&d).map_err(|_| ORDNER_FEHLT)?;
            if !ordner_ok(st.st_mode, st.st_uid, self.uid) {
                return Err(ORDNER_FEHLT);
            }
            Ok(d)
        }

        /// Writes `inhalt` as `name` atomically: the new file `.<name>.neu` (a rest goes first) with `O_EXCL`,
        /// `O_NOFOLLOW` and 0600, write, `fsync`, `renameat` onto `name`, `fsync` of the folder. On an error the new
        /// file is removed and the class is returned.
        ///
        /// # Errors
        /// [`ORDNER_FEHLT`] or [`EIN_AUSGABE`].
        pub fn schreiben(&self, name: &str, inhalt: &[u8]) -> Result<(), &'static str> {
            let _reihe = self.sperre.lock().map_err(|_| EIN_AUSGABE)?;
            let d = self.oeffnen(true)?;
            let neu = format!(".{name}.neu");
            match unlinkat(&d, neu.as_str(), AtFlags::empty()) {
                Ok(()) | Err(Errno::NOENT) => {}
                Err(_) => return Err(EIN_AUSGABE),
            }
            let f = openat(
                &d,
                neu.as_str(),
                OFlags::WRONLY
                    .union(OFlags::CREATE)
                    .union(OFlags::EXCL)
                    .union(OFlags::NOFOLLOW)
                    .union(OFlags::CLOEXEC),
                Mode::from_raw_mode(0o600),
            )
            .map_err(|_| EIN_AUSGABE)?;
            let geschrieben = fchmod(&f, Mode::from_raw_mode(0o600))
                .map_err(std::io::Error::from)
                .and_then(|()| {
                    let mut datei = std::fs::File::from(f);
                    datei.write_all(inhalt)?;
                    datei.sync_all()
                })
                .is_ok()
                && renameat(&d, neu.as_str(), &d, name).is_ok();
            if !geschrieben {
                let _ = unlinkat(&d, neu.as_str(), AtFlags::empty());
                return Err(EIN_AUSGABE);
            }
            fsync(&d).map_err(|_| EIN_AUSGABE)
        }

        /// The bytes of `name` by the rule of the readers (section 4, "Leser"): the folder passes [`ordner_ok`] and is
        /// no link, the file is no link and passes [`datei_ok`], at most [`LESEN_MAX`] bytes. Else `None`; the folder is
        /// never made.
        #[must_use]
        pub fn lesen(&self, name: &str) -> Option<Vec<u8>> {
            let d = self.oeffnen(false).ok()?;
            let fd = openat(
                &d,
                name,
                OFlags::RDONLY
                    .union(OFlags::NOFOLLOW)
                    .union(OFlags::CLOEXEC)
                    .union(OFlags::NONBLOCK),
                Mode::empty(),
            )
            .ok()?;
            let st = fstat(&fd).ok()?;
            if !datei_ok(st.st_mode, st.st_uid, self.uid) {
                return None;
            }
            let mut b = Vec::new();
            std::fs::File::from(fd)
                .take(LESEN_MAX as u64 + 1)
                .read_to_end(&mut b)
                .ok()?;
            (b.len() <= LESEN_MAX).then_some(b)
        }

        /// Removes `name` after a failed write, so that no older file stays valid; only in a folder that passes the
        /// rule, never through a link. `true` if the folder passes the rule and no file `name` is left in it.
        pub fn entfernen(&self, name: &str) -> bool {
            let Ok(_reihe) = self.sperre.lock() else {
                return false;
            };
            self.oeffnen(false).is_ok_and(|d| {
                matches!(
                    unlinkat(&d, name, AtFlags::empty()),
                    Ok(()) | Err(Errno::NOENT)
                )
            })
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::antwortform::ANDERER;

    /// A model of the line from its object in a case file (the form of `modelle` in the line of the holder).
    fn aus_zeile(e: &Value) -> Modell {
        let fest = |w: &Value, liste: &[&'static str]| -> Option<&'static str> {
            w.as_str()
                .map(|t| liste.iter().copied().find(|l| *l == t).unwrap_or(ANDERER))
        };
        let stufen = match &e["capabilities.supports.reasoning_effort"] {
            Value::Null => Stufen::Fehlt,
            Value::Array(l) => Stufen::Liste(l.iter().filter_map(|x| fest(x, &STUFEN)).collect()),
            _ => Stufen::Anders,
        };
        Modell {
            zustand: fest(&e["policy.state"], &crate::antwortform::ZUSTAENDE),
            stufen,
            picker: e["model_picker_enabled"].as_bool(),
        }
    }

    fn fall_liste(fall: &Value) -> Value {
        let jetzt = fall["gemessen_ms"].as_i64().unwrap_or(0);
        let a = &fall["antwort"];
        if a.is_null() {
            return ohne_messung("keine_messung", None);
        }
        let modelle: BTreeMap<String, Modell> = a["modelle"]
            .as_object()
            .expect("modelle")
            .iter()
            .map(|(n, e)| (n.clone(), aus_zeile(e)))
            .collect();
        let status = u16::try_from(a["status"].as_u64().expect("status")).expect("status");
        liste(
            &Antwort {
                status,
                form: a["form"].as_str().expect("form"),
                modelle: &modelle,
                verworfen: 0,
                abgeschnitten: false,
            },
            jetzt,
        )
    }

    /// Every case `messung-copilot-*` of contract `modellwahl`: the list the holder builds equals the expected one.
    #[test]
    fn faelle_messung_copilot() {
        let wurzel = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../spec/modellwahl");
        let mut zahl = 0;
        for e in std::fs::read_dir(wurzel.join("faelle")).expect("cases") {
            let p = e.expect("entry").path();
            let name = p
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or("")
                .to_owned();
            if !name.starts_with("messung-copilot-") {
                continue;
            }
            let fall: Value =
                serde_json::from_slice(&std::fs::read(&p).expect("case")).expect("JSON");
            let erwartet: Value = serde_json::from_slice(
                &std::fs::read(wurzel.join("erwartet").join(&name)).expect("expected"),
            )
            .expect("JSON");
            assert_eq!(fall_liste(&fall), erwartet["liste"], "{name}");
            zahl += 1;
        }
        assert_eq!(zahl, 10, "the ten copilot cases of the contract");
    }

    fn modell(zustand: Option<&'static str>, picker: Option<bool>, stufen: Stufen) -> Modell {
        Modell {
            zustand,
            stufen,
            picker,
        }
    }

    #[test]
    fn jeder_grund_der_tabelle() {
        let f = || Stufen::Fehlt;
        assert_eq!(
            verfuegbar(&modell(None, Some(true), f())),
            ("nicht_geprueft", Some("policy_fehlt"))
        );
        assert_eq!(
            verfuegbar(&modell(Some("disabled"), Some(true), f())),
            ("nein", Some("policy_disabled"))
        );
        assert_eq!(
            verfuegbar(&modell(Some("enabled"), None, f())),
            ("nicht_geprueft", Some("picker_fehlt"))
        );
        assert_eq!(
            verfuegbar(&modell(Some("enabled"), Some(false), f())),
            ("nein", Some("picker_aus"))
        );
        assert_eq!(
            verfuegbar(&modell(Some("enabled"), Some(true), f())),
            ("ja", None)
        );
        assert_eq!(
            verfuegbar(&modell(Some(ANDERER), Some(true), f())),
            ("nein", Some("policy_anderer"))
        );
        assert_eq!(
            verfuegbar(&modell(Some(ANDERER), None, f())),
            ("nein", Some("policy_anderer"))
        );
        assert_eq!(efforts(&modell(None, None, Stufen::Fehlt)), json!([]));
        assert_eq!(efforts(&modell(None, None, Stufen::Anders)), Value::Null);
        assert_eq!(
            efforts(&modell(
                None,
                None,
                Stufen::Liste(vec!["low", "max", ANDERER])
            )),
            json!(["low", "max"])
        );
    }

    /// The name rule, each part alone, with a counter check that passes.
    #[test]
    fn namensregel() {
        let teil19 = "a".repeat(19);
        let lang = "a-".repeat(64);
        assert_eq!(lang.len(), 128);
        for n in [
            "gpt-6-luna",
            "qwen3:8b",
            "huihui_ai/x@1+2",
            teil19.as_str(),
            lang.as_str(),
            "x-gho_1",
            "a",
        ] {
            assert!(name_gilt(n), "{n}");
        }
        let teil20 = "a".repeat(20);
        let zu_lang = format!("{lang}a");
        for n in [
            "",
            zu_lang.as_str(),
            teil20.as_str(),
            "a:bbbbbbbbbbbbbbbbbbbbbb",
            "mit leer",
            "gpt-6\u{e4}",
            "GHO_x",
            "ghu_1",
            "ghp_1",
            "ghs_1",
            "ghr_1",
            "github_pat_1",
            "SK-1",
            "a-Token",
            "secret",
            "apikey",
            "x-session",
            "credential-1",
        ] {
            assert!(!name_gilt(n), "{n}");
        }
    }

    /// The list of a measured answer: the dropped names of the holder add to `verworfen`, its cut stays, and with
    /// more than 200 valid names the list stops at 200.
    #[test]
    fn liste_zaehlt_und_schneidet() {
        let mut m = BTreeMap::new();
        for i in 0..=MODELLE_MAX {
            m.insert(
                format!("m-{i:03}"),
                modell(Some("enabled"), Some(true), Stufen::Fehlt),
            );
        }
        m.insert(
            "ghp_kurz".into(),
            modell(Some("enabled"), Some(true), Stufen::Fehlt),
        );
        let a = |modelle, verworfen, abgeschnitten| Antwort {
            status: 200,
            form: "json",
            modelle,
            verworfen,
            abgeschnitten,
        };
        let l = liste(&a(&m, 3, false), 7);
        assert_eq!(l["modelle"].as_array().expect("list").len(), MODELLE_MAX);
        assert_eq!(l["abgeschnitten"], json!(true));
        assert_eq!(
            l["verworfen"], 4,
            "three of the holder and one of the rule before the cut"
        );
        assert_eq!(l["gemessen_ms"], 7);
        let mut klein = BTreeMap::new();
        klein.insert(
            "m-1".to_owned(),
            modell(Some("enabled"), Some(true), Stufen::Fehlt),
        );
        let l = liste(&a(&klein, 0, true), 7);
        assert_eq!(l["abgeschnitten"], json!(true));
        assert_eq!(l["verworfen"], 0);
        let l = liste(&a(&klein, 0, false), 7);
        assert_eq!(l["abgeschnitten"], json!(false));
        assert_eq!(l["stand"], "gemessen");
        assert_eq!(l["grund"], Value::Null);
        for (status, form) in [
            (200, "kein_json"),
            (200, "zu_gross"),
            (200, "geheimnis"),
            (201, "json"),
            (404, "json"),
        ] {
            let l = liste(
                &Antwort {
                    status,
                    form,
                    modelle: &klein,
                    verworfen: 0,
                    abgeschnitten: false,
                },
                9,
            );
            assert_eq!(l, ohne_messung(UNGUELTIG, Some(9)), "{status} {form}");
        }
        // 401 and 403 are `nicht_berechtigt` in every form, the statuses next to them stay `antwort_ungueltig` (decision
        // of the orchestrator, 29.11.2026)
        for (status, grund) in [
            (400, UNGUELTIG),
            (401, NICHT_BERECHTIGT),
            (402, UNGUELTIG),
            (403, NICHT_BERECHTIGT),
            (404, UNGUELTIG),
            (500, UNGUELTIG),
        ] {
            for form in ["json", "kein_json", "zu_gross", "geheimnis"] {
                let l = liste(
                    &Antwort {
                        status,
                        form,
                        modelle: &klein,
                        verworfen: 0,
                        abgeschnitten: false,
                    },
                    9,
                );
                assert_eq!(l, ohne_messung(grund, Some(9)), "{status} {form}");
            }
            assert_eq!(grund_ohne_liste(status), grund, "{status}");
        }
        assert_eq!(grund_ohne_liste(200), UNGUELTIG);
    }

    #[test]
    fn zeilen_und_inhalt() {
        assert_eq!(
            fehler_zeile("liste", "ordner"),
            "halter.modellwahl_fehler: {\"datei\":\"liste\",\"klasse\":\"ordner\"}\n"
        );
        assert_eq!(
            inhalt(&zuletzt("api.individual.githubcopilot.com", "gpt-6-luna", 5)),
            b"{\"fassung\":1,\"gemessen_ms\":5,\"modell\":\"gpt-6-luna\",\"ziel\":\"api.individual.githubcopilot.com\"}\n"
        );
    }

    /// The name rule of a target in a file name (contract `modellwahl`, section 1, "Ort"): each part alone, with names
    /// that pass; a name that breaks it gives no file.
    #[test]
    fn zielname_im_dateinamen() {
        let teil19 = "a".repeat(19);
        let lang = "a-".repeat(31) + "ab";
        assert_eq!(lang.len(), 64);
        for n in [
            "copilot",
            "api.individual.githubcopilot.com",
            "api.business.githubcopilot.com",
            "ziel-2",
            "a_b",
            "0",
            teil19.as_str(),
            lang.as_str(),
            "x.zuletzt-a",
        ] {
            assert!(ziel_gilt(n), "{n}");
            assert_eq!(liste_datei(n), Some(format!("copilot-{n}.json")), "{n}");
            assert_eq!(
                zuletzt_datei(n),
                Some(format!("copilot-{n}.zuletzt.json")),
                "{n}"
            );
        }
        let teil20 = "a".repeat(20);
        let zu_lang = format!("{lang}a");
        for n in [
            "",
            "a/b",
            "../a",
            "a/../b",
            "..",
            "a..b",
            ".a",
            "-a",
            "_a",
            "A",
            "api.Example",
            "a b",
            "a\0b",
            "a:b",
            "a@b",
            "x.zuletzt",
            "gho_a",
            "ghu_a",
            "github_pat_a",
            "sk-a",
            "a.token.b",
            "secret",
            "monkey",
            "a-session",
            "credential",
            teil20.as_str(),
            zu_lang.as_str(),
        ] {
            assert!(!ziel_gilt(n), "{n:?}");
            assert_eq!(liste_datei(n), None, "{n:?}");
            assert_eq!(zuletzt_datei(n), None, "{n:?}");
        }
        // the list of one target never hits the file "zuletzt" of another
        assert_ne!(liste_datei("x.zuletzt"), zuletzt_datei("x"));
    }

    #[cfg(unix)]
    mod datei {
        use std::os::unix::fs::{MetadataExt, PermissionsExt};

        use super::super::*;

        const LISTE: &str = "copilot-copilot.json";
        const ZULETZT: &str = "copilot-copilot.zuletzt.json";

        fn wurzel(name: &str) -> std::path::PathBuf {
            let w = std::env::temp_dir()
                .join(format!("halter-modellwahl-{name}-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&w);
            std::fs::create_dir_all(w.join("protokoll")).expect("root");
            w
        }

        fn uid() -> u32 {
            rustix::process::getuid().as_raw()
        }

        /// The folder is made with 0700, the file has 0600, a second write replaces the first, no new file is left.
        #[test]
        fn schreibt_atomar_mit_rechten() {
            let w = wurzel("atomar");
            let a = Ablage::neben(&w.join("protokoll"), uid());
            assert_eq!(a.ordner(), Some(w.join(ORDNER)));
            a.schreiben(LISTE, b"eins\n").expect("first");
            let o = std::fs::metadata(w.join(ORDNER)).expect("folder");
            assert_eq!(o.permissions().mode() & 0o7777, 0o700);
            let d = std::fs::symlink_metadata(w.join(ORDNER).join(LISTE)).expect("file");
            assert!(d.file_type().is_file());
            assert_eq!(d.permissions().mode() & 0o7777, 0o600);
            assert_eq!(d.uid(), uid());
            let ino = d.ino();
            a.schreiben(LISTE, b"zwei\n").expect("second");
            let d2 = std::fs::symlink_metadata(w.join(ORDNER).join(LISTE)).expect("file");
            assert_ne!(d2.ino(), ino, "a new file was renamed onto the name");
            assert_eq!(
                std::fs::read(w.join(ORDNER).join(LISTE)).expect("read"),
                b"zwei\n"
            );
            let namen: Vec<_> = std::fs::read_dir(w.join(ORDNER))
                .expect("dir")
                .map(|e| e.expect("e").file_name())
                .collect();
            assert_eq!(namen, [std::ffi::OsString::from(LISTE)]);
            // a rest of a new file goes first
            std::fs::write(w.join(ORDNER).join(format!(".{LISTE}.neu")), b"rest").expect("rest");
            a.schreiben(LISTE, b"drei\n").expect("third");
            assert_eq!(
                std::fs::read(w.join(ORDNER).join(LISTE)).expect("read"),
                b"drei\n"
            );
            assert!(!w.join(ORDNER).join(format!(".{LISTE}.neu")).exists());
            assert!(a.entfernen(LISTE));
            assert!(!w.join(ORDNER).join(LISTE).exists());
            assert!(a.entfernen(LISTE), "nothing left is no error");
            let _ = std::fs::remove_dir_all(&w);
        }

        /// Fail closed: a folder with another mode, a link instead of the folder and a missing parent give `ordner`;
        /// a folder in the way of the file gives `ein_ausgabe`; nothing is written through a link.
        #[test]
        fn falscher_ordner_schreibt_nichts() {
            let w = wurzel("falsch");
            let a = Ablage::neben(&w.join("protokoll"), uid());
            std::fs::create_dir(w.join(ORDNER)).expect("folder");
            for m in [0o755, 0o750, 0o770, 0o701, 0o1700] {
                std::fs::set_permissions(w.join(ORDNER), std::fs::Permissions::from_mode(m))
                    .expect("mode");
                assert_eq!(a.schreiben(LISTE, b"x\n"), Err("ordner"), "{m:o}");
                assert!(!a.entfernen(LISTE), "{m:o}");
                assert!(!w.join(ORDNER).join(LISTE).exists(), "{m:o}");
            }
            std::fs::remove_dir(w.join(ORDNER)).expect("rm");
            let ziel = w.join("anderswo");
            std::fs::create_dir(&ziel).expect("target");
            std::fs::set_permissions(&ziel, std::fs::Permissions::from_mode(0o700)).expect("mode");
            std::os::unix::fs::symlink(&ziel, w.join(ORDNER)).expect("link");
            assert_eq!(a.schreiben(LISTE, b"x\n"), Err("ordner"));
            assert!(!ziel.join(LISTE).exists());
            std::fs::remove_file(w.join(ORDNER)).expect("rm link");
            // a folder in the way of the file: the rename fails, no new file is left
            std::fs::create_dir_all(w.join(ORDNER).join(LISTE)).expect("in the way");
            std::fs::set_permissions(w.join(ORDNER), std::fs::Permissions::from_mode(0o700))
                .expect("mode");
            assert_eq!(a.schreiben(LISTE, b"x\n"), Err("ein_ausgabe"));
            assert!(!w.join(ORDNER).join(format!(".{LISTE}.neu")).exists());
            // another owner in the rule
            assert!(ordner_ok(0o040_700, 7, 7));
            assert!(!ordner_ok(0o040_700, 8, 7));
            assert!(!ordner_ok(0o100_700, 7, 7));
            assert!(!ordner_ok(0o120_700, 7, 7));
            assert!(!ordner_ok(0o042_700, 7, 7));
            let ohne = Ablage::neben(std::path::Path::new("/"), uid());
            assert_eq!(ohne.ordner(), None);
            assert_eq!(ohne.schreiben(LISTE, b"x\n"), Err("ordner"));
            let fehlt = Ablage::neben(&w.join("fehlt").join("protokoll"), uid());
            assert_eq!(fehlt.schreiben(LISTE, b"x\n"), Err("ordner"));
            let _ = std::fs::remove_dir_all(&w);
        }

        /// The reader of the own query takes a file only by the rule of the readers: own folder 0700 without link, a
        /// regular own file 0600 without link, at most `LESEN_MAX` bytes; it never makes the folder.
        #[test]
        fn lesen_nur_nach_der_regel_der_leser() {
            let w = wurzel("lesen");
            let a = Ablage::neben(&w.join("protokoll"), uid());
            assert_eq!(a.lesen(LISTE), None, "no folder");
            assert!(
                !w.join(ORDNER).exists(),
                "the reader never makes the folder"
            );
            a.schreiben(LISTE, b"eins\n").expect("write");
            assert_eq!(a.lesen(LISTE).as_deref(), Some(&b"eins\n"[..]));
            assert_eq!(a.lesen(ZULETZT), None, "no file");
            let datei = w.join(ORDNER).join(LISTE);
            for m in [0o644, 0o400, 0o640, 0o700, 0o4600] {
                std::fs::set_permissions(&datei, std::fs::Permissions::from_mode(m)).expect("mode");
                assert_eq!(a.lesen(LISTE), None, "{m:o}");
            }
            std::fs::set_permissions(&datei, std::fs::Permissions::from_mode(0o600)).expect("mode");
            std::fs::set_permissions(w.join(ORDNER), std::fs::Permissions::from_mode(0o755))
                .expect("mode");
            assert_eq!(a.lesen(LISTE), None, "folder 0755");
            std::fs::set_permissions(w.join(ORDNER), std::fs::Permissions::from_mode(0o700))
                .expect("mode");
            // a link in place of the file
            std::fs::rename(&datei, w.join(ORDNER).join("echt")).expect("move");
            std::os::unix::fs::symlink(w.join(ORDNER).join("echt"), &datei).expect("link");
            assert_eq!(a.lesen(LISTE), None, "link");
            std::fs::remove_file(&datei).expect("rm link");
            // the border of the size
            a.schreiben(LISTE, &vec![b'x'; LESEN_MAX]).expect("write");
            assert_eq!(a.lesen(LISTE).map(|b| b.len()), Some(LESEN_MAX));
            a.schreiben(LISTE, &vec![b'x'; LESEN_MAX + 1])
                .expect("write");
            assert_eq!(a.lesen(LISTE), None, "one byte too many");
            assert!(datei_ok(0o100_600, 7, 7));
            assert!(!datei_ok(0o100_600, 8, 7));
            assert!(!datei_ok(0o040_600, 7, 7));
            assert!(!datei_ok(0o120_600, 7, 7));
            assert!(!datei_ok(0o100_644, 7, 7));
            let _ = std::fs::remove_dir_all(&w);
        }
    }
}
