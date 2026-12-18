//! The hook `pre-commit` (contract section 13.3, A77 before the commit): the marking of AI content of the customer of the session
//! over the staged files, with the same function as stage 16 of the core ([`crate::kennzeichnung::kennzeichnung`]).
//!
//! It reads `hook.json` and checks the hook folder exactly as the hook `pre-push` does, and every git call goes through the
//! fixed environment of [`crate::hook::git_befehl`]. Only A77 runs here: the block list, secrets, questions, the draft marking and
//! identities stay with the push. While A77 is off for the customer of the session (the default) or no session names a customer,
//! the hook ends with rc 0 without reading the staged files. Every error refuses the commit (fail closed).

use std::path::Path;

use crate::ausgabe::Ausgang;
use crate::code::Code;
use crate::eingabe::{Datei, DateiArt};
use crate::entscheid::{Entscheid, Ergebnis};
use crate::hook::{
    Ebenen, HookDatei, Ort, arbeitsbaum, ausfuehren, diff_eintraege, git, git_befehl,
    groessen_pruefen, groessen_summe, hookpfad_im_hook, inhalte_lesen, ordner_pruefen, os,
    sitzung_lesen, unter, wahlweise_lesen, wer_im_hook, zeile,
};
use crate::kennzeichnung::kennzeichnung;
use crate::pflichten::Pflichten;
use crate::programm::{DATEI_GRENZE, GRENZE, datei_lesen};
use crate::repopruefung::{self, Wessen};

/// The hook `pre-commit` in the repository of `ordner` (the program passes the current folder, where git starts the hook).
pub(crate) fn hook_pre_commit(ordner: &Path) -> Ausgang {
    match repopruefung::im_hook(ordner) {
        Ok(()) => vor_commit(ordner, GRENZE).unwrap_or_else(Ausgang::fehler),
        Err(f) => f.an(Ausgang::fehler(f.code)),
    }
}

/// The steps of the hook: hook folder and `hook.json` as for `pre-push`, the customer of the session, the duty file, then the
/// staged files when the rule of the customer is on. `grenze` bounds the sum of the sizes of the staged contents.
fn vor_commit(ordner: &Path, grenze: usize) -> Result<Ausgang, Code> {
    crate::hook::vertrautes_git().ok_or(Code::Intern)?;
    crate::hook::hookleer_pruefen()?;
    crate::hook::leere_konfig_vorab();
    let baum = arbeitsbaum(ordner, Wessen::Hook).ok_or(Code::Intern)?;
    let ordner_roh = hookpfad_im_hook(ordner).ok_or(Code::HookpfadFalsch)?;
    // The account comes from hook.json; whether hook.json may be trusted is the check of its rights.
    let hookordner = std::fs::canonicalize(&ordner_roh).map_err(|_| Code::HookFehlt)?;
    let datei = HookDatei::lesen(&hookordner)?;
    let wer = wer_im_hook(&datei.konto, &baum);
    ordner_pruefen(&hookordner, &wer)?;
    if datei.pfade().any(|p| unter(p, &baum)) {
        return Err(Code::HookordnerSchreibbar);
    }
    crate::hook::git_waehlen(&datei, &wer)?;
    let kunde = match wahlweise_lesen(datei.sitzung.as_ref())? {
        Some(b) => sitzung_lesen(&b).ok_or(Code::Eingabe)?.1,
        None => None,
    };
    // The duty file must be valid even while no rule is on: without it the hook cannot know whether A77 is off (fail closed).
    let pflichten = datei_lesen(&datei.pflichten, DATEI_GRENZE)
        .and_then(|roh| Pflichten::laden(&roh).ok())
        .ok_or(Code::PflichtenUngueltig)?;
    let regel = kunde
        .as_deref()
        .and_then(|k| pflichten.ki_kennzeichnung.get(k))
        .filter(|r| r.an);
    if regel.is_none() {
        return Ok(Ausgang::entschieden(&Entscheid::ohne_funde(
            Ergebnis::Erlaubt,
            None,
        )));
    }
    let dateien = gestagt(Some(ordner), grenze)?;
    let funde = kennzeichnung(regel, &dateien);
    let entscheid = match funde.first() {
        Some(erster) => Entscheid::abgelehnt(erster.stufe, funde),
        None => Entscheid::ohne_funde(Ergebnis::Erlaubt, None),
    };
    Ok(Ausgang::entschieden(&entscheid))
}

