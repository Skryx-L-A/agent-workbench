//! Part a: the forms of the requests and answers of the routes (contract `braind`, section 6 and `braind.schema.json`).
//! Everything here is pure: it reads a request into the typed values of the parts, and writes their results as JSON.

use serde_json::{Map, Value, json};

use crate::http::{Anfrage, json as json_lesen};
use crate::typen::{
    ChatAnfrage, ChatEnde, ChatRoute, Ereignis, Frage, Hochladen, Kundenwahl, Nachricht,
    SchreibAnfrage, Schreibart, Schreibergebnis, Sprecher, Treffer, Verweis, Werkzeug, grenzen,
};
use crate::{Fehlercode, Freigabestand};

/// A key of the form `^[a-z0-9][a-z0-9._-]{0,63}$`.
#[must_use]
pub fn schluessel_ok(s: &str) -> bool {
    let b = s.as_bytes();
    let Some((erstes, rest)) = b.split_first() else {
        return false;
    };
    (erstes.is_ascii_lowercase() || erstes.is_ascii_digit())
        && rest.len() <= 63
        && rest.iter().all(|c| {
            c.is_ascii_lowercase() || c.is_ascii_digit() || matches!(c, b'.' | b'_' | b'-')
        })
}

/// The form of a path in a room (contract `schreibtor`, 3.1): at most 512 bytes, no backslash, no empty segment, no `.`
/// or `..`, no segment that starts with a dot, no control character.
#[must_use]
pub fn pfad_ok(pfad: &str) -> bool {
    if pfad.is_empty() || pfad.len() > 512 || pfad.contains('\\') {
        return false;
    }
    pfad.split('/')
        .all(|t| !t.is_empty() && !t.starts_with('.') && !t.chars().any(char::is_control))
}

/// The form of the path of a note: [`pfad_ok`] and the ending `.md` behind a name.
#[must_use]
#[allow(
    clippy::case_sensitive_file_extension_comparisons,
    reason = "the write routes accept a note only with the exact ending `.md`, as the gate checks it"
)]
pub fn notizpfad_ok(pfad: &str) -> bool {
    pfad_ok(pfad) && pfad.ends_with(".md") && pfad.rsplit('/').next().is_some_and(|n| n != ".md")
}

/// The form of the reason of a person: 8 to 500 characters, no control character, no space at either end.
#[must_use]
pub fn grund_ok(g: &str) -> bool {
    let n = g.chars().count();
    (8..=500).contains(&n) && !g.chars().any(char::is_control) && g.trim() == g
}

/// The form of a key of an approval or a proposal: 1 to 64 characters of `[a-z0-9_-]`.
#[must_use]
pub fn kennung_ok(k: &str) -> bool {
    (1..=64).contains(&k.len())
        && k.bytes()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'_' || c == b'-')
}

fn ungueltig<T>() -> Result<T, Fehlercode> {
    Err(Fehlercode::AnfrageUngueltig)
}

/// The body as a JSON object; anything else breaks the rule of section 2.2 (400).
///
/// # Errors
///
/// [`Fehlercode::AnfrageUngueltig`].
pub fn objekt(koerper: &[u8]) -> Result<Map<String, Value>, Fehlercode> {
    match json_lesen::lesen(koerper) {
        Some(Value::Object(m)) => Ok(m),
        _ => ungueltig(),
    }
}

/// Checks that the object has no key outside `erlaubt` and every key of `pflicht`. A key like `person`, `pseudonym`,
/// `gruppen`, `leseklasse`, `rolle` or `datenklasse` is no key of any route, so it falls here (section 3.2).
fn felder(m: &Map<String, Value>, erlaubt: &[&str], pflicht: &[&str]) -> Result<(), Fehlercode> {
    if m.keys().all(|k| erlaubt.contains(&k.as_str())) && pflicht.iter().all(|k| m.contains_key(*k))
    {
        Ok(())
    } else {
        ungueltig()
    }
}

fn text<'a>(m: &'a Map<String, Value>, k: &str) -> Result<&'a str, Fehlercode> {
    m.get(k)
        .and_then(Value::as_str)
        .ok_or(Fehlercode::AnfrageUngueltig)
}

fn kunde(m: &Map<String, Value>) -> Result<Kundenwahl, Fehlercode> {
    match m.get("kunde") {
        None => Ok(Kundenwahl::Offen),
        Some(Value::Null) => Ok(Kundenwahl::Keiner),
        Some(Value::String(s)) if schluessel_ok(s) => Ok(Kundenwahl::Kunde(s.clone())),
        Some(_) => ungueltig(),
    }
}

