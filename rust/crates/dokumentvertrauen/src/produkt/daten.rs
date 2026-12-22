//! Sidecars, Payload- und Audit-Einträge.

use std::fmt::Write;

use crate::vertrag::json;
use crate::vertrag::wert::Wert;
use crate::vertrag::{Ergebnis, Fehler};

use super::{array, feld, int_feld, liste, paare, projektion, setze, sha, text};

pub const PRIORITAET: [&str; 7] = [
    "duplikat",
    "veraltet",
    "konflikt",
    "konvertierung_schlecht",
    "unklar",
    "generiert",
    "ok",
];

pub fn rang(klasse: &Wert) -> Option<usize> {
    klasse
        .als_text()
        .and_then(|s| PRIORITAET.iter().position(|k| k == &s))
}

pub fn klagend(aktion: &Wert) -> bool {
    matches!(aktion.als_text(), Some("loeschen" | "zusammenfuehren"))
}

pub fn zahl(wert: &Wert) -> Option<f64> {
    match wert {
        Wert::Float(f) => Some(*f),
        Wert::Int(i) => Some(*i as f64),
        _ => None,
    }
}

/// Erzeugt einen leeren Sidecar im Schema `wb-sidecar/1`.
pub fn leerer_sidecar(datei: &str, s: &str, system: &str, quelle: Option<&str>) -> Wert {
    let n = Wert::Null;
    Wert::abbild([
        ("schema", text("wb-sidecar/1")),
        ("datei", text(datei)),
        ("inhalt_sha256", text(sha(s.as_bytes()))),
        (
            "herkunft",
            Wert::abbild([
                ("system", text(system)),
                (
                    "quelle_id",
                    quelle
                        .filter(|s| !s.is_empty())
                        .map_or_else(|| text(format!("{system}:{datei}")), text),
                ),
                ("url", n.clone()),
                ("titel", n.clone()),
                ("autor", n.clone()),
                ("erstellt_am", n.clone()),
                ("geaendert_am", n.clone()),
                ("revision", n.clone()),
                ("revision_nr", n.clone()),
                ("pfad", n.clone()),
                (
                    "generiert",
                    Wert::abbild([
                        ("ist_generiert", Wert::Bool(false)),
                        ("generator", n.clone()),
                        ("fachliches_datum", n.clone()),
                    ]),
                ),
            ]),
        ),
        (
            "konvertierung",
            Wert::abbild([
                ("konverter", text("keiner")),
                ("version", n.clone()),
                ("zeitpunkt", n.clone()),
                ("quelle_mtime", n.clone()),
                ("guete", n.clone()),
                ("konfidenz", n.clone()),
                ("sprache", n.clone()),
            ]),
        ),
        ("bewertung", n),
    ])
}

fn einruecken(aus: &mut String, tiefe: Option<usize>) {
    if let Some(tiefe) = tiefe {
        aus.push('\n');
        aus.push_str(&" ".repeat(tiefe * 2));
    }
}

fn json_geordnet(wert: &Wert, aus: &mut String, tiefe: Option<usize>) -> Ergebnis<()> {
    let kind = tiefe.map(|t| t + 1);
    match wert {
        Wert::Abbild(felder) => {
            aus.push('{');
            for (i, (k, v)) in felder.iter().enumerate() {
                if i > 0 {
                    aus.push_str(if tiefe.is_some() { "," } else { ", " });
                }
                einruecken(aus, kind);
                let key = k
                    .als_text()
                    .ok_or_else(|| Fehler::neu("JSON-Textschlüssel erwartet"))?;
                json::schreibe_text(aus, key).expect("String");
                aus.push_str(": ");
                json_geordnet(v, aus, kind)?;
            }
            if !felder.is_empty() {
                einruecken(aus, tiefe);
            }
            aus.push('}');
        }
        Wert::Liste(liste) | Wert::Tupel(liste) => {
            aus.push('[');
            for (i, v) in liste.iter().enumerate() {
                if i > 0 {
                    aus.push_str(if tiefe.is_some() { "," } else { ", " });
                }
                einruecken(aus, kind);
                json_geordnet(v, aus, kind)?;
            }
            if !liste.is_empty() {
                einruecken(aus, tiefe);
            }
            aus.push(']');
        }
        Wert::Text(s) => json::schreibe_text(aus, s).expect("String"),
        Wert::Float(n) => json::schreibe_float(aus, *n).expect("String"),
        Wert::Int(n) => write!(aus, "{n}").expect("String"),
        Wert::Bool(b) => aus.push_str(if *b { "true" } else { "false" }),
        Wert::Null => aus.push_str("null"),
        _ => return Err(Fehler::neu("Nicht als JSON darstellbar")),
    }
    Ok(())
}

