//! The hook `pre-receive` on the git server of the company (contract section 13.8): the same core and the same input as the hook
//! `pre-push` (13.3), built from the repository of the server. git starts the hook in the repository that receives the push,
//! with the new objects in the quarantine folder that `GIT_OBJECT_DIRECTORY` names; every git call of the hook keeps the
//! variables that name the repository ([`crate::hook::git_befehl`] with [`Wessen::Hook`]) and so reads the pushed objects.
//!
//! **What differs from `pre-push`.** The lines on stdin are `<alt> <neu> <ref>`. The new commits of a ref are those its old
//! state does not reach; for a new ref those the main branch of the server does not reach. URL, project and customer come from
//! the mapping file `--zuordnung`, found by the stable id of the repository (`GL_REPOSITORY` of GitLab). A push option carries
//! only the identifier of an approval; the approval itself comes from the folder `--freigaben`, which a separate approval
//! service writes, and is bound to the repository, the ref, the old and the new state and a deadline. Before the core the hook
//! refuses a push that is no fast-forward and a second branch `release/…`; after it a Jira smart command without its own
//! approval and a target that is not listed. The stages of the local hook alone (`et.agentenref`, `et.entwurf_offen`) do not
//! run. All lines form one set with one decision.

use std::collections::BTreeMap;
use std::ffi::OsString;
use std::io::Read;
use std::path::Path;

use serde_json::{Value, json};

use crate::aufruf::{PreReceiveAufruf, url_gueltig};
use crate::ausgabe::{Ausgang, fund, text};
use crate::code::{ALLE_CODES, Code};
use crate::eingabe::{Eingabe, Seite};
use crate::entscheid::{Entscheid, Ergebnis, entscheide_ref};
use crate::form::{objekt, schluessel_gueltig};
use crate::hook::{
    Lage, RefZeile, antwort_waehlen, begrenzt_lesen, eingabe_bytes, eingabe_fuer, git, hash_form,
    hookleer_pruefen, leere_konfig_vorab, os, projekt_der_zuordnung, vertrautes_git, zeile,
};
use crate::optionen::Optionen;
use crate::programm::{DATEI_GRENZE, GRENZE, datei_lesen, verbrauch_eintragen, verbraucht_lesen};
use crate::repopruefung::Wessen;
use crate::zielrepo::normalform;

/// The push option that names an approval for the push of a ref: `wb-freigabe=<kennung>` (contract 13.8).
const FREIGABE_OPTION: &str = "wb-freigabe=";

/// The push option that names an approval for the Jira smart commands of a ref: `wb-jira-freigabe=<kennung>`.
const JIRA_OPTION: &str = "wb-jira-freigabe=";

/// The most push options the hook reads; git sends fewer in any push of a human.
const OPTIONEN_HOECHSTENS: usize = 100;

/// The most entries of the mapping file.
const REPOS_HOECHSTENS: usize = 10_000;

/// The variable in which GitLab names the repository of a server hook: `project-<id>`.
const GITLAB_REPO: &str = "GL_REPOSITORY";

/// Where the push goes, from the mapping of the server.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Ziel {
    pub(crate) url: String,
    pub(crate) projekt: Option<String>,
    pub(crate) kunde: Option<String>,
}

/// Whether `s` is the stable id of a repository: 1 to 20 ASCII digits.
fn repo_id_form(s: &str) -> bool {
    (1..=20).contains(&s.len()) && s.bytes().all(|b| b.is_ascii_digit())
}

/// The stable id of the repository from `GL_REPOSITORY` (`project-<id>`); `None` without the variable or in another form.
pub(crate) fn repo_id_aus(vars: &[(OsString, OsString)]) -> Option<String> {
    let (_, wert) = vars.iter().find(|(k, _)| k == GITLAB_REPO)?;
    let id = wert.to_str()?.strip_prefix("project-")?;
    repo_id_form(id).then(|| id.to_owned())
}

/// A key of the catalog or `null`: the key, `None` for `null`, `Err` for any other value.
fn schluessel_oder_null(v: &Value) -> Result<Option<String>, Code> {
    match v {
        Value::Null => Ok(None),
        Value::String(s) if schluessel_gueltig(s) => Ok(Some(s.clone())),
        _ => Err(Code::VorgabeUngueltig),
    }
}

/// The mapping file (contract 13.8): `{"fassung": 1, "repos": [{"repo_id": "<id>", "url": "<url>", "projekt": …, "kunde": …}]}`,
/// strict JSON, at most [`REPOS_HOECHSTENS`] entries, each id once. The entry of `repo_id`; `None` for a file of another form
/// and for an id without an entry.
pub(crate) fn zuordnung_lesen(roh: &[u8], repo_id: &str) -> Option<Ziel> {
    let wert = crate::json::lesen(roh).ok()?;
    let o = objekt(&wert, &["fassung", "repos"], &[])?;
    if o["fassung"].as_u64() != Some(1) {
        return None;
    }
    let repos = o["repos"]
        .as_array()
        .filter(|l| l.len() <= REPOS_HOECHSTENS)?;
    let mut ziele: BTreeMap<String, Ziel> = BTreeMap::new();
    for r in repos {
        let e = objekt(r, &["repo_id", "url", "projekt", "kunde"], &[])?;
        let id = e["repo_id"].as_str().filter(|i| repo_id_form(i))?;
        let ziel = Ziel {
            url: e["url"].as_str().filter(|u| url_gueltig(u))?.to_owned(),
            projekt: schluessel_oder_null(&e["projekt"]).ok()?,
            kunde: schluessel_oder_null(&e["kunde"]).ok()?,
        };
        if ziele.insert(id.to_owned(), ziel).is_some() {
            return None;
        }
    }
    ziele.remove(repo_id)
}

