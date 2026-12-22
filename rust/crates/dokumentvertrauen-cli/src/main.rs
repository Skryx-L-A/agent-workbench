//! Kommandozeile des Kerns der Dokumentvertrauensbewertung: `--version`, der Prüfstand und die Skalierungsmessung.

#![allow(
    missing_docs,
    unused_qualifications,
    clippy::print_stdout,
    clippy::print_stderr,
    clippy::pedantic,
    clippy::unwrap_used,
    reason = "a command line program prints its results; the commands are taken over as they were"
)]

use std::fs::File;
use std::io::BufReader;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use dokumentvertrauen::ml::skalierung;
use dokumentvertrauen::pruefstand;

const HILFE: &str = "dokumentvertrauen: Dokumentvertrauensbewertung in Rust

Aufruf:
  dokumentvertrauen --version
  dokumentvertrauen pruefstand <datei> [--einheit <name>]...
  dokumentvertrauen ml-skalierung <datei> [--umfang klein|gross] [--art lr|gbdt|n|gemischt]
                    [--fits <n>] [--folds <n>] [--threads <a,b,...>] [--wiederholungen <n>]

pruefstand: spielt aufgezeichnete Fälle (JSONL im Fallformat vertrauen-rust-faelle/1) gegen die Einheiten ab und
  prüft sie bitgleich; --einheit schränkt auf eine Einheit ein (mehrfach möglich).
ml-skalierung: misst unabhängige ML-Fits seriell und mit rayon auf mehreren Threads (jeder Fit bitgleich).
  Standard: --umfang gross --art gemischt --fits 32 --folds 8 --threads 1,2,4,8,16 --wiederholungen 3.
";

#[derive(Clone, Copy)]
enum UmfangArg {
    Klein,
    Gross,
}

#[derive(Clone, Copy)]
enum ArtArg {
    Lr,
    Gbdt,
    N,
    Gemischt,
}

struct SkalierungArgs {
    datei: PathBuf,
    umfang: UmfangArg,
    art: ArtArg,
    fits: usize,
    folds: usize,
    threads: Vec<usize>,
    wiederholungen: usize,
}

enum Befehl {
    Version,
    Hilfe,
    Pruefstand {
        datei: PathBuf,
        einheiten: Vec<String>,
    },
    MlSkalierung(SkalierungArgs),
}

/// `--name=wert` wird zu `("--name", Some("wert"))`, alles andere bleibt ganz.
fn zerlege(argument: &str) -> (String, Option<String>) {
    match argument.split_once('=') {
        Some((name, wert)) if name.starts_with("--") => (name.to_owned(), Some(wert.to_owned())),
        _ => (argument.to_owned(), None),
    }
}

fn nimm(
    inline: Option<String>,
    rest: &mut std::vec::IntoIter<String>,
    name: &str,
) -> Result<String, String> {
    inline
        .or_else(|| rest.next())
        .ok_or_else(|| format!("{name} braucht einen Wert"))
}

fn zahl(text: &str, name: &str) -> Result<usize, String> {
    text.parse::<usize>()
        .map_err(|_| format!("{name}: keine Zahl: {text}"))
}

