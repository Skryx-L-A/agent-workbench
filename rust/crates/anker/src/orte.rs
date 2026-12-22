//! Fixed places and fixed programs of each system (sections 3.3 to 3.5 and 4). Nothing here comes from the home folder,
//! from the environment or from an argument: these are constants of the source.

/// The three systems of the anchor.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum System {
    /// Linux.
    Linux,
    /// Windows.
    Windows,
    /// macOS.
    Macos,
}

impl System {
    /// The system named `text` in the root file (`linux`, `windows`, `macos`).
    #[must_use]
    pub fn aus_text(text: &str) -> Option<System> {
        match text {
            "linux" => Some(System::Linux),
            "windows" => Some(System::Windows),
            "macos" => Some(System::Macos),
            _ => None,
        }
    }

    /// The name of the system in the root file and in the build slip.
    #[must_use]
    pub fn text(self) -> &'static str {
        match self {
            System::Linux => "linux",
            System::Windows => "windows",
            System::Macos => "macos",
        }
    }
}

/// The root file (section 3.1): exactly one fixed place per system.
#[must_use]
pub fn stamm(s: System) -> &'static str {
    match s {
        System::Linux => "/etc/werkbank/anker/stamm.json",
        System::Windows => "%ProgramData%\\agent-workbench\\anker\\stamm.json",
        System::Macos => "/Library/Werkbank/anker/stamm.json",
    }
}

/// The key store of the anchor service (rule R-DIENST).
#[must_use]
pub fn schluessel(s: System) -> &'static str {
    match s {
        System::Linux => "/var/lib/werkbank-anker/geheim",
        System::Windows => "%ProgramData%\\agent-workbench\\anker\\geheim",
        System::Macos => "/Library/Werkbank/anker-geheim",
    }
}

/// The state of the anchor service (rule R-DIENST): the file `dienst.json` and the copies of the packages in `pakete/`.
#[must_use]
pub fn zustand(s: System) -> &'static str {
    match s {
        System::Linux => "/var/lib/werkbank-anker/zustand",
        System::Windows => "%ProgramData%\\agent-workbench\\anker\\zustand",
        System::Macos => "/Library/Werkbank/anker-zustand/zustand",
    }
}

/// The chain of the anchor service (source `anker`), readable for every account.
#[must_use]
pub fn protokoll(s: System) -> &'static str {
    match s {
        System::Linux => "/var/lib/werkbank-anker/protokoll",
        System::Windows => "%ProgramData%\\agent-workbench\\anker\\protokoll",
        System::Macos => "/Library/Werkbank/anker-zustand/protokoll",
    }
}

/// The inbox: packages the orchestrator puts there for `kern.bestaetigen`.
#[must_use]
pub fn eingang(s: System) -> &'static str {
    match s {
        System::Linux => "/var/lib/werkbank-anker/eingang",
        System::Windows => "%ProgramData%\\agent-workbench\\anker\\eingang",
        System::Macos => "/Library/Werkbank/anker-zustand/eingang",
    }
}

/// The folder `ausrollen/`: at most one slip ([`SCHEIN`]) with its package ([`PAKET`]). The unit of the rollout watches
/// it; the report of the rollout lies in [`rueckmeldung`].
#[must_use]
pub fn ausrollen(s: System) -> &'static str {
    match s {
        System::Linux => "/var/lib/werkbank-anker/ausrollen",
        System::Windows => "%ProgramData%\\agent-workbench\\anker\\ausrollen",
        System::Macos => "/Library/Werkbank/anker-zustand/ausrollen",
    }
}

/// The folder of the report of the rollout ([`STAND`], section 8.4): root 0755, beside `ausrollen/` and never in the
/// folder the unit of the rollout watches, so a report does not start a second run.
#[must_use]
pub fn rueckmeldung(s: System) -> &'static str {
    match s {
        System::Linux => "/var/lib/werkbank-anker/rueckmeldung",
        System::Windows => "%ProgramData%\\agent-workbench\\anker\\rueckmeldung",
        System::Macos => "/Library/Werkbank/anker-zustand/rueckmeldung",
    }
}

/// The endpoint of the anchor service (a Unix socket; under Windows the pipe).
#[must_use]
pub fn endpunkt(s: System) -> &'static str {
    match s {
        System::Linux => "/run/werkbank-anker/anker.sock",
        System::Windows => "\\\\.\\pipe\\wb-anker",
        System::Macos => "/var/run/werkbank-anker/anker.sock",
    }
}