/// The target of the push: the entry of the repository in the mapping file when the call names one (then the id of the
/// repository is required), else the one entry of `push_tor.zielrepos` as an https URL. The project comes from the mapping, else
/// from `push_tor.repo_projekte`. `et.vorgabe_ungueltig` for a mapping that cannot be read, a repository without an id or an
/// entry and, without a mapping, for no entry or more than one (fail closed: the hook does not guess the target).
pub(crate) fn ziel_bestimmen(
    zuordnung: Option<&Path>,
    optionen: &Optionen,
    repo_id: Option<&str>,
) -> Result<Ziel, Code> {
    let mut ziel = match zuordnung {
        Some(p) => {
            let id = repo_id.ok_or(Code::VorgabeUngueltig)?;
            datei_lesen(p, DATEI_GRENZE)
                .and_then(|roh| zuordnung_lesen(&roh, id))
                .ok_or(Code::VorgabeUngueltig)?
        }
        None => match optionen.zielrepos.as_slice() {
            [einziges] => Ziel {
                url: format!("https://{einziges}"),
                projekt: None,
                kunde: None,
            },
            _ => return Err(Code::VorgabeUngueltig),
        },
    };
    if ziel.projekt.is_none() {
        ziel.projekt = projekt_der_zuordnung(optionen, &ziel.url);
    }
    Ok(ziel)
}

/// The lines of stdin of `pre-receive`: `<alt> <neu> <ref>`, both hashes of the same form, the ref a full name below `refs/`.
/// `None` for any line of another form. As a line of `pre-push` the remote side is the old state of the server.
pub(crate) fn server_zeilen(text: &str) -> Option<Vec<RefZeile>> {
    text.lines()
        .filter(|z| !z.is_empty())
        .map(|z| match z.split(' ').collect::<Vec<_>>()[..] {
            [alt, neu, name]
                if hash_form(alt)
                    && hash_form(neu)
                    && alt.len() == neu.len()
                    && name.len() > 5
                    && name.starts_with("refs/") =>
            {
                Some(RefZeile {
                    lokal_ref: name.to_owned(),
                    lokal: neu.to_owned(),
                    remote_ref: name.to_owned(),
                    remote: alt.to_owned(),
                })
            }
            _ => None,
        })
        .collect()
}

/// Whether `k` has the form of the identifier of an approval: `fg-` and 1 to 60 of `a-z`, `0-9` and `-`.
fn kennung_form(k: &str) -> bool {
    k.strip_prefix("fg-").is_some_and(|r| {
        (1..=60).contains(&r.len())
            && r.bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
    })
}

/// The kind of an approval: for the push of a ref, or for the Jira smart commands of its new commits.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Art {
    Push,
    Jira,
}

/// The identifiers of approvals the push names in its push options (`GIT_PUSH_OPTION_COUNT`, `GIT_PUSH_OPTION_<n>`), each with
/// its kind. Other options are ignored. `et.eingabe` for a count that is no number or above [`OPTIONEN_HOECHSTENS`], a missing or
/// non-UTF-8 option, an identifier of another form and an identifier named twice (fail closed).
pub(crate) fn verweise_aus(vars: &[(OsString, OsString)]) -> Result<Vec<(Art, String)>, Code> {
    let wert = |name: &str| vars.iter().find(|(k, _)| k == name).map(|(_, w)| w);
    let Some(zahl) = wert("GIT_PUSH_OPTION_COUNT") else {
        return Ok(Vec::new());
    };
    let zahl: usize = zahl
        .to_str()
        .filter(|z| !z.is_empty() && z.bytes().all(|b| b.is_ascii_digit()))
        .and_then(|z| z.parse().ok())
        .filter(|z| *z <= OPTIONEN_HOECHSTENS)
        .ok_or(Code::Eingabe)?;
    let mut verweise: Vec<(Art, String)> = Vec::new();
    for i in 0..zahl {
        let option = wert(&format!("GIT_PUSH_OPTION_{i}"))
            .and_then(|w| w.to_str())
            .ok_or(Code::Eingabe)?;
        let verweis = match (
            option.strip_prefix(FREIGABE_OPTION),
            option.strip_prefix(JIRA_OPTION),
        ) {
            (Some(k), _) => (Art::Push, k),
            (_, Some(k)) => (Art::Jira, k),
            _ => continue,
        };
        if !kennung_form(verweis.1) || verweise.iter().any(|(_, k)| k == verweis.1) {
            return Err(Code::Eingabe);
        }
        verweise.push((verweis.0, verweis.1.to_owned()));
    }
    Ok(verweise)
}

/// An approval of the separate approval service (contract 13.8): bound to the repository, the ref and the whole change of its
/// state, valid up to a deadline.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Bindung {
    pub(crate) art: Art,
    pub(crate) kennung: String,
    pub(crate) repo_id: String,
    pub(crate) ref_name: String,
    pub(crate) alt: String,
    pub(crate) neu: String,
    pub(crate) gueltig_bis: u64,
}

/// The file of an approval: `{"kennung", "art", "repo_id", "ref", "alt", "neu", "gueltig_bis"}`, strict JSON, exactly these keys;
/// `gueltig_bis` in seconds since 1970 (UTC). `None` for any other content.
pub(crate) fn bindung_lesen(roh: &[u8]) -> Option<Bindung> {
    let wert = crate::json::lesen(roh).ok()?;
    let o = objekt(
        &wert,
        &[
            "kennung",
            "art",
            "repo_id",
            "ref",
            "alt",
            "neu",
            "gueltig_bis",
        ],
        &[],
    )?;
    let s = |k: &str| o[k].as_str().map(str::to_owned);
    let art = match o["art"].as_str()? {
        "push" => Art::Push,
        "jira" => Art::Jira,
        _ => return None,
    };
    let b = Bindung {
        art,
        kennung: s("kennung").filter(|k| kennung_form(k))?,
        repo_id: s("repo_id").filter(|i| repo_id_form(i))?,
        ref_name: s("ref").filter(|r| r.len() > 5 && r.starts_with("refs/"))?,
        alt: s("alt").filter(|h| hash_form(h))?,
        neu: s("neu").filter(|h| hash_form(h))?,
        gueltig_bis: o["gueltig_bis"].as_u64()?,
    };
    (b.alt.len() == b.neu.len()).then_some(b)
}

