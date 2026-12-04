//! The message table of the event source `wb-plattform` (Paket-Vertrag, OPEN 41), checked on any system: the ids against those
//! the crate writes, the bytes of the resource (head, blocks, entries, texts in UTF-16) and the COFF object the build script
//! hands to the linker. The writer is shared with `halter` (`meldungen/ressource.rs`).

#[path = "../meldungen/ressource.rs"]
mod ressource;
#[path = "../meldungen/tabelle.rs"]
mod tabelle;

use plattform::antwort::Code;
use plattform::einrichten::{self, BESTEHT, FILTER, NICHT_SYSTEM, ORT, SYSTEMAUFRUF};
use plattform::ereignis;

fn u16_bei(b: &[u8], i: usize) -> u16 {
    u16::from_le_bytes([b[i], b[i + 1]])
}

fn u32_bei(b: &[u8], i: usize) -> u32 {
    u32::from_le_bytes([b[i], b[i + 1], b[i + 2], b[i + 3]])
}

/// Reads a message table back: per block low id, high id and the texts of its entries (without NUL and padding). Checks on the
/// way the flag, the length (a multiple of 4) and that the entries follow each other without a gap.
fn lesen(b: &[u8]) -> Vec<(u32, u32, Vec<String>)> {
    let n = u32_bei(b, 0) as usize;
    let mut bloecke = Vec::new();
    let mut erwartet = 4 + 12 * n;
    for k in 0..n {
        let tief = u32_bei(b, 4 + 12 * k);
        let hoch = u32_bei(b, 8 + 12 * k);
        let mut p = u32_bei(b, 12 + 12 * k) as usize;
        assert_eq!(p, erwartet, "block {k} begins behind the one before");
        let mut texte = Vec::new();
        for _ in tief..=hoch {
            let laenge = usize::from(u16_bei(b, p));
            assert_eq!(laenge % 4, 0, "length of an entry at {p}");
            assert_eq!(
                u16_bei(b, p + 2),
                ressource::UNICODE,
                "flag of an entry at {p}"
            );
            let zeichen: Vec<u16> = (p + 4..p + laenge)
                .step_by(2)
                .map(|i| u16_bei(b, i))
                .collect();
            let ende = zeichen
                .iter()
                .position(|z| *z == 0)
                .expect("a NUL ends the text");
            assert!(
                zeichen[ende..].iter().all(|z| *z == 0),
                "only NUL behind the text"
            );
            assert!(zeichen.len() - ende <= 2, "at most one NUL of padding");
            texte.push(String::from_utf16(&zeichen[..ende]).expect("UTF-16"));
            p += laenge;
        }
        erwartet = p;
        bloecke.push((tief, hoch, texte));
    }
    assert_eq!(erwartet, b.len(), "no byte behind the last entry");
    bloecke
}

#[test]
fn eine_kleine_tabelle_hat_genau_die_bytes_von_mc() {
    // two blocks (1..2 and 5), the form `mc.exe -u` writes: an entry of "%1" is 4 + 8 bytes, "abc" 4 + 8 bytes, "abcd" 4 + 12
    let t = ressource::tabelle(&[(1, "%1".into()), (2, "abc".into()), (5, "abcd".into())])
        .expect("table");
    let mut soll: Vec<u8> = Vec::new();
    for w in [2u32, 1, 2, 28, 5, 5, 52] {
        soll.extend_from_slice(&w.to_le_bytes());
    }
    soll.extend_from_slice(&[12, 0, 1, 0, b'%', 0, b'1', 0, 0, 0, 0, 0]);
    soll.extend_from_slice(&[12, 0, 1, 0, b'a', 0, b'b', 0, b'c', 0, 0, 0]);
    soll.extend_from_slice(&[16, 0, 1, 0, b'a', 0, b'b', 0, b'c', 0, b'd', 0, 0, 0, 0, 0]);
    assert_eq!(t, soll);
}

