//! Parser für die Untermenge der Python-`re`-Syntax, die die Vertrauensmuster brauchen.
//!
//! Unterstützt: Zeichen, `.`, Klassen mit Bereichen und `\d \D \s \S \w \W`, Gruppen (auch ohne Erfassung),
//! Alternativen, Wiederholungen `* + ? {m,n}` (gierig und genügsam), Anker `^ $ \A \Z \b \B` und
//! Lookahead/Lookbehind ohne Erfassungsgruppen. Alles andere (Rückverweise, benannte Gruppen, besitzergreifende
//! Wiederholungen) ist ein Fehler, damit kein Muster still anders rechnet.

use crate::vertrag::{Ergebnis, Fehler};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Flags {
    pub ignorecase: bool,
    pub multiline: bool,
    pub dotall: bool,
}

impl Flags {
    pub const KEINE: Flags = Flags {
        ignorecase: false,
        multiline: false,
        dotall: false,
    };
    pub const I: Flags = Flags {
        ignorecase: true,
        multiline: false,
        dotall: false,
    };
    pub const M: Flags = Flags {
        ignorecase: false,
        multiline: true,
        dotall: false,
    };
    pub const S: Flags = Flags {
        ignorecase: false,
        multiline: false,
        dotall: true,
    };
    pub const IM: Flags = Flags {
        ignorecase: true,
        multiline: true,
        dotall: false,
    };
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kat {
    Ziffer,
    KeineZiffer,
    Leer,
    KeinLeer,
    Wort,
    KeinWort,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Item {
    Zeichen(char),
    Bereich(char, char),
    Kat(Kat),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KlassenSpez {
    pub negiert: bool,
    pub items: Vec<Item>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Anker {
    TextAnfang,
    TextEnde,
    ZeileAnfang,
    ZeileEnde,
    /// `$` ohne MULTILINE: Ende oder vor dem letzten Zeilenumbruch.
    EndeOderLetzterUmbruch,
    Wortgrenze,
    KeineWortgrenze,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Knoten {
    Leer,
    Zeichen(char),
    Beliebig,
    Klasse(KlassenSpez),
    Folge(Vec<Knoten>),
    Wahl(Vec<Knoten>),
    Gruppe(Box<Knoten>, Option<usize>),
    Wdh {
        inhalt: Box<Knoten>,
        min: u32,
        max: Option<u32>,
        gierig: bool,
    },
    Anker(Anker),
    Voraus(Box<Knoten>, bool),
    Zurueck(Box<Knoten>, bool),
}

pub struct Syntax {
    pub wurzel: Knoten,
    pub gruppen: usize,
    pub flags: Flags,
}

struct Parser<'a> {
    z: &'a [char],
    pos: usize,
    flags: Flags,
    gruppen: usize,
}

fn fehler(text: &str) -> Fehler {
    Fehler::neu(format!("Muster: {text}"))
}

pub fn parse(muster: &str, flags: Flags) -> Ergebnis<Syntax> {
    let z: Vec<char> = muster.chars().collect();
    let mut p = Parser {
        z: &z,
        pos: 0,
        flags,
        gruppen: 0,
    };
    p.globale_flags();
    let wurzel = p.wahl()?;
    if p.pos < z.len() {
        return Err(fehler("unerwartete schließende Klammer"));
    }
    Ok(Syntax {
        wurzel,
        gruppen: p.gruppen,
        flags: p.flags,
    })
}

impl Parser<'_> {
    fn schau(&self) -> Option<char> {
        self.z.get(self.pos).copied()
    }

    fn schau_n(&self, n: usize) -> Option<char> {
        self.z.get(self.pos + n).copied()
    }

    fn nimm(&mut self) -> Option<char> {
        let c = self.schau();
        if c.is_some() {
            self.pos += 1;
        }
        c
    }

    fn folgt(&self, text: &str) -> bool {
        text.chars()
            .enumerate()
            .all(|(i, c)| self.schau_n(i) == Some(c))
    }

    /// `(?ims)` am Anfang des Musters (wie Python 3.11+: globale Schalter nur dort).
    fn globale_flags(&mut self) {
        while self.folgt("(?") {
            let mut i = 2;
            let mut neu = self.flags;
            let mut gelesen = false;
            while let Some(c) = self.schau_n(i) {
                match c {
                    'i' => neu.ignorecase = true,
                    'm' => neu.multiline = true,
                    's' => neu.dotall = true,
                    'u' => {}
                    _ => break,
                }
                gelesen = true;
                i += 1;
            }
            if gelesen && self.schau_n(i) == Some(')') {
                self.flags = neu;
                self.pos += i + 1;
            } else {
                break;
            }
        }
    }

    fn wahl(&mut self) -> Ergebnis<Knoten> {
        let mut zweige = vec![self.folge()?];
        while self.schau() == Some('|') {
            self.pos += 1;
            zweige.push(self.folge()?);
        }
        Ok(if zweige.len() == 1 {
            zweige.remove(0)
        } else {
            Knoten::Wahl(zweige)
        })
    }

    fn folge(&mut self) -> Ergebnis<Knoten> {
        let mut teile = Vec::new();
        while let Some(c) = self.schau() {
            if c == '|' || c == ')' {
                break;
            }
            let atom = self.atom()?;
            let atom = self.wiederholung(atom)?;
            teile.push(atom);
        }
        Ok(match teile.len() {
            0 => Knoten::Leer,
            1 => teile.remove(0),
            _ => Knoten::Folge(teile),
        })
    }

    fn zahl(&mut self) -> Option<u32> {
        let start = self.pos;
        let mut wert: u32 = 0;
        while let Some(c) = self.schau().filter(char::is_ascii_digit) {
            wert = wert.checked_mul(10)?.checked_add(c as u32 - '0' as u32)?;
            self.pos += 1;
        }
        (self.pos > start).then_some(wert)
    }

    /// Liest `{m}`, `{m,}`, `{,n}` oder `{m,n}`; sonst bleibt die Klammer ein Zeichen.
    fn begrenzung(&mut self) -> Option<(u32, Option<u32>)> {
        let start = self.pos;
        self.pos += 1;
        let min = self.zahl();
        let ergebnis = if self.schau() == Some(',') {
            self.pos += 1;
            let max = self.zahl();
            (min.unwrap_or(0), max)
        } else if let Some(m) = min {
            (m, Some(m))
        } else {
            self.pos = start;
            return None;
        };
        if self.schau() == Some('}') {
            self.pos += 1;
            Some(ergebnis)
        } else {
            self.pos = start;
            None
        }
    }

    fn begrenzung_folgt(&mut self) -> bool {
        let gemerkt = self.pos;
        let ist = self.begrenzung().is_some();
        self.pos = gemerkt;
        ist
    }

    fn wiederholung(&mut self, atom: Knoten) -> Ergebnis<Knoten> {
        let (min, max) = match self.schau() {
            Some('*') => {
                self.pos += 1;
                (0, None)
            }
            Some('+') => {
                self.pos += 1;
                (1, None)
            }
            Some('?') => {
                self.pos += 1;
                (0, Some(1))
            }
            Some('{') => match self.begrenzung() {
                Some(grenzen) => grenzen,
                None => return Ok(atom),
            },
            _ => return Ok(atom),
        };
        if max.is_some_and(|m| m < min) {
            return Err(fehler("Obergrenze kleiner als Untergrenze"));
        }
        if matches!(atom, Knoten::Anker(_)) {
            return Err(fehler("nichts zu wiederholen"));
        }
        let gierig = if self.schau() == Some('?') {
            self.pos += 1;
            false
        } else {
            true
        };
        if matches!(self.schau(), Some('*' | '+' | '?'))
            || (self.schau() == Some('{') && self.begrenzung_folgt())
        {
            return Err(fehler("mehrfache Wiederholung"));
        }
        Ok(Knoten::Wdh {
            inhalt: Box::new(atom),
            min,
            max,
            gierig,
        })
    }

    fn atom(&mut self) -> Ergebnis<Knoten> {
        let c = self.nimm().ok_or_else(|| fehler("unerwartetes Ende"))?;
        match c {
            '(' => self.gruppe(),
            '[' => self.klasse(),
            '.' => Ok(Knoten::Beliebig),
            '^' => Ok(Knoten::Anker(if self.flags.multiline {
                Anker::ZeileAnfang
            } else {
                Anker::TextAnfang
            })),
            '$' => Ok(Knoten::Anker(if self.flags.multiline {
                Anker::ZeileEnde
            } else {
                Anker::EndeOderLetzterUmbruch
            })),
            '\\' => self.maskiert(),
            '*' | '+' | '?' => Err(fehler("nichts zu wiederholen")),
            c => Ok(Knoten::Zeichen(c)),
        }
    }

    fn gruppe(&mut self) -> Ergebnis<Knoten> {
        let mut erfassung = None;
        let mut blick: Option<(bool, bool)> = None;
        if self.schau() == Some('?') {
            self.pos += 1;
            match self.nimm() {
                Some(':') => {}
                Some('=') => blick = Some((true, false)),
                Some('!') => blick = Some((true, true)),
                Some('<') => match self.nimm() {
                    Some('=') => blick = Some((false, false)),
                    Some('!') => blick = Some((false, true)),
                    _ => return Err(fehler("nicht unterstützte Gruppenart")),
                },
                _ => return Err(fehler("nicht unterstützte Gruppenart")),
            }
        } else {
            self.gruppen += 1;
            erfassung = Some(self.gruppen);
        }
        let innen = self.wahl()?;
        if self.nimm() != Some(')') {
            return Err(fehler("fehlende schließende Klammer"));
        }
        match blick {
            None => Ok(Knoten::Gruppe(Box::new(innen), erfassung)),
            Some((voraus, negativ)) => {
                let innen = Box::new(innen);
                Ok(if voraus {
                    Knoten::Voraus(innen, negativ)
                } else {
                    Knoten::Zurueck(innen, negativ)
                })
            }
        }
    }

    fn hex(&mut self, stellen: usize) -> Ergebnis<char> {
        let mut wert = 0u32;
        for _ in 0..stellen {
            let d = self
                .nimm()
                .and_then(|c| c.to_digit(16))
                .ok_or_else(|| fehler("ungültige Hex-Escape-Sequenz"))?;
            wert = wert
                .checked_mul(16)
                .ok_or_else(|| fehler("ungültiger Codepunkt"))?
                + d;
        }
        char::from_u32(wert).ok_or_else(|| fehler("ungültiger Codepunkt"))
    }

    /// Escape, das ein einzelnes Zeichen bedeutet; `None`, wenn es keines ist.
    fn zeichen_escape(&mut self, c: char) -> Ergebnis<Option<char>> {
        Ok(Some(match c {
            'n' => '\n',
            't' => '\t',
            'r' => '\r',
            'f' => '\u{c}',
            'v' => '\u{b}',
            'a' => '\u{7}',
            '0' => '\0',
            'x' => self.hex(2)?,
            'u' => self.hex(4)?,
            'U' => self.hex(8)?,
            c if !c.is_ascii_alphanumeric() => c,
            _ => return Ok(None),
        }))
    }

    fn kategorie(c: char) -> Option<Kat> {
        Some(match c {
            'd' => Kat::Ziffer,
            'D' => Kat::KeineZiffer,
            's' => Kat::Leer,
            'S' => Kat::KeinLeer,
            'w' => Kat::Wort,
            'W' => Kat::KeinWort,
            _ => return None,
        })
    }

    fn maskiert(&mut self) -> Ergebnis<Knoten> {
        let c = self.nimm().ok_or_else(|| fehler("Escape am Ende"))?;
        if let Some(k) = Self::kategorie(c) {
            return Ok(Knoten::Klasse(KlassenSpez {
                negiert: false,
                items: vec![Item::Kat(k)],
            }));
        }
        match c {
            'b' => Ok(Knoten::Anker(Anker::Wortgrenze)),
            'B' => Ok(Knoten::Anker(Anker::KeineWortgrenze)),
            'A' => Ok(Knoten::Anker(Anker::TextAnfang)),
            'Z' => Ok(Knoten::Anker(Anker::TextEnde)),
            _ => match self.zeichen_escape(c)? {
                Some(z) => Ok(Knoten::Zeichen(z)),
                None => Err(fehler(&format!("nicht unterstütztes Escape \\{c}"))),
            },
        }
    }

    fn klassen_zeichen(&mut self) -> Ergebnis<Item> {
        let c = self
            .nimm()
            .ok_or_else(|| fehler("Klasse nicht geschlossen"))?;
        if c != '\\' {
            return Ok(Item::Zeichen(c));
        }
        let e = self.nimm().ok_or_else(|| fehler("Escape am Ende"))?;
        if let Some(k) = Self::kategorie(e) {
            return Ok(Item::Kat(k));
        }
        if e == 'b' {
            return Ok(Item::Zeichen('\u{8}'));
        }
        match self.zeichen_escape(e)? {
            Some(z) => Ok(Item::Zeichen(z)),
            None => Err(fehler(&format!(
                "nicht unterstütztes Escape \\{e} in Klasse"
            ))),
        }
    }

    fn klasse(&mut self) -> Ergebnis<Knoten> {
        let negiert = self.schau() == Some('^');
        if negiert {
            self.pos += 1;
        }
        let mut items = Vec::new();
        let mut erster = true;
        loop {
            let c = self
                .schau()
                .ok_or_else(|| fehler("Klasse nicht geschlossen"))?;
            if c == ']' && !erster {
                self.pos += 1;
                break;
            }
            erster = false;
            let von = match self.klassen_zeichen()? {
                Item::Zeichen(z) => z,
                kategorie => {
                    items.push(kategorie);
                    continue;
                }
            };
            if self.schau() == Some('-') && self.schau_n(1).is_some_and(|n| n != ']') {
                self.pos += 1;
                match self.klassen_zeichen()? {
                    Item::Zeichen(bis) if bis >= von => items.push(Item::Bereich(von, bis)),
                    Item::Zeichen(_) => return Err(fehler("ungültiger Bereich")),
                    _ => return Err(fehler("Kategorie als Bereichsende")),
                }
            } else {
                items.push(Item::Zeichen(von));
            }
        }
        Ok(Knoten::Klasse(KlassenSpez { negiert, items }))
    }
}

/// Feste Breite eines Musters für Lookbehind (`None` bei veränderlicher Breite).
pub fn breite(k: &Knoten) -> Option<usize> {
    match k {
        Knoten::Leer | Knoten::Anker(_) | Knoten::Voraus(..) | Knoten::Zurueck(..) => Some(0),
        Knoten::Zeichen(_) | Knoten::Beliebig | Knoten::Klasse(_) => Some(1),
        Knoten::Folge(teile) => teile.iter().map(breite).sum(),
        Knoten::Wahl(zweige) => {
            let erste = breite(&zweige[0])?;
            zweige
                .iter()
                .all(|z| breite(z) == Some(erste))
                .then_some(erste)
        }
        Knoten::Gruppe(inhalt, _) => breite(inhalt),
        Knoten::Wdh {
            inhalt, min, max, ..
        } => {
            if Some(*min) == *max {
                breite(inhalt).map(|b| b * *min as usize)
            } else {
                None
            }
        }
    }
}

/// Gibt es Erfassungsgruppen innerhalb des Knotens?
pub fn hat_erfassung(k: &Knoten) -> bool {
    match k {
        Knoten::Gruppe(_, Some(_)) => true,
        Knoten::Gruppe(inhalt, None) | Knoten::Voraus(inhalt, _) | Knoten::Zurueck(inhalt, _) => {
            hat_erfassung(inhalt)
        }
        Knoten::Folge(teile) | Knoten::Wahl(teile) => teile.iter().any(hat_erfassung),
        Knoten::Wdh { inhalt, .. } => hat_erfassung(inhalt),
        _ => false,
    }
}
