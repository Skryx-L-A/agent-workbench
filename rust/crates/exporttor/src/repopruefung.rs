//! The check that stands before every git call in the repository of an agent (contract section 13.3, paragraph „Prüfung vor
//! jedem Aufruf im Repo des Agenten“).
//!
//! `<git>/config` is a full configuration of git: whoever writes it names programs that git starts with the rights of the
//! caller. The file `.git` of a linked work tree lies in the work tree, where the agent replaces it, and names the git folder
//! that git takes. So the check reads both without git in that repository: the form of `.git`, then the kind, the rights and the
//! content of `<git>/config`. git only splits the bytes of `config` into keys, from stdin and outside the repository.
//!
//! With `extensions.worktreeConfig` on git reads `config.worktree` as well. `push` refuses the extension; the start check and
//! the hooks let the person have it (a sparse checkout needs it) and refuse an include in that file instead.
//!
//! In a hook in the own clone of the agent nothing of this is checked: he writes all of it, and no call outside reads it.

use std::io::ErrorKind;
use std::path::{Path, PathBuf};

use crate::ausgabe::Ausgang;
use crate::code::Code;
use crate::hook::{Ebenen, Ort, Wer, ausfuehren, eintrag_schreibbar, git, git_befehl, os, zeile};
#[cfg(not(windows))]
use crate::hook::{fuer_andere_schreibbar, rechte};
use crate::programm::{DATEI_GRENZE, datei_lesen};

/// Whose repository a git call runs in, and so which check stands before it.
#[derive(Debug, Clone, Copy)]
pub(crate) enum Wessen<'a> {
    /// The repository git started the hook in. git chose its folder and read its configuration before the hook runs, so the hook
    /// checks the content of the configuration once at its start ([`im_hook`]) and keeps the variables that name the repository.
    Hook,
    /// The repository the caller of `push` or `einrichtung-pruefen` names: [`pruefen`] before every call.
    Agent {
        /// A folder of the product outside every repository; git splits the bytes of `config` there.
        ausserhalb: &'a Path,
        /// Whom the rights of `<git>/config` are judged for, with the own accounts and every folder above (`push`); `None`: only
        /// group and others count, and `extensions.worktreeConfig` may be on (`einrichtung-pruefen`, the repository of the
        /// person).
        streng: Option<&'a Wer>,
    },
    /// The repository of the person that `einrichtung-umstellen` names: before every call only the form of `.git`
    /// ([`git_ordner`]). The step judges the configuration itself before its one call there, and it must also run where group
    /// or others may write `config`, because it takes that right away (contract 13.7).
    Person,
}

/// A refusal with the fixed text that says what differs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Fehler {
    pub(crate) code: Code,
    pub(crate) grund: Option<&'static str>,
}

impl From<Code> for Fehler {
    fn from(code: Code) -> Self {
        Self { code, grund: None }
    }
}

impl Fehler {
    pub(crate) fn abweichung(grund: &'static str) -> Self {
        Self {
            code: Code::HookpfadFalsch,
            grund: Some(grund),
        }
    }

    /// `ausgang` with the reason as a line of its own on stderr, after the line of the code (contract 13.4).
    pub(crate) fn an(self, mut ausgang: Ausgang) -> Ausgang {
        if let Some(g) = self.grund {
            ausgang.stderr.push_str(g);
            ausgang.stderr.push('\n');
        }
        ausgang
    }
}

/// The folders of a checked repository, resolved; git gets exactly these ([`git_befehl`]).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct GitOrdner {
    /// The top of the work tree.
    pub(crate) baum: PathBuf,
    /// The git folder of this work tree: `<git>/worktrees/<name>`, or `<git>` itself.
    pub(crate) eigen: PathBuf,
    /// The common git folder `<git>`.
    pub(crate) gemeinsam: PathBuf,
}

// The reasons: fixed ASCII, never a path or a value.
const GIT_FORM: &str = ".git gehoert zu keinem Git-Ordner dieses Worktrees";
pub(crate) const KEINE_DATEI: &str = "config des Git-Ordners ist keine Datei";
const SCHREIBBAR: &str = "config des Git-Ordners ist fuer andere schreibbar";
pub(crate) const UNLESBAR: &str = "config des Git-Ordners ist nicht lesbar";
pub(crate) const EINBINDUNG: &str = "config des Git-Ordners bindet eine andere Datei ein";
const ERWEITERUNG: &str = "extensions.worktreeConfig ist an";
pub(crate) const WORKTREE: &str =
    "config.worktree bindet eine andere Datei ein oder ist nicht lesbar";

