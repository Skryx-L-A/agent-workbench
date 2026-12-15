//! The Linux part of the lock "no children": the numbers, the two BPF programs and their installation. Only `x86_64`
//! and `aarch64`.
//!
//! The numbers come from `libc` for the architecture that is built, with two exceptions on `x86_64` (below). Foreign
//! ABIs end the process at the check of `seccomp_data.arch`, as in the lock on `RLIMIT_CORE` (`src/sperre.rs`); the x32
//! ABI of `x86_64` carries the same audit value, so its numbers stand in the rules as well.
//!
//! **x32 numbers.** `clone`, `fork`, `vfork` and `clone3` are "common" in the table of the kernel, so their x32 number is
//! the native one plus bit 30, written as a sum as `libc` does for an x32 target (`__X32_SYSCALL_BIT + 56`). `execve` and
//! `execveat` are "64" only; x32 has its own numbers 520 and 545
//! (kernel v7.0, `arch/x86/entry/syscalls/syscall_64.tbl:71`, `:334`, `:414`, `:439`; the same in
//! `/usr/include/asm/unistd_x32.h:350` and `:375` on the Linux test machine). `libc` names those two only for an x32
//! target, so they are written here.
//!
//! **Old kernels.** Before the x32 calls had a table of their own, the kernel cleared bit 30 and looked the number up in
//! the one table of `x86_64` (from the history of the kernel, not measured here). There `execve` and `execveat` were also
//! reached as the native number plus bit 30 and as 520 and 545 without it. These four stand in the list as well; on a
//! kernel with its own x32 table they end with `ENOSYS` anyway, so they change nothing there.
//!
//! **`io_uring`.** `io_uring_setup` is refused on both architectures, natively and as x32 (a "common" call, number plus
//! bit 30). See [`crate::kinder`].

use std::collections::BTreeMap;

use seccompiler::{
    BpfProgram, SeccompAction, SeccompCmpArgLen, SeccompCmpOp, SeccompCondition, SeccompFilter,
    SeccompRule,
};

use crate::kinder::{
    ARG_CLONE_FLAGS, CLONE_THREAD, FEHLER_KEIN_AUFRUF, FEHLER_VERWEIGERT, KinderAbbruch,
};
use crate::ziel_arch;

/// Bit 30 of a system call number on `x86_64`: the mark of the x32 ABI (`__X32_SYSCALL_BIT`).
#[cfg(target_arch = "x86_64")]
const X32: i64 = 0x4000_0000;

/// The numbers that the lock refuses whatever their arguments: `fork`, `vfork`, `execve` and `execveat`, native and x32,
/// and the four forms of `execve` and `execveat` on kernels without an own x32 table (see the description of the module).
#[cfg(target_arch = "x86_64")]
pub const VERBOTEN_NUMMERN: &[i64] = &[
    libc::SYS_fork,
    libc::SYS_vfork,
    libc::SYS_execve,
    libc::SYS_execveat,
    libc::SYS_fork + X32,
    libc::SYS_vfork + X32,
    520 + X32,
    545 + X32,
    libc::SYS_execve + X32,
    libc::SYS_execveat + X32,
    520,
    545,
];

/// The numbers of `clone` that the lock refuses without `CLONE_THREAD`, native and x32.
#[cfg(target_arch = "x86_64")]
pub const CLONE_NUMMERN: &[i64] = &[libc::SYS_clone, libc::SYS_clone + X32];

/// The numbers of `clone3` that the lock answers with `ENOSYS`, native and x32.
#[cfg(target_arch = "x86_64")]
pub const CLONE3_NUMMERN: &[i64] = &[libc::SYS_clone3, libc::SYS_clone3 + X32];

/// The numbers of `io_uring_setup` that the lock refuses, native and x32.
#[cfg(target_arch = "x86_64")]
pub const URING_NUMMERN: &[i64] = &[libc::SYS_io_uring_setup, libc::SYS_io_uring_setup + X32];

/// The numbers that the lock refuses whatever their arguments: `execve` and `execveat` (`aarch64` has no `fork` and no
/// `vfork`).
#[cfg(target_arch = "aarch64")]
pub const VERBOTEN_NUMMERN: &[i64] = &[libc::SYS_execve, libc::SYS_execveat];

/// The numbers of `clone` that the lock refuses without `CLONE_THREAD`.
#[cfg(target_arch = "aarch64")]
pub const CLONE_NUMMERN: &[i64] = &[libc::SYS_clone];

