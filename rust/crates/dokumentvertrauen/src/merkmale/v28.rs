//! V28-Konvertierungsmerkmale: Text-, Nachbar- und Fremdfamilienmerkmale je Chunk.
//!
//! Bildet `processors/vertrauen/v28_konvmerkmale.py` nach. Die Muster mit Lookaround laufen auf dem
//! Python-kompatiblen Scanner in `text::regex`; die übrigen Zählungen sind Schleifen über Codepunkte.

use std::sync::LazyLock;

use rustc_hash::{FxHashMap, FxHashSet};

use crate::python::text::{
    ab_start, casefold, ist_dezimal, ist_leerraum, leerraum_vereinheitlichen, strip, strip_zeichen,
    zeilen,
};
use crate::regeln::dokument::{Dokument, wahr};
use crate::text::klassen::{ist_alnum, ist_alpha, ist_gross, ist_klein, text_ist_gross};
use crate::text::pymenge;
use crate::text::regex::{Flags, Regex, zeichen};
use crate::vertrag::wert::Wert;
use crate::vertrag::{Ergebnis, Fehler};

pub const VERSION: &str = "v28-konvmerkmale-1";

/// Namen der textnahen Merkmale in der Reihenfolge von [`statisch`] (ohne `v28_`).
pub const STATISCH: [&str; 24] = [
    "latin1_mojibake",
    "c1_steuer",
    "ziffer_im_wort",
    "gross_im_wort",
    "umlaut_ii",
    "umlaut_rate",
    "de_ohne_umlaut",
    "seite_zeilen",
    "zeile_wiederholt_max",
    "trennung_zeilenende",
    "trennung_anteil",
    "harte_umbrueche",
    "harte_umbrueche_anteil",
    "mehrfach_leerzeichen",
    "tabelle_abw_abs",
    "tabelle_leer_abs",
    "fuehrende_null",
    "umgekehrtes_datum",
    "verwaiste_einheit",
    "formfeed",
    "ende_buchstabe",
    "ende_ohne_satzende",
    "letzte_zeile_kurz",
    "anfang_klein",
];

pub const NACHBAR: [&str; 3] = [
    "nachbarn",
    "nachbar_geteilte_zeilen",
    "nachbar_trennung_vor",
];

pub const REFERENZ: [&str; 5] = [
    "unbekannt_woerter",
    "unbekannt_anteil",
    "paar_unbekannt",
    "paar_unbekannt_anteil",
    "letztes_wort_unbekannt",
];

const SATZENDE: &str = ".!?:;)]`|>\"'»”";

fn muster(text: &str, flags: Flags) -> Regex {
    Regex::mit_flags(text, flags).expect("festes Muster")
}

static ZIFFER_IM_WORT: LazyLock<Regex> =
    LazyLock::new(|| muster(r"(?<=[a-zäöüß])[01](?=[a-zäöüß])", Flags::KEINE));
static GROSS_IM_WORT: LazyLock<Regex> =
    LazyLock::new(|| muster(r"(?<=[a-zäöüß])[IO](?=[a-zäöüß])", Flags::KEINE));
static UMLAUT_II: LazyLock<Regex> =
    LazyLock::new(|| muster(r"[a-zA-Z]ii[a-z]|[A-Z]ii", Flags::KEINE));
static B_IM_WORT: LazyLock<Regex> =
    LazyLock::new(|| muster(r"(?<=[a-zäöü])B(?=[a-zäöü])", Flags::KEINE));
static SEITE: LazyLock<Regex> = LazyLock::new(|| muster(r"^\s*(?:seite|page)\s+\d+\b", Flags::IM));
static ZEILENENDE_TRENNUNG: LazyLock<Regex> =
    LazyLock::new(|| muster(r"[A-Za-zäöüÄÖÜß]-[ \t]*$", Flags::M));
static FUEHRENDE_NULL: LazyLock<Regex> =
    LazyLock::new(|| muster(r"(?<![\d.,/-])0\d+(?![\d.,])", Flags::KEINE));
