//! `werkbank-freigabe`: the client of the anchor service (contract `freigabe-anker`, section 8.5). The work lives in
//! the library.

fn main() -> std::process::ExitCode {
    #[cfg(unix)]
    let ende =
        anker::sys::unix::programme::freigabe(&std::env::args_os().skip(1).collect::<Vec<_>>());
    #[cfg(not(unix))]
    let ende = anker::sys::ohne_plattform();
    ende
}
