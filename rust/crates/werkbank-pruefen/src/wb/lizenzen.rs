//! `wb lizenzen` (contract `rust/spec/paket`, section "Stückliste (A75)"): the bill of materials from `lizenzen\sbom.cdx.json`,
//! one line per library `<name>TAB<version>TAB<lizenz>TAB<herkunft>`, sorted by name, then version, byte for byte.
//!
//! The file is the one that the package build writes (`rust/paket/bau.py`, `sbom_schreiben`): a `CycloneDX` document whose
//! `components` each carry `name`, `version`, one licence expression and `purl` `pkg:cargo/<name>@<version>`. A delivered foreign
//! file (Bun, ripgrep and their licence texts) carries `purl` `pkg:generic/<name>@<version>` and one `SHA-256` hash instead; it gives
//! a line of its own with the origin `geliefert` (A75 names the delivered runtimes). Every breach of the form of the contract ends
//! with [`Ende::StuecklisteForm`]; no line is printed then.

use super::Ende;
use crate::ohne_doppel;
use serde_json::Value;

/// The origin of a library of the registry of crates.
const HERKUNFT: &str = "crates.io";

/// The origin of a delivered foreign file.
const HERKUNFT_GELIEFERT: &str = "geliefert";

fn zeichen_ok(text: &str, hoechstens: usize, erlaubt: impl Fn(char) -> bool) -> bool {
    !text.is_empty() && text.len() <= hoechstens && text.chars().all(erlaubt)
}

/// `name`: `[A-Za-z0-9_.-]`, 1 to 64 characters.
fn name_ok(t: &str) -> bool {
    zeichen_ok(t, 64, |c| c.is_ascii_alphanumeric() || "_.-".contains(c))
}

/// `version`: `[0-9A-Za-z.+-]`, 1 to 64 characters.
fn version_ok(t: &str) -> bool {
    zeichen_ok(t, 64, |c| c.is_ascii_alphanumeric() || ".+-".contains(c))
}

/// The characters of a licence expression: `[A-Za-z0-9.+() -]`.
fn lizenz_zeichen(c: char) -> bool {
    c.is_ascii_alphanumeric() || ".+() -".contains(c)
}

/// `lizenz`: an SPDX expression of `[A-Za-z0-9.+() -]`, 1 to 128 characters.
fn lizenz_ok(t: &str) -> bool {
    zeichen_ok(t, 128, lizenz_zeichen)
}

/// The longest licence expression of a delivered foreign file: the build joins the parts of a program with `AND`.
const FREMD_LIZENZ_HOECHSTENS: usize = 4096;

/// Exactly one hash, `alg` `SHA-256`, `content` 64 characters `[0-9a-f]`.
fn sha256_ok(k: &Value) -> bool {
    let Some([h]) = k.get("hashes").and_then(Value::as_array).map(Vec::as_slice) else {
        return false;
    };
    h.get("alg").and_then(Value::as_str) == Some("SHA-256")
        && h.get("content").and_then(Value::as_str).is_some_and(|c| {
            c.len() == 64 && c.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
        })
}