static UMGEKEHRTES_DATUM: LazyLock<Regex> = LazyLock::new(|| {
    muster(
        r"\b\d{4}\.\d{1,2}\.\d{1,2}\b|\b(?:3[2-9]|[4-9]\d)\.\d{1,2}\.\d{4}\b",
        Flags::KEINE,
    )
});
static VERWAISTE_EINHEIT: LazyLock<Regex> = LazyLock::new(|| {
    muster(
        r"(?<![\d\w%€])[ \t](?:%|€|EUR|kg|mm|ms|GB|MB|MHz|GHz|km|°C)(?![\w])",
        Flags::KEINE,
    )
});
static DOPPELLEERZEICHEN: LazyLock<Regex> =
    LazyLock::new(|| muster(r"(?<=\S)[ ]{2,}(?=\S)", Flags::KEINE));
static TABELLENTRENNER: LazyLock<Regex> =
    LazyLock::new(|| muster(r"^\|[\s:|-]+\|?$", Flags::KEINE));

/// Übersetzt alle Muster einmal; ein Fehler zeigt ein ungültiges festes Muster.
pub fn pruefe_muster() {
    for r in [
        &*ZIFFER_IM_WORT,
        &*GROSS_IM_WORT,
        &*UMLAUT_II,
        &*B_IM_WORT,
        &*SEITE,
        &*ZEILENENDE_TRENNUNG,
        &*FUEHRENDE_NULL,
        &*UMGEKEHRTES_DATUM,
        &*VERWAISTE_EINHEIT,
        &*DOPPELLEERZEICHEN,
        &*TABELLENTRENNER,
    ] {
        let _ = r.gruppen();
    }
}

/// `[^\W\d_]`: Python-`\w` ohne Dezimalziffern und Unterstrich.
fn ist_buchstabe(z: char) -> bool {
    ist_alnum(z) && !ist_dezimal(z)
}

/// `findall(r"[^\W\d_]{minimum,}")`: maximale Läufe mit mindestens `minimum` Zeichen.
fn wort_laeufe(text: &str, minimum: usize) -> Vec<&str> {
    text.split(|z| !ist_buchstabe(z))
        .filter(|w| w.chars().take(minimum).count() == minimum)
        .collect()
}

/// Entfernt den Kennzeichnungskommentar in Zeile 1: `\A\s*<!--.*?-->[ \t]*\n?` mit `count=1`.
fn ohne_kommentar(text: &str) -> &str {
    let Some(innen) = text.trim_start_matches(ist_leerraum).strip_prefix("<!--") else {
        return text;
    };
    let Some(ende) = innen.find("-->") else {
        return text;
    };
    let rest = innen[ende + 3..].trim_start_matches([' ', '\t']);
    rest.strip_prefix('\n').unwrap_or(rest)
}

/// Ersetzt Codeblöcke durch ein Leerzeichen: ```` ```.*?(?:```|\Z) ```` mit `re.S`.
fn ohne_code(text: &str) -> String {
    let mut aus = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(anfang) = rest.find("```") {
        aus.push_str(&rest[..anfang]);
        aus.push(' ');
        let nach = &rest[anfang + 3..];
        match nach.find("```") {
            Some(ende) => rest = &nach[ende + 3..],
            None => {
                rest = "";
                break;
            }
        }
    }
    aus.push_str(rest);
    aus
}

/// Text ohne Kennzeichnungskommentar und Codeblöcke; beides trägt kein Konvertierungssignal.
pub fn bereinigt(text: &str) -> String {
    ohne_code(ohne_kommentar(text))
}

/// Nichtleere Zeilen (`_zeilen`).
fn nichtleere_zeilen(text: &str) -> Vec<&str> {
    zeilen(text)
        .into_iter()
        .filter(|z| !strip(z).is_empty())
        .collect()
}

fn laenge(text: &str) -> usize {
    text.chars().count()
}

