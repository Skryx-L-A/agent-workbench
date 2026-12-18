//! Helpers of the case runners: the folder of the contract, base64 and the cases.
#![allow(dead_code, reason = "every runner uses a part of the helpers")]

use std::path::PathBuf;

use serde_json::Value;

/// The folder `rust/spec/sicherung`.
pub fn vertrag() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../spec/sicherung")
}

/// One case file as JSON.
pub fn fall(name: &str) -> Value {
    let pfad = vertrag().join("faelle").join(format!("{name}.json"));
    let text = std::fs::read_to_string(&pfad).expect("the case file is readable");
    serde_json::from_str(&text).expect("the case file is JSON")
}

/// The names of all case files, sorted.
pub fn alle_faelle() -> Vec<String> {
    let mut n: Vec<String> = std::fs::read_dir(vertrag().join("faelle"))
        .expect("the case folder is readable")
        .map(|e| {
            e.expect("an entry")
                .file_name()
                .to_string_lossy()
                .into_owned()
        })
        .filter_map(|n| n.strip_suffix(".json").map(str::to_owned))
        .collect();
    n.sort();
    n
}

/// Decodes standard base64 with padding.
pub fn b64(text: &str) -> Vec<u8> {
    let wert = |c: u8| -> u32 {
        match c {
            b'A'..=b'Z' => u32::from(c - b'A'),
            b'a'..=b'z' => u32::from(c - b'a') + 26,
            b'0'..=b'9' => u32::from(c - b'0') + 52,
            b'+' => 62,
            b'/' => 63,
            _ => panic!("no base64: {c}"),
        }
    };
    let b = text.trim_end_matches('=').as_bytes();
    let mut aus = Vec::with_capacity(b.len() * 3 / 4);
    for block in b.chunks(4) {
        let mut n = 0u32;
        for (i, c) in block.iter().enumerate() {
            n |= wert(*c) << (18 - 6 * i);
        }
        let bytes = n.to_be_bytes();
        aus.extend_from_slice(&bytes[1..block.len()]);
    }
    aus
}

/// Lower-case hex to bytes.
pub fn hex(text: &str) -> Vec<u8> {
    sicherung::format::hex_lesen(text).expect("hex")
}

/// The key of a key file text.
pub fn schluessel(text: &str) -> [u8; 32] {
    sicherung::schluessel::lesen(text.as_bytes()).expect("key file")
}
