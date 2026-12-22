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
    /// The program file and every folder on the way to it belong to root and are not writable for group and others; the
    /// file may be a link only under the rules of [`ordner_weg_root`].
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

/// Measures point 6, second half, at the file system (by `lstat`, links followed only under the rules below): the file
/// `programm` is a regular file, belongs to root (uid 0) and is not writable for group and others; every folder from `/` to
/// its folder is a folder (no link), belongs to root and is not writable for group and others. So no other account can
/// replace the file whose cdhash the role names (decision of the orchestrator, 16.12.2026). `false` when a part cannot be
/// read (fail closed) or the path is not absolute.
///
/// `programm` itself may be a link (decision of the orchestrator, 21.12.2026; under Ubuntu 26.04 `/usr/bin/env` is one) when
/// all of this holds: (1) the link belongs to root, and its folder and every folder above it belong to root and are not
/// writable for group and others; (2) every part of the resolved way belongs to root and none is writable for group and
/// others; (3) the target is a regular file of root, not writable for group and others. [`link_ziel_root`] walks the way
/// part by part and also holds every further link of a chain to rule (1); `canonicalize` must then name the same file, and
/// that file and its folders are measured once more. Any doubt (an error, a part gone, a race, too many link stages) is
/// `false`. alt (until 21.12.2026): the file `programm` was never a link.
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
    if !ordner_root_und_zu(oben) {
        return false;
    }
    let root = |m: &std::fs::Metadata| m.uid() == 0;
    let Some(ziel) = link_ziel_root(programm, &root) else {
        return false;
    };
    if ziel.as_path() == programm {
        return true;
    }
    // a link: `canonicalize` must find the same file, measured again by `lstat` (a swap in between is a refusal)
    std::fs::canonicalize(programm).is_ok_and(|echt| {
        echt == ziel
            && echt.parent().is_some_and(ordner_root_und_zu)
            && std::fs::symlink_metadata(&echt)
                .is_ok_and(|m| m.file_type().is_file() && root(&m) && m.mode() & 0o022 == 0)
    })
}

/// The most links one way may follow; more is a refusal (fewer than the 40 of Linux and the 32 of macOS).
#[cfg(unix)]
const LINK_STUFEN: usize = 16;

/// Every folder from `/` to `ordner` (itself included) is a folder by `lstat`, belongs to root and is not writable for group
/// and others.
#[cfg(unix)]
fn ordner_root_und_zu(ordner: &std::path::Path) -> bool {
    use std::os::unix::fs::MetadataExt;
    ordner.ancestors().all(|o| {
        std::fs::symlink_metadata(o)
            .is_ok_and(|m| m.file_type().is_dir() && m.uid() == 0 && m.mode() & 0o022 == 0)
    })
}