/// `re.sub(r"\d+", "#", " ".join(zeile.casefold().split()))`.
fn norm(zeile: &str) -> String {
    let gefaltet = leerraum_vereinheitlichen(&casefold(zeile));
    let mut aus = String::with_capacity(gefaltet.len());
    let mut in_ziffern = false;
    for z in gefaltet.chars() {
        if ist_dezimal(z) {
            if !in_ziffern {
                aus.push('#');
            }
            in_ziffern = true;
        } else {
            in_ziffern = false;
            aus.push(z);
        }
    }
    aus
}

/// `re.match(r"\d+[.)]\s", s)`.
fn ist_nummerierung(s: &str) -> bool {
    let rest = s.trim_start_matches(ist_dezimal);
    if rest.len() == s.len() {
        return false;
    }
    let mut z = rest.chars();
    matches!(z.next(), Some('.' | ')')) && z.next().is_some_and(ist_leerraum)
}

fn ist_fliesstext(zeile: &str) -> bool {
    let s = strip(zeile);
    !s.is_empty()
        && !s.starts_with(['|', '#', '>', '-', '*', '+', '=', '[', '!'])
        && !ist_nummerierung(s)
}

/// Zeilen mit Fließtext ohne Satzende, auf die eine kleingeschriebene Zeile folgt (harter Zeilenumbruch).
fn umbrueche(zeilen: &[&str]) -> usize {
    zeilen
        .windows(2)
        .filter(|p| {
            let (a, b) = (
                p[0].trim_end_matches(ist_leerraum),
                p[1].trim_start_matches(ist_leerraum),
            );
            ist_fliesstext(p[0])
                && b.chars().next().is_some_and(ist_klein)
                && a.chars().next_back().is_some_and(|z| !SATZENDE.contains(z))
        })
        .count()
}

/// Abweichende Spaltenzahl und leere Zellen in Markdown-Tabellenzeilen.
fn tabelle(text: &str) -> (f64, f64) {
    let zeilen: Vec<&str> = zeilen(text)
        .into_iter()
        .map(strip)
        .filter(|z| z.starts_with('|'))
        .filter(|z| TABELLENTRENNER.beginnt_bei(&zeichen(z), 0).is_none())
        .collect();
    if zeilen.len() < 2 {
        return (0.0, 0.0);
    }
    let zellen: Vec<Vec<&str>> = zeilen
        .iter()
        .map(|z| strip_zeichen(z, "|").split('|').collect())
        .collect();
    let spalten: Vec<u64> = zellen.iter().map(|c| c.len() as u64).collect();
    let haeufig = pymenge::haeufigster(&spalten).unwrap_or_default();
    let abweichend = spalten.iter().filter(|&&s| s != haeufig).count();
    let leer = zellen
        .iter()
        .flatten()
        .filter(|c| strip(c).is_empty())
        .count();
    (abweichend as f64, leer as f64)
}

/// Quotient zweier Anzahlen; bei Nenner 0 die Null der Referenz.
fn anteil(zaehler: usize, nenner: usize) -> f64 {
    if nenner == 0 {
        0.0
    } else {
        zaehler as f64 / nenner as f64
    }
}

fn wahrheit(b: bool) -> f64 {
    f64::from(u8::from(b))
}

/// `len(_LATIN1_MOJIBAKE.findall(t))`: ein Zeichen aus U+00C2 bis U+00F4, dann eines aus U+0080 bis U+00BF.
fn latin1_mojibake(zt: &[char]) -> usize {
    let (mut i, mut n) = (0, 0);
    while i + 1 < zt.len() {
        if ('\u{c2}'..='\u{f4}').contains(&zt[i]) && ('\u{80}'..='\u{bf}').contains(&zt[i + 1]) {
            n += 1;
            i += 2;
        } else {
            i += 1;
        }
    }
    n
}

