//! Übersetzung der Muster in ein Programm und Ausführung mit Backtracking wie `sre` von CPython.
//!
//! Treffer sind der linkeste Anfang mit der ersten erfolgreichen Reihenfolge der Alternativen; gierige
//! Wiederholungen nehmen so viel wie möglich und geben zeichenweise zurück, genügsame nehmen so wenig wie möglich.

use super::parser::{self, Anker, Flags, Item, Kat, KlassenSpez, Knoten, Syntax};
use crate::python::text::{ist_dezimal, ist_leerraum};
use crate::text::klassen::{gleiche_faelle, hat_grossklein, ist_wort, klein_re};
use crate::vertrag::{Ergebnis, Fehler};

fn kat_passt(kat: Kat, z: char) -> bool {
    match kat {
        Kat::Ziffer => ist_dezimal(z),
        Kat::KeineZiffer => !ist_dezimal(z),
        Kat::Leer => ist_leerraum(z),
        Kat::KeinLeer => !ist_leerraum(z),
        Kat::Wort => ist_wort(z),
        Kat::KeinWort => !ist_wort(z),
    }
}

/// Zeichenklasse mit Bitkarte für Latin-1 und allgemeiner Prüfung darüber.
#[derive(Debug, Clone)]
pub struct Klasse {
    negiert: bool,
    /// Bei `re.I` und Klassen mit Groß-/Kleinzeichen wird vor dem Vergleich in Kleinschreibung umgewandelt.
    klein: bool,
    zeichen: Vec<char>,
    bereiche: Vec<(char, char)>,
    kategorien: Vec<Kat>,
    latin1: [bool; 256],
}

impl Klasse {
    fn neu(spez: &KlassenSpez, ignorecase: bool) -> Ergebnis<Self> {
        let mut zeichen = Vec::new();
        let mut bereiche = Vec::new();
        let mut kategorien = Vec::new();
        let mut klein = false;
        for item in &spez.items {
            match *item {
                Item::Kat(k) => kategorien.push(k),
                Item::Zeichen(c) if !ignorecase => zeichen.push(c),
                Item::Bereich(a, b) if !ignorecase => bereiche.push((a, b)),
                Item::Zeichen(c) => {
                    klein |= hat_grossklein(c);
                    zeichen.push(klein_re(c));
                    zeichen.extend_from_slice(gleiche_faelle(klein_re(c)));
                }
                Item::Bereich(a, b) => {
                    if (b as u32) - (a as u32) > 0x30000 {
                        return Err(Fehler::neu("Muster: zu großer Bereich mit re.I"));
                    }
                    for cp in (a as u32)..=(b as u32) {
                        let Some(c) = char::from_u32(cp) else {
                            continue;
                        };
                        klein |= hat_grossklein(c);
                        zeichen.push(klein_re(c));
                        zeichen.extend_from_slice(gleiche_faelle(klein_re(c)));
                    }
                }
            }
        }
        zeichen.sort_unstable();
        zeichen.dedup();
        let mut klasse = Klasse {
            negiert: spez.negiert,
            klein: ignorecase && klein,
            zeichen,
            bereiche,
            kategorien,
            latin1: [false; 256],
        };
        for cp in 0u32..256 {
            let c = char::from_u32(cp).unwrap_or('\0');
            klasse.latin1[cp as usize] = klasse.allgemein(c);
        }
        Ok(klasse)
    }

    fn allgemein(&self, z: char) -> bool {
        let c = if self.klein { klein_re(z) } else { z };
        let treffer = self.zeichen.binary_search(&c).is_ok()
            || self.bereiche.iter().any(|&(a, b)| a <= c && c <= b)
            || self.kategorien.iter().any(|&k| kat_passt(k, c));
        treffer != self.negiert
    }

    #[inline]
    fn passt(&self, z: char) -> bool {
        if (z as u32) < 256 {
            self.latin1[z as usize]
        } else {
            self.allgemein(z)
        }
    }
}

