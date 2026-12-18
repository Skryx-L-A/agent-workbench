//! The cases of the forms `aufruf` and `ablauf` of contract `uebergang`, run against the built program.
//!
//! Every case builds an invented vault in its own folder below the target folder, runs the program step by step and
//! checks exit code, the one JSON line, the reports of the journal and the states named by the case. After every call
//! the states of vault and outputs are compared byte for byte; for the vault also time stamp and inode of every file
//! and folder. Nothing outside the scratch folder is read or written, and no environment variable is passed on.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::SystemTime;

use formate::kette::sha256_hex;
use serde_json::Value;

/// The unit that is read, changed, deleted or made unreadable by the steps `vorher`.
const NOTIZ: &str = "projekte/garten/beet.md";

/// One file or folder of a snapshot: size, time stamp, inode and the bytes of a file that can be read.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Posten {
    laenge: u64,
    zeit: Option<SystemTime>,
    inode: u64,
    bytes: Option<Vec<u8>>,
}

/// The state of a tree or a file at one moment; `None` means it does not exist.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Stand {
    Baum(Option<BTreeMap<String, Posten>>),
    Datei(Option<Vec<u8>>),
}

impl Stand {
    fn fehlt(&self) -> bool {
        matches!(self, Stand::Baum(None) | Stand::Datei(None))
    }
}

#[cfg(unix)]
fn inode(m: &fs::Metadata) -> u64 {
    std::os::unix::fs::MetadataExt::ino(m)
}

#[cfg(not(unix))]
fn inode(_m: &fs::Metadata) -> u64 {
    0
}

/// Every file and folder below `wurzel`, by relative path (folders with a trailing `/`).
fn baum_nehmen(wurzel: &Path) -> Option<BTreeMap<String, Posten>> {
    fs::symlink_metadata(wurzel).ok()?;
    let mut karte = BTreeMap::new();
    let mut offen = vec![(wurzel.to_path_buf(), String::new())];
    while let Some((ordner, praefix)) = offen.pop() {
        let Ok(eintraege) = fs::read_dir(&ordner) else {
            continue;
        };
        for eintrag in eintraege.flatten() {
            let name = eintrag.file_name().to_string_lossy().into_owned();
            let Ok(m) = fs::symlink_metadata(eintrag.path()) else {
                continue;
            };
            let rel = format!("{praefix}{name}");
            if m.is_dir() {
                karte.insert(
                    format!("{rel}/"),
                    Posten {
                        laenge: m.len(),
                        zeit: m.modified().ok(),
                        inode: inode(&m),
                        bytes: None,
                    },
                );
                offen.push((eintrag.path(), format!("{rel}/")));
            } else {
                karte.insert(
                    rel,
                    Posten {
                        laenge: m.len(),
                        zeit: m.modified().ok(),
                        inode: inode(&m),
                        bytes: fs::read(eintrag.path()).ok(),
                    },
                );
            }
        }
    }
    Some(karte)
}

/// The scratch layout of one case.
struct Umgebung {
    wurzel: PathBuf,
    vault: PathBuf,
    vorgabe: PathBuf,
    klassen: PathBuf,
    klassen_2: PathBuf,
    regeln: PathBuf,
    stand: PathBuf,
    journal: PathBuf,
}

impl Umgebung {
    fn neu(basis: &Path, name: &str) -> Self {
        let wurzel = basis.join(name);
        let _ = fs::remove_dir_all(&wurzel);
        fs::create_dir_all(&wurzel).expect("create the case folder");
        // The folder `aus` does not exist yet: the first `apply` creates it and the way back removes it again.
        Umgebung {
            vault: wurzel.join("vault"),
            vorgabe: wurzel.join("vorgabe.json"),
            klassen: wurzel.join("klassen.json"),
            klassen_2: wurzel.join("klassen-2.json"),
            regeln: wurzel.join("aus").join("regeln.json"),
            stand: wurzel.join("aus").join("stand.json"),
            journal: wurzel.join("journal"),
            wurzel,
        }
    }

