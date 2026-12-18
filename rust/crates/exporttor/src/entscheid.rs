//! The decision over one input: stages 4 to 19 of contract section 8. Stages 1 to 3 (call, options, size of the input) belong to
//! the program. The function reads no file, no clock and no environment.

use std::collections::BTreeSet;

use crate::agenten;
use crate::code::Code;
use crate::eingabe::{Datei, DateiArt, Eingabe, Seite, ist_ref_ohne_zweig};
use crate::fund::{Art, Fund};
use crate::geheimnis;
use crate::identitaet;
use crate::kennzeichnung::{kennzeichnung_indiziert, marke_zeile};
use crate::optionen::Optionen;
use crate::pflichten::Pflichten;
use crate::sperrliste;
use crate::text::zweig_gefaltet;
use crate::zielrepo::normalform;

/// The changes of an input with the index each has in the input.
type Aenderungen<'a> = Vec<(usize, &'a Datei)>;

/// The most findings an output lists; the rest is counted in `weitere`.
pub const MAX_FUNDE: usize = 100;

/// The outcome in the field `entscheidung`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ergebnis {
    /// The gate let the input pass.
    Erlaubt,
    /// The gate does not act for the target repository.
    NichtEingetragen,
    /// The gate refused the input.
    Abgelehnt,
}

impl Ergebnis {
    /// The outcome as text.
    #[must_use]
    pub fn text(self) -> &'static str {
        match self {
            Self::Erlaubt => "erlaubt",
            Self::NichtEingetragen => "nicht_eingetragen",
            Self::Abgelehnt => "abgelehnt",
        }
    }
}

/// An agent file that an export left out.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ausgeschlossen {
    /// Index into the changes of the input.
    pub aenderung: usize,
    /// The path; `None` when the path holds an entry of the block list (contract 6.3, E2).
    pub datei: Option<String>,
    /// The kind of agent file.
    pub art: Art,
}

/// The decision.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entscheid {
    /// The outcome.
    pub ergebnis: Ergebnis,
    /// The code of the first stage that refused; `None` unless the outcome is `abgelehnt`.
    pub code: Option<Code>,
    /// The findings, at most [`MAX_FUNDE`].
    pub funde: Vec<Fund>,
    /// The number of all findings.
    pub anzahl: usize,
    /// The findings beyond [`MAX_FUNDE`].
    pub weitere: usize,
    /// An export: the agent files that were left out. `None` otherwise and when the export was refused.
    pub ausgeschlossen: Option<Vec<Ausgeschlossen>>,
    /// An export: the number of the other files. `None` otherwise and when the export was refused.
    pub uebernommen: Option<usize>,
    /// The identifier of an approval that was used; `None` unless the outcome is not `abgelehnt`.
    pub freigabe: Option<String>,
}

impl Entscheid {
    pub(crate) fn abgelehnt(code: Code, funde: Vec<Fund>) -> Self {
        let anzahl = funde.len();
        let weitere = anzahl.saturating_sub(MAX_FUNDE);
        let mut funde = funde;
        funde.truncate(MAX_FUNDE);
        Self {
            ergebnis: Ergebnis::Abgelehnt,
            code: Some(code),
            funde,
            anzahl,
            weitere,
            ausgeschlossen: None,
            uebernommen: None,
            freigabe: None,
        }
    }

    pub(crate) fn ohne_funde(ergebnis: Ergebnis, freigabe: Option<String>) -> Self {
        Self {
            ergebnis,
            code: None,
            funde: Vec::new(),
            anzahl: 0,
            weitere: 0,
            ausgeschlossen: None,
            uebernommen: None,
            freigabe,
        }
    }
}

/// Stage 5: the blocked branches and the approval. `Ok(None)`: the branch is free; `Ok(Some(kennung))`: a valid approval was used.
/// A ref that is no branch (a tag, `refs/for/main`, or no name at all) is blocked whenever the list is not empty (contract 9.1,
/// Z1): a comparison of names cannot tell which branch such a ref writes. With `agentenref` the push needs an approval whatever
/// the list says, and without one the code is `et.agentenref` (contract 13.3, Z78).
fn zweigsperre(
    eingabe: &Eingabe,
    optionen: &Optionen,
    verbraucht: &[String],
    agentenref: bool,
) -> Result<Option<String>, Code> {
    let zweig = eingabe.ziel.zweig.as_deref();
    let hauptzweig = eingabe.ziel.hauptzweig.as_deref();
    let gesperrt = match zweig {
        // After NFC and full case folding (Z4, D4): on a server whose file system ignores case, `MAIN` and `maſter` write the file
        // of `main` and `master`.
        Some(z) if !ist_ref_ohne_zweig(z) => {
            let z = zweig_gefaltet(z);
            optionen.gesperrte_zweige.iter().any(|e| {
                if e == "@hauptzweig" {
                    hauptzweig.is_some_and(|h| zweig_gefaltet(h) == z)
                } else {
                    zweig_gefaltet(e) == z
                }
            })
        }
        _ => !optionen.gesperrte_zweige.is_empty(),
    };
    if !gesperrt && !agentenref {
        return Ok(None);
    }
    let Some(freigabe) = &eingabe.freigabe else {
        return Err(if agentenref {
            Code::AgentenRef
        } else {
            Code::ZweigGesperrt
        });
    };
    let kopf = eingabe.commits.last().map(|c| c.hash.as_str());
    let ziel_passt = normalform(&eingabe.ziel.url).is_some_and(|n| n.gleich(&freigabe.ziel));
    if Some(freigabe.hash.as_str()) != kopf || !ziel_passt || Some(freigabe.zweig.as_str()) != zweig
    {
        return Err(Code::FreigabeUngueltig);
    }
    if verbraucht.contains(&freigabe.kennung) {
        return Err(Code::FreigabeVerbraucht);
    }
    Ok(Some(freigabe.kennung.clone()))
}

