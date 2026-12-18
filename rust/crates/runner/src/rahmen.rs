//! The frames on the socket of the core service (contract `dienst`, section 5, DI3) as the runner speaks them: events `Starten`
//! and `Beenden` (DI12 points 3 and 6) out, and in the messages `Gestartet` and `Sitzungsliste` and the frames `Ablehnung` and
//! `Fehler`. Pure: bytes in, values out. The codec of the frame (length, writing and reading) is the crate `rahmen`, shared with
//! the service (`rust/crates/dienst/src/rahmen.rs`) and the bridge (`rust/crates/bruecke/src/dienst.rs`); this module adds the
//! kinds, the events and the reading of the messages.

use serde_json::{Map, Value, json};

/// Into the service: an event of the view (JSON object).
pub const ART_EREIGNIS: u8 = 0x01;
/// Out of the service: a message of the core or of the service.
pub const ART_NACHRICHT: u8 = 0x06;
/// Out of the service: the refusal of an event of this viewer.
pub const ART_ABLEHNUNG: u8 = 0x07;
/// Out of the service: a protocol error; the connection ends.
pub const ART_FEHLER: u8 = 0x08;

/// The largest frame the runner reads: a JSON frame of the service has at most 16 777 216 bytes in all (DI3, Nachtrag
/// 23.11.2026), so `n` is at most 16 777 211.
pub const GROESSTER_RAHMEN: usize = 16_777_216;

// A frame as bytes: `[n: u32 big endian][art][nutzlast]`, `n` counting the kind and the payload (the codec of the crate `rahmen`,
// one source with the service and the bridge).
pub use ::rahmen::rahmen;

/// The name of the field with the start identifier of the service in the message `Gestartet` and in the message `Sitzungsliste`
/// (contract `runner`, addendum 16.12.2026, section 14). Provisional: the owner of the contract `dienst` names the field before the
/// service is built; this constant is the only place of the name.
pub const START_FELD: &str = "start";

/// The start identifier the service sent in this frame: the field [`START_FELD`] of a message `Gestartet` or `Sitzungsliste`, 16
/// random bytes as 32 lowercase hex digits. `None` when the frame is another one, the field is missing, or its value has another
/// form (the runner then treats the identifier as missing).
#[must_use]
pub fn start_kennung(art: u8, nutzlast: &[u8]) -> Option<String> {
    if art != ART_NACHRICHT {
        return None;
    }
    let wert: Value = serde_json::from_slice(nutzlast).ok()?;
    if !matches!(
        wert.get("art").and_then(Value::as_str),
        Some("Gestartet" | "Sitzungsliste")
    ) {
        return None;
    }
    wert.get(START_FELD)
        .and_then(Value::as_str)
        .filter(|k| vergabe::form::ist_hex(k, 32))
        .map(str::to_owned)
}

/// The frame of the event `Starten` with the start structure, unchanged (contract `runner`, section 2.4 point 3).
#[must_use]
pub fn starten(start: &Map<String, Value>) -> Vec<u8> {
    let ereignis = json!({"art": "Starten", "start": Value::Object(start.clone())});
    rahmen(ART_EREIGNIS, ereignis.to_string().as_bytes())
}

/// The frame of the event `Beenden` for one session.
#[must_use]
pub fn beenden(sitzung: &str) -> Vec<u8> {
    let ereignis = json!({"art": "Beenden", "sitzung": sitzung});
    rahmen(ART_EREIGNIS, ereignis.to_string().as_bytes())
}

/// A frame of the wrong size: `n` is 0 or above [`GROESSTER_RAHMEN`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RahmenFehler;

/// The input side of one connection: puts the pieces together.
#[derive(Debug, Default)]
pub struct Eingang {
    puffer: Vec<u8>,
}

impl Eingang {
    /// Appends the bytes of one read.
    pub fn dazu(&mut self, bytes: &[u8]) {
        self.puffer.extend_from_slice(bytes);
    }

    /// Takes the next whole frame off the front: `Ok(None)` if it is not complete yet.
    ///
    /// # Errors
    /// [`RahmenFehler`] for `n` equal to 0 or above [`GROESSTER_RAHMEN`], known as soon as the head is there.
    pub fn naechster(&mut self) -> Result<Option<(u8, Vec<u8>)>, RahmenFehler> {
        // The codec is the one of the crate `rahmen`; the runner passes its own limit, because the frames out of the service
        // are longer than the frames into it.
        ::rahmen::naechster_bis(&mut self.puffer, GROESSTER_RAHMEN).map_err(|_| RahmenFehler)
    }
}

/// One session of the list of the service (DI12 point 5), as far as the runner reads it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Sitzung {
    /// The identifier `s-<n>` (or the one of the session from `kind`).
    pub id: String,
    /// True for `zustand` `laeuft`, false for `beendet`.
    pub laeuft: bool,
    /// The `code` of an ended session as text: a text stays, a number becomes its decimal text; else `None`.
    pub code: Option<String>,
}

