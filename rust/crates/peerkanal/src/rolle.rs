//! The check of a role program under macOS (contract `rust/spec/macos-einschluss/fassung-2/README.md`, section 5.3, option A;
//! decision of the orchestrator, 16.12.2026, E2): a pure core over measured values, without any system call.
//!
//! The library itself never decides a role (principle 8 of `peerkanal`). A caller (the holder, the model way) measures the
//! peer at its audit token, fills a [`Rollenmessung`] and calls [`pruefen`] in its hook. The reasons `rolle.*` are reasons
//! of the check; the caller maps them onto its own code (for example `aufrufer:<kennung>`). No new code goes to the harness.
//!
//! SECURITY, fail closed: every value that is missing counts as a refusal, never as a pass. A missing status or cdhash is
//! `rolle.unmessbar`, a missing sandbox flag is `rolle.sandbox`, a missing program path or folder check is
//! `rolle.ort_fremd`. The order of the seven points is fixed; the first failing point is the reason (case
//! `rolle-reihenfolge`).

use std::collections::BTreeMap;

/// `CS_VALID`: the dynamic status says the running code is valid.
pub const CS_VALID: u32 = 0x1;
/// `CS_GET_TASK_ALLOW`: the code may be debugged (entitlement `get-task-allow`).
pub const CS_GET_TASK_ALLOW: u32 = 0x4;
/// `CS_RUNTIME`: the code runs with the hardened runtime.
pub const CS_RUNTIME: u32 = 0x10000;
/// `CS_DEBUGGED`: a debugger is or was attached to the process (root can do that despite the runtime). The `CS_*` values
/// follow xnu `osfmk/kern/cs_blobs.h`; the SDK has no header for them.
pub const CS_DEBUGGED: u32 = 0x1000_0000;

/// The reasons of the check, in the order of section 5.3.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Rollengrund {
    /// Point 1: the signature could not be measured (no status or no cdhash).
    Unmessbar,
    /// Point 2: `CS_VALID` is missing in the dynamic status.
    Ungueltig,
    /// Point 3: `CS_RUNTIME` is missing (measured I1: without it a process of the person loads foreign code).
    OhneRuntime,
    /// Point 4: `CS_GET_TASK_ALLOW` or `CS_DEBUGGED` is set (decision of the orchestrator, 16.12.2026: a debugged process is
    /// refused like a debuggable one).
    Debugbar,
    /// Point 5: the program runs under Seatbelt, or the flag is unknown.
    Sandbox,
    /// Point 6: the program path is not under the program folder, or a folder on the way is not root's and closed.
    OrtFremd,
    /// Point 7: the cdhash is not in the list of the role.
    CdhashFremd,
}

impl Rollengrund {
    /// The reason as text, `rolle.<name>`.
    #[must_use]
    pub fn als_str(self) -> &'static str {
        match self {
            Self::Unmessbar => "rolle.unmessbar",
            Self::Ungueltig => "rolle.ungueltig",
            Self::OhneRuntime => "rolle.ohne_runtime",
            Self::Debugbar => "rolle.debugbar",
            Self::Sandbox => "rolle.sandbox",
            Self::OrtFremd => "rolle.ort_fremd",
            Self::CdhashFremd => "rolle.cdhash_fremd",
        }
    }
}

/// The measured values of one peer. `None` is "not measured"; it never passes.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Rollenmessung {
    /// The dynamic status of the running code (`SecCodeCopySigningInformation` with `kSecCSDynamicInformation`).
    pub status: Option<u32>,
    /// The cdhash from [`crate::Signatur::cdhash`], 40 small hex characters: the running code, because the measurement
    /// checks it with `SecCodeCheckValidity` and the requirement on this cdhash.
    pub cdhash: Option<String>,
    /// The sandbox flag of the process.
    pub sandbox: Option<bool>,
    /// The program path from `proc_pidpath_audittoken`.
    pub programm: Option<String>,
    /// The program file and every folder on the way to it belong to root and are not writable for group and others, none
    /// is a link ([`ordner_weg_root`]).
    pub ordner_root: Option<bool>,
}