/// Ein Zeichen vergleichen.
#[derive(Debug, Clone)]
enum Einzel {
    Zeichen(char),
    /// `re.I`: Kleinschreibung des Eingabezeichens ist gleich.
    ZeichenKlein(char),
    /// `re.I` mit zusätzlichen Fallgleichheiten.
    ZeichenMenge(Box<[char]>),
    Beliebig,
    BeliebigAlles,
    Klasse(Box<Klasse>),
}

impl Einzel {
    #[inline]
    fn passt(&self, z: char) -> bool {
        match self {
            Einzel::Zeichen(c) => z == *c,
            Einzel::ZeichenKlein(c) => klein_re(z) == *c,
            Einzel::ZeichenMenge(menge) => menge.contains(&klein_re(z)),
            Einzel::Beliebig => z != '\n',
            Einzel::BeliebigAlles => true,
            Einzel::Klasse(k) => k.passt(z),
        }
    }
}

#[derive(Debug, Clone)]
enum Op {
    Einzel(Einzel),
    /// Wiederholung eines einzelnen Zeichens.
    Wdh {
        einzel: Einzel,
        min: u32,
        max: Option<u32>,
        gierig: bool,
    },
    Anker(Anker),
    /// Versuche zuerst `erst`, bei Misserfolg `dann`.
    Teilen {
        erst: usize,
        dann: usize,
    },
    Sprung(usize),
    /// Beginn einer Wiederholung mit zusammengesetztem Rumpf: Zähler und letzte Startposition zurücksetzen.
    SchleifeStart {
        reg: usize,
    },
    /// Entscheidung am Ende jedes Durchlaufs (wie `MAX_UNTIL`/`MIN_UNTIL` in `sre`).
    Schleife {
        reg: usize,
        min: u32,
        max: Option<u32>,
        gierig: bool,
        rumpf: usize,
        ende: usize,
    },
    Speichern(usize),
    Voraus {
        unter: usize,
        negativ: bool,
    },
    Zurueck {
        unter: usize,
        breite: usize,
        negativ: bool,
    },
    Treffer,
}

pub struct Programm {
    ops: Vec<Op>,
    unter: Vec<Vec<Op>>,
    pub gruppen: usize,
    schleifen: usize,
    erstes: Option<Erste>,
}

/// Zeichen, mit denen ein nicht leerer Treffer beginnen kann (Vorfilter der Suche).
struct Erste {
    latin1: [bool; 256],
    weitere: Vec<Einzel>,
}

impl Erste {
    fn neu(weitere: Vec<Einzel>) -> Self {
        let mut latin1 = [false; 256];
        for (cp, platz) in latin1.iter_mut().enumerate() {
            let z = char::from_u32(cp as u32).unwrap_or('\0');
            *platz = weitere.iter().any(|e| e.passt(z));
        }
        Self { latin1, weitere }
    }

    #[inline]
    fn passt(&self, z: char) -> bool {
        if (z as u32) < 256 {
            self.latin1[z as usize]
        } else {
            self.weitere.iter().any(|e| e.passt(z))
        }
    }
}

struct Uebersetzer {
    flags: Flags,
    unter: Vec<Vec<Op>>,
    schleifen: usize,
}

fn einzel_knoten(k: &Knoten) -> Option<&Knoten> {
    match k {
        Knoten::Zeichen(_) | Knoten::Beliebig | Knoten::Klasse(_) => Some(k),
        Knoten::Gruppe(inhalt, None) => einzel_knoten(inhalt),
        _ => None,
    }
}

