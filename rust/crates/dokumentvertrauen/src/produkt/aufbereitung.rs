//! Chunk-Grenzen und Speicherprofile.

use std::collections::HashSet;

use crate::vertrag::json;
use crate::vertrag::wert::Wert;
use crate::vertrag::{Ergebnis, Fehler};

use super::{frontmatter, liste, sha, text, trim};

const TRENNER: [&str; 4] = ["\n\n", "\n", ". ", " "];

fn teile(s: &str, groesse: i64, ueberlappung: i64, tiefe: usize, aus: &mut Vec<String>) {
    let s = trim(s);
    if s.is_empty() {
        return;
    }
    if s.chars().count() as i64 <= groesse {
        aus.push(s.to_owned());
        return;
    }
    let Some(&trenner) = TRENNER.get(tiefe) else {
        let mut grenzen: Vec<usize> = s.char_indices().map(|(i, _)| i).collect();
        grenzen.push(s.len());
        let laenge = (grenzen.len() - 1) as i64;
        let schritt = groesse.saturating_sub(ueberlappung).max(1) as usize;
        for i in (0..laenge).step_by(schritt) {
            let ende = i.saturating_add(groesse);
            let ende = if ende < 0 { ende + laenge } else { ende };
            aus.push(s[grenzen[i as usize]..grenzen[ende.clamp(i, laenge) as usize]].to_owned());
        }
        return;
    };
    let mut puffer = String::new();
    let mut laenge = 0;
    for abschnitt in s.split(trenner) {
        let teil = abschnitt.chars().count() as i64;
        let neu = laenge
            + teil
            + if puffer.is_empty() {
                0
            } else {
                trenner.len() as i64
            };
        if neu <= groesse {
            if !puffer.is_empty() {
                puffer.push_str(trenner);
            }
            puffer.push_str(abschnitt);
            laenge = neu;
        } else {
            if !puffer.is_empty() {
                teile(&puffer, groesse, ueberlappung, tiefe + 1, aus);
            }
            puffer.clear();
            puffer.push_str(abschnitt);
            laenge = teil;
        }
    }
    if !puffer.is_empty() {
        teile(&puffer, groesse, ueberlappung, tiefe + 1, aus);
    }
}

/// Schneidet nach Absatz, Zeile, Satz und Wort; Positionen zählen Codepunkte.
pub fn chunks(s: &str, groesse: i64, ueberlappung: i64) -> Vec<String> {
    let mut aus = Vec::new();
    teile(s, groesse, ueberlappung, 0, &mut aus);
    if ueberlappung > 0 {
        for i in (1..aus.len()).rev() {
            let von = aus[i - 1]
                .char_indices()
                .rev()
                .nth(ueberlappung as usize - 1)
                .map_or(0, |(j, _)| j);
            aus[i] = format!("{} {}", &aus[i - 1][von..], aus[i]);
        }
    }
    aus
}

/// Bildet Chunks mit IDs und SHA-256.
pub fn zerlege(datei: &str, inhalt: &str, groesse: i64, ueberlappung: i64) -> Wert {
    liste(
        chunks(inhalt, groesse, ueberlappung)
            .into_iter()
            .enumerate()
            .map(|(i, s)| {
                let hash = sha(s.as_bytes());
                Wert::abbild([
                    ("chunk_id", text(format!("{datei}#{i}"))),
                    ("datei", text(datei)),
                    ("index", Wert::Int(i as i64)),
                    ("text", text(s)),
                    ("sha256", text(hash)),
                ])
            }),
    )
}

/// Bereitet Rohbytes gemäß dem strikten UTF-8-Profil `wb-text/1` auf.
pub fn inhaltsprofil(roh: &[u8]) -> Ergebnis<Wert> {
    let quelle = std::str::from_utf8(roh.strip_prefix(b"\xef\xbb\xbf").unwrap_or(roh))
        .map_err(|_| Fehler::neu("Eingang ist kein gültiges UTF-8"))?;
    let (felder, inhalt) = frontmatter::trenne(quelle);
    let inhalt = if felder.is_some() {
        inhalt.trim_start_matches(['\r', '\n'])
    } else {
        inhalt
    };
    Ok(Wert::abbild([
        ("inhalt", text(inhalt)),
        ("front_matter", felder.unwrap_or(Wert::Null)),
        ("roh_sha256", text(sha(roh))),
        ("inhalt_sha256", text(sha(inhalt.as_bytes()))),
    ]))
}

const INDEXER_FELDER: [(&str, &str); 8] = [
    ("source", "source_file"),
    ("format", "source_format"),
    ("source_modified", "source_modified"),
    ("converted_at", "converted_at"),
    ("title", "title"),
    ("wiki_page", "wiki_page"),
    ("wiki_version", "wiki_version"),
    ("wiki_url", "wiki_url"),
];