/// Stages 6 and 7: the branch model and the ticket key of the project of the session, for every ref (contract 9.2, Z1). A ref
/// that is no branch passes the branch model only where a pattern names it; without a name it never does.
fn a152(eingabe: &Eingabe, optionen: &Optionen) -> Option<Code> {
    let projekt = optionen.projekte.get(eingabe.projekt.as_deref()?)?;
    if projekt.branchmodell.is_some()
        && !eingabe
            .ziel
            .zweig
            .as_deref()
            .is_some_and(|z| projekt.zweig_passt(z))
    {
        return Some(Code::ZweigModell);
    }
    if projekt.ticket.is_some()
        && eingabe
            .commits
            .iter()
            .any(|c| !projekt.ticket_passt(&c.nachricht))
    {
        return Some(Code::TicketFehlt);
    }
    None
}

/// Stage 17: a file with the draft marking in one of its first five lines (`kennzeichnung::marke_zeile`); the finding names that
/// line. A file that is not UTF-8 is never read for it.
fn entwuerfe(dateien: &[(usize, &Datei)]) -> Vec<Fund> {
    dateien
        .iter()
        .filter(|(_, d)| d.art != DateiArt::Geloescht)
        .filter_map(|(i, d)| {
            let text = std::str::from_utf8(d.inhalt.as_deref()?).ok()?;
            let zeile = marke_zeile(text)?;
            Some(Fund::in_aenderung(
                Code::Entwurf,
                *i,
                &d.pfad,
                Some(zeile),
                Art::Entwurf,
                None,
            ))
        })
        .collect()
}

/// Decides over the input.
///
/// `pflichten` holds the bytes of the duty file, or `None` when there is none or it cannot be read; it is read only when the
/// gate acts for the target. `verbraucht` lists the used identifiers of approvals.
#[must_use]
pub fn entscheide(
    eingabe: &Eingabe,
    optionen: &Optionen,
    pflichten: Option<&[u8]>,
    verbraucht: &[String],
) -> Entscheid {
    entscheide_mit(
        eingabe,
        optionen,
        || pflichten.map(<[u8]>::to_vec),
        verbraucht,
    )
}

/// Like [`entscheide`], but the duty file is fetched only at stage 9, when the gate acts for the target; `pflichten` returns
/// its bytes, or `None` when there is none or it cannot be read.
#[must_use]
pub fn entscheide_mit(
    eingabe: &Eingabe,
    optionen: &Optionen,
    pflichten: impl FnOnce() -> Option<Vec<u8>>,
    verbraucht: &[String],
) -> Entscheid {
    entscheide_ref(eingabe, optionen, pflichten, verbraucht, false)
}