/// The own folder of the rollout: its state ([`AUSROLLER_ZUSTAND`]) and the copies of the packages (root 0700).
#[must_use]
pub fn ausroller(s: System) -> &'static str {
    match s {
        System::Linux => "/var/lib/werkbank-ausrollen",
        System::Windows => "%ProgramData%\\agent-workbench\\ausrollen",
        System::Macos => "/Library/Werkbank/ausrollen",
    }
}

/// The key file in the key store: `{"kid", "seed"}`, the seed of the Ed25519 key, Base64 with padding.
pub const SCHLUESSEL_DATEI: &str = "schluessel.json";
/// The state file of the service in [`zustand`].
pub const DIENST_ZUSTAND: &str = "dienst.json";
/// The state file of the rollout in [`ausroller`].
pub const AUSROLLER_ZUSTAND: &str = "zustand.json";
/// The slip in [`ausrollen`].
pub const SCHEIN: &str = "schein.json";
/// The package of the slip in [`ausrollen`].
pub const PAKET: &str = "paket";
/// The report of the rollout in [`rueckmeldung`], owned by root.
pub const STAND: &str = "stand.json";
/// The folder of the chain `ausrollen` in [`rueckmeldung`] (root 0755, files 0644): the service reads the running
/// version from it (R1, section 8.6).
pub const AUSROLLEN_KETTE: &str = "protokoll";

/// The core folder of the system (section 9.4): the program of a hook lies below it. Under Windows the platform puts
/// the folder of the MSI in place of `<Installationsordner>`.
#[must_use]
pub fn kernordner(s: System) -> &'static str {
    match s {
        System::Linux => "/usr/lib/werkbank/",
        System::Windows => "<Installationsordner>\\",
        System::Macos => "/Library/Werkbank/bin/",
    }
}

/// The installer of the system, with its fixed absolute path (section 4, point 1). Under Windows the platform puts the
/// value of `SystemRoot` from the registry in place of `%SystemRoot%`, never one from the environment.
#[must_use]
pub fn installer(s: System) -> &'static str {
    match s {
        System::Linux => "/usr/bin/dpkg",
        System::Windows => "%SystemRoot%\\System32\\msiexec.exe",
        System::Macos => "/usr/sbin/installer",
    }
}

/// The check of the installed tree after the installation (section 4, point 1). The Windows path is OPEN 3 of the
/// contract; the platform puts the folder of the MSI in place of `<Installationsordner>`.
#[must_use]
pub fn nachpruefung(s: System) -> &'static str {
    match s {
        System::Linux => "/usr/bin/werkbank-pruefen",
        System::Windows => "<Installationsordner>\\bin\\werkbank-pruefen.exe",
        System::Macos => "/Library/Werkbank/bin/werkbank-pruefen",
    }
}

/// One variable of the fixed environment of a started program.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Wert {
    /// A fixed text of the source.
    Fest(&'static str),
    /// `SystemRoot` as the registry of Windows names it (never from the environment).
    SystemRootAusRegistry,
}

/// The whole environment of a program that the anchor starts (section 4, point 2). Nothing comes from the trigger.
#[must_use]
pub fn umgebung(s: System) -> &'static [(&'static str, Wert)] {
    match s {
        System::Linux => &[
            ("LANG", Wert::Fest("C.UTF-8")),
            ("PATH", Wert::Fest("/usr/sbin:/usr/bin:/sbin:/bin")),
        ],
        System::Macos => &[
            ("LANG", Wert::Fest("C")),
            ("PATH", Wert::Fest("/usr/bin:/bin:/usr/sbin:/sbin")),
        ],
        System::Windows => &[("SystemRoot", Wert::SystemRootAusRegistry)],
    }
}

/// The arguments of the installer for the copy `kopie` of the package.
#[must_use]
pub fn installer_argumente(s: System, kopie: &str) -> Vec<String> {
    let teile: &[&str] = match s {
        System::Linux => &["--install", kopie],
        System::Windows => &["/i", kopie, "/qn", "/norestart"],
        System::Macos => &["-pkg", kopie, "-target", "/"],
    };
    teile.iter().map(|t| (*t).to_owned()).collect()
}

#[cfg(test)]
mod tests {
    use super::{
        System, Wert, ausrollen, ausroller, eingang, endpunkt, installer, installer_argumente,
        kernordner, nachpruefung, protokoll, rueckmeldung, schluessel, stamm, umgebung, zustand,
    };