impl Rollenmessung {
    /// The measurement of a role from the peer of the second stage: `status` from the signature (`CS_VALID`, `CS_RUNTIME`
    /// and `CS_GET_TASK_ALLOW` as in the dynamic status), `cdhash`, `sandbox` and `programm`; `ordner_root` is the folder check
    /// of the caller ([`ordner_weg_root`]). A peer without a signature gives no status and no cdhash, so [`pruefen`] refuses it
    /// with `rolle.unmessbar`: `None` never passes.
    #[must_use]
    pub fn aus_peer(peer: &crate::Peer, ordner_root: Option<bool>) -> Self {
        let s = peer.signatur.as_ref();
        Self {
            status: s.map(|s| {
                let bit = |ja: bool, b: u32| if ja { b } else { 0 };
                bit(s.gueltig, CS_VALID)
                    | bit(s.runtime, CS_RUNTIME)
                    | bit(s.debugbar, CS_GET_TASK_ALLOW)
            }),
            cdhash: s.map(|s| s.cdhash.clone()),
            sandbox: peer.sandbox,
            programm: peer.programm.clone(),
            ordner_root,
        }
    }
}

/// The cdhash list of the installation: role name to the cdhashes of its programs.
pub type Rollenliste = BTreeMap<String, Vec<String>>;

/// Checks a role program after section 5.3, points 1 to 7 in this order.
///
/// # Errors
/// The first failing point as [`Rollengrund`].
pub fn pruefen(
    rolle: &str,
    m: &Rollenmessung,
    programmordner: &str,
    liste: &Rollenliste,
) -> Result<(), Rollengrund> {
    // 1: the signature is measurable
    let (Some(status), Some(cdhash)) = (m.status, m.cdhash.as_deref()) else {
        return Err(Rollengrund::Unmessbar);
    };
    if !cdhash_form(cdhash) {
        return Err(Rollengrund::Unmessbar);
    }
    // 2 to 4: the dynamic status
    if status & CS_VALID == 0 {
        return Err(Rollengrund::Ungueltig);
    }
    if status & CS_RUNTIME == 0 {
        return Err(Rollengrund::OhneRuntime);
    }
    if status & (CS_GET_TASK_ALLOW | CS_DEBUGGED) != 0 {
        return Err(Rollengrund::Debugbar);
    }
    // 5: never under Seatbelt; an unknown flag is no "no"
    if m.sandbox != Some(false) {
        return Err(Rollengrund::Sandbox);
    }
    // 6: under the program folder, every folder on the way root's and closed
    let unter = m
        .programm
        .as_deref()
        .is_some_and(|p| unter_ordner(p, programmordner));
    if !unter || m.ordner_root != Some(true) {
        return Err(Rollengrund::OrtFremd);
    }
    // 7: the cdhash is in the list of this role, not of another one
    if !liste
        .get(rolle)
        .is_some_and(|l| l.iter().any(|c| c == cdhash))
    {
        return Err(Rollengrund::CdhashFremd);
    }
    Ok(())
}