/// One line of the list: `(name, version, lizenz, herkunft)`.
type Zeile = (String, String, String, &'static str);

/// One component as its line, or `None` when it breaks the form.
fn eintrag(k: &Value) -> Option<Zeile> {
    let name = k.get("name")?.as_str()?;
    let version = k.get("version")?.as_str()?;
    let lizenzen = k.get("licenses")?.as_array()?;
    let [lizenz] = lizenzen.as_slice() else {
        return None;
    };
    let lizenz = lizenz.get("expression")?.as_str()?;
    let purl = k.get("purl")?.as_str()?;
    if !(name_ok(name) && version_ok(version)) {
        return None;
    }
    let zeile = |herkunft| {
        (
            name.to_owned(),
            version.to_owned(),
            lizenz.to_owned(),
            herkunft,
        )
    };
    if purl == format!("pkg:cargo/{name}@{version}") {
        return lizenz_ok(lizenz).then(|| zeile(HERKUNFT));
    }
    let fremd = purl == format!("pkg:generic/{name}@{version}")
        && zeichen_ok(lizenz, FREMD_LIZENZ_HOECHSTENS, lizenz_zeichen)
        && sha256_ok(k);
    fremd.then(|| zeile(HERKUNFT_GELIEFERT))
}

/// The lines of the bill of materials in `bytes`.
///
/// # Errors
/// [`Ende::StuecklisteForm`] for bytes that are not a JSON document without a duplicate key, without a non-empty array
/// `components`, with a component that breaks the form, without a library, or with one name in one version twice.
pub fn zeilen(bytes: &[u8]) -> Result<Vec<String>, Ende> {
    let doc = ohne_doppel::lesen(bytes).map_err(|_| Ende::StuecklisteForm)?;
    let komponenten = doc
        .get("components")
        .and_then(Value::as_array)
        .filter(|k| !k.is_empty())
        .ok_or(Ende::StuecklisteForm)?;
    let mut liste = komponenten
        .iter()
        .map(eintrag)
        .collect::<Option<Vec<_>>>()
        .ok_or(Ende::StuecklisteForm)?;
    if !liste.iter().any(|z| z.3 == HERKUNFT) {
        return Err(Ende::StuecklisteForm);
    }
    liste.sort_by(|a, b| (a.0.as_bytes(), a.1.as_bytes()).cmp(&(b.0.as_bytes(), b.1.as_bytes())));
    if liste
        .windows(2)
        .any(|w| w[0].0 == w[1].0 && w[0].1 == w[1].1)
    {
        return Err(Ende::StuecklisteForm);
    }
    Ok(liste
        .into_iter()
        .map(|(n, v, l, h)| format!("{n}\t{v}\t{l}\t{h}"))
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn komp(name: &str, version: &str, lizenz: &str) -> Value {
        serde_json::json!({
            "type": "library", "name": name, "version": version,
            "licenses": [{"expression": lizenz}], "purl": format!("pkg:cargo/{name}@{version}"),
        })
    }

    fn doc(k: &[Value]) -> Vec<u8> {
        serde_json::to_vec(&serde_json::json!({
            "bomFormat": "CycloneDX", "specVersion": "1.6", "version": 1,
            "metadata": {"component": {"type": "application", "name": "werkbank", "version": "0.1.0"}},
            "components": k,
        }))
        .expect("json")
    }

    #[test]
    fn lines_are_sorted_by_name_then_version_bytewise() {
        let b = doc(&[
            komp("serde", "1.0.2", "MIT OR Apache-2.0"),
            komp("Zeta", "1.0.0", "MIT"),
            komp("serde", "1.0.10", "MIT OR Apache-2.0"),
            komp("anyhow", "1.0.0", "MIT OR Apache-2.0"),
        ]);
        assert_eq!(
            zeilen(&b),
            Ok(vec![
                "Zeta\t1.0.0\tMIT\tcrates.io".to_owned(),
                "anyhow\t1.0.0\tMIT OR Apache-2.0\tcrates.io".to_owned(),
                "serde\t1.0.10\tMIT OR Apache-2.0\tcrates.io".to_owned(),
                "serde\t1.0.2\tMIT OR Apache-2.0\tcrates.io".to_owned(),
            ])
        );
    }

    #[test]
    fn the_form_of_the_build_is_read() {
        // The exact form of `sbom_schreiben` in rust/paket/bau.py (indent 1).
        let b = b"{\n \"bomFormat\": \"CycloneDX\",\n \"specVersion\": \"1.6\",\n \"version\": 1,\n \"metadata\": {\n  \"component\": {\n   \"type\": \"application\",\n   \"name\": \"werkbank\",\n   \"version\": \"0.1.0\"\n  }\n },\n \"components\": [\n  {\n   \"type\": \"library\",\n   \"name\": \"unicode-ident\",\n   \"version\": \"1.0.12\",\n   \"licenses\": [\n    {\n     \"expression\": \"(MIT OR Apache-2.0) AND Unicode-3.0\"\n    }\n   ],\n   \"purl\": \"pkg:cargo/unicode-ident@1.0.12\"\n  }\n ]\n}\n";
        assert_eq!(
            zeilen(b),
            Ok(vec![
                "unicode-ident\t1.0.12\t(MIT OR Apache-2.0) AND Unicode-3.0\tcrates.io".to_owned()
            ])
        );
    }

    #[test]
    fn every_breach_of_the_form_refuses() {
        let gut = komp("serde", "1.0.0", "MIT");
        let mut ohne_purl = gut.clone();
        ohne_purl["purl"] = Value::from("pkg:npm/serde@1.0.0");
        let mut zwei_lizenzen = gut.clone();
        zwei_lizenzen["licenses"] =
            serde_json::json!([{"expression": "MIT"}, {"expression": "MIT"}]);
        let mut lizenz_id = gut.clone();
        lizenz_id["licenses"] = serde_json::json!([{"license": {"id": "MIT"}}]);
        let mut ohne_version = gut.clone();
        ohne_version
            .as_object_mut()
            .expect("objekt")
            .remove("version");
        let faelle: Vec<Vec<u8>> = vec![
            b"".to_vec(),
            b"[]".to_vec(),
            b"{\"components\": []}".to_vec(),
            b"{\"components\": {}}".to_vec(),
            b"{\"components\": [], \"components\": []}".to_vec(),
            doc(&[ohne_purl]),
            doc(&[zwei_lizenzen]),
            doc(&[lizenz_id]),
            doc(&[ohne_version]),
            doc(&[komp("", "1.0.0", "MIT")]),
            doc(&[komp("a b", "1.0.0", "MIT")]),
            doc(&[komp(&"a".repeat(65), "1.0.0", "MIT")]),
            doc(&[komp("a", "1.0.0 ", "MIT")]),
            doc(&[komp("a", "1.0.0", "")]),
            doc(&[komp("a", "1.0.0", "MIT/Apache")]),
            doc(&[komp("a", "1.0.0", &"M".repeat(129))]),
            doc(&[komp("a", "1.0.0", "MIT\tX")]),
            doc(&[komp("a", "1.0.0", "MIT"), komp("a", "1.0.0", "MIT")]),
        ];
        for (i, f) in faelle.iter().enumerate() {
            assert_eq!(zeilen(f), Err(Ende::StuecklisteForm), "case {i}");
        }
    }

    #[test]
    fn the_limits_of_the_fields_pass() {
        let name = "a".repeat(64);
        let version = "1".repeat(64);
        let lizenz = "M".repeat(128);
        assert_eq!(
            zeilen(&doc(&[komp(&name, &version, &lizenz)])),
            Ok(vec![format!("{name}\t{version}\t{lizenz}\tcrates.io")])
        );
        assert_eq!(
            zeilen(&doc(&[komp(
                "a_b.c-d",
                "1.0.0+x-y",
                "Apache-2.0 WITH LLVM-exception"
            )])),
            Ok(vec![
                "a_b.c-d\t1.0.0+x-y\tApache-2.0 WITH LLVM-exception\tcrates.io".to_owned()
            ])
        );
    }
    fn fremd(name: &str, version: &str, lizenz: &str) -> Value {
        serde_json::json!({
            "type": "application", "name": name, "version": version,
            "hashes": [{"alg": "SHA-256", "content": "0123456789abcdef".repeat(4)}],
            "licenses": [{"expression": lizenz}], "purl": format!("pkg:generic/{name}@{version}"),
        })
    }

    #[test]
    fn a_delivered_foreign_file_gives_its_own_line() {
        let b = doc(&[
            komp("serde", "1.0.0", "MIT"),
            fremd("bun", "1.4.4", "MIT AND (Apache-2.0 OR MIT)"),
            fremd(
                "rg-lizenz",
                "d6375c72affe0f70222cdcb45012b10f0bf3a9d5",
                "Unlicense OR MIT",
            ),
        ]);
        assert_eq!(
            zeilen(&b),
            Ok(vec![
                "bun\t1.4.4\tMIT AND (Apache-2.0 OR MIT)\tgeliefert".to_owned(),
                "rg-lizenz\td6375c72affe0f70222cdcb45012b10f0bf3a9d5\tUnlicense OR MIT\tgeliefert"
                    .to_owned(),
                "serde\t1.0.0\tMIT\tcrates.io".to_owned(),
            ])
        );
        // the longest expression of a foreign file passes; a library keeps its bound of 128
        let lang = "M".repeat(FREMD_LIZENZ_HOECHSTENS);
        assert_eq!(
            zeilen(&doc(&[
                komp("serde", "1.0.0", "MIT"),
                fremd("bun", "1.4.4", &lang)
            ])),
            Ok(vec![
                format!("bun\t1.4.4\t{lang}\tgeliefert"),
                "serde\t1.0.0\tMIT\tcrates.io".to_owned(),
            ])
        );
        // a foreign file and a library with the same name in the same version are one line twice
        assert_eq!(
            zeilen(&doc(&[
                komp("bun", "1.4.4", "MIT"),
                fremd("bun", "1.4.4", "MIT")
            ])),
            Err(Ende::StuecklisteForm)
        );
    }

    #[test]
    fn the_form_of_a_foreign_file_of_the_build_is_read() {
        // The exact form of `sbom_schreiben` in rust/paket/bau.py (indent 1) for a line fremd: after a library.
        let b = b"{\n \"components\": [\n  {\n   \"type\": \"library\",\n   \"name\": \"serde\",\n   \"version\": \"1.0.0\",\n   \"licenses\": [\n    {\n     \"expression\": \"MIT\"\n    }\n   ],\n   \"purl\": \"pkg:cargo/serde@1.0.0\"\n  },\n  {\n   \"type\": \"file\",\n   \"name\": \"bun-lizenz\",\n   \"version\": \"1.4.4\",\n   \"hashes\": [\n    {\n     \"alg\": \"SHA-256\",\n     \"content\": \"362fe32c954ec829240bd7429c53d705eef08c6bfa45ffc2d02005f857cba4dd\"\n    }\n   ],\n   \"licenses\": [\n    {\n     \"expression\": \"MIT AND BSD-3-Clause\"\n    }\n   ],\n   \"purl\": \"pkg:generic/bun-lizenz@1.4.4\"\n  }\n ]\n}\n";
        assert_eq!(
            zeilen(b),
            Ok(vec![
                "bun-lizenz\t1.4.4\tMIT AND BSD-3-Clause\tgeliefert".to_owned(),
                "serde\t1.0.0\tMIT\tcrates.io".to_owned(),
            ])
        );
    }

    #[test]
    fn every_breach_of_the_form_of_a_foreign_file_refuses() {
        let gut = fremd("bun", "1.4.4", "MIT");
        let mit = |feld: &str, wert: Value| {
            let mut k = gut.clone();
            k[feld] = wert;
            k
        };
        let mut ohne_hash = gut.clone();
        ohne_hash.as_object_mut().expect("objekt").remove("hashes");
        let hash = |alg: &str, inhalt: &str| serde_json::json!([{"alg": alg, "content": inhalt}]);
        let sha = "0123456789abcdef".repeat(4);
        let faelle = [
            mit("purl", Value::from("pkg:generic/bunx@1.4.4")),
            mit("purl", Value::from("pkg:generic/bun@1.4.5")),
            mit("purl", Value::from("pkg:npm/bun@1.4.4")),
            ohne_hash,
            mit("hashes", serde_json::json!([])),
            mit(
                "hashes",
                serde_json::json!({"alg": "SHA-256", "content": sha}),
            ),
            mit(
                "hashes",
                serde_json::json!([{"alg": "SHA-256", "content": sha}, {"alg": "SHA-256", "content": sha}]),
            ),
            mit("hashes", hash("SHA-1", &sha)),
            mit("hashes", serde_json::json!([{"content": sha}])),
            mit("hashes", serde_json::json!([{"alg": "SHA-256"}])),
            mit("hashes", hash("SHA-256", &sha[1..])),
            mit("hashes", hash("SHA-256", &format!("{sha}0"))),
            mit("hashes", hash("SHA-256", &sha.to_uppercase())),
            mit("hashes", hash("SHA-256", &sha.replace('f', "g"))),
            mit("licenses", serde_json::json!([{"expression": ""}])),
            mit(
                "licenses",
                serde_json::json!([{"expression": "MIT/Apache"}]),
            ),
            mit(
                "licenses",
                serde_json::json!([{"expression": "M".repeat(FREMD_LIZENZ_HOECHSTENS + 1)}]),
            ),
            mit(
                "licenses",
                serde_json::json!([{"expression": "MIT"}, {"expression": "MIT"}]),
            ),
            fremd("a b", "1.4.4", "MIT"),
            fremd("bun", "1.4.4 ", "MIT"),
        ];
        for (i, f) in faelle.iter().enumerate() {
            let b = doc(&[komp("serde", "1.0.0", "MIT"), f.clone()]);
            assert_eq!(zeilen(&b), Err(Ende::StuecklisteForm), "case {i}");
        }
        // counter-case: the good foreign file passes beside the library
        assert!(zeilen(&doc(&[komp("serde", "1.0.0", "MIT"), gut.clone()])).is_ok());
        // a document of foreign files without a library breaks the form: the product always ships libraries
        assert_eq!(zeilen(&doc(&[gut])), Err(Ende::StuecklisteForm));
    }
}
