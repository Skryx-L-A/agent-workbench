//! The place of the git folder of an agent in the whole order: after the grants of step 6d, its variables in the environment of the
//! agent, the fetch after the end of the starter and before the helpers end.

use super::{Attrappe, START, opencode, os};
use crate::ablauf_win::uebergabe::Ende;
use crate::git_ordner::tests::Welt;

#[test]
fn the_git_folder_comes_after_the_grants_and_the_fetch_before_the_helpers_end() {
    let w = Welt::neu();
    let e = w
        .schritt(Some(&w.angaben()), &[], &w.arbeit)
        .expect("start")
        .expect("git part");
    let s = Attrappe::bis_zum_starter(&opencode());
    s.git.replace(Some(e));
    assert_eq!(
        super::super::lauf(&s, &os(&[START]), ["PATH"]),
        Ende::Agent(0)
    );
    let log = s.sitzung();
    let stelle = |anfang: &str| {
        log.iter()
            .position(|z| z.starts_with(anfang))
            .unwrap_or_else(|| panic!("{anfang}: {log:#?}"))
    };
    let folge = [
        "freigaben ",
        "git ",
        "objekte ",
        "hilfe ",
        "starter ",
        "warten",
        "kurz ",
        "melden lauf.git_hinweis",
    ]
    .map(stelle);
    assert!(folge.is_sorted(), "{folge:?} {log:#?}");
    assert!(log[stelle("git ")].ends_with("ordner=offen"));
    assert!(log[stelle("starter ")].contains("GIT_CONFIG_COUNT=3"));
    let zu = log.iter().position(|z| z.ends_with(" zu")).expect("helper");
    assert!(zu > stelle("melden "), "the helpers end last: {log:#?}");
    assert_eq!(log.iter().filter(|z| z.starts_with("kurz git-")).count(), 2);
}

#[test]
fn without_the_gate_no_git_call_runs() {
    let s = Attrappe::bis_zum_starter(&opencode());
    assert_eq!(
        super::super::lauf(&s, &os(&[START]), ["PATH"]),
        Ende::Agent(0)
    );
    for z in s.sitzung() {
        assert!(!z.starts_with("git ") && !z.starts_with("kurz "), "{z}");
        assert!(!z.contains("GIT_"), "{z}");
    }
}
