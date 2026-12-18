//! The read-only walk through the vault: units with heads and the manifest (contract, sections 2 and 3.6).
//!
//! Every directory rule comes from `notiz-kern`: `90-secrets`, `_meta`, `.git`, `.obsidian` and every dot directory are
//! never entered, symbolic links are never followed. Nothing here opens a file for writing or sets a time stamp.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Component, Path, PathBuf};

use formate::kette::sha256_hex;
use notiz_kern::{Field, parse_fields, split_blocks};

use crate::Fehler;
use crate::rechnung::{Einheit, Kopf, Roh};

/// The units of the vault: the `search` list of `notiz-kern corpus`, each with sha256 and head, sorted by `rel`.
///
/// # Errors
///
/// [`Fehler::Unlesbar`] when the vault or a note cannot be read (rights); bytes that are no UTF-8 are not an error
/// (rule U8).
pub fn einheiten(vault: &Path) -> Result<Vec<Einheit>, Fehler> {
    let korpus = notiz_kern::corpus(vault).map_err(|_| Fehler::Unlesbar("vault"))?;
    let mut liste = Vec::with_capacity(korpus.search.len());
    for rel in korpus.search {
        let pfad = vault.join(&rel);
        // A pipe or a socket named like a note must not block the read: only a regular file is a unit.
        let regulaer = fs::symlink_metadata(&pfad).is_ok_and(|m| m.is_file());
        if !regulaer {
            return Err(Fehler::Unlesbar("notiz"));
        }
        let bytes = fs::read(&pfad).map_err(|_| Fehler::Unlesbar("notiz"))?;
        liste.push(Einheit {
            sha256: sha256_hex(&bytes),
            kopf: kopf_lesen(&bytes),
            rel,
        });
    }
    liste.sort_by(|a, b| a.rel.as_bytes().cmp(b.rel.as_bytes()));
    Ok(liste)
}

/// The head of a note as far as the transition reads it: `datenklasse` and `kunde` (rule U8).
fn kopf_lesen(bytes: &[u8]) -> Kopf {
    let Ok(text) = std::str::from_utf8(bytes) else {
        return Kopf::Unlesbar;
    };
    // The same line end rule as `notiz-kern parse`.
    let text = text.replace("\r\n", "\n").replace('\r', "\n");
    let (bloecke, _rest) = split_blocks(&text, false);
    if bloecke.is_empty() {
        return Kopf::Fehlt;
    }
    let felder = parse_fields(&bloecke);
    Kopf::Felder {
        datenklasse: felder.get("datenklasse").map(roh),
        kunde: felder.get("kunde").map(roh),
    }
}

/// A frontmatter value in the form of the calculation.
fn roh(feld: &Field) -> Roh {
    match feld {
        Field::Text(text) => Roh::Text(text.clone()),
        Field::List(liste) => Roh::Liste(liste.clone()),
    }
}

/// Whether the walk never enters a directory of this name; the one rule of `notiz-kern`.
fn ordner_gesperrt(name: &str) -> bool {
    notiz_kern::is_excluded(&[name, "x.md"], false)
}

/// The manifest: sha256 of every regular file the walk reaches, keyed by `rel` (the proof of the way back, A56).
///
/// # Errors
///
/// [`Fehler::Unlesbar`] when a reached directory or file cannot be read.
pub fn manifest(vault: &Path) -> Result<BTreeMap<String, String>, Fehler> {
    let unlesbar = || Fehler::Unlesbar("vault");
    let mut karte = BTreeMap::new();
    let mut offen: Vec<(PathBuf, String)> = vec![(vault.to_path_buf(), String::new())];
    while let Some((ordner, praefix)) = offen.pop() {
        for eintrag in fs::read_dir(&ordner).map_err(|_| unlesbar())? {
            let eintrag = eintrag.map_err(|_| unlesbar())?;
            let art = eintrag.file_type().map_err(|_| unlesbar())?;
            if art.is_symlink() {
                continue;
            }
            let name = eintrag.file_name().to_string_lossy().into_owned();
            let rel = if praefix.is_empty() {
                name.clone()
            } else {
                format!("{praefix}/{name}")
            };
            if art.is_dir() {
                if !ordner_gesperrt(&name) {
                    offen.push((eintrag.path(), rel));
                }
            } else if art.is_file() {
                let bytes = fs::read(eintrag.path()).map_err(|_| unlesbar())?;
                karte.insert(rel, sha256_hex(&bytes));
            }
        }
    }
    Ok(karte)
}

/// An absolute path with `.` and `..` removed and every existing part resolved through the file system; a part that
/// does not exist yet stays as written. The same function serves the vault and the outputs, so they compare alike.
#[must_use]
pub fn aufloesen(pfad: &Path) -> PathBuf {
    let absolut = std::path::absolute(pfad).unwrap_or_else(|_| pfad.to_path_buf());
    let mut weg = PathBuf::new();
    for teil in absolut.components() {
        match teil {
            Component::Prefix(_) | Component::RootDir => weg.push(teil.as_os_str()),
            Component::CurDir => {}
            Component::ParentDir => {
                weg.pop();
            }
            Component::Normal(name) => {
                weg.push(name);
                if let Ok(echt) = fs::canonicalize(&weg) {
                    weg = echt;
                }
            }
        }
    }
    weg
}