/// Serialisiert Sidecars oder Audit-Zeilen mit Python-Trennern und Feldreihenfolge.
pub fn json_zeile(wert: &Wert, mit_einzug: bool) -> Ergebnis<String> {
    let mut aus = String::new();
    json_geordnet(wert, &mut aus, mit_einzug.then_some(0))?;
    aus.push('\n');
    Ok(aus)
}

fn flach(quelle: &Wert, praefix: &str, aus: &mut Vec<(Wert, Wert)>) -> Ergebnis<()> {
    if matches!(quelle, Wert::Null) {
        return Ok(());
    }
    for (k, v) in paare(quelle)? {
        let key = k
            .als_text()
            .ok_or_else(|| Fehler::neu("Textschlüssel erwartet"))?;
        let name = format!("{praefix}{key}");
        if matches!(v, Wert::Abbild(_)) {
            flach(v, &(name + "_"), aus)?;
        } else {
            setze(aus, text(name), v.clone());
        }
    }
    Ok(())
}

/// Felder der Herkunft, die eine Datenklasse oder einen Kunden nennen. Sie kommen nie aus dem Dokument (Vertrag
/// `wissensquellen`, 7.1: ein Konverter könnte sonst eine Datenklasse senken), nur von der Quelle über den Aufrufer.
const NIE_AUS_DOKUMENT: [&str; 5] = [
    "datenklasse",
    "data_class",
    "classification",
    "kunde",
    "customer",
];

/// Verknüpft Dokumentherkunft, Konvertierung und Chunk-Bewertung für den Vektorindex.
///
/// `datenklasse` und `kunde` des Stücks trägt der Payload nur, wenn der Eintrag `e` sie trägt; der Kern leitet sie nie
/// ab und ändert sie nie (die Qualitaetsklasse in `klasse` ändert keine Datenklasse). Ein gleichnamiges Feld der
/// Herkunft wird verworfen.
pub fn chunk_payload(
    datei: &str,
    herkunft: &Wert,
    konvertierung: &Wert,
    e: &Wert,
) -> Ergebnis<Wert> {
    let mut meta = Vec::new();
    flach(herkunft, "", &mut meta)?;
    meta.retain(|(k, _)| !k.als_text().is_some_and(|k| NIE_AUS_DOKUMENT.contains(&k)));
    let v = feld(e, "vertrauen")?;
    let aktion = feld(e, "aktion")?;
    for (k, v) in [
        (
            "konverter",
            konvertierung
                .feld("konverter")
                .unwrap_or(&Wert::Null)
                .clone(),
        ),
        (
            "konvertierung_guete",
            konvertierung.feld("guete").unwrap_or(&Wert::Null).clone(),
        ),
        ("klasse", feld(e, "klasse")?.clone()),
        ("vertrauen", v.clone()),
        ("erklaerung", feld(e, "erklaerung")?.clone()),
        ("merkmale", feld(e, "merkmale")?.clone()),
        ("aktion", aktion.clone()),
        ("entfernt", Wert::Bool(klagend(aktion))),
    ] {
        setze(&mut meta, text(k), v);
    }
    if !matches!(v, Wert::Null) {
        let n = 100.0 * zahl(v).ok_or_else(|| Fehler::neu("Vertrauenswert erwartet"))?;
        if !n.is_finite() || n.abs() >= i64::MAX as f64 {
            return Err(Fehler::neu("Prozentwert außerhalb des Ganzzahlbereichs"));
        }
        setze(
            &mut meta,
            text("vertrauen_prozent"),
            Wert::Int(n.round_ties_even() as i64),
        );
    }
    for k in [
        "status",
        "bereiche",
        "einheiten",
        "gesperrt",
        "datenklasse",
        "kunde",
    ] {
        if let Some(v) = e.feld(k) {
            setze(&mut meta, text(k), v.clone());
        }
    }
    let i = super::int_feld(e, "index")?;
    Ok(Wert::abbild([
        ("chunk_id", text(format!("{datei}#{i}"))),
        ("source", text(datei)),
        ("chunk_index", Wert::Int(i)),
        ("metadata", Wert::Abbild(meta)),
    ]))
}

