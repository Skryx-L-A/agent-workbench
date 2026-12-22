//! Tests of the client of the decision point: a stand-in on a Unix socket of its own in the temp folder (a server of
//! `peerkanal` with the own uid), each operation once good and each kind of failure once silent; and one test through the real
//! shell of the crate `stelle` with the channel `brain_mensch`.

#[cfg(unix)]
mod unix {
    use std::io::{BufRead, BufReader, Read, Write};
    use std::os::unix::fs::{MetadataExt, PermissionsExt};
    use std::path::{Path, PathBuf};
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::{Arc, Mutex, mpsc};
    use std::time::Duration;

    use peerkanal::{Annahme, Erlaubnis, Kennung, Server, ServerVorgabe, SocketModus, UnixOrt};
    use serde_json::{Value, json};

    use super::super::{KANAL, Nachweisgeber, RAHMEN_MAX, Stellenkanal};
    use crate::schreiben::{Stelle, Stellenantwort};
    use crate::{Fehlercode, Freigabestand};

    const PERSON: &str = "ps_00000000000000000000000000000a01";
    const ZWEITE: &str = "ps_00000000000000000000000000000b01";
    const ANFRAGE: &str = "mf-1795179540000-1";

    /// A folder of the test with mode 0700, removed at the end.
    struct Ordner(PathBuf);

