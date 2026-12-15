//! The second lock of the crate: **no children** (contract of the model path, section 3a, duty 5).
//!
//! A process under this lock can start threads but no process and no other program. It is separate from the lock on
//! `RLIMIT_CORE` in [`crate::installieren`]: its own function ([`crate::kinder_sperren`]), its own decision table
//! ([`antwort`]) and its own reasons ([`KinderAbbruch`]).
//!
//! The rules, each with its source:
//!
//! - `fork` and `vfork` are refused with `EPERM`. They always make a new process (kernel v7.0, `kernel/fork.c:2733` and
//!   `:2749`). Only `x86_64` has them; `aarch64` has neither number (`libc` 0.2.191 defines no `SYS_fork` there).
//! - `execve` and `execveat` are refused with `EPERM`. They load another program in place of this one. The one `execve`
//!   that the model path needs (the emptying of duty 3) runs before the lock is installed.
//! - `clone` is refused with `EPERM` when its flags lack `CLONE_THREAD` (`0x10000`, `linux/sched.h`). The flags are the
//!   first argument on both architectures: `x86_64` and `aarch64` build the variant without `CONFIG_CLONE_BACKWARDS2`
//!   (`kernel/fork.c:2761-2782`; `CLONE_BACKWARDS` only swaps the last two arguments, and `x86` selects it only for
//!   `X86_32`, `arch/x86/Kconfig:16`; `arm64` selects it, `arch/arm64/Kconfig:136`). The kernel reads the lower 32 bits
//!   only (`kernel/fork.c:2785`, `lower_32_bits(clone_flags)`), so the lock reads the same four bytes. A clone **with**
//!   `CLONE_THREAD` stays allowed: the kernel refuses it without `CLONE_SIGHAND` and that without `CLONE_VM`
//!   (`kernel/fork.c:1991` and `:1999`), so it is a thread of this process, never a child.
//! - `clone3` is answered with `ENOSYS`. Its flags stand in a structure in memory (`kernel/fork.c:2934`), and a seccomp
//!   program sees only the registers, so it cannot tell a thread from a child. glibc takes `ENOSYS` as "the kernel does
//!   not have `clone3`" and falls back to `clone` (glibc 2.42, `sysdeps/unix/sysv/linux/clone-internal.c:83`), where the
//!   rule above judges the flags. Another error than `ENOSYS` would stop every new thread.
//! - `io_uring_setup` is refused with `EPERM`. A ring makes no process, but its operations reach the kernel without
//!   passing a seccomp filter. No operation of today starts a process or a program (`IORING_OP_LAST` is 63 in
//!   `linux-raw-sys` 0.12.1, read on 14.12.2026), so the rule is defence in depth: a later operation cannot open a way
//!   past the lock. The model path uses no ring (no `io-uring` package in `Cargo.lock`).
//! - Everything else is allowed. The lock is a deny list on top of the process, like the lock on `RLIMIT_CORE`.
//!
//! **Why `EPERM` and not the death of the process.** The same reason as for the lock on `RLIMIT_CORE` (see the crate):
//! a `SECCOMP_RET_KILL_*` action triggers a core dump, `SECCOMP_RET_ERRNO` only skips the call. The caller learns of the
//! refusal and goes on without a child. A foreign ABI is the exception: the check of `seccomp_data.arch` ends the process
//! with `SECCOMP_RET_KILL_PROCESS`, so a core image is possible until the caller has shielded its memory
//! (`kernabbild::abschirmen`); the model path does that right after the lock, and no foreign code runs in between.
//!
//! **Two programs.** seccompiler 0.5.0 gives one action to every rule of a filter (`src/backend/filter.rs:85-95`), and
//! `clone3` needs another error than the rest. The lock is therefore two filters: one with `EPERM`, one with `ENOSYS`
//! for `clone3` alone. The kernel runs all filters and takes the lowest action (`kernel/seccomp.c:419-430`); for
//! `clone3` the first filter says "allow", so `ENOSYS` wins.
//!
//! **Every thread.** Both filters are installed with `SECCOMP_FILTER_FLAG_TSYNC` (`seccompiler::apply_filter_all_threads`):
//! a thread that runs already is bound as well, and the kernel sets `PR_SET_NO_NEW_PRIVS` on it too
//! (`kernel/seccomp.c:648-649`). Threads made later inherit both.
//!
//! **Order.** `PR_SET_NO_NEW_PRIVS` makes the kernel ignore a setgid bit at `execve`. The lock therefore comes after the
//! last `execve` that must carry the setgid bit; in the model path that is the emptying of duty 3.

