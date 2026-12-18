//! Outside tests of the field `git` (contract 1, "Feld `git`"): only a start file of version 2 carries it, it is closed, and a file
//! without it is read and written as before.

use serde_json::{Value, json};
use start::{Fehler, Pfadform, Startdatei};

fn basis() -> Value {
    json!({"fassung": 2, "sitzung": "s-1", "harness": "copilot", "modell": "auto", "route": "cloud", "kunde": null,
        "arbeitsordner": "/srv/agent", "effort": null, "name": null, "fortsetzung_von": null})
}

fn angaben() -> Value {
    json!({"repo": "/srv/person", "name": "agent-1", "grundzweig": "feature/x"})
}

fn mit(git: &Value) -> Value {
    let mut w = basis();
    w["git"] = git.clone();
    w
}

fn lesen(wert: &Value) -> Result<Startdatei, Fehler> {
    start::lesen_datei_nach(wert.to_string().as_bytes(), Pfadform::Posix)
}

#[test]
fn the_start_file_hands_the_repository_and_keeps_it() {
    let datei = lesen(&mit(&angaben())).expect("file valid");
    let g = datei.git().expect("git");
    assert_eq!(
        (g.repo(), g.name(), g.grundzweig()),
        ("/srv/person", "agent-1", "feature/x")
    );
    let bytes = start::schreiben(&datei);
    let text = String::from_utf8(bytes.clone()).expect("utf-8");
    let teil =
        ",\"git\":{\"repo\":\"/srv/person\",\"name\":\"agent-1\",\"grundzweig\":\"feature/x\"}";
    assert_eq!(start::lesen_datei_nach(&bytes, Pfadform::Posix), Ok(datei));
    // without the key the file is the same text without this part
    let ohne = lesen(&basis()).expect("file valid");
    assert_eq!(ohne.git(), None);
    assert_eq!(
        start::schreiben(&ohne),
        text.replacen(teil, "", 1).into_bytes()
    );
    assert!(text.contains(teil), "{text}");
}

#[test]
fn only_a_start_file_of_version_2_takes_the_key() {
    let mut anfrage = mit(&angaben());
    let o = anfrage.as_object_mut().expect("object");
    o.remove("sitzung");
    o.remove("fortsetzung_von");
    let lesen_anfrage =
        |w: &Value| start::lesen_anfrage_nach(w.to_string().as_bytes(), Pfadform::Posix);
    assert_eq!(lesen_anfrage(&anfrage), Err(Fehler::SchluesselUnbekannt));
    anfrage.as_object_mut().expect("object").remove("git");
    assert!(lesen_anfrage(&anfrage).is_ok());
    let mut eins = json!({"fassung": 1, "sitzung": "s-1", "harness": "copilot", "modell": "auto", "route": "cloud",
        "kunde": null, "arbeitsordner": "/srv/agent"});
    assert!(lesen(&eins).is_ok());
    eins["git"] = angaben();
    assert_eq!(lesen(&eins), Err(Fehler::SchluesselUnbekannt));
}

#[test]
fn the_object_is_closed_and_each_value_has_its_form() {
    for falsch in [json!(null), json!("x"), json!([]), json!(1)] {
        assert_eq!(lesen(&mit(&falsch)), Err(Fehler::TypFalsch), "{falsch}");
    }
    let mut dazu = angaben();
    dazu["x"] = json!(1);
    assert_eq!(lesen(&mit(&dazu)), Err(Fehler::SchluesselUnbekannt));
    for k in ["repo", "name", "grundzweig"] {
        let mut ohne = angaben();
        ohne.as_object_mut().expect("object").remove(k);
        assert_eq!(lesen(&mit(&ohne)), Err(Fehler::SchluesselFehlt), "{k}");
        let mut typ = angaben();
        typ[k] = json!(null);
        assert_eq!(lesen(&mit(&typ)), Err(Fehler::TypFalsch), "{k}");
    }
    for (k, v) in [
        ("repo", "srv/person"),
        ("repo", "/srv/../person"),
        ("repo", "/srv/a\nb"),
        ("repo", "C:\\person"),
        ("name", "Agent"),
        ("name", "../x"),
        ("grundzweig", "-x"),
        ("grundzweig", "a..b"),
    ] {
        let mut form = angaben();
        form[k] = json!(v);
        assert_eq!(lesen(&mit(&form)), Err(Fehler::GitForm), "{k} {v:?}");
    }
    // the rule for the path is the one of the system
    let mut windows = mit(&angaben());
    windows["arbeitsordner"] = json!("C:\\agent");
    let lesen_windows =
        |w: &Value| start::lesen_datei_nach(w.to_string().as_bytes(), Pfadform::Windows);
    assert_eq!(lesen_windows(&windows), Err(Fehler::GitForm));
    windows["git"]["repo"] = json!("C:\\person");
    assert!(lesen_windows(&windows).is_ok());
}