    #[test]
    fn names_and_places() {
        for s in [System::Linux, System::Windows, System::Macos] {
            assert_eq!(System::aus_text(s.text()), Some(s));
            assert!(!stamm(s).is_empty() && !schluessel(s).is_empty());
            assert!(!installer(s).is_empty() && !nachpruefung(s).is_empty());
        }
        assert_eq!(System::aus_text("Linux"), None);
        // the root file, as section 3.3 to 3.5 of the contract names it
        assert_eq!(stamm(System::Linux), "/etc/werkbank/anker/stamm.json");
        assert_eq!(stamm(System::Macos), "/Library/Werkbank/anker/stamm.json");
        assert_eq!(
            stamm(System::Windows),
            "%ProgramData%\\agent-workbench\\anker\\stamm.json"
        );
        assert_eq!(schluessel(System::Linux), "/var/lib/werkbank-anker/geheim");
        assert_eq!(schluessel(System::Macos), "/Library/Werkbank/anker-geheim");
        assert_eq!(
            schluessel(System::Windows),
            "%ProgramData%\\agent-workbench\\anker\\geheim"
        );
        // the core folder of the hook, as section 9.4 of the contract names it
        assert_eq!(kernordner(System::Linux), "/usr/lib/werkbank/");
        assert_eq!(kernordner(System::Macos), "/Library/Werkbank/bin/");
        assert_eq!(kernordner(System::Windows), "<Installationsordner>\\");
        // state and chain, as section 3.2 of the contract names them
        assert_eq!(zustand(System::Linux), "/var/lib/werkbank-anker/zustand");
        assert_eq!(
            zustand(System::Macos),
            "/Library/Werkbank/anker-zustand/zustand"
        );
        assert_eq!(
            zustand(System::Windows),
            "%ProgramData%\\agent-workbench\\anker\\zustand"
        );
        assert_eq!(
            protokoll(System::Linux),
            "/var/lib/werkbank-anker/protokoll"
        );
        assert_eq!(
            protokoll(System::Macos),
            "/Library/Werkbank/anker-zustand/protokoll"
        );
        assert_eq!(
            protokoll(System::Windows),
            "%ProgramData%\\agent-workbench\\anker\\protokoll"
        );
        assert_eq!(eingang(System::Linux), "/var/lib/werkbank-anker/eingang");
        assert_eq!(
            ausrollen(System::Linux),
            "/var/lib/werkbank-anker/ausrollen"
        );
        // the report beside ausrollen/, never in it (section 8.4)
        assert_eq!(
            rueckmeldung(System::Linux),
            "/var/lib/werkbank-anker/rueckmeldung"
        );
        assert_eq!(
            rueckmeldung(System::Macos),
            "/Library/Werkbank/anker-zustand/rueckmeldung"
        );
        assert_eq!(
            rueckmeldung(System::Windows),
            "%ProgramData%\\agent-workbench\\anker\\rueckmeldung"
        );
        assert_eq!(endpunkt(System::Linux), "/run/werkbank-anker/anker.sock");
        assert_eq!(ausroller(System::Linux), "/var/lib/werkbank-ausrollen");
        assert_eq!(
            eingang(System::Macos),
            "/Library/Werkbank/anker-zustand/eingang"
        );
        assert_eq!(
            ausrollen(System::Macos),
            "/Library/Werkbank/anker-zustand/ausrollen"
        );
        assert_eq!(
            endpunkt(System::Macos),
            "/var/run/werkbank-anker/anker.sock"
        );
        assert_eq!(ausroller(System::Macos), "/Library/Werkbank/ausrollen");
        for s in [System::Linux, System::Windows, System::Macos] {
            for o in [
                zustand(s),
                protokoll(s),
                eingang(s),
                ausrollen(s),
                endpunkt(s),
                ausroller(s),
            ] {
                assert_ne!(o, "");
            }
        }
        assert_eq!(
            umgebung(System::Windows),
            &[("SystemRoot", Wert::SystemRootAusRegistry)]
        );
    }

    #[test]
    fn installer_arguments() {
        assert_eq!(installer_argumente(System::Linux, "k"), ["--install", "k"]);
        assert_eq!(
            installer_argumente(System::Windows, "k"),
            ["/i", "k", "/qn", "/norestart"]
        );
        assert_eq!(
            installer_argumente(System::Macos, "k"),
            ["-pkg", "k", "-target", "/"]
        );
    }
}