/// 40 small hex characters.
fn cdhash_form(c: &str) -> bool {
    c.len() == 40
        && c.bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

/// The path lies below the folder: it begins with the folder and a `/`, the rest is not empty, and neither has an empty, `.`
/// or `..` component. A folder that is only the beginning of a name (`bin2` for `bin`) does not count.
fn unter_ordner(pfad: &str, ordner: &str) -> bool {
    let sauber = |p: &str| {
        p.starts_with('/')
            && p.len() > 1
            && !p.ends_with('/')
            && p[1..]
                .split('/')
                .all(|t| !t.is_empty() && t != "." && t != "..")
    };
    if !sauber(pfad) || !sauber(ordner) {
        return false;
    }
    pfad.strip_prefix(ordner)
        .and_then(|r| r.strip_prefix('/'))
        .is_some_and(|r| !r.is_empty())
}

/// Measures point 6, second half, at the file system (by `lstat`, no link followed): the file `programm` itself is a
/// regular file, belongs to root (uid 0) and is not writable for group and others; every folder from `/` to its folder is a
/// folder, belongs to root and is not writable for group and others. So no other account can replace the file whose cdhash
/// the role names (decision of the orchestrator, 16.12.2026). `false` when a part cannot be read (fail closed) or the path
/// is not absolute.
#[cfg(unix)]
#[must_use]
pub fn ordner_weg_root(programm: &std::path::Path) -> bool {
    use std::os::unix::fs::MetadataExt;
    if !programm.is_absolute() {
        return false;
    }
    let Some(oben) = programm.parent() else {
        return false;
    };
    let root_und_zu = |m: &std::fs::Metadata| m.uid() == 0 && m.mode() & 0o022 == 0;
    let datei = std::fs::symlink_metadata(programm)
        .is_ok_and(|m| m.file_type().is_file() && root_und_zu(&m));
    datei
        && oben.ancestors().all(|o| {
            std::fs::symlink_metadata(o).is_ok_and(|m| m.file_type().is_dir() && root_und_zu(&m))
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    const PO: &str = "/Library/Application Support/Werkbank/bin";
    const CD_MW: &str = "2e2e069132de6aaf42e0cea02ae6e5a84f05e15b";
    /// The status of the cases (`rolle-erlaubt`: 570495761): valid, hardened runtime, no `get-task-allow`.
    const STATUS_RT: u32 = 0x2201_1311;

    fn liste() -> Rollenliste {
        let mut l = Rollenliste::new();
        l.insert("modellweg".to_owned(), vec![CD_MW.to_owned()]);
        l
    }

    fn gut() -> Rollenmessung {
        Rollenmessung {
            status: Some(STATUS_RT),
            cdhash: Some(CD_MW.to_owned()),
            sandbox: Some(false),
            programm: Some(format!("{PO}/wb-modellweg")),
            ordner_root: Some(true),
        }
    }

    #[test]
    fn ein_gutes_rollenprogramm_kommt_durch() {
        assert_eq!(pruefen("modellweg", &gut(), PO, &liste()), Ok(()));
    }

    /// Each missing value is a refusal with the reason of its point, never a pass.
    #[test]
    fn jeder_fehlende_wert_lehnt_ab() {
        let fall = |f: &dyn Fn(&mut Rollenmessung)| {
            let mut m = gut();
            f(&mut m);
            pruefen("modellweg", &m, PO, &liste()).err()
        };
        assert_eq!(fall(&|m| m.status = None), Some(Rollengrund::Unmessbar));
        assert_eq!(fall(&|m| m.cdhash = None), Some(Rollengrund::Unmessbar));
        assert_eq!(fall(&|m| m.sandbox = None), Some(Rollengrund::Sandbox));
        assert_eq!(fall(&|m| m.programm = None), Some(Rollengrund::OrtFremd));
        assert_eq!(fall(&|m| m.ordner_root = None), Some(Rollengrund::OrtFremd));
        // a cdhash in another form is no measurement
        assert_eq!(
            fall(&|m| m.cdhash = Some(CD_MW.to_uppercase())),
            Some(Rollengrund::Unmessbar)
        );
        assert_eq!(
            fall(&|m| m.cdhash = Some(CD_MW[..39].to_owned())),
            Some(Rollengrund::Unmessbar)
        );
        // a debugged process (CS_DEBUGGED) is refused like a debuggable one
        assert_eq!(
            fall(&|m| m.status = Some(STATUS_RT | CS_DEBUGGED)),
            Some(Rollengrund::Debugbar)
        );
        // an unknown role has no list
        assert_eq!(
            pruefen("halter", &gut(), PO, &liste()),
            Err(Rollengrund::CdhashFremd)
        );
    }

    /// `None` never passes (decision of the orchestrator, 16.12.2026): a peer of macOS whose second stage measured nothing
    /// (case `rolle-unmessbar`) is refused, each missing field of an otherwise good peer is refused, and only the fully
    /// measured peer passes.
    #[test]
    fn ein_peer_ohne_messung_kommt_nie_durch() {
        use crate::{Peer, Signatur, System};
        let pr = |p: &Peer, o| pruefen("modellweg", &Rollenmessung::aus_peer(p, o), PO, &liste());
        let leer = Peer::leer(System::Macos);
        assert_eq!(pr(&leer, Some(true)), Err(Rollengrund::Unmessbar));
        let mut gut = Peer::leer(System::Macos);
        gut.signatur = Some(Signatur {
            kennung: "wb-modellweg".to_owned(),
            team_id: None,
            gueltig: true,
            cdhash: CD_MW.to_owned(),
            runtime: true,
            debugbar: false,
        });
        gut.sandbox = Some(false);
        gut.programm = Some(format!("{PO}/wb-modellweg"));
        assert_eq!(pr(&gut, Some(true)), Ok(()));
        assert_eq!(pr(&gut, None), Err(Rollengrund::OrtFremd));
        let ohne = |f: &dyn Fn(&mut Peer)| {
            let mut p = gut.clone();
            f(&mut p);
            pr(&p, Some(true)).err()
        };
        assert_eq!(ohne(&|p| p.signatur = None), Some(Rollengrund::Unmessbar));
        assert_eq!(ohne(&|p| p.sandbox = None), Some(Rollengrund::Sandbox));
        assert_eq!(ohne(&|p| p.programm = None), Some(Rollengrund::OrtFremd));
    }

    #[test]
    fn der_pfad_liegt_wirklich_unter_dem_ordner() {
        assert!(unter_ordner(&format!("{PO}/wb-modellweg"), PO));
        assert!(unter_ordner(&format!("{PO}/unter/wb"), PO));
        for p in [
            format!("{PO}2/wb-modellweg"),
            format!("{PO}/../wb-modellweg"),
            format!("{PO}/./wb-modellweg"),
            format!("{PO}//wb-modellweg"),
            format!("{PO}/"),
            PO.to_owned(),
            "wb-modellweg".to_owned(),
        ] {
            assert!(!unter_ordner(&p, PO), "{p}");
        }
        assert!(!unter_ordner("/a/b", "/a/"));
        assert!(!unter_ordner("/a/b", "/"));
    }

    #[test]
    fn die_gruende_haben_ihren_text() {
        assert_eq!(Rollengrund::Unmessbar.als_str(), "rolle.unmessbar");
        assert_eq!(Rollengrund::CdhashFremd.als_str(), "rolle.cdhash_fremd");
    }

    /// The folders and programs of the system belong to root (`/usr/bin/env` is a regular file under Linux and macOS, `/bin`
    /// is a link on some Linux systems); a folder, a missing file and a link do not pass.
    #[cfg(unix)]
    #[test]
    fn der_weg_zum_programm_gehoert_root() {
        use std::path::Path;
        assert!(ordner_weg_root(Path::new("/usr/bin/env")));
        assert!(!ordner_weg_root(Path::new("env")));
        // the folder itself is no program file
        assert!(!ordner_weg_root(Path::new("/usr/bin")));
        assert!(!ordner_weg_root(Path::new("/usr/bin/gibt-es-nicht-pk")));
        if rustix::process::geteuid().as_raw() != 0 {
            let eigen = std::env::temp_dir().join("pk-rolle-weg").join("wb");
            assert!(!ordner_weg_root(&eigen));
            // the test program belongs to the own uid: it does not pass
            let exe = std::env::current_exe().expect("exe");
            assert!(!ordner_weg_root(&exe));
        }
    }
}