#[test]
fn ein_text_ausserhalb_von_ascii_steht_in_utf16() {
    let t = ressource::tabelle(&[(7, "\u{e4}\u{1f600}".into())]).expect("table");
    // one block, entry at 16: length 4 + 8 (three code units and NUL), flag 1, U+00E4, the surrogates D83D DE00, NUL
    assert_eq!(
        &t[16..],
        &[12, 0, 1, 0, 0xE4, 0, 0x3D, 0xD8, 0x00, 0xDE, 0, 0]
    );
    assert_eq!(lesen(&t), vec![(7, 7, vec!["\u{e4}\u{1f600}".to_owned()])]);
}

#[test]
fn eine_falsche_liste_ergibt_keine_tabelle() {
    assert_eq!(ressource::tabelle(&[]), Err("keine Meldung"));
    assert_eq!(
        ressource::tabelle(&[(2, "a".into()), (2, "b".into())]),
        Err("ids nicht steigend")
    );
    assert_eq!(
        ressource::tabelle(&[(3, "a".into()), (2, "b".into())]),
        Err("ids nicht steigend")
    );
    assert_eq!(
        ressource::tabelle(&[(1, "a\0b".into())]),
        Err("NUL im Text")
    );
    assert_eq!(
        ressource::tabelle(&[(1, "x".repeat(40_000))]),
        Err("text zu lang")
    );
    // the longest text that fits: 4 + 2 * 32764 bytes (32763 characters, NUL, no padding)
    assert!(ressource::tabelle(&[(1, "x".repeat(32_763))]).is_ok());
    assert_eq!(
        ressource::tabelle(&[(1, "x".repeat(32_764))]),
        Err("text zu lang")
    );
    // the highest id has no successor; the next id after u32::MAX - 1 is u32::MAX
    let t =
        ressource::tabelle(&[(u32::MAX - 1, "a".into()), (u32::MAX, "b".into())]).expect("table");
    assert_eq!(
        lesen(&t),
        vec![(u32::MAX - 1, u32::MAX, vec!["a".to_owned(), "b".to_owned()])]
    );
}

#[test]
fn die_ids_der_tabelle_sind_genau_die_des_dienstes_und_der_einrichtung() {
    let mut dienst: Vec<u32> = Code::ALLE
        .iter()
        .map(|c| ereignis::id(*c))
        .chain([
            ereignis::ID_STUFE12,
            ereignis::ID_VERGIFTET,
            ereignis::ID_UNTERDRUECKT,
        ])
        .collect();
    dienst.sort_unstable();
    assert_eq!(dienst, tabelle::DIENST);
    assert_eq!(tabelle::BASIS, einrichten::EREIGNIS_BASIS);
    // every exit code the setup can end with has its own meaning and an id inside the table
    let codes = [
        0u8,
        1,
        5,
        64,
        69,
        SYSTEMAUFRUF,
        ORT,
        BESTEHT,
        FILTER,
        NICHT_SYSTEM,
        78,
    ];
    assert_eq!(tabelle::BEDEUTUNG.map(|(c, _)| c), codes);
    for c in codes {
        let id = einrichten::ereignis_id(c);
        assert!((tabelle::BASIS..=tabelle::ENDE).contains(&id), "{c}");
        assert!(
            !tabelle::einrichtung(c).contains("ohne eigene Bedeutung"),
            "{c}"
        );
    }
    assert!(tabelle::einrichtung(2).contains("Ende mit 2, ohne eigene Bedeutung."));
    // the entries of the filter engine at the removal: 274
    assert_eq!(einrichten::ereignis_id(FILTER), 274);
    assert!(tabelle::einrichtung(FILTER).starts_with(
        "wb-plattform --einrichten oder --entfernen: Ende mit 74, Eintraege der Filter-Engine nicht entfernt (--entfernen), die \
         Ordner gingen trotzdem. Daten: Win32-Code, dann Nummer des Modus"
    ));
    // a removal without the platform service ends with 0 and the Win32 code 1060 in the data of 200 (einrichten::OHNE_DIENST)
    assert_eq!(einrichten::ereignis_id(0), 200);
    assert_eq!(einrichten::OHNE_DIENST, "filter_ohne_dienst");
    assert_eq!(
        einrichten::DIENST_FEHLT.cast_unsigned(),
        1060,
        "the code in the line of 0"
    );
    let t200 = tabelle::einrichtung(0);
    assert!(t200.starts_with(
        "wb-plattform --einrichten oder --entfernen: Ende mit 0, ohne Fehler; Win32-Code 1060 bei --entfernen: Dienst \
         wb-plattform fehlte, seine Eintraege der Filter-Engine blieben. Daten: Win32-Code, dann Nummer des Modus"
    ));
    assert!(t200.is_ascii() && !t200.contains('%'));
    // the event before a folder of the data of the holder goes: 299, the id of the exit code 99, which no step ends with
    assert_eq!(tabelle::LOESCHEN, einrichten::LOESCHEN_ID);
    assert_eq!(einrichten::ereignis_id(99), tabelle::LOESCHEN);
    assert!(!codes.contains(&99));
}