/// The path in lower case, for the comparison on a file system that ignores case.
fn kleingeschrieben(pfad: &Path) -> PathBuf {
    PathBuf::from(pfad.to_string_lossy().to_lowercase())
}

/// Whether `pfad` is the vault or lies inside it, after resolving both (exit 2 for journal and outputs).
///
/// A path that differs from the vault only in letter case counts as inside, so that a file system without case
/// distinction cannot hide an output in the vault.
///
/// # Errors
///
/// [`Fehler::Unlesbar`] when the vault cannot be resolved.
pub fn liegt_im_vault(vault: &Path, pfad: &Path) -> Result<bool, Fehler> {
    let wurzel = fs::canonicalize(vault).map_err(|_| Fehler::Unlesbar("vault"))?;
    let weg = aufloesen(pfad);
    Ok(weg.starts_with(&wurzel) || kleingeschrieben(&weg).starts_with(kleingeschrieben(&wurzel)))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ordner(name: &str) -> PathBuf {
        let o = std::env::temp_dir().join(format!("uebergang-vault-{}-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&o);
        fs::create_dir_all(&o).expect("create the scratch folder");
        o
    }

    fn schreiben(wurzel: &Path, rel: &str, inhalt: &[u8]) {
        let pfad = wurzel.join(rel);
        fs::create_dir_all(pfad.parent().expect("parent")).expect("create parent");
        fs::write(pfad, inhalt).expect("write file");
    }

    #[test]
    fn manifest_laesst_gesperrte_ordner_aus() {
        let v = ordner("manifest");
        schreiben(&v, "a/n.md", b"x");
        schreiben(&v, "a/bild.png", b"y");
        schreiben(&v, "90-secrets/g.md", b"geheim");
        schreiben(&v, ".git/kopf", b"z");
        schreiben(&v, "_meta/m.md", b"m");
        schreiben(&v, "t/.versteckt/n.md", b"v");
        let karte = manifest(&v).expect("manifest");
        let schluessel: Vec<&str> = karte.keys().map(String::as_str).collect();
        assert_eq!(schluessel, ["a/bild.png", "a/n.md"]);
        assert_eq!(karte["a/n.md"], sha256_hex(b"x"));
        let _ = fs::remove_dir_all(&v);
    }

    #[test]
    fn einheiten_lesen_kopf_und_unlesbare_bytes() {
        let v = ordner("einheiten");
        schreiben(
            &v,
            "t/a.md",
            b"---\ntitle: A\ndatenklasse: INTERNAL\nkunde: BROT\n---\n\ntext\n",
        );
        schreiben(&v, "t/b.md", b"ohne kopf\n");
        schreiben(&v, "t/c.md", &[0xff, 0xfe, 0x00]);
        schreiben(&v, "90-secrets/s.md", b"geheim");
        let liste = einheiten(&v).expect("units");
        let rels: Vec<&str> = liste.iter().map(|e| e.rel.as_str()).collect();
        assert_eq!(rels, ["t/a.md", "t/b.md", "t/c.md"]);
        assert_eq!(
            liste[0].kopf,
            Kopf::Felder {
                datenklasse: Some(Roh::Text("INTERNAL".to_owned())),
                kunde: Some(Roh::Text("BROT".to_owned())),
            }
        );
        assert_eq!(liste[1].kopf, Kopf::Fehlt);
        assert_eq!(liste[2].kopf, Kopf::Unlesbar);
        let _ = fs::remove_dir_all(&v);
    }

    #[test]
    fn ausgaben_im_vault_werden_erkannt() {
        let v = ordner("lage");
        let draussen = ordner("lage-draussen");
        assert!(liegt_im_vault(&v, &v.join("j")).expect("resolve"));
        assert!(liegt_im_vault(&v, &v.join("a/../b/r.json")).expect("resolve"));
        assert!(!liegt_im_vault(&v, &draussen.join("j")).expect("resolve"));
        assert!(!liegt_im_vault(&v, &v.join("..").join("neben")).expect("resolve"));
        let _ = fs::remove_dir_all(&v);
        let _ = fs::remove_dir_all(&draussen);
    }

    #[cfg(unix)]
    #[test]
    fn ein_link_in_den_vault_zaehlt_als_im_vault() {
        let v = ordner("link");
        let draussen = ordner("link-draussen");
        std::os::unix::fs::symlink(&v, draussen.join("zeiger")).expect("link");
        assert!(liegt_im_vault(&v, &draussen.join("zeiger").join("j")).expect("resolve"));
        let _ = fs::remove_dir_all(&v);
        let _ = fs::remove_dir_all(&draussen);
    }
}
