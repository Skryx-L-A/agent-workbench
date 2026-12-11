//! `werkbank-ausrollen`: the rollout (contract `freigabe-anker`, section 7.4). The work lives in the library.

fn main() -> std::process::ExitCode {
    #[cfg(unix)]
    let ende =
        anker::sys::unix::programme::ausrollen(&std::env::args_os().skip(1).collect::<Vec<_>>());
    #[cfg(not(unix))]
    let ende = anker::sys::ohne_plattform();
    ende
}
