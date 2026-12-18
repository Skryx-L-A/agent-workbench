use einstellungen::json::text_schreiben;

use crate::Startdatei;
use crate::form::Startform;

/// Writes a start file in the compact form that [`crate::lesen_datei`] reads back unchanged, in the version it was read
/// in: version 1 without `effort`, `name` and `fortsetzung_von`, version 2 with all three (`null` where unset) and with
/// `berater` and `git` only when the start has them, so a start without them is written as before. A start
/// without a model (only `copilot`) has `"modell":null`. `projekt` (addendum A85) stands only when it is set, so a start
/// without a project keeps the bytes it had before the field existed.
#[must_use]
pub fn schreiben(start: &Startdatei) -> Vec<u8> {
    let kunde = oder_null(start.kunde());
    let projekt = start.projekt().map_or_else(String::new, |p| {
        format!(",\"projekt\":{}", text_schreiben(p))
    });
    let zwei = if start.fassung() == 2 {
        format!(
            ",\"effort\":{},\"name\":{},\"fortsetzung_von\":{}",
            oder_null(start.effort()),
            oder_null(start.name()),
            oder_null(start.fortsetzung_von()),
        ) + &start.berater().map_or_else(String::new, |b| {
            format!(",\"berater\":{}", text_schreiben(b))
        }) + &start.git().map_or_else(String::new, |g| {
            format!(
                ",\"git\":{{\"repo\":{},\"name\":{},\"grundzweig\":{}}}",
                text_schreiben(g.repo()),
                text_schreiben(g.name()),
                text_schreiben(g.grundzweig()),
            )
        })
    } else {
        String::new()
    };
    let marker = start.marker().map_or_else(String::new, |marker| {
        let liste: Vec<String> = marker.liste().iter().map(|m| text_schreiben(m)).collect();
        format!(
            ",\"marker\":{{\"liste\":[{}],\"ordner\":{}}}",
            liste.join(","),
            text_schreiben(marker.ordner()),
        )
    });
    format!(
        "{{\"fassung\":{},\"sitzung\":{},\"harness\":{},\"modell\":{},\"route\":{},\"kunde\":{}{},\"arbeitsordner\":{}{}{}}}",
        start.fassung(),
        text_schreiben(start.sitzung()),
        text_schreiben(start.harness()),
        oder_null(Some(start.modell()).filter(|m| !m.is_empty())),
        text_schreiben(start.route()),
        kunde,
        projekt,
        text_schreiben(start.arbeitsordner()),
        zwei,
        marker,
    )
    .into_bytes()
}

fn oder_null(wert: Option<&str>) -> String {
    wert.map_or_else(|| "null".to_owned(), text_schreiben)
}
