//! Bindet Produktdaten an die Eingaben des differentiellen Prüfstands.

use crate::vertrag::wert::Wert;
use crate::vertrag::{Ergebnis, Fehler};

use super::{
    array, aufbereitung, daten, feld, frontmatter, int_feld, projektion, sidecar, str_feld, text,
};

pub const EINHEITEN: &[&str] = &[
    "produkt.frontmatter_lesen",
    "produkt.frontmatter_schreiben",
    "produkt.hashes",
    "produkt.chunks",
    "produkt.inhaltsprofil",
    "produkt.speicherplan",
    "produkt.sidecar",
    "produkt.sidecar_json",
    "produkt.projektion",
    "produkt.abdeckung",
    "produkt.payload",
    "produkt.audit",
    "produkt.sidecar_lesen",
    "produkt.indexer_python",
    "produkt.indexer_ablauf",
    "produkt.projektions_payload",
    "produkt.aktionsfelder",
    "produkt.sidecar_pruefen",
];

pub fn ist_einheit(name: &str) -> bool {
    EINHEITEN.contains(&name)
}

fn roh(wert: &Wert) -> Ergebnis<&[u8]> {
    match wert {
        Wert::Bytes(b) => Ok(b),
        _ => Err(Fehler::neu("Rohbytes erwartet")),
    }
}

fn option_text(wert: &Wert) -> Ergebnis<Option<&str>> {
    match wert {
        Wert::Null => Ok(None),
        Wert::Text(s) => Ok(Some(s)),
        _ => Err(Fehler::neu("Text oder null erwartet")),
    }
}

pub fn fuehre_aus(name: &str, e: &Wert) -> Ergebnis<Wert> {
    let s = |k| str_feld(e, k);
    let f = |k| feld(e, k);
    let i = |k| int_feld(e, k);
    let a = |k| array(f(k)?);
    Ok(match name {
        "produkt.frontmatter_lesen" => {
            let (felder, inhalt) = frontmatter::trenne(s("text")?);
            Wert::Tupel(vec![felder.unwrap_or(Wert::Null), text(inhalt)])
        }
        "produkt.frontmatter_schreiben" => text(frontmatter::schreibe(s("inhalt")?, f("felder")?)?),
        "produkt.hashes" => frontmatter::hashes(roh(f("roh")?)?),
        "produkt.chunks" => {
            aufbereitung::zerlege(s("datei")?, s("text")?, i("size")?, i("overlap")?)
        }
        "produkt.inhaltsprofil" => aufbereitung::inhaltsprofil(roh(f("roh")?)?)?,
        "produkt.indexer_python" | "produkt.indexer_ablauf" => aufbereitung::indexerprofil(
            roh(f("roh")?)?,
            s("pfad")?,
            name == "produkt.indexer_python",
        ),
        "produkt.speicherplan" => aufbereitung::speicherplan(
            a("dateien")?,
            s("salz")?,
            daten::zahl(f("anteil")?).ok_or_else(|| Fehler::neu("Anteil erwartet"))?,
            i("phasen")?,
        )?,
        "produkt.sidecar" => daten::leerer_sidecar(
            s("datei")?,
            s("text")?,
            s("system")?,
            option_text(f("quelle_id")?)?,
        ),
        "produkt.sidecar_json" => text(daten::json_zeile(f("daten")?, true)?),
        "produkt.sidecar_lesen" => sidecar::dekodiere(s("json")?)?,
        "produkt.sidecar_pruefen" => super::sidecar_schema::pruefe(f("daten")?),
        "produkt.projektion" => {
            let roh = match f("roh_text")? {
                Wert::Bytes(b) => {
                    std::str::from_utf8(b).map_err(|err| Fehler::neu(err.to_string()))?
                }
                w => option_text(w)?.unwrap_or_default(),
            };
            projektion::projiziere(
                s("inhalt")?,
                a("einheiten")?,
                option_text(f("chunk_text")?)?.unwrap_or_default(),
                roh,
            )?
        }
        "produkt.abdeckung" => Wert::Bool(projektion::vollstaendig(
            s("inhalt")?,
            a("einheiten")?,
            a("bereiche")?,
        )?),
        "produkt.payload" => daten::chunk_payload(
            s("datei")?,
            f("herkunft")?,
            f("konvertierung")?,
            f("eintrag")?,
        )?,
        "produkt.projektions_payload" => daten::projektions_payload(e)?,
        "produkt.aktionsfelder" => {
            daten::aktionsfelder(a("einheiten")?, a("bereiche")?, a("gesperrt")?)?
        }
        "produkt.audit" => {
            let trocken = match f("trocken")? {
                Wert::Bool(b) => *b,
                _ => return Err(Fehler::neu("Wahrheitswert erwartet")),
            };
            let audit = daten::audit(
                f("eintrag")?,
                option_text(f("audit_id")?)?,
                s("zeit")?,
                s("stempel")?,
                i("zaehler")?,
                s("zufall")?,
                trocken,
            )?;
            let zeile = if trocken {
                Wert::Null
            } else {
                text(daten::json_zeile(&audit, false)?)
            };
            Wert::abbild([("eintrag", audit), ("zeile", zeile)])
        }
        _ => return Err(Fehler::neu(format!("Unbekannte Produkteinheit: {name}"))),
    })
}