/// `CLONE_THREAD` (`linux/sched.h`; checked against `libc::CLONE_THREAD` in the tests on Linux).
pub const CLONE_THREAD: u64 = 0x0001_0000;

/// The error of a refused call: `EPERM` (1).
pub const FEHLER_VERWEIGERT: u32 = 1;

/// The error of `clone3`: `ENOSYS` (38), "no such call" (checked against `libc::ENOSYS` in the tests on Linux).
pub const FEHLER_KEIN_AUFRUF: u32 = 38;

/// The place of the flags in the arguments of `clone` on `x86_64` and `aarch64`.
pub const ARG_CLONE_FLAGS: u8 = 0;

/// A call that the lock judges: the pure form of what the filter sees.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kindaufruf {
    /// `fork()`.
    Fork,
    /// `vfork()`.
    Vfork,
    /// `execve(path, argv, envp)`.
    Execve,
    /// `execveat(dirfd, path, argv, envp, flags)`.
    Execveat,
    /// `clone(flags, …)`.
    Clone {
        /// The first argument, as the register holds it (the kernel cuts it to 32 bits).
        flags: u64,
    },
    /// `clone3(args, size)`.
    Clone3,
    /// `io_uring_setup(entries, params)`.
    IoUringSetup,
    /// Every other call.
    Anderer,
}

/// What the lock answers to a call.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kindantwort {
    /// The call runs.
    Erlaubt,
    /// The call is skipped with [`FEHLER_VERWEIGERT`].
    Verweigert,
    /// The call is skipped with [`FEHLER_KEIN_AUFRUF`].
    KeinAufruf,
}

/// The one decision table of the lock: [`crate::kinder_programme`] turns it into BPF, and the tests on Linux run that
/// BPF against this table.
#[must_use]
pub fn antwort(aufruf: Kindaufruf) -> Kindantwort {
    match aufruf {
        Kindaufruf::Clone { flags } if ist_faden(flags) => Kindantwort::Erlaubt,
        Kindaufruf::Fork
        | Kindaufruf::Vfork
        | Kindaufruf::Execve
        | Kindaufruf::Execveat
        | Kindaufruf::IoUringSetup
        | Kindaufruf::Clone { .. } => Kindantwort::Verweigert,
        Kindaufruf::Clone3 => Kindantwort::KeinAufruf,
        Kindaufruf::Anderer => Kindantwort::Erlaubt,
    }
}

/// Whether these flags of `clone` make a thread: `CLONE_THREAD` in the lower 32 bits, the only ones the kernel reads.
fn ist_faden(flags: u64) -> bool {
    flags & 0xffff_ffff & CLONE_THREAD != 0
}

/// Why the lock "no children" could not be installed: the program must not go on (fail closed).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KinderAbbruch {
    /// A BPF program could not be built from the rules.
    Bauen,
    /// `prctl(PR_SET_NO_NEW_PRIVS, 1)` failed. Without it the kernel refuses a filter.
    NeueRechteSperren,
    /// `seccomp(SECCOMP_SET_MODE_FILTER, TSYNC, …)` failed, for one of the two filters.
    SperreSetzen,
}