/// The repository in `repo`, the top of its work tree: the form of `.git` ([`git_ordner`]), then `<git>/config` as a plain file
/// that binds no other file and is not writable ([`Wessen::Agent`]). For `push` (`streng`) `extensions.worktreeConfig` is off;
/// else `config.worktree` binds no other file either. Every deviation is `et.hookpfad_falsch` with its reason (fail closed).
/// Returns the folders for the call.
pub(crate) fn pruefen(
    repo: &Path,
    ausserhalb: &Path,
    streng: Option<&Wer>,
) -> Result<GitOrdner, Fehler> {
    let ordner = git_ordner(repo).ok_or(Fehler::abweichung(GIT_FORM))?;
    let git = &ordner.gemeinsam;
    let config = git.join("config");
    let ort = Ort::Ausserhalb(ausserhalb);
    include_pruefen(&config, ort).map_err(Fehler::abweichung)?;
    match streng {
        Some(_) => erweiterung_pruefen(&config, ort),
        None => worktree_include_pruefen(&ordner.eigen, ort),
    }
    .map_err(Fehler::abweichung)?;
    let offen = match streng {
        Some(wer) => {
            [&config, git]
                .into_iter()
                .any(|p| eintrag_schreibbar(p, wer, false))
                || git
                    .ancestors()
                    .skip(1)
                    .any(|p| eintrag_schreibbar(p, wer, true))
        }
        None => [&config, git].into_iter().any(|p| fuer_andere_offen(p)),
    };
    if offen {
        return Err(Fehler::abweichung(SCHREIBBAR));
    }
    Ok(ordner)
}

/// The check at the start of a hook in the repository of `ordner`: no include in its configuration, unless it is the own clone
/// of an agent ([`eigener_klon`]).
pub(crate) fn im_hook(ordner: &Path) -> Result<(), Fehler> {
    include_im_hook(ordner, std::env::var_os("GIT_CONFIG_COUNT").is_some())
}

/// [`im_hook`] with `sitzung`, whether the starter gave the configuration of a session. git names the folders, because it chose
/// them already; reading the names starts no program.
fn include_im_hook(ordner: &Path, sitzung: bool) -> Result<(), Fehler> {
    let aus = git(
        Some(ordner),
        &[
            os("rev-parse"),
            os("--path-format=absolute"),
            os("--git-dir"),
            os("--git-common-dir"),
        ],
        Wessen::Hook,
    )
    .and_then(|a| String::from_utf8(a).ok())
    .ok_or(Code::Intern)?;
    let mut zeilen = aus.lines().map(Path::new);
    let (Some(eigen), Some(gemeinsam), None) = (zeilen.next(), zeilen.next(), zeilen.next()) else {
        return Err(Code::Intern.into());
    };
    if eigener_klon(gemeinsam, sitzung) {
        return Ok(());
    }
    let ort = Ort::Repo {
        ordner: Some(ordner),
        wessen: Wessen::Hook,
    };
    include_pruefen(&gemeinsam.join("config"), ort)
        .and_then(|()| worktree_include_pruefen(eigen, ort))
        .map_err(Fehler::abweichung)
}

/// Whether the common git folder `gemeinsam` is the own clone of an agent: the hook runs in a session (`sitzung`) and the
/// repository borrows its objects (`objects/info/alternates`, from `git clone --shared`). Only both count: the person may
/// borrow objects too, and a session may still share the git folder of the person.
fn eigener_klon(gemeinsam: &Path, sitzung: bool) -> bool {
    sitzung && ist_datei(&gemeinsam.join("objects/info/alternates"))
}