/// Like [`entscheide_mit`]; `agentenref` says that the local ref of the push lies below `refs/agenten/`. Only the hook knows
/// the local ref; the input has no field for it (contract 6.2 and 13.3).
pub(crate) fn entscheide_ref(
    eingabe: &Eingabe,
    optionen: &Optionen,
    pflichten: impl FnOnce() -> Option<Vec<u8>>,
    verbraucht: &[String],
    agentenref: bool,
) -> Entscheid {
    let push = eingabe.seite == Seite::Push;
    // Stage 4: a push without a project while target repositories are listed.
    if push && eingabe.projekt.is_none() && !optionen.zielrepos.is_empty() {
        return Entscheid::abgelehnt(Code::ProjektUnbekannt, Vec::new());
    }
    // Stages 5 to 7: only a push, for every ref (a tag as well). Deleting a ref checks only its target (contract 13.3, K2).
    let loeschen = eingabe.ist_loeschen();
    let mut freigabe = None;
    if push {
        match zweigsperre(eingabe, optionen, verbraucht, agentenref) {
            Ok(f) => freigabe = f,
            Err(code) => return Entscheid::abgelehnt(code, Vec::new()),
        }
        if !loeschen && let Some(code) = a152(eingabe, optionen) {
            return Entscheid::abgelehnt(code, Vec::new());
        }
    }
    // Stage 8: the gate acts for a target that is listed or cannot be mapped.
    let eingetragen = normalform(&eingabe.ziel.url)
        .is_none_or(|n| optionen.zielrepos.iter().any(|e| n.gleich(e)));
    if optionen.zielrepos.is_empty() || !eingetragen {
        return Entscheid::ohne_funde(Ergebnis::NichtEingetragen, freigabe);
    }
    // A deleted ref carries no content: no duty file, no content stage.
    if loeschen {
        return Entscheid::ohne_funde(Ergebnis::Erlaubt, freigabe);
    }
    // Stage 9.
    let Some(pflichten) = pflichten().and_then(|roh| Pflichten::laden(&roh).ok()) else {
        return Entscheid::abgelehnt(Code::PflichtenUngueltig, Vec::new());
    };
    // Stage 10: an export leaves the agent files out.
    let alle: Aenderungen<'_> = eingabe.aenderungen.iter().enumerate().collect();
    let (ausgeschlossen, dateien): (Aenderungen<'_>, Aenderungen<'_>) = if push {
        (Vec::new(), alle)
    } else {
        alle.into_iter()
            .partition(|(_, d)| d.art != DateiArt::Geloescht && agenten::art_von(&d.pfad).is_some())
    };
    let mut funde = Vec::new();
    if push {
        funde.extend(agenten::funde(&dateien));
    }
    // The search of the block list is built once and serves stage 12 and the paths of the excluded agent files.
    let suche = sperrliste::Suche::neu(&optionen.sperrliste);
    let sperre = suche.pruefe(&dateien, &eingabe.commits, eingabe.ziel.zweig.as_deref());
    funde.extend(sperre.funde);
    funde.extend(geheimnis::geheimnisse(&dateien, &eingabe.commits));
    funde.extend(geheimnis::schluesselpfade(&dateien));
    funde.extend(crate::frage::funde(&dateien, &eingabe.commits));
    let regel = eingabe
        .kunde
        .as_deref()
        .and_then(|k| pflichten.ki_kennzeichnung.get(k));
    funde.extend(kennzeichnung_indiziert(regel, &dateien));
    if pflichten.entwurfsmarkierung && pflichten.entwurf_sperrt {
        funde.extend(entwuerfe(&dateien));
    }
    if push {
        funde.extend(identitaet::funde(
            &optionen.identitaeten,
            &optionen.trailer_verboten,
            &eingabe.commits,
        ));
    }
    // A path that holds an entry of the block list is named in no finding of its change.
    let pfade: BTreeSet<usize> = sperre.pfad_aenderungen;
    for f in &mut funde {
        if f.aenderung.is_some_and(|i| pfade.contains(&i)) {
            f.datei = None;
        }
    }
    if let Some(erster) = funde.first() {
        return Entscheid::abgelehnt(erster.stufe, funde);
    }
    let mut aus = Entscheid::ohne_funde(Ergebnis::Erlaubt, freigabe);
    if !push {
        aus.uebernommen = Some(dateien.len());
        aus.ausgeschlossen = Some(
            ausgeschlossen
                .into_iter()
                .filter_map(|(i, d)| {
                    agenten::art_von(&d.pfad).map(|art| Ausgeschlossen {
                        aenderung: i,
                        datei: (!suche.pfad_trifft(&d.pfad)).then(|| d.pfad.clone()),
                        art,
                    })
                })
                .collect(),
        );
    }
    aus
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::eingabe::{Commit, Freigabe, Identitaet, Ziel};
    use serde_json::json;

    const URL: &str = "https://git.example.invalid/team/produkt.git";
    const NORM: &str = "git.example.invalid/team/produkt";
    const H1: &str = "1111111111111111111111111111111111111111";
    const PFLICHT: &str =
        r#"{"entwurf_sperrt":true,"entwurfsmarkierung":false,"fassung":1,"ki_kennzeichnung":{}}"#;

    fn id() -> Identitaet {
        Identitaet {
            name: "Mira Muster".to_owned(),
            mail: "mira.muster@example.invalid".to_owned(),
        }
    }

    fn commit(nachricht: &str) -> Commit {
        Commit {
            hash: H1.to_owned(),
            nachricht: nachricht.to_owned(),
            autor: id(),
            committer: id(),
        }
    }

    fn datei(pfad: &str, inhalt: &str) -> Datei {
        Datei {
            pfad: pfad.to_owned(),
            art: DateiArt::Neu,
            inhalt: Some(inhalt.as_bytes().to_vec()),
        }
    }

    fn push(zweig: &str, dateien: Vec<Datei>) -> Eingabe {
        Eingabe {
            seite: Seite::Push,
            projekt: Some("p1".to_owned()),
            kunde: None,
            ziel: Ziel {
                url: URL.to_owned(),
                zweig: Some(zweig.to_owned()),
                hauptzweig: Some("main".to_owned()),
            },
            commits: vec![commit("PRJ-1 Text")],
            aenderungen: dateien,
            freigabe: None,
        }
    }

    fn export(dateien: Vec<Datei>) -> Eingabe {
        Eingabe {
            seite: Seite::Export,
            projekt: Some("p1".to_owned()),
            kunde: None,
            ziel: Ziel {
                url: URL.to_owned(),
                zweig: None,
                hauptzweig: None,
            },
            commits: Vec::new(),
            aenderungen: dateien,
            freigabe: None,
        }
    }

    fn opt(w: &serde_json::Value) -> Optionen {
        Optionen::laden(w.to_string().as_bytes()).expect("valid options")
    }

    fn an() -> Optionen {
        opt(&json!({"push_tor": {"zielrepos": [NORM]}}))
    }

    fn lauf(e: &Eingabe, o: &Optionen) -> Entscheid {
        entscheide(e, o, Some(PFLICHT.as_bytes()), &[])
    }

    #[test]
    fn sauber_ist_erlaubt() {
        let r = lauf(
            &push("feature/x", vec![datei("src/lib.rs", "pub fn a() {}\n")]),
            &an(),
        );
        assert_eq!(r, Entscheid::ohne_funde(Ergebnis::Erlaubt, None));
        assert_eq!(Ergebnis::Erlaubt.text(), "erlaubt");
        assert_eq!(Ergebnis::NichtEingetragen.text(), "nicht_eingetragen");
        assert_eq!(Ergebnis::Abgelehnt.text(), "abgelehnt");
    }

    #[test]
    fn stufe_4_projekt_unbekannt() {
        let mut e = push("main", vec![]);
        e.projekt = None;
        assert_eq!(lauf(&e, &an()).code, Some(Code::ProjektUnbekannt));
        // With no target listed the check goes on without a project, and the branch lock still holds.
        let leer = opt(&json!({}));
        assert_eq!(lauf(&e, &leer).code, Some(Code::ZweigGesperrt));
        e.ziel.zweig = Some("feature/x".to_owned());
        assert_eq!(lauf(&e, &leer).ergebnis, Ergebnis::NichtEingetragen);
        // An export has no such stage.
        let mut x = export(vec![]);
        x.projekt = None;
        assert_eq!(lauf(&x, &an()).ergebnis, Ergebnis::Erlaubt);
    }

    #[test]
    fn stufe_5_zweigsperre_und_freigabe() {
        let o = an();
        let r = lauf(&push("main", vec![]), &o);
        assert_eq!(
            (r.ergebnis, r.code),
            (Ergebnis::Abgelehnt, Some(Code::ZweigGesperrt))
        );
        assert!(r.funde.is_empty() && r.anzahl == 0 && r.freigabe.is_none());
        assert_eq!(lauf(&push("feature/x", vec![]), &o).code, None);
        // @hauptzweig follows HEAD of the remote.
        let mut e = push("main", vec![]);
        e.ziel.hauptzweig = Some("trunk".to_owned());
        assert_eq!(lauf(&e, &o).code, None);
        e.ziel.zweig = Some("trunk".to_owned());
        assert_eq!(lauf(&e, &o).code, Some(Code::ZweigGesperrt));
        // A named branch is compared without ASCII case (Z4), every other character exactly.
        let named =
            opt(&json!({"push_tor": {"zielrepos": [NORM], "gesperrte_zweige": ["release"]}}));
        for zweig in ["release", "Release", "RELEASE"] {
            assert_eq!(
                lauf(&push(zweig, vec![]), &named).code,
                Some(Code::ZweigGesperrt),
                "{zweig}"
            );
        }
        assert_eq!(lauf(&push("releasex", vec![]), &named).code, None);
        assert_eq!(lauf(&push("rel\u{e9}ase", vec![]), &named).code, None);
        // Full Unicode folding (D4): the long s is s, the Kelvin sign is k, sharp s is ss.
        let master = opt(
            &json!({"push_tor": {"zielrepos": [NORM], "gesperrte_zweige": ["master", "kasse"]}}),
        );
        for zweig in ["ma\u{17f}ter", "MA\u{17f}TER", "\u{212a}asse", "ka\u{df}e"] {
            assert_eq!(
                lauf(&push(zweig, vec![]), &master).code,
                Some(Code::ZweigGesperrt),
                "{zweig}"
            );
        }
        assert_eq!(lauf(&push("ma\u{df}ter", vec![]), &master).code, None);
        // The main branch of the remote as well: MAIN writes main.
        let mut gross = push("MAIN", vec![]);
        gross.ziel.hauptzweig = Some("main".to_owned());
        assert_eq!(lauf(&gross, &o).code, Some(Code::ZweigGesperrt));
        assert_eq!(lauf(&push("main", vec![]), &named).code, None);
        let frei = opt(&json!({"push_tor": {"zielrepos": [NORM], "gesperrte_zweige": []}}));
        assert_eq!(lauf(&push("main", vec![]), &frei).code, None);
        // A ref without a branch (a tag, refs/for/main, no name) is blocked while the list is not empty (Z1).
        for zweig in [None, Some("refs/tags/v1"), Some("refs/for/main")] {
            let mut tag = push("main", vec![]);
            tag.ziel.zweig = zweig.map(str::to_owned);
            assert_eq!(lauf(&tag, &o).code, Some(Code::ZweigGesperrt), "{zweig:?}");
            assert_eq!(lauf(&tag, &frei).code, None, "{zweig:?}");
        }
    }

    fn mit_freigabe(mut e: Eingabe) -> Eingabe {
        e.freigabe = Some(Freigabe {
            kennung: "fg-1".to_owned(),
            hash: H1.to_owned(),
            ziel: NORM.to_owned(),
            zweig: "main".to_owned(),
        });
        e
    }

    /// A push from `refs/agenten/` needs an approval for any branch, also with an empty list of blocked branches; the approval
    /// must fit exactly and counts once (contract 13.3, M134).
    #[test]
    fn stufe_5_agentenref_braucht_eine_freigabe() {
        let ref_lauf = |e: &Eingabe, o: &Optionen, verbraucht: &[String]| {
            entscheide_ref(e, o, || None, verbraucht, true)
        };
        for o in [
            an(),
            opt(&json!({})),
            opt(&json!({"push_tor": {"gesperrte_zweige": []}})),
        ] {
            for zweig in ["feature/x", "main", "refs/tags/v1"] {
                let r = ref_lauf(&push(zweig, vec![]), &o, &[]);
                assert_eq!(
                    (r.ergebnis, r.code),
                    (Ergebnis::Abgelehnt, Some(Code::AgentenRef)),
                    "{zweig}"
                );
            }
        }
        let frei = opt(&json!({}));
        let mut e = mit_freigabe(push("feature/x", vec![]));
        assert_eq!(ref_lauf(&e, &frei, &[]).code, Some(Code::FreigabeUngueltig));
        e.freigabe.as_mut().expect("approval").zweig = "feature/x".to_owned();
        let r = ref_lauf(&e, &frei, &[]);
        assert_eq!((r.code, r.freigabe.as_deref()), (None, Some("fg-1")));
        assert_eq!(
            ref_lauf(&e, &frei, &["fg-1".to_owned()]).code,
            Some(Code::FreigabeVerbraucht)
        );
        // Any other ref: the same approval is not used, because nothing needs one.
        let r = entscheide_ref(&e, &frei, || None, &[], false);
        assert_eq!((r.code, r.freigabe), (None, None));
    }

    #[test]
    fn stufe_5_freigabe_passt_nur_genau() {
        let o = an();
        let r = lauf(&mit_freigabe(push("main", vec![])), &o);
        assert_eq!(
            (r.ergebnis, r.freigabe.as_deref()),
            (Ergebnis::Erlaubt, Some("fg-1"))
        );
        let mut e = mit_freigabe(push("main", vec![]));
        e.freigabe.as_mut().expect("approval").hash = "2".repeat(40);
        assert_eq!(lauf(&e, &o).code, Some(Code::FreigabeUngueltig));
        let mut e = mit_freigabe(push("main", vec![]));
        e.freigabe.as_mut().expect("approval").ziel = "git.example.invalid/team/anderes".to_owned();
        assert_eq!(lauf(&e, &o).code, Some(Code::FreigabeUngueltig));
        let mut e = mit_freigabe(push("main", vec![]));
        e.freigabe.as_mut().expect("approval").zweig = "release".to_owned();
        assert_eq!(lauf(&e, &o).code, Some(Code::FreigabeUngueltig));
        // The target is compared as the normal form, without ASCII case.
        let mut e = mit_freigabe(push("main", vec![]));
        e.freigabe.as_mut().expect("approval").ziel = "GIT.example.invalid/Team/Produkt".to_owned();
        assert_eq!(lauf(&e, &o).code, None);
        // A remote that cannot be mapped fits no approval.
        let mut e = mit_freigabe(push("main", vec![]));
        e.ziel.url = "file:///srv/beispiel/z9.git".to_owned();
        assert_eq!(lauf(&e, &o).code, Some(Code::FreigabeUngueltig));
        // Used up.
        let e = mit_freigabe(push("main", vec![]));
        let r = entscheide(
            &e,
            &o,
            Some(PFLICHT.as_bytes()),
            &["fg-0".to_owned(), "fg-1".to_owned()],
        );
        assert_eq!(r.code, Some(Code::FreigabeVerbraucht));
        let r = entscheide(&e, &o, Some(PFLICHT.as_bytes()), &["fg-0".to_owned()]);
        assert_eq!(r.code, None);
        // A used-up approval that does not fit is a misfit first.
        let mut e = mit_freigabe(push("main", vec![]));
        e.freigabe.as_mut().expect("approval").zweig = "release".to_owned();
        let r = entscheide(&e, &o, Some(PFLICHT.as_bytes()), &["fg-1".to_owned()]);
        assert_eq!(r.code, Some(Code::FreigabeUngueltig));
        // Without a lock the approval is not used and not named.
        let r = lauf(
            &{
                let mut e = push("feature/x", vec![]);
                e.freigabe = Some(Freigabe {
                    kennung: "fg-1".to_owned(),
                    hash: H1.to_owned(),
                    ziel: NORM.to_owned(),
                    zweig: "feature/x".to_owned(),
                });
                e
            },
            &o,
        );
        assert_eq!((r.ergebnis, r.freigabe), (Ergebnis::Erlaubt, None));
    }

    #[test]
    fn die_freigabe_hebt_nur_die_zweigsperre_auf() {
        let r = lauf(
            &mit_freigabe(push("main", vec![datei("AGENTS.md", "x\n")])),
            &an(),
        );
        assert_eq!((r.code, r.freigabe), (Some(Code::Agentendatei), None));
        // Also into a target that is not listed the approval is named.
        let r = lauf(&mit_freigabe(push("main", vec![])), &opt(&json!({})));
        assert_eq!(
            (r.ergebnis, r.freigabe.as_deref()),
            (Ergebnis::NichtEingetragen, Some("fg-1"))
        );
    }

    #[test]
    fn stufen_6_und_7_a152() {
        let o = opt(&json!({"push_tor": {"zielrepos": [NORM], "projekte": {
            "p1": {"branchmodell": "gitflow", "ticket": {"muster": "PRJ-[0-9]+"}},
            "p2": {"branchmodell": null, "ticket": null}}}}));
        assert_eq!(
            lauf(&push("meinzweig", vec![]), &o).code,
            Some(Code::ZweigModell)
        );
        assert_eq!(lauf(&push("feature/x", vec![]), &o).code, None);
        let mut e = push("feature/x", vec![]);
        e.commits.push(commit("ohne Ticket"));
        assert_eq!(lauf(&e, &o).code, Some(Code::TicketFehlt));
        // Model first, ticket second.
        let mut e = push("meinzweig", vec![]);
        e.commits = vec![commit("ohne")];
        assert_eq!(lauf(&e, &o).code, Some(Code::ZweigModell));
        // Another project, an unknown project and a tag are free.
        let frei = |projekt: Option<&str>, zweig: Option<&str>| {
            let mut e = push("x", vec![]);
            e.projekt = projekt.map(str::to_owned);
            e.ziel.zweig = zweig.map(str::to_owned);
            e.commits = vec![commit("ohne")];
            lauf(&e, &o).code
        };
        assert_eq!(frei(Some("p2"), Some("meinzweig")), None);
        assert_eq!(frei(Some("p3"), Some("meinzweig")), None);
        // A ref without a branch meets the lock first (Z1).
        assert_eq!(frei(Some("p1"), None), Some(Code::ZweigGesperrt));
        // No project (only possible with no target listed): the rules of A152 do not apply.
        let ohne_ziel = opt(
            &json!({"push_tor": {"projekte": {"p1": {"branchmodell": "gitflow", "ticket": {"muster": "PRJ-[0-9]+"}}}}}),
        );
        let mut e = push("meinzweig", vec![]);
        e.projekt = None;
        e.commits = vec![commit("ohne")];
        assert_eq!(
            entscheide(&e, &ohne_ziel, None, &[]).ergebnis,
            Ergebnis::NichtEingetragen
        );
        e.projekt = Some("p1".to_owned());
        assert_eq!(
            entscheide(&e, &ohne_ziel, None, &[]).code,
            Some(Code::ZweigModell)
        );
        // The ticket alone, with no model.
        let nur = opt(
            &json!({"push_tor": {"zielrepos": [NORM], "projekte": {"p1": {"branchmodell": null, "ticket": {"muster": "PRJ-[0-9]+"}}}}}),
        );
        let mut e = push("egal", vec![]);
        e.commits = vec![commit("ohne")];
        assert_eq!(lauf(&e, &nur).code, Some(Code::TicketFehlt));
        // The model alone.
        let m = opt(
            &json!({"push_tor": {"zielrepos": [NORM], "projekte": {"p1": {"branchmodell": {"muster": ["main"]}, "ticket": null}}}}),
        );
        assert_eq!(
            lauf(&push("egal", vec![]), &m).code,
            Some(Code::ZweigModell)
        );
        assert_eq!(
            lauf(&push("feature/x", vec![]), &m).code,
            Some(Code::ZweigModell)
        );
        // The stages 6 and 7 hold also for a target that is not listed.
        let n = opt(
            &json!({"push_tor": {"zielrepos": ["git.example.invalid/team/anderes"], "projekte": {"p1": {"branchmodell": "gitflow", "ticket": null}}}}),
        );
        assert_eq!(
            lauf(&push("meinzweig", vec![]), &n).code,
            Some(Code::ZweigModell)
        );
    }

    #[test]
    fn stufe_8_nicht_eingetragen() {
        let dreck = vec![datei("AGENTS.md", "x\n")];
        let nicht = opt(&json!({"push_tor": {"zielrepos": ["git.example.invalid/team/anderes"]}}));
        let r = lauf(&push("feature/x", dreck.clone()), &nicht);
        assert_eq!(r, Entscheid::ohne_funde(Ergebnis::NichtEingetragen, None));
        assert_eq!(
            lauf(&push("feature/x", dreck.clone()), &opt(&json!({}))).ergebnis,
            Ergebnis::NichtEingetragen
        );
        // Not a target at all: the content is checked (fail closed).
        let mut e = push("feature/x", dreck.clone());
        e.ziel.url = "file:///srv/beispiel/z9.git".to_owned();
        assert_eq!(lauf(&e, &nicht).code, Some(Code::Agentendatei));
        // The comparison has no ASCII case.
        let mut e = push("feature/x", dreck);
        e.ziel.url = "https://GIT.example.invalid/Team/PRODUKT.git".to_owned();
        assert_eq!(lauf(&e, &an()).code, Some(Code::Agentendatei));
        // Export of a target that is not listed: nothing is left out or counted.
        let r = lauf(&export(vec![datei("AGENTS.md", "x\n")]), &nicht);
        assert_eq!(r, Entscheid::ohne_funde(Ergebnis::NichtEingetragen, None));
    }

    #[test]
    fn die_pflichtendatei_wird_nur_bei_wirksamem_tor_geholt() {
        let e = push("feature/x", vec![]);
        let geholt = std::cell::Cell::new(0);
        let holen = || {
            geholt.set(geholt.get() + 1);
            Some(PFLICHT.as_bytes().to_vec())
        };
        let r = entscheide_mit(&e, &opt(&json!({})), holen, &[]);
        assert_eq!((r.ergebnis, geholt.get()), (Ergebnis::NichtEingetragen, 0));
        let r = entscheide_mit(&push("main", vec![]), &an(), holen, &[]);
        assert_eq!((r.code, geholt.get()), (Some(Code::ZweigGesperrt), 0));
        let r = entscheide_mit(&e, &an(), holen, &[]);
        assert_eq!((r.ergebnis, geholt.get()), (Ergebnis::Erlaubt, 1));
    }

    #[test]
    fn stufe_9_pflichten() {
        let o = an();
        let e = push("feature/x", vec![]);
        for roh in [None, Some(&b""[..]), Some(&b"{}"[..]), Some(&b"x"[..])] {
            let r = entscheide(&e, &o, roh, &[]);
            assert_eq!(
                (r.ergebnis, r.code),
                (Ergebnis::Abgelehnt, Some(Code::PflichtenUngueltig)),
                "{roh:?}"
            );
            assert_eq!(r.funde.len(), 0);
        }
        // A target that is not listed never reads the file.
        let r = entscheide(&e, &opt(&json!({})), None, &[]);
        assert_eq!(r.ergebnis, Ergebnis::NichtEingetragen);
    }

    #[test]
    fn export_nimmt_agentendateien_heraus() {
        let e = export(vec![
            datei("src/lib.rs", "pub fn a() {}\n"),
            datei("AGENTS.md", "Erika Beispiel\n"),
            datei(".claude/roles/pruefer.md", "x\n"),
            datei("docs/a.md", "text\n"),
        ]);
        let r = lauf(&e, &an());
        assert_eq!(r.ergebnis, Ergebnis::Erlaubt);
        assert_eq!(r.uebernommen, Some(2));
        assert_eq!(
            r.ausgeschlossen,
            Some(vec![
                Ausgeschlossen {
                    aenderung: 1,
                    datei: Some("AGENTS.md".to_owned()),
                    art: Art::Agents
                },
                Ausgeschlossen {
                    aenderung: 2,
                    datei: Some(".claude/roles/pruefer.md".to_owned()),
                    art: Art::Rollen
                },
            ])
        );
        // What was left out is not checked; the others keep their index.
        let sp = opt(
            &json!({"push_tor": {"zielrepos": [NORM]}, "export_tor": {"sperrliste": [{"art": "name", "wert": "Erika Beispiel"}]}}),
        );
        assert_eq!(lauf(&e, &sp).ergebnis, Ergebnis::Erlaubt);
        let mut e = e;
        e.aenderungen[3].inhalt = Some(b"Erika Beispiel\n".to_vec());
        let r = lauf(&e, &sp);
        assert_eq!(
            (
                r.code,
                r.funde[0].aenderung,
                r.ausgeschlossen,
                r.uebernommen
            ),
            (Some(Code::Sperrliste), Some(3), None, None)
        );
        // An empty export.
        let r = lauf(&export(vec![]), &an());
        assert_eq!((r.uebernommen, r.ausgeschlossen), (Some(0), Some(vec![])));
    }

    #[test]
    fn push_meldet_agentendateien_ohne_zeile() {
        let r = lauf(
            &push(
                "feature/x",
                vec![datei("src/a.rs", "x\n"), datei("AGENTS.md", "x\n")],
            ),
            &an(),
        );
        assert_eq!(r.code, Some(Code::Agentendatei));
        assert_eq!(
            (r.funde[0].aenderung, r.funde[0].zeile, r.funde[0].art),
            (Some(1), None, Art::Agents)
        );
        assert_eq!((r.ausgeschlossen, r.uebernommen), (None, None));
        let weg = Datei {
            pfad: "AGENTS.md".to_owned(),
            art: DateiArt::Geloescht,
            inhalt: None,
        };
        assert_eq!(
            lauf(&push("feature/x", vec![weg]), &an()).ergebnis,
            Ergebnis::Erlaubt
        );
    }

    #[test]
    fn reihenfolge_der_stufen_und_code_der_ersten() {
        let o = opt(&json!({
            "push_tor": {"zielrepos": [NORM]},
            "export_tor": {"sperrliste": [{"art": "name", "wert": "Erika Beispiel"}], "identitaeten": [{"name": "Nur Ich", "mail": "*"}]}
        }));
        let mut e = push(
            "feature/x",
            vec![datei(
                "AGENTS.md",
                concat!(
                    "Erika Beispiel\n-----",
                    "BEGIN \
                        PRIVATE KEY-----\n@anna kannst du das\n"
                ),
            )],
        );
        e.commits = vec![commit("Erika Beispiel")];
        let r = lauf(&e, &o);
        assert_eq!(r.code, Some(Code::Agentendatei));
        let stufen: Vec<Code> = r.funde.iter().map(|f| f.stufe).collect();
        assert_eq!(
            stufen,
            [
                Code::Agentendatei,
                Code::Sperrliste,
                Code::Sperrliste,
                Code::Geheimnis,
                Code::FrageAnPerson,
                Code::Identitaet,
                Code::Identitaet
            ]
        );
        assert_eq!((r.anzahl, r.weitere), (7, 0));
    }

    #[test]
    fn treffer_im_pfad_loescht_die_datei_in_allen_funden_der_aenderung() {
        let o = opt(
            &json!({"push_tor": {"zielrepos": [NORM]}, "export_tor": {"sperrliste": [{"art": "kunde", "wert": "Beispielkunde"}]}}),
        );
        let e = push(
            "feature/x",
            vec![
                datei(
                    "kunden/beispielkunde/a.md",
                    concat!(
                        "-----",
                        "BEGIN \
                        PRIVATE KEY-----\n"
                    ),
                ),
                datei(
                    "ok/b.md",
                    concat!(
                        "-----",
                        "BEGIN \
                    PRIVATE KEY-----\n"
                    ),
                ),
            ],
        );
        let r = lauf(&e, &o);
        let kurz: Vec<(Code, Option<usize>, Option<&str>)> = r
            .funde
            .iter()
            .map(|f| (f.stufe, f.aenderung, f.datei.as_deref()))
            .collect();
        assert_eq!(
            kurz,
            [
                (Code::Sperrliste, Some(0), None),
                (Code::Geheimnis, Some(0), None),
                (Code::Geheimnis, Some(1), Some("ok/b.md"))
            ]
        );
    }

    #[test]
    fn hoechstens_hundert_funde() {
        let o = opt(
            &json!({"push_tor": {"zielrepos": [NORM]}, "export_tor": {"sperrliste": [{"art": "name", "wert": "Erika Beispiel"}]}}),
        );
        let viele: Vec<Datei> = (0..150)
            .map(|i| datei(&format!("docs/n{i:03}.md"), "Erika Beispiel\n"))
            .collect();
        let r = lauf(&push("feature/x", viele), &o);
        assert_eq!((r.funde.len(), r.anzahl, r.weitere), (100, 150, 50));
        let genau: Vec<Datei> = (0..100)
            .map(|i| datei(&format!("docs/n{i:03}.md"), "Erika Beispiel\n"))
            .collect();
        let r = lauf(&push("feature/x", genau), &o);
        assert_eq!((r.funde.len(), r.anzahl, r.weitere), (100, 100, 0));
        let eins: Vec<Datei> = (0..101)
            .map(|i| datei(&format!("docs/n{i:03}.md"), "Erika Beispiel\n"))
            .collect();
        let r = lauf(&push("feature/x", eins), &o);
        assert_eq!((r.funde.len(), r.anzahl, r.weitere), (100, 101, 1));
    }

    #[test]
    fn kennzeichnung_je_kunde_und_entwurf() {
        let pf = r#"{"entwurf_sperrt":true,"entwurfsmarkierung":true,"fassung":1,"ki_kennzeichnung":{"k-beispiel":{"an":true,"orte":["doku"],"text":"Mit KI erstellt."}}}"#;
        let mut e = push("feature/x", vec![datei("docs/h.md", "# Handbuch\n")]);
        e.kunde = Some("k-beispiel".to_owned());
        let r = entscheide(&e, &an(), Some(pf.as_bytes()), &[]);
        assert_eq!(
            (r.code, r.funde[0].art),
            (Some(Code::KennzeichnungFehlt), Art::Doku)
        );
        e.kunde = Some("k-anderer".to_owned());
        assert_eq!(
            entscheide(&e, &an(), Some(pf.as_bytes()), &[]).ergebnis,
            Ergebnis::Erlaubt
        );
        e.kunde = None;
        assert_eq!(
            entscheide(&e, &an(), Some(pf.as_bytes()), &[]).ergebnis,
            Ergebnis::Erlaubt
        );
        // The draft marking: one of the first five lines, and only with both switches on.
        let md = datei("docs/b.md", "Entwurf, KI-unterstützt\nErgebnis\n");
        let e = push(
            "feature/x",
            vec![
                md,
                datei("notizen/c.md", "1\n2\n3\n4\n5\nEntwurf, KI-unterstützt\n"),
                datei("d.bin", "Entwurf, KI-unterstützt\n"),
                datei("notizen/e.md", "Ergebnis\n\n# Entwurf, KI-unterstützt\n"),
            ],
        );
        let r = entscheide(&e, &an(), Some(pf.as_bytes()), &[]);
        assert_eq!((r.code, r.funde.len()), (Some(Code::Entwurf), 3));
        assert_eq!(
            (r.funde[0].aenderung, r.funde[0].zeile, r.funde[0].art),
            (Some(0), Some(1), Art::Entwurf)
        );
        assert_eq!(r.funde[1].aenderung, Some(2));
        assert_eq!(
            (r.funde[2].aenderung, r.funde[2].zeile, r.funde[2].art),
            (Some(3), Some(3), Art::Entwurf)
        );
        for (sperrt, markierung) in [(false, true), (true, false), (false, false)] {
            let pf = format!(
                r#"{{"entwurf_sperrt":{sperrt},"entwurfsmarkierung":{markierung},"fassung":1,"ki_kennzeichnung":{{}}}}"#
            );
            assert_eq!(
                entscheide(&e, &an(), Some(pf.as_bytes()), &[]).ergebnis,
                Ergebnis::Erlaubt
            );
        }
        // A deleted file and a binary file hold no marking.
        let weg = Datei {
            pfad: "docs/z.md".to_owned(),
            art: DateiArt::Geloescht,
            inhalt: None,
        };
        let bin = Datei {
            pfad: "x.bin".to_owned(),
            art: DateiArt::Neu,
            inhalt: Some(b"\xffEntwurf, KI-unterst\xfctzt".to_vec()),
        };
        let e = push("feature/x", vec![weg, bin]);
        assert_eq!(
            entscheide(&e, &an(), Some(pf.as_bytes()), &[]).ergebnis,
            Ergebnis::Erlaubt
        );
    }

    #[test]
    fn identitaet_und_trailer_nur_im_push() {
        let o = opt(&json!({"push_tor": {"zielrepos": [NORM]}, "export_tor": {
            "identitaeten": [{"name": "Nur Ich", "mail": "*"}], "trailer_verboten": ["Co-authored-by"]}}));
        let mut e = push("feature/x", vec![datei("a.rs", "x\n")]);
        e.commits = vec![commit("Neu\n\nCo-authored-by: a")];
        let r = lauf(&e, &o);
        assert_eq!((r.code, r.funde.len()), (Some(Code::Identitaet), 3));
        assert_eq!(r.funde[2].stufe, Code::Trailer);
        assert_eq!(
            lauf(&export(vec![datei("a.rs", "x\n")]), &o).ergebnis,
            Ergebnis::Erlaubt
        );
    }

    #[test]
    fn jeder_ref_mit_zweigsperre_und_a152() {
        // Z1: a tag passes the lock only with an approval for its full ref name.
        let mut tag = push("refs/tags/v1", vec![datei("src/lib.rs", "pub fn a() {}\n")]);
        assert_eq!(lauf(&tag, &an()).code, Some(Code::ZweigGesperrt));
        tag.freigabe = Some(Freigabe {
            kennung: "fg-t".to_owned(),
            hash: H1.to_owned(),
            ziel: NORM.to_owned(),
            zweig: "refs/tags/v1".to_owned(),
        });
        let r = lauf(&tag, &an());
        assert_eq!(
            (r.ergebnis, r.freigabe.as_deref()),
            (Ergebnis::Erlaubt, Some("fg-t"))
        );
        // An approval for the branch of the same name does not fit the tag.
        tag.freigabe.as_mut().expect("set").zweig = "v1".to_owned();
        assert_eq!(lauf(&tag, &an()).code, Some(Code::FreigabeUngueltig));
        // No name at all: no approval fits.
        let mut ohne = push("main", vec![]);
        ohne.ziel.zweig = None;
        let ohne = mit_freigabe(ohne);
        assert_eq!(lauf(&ohne, &an()).code, Some(Code::FreigabeUngueltig));
        // A152 for a ref without a branch: the model holds only where a pattern names it; the ticket for every commit.
        let o = opt(
            &json!({"push_tor": {"zielrepos": [NORM], "gesperrte_zweige": [], "projekte": {
            "p1": {"branchmodell": "gitflow", "ticket": null},
            "p2": {"branchmodell": {"muster": ["main", "refs/tags/*"]}, "ticket": null},
            "p3": {"branchmodell": null, "ticket": {"muster": "PRJ-[0-9]+"}}}}}),
        );
        let mit = |projekt: &str, zweig: Option<&str>, nachricht: &str| {
            let mut e = push("x", vec![]);
            e.projekt = Some(projekt.to_owned());
            e.ziel.zweig = zweig.map(str::to_owned);
            e.commits = vec![commit(nachricht)];
            lauf(&e, &o).code
        };
        assert_eq!(
            mit("p1", Some("refs/tags/v1"), "PRJ-1"),
            Some(Code::ZweigModell)
        );
        assert_eq!(mit("p1", None, "PRJ-1"), Some(Code::ZweigModell));
        assert_eq!(mit("p2", Some("refs/tags/v1"), "PRJ-1"), None);
        assert_eq!(
            mit("p2", Some("refs/for/main"), "PRJ-1"),
            Some(Code::ZweigModell)
        );
        assert_eq!(
            mit("p3", Some("refs/tags/v1"), "ohne"),
            Some(Code::TicketFehlt)
        );
        assert_eq!(mit("p3", None, "ohne"), Some(Code::TicketFehlt));
        assert_eq!(mit("p3", None, "PRJ-1"), None);
    }

    fn loeschen(zweig: &str) -> Eingabe {
        let leer = Identitaet {
            name: String::new(),
            mail: String::new(),
        };
        let mut e = push(zweig, vec![]);
        e.commits = vec![Commit {
            hash: "0".repeat(40),
            nachricht: String::new(),
            autor: leer.clone(),
            committer: leer,
        }];
        e
    }

    #[test]
    fn loeschpush_nur_mit_zielpruefung() {
        let e = loeschen("feature/x");
        assert!(e.ist_loeschen());
        assert!(!push("feature/x", vec![]).ist_loeschen());
        // Not listed: the core says so; listed: allowed without the duty file and without any content stage.
        assert_eq!(
            lauf(&e, &opt(&json!({}))).ergebnis,
            Ergebnis::NichtEingetragen
        );
        let streng = opt(&json!({"push_tor": {"zielrepos": [NORM], "projekte": {
            "p1": {"branchmodell": {"muster": ["main"]}, "ticket": {"muster": "PRJ-[0-9]+"}}}},
            "export_tor": {"identitaeten": [{"name": "Mira Muster", "mail": "*@example.invalid"}],
                           "sperrliste": [{"art": "kunde", "wert": "Beispielkunde"}]}}));
        let r = entscheide(&e, &streng, None, &[]);
        assert_eq!((r.ergebnis, r.code), (Ergebnis::Erlaubt, None));
        // A blocked branch needs an approval with the zero hash.
        let main = loeschen("main");
        assert_eq!(lauf(&main, &streng).code, Some(Code::ZweigGesperrt));
        let mut fg = main.clone();
        fg.freigabe = Some(Freigabe {
            kennung: "fg-l".to_owned(),
            hash: "0".repeat(40),
            ziel: NORM.to_owned(),
            zweig: "main".to_owned(),
        });
        let r = entscheide(&fg, &streng, None, &[]);
        assert_eq!(
            (r.ergebnis, r.freigabe.as_deref()),
            (Ergebnis::Erlaubt, Some("fg-l"))
        );
        assert_eq!(
            entscheide(&fg, &streng, None, &["fg-l".to_owned()]).code,
            Some(Code::FreigabeVerbraucht)
        );
        // Stage 4 holds as well.
        let mut ohne = loeschen("feature/x");
        ohne.projekt = None;
        assert_eq!(lauf(&ohne, &an()).code, Some(Code::ProjektUnbekannt));
        // Deleting a tag: a ref without a branch, so the lock holds.
        assert_eq!(
            lauf(&loeschen("refs/tags/v1"), &an()).code,
            Some(Code::ZweigGesperrt)
        );
    }

    #[test]
    fn ausgeschlossen_ohne_pfad_mit_sperrwert() {
        let sp = opt(
            &json!({"push_tor": {"zielrepos": [NORM]}, "export_tor": {"sperrliste": [{"art": "kunde", "wert": "Beispielkunde"}]}}),
        );
        let e = export(vec![
            datei(".claude/roles/beispielkunde.md", "x\n"),
            datei("AGENTS.md", "x\n"),
            datei("src/lib.rs", "pub fn a() {}\n"),
        ]);
        let r = lauf(&e, &sp);
        assert_eq!(r.ergebnis, Ergebnis::Erlaubt);
        assert_eq!(
            r.ausgeschlossen,
            Some(vec![
                Ausgeschlossen {
                    aenderung: 0,
                    datei: None,
                    art: Art::Rollen
                },
                Ausgeschlossen {
                    aenderung: 1,
                    datei: Some("AGENTS.md".to_owned()),
                    art: Art::Agents
                },
            ])
        );
    }

    #[test]
    fn sperrliste_trifft_den_zweig() {
        let sp = opt(
            &json!({"push_tor": {"zielrepos": [NORM]}, "export_tor": {"sperrliste": [{"art": "kunde", "wert": "Beispielkunde"}]}}),
        );
        let r = lauf(&push("kunde/beispielkunde-x", vec![]), &sp);
        assert_eq!(r.code, Some(Code::Sperrliste));
        assert_eq!(
            (
                r.funde[0].aenderung,
                r.funde[0].commit,
                r.funde[0].datei.clone(),
                r.funde[0].zeile
            ),
            (None, None, None, None)
        );
    }
}
