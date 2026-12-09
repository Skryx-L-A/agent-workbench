//! `wb-ordner`: makes and checks the product folder of the MSI (package contract, part B, addendum "Liste des
//! Produktordners"). The MSI runs it from its table `Binary` as a deferred custom action under `SYSTEM`: `--anlegen <ordner>`
//! before `CreateFolders`, `--pruefen <ordner>` after `InstallFiles`, and `--zurueck <ordner>` as the rollback of
//! `--anlegen`, each at a first installation; at an upgrade `--angleichen <ordner> <sha256>` after `InstallFiles`. It is built
//! on its own with a static C runtime and imports only from `KnownDLLs`; it links nothing of the service. Outside Windows it ends with exit code 69. The modes stand in the module `ordnerpruefung`.

#[path = "../ordnerpruefung.rs"]
mod ordnerpruefung;

fn main() -> std::process::ExitCode {
    ordnerpruefung::programm(std::env::args_os().skip(1))
}

#[cfg(test)]
mod tests {
    /// The arguments of the test harness are never one of the three modes: `main` answers with 64, not with success.
    #[test]
    fn main_gibt_den_code_des_programms() {
        assert_eq!(
            format!("{:?}", super::main()),
            format!("{:?}", std::process::ExitCode::from(64))
        );
    }
}