impl Uebersetzer {
    fn einzel(&self, k: &Knoten) -> Ergebnis<Einzel> {
        Ok(match k {
            Knoten::Zeichen(c) => {
                if !self.flags.ignorecase || !hat_grossklein(*c) {
                    Einzel::Zeichen(*c)
                } else {
                    let lo = klein_re(*c);
                    let weitere = gleiche_faelle(lo);
                    if weitere.is_empty() {
                        Einzel::ZeichenKlein(lo)
                    } else {
                        let mut menge = vec![lo];
                        menge.extend_from_slice(weitere);
                        Einzel::ZeichenMenge(menge.into_boxed_slice())
                    }
                }
            }
            Knoten::Beliebig => {
                if self.flags.dotall {
                    Einzel::BeliebigAlles
                } else {
                    Einzel::Beliebig
                }
            }
            Knoten::Klasse(spez) => {
                Einzel::Klasse(Box::new(Klasse::neu(spez, self.flags.ignorecase)?))
            }
            _ => return Err(Fehler::neu("Muster: intern, kein Einzelzeichen")),
        })
    }

    /// Sammelt die möglichen Anfangszeichen in `aus`; liefert, ob das Muster leer passen kann.
    fn erste(&self, k: &Knoten, aus: &mut Vec<Einzel>) -> Ergebnis<bool> {
        Ok(match k {
            Knoten::Leer | Knoten::Anker(_) | Knoten::Voraus(..) | Knoten::Zurueck(..) => true,
            Knoten::Zeichen(_) | Knoten::Beliebig | Knoten::Klasse(_) => {
                aus.push(self.einzel(k)?);
                false
            }
            Knoten::Folge(teile) => {
                for t in teile {
                    if !self.erste(t, aus)? {
                        return Ok(false);
                    }
                }
                true
            }
            Knoten::Wahl(zweige) => {
                let mut leer = false;
                for z in zweige {
                    leer |= self.erste(z, aus)?;
                }
                leer
            }
            Knoten::Gruppe(inhalt, _) => self.erste(inhalt, aus)?,
            Knoten::Wdh { inhalt, min, .. } => self.erste(inhalt, aus)? || *min == 0,
        })
    }

    fn unterprogramm(&mut self, k: &Knoten) -> Ergebnis<usize> {
        if parser::hat_erfassung(k) {
            return Err(Fehler::neu(
                "Muster: Erfassungsgruppen in Lookaround sind nicht unterstützt",
            ));
        }
        let mut ops = Vec::new();
        self.knoten(k, &mut ops)?;
        ops.push(Op::Treffer);
        self.unter.push(ops);
        Ok(self.unter.len() - 1)
    }

    fn knoten(&mut self, k: &Knoten, ops: &mut Vec<Op>) -> Ergebnis<()> {
        match k {
            Knoten::Leer => {}
            Knoten::Zeichen(_) | Knoten::Beliebig | Knoten::Klasse(_) => {
                ops.push(Op::Einzel(self.einzel(k)?));
            }
            Knoten::Folge(teile) => {
                for t in teile {
                    self.knoten(t, ops)?;
                }
            }
            Knoten::Wahl(zweige) => {
                let mut sprung_enden = Vec::new();
                for (i, zweig) in zweige.iter().enumerate() {
                    if i + 1 < zweige.len() {
                        let teilen = ops.len();
                        ops.push(Op::Teilen {
                            erst: teilen + 1,
                            dann: usize::MAX,
                        });
                        self.knoten(zweig, ops)?;
                        sprung_enden.push(ops.len());
                        ops.push(Op::Sprung(usize::MAX));
                        let weiter = ops.len();
                        ops[teilen] = Op::Teilen {
                            erst: teilen + 1,
                            dann: weiter,
                        };
                    } else {
                        self.knoten(zweig, ops)?;
                    }
                }
                let ende = ops.len();
                for s in sprung_enden {
                    ops[s] = Op::Sprung(ende);
                }
            }
            Knoten::Gruppe(inhalt, None) => self.knoten(inhalt, ops)?,
            Knoten::Gruppe(inhalt, Some(nr)) => {
                ops.push(Op::Speichern(2 * nr));
                self.knoten(inhalt, ops)?;
                ops.push(Op::Speichern(2 * nr + 1));
            }
            Knoten::Anker(a) => ops.push(Op::Anker(*a)),
            Knoten::Voraus(inhalt, negativ) => {
                let unter = self.unterprogramm(inhalt)?;
                ops.push(Op::Voraus {
                    unter,
                    negativ: *negativ,
                });
            }
            Knoten::Zurueck(inhalt, negativ) => {
                let breite = parser::breite(inhalt)
                    .ok_or_else(|| Fehler::neu("Muster: Lookbehind braucht feste Breite"))?;
                let unter = self.unterprogramm(inhalt)?;
                ops.push(Op::Zurueck {
                    unter,
                    breite,
                    negativ: *negativ,
                });
            }
            Knoten::Wdh {
                inhalt,
                min,
                max,
                gierig,
            } => {
                if let Some(einzel) = einzel_knoten(inhalt) {
                    let einzel = self.einzel(einzel)?;
                    ops.push(Op::Wdh {
                        einzel,
                        min: *min,
                        max: *max,
                        gierig: *gierig,
                    });
                } else {
                    self.komplexe_wiederholung(inhalt, *min, *max, *gierig, ops)?;
                }
            }
        }
        Ok(())
    }

