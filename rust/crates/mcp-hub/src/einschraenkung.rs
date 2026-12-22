//! The hub restricts itself right after reading its start file (contract `mcp-hub`, section 9, addendum of 19.12.2026): a
//! Landlock domain over the file system, as a hard requirement. The hub runs as the person and reads foreign answers of the
//! gateway; with the domain it cannot read the files of the person, above all the folder and the keys of the decision point
//! (contract 6, section 21). Landlock also keeps it from tracing any process outside its domain.
//!
//! Allowed: reading (and executing) below [`LESEN`], everything below the own folder `stand`. Everything else of the file
//! system is closed. A kernel without Landlock ABI 2 ends the hub with `hub.einschraenkung_fehlt`, never a weaker domain.
//! Not covered: `connect` to a Unix socket by path, `stat`, and descriptors open before the call (stdio, the start file is
//! already closed).

use std::path::Path;

use landlock::{
    ABI, Access, AccessFs, CompatLevel, Compatible, PathBeneath, PathFd, Ruleset, RulesetAttr,
    RulesetCreatedAttr, RulesetStatus,
};

/// The fixed code of a missing or refused domain.
pub const FEHLT: &str = "hub.einschraenkung_fehlt";

/// The folders the hub may read below: programs and libraries, the system configuration, the process file system (the
/// check of a peer) and devices. A folder that does not exist is left out.
pub const LESEN: [&str; 4] = ["/usr", "/etc", "/proc", "/dev"];

/// Restricts the calling thread and every later thread of the process to the rules above (Landlock applies to the thread
/// and its descendants; the hub calls it before it starts a thread).
///
/// # Errors
/// [`FEHLT`] if the kernel lacks Landlock ABI 2, a rule is refused, `stand` cannot be opened, or the domain is not fully
/// enforced.
pub fn einschraenken(stand: &Path) -> Result<(), &'static str> {
    let abi = ABI::V2;
    let mut satz = Ruleset::default()
        .set_compatibility(CompatLevel::HardRequirement)
        .handle_access(AccessFs::from_all(abi))
        .and_then(Ruleset::create)
        .map_err(|_| FEHLT)?;
    for ordner in LESEN {
        if let Ok(fd) = PathFd::new(ordner) {
            satz = satz
                .add_rule(PathBeneath::new(fd, AccessFs::from_read(abi)))
                .map_err(|_| FEHLT)?;
        }
    }
    let fd = PathFd::new(stand).map_err(|_| FEHLT)?;
    satz = satz
        .add_rule(PathBeneath::new(fd, AccessFs::from_all(abi)))
        .map_err(|_| FEHLT)?;
    let status = satz.restrict_self().map_err(|_| FEHLT)?;
    if status.ruleset != RulesetStatus::FullyEnforced {
        return Err(FEHLT);
    }
    Ok(())
}
