//! Duplikatbelege der Regel `regel_duplikat`: `v27_cv.belege` (D27) und `v25_entscheidung.duplikat_belege`.

use rustc_hash::FxHashMap;

use super::v27::Duplikatbeleg;
use crate::paare::kandidaten::Bestand;
use crate::regeln::befund::Befund;
use crate::regeln::dokument::Dokument;
use crate::regeln::regelwerk::regel_duplikat;
use crate::regeln::schalter::Schalter;
use crate::vertrag::{Ergebnis, Fehler};

/// Die Chunks in Dokumentreihenfolge ohne Shingle-Mengen: `regel_duplikat` liest nur `nach_id` und
/// `chunk`; die Mengen kosten bei vielen Chunks den größten Teil der Zeit und bleiben dort ungenutzt.
fn bestand_ohne_mengen(dokumente: &[Dokument]) -> Ergebnis<Bestand<'_>> {
    let chunks: Vec<(&Dokument, usize)> = dokumente
        .iter()
        .flat_map(|d| (0..d.chunks.len()).map(move |i| (d, i)))
        .collect();
    let mut nach_id = FxHashMap::default();
    for (nr, (d, i)) in chunks.iter().enumerate() {
        if nach_id.insert(d.chunks[*i].chunk_id.as_str(), nr).is_some() {
            return Err(Fehler::neu("doppelte chunk_id"));
        }
    }
    Ok(Bestand {
        dokumente: dokumente.iter().collect(),
        chunks,
        mengen: Vec::new(),
        nach_id,
    })
}

/// Belege in der Reihenfolge der Chunks für alle Chunks, die `regel_duplikat` unter `schalter` als
/// Duplikat der Regel entscheidet. `D27` allein entspricht `v27_cv.belege`, kein Schalter dem
/// historischen `duplikat_belege`.
pub fn belege(dokumente: &[Dokument], schalter: &Schalter) -> Ergebnis<Vec<Duplikatbeleg>> {
    let bestand = bestand_ohne_mengen(dokumente)?;
    let mut befunde: Vec<Befund> = (0..bestand.chunks.len())
        .map(|nr| Befund::neu(bestand.id(nr)))
        .collect();
    regel_duplikat(dokumente, &bestand, &mut befunde, schalter)?;
    befunde
        .iter()
        .filter(|b| b.entschieden_von == "regel:duplikat")
        .map(|b| {
            let partner = b
                .bezug
                .first()
                .ok_or_else(|| Fehler::neu("IndexError: bezug ist leer"))?;
            Ok(Duplikatbeleg::neu(
                b.chunk_id.clone(),
                partner.clone(),
                b.konfidenz,
            ))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::vertrag::wert::Wert;

    fn text(t: &str) -> Wert {
        Wert::Text(t.to_owned())
    }

    fn dokument(datei: &str, inhalt: &str, quelle: &str) -> Dokument {
        let chunk = Wert::abbild([
            ("chunk_id", text(&format!("{datei}#0"))),
            ("datei", text(datei)),
            ("index", Wert::Int(0)),
            ("text", text(inhalt)),
        ]);
        let herkunft = Wert::abbild([("system", text("wiki")), ("quelle_id", text(quelle))]);
        let sidecar = Wert::abbild([
            ("herkunft", herkunft),
            ("konvertierung", Wert::Abbild(Vec::new())),
        ]);
        let wert = Wert::abbild([
            ("datei", text(datei)),
            ("chunks", Wert::Liste(vec![chunk])),
            ("sidecar", sidecar),
        ]);
        Dokument::aus_wert(&wert).unwrap()
    }

    #[test]
    fn gleicher_inhalt_gleicher_quelle_gibt_einen_beleg() {
        let docs = [
            dokument("a.md", "Die Frist beträgt 30 Tage.", "q1"),
            dokument("b.md", "Die Frist beträgt 30 Tage.", "q1"),
            dokument("c.md", "Die Frist beträgt 30 Tage.", "q2"),
            dokument("d.md", "Ein anderer Text.", "q1"),
        ];
        let d27 = Schalter::neu(["D27"]).unwrap();
        let belege = belege(&docs, &d27).unwrap();
        let ids: Vec<(&str, &str)> = belege
            .iter()
            .map(|b| (b.chunk_id.as_str(), b.partner.as_str()))
            .collect();
        assert_eq!(ids, [("b.md#0", "a.md#0")]);
        assert_eq!(belege[0].konfidenz, Wert::Float(0.99));
    }

    #[test]
    fn doppelte_chunk_id_wird_abgelehnt() {
        let docs = [dokument("a.md", "x", "q1"), dokument("a.md", "x", "q1")];
        assert!(belege(&docs, &Schalter::default()).is_err());
    }
}