    /// Wiederholung mit zusammengesetztem Rumpf. Ein leerer Durchlauf beendet die Schleife wie in `sre`
    /// (kein weiterer Durchlauf ab derselben Position), nachdem die Mindestzahl erfüllt ist.
    fn komplexe_wiederholung(
        &mut self,
        inhalt: &Knoten,
        min: u32,
        max: Option<u32>,
        gierig: bool,
        ops: &mut Vec<Op>,
    ) -> Ergebnis<()> {
        let reg = self.schleifen;
        self.schleifen += 1;
        ops.push(Op::SchleifeStart { reg });
        let pruefe = ops.len();
        ops.push(Op::Sprung(0));
        self.knoten(inhalt, ops)?;
        ops.push(Op::Sprung(pruefe));
        let ende = ops.len();
        ops[pruefe] = Op::Schleife {
            reg,
            min,
            max,
            gierig,
            rumpf: pruefe + 1,
            ende,
        };
        Ok(())
    }
}

pub fn uebersetze(syntax: &Syntax) -> Ergebnis<Programm> {
    let mut u = Uebersetzer {
        flags: syntax.flags,
        unter: Vec::new(),
        schleifen: 0,
    };
    let mut ops = Vec::new();
    u.knoten(&syntax.wurzel, &mut ops)?;
    ops.push(Op::Treffer);
    let mut weitere = Vec::new();
    let erstes = (!u.erste(&syntax.wurzel, &mut weitere)?).then(|| Erste::neu(weitere));
    Ok(Programm {
        ops,
        unter: u.unter,
        gruppen: syntax.gruppen,
        schleifen: u.schleifen,
        erstes,
    })
}

/// Treffer mit Spannen in Zeichenpositionen (Index 0 ist der ganze Treffer).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Treffer {
    pub gruppen: Vec<Option<(usize, usize)>>,
    /// Nummer der zuletzt geschlossenen Erfassungsgruppe (`Match.lastindex`).
    pub letzte: Option<usize>,
}

impl Treffer {
    pub fn start(&self) -> usize {
        self.gruppen[0].map_or(0, |g| g.0)
    }

    pub fn ende(&self) -> usize {
        self.gruppen[0].map_or(0, |g| g.1)
    }

    pub fn gruppe(&self, nr: usize) -> Option<(usize, usize)> {
        self.gruppen.get(nr).copied().flatten()
    }
}

enum Rueck {
    Alternative {
        pc: usize,
        pos: usize,
    },
    Slot {
        slot: usize,
        alt: Option<usize>,
        letzte_alt: Option<usize>,
    },
    Reg {
        reg: usize,
        alt: (u32, Option<usize>),
    },
    /// Genügsame Schleife: der nächste Durchlauf, falls das Ende scheitert.
    Weiter {
        reg: usize,
        rumpf: usize,
        pos: usize,
    },
    Gierig {
        pc: usize,
        min_pos: usize,
        aktuell: usize,
    },
    Genuegsam {
        pc: usize,
        einzel_pc: usize,
        pos: usize,
        anzahl: u32,
    },
}