    /// Writes the invented tree and the input files of the case.
    fn aufbauen(&self, fall: &Value) {
        for (rel, inhalt) in fall["baum"].as_object().expect("baum is an object") {
            let pfad = self.vault.join(rel);
            fs::create_dir_all(pfad.parent().expect("parent")).expect("create folder");
            fs::write(&pfad, inhalt.as_str().expect("note text")).expect("write note");
        }
        fs::write(&self.vorgabe, fall["vorgabe"].to_string()).expect("write settings");
        fs::write(&self.klassen, fall["klassendatei"].to_string()).expect("write class file");
        fs::write(&self.klassen_2, fall["klassendatei_2"].to_string())
            .expect("write second class file");
    }

    /// Replaces the placeholders of the case in one word of the call.
    fn ersetzen(&self, wort: &str) -> String {
        let tabelle: [(&str, &Path); 7] = [
            ("<vault>", &self.vault),
            ("<vorgabe>", &self.vorgabe),
            ("<klassen-2>", &self.klassen_2),
            ("<klassen>", &self.klassen),
            ("<regeln>", &self.regeln),
            ("<stand>", &self.stand),
            ("<journal>", &self.journal),
        ];
        let mut text = wort.to_owned();
        for (marke, pfad) in tabelle {
            text = text.replace(marke, &pfad.to_string_lossy());
        }
        text
    }

    /// The call of a step: a short form (`["apply"]`, `["apply", "--klassen", "<klassen-2>"]`) is completed with the
    /// usual options of the command; a full call is taken as it stands.
    fn aufruf(&self, schritt: &Value) -> Vec<String> {
        let worte: Vec<&str> = schritt["aufruf"]
            .as_array()
            .expect("aufruf is a list")
            .iter()
            .map(|w| w.as_str().expect("word"))
            .collect();
        let kurz = worte.len() == 1 || worte.get(1).is_some_and(|w| w.starts_with("--"));
        if !kurz {
            return worte.iter().map(|w| self.ersetzen(w)).collect();
        }
        let standard: &[(&str, &str)] = match worte[0] {
            "apply" => &[
                ("--vorgabe", "<vorgabe>"),
                ("--klassen", "<klassen>"),
                ("--regeln", "<regeln>"),
                ("--stand", "<stand>"),
                ("--journal", "<journal>"),
            ],
            "check" => &[
                ("--vorgabe", "<vorgabe>"),
                ("--regeln", "<regeln>"),
                ("--stand", "<stand>"),
                ("--journal", "<journal>"),
            ],
            "rollback" => &[
                ("--regeln", "<regeln>"),
                ("--stand", "<stand>"),
                ("--journal", "<journal>"),
            ],
            "plan" => &[("--vorgabe", "<vorgabe>"), ("--klassen", "<klassen>")],
            andere => panic!("no standard options for {andere}"),
        };
        let mut abweichend: BTreeMap<&str, &str> = BTreeMap::new();
        for paar in worte[1..].chunks(2) {
            abweichend.insert(paar[0], paar[1]);
        }
        let mut aufruf = vec![worte[0].to_owned(), self.ersetzen("<vault>")];
        for (option, wert) in standard {
            aufruf.push((*option).to_owned());
            aufruf.push(self.ersetzen(abweichend.get(option).unwrap_or(wert)));
        }
        aufruf
    }

    /// The states of vault and outputs now.
    fn zustaende(&self) -> BTreeMap<&'static str, Stand> {
        BTreeMap::from([
            ("vault", Stand::Baum(baum_nehmen(&self.vault))),
            ("journal", Stand::Baum(baum_nehmen(&self.journal))),
            ("regeln", Stand::Datei(fs::read(&self.regeln).ok())),
            ("stand", Stand::Datei(fs::read(&self.stand).ok())),
        ])
    }

    /// Makes a change between two calls, as the case asks.
    fn vorher(&self, aktion: &str) {
        let notiz = self.vault.join(NOTIZ);
        match aktion {
            "sperre-anlegen" => {
                fs::create_dir_all(&self.journal).expect("create the journal folder");
                fs::write(self.journal.join("sperre"), b"").expect("create the lock");
            }
            "regeln-aendern" => {
                let mut bytes = fs::read(&self.regeln).expect("the rule file exists");
                bytes.extend_from_slice(b" ");
                fs::write(&self.regeln, bytes).expect("change the rule file");
            }
            "notiz-aendern" => {
                let mut bytes = fs::read(&notiz).expect("the note exists");
                bytes.extend_from_slice("\nGeändert.\n".as_bytes());
                fs::write(&notiz, bytes).expect("change the note");
            }
            "notiz-loeschen" => fs::remove_file(&notiz).expect("delete the note"),
            "kaputt-anlegen" => {
                fs::write(
                    self.vault.join("projekte/garten/kaputt.md"),
                    [0xff_u8, 0xfe, 0xfd, b'\n'],
                )
                .expect("write the broken note");
            }
            "leserecht-entziehen" => {
                #[cfg(unix)]
                {
                    use std::os::unix::fs::PermissionsExt;
                    fs::set_permissions(&notiz, fs::Permissions::from_mode(0o000))
                        .expect("remove the right to read");
                }
                assert!(
                    fs::read(&notiz).is_err(),
                    "this case needs a user without the right to read every file (not root)"
                );
            }
            andere => panic!("unknown action {andere}"),
        }
    }

    /// Gives the note its rights back so that the folder can be removed.
    fn aufraeumen(&self) {
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let _ = fs::set_permissions(self.vault.join(NOTIZ), fs::Permissions::from_mode(0o644));
        }
        let _ = fs::remove_dir_all(&self.wurzel);
    }
}

