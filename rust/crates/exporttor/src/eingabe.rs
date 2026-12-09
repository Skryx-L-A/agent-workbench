//! The input of `pruefe` (contract, section 6.2): one strict JSON object, read and checked in full before any stage looks at it.
//! Every deviation is `et.eingabe`; the size limit (`et.eingabe_gross`) is the job of the caller that reads the bytes.

use serde_json::Value;

use crate::code::Code;
use crate::form::{hash_gueltig, ist_steuerzeichen, objekt, schluessel_gueltig, zweig_gueltig};
use crate::json;

/// The side of the gate.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Seite {
    /// New commits and changes go to a remote.
    Push,
    /// A tree of files is prepared for a target repository.
    Export,
}

/// What happened to a file.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DateiArt {
    /// New file.
    Neu,
    /// Changed file.
    Geaendert,
    /// Deleted file: no content, no findings.
    Geloescht,
}

/// One change: a path, what happened, and the full content unless the file is deleted.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Datei {
    /// Path relative to the repository, separator `/`.
    pub pfad: String,
    /// What happened.
    pub art: DateiArt,
    /// The bytes; `None` only for a deleted file.
    pub inhalt: Option<Vec<u8>>,
}

/// Name and address of an author or committer, exactly as the commit holds them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Identitaet {
    /// The name.
    pub name: String,
    /// The address (field `mail`).
    pub mail: String,
}

/// One new commit of a push.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Commit {
    /// 40 or 64 lower-case hex digits.
    pub hash: String,
    /// The whole message.
    pub nachricht: String,
    /// The author.
    pub autor: Identitaet,
    /// The committer.
    pub committer: Identitaet,
}

/// The target of the input.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ziel {
    /// The remote as written (https, ssh, short ssh, or any other text).
    pub url: String,
    /// The branch of a push; `None` for a tag and always for an export.
    pub zweig: Option<String>,
    /// The branch HEAD of the remote points to; set in every push.
    pub hauptzweig: Option<String>,
}

/// The approval of a human for one hash, one target and one branch.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Freigabe {
    /// `fg-…`.
    pub kennung: String,
    /// The head of the push it is for.
    pub hash: String,
    /// The normal form of the target it is for.
    pub ziel: String,
    /// The branch it is for.
    pub zweig: String,
}

/// The input, checked.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Eingabe {
    /// Push or export.
    pub seite: Seite,
    /// The project of the session; `None` only for a push where the hook found none.
    pub projekt: Option<String>,
    /// The customer of the session.
    pub kunde: Option<String>,
    /// The target.
    pub ziel: Ziel,
    /// The new commits, oldest first; empty for an export.
    pub commits: Vec<Commit>,
    /// The changes.
    pub aenderungen: Vec<Datei>,
    /// The approval, if one is given.
    pub freigabe: Option<Freigabe>,
}

fn text(wert: &Value) -> Result<&str, Code> {
    wert.as_str().ok_or(Code::Eingabe)
}

fn schluessel_oder_null(wert: &Value) -> Result<Option<String>, Code> {
    match wert {
        Value::Null => Ok(None),
        Value::String(s) if schluessel_gueltig(s) => Ok(Some(s.clone())),
        _ => Err(Code::Eingabe),
    }
}

fn zweig_oder_null(wert: &Value) -> Result<Option<String>, Code> {
    match wert {
        Value::Null => Ok(None),
        Value::String(s) if zweig_gueltig(s) => Ok(Some(s.clone())),
        _ => Err(Code::Eingabe),
    }
}

/// The branch of the target: a branch name, or the full name of a ref outside `refs/heads/` (`refs/tags/v1`, `refs/for/main`):
/// `refs/` and a name of the form of a branch, never `refs/heads/…` (the hook takes that prefix off).
fn ziel_zweig_oder_null(wert: &Value) -> Result<Option<String>, Code> {
    match wert {
        Value::String(s)
            if s.strip_prefix("refs/")
                .is_some_and(|r| zweig_gueltig(r) && !r.starts_with("heads/")) =>
        {
            Ok(Some(s.clone()))
        }
        _ => zweig_oder_null(wert),
    }
}

/// True for a name of the target that is no branch: the full name of a ref outside `refs/heads/` (contract 9.1, Z1).
#[must_use]
pub fn ist_ref_ohne_zweig(zweig: &str) -> bool {
    zweig.starts_with("refs/")
}

/// True for the zero hash that git sends for a ref that is deleted.
#[must_use]
pub fn null_hash(hash: &str) -> bool {
    hash.bytes().all(|b| b == b'0')
}