/// The approvals the push names, checked against the push.
#[derive(Debug, Default, PartialEq, Eq)]
pub(crate) struct Gebunden {
    /// Each approval that fits, with the index of its line.
    pub(crate) passend: Vec<(usize, Bindung)>,
    /// The indexes of the lines an approval does not fit: they are refused with `et.freigabe_ungueltig`.
    pub(crate) unpassend: Vec<usize>,
}

/// The approvals the push names, read from `ordner` (one file `<kennung>.json` each) and checked against the lines of the
/// push. An approval fits a line when the kind is as named, the repository is the one of the hook, the deadline has not passed
/// at `jetzt`, and ref, old and new state are those of the line. An approval that does not fit refuses the lines of its ref;
/// one that is missing, cannot be read or names a ref the push does not change refuses every line (fail closed: an error
/// refuses the push). `et.eingabe` for two approvals of one kind for one line.
pub(crate) fn bindungen(
    verweise: &[(Art, String)],
    ordner: &Path,
    repo_id: Option<&str>,
    zeilen: &[RefZeile],
    jetzt: u64,
) -> Result<Gebunden, Code> {
    let mut aus = Gebunden::default();
    let alle: Vec<usize> = (0..zeilen.len()).collect();
    for (art, kennung) in verweise {
        let gelesen = datei_lesen(&ordner.join(format!("{kennung}.json")), DATEI_GRENZE)
            .and_then(|roh| bindung_lesen(&roh))
            .filter(|b| b.art == *art && b.kennung == *kennung);
        let Some(b) = gelesen else {
            aus.unpassend.extend(&alle);
            continue;
        };
        let des_refs: Vec<usize> = alle
            .iter()
            .copied()
            .filter(|i| zeilen[*i].remote_ref == b.ref_name)
            .collect();
        let gilt = Some(b.repo_id.as_str()) == repo_id && jetzt <= b.gueltig_bis;
        let zeile = des_refs
            .iter()
            .copied()
            .find(|i| gilt && zeilen[*i].remote == b.alt && zeilen[*i].lokal == b.neu);
        match zeile {
            Some(i) if aus.passend.iter().any(|(j, x)| *j == i && x.art == b.art) => {
                return Err(Code::Eingabe);
            }
            Some(i) => aus.passend.push((i, b)),
            None if des_refs.is_empty() => aus.unpassend.extend(&alle),
            None => aus.unpassend.extend(des_refs),
        }
    }
    aus.passend.sort_by_key(|(i, _)| *i);
    aus.unpassend.sort_unstable();
    aus.unpassend.dedup();
    Ok(aus)
}

/// The branch HEAD of the server repository names; `None` when HEAD is no branch (then the pushed branch counts as the main
/// branch, fail closed).
fn hauptzweig() -> Option<String> {
    let aus = git(
        None,
        &[os("symbolic-ref"), os("-q"), os("HEAD")],
        Wessen::Hook,
    )?;
    zeile(&aus)?.strip_prefix("refs/heads/").map(str::to_owned)
}

/// The commit `name` stands for in the server repository; `None` when there is none.
fn commit_von_ref(name: &str) -> Option<String> {
    let aus = git(
        None,
        &[
            os("rev-parse"),
            os("--verify"),
            os("--quiet"),
            std::ffi::OsStr::new(&format!("{name}^{{commit}}")),
        ],
        Wessen::Hook,
    )?;
    zeile(&aus).filter(|h| hash_form(h))
}

/// The branches below `refs/heads/release/` on the server before the push; `None` when git fails.
fn release_zweige() -> Option<Vec<String>> {
    let aus = git(
        None,
        &[
            os("for-each-ref"),
            os("--format=%(refname)"),
            os("refs/heads/release/"),
        ],
        Wessen::Hook,
    )?;
    Some(
        std::str::from_utf8(&aus)
            .ok()?
            .lines()
            .map(str::to_owned)
            .collect(),
    )
}

/// Whether the update of `z` is a fast-forward: no old or no new state (create, delete), or a branch whose old commit the new
/// one reaches. A tag that moves is no fast-forward; a question git does not answer counts as no (fail closed).
fn vorspulen(z: &RefZeile) -> bool {
    let null = |h: &str| h.bytes().all(|b| b == b'0');
    if null(&z.remote) || null(&z.lokal) {
        return true;
    }
    if !z.remote_ref.starts_with("refs/heads/") {
        return z.remote == z.lokal;
    }
    git(
        None,
        &[
            os("merge-base"),
            os("--is-ancestor"),
            os(&z.remote),
            os(&z.lokal),
        ],
        Wessen::Hook,
    )
    .is_some()
}

/// Whether `rest` is a version `X.Y.Z`: three numbers of 1 to 9 digits, no leading zero except the number 0.
fn version_form(rest: &str) -> bool {
    let teile: Vec<&str> = rest.split('.').collect();
    teile.len() == 3
        && teile.iter().all(|t| {
            (1..=9).contains(&t.len())
                && t.bytes().all(|b| b.is_ascii_digit())
                && (t.len() == 1 || !t.starts_with('0'))
        })
}

/// Stage before the core (contract 13.8): `et.kein_vorspulen` for an update that is no fast-forward; `et.zweig_modell` for a
/// write to a branch `release/…` whose name is no version `X.Y.Z`; `et.release_offen` when the line creates a branch `release/…`
/// while the server already has one that this push does not delete, or while another line creates one as well.
fn vorstufen(z: &RefZeile, zeilen: &[RefZeile], release: &[String]) -> Option<Code> {
    if !vorspulen(z) {
        return Some(Code::KeinVorspulen);
    }
    let null = |h: &str| h.bytes().all(|b| b == b'0');
    if let Some(rest) = z.remote_ref.strip_prefix("refs/heads/release/")
        && !null(&z.lokal)
        && !version_form(rest)
    {
        return Some(Code::ZweigModell);
    }
    let neu_release = |x: &RefZeile| {
        x.remote_ref.starts_with("refs/heads/release/") && null(&x.remote) && !null(&x.lokal)
    };
    if neu_release(z) {
        let bleibt = release
            .iter()
            .any(|r| !zeilen.iter().any(|x| x.remote_ref == *r && null(&x.lokal)));
        let zwei = zeilen.iter().filter(|x| neu_release(x)).count() > 1;
        if bleibt || zwei {
            return Some(Code::ReleaseOffen);
        }
    }
    None
}