/// What the service said in one frame, as far as the runner needs it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Meldung {
    /// `Gestartet {"sitzung": "s-<n>"}`, only to the sender (DI12 point 3.7).
    Gestartet(String),
    /// `Ablehnung` with its `code` (or its `grund`, when no `code` is there), only to the sender.
    Ablehnung(String),
    /// `Sitzungsliste`, to every viewer.
    Sitzungsliste(Vec<Sitzung>),
    /// `Fehler`: the connection ends.
    Fehler(String),
    /// Every other frame (`Einstellungen`, `Routen`, `Anfragen`, …): the runner does not read it.
    Sonst,
}

/// Reads one frame of the service. A frame of a known kind with a payload out of form is `None`: the runner then treats the
/// connection as broken (fail closed).
#[must_use]
pub fn lesen(art: u8, nutzlast: &[u8]) -> Option<Meldung> {
    match art {
        ART_NACHRICHT => {
            let wert: Value = serde_json::from_slice(nutzlast).ok()?;
            match wert.get("art").and_then(Value::as_str) {
                Some("Gestartet") => wert
                    .get("sitzung")
                    .and_then(Value::as_str)
                    .filter(|s| vergabe::form::ist_sitzung(s))
                    .map(|s| Meldung::Gestartet(s.to_owned())),
                Some("Sitzungsliste") => liste(&wert).map(Meldung::Sitzungsliste),
                Some(_) => Some(Meldung::Sonst),
                None => None,
            }
        }
        ART_ABLEHNUNG => {
            let wert: Value = serde_json::from_slice(nutzlast).ok()?;
            let code = wert
                .get("code")
                .and_then(Value::as_str)
                .or_else(|| wert.get("grund").and_then(Value::as_str))?;
            Some(Meldung::Ablehnung(code.to_owned()))
        }
        ART_FEHLER => {
            let wert: Value = serde_json::from_slice(nutzlast).ok()?;
            let code = wert
                .get("fehler")
                .and_then(Value::as_str)
                .unwrap_or("fehler");
            Some(Meldung::Fehler(code.to_owned()))
        }
        _ => Some(Meldung::Sonst),
    }
}

fn liste(wert: &Value) -> Option<Vec<Sitzung>> {
    let mut aus = Vec::new();
    for s in wert.get("sitzungen")?.as_array()? {
        let id = s.get("id")?.as_str()?.to_owned();
        let laeuft = match s.get("zustand")?.as_str()? {
            "laeuft" => true,
            "beendet" => false,
            _ => return None,
        };
        let code = match s.get("code") {
            Some(Value::String(c)) => Some(c.clone()),
            Some(Value::Number(n)) => Some(n.to_string()),
            _ => None,
        };
        aus.push(Sitzung { id, laeuft, code });
    }
    Some(aus)
}

#[cfg(test)]
mod tests {
    use super::{
        ART_ABLEHNUNG, ART_NACHRICHT, Eingang, Meldung, RahmenFehler, Sitzung, lesen, rahmen,
    };