/// The folders of the work tree `repo`, resolved, read without git: `.git` is the own and the common folder when it is a folder
/// without `commondir`; else `.git` is a file that names the own folder `<git>/worktrees/<name>`, whose `commondir` names `<git>`
/// and whose `gitdir` points back to this `.git`. `None` for every other form, also a link.
pub(crate) fn git_ordner(repo: &Path) -> Option<GitOrdner> {
    let baum = std::fs::canonicalize(repo).ok()?;
    let eintrag = baum.join(".git");
    let art = std::fs::symlink_metadata(&eintrag).ok()?.file_type();
    if art.is_dir() {
        // With a file `commondir` git would take the configuration from the folder it names.
        let ohne = std::fs::symlink_metadata(eintrag.join("commondir"))
            .is_err_and(|e| e.kind() == ErrorKind::NotFound);
        return ohne.then(|| GitOrdner {
            baum,
            eigen: eintrag.clone(),
            gemeinsam: eintrag,
        });
    }
    let eigen = genannter_pfad(&eintrag, "gitdir: ")?;
    let gemeinsam = genannter_pfad(&eigen.join("commondir"), "")?;
    let zurueck = genannter_pfad(&eigen.join("gitdir"), "")?;
    let passt = eigen.parent() == Some(gemeinsam.join("worktrees").as_path()) && zurueck == eintrag;
    passt.then_some(GitOrdner {
        baum,
        eigen,
        gemeinsam,
    })
}

/// The path that the one line of the plain file `datei` names after `vor`, relative to the folder of the file, resolved.
fn genannter_pfad(datei: &Path, vor: &str) -> Option<PathBuf> {
    if !ist_datei(datei) {
        return None;
    }
    let pfad = zeile(&datei_lesen(datei, DATEI_GRENZE)?)?;
    let pfad = pfad.strip_prefix(vor).filter(|p| !p.is_empty())?;
    std::fs::canonicalize(datei.parent()?.join(pfad)).ok()
}

/// Whether `pfad` itself is a plain file, not a link to one.
fn ist_datei(pfad: &Path) -> bool {
    std::fs::symlink_metadata(pfad).is_ok_and(|m| m.file_type().is_file())
}

/// Whether group or others may write `pfad`, or its rights cannot be read. Under Windows the start check judges no rights here:
/// the repository belongs to the person, and the enclosure keeps the container out (contract 13.4). One function with the
/// platform choice inside: cargo-mutants reads the source as text and does not evaluate `cfg`.
fn fuer_andere_offen(pfad: &Path) -> bool {
    #[cfg(not(windows))]
    {
        rechte(pfad).is_none_or(|(_, modus)| fuer_andere_schreibbar(modus, false))
    }
    #[cfg(windows)]
    {
        let _ = pfad;
        false
    }
}

