//! `einschluss-loeschen <arbeitsordner>` or `einschluss-loeschen --schluessel <64 hex>`: deletes the enclosure of a project of the
//! person under Windows (contract windows-einschluss, section "Programm `einschluss-loeschen`"). The order is
//! `lauf::loeschen_win::loeschen`; this file holds only the calls of `winsys` under Windows. Elsewhere the program is not
//! available and ends with 2.

/// One `main` with a `cfg` on its body, as `werkbank-lauf`: cargo-mutants reads the text and would keep the mutants of a second
/// `main` that the gate machine never builds.
fn main() -> std::process::ExitCode {
    use std::io::Write;
    // Windows: libraries named without a path come from System32 only (exit code 5 when that cannot be set)
    #[cfg(windows)]
    if let Some(code) = dllsuche::haerten("einschluss-loeschen") {
        return std::process::ExitCode::from(code);
    }
    #[cfg(not(windows))]
    let code = {
        let _ = std::io::stderr()
            .write_all(b"einschluss-loeschen: nicht verfuegbar: only on Windows\n");
        std::process::ExitCode::from(2)
    };
    #[cfg(windows)]
    let code = {
        // a panic writes one line with the place alone (no message, no path of the build machine) and ends as 70
        // `stelle=panik` through `loeschen_gefangen`, never with the 101 of the runtime
        std::panic::set_hook(Box::new(|info| {
            let ort = info.location().map(|o| (o.file(), o.line()));
            let _ = std::io::stderr().write_all(lauf::loeschen_win::panik_zeile(ort).as_bytes());
        }));
        let args: Vec<std::ffi::OsString> = std::env::args_os().skip(1).collect();
        match lauf::loeschen_win::loeschen_gefangen(&windows::Echt, &args) {
            Ok(()) => std::process::ExitCode::SUCCESS,
            Err(f) => {
                // a closed standard error must not change the exit code
                let _ = std::io::stderr().write_all(f.zeile().as_bytes());
                std::process::ExitCode::from(f.exitcode())
            }
        }
    };
    code
}

#[cfg(windows)]
mod windows {
    use std::path::Path;

    use lauf::ablauf_win::steuer::Steuerweg;
    use lauf::loeschen_win::{Container, LoeschSystem};

    /// The system under Windows: every call through `winsys`.
    pub struct Echt;

    /// The connection of the control pipe: the SID of the platform service, checked as the owner of the pipe instance before
    /// the first byte goes out (`winsys::steuer_anfrage`, time limit 3 s).
    pub struct Steuer {
        besitzer: winsys::Sid,
    }

    impl Steuerweg for Steuer {
        fn anfrage(&mut self, zeile: &[u8]) -> Option<Vec<u8>> {
            winsys::steuer_anfrage(winsys::STEUER_PIPE, &self.besitzer, zeile).ok()
        }
    }

    impl LoeschSystem for Echt {
        type Griff = std::fs::File;
        type Steuer = Steuer;

        fn ordner_oeffnen(&self, pfad: &str) -> Option<std::fs::File> {
            winsys::ordner_oeffnen(Path::new(pfad)).ok()
        }

        fn nicht_umgelenkt(&self, pfad: &str, griff: &std::fs::File) -> bool {
            winsys::nicht_umgelenkt(Path::new(pfad), griff).is_ok()
        }

        fn endpfad(&self, griff: &std::fs::File) -> Option<String> {
            winsys::kanonisch(griff).ok()
        }

        fn schluessel(&self, griff: &std::fs::File) -> Option<String> {
            winsys::ordner_schluessel_von(griff).ok()
        }

        fn container(&self, schluessel: &str) -> Option<Container> {
            let ich = winsys::eigene_sid().ok()?;
            let name = winsys::appcontainer_name(&ich, schluessel).ok()?;
            let sid = winsys::appcontainer_sid(&name).ok()?;
            Some(Container {
                name,
                sid: sid.text(),
            })
        }

        fn steuer_oeffnen(&self) -> Option<Steuer> {
            winsys::konto_sid(winsys::PLATTFORM_KONTO)
                .ok()
                .map(|besitzer| Steuer { besitzer })
        }

        fn freigaben_entfernen(&self, sid: &str, arbeitsordner: &str) -> bool {
            // only the working folder: the program folders carry no grant of a project (the package gives them to all app
            // containers), and step 6d gives no reading folder (contract windows-einschluss, "Leseordner")
            winsys::Sid::aus_text(sid)
                .and_then(|s| winsys::freigaben_entfernen(&s, Path::new(arbeitsordner), &[], &[]))
                .is_ok()
        }

        fn objekte_entziehen(&self, sid: &str, arbeitsordner: &str) -> bool {
            lauf::sys::windows::git::objekte_zuruecknehmen(sid, Path::new(arbeitsordner))
        }

        fn speicher_entfernen(&self, sid: &str) -> bool {
            winsys::Sid::aus_text(sid)
                .and_then(|s| winsys::zertifikatspeicher_entfernen(&s))
                .is_ok()
        }

        fn fenster_entfernen(&self, sid: &str) -> bool {
            winsys::Sid::aus_text(sid)
                .and_then(|s| winsys::fensterfreigabe_entfernen(&s))
                .is_ok()
        }

        fn profil_loeschen(&self, name: &str) -> bool {
            winsys::profil_loeschen(name).is_ok()
        }
    }
}
