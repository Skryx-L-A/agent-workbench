//! The runner of the measurement of the search goal (A132): every question of a set goes through the search of `braind`
//! (the processes `rangkern sitzung` per stage, the mix, the rule R and the LLM-Sortierung behind its gate), once with the
//! option on and once with it off. Built as the example `suchziel` of the crate `braind`.
//!
//! ```text
//! cargo run --locked --release -p braind --example suchziel -- \
//!     --einstellungen <file> --rangkern <program> --stufen <folder> --arbeit <folder> --person <pseudonym> \
//!     --raum <room> [--raum <room> …] --fragen <file> --aus <file> [--einstellung an|aus|beide] [--k <n>] \
//!     [--befehl <program> --modell <model>]
//! ```
//!
//! - `--einstellungen`: a settings file of contract 2. With `--einstellung an` or `beide` it must switch the option on
//!   (field `llm_sortierung`); the route of the option is the route of the registry here.
//! - `--stufen`: the folder of the corpora per stage, as `suche.stufen_ordner` of `braind`; `--arbeit`: a folder of mode 0700
//!   for the sockets and the protocol of the processes.
//! - `--person`: the pseudonym of the person who asks; its read class comes from `leseklassen` of the settings. The person
//!   has the role `lesen` in every room `--raum`.
//! - `--fragen`: a JSON list of `{"id", "q"}`. `--aus`: the result, a JSON object, written with mode 0600 (it holds paths of
//!   notes; keep it next to the set, never in a repository or a log).
//! - `--befehl` and `--modell`: the transport of the route of the option. The program gets `--modell <model>` and the
//!   request of the model path (`POST /v1/chat/completions`, JSON) on stdin and writes the answer JSON to stdout. Without
//!   `--befehl` the route has no model path, and every search with the option on answers `route_fehlt`.
//!
//! Standard output gets one line per setting with counts only: no question, no path.

use std::collections::BTreeMap;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode, Stdio};
use std::sync::Arc;
use std::time::Instant;

use braind::chat::Modellweg;
use braind::suche::Stufen;
use braind::suche::sortierung::{Sortierer, Sortierwahl};
use braind::typen::Geheim;
use braind::weg::start::lage_bauen;
use braind::{
    Betrieb, Einheit, Fehlercode, Frage, Hinweis, Konfig, Lage, Notiz, PersonSicht, Rechte, Rolle,
    Sitzungsdaten, Suche, Urteil, Weise,
};
use serde_json::{Value, json};

/// The arguments of the runner.
struct Aufruf {
    einstellungen: PathBuf,
    rangkern: PathBuf,
    stufen: PathBuf,
    arbeit: PathBuf,
    person: String,
    raeume: Vec<String>,
    fragen: PathBuf,
    aus: PathBuf,
    einstellung: String,
    k: u32,
    befehl: Option<(PathBuf, String)>,
}