impl Eingabe {
    /// True for the push that deletes a ref (contract 6.2): exactly one commit with the zero hash, an empty message and an empty
    /// identity, and no change.
    #[must_use]
    pub fn ist_loeschen(&self) -> bool {
        let leer = |i: &Identitaet| i.name.is_empty() && i.mail.is_empty();
        self.seite == Seite::Push
            && self.aenderungen.is_empty()
            && matches!(&self.commits[..], [c] if null_hash(&c.hash) && c.nachricht.is_empty() && leer(&c.autor) && leer(&c.committer))
    }
}

/// A path relative to the repository: no `/` at the start, no empty segment, no segment `.` or `..`, no `\`, at most 4096
/// bytes.
#[must_use]
pub fn pfad_gueltig(pfad: &str) -> bool {
    !pfad.is_empty()
        && pfad.len() <= 4096
        && !pfad.contains('\\')
        && pfad
            .split('/')
            .all(|s| !s.is_empty() && s != "." && s != "..")
}

fn identitaet(wert: &Value) -> Result<Identitaet, Code> {
    let o = objekt(wert, &["name", "mail"], &[]).ok_or(Code::Eingabe)?;
    let feld = |k: &str| -> Result<String, Code> {
        let s = text(&o[k])?;
        if s.len() <= 512
            && !s
                .chars()
                .any(|c| ist_steuerzeichen(c) || c == '<' || c == '>')
        {
            Ok(s.to_owned())
        } else {
            Err(Code::Eingabe)
        }
    };
    Ok(Identitaet {
        name: feld("name")?,
        mail: feld("mail")?,
    })
}

fn commit(wert: &Value) -> Result<Commit, Code> {
    let o = objekt(wert, &["hash", "nachricht", "autor", "committer"], &[]).ok_or(Code::Eingabe)?;
    let hash = text(&o["hash"])?;
    if !hash_gueltig(hash) {
        return Err(Code::Eingabe);
    }
    Ok(Commit {
        hash: hash.to_owned(),
        nachricht: text(&o["nachricht"])?.to_owned(),
        autor: identitaet(&o["autor"])?,
        committer: identitaet(&o["committer"])?,
    })
}

fn hex_lesen(hex: &str) -> Option<Vec<u8>> {
    if !hex.len().is_multiple_of(2) {
        return None;
    }
    let ziffer = |c: u8| match c {
        b'0'..=b'9' => Some(c - b'0'),
        b'a'..=b'f' => Some(c - b'a' + 10),
        b'A'..=b'F' => Some(c - b'A' + 10),
        _ => None,
    };
    hex.as_bytes()
        .chunks(2)
        .map(|p| Some(ziffer(p[0])? * 16 + ziffer(p[1])?))
        .collect()
}

fn datei(wert: &Value, seite: Seite) -> Result<Datei, Code> {
    let o = objekt(wert, &["pfad", "art", "inhalt"], &[]).ok_or(Code::Eingabe)?;
    let pfad = text(&o["pfad"])?;
    if !pfad_gueltig(pfad) {
        return Err(Code::Eingabe);
    }
    let art = match text(&o["art"])? {
        "neu" => DateiArt::Neu,
        "geaendert" if seite == Seite::Push => DateiArt::Geaendert,
        "geloescht" if seite == Seite::Push => DateiArt::Geloescht,
        _ => return Err(Code::Eingabe),
    };
    let inhalt = match (&o["inhalt"], art) {
        (Value::Null, DateiArt::Geloescht) => None,
        (Value::Object(_), DateiArt::Neu | DateiArt::Geaendert) => {
            let i = &o["inhalt"];
            if let Some(m) = objekt(i, &["text"], &[]) {
                Some(text(&m["text"])?.as_bytes().to_vec())
            } else {
                let m = objekt(i, &["hex"], &[]).ok_or(Code::Eingabe)?;
                Some(hex_lesen(text(&m["hex"])?).ok_or(Code::Eingabe)?)
            }
        }
        _ => return Err(Code::Eingabe),
    };
    Ok(Datei {
        pfad: pfad.to_owned(),
        art,
        inhalt,
    })
}

fn freigabe(wert: &Value) -> Result<Option<Freigabe>, Code> {
    if wert.is_null() {
        return Ok(None);
    }
    let o = objekt(wert, &["kennung", "hash", "ziel", "zweig"], &[]).ok_or(Code::Eingabe)?;
    let kennung = text(&o["kennung"])?;
    let rest = kennung.strip_prefix("fg-").ok_or(Code::Eingabe)?;
    let rest_gut = (1..=60).contains(&rest.len())
        && rest
            .bytes()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'-');
    let hash = text(&o["hash"])?;
    if !rest_gut || !hash_gueltig(hash) {
        return Err(Code::Eingabe);
    }
    Ok(Some(Freigabe {
        kennung: kennung.to_owned(),
        hash: hash.to_owned(),
        ziel: text(&o["ziel"])?.to_owned(),
        zweig: text(&o["zweig"])?.to_owned(),
    }))
}

