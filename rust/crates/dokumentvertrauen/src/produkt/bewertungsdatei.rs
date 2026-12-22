//! Die Bewertungsdatei `<name>.bewertung.json` im Format `wb-bewertung/1`.
//!
//! Gelesen wird sie nur mit dem Leser des Crates `wissensquellen` (`bewertung::lesen_voll`); dieses Modul hat keinen
//! zweiten Leser. Es baut die Bewertung eines Dokuments aus den Bewertungseinheiten des Kerns, schreibt sie mit genau den
//! Feldnamen des Vertrags und prüft das Geschriebene mit demselben Leser, bevor es die Datei ersetzt. Eine Datei, die der
//! Leser ablehnt, entsteht so nie. Die Qualitaetsklasse ändert nie eine Datenklasse; die Aktion führt dieses Modul nicht aus.

use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

use serde_json::{Map, Value};
use wissensquellen::bewertung::{
    self, AKTIONEN, Bewertung, Einheitswert, Einzel, Gelesen, KENNUNG, QUALITAETSKLASSEN,
};
use wissensquellen::dokument::generiert_kennzeichen;

use crate::vertrag::wert::Wert;
use crate::vertrag::{Ergebnis, Fehler};

use super::{daten, frontmatter, sha, sidecar};

/// Liest die Bewertung eines Dokuments aus den Bytes; `None` heißt: keine Datei unter dem Namen.
///
/// Der Rückgabewert ist der des Lesers in `wissensquellen`: die geprüfte Bewertung mit Hauptklasse, allen Befunden und der
/// Aktion, oder der Status `fehlt`, `ungueltig` (mit Grund) oder `nicht-passend`.
pub fn lesen(dokument: &[u8], datei: Option<&[u8]>) -> Result<Gelesen, Bewertung> {
    bewertung::lesen_voll(dokument, datei)
}

/// Der Pfad der Bewertungsdatei zu einem Dokument `<name>.md`: `<name>.bewertung.json` im selben Ordner.
pub fn pfad(dokument: &Path) -> Ergebnis<PathBuf> {
    let name = dokument
        .file_name()
        .and_then(|n| n.to_str())
        .ok_or_else(|| Fehler::neu("Dokumentname ist kein Text"))?;
    let ziel = bewertung::dateiname(name)
        .ok_or_else(|| Fehler::neu(format!("Dokument {name} endet nicht auf .md")))?;
    Ok(dokument.with_file_name(ziel))
}

/// Liest das Dokument und die Bewertungsdatei neben ihm. Eine fehlende Bewertungsdatei ist der Status `fehlt`, kein Fehler.
pub fn lese_neben(dokument: &Path) -> Ergebnis<Result<Gelesen, Bewertung>> {
    let ziel = pfad(dokument)?;
    let bytes =
        fs::read(dokument).map_err(|f| Fehler::neu(format!("{}: {f}", dokument.display())))?;
    let datei = match fs::read(&ziel) {
        Ok(b) => Some(b),
        Err(f) if f.kind() == ErrorKind::NotFound => None,
        Err(f) => return Err(Fehler::neu(format!("{}: {f}", ziel.display()))),
    };
    Ok(lesen(&bytes, datei.as_deref()))
}

fn einzel_json(e: &Einzel) -> Map<String, Value> {
    let mut o = Map::new();
    o.insert("aktion".to_owned(), Value::from(e.aktion));
    o.insert(
        "befunde".to_owned(),
        Value::Array(e.befunde.iter().map(|b| Value::from(*b)).collect()),
    );
    o.insert("klasse".to_owned(), Value::from(e.klasse));
    o
}

/// Der Text der Bewertungsdatei zu einem Dokument.
///
/// `datei` und `id` stehen unter `dokument`; die Bindung `roh_sha256` rechnet die Funktion aus den Bytes des Dokuments.
///
/// # Errors
///
/// Wenn der Leser die Bewertung ablehnen oder anders lesen würde: etwa eine Hauptklasse, die nicht der erste Befund in der
/// Priorität ist, ein Befund `generiert` ohne `is_generated: true` im Dokument (und umgekehrt), ein Bereich, der doppelt
/// steht, oder eine Qualitaetsklasse oder Aktion außerhalb des Vertrags.
pub fn text(datei: &str, id: Option<&str>, dokument: &[u8], b: &Gelesen) -> Ergebnis<String> {
    let mut d = Map::new();
    d.insert("datei".to_owned(), Value::from(datei));
    if let Some(id) = id {
        d.insert("id".to_owned(), Value::from(id));
    }
    d.insert("roh_sha256".to_owned(), Value::from(sha(dokument)));
    let einheiten = b
        .einheiten
        .iter()
        .map(|e| {
            let mut o = einzel_json(&e.einzel);
            o.insert("bereich".to_owned(), Value::from(e.bereich.as_str()));
            Value::Object(o)
        })
        .collect();
    let mut wurzel = Map::new();
    wurzel.insert("dokument".to_owned(), Value::Object(d));
    wurzel.insert(
        "dokumentbewertung".to_owned(),
        Value::Object(einzel_json(&b.dokument)),
    );
    wurzel.insert("einheiten".to_owned(), Value::Array(einheiten));
    wurzel.insert("schema".to_owned(), Value::from(KENNUNG));
    let mut text = serde_json::to_string_pretty(&Value::Object(wurzel))
        .map_err(|f| Fehler::neu(f.to_string()))?;
    text.push('\n');
    match lesen(dokument, Some(text.as_bytes())) {
        Ok(gelesen) if gelesen == *b => Ok(text),
        Ok(_) => Err(Fehler::neu(
            "Die Bewertung wird beim Lesen anders gelesen als gebaut",
        )),
        Err(s) => Err(Fehler::neu(format!(
            "Die Bewertung ist nicht schreibbar: {} ({})",
            s.status,
            s.grund.unwrap_or("-")
        ))),
    }
}