fn aufruf(args: &[String]) -> Result<Aufruf, String> {
    let mut werte: BTreeMap<String, Vec<String>> = BTreeMap::new();
    let mut i = args.iter();
    while let Some(name) = i.next() {
        let wert = i.next().ok_or_else(|| format!("{name} without a value"))?;
        werte.entry(name.clone()).or_default().push(wert.clone());
    }
    let mut eins = |name: &str| -> Result<Option<String>, String> {
        match werte.remove(name) {
            None => Ok(None),
            Some(mut v) if v.len() == 1 => Ok(v.pop()),
            Some(_) => Err(format!("{name} more than once")),
        }
    };
    let pflicht = |w: Option<String>, name: &str| w.ok_or_else(|| format!("{name} is missing"));
    let einstellungen = pflicht(eins("--einstellungen")?, "--einstellungen")?;
    let rangkern = pflicht(eins("--rangkern")?, "--rangkern")?;
    let stufen = pflicht(eins("--stufen")?, "--stufen")?;
    let arbeit = pflicht(eins("--arbeit")?, "--arbeit")?;
    let person = pflicht(eins("--person")?, "--person")?;
    let fragen = pflicht(eins("--fragen")?, "--fragen")?;
    let aus = pflicht(eins("--aus")?, "--aus")?;
    let einstellung = eins("--einstellung")?.unwrap_or_else(|| "beide".to_owned());
    let k = match eins("--k")? {
        None => 10,
        Some(t) => t.parse().map_err(|_| format!("--k {t} is no number"))?,
    };
    let befehl = match (eins("--befehl")?, eins("--modell")?) {
        (Some(b), Some(m)) => Some((PathBuf::from(b), m)),
        (None, None) => None,
        _ => return Err("--befehl and --modell go together".to_owned()),
    };
    let raeume = werte.remove("--raum").unwrap_or_default();
    if let Some(name) = werte.keys().next() {
        return Err(format!("unknown option {name}"));
    }
    if raeume.is_empty() {
        return Err("--raum is missing".to_owned());
    }
    if !matches!(einstellung.as_str(), "an" | "aus" | "beide") {
        return Err("--einstellung is an, aus or beide".to_owned());
    }
    Ok(Aufruf {
        einstellungen: PathBuf::from(einstellungen),
        rangkern: PathBuf::from(rangkern),
        stufen: PathBuf::from(stufen),
        arbeit: PathBuf::from(arbeit),
        person,
        raeume,
        fragen: PathBuf::from(fragen),
        aus: PathBuf::from(aus),
        einstellung,
        k,
        befehl,
    })
}

/// The configuration of the service for the runner: only the search, the stages and the registry are used.
fn konfig(a: &Aufruf, route: Option<(&str, &str)>) -> Konfig {
    let nicht = |n: &str| a.arbeit.join(format!("nicht-benutzt-{n}"));
    Konfig {
        betrieb: Betrieb::Werkbank,
        ursprung: "https://messung.invalid".to_owned(),
        forgejo_basis: "http://127.0.0.1:9".to_owned(),
        forgejo_oeffentlich: "https://messung.invalid".to_owned(),
        client_id: "messung".to_owned(),
        client_geheimnis_datei: nicht("client"),
        ereignis_geheimnis_datei: nicht("ereignis"),
        stelle_kanal: nicht("stelle"),
        stelle_uid: 0,
        stelle_schluessel_h1_bm: None,
        chat_routen: route
            .map(|(r, m)| vec![(r.to_owned(), m.to_owned())])
            .unwrap_or_default(),
        rangkern: a.rangkern.clone(),
        stufen_ordner: a.stufen.clone(),
        einstellungen: a.einstellungen.clone(),
        protokoll_ordner: a.arbeit.join("protokoll"),
        socket_ordner: a.arbeit.join("sockets"),
        modellweg: nicht("modellweg"),
        modellziele: Vec::new(),
        hinweis: Hinweis::Zahl,
        geschuetzt: Vec::new(),
    }
}

/// The rights of the runner: the person has the role `lesen` in every given room; R2 and R3 are the rule of `braind`
/// (`urteil_person`) over the settings of the run.
struct Messrechte {
    raeume: Vec<String>,
}

impl Rechte for Messrechte {
    fn anmelden(&self, _l: &Lage, _c: &str, _v: &str) -> Result<Sitzungsdaten, Fehlercode> {
        Err(Fehlercode::Intern)
    }

    fn leseklasse(&self, lage: &Lage, person: &PersonSicht) -> Option<String> {
        let p = datentor::person::Person {
            nutzer: Some(person.pseudonym.as_str()),
            gruppen: &[],
        };
        lage.personen.leseklasse(&p).map(str::to_owned)
    }

    fn raeume(&self, _s: &Sitzungsdaten) -> Result<Vec<(String, Rolle)>, Fehlercode> {
        Ok(self
            .raeume
            .iter()
            .map(|r| (r.clone(), Rolle::Lesen))
            .collect())
    }

    fn rolle(&self, _s: &Sitzungsdaten, raum: &str) -> Result<Option<Rolle>, Fehlercode> {
        Ok(self
            .raeume
            .iter()
            .any(|r| r == raum)
            .then_some(Rolle::Lesen))
    }