fn lies_befehl(argumente: Vec<String>) -> Result<Befehl, String> {
    let mut rest = argumente.into_iter();
    let Some(erstes) = rest.next() else {
        return Ok(Befehl::Hilfe);
    };
    match erstes.as_str() {
        "--version" | "-V" => Ok(Befehl::Version),
        "--help" | "-h" | "help" => Ok(Befehl::Hilfe),
        "pruefstand" => {
            let mut datei = None;
            let mut einheiten = Vec::new();
            while let Some(argument) = rest.next() {
                let (name, inline) = zerlege(&argument);
                match name.as_str() {
                    "--einheit" => einheiten.push(nimm(inline, &mut rest, "--einheit")?),
                    n if n.starts_with("--") => return Err(format!("unbekannte Option {n}")),
                    _ => {
                        if datei.replace(PathBuf::from(argument)).is_some() {
                            return Err("nur eine Datei erlaubt".to_owned());
                        }
                    }
                }
            }
            Ok(Befehl::Pruefstand {
                datei: datei.ok_or("Datei fehlt")?,
                einheiten,
            })
        }
        "ml-skalierung" => {
            let mut a = SkalierungArgs {
                datei: PathBuf::new(),
                umfang: UmfangArg::Gross,
                art: ArtArg::Gemischt,
                fits: 32,
                folds: 8,
                threads: vec![1, 2, 4, 8, 16],
                wiederholungen: 3,
            };
            let mut datei = None;
            while let Some(argument) = rest.next() {
                let (name, inline) = zerlege(&argument);
                match name.as_str() {
                    "--umfang" => {
                        a.umfang = match nimm(inline, &mut rest, "--umfang")?.as_str() {
                            "klein" => UmfangArg::Klein,
                            "gross" => UmfangArg::Gross,
                            anderes => return Err(format!("--umfang: unbekannt: {anderes}")),
                        };
                    }
                    "--art" => {
                        a.art = match nimm(inline, &mut rest, "--art")?.as_str() {
                            "lr" => ArtArg::Lr,
                            "gbdt" => ArtArg::Gbdt,
                            "n" => ArtArg::N,
                            "gemischt" => ArtArg::Gemischt,
                            anderes => return Err(format!("--art: unbekannt: {anderes}")),
                        };
                    }
                    "--fits" => a.fits = zahl(&nimm(inline, &mut rest, "--fits")?, "--fits")?,
                    "--folds" => a.folds = zahl(&nimm(inline, &mut rest, "--folds")?, "--folds")?,
                    "--wiederholungen" => {
                        a.wiederholungen = zahl(
                            &nimm(inline, &mut rest, "--wiederholungen")?,
                            "--wiederholungen",
                        )?;
                    }
                    "--threads" => {
                        a.threads = nimm(inline, &mut rest, "--threads")?
                            .split(',')
                            .map(|t| zahl(t, "--threads"))
                            .collect::<Result<_, _>>()?;
                    }
                    n if n.starts_with("--") => return Err(format!("unbekannte Option {n}")),
                    _ => {
                        if datei.replace(PathBuf::from(argument)).is_some() {
                            return Err("nur eine Datei erlaubt".to_owned());
                        }
                    }
                }
            }
            a.datei = datei.ok_or("Datei fehlt")?;
            Ok(Befehl::MlSkalierung(a))
        }
        anderes => Err(format!("unbekannter Befehl {anderes}")),
    }
}

fn skalierung_lauf(a: &SkalierungArgs) -> Result<bool, String> {
    let SkalierungArgs {
        datei,
        umfang,
        art,
        fits,
        folds,
        threads,
        wiederholungen,
    } = a;
    let quelle = File::open(datei).map_err(|e| format!("{}: {e}", datei.display()))?;
    let umfang = match umfang {
        UmfangArg::Klein => skalierung::Umfang::Klein,
        UmfangArg::Gross => skalierung::Umfang::Gross,
    };
    let art = match art {
        ArtArg::Lr => skalierung::Art::Lr,
        ArtArg::Gbdt => skalierung::Art::Gbdt,
        ArtArg::N => skalierung::Art::N,
        ArtArg::Gemischt => skalierung::Art::Gemischt,
    };
    let grundlage = skalierung::lade(BufReader::with_capacity(1 << 20, quelle), umfang)
        .map_err(|e| e.to_string())?;
    let auftraege = grundlage.fits(art, *fits, *folds);
    println!(
        "{} Fits auf {} Zeilen, je Fit ohne eine von {} Gruppenfalten, {} Kerne verfügbar",
        auftraege.len(),
        grundlage.anzahl_zeilen(),
        (*folds).max(2),
        std::thread::available_parallelism().map_or(0, |n| n.get())
    );
    let laeufe = skalierung::messe(&auftraege, threads, *wiederholungen, |m| println!("{m}"))
        .map_err(|e| e.to_string())?;
    let seriell = laeufe.first().map_or(f64::NAN, |l| l.sekunden);
    println!("| Lauf | Wandzeit s | Beschleunigung | Auslastung je Thread | bitgleich |");
    println!("| --- | ---: | ---: | ---: | --- |");
    for lauf in &laeufe {
        let (name, faktor) = if lauf.threads == 0 {
            ("seriell".to_owned(), 1.0)
        } else {
            (format!("{} Threads", lauf.threads), seriell / lauf.sekunden)
        };
        let je_thread = if lauf.threads == 0 {
            1.0
        } else {
            faktor / lauf.threads as f64
        };
        println!(
            "| {name} | {:.3} | {faktor:.2} | {:.0} % | {} |",
            lauf.sekunden,
            100.0 * je_thread,
            if lauf.bitgleich { "ja" } else { "NEIN" }
        );
    }
    Ok(laeufe.iter().all(|l| l.bitgleich))
}