fn klasse_oder_auto(m: &Map<String, Value>) -> Result<Option<String>, Fehlercode> {
    match m.get("klasse") {
        None => Ok(None),
        Some(Value::String(s)) if s == "auto" => Ok(None),
        Some(Value::String(s)) if schluessel_ok(s) => Ok(Some(s.clone())),
        Some(_) => ungueltig(),
    }
}

fn grund(m: &Map<String, Value>) -> Result<Option<String>, Fehlercode> {
    match m.get("grund") {
        None => Ok(None),
        Some(Value::String(s)) if grund_ok(s) => Ok(Some(s.clone())),
        Some(_) => ungueltig(),
    }
}

fn hex64(m: &Map<String, Value>) -> Result<String, Fehlercode> {
    let s = text(m, "vorher_sha256")?;
    if s.len() == 64
        && s.bytes()
            .all(|c| c.is_ascii_digit() || (b'a'..=b'f').contains(&c))
    {
        Ok(s.to_string())
    } else {
        ungueltig()
    }
}

fn inhalt(m: &Map<String, Value>) -> Result<String, Fehlercode> {
    let s = text(m, "inhalt")?;
    if s.len() > grenzen::NOTIZ {
        return ungueltig();
    }
    Ok(s.to_string())
}

/// `POST /notiz/<raum>`: `pfad`, `inhalt`, optional `klasse`, `kunde`, `grund`.
///
/// # Errors
///
/// [`Fehlercode::AnfrageUngueltig`].
pub fn anlegen(raum: &str, koerper: &[u8]) -> Result<SchreibAnfrage, Fehlercode> {
    let m = objekt(koerper)?;
    felder(
        &m,
        &["pfad", "inhalt", "klasse", "kunde", "grund"],
        &["pfad", "inhalt"],
    )?;
    let pfad = text(&m, "pfad")?;
    if !notizpfad_ok(pfad) {
        return ungueltig();
    }
    Ok(SchreibAnfrage {
        art: Schreibart::Anlegen,
        raum: raum.to_string(),
        pfad: pfad.to_string(),
        inhalt: Some(inhalt(&m)?),
        klasse: klasse_oder_auto(&m)?,
        kunde: kunde(&m)?,
        grund: grund(&m)?,
        vorher_sha256: None,
    })
}

/// `PUT /notiz/<raum>/<pfad>`: `inhalt`, `vorher_sha256`, optional `klasse`, `kunde`, `grund`.
///
/// # Errors
///
/// [`Fehlercode::AnfrageUngueltig`].
pub fn aendern(raum: &str, pfad: &str, koerper: &[u8]) -> Result<SchreibAnfrage, Fehlercode> {
    let m = objekt(koerper)?;
    felder(
        &m,
        &["inhalt", "vorher_sha256", "klasse", "kunde", "grund"],
        &["inhalt", "vorher_sha256"],
    )?;
    Ok(SchreibAnfrage {
        art: Schreibart::Aendern,
        raum: raum.to_string(),
        pfad: pfad.to_string(),
        inhalt: Some(inhalt(&m)?),
        klasse: klasse_oder_auto(&m)?,
        kunde: kunde(&m)?,
        grund: grund(&m)?,
        vorher_sha256: Some(hex64(&m)?),
    })
}

/// `POST /klasse/<raum>/<pfad>`: `klasse`, `kunde`, `vorher_sha256`, optional `grund`.
///
/// # Errors
///
/// [`Fehlercode::AnfrageUngueltig`].
pub fn klasse_setzen(raum: &str, pfad: &str, koerper: &[u8]) -> Result<SchreibAnfrage, Fehlercode> {
    let m = objekt(koerper)?;
    felder(
        &m,
        &["klasse", "kunde", "vorher_sha256", "grund"],
        &["klasse", "kunde", "vorher_sha256"],
    )?;
    let klasse = text(&m, "klasse")?;
    if !schluessel_ok(klasse) {
        return ungueltig();
    }
    Ok(SchreibAnfrage {
        art: Schreibart::Umklassieren,
        raum: raum.to_string(),
        pfad: pfad.to_string(),
        inhalt: None,
        klasse: Some(klasse.to_string()),
        kunde: kunde(&m)?,
        grund: grund(&m)?,
        vorher_sha256: Some(hex64(&m)?),
    })
}

/// The value of a query key that stands at most once.
fn einzeln<'x>(a: &'x Anfrage, k: &str) -> Result<Option<&'x str>, Fehlercode> {
    let mut w = a.abfrage_werte(k);
    let erster = w.next();
    if w.next().is_some() {
        return ungueltig();
    }
    Ok(erster)
}

