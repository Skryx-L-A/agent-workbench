//! The platforms of the anchor (second cut): Linux and macOS in [`unix`]. Windows follows in a cut of its own; until then
//! every program of the anchor ends there fail closed with `anker.intern` ([`ohne_plattform`]).

#[cfg(unix)]
pub mod unix;

/// A program of the anchor on a system without a platform of this cut: one line `anker.intern` on stderr, exit 70. It
/// reads nothing, starts nothing and changes nothing.
#[must_use]
#[allow(
    clippy::print_stderr,
    reason = "the one line of a program for the system log"
)]
pub fn ohne_plattform() -> std::process::ExitCode {
    let code = crate::codes::Code::Intern;
    eprintln!("{}", code.zeile());
    std::process::ExitCode::from(code.programm_exit())
}

#[cfg(test)]
mod tests {
    #[test]
    fn without_a_platform_the_program_ends_internal() {
        assert_eq!(super::ohne_plattform(), std::process::ExitCode::from(70));
    }
}