/// Schreibt die Bewertungsdatei `<name>.bewertung.json` neben das Dokument `<name>.md` und ersetzt eine alte atomar.
///
/// Gibt den Pfad der Datei zurück.
///
/// # Errors
///
/// Wenn das Dokument oder sein Name nicht passt, die Bewertung nicht schreibbar ist (siehe [`text`]) oder die Datei nicht
/// geschrieben werden kann. Im Fehlerfall bleibt eine vorhandene Bewertungsdatei unverändert.
pub fn schreibe(dokument: &Path, id: Option<&str>, b: &Gelesen) -> Ergebnis<PathBuf> {
    let ziel = pfad(dokument)?;
    let bytes =
        fs::read(dokument).map_err(|f| Fehler::neu(format!("{}: {f}", dokument.display())))?;
    let name = dokument
        .file_name()
        .and_then(|n| n.to_str())
        .ok_or_else(|| Fehler::neu("Dokumentname ist kein Text"))?;
    sidecar::ersetze_text(&ziel, &text(name, id, &bytes, b)?)?;
    Ok(ziel)
}

fn aktion_von(wert: &Wert) -> Ergebnis<&'static str> {
    wert.als_text()
        .and_then(|a| AKTIONEN.iter().copied().find(|k| *k == a))
        .ok_or_else(|| Fehler::neu("Aktion außerhalb des Vertrags"))
}

/// Die Qualitaetsklasse einer Einheit des Kerns, als Klasse des Vertrags.
fn klasse_von(e: &Wert) -> Ergebnis<&'static str> {
    e.feld("klasse")
        .and_then(Wert::als_text)
        .and_then(|k| QUALITAETSKLASSEN.iter().copied().find(|q| *q == k))
        .ok_or_else(|| Fehler::neu("Qualitaetsklasse außerhalb des Vertrags"))
}

/// Verdichtet eine Gruppe von Einheiten zu einem Eintrag: die Befunde ohne Doppel in der Priorität des Vertrags, die
/// Hauptklasse als erster Befund und die Aktion aus der Verdichtung des Kerns (`daten::aktion`). `zusatz` ist ein Befund, den
/// die Bindung an `is_generated` verlangt und den die Einheiten nicht tragen.
fn verdichte(gruppe: &[&Wert], zusatz: Option<&'static str>) -> Ergebnis<Einzel> {
    let haupt = daten::haupt(gruppe)?;
    let aktion = aktion_von(&daten::aktion(gruppe, haupt)?)?;
    let mut klassen: Vec<&'static str> = Vec::new();
    for e in gruppe {
        let k = klasse_von(e)?;
        if !klassen.contains(&k) {
            klassen.push(k);
        }
    }
    if let Some(z) = zusatz
        && !klassen.contains(&z)
    {
        klassen.push(z);
    }
    let befunde: Vec<&'static str> = QUALITAETSKLASSEN
        .into_iter()
        .filter(|k| klassen.contains(k))
        .collect();
    let klasse = befunde
        .first()
        .copied()
        .ok_or_else(|| Fehler::neu("Keine Qualitaetsklasse"))?;
    Ok(Einzel {
        klasse,
        befunde,
        aktion,
    })
}

/// Die Bewertungen der Bereiche aus den Einheiten des Kerns.
///
/// Der Bereich einer Einheit ist der Überschriftenpfad des Abschnitts, in dem sie beginnt (`von`, ein Zeichenversatz im Text
/// nach dem Front Matter). Eine Einheit ohne `von`, vor der ersten Überschrift, hinter dem Text oder in einem Abschnitt, dessen
/// Pfad nicht die Kennungsform hat, hat keinen Bereich und fällt weg. Einheiten im selben Bereich werden zu einem Eintrag
/// verdichtet, in der Reihenfolge ihres ersten Vorkommens. Die Qualitaetsklasse `generiert` gehört nur dem Dokument; eine
/// Einheit trägt sie nicht in den Eintrag, und eine Gruppe, die nur diese Klasse hat, fällt weg.
fn einheitswerte(einheiten: &[Wert], dokument: &[u8]) -> Ergebnis<Vec<Einheitswert>> {
    let Ok(text) = std::str::from_utf8(dokument) else {
        return Ok(Vec::new());
    };
    let (_, koerper) = frontmatter::trenne(text);
    let mut gruppen: Vec<(String, Vec<&Wert>)> = Vec::new();
    for e in einheiten {
        let Some(von) = e
            .feld("von")
            .and_then(Wert::als_int)
            .and_then(|v| usize::try_from(v).ok())
        else {
            continue;
        };
        // Der Bereich ist der Vertrag (`form::ueberschriftenpfad`): kein eigener Weg dieses Moduls.
        let Some(bereich) = wissensquellen::form::ueberschriftenpfad(koerper, von) else {
            continue;
        };
        if klasse_von(e)? == "generiert" {
            continue;
        }
        match gruppen.iter_mut().find(|(b, _)| *b == bereich) {
            Some((_, g)) => g.push(e),
            None => gruppen.push((bereich, vec![e])),
        }
    }
    gruppen
        .into_iter()
        .map(|(bereich, g)| {
            Ok(Einheitswert {
                bereich,
                einzel: verdichte(&g, None)?,
            })
        })
        .collect()
}