/// `PUT /datei/<raum>/<pfad>?klasse=…&kunde=…&grund=…`: the metadata stand in the query (section 6.4).
///
/// # Errors
///
/// [`Fehlercode::AnfrageUngueltig`] for a key that stands twice or a value of a wrong form.
pub fn hochladen(a: &Anfrage, raum: &str, pfad: &str) -> Result<Hochladen, Fehlercode> {
    let klasse = match einzeln(a, "klasse")? {
        None | Some("auto") => "auto".to_string(),
        Some(k) if schluessel_ok(k) => k.to_string(),
        Some(_) => return ungueltig(),
    };
    let kunde = match einzeln(a, "kunde")? {
        None | Some("") => None,
        Some(k) if schluessel_ok(k) => Some(k.to_string()),
        Some(_) => return ungueltig(),
    };
    let grund = match einzeln(a, "grund")? {
        None => None,
        Some(g) if grund_ok(g) => Some(g.to_string()),
        Some(_) => return ungueltig(),
    };
    Ok(Hochladen {
        raum: raum.to_string(),
        pfad: pfad.to_string(),
        klasse,
        kunde,
        grund,
    })
}

/// `GET /suche?q=…&k=…&raum=…` (section 6.3).
///
/// # Errors
///
/// [`Fehlercode::AnfrageUngueltig`] for a missing or doubled `q`, a `q` over 1 024 bytes, a doubled or invalid `k`, a
/// `k` outside 1 to 50, or a `raum` that is no key.
pub fn suche(a: &Anfrage) -> Result<Frage, Fehlercode> {
    let mut qs = a.abfrage_werte("q");
    let (Some(q), None) = (qs.next(), qs.next()) else {
        return ungueltig();
    };
    if q.is_empty() || q.len() > grenzen::FRAGE {
        return ungueltig();
    }
    let mut ks = a.abfrage_werte("k");
    let k = match (ks.next(), ks.next()) {
        (None, _) => grenzen::K_VORGABE,
        (Some(k), None) => {
            let ziffern = !k.is_empty() && k.len() <= 2 && k.bytes().all(|c| c.is_ascii_digit());
            match k.parse::<u32>() {
                Ok(n) if ziffern && (1..=grenzen::K_MAX).contains(&n) && !k.starts_with('0') => n,
                _ => return ungueltig(),
            }
        }
        _ => return ungueltig(),
    };
    let mut raeume = Vec::new();
    for r in a.abfrage_werte("raum") {
        if !schluessel_ok(r) {
            return ungueltig();
        }
        raeume.push(r.to_string());
    }
    Ok(Frage {
        q: q.to_string(),
        k,
        raeume,
    })
}

/// `POST /chat` (section 6.5): `route`, `kunde`, `nachrichten`.
///
/// # Errors
///
/// [`Fehlercode::AnfrageUngueltig`] for a missing field, a route that is no key, 0 or more than 100 messages, a message
/// over 32 768 bytes or with another speaker than `person` and `modell`, or a last message that is not from the person.
pub fn chat(koerper: &[u8]) -> Result<ChatAnfrage, Fehlercode> {
    let m = objekt(koerper)?;
    felder(
        &m,
        &["route", "kunde", "nachrichten"],
        &["route", "kunde", "nachrichten"],
    )?;
    let route = text(&m, "route")?;
    if !schluessel_ok(route) {
        return ungueltig();
    }
    let kunde = match m.get("kunde") {
        Some(Value::Null) => None,
        Some(Value::String(s)) if schluessel_ok(s) => Some(s.clone()),
        _ => return ungueltig(),
    };
    let Some(Value::Array(liste)) = m.get("nachrichten") else {
        return ungueltig();
    };
    if liste.is_empty() || liste.len() > grenzen::CHAT_NACHRICHTEN {
        return ungueltig();
    }
    let mut nachrichten = Vec::with_capacity(liste.len());
    for n in liste {
        let Value::Object(n) = n else {
            return ungueltig();
        };
        felder(n, &["rolle", "text"], &["rolle", "text"])?;
        let rolle = match text(n, "rolle")? {
            "person" => Sprecher::Person,
            "modell" => Sprecher::Modell,
            _ => return ungueltig(),
        };
        let t = text(n, "text")?;
        if t.len() > grenzen::NACHRICHT {
            return ungueltig();
        }
        nachrichten.push(Nachricht {
            rolle,
            text: t.to_string(),
        });
    }
    if nachrichten.last().map(|n| n.rolle) != Some(Sprecher::Person) {
        return ungueltig();
    }
    Ok(ChatAnfrage {
        route: route.to_string(),
        kunde,
        nachrichten,
    })
}

fn verweis_json(v: &Verweis) -> Value {
    json!({"raum": v.raum, "pfad": v.pfad})
}

/// The list `abgeloest_durch`, or `None` when it is empty (the field is left out).
#[must_use]
pub fn nachfolger_json(liste: &[Verweis]) -> Option<Value> {
    (!liste.is_empty()).then(|| Value::Array(liste.iter().map(verweis_json).collect()))
}