/// The numbers of `clone3` that the lock answers with `ENOSYS`.
#[cfg(target_arch = "aarch64")]
pub const CLONE3_NUMMERN: &[i64] = &[libc::SYS_clone3];

/// The numbers of `io_uring_setup` that the lock refuses.
#[cfg(target_arch = "aarch64")]
pub const URING_NUMMERN: &[i64] = &[libc::SYS_io_uring_setup];

/// Builds the two programs of the lock: the first refuses `fork`, `vfork`, `execve`, `execveat`, `io_uring_setup` and
/// `clone` without `CLONE_THREAD` with `EPERM`, the second answers `clone3` with `ENOSYS`. Everything else is allowed by
/// both.
///
/// # Errors
/// [`KinderAbbruch::Bauen`] when a rule or a program cannot be built. That is a fault of this build, not of the system.
pub fn kinder_programme() -> Result<[BpfProgram; 2], KinderAbbruch> {
    let mut verweigern: BTreeMap<i64, Vec<SeccompRule>> = BTreeMap::new();
    for nummer in VERBOTEN_NUMMERN {
        // an empty list of rules matches every call of this number (seccompiler, `src/backend/filter.rs:151-155`)
        verweigern.insert(*nummer, vec![]);
    }
    for nummer in URING_NUMMERN {
        verweigern.insert(*nummer, vec![]);
    }
    for nummer in CLONE_NUMMERN {
        // four bytes: the kernel reads the lower 32 bits of the flags only (`kernel/fork.c:2785`)
        let ohne_faden = SeccompCondition::new(
            ARG_CLONE_FLAGS,
            SeccompCmpArgLen::Dword,
            SeccompCmpOp::MaskedEq(CLONE_THREAD),
            0,
        )
        .map_err(|_| KinderAbbruch::Bauen)?;
        let regel = SeccompRule::new(vec![ohne_faden]).map_err(|_| KinderAbbruch::Bauen)?;
        verweigern.insert(*nummer, vec![regel]);
    }
    let mut kein_aufruf: BTreeMap<i64, Vec<SeccompRule>> = BTreeMap::new();
    for nummer in CLONE3_NUMMERN {
        kein_aufruf.insert(*nummer, vec![]);
    }
    let programm = |regeln, fehler| {
        let filter = SeccompFilter::new(
            regeln,
            SeccompAction::Allow,
            SeccompAction::Errno(fehler),
            ziel_arch(),
        )
        .map_err(|_| KinderAbbruch::Bauen)?;
        BpfProgram::try_from(filter).map_err(|_| KinderAbbruch::Bauen)
    };
    Ok([
        programm(verweigern, FEHLER_VERWEIGERT)?,
        programm(kein_aufruf, FEHLER_KEIN_AUFRUF)?,
    ])
}

