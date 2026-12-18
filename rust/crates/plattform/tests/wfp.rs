//! The cases of the pure decisions of the filter engine ([`plattform::wfp`]; contract `windows-einschluss`, addendum
//! "Netzgrenze je AppContainer-SID (Schritt N1)"). Every case runs on every system: the Win32 calls stand behind the trait
//! [`Engine`], and a dummy ([`Probe`]) plays them, with its own transaction, its own objects and scripted return codes.
//!
//! What the cases hold: the object list per SID, complete and without a double; the block pair only as a pair; the idempotence
//! of a second call; a failed transaction that leaves nothing; an unknown Win32 code that becomes `dienst.intern`; the
//! provider and the address condition of every planned object, and exactly one block per layer (addendum 2 of 04.12.2026).

use std::time::Duration;

use plattform::Code;
use plattform::wfp::{
    self, Aktion, Angelegt, Bedingung, Bestand, Engine, Familie, Fehler, Filter, Form, Gefunden,
    Kennung, Lebensdauer, Objekt, Schritt, Vergleich, Wert,
};
use winsys::Sid;

/// The `AppContainer` SID of a project, and the one of another project.
const PROJEKT: &str = "S-1-15-2-1-2-3-4-5-6-7";
const ANDERES: &str = "S-1-15-2-9-9-9-9-9-9-9";

fn sid(text: &str) -> Sid {
    Sid::aus_text(text).expect("form of the SID")
}

/// The objects of the engine in the dummy: the provider, the sublayer and the filters of the own sublayer.
#[derive(Clone, Default, PartialEq, Eq, Debug)]
struct Welt {
    provider: bool,
    sublayer: bool,
    filter: Vec<Gefunden>,
}

/// The dummy of the filter engine: a transaction that holds a working copy, a trace of every step and a return code per step,
/// consumed when the step comes.
struct Probe {
    fest: Welt,
    txn: Option<Welt>,
    spur: Vec<String>,
    fehler: Vec<(String, u32)>,
    /// Whether the dummy plays handle A (the lasting session) or handle B (the dynamic one).
    dauerhaft: bool,
    /// Steps that answer green and change nothing: the engine swallows the call. Only so does a read back see a half pair
    /// although every call was green.
    verschluckt: Vec<String>,
    zaehler: u8,
}

impl Probe {
    fn neu() -> Self {
        Self {
            fest: Welt::default(),
            txn: None,
            spur: Vec::new(),
            fehler: Vec::new(),
            dauerhaft: true,
            verschluckt: Vec::new(),
            zaehler: 0,
        }
    }

    /// The dummy returns `code` at the step `schritt` (once).
    fn scheitert(mut self, schritt: &str, code: u32) -> Self {
        self.fehler.push((schritt.to_owned(), code));
        self
    }

    /// The world the reads see: the working copy of a running transaction, else the lasting one.
    fn sicht(&self) -> &Welt {
        self.txn.as_ref().unwrap_or(&self.fest)
    }

    fn schreiben(&mut self) -> &mut Welt {
        self.txn.as_mut().expect("a write outside a transaction")
    }

    fn rc(&mut self, schritt: &str) -> Result<(), u32> {
        self.spur.push(schritt.to_owned());
        if let Some(i) = self.fehler.iter().position(|(s, _)| s == schritt) {
            let (_, code) = self.fehler.remove(i);
            return Err(code);
        }
        Ok(())
    }

    fn spur(&self) -> Vec<&str> {
        self.spur.iter().map(String::as_str).collect()
    }
}

/// The key of the step of one filter, the same text the trace holds.
fn filterschritt(f: &Filter) -> String {
    format!("anlegen:{:?}:{:?}", f.aktion, f.familie)
}

impl Engine for Probe {
    fn transaktion_beginnen(&mut self) -> Result<(), u32> {
        self.rc("beginn")?;
        self.txn = Some(self.fest.clone());
        Ok(())
    }

    fn transaktion_abbrechen(&mut self) {
        self.spur.push("abbrechen".to_owned());
        self.txn = None;
    }

    fn transaktion_abschliessen(&mut self) -> Result<(), u32> {
        self.rc("abschliessen")?;
        if let Some(w) = self.txn.take() {
            self.fest = w;
        }
        Ok(())
    }

    fn provider_da(&mut self) -> Result<bool, u32> {
        self.rc("provider_da")?;
        Ok(self.sicht().provider)
    }

    fn sublayer_da(&mut self) -> Result<bool, u32> {
        self.rc("sublayer_da")?;
        Ok(self.sicht().sublayer)
    }

    fn filter_im_sublayer(&mut self) -> Result<Vec<Gefunden>, u32> {
        self.rc("lesen")?;
        Ok(self.sicht().filter.clone())
    }

    fn provider_anlegen(&mut self) -> Result<(), u32> {
        self.rc("provider")?;
        self.schreiben().provider = true;
        Ok(())
    }

    fn sublayer_anlegen(&mut self) -> Result<(), u32> {
        self.rc("sublayer")?;
        self.schreiben().sublayer = true;
        Ok(())
    }

    fn filter_anlegen(&mut self, filter: &Filter, schluessel: Kennung) -> Result<(), u32> {
        let schritt = filterschritt(filter);
        self.rc(&schritt)?;
        if self.verschluckt.contains(&schritt) {
            return Ok(());
        }
        let paket = filter.bedingungen.iter().find_map(|b| match &b.wert {
            Wert::Paket(s) => Some(s.clone()),
            _ => None,
        });
        let gefunden = Gefunden {
            schluessel,
            sublayer: wfp::SUBLAYER,
            schicht: filter.schicht(),
            aktion: filter.aktion,
            provider: Some(filter.provider),
            lebensdauer: filter.lebensdauer,
            paket,
            form: wfp::form_von(filter.schicht(), &filter.bedingungen),
        };
        self.schreiben().filter.push(gefunden);
        Ok(())
    }

    fn filter_loeschen(&mut self, schluessel: Kennung) -> Result<(), u32> {
        let geplant = self
            .fehler
            .iter()
            .position(|(s, _)| s == "loeschen")
            .map(|i| self.fehler.remove(i).1);
        self.spur.push("loeschen".to_owned());
        if geplant.is_none() && self.verschluckt.iter().any(|s| s == "loeschen") {
            return Ok(());
        }
        if let Some(code) = geplant {
            // a code of a missing filter means that another one was faster: the filter is gone, and the engine says so
            if !wfp::fehlt_schon(code) {
                return Err(code);
            }
        }
        let vorher = self.sicht().filter.len();
        self.schreiben()
            .filter
            .retain(|f| f.schluessel != schluessel);
        let weg = self.sicht().filter.len() < vorher;
        match geplant {
            Some(code) => Err(code),
            None if weg => Ok(()),
            None => Err(wfp::FWP_E_FILTER_NOT_FOUND),
        }
    }

    fn schluessel(&mut self) -> Option<Kennung> {
        self.zaehler += 1;
        Some(Kennung::aus_bytes([self.zaehler; 16]))
    }

    fn dauerhaft(&self) -> bool {
        self.dauerhaft
    }
}

/// A filter of the own sublayer, with and without a package condition. It carries the provider and the lasting flag of this
/// service, so a case shows a single deviation by naming the one field it changes.
fn fremd(nummer: u8, paket: Option<Sid>) -> Gefunden {
    Gefunden {
        schluessel: Kennung::aus_bytes([0xf0 | nummer; 16]),
        sublayer: wfp::SUBLAYER,
        schicht: wfp::SCHICHT_V4,
        aktion: Aktion::Sperren,
        provider: Some(wfp::PROVIDER),
        lebensdauer: Lebensdauer::Dauerhaft,
        paket,
        form: Some(Form::Flagge),
    }
}

