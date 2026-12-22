//! The Linux part of the cell: the file system by `lstat`, `read_dir` and `open`, the kernel part by the crate
//! `landlock` (decision E1, 10.12.2026). This file holds no `unsafe`; the crate wraps the three system calls.

use std::ffi::OsString;
use std::fs::Metadata;
use std::io;
use std::os::unix::fs::MetadataExt;
use std::path::Path;

use landlock::{
    ABI, AccessFs, BitFlags, CompatLevel, Compatible, LandlockStatus, PathBeneath, Ruleset,
    RulesetAttr, RulesetCreated, RulesetCreatedAttr, RulesetStatus, Scope,
};
use rustix::fs::{Mode, OFlags};

use super::{
    Art, BEHANDELT, DATEI_RECHTE, Dateisystem, Kennung, Landlock, Probe, Recht, Regel,
    ZELLE_VERBOTEN, ZelleFehler, echte_shell, liste_lesen,
};

/// The steps of [`super::hauptprogramm`]; returns only with a fault.
pub(super) fn starten() -> ZelleFehler {
    use std::os::unix::process::CommandExt;

    // the place the cell is laid over, never the first argument, which the caller chooses
    let Ok(exe) = std::fs::read_link("/proc/self/exe") else {
        return ZelleFehler::ShellUnbekannt;
    };
    let shell = match echte_shell(&exe) {
        Ok(s) => s,
        Err(f) => return f,
    };
    let Ok(datei) = std::fs::File::open(ZELLE_VERBOTEN) else {
        return ZelleFehler::ListeUngueltig;
    };
    let liste = match liste_lesen(datei) {
        Ok(l) => l,
        Err(f) => return f,
    };
    // the delivery build always lays the domain; the test build has the exception for its stand-in harnesses
    #[cfg(not(feature = "pruefbau"))]
    let ergebnis = super::anwenden(&liste, &mut Echt, &mut Kern);
    #[cfg(feature = "pruefbau")]
    let ergebnis = {
        // the first argument: the script when the kernel starts a script with this shell; never for `git`
        let skript = std::env::args_os()
            .nth(1)
            .map(std::path::PathBuf::from)
            .filter(|_| !exe.to_str().is_some_and(super::ist_git));
        let namen: Vec<OsString> = std::env::vars_os().map(|(n, _)| n).collect();
        super::anwenden_mit(&liste, skript.as_deref(), &namen, &mut Echt, &mut Kern)
    };
    if let Err(f) = ergebnis {
        return f;
    }
    let mut argumente = std::env::args_os();
    let null = argumente
        .next()
        .unwrap_or_else(|| shell.clone().into_os_string());
    let mut befehl = std::process::Command::new(&shell);
    // before the exec, so the shell never reads them (an `env -u` in the command would come too late)
    let alle: Vec<OsString> = std::env::vars_os().map(|(n, _)| n).collect();
    for name in super::ohne_start_variablen(&alle) {
        befehl.env_remove(name);
    }
    let _ = befehl.arg0(null).args(argumente).exec();
    ZelleFehler::ShellFehlt
}

/// The kind of an entry without following a link.
fn art(typ: std::fs::FileType) -> Art {
    if typ.is_symlink() {
        Art::Verweis
    } else if typ.is_dir() {
        Art::Ordner
    } else {
        Art::Datei
    }
}

fn kennung(m: &Metadata) -> Kennung {
    (m.dev(), m.ino())
}

/// The file system of the process.
#[derive(Debug, Default)]
pub struct Echt;

impl Dateisystem for Echt {
    fn auflisten(&mut self, ordner: &Path) -> io::Result<Vec<(OsString, Art)>> {
        let mut eintraege = Vec::new();
        for eintrag in std::fs::read_dir(ordner)? {
            let eintrag = eintrag?;
            eintraege.push((eintrag.file_name(), art(eintrag.file_type()?)));
        }
        Ok(eintraege)
    }

    fn eintrag(&mut self, pfad: &Path) -> Option<(Art, Kennung)> {
        let m = std::fs::symlink_metadata(pfad).ok()?;
        Some((art(m.file_type()), kennung(&m)))
    }

    fn probe(&mut self, datei: &Path) -> Probe {
        // without blocking: the probe may be a pipe
        // `union`, not `|`: the flags are distinct bits, so `^` would give the same and no case could tell them apart
        let flags = OFlags::RDONLY
            .union(OFlags::NOFOLLOW)
            .union(OFlags::CLOEXEC)
            .union(OFlags::NONBLOCK);
        match rustix::fs::open(datei, flags, Mode::empty()) {
            Ok(_) => Probe::Offen,
            Err(rustix::io::Errno::ACCESS) => match std::fs::symlink_metadata(datei) {
                Ok(m) if m.file_type().is_file() && m.mode() & 0o004 != 0 => Probe::Verweigert,
                _ => Probe::Anders,
            },
            Err(_) => Probe::Anders,
        }
    }

    fn aufloesen(&mut self, pfad: &Path) -> Option<std::path::PathBuf> {
        std::fs::canonicalize(pfad).ok()
    }
}