/// Whether `nachricht` holds a Jira smart command: a word that starts with `#` and a letter after an issue key
/// (`<A-Z><A-Z0-9_>+-<0-9>+`) in the same line, as Jira reads `PRJ-1 #comment …`, `#time`, `#close` (contract 13.8).
pub(crate) fn jira_befehl(nachricht: &str) -> bool {
    nachricht.lines().any(|zeile| {
        let mut schluessel = false;
        zeile.split(char::is_whitespace).any(|wort| {
            if schluessel
                && wort
                    .strip_prefix('#')
                    .and_then(|r| r.chars().next())
                    .is_some_and(|c| c.is_ascii_alphabetic())
            {
                return true;
            }
            schluessel |= wort
                .trim_matches(|c: char| !c.is_ascii_alphanumeric() && c != '_' && c != '-')
                .split_once('-')
                .is_some_and(|(p, n)| {
                    p.len() >= 2
                        && p.bytes().next().is_some_and(|b| b.is_ascii_uppercase())
                        && p.bytes()
                            .all(|b| b.is_ascii_uppercase() || b.is_ascii_digit() || b == b'_')
                        && !n.is_empty()
                        && n.bytes().all(|b| b.is_ascii_digit())
                });
            false
        })
    })
}

/// The decision over one line of stdin: the name of the ref, its decision, and the hashes of the commits of its input.
#[derive(Debug, Clone)]
pub(crate) struct RefAntwort {
    pub(crate) name: String,
    pub(crate) entscheid: Entscheid,
    pub(crate) commits: Vec<String>,
    /// The identifier of the Jira approval this ref uses.
    pub(crate) jira: Option<String>,
}

/// What every line shares: options, duty file, used approvals.
struct Grundlage<'a> {
    optionen: &'a Optionen,
    pflichten: Option<&'a Path>,
    verbraucht: &'a [String],
}

impl Grundlage<'_> {
    /// The core over one input (contract 8).
    fn entscheiden(&self, wert: &Value) -> Result<Entscheid, Code> {
        let bytes = eingabe_bytes(wert, GRENZE)?;
        let eingabe = Eingabe::lesen(&bytes, Seite::Push)?;
        drop(bytes);
        Ok(entscheide_ref(
            &eingabe,
            self.optionen,
            || self.pflichten.and_then(|p| datei_lesen(p, DATEI_GRENZE)),
            self.verbraucht,
            false,
        ))
    }
}

/// The approval of a line for the core: identifier, the new state as hash, the target in normal form and the branch of the ref,
/// so the core lifts the lock of exactly this ref (contract 9.1); the binding to repository, old state and deadline is checked
/// before.
fn freigabe_fuer_kern(b: &Bindung, url: &str) -> Value {
    let zweig = b
        .ref_name
        .strip_prefix("refs/heads/")
        .unwrap_or(&b.ref_name);
    let ziel = normalform(url).map_or_else(String::new, |n| n.als_str().to_owned());
    json!({"kennung": b.kennung, "hash": b.neu, "ziel": ziel, "zweig": zweig})
}

/// One line: the stages before the core, the core over each input of the line (as 13.3), then the Jira smart commands and the
/// listed target (contract 13.8).
fn zeile_entscheiden(
    z: &RefZeile,
    lage: &Lage,
    grund: &Grundlage<'_>,
    vorab: Option<Code>,
    jira: Option<&Bindung>,
) -> Result<RefAntwort, Code> {
    let antwort = |entscheid: Entscheid, commits: Vec<String>, jira: Option<String>| RefAntwort {
        name: z.remote_ref.clone(),
        entscheid,
        commits,
        jira,
    };
    if let Some(code) = vorab {
        return Ok(antwort(
            Entscheid::abgelehnt(code, Vec::new()),
            Vec::new(),
            None,
        ));
    }
    let werte = eingabe_fuer(z, lage)?;
    let erste = werte.first().and_then(|w| w["commits"].as_array());
    let commits: Vec<String> = erste
        .into_iter()
        .flatten()
        .filter_map(|c| c["hash"].as_str().map(str::to_owned))
        .collect();
    let befehl = erste
        .into_iter()
        .flatten()
        .any(|c| c["nachricht"].as_str().is_some_and(jira_befehl));
    let mut e = antwort_waehlen(werte.iter().map(|w| grund.entscheiden(w)))?.ok_or(Code::Intern)?;
    let mut jira_genutzt = None;
    if e.ergebnis != Ergebnis::Abgelehnt && befehl {
        match jira {
            None => e = Entscheid::abgelehnt(Code::JiraBefehl, Vec::new()),
            Some(b) if grund.verbraucht.contains(&b.kennung) => {
                e = Entscheid::abgelehnt(Code::FreigabeVerbraucht, Vec::new());
            }
            Some(b) => jira_genutzt = Some(b.kennung.clone()),
        }
    }
    // Every repository with this hook is a covered repository: a target that is not listed is refused, never let through.
    if e.ergebnis == Ergebnis::NichtEingetragen {
        e = Entscheid::abgelehnt(Code::ZielNichtEingetragen, Vec::new());
    }
    Ok(antwort(e, commits, jira_genutzt))
}