    #[test]
    fn frames_in_pieces_and_several_in_one_read() {
        let mut e = Eingang::default();
        let a = rahmen(ART_NACHRICHT, br#"{"art":"Gestartet","sitzung":"s-1"}"#);
        let b = rahmen(
            ART_ABLEHNUNG,
            br#"{"grund":"start_pruefung","code":"start.zu_gross","text":"x"}"#,
        );
        let mut alles = a.clone();
        alles.extend_from_slice(&b);
        e.dazu(&alles[..3]);
        assert_eq!(e.naechster(), Ok(None));
        e.dazu(&alles[3..]);
        let (art, n) = e.naechster().ok().flatten().expect("erster");
        assert_eq!(lesen(art, &n), Some(Meldung::Gestartet("s-1".to_owned())));
        let (art, n) = e.naechster().ok().flatten().expect("zweiter");
        assert_eq!(
            lesen(art, &n),
            Some(Meldung::Ablehnung("start.zu_gross".to_owned()))
        );
        assert_eq!(e.naechster(), Ok(None));
    }

    #[test]
    fn a_frame_of_size_zero_or_too_large_is_refused_at_the_head() {
        let mut e = Eingang::default();
        e.dazu(&[0, 0, 0, 0]);
        assert_eq!(e.naechster(), Err(RahmenFehler));
        let mut e = Eingang::default();
        e.dazu(&[1, 0, 0, 1]);
        assert_eq!(e.naechster(), Err(RahmenFehler));
    }

    #[test]
    fn the_list_carries_state_and_code() {
        let n = br#"{"art":"Sitzungsliste","sitzungen":[{"id":"s-1","zustand":"laeuft","nr":1},
            {"id":"s-2","zustand":"beendet","nr":2,"code":129},{"id":"s-3","zustand":"beendet","nr":3,"code":"lauf.ende"}]}"#;
        let Some(Meldung::Sitzungsliste(l)) = lesen(ART_NACHRICHT, n) else {
            panic!("keine Liste");
        };
        assert_eq!(
            l,
            vec![
                Sitzung {
                    id: "s-1".into(),
                    laeuft: true,
                    code: None
                },
                Sitzung {
                    id: "s-2".into(),
                    laeuft: false,
                    code: Some("129".into())
                },
                Sitzung {
                    id: "s-3".into(),
                    laeuft: false,
                    code: Some("lauf.ende".into())
                },
            ]
        );
        assert_eq!(
            lesen(
                ART_NACHRICHT,
                br#"{"art":"Sitzungsliste","sitzungen":[{"id":"s-1","zustand":"x"}]}"#
            ),
            None
        );
    }

    #[test]
    fn a_refusal_of_the_service_without_code_gives_its_reason() {
        assert_eq!(
            lesen(
                ART_ABLEHNUNG,
                br#"{"grund":"zu_viele_sitzungen","code":"zu_viele_sitzungen","text":"Zu viele"}"#
            ),
            Some(Meldung::Ablehnung("zu_viele_sitzungen".to_owned()))
        );
        assert_eq!(
            lesen(ART_ABLEHNUNG, br#"{"grund":"sitzung_unbekannt"}"#),
            Some(Meldung::Ablehnung("sitzung_unbekannt".to_owned()))
        );
    }

    /// The service, the bridge and the runner build the same bytes: the table is spelled out by hand and the same in the crate
    /// `rahmen`, in `dienst` and in `bruecke`.
    #[test]
    fn the_frame_bytes_are_the_same_as_those_of_the_service_and_the_bridge() {
        let mittel = vec![b'm'; 300];
        let gross = vec![b'g'; 70_000];
        let faelle: [(u8, &[u8], [u8; 4]); 5] = [
            (1, &b""[..], [0, 0, 0, 1]),
            (6, &b"ab"[..], [0, 0, 0, 3]),
            (0x11, &b""[..], [0, 0, 0, 1]),
            (7, &mittel[..], [0, 0, 1, 45]),
            (8, &gross[..], [0, 1, 0x11, 0x71]),
        ];
        for (art, nutzlast, kopf) in faelle {
            let mut soll = kopf.to_vec();
            soll.push(art);
            soll.extend_from_slice(nutzlast);
            assert_eq!(rahmen(art, nutzlast), soll, "art {art}");
        }
    }

    #[test]
    fn a_frame_between_the_limit_into_the_service_and_the_limit_of_the_runner_is_read() {
        // 2 MiB: above what the service reads (1 048 576), below what the runner reads (16 777 216)
        let nutz = vec![b' '; 2 * 1_048_576];
        let mut e = Eingang::default();
        e.dazu(&rahmen(ART_NACHRICHT, &nutz));
        let (art, n) = e.naechster().ok().flatten().expect("ganzer Rahmen");
        assert_eq!((art, n.len()), (ART_NACHRICHT, nutz.len()));
        // the head of the largest frame the runner reads waits for the payload; one more is refused
        let mut e = Eingang::default();
        e.dazu(&[1, 0, 0, 0]);
        assert_eq!(e.naechster(), Ok(None));
        let mut e = Eingang::default();
        e.dazu(&[1, 0, 0, 1]);
        assert_eq!(e.naechster(), Err(RahmenFehler));
    }

    #[test]
    fn the_start_identifier_is_read_from_started_and_from_the_list_only() {
        use super::{START_FELD, start_kennung};
        let k = "0123456789abcdef0123456789abcdef";
        assert_eq!(START_FELD, "start");
        let liste = format!(r#"{{"art":"Sitzungsliste","sitzungen":[],"start":"{k}"}}"#);
        let gestartet = format!(r#"{{"art":"Gestartet","sitzung":"s-1","start":"{k}"}}"#);
        assert_eq!(
            start_kennung(ART_NACHRICHT, liste.as_bytes()),
            Some(k.to_owned())
        );
        assert_eq!(
            start_kennung(ART_NACHRICHT, gestartet.as_bytes()),
            Some(k.to_owned())
        );
        // the reading of the frame itself does not change with the field
        assert_eq!(
            lesen(ART_NACHRICHT, gestartet.as_bytes()),
            Some(Meldung::Gestartet("s-1".to_owned()))
        );
        // no field, another message, another kind of frame
        assert_eq!(
            start_kennung(ART_NACHRICHT, br#"{"art":"Gestartet","sitzung":"s-1"}"#),
            None
        );
        let routen = format!(r#"{{"art":"Routen","start":"{k}"}}"#);
        assert_eq!(start_kennung(ART_NACHRICHT, routen.as_bytes()), None);
        assert_eq!(start_kennung(ART_ABLEHNUNG, liste.as_bytes()), None);
    }

    #[test]
    fn a_start_identifier_of_another_form_counts_as_missing() {
        use super::start_kennung;
        for falsch in [
            r#""""#,
            r#""0123456789ABCDEF0123456789ABCDEF""#,
            r#""0123456789abcdef0123456789abcde""#,
            r#""0123456789abcdef0123456789abcdef0""#,
            r#""0123456789abcdef0123456789abcdeg""#,
            "7",
            "null",
        ] {
            let n = format!(r#"{{"art":"Sitzungsliste","sitzungen":[],"start":{falsch}}}"#);
            assert_eq!(start_kennung(ART_NACHRICHT, n.as_bytes()), None, "{falsch}");
        }
    }
}