/// Installs the lock "no children" for **every** thread of the process: first `prctl(PR_SET_NO_NEW_PRIVS, 1)`, then both
/// programs with `SECCOMP_FILTER_FLAG_TSYNC`. Both are inherited by every thread made later and cannot be taken back.
///
/// The caller must have made its last `execve` that needs a setgid bit **before** this call: afterwards the kernel ignores
/// that bit, and the lock refuses `execve` anyway. A program that cannot install the lock must not go on (fail closed).
///
/// # Errors
/// [`KinderAbbruch::NeueRechteSperren`] when `prctl` fails, [`KinderAbbruch::SperreSetzen`] when the kernel refuses a
/// filter, [`KinderAbbruch::Bauen`] from [`kinder_programme`].
pub fn kinder_sperren() -> Result<(), KinderAbbruch> {
    let [verweigern, kein_aufruf] = kinder_programme()?;
    rustix::thread::set_no_new_privs(true).map_err(|_| KinderAbbruch::NeueRechteSperren)?;
    seccompiler::apply_filter_all_threads(&verweigern).map_err(|_| KinderAbbruch::SperreSetzen)?;
    seccompiler::apply_filter_all_threads(&kein_aufruf).map_err(|_| KinderAbbruch::SperreSetzen)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::kinder::{Kindantwort, Kindaufruf, antwort};
    use crate::sperre::ARCH_AUDIT;
    use seccompiler::sock_filter;

    /// The opcodes the programs of seccompiler use for these rules (`linux/bpf_common.h`).
    const LD_W_ABS: u16 = 0x20;
    const ALU_AND_K: u16 = 0x54;
    const JMP_JA: u16 = 0x05;
    const JMP_JEQ_K: u16 = 0x15;
    const RET_K: u16 = 0x06;
    /// `SECCOMP_RET_ALLOW`, `SECCOMP_RET_ERRNO`, `SECCOMP_RET_KILL_PROCESS` (`linux/seccomp.h`).
    const RET_ALLOW: u32 = 0x7fff_0000;
    const RET_ERRNO: u32 = 0x0005_0000;
    const RET_KILL_PROCESS: u32 = 0x8000_0000;

    /// `struct seccomp_data` as the words a program loads: `nr` at 0, `arch` at 4, the instruction pointer at 8 and
    /// 12, argument `n` at 16 + 8 n (lower half) and 20 + 8 n (upper half), little endian on both architectures.
    fn daten(nr: i64, arch: u32, args: [u64; 6]) -> Vec<u32> {
        let mut w = vec![
            u32::try_from(nr).expect("a syscall number fits in 32 bits"),
            arch,
            0,
            0,
        ];
        for a in args {
            w.push(u32::try_from(a & 0xffff_ffff).expect("lower half"));
            w.push(u32::try_from(a >> 32).expect("upper half"));
        }
        w
    }

    /// A small interpreter for the instructions above: the answer of the program for these data. Any other opcode
    /// fails the test, so a change in seccompiler cannot pass unseen.
    fn laufen(programm: &[sock_filter], daten: &[u32]) -> u32 {
        let mut a: u32 = 0;
        let mut pc = 0usize;
        loop {
            let b = &programm[pc];
            pc += 1;
            match b.code {
                LD_W_ABS => a = daten[usize::try_from(b.k / 4).expect("small")],
                ALU_AND_K => a &= b.k,
                JMP_JA => pc += usize::try_from(b.k).expect("small"),
                JMP_JEQ_K => pc += usize::from(if a == b.k { b.jt } else { b.jf }),
                RET_K => return b.k,
                anderer => panic!("opcode {anderer:#x} is not known to this test"),
            }
        }
    }

    /// The rank of an answer for the kernel: its action as a signed number (`ACTION_ONLY`, `kernel/seccomp.c`), so
    /// `SECCOMP_RET_KILL_PROCESS` is the lowest.
    fn rang(antwort: u32) -> i32 {
        i32::from_ne_bytes((antwort & 0xffff_0000).to_ne_bytes())
    }

    /// What the kernel does with both programs: it runs every filter from the newest to the oldest and keeps the
    /// lowest action, the newest one on a tie (`kernel/seccomp.c:419-430`, comparison `<`).
    fn beide(nr: i64, arch: u32, args: [u64; 6]) -> u32 {
        let [aelter, neuer] = kinder_programme().expect("the programs are built");
        let d = daten(nr, arch, args);
        let (alt, neu) = (laufen(&aelter, &d), laufen(&neuer, &d));
        if rang(alt) < rang(neu) { alt } else { neu }
    }

    /// The answer of the table as the return value of the kernel.
    fn erwartet(a: Kindaufruf) -> u32 {
        match antwort(a) {
            Kindantwort::Erlaubt => RET_ALLOW,
            Kindantwort::Verweigert => RET_ERRNO | FEHLER_VERWEIGERT,
            Kindantwort::KeinAufruf => RET_ERRNO | FEHLER_KEIN_AUFRUF,
        }
    }

    /// The flags this test tries on every number of `clone`: none, the ones of glibc's `fork`, `posix_spawn` and
    /// `pthread_create`, `CLONE_THREAD` alone and in the upper half, all bits.
    const FLAGS: [u64; 7] = [
        0,
        0x0120_0011,
        0x0000_4111,
        0x003d_0f00,
        CLONE_THREAD,
        CLONE_THREAD << 32,
        u64::MAX,
    ];

    #[test]
    fn die_programme_sagen_dasselbe_wie_die_tabelle() {
        for nummer in VERBOTEN_NUMMERN {
            assert_eq!(
                beide(*nummer, ARCH_AUDIT, [0; 6]),
                erwartet(Kindaufruf::Execve),
                "number {nummer}"
            );
        }
        for nummer in CLONE_NUMMERN {
            for flags in FLAGS {
                assert_eq!(
                    beide(*nummer, ARCH_AUDIT, [flags, 0, 0, 0, 0, 0]),
                    erwartet(Kindaufruf::Clone { flags }),
                    "number {nummer}, flags {flags:#x}"
                );
            }
        }
        for nummer in CLONE3_NUMMERN {
            assert_eq!(
                beide(*nummer, ARCH_AUDIT, [0; 6]),
                erwartet(Kindaufruf::Clone3),
                "number {nummer}"
            );
        }
        for nummer in URING_NUMMERN {
            assert_eq!(
                beide(*nummer, ARCH_AUDIT, [0; 6]),
                erwartet(Kindaufruf::IoUringSetup),
                "number {nummer}"
            );
        }
        // calls a thread and the rest of the program need stay allowed
        for nummer in [
            libc::SYS_read,
            libc::SYS_write,
            libc::SYS_mmap,
            libc::SYS_futex,
            libc::SYS_exit,
        ] {
            assert_eq!(
                beide(nummer, ARCH_AUDIT, [CLONE_THREAD; 6]),
                erwartet(Kindaufruf::Anderer),
                "number {nummer}"
            );
        }
    }

    /// The ways the list must close beyond the native and x32 numbers of today: `io_uring_setup` (defence in depth) and,
    /// on `x86_64`, the four forms that a kernel from before the own x32 table routes to `execve` and `execveat`.
    #[test]
    fn alte_x32_wege_und_io_uring_sind_verweigert() {
        let verweigert = RET_ERRNO | FEHLER_VERWEIGERT;
        assert_eq!(
            beide(libc::SYS_io_uring_setup, ARCH_AUDIT, [0; 6]),
            verweigert,
            "io_uring_setup"
        );
        #[cfg(target_arch = "x86_64")]
        {
            for nummer in [
                libc::SYS_io_uring_setup + X32,
                libc::SYS_execve + X32,
                libc::SYS_execveat + X32,
                520,
                545,
            ] {
                assert_eq!(
                    beide(nummer, ARCH_AUDIT, [0; 6]),
                    verweigert,
                    "number {nummer:#x}"
                );
            }
        }
    }

    #[test]
    fn eine_fremde_abi_endet_den_prozess() {
        for programm in kinder_programme().expect("the programs are built") {
            let d = daten(libc::SYS_clone, ARCH_AUDIT ^ 1, [0; 6]);
            assert_eq!(laufen(&programm, &d), RET_KILL_PROCESS);
        }
    }

    #[test]
    fn die_flags_werden_ueber_vier_byte_verglichen() {
        // a comparison over eight bytes would load the upper half of the first argument at 20
        let [eins, _] = kinder_programme().expect("the programs are built");
        assert!(eins.iter().any(|b| b.code == LD_W_ABS && b.k == 16));
        assert!(!eins.iter().any(|b| b.code == LD_W_ABS && b.k == 20));
    }

    #[test]
    fn die_zahlen_sind_die_von_libc_fuer_diese_architektur() {
        assert_eq!(
            CLONE_THREAD,
            u64::try_from(libc::CLONE_THREAD).expect("positive")
        );
        assert_eq!(
            FEHLER_VERWEIGERT,
            u32::try_from(libc::EPERM).expect("positive")
        );
        assert_eq!(
            FEHLER_KEIN_AUFRUF,
            u32::try_from(libc::ENOSYS).expect("positive")
        );
        assert!(VERBOTEN_NUMMERN.contains(&libc::SYS_execve));
        assert!(VERBOTEN_NUMMERN.contains(&libc::SYS_execveat));
        assert!(CLONE_NUMMERN.contains(&libc::SYS_clone));
        assert!(CLONE3_NUMMERN.contains(&libc::SYS_clone3));
        assert!(URING_NUMMERN.contains(&libc::SYS_io_uring_setup));
        #[cfg(target_arch = "x86_64")]
        {
            assert!(VERBOTEN_NUMMERN.contains(&libc::SYS_fork));
            assert!(VERBOTEN_NUMMERN.contains(&libc::SYS_vfork));
            // the x32 forms: bit 30 on the native number of a "common" call, 520 and 545 for `execve` and `execveat`
            let x32 = 0x4000_0000;
            for nummer in [libc::SYS_fork, libc::SYS_vfork, 520, 545] {
                assert!(VERBOTEN_NUMMERN.contains(&(x32 + nummer)), "{nummer}");
            }
            // the four forms of old kernels without an own x32 table
            for nummer in [x32 + libc::SYS_execve, x32 + libc::SYS_execveat, 520, 545] {
                assert!(VERBOTEN_NUMMERN.contains(&nummer), "{nummer}");
            }
            assert_eq!(CLONE_NUMMERN, [libc::SYS_clone, x32 + libc::SYS_clone]);
            assert_eq!(CLONE3_NUMMERN, [libc::SYS_clone3, x32 + libc::SYS_clone3]);
            assert_eq!(
                URING_NUMMERN,
                [libc::SYS_io_uring_setup, x32 + libc::SYS_io_uring_setup]
            );
            assert_eq!(VERBOTEN_NUMMERN.len(), 12);
        }
    }
}