/// The three fixed identifiers, the two layers and the four conditions stand with the digits of the contract (decisions E-1,
/// E-10 and E-15); the text form of a key reads them back.
#[test]
fn die_festen_kennungen_stehen_woertlich() {
    assert_eq!(wfp::PROVIDER.text(), "e3b7e26e-8845-4759-b12e-37818fcb6220");
    assert_eq!(wfp::SUBLAYER.text(), "bcfd7911-9d24-48a5-b60b-dbd6d098ef71");
    assert_eq!(
        wfp::SUBLAYER_HOERER.text(),
        "e98eae53-ef17-4f11-8c2f-1fb33f0d0ed1"
    );
    assert_eq!(
        wfp::SCHICHT_V4.text(),
        "c38d57d1-05a7-4c33-904f-7fbceee60e82"
    );
    assert_eq!(
        wfp::SCHICHT_V6.text(),
        "4a72393b-319f-44bc-84c3-ba54dcb3b6b4"
    );
    assert_eq!(
        wfp::BEDINGUNG_PAKET.text(),
        "71bc78fa-f17c-4997-a602-6abb261f351c"
    );
    assert_eq!(
        wfp::BEDINGUNG_FERNADRESSE.text(),
        "b235ae9a-1d64-49b8-a44c-5ff3d9095045"
    );
    assert_eq!(
        wfp::BEDINGUNG_FERNPORT.text(),
        "c35a604d-d22b-4e1a-91b4-68f674ee674b"
    );
    assert_eq!(
        wfp::BEDINGUNG_PROTOKOLL.text(),
        "3971ef2b-623e-4f9a-8cb1-6e79b806b9a7"
    );
    assert_eq!(
        wfp::BEDINGUNG_FLAGS.text(),
        "632ce23b-5167-435c-86d7-e903684aa80c"
    );
    assert_eq!(wfp::FLAG_LOOPBACK, 0x1);
    assert_eq!(Familie::V4.schicht(), wfp::SCHICHT_V4);
    assert_eq!(Familie::V6.schicht(), wfp::SCHICHT_V6);
    assert_eq!(Familie::BEIDE, [Familie::V4, Familie::V6]);
    let bytes = [
        0x71, 0xbc, 0x78, 0xfa, 0xf1, 0x7c, 0x49, 0x97, 0xa6, 0x02, 0x6a, 0xbb, 0x26, 0x1f, 0x35,
        0x1c,
    ];
    assert_eq!(Kennung::aus_bytes(bytes), wfp::BEDINGUNG_PAKET);
}

/// The weights, the limits and the times of the decisions E-3, E-6 and E-10.
#[test]
fn die_zahlen_der_entscheidungen() {
    assert_eq!(wfp::SUBLAYER_GEWICHT, 0x8000);
    assert_eq!(wfp::GEWICHT_SPERRE, 10);
    assert_eq!(wfp::GEWICHT_ERLAUBNIS, 1000);
    assert_eq!(wfp::FRIST_MS, 2000);
    assert_eq!(wfp::WIEDERHOLUNG, Duration::from_millis(200));
    assert_eq!(wfp::PROTOKOLL_TCP, 6);
    assert_eq!(wfp::PORTS_HOECHSTENS, 4);
    assert_eq!(wfp::LOOPBACK_V4_NETZ, 0x7f00_0000);
    assert_eq!(wfp::LOOPBACK_V4_MASKE, 0xff00_0000);
    assert_eq!(wfp::LOOPBACK_V4, 0x7f00_0001);
    assert_eq!(wfp::LOOPBACK_V6_PRAEFIX, 128);
    assert_eq!(
        wfp::LOOPBACK_V6,
        [0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1]
    );
}

/// The block pair of one SID: two filters, V4 before V6, each with the package condition and the loopback flag
/// (`FWPM_CONDITION_FLAGS`, all set, `FWP_CONDITION_FLAG_IS_LOOPBACK`; decision of 10.12.2026), action block, weight 10,
/// lasting. No other condition, and no address condition.
#[test]
fn das_sperrpaar_je_sid_ist_vollstaendig_und_ohne_doppel() {
    let p = sid(PROJEKT);
    let paar = wfp::sperrpaar(&p);
    assert_eq!(paar[0].familie, Familie::V4);
    assert_eq!(paar[1].familie, Familie::V6);
    for f in &paar {
        assert_eq!(f.aktion, Aktion::Sperren);
        assert_eq!(f.gewicht, wfp::GEWICHT_SPERRE);
        assert_eq!(f.lebensdauer, Lebensdauer::Dauerhaft);
        assert_eq!(f.bedingungen.len(), 2);
        assert_eq!(
            f.bedingungen[0],
            Bedingung {
                feld: wfp::BEDINGUNG_PAKET,
                wert: Wert::Paket(p.clone()),
            }
        );
        assert_eq!(
            f.bedingungen[1],
            Bedingung {
                feld: wfp::BEDINGUNG_FLAGS,
                wert: Wert::Flaggen(wfp::FLAG_LOOPBACK),
            }
        );
        assert_eq!(f.bedingungen[1].wert.vergleich(), Vergleich::FlaggenAlle);
        assert_eq!(f.bedingungen[0].wert.vergleich(), Vergleich::Gleich);
        assert!(
            f.bedingungen
                .iter()
                .all(|b| b.feld != wfp::BEDINGUNG_FERNADRESSE)
        );
        assert_eq!(
            wfp::form_von(f.schicht(), &f.bedingungen),
            Some(Form::Flagge)
        );
    }
    assert_eq!(paar[0].schicht(), wfp::SCHICHT_V4);
    assert_eq!(paar[1].schicht(), wfp::SCHICHT_V6);
    assert_ne!(paar[0].name, paar[1].name);
    assert_eq!(wfp::sperre(&p, Familie::V4), paar[0]);
    assert_eq!(wfp::sperre(&p, Familie::V6), paar[1]);
}

/// Every planned object of this service carries the provider `e3b7e26e-8845-4759-b12e-37818fcb6220`, and every block carries
/// the loopback flag (decision of the orchestrator, 04.12.2026, addendum 2; condition of 10.12.2026). The admin helper counts
/// a block in its stage 6 only when all six marks hold: the own sublayer, the connect layer of the family, this provider, the
/// action block, the flag persistent and the two conditions `ALE_PACKAGE_ID` on the SID and `FLAGS` all set on
/// `IS_LOOPBACK`. Misses one of them, the helper refuses every `SETZE`, and no project arises.
#[test]
fn die_geplanten_objekte_tragen_den_provider() {
    let p = sid(PROJEKT);
    assert_eq!(wfp::PROVIDER.text(), "e3b7e26e-8845-4759-b12e-37818fcb6220");
    let plan = wfp::plan_sperre(&Bestand::default(), &p);
    assert_eq!(plan.len(), 4);
    assert_eq!(plan[0], Objekt::Provider);
    assert_eq!(plan[1], Objekt::Sublayer);
    for (objekt, schicht) in [(&plan[2], wfp::SCHICHT_V4), (&plan[3], wfp::SCHICHT_V6)] {
        let Objekt::Filter(f) = objekt else {
            panic!("the plan holds a filter here");
        };
        assert_eq!(f.schicht(), schicht);
        assert_eq!(f.provider, wfp::PROVIDER);
        assert_eq!(f.aktion, Aktion::Sperren);
        assert_eq!(f.lebensdauer, Lebensdauer::Dauerhaft);
        assert_eq!(f.bedingungen[0].feld, wfp::BEDINGUNG_PAKET);
        assert_eq!(f.bedingungen[0].wert, Wert::Paket(p.clone()));
        assert_eq!(f.bedingungen[1].feld, wfp::BEDINGUNG_FLAGS);
        assert_eq!(f.bedingungen[1].wert, Wert::Flaggen(wfp::FLAG_LOOPBACK));
    }
    // the sublayer and every permission carry the same provider
    for f in wfp::erlaubnisse(&p, &[41001, 41002]).expect("two ports") {
        assert_eq!(f.provider, wfp::PROVIDER);
    }
}

/// Per layer there must be exactly one block of the SID: the helper counts the blocks and refuses `SETZE` when a layer holds
/// two (addendum 2). So the read back counts them, and a second block of one layer lets `projekt_neu` leave nothing standing.
#[test]
fn je_schicht_genau_eine_sperre() {
    let p = sid(PROJEKT);
    let eigene = |nummer: u8, schicht: Kennung| Gefunden {
        schicht,
        paket: Some(p.clone()),
        ..fremd(nummer, None)
    };
    let mut liste = vec![eigene(1, wfp::SCHICHT_V4), eigene(2, wfp::SCHICHT_V6)];
    assert_eq!(wfp::sperren_zaehlen(&liste, &p), (1, 1));
    liste.push(eigene(3, wfp::SCHICHT_V4));
    assert_eq!(wfp::sperren_zaehlen(&liste, &p), (2, 1));
    assert_eq!(wfp::sperren_der_sid(&liste, &p), (true, true));
    assert_eq!(wfp::sperren_zaehlen(&liste, &sid(ANDERES)), (0, 0));

    // the engine already holds a doubled block of V4: the pair stands, but the number does not, so the run fails closed
    let mut probe = Probe::neu();
    probe.fest.provider = true;
    probe.fest.sublayer = true;
    probe.fest.filter = liste;
    let vorher = probe.fest.clone();
    let fehler = wfp::sperre_anlegen(&mut probe, &p).expect_err("two blocks at one layer");
    assert_eq!(fehler.schritt, Schritt::Rueckgelesen);
    assert_eq!(fehler.antwort(), Code::Intern);
    assert_eq!(probe.fest, vorher);
}