    fn pruefe(
        &self,
        lage: &Lage,
        sitzung: &Sitzungsdaten,
        einheit: &Einheit,
        weise: &Weise,
    ) -> Result<Urteil, Fehlercode> {
        if !self.raeume.contains(&einheit.raum) {
            return Ok(Urteil::Unsichtbar);
        }
        Ok(braind::rechte::urteil_person(
            lage,
            &sitzung.person,
            einheit,
            weise,
        ))
    }

    fn sperrgrund(
        &self,
        lage: &Lage,
        sitzung: &Sitzungsdaten,
        einheit: &Einheit,
        weise: &Weise,
    ) -> Result<Option<String>, Fehlercode> {
        Ok(braind::rechte::sperre_person(lage, &sitzung.person, einheit, weise).map(str::to_owned))
    }

    fn notiz(&self, _s: &Sitzungsdaten, _r: &str, _p: &str) -> Result<Notiz, Fehlercode> {
        Err(Fehlercode::NichtGefunden)
    }

    fn datei(
        &self,
        _l: &Lage,
        _s: &Sitzungsdaten,
        _r: &str,
        _p: &str,
    ) -> Result<Vec<u8>, Fehlercode> {
        Err(Fehlercode::NichtGefunden)
    }

    fn raum_vergessen(&self, _raum: &str) {}
}

/// The route of the option through a program: the request on stdin, the answer on stdout.
struct Befehlsweg {
    route: String,
    programm: PathBuf,
    modell: String,
}

impl Modellweg for Befehlsweg {
    fn route(&self) -> &str {
        &self.route
    }

    fn rufe(&self, anfrage: &Value) -> Result<Value, Fehlercode> {
        let mut a = anfrage.clone();
        if let Some(o) = a.as_object_mut() {
            o.insert("model".to_owned(), Value::from(self.modell.as_str()));
        }
        let mut kind = Command::new(&self.programm)
            .arg("--modell")
            .arg(&self.modell)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|_| Fehlercode::ModellwegStumm)?;
        let koerper = serde_json::to_vec(&a).map_err(|_| Fehlercode::ModellFehler)?;
        if let Some(mut ein) = kind.stdin.take() {
            ein.write_all(&koerper)
                .map_err(|_| Fehlercode::ModellwegStumm)?;
        }
        let mut roh = Vec::new();
        if let Some(mut aus) = kind.stdout.take() {
            aus.read_to_end(&mut roh)
                .map_err(|_| Fehlercode::ModellwegStumm)?;
        }
        let status = kind.wait().map_err(|_| Fehlercode::ModellwegStumm)?;
        if !status.success() {
            return Err(Fehlercode::ModellFehler);
        }
        serde_json::from_slice(&roh).map_err(|_| Fehlercode::ModellFehler)
    }
}

/// Writes the result with mode 0600: it holds paths of notes.
fn schreiben(pfad: &Path, wert: &Value) -> Result<(), String> {
    let mut o = std::fs::OpenOptions::new();
    o.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        o.mode(0o600);
    }
    let mut f = o
        .open(pfad)
        .map_err(|e| format!("{}: {e}", pfad.display()))?;
    let text = serde_json::to_vec_pretty(wert).map_err(|e| e.to_string())?;
    f.write_all(&text).map_err(|e| e.to_string())
}

/// One run over all questions with the option as given.
fn lauf(
    suche: &Stufen,
    lage: &Lage,
    sitzung: &Sitzungsdaten,
    fragen: &[(String, String)],
    k: u32,
) -> Result<Value, String> {
    let mut aus = Vec::new();
    let mut ohne = 0usize;
    for (id, q) in fragen {
        let frage = Frage {
            q: q.clone(),
            k,
            raeume: Vec::new(),
        };
        let start = Instant::now();
        let a = suche
            .suchen(lage, sitzung, &frage, &Weise::Lesen)
            .map_err(|f| format!("question {id}: {}", f.code()))?;
        let ms = start.elapsed().as_millis();
        let sortierung = a.sortierung.map(|s| {
            if !s.sortiert {
                ohne += 1;
            }
            json!({"sortiert": s.sortiert, "grund": s.grund.map(braind::Sortiergrund::code)})
        });
        aus.push(json!({
            "id": id,
            "treffer": a.treffer.iter().map(|t| t.pfad.clone()).collect::<Vec<_>>(),
            "raeume": a.treffer.iter().map(|t| t.raum.clone()).collect::<Vec<_>>(),
            "gesperrt": a.gesperrt,
            "rueckfall": a.rueckfall,
            "sortierung": sortierung,
            "ms": ms,
        }));
    }
    Ok(json!({"fragen": aus, "ohne_sortierung": ohne}))
}