#[test]
fn die_zeile_vor_dem_loeschen_der_daten_des_halters() {
    let t299 = &tabelle::eintraege()
        .into_iter()
        .find(|(id, _)| *id == 299)
        .expect("299")
        .1;
    assert_eq!(
        t299,
        "wb-plattform --entfernen: ein Datenordner des Halters wird jetzt endgueltig geloescht. Daten: Zahl der Eintraege \
         unter dem Ordner, Nummer des Ordners (1 geheim, 2 protokoll, 3 modellwahl), dann Nummer des Modus (4 --entfernen \
         --rollback, 5 --entfernen --alles), je 32 Bit little endian."
    );
    assert!(t299.is_ascii() && !t299.contains('%'));
    // the numbers of the text are those of the data
    for (i, name) in einrichten::HALTER_DATEN.iter().enumerate() {
        let nummer = einrichten::daten_nummer(name);
        assert_eq!(usize::try_from(nummer).expect("small"), i + 1);
        assert!(t299.contains(&format!("{nummer} {name}")), "{name}");
    }
}

#[test]
fn das_ereignis_der_einrichtung_traegt_die_zeile_seiner_id_als_text() {
    // (OPEN 41, candidate with a message file of the system that reports `%1`) the text of every event of the setup is the line
    // of its id in the resource: exactly the entries 200 to 299 of the table, none beyond, ASCII without `%`
    let tabelle = tabelle::eintraege();
    for code in 0..=u8::MAX {
        let id = einrichten::ereignis_id(code);
        let soll = tabelle
            .iter()
            .find(|(i, _)| *i == id)
            .map(|(_, t)| t.clone());
        assert_eq!(einrichten::ereignis_zeile(id), soll, "{id}");
        assert_eq!(soll.is_some(), id <= 299, "{id}");
    }
    for code in [0u8, 70, 73, 78] {
        let zeile = einrichten::ereignis_zeile(einrichten::ereignis_id(code)).expect("a line");
        assert_eq!(zeile, tabelle::einrichtung(code));
        assert!(zeile.starts_with(&format!(
            "wb-plattform --einrichten oder --entfernen: Ende mit {code}, "
        )));
    }
    assert_eq!(
        einrichten::ereignis_zeile(einrichten::LOESCHEN_ID).as_deref(),
        Some(tabelle::LOESCHEN_TEXT)
    );
    for id in einrichten::EREIGNIS_BASIS..=einrichten::LOESCHEN_ID {
        let zeile = einrichten::ereignis_zeile(id).expect("a line");
        assert!(
            !zeile.is_empty() && zeile.is_ascii() && !zeile.contains('%'),
            "{id}"
        );
    }
    // the ids of the service carry their own text; the setup has no line for them
    for id in tabelle::DIENST {
        assert_eq!(einrichten::ereignis_zeile(id), None, "{id}");
    }
    assert_eq!(einrichten::ereignis_zeile(0), None);
}