impl KinderAbbruch {
    /// The fixed reason: a short text without a path and without content, the same in every build.
    #[must_use]
    pub fn grund(self) -> &'static str {
        match self {
            Self::Bauen => "kernsperre.kinder_bauen",
            Self::NeueRechteSperren => "kernsperre.kinder_neue_rechte_sperren",
            Self::SperreSetzen => "kernsperre.kinder_sperre_setzen",
        }
    }

    /// What the administrator can do, in one sentence.
    #[must_use]
    pub fn abhilfe(self) -> &'static str {
        match self {
            Self::Bauen => {
                "the filter of this build is faulty; this is a fault of the program, not of the system"
            }
            Self::NeueRechteSperren => {
                "the kernel refused PR_SET_NO_NEW_PRIVS (a security module?); without it no system call filter can be set"
            }
            Self::SperreSetzen => {
                "the kernel refused the system call filter for all threads; it needs CONFIG_SECCOMP_FILTER and TSYNC"
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn neue_prozesse_und_programme_sind_verweigert() {
        for a in [
            Kindaufruf::Fork,
            Kindaufruf::Vfork,
            Kindaufruf::Execve,
            Kindaufruf::Execveat,
        ] {
            assert_eq!(antwort(a), Kindantwort::Verweigert, "{a:?}");
        }
    }

    #[test]
    fn io_uring_setup_ist_verweigert() {
        assert_eq!(antwort(Kindaufruf::IoUringSetup), Kindantwort::Verweigert);
    }

    #[test]
    fn clone_ohne_faden_ist_verweigert_und_mit_faden_erlaubt() {
        // the flags of glibc's fork (CLONE_CHILD_SETTID | CLONE_CHILD_CLEARTID | SIGCHLD) and of posix_spawn
        // (CLONE_VM | CLONE_VFORK | SIGCHLD)
        for flags in [0x0120_0011, 0x0000_4111, 0, 0x11] {
            assert_eq!(
                antwort(Kindaufruf::Clone { flags }),
                Kindantwort::Verweigert,
                "{flags:#x}"
            );
        }
        // the flags of glibc's pthread_create: CLONE_VM | CLONE_FS | CLONE_FILES | CLONE_SIGHAND | CLONE_THREAD |
        // CLONE_SYSVSEM | CLONE_SETTLS | CLONE_PARENT_SETTID | CLONE_CHILD_CLEARTID
        for flags in [0x003d_0f00, CLONE_THREAD] {
            assert_eq!(
                antwort(Kindaufruf::Clone { flags }),
                Kindantwort::Erlaubt,
                "{flags:#x}"
            );
        }
    }

    #[test]
    fn nur_die_unteren_vier_byte_der_flags_zaehlen() {
        // the kernel cuts the flags to 32 bits: CLONE_THREAD in the upper half is no thread for it
        assert_eq!(
            antwort(Kindaufruf::Clone {
                flags: CLONE_THREAD << 32
            }),
            Kindantwort::Verweigert
        );
        assert_eq!(
            antwort(Kindaufruf::Clone {
                flags: 0xffff_ffff_0000_0000 | CLONE_THREAD
            }),
            Kindantwort::Erlaubt
        );
    }

    #[test]
    fn clone3_ist_kein_aufruf_und_der_rest_erlaubt() {
        assert_eq!(antwort(Kindaufruf::Clone3), Kindantwort::KeinAufruf);
        assert_eq!(antwort(Kindaufruf::Anderer), Kindantwort::Erlaubt);
    }

    #[test]
    fn die_gruende_und_texte_sind_fest_und_verschieden() {
        let alle = [
            KinderAbbruch::Bauen,
            KinderAbbruch::NeueRechteSperren,
            KinderAbbruch::SperreSetzen,
        ];
        let gruende: Vec<&str> = alle.iter().map(|a| a.grund()).collect();
        assert_eq!(
            gruende,
            [
                "kernsperre.kinder_bauen",
                "kernsperre.kinder_neue_rechte_sperren",
                "kernsperre.kinder_sperre_setzen"
            ]
        );
        let abhilfen: Vec<&str> = alle.iter().map(|a| a.abhilfe()).collect();
        assert!(abhilfen[0].contains("fault of the program"));
        assert!(abhilfen[1].contains("PR_SET_NO_NEW_PRIVS"));
        assert!(abhilfen[2].contains("TSYNC"));
        for a in alle {
            assert!(!a.grund().contains('/'), "no path in a reason");
        }
    }

    #[test]
    fn die_zahlen_der_sperre_stehen_fest() {
        assert_eq!(CLONE_THREAD, 0x10000);
        assert_eq!(FEHLER_VERWEIGERT, 1);
        assert_eq!(FEHLER_KEIN_AUFRUF, 38);
        assert_eq!(ARG_CLONE_FLAGS, 0);
    }
}