pub(super) fn haupt<'a>(beruehrt: &[&'a Wert]) -> Ergebnis<&'a Wert> {
    let mut bestes = None;
    let mut bester_schluessel = (usize::MAX, f64::INFINITY);
    for &e in beruehrt {
        let r = rang(feld(e, "klasse")?).ok_or_else(|| Fehler::neu("Unbekannte Klasse"))?;
        let v =
            zahl(feld(e, "vertrauen")?).ok_or_else(|| Fehler::neu("Vertrauenswert erwartet"))?;
        if bestes.is_none()
            || r < bester_schluessel.0
            || r == bester_schluessel.0 && v < bester_schluessel.1
        {
            bestes = Some(e);
            bester_schluessel = (r, v);
        }
    }
    bestes.ok_or_else(|| Fehler::neu("Keine Bewertungseinheit berührt"))
}

pub(super) fn aktion(beruehrt: &[&Wert], haupt: &Wert) -> Ergebnis<Wert> {
    let mut erste = None;
    let mut verschieden = false;
    let mut klagende = false;
    for e in beruehrt {
        let aktuelle = feld(e, "aktion")?;
        verschieden |= erste.is_some_and(|v| v != aktuelle);
        erste.get_or_insert(aktuelle);
        klagende |= klagend(aktuelle);
    }
    Ok(if verschieden && klagende {
        text("mensch")
    } else {
        feld(haupt, "aktion")?.clone()
    })
}

/// Verdichtet Aktionen der berührten Bewertungseinheiten für den Nachlauf.
pub fn aktionsfelder(einheiten: &[Wert], bereiche: &[Wert], gesperrt: &[Wert]) -> Ergebnis<Wert> {
    let mut beruehrt = Vec::new();
    for e in einheiten {
        let von = int_feld(e, "von")?;
        let bis = int_feld(e, "bis")?;
        for r in bereiche {
            let [a, b] = array(r)? else {
                return Err(Fehler::neu("Bereichspaar erwartet"));
            };
            let (Some(a), Some(b)) = (a.als_int(), b.als_int()) else {
                return Err(Fehler::neu("Ganzzahlbereich erwartet"));
            };
            if von < b && a < bis {
                beruehrt.push(e);
                break;
            }
        }
    }
    Ok(Wert::abbild([
        ("aktion", aktion(&beruehrt, haupt(&beruehrt)?)?),
        ("entfernt", Wert::Bool(!gesperrt.is_empty())),
    ]))
}