    impl Ordner {
        fn neu() -> Self {
            static N: AtomicUsize = AtomicUsize::new(0);
            let n = N.fetch_add(1, Ordering::SeqCst);
            let p = std::env::temp_dir().join(format!("bs{}-{n}", std::process::id()));
            let _ = std::fs::remove_dir_all(&p);
            std::fs::create_dir_all(&p).expect("dir");
            std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o700)).expect("chmod");
            Self(p)
        }

        fn kanal(&self) -> PathBuf {
            self.0.join(format!("{KANAL}.sock"))
        }

        /// The owner of the folder: the own uid, the account of the point in these tests.
        fn uid(&self) -> u32 {
            std::fs::metadata(&self.0).expect("meta").uid()
        }
    }

    impl Drop for Ordner {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    type Antworter = dyn Fn(&Value) -> Vec<u8> + Send + Sync;

    /// The stand-in of the point: a server of `peerkanal` on the channel `stelle-brain-mensch` that records every frame and
    /// answers with `antworte`.
    struct Attrappe {
        ordner: Ordner,
        rahmen: Arc<Mutex<Vec<Value>>>,
    }

    impl Attrappe {
        fn starten(antworte: impl Fn(&Value) -> Vec<u8> + Send + Sync + 'static) -> Self {
            let ordner = Ordner::neu();
            let uid = std::fs::metadata(&ordner.0).expect("meta").uid();
            let mut v = ServerVorgabe::neu(
                Kennung::neu(KANAL).expect("name"),
                vec![Erlaubnis::Unix { uid, gid: None }],
                8,
            );
            v.unix = Some(UnixOrt {
                ordner: ordner.0.clone(),
                modus: SocketModus::M0600,
            });
            let server = Server::anlegen(v).expect("server");
            let rahmen = Arc::new(Mutex::new(Vec::new()));
            let antworte: Arc<Antworter> = Arc::new(antworte);
            let r = Arc::clone(&rahmen);
            std::thread::spawn(move || {
                loop {
                    let Ok(Annahme::Vorlaeufig(a)) = server.annehmen() else {
                        continue;
                    };
                    let Ok(mut verbindung) = a.bestaetigen() else {
                        continue;
                    };
                    verbindung.lesefrist(Some(Duration::from_secs(5)));
                    let r = Arc::clone(&r);
                    let antworte = Arc::clone(&antworte);
                    std::thread::spawn(move || bedienen(verbindung, &r, &*antworte));
                }
            });
            Self { ordner, rahmen }
        }

        fn kanal(&self) -> PathBuf {
            self.ordner.kanal()
        }

        fn uid(&self) -> u32 {
            self.ordner.uid()
        }

        fn rahmen(&self) -> Vec<Value> {
            self.rahmen.lock().expect("lock").clone()
        }
    }

    /// One frame of at most [`RAHMEN_MAX`] bytes up to LF; a larger one is not recorded and gets no answer.
    fn bedienen(verbindung: peerkanal::Verbindung, r: &Mutex<Vec<Value>>, antworte: &Antworter) {
        let mut leser = BufReader::new(verbindung);
        let mut zeile = Vec::new();
        let grenze = u64::try_from(RAHMEN_MAX).expect("limit") + 1;
        if (&mut leser)
            .take(grenze)
            .read_until(b'\n', &mut zeile)
            .is_err()
            || zeile.pop() != Some(b'\n')
        {
            // a frame without LF within the limit reached the point: recorded as such, no answer
            r.lock().expect("lock").push(json!("unvollstaendig"));
            return;
        }
        let Ok(v) = serde_json::from_slice::<Value>(&zeile) else {
            return;
        };
        r.lock().expect("lock").push(v.clone());
        let _ = leser.get_mut().write_all(&antworte(&v));
    }

    /// One answer line in RFC 8785.
    fn zeile(v: &Value) -> Vec<u8> {
        let mut z = formate::kette::kanonisch(v)
            .expect("canonical")
            .into_bytes();
        z.push(b'\n');
        z
    }

    /// The digest of the call in a frame, as the point computes it.
    fn digest_von(rahmen: &Value) -> String {
        let e = &rahmen["eingabe"];
        let k = formate::kette::kanonisch(&json!({
            "argumente": e["argumente"], "server": e["server"], "werkzeug": e["werkzeug"],
        }))
        .expect("canonical");
        formate::kette::sha256_hex(k.as_bytes())
    }

    /// A giver of proofs that records each challenge.
    #[derive(Clone, Default)]
    struct Geber(Arc<Mutex<Vec<Gefragt>>>);

    /// One question to the giver: the person and the challenge.
    type Gefragt = (String, Vec<u8>);

    impl Nachweisgeber for Geber {
        fn nachweis(&self, person: &str, herausforderung: &[u8]) -> Option<String> {
            self.0
                .lock()
                .expect("lock")
                .push((person.to_owned(), herausforderung.to_vec()));
            Some(format!("h1:{person}:{}", "a".repeat(64)))
        }
    }

    fn client(a: &Attrappe) -> Stellenkanal {
        Stellenkanal::neu(&a.kanal(), a.uid()).mit_nachweis(Box::new(Geber::default()))
    }

    fn argumente() -> Value {
        json!({"anfrage": {"art": "umklassieren", "ziel": "a.md"}, "ergebnis": {"klasse": "intern", "kunde": null}})
    }

    /// The answer of `mcp.anfragen` for the call of the frame with `ergebnis`, `entscheidend` and extra fields.
    fn anfragen_antwort(
        rahmen: &Value,
        ergebnis: &str,
        entscheidend: &Value,
        extra: &Value,
    ) -> Vec<u8> {
        let mut a = json!({
            "ok": true, "ergebnis": ergebnis, "anfrage": ANFRAGE, "digest": digest_von(rahmen),
            "entscheidend": entscheidend, "mitentscheidend": null,
            "werkzeug": rahmen["eingabe"]["werkzeug"], "zweite_person": false,
        });
        if let (Some(o), Some(x)) = (a.as_object_mut(), extra.as_object()) {
            o.extend(x.clone());
        }
        zeile(&a)
    }

    fn pseudonym_antwort(p: &str) -> Vec<u8> {
        zeile(&json!({"ok": true, "ergebnis": "pseudonym", "pseudonym": p}))
    }

    // ---- each operation once good ----

    #[test]
    fn pseudonym_gut() {
        let a = Attrappe::starten(|_| pseudonym_antwort(PERSON));
        assert_eq!(client(&a).pseudonym("anna"), Ok(PERSON.to_owned()));
        assert_eq!(
            a.rahmen(),
            vec![json!({"vorgang": "person.pseudonym", "eingabe": {"kennung": "anna"}})]
        );
    }

    #[test]
    fn anfragen_ohne_freigabe_gut_mit_nachweis_ueber_die_herausforderung() {
        let a =
            Attrappe::starten(|r| anfragen_antwort(r, "ohne_freigabe", &json!(PERSON), &json!({})));
        let geber = Geber::default();
        let c = Stellenkanal::neu(&a.kanal(), a.uid()).mit_nachweis(Box::new(geber.clone()));
        let uhr = || {
            i64::try_from(
                std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .expect("clock")
                    .as_millis(),
            )
            .expect("ms")
        };
        let vorher = uhr();
        assert_eq!(
            c.anfragen(PERSON, "brain_senken", &argumente()),
            Ok(Stellenantwort::OhneFreigabe {
                entscheidend: PERSON.to_owned()
            })
        );
        let nachher = uhr();
        let r = a.rahmen();
        assert_eq!(r.len(), 1);
        assert_eq!(r[0]["vorgang"], "mcp.anfragen");
        let e = r[0]["eingabe"].as_object().expect("input");
        let mut felder: Vec<&str> = e.keys().map(String::as_str).collect();
        felder.sort_unstable();
        assert_eq!(
            felder,
            [
                "argumente",
                "bis_ms",
                "frist_ms",
                "nachweis",
                "nonce",
                "person",
                "server",
                "sitzung",
                "vorschau",
                "werkzeug"
            ]
        );
        assert_eq!(e["server"], "brain");
        assert_eq!(e["werkzeug"], "brain_senken");
        assert_eq!(e["argumente"], argumente());
        assert_eq!(e["sitzung"], Value::Null);
        assert_eq!(e["person"], PERSON);
        assert_eq!(e["frist_ms"], 3_600_000);
        let nonce = e["nonce"].as_str().expect("nonce");
        assert!(
            nonce.len() == 32
                && nonce
                    .bytes()
                    .all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase()),
            "nonce of 32 lower hex digits"
        );
        // `bis_ms` is one window from the time of the call (addendum 17.12.2026)
        let bis = e["bis_ms"].as_i64().expect("bis_ms");
        assert!(
            (vorher + 60_000..=nachher + 60_000).contains(&bis),
            "{vorher} {bis} {nachher}"
        );
        // the proof is over exactly the challenge of version 2, section 5 (addendum 17.12.2026), for this person
        let erwartet = formate::kette::kanonisch(&json!({
            "art": "mcp.handeln", "bis_ms": bis, "digest": digest_von(&r[0]), "frist_ms": 3_600_000, "nonce": nonce,
            "sitzung": null, "vorschau_sha256": null, "zweite_person": false,
        }))
        .expect("canonical");
        let gefragt = geber.0.lock().expect("lock").clone();
        assert_eq!(gefragt, vec![(PERSON.to_owned(), erwartet.into_bytes())]);
        assert_eq!(e["nachweis"], format!("h1:{PERSON}:{}", "a".repeat(64)));
    }

    #[test]
    fn anfragen_offen_stand_und_einloesen_gut() {
        let a = Attrappe::starten(|r| match r["vorgang"].as_str() {
            Some("mcp.anfragen") => {
                anfragen_antwort(r, "offen", &Value::Null, &json!({"frist_bis_ms": 1}))
            }
            Some("mcp.stand") => zeile(&json!({
                "ok": true, "ergebnis": "stand", "anfrage": r["eingabe"]["anfrage"], "zustand": "erteilt",
                "frist_bis_ms": 2, "entscheidend": ZWEITE, "mitentscheidend": null, "werkzeug": "brain_senken",
                "zweite_person": true,
            })),
            _ => zeile(&json!({
                "ok": true, "ergebnis": "eingeloest", "anfrage": r["eingabe"]["anfrage"], "digest": digest_von(r),
                "entscheidend": ZWEITE, "mitentscheidend": null, "werkzeug": r["eingabe"]["werkzeug"],
                "zweite_person": true,
            })),
        });
        let c = client(&a);
        assert_eq!(
            c.anfragen(PERSON, "brain_senken", &argumente()),
            Ok(Stellenantwort::Offen {
                kennung: ANFRAGE.to_owned()
            })
        );
        assert_eq!(c.stand(ANFRAGE), Ok(Freigabestand::Erteilt));
        let (antwort, entscheidend) = c.einloesen(ANFRAGE).expect("redeemed");
        assert_eq!(entscheidend, ZWEITE);
        assert_eq!(antwort["zweite_person"], true);
        assert_eq!(antwort["werkzeug"], "brain_senken");
        let r = a.rahmen();
        assert_eq!(
            r[1],
            json!({"vorgang": "mcp.stand", "eingabe": {"anfrage": ANFRAGE}})
        );
        assert_eq!(
            r[2],
            json!({"vorgang": "mcp.einloesen", "eingabe": {
                "anfrage": ANFRAGE, "server": "brain", "werkzeug": "brain_senken", "argumente": argumente(),
            }})
        );
        // spent: a second redemption asks the point no more
        assert_eq!(c.einloesen(ANFRAGE), Err(Fehlercode::NichtGefunden));
        assert_eq!(a.rahmen().len(), 3);
    }

    #[test]
    fn stand_kennt_jeden_zustand() {
        for (zustand, erwartet) in [
            ("offen", Ok(Freigabestand::Offen)),
            ("erste_freigabe", Ok(Freigabestand::Offen)),
            ("abgelehnt", Ok(Freigabestand::Abgelehnt)),
            ("abgelaufen", Ok(Freigabestand::Abgelaufen)),
            ("eingeloest", Err(Fehlercode::NichtGefunden)),
            ("vielleicht", Err(Fehlercode::StelleStumm)),
        ] {
            let a = Attrappe::starten(move |r| {
                zeile(
                    &json!({"ok": true, "ergebnis": "stand", "anfrage": r["eingabe"]["anfrage"], "zustand": zustand}),
                )
            });
            assert_eq!(client(&a).stand(ANFRAGE), erwartet, "{zustand}");
        }
        let a = Attrappe::starten(|_| {
            zeile(
                &json!({"ok": false, "code": "stelle.anfrage_unbekannt", "grund": "Anfrage unbekannt"}),
            )
        });
        assert_eq!(client(&a).stand(ANFRAGE), Err(Fehlercode::NichtGefunden));
        // a key outside its form never reaches the point
        assert_eq!(client(&a).stand("mf-1-01"), Err(Fehlercode::NichtGefunden));
        assert_eq!(a.rahmen().len(), 1);
    }

    #[test]
    fn eine_ablehnung_der_stelle_ist_keine_freigabe() {
        let a = Attrappe::starten(|_| {
            zeile(
                &json!({"ok": false, "code": "stelle.nachweis_ungueltig", "grund": "Nachweis ungueltig"}),
            )
        });
        assert_eq!(
            client(&a).anfragen(PERSON, "brain_senken", &argumente()),
            Ok(Stellenantwort::Abgelehnt(
                "stelle.nachweis_ungueltig".to_owned()
            ))
        );
        let b = Attrappe::starten(|_| {
            zeile(
                &json!({"ok": false, "code": "stelle.protokoll_fehler", "grund": "Protokoll nicht schreibbar"}),
            )
        });
        assert_eq!(
            client(&b).anfragen(PERSON, "brain_senken", &argumente()),
            Err(Fehlercode::StelleStumm)
        );
        assert_eq!(client(&b).pseudonym("anna"), Err(Fehlercode::StelleStumm));
    }

    // ---- each kind of failure silent ----

    #[test]
    fn ohne_verbindung_stumm() {
        let o = Ordner::neu();
        let c = Stellenkanal::neu(&o.kanal(), o.uid()).mit_nachweis(Box::new(Geber::default()));
        assert_eq!(c.pseudonym("anna"), Err(Fehlercode::StelleStumm));
        assert_eq!(
            c.anfragen(PERSON, "brain_senken", &argumente()),
            Err(Fehlercode::StelleStumm)
        );
        assert_eq!(c.stand(ANFRAGE), Err(Fehlercode::StelleStumm));
        // no folder at all
        let c = Stellenkanal::neu(&o.0.join("fehlt").join(format!("{KANAL}.sock")), o.uid());
        assert_eq!(c.pseudonym("anna"), Err(Fehlercode::StelleStumm));
    }

    #[test]
    fn ein_anderer_kanal_ist_stumm() {
        let a = Attrappe::starten(|_| pseudonym_antwort(PERSON));
        for pfad in [
            a.ordner.0.join("stelle-kern.sock"),
            PathBuf::from(format!("{KANAL}.sock")),
        ] {
            assert_eq!(
                Stellenkanal::neu(&pfad, a.uid()).pseudonym("anna"),
                Err(Fehlercode::StelleStumm)
            );
        }
        assert_eq!(a.rahmen(), Vec::<Value>::new(), "no frame went out");
    }

    #[test]
    fn ohne_nachweis_fragt_der_client_nicht() {
        let a =
            Attrappe::starten(|r| anfragen_antwort(r, "ohne_freigabe", &json!(PERSON), &json!({})));
        let c = Stellenkanal::neu(&a.kanal(), a.uid());
        assert_eq!(
            c.anfragen(PERSON, "brain_senken", &argumente()),
            Err(Fehlercode::StelleStumm)
        );
        assert_eq!(a.rahmen(), Vec::<Value>::new());
    }

    #[test]
    fn frist_abgelaufen_stumm() {
        let a = Attrappe::starten(|_| {
            std::thread::sleep(Duration::from_secs(30));
            pseudonym_antwort(PERSON)
        });
        let c = client(&a).mit_aufruf(Duration::from_secs(1));
        let (tx, rx) = mpsc::channel();
        std::thread::spawn(move || {
            let _ = tx.send(c.pseudonym("anna"));
        });
        let ergebnis = rx
            .recv_timeout(Duration::from_secs(8))
            .expect("the call ends within its time limit");
        assert_eq!(ergebnis, Err(Fehlercode::StelleStumm));
    }

    #[test]
    fn rahmen_zu_gross_geht_nicht_hinaus() {
        let a =
            Attrappe::starten(|r| anfragen_antwort(r, "ohne_freigabe", &json!(PERSON), &json!({})));
        let gross = json!({"inhalt": "a".repeat(RAHMEN_MAX)});
        assert_eq!(
            client(&a).anfragen(PERSON, "brain_senken", &gross),
            Err(Fehlercode::StelleStumm)
        );
        assert_eq!(a.rahmen(), Vec::<Value>::new(), "the frame did not go out");
    }

    /// An answer of `mcp.anfragen` that passes every other check, with exactly `laenge` bytes before its LF.
    fn antwort_der_laenge(r: &Value, laenge: usize) -> Vec<u8> {
        let kern = anfragen_antwort(r, "ohne_freigabe", &json!(PERSON), &json!({"x": ""}));
        let auffuellen = laenge + 1 - kern.len();
        anfragen_antwort(
            r,
            "ohne_freigabe",
            &json!(PERSON),
            &json!({"x": "a".repeat(auffuellen)}),
        )
    }

    #[test]
    fn antwort_zu_gross_stumm() {
        let a = Attrappe::starten(|r| antwort_der_laenge(r, RAHMEN_MAX + 1));
        assert_eq!(
            client(&a).anfragen(PERSON, "brain_senken", &argumente()),
            Err(Fehlercode::StelleStumm)
        );
        // the limit itself still passes
        let a = Attrappe::starten(|r| antwort_der_laenge(r, RAHMEN_MAX));
        assert!(matches!(
            client(&a).anfragen(PERSON, "brain_senken", &argumente()),
            Ok(Stellenantwort::OhneFreigabe { .. })
        ));
    }

    #[test]
    fn ungueltiges_json_stumm() {
        let gut = format!("{{\"ergebnis\":\"pseudonym\",\"ok\":true,\"pseudonym\":\"{PERSON}\"}}");
        let falsch = [
            b"{nope\n".to_vec(),
            b"\n".to_vec(),
            // not in RFC 8785: a space, another order of the keys, a key twice, text after the object
            format!("{{\"ergebnis\":\"pseudonym\", \"ok\":true,\"pseudonym\":\"{PERSON}\"}}\n").into_bytes(),
            format!("{{\"ok\":true,\"ergebnis\":\"pseudonym\",\"pseudonym\":\"{PERSON}\"}}\n").into_bytes(),
            format!("{{\"ergebnis\":\"pseudonym\",\"ok\":true,\"pseudonym\":\"ps_0\",\"pseudonym\":\"{PERSON}\"}}\n")
                .into_bytes(),
            format!("{gut} \n").into_bytes(),
            // no LF: the connection ends before the line
            gut.clone().into_bytes(),
        ];
        for antwort in falsch {
            let text = String::from_utf8_lossy(&antwort).into_owned();
            let a = Attrappe::starten(move |_| antwort.clone());
            assert_eq!(
                client(&a).pseudonym("anna"),
                Err(Fehlercode::StelleStumm),
                "{text}"
            );
        }
        let a = Attrappe::starten(move |_| format!("{gut}\n").into_bytes());
        assert_eq!(
            client(&a).pseudonym("anna"),
            Ok(PERSON.to_owned()),
            "the good line passes"
        );
    }

    #[test]
    fn unbekanntes_ergebnis_stumm() {
        for ergebnis in ["lesend", "vielleicht", "eingeloest"] {
            let a = Attrappe::starten(move |r| {
                anfragen_antwort(r, ergebnis, &json!(PERSON), &json!({}))
            });
            assert_eq!(
                client(&a).anfragen(PERSON, "brain_senken", &argumente()),
                Err(Fehlercode::StelleStumm),
                "{ergebnis}"
            );
        }
        let a = Attrappe::starten(|_| {
            zeile(&json!({"ok": true, "ergebnis": "neu", "pseudonym": PERSON}))
        });
        assert_eq!(client(&a).pseudonym("anna"), Err(Fehlercode::StelleStumm));
        // `ok` must be true
        let a = Attrappe::starten(|_| {
            zeile(&json!({"ok": "ja", "ergebnis": "pseudonym", "pseudonym": PERSON}))
        });
        assert_eq!(client(&a).pseudonym("anna"), Err(Fehlercode::StelleStumm));
    }

    #[test]
    fn pseudonym_ausserhalb_der_form_stumm() {
        for p in [
            "ps_0000000000000000000000000000000",
            "ps_000000000000000000000000000000000",
            "ps_00000000000000000000000000000A01",
            "px_00000000000000000000000000000a01",
            "",
        ] {
            let a = Attrappe::starten(move |_| pseudonym_antwort(p));
            assert_eq!(
                client(&a).pseudonym("anna"),
                Err(Fehlercode::StelleStumm),
                "{p}"
            );
        }
        // the answer carries only the pseudonym
        let a = Attrappe::starten(|_| {
            zeile(&json!({"ok": true, "ergebnis": "pseudonym", "pseudonym": PERSON, "neu": true}))
        });
        assert_eq!(client(&a).pseudonym("anna"), Err(Fehlercode::StelleStumm));
        // the deciding person of `ohne_freigabe` in its form, and the person herself
        for e in [json!("ps_x"), json!(null), json!(ZWEITE)] {
            let a =
                Attrappe::starten(move |r| anfragen_antwort(r, "ohne_freigabe", &e, &json!({})));
            assert_eq!(
                client(&a).anfragen(PERSON, "brain_senken", &argumente()),
                Err(Fehlercode::StelleStumm)
            );
        }
        // the redeeming answer names a deciding person in its form
        let a = Attrappe::starten(|r| match r["vorgang"].as_str() {
            Some("mcp.anfragen") => anfragen_antwort(r, "offen", &Value::Null, &json!({})),
            _ => zeile(&json!({
                "ok": true, "ergebnis": "eingeloest", "anfrage": ANFRAGE, "digest": digest_von(r),
                "entscheidend": "ps_B01", "mitentscheidend": null, "werkzeug": "brain_senken", "zweite_person": true,
            })),
        });
        let c = client(&a);
        assert!(c.anfragen(PERSON, "brain_senken", &argumente()).is_ok());
        assert_eq!(c.einloesen(ANFRAGE), Err(Fehlercode::StelleStumm));
    }

    #[test]
    fn antwort_zu_einer_anderen_kennung_stumm() {
        // `mcp.stand` for another request
        let a = Attrappe::starten(|_| {
            zeile(
                &json!({"ok": true, "ergebnis": "stand", "anfrage": "mf-1795179540000-2", "zustand": "erteilt"}),
            )
        });
        assert_eq!(client(&a).stand(ANFRAGE), Err(Fehlercode::StelleStumm));
        // `mcp.anfragen` with the digest of another call, with another tool, with a key outside its form
        for (feld, wert) in [
            ("digest", json!("0".repeat(64))),
            ("werkzeug", json!("brain_schreiben")),
            ("anfrage", json!("mf-1-0")),
        ] {
            let mut extra = serde_json::Map::new();
            extra.insert(feld.to_owned(), wert);
            let extra = Value::Object(extra);
            let a = Attrappe::starten(move |r| {
                anfragen_antwort(r, "ohne_freigabe", &json!(PERSON), &extra)
            });
            assert_eq!(
                client(&a).anfragen(PERSON, "brain_senken", &argumente()),
                Err(Fehlercode::StelleStumm),
                "{feld}"
            );
        }
        // `mcp.einloesen` for another request or another call
        for (feld, wert) in [
            ("anfrage", json!("mf-1795179540000-2")),
            ("digest", json!("0".repeat(64))),
        ] {
            let a = Attrappe::starten(move |r| {
                if r["vorgang"] == "mcp.anfragen" {
                    return anfragen_antwort(r, "offen", &Value::Null, &json!({}));
                }
                let mut v = json!({
                    "ok": true, "ergebnis": "eingeloest", "anfrage": ANFRAGE, "digest": digest_von(r),
                    "entscheidend": ZWEITE, "mitentscheidend": null, "werkzeug": "brain_senken",
                    "zweite_person": true,
                });
                v[feld] = wert.clone();
                zeile(&v)
            });
            let c = client(&a);
            assert!(c.anfragen(PERSON, "brain_senken", &argumente()).is_ok());
            assert_eq!(c.einloesen(ANFRAGE), Err(Fehlercode::StelleStumm), "{feld}");
        }
        // a request this client never asked is not redeemed
        let a = Attrappe::starten(|_| pseudonym_antwort(PERSON));
        assert_eq!(
            client(&a).einloesen(ANFRAGE),
            Err(Fehlercode::NichtGefunden)
        );
        assert_eq!(a.rahmen(), Vec::<Value>::new());
    }

    // ---- the real shell of the point ----

    /// The settings of the point (contract 2), invented.
    fn einstellungen() -> String {
        json!({
            "fassung": 2, "klassen": ["oeffentlich", "intern", "kundendaten"], "vorgabestufe": "kundendaten",
            "routen": [{"schluessel": "cloud-beispiel", "art": "cloud", "klasse": "intern", "netzziele": []}],
            "kunden": [], "kundendaten_an_cloud": {"vorgabe": "nie", "freigaben": []},
            "mcp": {"tickets": {"lesen": ["get"], "schreiben": ["update"], "freigabe": true, "frist_ms": 60000, "einloesefrist_ms": 30000},
                    "brain": {"lesen": ["brain_suche"], "schreiben": ["brain_schreiben", "brain_senken"], "freigabe": true,
                              "frist_ms": 60000, "einloesefrist_ms": 30000}}
        })
        .to_string()
    }

    fn datei(p: &Path, b: &[u8]) {
        std::fs::write(p, b).expect("file");
        std::fs::set_permissions(p, std::fs::Permissions::from_mode(0o600)).expect("chmod");
    }

    /// Starts the real shell of the point over `ordner`: the own account is `brain_mensch` alone. Gives the channel and the
    /// own uid.
    fn echte_huelle(ordner: &Ordner) -> (PathBuf, u32) {
        use stelle::huelle::{
            Konfig, annehmen_schleife, kanaele_anlegen, laden_aus, personen, schleife,
        };
        for d in ["k", "pb", "pr"] {
            std::fs::create_dir_all(ordner.0.join(d)).expect("dir");
            std::fs::set_permissions(ordner.0.join(d), std::fs::Permissions::from_mode(0o700))
                .expect("chmod");
        }
        datei(
            &ordner.0.join("einstellungen.json"),
            einstellungen().as_bytes(),
        );
        datei(&ordner.0.join("h1.key"), &[1u8; 32]);
        // the own key of `brain_mensch` (contract 6, section 14.1, point 3b), never the key of the bridge
        datei(&ordner.0.join("h1-bm.key"), &[3u8; 32]);
        let ich = std::fs::metadata(&ordner.0).expect("meta").uid();
        // the own account is `brain_mensch` alone; the three other kinds belong to another account
        let fremd = || {
            vec![Erlaubnis::Unix {
                uid: ich + 1,
                gid: None,
            }]
        };
        let konfig = Konfig {
            ordner: ordner.0.join("k"),
            erlaubt: [fremd(), fremd(), fremd()],
            brain_mensch: Some(vec![Erlaubnis::Unix {
                uid: ich,
                gid: None,
            }]),
            brain_mensch_ort: None,
            konsole: None,
            konsole_ort: None,
            schluessel_h1_bm: Some(ordner.0.join("h1-bm.key")),
            schluessel_schein: None,
            einstellungen: ordner.0.join("einstellungen.json"),
            schluessel_h1: ordner.0.join("h1.key"),
            protokoll: ordner.0.join("pr"),
            personenbezug: ordner.0.join("pb"),
            vorgabe: ordner.0.join("fehlt.json"),
            firmenvorgabe: None,
        };
        let punkt = laden_aus(&konfig, false, personen::zufall_des_systems(), None).expect("load");
        let (tx, rx) = mpsc::channel();
        for (art, s) in kanaele_anlegen(&konfig).expect("channels") {
            let s = Arc::new(s);
            let tx = tx.clone();
            std::thread::spawn(move || annehmen_schleife(&s, art, &tx));
        }
        drop(tx);
        std::thread::spawn(move || schleife(punkt, &rx));

        (konfig.ordner.join(format!("{KANAL}.sock")), ich)
    }

    #[test]
    fn die_echte_huelle_gibt_ein_pseudonym_ueber_brain_mensch() {
        let ordner = Ordner::neu();
        let (kanal, ich) = echte_huelle(&ordner);
        let client = Stellenkanal::neu(&kanal, ich);
        let erstes = client.pseudonym("anna").expect("pseudonym");
        assert!(crate::rechte::pseudonym_form(&erstes));
        assert_eq!(
            client.pseudonym("anna"),
            Ok(erstes.clone()),
            "the same key, the same pseudonym"
        );
        let zweites = client.pseudonym("ben").expect("pseudonym");
        assert_ne!(erstes, zweites);
        // a key the point refuses (capital letters) gives no pseudonym
        assert_eq!(client.pseudonym("Anna"), Err(Fehlercode::StelleStumm));
        // the store holds the key of this way under `bm-` (addendum `fassung2/pseudonym`, section 3)
        let zuordnung = std::fs::read_to_string(ordner.0.join("pb/zuordnung.json")).expect("store");
        assert!(zuordnung.contains("\"bm-anna\""));
        // a request the point does not know: not found (`stelle.anfrage_unbekannt`), not silent
        assert_eq!(client.stand(ANFRAGE), Err(Fehlercode::NichtGefunden));

        // `mcp.anfragen` with the proof of `braind` from its own key file (a copy of `schluessel_h1_bm` of the point)
        let mit = |datei: &Path| {
            let geber = super::super::SchluesselH1::laden(datei).expect("key");
            Stellenkanal::neu(&kanal, ich)
                .mit_nachweis(Box::new(geber))
                .mit_frist_ms(60_000)
        };
        datei(&ordner.0.join("braind-h1.key"), &[3u8; 32]);
        let person = erstes.clone();
        assert_eq!(
            mit(&ordner.0.join("braind-h1.key")).anfragen(&person, "brain_senken", &argumente()),
            Ok(Stellenantwort::OhneFreigabe {
                entscheidend: person.clone()
            }),
            "the human lowers herself, without a release"
        );
        // counter-check: the key of the bridge (`schluessel_h1`) gives a proof the point refuses at `brain_mensch`
        datei(&ordner.0.join("anders.key"), &[1u8; 32]);
        assert_eq!(
            mit(&ordner.0.join("anders.key")).anfragen(&person, "brain_senken", &argumente()),
            Ok(Stellenantwort::Abgelehnt(
                "stelle.nachweis_ungueltig".to_owned()
            ))
        );
        // a reading tool gives `lesend` at the point, which is no answer for a write: silent
        assert_eq!(
            mit(&ordner.0.join("braind-h1.key")).anfragen(&person, "brain_suche", &argumente()),
            Err(Fehlercode::StelleStumm)
        );
        // the expected uid comes from the configuration: another uid is silent even when the folder is the own
        assert_eq!(
            Stellenkanal::neu(&kanal, ich + 1).pseudonym("anna"),
            Err(Fehlercode::StelleStumm)
        );
        // the line of the lowering names the human as `entscheidend` and no session
        let kette = std::fs::read_dir(ordner.0.join("pr"))
            .expect("chain")
            .filter_map(Result::ok)
            .filter_map(|e| std::fs::read_to_string(e.path()).ok())
            .collect::<String>();
        assert!(
            kette.contains(&format!(
                "\"entscheidend\":\"{person}\",\"ergebnis\":\"ohne_freigabe\""
            )),
            "{kette}"
        );
        assert!(kette.contains("\"sitzung\":null"), "{kette}");
    }

    /// The uid of the point comes from the configuration (`stelle.uid`): a folder of another owner is silent, and no frame
    /// goes out, even when the server would answer.
    #[test]
    fn ein_ordner_eines_anderen_kontos_ist_stumm() {
        let a = Attrappe::starten(|_| pseudonym_antwort(PERSON));
        let c = Stellenkanal::neu(&a.kanal(), a.uid() + 1);
        assert_eq!(c.pseudonym("anna"), Err(Fehlercode::StelleStumm));
        assert_eq!(a.rahmen(), Vec::<Value>::new(), "no frame went out");
        // counter-check: the right uid reaches the same server
        assert_eq!(
            Stellenkanal::neu(&a.kanal(), a.uid()).pseudonym("anna"),
            Ok(PERSON.to_owned())
        );
    }

    /// The folder of the channel counts only as the folder of the point when its owner is the uid of the configuration.
    #[test]
    fn der_ordner_muss_dem_konto_aus_der_konfiguration_gehoeren() {
        let o = Ordner::neu();
        assert_eq!(
            super::super::ordner_der_stelle(&o.kanal(), o.uid()),
            Some(o.0.clone())
        );
        assert_eq!(
            super::super::ordner_der_stelle(&o.kanal(), o.uid() + 1),
            None
        );
        // a link to the folder is no folder (`lstat`)
        let link = o.0.with_extension("link");
        std::os::unix::fs::symlink(&o.0, &link).expect("link");
        assert_eq!(
            super::super::ordner_der_stelle(&link.join(format!("{KANAL}.sock")), o.uid()),
            None
        );
        let _ = std::fs::remove_file(&link);
    }

    /// The key file of `braind`: read only as the point reads its own (a plain file of the own uid, exactly 0600, no link,
    /// 32 bytes); every other file gives no giver. The proof is the one of `stelle::nachweis_h1`, and `PrueferH1` with the
    /// same key accepts it.
    #[test]
    fn die_schluesseldatei_wird_wie_die_der_stelle_geprueft() {
        use stelle::Nachweispruefer;
        let o = Ordner::neu();
        let pfad = o.0.join("h1.key");
        datei(&pfad, &[7u8; 32]);
        let g = super::super::SchluesselH1::laden(&pfad).expect("key");
        assert_eq!(format!("{g:?}"), "SchluesselH1(<verdeckt>)");
        let h = br#"{"art":"mcp.handeln"}"#;
        let n = g.nachweis(PERSON, h).expect("proof");
        assert_eq!(n, stelle::nachweis_h1(&[7u8; 32], PERSON, h));
        let pruefer = stelle::PrueferH1::neu([7u8; 32]);
        assert_eq!(pruefer.pruefe(h, &n), Ok(PERSON.to_owned()));
        assert_eq!(g.nachweis("anna", h), None, "only a pseudonym");
        for modus in [0o640, 0o400, 0o644, 0o700] {
            std::fs::set_permissions(&pfad, std::fs::Permissions::from_mode(modus)).expect("chmod");
            assert!(
                super::super::SchluesselH1::laden(&pfad).is_none(),
                "{modus:o}"
            );
        }
        std::fs::set_permissions(&pfad, std::fs::Permissions::from_mode(0o600)).expect("chmod");
        let link = o.0.join("link.key");
        std::os::unix::fs::symlink(&pfad, &link).expect("link");
        assert!(super::super::SchluesselH1::laden(&link).is_none(), "link");
        for laenge in [31, 33, 64] {
            datei(&o.0.join("lang.key"), &vec![7u8; laenge]);
            assert!(
                super::super::SchluesselH1::laden(&o.0.join("lang.key")).is_none(),
                "{laenge}"
            );
        }
        assert!(super::super::SchluesselH1::laden(&o.0.join("fehlt.key")).is_none());
    }

    /// `frist_ms` of the server `brain` in the settings.
    #[test]
    fn die_frist_kommt_vom_server_brain() {
        assert_eq!(
            super::super::frist_ms_aus(einstellungen().as_bytes()),
            Some(60_000)
        );
        let ohne = einstellungen().replace("\"brain\"", "\"anders\"");
        assert_eq!(super::super::frist_ms_aus(ohne.as_bytes()), None);
        assert_eq!(super::super::frist_ms_aus(b"{"), None);
    }
}

/// Outside of Unix there is no channel of this kind: every call is silent.
#[cfg(not(unix))]
#[test]
fn ohne_unix_ist_jeder_aufruf_stumm() {
    use super::Stellenkanal;
    use crate::Fehlercode;
    use crate::schreiben::Stelle;
    let client = Stellenkanal::neu(
        std::path::Path::new("/run/stelle/stelle-brain-mensch.sock"),
        0,
    );
    assert_eq!(client.pseudonym("anna"), Err(Fehlercode::StelleStumm));
    assert_eq!(client.stand("mf-1-1"), Err(Fehlercode::StelleStumm));
    assert_eq!(client.einloesen("mf-1-1"), Err(Fehlercode::NichtGefunden));
    assert_eq!(
        client.anfragen(
            "ps_00000000000000000000000000000a01",
            "brain_senken",
            &serde_json::json!({})
        ),
        Err(Fehlercode::StelleStumm)
    );
}