/// One hit as it goes to the browser.
#[must_use]
pub fn treffer_json(t: &Treffer) -> Value {
    let mut o = json!({
        "raum": t.raum,
        "pfad": t.pfad,
        "titel": t.titel,
        "auszug": t.auszug,
        "klasse": t.klasse,
        "kunde": t.kunde,
        "status": t.status,
    });
    if let (Some(nf), Some(m)) = (nachfolger_json(&t.abgeloest_durch), o.as_object_mut()) {
        m.insert("abgeloest_durch".to_string(), nf);
    }
    o
}

/// The answer of `GET /chat/routen`.
#[must_use]
pub fn routen_json(routen: &[ChatRoute]) -> Value {
    json!({"routen": routen.iter().map(|r| json!({
        "route": r.route,
        "art": if r.cloud { "cloud" } else { "lokal" },
        "klasse": r.klasse,
        "modell": r.modell,
    })).collect::<Vec<_>>()})
}

/// The text of a state of an approval.
#[must_use]
pub fn stand_text(s: Freigabestand) -> &'static str {
    match s {
        Freigabestand::Offen => "offen",
        Freigabestand::Erteilt => "erteilt",
        Freigabestand::Abgelehnt => "abgelehnt",
        Freigabestand::Abgelaufen => "abgelaufen",
    }
}

/// The answer of a write: 200 or 201 with the written values, or 202 with the key of the request at the decision point.
/// The second value is the number of units in the answer (1 for a write, 0 for a wait).
#[must_use]
pub fn ergebnis_json(e: &Schreibergebnis, status_geschrieben: u16) -> (u16, Value, u32) {
    match e {
        Schreibergebnis::Geschrieben {
            raum,
            pfad,
            klasse,
            kunde,
            sha256,
        } => (
            status_geschrieben,
            json!({"raum": raum, "pfad": pfad, "klasse": klasse, "kunde": kunde, "sha256": sha256}),
            1,
        ),
        Schreibergebnis::Offen { kennung } => (
            202,
            json!({"freigabe": {"kennung": kennung, "stand": "offen"}}),
            0,
        ),
    }
}

/// The text of the end of a chat.
#[must_use]
pub fn ende_text(e: ChatEnde) -> &'static str {
    match e {
        ChatEnde::Fertig => "fertig",
        ChatEnde::MaxRunden => "max_runden",
        ChatEnde::MaxZeit => "max_zeit",
        ChatEnde::Fehler => "fehler",
    }
}

/// One event of the chat as `(name, data)` of the stream (section 8.3), or `None` for an event the browser never sees (the
/// call of the tool `klasse_vorschlagen` shows only as the event `vorschlag`).
#[must_use]
pub fn ereignis_json(e: &Ereignis) -> Option<(&'static str, Value)> {
    Some(match e {
        Ereignis::Route {
            route,
            modell,
            unterhaltung,
        } => (
            "route",
            json!({"route": route, "modell": modell, "unterhaltung": unterhaltung}),
        ),
        Ereignis::Text(t) => ("text", json!({"text": t})),
        Ereignis::Werkzeug(Werkzeug::Suche) => ("werkzeug", json!({"name": "suche"})),
        Ereignis::Werkzeug(Werkzeug::Lesen) => ("werkzeug", json!({"name": "lesen"})),
        Ereignis::Werkzeug(Werkzeug::KlasseVorschlagen) => return None,
        Ereignis::Quellen(q) => (
            "quellen",
            json!({"quellen": q.iter().map(|(v, titel)| json!({
                "raum": v.raum, "pfad": v.pfad, "titel": titel,
            })).collect::<Vec<_>>()}),
        ),
        Ereignis::Gesperrt(n) => ("gesperrt", json!({"anzahl": n})),
        Ereignis::Vorschlag(v) => (
            "vorschlag",
            json!({
                "kennung": v.kennung,
                "raum": v.raum,
                "pfad": v.pfad,
                "klasse": v.klasse,
                "kunde": v.kunde,
                "klasse_alt": v.klasse_alt,
                "gueltig_s": grenzen::VORSCHLAG_S,
            }),
        ),
        Ereignis::Fehler(c) => ("fehler", json!({"fehler": c.code()})),
        Ereignis::Ende(g) => ("ende", json!({"grund": ende_text(*g)})),
    })
}

/// The bytes of one event of the stream: `event:` line, `data:` line, empty line.
#[must_use]
pub fn ereignis_zeilen(name: &str, data: &Value) -> String {
    format!("event: {name}\ndata: {data}\n\n")
}

