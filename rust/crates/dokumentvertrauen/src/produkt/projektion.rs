//! Ordnet Retrieval-Chunks den Zeichenbereichen der Quelle zu.

use unicode_normalization::{UnicodeNormalization, char::canonical_combining_class};

use crate::python::text::ist_leerraum;
use crate::vertrag::wert::Wert;
use crate::vertrag::{Ergebnis, Fehler};

use super::daten::{PRIORITAET, klagend, rang, zahl};
use super::{array, feld, int_feld, liste, text, trim};

type Bereich = (usize, usize);

fn unicode_17_zeichen(z: char) -> bool {
    matches!(z as u32, 0x1acf..=0x1add | 0x1ae0..=0x1aeb | 0x10efa..=0x10efb |
        0x1e6e3 | 0x1e6e6 | 0x1e6ee..=0x1e6ef | 0x1e6f5)
}

#[derive(PartialEq)]
enum Treffer {
    Eindeutig(Bereich),
    Mehrdeutig,
    Fehlt,
}

fn front_matter_laenge(roh: &str) -> usize {
    if !roh.starts_with("---") {
        return 0;
    }
    let Some(i) = roh[3..].find("\n---") else {
        return 0;
    };
    let ende = i + 7;
    let rest = &roh[ende..];
    if rest.is_empty() {
        roh.chars().count()
    } else if rest.starts_with("\r\n") {
        roh[..ende].chars().count() + 2
    } else if rest.starts_with(['\r', '\n']) {
        roh[..ende].chars().count() + 1
    } else {
        0
    }
}

fn zerlege(s: &str) -> Vec<usize> {
    let mut indizes = Vec::new();
    let mut folge = Vec::new();
    let leeren = |indizes: &mut Vec<_>, folge: &mut Vec<(u8, usize)>| {
        folge.sort_by_key(|&(klasse, _)| klasse);
        indizes.extend(folge.drain(..).map(|(_, i)| i));
    };
    for (i, z) in s.chars().enumerate() {
        for d in std::iter::once(z).nfd() {
            let klasse = if unicode_17_zeichen(d) {
                0
            } else {
                canonical_combining_class(d)
            };
            if klasse == 0 {
                leeren(&mut indizes, &mut folge);
                indizes.push(i);
            } else {
                folge.push((klasse, i));
            }
        }
    }
    leeren(&mut indizes, &mut folge);
    indizes
}

fn normalisiere(s: &str) -> (String, Vec<Bereich>) {
    // Python 3.14 behandelt die neuen kombinierenden Zeichen als Starter (Unicode 16).
    let mut nfc = String::with_capacity(s.len());
    let mut von = 0;
    for (i, z) in s.char_indices().filter(|&(_, z)| unicode_17_zeichen(z)) {
        nfc.extend(s[von..i].nfc());
        nfc.push(z);
        von = i + z.len_utf8();
    }
    nfc.extend(s[von..].nfc());
    let karte: Vec<_> = if nfc == s {
        (0..nfc.chars().count()).map(|i| (i, i + 1)).collect()
    } else {
        let mut karte = vec![(usize::MAX, 0); nfc.chars().count()];
        for (quelle, ziel) in zerlege(s).into_iter().zip(zerlege(&nfc)) {
            karte[ziel].0 = karte[ziel].0.min(quelle);
            karte[ziel].1 = karte[ziel].1.max(quelle + 1);
        }
        karte
    };
    let mut aus = String::new();
    let mut bereiche: Vec<Bereich> = Vec::new();
    for (z, r) in nfc.chars().zip(karte) {
        if ist_leerraum(z) {
            if aus.ends_with(' ') {
                bereiche
                    .last_mut()
                    .expect("Leerzeichen hat einen Bereich")
                    .1 = r.1;
            } else if !aus.is_empty() {
                aus.push(' ');
                bereiche.push(r);
            }
        } else {
            aus.push(z);
            bereiche.push(r);
        }
    }
    (aus, bereiche)
}

fn exakt(inhalt: &str, stueck: &str) -> Treffer {
    let Some(i) = inhalt.find(stueck) else {
        return Treffer::Fehlt;
    };
    let naechstes = i + stueck
        .chars()
        .next()
        .expect("Suchtext nicht leer")
        .len_utf8();
    if inhalt[naechstes..].contains(stueck) {
        return Treffer::Mehrdeutig;
    }
    let von = inhalt[..i].chars().count();
    Treffer::Eindeutig((von, von + stueck.chars().count()))
}

