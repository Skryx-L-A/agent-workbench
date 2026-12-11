//! `werkbank-anker`: the anchor service (contract `freigabe-anker`, sections 8.2 and 8.3), and its check command
//! `werkbank-anker pruefen` (section 9.4). The work lives in the library.

fn main() -> std::process::ExitCode {
    #[cfg(unix)]
    let ende = anker::sys::unix::programme::anker(&std::env::args_os().skip(1).collect::<Vec<_>>());
    #[cfg(not(unix))]
    let ende = anker::sys::ohne_plattform();
    ende
}