#[cfg(test)]
mod tests {
    use super::{
        aendern, anlegen, chat, ereignis_json, ereignis_zeilen, ergebnis_json, grund_ok, hochladen,
        kennung_ok, klasse_setzen, notizpfad_ok, pfad_ok, schluessel_ok, suche, treffer_json,
    };
    use crate::http::{Anfrage, Methode};
    use crate::typen::{
        ChatEnde, Ereignis, Schreibart, Schreibergebnis, Sprecher, Treffer, Verweis, Vorschlag,
        Werkzeug,
    };
    use crate::{Fehlercode, Kundenwahl};
    use serde_json::json;

    fn anf(abfrage: &[(&str, &str)]) -> Anfrage {
        Anfrage {
            methode: Methode::Get,
            pfad: Vec::new(),
            abfrage: abfrage
                .iter()
                .map(|(k, v)| ((*k).to_string(), (*v).to_string()))
                .collect(),
            kopf: Vec::new(),
            laenge: 0,
            quelle: String::new(),
        }
    }

    fn b(v: &serde_json::Value) -> Vec<u8> {
        v.to_string().into_bytes()
    }

    #[test]
    fn forms_of_keys_paths_and_reasons() {
        assert!(schluessel_ok("r-eins") && schluessel_ok("a") && schluessel_ok("0.x_y-z"));
        assert!(
            !schluessel_ok("")
                && !schluessel_ok("-a")
                && !schluessel_ok("A")
                && !schluessel_ok("a b")
        );
        assert!(schluessel_ok(&"a".repeat(64)) && !schluessel_ok(&"a".repeat(65)));
        assert!(notizpfad_ok("a/b.md") && notizpfad_ok("b.md"));
        assert!(!notizpfad_ok("a/b.txt") && !notizpfad_ok(".md") && !notizpfad_ok("a/.md"));
        assert!(!notizpfad_ok("a/../b.md") && !notizpfad_ok("/a.md") && !notizpfad_ok("a//b.md"));
        assert!(
            !notizpfad_ok("a\\b.md") && !notizpfad_ok("a/.x/b.md") && !notizpfad_ok("a/\u{7}.md")
        );
        assert!(
            pfad_ok("a/b.png")
                && !pfad_ok("")
                && !pfad_ok(&"a".repeat(513))
                && pfad_ok(&"a".repeat(512))
        );
        assert!(grund_ok("Inhalt ist veroeffentlicht"));
        assert!(
            !grund_ok("kurz")
                && !grund_ok(" fuehrendes Leerzeichen")
                && !grund_ok("endet mit Leerzeichen ")
                && !grund_ok("zeile\neins zwei")
        );
        assert!(
            grund_ok(&"a".repeat(500))
                && !grund_ok(&"a".repeat(501))
                && !grund_ok(&"a".repeat(7))
                && grund_ok(&"a".repeat(8))
        );
        assert!(
            kennung_ok("vs-0123")
                && kennung_ok("a_b")
                && !kennung_ok("")
                && !kennung_ok("A")
                && !kennung_ok(&"a".repeat(65))
        );
    }

    #[test]
    fn a_note_is_created_from_the_body() {
        let a = anlegen("r-eins", &b(&json!({"pfad": "a/neu.md", "inhalt": "neu"}))).expect("ok");
        assert_eq!(a.art, Schreibart::Anlegen);
        assert_eq!((a.raum.as_str(), a.pfad.as_str()), ("r-eins", "a/neu.md"));
        assert_eq!(a.inhalt.as_deref(), Some("neu"));
        assert_eq!(
            (a.klasse, a.kunde, a.grund, a.vorher_sha256),
            (None, Kundenwahl::Offen, None, None)
        );
        let a = anlegen(
            "r-eins",
            &b(&json!({"pfad": "a/neu.md", "inhalt": "", "klasse": "auto", "kunde": null, "grund": "ein langer Grund"})),
        )
        .expect("ok");
        assert_eq!(a.klasse, None);
        assert_eq!(a.kunde, Kundenwahl::Keiner);
        assert_eq!(a.grund.as_deref(), Some("ein langer Grund"));
        let a = anlegen(
            "r",
            &b(&json!({"pfad": "a.md", "inhalt": "x", "klasse": "intern", "kunde": "k-eins"})),
        )
        .expect("ok");
        assert_eq!(a.klasse.as_deref(), Some("intern"));
        assert_eq!(a.kunde, Kundenwahl::Kunde("k-eins".to_string()));
    }