fn suche(inhalt: &str, stueck: &str) -> Treffer {
    if trim(stueck).is_empty() {
        return Treffer::Fehlt;
    }
    let exakt_treffer = exakt(inhalt, stueck);
    if exakt_treffer != Treffer::Fehlt {
        return exakt_treffer;
    }
    let (nk, karte) = normalisiere(inhalt);
    let (suchtext, _) = normalisiere(stueck);
    if suchtext.is_empty() {
        return Treffer::Fehlt;
    }
    match exakt(&nk, &suchtext) {
        Treffer::Eindeutig((a, b)) => Treffer::Eindeutig(
            karte[a..b]
                .iter()
                .fold((usize::MAX, 0), |(von, bis), &(x, y)| {
                    (von.min(x), bis.max(y))
                }),
        ),
        andere => andere,
    }
}

fn abschnitt(s: &str, von: usize, bis: usize) -> &str {
    if von >= bis {
        return "";
    }
    let mut grenzen = s.char_indices();
    let start = grenzen.nth(von).map_or(s.len(), |(i, _)| i);
    let ende = grenzen.nth(bis - von - 1).map_or(s.len(), |(i, _)| i);
    &s[start..ende]
}

fn laeufe(s: &str) -> Vec<&str> {
    let mut aus = Vec::new();
    let mut anfang = 0;
    let mut letzter = 0;
    let mut gruppe = 0;
    let mut menge = 0;
    for (i, _) in s.match_indices('\n') {
        let von = i - usize::from(s[..i].ends_with('\r'));
        let nach_lf = i + 1;
        if menge == 0 || von != letzter {
            if menge >= 2 {
                if anfang < gruppe {
                    aus.push(&s[anfang..gruppe]);
                }
                anfang = letzter;
            }
            gruppe = von;
            menge = 0;
        }
        menge += 1;
        letzter = nach_lf
            + s[nach_lf..]
                .bytes()
                .take_while(|b| matches!(b, b' ' | b'\t'))
                .count();
    }
    if menge >= 2 {
        if anfang < gruppe {
            aus.push(&s[anfang..gruppe]);
        }
        anfang = letzter;
    }
    if anfang < s.len() {
        aus.push(&s[anfang..]);
    }
    aus
}

fn bereich((a, b): Bereich) -> Wert {
    Wert::Liste(vec![Wert::Int(a as i64), Wert::Int(b as i64)])
}

fn fehl(status: &str) -> Wert {
    Wert::abbild([
        ("status", text(status)),
        ("bereiche", liste([])),
        ("einheiten", liste([])),
        ("vertrauen", Wert::Null),
        ("klasse", Wert::Null),
        ("gesperrt", liste([])),
        ("abgewertet", Wert::Bool(false)),
    ])
}

#[derive(Clone, Copy)]
struct Einheit<'a> {
    quelle: &'a Wert,
    von: i64,
    bis: i64,
}

impl<'a> Einheit<'a> {
    fn von_wert(quelle: &'a Wert) -> Ergebnis<Self> {
        Ok(Self {
            quelle,
            von: int_feld(quelle, "von")?,
            bis: int_feld(quelle, "bis")?,
        })
    }

    fn beruehrt(self, (a, b): Bereich) -> bool {
        self.bis > a as i64 && self.von < b as i64
    }
}

fn ergebnis(einheiten: &[Wert], regionen: &[Bereich]) -> Ergebnis<Wert> {
    let mut ids = Vec::new();
    let mut vertrauen = &Wert::Null;
    let mut klasse = PRIORITAET.len() - 1;
    let mut gesperrt = Vec::new();
    let mut abgewertet = false;
    for e in einheiten {
        let e = Einheit::von_wert(e)?;
        if !regionen.iter().any(|&r| e.beruehrt(r)) {
            continue;
        }
        ids.push(feld(e.quelle, "id")?.clone());
        let v = feld(e.quelle, "vertrauen")?;
        if let Some(n) = zahl(v)
            && zahl(vertrauen).is_none_or(|alt| n < alt)
        {
            vertrauen = v;
        }
        if let Some(rang) = rang(feld(e.quelle, "klasse")?) {
            klasse = klasse.min(rang);
        }
        let aktion = feld(e.quelle, "aktion")?;
        abgewertet |= aktion.als_text() == Some("abwerten");
        if klagend(aktion) {
            for &(a, b) in regionen {
                let x = (a as i64).max(e.von);
                let y = (b as i64).min(e.bis);
                if x < y {
                    gesperrt.push((x as usize, y as usize));
                }
            }
        }
    }
    gesperrt.sort_unstable();
    Ok(Wert::abbild([
        ("status", text("ok")),
        ("bereiche", liste(regionen.iter().copied().map(bereich))),
        ("einheiten", liste(ids)),
        ("vertrauen", vertrauen.clone()),
        ("klasse", text(PRIORITAET[klasse])),
        ("gesperrt", liste(gesperrt.into_iter().map(bereich))),
        ("abgewertet", Wert::Bool(abgewertet)),
    ]))
}