struct Zustand<'a> {
    text: &'a [char],
    programm: &'a Programm,
    slots: Vec<Option<usize>>,
    letzte: Option<usize>,
    /// Zähler und Startposition des letzten Durchlaufs je Schleife.
    regs: Vec<(u32, Option<usize>)>,
    /// Wiederverwendbare Rücksprung-Stapel (einer je geschachtelten Aufruf).
    pool: Vec<Vec<Rueck>>,
}

impl<'a> Zustand<'a> {
    fn neu(text: &'a [char], programm: &'a Programm) -> Self {
        Self {
            text,
            programm,
            slots: vec![None; 2 * (programm.gruppen + 1)],
            letzte: None,
            regs: vec![(0, None); programm.schleifen],
            pool: Vec::new(),
        }
    }

    fn zuruecksetzen(&mut self) {
        self.slots.fill(None);
        self.letzte = None;
        self.regs.fill((0, None));
    }
}

fn ist_wort_an(text: &[char], pos: usize) -> bool {
    pos < text.len() && ist_wort(text[pos])
}

fn anker_passt(anker: Anker, text: &[char], pos: usize) -> bool {
    let n = text.len();
    match anker {
        Anker::TextAnfang => pos == 0,
        Anker::TextEnde => pos == n,
        Anker::ZeileAnfang => pos == 0 || text[pos - 1] == '\n',
        Anker::ZeileEnde => pos == n || text[pos] == '\n',
        Anker::EndeOderLetzterUmbruch => pos == n || (pos + 1 == n && text[pos] == '\n'),
        Anker::Wortgrenze | Anker::KeineWortgrenze => {
            if n == 0 {
                // Python 3.14: `\b` passt nie auf leeren Text, `\B` immer.
                return anker == Anker::KeineWortgrenze;
            }
            let davor = pos > 0 && ist_wort(text[pos - 1]);
            let danach = ist_wort_an(text, pos);
            (davor != danach) == (anker == Anker::Wortgrenze)
        }
    }
}

/// Bedingungen für einen Treffer auf oberster Ebene.
#[derive(Clone, Copy)]
struct Ziel {
    /// Treffer müssen hinter dieser Position enden (`must_advance` bei Folgetreffern).
    nicht_leer_ab: Option<usize>,
    /// Treffer müssen am Textende enden (`fullmatch`).
    bis_ende: bool,
}