    #[test]
    fn forbidden_and_unknown_fields_make_the_request_invalid() {
        let bad = Err(Fehlercode::AnfrageUngueltig);
        let grund = |k: &str, w: serde_json::Value| {
            let mut v = json!({"pfad": "a/neu.md", "inhalt": "x"});
            v[k] = w;
            anlegen("r-eins", &b(&v)).map(|_| ())
        };
        for k in [
            "person",
            "pseudonym",
            "gruppen",
            "leseklasse",
            "rolle",
            "datenklasse",
            "herkunft",
            "route",
            "sitzung",
            "freigabe",
            "werkzeug",
            "egal",
        ] {
            assert_eq!(grund(k, json!("x")), bad, "{k}");
        }
        assert_eq!(anlegen("r", b"[]").map(|_| ()), bad);
        assert_eq!(anlegen("r", b"").map(|_| ()), bad);
        assert_eq!(anlegen("r", &b(&json!({"inhalt": "x"}))).map(|_| ()), bad);
        assert_eq!(
            anlegen("r", &b(&json!({"pfad": "a/neu.txt", "inhalt": "x"}))).map(|_| ()),
            bad
        );
        assert_eq!(
            anlegen("r", &b(&json!({"pfad": "a.md", "inhalt": 5}))).map(|_| ()),
            bad
        );
        assert_eq!(grund("klasse", json!("Gross")), bad);
        assert_eq!(grund("kunde", json!(5)), bad);
        assert_eq!(grund("grund", json!("kurz")), bad);
        let gross = "x".repeat(crate::typen::grenzen::NOTIZ + 1);
        assert_eq!(
            anlegen("r", &b(&json!({"pfad": "a.md", "inhalt": gross}))).map(|_| ()),
            bad
        );
        let genau = "x".repeat(crate::typen::grenzen::NOTIZ);
        assert!(anlegen("r", &b(&json!({"pfad": "a.md", "inhalt": genau}))).is_ok());
        // a key that stands twice
        assert_eq!(
            anlegen("r", br#"{"pfad":"a.md","pfad":"b.md","inhalt":"x"}"#).map(|_| ()),
            bad
        );
    }

    #[test]
    fn a_change_and_a_class_need_the_state() {
        let sha = "a".repeat(64);
        let a = aendern(
            "r",
            "a.md",
            &b(&json!({"inhalt": "neu", "vorher_sha256": sha})),
        )
        .expect("ok");
        assert_eq!(a.art, Schreibart::Aendern);
        assert_eq!(a.vorher_sha256.as_deref(), Some(sha.as_str()));
        let bad = Err(Fehlercode::AnfrageUngueltig);
        assert_eq!(
            aendern("r", "a.md", &b(&json!({"inhalt": "neu"}))).map(|_| ()),
            bad
        );
        assert_eq!(
            aendern(
                "r",
                "a.md",
                &b(&json!({"inhalt": "neu", "vorher_sha256": "A".repeat(64)}))
            )
            .map(|_| ()),
            bad
        );
        assert_eq!(
            aendern(
                "r",
                "a.md",
                &b(&json!({"inhalt": "neu", "vorher_sha256": "a".repeat(63)}))
            )
            .map(|_| ()),
            bad
        );
        let k = klasse_setzen(
            "r",
            "a.md",
            &b(&json!({"klasse": "oeffentlich", "kunde": null, "vorher_sha256": sha})),
        )
        .expect("ok");
        assert_eq!(k.art, Schreibart::Umklassieren);
        assert_eq!(k.klasse.as_deref(), Some("oeffentlich"));
        assert_eq!(k.kunde, Kundenwahl::Keiner);
        assert_eq!(k.inhalt, None);
        assert_eq!(
            klasse_setzen(
                "r",
                "a.md",
                &b(&json!({"klasse": "x", "vorher_sha256": sha}))
            )
            .map(|_| ()),
            bad
        );
        assert_eq!(
            klasse_setzen(
                "r",
                "a.md",
                &b(&json!({"klasse": "X", "kunde": null, "vorher_sha256": sha}))
            )
            .map(|_| ()),
            bad
        );
    }

    #[test]
    fn an_upload_reads_its_metadata_from_the_query() {
        let h = hochladen(&anf(&[]), "r", "a/b.png").expect("ok");
        assert_eq!((h.klasse.as_str(), h.kunde, h.grund), ("auto", None, None));
        let h = hochladen(
            &anf(&[
                ("klasse", "vertraulich"),
                ("kunde", "k-eins"),
                ("grund", "ein langer Grund"),
            ]),
            "r",
            "a/b.png",
        )
        .expect("ok");
        assert_eq!(h.klasse, "vertraulich");
        assert_eq!(h.kunde.as_deref(), Some("k-eins"));
        assert_eq!(h.grund.as_deref(), Some("ein langer Grund"));
        assert_eq!(
            hochladen(&anf(&[("kunde", "")]), "r", "a.png")
                .expect("ok")
                .kunde,
            None
        );
        let bad = Err(Fehlercode::AnfrageUngueltig);
        assert_eq!(
            hochladen(&anf(&[("klasse", "a"), ("klasse", "b")]), "r", "a.png").map(|_| ()),
            bad
        );
        assert_eq!(
            hochladen(&anf(&[("klasse", "Gross")]), "r", "a.png").map(|_| ()),
            bad
        );
        assert_eq!(
            hochladen(&anf(&[("kunde", "X")]), "r", "a.png").map(|_| ()),
            bad
        );
        assert_eq!(
            hochladen(&anf(&[("grund", "kurz")]), "r", "a.png").map(|_| ()),
            bad
        );
    }

    #[test]
    fn the_search_form() {
        let f = suche(&anf(&[("q", "marke")])).expect("ok");
        assert_eq!((f.q.as_str(), f.k, f.raeume.len()), ("marke", 5, 0));
        let f = suche(&anf(&[
            ("q", "m"),
            ("k", "50"),
            ("raum", "r-1"),
            ("raum", "r-2"),
        ]))
        .expect("ok");
        assert_eq!(
            (f.k, f.raeume),
            (50, vec!["r-1".to_string(), "r-2".to_string()])
        );
        assert_eq!(suche(&anf(&[("q", "m"), ("k", "1")])).expect("ok").k, 1);
        let bad = Err(Fehlercode::AnfrageUngueltig);
        assert_eq!(suche(&anf(&[("k", "5")])).map(|_| ()), bad);
        assert_eq!(suche(&anf(&[("q", "")])).map(|_| ()), bad);
        assert_eq!(suche(&anf(&[("q", "a"), ("q", "b")])).map(|_| ()), bad);
        let zu_lang = "a".repeat(1025);
        assert_eq!(suche(&anf(&[("q", zu_lang.as_str())])).map(|_| ()), bad);
        let lang = "a".repeat(1024);
        assert!(suche(&anf(&[("q", lang.as_str())])).is_ok());
        for k in ["0", "51", "-1", "05", "abc", "", "100", "1.5"] {
            assert_eq!(suche(&anf(&[("q", "m"), ("k", k)])).map(|_| ()), bad, "{k}");
        }
        assert_eq!(
            suche(&anf(&[("q", "m"), ("k", "1"), ("k", "2")])).map(|_| ()),
            bad
        );
        assert_eq!(suche(&anf(&[("q", "m"), ("raum", "R")])).map(|_| ()), bad);
    }

    fn nachricht(rolle: &str, text: &str) -> serde_json::Value {
        json!({"rolle": rolle, "text": text})
    }

    #[test]
    fn the_chat_form() {
        let c = chat(&b(&json!({"route": "lokal-l", "kunde": null, "nachrichten": [nachricht("person", "a"), nachricht("modell", "b"), nachricht("person", "c")]}))).expect("ok");
        assert_eq!(c.route, "lokal-l");
        assert_eq!(c.kunde, None);
        assert_eq!(c.nachrichten.len(), 3);
        assert_eq!(c.nachrichten[1].rolle, Sprecher::Modell);
        let c = chat(&b(
            &json!({"route": "r", "kunde": "k-eins", "nachrichten": [nachricht("person", "a")]}),
        ))
        .expect("ok");
        assert_eq!(c.kunde.as_deref(), Some("k-eins"));
        let bad = Err(Fehlercode::AnfrageUngueltig);
        let n1 = json!([nachricht("person", "a")]);
        assert_eq!(
            chat(&b(&json!({"kunde": null, "nachrichten": n1}))).map(|_| ()),
            bad
        );
        assert_eq!(
            chat(&b(&json!({"route": "r", "nachrichten": n1}))).map(|_| ()),
            bad
        );
        assert_eq!(
            chat(&b(&json!({"route": "R", "kunde": null, "nachrichten": n1}))).map(|_| ()),
            bad
        );
        assert_eq!(
            chat(&b(&json!({"route": "r", "kunde": 1, "nachrichten": n1}))).map(|_| ()),
            bad
        );
        assert_eq!(
            chat(&b(&json!({"route": "r", "kunde": null, "nachrichten": []}))).map(|_| ()),
            bad
        );
        assert_eq!(
            chat(&b(
                &json!({"route": "r", "kunde": null, "nachrichten": "x"})
            ))
            .map(|_| ()),
            bad
        );
        assert_eq!(
            chat(&b(
                &json!({"route": "r", "kunde": null, "nachrichten": [nachricht("modell", "a")]})
            ))
            .map(|_| ()),
            bad
        );
        assert_eq!(
            chat(&b(
                &json!({"route": "r", "kunde": null, "nachrichten": [nachricht("system", "a")]})
            ))
            .map(|_| ()),
            bad
        );
        assert_eq!(chat(&b(&json!({"route": "r", "kunde": null, "nachrichten": [{"rolle": "person", "text": "a", "x": 1}]}))).map(|_| ()), bad);
        assert_eq!(
            chat(&b(
                &json!({"route": "r", "kunde": null, "nachrichten": [5]})
            ))
            .map(|_| ()),
            bad
        );
        assert_eq!(
            chat(&b(
                &json!({"route": "r", "kunde": null, "extra": 1, "nachrichten": n1})
            ))
            .map(|_| ()),
            bad
        );
        let hundert: Vec<_> = (0..100).map(|_| nachricht("person", "a")).collect();
        assert!(
            chat(&b(
                &json!({"route": "r", "kunde": null, "nachrichten": hundert})
            ))
            .is_ok()
        );
        let hundert_eins: Vec<_> = (0..101).map(|_| nachricht("person", "a")).collect();
        assert_eq!(
            chat(&b(
                &json!({"route": "r", "kunde": null, "nachrichten": hundert_eins})
            ))
            .map(|_| ()),
            bad
        );
        let lang = "a".repeat(32_768);
        assert!(
            chat(&b(
                &json!({"route": "r", "kunde": null, "nachrichten": [nachricht("person", &lang)]})
            ))
            .is_ok()
        );
        let zu_lang = "a".repeat(32_769);
        assert_eq!(chat(&b(&json!({"route": "r", "kunde": null, "nachrichten": [nachricht("person", &zu_lang)]}))).map(|_| ()), bad);
    }

    #[test]
    fn answers_of_a_write() {
        let g = Schreibergebnis::Geschrieben {
            raum: "r".into(),
            pfad: "a.md".into(),
            klasse: "intern".into(),
            kunde: None,
            sha256: "0".repeat(64),
        };
        let (s, v, n) = ergebnis_json(&g, 201);
        assert_eq!((s, n), (201, 1));
        assert_eq!(v["kunde"], json!(null));
        assert_eq!(v.as_object().expect("object").len(), 5);
        let (s, v, n) = ergebnis_json(
            &Schreibergebnis::Offen {
                kennung: "mcp-1".into(),
            },
            200,
        );
        assert_eq!((s, n), (202, 0));
        assert_eq!(
            v,
            json!({"freigabe": {"kennung": "mcp-1", "stand": "offen"}})
        );
    }

    #[test]
    fn a_hit_leaves_out_an_empty_list_of_successors() {
        let mut t = Treffer {
            raum: "r".into(),
            pfad: "a.md".into(),
            titel: "T".into(),
            auszug: "x".into(),
            klasse: "intern".into(),
            kunde: None,
            status: "aktiv".into(),
            abgeloest_durch: Vec::new(),
        };
        assert!(
            !treffer_json(&t)
                .as_object()
                .expect("object")
                .contains_key("abgeloest_durch")
        );
        t.abgeloest_durch.push(Verweis {
            raum: "r".into(),
            pfad: "b.md".into(),
        });
        assert_eq!(
            treffer_json(&t)["abgeloest_durch"],
            json!([{"raum": "r", "pfad": "b.md"}])
        );
    }

    #[test]
    fn events_have_the_wire_form() {
        assert_eq!(
            ereignis_json(&Ereignis::Gesperrt(2)),
            Some(("gesperrt", json!({"anzahl": 2})))
        );
        assert_eq!(
            ereignis_json(&Ereignis::Ende(ChatEnde::MaxRunden)),
            Some(("ende", json!({"grund": "max_runden"})))
        );
        assert_eq!(
            ereignis_json(&Ereignis::Fehler(Fehlercode::ModellwegStumm)),
            Some(("fehler", json!({"fehler": "braind.modellweg_stumm"})))
        );
        assert_eq!(
            ereignis_json(&Ereignis::Werkzeug(Werkzeug::KlasseVorschlagen)),
            None
        );
        assert_eq!(
            ereignis_json(&Ereignis::Werkzeug(Werkzeug::Lesen)),
            Some(("werkzeug", json!({"name": "lesen"})))
        );
        let q = ereignis_json(&Ereignis::Quellen(vec![(
            Verweis {
                raum: "r".into(),
                pfad: "a.md".into(),
            },
            "T".into(),
        )]));
        assert_eq!(
            q,
            Some((
                "quellen",
                json!({"quellen": [{"raum": "r", "pfad": "a.md", "titel": "T"}]})
            ))
        );
        let v = ereignis_json(&Ereignis::Vorschlag(Vorschlag {
            kennung: "vs-1".into(),
            raum: "r".into(),
            pfad: "a.md".into(),
            klasse: "oeffentlich".into(),
            kunde: None,
            klasse_alt: Some("vertraulich".into()),
        }))
        .expect("event");
        assert_eq!(v.1["gueltig_s"], 120);
        assert_eq!(v.1["klasse_alt"], "vertraulich");
        assert_eq!(
            ereignis_zeilen("text", &json!({"text": "a"})),
            "event: text\ndata: {\"text\":\"a\"}\n\n"
        );
    }
}