/// Prüft die Abdeckung aller fachlichen Zeichen mit vollständig bewerteten Einheiten.
pub fn vollstaendig(inhalt: &str, einheiten: &[Wert], bereiche: &[Wert]) -> Ergebnis<bool> {
    for r in bereiche {
        let [a, b] = array(r)? else {
            return Err(Fehler::neu("Bereichspaar erwartet"));
        };
        let (Some(a), Some(b)) = (a.als_int(), b.als_int()) else {
            return Err(Fehler::neu("Ganzzahlbereich erwartet"));
        };
        if a < 0 || b < a || b as usize > inhalt.chars().count() {
            return Err(Fehler::neu("Bereich liegt außerhalb des Inhalts"));
        }
        let mut abgedeckt = vec![false; (b - a) as usize];
        for e in einheiten {
            let e = Einheit::von_wert(e)?;
            let x = a.max(e.von);
            let y = b.min(e.bis);
            if x >= y {
                continue;
            }
            for k in ["klasse", "vertrauen", "aktion"] {
                if matches!(feld(e.quelle, k)?, Wert::Null) {
                    return Ok(false);
                }
            }
            abgedeckt[(x - a) as usize..(y - a) as usize].fill(true);
        }
        if abschnitt(inhalt, a as usize, b as usize)
            .chars()
            .zip(abgedeckt)
            .any(|(z, gedeckt)| !gedeckt && !ist_leerraum(z))
        {
            return Ok(false);
        }
    }
    Ok(!bereiche.is_empty())
}

/// Sucht zuerst exakt, dann normalisiert und zuletzt als geordnete Absatzläufe.
pub fn projiziere(inhalt: &str, einheiten: &[Wert], mut stueck: &str, roh: &str) -> Ergebnis<Wert> {
    let fm = front_matter_laenge(roh);
    let mut meta_gezogen = false;
    if fm > 0 && !stueck.is_empty() {
        if let Some(k) = roh.find(stueck) {
            let k = roh[..k].chars().count();
            meta_gezogen = k < fm;
            stueck = abschnitt(stueck, fm.saturating_sub(k), usize::MAX);
        } else if let Treffer::Eindeutig((a, b)) = suche(roh, stueck)
            && a < fm
        {
            if b <= fm {
                return Ok(fehl("metadata_only"));
            }
            return match suche(inhalt, abschnitt(roh, fm, b)) {
                Treffer::Eindeutig(r) => ergebnis(einheiten, &[r]),
                Treffer::Mehrdeutig => Ok(fehl("ambiguous")),
                Treffer::Fehlt => Ok(fehl("unmapped")),
            };
        }
    }
    if trim(stueck).is_empty() {
        return Ok(fehl(if meta_gezogen {
            "metadata_only"
        } else {
            "unmapped"
        }));
    }
    match suche(inhalt, stueck) {
        Treffer::Eindeutig(r) => return ergebnis(einheiten, &[r]),
        Treffer::Mehrdeutig => return Ok(fehl("ambiguous")),
        Treffer::Fehlt => {}
    }
    let mut alle: Vec<Bereich> = Vec::new();
    let mut unsicher = false;
    let mut meta = false;
    let fm_text = abschnitt(roh, 0, fm);
    for lauf in laeufe(stueck) {
        match suche(inhalt, lauf) {
            Treffer::Eindeutig((a, b)) => {
                if alle.last().is_some_and(|&(_, ende)| {
                    a < ende || !trim(abschnitt(inhalt, ende, a)).is_empty()
                }) {
                    unsicher = true;
                } else {
                    alle.push((a, b));
                }
            }
            Treffer::Mehrdeutig => return Ok(fehl("ambiguous")),
            Treffer::Fehlt if !trim(lauf).is_empty() && fm_text.contains(lauf) => meta = true,
            Treffer::Fehlt => unsicher = true,
        }
    }
    if unsicher {
        return Ok(fehl("unmapped"));
    }
    if !alle.is_empty() {
        return ergebnis(einheiten, &alle);
    }
    Ok(fehl(if meta || meta_gezogen {
        "metadata_only"
    } else {
        "unmapped"
    }))
}