fn ausfuehren(a: &Aufruf) -> Result<(), String> {
    let bytes = std::fs::read(&a.einstellungen).map_err(|e| e.to_string())?;
    let probe = lage_bauen(konfig(a, None), &bytes).map_err(|f| f.code().to_owned())?;
    let wahl = probe.sortierung.clone();
    let route = match (&wahl, &a.befehl) {
        (Some(w), Some((_, modell))) => Some((w.route.clone(), modell.clone())),
        _ => None,
    };
    let mut lage = lage_bauen(
        konfig(a, route.as_ref().map(|(r, m)| (r.as_str(), m.as_str()))),
        &bytes,
    )
    .map_err(|f| f.code().to_owned())?;
    if a.einstellung != "aus" && wahl.is_none() {
        return Err("the settings do not switch the option llm_sortierung on".to_owned());
    }
    let fragen: Vec<(String, String)> = {
        let v: Value =
            serde_json::from_slice(&std::fs::read(&a.fragen).map_err(|e| e.to_string())?)
                .map_err(|e| e.to_string())?;
        v.as_array()
            .ok_or("the questions are no list")?
            .iter()
            .map(|f| {
                let id = f["id"].as_str().ok_or("a question without id")?;
                let q = f["q"].as_str().ok_or("a question without q")?;
                Ok((id.to_owned(), q.to_owned()))
            })
            .collect::<Result<_, &str>>()?
    };
    let rechte: Arc<dyn Rechte> = Arc::new(Messrechte {
        raeume: a.raeume.clone(),
    });
    let wege: Vec<Arc<dyn Modellweg>> = match (&route, &a.befehl) {
        (Some((r, modell)), Some((programm, _))) => vec![Arc::new(Befehlsweg {
            route: r.clone(),
            programm: programm.clone(),
            modell: modell.clone(),
        })],
        _ => Vec::new(),
    };
    let suche = Stufen::starten(&lage, Arc::clone(&rechte)).mit_sortierer(Sortierer::neu(wege));
    let sitzung = Sitzungsdaten {
        person: PersonSicht {
            kennung: "messung".to_owned(),
            pseudonym: a.person.clone(),
            gruppen: Vec::new(),
            admin: false,
        },
        token: Geheim::neu(String::new()),
        auffrischen: Geheim::neu(String::new()),
    };
    let mut ergebnis = serde_json::Map::new();
    let mut einstellungen: Vec<(&str, Option<Sortierwahl>)> = Vec::new();
    if a.einstellung != "aus" {
        einstellungen.push(("an", wahl.clone()));
    }
    if a.einstellung != "an" {
        einstellungen.push(("aus", None));
    }
    let mut fehler = None;
    for (name, w) in einstellungen {
        lage.sortierung = w;
        match lauf(&suche, &lage, &sitzung, &fragen, a.k) {
            Ok(v) => {
                let _ = writeln!(
                    std::io::stdout(),
                    "suchziel: {name}: {} questions, {} without LLM-Sortierung",
                    fragen.len(),
                    v["ohne_sortierung"]
                );
                ergebnis.insert(name.to_owned(), v);
            }
            Err(f) => {
                fehler = Some(f);
                break;
            }
        }
    }
    suche.beenden();
    if let Some(f) = fehler {
        return Err(f);
    }
    schreiben(&a.aus, &json!({"k": a.k, "einstellungen": ergebnis}))
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let ergebnis = aufruf(&args).and_then(|a| ausfuehren(&a));
    match ergebnis {
        Ok(()) => ExitCode::SUCCESS,
        Err(f) => {
            let _ = writeln!(std::io::stderr(), "suchziel: {f}");
            ExitCode::from(2)
        }
    }
}