/// The permission per run and port: two filters per port, V4 before V6, with the package condition, the loopback address of
/// the family, the port and TCP; action permit, weight 1000, dynamic. At most four ports, no port twice, never none.
#[test]
fn die_erlaubnis_je_port_und_familie() {
    let p = sid(PROJEKT);
    let liste = wfp::erlaubnisse(&p, &[41001, 41002]).expect("two ports");
    assert_eq!(liste.len(), 4);
    assert_eq!(liste[0].familie, Familie::V4);
    assert_eq!(liste[1].familie, Familie::V6);
    for (i, f) in liste.iter().enumerate() {
        assert_eq!(f.aktion, Aktion::Erlauben);
        assert_eq!(f.gewicht, wfp::GEWICHT_ERLAUBNIS);
        assert_eq!(f.lebensdauer, Lebensdauer::Dynamisch);
        assert_eq!(f.bedingungen.len(), 4);
        assert_eq!(f.bedingungen[0].wert, Wert::Paket(p.clone()));
        assert_eq!(f.bedingungen[1].feld, wfp::BEDINGUNG_FERNADRESSE);
        let port = if i < 2 { 41001 } else { 41002 };
        assert_eq!(
            f.bedingungen[2],
            Bedingung {
                feld: wfp::BEDINGUNG_FERNPORT,
                wert: Wert::Port(port),
            }
        );
        assert_eq!(
            f.bedingungen[3],
            Bedingung {
                feld: wfp::BEDINGUNG_PROTOKOLL,
                wert: Wert::Protokoll(wfp::PROTOKOLL_TCP),
            }
        );
    }
    assert_eq!(
        liste[0].bedingungen[1].wert,
        Wert::V4Adresse(wfp::LOOPBACK_V4)
    );
    assert_eq!(
        liste[1].bedingungen[1].wert,
        Wert::V6Adresse(wfp::LOOPBACK_V6)
    );
    assert_eq!(wfp::erlaubnisse(&p, &[]), None);
    assert_eq!(wfp::erlaubnisse(&p, &[1, 2, 3, 4, 5]), None);
    assert_eq!(wfp::erlaubnisse(&p, &[7, 7]), None);
    assert_eq!(
        wfp::erlaubnisse(&p, &[1, 2, 3, 4]).map(|v| v.len()),
        Some(8)
    );
}

/// The plan of `projekt_neu` on an empty engine: provider, sublayer, block V4, block V6, in this order, each once. With every
/// object in place the plan is empty, and a half pair is completed.
#[test]
fn der_plan_legt_nur_an_was_fehlt() {
    let p = sid(PROJEKT);
    let leer = Bestand::default();
    let plan = wfp::plan_sperre(&leer, &p);
    assert_eq!(plan.len(), 4);
    assert_eq!(plan[0], Objekt::Provider);
    assert_eq!(plan[1], Objekt::Sublayer);
    assert_eq!(plan[2], Objekt::Filter(wfp::sperre(&p, Familie::V4)));
    assert_eq!(plan[3], Objekt::Filter(wfp::sperre(&p, Familie::V6)));
    assert!(!leer.paar_steht());

    let ganz = Bestand {
        provider: true,
        sublayer: true,
        sperre_v4: true,
        sperre_v6: true,
    };
    assert!(ganz.paar_steht());
    assert_eq!(wfp::plan_sperre(&ganz, &p), Vec::new());

    let halb = Bestand {
        sperre_v6: false,
        ..ganz
    };
    assert!(!halb.paar_steht());
    assert!(
        !Bestand {
            sperre_v4: false,
            ..ganz
        }
        .paar_steht()
    );
    assert_eq!(
        wfp::plan_sperre(&halb, &p),
        vec![Objekt::Filter(wfp::sperre(&p, Familie::V6))]
    );
    assert_eq!(
        wfp::plan_sperre(
            &Bestand {
                sperre_v4: false,
                ..ganz
            },
            &p
        ),
        vec![Objekt::Filter(wfp::sperre(&p, Familie::V4))]
    );
    assert_eq!(
        wfp::plan_sperre(
            &Bestand {
                sublayer: false,
                ..ganz
            },
            &p
        ),
        vec![Objekt::Sublayer]
    );
    assert_eq!(
        wfp::plan_sperre(
            &Bestand {
                provider: false,
                ..ganz
            },
            &p
        ),
        vec![Objekt::Provider]
    );
}

/// The block filters of one SID are counted per layer, over the own sublayer and the value of the package condition. A filter
/// of another SID, a filter without a package condition, a permission, a filter of another layer and a filter of a foreign
/// sublayer belong to no project of this service.
#[test]
fn eigene_sperren_nur_ueber_sublayer_und_paketbedingung() {
    let p = sid(PROJEKT);
    let a = sid(ANDERES);
    let mut liste = vec![
        fremd(1, Some(a.clone())),
        fremd(2, None),
        Gefunden {
            aktion: Aktion::Erlauben,
            paket: Some(p.clone()),
            ..fremd(3, None)
        },
        Gefunden {
            sublayer: wfp::SUBLAYER_HOERER,
            paket: Some(p.clone()),
            ..fremd(4, None)
        },
    ];
    liste.push(Gefunden {
        provider: None,
        paket: Some(p.clone()),
        ..fremd(7, None)
    });
    liste.push(Gefunden {
        provider: Some(wfp::SUBLAYER),
        paket: Some(p.clone()),
        ..fremd(8, None)
    });
    liste.push(Gefunden {
        lebensdauer: Lebensdauer::Dynamisch,
        paket: Some(p.clone()),
        ..fremd(9, None)
    });
    assert_eq!(wfp::sperren_der_sid(&liste, &p), (false, false));
    assert_eq!(wfp::eigene_sperren(&liste, &p), Vec::new());

    liste.push(Gefunden {
        paket: Some(p.clone()),
        ..fremd(5, None)
    });
    assert_eq!(wfp::sperren_der_sid(&liste, &p), (true, false));
    liste.push(Gefunden {
        schicht: wfp::SCHICHT_V6,
        paket: Some(p.clone()),
        ..fremd(6, None)
    });
    assert_eq!(wfp::sperren_der_sid(&liste, &p), (true, true));
    assert_eq!(
        wfp::eigene_sperren(&liste, &p),
        vec![
            Kennung::aus_bytes([0xf5; 16]),
            Kennung::aus_bytes([0xf6; 16])
        ]
    );
    assert_eq!(wfp::sperren_der_sid(&liste, &a), (true, false));
}

/// `projekt_neu` on an empty engine: one transaction, the four objects in the order of the plan, the pair read back, then the
/// commit. The second call in the same engine lays nothing and gives an empty report (decision E-12).
#[test]
fn die_sperre_entsteht_einmal_und_der_zweite_aufruf_legt_nichts_an() {
    let p = sid(PROJEKT);
    let mut probe = Probe::neu();
    let angelegt = wfp::sperre_anlegen(&mut probe, &p).expect("the first call");
    assert!(angelegt.provider);
    assert!(angelegt.sublayer);
    assert_eq!(angelegt.filter.len(), 2);
    assert_eq!(
        probe.spur(),
        [
            "beginn",
            "provider_da",
            "sublayer_da",
            "lesen",
            "provider",
            "sublayer",
            "anlegen:Sperren:V4",
            "anlegen:Sperren:V6",
            "lesen",
            "abschliessen",
        ]
    );
    assert_eq!(wfp::sperren_der_sid(&probe.fest.filter, &p), (true, true));
    assert!(probe.fest.provider && probe.fest.sublayer);

    probe.spur.clear();
    let zweiter = wfp::sperre_anlegen(&mut probe, &p).expect("the second call");
    assert_eq!(zweiter, Angelegt::default());
    assert_eq!(probe.fest.filter.len(), 2);
    assert_eq!(
        probe.spur(),
        [
            "beginn",
            "provider_da",
            "sublayer_da",
            "lesen",
            "lesen",
            "abschliessen",
        ]
    );
}

/// A failed transaction leaves nothing: whichever step fails, the dummy is aborted and holds the objects of before. The answer
/// is always `dienst.intern`, with the step of the failure.
#[test]
fn eine_fehlgeschlagene_transaktion_laesst_nichts_stehen() {
    let p = sid(PROJEKT);
    for (schritt, erwartet) in [
        ("beginn", Schritt::Beginn),
        ("provider_da", Schritt::Provider),
        ("sublayer_da", Schritt::Sublayer),
        ("lesen", Schritt::Aufzaehlen),
        ("provider", Schritt::Provider),
        ("sublayer", Schritt::Sublayer),
        ("anlegen:Sperren:V4", Schritt::SperreV4),
        ("anlegen:Sperren:V6", Schritt::SperreV6),
        ("abschliessen", Schritt::Abschluss),
    ] {
        let mut probe = Probe::neu().scheitert(schritt, 0x8032_0099);
        let fehler = wfp::sperre_anlegen(&mut probe, &p).expect_err(schritt);
        assert_eq!(fehler.schritt, erwartet, "{schritt}");
        assert_eq!(fehler.code, 0x8032_0099, "{schritt}");
        assert_eq!(fehler.antwort(), Code::Intern, "{schritt}");
        assert_eq!(probe.fest, Welt::default(), "{schritt}");
        assert!(probe.txn.is_none(), "{schritt}");
        if schritt != "beginn" {
            assert_eq!(probe.spur().last(), Some(&"abbrechen"), "{schritt}");
        }
    }
}