/// Resolves `pfad` part by part, starting in its folder, which the caller has measured (absolute, no link, every folder up
/// to `/` trusted): every folder entered and the file at the end are trusted by `besitzer` and not writable for group and
/// others, every link followed is trusted by `besitzer` and lies in a folder measured before. A link target with a leading
/// `/` starts again at `/`, which is measured, too; `..` goes up within the measured way. The result is the way of the
/// target without links, `None` on any doubt: a part missing or unreadable, a folder or something else at the end, a file
/// in the middle, a target ending in `/`, more than [`LINK_STUFEN`] links. `besitzer` is `uid == 0` in [`ordner_weg_root`];
/// the tests trust their own uid.
#[cfg(unix)]
fn link_ziel_root(
    pfad: &std::path::Path,
    besitzer: &dyn Fn(&std::fs::Metadata) -> bool,
) -> Option<std::path::PathBuf> {
    use std::collections::VecDeque;
    use std::ffi::OsString;
    use std::os::unix::ffi::OsStrExt;
    use std::os::unix::fs::MetadataExt;
    use std::path::Component;
    let zu = |m: &std::fs::Metadata| besitzer(m) && m.mode() & 0o022 == 0;
    let mut weg = pfad.parent()?.to_path_buf();
    let mut rest: VecDeque<OsString> = VecDeque::from([pfad.file_name()?.to_owned()]);
    let mut stufen = 0;
    while let Some(teil) = rest.pop_front() {
        if teil.as_bytes() == b"/" {
            let m = std::fs::symlink_metadata("/").ok()?;
            if !(m.file_type().is_dir() && zu(&m)) {
                return None;
            }
            weg = std::path::PathBuf::from("/");
            continue;
        }
        if teil.as_bytes() == b".." {
            weg.pop();
            continue;
        }
        let naechster = weg.join(&teil);
        let m = std::fs::symlink_metadata(&naechster).ok()?;
        let art = m.file_type();
        if art.is_symlink() {
            stufen += 1;
            if stufen > LINK_STUFEN || !besitzer(&m) {
                return None;
            }
            let ziel = std::fs::read_link(&naechster).ok()?;
            if ziel.as_os_str().is_empty() || ziel.as_os_str().as_bytes().ends_with(b"/") {
                return None;
            }
            for k in ziel.components().rev() {
                match k {
                    Component::RootDir => rest.push_front(OsString::from("/")),
                    Component::ParentDir => rest.push_front(OsString::from("..")),
                    Component::Normal(n) => rest.push_front(n.to_owned()),
                    Component::CurDir => {}
                    Component::Prefix(_) => return None,
                }
            }
        } else if art.is_dir() && zu(&m) && !rest.is_empty() {
            weg = naechster;
        } else if art.is_file() && zu(&m) && rest.is_empty() {
            return Some(naechster);
        } else {
            return None;
        }
    }
    None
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

    /// The folders and programs of the system belong to root (`/usr/bin/env` is a regular file under macOS and older Linux
    /// systems, under Ubuntu 26.04 a root link to a root file; `/bin` is a link on some Linux systems); a folder, a missing
    /// file and a file of the own account do not pass.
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

    /// A tree of its own for the link cases: `bin/` holds the links, `lib/echt/prog` is the file; folders 0755, the file 0644.
    #[cfg(unix)]
    struct Baum(std::path::PathBuf);

    #[cfg(unix)]
    impl Baum {
        fn neu(name: &str) -> Self {
            use std::os::unix::fs::PermissionsExt;
            let t = std::env::temp_dir().join(format!("pk-rl-{}-{name}", std::process::id()));
            let _ = std::fs::remove_dir_all(&t);
            for o in ["", "bin", "lib", "lib/echt"] {
                let p = t.join(o);
                std::fs::create_dir_all(&p).expect("ordner");
                std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o755))
                    .expect("modus");
            }
            let prog = t.join("lib/echt/prog");
            std::fs::write(&prog, b"x").expect("datei");
            std::fs::set_permissions(&prog, std::fs::Permissions::from_mode(0o644)).expect("modus");
            Self(t)
        }
        fn p(&self, teil: &str) -> std::path::PathBuf {
            self.0.join(teil)
        }
        fn link(&self, name: &str, ziel: &str) -> std::path::PathBuf {
            let l = self.p("bin").join(name);
            std::os::unix::fs::symlink(ziel, &l).expect("link");
            l
        }
        fn modus(&self, teil: &str, modus: u32) {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(self.p(teil), std::fs::Permissions::from_mode(modus))
                .expect("modus");
        }
        fn ino(&self, teil: &str) -> u64 {
            use std::os::unix::fs::MetadataExt;
            std::fs::symlink_metadata(self.p(teil)).expect("ino").ino()
        }
    }

    #[cfg(unix)]
    impl Drop for Baum {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    /// The own uid stands for root, except for the part with inode `nicht` (`0`: none).
    #[cfg(unix)]
    fn eigen_ausser(nicht: u64) -> impl Fn(&std::fs::Metadata) -> bool {
        use std::os::unix::fs::MetadataExt;
        let eigen = rustix::process::geteuid().as_raw();
        move |m| m.uid() == eigen && m.ino() != nicht
    }

    /// A link into a trusted, closed way leads to its file; a chain of links, too, up to [`LINK_STUFEN`] stages.
    #[cfg(unix)]
    #[test]
    fn ein_link_auf_eine_geschlossene_datei_kommt_durch() {
        let b = Baum::neu("gut");
        let ziel = b.p("lib/echt/prog");
        let l = b.link("prog", "../lib/echt/prog");
        assert_eq!(link_ziel_root(&l, &eigen_ausser(0)), Some(ziel.clone()));
        assert_eq!(
            std::fs::canonicalize(&l).expect("echt"),
            std::fs::canonicalize(&ziel).expect("echt")
        );
        // `.` and a way down and up again
        let l = b.link("punkt", "./../lib/echt/../echt/prog");
        assert_eq!(link_ziel_root(&l, &eigen_ausser(0)), Some(ziel.clone()));
        // the file itself, without a link
        assert_eq!(link_ziel_root(&ziel, &eigen_ausser(0)), Some(ziel.clone()));
        // a chain of exactly LINK_STUFEN links passes, one more does not
        b.link("k0", "../lib/echt/prog");
        for i in 1..=LINK_STUFEN {
            b.link(&format!("k{i}"), &format!("k{}", i - 1));
        }
        let l = b.p("bin").join(format!("k{}", LINK_STUFEN - 1));
        assert_eq!(link_ziel_root(&l, &eigen_ausser(0)), Some(ziel));
        let l = b.p("bin").join(format!("k{LINK_STUFEN}"));
        assert_eq!(link_ziel_root(&l, &eigen_ausser(0)), None);
    }

    /// Each bad link is a refusal: target, folder or link of another owner, a target or folder writable for group or others,
    /// a link to a folder, through a file, into nothing, in a loop, with a trailing `/`.
    #[cfg(unix)]
    #[test]
    fn ein_schlechter_link_kommt_nie_durch() {
        let b = Baum::neu("boese");
        let l = b.link("prog", "../lib/echt/prog");
        let gut = eigen_ausser(0);
        assert!(link_ziel_root(&l, &gut).is_some());
        // the target, a folder of the resolved way, the link: not of root
        for teil in ["lib/echt/prog", "lib/echt", "lib", "bin/prog"] {
            assert_eq!(
                link_ziel_root(&l, &eigen_ausser(b.ino(teil))),
                None,
                "{teil}"
            );
        }
        // a further link of the chain: not of root
        let k = b.link("kette", "prog");
        assert!(link_ziel_root(&k, &gut).is_some());
        assert_eq!(link_ziel_root(&k, &eigen_ausser(b.ino("bin/prog"))), None);
        // writable for group or others
        for (teil, modus, zurueck) in [
            ("lib/echt/prog", 0o664, 0o644),
            ("lib/echt/prog", 0o646, 0o644),
            ("lib/echt", 0o775, 0o755),
            ("lib", 0o757, 0o755),
        ] {
            b.modus(teil, modus);
            assert_eq!(link_ziel_root(&l, &gut), None, "{teil} {modus:o}");
            b.modus(teil, zurueck);
        }
        assert!(link_ziel_root(&l, &gut).is_some());
        // a folder, a file in the middle, nothing, a loop, a trailing `/`
        for (name, ziel) in [
            ("ordner", "../lib/echt"),
            ("mitte", "../lib/echt/prog/x"),
            ("leer", "fehlt"),
            ("leer2", "leer"),
            ("schleife", "schleife2"),
            ("schleife2", "schleife"),
            ("strich", "../lib/echt/prog/"),
        ] {
            let l = b.link(name, ziel);
            assert_eq!(link_ziel_root(&l, &gut), None, "{name}");
        }
    }

    /// The link of the own account in a folder of the own account never passes the full check.
    #[cfg(unix)]
    #[test]
    fn ein_eigener_link_kommt_nie_durch() {
        if rustix::process::geteuid().as_raw() == 0 {
            return;
        }
        let b = Baum::neu("eigen");
        assert!(!ordner_weg_root(&b.link("env", "/usr/bin/env")));
        assert!(!ordner_weg_root(&b.link("prog", "../lib/echt/prog")));
    }

    /// The system has root links to root files (under Ubuntu 26.04 `/usr/bin/env`, under macOS for example
    /// `/usr/bin/qlmanage`); at least one of them passes, a root link to a folder does not.
    #[cfg(unix)]
    #[test]
    fn ein_link_des_systems_kommt_durch() {
        use std::os::unix::fs::MetadataExt;
        let mut gefunden = 0;
        for o in ["/usr/bin", "/usr/sbin"] {
            let Ok(liste) = std::fs::read_dir(o) else {
                continue;
            };
            for e in liste.flatten() {
                let p = e.path();
                let Ok(m) = std::fs::symlink_metadata(&p) else {
                    continue;
                };
                if m.file_type().is_symlink() && m.uid() == 0 && ordner_weg_root(&p) {
                    gefunden += 1;
                }
            }
        }
        assert!(gefunden > 0, "no root link of the system passed");
        // under macOS `/etc` is a root link to a folder; elsewhere a folder: neither passes
        assert!(!ordner_weg_root(std::path::Path::new("/etc")));
    }

    /// The owner check with the real root rule. Needs root, because only root makes parts of uid 0 and of another uid; a
    /// case of the contract (`rust/spec/peerkanal/README.md`, Nachtrag 21.12.2026).
    #[cfg(unix)]
    #[test]
    #[ignore = "needs root: chown of target, folder and link to uid 65534"]
    fn der_besitzer_root_mit_root_gemessen() {
        assert_eq!(rustix::process::geteuid().as_raw(), 0, "run as root");
        let root = |m: &std::fs::Metadata| std::os::unix::fs::MetadataExt::uid(m) == 0;
        let b = Baum::neu("root");
        let l = b.link("prog", "../lib/echt/prog");
        assert_eq!(link_ziel_root(&l, &root), Some(b.p("lib/echt/prog")));
        for teil in ["lib/echt/prog", "lib/echt", "bin/prog"] {
            std::os::unix::fs::lchown(b.p(teil), Some(65534), None).expect("chown");
            assert_eq!(link_ziel_root(&l, &root), None, "{teil}");
            std::os::unix::fs::lchown(b.p(teil), Some(0), None).expect("chown");
        }
        assert!(link_ziel_root(&l, &root).is_some());
    }
}