/// `config` is a plain file, not a link, that git can split into keys, and none of them is `include.*` or `includeIf.*`. The
/// error is the reason.
pub(crate) fn include_pruefen(config: &Path, ort: Ort<'_>) -> Result<(), &'static str> {
    let eingebunden = eintraege(config, ort)?
        .iter()
        .any(|(name, _)| name.starts_with(b"include.") || name.starts_with(b"includeif."));
    if eingebunden { Err(EINBINDUNG) } else { Ok(()) }
}

/// `extensions.worktreeConfig` is missing in `config` or `false` in every entry; every other value counts as on (fail closed).
/// The error is the reason.
pub(crate) fn erweiterung_pruefen(config: &Path, ort: Ort<'_>) -> Result<(), &'static str> {
    let an = eintraege(config, ort)?.iter().any(|(name, wert)| {
        name == b"extensions.worktreeconfig"
            && !wert
                .as_ref()
                .is_some_and(|w| w.eq_ignore_ascii_case(b"false"))
    });
    if an { Err(ERWEITERUNG) } else { Ok(()) }
}

/// [`include_pruefen`] for `config.worktree` in the own git folder `eigen` of a work tree, when there is one.
fn worktree_include_pruefen(eigen: &Path, ort: Ort<'_>) -> Result<(), &'static str> {
    let datei = eigen.join("config.worktree");
    let fehlt = std::fs::symlink_metadata(&datei).is_err_and(|e| e.kind() == ErrorKind::NotFound);
    if fehlt {
        return Ok(());
    }
    include_pruefen(&datei, ort).map_err(|_| WORKTREE)
}

/// The entries of the file `datei`, a `config.worktree`, that binds no other file. The error is the reason.
pub(crate) fn worktree_eintraege(datei: &Path, ort: Ort<'_>) -> Result<Vec<Eintrag>, &'static str> {
    include_pruefen(datei, ort)
        .and_then(|()| eintraege(datei, ort))
        .map_err(|_| WORKTREE)
}

/// A key of a `config` in lower case and its value, `None` for a key alone.
pub(crate) type Eintrag = (Vec<u8>, Option<Vec<u8>>);

/// The entries of the plain file `config`: the key in lower case and the value, `None` for a key alone. git splits the bytes from
/// stdin, in `ort`, and follows no include (`git config -z --list`: `<key>` LF `<value>` NUL, without LF and value for a key
/// alone). The error is the reason.
pub(crate) fn eintraege(config: &Path, ort: Ort<'_>) -> Result<Vec<Eintrag>, &'static str> {
    if !ist_datei(config) {
        return Err(KEINE_DATEI);
    }
    let roh = datei_lesen(config, DATEI_GRENZE).ok_or(UNLESBAR)?;
    let args = [
        os("config"),
        os("--file"),
        os("-"),
        os("--no-includes"),
        os("-z"),
        os("--list"),
    ];
    let aus = git_befehl(ort, Ebenen::Fest, None, &args)
        .and_then(|b| ausfuehren(b, Some(roh)))
        .ok_or(UNLESBAR)?;
    Ok(aus
        .split(|b| *b == 0)
        .filter(|e| !e.is_empty())
        .map(|e| {
            let mut teile = e.splitn(2, |b| *b == b'\n');
            let name = teile.next().unwrap_or_default().to_ascii_lowercase();
            (name, teile.next().map(<[u8]>::to_vec))
        })
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hook::{git_2_54, pfad_fuer_git};
    use std::fs;

    /// A folder of its own, removed at the end.
    struct Ordner(PathBuf);

    impl Ordner {
        fn neu(name: &str) -> Self {
            let p = std::env::temp_dir().join(format!(
                "wb-exporttor-repopruefung-{}-{name}",
                std::process::id()
            ));
            let _ = fs::remove_dir_all(&p);
            fs::create_dir_all(&p).expect("folder");
            Self(fs::canonicalize(&p).expect("folder"))
        }
    }

    impl Drop for Ordner {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    const HARMLOS: &str = "[core]\n\thooksPath = /h\n[extensions]\n\tworktreeConfig = false\n";

    /// The common folder of [`git_ordner`].
    fn gemeinsamer(baum: &Path) -> Option<PathBuf> {
        git_ordner(baum).map(|o| o.gemeinsam)
    }

    /// `<o>/aussen` (a folder outside) and `<o>/<name>`, a work tree linked to `<o>/<git>` with the files git writes there.
    fn verknuepft(o: &Ordner, name: &str, git: &str) -> PathBuf {
        let (baum, git) = (o.0.join(name), o.0.join(git));
        let eigen = git.join("worktrees").join(name);
        for p in [&o.0.join("aussen"), &baum, &eigen] {
            fs::create_dir_all(p).expect("folder");
        }
        let zeile = |p: &Path| format!("{}\n", p.display());
        fs::write(baum.join(".git"), format!("gitdir: {}", zeile(&eigen))).expect("file");
        fs::write(eigen.join("gitdir"), zeile(&baum.join(".git"))).expect("file");
        fs::write(eigen.join("commondir"), "../..\n").expect("file");
        fs::write(git.join("config"), HARMLOS).expect("file");
        #[cfg(unix)]
        for (p, m) in [(&o.0, 0o755), (&git, 0o755), (&git.join("config"), 0o644)] {
            modus(p, m);
        }
        baum
    }

    #[cfg(unix)]
    fn modus(p: &Path, m: u32) {
        use std::os::unix::fs::PermissionsExt as _;
        fs::set_permissions(p, fs::Permissions::from_mode(m)).expect("mode");
    }

    #[test]
    fn form_von_git() {
        let o = Ordner::neu("form");
        let baum = verknuepft(&o, "baum", "echt.git");
        let eigen = o.0.join("echt.git/worktrees/baum");
        let datei = baum.join(".git");
        assert_eq!(
            git_ordner(&baum),
            Some(GitOrdner {
                baum: baum.clone(),
                eigen: eigen.clone(),
                gemeinsam: o.0.join("echt.git"),
            })
        );
        // Paths relative to the folder of the file, as `worktree.useRelativePaths` writes them.
        fs::write(&datei, "gitdir: ../echt.git/worktrees/baum\n").expect("file");
        fs::write(eigen.join("gitdir"), "../../../baum/.git\n").expect("file");
        assert_eq!(gemeinsamer(&baum), Some(o.0.join("echt.git")));
        // The git folder of another work tree: its `gitdir` does not point back.
        verknuepft(&o, "anderer", "echt.git");
        fs::write(&datei, "gitdir: ../echt.git/worktrees/anderer\n").expect("file");
        assert_eq!(gemeinsamer(&baum), None);
        // A git folder that is no entry of `<git>/worktrees`, although it points back.
        let eigener = baum.join("eigener");
        fs::create_dir(&eigener).expect("folder");
        fs::write(eigener.join("gitdir"), format!("{}\n", datei.display())).expect("file");
        fs::write(eigener.join("commondir"), "../../echt.git\n").expect("file");
        fs::write(&datei, "gitdir: eigener\n").expect("file");
        assert_eq!(gemeinsamer(&baum), None);
        // No path, no prefix, two lines, a missing folder.
        for t in [
            "gitdir: \n",
            "../echt.git/worktrees/baum\n",
            "gitdir: ../echt.git/worktrees/baum\nx\n",
            "gitdir: ../fehlt\n",
            "",
        ] {
            fs::write(&datei, t).expect("file");
            assert_eq!(gemeinsamer(&baum), None, "{t:?}");
        }
        fs::remove_file(&datei).expect("remove");
        assert_eq!(gemeinsamer(&baum), None);
    }

    #[test]
    fn gewoehnlicher_checkout() {
        let o = Ordner::neu("checkout");
        let git = o.0.join(".git");
        fs::create_dir(&git).expect("folder");
        assert_eq!(
            git_ordner(&o.0),
            Some(GitOrdner {
                baum: o.0.clone(),
                eigen: git.clone(),
                gemeinsam: git.clone(),
            })
        );
        fs::write(git.join("commondir"), "/anderswo\n").expect("file");
        assert_eq!(gemeinsamer(&o.0), None);
    }

    #[cfg(unix)]
    #[test]
    fn links_zaehlen_nicht() {
        let gesperrt = git_2_54("links_zaehlen_nicht");
        let o = Ordner::neu("links");
        let baum = verknuepft(&o, "baum", "echt.git");
        let datei = baum.join(".git");
        fs::rename(&datei, baum.join("git-datei")).expect("rename");
        std::os::unix::fs::symlink("git-datei", &datei).expect("link");
        assert_eq!(gemeinsamer(&baum), None);
        let config = o.0.join("echt.git/config");
        let ort = Ort::Ausserhalb(&o.0);
        let lesbar = if gesperrt { Err(UNLESBAR) } else { Ok(()) };
        assert_eq!(include_pruefen(&config, ort), lesbar);
        fs::rename(&config, o.0.join("config-echt")).expect("rename");
        std::os::unix::fs::symlink(o.0.join("config-echt"), &config).expect("link");
        assert_eq!(include_pruefen(&config, ort), Err(KEINE_DATEI));
    }

    /// The two rules over `config` are separate: an include is no matter of the extension, and the other way round.
    #[test]
    fn inhalt_der_config() {
        type Paar = (Result<(), &'static str>, Result<(), &'static str>);
        let gesperrt = git_2_54("inhalt_der_config");
        let soll = |e: Paar| {
            if gesperrt {
                (Err(UNLESBAR), Err(UNLESBAR))
            } else {
                e
            }
        };
        let o = Ordner::neu("inhalt");
        let config = o.0.join("config");
        let ort = Ort::Ausserhalb(&o.0);
        let pruefe = |text: &str| {
            fs::write(&config, text).expect("file");
            (
                include_pruefen(&config, ort),
                erweiterung_pruefen(&config, ort),
            )
        };
        for t in [
            "",
            HARMLOS,
            "[includes]\n\tpath = x\n[core]\n\tinclude = x\n",
            "[extensions]\n\tworktreeConfig = FALSE\n",
        ] {
            assert_eq!(pruefe(t), soll((Ok(()), Ok(()))), "{t:?}");
        }
        for t in [
            "[include]\n\tpath = fehlt\n",
            "[INCLUDE]\n\tpath = fehlt\n",
            "[includeIf \"gitdir:/x/\"]\n\tpath = fehlt\n",
        ] {
            assert_eq!(pruefe(t), soll((Err(EINBINDUNG), Ok(()))), "{t:?}");
        }
        for t in [
            "[extensions]\n\tworktreeConfig = true\n",
            "[extensions]\n\tworktreeConfig\n",
            "[extensions]\n\tworktreeConfig = 1\n",
            "[extensions]\n\tworktreeConfig = false\n\tworktreeConfig = true\n",
        ] {
            assert_eq!(pruefe(t), soll((Ok(()), Err(ERWEITERUNG))), "{t:?}");
        }
        assert_eq!(pruefe("[core\n"), soll((Err(UNLESBAR), Err(UNLESBAR))));
        fs::remove_file(&config).expect("remove");
        assert_eq!(include_pruefen(&config, ort), Err(KEINE_DATEI));
        assert_eq!(erweiterung_pruefen(&config, ort), Err(KEINE_DATEI));
    }

    /// The extension is red for `push` only; the start check lets it be on and then refuses an include in `config.worktree` of
    /// this work tree.
    #[cfg(unix)]
    #[test]
    fn erweiterung_nur_bei_push() {
        let gesperrt = git_2_54("erweiterung_nur_bei_push");
        let soll = |e: Result<(), Option<&'static str>>| {
            if gesperrt { Err(Some(UNLESBAR)) } else { e }
        };
        let o = Ordner::neu("erweiterung");
        let baum = verknuepft(&o, "baum", "echt.git");
        let (git, aussen) = (o.0.join("echt.git"), o.0.join("aussen"));
        let fremdes = Wer::aus(rechte(&git).expect("owner").0 + 1, None);
        let ergebnis = |streng: Option<&Wer>| {
            pruefen(&baum, &aussen, streng)
                .map(|_| ())
                .map_err(|f| f.grund)
        };
        fs::write(
            git.join("config"),
            "[extensions]\n\tworktreeConfig = true\n",
        )
        .expect("file");
        assert_eq!(ergebnis(Some(&fremdes)), soll(Err(Some(ERWEITERUNG))));
        assert_eq!(ergebnis(None), soll(Ok(())));
        let datei = git.join("worktrees/baum/config.worktree");
        fs::write(&datei, "[core]\n\tsparseCheckout = true\n").expect("file");
        assert_eq!(ergebnis(None), soll(Ok(())));
        for t in ["[include]\n\tpath = fehlt\n", "[core\n"] {
            fs::write(&datei, t).expect("file");
            assert_eq!(ergebnis(None), soll(Err(Some(WORKTREE))), "{t:?}");
        }
    }

    /// In a hook the extension may be on, and an include is red in the repository of the person. Only a clone that borrows its
    /// objects and runs in a session is the one of an agent, where nothing is checked.
    #[test]
    fn include_in_den_hooks() {
        let gesperrt = git_2_54("include_in_den_hooks");
        // With git 2.54 the gate names no git folder: every case is `et.intern`, and the entry of the hook has ended before with
        // `et.git_fassung_hooks` ([`git_2_54`] checks that).
        let soll = |e: Result<(), Option<&'static str>>| {
            if gesperrt {
                Err((Code::Intern, None))
            } else {
                e.map_err(|grund| (Code::HookpfadFalsch, grund))
            }
        };
        let o = Ordner::neu("hook");
        let init = git(Some(&o.0), &[os("init"), os("-q")], Wessen::Hook);
        assert_eq!(init.is_some(), !gesperrt);
        if gesperrt {
            fs::create_dir_all(o.0.join(".git")).expect("folder");
        }
        let ergebnis =
            |sitzung: bool| include_im_hook(&o.0, sitzung).map_err(|f| (f.code, f.grund));
        let ordner = o.0.join(".git");
        let haengt_an = |datei: &str, text: &str| {
            let alt = fs::read_to_string(ordner.join(datei)).unwrap_or_default();
            fs::write(ordner.join(datei), format!("{alt}{text}")).expect("file");
        };
        assert_eq!(ergebnis(false), soll(Ok(())));
        haengt_an("config", "[extensions]\n\tworktreeConfig = true\n");
        assert_eq!(ergebnis(false), soll(Ok(())));
        haengt_an("config.worktree", "[include]\n\tpath = fehlt\n");
        assert_eq!(ergebnis(false), soll(Err(Some(WORKTREE))));
        fs::remove_file(ordner.join("config.worktree")).expect("remove");
        haengt_an("config", "[include]\n\tpath = fehlt\n");
        assert_eq!(ergebnis(false), soll(Err(Some(EINBINDUNG))));
        // A session in the git folder of the person, then a clone of the person outside a session, then the clone of an agent.
        assert_eq!(ergebnis(true), soll(Err(Some(EINBINDUNG))));
        // What both hooks call; without `alternates` the variable of the starter changes nothing.
        assert_eq!(
            im_hook(&o.0).map_err(|f| (f.code, f.grund)),
            soll(Err(Some(EINBINDUNG)))
        );
        fs::create_dir_all(ordner.join("objects/info")).expect("folder");
        haengt_an("objects/info/alternates", "/objekte\n");
        assert_eq!(ergebnis(false), soll(Err(Some(EINBINDUNG))));
        assert_eq!(ergebnis(true), soll(Ok(())));
    }

    /// The own git folder of the agent has the right form; with the owner judged (`push`) it is refused, and so is a `config` or
    /// a folder that group or others may write. Without the owner (start check) only the bits count.
    #[cfg(unix)]
    #[test]
    fn rechte_der_config() {
        let gesperrt = git_2_54("rechte_der_config");
        let soll = |e: Result<(), Option<&'static str>>| {
            if gesperrt { Err(Some(UNLESBAR)) } else { e }
        };
        let o = Ordner::neu("rechte");
        let baum = verknuepft(&o, "baum", "echt.git");
        let (git, aussen) = (o.0.join("echt.git"), o.0.join("aussen"));
        let uid = rechte(&git).expect("owner").0;
        let (eigenes, fremdes) = (Wer::aus(uid, None), Wer::aus(uid + 1, None));
        // The second own account: an agent in an enclosure with `--uid 0`, whose files belong to the uid of the process.
        let prozess = Wer::aus(uid + 1, Some(uid));
        let ergebnis = |streng: Option<&Wer>| {
            pruefen(&baum, &aussen, streng)
                .map(|_| ())
                .map_err(|f| f.grund)
        };
        let offen = Err(Some(SCHREIBBAR));
        assert_eq!(ergebnis(Some(&fremdes)), soll(Ok(())));
        assert_eq!(ergebnis(Some(&eigenes)), soll(offen));
        assert_eq!(ergebnis(Some(&prozess)), soll(offen));
        assert_eq!(ergebnis(None), soll(Ok(())));
        for (pfad, gut, schlecht) in [
            (git.join("config"), 0o644, 0o664),
            (git.join("config"), 0o644, 0o646),
            (git.clone(), 0o755, 0o775),
        ] {
            modus(&pfad, schlecht);
            assert_eq!(ergebnis(Some(&fremdes)), soll(offen), "{schlecht:o}");
            assert_eq!(ergebnis(None), soll(offen), "{schlecht:o}");
            modus(&pfad, gut);
        }
        // A folder above counts only for `push`, and there the sticky bit keeps others out.
        modus(&o.0, 0o777);
        assert_eq!(ergebnis(Some(&fremdes)), soll(offen));
        assert_eq!(ergebnis(None), soll(Ok(())));
        modus(&o.0, 0o1777);
        assert_eq!(ergebnis(Some(&fremdes)), soll(Ok(())));
    }

    /// The check stands before the call itself: git never starts in a repository that fails it.
    #[test]
    fn vor_jedem_aufruf() {
        if !crate::hook::git_erlaubt(None) {
            return;
        }
        let o = Ordner::neu("aufruf");
        let baum = verknuepft(&o, "baum", "echt.git");
        let aussen = o.0.join("aussen");
        let gebaut = || {
            let ort = Ort::Repo {
                ordner: Some(&baum),
                wessen: Wessen::Agent {
                    ausserhalb: &aussen,
                    streng: None,
                },
            };
            git_befehl(ort, Ebenen::Fest, None, &[os("status")]).is_some()
        };
        assert!(gebaut());
        let config = o.0.join("echt.git/config");
        fs::write(&config, "[include]\n\tpath = fehlt\n").expect("file");
        assert!(!gebaut());
        fs::write(&config, HARMLOS).expect("file");
        assert!(gebaut());
        fs::write(baum.join(".git"), "gitdir: ../aussen\n").expect("file");
        assert!(!gebaut());
    }

    /// git gets the checked folders and searches none itself (contract 13.3, M140): with a folder `.git` that holds only a
    /// `config` git alone takes the repository above; an empty one has no `config` to check.
    #[test]
    fn git_bekommt_die_geprueften_ordner() {
        if !crate::hook::git_erlaubt(None) {
            return;
        }
        let o = Ordner::neu("ordner");
        let baum = verknuepft(&o, "baum", "echt.git");
        let aussen = o.0.join("aussen");
        let agent = Wessen::Agent {
            ausserhalb: &aussen,
            streng: None,
        };
        let ort = Ort::Repo {
            ordner: Some(&baum),
            wessen: agent,
        };
        let befehl = git_befehl(ort, Ebenen::Fest, None, &[os("status")]).expect("command");
        for (name, pfad) in [
            ("GIT_DIR", o.0.join("echt.git/worktrees/baum")),
            ("GIT_COMMON_DIR", o.0.join("echt.git")),
            ("GIT_WORK_TREE", baum),
        ] {
            let wert = befehl.get_envs().find(|(n, _)| *n == os(name));
            let soll = pfad_fuer_git(&pfad).as_os_str();
            assert_eq!(wert.and_then(|(_, w)| w), Some(soll), "{name}");
        }

        assert!(git(Some(&o.0), &[os("init"), os("-q")], Wessen::Hook).is_some());
        let oben = |ordner: &Path, wessen: Wessen<'_>| {
            let args = [os("rev-parse"), os("--show-toplevel")];
            let aus = git(Some(ordner), &args, wessen)?;
            fs::canonicalize(zeile(&aus)?).ok()
        };
        let config = o.0.join(".git/config");
        // `core.worktree` leads git to another folder, but not past the checked one.
        let alt = fs::read_to_string(&config).expect("config");
        fs::write(&config, format!("{alt}[core]\n\tworktree = ../aussen\n")).expect("file");
        #[cfg(unix)]
        for (p, m) in [(o.0.join(".git"), 0o755), (config.clone(), 0o644)] {
            modus(&p, m);
        }
        assert_eq!(oben(&o.0, agent), Some(o.0.clone()));
        fs::write(&config, alt).expect("file");

        let innen = o.0.join("innen");
        fs::create_dir_all(innen.join(".git")).expect("folder");
        #[cfg(unix)]
        modus(&innen.join(".git"), 0o755);
        assert_eq!(oben(&innen, Wessen::Hook), Some(o.0.clone()));
        assert_eq!(oben(&innen, agent), None);
        assert_eq!(
            pruefen(&innen, &aussen, None).map_err(|f| f.grund),
            Err(Some(KEINE_DATEI))
        );
        fs::write(innen.join(".git/config"), HARMLOS).expect("file");
        #[cfg(unix)]
        modus(&innen.join(".git/config"), 0o644);
        assert!(pruefen(&innen, &aussen, None).is_ok());
        assert_eq!(oben(&innen, Wessen::Hook), Some(o.0.clone()));
        assert_eq!(oben(&innen, agent), None);
    }

    #[test]
    fn grund_nach_dem_code() {
        let f = Fehler::abweichung(EINBINDUNG);
        assert_eq!(f.code.rc(), 1);
        let a = f.an(Ausgang::fehler(f.code));
        assert_eq!(
            a.stderr,
            "wb-export-tor: et.hookpfad_falsch\nconfig des Git-Ordners bindet eine andere Datei ein\n"
        );
        let ohne = Fehler::from(Code::Eingabe);
        assert_eq!(
            ohne.an(Ausgang::fehler(ohne.code)),
            Ausgang::fehler(Code::Eingabe)
        );
    }
}