/// The block pair only as a pair: the second block fails, so the first one does not stand either, and a half pair never
/// remains.
#[test]
fn das_sperrpaar_entsteht_nur_als_paar() {
    let p = sid(PROJEKT);
    let mut probe = Probe::neu().scheitert("anlegen:Sperren:V6", 0x8032_0099);
    let fehler = wfp::sperre_anlegen(&mut probe, &p).expect_err("the second block fails");
    assert_eq!(fehler.schritt, Schritt::SperreV6);
    assert_eq!(probe.fest.filter, Vec::new());
    assert!(!probe.fest.provider);
    assert_eq!(wfp::sperren_der_sid(&probe.fest.filter, &p), (false, false));
}

/// A read back that does not show the pair is an error, although every call was green: the service answers `dienst.intern`
/// and lays nothing (fail closed).
#[test]
fn ohne_rueckgelesenes_paar_bleibt_nichts_stehen() {
    let p = sid(PROJEKT);
    let mut probe = Probe::neu();
    probe.fest.provider = true;
    probe.fest.sublayer = true;
    probe.fest.filter.push(Gefunden {
        paket: Some(sid(ANDERES)),
        ..fremd(7, None)
    });
    // the dummy swallows the second block: the read back then shows only V4
    probe.verschluckt.push("anlegen:Sperren:V6".to_owned());
    let vorher = probe.fest.clone();
    let fehler = wfp::sperre_anlegen(&mut probe, &p).expect_err("the pair is not complete");
    assert_eq!(fehler.schritt, Schritt::Rueckgelesen);
    assert_eq!(fehler.code, 0);
    assert_eq!(fehler.antwort(), Code::Intern);
    assert_eq!(probe.fest, vorher);
}

/// A busy lock of the engine (`FWP_E_TIMEOUT`): the service waits 200 ms and tries once more. A second timeout gives
/// `dienst.intern`, and nothing changed (decision E-6).
#[test]
fn eine_belegte_transaktion_wird_einmal_wiederholt() {
    let p = sid(PROJEKT);
    let mut geschlafen = Vec::new();
    let mut probe = Probe::neu().scheitert("beginn", wfp::FWP_E_TIMEOUT);
    let angelegt = {
        let mut schlafen = |d: Duration| geschlafen.push(d);
        wfp::sperre_anlegen_mit_wiederholung(&mut probe, &p, &mut schlafen)
    }
    .expect("the second attempt lays the pair");
    assert_eq!(geschlafen, vec![wfp::WIEDERHOLUNG]);
    assert_eq!(angelegt.filter.len(), 2);

    let mut zweimal = Probe::neu()
        .scheitert("beginn", wfp::FWP_E_TIMEOUT)
        .scheitert("beginn", wfp::FWP_E_TIMEOUT);
    let mut nichts = |_: Duration| {};
    let fehler = wfp::sperre_anlegen_mit_wiederholung(&mut zweimal, &p, &mut nichts)
        .expect_err("twice busy");
    assert_eq!(fehler.schritt, Schritt::Beginn);
    assert_eq!(fehler.code, wfp::FWP_E_TIMEOUT);
    assert_eq!(fehler.antwort(), Code::Intern);
    assert_eq!(zweimal.fest, Welt::default());

    // another code is not repeated
    let mut anderer = Probe::neu().scheitert("beginn", 0x8032_000E);
    let mut versuche = 0;
    let mut mitzaehlen = |_: Duration| versuche += 1;
    assert!(wfp::sperre_anlegen_mit_wiederholung(&mut anderer, &p, &mut mitzaehlen).is_err());
    assert_eq!(versuche, 0);
}

/// `projekt_loeschen` takes the two blocks of its SID over their key, in one transaction, and never the sublayer or the
/// provider (point 6 of the addendum). A foreign filter of the own sublayer and the block of another project stay.
#[test]
fn das_loeschen_nimmt_nur_die_sperren_der_sid() {
    let p = sid(PROJEKT);
    let a = sid(ANDERES);
    let mut probe = Probe::neu();
    wfp::sperre_anlegen(&mut probe, &p).expect("the pair of the project");
    wfp::sperre_anlegen(&mut probe, &a).expect("the pair of the other project");
    probe.fest.filter.push(fremd(8, None));
    assert_eq!(probe.fest.filter.len(), 5);

    probe.spur.clear();
    assert_eq!(wfp::sperre_loeschen(&mut probe, &p), Ok(2));
    assert_eq!(
        probe.spur(),
        [
            "beginn",
            "lesen",
            "loeschen",
            "loeschen",
            "lesen",
            "abschliessen"
        ]
    );
    assert_eq!(wfp::sperren_der_sid(&probe.fest.filter, &p), (false, false));
    assert_eq!(wfp::sperren_der_sid(&probe.fest.filter, &a), (true, true));
    assert_eq!(probe.fest.filter.len(), 3);
    assert!(probe.fest.provider && probe.fest.sublayer);

    // a second call finds nothing and is a success (repeatable)
    assert_eq!(wfp::sperre_loeschen(&mut probe, &p), Ok(0));
    assert_eq!(probe.fest.filter.len(), 3);
}

/// A missing filter counts as a success, every other code aborts the transaction and leaves both blocks standing.
#[test]
fn ein_fehlender_filter_zaehlt_als_erfolg() {
    let p = sid(PROJEKT);
    for (code, erfolg) in [
        (wfp::FWP_E_FILTER_NOT_FOUND, true),
        (wfp::FWP_E_NOT_FOUND, true),
        (0x8032_0099, false),
    ] {
        let mut probe = Probe::neu();
        wfp::sperre_anlegen(&mut probe, &p).expect("the pair");
        let vorher = probe.fest.clone();
        probe.fehler.push(("loeschen".to_owned(), code));
        let ende = wfp::sperre_loeschen(&mut probe, &p);
        if erfolg {
            assert_eq!(ende, Ok(2), "{code:#x}");
            assert_eq!(wfp::sperren_der_sid(&probe.fest.filter, &p), (false, false));
        } else {
            let fehler = ende.expect_err("the code is unknown");
            assert_eq!(fehler.schritt, Schritt::Loeschen);
            assert_eq!(fehler.code, code);
            assert_eq!(probe.fest, vorher, "{code:#x}");
        }
    }
}

/// The permissions of one run: one transaction, two filters per port, their keys in the order of the ports. A failed second
/// permission lays none of them, and no run arises.
#[test]
fn die_erlaubnis_entsteht_ganz_oder_nicht() {
    let p = sid(PROJEKT);
    let mut probe = Probe::neu();
    wfp::sperre_anlegen(&mut probe, &p).expect("the pair");
    probe.spur.clear();
    probe.dauerhaft = false;
    let schluessel = wfp::erlaubnis_anlegen(&mut probe, &p, &[41001, 41002]).expect("two ports");
    assert_eq!(schluessel.len(), 4);
    assert_eq!(
        probe.spur(),
        [
            "beginn",
            "anlegen:Erlauben:V4",
            "anlegen:Erlauben:V6",
            "anlegen:Erlauben:V4",
            "anlegen:Erlauben:V6",
            "abschliessen",
        ]
    );
    assert_eq!(probe.fest.filter.len(), 6);

    probe.spur.clear();
    assert_eq!(wfp::erlaubnis_loeschen(&mut probe, &schluessel), Ok(()));
    assert_eq!(probe.fest.filter.len(), 2);
    assert_eq!(wfp::sperren_der_sid(&probe.fest.filter, &p), (true, true));

    let mut halb = Probe::neu().scheitert("anlegen:Erlauben:V6", 0x8032_0099);
    wfp::sperre_anlegen(&mut halb, &p).expect("the pair");
    halb.dauerhaft = false;
    let vorher = halb.fest.clone();
    let fehler = wfp::erlaubnis_anlegen(&mut halb, &p, &[41001]).expect_err("the second half");
    assert_eq!(fehler.schritt, Schritt::Erlaubnis);
    assert_eq!(fehler.antwort(), Code::Intern);
    assert_eq!(halb.fest, vorher);

    // more than four ports never reach the engine
    let mut zuviel = Probe::neu();
    zuviel.dauerhaft = false;
    let fehler = wfp::erlaubnis_anlegen(&mut zuviel, &p, &[1, 2, 3, 4, 5]).expect_err("five ports");
    assert_eq!(fehler.schritt, Schritt::Erlaubnis);
    assert_eq!(zuviel.spur(), Vec::<&str>::new());
}

