//! `werkbank-lauf <startdatei>`: the program "Lauf starten" (contract 1). See the crate `lauf`.

/// One `main` with a `cfg` on its body: cargo-mutants reads the text and would keep the mutants of a second `main` that
/// the gate machine never builds. Under Windows the program ends with a fault before the starter or with the exit code of the
/// starter (`lauf::sys::windows`); on a system that is neither Unix nor Windows it is not available.
fn main() -> std::process::ExitCode {
    use std::io::Write;
    // Windows: libraries named without a path come from System32 only (exit code 5 when that cannot be set)
    #[cfg(windows)]
    if let Some(code) = dllsuche::haerten("werkbank-lauf") {
        return std::process::ExitCode::from(code);
    }
    #[cfg(not(any(unix, windows)))]
    let code = {
        let _ = std::io::stderr()
            .write_all(b"werkbank-lauf: nicht verfuegbar: only on Unix and Windows systems\n");
        std::process::ExitCode::from(2)
    };
    #[cfg(any(unix, windows))]
    let code = {
        let args: Vec<std::ffi::OsString> = std::env::args_os().skip(1).collect();
        // `holen --buendel <path>`: no start, it fetches the work of an agent (`lauf::git_holen::holen`)
        let geholt = lauf::git_holen::holen_aufruf(&args).map(lauf::git_holen::holen);
        if let Some(Ok(text)) = &geholt {
            let _ = std::io::stderr().write_all(text.as_bytes());
            return std::process::ExitCode::SUCCESS;
        }
        let geholt = geholt.and_then(Result::err);
        #[cfg(unix)]
        let fehler =
            geholt.unwrap_or_else(|| lauf::ablauf::lauf(&args, &lauf::ablauf::Umgebung::eigene()));
        // Windows: the exit code of the starter, which ends with the code of the agent, is the code of the program, all 32
        // bits of it (`std::process::exit`); nothing is open any more at this point
        #[cfg(windows)]
        let fehler = geholt.unwrap_or_else(|| {
            match lauf::sys::windows::lauf(&args, std::env::vars_os().map(|(n, _)| n)) {
                lauf::ablauf_win::uebergabe::Ende::Fehler(f) => f,
                lauf::ablauf_win::uebergabe::Ende::Agent(code) => std::process::exit(code),
            }
        });
        // a closed standard error must not change the exit code
        let _ = std::io::stderr().write_all(fehler.zeile().as_bytes());
        std::process::ExitCode::from(fehler.exitcode())
    };
    code
}