/// Bildet einen Payload aus der Projektion eines internen Chunks ohne externen Adapterbeleg.
pub fn projektions_payload(e: &Wert) -> Ergebnis<Wert> {
    let inhalt = super::str_feld(e, "inhalt")?;
    let einheiten = array(feld(e, "einheiten")?)?;
    let p = projektion::projiziere(inhalt, einheiten, super::str_feld(e, "chunk_text")?, "")?;
    let mut status = super::str_feld(&p, "status")?;
    if status == "ok"
        && !projektion::vollstaendig(inhalt, einheiten, array(feld(&p, "bereiche")?)?)?
    {
        status = "unbewertet";
    }
    let (klasse, vertrauen, erklaerung, merkmale, handlung) = if status == "ok" {
        let ids = array(feld(&p, "einheiten")?)?;
        let beruehrt: Vec<_> = einheiten
            .iter()
            .filter(|e| e.feld("id").is_some_and(|id| ids.contains(id)))
            .collect();
        let haupt = haupt(&beruehrt)?;
        let mut merkmale = Vec::new();
        for e in &beruehrt {
            for m in array(feld(e, "merkmale")?)? {
                if !merkmale.contains(m) {
                    merkmale.push(m.clone());
                }
            }
        }
        (
            feld(&p, "klasse")?.clone(),
            feld(&p, "vertrauen")?.clone(),
            feld(haupt, "erklaerung")?.clone(),
            liste(merkmale),
            aktion(&beruehrt, haupt)?,
        )
    } else {
        (
            text("unklar"),
            Wert::Null,
            text("Chunk konnte nicht vollständig bewertet werden"),
            liste([]),
            text("mensch"),
        )
    };
    let mut eintrag = Wert::abbild([
        ("index", feld(e, "index")?.clone()),
        ("klasse", klasse),
        ("vertrauen", vertrauen),
        ("erklaerung", erklaerung),
        ("merkmale", merkmale),
        ("aktion", handlung),
        ("status", text(status)),
        ("bereiche", feld(&p, "bereiche")?.clone()),
        ("einheiten", feld(&p, "einheiten")?.clone()),
        ("gesperrt", feld(&p, "gesperrt")?.clone()),
    ]);
    if let Wert::Abbild(felder) = &mut eintrag {
        for k in ["datenklasse", "kunde"] {
            if let Some(v) = e.feld(k) {
                setze(felder, text(k), v.clone());
            }
        }
    }
    let mut aus = chunk_payload(
        super::str_feld(e, "datei")?,
        feld(e, "herkunft")?,
        feld(e, "konvertierung")?,
        &eintrag,
    )?;
    if let Some(version) = e.feld("version").filter(|v| !matches!(v, Wert::Null))
        && let Wert::Abbild(fields) = &mut aus
        && let Some((_, Wert::Abbild(meta))) = fields
            .iter_mut()
            .find(|(k, _)| k.als_text() == Some("metadata"))
    {
        for (k, v) in paare(version)? {
            setze(meta, k.clone(), v.clone());
        }
    }
    Ok(aus)
}
/// Baut den Audit-Eintrag. Uhr und Zufall liefert der Aufrufer.
pub fn audit(
    eintrag: &Wert,
    id: Option<&str>,
    zeit: &str,
    stempel: &str,
    zaehler: i64,
    zufall: &str,
    trocken: bool,
) -> Ergebnis<Wert> {
    let id = id
        .filter(|s| !s.is_empty())
        .map_or_else(|| format!("{stempel}-{zaehler:04}-{zufall}"), str::to_owned);
    let mut felder = vec![(text("id"), text(id)), (text("zeit"), text(zeit))];
    for (k, v) in paare(eintrag)? {
        setze(&mut felder, k.clone(), v.clone());
    }
    if trocken {
        setze(&mut felder, text("trocken"), Wert::Bool(true));
    }
    Ok(Wert::Abbild(felder))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn eintrag(zusatz: &[(&str, &str)]) -> Wert {
        let mut felder = vec![
            (text("index"), Wert::Int(0)),
            (text("klasse"), text("ok")),
            (text("vertrauen"), Wert::Float(0.5)),
            (text("erklaerung"), text("e")),
            (text("merkmale"), liste([])),
            (text("aktion"), text("keine")),
        ];
        for (k, v) in zusatz {
            felder.push((text(*k), text(*v)));
        }
        Wert::Abbild(felder)
    }

    fn herkunft() -> Wert {
        Wert::abbild([
            ("system", text("wiki")),
            ("quelle_id", text("q")),
            ("datenklasse", text("oeffentlich")),
            ("kunde", text("k-fremd")),
            ("customer", text("x")),
            ("data_class", text("x")),
            ("classification", text("x")),
        ])
    }

    fn meta(payload: &Wert) -> &Wert {
        payload.feld("metadata").unwrap()
    }

    fn text_von<'a>(w: &'a Wert, name: &str) -> Option<&'a str> {
        w.feld(name).and_then(Wert::als_text)
    }

    #[test]
    fn datenklasse_und_kunde_kommen_nur_vom_aufrufer() {
        let konvertierung = Wert::Abbild(vec![]);
        let ohne = chunk_payload("a.md", &herkunft(), &konvertierung, &eintrag(&[])).unwrap();
        for k in [
            "datenklasse",
            "kunde",
            "customer",
            "data_class",
            "classification",
        ] {
            assert!(meta(&ohne).feld(k).is_none(), "{k} aus dem Dokument");
        }
        assert_eq!(text_von(meta(&ohne), "system"), Some("wiki"));
        let mit = chunk_payload(
            "a.md",
            &herkunft(),
            &konvertierung,
            &eintrag(&[("datenklasse", "vertraulich"), ("kunde", "k-brot")]),
        )
        .unwrap();
        assert_eq!(text_von(meta(&mit), "datenklasse"), Some("vertraulich"));
        assert_eq!(text_von(meta(&mit), "kunde"), Some("k-brot"));
        // the Qualitaetsklasse is its own field and changes neither of them
        assert_eq!(text_von(meta(&mit), "klasse"), Some("ok"));
        let Wert::Abbild(mut felder) =
            eintrag(&[("datenklasse", "vertraulich"), ("kunde", "k-brot")])
        else {
            panic!("Abbild");
        };
        setze(&mut felder, text("klasse"), text("veraltet"));
        let veraltet =
            chunk_payload("a.md", &herkunft(), &konvertierung, &Wert::Abbild(felder)).unwrap();
        assert_eq!(text_von(meta(&veraltet), "klasse"), Some("veraltet"));
        assert_eq!(
            text_von(meta(&veraltet), "datenklasse"),
            Some("vertraulich")
        );
        assert_eq!(text_von(meta(&veraltet), "kunde"), Some("k-brot"));
    }

    #[test]
    fn projektion_traegt_datenklasse_und_kunde_des_aufrufers_durch() {
        let einheit = Wert::abbild([
            ("id", text("e0")),
            ("von", Wert::Int(0)),
            ("bis", Wert::Int(5)),
            ("klasse", text("ok")),
            ("vertrauen", Wert::Float(0.9)),
            ("erklaerung", text("e")),
            ("merkmale", liste([])),
            ("aktion", text("keine")),
        ]);
        let chunk = |zusatz: &[(&str, &str)]| {
            let mut felder = vec![
                (text("index"), Wert::Int(0)),
                (text("datei"), text("a.md")),
                (text("inhalt"), text("hallo")),
                (text("chunk_text"), text("hallo")),
                (text("einheiten"), liste([einheit.clone()])),
                (text("herkunft"), herkunft()),
                (text("konvertierung"), Wert::Abbild(vec![])),
            ];
            for (k, v) in zusatz {
                felder.push((text(*k), text(*v)));
            }
            Wert::Abbild(felder)
        };
        let ohne = projektions_payload(&chunk(&[])).unwrap();
        assert!(meta(&ohne).feld("datenklasse").is_none());
        assert!(meta(&ohne).feld("kunde").is_none());
        let mit =
            projektions_payload(&chunk(&[("datenklasse", "intern"), ("kunde", "k-1")])).unwrap();
        assert_eq!(text_von(meta(&mit), "datenklasse"), Some("intern"));
        assert_eq!(text_von(meta(&mit), "kunde"), Some("k-1"));
    }
}