/// Baut die Bewertung eines Dokuments aus den Bewertungseinheiten des Kerns (Schlüssel `von`, `bis`, `klasse`, `vertrauen`,
/// `aktion`).
///
/// Die Dokumentbewertung: Die Befunde sind die Qualitaetsklassen der Einheiten ohne Doppel, in der Priorität des Vertrags; die
/// Hauptklasse ist der erste Befund. Setzt das Front Matter des Dokuments `is_generated: true`, kommt der Befund `generiert`
/// hinzu, weil der Vertrag die Bindung in beide Richtungen verlangt. Die Aktion ist die verdichtete Aktion der Einheiten
/// (`daten::aktion`). Die Einheiten ändern die Hauptklasse des Dokuments nie.
///
/// Die Bereiche: je Überschriftenpfad ein Eintrag mit derselben Verdichtung, ohne `generiert` (siehe `einheitswerte`).
///
/// # Errors
///
/// Wenn keine Einheit da ist, eine Einheit keine Qualitaetsklasse des Vertrags oder keine Aktion des Vertrags trägt.
pub fn aus_einheiten(einheiten: &[Wert], dokument: &[u8]) -> Ergebnis<Gelesen> {
    let alle: Vec<&Wert> = einheiten.iter().collect();
    let kennzeichen = std::str::from_utf8(dokument).is_ok_and(generiert_kennzeichen);
    Ok(Gelesen {
        dokument: verdichte(&alle, kennzeichen.then_some("generiert"))?,
        einheiten: einheitswerte(einheiten, dokument)?,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    const KOPF: &str = "---\nsource_key: wiki\nsource_system: wiki\nsource_id: \"seite-4711\"\nsource_revision: \"12\"\nsource_author: Person A\nsource_changed_at: \"2026-11-06T15:00:00Z\"\nconverter: wandler\nconverter_version: \"2.1\"\nconverted_at: \"2026-11-06T15:05:00Z\"\nsource_area: TEAM\n";
    const RUMPF: &str = "---\n\n# Frist\n\nDie Frist beträgt 10 Tage.\n";

    fn dokument(generiert: bool) -> Vec<u8> {
        let kennzeichen = if generiert {
            "is_generated: true\n"
        } else {
            ""
        };
        format!("{KOPF}{kennzeichen}{RUMPF}").into_bytes()
    }

    fn einzel(klasse: &'static str, befunde: &[&'static str], aktion: &'static str) -> Einzel {
        Einzel {
            klasse,
            befunde: befunde.to_vec(),
            aktion,
        }
    }

    fn gelesen(klasse: &'static str, befunde: &[&'static str], aktion: &'static str) -> Gelesen {
        Gelesen {
            dokument: einzel(klasse, befunde, aktion),
            einheiten: Vec::new(),
        }
    }

    fn einheit(klasse: &str, vertrauen: f64, aktion: &str) -> Wert {
        Wert::abbild([
            ("klasse", Wert::Text(klasse.to_owned())),
            ("vertrauen", Wert::Float(vertrauen)),
            ("aktion", Wert::Text(aktion.to_owned())),
        ])
    }

    /// Eine Bewertungsdatei von Hand: so ändert ein Test genau ein Feld.
    fn datei_von(
        dokument: &[u8],
        schema: &str,
        klasse: &str,
        befunde: &[&str],
        aktion: &str,
    ) -> Vec<u8> {
        serde_json::to_vec(&json!({
            "schema": schema,
            "dokument": {"datei": "seite.md", "roh_sha256": sha(dokument)},
            "dokumentbewertung": {"klasse": klasse, "befunde": befunde, "aktion": aktion},
            "einheiten": [],
        }))
        .unwrap()
    }

    fn kurz(ergebnis: &Result<Gelesen, Bewertung>) -> (&'static str, Option<&'static str>) {
        match ergebnis {
            Ok(g) => (g.dokument.klasse, None),
            Err(b) => (b.status, b.grund),
        }
    }

    fn wegwerf_ordner(stamm: &str) -> PathBuf {
        let wurzel = std::env::temp_dir();
        (0..)
            .find_map(|n| {
                let dir = wurzel.join(format!("{stamm}-{}-{n}", std::process::id()));
                match fs::create_dir(&dir) {
                    Ok(()) => Some(dir),
                    Err(f) if f.kind() == ErrorKind::AlreadyExists => None,
                    Err(f) => panic!("{f}"),
                }
            })
            .unwrap()
    }

    #[test]
    fn die_klassenliste_des_kerns_ist_die_des_vertrags() {
        assert_eq!(daten::PRIORITAET, QUALITAETSKLASSEN);
    }

    #[test]
    fn vertragsfaelle_der_form_bewertung_laufen_durch_diesen_weg() {
        let spec = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../spec/wissensquellen");
        let mut namen: Vec<String> = fs::read_dir(spec.join("faelle"))
            .unwrap()
            .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        namen.sort();
        let mut gesehen = 0;
        let mut fehler = Vec::new();
        for n in &namen {
            let fall: Value =
                serde_json::from_slice(&fs::read(spec.join("faelle").join(n)).unwrap()).unwrap();
            if fall["form"] != "bewertung" {
                continue;
            }
            gesehen += 1;
            let soll: Value =
                serde_json::from_slice(&fs::read(spec.join("erwartet").join(n)).unwrap()).unwrap();
            let name = fall["dokument_name"].as_str().unwrap();
            let datei = |n: &str| {
                fall["dateien"]
                    .get(n)
                    .and_then(Value::as_str)
                    .map(str::as_bytes)
            };
            let dok = datei(name).unwrap();
            let ziel = bewertung::dateiname(name).unwrap();
            let ist = lesen(dok, datei(&ziel));
            let (status, grund) = kurz(&ist);
            if soll != json!({"status": status, "grund": grund}) {
                fehler.push(format!("{n}: ist {status} {grund:?}, soll {soll}"));
            }
            // Was der Weg liest, schreibt er auch wieder so, dass derselbe Leser es genauso liest.
            if let Ok(g) = &ist {
                let id = fall["dateien"][&ziel]
                    .as_str()
                    .and_then(|t| serde_json::from_str::<Value>(t).ok())
                    .and_then(|v| v["dokument"]["id"].as_str().map(str::to_owned));
                match text(name, id.as_deref(), dok, g) {
                    Ok(t) if lesen(dok, Some(t.as_bytes())).as_ref() == Ok(g) => {}
                    andere => fehler.push(format!("{n}: Rundweg: {andere:?}")),
                }
            }
        }
        assert_eq!(gesehen, 37, "die Zahl der Bewertungsfälle des Vertrags");
        assert!(fehler.is_empty(), "{}", fehler.join("\n"));
    }

    #[test]
    fn rundweg_bewahrt_alle_befunde_die_aktion_und_die_bereiche() {
        let dok = dokument(false);
        let mut b = gelesen("duplikat", &["duplikat", "unklar", "ok"], "zusammenfuehren");
        b.einheiten = vec![
            Einheitswert {
                bereich: "TEAM".to_owned(),
                einzel: einzel(
                    "veraltet",
                    &["veraltet", "konvertierung_schlecht"],
                    "abwerten",
                ),
            },
            Einheitswert {
                bereich: "ARCHIV".to_owned(),
                einzel: einzel("ok", &["ok"], "keine"),
            },
        ];
        let t = text("seite.md", Some("wiki:seite-4711"), &dok, &b).unwrap();
        let roh: Value = serde_json::from_str(&t).unwrap();
        assert_eq!(roh["schema"], "wb-bewertung/1");
        assert_eq!(roh["dokument"]["roh_sha256"], sha(&dok));
        assert_eq!(roh["dokument"]["id"], "wiki:seite-4711");
        assert_eq!(roh["dokumentbewertung"]["klasse"], "duplikat");
        assert_eq!(
            roh["dokumentbewertung"]["befunde"],
            json!(["duplikat", "unklar", "ok"])
        );
        assert_eq!(roh["dokumentbewertung"]["aktion"], "zusammenfuehren");
        assert_eq!(roh["einheiten"][0]["bereich"], "TEAM");
        assert_eq!(
            roh["einheiten"][0]["befunde"],
            json!(["veraltet", "konvertierung_schlecht"])
        );
        assert_eq!(lesen(&dok, Some(t.as_bytes())), Ok(b));
    }

    #[test]
    fn hauptklasse_folgt_der_prioritaet_und_die_weiteren_bleiben() {
        let dok = dokument(false);
        let folge = [
            "ok",
            "generiert",
            "unklar",
            "konvertierung_schlecht",
            "konflikt",
            "veraltet",
            "duplikat",
        ];
        // Von der niedrigsten Klasse an kommt je Schritt eine höhere hinzu; die Hauptklasse ist stets die neueste.
        for n in 1..=folge.len() {
            let einheiten: Vec<Wert> = folge[..n]
                .iter()
                .map(|k| einheit(k, 0.5, "keine"))
                .collect();
            if folge[..n].contains(&"generiert") {
                // Der Befund `generiert` braucht das Kennzeichen im Dokument.
                let g = aus_einheiten(&einheiten, &dokument(true)).unwrap();
                assert_eq!(g.dokument.klasse, folge[n - 1]);
                assert_eq!(g.dokument.befunde.len(), n);
                text("seite.md", None, &dokument(true), &g).unwrap();
                continue;
            }
            let g = aus_einheiten(&einheiten, &dok).unwrap();
            assert_eq!(g.dokument.klasse, folge[n - 1]);
            assert_eq!(g.dokument.befunde.len(), n);
            let t = text("seite.md", None, &dok, &g).unwrap();
            assert_eq!(lesen(&dok, Some(t.as_bytes())), Ok(g));
        }
        // Der Befund `generiert` kommt von allein hinzu, wenn das Dokument das Kennzeichen setzt.
        let g = aus_einheiten(&[einheit("ok", 0.9, "keine")], &dokument(true)).unwrap();
        assert_eq!(g.dokument.klasse, "generiert");
        assert_eq!(g.dokument.befunde, ["generiert", "ok"]);
    }

    #[test]
    fn aktion_und_hauptklasse_der_einheiten_kommen_aus_der_verdichtung_des_kerns() {
        let dok = dokument(false);
        let g = aus_einheiten(
            &[
                einheit("ok", 0.9, "keine"),
                einheit("duplikat", 0.2, "loeschen"),
            ],
            &dok,
        )
        .unwrap();
        assert_eq!(g.dokument.klasse, "duplikat");
        assert_eq!(g.dokument.aktion, "mensch");
        let g = aus_einheiten(&[einheit("veraltet", 0.4, "abwerten")], &dok).unwrap();
        assert_eq!(g.dokument.aktion, "abwerten");
        assert!(aus_einheiten(&[], &dok).is_err());
        assert!(aus_einheiten(&[einheit("outdated", 0.4, "abwerten")], &dok).is_err());
        assert!(aus_einheiten(&[einheit("veraltet", 0.4, "delete")], &dok).is_err());
    }

    #[test]
    fn schreiben_lehnt_eine_bewertung_ab_die_der_leser_ablehnt() {
        let dok = dokument(false);
        // Hauptklasse nicht nach Priorität.
        let falsch = gelesen("ok", &["duplikat", "ok"], "keine");
        assert!(text("seite.md", None, &dok, &falsch).is_err());
        // Doppel in den Befunden.
        let doppelt = gelesen("ok", &["ok", "ok"], "keine");
        assert!(text("seite.md", None, &dok, &doppelt).is_err());
        // `generiert` ohne Kennzeichen im Dokument, und das Kennzeichen ohne den Befund.
        let ohne_kennzeichen = gelesen("generiert", &["generiert", "ok"], "keine");
        assert!(text("seite.md", None, &dok, &ohne_kennzeichen).is_err());
        let ohne_befund = gelesen("ok", &["ok"], "keine");
        assert!(text("seite.md", None, &dokument(true), &ohne_befund).is_err());
        // Ein Bereich zweimal.
        let mut zwei = gelesen("ok", &["ok"], "keine");
        zwei.einheiten = vec![
            Einheitswert {
                bereich: "TEAM".to_owned(),
                einzel: einzel("ok", &["ok"], "keine"),
            };
            2
        ];
        assert!(text("seite.md", None, &dok, &zwei).is_err());
    }

    #[test]
    fn fremde_kennung_wird_abgelehnt() {
        let dok = dokument(false);
        for kennung in [
            "wb-bewertung/2",
            "wb-bewertung/",
            "WB-BEWERTUNG/1",
            "wb_bewertung/1",
            " wb-bewertung/1",
            "wb-bewertung/1 ",
            "wb-sidecar/1",
        ] {
            let datei = datei_von(&dok, kennung, "ok", &["ok"], "keine");
            let ist = lesen(&dok, Some(&datei));
            assert_eq!(
                kurz(&ist),
                ("ungueltig", Some("kennung-unbekannt")),
                "{kennung:?}"
            );
        }
        let datei = datei_von(&dok, "wb-bewertung/1", "ok", &["ok"], "keine");
        assert!(lesen(&dok, Some(&datei)).is_ok());
    }

    #[test]
    fn ein_alias_fuer_klasse_oder_aktion_wird_abgelehnt() {
        let dok = dokument(false);
        for alias in [
            "alt",
            "outdated",
            "Veraltet",
            "OK",
            "veraltet ",
            "dublette",
            "duplicate",
            "schlecht",
        ] {
            let datei = datei_von(&dok, "wb-bewertung/1", alias, &[alias], "keine");
            let ist = lesen(&dok, Some(&datei));
            assert_eq!(
                kurz(&ist),
                ("ungueltig", Some("qualitaetsklasse-unbekannt")),
                "{alias:?}"
            );
            let datei = datei_von(&dok, "wb-bewertung/1", "ok", &["ok", alias], "keine");
            let ist = lesen(&dok, Some(&datei));
            assert_eq!(
                kurz(&ist),
                ("ungueltig", Some("qualitaetsklasse-unbekannt")),
                "{alias:?}"
            );
        }
        for alias in [
            "delete",
            "LOESCHEN",
            "löschen",
            "loeschen ",
            "merge",
            "reconvert",
            "human",
            "",
        ] {
            let datei = datei_von(&dok, "wb-bewertung/1", "ok", &["ok"], alias);
            let ist = lesen(&dok, Some(&datei));
            assert_eq!(
                kurz(&ist),
                ("ungueltig", Some("aktion-unbekannt")),
                "{alias:?}"
            );
        }
        for aktion in AKTIONEN {
            let datei = datei_von(&dok, "wb-bewertung/1", "ok", &["ok"], aktion);
            assert!(lesen(&dok, Some(&datei)).is_ok(), "{aktion}");
        }
    }

    #[test]
    fn das_dokument_bindet_die_datei_und_ein_fehlen_zaehlt_nie_als_ok() {
        let dok = dokument(false);
        let datei = datei_von(&dok, "wb-bewertung/1", "ok", &["ok"], "keine");
        let anderes = dokument(true);
        assert_eq!(
            kurz(&lesen(&anderes, Some(&datei))),
            ("nicht-passend", Some("bindung"))
        );
        assert_eq!(kurz(&lesen(&dok, None)), ("fehlt", Some("fehlt")));
        assert_eq!(
            kurz(&lesen(&dok, Some(b"{"))),
            ("ungueltig", Some("unlesbar"))
        );
    }

    #[test]
    fn der_name_ersetzt_die_endung_und_der_alte_name_wird_nicht_gelesen() {
        assert_eq!(
            pfad(Path::new("ordner/fristen.md")).unwrap(),
            Path::new("ordner/fristen.bewertung.json")
        );
        assert!(pfad(Path::new("ordner/fristen.txt")).is_err());
        assert!(pfad(Path::new("ordner/fristen.md.json")).is_err());
        let dir = wegwerf_ordner("dv-bewertungsdatei-alt");
        let md = dir.join("seite.md");
        let dok = dokument(false);
        fs::write(&md, &dok).unwrap();
        fs::write(
            dir.join("seite.md.json"),
            datei_von(&dok, "wb-bewertung/1", "ok", &["ok"], "keine"),
        )
        .unwrap();
        let ist = lese_neben(&md).unwrap();
        fs::remove_dir_all(&dir).unwrap();
        assert_eq!(kurz(&ist), ("fehlt", Some("fehlt")));
    }

    #[test]
    fn schreiben_ersetzt_die_datei_atomar_und_lese_neben_liest_sie() {
        let dir = wegwerf_ordner("dv-bewertungsdatei-neben");
        let md = dir.join("fristen.md");
        let dok = dokument(false);
        fs::write(&md, &dok).unwrap();
        let erste = gelesen("ok", &["ok"], "keine");
        let ziel = schreibe(&md, Some("wiki:seite-4711"), &erste).unwrap();
        assert_eq!(ziel, dir.join("fristen.bewertung.json"));
        assert_eq!(lese_neben(&md).unwrap(), Ok(erste));
        let zweite = gelesen("duplikat", &["duplikat", "ok"], "loeschen");
        schreibe(&md, None, &zweite).unwrap();
        assert_eq!(lese_neben(&md).unwrap(), Ok(zweite));
        // Eine abgelehnte Bewertung lässt die vorhandene Datei stehen.
        let falsch = gelesen("ok", &["duplikat", "ok"], "keine");
        assert!(schreibe(&md, None, &falsch).is_err());
        let uebrig = lese_neben(&md).unwrap().unwrap().dokument.klasse;
        let anzahl = fs::read_dir(&dir).unwrap().count();
        fs::remove_dir_all(&dir).unwrap();
        assert_eq!(uebrig, "duplikat");
        assert_eq!(anzahl, 2, "das Dokument und die Bewertung, kein Rest");
    }

    /// Ein Dokument mit dem Kopf der Tests und einem eigenen Text nach dem Front Matter.
    fn mit_koerper(koerper: &str, generiert: bool) -> Vec<u8> {
        let kennzeichen = if generiert {
            "is_generated: true\n"
        } else {
            ""
        };
        format!("{KOPF}{kennzeichen}---\n\n{koerper}").into_bytes()
    }

    /// Eine Einheit des Kerns, die an der Stelle `marke` im Text nach dem Front Matter beginnt.
    fn einheit_bei(dok: &[u8], marke: &str, klasse: &str, vertrauen: f64, aktion: &str) -> Wert {
        let (_, koerper) = frontmatter::trenne(std::str::from_utf8(dok).unwrap());
        let byte = koerper.find(marke).expect("Marke im Text");
        let von = koerper[..byte].chars().count();
        Wert::abbild([
            ("von", Wert::Int(von as i64)),
            ("bis", Wert::Int((von + marke.chars().count()) as i64)),
            ("klasse", Wert::Text(klasse.to_owned())),
            ("vertrauen", Wert::Float(vertrauen)),
            ("aktion", Wert::Text(aktion.to_owned())),
        ])
    }

    /// Der Bereich am Anfang jeder Zeile nach dem Vertrag; aufeinanderfolgende gleiche Bereiche stehen einmal.
    fn pfade(koerper: &str) -> Vec<Option<String>> {
        let mut aus: Vec<Option<String>> = Vec::new();
        let mut anfang = 0;
        for zeile in koerper.split_inclusive('\n') {
            let bereich = wissensquellen::form::ueberschriftenpfad(koerper, anfang);
            if aus.last() != Some(&bereich) {
                aus.push(bereich);
            }
            anfang += zeile.chars().count();
        }
        aus
    }

    const GEGLIEDERT: &str = "Vorwort vor allem.\n\n# Frist\n\nAnfang der Frist.\n\n## Beginn\n\nDer Beginn.\n\n```\n# kein Titel\n```\n\nNach dem Code.\n\n## Ende\n\nDas Ende.\n\n# Frist\n\nZweite Frist.\n";

    #[test]
    fn die_bereiche_sind_ueberschriftenpfade_und_gleiche_pfade_ein_eintrag() {
        let dok = mit_koerper(GEGLIEDERT, false);
        let einheiten = [
            einheit_bei(&dok, "Vorwort", "duplikat", 0.1, "loeschen"),
            einheit_bei(&dok, "Anfang der", "veraltet", 0.4, "abwerten"),
            einheit_bei(&dok, "Der Beginn", "ok", 0.9, "keine"),
            einheit_bei(&dok, "Nach dem Code", "unklar", 0.5, "mensch"),
            einheit_bei(&dok, "Das Ende", "ok", 0.8, "keine"),
            einheit_bei(&dok, "Zweite Frist", "konflikt", 0.3, "abwerten"),
        ];
        let g = aus_einheiten(&einheiten, &dok).unwrap();
        let bereiche: Vec<&str> = g.einheiten.iter().map(|e| e.bereich.as_str()).collect();
        // Reihenfolge des ersten Vorkommens; der Text vor der ersten Überschrift hat keinen Bereich.
        assert_eq!(bereiche, ["Frist", "Frist > Beginn", "Frist > Ende"]);
        let frist = &g.einheiten[0].einzel;
        assert_eq!(frist.befunde, ["veraltet", "konflikt"]);
        assert_eq!(frist.klasse, "veraltet");
        assert_eq!(frist.aktion, "abwerten");
        // Die Klasse `unklar` steht im Code-Abschnitt von "Frist > Beginn": ein Codeblock beginnt keinen Abschnitt.
        let beginn = &g.einheiten[1].einzel;
        assert_eq!(beginn.befunde, ["unklar", "ok"]);
        assert_eq!(beginn.klasse, "unklar");
        assert_eq!(beginn.aktion, "mensch");
        assert_eq!(g.einheiten[2].einzel.befunde, ["ok"]);
        // Das Dokument rechnet alle Einheiten, auch die ohne Bereich.
        assert_eq!(g.dokument.klasse, "duplikat");
        assert_eq!(
            g.dokument.befunde,
            ["duplikat", "veraltet", "konflikt", "unklar", "ok"]
        );
        // Der Rundweg: schreiben, mit demselben Leser lesen, gleiches Ergebnis; jeder Bereich genau einmal.
        let t = text("seite.md", None, &dok, &g).unwrap();
        assert_eq!(lesen(&dok, Some(t.as_bytes())), Ok(g.clone()));
        let roh: Value = serde_json::from_str(&t).unwrap();
        let namen: Vec<&str> = roh["einheiten"]
            .as_array()
            .unwrap()
            .iter()
            .map(|e| e["bereich"].as_str().unwrap())
            .collect();
        assert_eq!(namen, bereiche);
        for e in roh["einheiten"].as_array().unwrap() {
            assert!(e.get("generiert").is_none(), "{e}");
        }
    }

    #[test]
    fn die_einheiten_aendern_die_hauptklasse_des_dokuments_nie() {
        let mit = mit_koerper(GEGLIEDERT, false);
        let ohne = mit_koerper("Ein Text ohne jede Überschrift.\n", false);
        let klassen = [
            ("duplikat", "loeschen"),
            ("veraltet", "abwerten"),
            ("konvertierung_schlecht", "neu_konvertieren"),
            ("ok", "keine"),
        ];
        for (k, a) in klassen {
            let marken = ["Anfang der", "Der Beginn", "Das Ende"];
            let e_mit: Vec<Wert> = marken
                .iter()
                .map(|m| einheit_bei(&mit, m, k, 0.5, a))
                .collect();
            let g_mit = aus_einheiten(&e_mit, &mit).unwrap();
            assert!(!g_mit.einheiten.is_empty());
            // Dieselben Klassen ohne Gliederung: keine Bereiche, dieselbe Dokumentbewertung.
            let e_ohne: Vec<Wert> = (0..3)
                .map(|_| einheit_bei(&ohne, "Ein Text", k, 0.5, a))
                .collect();
            let g_ohne = aus_einheiten(&e_ohne, &ohne).unwrap();
            assert!(g_ohne.einheiten.is_empty());
            assert_eq!(g_mit.dokument, g_ohne.dokument, "{k}");
            let t_mit = text("seite.md", None, &mit, &g_mit).unwrap();
            let t_ohne = text("seite.md", None, &ohne, &g_ohne).unwrap();
            let h_mit = lesen(&mit, Some(t_mit.as_bytes())).unwrap().dokument.klasse;
            let h_ohne = lesen(&ohne, Some(t_ohne.as_bytes()))
                .unwrap()
                .dokument
                .klasse;
            assert_eq!((h_mit, h_ohne), (k, k));
        }
    }

    #[test]
    fn eine_einheit_traegt_generiert_nie_und_das_dokument_behaelt_es() {
        let dok = mit_koerper(GEGLIEDERT, true);
        let einheiten = [
            einheit_bei(&dok, "Anfang der", "generiert", 0.5, "keine"),
            einheit_bei(&dok, "Der Beginn", "generiert", 0.5, "keine"),
            einheit_bei(&dok, "Der Beginn", "ok", 0.9, "keine"),
            einheit_bei(&dok, "Das Ende", "ok", 0.9, "keine"),
        ];
        let g = aus_einheiten(&einheiten, &dok).unwrap();
        // "Frist" hat nur die Klasse `generiert`: der Bereich fällt weg. "Frist > Beginn" behält nur `ok`.
        let bereiche: Vec<&str> = g.einheiten.iter().map(|e| e.bereich.as_str()).collect();
        assert_eq!(bereiche, ["Frist > Beginn", "Frist > Ende"]);
        for e in &g.einheiten {
            assert!(!e.einzel.befunde.contains(&"generiert"));
            assert_eq!(e.einzel.befunde, ["ok"]);
        }
        assert_eq!(g.dokument.klasse, "generiert");
        assert_eq!(g.dokument.befunde, ["generiert", "ok"]);
        let t = text("seite.md", None, &dok, &g).unwrap();
        assert_eq!(lesen(&dok, Some(t.as_bytes())), Ok(g));
    }

    #[test]
    fn eine_einheit_ohne_abbildbaren_bereich_faellt_weg_und_aendert_nichts() {
        let dok = mit_koerper(GEGLIEDERT, false);
        let ohne_von = Wert::abbild([
            ("klasse", Wert::Text("ok".to_owned())),
            ("vertrauen", Wert::Float(0.9)),
            ("aktion", Wert::Text("keine".to_owned())),
        ]);
        let hinter_dem_text = Wert::abbild([
            ("von", Wert::Int(100_000)),
            ("bis", Wert::Int(100_010)),
            ("klasse", Wert::Text("ok".to_owned())),
            ("vertrauen", Wert::Float(0.9)),
            ("aktion", Wert::Text("keine".to_owned())),
        ]);
        let negativ = Wert::abbild([
            ("von", Wert::Int(-1)),
            ("bis", Wert::Int(3)),
            ("klasse", Wert::Text("ok".to_owned())),
            ("vertrauen", Wert::Float(0.9)),
            ("aktion", Wert::Text("keine".to_owned())),
        ]);
        let vorwort = einheit_bei(&dok, "Vorwort", "veraltet", 0.4, "abwerten");
        let nur = [ohne_von, hinter_dem_text, negativ, vorwort];
        let g = aus_einheiten(&nur, &dok).unwrap();
        assert!(g.einheiten.is_empty());
        assert_eq!(g.dokument.klasse, "veraltet");
        // Kein UTF-8: keine Bereiche, aber auch kein Fehler der Einheiten.
        let g = aus_einheiten(&nur, b"\xff\xfe").unwrap();
        assert!(g.einheiten.is_empty());
    }

    #[test]
    fn nie_ein_bereich_doppelt_bei_vielen_einheiten() {
        let dok = mit_koerper(GEGLIEDERT, false);
        let marken = [
            "Anfang der",
            "Der Beginn",
            "Nach dem Code",
            "Das Ende",
            "Zweite Frist",
            "Frist.",
        ];
        let einheiten: Vec<Wert> = marken
            .iter()
            .cycle()
            .take(24)
            .enumerate()
            .map(|(i, m)| einheit_bei(&dok, m, ["ok", "unklar", "veraltet"][i % 3], 0.5, "keine"))
            .collect();
        let g = aus_einheiten(&einheiten, &dok).unwrap();
        let mut namen: Vec<&str> = g.einheiten.iter().map(|e| e.bereich.as_str()).collect();
        let n = namen.len();
        namen.sort_unstable();
        namen.dedup();
        assert_eq!(namen.len(), n);
        assert_eq!(n, 3);
        assert!(text("seite.md", None, &dok, &g).is_ok());
    }

    #[test]
    fn ueberschriften_nur_im_atx_stil_ausserhalb_von_codebloecken() {
        // Stufen und Verschachtelung; eine höhere Stufe räumt die tieferen ab.
        assert_eq!(
            pfade("# A\n## B\n### C\n## D\n# E\n"),
            [
                Some("A".into()),
                Some("A > B".into()),
                Some("A > B > C".into()),
                Some("A > D".into()),
                Some("E".into()),
            ]
        );
        // Keine Überschrift: ohne Leerzeichen, sieben `#`, vier Leerzeichen Einrückung, Setext, Zaun.
        assert_eq!(
            pfade("#hashtag\n####### zu tief\n    # eingerückt\nTitel\n=====\nTitel\n-----\n"),
            [None]
        );
        // Zäune: gleiche Zeichen, mindestens gleich lang; `~~~` und Info-Text; ein offener Zaun reicht bis zum Ende.
        assert_eq!(
            pfade("```rust\n# a\n~~~\n# b\n```\n# c\n~~~~\n# d\n~~~\n# e\n~~~~\n# f\n"),
            [None, Some("c".into()), Some("f".into())]
        );
        assert_eq!(pfade("# a\n```\n# b\n"), [Some("a".into())]);
        // Schließende `#` und Leerraum; eine Einrückung bis drei Leerzeichen zählt noch.
        assert_eq!(
            pfade("   ##  Mein   \tTitel  ##  \n# C# \n# Titel#\n"),
            [
                Some("Mein Titel".into()),
                Some("C#".into()),
                Some("Titel#".into())
            ]
        );
        // Eine leere Überschrift beginnt einen Abschnitt ohne Pfad, wenn nichts darüber steht, sonst gilt der Pfad darüber.
        assert_eq!(pfade("#\n"), [None]);
        assert_eq!(pfade("# A\n## \ntext\n"), [Some("A".into())]);
    }

    #[test]
    fn ein_pfad_ueber_200_zeichen_wird_nie_abgeschnitten_und_die_einheit_faellt_weg() {
        let lang = "x".repeat(150);
        let koerper = format!("# {lang}\n\n## {lang}\n\nTief unten.\n\n# Kurz\n\nOben.\n");
        let dok = mit_koerper(&koerper, false);
        let genau = "y".repeat(200);
        let genau_dok = mit_koerper(&format!("# {genau}\n\nGenau.\n"), false);
        let g = aus_einheiten(
            &[
                einheit_bei(&dok, "Tief unten", "veraltet", 0.4, "abwerten"),
                einheit_bei(&dok, "Oben", "ok", 0.9, "keine"),
            ],
            &dok,
        )
        .unwrap();
        let bereiche: Vec<&str> = g.einheiten.iter().map(|e| e.bereich.as_str()).collect();
        assert_eq!(bereiche, ["Kurz"]);
        assert_eq!(g.dokument.klasse, "veraltet");
        let g = aus_einheiten(
            &[einheit_bei(&genau_dok, "Genau", "ok", 0.9, "keine")],
            &genau_dok,
        )
        .unwrap();
        assert_eq!(g.einheiten[0].bereich, genau);
        assert!(text("seite.md", None, &genau_dok, &g).is_ok());
    }

    /// Die Vertragsfälle der Überschriften (Form `ueberschrift`) aus `rust/spec/wissensquellen`: Name, Fall und erwartete Antwort.
    fn vertragsfaelle_der_ueberschriften() -> Vec<(String, Value, Value)> {
        let wurzel = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../spec/wissensquellen");
        let lesen = |pfad: &Path| -> Value {
            serde_json::from_str(&fs::read_to_string(pfad).unwrap()).unwrap()
        };
        let mut namen: Vec<String> = fs::read_dir(wurzel.join("faelle"))
            .unwrap()
            .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        namen.sort();
        namen
            .into_iter()
            .filter_map(|name| {
                let fall = lesen(&wurzel.join("faelle").join(&name));
                (fall["form"] == "ueberschrift").then(|| {
                    let erwartet = lesen(&wurzel.join("erwartet").join(&name));
                    (name, fall, erwartet)
                })
            })
            .collect()
    }

    #[test]
    fn aus_einheiten_nimmt_fuer_die_vertragsfaelle_den_bereich_der_vertragsfunktion() {
        let faelle = vertragsfaelle_der_ueberschriften();
        assert_eq!(faelle.len(), 35);
        for (name, fall, erwartet) in faelle {
            let text = fall["text"].as_str().unwrap();
            let versatz = fall["versatz"].as_i64().unwrap();
            // Eine Einheit an diesem Versatz im Text; der Text ist das Dokument, er hat kein Front Matter.
            let einheit = Wert::abbild([
                ("von", Wert::Int(versatz)),
                ("bis", Wert::Int(versatz + 1)),
                ("klasse", Wert::Text("ok".to_owned())),
                ("vertrauen", Wert::Float(0.9)),
                ("aktion", Wert::Text("keine".to_owned())),
            ]);
            let g = aus_einheiten(&[einheit], text.as_bytes()).unwrap();
            assert!(g.einheiten.len() <= 1, "{name}");
            let bereich = g.einheiten.first().map(|e| e.bereich.as_str());
            assert_eq!(
                json!({"bereich": bereich}),
                erwartet,
                "{name}: aus_einheiten weicht vom Vertrag ab"
            );
        }
    }
}