impl Zustand<'_> {
    fn setze_slot(&mut self, stapel: &mut Vec<Rueck>, slot: usize, pos: usize) {
        stapel.push(Rueck::Slot {
            slot,
            alt: self.slots[slot],
            letzte_alt: self.letzte,
        });
        self.slots[slot] = Some(pos);
        if slot % 2 == 1 {
            self.letzte = Some(slot / 2);
        }
    }

    fn ausfuehren(&mut self, ops: &[Op], start: usize, ziel: Option<Ziel>) -> Option<usize> {
        let mut stapel = self.pool.pop().unwrap_or_default();
        let ergebnis = self.ausfuehren_mit(ops, start, ziel, &mut stapel);
        stapel.clear();
        self.pool.push(stapel);
        ergebnis
    }

    fn ausfuehren_mit(
        &mut self,
        ops: &[Op],
        start: usize,
        ziel: Option<Ziel>,
        stapel: &mut Vec<Rueck>,
    ) -> Option<usize> {
        let text = self.text;
        let n = text.len();
        let (mut pc, mut pos) = (0usize, start);
        loop {
            let fehl = match &ops[pc] {
                Op::Einzel(e) => {
                    if pos < n && e.passt(text[pos]) {
                        pos += 1;
                        pc += 1;
                        false
                    } else {
                        true
                    }
                }
                Op::Wdh {
                    einzel,
                    min,
                    max,
                    gierig,
                } => {
                    let mut p = pos;
                    let mut anzahl = 0u32;
                    while anzahl < *min && p < n && einzel.passt(text[p]) {
                        p += 1;
                        anzahl += 1;
                    }
                    if anzahl < *min {
                        true
                    } else if *gierig {
                        let mut hoechst = p;
                        let mut c = anzahl;
                        while max.is_none_or(|m| c < m)
                            && hoechst < n
                            && einzel.passt(text[hoechst])
                        {
                            hoechst += 1;
                            c += 1;
                        }
                        if hoechst > p {
                            stapel.push(Rueck::Gierig {
                                pc: pc + 1,
                                min_pos: p,
                                aktuell: hoechst,
                            });
                        }
                        pos = hoechst;
                        pc += 1;
                        false
                    } else {
                        stapel.push(Rueck::Genuegsam {
                            pc: pc + 1,
                            einzel_pc: pc,
                            pos: p,
                            anzahl,
                        });
                        pos = p;
                        pc += 1;
                        false
                    }
                }
                Op::Anker(a) => {
                    if anker_passt(*a, text, pos) {
                        pc += 1;
                        false
                    } else {
                        true
                    }
                }
                Op::Teilen { erst, dann } => {
                    stapel.push(Rueck::Alternative { pc: *dann, pos });
                    pc = *erst;
                    false
                }
                Op::Sprung(ziel_pc) => {
                    pc = *ziel_pc;
                    false
                }
                Op::SchleifeStart { reg } => {
                    stapel.push(Rueck::Reg {
                        reg: *reg,
                        alt: self.regs[*reg],
                    });
                    self.regs[*reg] = (0, None);
                    pc += 1;
                    false
                }
                Op::Schleife {
                    reg,
                    min,
                    max,
                    gierig,
                    rumpf,
                    ende,
                } => {
                    let (anzahl, letzte) = self.regs[*reg];
                    if anzahl < *min {
                        stapel.push(Rueck::Reg {
                            reg: *reg,
                            alt: (anzahl, letzte),
                        });
                        self.regs[*reg] = (anzahl + 1, letzte);
                        pc = *rumpf;
                    } else if !(max.is_none_or(|m| anzahl < m) && letzte != Some(pos)) {
                        pc = *ende;
                    } else if *gierig {
                        stapel.push(Rueck::Alternative { pc: *ende, pos });
                        stapel.push(Rueck::Reg {
                            reg: *reg,
                            alt: (anzahl, letzte),
                        });
                        self.regs[*reg] = (anzahl + 1, Some(pos));
                        pc = *rumpf;
                    } else {
                        stapel.push(Rueck::Weiter {
                            reg: *reg,
                            rumpf: *rumpf,
                            pos,
                        });
                        pc = *ende;
                    }
                    false
                }
                Op::Speichern(slot) => {
                    self.setze_slot(stapel, *slot, pos);
                    pc += 1;
                    false
                }
                Op::Voraus { unter, negativ } => {
                    let programm = self.programm;
                    let gefunden = self
                        .ausfuehren(&programm.unter[*unter], pos, None)
                        .is_some();
                    if gefunden != *negativ {
                        pc += 1;
                        false
                    } else {
                        true
                    }
                }
                Op::Zurueck {
                    unter,
                    breite,
                    negativ,
                } => {
                    let gefunden = pos >= *breite && {
                        let programm = self.programm;
                        self.ausfuehren(&programm.unter[*unter], pos - breite, None)
                            .is_some()
                    };
                    if gefunden != *negativ {
                        pc += 1;
                        false
                    } else {
                        true
                    }
                }
                Op::Treffer => match ziel {
                    Some(z) if z.bis_ende && pos != n => true,
                    Some(z) if z.nicht_leer_ab == Some(pos) => true,
                    _ => return Some(pos),
                },
            };
            if !fehl {
                continue;
            }
            // Rücksprung zur jüngsten Alternative.
            loop {
                match stapel.pop() {
                    None => return None,
                    Some(Rueck::Alternative { pc: p, pos: q }) => {
                        pc = p;
                        pos = q;
                        break;
                    }
                    Some(Rueck::Slot {
                        slot,
                        alt,
                        letzte_alt,
                    }) => {
                        self.slots[slot] = alt;
                        self.letzte = letzte_alt;
                    }
                    Some(Rueck::Reg { reg, alt }) => self.regs[reg] = alt,
                    Some(Rueck::Weiter { reg, rumpf, pos: q }) => {
                        let (anzahl, letzte) = self.regs[reg];
                        stapel.push(Rueck::Reg {
                            reg,
                            alt: (anzahl, letzte),
                        });
                        self.regs[reg] = (anzahl + 1, Some(q));
                        pc = rumpf;
                        pos = q;
                        break;
                    }
                    Some(Rueck::Gierig {
                        pc: p,
                        min_pos,
                        aktuell,
                    }) => {
                        let neu = aktuell - 1;
                        if neu > min_pos {
                            stapel.push(Rueck::Gierig {
                                pc: p,
                                min_pos,
                                aktuell: neu,
                            });
                        }
                        pc = p;
                        pos = neu;
                        break;
                    }
                    Some(Rueck::Genuegsam {
                        pc: p,
                        einzel_pc,
                        pos: q,
                        anzahl,
                    }) => {
                        let Op::Wdh { einzel, max, .. } = &ops[einzel_pc] else {
                            unreachable!()
                        };
                        if max.is_none_or(|m| anzahl < m) && q < n && einzel.passt(text[q]) {
                            stapel.push(Rueck::Genuegsam {
                                pc: p,
                                einzel_pc,
                                pos: q + 1,
                                anzahl: anzahl + 1,
                            });
                            pc = p;
                            pos = q + 1;
                            break;
                        }
                    }
                }
            }
        }
    }
}

