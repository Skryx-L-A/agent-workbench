//! Nachbildung von Python-`re` (Backtracking, Unicode-Zeichenklassen von CPython 3.14).
//!
//! Rust-`regex` kennt weder Lookaround noch Pythons `\w`, `\b`, `$` und `re.I`. Dieses Modul übersetzt die
//! Muster der Vertrauensregeln einmal in ein Programm und rechnet auf Zeichenfeldern (`&[char]`),
//! damit alle Positionen wie in Python Codepunkte zählen.

mod parser;
mod vm;

pub use parser::Flags;
pub use vm::Treffer;

use crate::vertrag::Ergebnis;

/// Text als Codepunktfeld für Treffer-Positionen.
pub fn zeichen(text: &str) -> Vec<char> {
    text.chars().collect()
}

/// `text[von:bis]` als Zeichenkette.
pub fn schnitt(text: &[char], von: usize, bis: usize) -> String {
    text[von..bis].iter().collect()
}

/// Ein übersetztes Muster.
pub struct Regex {
    programm: vm::Programm,
}

impl Regex {
    pub fn neu(muster: &str) -> Ergebnis<Regex> {
        Self::mit_flags(muster, Flags::KEINE)
    }

    pub fn mit_flags(muster: &str, flags: Flags) -> Ergebnis<Regex> {
        let syntax = parser::parse(muster, flags)?;
        Ok(Regex {
            programm: vm::uebersetze(&syntax)?,
        })
    }

    /// Anzahl der Erfassungsgruppen ohne Gruppe 0.
    pub fn gruppen(&self) -> usize {
        self.programm.gruppen
    }

    /// `pattern.search(text)`.
    pub fn suche(&self, text: &[char]) -> Option<Treffer> {
        self.programm.suche_ab(text, 0, false)
    }

    /// `pattern.search(text, pos)`; `pos` hinter dem Ende zählt wie das Ende.
    pub fn suche_ab(&self, text: &[char], pos: usize) -> Option<Treffer> {
        self.programm.suche_ab(text, pos.min(text.len()), false)
    }

    /// `pattern.match(text, pos)`; `pos` hinter dem Ende zählt wie das Ende.
    pub fn beginnt_bei(&self, text: &[char], pos: usize) -> Option<Treffer> {
        self.programm.beginnt_bei(text, pos.min(text.len()))
    }

    /// `pattern.fullmatch(text)`.
    pub fn ganz(&self, text: &[char]) -> Option<Treffer> {
        self.programm.ganz(text)
    }

    /// `pattern.finditer(text)`: nicht überlappend, leere Treffer rücken vor wie ab Python 3.7.
    pub fn alle(&self, text: &[char]) -> Vec<Treffer> {
        let mut treffer = Vec::new();
        let (mut pos, mut nicht_leer) = (0, false);
        while pos <= text.len() {
            let Some(t) = self.programm.suche_ab(text, pos, nicht_leer) else {
                break;
            };
            (pos, nicht_leer) = (t.ende(), t.ende() == t.start());
            treffer.push(t);
        }
        treffer
    }

    /// `pattern.findall(text)` für ein Muster ohne Gruppen oder mit einer Gruppe.
    pub fn alle_texte(&self, text: &[char]) -> Vec<String> {
        let nr = usize::from(self.programm.gruppen >= 1);
        self.alle(text)
            .iter()
            .map(|t| {
                t.gruppe(nr)
                    .map_or_else(String::new, |(a, b)| schnitt(text, a, b))
            })
            .collect()
    }

    /// `pattern.sub(ersatz, text)` mit wörtlichem Ersatz (ohne Rückverweise).
    pub fn ersetze(&self, text: &[char], ersatz: &str) -> String {
        let mut aus = String::with_capacity(text.len());
        let mut letzte = 0;
        for t in self.alle(text) {
            aus.extend(&text[letzte..t.start()]);
            aus.push_str(ersatz);
            letzte = t.ende();
        }
        aus.extend(&text[letzte..]);
        aus
    }

    /// `pattern.split(text)` für ein Muster ohne Gruppen.
    pub fn teile(&self, text: &[char]) -> Vec<String> {
        let mut stuecke = Vec::new();
        let mut letzte = 0;
        for t in self.alle(text) {
            stuecke.push(schnitt(text, letzte, t.start()));
            letzte = t.ende();
        }
        stuecke.push(schnitt(text, letzte, text.len()));
        stuecke
    }
}

#[cfg(test)]
mod tests;