/// A permission that is gone already counts as a success, so `lauf_ende` stays repeatable: a second removal of the same keys
/// finds nothing and is green. Every other code of the engine aborts the transaction, and the permissions stand as before
/// (point 5 of the addendum).
#[test]
fn eine_fehlende_erlaubnis_zaehlt_als_erfolg() {
    let p = sid(PROJEKT);
    let mut probe = Probe::neu();
    wfp::sperre_anlegen(&mut probe, &p).expect("the pair");
    probe.dauerhaft = false;
    let schluessel = wfp::erlaubnis_anlegen(&mut probe, &p, &[41001]).expect("one port");
    assert_eq!(schluessel.len(), 2);
    assert_eq!(wfp::erlaubnis_loeschen(&mut probe, &schluessel), Ok(()));
    assert_eq!(probe.fest.filter.len(), 2);

    // the same keys a second time: every delete says `FWP_E_FILTER_NOT_FOUND`, and the run is green
    probe.spur.clear();
    assert_eq!(wfp::erlaubnis_loeschen(&mut probe, &schluessel), Ok(()));
    assert_eq!(
        probe.spur(),
        ["beginn", "loeschen", "loeschen", "abschliessen"]
    );
    assert_eq!(wfp::sperren_der_sid(&probe.fest.filter, &p), (true, true));

    // another code is an error, and nothing of the removal stands
    let mut anderer = Probe::neu();
    wfp::sperre_anlegen(&mut anderer, &p).expect("the pair");
    anderer.dauerhaft = false;
    let keys = wfp::erlaubnis_anlegen(&mut anderer, &p, &[41001]).expect("one port");
    let vorher = anderer.fest.clone();
    anderer.fehler.push(("loeschen".to_owned(), 0x8032_0099));
    let fehler = wfp::erlaubnis_loeschen(&mut anderer, &keys).expect_err("an unknown code");
    assert_eq!(fehler.schritt, Schritt::Loeschen);
    assert_eq!(fehler.code, 0x8032_0099);
    assert_eq!(fehler.antwort(), Code::Intern);
    assert_eq!(anderer.fest, vorher);
}

/// An engine without randomness lays nothing: without a key for the filter the service answers `dienst.intern` (fail closed).
#[test]
fn ohne_zufall_entsteht_kein_filter() {
    struct OhneZufall(Probe);
    impl Engine for OhneZufall {
        fn transaktion_beginnen(&mut self) -> Result<(), u32> {
            self.0.transaktion_beginnen()
        }
        fn transaktion_abbrechen(&mut self) {
            self.0.transaktion_abbrechen();
        }
        fn transaktion_abschliessen(&mut self) -> Result<(), u32> {
            self.0.transaktion_abschliessen()
        }
        fn provider_da(&mut self) -> Result<bool, u32> {
            self.0.provider_da()
        }
        fn sublayer_da(&mut self) -> Result<bool, u32> {
            self.0.sublayer_da()
        }
        fn filter_im_sublayer(&mut self) -> Result<Vec<Gefunden>, u32> {
            self.0.filter_im_sublayer()
        }
        fn provider_anlegen(&mut self) -> Result<(), u32> {
            self.0.provider_anlegen()
        }
        fn sublayer_anlegen(&mut self) -> Result<(), u32> {
            self.0.sublayer_anlegen()
        }
        fn filter_anlegen(&mut self, f: &Filter, k: Kennung) -> Result<(), u32> {
            self.0.filter_anlegen(f, k)
        }
        fn filter_loeschen(&mut self, k: Kennung) -> Result<(), u32> {
            self.0.filter_loeschen(k)
        }
        fn schluessel(&mut self) -> Option<Kennung> {
            None
        }
        fn dauerhaft(&self) -> bool {
            self.0.dauerhaft()
        }
    }
    let p = sid(PROJEKT);
    let mut ohne = OhneZufall(Probe::neu());
    let fehler = wfp::sperre_anlegen(&mut ohne, &p).expect_err("no key");
    assert_eq!(fehler.schritt, Schritt::SperreV4);
    assert_eq!(fehler.antwort(), Code::Intern);
    assert_eq!(ohne.0.fest, Welt::default());
    assert_eq!(ohne.0.spur().last(), Some(&"abbrechen"));
}

/// An object that exists already is no error of `projekt_neu`: a second service that lays the provider or the sublayer in the
/// same moment leaves the own run green (decision E-12).
#[test]
fn ein_vorhandenes_objekt_ist_kein_fehler() {
    let p = sid(PROJEKT);
    for schritt in ["provider", "sublayer"] {
        let mut probe = Probe::neu().scheitert(schritt, wfp::FWP_E_ALREADY_EXISTS);
        let angelegt = wfp::sperre_anlegen(&mut probe, &p).expect(schritt);
        assert_eq!(angelegt.filter.len(), 2, "{schritt}");
        assert_eq!(wfp::sperren_der_sid(&probe.fest.filter, &p), (true, true));
    }
    assert!(wfp::besteht_schon(wfp::FWP_E_ALREADY_EXISTS));
    assert!(!wfp::besteht_schon(0));
    assert!(wfp::fehlt_schon(wfp::FWP_E_NOT_FOUND));
    assert!(wfp::fehlt_schon(wfp::FWP_E_FILTER_NOT_FOUND));
    assert!(wfp::fehlt_schon(wfp::FWP_E_SUBLAYER_NOT_FOUND));
    assert!(wfp::fehlt_schon(wfp::FWP_E_PROVIDER_NOT_FOUND));
    assert!(!wfp::fehlt_schon(wfp::FWP_E_ALREADY_EXISTS));
    assert!(wfp::wiederholen(wfp::FWP_E_TIMEOUT));
    assert!(!wfp::wiederholen(wfp::FWP_E_ALREADY_EXISTS));
    assert_eq!(wfp::FWP_E_ALREADY_EXISTS, 0x8032_0009);
    assert_eq!(wfp::FWP_E_NOT_FOUND, 0x8032_0008);
    assert_eq!(wfp::FWP_E_FILTER_NOT_FOUND, 0x8032_0003);
    assert_eq!(wfp::FWP_E_SUBLAYER_NOT_FOUND, 0x8032_0007);
    assert_eq!(wfp::FWP_E_PROVIDER_NOT_FOUND, 0x8032_0005);
    assert_eq!(wfp::FWP_E_TIMEOUT, 0x8032_0012);
    assert_eq!(wfp::FWP_E_DYNAMIC_SESSION_IN_PROGRESS, 0x8032_000B);
}

/// Each run takes the handle it needs and refuses the other one before it touches the engine: the lasting objects only over
/// handle A, the permissions of a run only over handle B (decision E-7).
#[test]
fn jeder_lauf_nimmt_seinen_griff() {
    let p = sid(PROJEKT);
    let mut dynamisch = Probe::neu();
    dynamisch.dauerhaft = false;
    for fehler in [
        wfp::sperre_anlegen(&mut dynamisch, &p).expect_err("no lasting block over handle B"),
        wfp::sperre_loeschen(&mut dynamisch, &p).expect_err("no delete over handle B"),
    ] {
        assert_eq!(fehler.schritt, Schritt::Engine);
        assert_eq!(fehler.code, 0);
        assert_eq!(fehler.antwort(), Code::Intern);
    }
    assert_eq!(dynamisch.spur(), Vec::<&str>::new());
    assert_eq!(dynamisch.fest, Welt::default());

    let mut fest = Probe::neu();
    let a =
        wfp::erlaubnis_anlegen(&mut fest, &p, &[41001]).expect_err("no permission over handle A");
    let b = wfp::erlaubnis_loeschen(&mut fest, &[Kennung::aus_bytes([1; 16])])
        .expect_err("no delete of a permission over handle A");
    assert_eq!(a.schritt, Schritt::Engine);
    assert_eq!(b.schritt, Schritt::Engine);
    assert_eq!(fest.spur(), Vec::<&str>::new());
}

/// Every Win32 code of the engine becomes `dienst.intern`, known or not (stage 18), and every step has its own text for the
/// line of the protocol.
#[test]
fn jeder_unbekannte_win32_code_wird_intern() {
    let schritte = [
        Schritt::Engine,
        Schritt::Beginn,
        Schritt::Provider,
        Schritt::Sublayer,
        Schritt::SperreV4,
        Schritt::SperreV6,
        Schritt::Erlaubnis,
        Schritt::Aufzaehlen,
        Schritt::Rueckgelesen,
        Schritt::Loeschen,
        Schritt::Abschluss,
    ];
    let mut texte: Vec<&str> = schritte.iter().map(|s| s.text()).collect();
    texte.sort_unstable();
    let anzahl = texte.len();
    texte.dedup();
    assert_eq!(texte.len(), anzahl);
    for s in schritte {
        assert_ne!(s.text(), "");
        for code in [0, 1060, 0xdead_beef, wfp::FWP_E_TIMEOUT, 5] {
            let fehler = Fehler { schritt: s, code };
            assert_eq!(fehler.antwort(), Code::Intern);
            assert_eq!(fehler.schritt.text(), s.text());
        }
    }
}