#[test]
fn die_tabelle_von_wb_plattform_liest_sich_zurueck() {
    let eintraege = tabelle::eintraege();
    let t = ressource::tabelle(&eintraege).expect("table");
    let bloecke = lesen(&t);
    // 12, 70, 99, 101..=118 and 200..=299: five blocks
    let grenzen: Vec<(u32, u32)> = bloecke.iter().map(|(t, h, _)| (*t, *h)).collect();
    assert_eq!(
        grenzen,
        [(12, 12), (70, 70), (99, 99), (101, 118), (200, 299)]
    );
    let texte: Vec<(u32, String)> = bloecke
        .into_iter()
        .flat_map(|(t, h, texte)| (t..=h).zip(texte))
        .collect();
    assert_eq!(texte, eintraege);
    for (id, text) in &texte {
        if *id < tabelle::BASIS {
            assert_eq!(text, "%1", "{id}");
        } else if *id == tabelle::LOESCHEN {
            assert_eq!(text, tabelle::LOESCHEN_TEXT);
        } else {
            assert!(text.is_ascii(), "{id}");
            assert!(
                !text.contains('%'),
                "no insertion in a line of the setup, {id}"
            );
            assert!(
                text.contains(&format!("Ende mit {}, ", id - tabelle::BASIS)),
                "{id}"
            );
        }
    }
    let t271 = &texte.iter().find(|(id, _)| *id == 271).expect("271").1;
    assert_eq!(
        t271,
        "wb-plattform --einrichten oder --entfernen: Ende mit 71, Dienst fehlt, oder ein Ort ist umgelenkt oder nicht wie im \
         Vertrag. Daten: Win32-Code, dann Nummer des Modus (1 --einrichten, 2 --einrichten --erst, 3 --entfernen, 4 --entfernen \
         --rollback, 5 --entfernen --alles), je 32 Bit little endian."
    );
    // every mode of the crate stands in the text with its number and its words
    for m in [
        einrichten::Modus::Einrichten { erst: false },
        einrichten::Modus::Einrichten { erst: true },
        einrichten::Modus::Entfernen {
            art: einrichten::Entfernung::Einfach,
        },
        einrichten::Modus::Entfernen {
            art: einrichten::Entfernung::Rollback,
        },
        einrichten::Modus::Entfernen {
            art: einrichten::Entfernung::Alles,
        },
    ] {
        let teil = format!("{} {}", m.nummer(), m.wort());
        assert!(
            t271.contains(&format!("({teil},"))
                || t271.contains(&format!(" {teil},"))
                || t271.contains(&format!(" {teil})")),
            "{teil}"
        );
    }
}

#[test]
fn die_maschinen_der_windows_ziele() {
    assert_eq!(ressource::maschine("x86_64"), Some((0x8664, 3)));
    assert_eq!(ressource::maschine("aarch64"), Some((0xAA64, 2)));
    assert_eq!(ressource::maschine("x86"), Some((0x014C, 7)));
    assert_eq!(ressource::maschine("arm"), None);
}