/// The rights of the crate for `rechte`.
fn zugriff(rechte: &[Recht]) -> BitFlags<AccessFs> {
    let mut z = BitFlags::empty();
    for r in rechte {
        z |= match r {
            Recht::Lesen => AccessFs::ReadFile,
            Recht::Auflisten => AccessFs::ReadDir,
            Recht::Ausfuehren => AccessFs::Execute,
            Recht::Verschieben => AccessFs::Refer,
        };
    }
    z
}

/// The kernel part by the crate `landlock`, as a hard requirement: a kernel without one of the rights of [`BEHANDELT`]
/// (Landlock ABI 2 for `REFER`) gives [`ZelleFehler::LandlockFehlt`], never a weaker domain.
#[derive(Debug, Default)]
pub struct Kern;

impl Landlock for Kern {
    /// `None` only after a rule the kernel refused.
    type Satz = Option<RulesetCreated>;

    fn anlegen(&mut self) -> Result<Self::Satz, ZelleFehler> {
        let satz = Ruleset::default()
            .set_compatibility(CompatLevel::HardRequirement)
            .handle_access(zugriff(&BEHANDELT))
            // signals and abstract unix sockets to processes outside the domain (the harness), from ABI 6; below it the
            // domain stays as before, the rights of the file system remain a hard requirement
            .and_then(|r| {
                r.set_compatibility(CompatLevel::BestEffort)
                    .scope(Scope::AbstractUnixSocket | Scope::Signal)
            })
            .and_then(Ruleset::create)
            .map_err(|_| ZelleFehler::LandlockFehlt)?;
        Ok(Some(satz))
    }

    fn regel(
        &mut self,
        satz: &mut Self::Satz,
        regel: &Regel,
    ) -> Result<Option<Kennung>, ZelleFehler> {
        // `union` as in [`Echt::probe`]
        let flags = OFlags::PATH.union(OFlags::NOFOLLOW).union(OFlags::CLOEXEC);
        let Ok(fd) = rustix::fs::open(&regel.pfad, flags, Mode::empty()) else {
            return Ok(None);
        };
        let datei = std::fs::File::from(fd);
        let Ok(m) = datei.metadata() else {
            return Ok(None);
        };
        let rechte = match art(m.file_type()) {
            Art::Verweis => return Ok(None),
            Art::Ordner => zugriff(&regel.rechte),
            // the plan gives a file only these already; a folder of the plan that is a file by now keeps only them too
            Art::Datei => zugriff(
                &regel
                    .rechte
                    .iter()
                    .copied()
                    .filter(|r| DATEI_RECHTE.contains(r))
                    .collect::<Vec<_>>(),
            ),
        };
        if rechte.is_empty() {
            return Ok(None);
        }
        let offen = satz.take().ok_or(ZelleFehler::LandlockAbgelehnt("rule"))?;
        let weiter = offen
            .add_rule(PathBeneath::new(datei, rechte))
            .map_err(|_| ZelleFehler::LandlockAbgelehnt("rule"))?;
        *satz = Some(weiter);
        Ok(Some(kennung(&m)))
    }

    fn einschraenken(&mut self, satz: Self::Satz) -> Result<(), ZelleFehler> {
        let satz = satz.ok_or(ZelleFehler::LandlockAbgelehnt("restrict"))?;
        let status = satz
            .restrict_self()
            .map_err(|_| ZelleFehler::LandlockAbgelehnt("restrict"))?;
        if !vollstaendig(&status.ruleset, status.landlock) {
            return Err(ZelleFehler::LandlockFehlt);
        }
        Ok(())
    }
}

/// `true` when the domain holds as the cell asks: fully, or partly only because the kernel is below ABI 6 and so knows no
/// scopes (the only part asked with `BestEffort`).
fn vollstaendig(ruleset: &RulesetStatus, landlock: LandlockStatus) -> bool {
    match ruleset {
        RulesetStatus::FullyEnforced => true,
        RulesetStatus::PartiallyEnforced => matches!(
            landlock,
            LandlockStatus::Available { effective_abi, .. } if effective_abi < ABI::V6
        ),
        RulesetStatus::NotEnforced => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn da(abi: ABI) -> LandlockStatus {
        LandlockStatus::Available {
            effective_abi: abi,
            kernel_abi: None,
        }
    }

    #[test]
    fn a_partial_domain_holds_only_below_abi_6() {
        assert!(vollstaendig(&RulesetStatus::FullyEnforced, da(ABI::V6)));
        assert!(vollstaendig(&RulesetStatus::FullyEnforced, da(ABI::V2)));
        assert!(vollstaendig(&RulesetStatus::PartiallyEnforced, da(ABI::V5)));
        assert!(vollstaendig(&RulesetStatus::PartiallyEnforced, da(ABI::V2)));
        assert!(!vollstaendig(
            &RulesetStatus::PartiallyEnforced,
            da(ABI::V6)
        ));
        assert!(!vollstaendig(
            &RulesetStatus::PartiallyEnforced,
            da(ABI::V10)
        ));
        assert!(!vollstaendig(
            &RulesetStatus::PartiallyEnforced,
            LandlockStatus::NotImplemented
        ));
        assert!(!vollstaendig(&RulesetStatus::NotEnforced, da(ABI::V5)));
    }
}
