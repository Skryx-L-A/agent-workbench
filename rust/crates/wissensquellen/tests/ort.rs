//! The spelling of a location and the limits of the admins (sections 4.2 and 4.5): one spelling per URL, and limits that never
//! fail open.

use datentor::Vorgabe;
use serde_json::{Value, json};
use uebergang::klassen::Klassen;
use wissensquellen::form::{adresse_form, url_form, url_teile};
use wissensquellen::quellen::Quelle;
use wissensquellen::{Quellendatei, Untergrenzen};

fn klassen() -> Klassen {
    let namen = ["oeffentlich", "intern", "vertraulich", "kundendaten"]
        .map(str::to_owned)
        .to_vec();
    let v = Vorgabe::neu(namen, None, Vec::new(), Vec::new(), Vec::new()).expect("settings");
    Klassen::aus_vorgabe(&v)
}

fn quelle(art: &str, ort: &Value) -> Quelle {
    let wert =
        json!({"fassung": 1, "quellen": {"x": {"art": art, "ort": ort, "datenklasse": "intern"}}});
    let bytes = serde_json::to_vec(&wert).expect("bytes");
    Quellendatei::lesen(&bytes, &klassen())
        .expect("a valid source file")
        .quellen
        .remove("x")
        .expect("the source")
}

#[test]
fn eine_url_hat_eine_schreibweise() {
    let teile = |t: &str| url_teile(t).map(|(k, p)| format!("{k}|{p}"));
    for (t, soll) in [
        ("https://h.example", "https://h.example|"),
        ("https://H.example:443/", "https://h.example|"),
        ("https://h.example:8443/a/b", "https://h.example:8443|a/b"),
        ("https://h.example:65535/a/", "https://h.example:65535|a"),
        (
            "https://h.example/a:b@c/~x_y-z.git",
            "https://h.example|a:b@c/~x_y-z.git",
        ),
        (
            "https://h.example/B%C3%BCro%20A",
            "https://h.example|Büro A",
        ),
    ] {
        assert_eq!(teile(t).as_deref(), Some(soll), "{t}");
        assert!(url_form(t), "{t}");
    }
    for t in [
        "http://h.example/a",
        "HTTPS://h.example/a",
        "https://",
        "https:///a",
        "https://h.example:/a",
        "https://h.example:0/a",
        "https://h.example:0443/a",
        "https://h.example:+443/a",
        "https://h.example:65536/a",
        "https://h.example./a",
        "https://h..example/a",
        "https://h.example//",
        "https://h.example//a",
        "https://h.example/a//",
        "https://h.example/a//b",
        "https://h.example/./a",
        "https://h.example/a/..",
        "https://h.example/%2E%2E/a",
        "https://h.example/%2e/a",
        "https://h.example/%61",
        "https://h.example/a%2Fb",
        "https://h.example/a%5Cb",
        "https://h.example/a%21",
        "https://h.example/a%c3%bc",
        "https://h.example/a%FF",
        "https://h.example/a%00",
        "https://h.example/a%",
        "https://h.example/a%2",
        "https://h.example/ü",
        "https://h.example/a b",
        "https://h.example/a?b",
        "https://h.example/a#b",
        "https://h.example/a\n",
    ] {
        assert!(!url_form(t), "{t}");
    }
    // The address of a page of a portal is only shown; its spelling stays free.
    assert!(adresse_form("https://h.example/norm//%c3%bc"));
    assert!(!adresse_form("https://h.example/norm?x"));
}

#[test]
fn falsche_untergrenzen_heben_auf_die_hoechste_klasse() {
    // `einstufen` asks `pruefen` first and delivers nothing; a caller that forgets it gets the highest class, never a free one.
    let k = klassen();
    let q = quelle("git-repo", &json!({"repo": "/srv/a", "zweig": "main"}));
    for wert in [
        json!([]),
        json!({"arten": {"chat": "intern"}}),
        json!({"arten": {"git-repo": "geheim"}}),
    ] {
        let u = Untergrenzen::aus_json(Some(&wert), &k);
        assert!(u.pruefen().is_err());
        assert_eq!(
            u.anheben(&k, &q, Some("a.md"), "intern").as_deref(),
            Some("kundendaten")
        );
        assert_eq!(u.anheben(&k, &q, Some("a.md"), "kundendaten"), None);
    }
    assert_eq!(
        Untergrenzen::keine().anheben(&k, &q, Some("a.md"), "intern"),
        None
    );
}

#[test]
fn eine_ablage_ohne_pfad_des_stuecks_zaehlt_ganz() {
    let k = klassen();
    let grenze = json!({"orte": [{"zugang": "versionsverwaltung", "ort": "https://h.example/a/b", "datenklasse": "vertraulich"}]});
    let u = Untergrenzen::aus_json(Some(&grenze), &k);
    let hebt = |server: &str, wurzel: &str, pfad: Option<&str>| {
        let q = quelle(
            "dokumentablage",
            &json!({"server": server, "wurzel": wurzel}),
        );
        u.anheben(&k, &q, pfad, "intern").is_some()
    };
    assert!(hebt("https://h.example", "a", None), "above");
    assert!(hebt("https://h.example/a", "b/c", None), "below");
    assert!(!hebt("https://h.example", "a/c", None), "beside");
    assert!(!hebt("https://i.example", "a/b", None), "another host");
    assert!(!hebt("https://h.example", "a", Some("c/x.pdf")));
    assert!(hebt("https://h.example", "a", Some("b/x.pdf")));
}