/// The hook `pre-receive`: options, mapping and approvals, then every line of stdin ([`zeile_entscheiden`]) and one decision over
/// the whole push ([`gesamt`]). The used approvals are entered before git takes the push.
pub(crate) fn pre_receive(
    aufruf: &PreReceiveAufruf,
    stdin: &mut dyn Read,
    vars: impl IntoIterator<Item = (OsString, OsString)>,
) -> Result<Ausgang, Code> {
    let vars: Vec<(OsString, OsString)> = vars.into_iter().collect();
    vertrautes_git().ok_or(Code::Intern)?;
    hookleer_pruefen()?;
    leere_konfig_vorab();
    let optionen = datei_lesen(&aufruf.optionen, DATEI_GRENZE)
        .and_then(|roh| Optionen::laden(&roh).ok())
        .ok_or(Code::VorgabeUngueltig)?;
    let repo_id = repo_id_aus(&vars);
    let ziel = ziel_bestimmen(aufruf.zuordnung.as_deref(), &optionen, repo_id.as_deref())?;
    let roh = begrenzt_lesen(stdin, GRENZE).ok_or(Code::Eingabe)?;
    let zeilen = String::from_utf8(roh)
        .ok()
        .and_then(|t| server_zeilen(&t))
        .ok_or(Code::Eingabe)?;
    let verweise = verweise_aus(&vars)?;
    // An approval without the list of used ones could pass again, and without the folder of the approval service it cannot be
    // read (contract 6.1, F1, fail closed).
    let gebunden = match (&aufruf.verbraucht, &aufruf.freigaben) {
        _ if verweise.is_empty() => Gebunden::default(),
        (Some(_), Some(ordner)) => {
            let jetzt = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map_err(|_| Code::Intern)?
                .as_secs();
            bindungen(&verweise, ordner, repo_id.as_deref(), &zeilen, jetzt)?
        }
        _ => return Err(Code::Eingabe),
    };
    let verbraucht = match &aufruf.verbraucht {
        None => Vec::new(),
        Some(p) => verbraucht_lesen(p).ok_or(Code::Eingabe)?,
    };
    let grund = Grundlage {
        optionen: &optionen,
        pflichten: aufruf.pflichten.as_deref(),
        verbraucht: &verbraucht,
    };
    let hauptzweig = hauptzweig();
    let basis = hauptzweig
        .as_deref()
        .and_then(|h| commit_von_ref(&format!("refs/heads/{h}")));
    let release = release_zweige().ok_or(Code::Intern)?;
    let mut antworten = Vec::new();
    for (i, z) in zeilen.iter().enumerate() {
        let von = |art: Art| {
            gebunden
                .passend
                .iter()
                .find(|(j, b)| *j == i && b.art == art)
                .map(|(_, b)| b)
        };
        // A new ref starts at the main branch of the server; an update at its old state (contract 13.8, Ausgangsstand).
        let neu_angelegt = z.remote.bytes().all(|b| b == b'0');
        let lage = Lage {
            pruef_url: ziel.url.clone(),
            projekt: ziel.projekt.clone(),
            kunde: ziel.kunde.clone(),
            freigabe: von(Art::Push).map_or(Value::Null, |b| freigabe_fuer_kern(b, &ziel.url)),
            hauptzweig: hauptzweig.clone(),
            am_remote: basis.clone().filter(|_| neu_angelegt).into_iter().collect(),
        };
        let vorab = if gebunden.unpassend.contains(&i) {
            Some(Code::FreigabeUngueltig)
        } else {
            vorstufen(z, &zeilen, &release)
        };
        antworten.push(zeile_entscheiden(z, &lage, &grund, vorab, von(Art::Jira))?);
    }
    antworten.sort_by(|a, b| a.name.as_bytes().cmp(b.name.as_bytes()));
    let entscheid = gesamt(&antworten);
    if entscheid.ergebnis != Ergebnis::Abgelehnt {
        let pfad = aufruf.verbraucht.as_deref();
        for kennung in antworten
            .iter()
            .flat_map(|a| a.entscheid.freigabe.iter().chain(a.jira.iter()))
        {
            verbrauch_eintragen(pfad.ok_or(Code::Eingabe)?, kennung)?;
        }
    }
    let mut aus = Ausgang::entschieden(&entscheid);
    aus.stdout = mit_refs(&aus.stdout, &antworten);
    Ok(aus)
}

/// The place of a code in the order of the stages (contract section 8, [`ALLE_CODES`]); no code comes last.
fn rang(code: Option<Code>) -> usize {
    code.and_then(|c| ALLE_CODES.iter().position(|x| *x == c))
        .unwrap_or(usize::MAX)
}

/// The one decision over the whole push (contract 13.8, T1): refused when one ref is refused, with the decision of the refused
/// ref of the earliest stage (equal stages: the first ref in byte order of the names). Without a refusal the decision of the
/// ref that used an approval, else of the first ref that is `erlaubt`, else of the first ref; without a ref `nicht_eingetragen`.
/// `antworten` is sorted by name, so the order of the lines on stdin changes nothing.
pub(crate) fn gesamt(antworten: &[RefAntwort]) -> Entscheid {
    let abgelehnt = antworten
        .iter()
        .filter(|a| a.entscheid.ergebnis == Ergebnis::Abgelehnt)
        .min_by_key(|a| rang(a.entscheid.code));
    let gewaehlt = abgelehnt
        .or_else(|| antworten.iter().find(|a| a.entscheid.freigabe.is_some()))
        .or_else(|| {
            antworten
                .iter()
                .find(|a| a.entscheid.ergebnis == Ergebnis::Erlaubt)
        })
        .or_else(|| antworten.first());
    gewaehlt.map_or_else(
        || Entscheid::ohne_funde(Ergebnis::NichtEingetragen, None),
        |a| a.entscheid.clone(),
    )
}