impl Eingabe {
    /// Reads and checks the input for `seite`. The bytes must be one strict JSON object in UTF-8 (no duplicate key, no text
    /// after the object); the object must have exactly the keys of section 6.2 for its side, and the side in it must be
    /// `seite`.
    ///
    /// # Errors
    /// `et.eingabe` for every deviation.
    pub fn lesen(roh: &[u8], seite: Seite) -> Result<Self, Code> {
        let wert = json::lesen(roh).map_err(|_| Code::Eingabe)?;
        let o = objekt(
            &wert,
            &[
                "fassung",
                "seite",
                "projekt",
                "kunde",
                "ziel",
                "aenderungen",
            ],
            &["commits", "freigabe"],
        )
        .ok_or(Code::Eingabe)?;
        if o["fassung"].as_u64() != Some(1) {
            return Err(Code::Eingabe);
        }
        let name = match seite {
            Seite::Push => "push",
            Seite::Export => "export",
        };
        if o["seite"].as_str() != Some(name) {
            return Err(Code::Eingabe);
        }
        let projekt = schluessel_oder_null(&o["projekt"])?;
        if seite == Seite::Export && projekt.is_none() {
            return Err(Code::Eingabe);
        }
        let kunde = schluessel_oder_null(&o["kunde"])?;
        let z = objekt(&o["ziel"], &["url", "zweig", "hauptzweig"], &[]).ok_or(Code::Eingabe)?;
        let url = text(&z["url"])?;
        if url.is_empty() || url.len() > 2048 {
            return Err(Code::Eingabe);
        }
        let (zweig, hauptzweig) = (
            ziel_zweig_oder_null(&z["zweig"])?,
            zweig_oder_null(&z["hauptzweig"])?,
        );
        let (commits, freigabe_wert) = (o.get("commits"), o.get("freigabe"));
        let (commits, freigabe) = match seite {
            Seite::Push => {
                let liste = commits.and_then(Value::as_array).ok_or(Code::Eingabe)?;
                if liste.is_empty() || hauptzweig.is_none() {
                    return Err(Code::Eingabe);
                }
                let commits = liste.iter().map(commit).collect::<Result<Vec<_>, _>>()?;
                (commits, freigabe_wert.map_or(Ok(None), freigabe)?)
            }
            Seite::Export => {
                if commits.is_some()
                    || zweig.is_some()
                    || hauptzweig.is_some()
                    || freigabe_wert.is_some_and(|f| !f.is_null())
                {
                    return Err(Code::Eingabe);
                }
                (Vec::new(), None)
            }
        };
        let liste = o["aenderungen"].as_array().ok_or(Code::Eingabe)?;
        let aenderungen = liste
            .iter()
            .map(|w| datei(w, seite))
            .collect::<Result<Vec<_>, _>>()?;
        let mut pfade: Vec<&str> = aenderungen.iter().map(|d| d.pfad.as_str()).collect();
        pfade.sort_unstable();
        if seite == Seite::Push && pfade.windows(2).any(|p| p[0] == p[1]) {
            return Err(Code::Eingabe);
        }
        let eingabe = Self {
            seite,
            projekt,
            kunde,
            ziel: Ziel {
                url: url.to_owned(),
                zweig,
                hauptzweig,
            },
            commits,
            aenderungen,
            freigabe,
        };
        // The zero hash stands only for a deleted ref, in exactly that form (contract 6.2, K2).
        if eingabe.commits.iter().any(|c| null_hash(&c.hash)) && !eingabe.ist_loeschen() {
            return Err(Code::Eingabe);
        }
        Ok(eingabe)
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn hex_ziffernpaare() {
        assert_eq!(
            hex_lesen("00ff10a5Fa"),
            Some(vec![0x00, 0xff, 0x10, 0xa5, 0xfa])
        );
        assert_eq!(hex_lesen("0f"), Some(vec![15]));
        assert_eq!(hex_lesen("f0"), Some(vec![240]));
        assert_eq!(hex_lesen(""), Some(Vec::new()));
        assert_eq!(hex_lesen("abc"), None);
        assert_eq!(hex_lesen("zz"), None);
        assert_eq!(hex_lesen("0g"), None);
    }
    use super::*;
    use serde_json::json;

    fn identitaet_json() -> Value {
        json!({"name": "Mira Muster", "mail": "mira.muster@example.invalid"})
    }

    fn push() -> Value {
        json!({"fassung": 1, "seite": "push", "projekt": "p-beispiel", "kunde": null,
               "ziel": {"url": "https://git.example.invalid/team/produkt.git", "zweig": "feature/x", "hauptzweig": "main"},
               "commits": [{"hash": "1".repeat(40), "nachricht": "Text", "autor": identitaet_json(), "committer": identitaet_json()}],
               "aenderungen": [{"pfad": "src/lib.rs", "art": "neu", "inhalt": {"text": "pub fn a() {}\n"}}],
               "freigabe": null})
    }

    fn export() -> Value {
        json!({"fassung": 1, "seite": "export", "projekt": "p-beispiel", "kunde": "k-beispiel",
               "ziel": {"url": "https://git.example.invalid/team/produkt.git", "zweig": null, "hauptzweig": null},
               "aenderungen": [{"pfad": "src/lib.rs", "art": "neu", "inhalt": {"hex": "6162"}}]})
    }

    fn lesen(w: &Value, s: Seite) -> Result<Eingabe, Code> {
        Eingabe::lesen(w.to_string().as_bytes(), s)
    }

    fn mit(basis: &Value, pfad: &[&str], neu: Value) -> Value {
        let mut w = basis.clone();
        let mut ziel = &mut w;
        for p in pfad {
            ziel = match p.parse::<usize>() {
                Ok(i) => &mut ziel[i],
                Err(_) => &mut ziel[*p],
            };
        }
        *ziel = neu;
        w
    }

    fn ohne(basis: &Value, pfad: &[&str]) -> Value {
        let mut w = basis.clone();
        let (letzter, vorn) = pfad.split_last().expect("path");
        let mut ziel = &mut w;
        for p in vorn {
            ziel = match p.parse::<usize>() {
                Ok(i) => &mut ziel[i],
                Err(_) => &mut ziel[*p],
            };
        }
        ziel.as_object_mut().expect("object").remove(*letzter);
        w
    }

    #[test]
    fn ein_gueltiger_push() {
        let e = lesen(&push(), Seite::Push).expect("valid");
        assert_eq!(e.seite, Seite::Push);
        assert_eq!(e.projekt.as_deref(), Some("p-beispiel"));
        assert_eq!(e.kunde, None);
        assert_eq!(e.ziel.url, "https://git.example.invalid/team/produkt.git");
        assert_eq!(e.ziel.zweig.as_deref(), Some("feature/x"));
        assert_eq!(e.ziel.hauptzweig.as_deref(), Some("main"));
        assert_eq!(e.commits.len(), 1);
        assert_eq!(e.commits[0].hash, "1".repeat(40));
        assert_eq!(e.commits[0].nachricht, "Text");
        assert_eq!(e.commits[0].autor.name, "Mira Muster");
        assert_eq!(e.commits[0].committer.mail, "mira.muster@example.invalid");
        assert_eq!(e.aenderungen[0].pfad, "src/lib.rs");
        assert_eq!(e.aenderungen[0].art, DateiArt::Neu);
        assert_eq!(
            e.aenderungen[0].inhalt.as_deref(),
            Some(&b"pub fn a() {}\n"[..])
        );
        assert_eq!(e.freigabe, None);
    }

    #[test]
    fn ein_gueltiger_export() {
        let e = lesen(&export(), Seite::Export).expect("valid");
        assert_eq!(e.seite, Seite::Export);
        assert_eq!(e.kunde.as_deref(), Some("k-beispiel"));
        assert_eq!(e.commits.len(), 0);
        assert_eq!(e.ziel.zweig, None);
        assert_eq!(e.aenderungen[0].inhalt.as_deref(), Some(&b"ab"[..]));
        assert_eq!(e.freigabe, None);
    }

    #[test]
    fn die_seite_muss_stimmen() {
        assert_eq!(lesen(&push(), Seite::Export), Err(Code::Eingabe));
        assert_eq!(lesen(&export(), Seite::Push), Err(Code::Eingabe));
        assert_eq!(
            lesen(&mit(&push(), &["seite"], json!("zug")), Seite::Push),
            Err(Code::Eingabe)
        );
        assert_eq!(
            lesen(&mit(&push(), &["seite"], json!(1)), Seite::Push),
            Err(Code::Eingabe)
        );
    }

    #[test]
    fn strenges_json_und_form_des_objekts() {
        for roh in [
            &b""[..],
            b"{",
            b"[]",
            b"null",
            b"\xff",
            b"{\"fassung\":1,\"fassung\":1}",
        ] {
            assert_eq!(Eingabe::lesen(roh, Seite::Push), Err(Code::Eingabe));
        }
        let text = push().to_string();
        assert!(Eingabe::lesen(text.as_bytes(), Seite::Push).is_ok());
        assert_eq!(
            Eingabe::lesen(format!("{text} x").as_bytes(), Seite::Push),
            Err(Code::Eingabe)
        );
        for k in [
            "fassung",
            "seite",
            "projekt",
            "kunde",
            "ziel",
            "aenderungen",
            "commits",
        ] {
            assert_eq!(
                lesen(&ohne(&push(), &[k]), Seite::Push),
                Err(Code::Eingabe),
                "{k}"
            );
        }
        assert!(lesen(&ohne(&push(), &["freigabe"]), Seite::Push).is_ok());
        assert_eq!(
            lesen(&mit(&push(), &["extra"], json!(1)), Seite::Push),
            Err(Code::Eingabe)
        );
        for f in [
            json!(2),
            json!(0),
            json!(1.5),
            json!("1"),
            json!(null),
            json!(true),
        ] {
            assert_eq!(
                lesen(&mit(&push(), &["fassung"], f), Seite::Push),
                Err(Code::Eingabe)
            );
        }
        assert_eq!(
            Eingabe::lesen(
                push()
                    .to_string()
                    .replace("\"fassung\":1", "\"fassung\":1.0")
                    .as_bytes(),
                Seite::Push
            ),
            Err(Code::Eingabe)
        );
    }

    #[test]
    fn projekt_und_kunde() {
        assert_eq!(
            lesen(&mit(&push(), &["projekt"], json!(null)), Seite::Push)
                .expect("valid")
                .projekt,
            None
        );
        assert_eq!(
            lesen(&mit(&export(), &["projekt"], json!(null)), Seite::Export),
            Err(Code::Eingabe)
        );
        for s in [json!("P1"), json!(""), json!(5), json!("a b")] {
            assert_eq!(
                lesen(&mit(&push(), &["projekt"], s.clone()), Seite::Push),
                Err(Code::Eingabe),
                "{s}"
            );
            assert_eq!(
                lesen(&mit(&push(), &["kunde"], s), Seite::Push),
                Err(Code::Eingabe)
            );
        }
        assert_eq!(
            lesen(&mit(&push(), &["kunde"], json!("k-1")), Seite::Push)
                .expect("valid")
                .kunde
                .as_deref(),
            Some("k-1")
        );
    }

    #[test]
    fn das_ziel() {
        for u in [json!(""), json!(5), json!("a".repeat(2049))] {
            assert_eq!(
                lesen(&mit(&push(), &["ziel", "url"], u), Seite::Push),
                Err(Code::Eingabe)
            );
        }
        assert!(
            lesen(
                &mit(&push(), &["ziel", "url"], json!("a".repeat(2048))),
                Seite::Push
            )
            .is_ok()
        );
        assert!(
            lesen(
                &mit(&push(), &["ziel", "url"], json!("file:///x")),
                Seite::Push
            )
            .is_ok()
        );
        assert_eq!(
            lesen(
                &mit(&push(), &["ziel", "hauptzweig"], json!(null)),
                Seite::Push
            ),
            Err(Code::Eingabe)
        );
        assert_eq!(
            lesen(
                &mit(&push(), &["ziel", "hauptzweig"], json!("refs/heads/main")),
                Seite::Push
            ),
            Err(Code::Eingabe)
        );
        assert_eq!(
            lesen(
                &mit(&push(), &["ziel", "zweig"], json!("a//b")),
                Seite::Push
            ),
            Err(Code::Eingabe)
        );
        assert_eq!(
            lesen(&mit(&push(), &["ziel", "zweig"], json!(3)), Seite::Push),
            Err(Code::Eingabe)
        );
        assert_eq!(
            lesen(&mit(&push(), &["ziel", "zweig"], json!(null)), Seite::Push)
                .expect("tag")
                .ziel
                .zweig,
            None
        );
        assert_eq!(
            lesen(&ohne(&push(), &["ziel", "zweig"]), Seite::Push),
            Err(Code::Eingabe)
        );
        assert_eq!(
            lesen(&mit(&push(), &["ziel", "extra"], json!(1)), Seite::Push),
            Err(Code::Eingabe)
        );
        assert_eq!(
            lesen(
                &mit(&export(), &["ziel", "zweig"], json!("x")),
                Seite::Export
            ),
            Err(Code::Eingabe)
        );
        assert_eq!(
            lesen(
                &mit(&export(), &["ziel", "hauptzweig"], json!("main")),
                Seite::Export
            ),
            Err(Code::Eingabe)
        );
    }

    #[test]
    fn commits_im_push() {
        assert_eq!(
            lesen(&mit(&push(), &["commits"], json!([])), Seite::Push),
            Err(Code::Eingabe)
        );
        assert_eq!(
            lesen(&mit(&push(), &["commits"], json!({})), Seite::Push),
            Err(Code::Eingabe)
        );
        for k in ["hash", "nachricht", "autor", "committer"] {
            assert_eq!(
                lesen(&ohne(&push(), &["commits", "0", k]), Seite::Push),
                Err(Code::Eingabe),
                "{k}"
            );
        }
        assert_eq!(
            lesen(
                &mit(&push(), &["commits", "0", "extra"], json!(1)),
                Seite::Push
            ),
            Err(Code::Eingabe)
        );
        for h in ["1".repeat(39), "A".repeat(40), "g".repeat(40)] {
            assert_eq!(
                lesen(
                    &mit(&push(), &["commits", "0", "hash"], json!(h)),
                    Seite::Push
                ),
                Err(Code::Eingabe)
            );
        }
        assert!(
            lesen(
                &mit(&push(), &["commits", "0", "hash"], json!("a".repeat(64))),
                Seite::Push
            )
            .is_ok()
        );
        assert_eq!(
            lesen(
                &mit(&push(), &["commits", "0", "nachricht"], json!(5)),
                Seite::Push
            ),
            Err(Code::Eingabe)
        );
        assert!(
            lesen(
                &mit(&push(), &["commits", "0", "nachricht"], json!("a\nb\u{0}")),
                Seite::Push
            )
            .is_ok()
        );
    }

    #[test]
    fn identitaeten_im_commit() {
        for feld in ["autor", "committer"] {
            for k in ["name", "mail"] {
                assert_eq!(
                    lesen(&ohne(&push(), &["commits", "0", feld, k]), Seite::Push),
                    Err(Code::Eingabe)
                );
                for w in ["a<b", "a>b", "a\nb", "a\tb", "a\u{7f}b"] {
                    assert_eq!(
                        lesen(
                            &mit(&push(), &["commits", "0", feld, k], json!(w)),
                            Seite::Push
                        ),
                        Err(Code::Eingabe),
                        "{w:?}"
                    );
                }
                assert_eq!(
                    lesen(
                        &mit(&push(), &["commits", "0", feld, k], json!("a".repeat(513))),
                        Seite::Push
                    ),
                    Err(Code::Eingabe)
                );
                assert_eq!(
                    lesen(
                        &mit(&push(), &["commits", "0", feld, k], json!(7)),
                        Seite::Push
                    ),
                    Err(Code::Eingabe)
                );
                assert!(
                    lesen(
                        &mit(&push(), &["commits", "0", feld, k], json!("a".repeat(512))),
                        Seite::Push
                    )
                    .is_ok()
                );
                assert!(
                    lesen(
                        &mit(&push(), &["commits", "0", feld, k], json!("")),
                        Seite::Push
                    )
                    .is_ok()
                );
            }
            assert_eq!(
                lesen(
                    &mit(&push(), &["commits", "0", feld, "extra"], json!("x")),
                    Seite::Push
                ),
                Err(Code::Eingabe)
            );
        }
    }

    #[test]
    fn pfade() {
        for p in ["a", "a/b", "src/lib.rs", ".claude/x", "a b", "ä/ö"] {
            assert!(pfad_gueltig(p), "{p}");
        }
        for p in [
            "", "/a", "a/", "a//b", "./a", "a/./b", "../a", "a/..", "a\\b", ".",
        ] {
            assert!(!pfad_gueltig(p), "{p:?}");
        }
        assert!(pfad_gueltig(&"a".repeat(4096)));
        assert!(!pfad_gueltig(&"a".repeat(4097)));
    }

    #[test]
    fn aenderungen_im_push() {
        let basis = push();
        let a = |art: &str, inhalt: Value| {
            mit(
                &basis,
                &["aenderungen"],
                json!([{"pfad": "a.rs", "art": art, "inhalt": inhalt}]),
            )
        };
        let e = lesen(&a("geaendert", json!({"text": "x"})), Seite::Push).expect("valid");
        assert_eq!(e.aenderungen[0].art, DateiArt::Geaendert);
        let e = lesen(&a("geloescht", json!(null)), Seite::Push).expect("valid");
        assert_eq!(e.aenderungen[0].art, DateiArt::Geloescht);
        assert_eq!(e.aenderungen[0].inhalt, None);
        assert_eq!(
            lesen(&a("geloescht", json!({"text": "x"})), Seite::Push),
            Err(Code::Eingabe)
        );
        assert_eq!(
            lesen(&a("neu", json!(null)), Seite::Push),
            Err(Code::Eingabe)
        );
        assert_eq!(
            lesen(&a("geaendert", json!(null)), Seite::Push),
            Err(Code::Eingabe)
        );
        assert_eq!(
            lesen(&a("umbenannt", json!({"text": "x"})), Seite::Push),
            Err(Code::Eingabe)
        );
        assert_eq!(
            lesen(&a("neu", json!({"text": "x", "hex": "00"})), Seite::Push),
            Err(Code::Eingabe)
        );
        assert_eq!(
            lesen(&a("neu", json!({"teile": ["a", "b"]})), Seite::Push),
            Err(Code::Eingabe)
        );
        assert_eq!(
            lesen(&a("neu", json!({"text": 5})), Seite::Push),
            Err(Code::Eingabe)
        );
        assert_eq!(
            lesen(&a("neu", json!({"hex": "abc"})), Seite::Push),
            Err(Code::Eingabe)
        );
        assert_eq!(
            lesen(&a("neu", json!({"hex": "zz"})), Seite::Push),
            Err(Code::Eingabe)
        );
        assert_eq!(lesen(&a("neu", json!({})), Seite::Push), Err(Code::Eingabe));
        assert_eq!(
            lesen(&a("neu", json!("x")), Seite::Push),
            Err(Code::Eingabe)
        );
        let e = lesen(&a("neu", json!({"hex": "00ffAb"})), Seite::Push).expect("valid");
        assert_eq!(
            e.aenderungen[0].inhalt.as_deref(),
            Some(&[0, 255, 0xab][..])
        );
        let e = lesen(&a("neu", json!({"hex": ""})), Seite::Push).expect("valid");
        assert_eq!(e.aenderungen[0].inhalt.as_deref(), Some(&b""[..]));
        assert_eq!(
            lesen(
                &mit(
                    &basis,
                    &["aenderungen"],
                    json!([{"pfad": "../a", "art": "neu", "inhalt": {"text": "x"}}])
                ),
                Seite::Push
            ),
            Err(Code::Eingabe)
        );
        assert_eq!(
            lesen(
                &mit(
                    &basis,
                    &["aenderungen"],
                    json!([{"pfad": "a", "art": "neu"}])
                ),
                Seite::Push
            ),
            Err(Code::Eingabe)
        );
        assert_eq!(
            lesen(&mit(&basis, &["aenderungen"], json!({})), Seite::Push),
            Err(Code::Eingabe)
        );
        assert!(lesen(&mit(&basis, &["aenderungen"], json!([])), Seite::Push).is_ok());
    }

    #[test]
    fn pfade_sind_im_push_eindeutig() {
        let d = |p: &str| json!({"pfad": p, "art": "neu", "inhalt": {"text": "x"}});
        assert_eq!(
            lesen(
                &mit(&push(), &["aenderungen"], json!([d("a"), d("b"), d("a")])),
                Seite::Push
            ),
            Err(Code::Eingabe)
        );
        assert!(
            lesen(
                &mit(&push(), &["aenderungen"], json!([d("a"), d("A"), d("a/b")])),
                Seite::Push
            )
            .is_ok()
        );
    }

    #[test]
    fn der_export_nimmt_nur_neue_dateien_ohne_commits() {
        let d = |art: &str| json!([{"pfad": "a", "art": art, "inhalt": {"text": "x"}}]);
        assert!(lesen(&mit(&export(), &["aenderungen"], d("neu")), Seite::Export).is_ok());
        assert_eq!(
            lesen(
                &mit(&export(), &["aenderungen"], d("geaendert")),
                Seite::Export
            ),
            Err(Code::Eingabe)
        );
        assert_eq!(
            lesen(
                &mit(
                    &export(),
                    &["aenderungen"],
                    json!([{"pfad": "a", "art": "geloescht", "inhalt": null}])
                ),
                Seite::Export
            ),
            Err(Code::Eingabe)
        );
        assert_eq!(
            lesen(&mit(&export(), &["commits"], json!([])), Seite::Export),
            Err(Code::Eingabe)
        );
        assert!(lesen(&mit(&export(), &["freigabe"], json!(null)), Seite::Export).is_ok());
        let fg = json!({"kennung": "fg-a", "hash": "1".repeat(40), "ziel": "x", "zweig": "y"});
        assert_eq!(
            lesen(&mit(&export(), &["freigabe"], fg), Seite::Export),
            Err(Code::Eingabe)
        );
    }

    #[test]
    fn die_freigabe() {
        let fg = |k: &str| json!({"kennung": k, "hash": "1".repeat(40), "ziel": "git.example.invalid/team/produkt", "zweig": "main"});
        let e = lesen(
            &mit(&push(), &["freigabe"], fg("fg-beispiel-1")),
            Seite::Push,
        )
        .expect("valid");
        let f = e.freigabe.expect("approval");
        assert_eq!(
            (
                f.kennung.as_str(),
                f.hash.as_str(),
                f.ziel.as_str(),
                f.zweig.as_str()
            ),
            (
                "fg-beispiel-1",
                "1".repeat(40).as_str(),
                "git.example.invalid/team/produkt",
                "main"
            )
        );
        assert!(
            lesen(
                &mit(
                    &push(),
                    &["freigabe"],
                    fg(&format!("fg-{}", "a".repeat(60)))
                ),
                Seite::Push
            )
            .is_ok()
        );
        for k in [
            "fg-",
            "x-a",
            "fg-A",
            "fg-a b",
            &format!("fg-{}", "a".repeat(61)),
            "fg_a",
            "",
        ] {
            assert_eq!(
                lesen(&mit(&push(), &["freigabe"], fg(k)), Seite::Push),
                Err(Code::Eingabe),
                "{k}"
            );
        }
        for k in ["kennung", "hash", "ziel", "zweig"] {
            let w = mit(&push(), &["freigabe"], fg("fg-a"));
            assert_eq!(
                lesen(&ohne(&w, &["freigabe", k]), Seite::Push),
                Err(Code::Eingabe),
                "{k}"
            );
        }
        let w = mit(&push(), &["freigabe", "extra"], json!(1));
        assert_eq!(lesen(&w, Seite::Push), Err(Code::Eingabe));
        let w = mit(
            &mit(&push(), &["freigabe"], fg("fg-a")),
            &["freigabe", "hash"],
            json!("x"),
        );
        assert_eq!(lesen(&w, Seite::Push), Err(Code::Eingabe));
        assert_eq!(
            lesen(&mit(&push(), &["freigabe"], json!("fg-a")), Seite::Push),
            Err(Code::Eingabe)
        );
    }

    #[test]
    fn zweig_als_ref_und_nullhash() {
        for z in ["refs/tags/v1", "refs/for/main", "refs/notes/commits"] {
            let e = lesen(&mit(&push(), &["ziel", "zweig"], json!(z)), Seite::Push).expect("valid");
            assert_eq!(e.ziel.zweig.as_deref(), Some(z));
            assert!(ist_ref_ohne_zweig(z));
        }
        for z in [
            "refs/heads/main",
            "refs/",
            "refs//a",
            "refs/a..b",
            "refs/a.lock",
            "refs/tags/a b",
        ] {
            assert_eq!(
                lesen(&mit(&push(), &["ziel", "zweig"], json!(z)), Seite::Push).map(|_| ()),
                Err(Code::Eingabe),
                "{z}"
            );
        }
        assert!(!ist_ref_ohne_zweig("feature/x"));
        // The hauptzweig stays a branch.
        assert_eq!(
            lesen(
                &mit(&push(), &["ziel", "hauptzweig"], json!("refs/tags/v1")),
                Seite::Push
            )
            .map(|_| ()),
            Err(Code::Eingabe)
        );
        // A deleted ref: exactly one commit with the zero hash, empty message and identity, no change.
        let leer = json!({"name": "", "mail": ""});
        let null =
            json!([{"hash": "0".repeat(40), "nachricht": "", "autor": leer, "committer": leer}]);
        let weg = mit(
            &mit(&push(), &["commits"], null.clone()),
            &["aenderungen"],
            json!([]),
        );
        assert!(lesen(&weg, Seite::Push).expect("valid").ist_loeschen());
        assert_eq!(
            lesen(&mit(&push(), &["commits"], null), Seite::Push).map(|_| ()),
            Err(Code::Eingabe)
        );
        for (k, w) in [("nachricht", json!("x")), ("autor", identitaet_json())] {
            let c = json!([{"hash": "0".repeat(40), "nachricht": "", "autor": leer, "committer": leer}]);
            let c = mit(&c, &["0", k], w);
            let x = mit(&mit(&push(), &["commits"], c), &["aenderungen"], json!([]));
            assert_eq!(
                lesen(&x, Seite::Push).map(|_| ()),
                Err(Code::Eingabe),
                "{k}"
            );
        }
        let zwei = json!([{"hash": "0".repeat(40), "nachricht": "", "autor": leer, "committer": leer},
                          {"hash": "1".repeat(40), "nachricht": "", "autor": leer, "committer": leer}]);
        let x = mit(
            &mit(&push(), &["commits"], zwei),
            &["aenderungen"],
            json!([]),
        );
        assert_eq!(lesen(&x, Seite::Push).map(|_| ()), Err(Code::Eingabe));
        assert!(!lesen(&push(), Seite::Push).expect("valid").ist_loeschen());
        // Each half of an identity counts: a name or a mail alone is no deleted ref.
        let mut halb = lesen(&weg, Seite::Push).expect("valid");
        halb.commits[0].autor.name = "x".to_owned();
        assert!(!halb.ist_loeschen());
        let mut halb = lesen(&weg, Seite::Push).expect("valid");
        halb.commits[0].committer.mail = "x@example.invalid".to_owned();
        assert!(!halb.ist_loeschen());
        assert!(null_hash(&"0".repeat(64)) && !null_hash(&"1".repeat(40)));
    }
}