/// Textnahe Merkmale in der Reihenfolge von [`STATISCH`].
pub fn statisch(text: &str, sprache: &str) -> [f64; 24] {
    let t = bereinigt(text);
    let zt = zeichen(&t);
    let zeilen_t = nichtleere_zeilen(&t);
    let buchstaben = t.chars().filter(|&z| ist_alpha(z)).count();
    let umlaute = t.chars().filter(|z| "äöüÄÖÜß".contains(*z)).count();
    let mut je_zeile: FxHashMap<String, usize> = FxHashMap::default();
    for z in &zeilen_t {
        let hat_lauf = || !wort_laeufe(z, 3).is_empty();
        if (8..=80).contains(&laenge(strip(z)))
            && !z
                .trim_start_matches(ist_leerraum)
                .starts_with(['|', '#', '>'])
            && hat_lauf()
        {
            *je_zeile.entry(norm(z)).or_insert(0) += 1;
        }
    }
    let wiederholt = je_zeile.values().copied().max().unwrap_or(0);
    let fliess: Vec<&str> = zeilen_t
        .iter()
        .copied()
        .filter(|z| ist_fliesstext(z))
        .collect();
    let mut laengen: Vec<usize> = fliess.iter().map(|z| laenge(strip(z))).collect();
    laengen.sort_unstable();
    let median = laengen.get(laengen.len() / 2).copied().unwrap_or(0);
    let ende = t.trim_end_matches(ist_leerraum);
    let letzte = zeilen(ende).last().copied().unwrap_or("");
    let (abweichung, leer) = tabelle(&t);
    let deutsch = casefold(sprache).starts_with("de");
    let trennungen = ZEILENENDE_TRENNUNG.alle(&zt).len();
    let umbrueche = umbrueche(&zeilen_t);
    let letztes_zeichen = ende.chars().next_back();
    let erstes_zeichen = t.trim_start_matches(ist_leerraum).chars().next();
    [
        latin1_mojibake(&zt) as f64,
        zt.iter()
            .filter(|&&z| ('\u{80}'..='\u{9f}').contains(&z))
            .count() as f64,
        ZIFFER_IM_WORT.alle(&zt).len() as f64,
        GROSS_IM_WORT.alle(&zt).len() as f64,
        (UMLAUT_II.alle(&zt).len() + B_IM_WORT.alle(&zt).len()) as f64,
        if buchstaben > 0 {
            1000.0 * umlaute as f64 / buchstaben as f64
        } else {
            0.0
        },
        wahrheit(deutsch && buchstaben >= 250 && umlaute == 0),
        SEITE.alle(&zt).len() as f64,
        wiederholt as f64,
        trennungen as f64,
        anteil(trennungen, zeilen_t.len()),
        umbrueche as f64,
        anteil(umbrueche, fliess.len()),
        DOPPELLEERZEICHEN.alle(&zt).len() as f64,
        abweichung,
        leer,
        FUEHRENDE_NULL.alle(&zt).len() as f64,
        UMGEKEHRTES_DATUM.alle(&zt).len() as f64,
        VERWAISTE_EINHEIT.alle(&zt).len() as f64,
        wahrheit(text.contains('\u{c}')),
        wahrheit(letztes_zeichen.is_some_and(ist_alpha)),
        wahrheit(letztes_zeichen.is_some_and(|z| !SATZENDE.contains(z))),
        if median > 0 {
            laenge(strip(letzte)) as f64 / median as f64
        } else {
            0.0
        },
        wahrheit(erstes_zeichen.is_some_and(ist_klein)),
    ]
}

/// Wörter für das Referenzmodell: Kürzel in Großbuchstaben und camelCase zählen nicht.
fn woerter_aus(bereinigt: &str) -> Vec<&str> {
    wort_laeufe(bereinigt, 2)
        .into_iter()
        .filter(|w| {
            let camel = w.chars().skip(1).any(ist_gross) && w.chars().any(ist_klein);
            !text_ist_gross(w) && !camel
        })
        .collect()
}