/// Liefert gespeicherte Chunks und Versionsbindung für den Python- oder den Ablauf-Indexer.
pub fn indexerprofil(roh: &[u8], pfad: &str, python: bool) -> Wert {
    let dekodiert = if python {
        std::str::from_utf8(roh).map_or_else(
            |_| std::borrow::Cow::Owned(roh.iter().copied().map(char::from).collect()),
            std::borrow::Cow::Borrowed,
        )
    } else {
        String::from_utf8_lossy(roh)
    };
    let (felder, inhalt) = if python {
        frontmatter::trenne(&dekodiert)
    } else {
        (None, &*dekodiert)
    };
    let hash = if felder.is_some() {
        sha(inhalt.trim_start_matches(['\r', '\n']).as_bytes())
    } else {
        sha(roh)
    };
    let mut meta = Vec::new();
    if let Some(f) = felder {
        for (k, ziel) in INDEXER_FELDER {
            if let Some(v) = f.feld(k) {
                meta.push((text(ziel), v.clone()));
            }
        }
    }
    let meta = Wert::Abbild(meta);
    liste(
        chunks(inhalt, 1000, 200)
            .into_iter()
            .enumerate()
            .map(|(i, t)| {
                let mut p = vec![
                    (text("quelle"), text(pfad)),
                    (text("version"), text(hash.clone())),
                    (text("text"), text(t)),
                    (text("index"), Wert::Int(i as i64)),
                ];
                if python {
                    p.push((text("metadata"), meta.clone()));
                }
                Wert::Abbild(p)
            }),
    )
}

fn gueltiger_name(name: &str) -> bool {
    name.ends_with(".md")
        && !name.contains(['\\', '\0'])
        && name
            .split('/')
            .all(|t| !t.is_empty() && !t.starts_with('.'))
}

/// Verteilt Markdown-Dateien deterministisch auf RAG-Snapshot und Vault-Importphasen.
pub fn speicherplan(dateien: &[Wert], salz: &str, anteil: f64, phasen: i64) -> Ergebnis<Wert> {
    if salz.is_empty() || !(0.0 < anteil && anteil < 1.0) || phasen < 1 {
        return Err(Fehler::neu("Salz, Anteil oder Phasenzahl ungültig"));
    }
    let mut gesehen = HashSet::new();
    let mut ordnung = Vec::new();
    for datei in dateien {
        let name = datei
            .als_text()
            .filter(|s| gueltiger_name(s))
            .ok_or_else(|| Fehler::neu("Ungültiger Markdown-Pfad"))?;
        if !gesehen.insert(name) {
            return Err(Fehler::neu("Dateinamen sind nicht eindeutig"));
        }
        ordnung.push((sha(format!("{salz}|zuweisung|{name}").as_bytes()), name));
    }
    ordnung.sort_unstable();
    let rag = (anteil * ordnung.len() as f64).round_ties_even() as usize;
    let vault = ordnung.len() - rag;
    if rag == 0 || vault == 0 {
        return Err(Fehler::neu("Beide Speicher brauchen mindestens eine Datei"));
    }
    let dateien = liste(
        ordnung
            .into_iter()
            .enumerate()
            .map(|(i, (schluessel, datei))| {
                let (speicher, phase, reihenfolge) = if i < rag {
                    ("rag", Wert::Null, Wert::Null)
                } else {
                    let j = i - rag;
                    let phase = (j as i128 * phasen as i128 / vault as i128) as i64 + 1;
                    ("vault", Wert::Int(phase), Wert::Int(j as i64 + 1))
                };
                Wert::abbild([
                    ("datei", text(datei)),
                    ("schluessel", text(schluessel)),
                    ("speicher", text(speicher)),
                    ("phase", phase),
                    ("reihenfolge", reihenfolge),
                ])
            }),
    );
    let mut plan = Wert::abbild([
        ("schema", text("wb-hybrid-zuweisung/1")),
        ("salz", text(salz)),
        ("anteil_rag", Wert::Float(anteil)),
        ("phasen", Wert::Int(phasen)),
        (
            "regel",
            text(concat!(
                "Dateien nach sha256(salz|zuweisung|datei) sortiert; die ersten round(anteil_rag*n) ",
                "bilden den eingefrorenen Anfangssnapshot (RAG), der Rest kommt in dieser ",
                "Reihenfolge in gleich großen Importphasen in den Vault. Simulierte ",
                "Ankunftsreihenfolge, kein Dokumentalter."
            )),
        ),
        ("dateien", dateien),
    ]);
    let hash = sha(json::kanonisch(&plan)?.as_bytes());
    if let Wert::Abbild(paare) = &mut plan {
        paare.push((text("sha256"), text(hash)));
    }
    Ok(plan)
}
