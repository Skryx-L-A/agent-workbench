//! Iterationsreihenfolge einer CPython-`set` aus kleinen ganzen Zahlen.
//!
//! `max(set(werte), key=werte.count)` hängt bei Gleichstand von dieser Reihenfolge ab. CPython legt die Zahlen
//! in eine offene Hashtabelle (Hash gleich Wert, anfangs 8 Plätze, Wachstum bei mehr als drei Fünfteln Füllung;
//! `Objects/setobject.c`) und liefert sie in Platzreihenfolge.

const MIN_GROESSE: usize = 8;
const LINEAR: usize = 9;
const VERSCHIEBUNG: u32 = 5;

struct Tabelle {
    plaetze: Vec<Option<u64>>,
    benutzt: usize,
}

impl Tabelle {
    fn neu(groesse: usize) -> Self {
        Self {
            plaetze: vec![None; groesse],
            benutzt: 0,
        }
    }

    fn maske(&self) -> usize {
        self.plaetze.len() - 1
    }

    /// Erster freier Platz in der Probenfolge von CPython (`set_insert_clean`).
    fn freier_platz(&self, hash: u64) -> usize {
        let maske = self.maske();
        let mut verschiebung = hash;
        let mut i = (hash as usize) & maske;
        loop {
            if self.plaetze[i].is_none() {
                return i;
            }
            if i + LINEAR <= maske {
                for j in 1..=LINEAR {
                    if self.plaetze[i + j].is_none() {
                        return i + j;
                    }
                }
            }
            verschiebung >>= VERSCHIEBUNG;
            i = (i
                .wrapping_mul(5)
                .wrapping_add(1)
                .wrapping_add(verschiebung as usize))
                & maske;
        }
    }

    /// Fügt einen Wert ein (`set_add_entry`); `false`, wenn er schon vorhanden ist.
    fn fuege_ein(&mut self, wert: u64) -> bool {
        let maske = self.maske();
        let mut verschiebung = wert;
        let mut i = (wert as usize) & maske;
        loop {
            let linear = if i + LINEAR <= maske { LINEAR } else { 0 };
            for j in 0..=linear {
                match self.plaetze[i + j] {
                    None => {
                        self.plaetze[i + j] = Some(wert);
                        self.benutzt += 1;
                        if self.benutzt * 5 >= maske * 3 {
                            self.vergroessere();
                        }
                        return true;
                    }
                    Some(vorhanden) if vorhanden == wert => return false,
                    Some(_) => {}
                }
            }
            verschiebung >>= VERSCHIEBUNG;
            i = (i
                .wrapping_mul(5)
                .wrapping_add(1)
                .wrapping_add(verschiebung as usize))
                & maske;
        }
    }

    fn vergroessere(&mut self) {
        let mindest = if self.benutzt > 50000 {
            self.benutzt * 2
        } else {
            self.benutzt * 4
        };
        let mut groesse = MIN_GROESSE;
        while groesse <= mindest {
            groesse <<= 1;
        }
        let mut neu = Tabelle::neu(groesse);
        for wert in self.plaetze.iter().flatten() {
            let platz = neu.freier_platz(*wert);
            neu.plaetze[platz] = Some(*wert);
        }
        neu.benutzt = self.benutzt;
        *self = neu;
    }
}

/// Werte in der Reihenfolge, in der `for x in set(werte)` sie liefert (nur nichtnegative Werte).
pub fn reihenfolge(werte: &[u64]) -> Vec<u64> {
    let mut tabelle = Tabelle::neu(MIN_GROESSE);
    for &w in werte {
        tabelle.fuege_ein(w);
    }
    tabelle.plaetze.into_iter().flatten().collect()
}

/// `max(set(werte), key=werte.count)`: bei Gleichstand der erste Wert in Set-Reihenfolge.
pub fn haeufigster(werte: &[u64]) -> Option<u64> {
    let mut beste: Option<(usize, u64)> = None;
    for w in reihenfolge(werte) {
        let anzahl = werte.iter().filter(|&&x| x == w).count();
        if beste.is_none_or(|(a, _)| anzahl > a) {
            beste = Some((anzahl, w));
        }
    }
    beste.map(|(_, w)| w)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn kleine_zahlen_stehen_nach_ihrem_hash() {
        assert_eq!(reihenfolge(&[3, 1, 2]), [1, 2, 3]);
        assert_eq!(reihenfolge(&[9, 1, 17]), [9, 1, 17]);
        assert_eq!(haeufigster(&[3, 2, 2, 3]), Some(2));
        assert_eq!(haeufigster(&[]), None);
    }
}