// ---- the loopback flag instead of the address (project decision, 10.12.2026) ----------------

/// A block of `sid` in the form `form` at `familie`, as the enumeration gives it, with the key `nummer`.
fn sperre_gefunden(nummer: u8, sid: &Sid, familie: Familie, form: Form) -> Gefunden {
    let f = wfp::sperre_in_form(sid, familie, form);
    Gefunden {
        schluessel: Kennung::aus_bytes([nummer; 16]),
        sublayer: wfp::SUBLAYER,
        schicht: f.schicht(),
        aktion: f.aktion,
        provider: Some(f.provider),
        lebensdauer: f.lebensdauer,
        paket: Some(sid.clone()),
        form: wfp::form_von(f.schicht(), &f.bedingungen),
    }
}

/// The engine of the time before 10.12.2026: provider, sublayer and the address pair of `sid`, keys `0xa1` and `0xa2`.
fn alte_welt(sid: &Sid) -> Welt {
    Welt {
        provider: true,
        sublayer: true,
        filter: vec![
            sperre_gefunden(0xa1, sid, Familie::V4, Form::Adresse),
            sperre_gefunden(0xa2, sid, Familie::V6, Form::Adresse),
        ],
    }
}

/// The condition of the block is the flag, not the address: W16 run 8 showed that the address range lets the agent reach a
/// listener on an own address of the computer (cases L and LAN). Counter-check: the address form, which the fallback keeps,
/// carries the range and no flag, and the two forms differ.
#[test]
fn die_sperre_prueft_das_flag_nicht_die_adresse() {
    let p = sid(PROJEKT);
    assert_eq!(wfp::SPERRFORMEN, &[Form::Flagge]);
    for familie in Familie::BEIDE {
        let flagge = wfp::sperre(&p, familie);
        assert_eq!(flagge, wfp::sperre_in_form(&p, familie, Form::Flagge));
        let felder: Vec<Kennung> = flagge.bedingungen.iter().map(|b| b.feld).collect();
        assert_eq!(felder, [wfp::BEDINGUNG_PAKET, wfp::BEDINGUNG_FLAGS]);
        assert_eq!(flagge.bedingungen[1].wert, Wert::Flaggen(1));

        let adresse = wfp::sperre_in_form(&p, familie, Form::Adresse);
        let felder: Vec<Kennung> = adresse.bedingungen.iter().map(|b| b.feld).collect();
        assert_eq!(felder, [wfp::BEDINGUNG_PAKET, wfp::BEDINGUNG_FERNADRESSE]);
        assert_eq!(adresse.bedingungen[1].wert.vergleich(), Vergleich::Gleich);
        assert_ne!(adresse, flagge);
        assert_ne!(adresse.name, flagge.name);
        assert_eq!(adresse.gewicht, flagge.gewicht);
        assert_eq!(adresse.aktion, flagge.aktion);
        assert_eq!(adresse.lebensdauer, flagge.lebensdauer);
        assert_eq!(
            wfp::form_von(adresse.schicht(), &adresse.bedingungen),
            Some(Form::Adresse)
        );
    }
    assert_eq!(
        wfp::sperre_in_form(&p, Familie::V4, Form::Adresse).bedingungen[1].wert,
        Wert::V4Netz {
            adresse: wfp::LOOPBACK_V4_NETZ,
            maske: wfp::LOOPBACK_V4_MASKE,
        }
    );
    assert_eq!(
        wfp::sperre_in_form(&p, Familie::V6, Form::Adresse).bedingungen[1].wert,
        Wert::V6Netz {
            adresse: wfp::LOOPBACK_V6,
            praefix: wfp::LOOPBACK_V6_PRAEFIX,
        }
    );
}

/// Only a whole form counts: exactly the package condition and the flag, or the package condition and the range of the own
/// layer. Counter-checks: another flag, the range of the other layer, another mask or prefix, a third condition, a missing
/// package condition, and the flag in the address field each give no form.
#[test]
fn nur_eine_ganze_form_zaehlt() {
    let p = sid(PROJEKT);
    let paket = Bedingung {
        feld: wfp::BEDINGUNG_PAKET,
        wert: Wert::Paket(p.clone()),
    };
    let mit = |feld: Kennung, wert: Wert| vec![paket.clone(), Bedingung { feld, wert }];
    let flagge = mit(wfp::BEDINGUNG_FLAGS, Wert::Flaggen(wfp::FLAG_LOOPBACK));
    let v4 = Wert::V4Netz {
        adresse: wfp::LOOPBACK_V4_NETZ,
        maske: wfp::LOOPBACK_V4_MASKE,
    };
    let v6 = Wert::V6Netz {
        adresse: wfp::LOOPBACK_V6,
        praefix: wfp::LOOPBACK_V6_PRAEFIX,
    };
    for schicht in [wfp::SCHICHT_V4, wfp::SCHICHT_V6] {
        assert_eq!(wfp::form_von(schicht, &flagge), Some(Form::Flagge));
        let mut umgekehrt = flagge.clone();
        umgekehrt.reverse();
        assert_eq!(wfp::form_von(schicht, &umgekehrt), Some(Form::Flagge));
        // another flag, a third condition, no package condition, the flag in another field
        assert_eq!(
            wfp::form_von(schicht, &mit(wfp::BEDINGUNG_FLAGS, Wert::Flaggen(0x2))),
            None
        );
        let mut drei = flagge.clone();
        drei.push(Bedingung {
            feld: wfp::BEDINGUNG_FERNPORT,
            wert: Wert::Port(41001),
        });
        assert_eq!(wfp::form_von(schicht, &drei), None);
        assert_eq!(wfp::form_von(schicht, &flagge[1..]), None);
        assert_eq!(wfp::form_von(schicht, &[]), None);
        assert_eq!(
            wfp::form_von(schicht, &[flagge[1].clone(), flagge[1].clone()]),
            None
        );
        assert_eq!(
            wfp::form_von(
                schicht,
                &mit(
                    wfp::BEDINGUNG_FERNADRESSE,
                    Wert::Flaggen(wfp::FLAG_LOOPBACK)
                )
            ),
            None
        );
        assert_eq!(
            wfp::form_von(schicht, &mit(wfp::BEDINGUNG_FLAGS, v4.clone())),
            None
        );
    }
    let adresse_v4 = mit(wfp::BEDINGUNG_FERNADRESSE, v4);
    let adresse_v6 = mit(wfp::BEDINGUNG_FERNADRESSE, v6);
    assert_eq!(
        wfp::form_von(wfp::SCHICHT_V4, &adresse_v4),
        Some(Form::Adresse)
    );
    assert_eq!(
        wfp::form_von(wfp::SCHICHT_V6, &adresse_v6),
        Some(Form::Adresse)
    );
    assert_eq!(wfp::form_von(wfp::SCHICHT_V6, &adresse_v4), None);
    assert_eq!(wfp::form_von(wfp::SCHICHT_V4, &adresse_v6), None);
    let breiter = mit(
        wfp::BEDINGUNG_FERNADRESSE,
        Wert::V4Netz {
            adresse: wfp::LOOPBACK_V4_NETZ,
            maske: 0xffff_0000,
        },
    );
    assert_eq!(wfp::form_von(wfp::SCHICHT_V4, &breiter), None);
    let anderes_netz = mit(
        wfp::BEDINGUNG_FERNADRESSE,
        Wert::V4Netz {
            adresse: 0x0a00_0000,
            maske: wfp::LOOPBACK_V4_MASKE,
        },
    );
    assert_eq!(wfp::form_von(wfp::SCHICHT_V4, &anderes_netz), None);
    let praefix = mit(
        wfp::BEDINGUNG_FERNADRESSE,
        Wert::V6Netz {
            adresse: wfp::LOOPBACK_V6,
            praefix: 64,
        },
    );
    assert_eq!(wfp::form_von(wfp::SCHICHT_V6, &praefix), None);
    let anderes_v6 = mit(
        wfp::BEDINGUNG_FERNADRESSE,
        Wert::V6Netz {
            adresse: [0; 16],
            praefix: wfp::LOOPBACK_V6_PRAEFIX,
        },
    );
    assert_eq!(wfp::form_von(wfp::SCHICHT_V6, &anderes_v6), None);
    // a layer that is no connect layer has no address form
    assert_eq!(wfp::form_von(wfp::SUBLAYER, &adresse_v4), None);
}