#[test]
fn das_objekt_traegt_die_tabelle_in_rsrc_mit_einer_relokation() {
    let daten = ressource::tabelle(&tabelle::eintraege()).expect("table");
    let o = ressource::objekt((0x8664, 3), &daten);
    let sektion = ressource::sektion(&daten);
    let groesse = sektion.len();
    assert_eq!(groesse % 4, 0);
    assert_eq!(groesse, 88 + daten.len().next_multiple_of(4));
    // IMAGE_FILE_HEADER
    assert_eq!(u16_bei(&o, 0), 0x8664, "machine");
    assert_eq!(u16_bei(&o, 2), 1, "one section");
    assert_eq!(u32_bei(&o, 4), 0, "no time stamp");
    let symbole = u32_bei(&o, 8) as usize;
    assert_eq!(symbole, 60 + groesse + 10);
    assert_eq!(u32_bei(&o, 12), 2, "symbol and its auxiliary record");
    assert_eq!(u16_bei(&o, 16), 0, "no optional header");
    assert_eq!(u16_bei(&o, 18), 0, "no characteristics");
    // IMAGE_SECTION_HEADER
    assert_eq!(&o[20..28], b".rsrc\0\0\0");
    assert_eq!(u32_bei(&o, 28), 0);
    assert_eq!(u32_bei(&o, 32), 0);
    assert_eq!(u32_bei(&o, 36) as usize, groesse, "SizeOfRawData");
    assert_eq!(u32_bei(&o, 40), 60, "PointerToRawData");
    assert_eq!(
        u32_bei(&o, 44) as usize,
        60 + groesse,
        "PointerToRelocations"
    );
    assert_eq!(u32_bei(&o, 48), 0);
    assert_eq!(u16_bei(&o, 52), 1, "one relocation");
    assert_eq!(u16_bei(&o, 54), 0);
    assert_eq!(
        u32_bei(&o, 56),
        0x4030_0040,
        "initialized data, align 4, read"
    );
    // the section: root (type 11), name (1), language (0), each pointing to the next; then the data entry and the table
    let s = &o[60..60 + groesse];
    assert_eq!(s, sektion.as_slice());
    for (bei, id, ziel) in [(0, 11, 0x8000_0018), (24, 1, 0x8000_0030), (48, 0, 72)] {
        assert_eq!(
            &s[bei..bei + 12],
            &[0; 12],
            "directory at {bei}: no flags, time or version"
        );
        assert_eq!(u16_bei(s, bei + 12), 0, "no named entry at {bei}");
        assert_eq!(u16_bei(s, bei + 14), 1, "one id entry at {bei}");
        assert_eq!(u32_bei(s, bei + 16), id, "id at {bei}");
        assert_eq!(u32_bei(s, bei + 20), ziel, "target at {bei}");
    }
    assert_eq!(u32_bei(s, 72), 88, "OffsetToData before the relocation");
    assert_eq!(u32_bei(s, 76) as usize, daten.len(), "Size");
    assert_eq!(u32_bei(s, 80), 0, "CodePage");
    assert_eq!(u32_bei(s, 84), 0, "Reserved");
    assert_eq!(&s[88..88 + daten.len()], daten.as_slice());
    assert!(s[88 + daten.len()..].iter().all(|b| *b == 0));
    // IMAGE_RELOCATION: the field OffsetToData, symbol 0, ADDR32NB
    let r = 60 + groesse;
    assert_eq!(u32_bei(&o, r), 72);
    assert_eq!(u32_bei(&o, r + 4), 0);
    assert_eq!(u16_bei(&o, r + 8), 3);
    // the symbol `.rsrc` (static, section 1) and its section definition
    let y = symbole;
    assert_eq!(&o[y..y + 8], b".rsrc\0\0\0");
    assert_eq!(u32_bei(&o, y + 8), 0, "value");
    assert_eq!(u16_bei(&o, y + 12), 1, "section number");
    assert_eq!(u16_bei(&o, y + 14), 0, "type");
    assert_eq!(&o[y + 16..y + 18], &[3, 1], "static, one auxiliary record");
    assert_eq!(
        u32_bei(&o, y + 18) as usize,
        groesse,
        "length of the section"
    );
    assert_eq!(u16_bei(&o, y + 22), 1, "relocations of the section");
    assert_eq!(
        &o[y + 24..y + 36],
        &[0; 12],
        "line numbers, checksum, number, selection, unused"
    );
    // the string table holds only its size, and nothing follows
    assert_eq!(u32_bei(&o, y + 36), 4);
    assert_eq!(o.len(), y + 40);
}

#[test]
fn das_objekt_fuer_arm64_unterscheidet_sich_nur_in_maschine_und_relokation() {
    let daten = ressource::tabelle(&[(1, "%1".into())]).expect("table");
    let x64 = ressource::objekt((0x8664, 3), &daten);
    let arm = ressource::objekt((0xAA64, 2), &daten);
    let r = 60 + ressource::sektion(&daten).len() + 8;
    let unterschiede: Vec<usize> = (0..x64.len()).filter(|i| x64[*i] != arm[*i]).collect();
    // 0x8664 and 0xAA64 share the low byte 0x64
    assert_eq!(unterschiede, [1, r]);
    assert_eq!(u16_bei(&arm, r), 2);
}