/// Whether a JSON value is null or a lower-case sha256 in hex.
fn ist_sha_oder_null(w: &Value) -> bool {
    w.is_null() || ist_sha(w)
}

fn ist_sha(w: &Value) -> bool {
    w.as_str()
        .is_some_and(|s| s.len() == 64 && s.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f')))
}

/// The keys of an object as a sorted list.
fn schluessel(w: &Value) -> Vec<&str> {
    let mut liste: Vec<&str> = w
        .as_object()
        .map(|o| o.keys().map(String::as_str).collect())
        .unwrap_or_default();
    liste.sort_unstable();
    liste
}

/// The form of the report of the journal (`bericht` of the schema).
fn bericht_pruefen(w: &Value) -> Result<(), String> {
    let soll = [
        "befunde",
        "eingaben",
        "einheiten",
        "fassung",
        "je_herkunft",
        "je_klasse",
        "lauf",
        "mit_kopfklasse",
        "mit_kunde",
        "ordner",
        "ordner_ohne_eintrag",
        "regeln_sha256",
        "schritt",
        "stand_sha256",
        "vault_gleich",
    ];
    if schluessel(w) != soll {
        return Err(format!("report has the keys {:?}", schluessel(w)));
    }
    let eingaben_ok = schluessel(&w["eingaben"])
        == ["ist_sha256", "klassen_sha256", "vorgabe_sha256"]
        && ["ist_sha256", "klassen_sha256", "vorgabe_sha256"]
            .iter()
            .all(|k| ist_sha_oder_null(&w["eingaben"][*k]));
    let herkunft_ok = schluessel(&w["je_herkunft"]) == ["ist-stand", "vorgabe", "zuordnung"]
        && w["je_herkunft"]
            .as_object()
            .is_some_and(|o| o.values().all(Value::is_u64));
    let ordner_ok = w["ordner"].as_array().is_some_and(|l| {
        l.iter().all(|o| {
            schluessel(o) == ["einheiten", "klasse", "rel"]
                && o["einheiten"].is_u64()
                && o["klasse"].is_string()
        })
    });
    let zahlen_ok = [
        "einheiten",
        "mit_kopfklasse",
        "mit_kunde",
        "ordner_ohne_eintrag",
    ]
    .iter()
    .all(|k| w[*k].is_u64())
        && w["lauf"].as_u64().is_some_and(|n| n >= 1)
        && w["fassung"] == 1
        && matches!(w["schritt"].as_str(), Some("apply" | "rollback"))
        && ist_sha_oder_null(&w["regeln_sha256"])
        && ist_sha_oder_null(&w["stand_sha256"])
        && (w["vault_gleich"].is_null() || w["vault_gleich"].is_boolean())
        && w["je_klasse"]
            .as_object()
            .is_some_and(|o| o.values().all(Value::is_u64))
        && w["befunde"].as_object().is_some_and(|o| {
            o.iter().all(|(k, v)| {
                v.is_u64()
                    && [
                        "niedriger-als-heute",
                        "ohne-eintrag",
                        "kopf-niedriger",
                        "kopf-unbekannt",
                        "kopf-unlesbar",
                        "kunde-unbekannt",
                    ]
                    .contains(&k.as_str())
            })
        });
    if eingaben_ok && herkunft_ok && ordner_ok && zahlen_ok {
        Ok(())
    } else {
        Err(format!("report breaks the schema: {w}"))
    }
}

/// The form of the log line of the journal (`protokollzeile` of the schema).
fn zeile_pruefen(w: &Value) -> Result<(), String> {
    let soll = [
        "art",
        "befunde",
        "bericht_sha256",
        "einheiten",
        "klassen_sha256",
        "lauf",
        "regeln_sha256",
        "schritt",
        "stand_sha256",
    ];
    let ok = schluessel(w) == soll
        && w["art"] == "uebergang"
        && matches!(w["schritt"].as_str(), Some("apply" | "rollback"))
        && w["lauf"].as_u64().is_some_and(|n| n >= 1)
        && w["einheiten"].is_u64()
        && w["befunde"].is_u64()
        && ist_sha(&w["bericht_sha256"])
        && ["klassen_sha256", "regeln_sha256", "stand_sha256"]
            .iter()
            .all(|k| ist_sha_oder_null(&w[*k]));
    if ok {
        Ok(())
    } else {
        Err(format!("log line breaks the schema: {w}"))
    }
}

/// The form of the one JSON line on stdout.
fn ausgabe_pruefen(befehl: &str, w: &Value) -> Result<(), String> {
    if w.get("fehler").is_some() {
        let fehler_ok = matches!(
            w["fehler"].as_str(),
            Some(
                "unlesbar"
                    | "schreiben-fehlgeschlagen"
                    | "klassendatei-ungueltig"
                    | "journal-offen"
                    | "geaendert-seit-apply"
            )
        ) && w
            .as_object()
            .is_some_and(|o| o.keys().all(|k| k == "fehler" || k == "grund"));
        return if fehler_ok {
            Ok(())
        } else {
            Err(format!("error line breaks the schema: {w}"))
        };
    }
    let soll: &[&str] = match befehl {
        "plan" | "apply" => &[
            "angewendet",
            "befunde",
            "dateien",
            "einheiten",
            "geaendert",
            "ordner",
            "regeln_sha256",
            "stand_sha256",
        ],
        "check" => &[
            "fehlend",
            "geaendert",
            "journal",
            "klasse_abweichend",
            "ok",
            "stand_passt",
            "unter_ist",
            "zusaetzlich",
        ],
        "rollback" => &[
            "geaendert",
            "vault_abweichend",
            "vault_gleich",
            "wiederhergestellt",
        ],
        andere => return Err(format!("unknown command {andere}")),
    };
    if schluessel(w) == soll {
        Ok(())
    } else {
        Err(format!("{befehl} line has the keys {:?}", schluessel(w)))
    }
}

/// Every report and log line file of the journal, as text.
fn berichte_lesen(journal: &Path) -> Vec<(String, String)> {
    let mut liste = Vec::new();
    let Ok(laeufe) = fs::read_dir(journal) else {
        return liste;
    };
    for lauf in laeufe.flatten() {
        let Ok(dateien) = fs::read_dir(lauf.path()) else {
            continue;
        };
        for datei in dateien.flatten() {
            let name = datei.file_name().to_string_lossy().into_owned();
            if name.contains("bericht") || name.contains("protokollzeile") {
                let text = fs::read_to_string(datei.path()).expect("report files are UTF-8");
                liste.push((
                    format!("{}/{name}", lauf.file_name().to_string_lossy()),
                    text,
                ));
            }
        }
    }
    liste.sort();
    liste
}

/// Checks the states a step names against the snapshots.
fn zustand_pruefen(
    schritt: &Value,
    jetzt: &BTreeMap<&'static str, Stand>,
    vorher: &BTreeMap<&'static str, Stand>,
    start: &BTreeMap<&'static str, Stand>,
    nach: &[BTreeMap<&'static str, Stand>],
) -> Result<(), String> {
    let Some(soll) = schritt.get("zustand").and_then(Value::as_object) else {
        return Ok(());
    };
    for (name, wert) in soll {
        let wert = wert.as_str().expect("state word");
        let hier = jetzt
            .get(name.as_str())
            .ok_or_else(|| format!("unknown state {name}"))?;
        let ok = match wert {
            "fehlt" => hier.fehlt(),
            "wie-vorher" => Some(hier) == vorher.get(name.as_str()),
            "wie-am-start" => Some(hier) == start.get(name.as_str()),
            "geaendert" => !hier.fehlt() && Some(hier) != vorher.get(name.as_str()),
            andere => {
                let n: usize = andere
                    .strip_prefix("wie-nach-")
                    .and_then(|s| s.parse().ok())
                    .ok_or_else(|| format!("unknown state word {andere}"))?;
                nach.get(n - 1).and_then(|s| s.get(name.as_str())) == Some(hier)
            }
        };
        if !ok {
            return Err(format!("{name} is not {wert}"));
        }
    }
    Ok(())
}

/// Runs one step and checks it.
fn schritt_pruefen(
    u: &Umgebung,
    exe: &str,
    nummer: usize,
    schritt: &Value,
    start: &BTreeMap<&'static str, Stand>,
    nach: &mut Vec<BTreeMap<&'static str, Stand>>,
) -> Result<(), String> {
    if let Some(aktion) = schritt.get("vorher").and_then(Value::as_str) {
        u.vorher(aktion);
    }
    let vorher = u.zustaende();
    let aufruf = u.aufruf(schritt);
    let ergebnis = Command::new(exe)
        .args(&aufruf)
        .current_dir(&u.wurzel)
        .output()
        .map_err(|e| format!("step {nummer}: the program does not start: {e}"))?;
    let soll_exit = schritt["exit"].as_i64().expect("exit");
    let ist_exit = i64::from(ergebnis.status.code().unwrap_or(-1));
    let stdout = String::from_utf8(ergebnis.stdout)
        .map_err(|_| format!("step {nummer}: stdout is no UTF-8"))?;
    if ist_exit != soll_exit {
        return Err(format!(
            "step {nummer}: exit {ist_exit}, expected {soll_exit}; stdout {stdout:?}; stderr {:?}",
            String::from_utf8_lossy(&ergebnis.stderr)
        ));
    }
    if soll_exit == 2 {
        if !stdout.is_empty() {
            return Err(format!(
                "step {nummer}: exit 2 must leave stdout empty, got {stdout:?}"
            ));
        }
    } else {
        if !stdout.ends_with('\n') || stdout[..stdout.len() - 1].contains('\n') {
            return Err(format!(
                "step {nummer}: stdout is not exactly one line: {stdout:?}"
            ));
        }
        let wert: Value = serde_json::from_str(&stdout)
            .map_err(|e| format!("step {nummer}: stdout is no JSON: {e}"))?;
        ausgabe_pruefen(&aufruf[0], &wert).map_err(|e| format!("step {nummer}: {e}"))?;
        if let Some(erwartet) = schritt.get("ausgabe").and_then(Value::as_object) {
            for (schluessel, soll) in erwartet {
                if wert.get(schluessel) != Some(soll) {
                    return Err(format!(
                        "step {nummer}: {schluessel} is {}, expected {soll}",
                        wert[schluessel]
                    ));
                }
            }
        }
        if let Some(befund) = schritt.get("befund") {
            let gefunden = wert["befunde"]
                .as_array()
                .is_some_and(|l| l.contains(befund));
            if !gefunden {
                return Err(format!(
                    "step {nummer}: finding {befund} is missing in {}",
                    wert["befunde"]
                ));
            }
        }
    }
    let berichte = berichte_lesen(&u.journal);
    for (name, text) in &berichte {
        let wert: Value = serde_json::from_str(text)
            .map_err(|e| format!("step {nummer}: {name} is no JSON: {e}"))?;
        if name.contains("protokollzeile") {
            zeile_pruefen(&wert).map_err(|e| format!("step {nummer}: {name}: {e}"))?;
        } else {
            bericht_pruefen(&wert).map_err(|e| format!("step {nummer}: {name}: {e}"))?;
        }
        if !text.ends_with('\n') || text[..text.len() - 1].contains('\n') {
            return Err(format!("step {nummer}: {name} is not one line"));
        }
    }
    if let Some(nadeln) = schritt
        .pointer("/bericht/enthaelt_nicht")
        .and_then(Value::as_array)
    {
        if berichte.is_empty() {
            return Err(format!("step {nummer}: no report was written"));
        }
        for nadel in nadeln.iter().filter_map(Value::as_str) {
            if let Some((name, _)) = berichte.iter().find(|(_, text)| text.contains(nadel)) {
                return Err(format!("step {nummer}: {name} contains {nadel:?}"));
            }
        }
    }
    let jetzt = u.zustaende();
    zustand_pruefen(schritt, &jetzt, &vorher, start, nach)
        .map_err(|e| format!("step {nummer}: {e}"))?;
    nach.push(jetzt);
    Ok(())
}

/// Runs one case; the error text names the first step that fails.
fn fall_pruefen(basis: &Path, exe: &str, name: &str, fall: &Value) -> Result<(), String> {
    if fall["gebaut"] != true {
        return Err("the case is not marked as built".to_owned());
    }
    let u = Umgebung::neu(basis, name);
    u.aufbauen(fall);
    let start = u.zustaende();
    let mut nach = Vec::new();
    let mut ergebnis = Ok(());
    for (i, schritt) in fall["schritte"]
        .as_array()
        .expect("schritte")
        .iter()
        .enumerate()
    {
        ergebnis = schritt_pruefen(&u, exe, i + 1, schritt, &start, &mut nach);
        if ergebnis.is_err() {
            break;
        }
    }
    u.aufraeumen();
    ergebnis
}

/// The a56 proof: the whole tree is equal after `rollback` as before `apply`, hash by hash.
#[test]
fn a56_der_baum_ist_nach_dem_rueckweg_bytegleich() {
    let basis = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("ablauf-a56-{}", std::process::id()));
    let fall: Value = serde_json::from_slice(
        &fs::read(
            PathBuf::from(env!("CARGO_MANIFEST_DIR"))
                .join("../../spec/uebergang/faelle/b-apply-rollback-bytegleich.json"),
        )
        .expect("read the case"),
    )
    .expect("case is JSON");
    let u = Umgebung::neu(&basis, "a56");
    u.aufbauen(&fall);
    let hashes = |wurzel: &Path| -> BTreeMap<String, String> {
        baum_nehmen(wurzel)
            .expect("tree")
            .into_iter()
            .filter_map(|(rel, p)| p.bytes.map(|b| (rel, sha256_hex(&b))))
            .collect()
    };
    let vorher = hashes(&u.vault);
    assert!(!vorher.is_empty());
    let exe = env!("CARGO_BIN_EXE_uebergang");
    for befehl in ["apply", "rollback"] {
        let schritt = serde_json::json!({"aufruf": [befehl]});
        let aus = Command::new(exe)
            .args(u.aufruf(&schritt))
            .output()
            .expect("run");
        assert_eq!(
            aus.status.code(),
            Some(0),
            "{befehl}: {}",
            String::from_utf8_lossy(&aus.stderr)
        );
    }
    assert_eq!(hashes(&u.vault), vorher);
    u.aufraeumen();
    let _ = fs::remove_dir_all(&basis);
}

/// Every case of the forms `aufruf` and `ablauf`.
#[test]
fn die_faelle_aufruf_und_ablauf() {
    let faelle = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../spec/uebergang/faelle");
    let basis =
        PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!("ablauf-{}", std::process::id()));
    let exe = env!("CARGO_BIN_EXE_uebergang");
    let mut pfade: Vec<PathBuf> = fs::read_dir(&faelle)
        .expect("case folder exists")
        .map(|e| e.expect("entry").path())
        .filter(|p| p.extension().is_some_and(|e| e == "json"))
        .collect();
    pfade.sort();
    let mut gelaufen = 0;
    let mut fehler = Vec::new();
    for pfad in &pfade {
        let fall: Value =
            serde_json::from_slice(&fs::read(pfad).expect("read case")).expect("case is JSON");
        if !matches!(fall["form"].as_str(), Some("aufruf" | "ablauf")) {
            continue;
        }
        gelaufen += 1;
        let name = pfad
            .file_stem()
            .expect("name")
            .to_string_lossy()
            .into_owned();
        if let Err(e) = fall_pruefen(&basis, exe, &name, &fall) {
            fehler.push(format!("{name}: {e}"));
        }
    }
    let _ = fs::remove_dir_all(&basis);
    assert_eq!(
        gelaufen, 14,
        "the catalogue has 6 cases of aufruf and 8 of ablauf"
    );
    assert!(
        fehler.is_empty(),
        "{} of {gelaufen} cases failed:\n{}",
        fehler.len(),
        fehler.join("\n")
    );
}