/// The package condition needs both its field and its value: the SID in another field, or another value in the field of the
/// package, is no package condition, so the list is no form. Counter-check: field and value together give the flag form.
#[test]
fn die_paketbedingung_braucht_feld_und_wert() {
    let p = sid(PROJEKT);
    let flagge = Bedingung {
        feld: wfp::BEDINGUNG_FLAGS,
        wert: Wert::Flaggen(wfp::FLAG_LOOPBACK),
    };
    let ganz = Bedingung {
        feld: wfp::BEDINGUNG_PAKET,
        wert: Wert::Paket(p.clone()),
    };
    let sid_im_falschen_feld = Bedingung {
        feld: wfp::BEDINGUNG_PROTOKOLL,
        wert: Wert::Paket(p),
    };
    let falscher_wert = Bedingung {
        feld: wfp::BEDINGUNG_PAKET,
        wert: Wert::Protokoll(wfp::PROTOKOLL_TCP),
    };
    for schicht in [wfp::SCHICHT_V4, wfp::SCHICHT_V6] {
        assert_eq!(
            wfp::form_von(schicht, &[ganz.clone(), flagge.clone()]),
            Some(Form::Flagge)
        );
        assert_eq!(
            wfp::form_von(schicht, &[sid_im_falschen_feld.clone(), flagge.clone()]),
            None
        );
        assert_eq!(
            wfp::form_von(schicht, &[falscher_wert.clone(), flagge.clone()]),
            None
        );
    }
}

/// A doubled condition is no form, as in stage 6 of the helper: two package conditions (of the same or of two SIDs) with the
/// flag, the flag twice beside the package condition, and two package conditions alone. Counter-check: the exact pair is the
/// flag form.
#[test]
fn eine_doppelte_bedingung_ist_keine_form() {
    let paket = |s: &str| Bedingung {
        feld: wfp::BEDINGUNG_PAKET,
        wert: Wert::Paket(sid(s)),
    };
    let flagge = Bedingung {
        feld: wfp::BEDINGUNG_FLAGS,
        wert: Wert::Flaggen(wfp::FLAG_LOOPBACK),
    };
    for schicht in [wfp::SCHICHT_V4, wfp::SCHICHT_V6] {
        assert_eq!(
            wfp::form_von(schicht, &[paket(PROJEKT), flagge.clone()]),
            Some(Form::Flagge)
        );
        for (name, liste) in [
            (
                "paket_doppelt",
                vec![paket(PROJEKT), paket(PROJEKT), flagge.clone()],
            ),
            (
                "flagge_doppelt",
                vec![paket(PROJEKT), flagge.clone(), flagge.clone()],
            ),
            ("zwei_pakete", vec![paket(PROJEKT), paket(PROJEKT)]),
            ("zwei_sids", vec![paket(PROJEKT), paket(ANDERES)]),
        ] {
            assert_eq!(wfp::form_von(schicht, &liste), None, "{name}");
        }
    }
}

/// The permission is unchanged: the loopback address of its family, the port and TCP, every match equal, no flag condition,
/// weight 1000, dynamic. Counter-check: it is no block form, so no count of blocks ever takes it.
#[test]
fn die_erlaubnis_bleibt_unveraendert() {
    let p = sid(PROJEKT);
    for (familie, adresse) in [
        (Familie::V4, Wert::V4Adresse(wfp::LOOPBACK_V4)),
        (Familie::V6, Wert::V6Adresse(wfp::LOOPBACK_V6)),
    ] {
        let f = wfp::erlaubnis(&p, familie, 41001);
        assert_eq!(
            f.bedingungen,
            vec![
                Bedingung {
                    feld: wfp::BEDINGUNG_PAKET,
                    wert: Wert::Paket(p.clone()),
                },
                Bedingung {
                    feld: wfp::BEDINGUNG_FERNADRESSE,
                    wert: adresse,
                },
                Bedingung {
                    feld: wfp::BEDINGUNG_FERNPORT,
                    wert: Wert::Port(41001),
                },
                Bedingung {
                    feld: wfp::BEDINGUNG_PROTOKOLL,
                    wert: Wert::Protokoll(wfp::PROTOKOLL_TCP),
                },
            ]
        );
        assert!(
            f.bedingungen
                .iter()
                .all(|b| b.wert.vergleich() == Vergleich::Gleich)
        );
        assert!(f.bedingungen.iter().all(|b| b.feld != wfp::BEDINGUNG_FLAGS));
        assert_eq!(f.gewicht, wfp::GEWICHT_ERLAUBNIS);
        assert!(f.gewicht > wfp::GEWICHT_SPERRE);
        assert_eq!(f.aktion, Aktion::Erlauben);
        assert_eq!(f.lebensdauer, Lebensdauer::Dynamisch);
        assert_eq!(wfp::form_von(f.schicht(), &f.bedingungen), None);
    }
}

/// The count knows both forms apart: a block of the flag form counts, one of the address form is stale, one without a form as
/// well. `eigene_sperren` (what `sperre_loeschen` takes) holds every form. Counter-check: the blocks of another SID count for
/// that SID alone.
#[test]
fn die_zaehlung_erkennt_beide_formen() {
    let p = sid(PROJEKT);
    let a = sid(ANDERES);
    let mut liste = vec![
        sperre_gefunden(1, &p, Familie::V4, Form::Adresse),
        sperre_gefunden(2, &p, Familie::V6, Form::Adresse),
    ];
    assert_eq!(wfp::sperren_in_form(&liste, &p, Form::Adresse), (1, 1));
    assert_eq!(wfp::sperren_in_form(&liste, &p, Form::Flagge), (0, 0));
    assert_eq!(wfp::sperren_zaehlen(&liste, &p), (0, 0));
    assert_eq!(wfp::sperren_der_sid(&liste, &p), (false, false));
    assert_eq!(
        wfp::veraltete_sperren(&liste, &p),
        [Kennung::aus_bytes([1; 16]), Kennung::aus_bytes([2; 16])]
    );

    liste.push(sperre_gefunden(3, &p, Familie::V4, Form::Flagge));
    assert_eq!(wfp::sperren_zaehlen(&liste, &p), (1, 0));
    assert_eq!(wfp::sperren_der_sid(&liste, &p), (true, false));
    liste.push(sperre_gefunden(4, &p, Familie::V6, Form::Flagge));
    assert_eq!(wfp::sperren_in_form(&liste, &p, Form::Flagge), (1, 1));
    assert_eq!(wfp::sperren_in_form(&liste, &p, Form::Adresse), (1, 1));
    assert_eq!(wfp::sperren_zaehlen(&liste, &p), (1, 1));
    assert_eq!(wfp::sperren_der_sid(&liste, &p), (true, true));
    assert_eq!(wfp::veraltete_sperren(&liste, &p).len(), 2);
    assert_eq!(wfp::eigene_sperren(&liste, &p).len(), 4);

    // a block of the SID whose conditions are no form is stale too
    liste.push(Gefunden {
        form: None,
        ..sperre_gefunden(5, &p, Familie::V4, Form::Flagge)
    });
    assert_eq!(wfp::sperren_zaehlen(&liste, &p), (1, 1));
    assert_eq!(
        wfp::veraltete_sperren(&liste, &p),
        [
            Kennung::aus_bytes([1; 16]),
            Kennung::aus_bytes([2; 16]),
            Kennung::aus_bytes([5; 16])
        ]
    );
    assert_eq!(wfp::eigene_sperren(&liste, &p).len(), 5);

    // the other SID: nothing of the project counts for it, and its own old block counts for it alone
    assert_eq!(wfp::sperren_zaehlen(&liste, &a), (0, 0));
    assert_eq!(wfp::veraltete_sperren(&liste, &a), Vec::new());
    liste.push(sperre_gefunden(6, &a, Familie::V4, Form::Adresse));
    assert_eq!(
        wfp::veraltete_sperren(&liste, &a),
        [Kennung::aus_bytes([6; 16])]
    );
    assert_eq!(wfp::veraltete_sperren(&liste, &p).len(), 3);
    // a foreign filter of the address form (another provider) is never stale for this service
    let fremde = Gefunden {
        provider: None,
        ..sperre_gefunden(7, &a, Familie::V6, Form::Adresse)
    };
    assert_eq!(wfp::veraltete_sperren(&[fremde], &a), Vec::new());
}