/// The answer line with the field `refs` at its end: one entry per ref in the order of `antworten`, with the name, the
/// decision, the code, the hashes of the commits of its input (the field `commit` of a finding is an index into them) and the
/// findings (contract 13.8).
pub(crate) fn mit_refs(zeile: &str, antworten: &[RefAntwort]) -> String {
    let kopf = zeile.strip_suffix("}\n").unwrap_or(zeile);
    let refs: Vec<String> = antworten
        .iter()
        .map(|a| {
            let commits: Vec<String> = a.commits.iter().map(String::as_str).map(text).collect();
            let funde: Vec<String> = a.entscheid.funde.iter().map(fund).collect();
            format!(
                "{{\"ref\":{},\"entscheidung\":{},\"code\":{},\"commits\":[{}],\"funde\":[{}]}}",
                text(&a.name),
                text(a.entscheid.ergebnis.text()),
                a.entscheid
                    .code
                    .map_or_else(|| "null".to_owned(), |c| text(c.text())),
                commits.join(","),
                funde.join(",")
            )
        })
        .collect();
    format!("{kopf},\"refs\":[{}]}}\n", refs.join(","))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn v(paare: &[(&str, &str)]) -> Vec<(OsString, OsString)> {
        paare
            .iter()
            .map(|(k, w)| (OsString::from(k), OsString::from(w)))
            .collect()
    }

    fn antwort(
        name: &str,
        ergebnis: Ergebnis,
        code: Option<Code>,
        freigabe: Option<&str>,
    ) -> RefAntwort {
        let mut e = Entscheid::ohne_funde(ergebnis, freigabe.map(str::to_owned));
        e.code = code;
        RefAntwort {
            name: name.to_owned(),
            entscheid: e,
            commits: vec!["1".repeat(40)],
            jira: None,
        }
    }

    #[test]
    fn eine_entscheidung_fuer_den_satz() {
        let frei = antwort("refs/heads/a", Ergebnis::Erlaubt, None, None);
        let geheim = antwort(
            "refs/heads/b",
            Ergebnis::Abgelehnt,
            Some(Code::Geheimnis),
            None,
        );
        let gesperrt = antwort(
            "refs/heads/c",
            Ergebnis::Abgelehnt,
            Some(Code::ZweigGesperrt),
            None,
        );
        let agenten = antwort(
            "refs/heads/d",
            Ergebnis::Abgelehnt,
            Some(Code::Agentendatei),
            None,
        );
        let mit_fg = antwort("refs/heads/e", Ergebnis::Erlaubt, None, Some("fg-1"));
        // The earliest stage wins, whatever ref comes first.
        let g = gesamt(&[frei.clone(), geheim.clone(), gesperrt]);
        assert_eq!(g.code, Some(Code::ZweigGesperrt));
        let g = gesamt(&[agenten, geheim.clone()]);
        assert_eq!(g.code, Some(Code::Agentendatei));
        let vorspulen = antwort(
            "refs/heads/f",
            Ergebnis::Abgelehnt,
            Some(Code::KeinVorspulen),
            None,
        );
        let jira = antwort(
            "refs/heads/g",
            Ergebnis::Abgelehnt,
            Some(Code::JiraBefehl),
            None,
        );
        assert_eq!(
            gesamt(&[jira.clone(), vorspulen]).code,
            Some(Code::KeinVorspulen)
        );
        assert_eq!(gesamt(&[jira, geheim.clone()]).code, Some(Code::Geheimnis));
        // Equal stages: the first ref of the sorted list.
        let mut zweites = geheim.clone();
        zweites.name = "refs/heads/z".to_owned();
        zweites.entscheid.freigabe = Some("fg-z".to_owned());
        assert_eq!(gesamt(&[geheim.clone(), zweites]).freigabe, None);
        // A refusal keeps no approval of another ref.
        let g = gesamt(&[geheim, mit_fg.clone()]);
        assert_eq!((g.ergebnis, g.freigabe), (Ergebnis::Abgelehnt, None));
        let g = gesamt(&[frei.clone(), mit_fg]);
        assert_eq!(
            (g.ergebnis, g.freigabe.as_deref()),
            (Ergebnis::Erlaubt, Some("fg-1"))
        );
        let nicht = antwort("refs/heads/n", Ergebnis::NichtEingetragen, None, None);
        assert_eq!(gesamt(&[nicht.clone(), frei]).ergebnis, Ergebnis::Erlaubt);
        assert_eq!(gesamt(&[nicht]).ergebnis, Ergebnis::NichtEingetragen);
        assert_eq!(gesamt(&[]).ergebnis, Ergebnis::NichtEingetragen);
    }

    #[test]
    fn zeile_mit_refs() {
        let a = antwort(
            "refs/heads/a",
            Ergebnis::Abgelehnt,
            Some(Code::Geheimnis),
            None,
        );
        let aus = mit_refs("{\"entscheidung\":\"abgelehnt\"}\n", &[a]);
        assert_eq!(
            aus,
            format!(
                "{{\"entscheidung\":\"abgelehnt\",\"refs\":[{{\"ref\":\"refs/heads/a\",\"entscheidung\":\"abgelehnt\",\"code\":\"et.geheimnis\",\"commits\":[\"{}\"],\"funde\":[]}}]}}\n",
                "1".repeat(40)
            )
        );
        let v: Value = serde_json::from_str(&aus).expect("json");
        assert_eq!(v["refs"][0]["code"], "et.geheimnis");
    }

    fn z(alt: &str, neu: &str, name: &str) -> RefZeile {
        RefZeile {
            lokal_ref: name.to_owned(),
            lokal: neu.to_owned(),
            remote_ref: name.to_owned(),
            remote: alt.to_owned(),
        }
    }

    #[test]
    fn zeilen_des_servers() {
        let a = "1".repeat(40);
        let n = "2".repeat(40);
        let gelesen = server_zeilen(&format!("{a} {n} refs/heads/main\n")).expect("line");
        assert_eq!(gelesen, vec![z(&a, &n, "refs/heads/main")]);
        assert_eq!(server_zeilen(""), Some(Vec::new()));
        for falsch in [
            format!("{a} {n}"),
            format!("{a} {n} main"),
            format!("{a} {n} refs/"),
            format!("{a} {n} refs/heads/x y"),
            format!("{a} {} refs/heads/x", "2".repeat(64)),
            format!("{} {n} refs/heads/x", "G".repeat(40)),
            format!("{a}  {n} refs/heads/x"),
        ] {
            assert_eq!(server_zeilen(&falsch), None, "{falsch}");
        }
    }

    #[test]
    fn verweise_als_push_option() {
        assert_eq!(verweise_aus(&v(&[])), Ok(Vec::new()));
        assert_eq!(
            verweise_aus(&v(&[
                ("GIT_PUSH_OPTION_COUNT", "3"),
                ("GIT_PUSH_OPTION_0", "ci.skip"),
                ("GIT_PUSH_OPTION_1", "wb-freigabe=fg-1"),
                ("GIT_PUSH_OPTION_2", "wb-jira-freigabe=fg-j"),
            ])),
            Ok(vec![
                (Art::Push, "fg-1".to_owned()),
                (Art::Jira, "fg-j".to_owned())
            ])
        );
        for falsch in [
            v(&[("GIT_PUSH_OPTION_COUNT", "x")]),
            v(&[("GIT_PUSH_OPTION_COUNT", "")]),
            v(&[("GIT_PUSH_OPTION_COUNT", "+1"), ("GIT_PUSH_OPTION_0", "a")]),
            v(&[("GIT_PUSH_OPTION_COUNT", "101")]),
            v(&[("GIT_PUSH_OPTION_COUNT", "1")]),
            v(&[
                ("GIT_PUSH_OPTION_COUNT", "1"),
                ("GIT_PUSH_OPTION_0", "wb-freigabe={\"kennung\":\"fg-1\"}"),
            ]),
            v(&[
                ("GIT_PUSH_OPTION_COUNT", "1"),
                ("GIT_PUSH_OPTION_0", "wb-freigabe=../fg-1"),
            ]),
            v(&[
                ("GIT_PUSH_OPTION_COUNT", "2"),
                ("GIT_PUSH_OPTION_0", "wb-freigabe=fg-1"),
                ("GIT_PUSH_OPTION_1", "wb-jira-freigabe=fg-1"),
            ]),
        ] {
            assert_eq!(verweise_aus(&falsch), Err(Code::Eingabe), "{falsch:?}");
        }
    }

    #[test]
    fn repo_id_von_gitlab() {
        assert_eq!(
            repo_id_aus(&v(&[("GL_REPOSITORY", "project-42")])),
            Some("42".to_owned())
        );
        for falsch in ["wiki-42", "project-", "project-4x", "42"] {
            assert_eq!(repo_id_aus(&v(&[("GL_REPOSITORY", falsch)])), None);
        }
        assert_eq!(repo_id_aus(&v(&[])), None);
    }

    fn bindung_json(art: &str, kennung: &str, gueltig_bis: u64) -> String {
        format!(
            "{{\"kennung\":\"{kennung}\",\"art\":\"{art}\",\"repo_id\":\"42\",\"ref\":\"refs/heads/main\",\"alt\":\"{}\",\"neu\":\"{}\",\"gueltig_bis\":{gueltig_bis}}}",
            "1".repeat(40),
            "2".repeat(40)
        )
    }

    #[test]
    fn bindung_der_freigabe() {
        let b = bindung_lesen(bindung_json("push", "fg-1", 100).as_bytes()).expect("approval");
        assert_eq!(
            (
                b.art,
                b.repo_id.as_str(),
                b.ref_name.as_str(),
                b.gueltig_bis
            ),
            (Art::Push, "42", "refs/heads/main", 100)
        );
        for falsch in [
            bindung_json("anders", "fg-1", 1),
            bindung_json("push", "x-1", 1),
            bindung_json("push", "fg-1", 1).replace("\"42\"", "\"4a\""),
            bindung_json("push", "fg-1", 1).replace("refs/heads/main", "main"),
            bindung_json("push", "fg-1", 1).replace(",\"gueltig_bis\":1", ""),
            bindung_json("push", "fg-1", 1).replace('}', ",\"x\":1}"),
        ] {
            assert_eq!(bindung_lesen(falsch.as_bytes()), None, "{falsch}");
        }
    }

    #[test]
    fn bindungen_gegen_den_push() {
        let ordner =
            std::env::temp_dir().join(format!("wb-exporttor-bindung-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&ordner);
        std::fs::create_dir_all(&ordner).expect("folder");
        std::fs::write(ordner.join("fg-1.json"), bindung_json("push", "fg-1", 100)).expect("file");
        std::fs::write(ordner.join("fg-j.json"), bindung_json("jira", "fg-j", 100)).expect("file");
        let zeilen = vec![
            z(&"3".repeat(40), &"4".repeat(40), "refs/heads/x"),
            z(&"1".repeat(40), &"2".repeat(40), "refs/heads/main"),
        ];
        let push = [(Art::Push, "fg-1".to_owned())];
        let b = bindungen(&push, &ordner, Some("42"), &zeilen, 100).expect("fits");
        assert_eq!((b.passend.len(), b.passend[0].0), (1, 1));
        assert_eq!(b.unpassend, Vec::<usize>::new());
        let beide = [
            (Art::Push, "fg-1".to_owned()),
            (Art::Jira, "fg-j".to_owned()),
        ];
        let g = bindungen(&beide, &ordner, Some("42"), &zeilen, 0).expect("fits");
        assert_eq!((g.passend.len(), g.unpassend.len()), (2, 0));
        // Deadline, repository and states refuse the line of the ref; a missing file, another kind and a ref the push does not
        // change refuse every line.
        let alle = vec![0, 1];
        for (verweise, repo, jetzt, zeilen_, soll) in [
            (&push[..], Some("42"), 101, &zeilen[..], vec![1]),
            (&push[..], Some("7"), 1, &zeilen[..], vec![1]),
            (&push[..], None, 1, &zeilen[..], vec![1]),
            (&push[..], Some("42"), 1, &zeilen[..1], vec![0]),
            (
                &[(Art::Jira, "fg-1".to_owned())][..],
                Some("42"),
                1,
                &zeilen[..],
                alle.clone(),
            ),
            (
                &[(Art::Push, "fg-fehlt".to_owned())][..],
                Some("42"),
                1,
                &zeilen[..],
                alle.clone(),
            ),
        ] {
            let g = bindungen(verweise, &ordner, repo, zeilen_, jetzt).expect("read");
            assert_eq!(g.passend, Vec::new());
            assert_eq!(g.unpassend, soll);
        }
        let anders = vec![
            z(&"3".repeat(40), &"4".repeat(40), "refs/heads/x"),
            z(&"1".repeat(40), &"5".repeat(40), "refs/heads/main"),
        ];
        let g = bindungen(&push, &ordner, Some("42"), &anders, 1).expect("read");
        assert_eq!(g.unpassend, vec![1]);
        let doppelt = [
            (Art::Push, "fg-1".to_owned()),
            (Art::Push, "fg-2".to_owned()),
        ];
        std::fs::write(ordner.join("fg-2.json"), bindung_json("push", "fg-2", 100)).expect("file");
        assert_eq!(
            bindungen(&doppelt, &ordner, Some("42"), &zeilen, 1),
            Err(Code::Eingabe)
        );
        let k = freigabe_fuer_kern(
            &b.passend[0].1,
            "https://git.example.invalid/team/produkt.git",
        );
        assert_eq!(k["ziel"], "git.example.invalid/team/produkt");
        assert_eq!(k["zweig"], "main");
        assert_eq!(k["hash"], "2".repeat(40));
        let _ = std::fs::remove_dir_all(&ordner);
    }

    #[test]
    fn befehle_fuer_jira() {
        for ja in [
            "PRJ-1 #comment Fertig",
            "PRJ-1 Text #close",
            "Titel\n\nAB_2-17 #time 1w 2d",
            "[PRJ-12] #resolve",
        ] {
            assert!(jira_befehl(ja), "{ja}");
        }
        for nein in [
            "PRJ-1 Fix fuer #12",
            "Fix #comment ohne Schluessel",
            "#comment PRJ-1 davor",
            "prj-1 #close",
            "P-1 #close",
            "PRJ-1\n#close in einer anderen Zeile",
        ] {
            assert!(!jira_befehl(nein), "{nein}");
        }
    }

    #[test]
    fn zuordnung_der_firma() {
        let url = "https://git.example.invalid/team/produkt.git";
        let datei = |eintraege: &str| format!("{{\"fassung\":1,\"repos\":[{eintraege}]}}");
        let eintrag = format!(
            "{{\"repo_id\":\"42\",\"url\":\"{url}\",\"projekt\":\"p-beispiel\",\"kunde\":null}}"
        );
        assert_eq!(
            zuordnung_lesen(datei(&eintrag).as_bytes(), "42"),
            Some(Ziel {
                url: url.to_owned(),
                projekt: Some("p-beispiel".to_owned()),
                kunde: None,
            })
        );
        assert_eq!(zuordnung_lesen(datei(&eintrag).as_bytes(), "7"), None);
        for falsch in [
            datei(&format!("{eintrag},{eintrag}")),
            datei(&eintrag.replace("\"42\"", "42")),
            datei(&eintrag.replace(",\"kunde\":null", "")),
            datei(&eintrag.replace(url, "file:///x")),
            datei(&eintrag.replace("p-beispiel", "P")),
            format!("{{\"fassung\":2,\"repos\":[{eintrag}]}}"),
            "[]".to_owned(),
        ] {
            assert_eq!(zuordnung_lesen(falsch.as_bytes(), "42"), None, "{falsch}");
        }
    }

    #[test]
    fn ziel_ohne_zuordnung() {
        let eins = Optionen::laden(
            br#"{"push_tor":{"zielrepos":["git.example.invalid/team/produkt"],"repo_projekte":{"git.example.invalid/team/produkt":"p-beispiel"}}}"#,
        )
        .expect("options");
        assert_eq!(
            ziel_bestimmen(None, &eins, None),
            Ok(Ziel {
                url: "https://git.example.invalid/team/produkt".to_owned(),
                projekt: Some("p-beispiel".to_owned()),
                kunde: None,
            })
        );
        let leer = Optionen::laden(b"{}").expect("options");
        assert_eq!(
            ziel_bestimmen(None, &leer, None),
            Err(Code::VorgabeUngueltig)
        );
        assert_eq!(
            ziel_bestimmen(Some(Path::new("/fehlt/zuordnung.json")), &eins, Some("42")),
            Err(Code::VorgabeUngueltig)
        );
        assert_eq!(
            ziel_bestimmen(Some(Path::new("/fehlt/zuordnung.json")), &eins, None),
            Err(Code::VorgabeUngueltig)
        );
    }

    #[test]
    fn release_nur_einer() {
        let null = "0".repeat(40);
        let n = "2".repeat(40);
        let neu = z(&null, &n, "refs/heads/release/1.1.0");
        let vorhanden = vec!["refs/heads/release/1.0.0".to_owned()];
        assert_eq!(
            vorstufen(&neu, std::slice::from_ref(&neu), &vorhanden),
            Some(Code::ReleaseOffen)
        );
        assert_eq!(vorstufen(&neu, std::slice::from_ref(&neu), &[]), None);
        // The old release branch goes in the same push: the new one may come.
        let weg = z(&n, &null, "refs/heads/release/1.0.0");
        assert_eq!(vorstufen(&neu, &[neu.clone(), weg], &vorhanden), None);
        for name in [
            "release/1.0",
            "release/v1.0.0",
            "release/01.0.0",
            "release/1.0.0/x",
            "release/x",
        ] {
            let falsch = z(&null, &n, &format!("refs/heads/{name}"));
            assert_eq!(
                vorstufen(&falsch, std::slice::from_ref(&falsch), &[]),
                Some(Code::ZweigModell),
                "{name}"
            );
        }
        assert_eq!(
            vorstufen(&z(&n, &null, "refs/heads/release/x"), &[], &[]),
            None
        );
        let zweiter = z(&null, &n, "refs/heads/release/2.0.0");
        assert_eq!(
            vorstufen(&neu, &[neu.clone(), zweiter], &[]),
            Some(Code::ReleaseOffen)
        );
        // A tag that moves is no fast-forward; one that is created or deleted is.
        let tag = z(&"1".repeat(40), &n, "refs/tags/v1");
        assert_eq!(vorstufen(&tag, &[], &[]), Some(Code::KeinVorspulen));
        assert_eq!(vorstufen(&z(&null, &n, "refs/tags/v1"), &[], &[]), None);
    }
}
