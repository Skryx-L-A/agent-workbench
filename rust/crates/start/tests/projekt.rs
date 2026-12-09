//! Outside tests of the field `projekt` (contract 1, "Feld `projekt`"; addendum A85): the request hands the project it read, and
//! the start file of the service keeps it.

use serde_json::{Value, json};
use start::{Startanfrage, Startform};

fn anfrage(wert: &Value) -> Startanfrage {
    start::lesen_anfrage_nach(wert.to_string().as_bytes(), start::Pfadform::Posix)
        .expect("request valid")
}

fn eins(projekt: Option<&str>) -> Value {
    let mut w = json!({"fassung": 1, "harness": "copilot", "modell": "auto", "route": "cloud", "kunde": "k",
        "arbeitsordner": "/heim/beispiel/projekt"});
    if let Some(p) = projekt {
        w["projekt"] = json!(p);
    }
    w
}

#[test]
fn the_request_hands_the_project_it_read() {
    let mit = anfrage(&eins(Some("p-1")));
    assert_eq!(mit.projekt(), Some("p-1"));
    let lang = "p".repeat(64);
    assert_eq!(anfrage(&eins(Some(&lang))).projekt(), Some(lang.as_str()));
    assert_eq!(anfrage(&eins(None)).projekt(), None);
    let mut null = eins(None);
    null["projekt"] = Value::Null;
    assert_eq!(anfrage(&null).projekt(), None);
}