/// The upgrade: an engine holds the address pair of the time before 10.12.2026. `sperre_anlegen` lays the flag pair first,
/// then deletes the old pair, in one transaction, and the read back sees the flag pair alone. The second call lays and
/// deletes nothing. The old pair of another SID stays untouched.
#[test]
fn der_alte_adressfilter_wird_beim_anlegen_ersetzt() {
    let p = sid(PROJEKT);
    let a = sid(ANDERES);
    let mut probe = Probe::neu();
    probe.fest = alte_welt(&p);
    probe
        .fest
        .filter
        .push(sperre_gefunden(0xb1, &a, Familie::V4, Form::Adresse));
    let angelegt = wfp::sperre_anlegen(&mut probe, &p).expect("the upgrade");
    assert!(!angelegt.provider);
    assert!(!angelegt.sublayer);
    assert_eq!(angelegt.filter.len(), 2);
    assert_eq!(
        angelegt.ersetzt,
        [
            Kennung::aus_bytes([0xa1; 16]),
            Kennung::aus_bytes([0xa2; 16])
        ]
    );
    assert_eq!(
        probe.spur(),
        [
            "beginn",
            "provider_da",
            "sublayer_da",
            "lesen",
            "anlegen:Sperren:V4",
            "anlegen:Sperren:V6",
            "loeschen",
            "loeschen",
            "lesen",
            "abschliessen",
        ]
    );
    let liste = &probe.fest.filter;
    assert_eq!(wfp::sperren_in_form(liste, &p, Form::Flagge), (1, 1));
    assert_eq!(wfp::sperren_in_form(liste, &p, Form::Adresse), (0, 0));
    assert_eq!(wfp::veraltete_sperren(liste, &p), Vec::new());
    assert_eq!(
        wfp::veraltete_sperren(liste, &a),
        [Kennung::aus_bytes([0xb1; 16])]
    );
    assert_eq!(liste.len(), 3);

    let zweiter = wfp::sperre_anlegen(&mut probe, &p).expect("the second call");
    assert_eq!(zweiter, Angelegt::default());
    assert_eq!(probe.fest.filter.len(), 3);
}

/// A half upgrade: the flag block of V4 stands already beside the old pair. The run lays only the flag block of V6 and deletes
/// both old ones.
#[test]
fn ein_halber_ersatz_wird_ergaenzt() {
    let p = sid(PROJEKT);
    let mut probe = Probe::neu();
    probe.fest = alte_welt(&p);
    probe
        .fest
        .filter
        .push(sperre_gefunden(0xc1, &p, Familie::V4, Form::Flagge));
    let angelegt = wfp::sperre_anlegen(&mut probe, &p).expect("the rest of the upgrade");
    assert_eq!(angelegt.filter.len(), 1);
    assert_eq!(angelegt.ersetzt.len(), 2);
    assert!(probe.spur().contains(&"anlegen:Sperren:V6"));
    assert!(!probe.spur().contains(&"anlegen:Sperren:V4"));
    assert_eq!(
        wfp::sperren_in_form(&probe.fest.filter, &p, Form::Flagge),
        (1, 1)
    );
    assert_eq!(probe.fest.filter.len(), 2);
}

/// Counter-checks of the upgrade: fails the delete of an old block, or the laying of a new one, the transaction is aborted
/// and the engine holds the old pair as before, no new block. An old block that another one deleted meanwhile is no error.
/// Stays an old block although its delete answered green, the read back refuses the commit.
#[test]
fn ein_gescheiterter_ersatz_laesst_die_alte_sperre_stehen() {
    let p = sid(PROJEKT);
    for (schritt, erwartet) in [
        ("loeschen", Schritt::Loeschen),
        ("anlegen:Sperren:V4", Schritt::SperreV4),
        ("anlegen:Sperren:V6", Schritt::SperreV6),
        ("abschliessen", Schritt::Abschluss),
    ] {
        let mut probe = Probe::neu().scheitert(schritt, 0x8032_0099);
        probe.fest = alte_welt(&p);
        let fehler = wfp::sperre_anlegen(&mut probe, &p).expect_err(schritt);
        assert_eq!(fehler.schritt, erwartet, "{schritt}");
        assert_eq!(fehler.code, 0x8032_0099, "{schritt}");
        assert_eq!(probe.fest, alte_welt(&p), "{schritt}");
        assert_eq!(probe.spur().last(), Some(&"abbrechen"), "{schritt}");
    }

    let mut schon_weg = Probe::neu().scheitert("loeschen", wfp::FWP_E_FILTER_NOT_FOUND);
    schon_weg.fest = alte_welt(&p);
    let angelegt = wfp::sperre_anlegen(&mut schon_weg, &p).expect("a missing old block");
    assert_eq!(angelegt.ersetzt.len(), 2);
    assert_eq!(
        wfp::veraltete_sperren(&schon_weg.fest.filter, &p),
        Vec::new()
    );

    let mut bleibt = Probe::neu();
    bleibt.fest = alte_welt(&p);
    bleibt.verschluckt.push("loeschen".to_owned());
    let fehler = wfp::sperre_anlegen(&mut bleibt, &p).expect_err("the old pair stays");
    assert_eq!(fehler.schritt, Schritt::Rueckgelesen);
    assert_eq!(bleibt.fest, alte_welt(&p));
}

/// `sperre_loeschen` takes every block of the SID, of both forms, and its read back demands that none of them stays.
#[test]
fn das_loeschen_nimmt_beide_formen() {
    let p = sid(PROJEKT);
    let mut probe = Probe::neu();
    probe.fest = alte_welt(&p);
    probe
        .fest
        .filter
        .push(sperre_gefunden(0xc1, &p, Familie::V4, Form::Flagge));
    assert_eq!(wfp::sperre_loeschen(&mut probe, &p), Ok(3));
    assert_eq!(wfp::eigene_sperren(&probe.fest.filter, &p), Vec::new());

    // counter-check: an old block that stays although its delete answered green lets the read back refuse the commit
    let mut bleibt = Probe::neu();
    bleibt.fest = alte_welt(&p);
    bleibt.verschluckt.push("loeschen".to_owned());
    let fehler = wfp::sperre_loeschen(&mut bleibt, &p).expect_err("the old pair stays");
    assert_eq!(fehler.schritt, Schritt::Rueckgelesen);
    assert_eq!(bleibt.fest, alte_welt(&p));
}

// ---- the read of `wb pruefen` ----------------------------------------------------------------------------------------------

/// The read takes provider and sublayer and, when both stand, the filters; it uses no step that writes and opens no transaction.
#[test]
fn das_lesen_der_engine_ist_nur_lesen() {
    let p = sid(PROJEKT);
    let mut probe = Probe::neu();
    probe.fest = Welt {
        provider: true,
        sublayer: true,
        filter: vec![sperre_gefunden(0x11, &p, Familie::V4, Form::Flagge)],
    };
    let gelesen = wfp::lesen_mit(&mut probe).expect("a read of a healthy engine");
    assert!(gelesen.gruppe());
    assert_eq!(gelesen.filter.len(), 1);
    assert_eq!(probe.spur(), vec!["provider_da", "sublayer_da", "lesen"]);
    assert_eq!(probe.fest.filter.len(), 1, "the dummy engine is unchanged");
}

/// A missing provider or sublayer is the answer "the group is missing", without a list of filters and without a call that lists.
#[test]
fn fehlt_die_gruppe_gibt_es_keine_liste() {
    let p = sid(PROJEKT);
    let filter = vec![sperre_gefunden(0x11, &p, Familie::V4, Form::Flagge)];
    for (provider, sublayer) in [(false, false), (true, false), (false, true)] {
        let mut probe = Probe::neu();
        probe.fest = Welt {
            provider,
            sublayer,
            filter: filter.clone(),
        };
        let gelesen = wfp::lesen_mit(&mut probe).expect("a read");
        assert!(!gelesen.gruppe(), "{provider} {sublayer}");
        assert_eq!(gelesen.filter, Vec::new());
        assert!(!probe.spur().contains(&"lesen"), "{provider} {sublayer}");
    }
}

/// Counter-check: every read call that fails ends the read with its code, so the check can only be `nicht_pruefbar`.
#[test]
fn scheitert_ein_lesen_gibt_es_den_code() {
    for schritt in ["provider_da", "sublayer_da", "lesen"] {
        let mut probe = Probe::neu().scheitert(schritt, 5);
        probe.fest = Welt {
            provider: true,
            sublayer: true,
            filter: Vec::new(),
        };
        assert_eq!(wfp::lesen_mit(&mut probe), Err(5), "{schritt}");
    }
}

/// The containers the list names: every SID with an own block in any form, once; not a foreign filter, a permission, a dynamic
/// block or a filter without a SID.
#[test]
fn die_container_der_liste() {
    let p = sid(PROJEKT);
    let a = sid(ANDERES);
    assert_eq!(wfp::sperr_container(&[]), Vec::new());
    let liste = vec![
        sperre_gefunden(0x21, &p, Familie::V4, Form::Flagge),
        sperre_gefunden(0x22, &p, Familie::V6, Form::Flagge),
        // an old block of another SID still names its container
        sperre_gefunden(0x23, &a, Familie::V4, Form::Adresse),
        fremd(1, None),
        Gefunden {
            aktion: Aktion::Erlauben,
            paket: Some(sid("S-1-15-2-5-5-5-5-5-5-5")),
            ..fremd(2, None)
        },
        Gefunden {
            lebensdauer: Lebensdauer::Dynamisch,
            paket: Some(sid("S-1-15-2-6-6-6-6-6-6-6")),
            ..fremd(3, None)
        },
        Gefunden {
            provider: None,
            paket: Some(sid("S-1-15-2-7-7-7-7-7-7-7")),
            ..fremd(4, None)
        },
    ];
    assert_eq!(wfp::sperr_container(&liste), vec![p, a]);
}