impl Programm {
    /// Ein Treffer genau ab `start` mit bereits angelegtem Zustand.
    fn versuche(&self, z: &mut Zustand<'_>, start: usize, ziel: Ziel) -> Option<Treffer> {
        z.zuruecksetzen();
        let ende = z.ausfuehren(&self.ops, start, Some(ziel))?;
        let mut gruppen = Vec::with_capacity(self.gruppen + 1);
        gruppen.push(Some((start, ende)));
        for g in 1..=self.gruppen {
            gruppen.push(match (z.slots[2 * g], z.slots[2 * g + 1]) {
                (Some(a), Some(b)) => Some((a, b)),
                _ => None,
            });
        }
        Some(Treffer {
            gruppen,
            letzte: z.letzte,
        })
    }

    pub fn beginnt_bei(&self, text: &[char], start: usize) -> Option<Treffer> {
        if start > text.len() {
            return None;
        }
        let mut z = Zustand::neu(text, self);
        self.versuche(
            &mut z,
            start,
            Ziel {
                nicht_leer_ab: None,
                bis_ende: false,
            },
        )
    }

    pub fn ganz(&self, text: &[char]) -> Option<Treffer> {
        let mut z = Zustand::neu(text, self);
        self.versuche(
            &mut z,
            0,
            Ziel {
                nicht_leer_ab: None,
                bis_ende: true,
            },
        )
    }

    /// Suche ab `start`; `nicht_leer` verlangt, dass ein Treffer ab `start` nicht leer ist.
    pub fn suche_ab(&self, text: &[char], start: usize, nicht_leer: bool) -> Option<Treffer> {
        let n = text.len();
        let mut z = Zustand::neu(text, self);
        let mut pos = start;
        while pos <= n {
            if let Some(erstes) = &self.erstes {
                while pos < n && !erstes.passt(text[pos]) {
                    pos += 1;
                }
                if pos >= n {
                    return None;
                }
            }
            let ziel = Ziel {
                nicht_leer_ab: (nicht_leer && pos == start).then_some(pos),
                bis_ende: false,
            };
            if let Some(t) = self.versuche(&mut z, pos, ziel) {
                return Some(t);
            }
            pos += 1;
        }
        None
    }
}