/// `woerter(text)` der Referenz (Groß-/Kleinschreibung unverändert).
pub fn woerter(text: &str) -> Vec<String> {
    woerter_aus(&bereinigt(text))
        .into_iter()
        .map(str::to_owned)
        .collect()
}

/// Familien, in denen ein Eintrag vorkommt; für „gibt es eine andere Familie“ genügen zwei Angaben.
#[derive(Clone, Copy)]
struct Familien {
    erste: u32,
    mehrere: bool,
}

impl Familien {
    fn bekannt_ohne(self, familie: u32) -> bool {
        self.mehrere || self.erste != familie
    }
}

fn vermerke<K: std::hash::Hash + Eq>(
    karte: &mut FxHashMap<K, Familien>,
    schluessel: K,
    familie: u32,
) {
    karte
        .entry(schluessel)
        .and_modify(|f| f.mehrere |= f.erste != familie)
        .or_insert(Familien {
            erste: familie,
            mehrere: false,
        });
}

/// Wörter und Wortpaare aus ok-Texten, getrennt nach Familie; Abfragen schließen die eigene Familie aus.
pub struct Fremdreferenz {
    wort_nr: FxHashMap<String, u32>,
    wort: FxHashMap<u32, Familien>,
    paar: FxHashMap<(u32, u32), Familien>,
    familie_nr: FxHashMap<String, u32>,
}

impl Fremdreferenz {
    /// Aus `(Familie, Texte)` in beliebiger Reihenfolge.
    pub fn neu<'a>(texte_je_familie: impl IntoIterator<Item = (&'a str, Vec<&'a str>)>) -> Self {
        let mut s = Self {
            wort_nr: FxHashMap::default(),
            wort: FxHashMap::default(),
            paar: FxHashMap::default(),
            familie_nr: FxHashMap::default(),
        };
        for (familie, texte) in texte_je_familie {
            let f = s.familie(familie);
            for text in texte {
                let w: Vec<u32> = woerter_aus(&bereinigt(text))
                    .into_iter()
                    .map(|x| s.wort_id(&casefold(x)))
                    .collect();
                for &x in &w {
                    vermerke(&mut s.wort, x, f);
                }
                for p in w.windows(2) {
                    vermerke(&mut s.paar, (p[0], p[1]), f);
                }
            }
        }
        s
    }

    fn familie(&mut self, name: &str) -> u32 {
        let n = self.familie_nr.len() as u32;
        *self.familie_nr.entry(name.to_owned()).or_insert(n)
    }

    fn wort_id(&mut self, wort: &str) -> u32 {
        if let Some(&n) = self.wort_nr.get(wort) {
            return n;
        }
        let n = self.wort_nr.len() as u32;
        self.wort_nr.insert(wort.to_owned(), n);
        n
    }

    fn wort_bekannt(&self, nr: Option<u32>, familie: u32) -> bool {
        nr.and_then(|n| self.wort.get(&n))
            .is_some_and(|f| f.bekannt_ohne(familie))
    }

    fn paar_bekannt(&self, a: Option<u32>, b: Option<u32>, familie: u32) -> bool {
        let (Some(a), Some(b)) = (a, b) else {
            return false;
        };
        self.paar
            .get(&(a, b))
            .is_some_and(|f| f.bekannt_ohne(familie))
    }

    fn nr(&self, wort: &str) -> Option<u32> {
        self.wort_nr.get(wort).copied()
    }

    /// Referenzmerkmale eines Textes in der Reihenfolge von [`REFERENZ`].
    pub fn merkmale(&self, text: &str, familie: &str) -> [f64; 5] {
        // Eine unbekannte Familie schließt keinen Eintrag aus.
        let f = self.familie_nr.get(familie).copied().unwrap_or(u32::MAX);
        let bereinigt = bereinigt(text);
        let w: Vec<String> = woerter_aus(&bereinigt).into_iter().map(casefold).collect();
        if w.is_empty() {
            return [0.0; 5];
        }
        let ids: Vec<Option<u32>> = w.iter().map(|x| self.nr(x)).collect();
        let unbekannt = ids.iter().filter(|&&n| !self.wort_bekannt(n, f)).count();
        let pu = ids
            .windows(2)
            .filter(|p| !self.paar_bekannt(p[0], p[1], f))
            .count();
        let t = bereinigt.trim_end_matches(ist_leerraum);
        let letztes = wort_laeufe(ab_start(t, -40), 2).last().copied();
        let letztes_unbekannt = letztes.is_some_and(|l| {
            t.chars().next_back().is_some_and(ist_alpha)
                && !self.wort_bekannt(self.nr(&casefold(l)), f)
        });
        [
            unbekannt as f64,
            unbekannt as f64 / w.len() as f64,
            pu as f64,
            anteil(pu, w.len() - 1),
            wahrheit(letztes_unbekannt),
        ]
    }
}