/// The commit the staged files are compared with: `HEAD`, before the first commit the empty tree of the object format of the
/// repository (`git hash-object -t tree --stdin` over no bytes; nothing is written).
fn basis(ordner: Option<&Path>) -> Option<String> {
    let kopf = git(
        ordner,
        &[
            os("rev-parse"),
            os("--verify"),
            os("-q"),
            os("HEAD^{commit}"),
        ],
        Wessen::Hook,
    );
    if let Some(k) = kopf {
        return zeile(&k);
    }
    let ort = Ort::Repo {
        ordner,
        wessen: Wessen::Hook,
    };
    let befehl = git_befehl(
        ort,
        Ebenen::Fest,
        None,
        &[os("hash-object"), os("-t"), os("tree"), os("--stdin")],
    )?;
    zeile(&ausfuehren(befehl, Some(Vec::new()))?)
}

/// The staged changes with the full content of their new versions: `git diff-index --cached` against [`basis`] in the index git
/// names for the hook (`GIT_INDEX_FILE` stays, so `git commit -a` and `git commit <pfad>` show the files they commit). The sizes
/// of the blobs are summed before any content is read; beyond `grenze` bytes the answer is `et.eingabe_gross` (as in the hook
/// `pre-push`, contract 13.3). A size, a content or a path that cannot be read is `et.eingabe` (fail closed). A submodule
/// carries the hash of its commit as content, a deleted file none.
fn gestagt(ordner: Option<&Path>, grenze: usize) -> Result<Vec<Datei>, Code> {
    let basis = basis(ordner).ok_or(Code::Eingabe)?;
    let aus = git(
        ordner,
        &[
            os("diff-index"),
            os("--cached"),
            os("-z"),
            os("--no-renames"),
            os("--raw"),
            os(&basis),
        ],
        Wessen::Hook,
    )
    .ok_or(Code::Eingabe)?;
    let eintraege = diff_eintraege(&aus).ok_or(Code::Eingabe)?;
    let blobs: Vec<&str> = eintraege
        .iter()
        .filter_map(|(_, a)| a.objekt.as_ref())
        .filter(|(_, gitlink)| !gitlink)
        .map(|(h, _)| h.as_str())
        .collect();
    groessen_pruefen(groessen_summe(ordner, &blobs).ok_or(Code::Eingabe)?, grenze)?;
    let mut inhalte = inhalte_lesen(ordner, &blobs)
        .ok_or(Code::Eingabe)?
        .into_iter();
    eintraege
        .into_iter()
        .map(|(pfad, a)| {
            let pfad = String::from_utf8(pfad).ok()?;
            let art = match a.art {
                "neu" => DateiArt::Neu,
                "geloescht" => DateiArt::Geloescht,
                _ => DateiArt::Geaendert,
            };
            let inhalt = match a.objekt {
                None => None,
                Some((h, true)) => Some(h.into_bytes()),
                Some((_, false)) => Some(inhalte.next()?),
            };
            Some(Datei { pfad, art, inhalt })
        })
        .collect::<Option<Vec<Datei>>>()
        .ok_or(Code::Eingabe)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;
    use std::process::Command;

    /// A fresh folder in the temporary folder of the system with a repository `repo`; `git` runs there without the configuration
    /// of the system or the user and with a fixed identity; its own commits run no hook. Removed by the caller.
    fn testrepo(name: &str) -> (PathBuf, impl Fn(&[&str]) -> String) {
        let wurzel =
            std::env::temp_dir().join(format!("wb-exporttor-vc-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&wurzel);
        std::fs::create_dir_all(wurzel.join("repo")).expect("folder");
        let wurzel = std::fs::canonicalize(&wurzel).expect("folder");
        let repo = wurzel.join("repo");
        let g = move |args: &[&str]| {
            let aus = Command::new("git")
                .args(args)
                .current_dir(&repo)
                .env("GIT_CONFIG_NOSYSTEM", "1")
                .env("GIT_CONFIG_GLOBAL", "/dev/null")
                .env("GIT_AUTHOR_NAME", "Test")
                .env("GIT_AUTHOR_EMAIL", concat!("test", "@example.invalid"))
                .env("GIT_COMMITTER_NAME", "Test")
                .env("GIT_COMMITTER_EMAIL", concat!("test", "@example.invalid"))
                .output()
                .expect("git");
            assert!(
                aus.status.success(),
                "git {args:?}: {}",
                String::from_utf8_lossy(&aus.stderr)
            );
            String::from_utf8(aus.stdout)
                .expect("utf-8")
                .trim_end()
                .to_owned()
        };
        g(&["init", "-q", "-b", "main"]);
        (wurzel, g)
    }

    fn schreibe(ordner: &Path, pfad: &str, text: &str) {
        let ziel = ordner.join(pfad);
        std::fs::create_dir_all(ziel.parent().expect("parent")).expect("folder");
        std::fs::write(ziel, text).expect("file");
    }

    fn datei(pfad: &str, art: DateiArt, inhalt: Option<&str>) -> Datei {
        Datei {
            pfad: pfad.to_owned(),
            art,
            inhalt: inhalt.map(|t| t.as_bytes().to_vec()),
        }
    }

    #[test]
    fn gestagte_dateien_mit_inhalt() {
        if !crate::hook::git_erlaubt(None) {
            return;
        }
        let (wurzel, g) = testrepo("gestagt");
        let repo = wurzel.join("repo");
        let r = Some(repo.as_path());
        // Before the first commit: every staged file is new (against the empty tree).
        assert_eq!(gestagt(r, GRENZE), Ok(Vec::new()));
        schreibe(&repo, "a.md", "eins\n");
        schreibe(&repo, "weg.md", "weg\n");
        schreibe(&repo, "alt.rs", "alt\n");
        g(&["add", "a.md", "weg.md", "alt.rs"]);
        assert_eq!(
            gestagt(r, GRENZE),
            Ok(vec![
                datei("a.md", DateiArt::Neu, Some("eins\n")),
                datei("alt.rs", DateiArt::Neu, Some("alt\n")),
                datei("weg.md", DateiArt::Neu, Some("weg\n")),
            ])
        );
        g(&[
            "-c",
            "core.hooksPath=/dev/null",
            "commit",
            "-q",
            "-m",
            "eins",
        ]);
        assert_eq!(gestagt(r, GRENZE), Ok(Vec::new()));
        // A changed file, a deletion and a rename (without renames: the old path deleted, the new one new). A change of the work
        // tree that is not staged does not count; the staged version does.
        schreibe(&repo, "a.md", "zwei\n");
        g(&["add", "a.md"]);
        schreibe(&repo, "a.md", "drei\n");
        g(&["rm", "-q", "weg.md"]);
        g(&["mv", "alt.rs", "neu.rs"]);
        let sub = "3".repeat(40);
        g(&[
            "update-index",
            "--add",
            "--cacheinfo",
            &format!("160000,{sub},modul"),
        ]);
        assert_eq!(
            gestagt(r, GRENZE),
            Ok(vec![
                datei("a.md", DateiArt::Geaendert, Some("zwei\n")),
                datei("alt.rs", DateiArt::Geloescht, None),
                datei("modul", DateiArt::Neu, Some(&sub)),
                datei("neu.rs", DateiArt::Neu, Some("alt\n")),
                datei("weg.md", DateiArt::Geloescht, None),
            ])
        );
        // The sum of the sizes counts before any content is read: 5 + 4 bytes; a submodule has no blob.
        assert_eq!(gestagt(r, 9).map(|d| d.len()), Ok(5));
        assert_eq!(gestagt(r, 8), Err(Code::EingabeGross));
        let _ = std::fs::remove_dir_all(&wurzel);
    }

    #[test]
    fn basis_vor_und_nach_dem_ersten_commit() {
        if !crate::hook::git_erlaubt(None) {
            return;
        }
        let (wurzel, g) = testrepo("basis");
        let repo = wurzel.join("repo");
        let leer = g(&["hash-object", "-t", "tree", "/dev/null"]);
        assert_eq!(basis(Some(&repo)), Some(leer));
        g(&[
            "-c",
            "core.hooksPath=/dev/null",
            "commit",
            "-q",
            "--allow-empty",
            "-m",
            "eins",
        ]);
        assert_eq!(basis(Some(&repo)), Some(g(&["rev-parse", "HEAD"])));
        let _ = std::fs::remove_dir_all(&wurzel);
    }

    /// The whole hook over a hook folder with POSIX rights (under Windows the access lists decide, contract 13.4; this
    /// hook has no case of its own there).
    #[cfg(unix)]
    mod posix {
        use super::{datei, schreibe, testrepo};
        use crate::ausgabe::Ausgang;
        use crate::code::Code;
        use crate::eingabe::DateiArt;
        use crate::entscheid::{Entscheid, Ergebnis};
        use crate::kennzeichnung::kennzeichnung;
        use crate::pflichten::Pflichten;
        use crate::programm::GRENZE;
        use crate::vorcommit::vor_commit;
        use std::path::Path;

        /// The hook folder of a test: both hooks, `hook.json` for the account `konto` (not the own one, so the own files are not
        /// writable for it), the duty file and the session in `daten`; `core.hooksPath` of the repository names the folder.
        fn einrichten(
            wurzel: &Path,
            g: &impl Fn(&[&str]) -> String,
            pflichten: &str,
            sitzung: Option<&str>,
        ) {
            use std::os::unix::fs::{MetadataExt as _, PermissionsExt as _};
            let hooks = wurzel.join("hooks");
            let daten = wurzel.join("daten");
            for d in [wurzel, hooks.as_path(), daten.as_path()] {
                std::fs::create_dir_all(d).expect("folder");
                std::fs::set_permissions(d, std::fs::Permissions::from_mode(0o755)).expect("mode");
            }
            for name in ["pre-push", "pre-commit"] {
                std::fs::write(hooks.join(name), "#!/bin/sh\nexit 0\n").expect("hook");
                std::fs::set_permissions(hooks.join(name), std::fs::Permissions::from_mode(0o755))
                    .expect("mode");
            }
            let konto = std::fs::metadata(wurzel).expect("root").uid() + 1;
            let d = |n: &str| daten.join(n).to_string_lossy().into_owned();
            let hj = format!(
                "{{\"fassung\":1,\"konto\":\"{konto}\",\"optionen\":\"{}\",\"pflichten\":\"{}\",\"sitzung\":\"{}\"}}",
                d("optionen.json"),
                d("pflichten.json"),
                d("sitzung.json")
            );
            std::fs::write(hooks.join("hook.json"), hj).expect("hook.json");
            std::fs::set_permissions(
                hooks.join("hook.json"),
                std::fs::Permissions::from_mode(0o644),
            )
            .expect("mode");
            std::fs::write(daten.join("optionen.json"), "{}").expect("options");
            let _ = std::fs::remove_file(daten.join("pflichten.json"));
            if !pflichten.is_empty() {
                std::fs::write(daten.join("pflichten.json"), pflichten).expect("duties");
            }
            let _ = std::fs::remove_file(daten.join("sitzung.json"));
            if let Some(s) = sitzung {
                std::fs::write(daten.join("sitzung.json"), s).expect("session");
            }
            g(&["config", "core.hooksPath", &hooks.to_string_lossy()]);
        }

        const AN: &str = r#"{"entwurf_sperrt":true,"entwurfsmarkierung":false,"fassung":1,"ki_kennzeichnung":{"k-beispiel":{"an":true,"orte":["doku"],"text":"Mit KI erstellt."}}}"#;
        const AUS: &str = r#"{"entwurf_sperrt":true,"entwurfsmarkierung":false,"fassung":1,"ki_kennzeichnung":{"k-beispiel":{"an":false,"orte":["doku"],"text":"Mit KI erstellt."}}}"#;
        const SITZUNG: &str = r#"{"kunde":"k-beispiel","projekt":"p-beispiel"}"#;

        fn entscheidung(a: &Result<Ausgang, Code>) -> Result<(u8, String), Code> {
            a.clone().map(|x| (x.rc, x.stdout))
        }

        #[test]
        fn a77_vor_dem_commit() {
            use std::os::unix::fs::PermissionsExt as _;
            if !crate::hook::git_erlaubt(None) {
                return;
            }
            let (wurzel, g) = testrepo("ganz");
            let repo = wurzel.join("repo");
            schreibe(&repo, "notizen/ohne.md", "Text\n");
            schreibe(&repo, "notizen/mit.md", "Mit KI erstellt.\nText\n");
            schreibe(&repo, "src/lib.rs", "pub fn a() {}\n");
            g(&["add", "notizen", "src"]);
            let erlaubt = Ausgang::entschieden(&Entscheid::ohne_funde(Ergebnis::Erlaubt, None));
            let lauf = || vor_commit(&repo, GRENZE);
            // A77 on for the customer of the session: the staged doku file without the text is refused, the one with it and the
            // source file (not a place of the rule) are not.
            einrichten(&wurzel, &g, AN, Some(SITZUNG));
            let a = lauf().expect("decided");
            assert_eq!(a.rc, 1);
            let soll = Entscheid::abgelehnt(
                Code::KennzeichnungFehlt,
                kennzeichnung(
                    Pflichten::laden(AN.as_bytes())
                        .expect("valid")
                        .ki_kennzeichnung
                        .get("k-beispiel"),
                    &[
                        datei(
                            "notizen/mit.md",
                            DateiArt::Neu,
                            Some("Mit KI erstellt.\nText\n"),
                        ),
                        datei("notizen/ohne.md", DateiArt::Neu, Some("Text\n")),
                        datei("src/lib.rs", DateiArt::Neu, Some("pub fn a() {}\n")),
                    ],
                ),
            );
            assert_eq!(soll.funde.len(), 1);
            assert_eq!(soll.funde[0].aenderung, Some(1));
            assert_eq!(a, Ausgang::entschieden(&soll));
            // A file over the limit: refused before any content is read.
            assert_eq!(
                entscheidung(&vor_commit(&repo, 10)),
                Err(Code::EingabeGross)
            );
            // A77 off, no session, a session without a customer, another customer: rc 0, nothing staged is read (the limit 0 would
            // refuse any read).
            for (pflichten, sitzung) in [
                (AUS, Some(SITZUNG)),
                (AN, None),
                (AN, Some(r#"{"kunde":null,"projekt":"p-beispiel"}"#)),
                (AN, Some(r#"{"kunde":"k-anderer","projekt":"p-beispiel"}"#)),
            ] {
                einrichten(&wurzel, &g, pflichten, sitzung);
                assert_eq!(vor_commit(&repo, 0), Ok(erlaubt.clone()), "{sitzung:?}");
            }
            // With the text in every doku file: rc 0.
            einrichten(&wurzel, &g, AN, Some(SITZUNG));
            schreibe(&repo, "notizen/ohne.md", "Text\nMit KI erstellt.\n");
            g(&["add", "notizen"]);
            assert_eq!(lauf(), Ok(erlaubt.clone()));
            // Fail closed: a duty file that is missing or not valid, a session that is not valid, a writable hook.json, a missing
            // pre-commit.
            einrichten(&wurzel, &g, "", Some(SITZUNG));
            assert_eq!(entscheidung(&lauf()), Err(Code::PflichtenUngueltig));
            einrichten(&wurzel, &g, "{}", None);
            assert_eq!(entscheidung(&lauf()), Err(Code::PflichtenUngueltig));
            einrichten(&wurzel, &g, AN, Some("{}"));
            assert_eq!(entscheidung(&lauf()), Err(Code::Eingabe));
            einrichten(&wurzel, &g, AUS, Some(SITZUNG));
            std::fs::set_permissions(
                wurzel.join("hooks/hook.json"),
                std::fs::Permissions::from_mode(0o666),
            )
            .expect("mode");
            assert_eq!(entscheidung(&lauf()), Err(Code::HookordnerSchreibbar));
            einrichten(&wurzel, &g, AUS, Some(SITZUNG));
            std::fs::remove_file(wurzel.join("hooks/pre-commit")).expect("remove");
            assert_eq!(entscheidung(&lauf()), Err(Code::HookFehlt));
            // A path of hook.json below the work tree.
            einrichten(&wurzel, &g, AUS, Some(SITZUNG));
            let hj = std::fs::read_to_string(wurzel.join("hooks/hook.json")).expect("hook.json");
            let innen = repo.join("s.json").to_string_lossy().into_owned();
            let hj = hj.replace(
                &wurzel
                    .join("daten/sitzung.json")
                    .to_string_lossy()
                    .into_owned(),
                &innen,
            );
            std::fs::write(wurzel.join("hooks/hook.json"), hj).expect("hook.json");
            assert_eq!(entscheidung(&lauf()), Err(Code::HookordnerSchreibbar));
            // Without core.hooksPath the hook folder is unknown.
            g(&["config", "--unset", "core.hooksPath"]);
            assert_eq!(entscheidung(&lauf()), Err(Code::HookpfadFalsch));
            let _ = std::fs::remove_dir_all(&wurzel);
        }
    }
}