fn pruefstand_lauf(datei: &Path, einheiten: &[String]) -> Result<bool, String> {
    let quelle = File::open(datei).map_err(|e| format!("{}: {e}", datei.display()))?;
    let start = std::time::Instant::now();
    let bilanz = pruefstand::spiele_ab(BufReader::with_capacity(1 << 20, quelle), einheiten, |m| {
        println!("{m}");
    })
    .map_err(|e| e.to_string())?;
    let (mut gleich, mut ungleich) = (0, 0);
    for (einheit, b) in &bilanz {
        println!(
            "{einheit}: {}/{} gleich, Rechenzeit {:.3} s",
            b.gleich,
            b.gleich + b.ungleich,
            b.rechenzeit.as_secs_f64()
        );
        gleich += b.gleich;
        ungleich += b.ungleich;
    }
    let gesamt = gleich + ungleich;
    let anteil = if gesamt == 0 {
        0.0
    } else {
        100.0 * gleich as f64 / gesamt as f64
    };
    println!(
        "Vergleich: {gleich}/{gesamt} gleich ({anteil:.2} %), {ungleich} abweichend, \
         Wandzeit {:.3} s",
        start.elapsed().as_secs_f64()
    );
    Ok(ungleich == 0 && gesamt > 0)
}

fn ergebnis(r: Result<bool, String>) -> ExitCode {
    match r {
        Ok(true) => ExitCode::SUCCESS,
        Ok(false) => ExitCode::FAILURE,
        Err(fehler) => {
            eprintln!("Fehler: {fehler}");
            ExitCode::from(2)
        }
    }
}

fn main() -> ExitCode {
    match lies_befehl(std::env::args().skip(1).collect()) {
        Ok(Befehl::Version) => {
            println!("dokumentvertrauen {}", env!("CARGO_PKG_VERSION"));
            ExitCode::SUCCESS
        }
        Ok(Befehl::Hilfe) => {
            print!("{HILFE}");
            ExitCode::SUCCESS
        }
        Ok(Befehl::Pruefstand { datei, einheiten }) => {
            ergebnis(pruefstand_lauf(&datei, &einheiten))
        }
        Ok(Befehl::MlSkalierung(a)) => ergebnis(skalierung_lauf(&a)),
        Err(fehler) => {
            eprintln!("Fehler: {fehler}\n\n{HILFE}");
            ExitCode::from(2)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn befehl(teile: &[&str]) -> Result<Befehl, String> {
        lies_befehl(teile.iter().map(|t| (*t).to_owned()).collect())
    }

    #[test]
    fn befehlszeile_wird_gelesen() {
        assert!(matches!(befehl(&["--version"]), Ok(Befehl::Version)));
        assert!(matches!(befehl(&[]), Ok(Befehl::Hilfe)));
        let Ok(Befehl::Pruefstand { datei, einheiten }) =
            befehl(&["pruefstand", "f.jsonl", "--einheit", "a", "--einheit=b"])
        else {
            panic!("pruefstand");
        };
        assert_eq!(
            (datei, einheiten),
            (PathBuf::from("f.jsonl"), vec!["a".into(), "b".into()])
        );
        let Ok(Befehl::MlSkalierung(a)) = befehl(&["ml-skalierung", "f.jsonl"]) else {
            panic!("ml-skalierung");
        };
        assert_eq!((a.fits, a.folds, a.wiederholungen), (32, 8, 3));
        assert_eq!(a.threads, [1, 2, 4, 8, 16]);
        let Ok(Befehl::MlSkalierung(a)) = befehl(&[
            "ml-skalierung",
            "--umfang",
            "klein",
            "--art=lr",
            "--fits",
            "4",
            "--folds",
            "3",
            "--threads",
            "1,2",
            "--wiederholungen",
            "1",
            "f.jsonl",
        ]) else {
            panic!("ml-skalierung mit Optionen");
        };
        assert!(matches!((a.umfang, a.art), (UmfangArg::Klein, ArtArg::Lr)));
        assert_eq!(
            (a.fits, a.folds, a.wiederholungen, a.threads),
            (4, 3, 1, vec![1, 2])
        );
    }

    #[test]
    fn fehlerhafte_befehlszeile_wird_abgelehnt() {
        for schlecht in [
            vec!["unbekannt"],
            vec!["pruefstand"],
            vec!["pruefstand", "a", "b"],
            vec!["pruefstand", "a", "--einheit"],
            vec!["pruefstand", "a", "--nichts"],
            vec!["ml-skalierung"],
            vec!["ml-skalierung", "a", "--umfang", "riesig"],
            vec!["ml-skalierung", "a", "--art", "x"],
            vec!["ml-skalierung", "a", "--fits", "viele"],
            vec!["ml-skalierung", "a", "--threads", "1,x"],
        ] {
            assert!(befehl(&schlecht).is_err(), "{schlecht:?}");
        }
    }
}