/// Je Chunk gemerkte Teile für die Nachbarmerkmale.
struct Nachbarteil {
    id: String,
    index: i64,
    zeilen: Vec<u32>,
    trennung_am_ende: bool,
}

/// Nachbarmerkmale aller Chunks eines Dokuments in der Reihenfolge von [`NACHBAR`].
fn nachbarn_von(dokument: &Dokument) -> Vec<[f64; 3]> {
    let mut nummern: FxHashMap<String, u32> = FxHashMap::default();
    let teile: Vec<Nachbarteil> = dokument
        .chunks
        .iter()
        .map(|c| {
            let sauber = bereinigt(&c.text);
            let mut zeilen_ids: Vec<u32> = nichtleere_zeilen(&sauber)
                .into_iter()
                .filter(|z| (8..=80).contains(&laenge(strip(z))))
                .map(|z| {
                    let n = nummern.len() as u32;
                    *nummern.entry(norm(z)).or_insert(n)
                })
                .collect();
            zeilen_ids.sort_unstable();
            zeilen_ids.dedup();
            let vor = sauber.trim_end_matches(ist_leerraum);
            let ende = ab_start(vor, -3);
            Nachbarteil {
                id: c.chunk_id.clone(),
                index: c.index,
                zeilen: zeilen_ids,
                trennung_am_ende: ZEILENENDE_TRENNUNG.suche(&zeichen(ende)).is_some(),
            }
        })
        .collect();
    let mut vorkommen = vec![0usize; nummern.len()];
    for t in &teile {
        for &z in &t.zeilen {
            vorkommen[z as usize] += 1;
        }
    }
    let mut gruppen: FxHashMap<&str, Vec<usize>> = FxHashMap::default();
    for (i, t) in teile.iter().enumerate() {
        gruppen.entry(&t.id).or_default().push(i);
    }
    teile
        .iter()
        .map(|t| {
            // Nachbarn sind alle Chunks mit anderer Chunk-ID.
            let gleiche = &gruppen[t.id.as_str()];
            let geteilt: usize = t
                .zeilen
                .iter()
                .map(|&z| {
                    let eigene = gleiche
                        .iter()
                        .filter(|&&j| teile[j].zeilen.binary_search(&z).is_ok());
                    vorkommen[z as usize] - eigene.count()
                })
                .sum();
            let trennung = teile
                .iter()
                .filter(|o| o.id != t.id && o.index < t.index && o.trennung_am_ende)
                .count();
            [
                (teile.len() - gleiche.len()) as f64,
                geteilt as f64,
                trennung as f64,
            ]
        })
        .collect()
}

/// `d.konvertierung.get("sprache") or ""`; ein Wert, der kein Text ist, wirft in Python bei `casefold`.
pub fn sprache_von(d: &Dokument) -> Ergebnis<&str> {
    match d.k("sprache") {
        None | Some(Wert::Null) => Ok(""),
        Some(Wert::Text(t)) => Ok(t),
        Some(w) if !wahr(w) => Ok(""),
        Some(_) => Err(Fehler::neu("sprache: Text erwartet")),
    }
}

/// Statische und Nachbarmerkmale je Chunk-ID (`eigene`): 24 textnahe, dann 3 Nachbarwerte.
///
/// Die Reihenfolge ist die der ersten Nennung; eine doppelte Chunk-ID überschreibt den Wert an ihrer Stelle.
pub fn eigene(dokumente: &[Dokument]) -> Ergebnis<Vec<(String, [f64; 27])>> {
    let mut erg: Vec<(String, [f64; 27])> = Vec::new();
    let mut stelle: FxHashMap<&str, usize> = FxHashMap::default();
    for d in dokumente.iter().filter(|d| !d.chunks.is_empty()) {
        let sprache = sprache_von(d)?;
        let nachbarn = nachbarn_von(d);
        for (c, n) in d.chunks.iter().zip(nachbarn) {
            let mut m = [0.0; 27];
            m[..24].copy_from_slice(&statisch(&c.text, sprache));
            m[24..].copy_from_slice(&n);
            match stelle.get(c.chunk_id.as_str()) {
                Some(&i) => erg[i].1 = m,
                None => {
                    stelle.insert(&c.chunk_id, erg.len());
                    erg.push((c.chunk_id.clone(), m));
                }
            }
        }
    }
    Ok(erg)
}

/// Referenzmerkmale für `ids`; die Referenz zählt nur `ok_fit`-Chunks, die eigene Familie bleibt ausgeschlossen.
pub fn mit_referenz(
    dokumente: &[Dokument],
    familie_je_chunk: &FxHashMap<&str, &str>,
    ok_fit: &[&str],
    ids: &[&str],
) -> Ergebnis<Vec<(String, [f64; 5])>> {
    let chunks: FxHashMap<&str, &str> = dokumente
        .iter()
        .flat_map(|d| &d.chunks)
        .map(|c| (c.chunk_id.as_str(), c.text.as_str()))
        .collect();
    let fehlt = |was: &str, id: &str| Fehler::neu(format!("KeyError: {was} {id:?}"));
    let mut je_familie: FxHashMap<&str, Vec<&str>> = FxHashMap::default();
    for &cid in ok_fit {
        let familie = familie_je_chunk
            .get(cid)
            .ok_or_else(|| fehlt("Familie", cid))?;
        let text = chunks.get(cid).ok_or_else(|| fehlt("Chunk", cid))?;
        je_familie.entry(familie).or_default().push(text);
    }
    let referenz = Fremdreferenz::neu(je_familie);
    let mut erg: Vec<(String, [f64; 5])> = Vec::new();
    let mut gesehen: FxHashSet<&str> = FxHashSet::default();
    for &cid in ids {
        let text = chunks.get(cid).ok_or_else(|| fehlt("Chunk", cid))?;
        let familie = familie_je_chunk
            .get(cid)
            .ok_or_else(|| fehlt("Familie", cid))?;
        if gesehen.insert(cid) {
            erg.push((cid.to_owned(), referenz.merkmale(text, familie)));
        }
    }
    Ok(erg)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn muster_uebersetzen() {
        pruefe_muster();
    }

    #[test]
    fn kommentar_und_code_werden_entfernt() {
        assert_eq!(bereinigt("<!-- x -->  \nText"), "Text");
        assert_eq!(bereinigt("  <!-- x -->\r\nText"), "\r\nText");
        assert_eq!(bereinigt("Text <!-- x -->"), "Text <!-- x -->");
        assert_eq!(bereinigt("<!-- offen"), "<!-- offen");
        assert_eq!(bereinigt("a ```x``` b ```offen"), "a   b  ");
    }

    #[test]
    fn statische_merkmale_einfach() {
        let m = statisch("Seite 3\nwort-\nfortsetzung ohne Ende", "de");
        let nr = |n: &str| STATISCH.iter().position(|s| *s == n).unwrap();
        assert_eq!(m[nr("seite_zeilen")], 1.0);
        assert_eq!(m[nr("trennung_zeilenende")], 1.0);
        assert_eq!(m[nr("ende_buchstabe")], 1.0);
        assert_eq!(statisch("", "")[nr("letzte_zeile_kurz")], 0.0);
    }

    fn dokument(datei: &str, texte: &[&str]) -> Dokument {
        let chunks = texte
            .iter()
            .enumerate()
            .map(|(i, t)| crate::regeln::dokument::Chunk {
                chunk_id: format!("{datei}#{i}"),
                datei: datei.to_owned(),
                index: i as i64,
                text: (*t).to_owned(),
            })
            .collect();
        Dokument {
            datei: datei.to_owned(),
            chunks,
            herkunft: Wert::Abbild(Vec::new()),
            konvertierung: Wert::abbild([("sprache", Wert::Text("de-DE".to_owned()))]),
        }
    }

    #[test]
    fn nachbarn_zaehlen_geteilte_zeilen_und_trennung_davor() {
        let gemeinsam = "Diese Zeile steht in zwei Chunks.";
        let d = dokument(
            "a.md",
            &[
                "Anfang mit Trennung wort-",
                &format!("Mitte\n{gemeinsam}"),
                &format!("{gemeinsam}\nEnde"),
            ],
        );
        let erg = eigene(&[d]).unwrap();
        let nr = |chunk: usize, name: &str| {
            erg[chunk].1[24 + NACHBAR.iter().position(|n| *n == name).unwrap()]
        };
        assert_eq!(nr(1, "nachbarn"), 2.0);
        assert_eq!(nr(1, "nachbar_geteilte_zeilen"), 1.0);
        // Nur Chunk 0 endet mit einer Trennung und liegt vor Chunk 1 und 2.
        assert_eq!(nr(1, "nachbar_trennung_vor"), 1.0);
        assert_eq!(nr(0, "nachbar_trennung_vor"), 0.0);
    }

    #[test]
    fn doppelte_chunk_id_ueberschreibt_an_der_ersten_stelle() {
        let d = dokument("a.md", &["Erster Text.", "Zweiter Text."]);
        let mut e = dokument("b.md", &["Dritter Text."]);
        e.chunks[0].chunk_id = "a.md#0".to_owned();
        let erg = eigene(&[d, e]).unwrap();
        assert_eq!(erg.len(), 2);
        assert_eq!(erg[0].0, "a.md#0");
        assert_eq!(erg[0].1[..24], statisch("Dritter Text.", "de-DE"));
    }

    #[test]
    fn referenz_meldet_fehlende_ids_und_faltet_doppelte() {
        let docs = [dokument("a.md", &["Haus Garten Zaun", "Haus Garten Tisch"])];
        let familie: FxHashMap<&str, &str> =
            [("a.md#0", "x"), ("a.md#1", "y")].into_iter().collect();
        let erg = mit_referenz(&docs, &familie, &["a.md#1"], &["a.md#0", "a.md#0"]).unwrap();
        assert_eq!(erg.len(), 1);
        assert!(mit_referenz(&docs, &familie, &["fehlt#0"], &[]).is_err());
        assert!(mit_referenz(&docs, &familie, &[], &["a.md#9"]).is_err());
    }

    #[test]
    fn fremdreferenz_schliesst_die_eigene_familie_aus() {
        let r = Fremdreferenz::neu([
            ("a", vec!["Haus Garten Zaun"]),
            ("b", vec!["Haus Garten Tisch"]),
        ]);
        // "haus garten" steht in beiden Familien, "zaun" nur in a.
        let m = r.merkmale("Haus Garten Zaun", "a");
        assert_eq!(m[0], 1.0);
        assert_eq!(m[2], 1.0);
        let m = r.merkmale("Haus Garten Zaun", "fremd");
        assert_eq!(m[0], 0.0);
    }
}
