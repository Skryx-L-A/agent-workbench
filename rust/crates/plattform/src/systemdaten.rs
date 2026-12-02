//! The buffers of the system part read and written without the system: the list of the processes of
//! `NtQuerySystemInformation`, the listener and connection tables of `GetExtendedTcpTable`, the process list and the
//! accounting of a job, the limits of a job, and the name of the `AppContainer` of a project (contract, section "Begriffe").
//!
//! The layouts are those of 64-bit Windows (the only target of the service, `x86_64-pc-windows-gnu`); every offset below names
//! its field. A buffer that is shorter than its own counts say gives `None` (fail closed), never a part of a list.

use crate::kern::Eintrag;

fn u32_bei(b: &[u8], i: usize) -> Option<u32> {
    let s: [u8; 4] = b.get(i..i.checked_add(4)?)?.try_into().ok()?;
    Some(u32::from_le_bytes(s))
}

fn u64_bei(b: &[u8], i: usize) -> Option<u64> {
    let s: [u8; 8] = b.get(i..i.checked_add(8)?)?.try_into().ok()?;
    Some(u64::from_le_bytes(s))
}

/// `SYSTEM_PROCESS_INFORMATION` (`0x100` bytes) followed by `NumberOfThreads` times `SYSTEM_THREAD_INFORMATION` (`0x50`).
pub mod prozess {
    /// `NextEntryOffset`.
    pub const NAECHSTER: usize = 0;
    /// `NumberOfThreads`.
    pub const FAEDEN: usize = 4;
    /// `CreateTime`.
    pub const START: usize = 32;
    /// `UniqueProcessId`.
    pub const PID: usize = 80;
    /// `InheritedFromUniqueProcessId`.
    pub const ELTERN: usize = 88;
    /// The size of the process part.
    pub const GROESSE: usize = 0x100;
    /// The size of one thread.
    pub const FADEN: usize = 0x50;
    /// `UserTime` of a thread (no criterion since 01.12.2026; kept for the layout).
    pub const FADEN_NUTZERZEIT: usize = 8;
    /// `CreateTime` of a thread (decision of the orchestrator, 02.12.2026): the start time of the one thread, against a forger whose
    /// one thread was made after the loader ran.
    pub const FADEN_CREATE: usize = 16;
    /// `ThreadState` of a thread.
    pub const FADEN_ZUSTAND: usize = 68;
    /// `WaitReason` of a thread.
    pub const FADEN_GRUND: usize = 72;
    /// `KTHREAD_STATE` `Waiting`.
    pub const WARTET: u32 = 5;
    /// `KWAIT_REASON` `Suspended`.
    pub const ANGEHALTEN: u32 = 5;
    /// `KTHREAD_STATE` `Initialized`: before the first run.
    pub const INITIALISIERT: u32 = 0;
    /// `KTHREAD_STATE` `Ready`.
    pub const BEREIT: u32 = 1;
    /// `KTHREAD_STATE` `Running`.
    pub const LAEUFT: u32 = 2;
    /// `ContextSwitches` of a thread.
    pub const FADEN_WECHSEL: usize = 64;
    /// The most context switches of a suspended agent (decision of the orchestrator, 02.12.2026, raised from 4 to 16). A thread made
    /// with `CREATE_SUSPENDED` stands suspended with few switches; under load a real start measured up to 8. The cap is not the barrier
    /// against a forger (the I/O counters are, see [`crate::kern::agent_frisch`]); 16 leaves room for load and lowered the measured
    /// false rejection to 0 of 18000. alt: 4.
    pub const WECHSEL_MAX: u32 = 16;
}

/// A process from the list of `NtQuerySystemInformation` (`SystemProcessInformation`).
///
/// `angehalten` holds when the process has exactly one thread, that thread waits with the reason `Suspended`, and it has at most
/// [`prozess::WECHSEL_MAX`] context switches. That the process never ran code in user mode is checked apart, by its loader
/// (`PEB.Ldr`, [`crate::kern::System::lader_leer`]); the user time is no criterion (decision of the orchestrator, 01.12.2026: it is
/// counted per clock tick, a thread that never ran showed one tick).
#[must_use]
pub fn prozesse(b: &[u8]) -> Option<Vec<Eintrag>> {
    let mut aus = Vec::new();
    let mut i = 0_usize;
    loop {
        // `NextEntryOffset` stands at offset 0 of the entry (`prozess::NAECHSTER`)
        let naechster = usize::try_from(u32_bei(b, i)?).ok()?;
        let faeden = usize::try_from(u32_bei(b, i + prozess::FAEDEN)?).ok()?;
        let pid = u32::try_from(u64_bei(b, i + prozess::PID)?).ok()?;
        let eltern = u32::try_from(u64_bei(b, i + prozess::ELTERN)?).ok()?;
        let start = u64_bei(b, i + prozess::START)?;
        // the whole entry with its threads lies in the buffer, or the list is broken
        let ende = faeden
            .checked_mul(prozess::FADEN)?
            .checked_add(i + prozess::GROESSE)?;
        if ende > b.len() {
            return None;
        }
        // only a process with exactly one thread counts as suspended; that thread stands right after the process part
        let t = i + prozess::GROESSE;
        let erster = if faeden == 1 {
            Some((
                u32_bei(b, t + prozess::FADEN_ZUSTAND)?,
                u32_bei(b, t + prozess::FADEN_GRUND)?,
                u32_bei(b, t + prozess::FADEN_WECHSEL)?,
            ))
        } else {
            None
        };
        // the rule of 30.11.2026 (decision of the orchestrator): suspended is one thread, waiting with the reason `Suspended`, at
        // most `WECHSEL_MAX` context switches (measured with the starter: 1 to 3; a program that suspends itself: 13 and more);
        // without the user time (decision of the orchestrator, 01.12.2026)
        let angehalten = erster.is_some_and(|(z, g, w)| {
            z == prozess::WARTET && g == prozess::ANGEHALTEN && w <= prozess::WECHSEL_MAX
        });
        // before the suspension (decision of the orchestrator, 01.12.2026): `Initialized`, `Ready` or `Running`, at most
        // `WECHSEL_MAX` context switches (measured: `Ready` after 1 switch, `Running` with 0)
        let vor_dem_ersten_lauf = erster.is_some_and(|(z, _, w)| {
            matches!(
                z,
                prozess::INITIALISIERT | prozess::BEREIT | prozess::LAEUFT
            ) && w <= prozess::WECHSEL_MAX
        });
        // the start time and the context switches of the one thread (decision of the orchestrator, 02.12.2026); 0 when not exactly
        // one thread
        let (faden_start, wechsel) = if faeden == 1 {
            (
                u64_bei(b, t + prozess::FADEN_CREATE)?,
                u32_bei(b, t + prozess::FADEN_WECHSEL)?,
            )
        } else {
            (0, 0)
        };
        aus.extend([Eintrag {
            pid,
            eltern,
            start,
            faden_start,
            wechsel,
            angehalten,
            vor_dem_ersten_lauf,
        }]);
        if naechster == 0 {
            return Some(aus);
        }
        // every entry lies after the one before; an offset that does not move on is broken
        if naechster < prozess::GROESSE {
            return None;
        }
        i = i.checked_add(naechster)?;
    }
}

/// The local port of a row of a TCP table: the low 16 bits of `dwLocalPort` in network order.
#[must_use]
pub fn port(feld: u32) -> u16 {
    let [a, b, _, _] = feld.to_le_bytes();
    u16::from_be_bytes([a, b])
}

/// `MIB_TCPTABLE_OWNER_PID`: `dwNumEntries`, then rows of `MIB_TCPROW_OWNER_PID` (24 bytes: state, local address, local port,
/// remote address, remote port, owner). The owners of the listeners on `127.0.0.1` or `0.0.0.0` at `ziel`.
#[must_use]
pub fn hoerer_v4(b: &[u8], ziel: u16) -> Option<Vec<u32>> {
    let n = usize::try_from(u32_bei(b, 0)?).ok()?;
    if n.checked_mul(24)?.checked_add(4)? > b.len() {
        return None;
    }
    let mut aus = Vec::new();
    for r in 0..n {
        let z = 4 + r * 24;
        let adresse = u32_bei(b, z + 4)?.to_le_bytes();
        if port(u32_bei(b, z + 8)?) == ziel && (adresse == [127, 0, 0, 1] || adresse == [0; 4]) {
            aus.extend([u32_bei(b, z + 20)?]);
        }
    }
    Some(aus)
}

/// `MIB_TCP6TABLE_OWNER_PID`: `dwNumEntries`, then rows of `MIB_TCP6ROW_OWNER_PID` (56 bytes: local address 16, scope 4, local
/// port 4, remote address 16, scope 4, remote port 4, state 4, owner 4). The owners of the listeners on `[::1]` or `[::]`.
#[must_use]
pub fn hoerer_v6(b: &[u8], ziel: u16) -> Option<Vec<u32>> {
    let n = usize::try_from(u32_bei(b, 0)?).ok()?;
    if n.checked_mul(56)?.checked_add(4)? > b.len() {
        return None;
    }
    let mut schleife = [0_u8; 16];
    schleife[15] = 1;
    let mut aus = Vec::new();
    for r in 0..n {
        let z = 4 + r * 56;
        let adresse = b.get(z..z + 16)?;
        if port(u32_bei(b, z + 20)?) == ziel && (adresse == schleife || adresse == [0; 16]) {
            aus.extend([u32_bei(b, z + 52)?]);
        }
    }
    Some(aus)
}

/// `MIB_TCP_STATE_ESTAB`: the state of an established connection.
pub const VERBUNDEN: u32 = 5;

/// The owners of the rows of a `MIB_TCPTABLE_OWNER_PID` (all states) that are established connections from `127.0.0.1` port
/// `quelle` to `127.0.0.1` port `ziel` (stage 15, `peer`).
#[must_use]
pub fn verbindungen_v4(b: &[u8], quelle: u16, ziel: u16) -> Option<Vec<u32>> {
    let n = usize::try_from(u32_bei(b, 0)?).ok()?;
    if n.checked_mul(24)?.checked_add(4)? > b.len() {
        return None;
    }
    let schleife = [127, 0, 0, 1];
    let mut aus = Vec::new();
    for r in 0..n {
        let z = 4 + r * 24;
        if u32_bei(b, z)? == VERBUNDEN
            && u32_bei(b, z + 4)?.to_le_bytes() == schleife
            && port(u32_bei(b, z + 8)?) == quelle
            && u32_bei(b, z + 12)?.to_le_bytes() == schleife
            && port(u32_bei(b, z + 16)?) == ziel
        {
            aus.extend([u32_bei(b, z + 20)?]);
        }
    }
    Some(aus)
}

/// The owners of the rows of a `MIB_TCP6TABLE_OWNER_PID` (all states) that are established connections from `[::1]` port
/// `quelle` to `[::1]` port `ziel` (stage 15, `peer`). Remote address at 24, remote port at 44, state at 48.
#[must_use]
pub fn verbindungen_v6(b: &[u8], quelle: u16, ziel: u16) -> Option<Vec<u32>> {
    let n = usize::try_from(u32_bei(b, 0)?).ok()?;
    if n.checked_mul(56)?.checked_add(4)? > b.len() {
        return None;
    }
    let mut schleife = [0_u8; 16];
    schleife[15] = 1;
    let mut aus = Vec::new();
    for r in 0..n {
        let z = 4 + r * 56;
        if u32_bei(b, z + 48)? == VERBUNDEN
            && b.get(z..z + 16)? == schleife
            && port(u32_bei(b, z + 20)?) == quelle
            && b.get(z + 24..z + 40)? == schleife
            && port(u32_bei(b, z + 44)?) == ziel
        {
            aus.extend([u32_bei(b, z + 52)?]);
        }
    }
    Some(aus)
}

/// `JOBOBJECT_BASIC_PROCESS_ID_LIST`: `NumberOfAssignedProcesses`, `NumberOfProcessIdsInList`, then `ULONG_PTR` ids. The ids
/// only if the list is whole (listed equals assigned); otherwise `None`, and the caller asks with a larger buffer.
#[must_use]
pub fn job_pids(b: &[u8]) -> Option<Vec<u32>> {
    let zugewiesen = u32_bei(b, 0)?;
    let gelistet = u32_bei(b, 4)?;
    if gelistet != zugewiesen {
        return None;
    }
    (0..usize::try_from(gelistet).ok()?)
        .map(|i| u32::try_from(u64_bei(b, 8 + i * 8)?).ok())
        .collect()
}

/// `JOBOBJECT_BASIC_ACCOUNTING_INFORMATION` (48 bytes): `ActiveProcesses` at offset 40.
#[must_use]
pub fn aktive(b: &[u8]) -> Option<u32> {
    if b.len() < 48 {
        return None;
    }
    u32_bei(b, 40)
}

/// The size of `JOBOBJECT_EXTENDED_LIMIT_INFORMATION`.
pub const GRENZEN_GROESSE: usize = 144;

/// `JOBOBJECT_EXTENDED_LIMIT_INFORMATION` with only `BasicLimitInformation.LimitFlags` (offset 16) set to `grenzen`.
#[must_use]
pub fn grenzen(grenzen: u32) -> [u8; GRENZEN_GROESSE] {
    let mut b = [0_u8; GRENZEN_GROESSE];
    b[16..20].copy_from_slice(&grenzen.to_le_bytes());
    b
}

/// The input of the hash of the `AppContainer` name: `<user SID>` LF `<folder key>`, as UTF-8.
#[must_use]
pub fn name_eingabe(nutzer: &str, ordner: &str) -> Vec<u8> {
    let mut e = Vec::with_capacity(nutzer.len() + 1 + ordner.len());
    e.extend_from_slice(nutzer.as_bytes());
    e.extend_from_slice(b"\n");
    e.extend_from_slice(ordner.as_bytes());
    e
}

/// The `AppContainer` name: `wb.` and the first 32 small hex characters of the SHA-256 `hash` (35 characters).
#[must_use]
pub fn appcontainer_name(hash: &[u8; 32]) -> String {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut s = String::from("wb.");
    for b in &hash[..16] {
        s.push(char::from(HEX[usize::from(b >> 4)]));
        s.push(char::from(HEX[usize::from(b & 0xf)]));
    }
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    fn setze32(b: &mut [u8], i: usize, w: u32) {
        b[i..i + 4].copy_from_slice(&w.to_le_bytes());
    }

    fn setze64(b: &mut [u8], i: usize, w: u64) {
        b[i..i + 8].copy_from_slice(&w.to_le_bytes());
    }

    /// One process with `faeden` threads, each `(state, reason, user time)`.
    fn prozess_puffer(
        pid: u64,
        eltern: u64,
        start: u64,
        faeden: &[(u32, u32, u64)],
        naechster: u32,
    ) -> Vec<u8> {
        let mut b = vec![0_u8; prozess::GROESSE + faeden.len() * prozess::FADEN];
        setze32(&mut b, prozess::NAECHSTER, naechster);
        setze32(
            &mut b,
            prozess::FAEDEN,
            u32::try_from(faeden.len()).expect("klein"),
        );
        setze64(&mut b, prozess::START, start);
        setze64(&mut b, prozess::PID, pid);
        setze64(&mut b, prozess::ELTERN, eltern);
        for (f, (z, g, zeit)) in faeden.iter().enumerate() {
            let t = prozess::GROESSE + f * prozess::FADEN;
            setze32(&mut b, t + prozess::FADEN_ZUSTAND, *z);
            setze32(&mut b, t + prozess::FADEN_GRUND, *g);
            setze64(&mut b, t + prozess::FADEN_NUTZERZEIT, *zeit);
            // the one thread of the tests starts with the process (difference 0), so it passes the freshness check by default
            setze64(&mut b, t + prozess::FADEN_CREATE, start);
            // a suspended thread has made the one context switch to its suspension; every other none
            let w = u32::from(*z == prozess::WARTET && *g == prozess::ANGEHALTEN);
            setze32(&mut b, t + prozess::FADEN_WECHSEL, w);
        }
        b
    }

    /// The entry of one process with one thread `(state, reason, user time, context switches)`.
    fn ein_faden(zustand: u32, grund: u32, zeit: u64, wechsel: u32) -> Eintrag {
        let mut b = prozess_puffer(1, 2, 3, &[(zustand, grund, zeit)], 0);
        setze32(&mut b, prozess::GROESSE + prozess::FADEN_WECHSEL, wechsel);
        prozesse(&b).expect("Liste").remove(0)
    }

    #[test]
    fn angehalten_nach_der_regel() {
        assert!(ein_faden(5, 5, 0, 1).angehalten);
        assert!(ein_faden(5, 5, 0, 0).angehalten);
        assert!(ein_faden(5, 5, 0, 3).angehalten);
        assert!(ein_faden(5, 5, 0, 4).angehalten);
        assert_eq!(prozess::WECHSEL_MAX, 16);
        // the cap is 16 since 02.12.2026: a real suspended start up to 8 under load, a program that suspends itself (13) still passes
        // the cap but is caught by the loader and the process cycles; above the cap it is not suspended by the rule
        assert!(ein_faden(5, 5, 0, 8).angehalten);
        assert!(ein_faden(5, 5, 0, 13).angehalten);
        assert!(ein_faden(5, 5, 0, 16).angehalten);
        assert!(!ein_faden(5, 5, 0, 17).angehalten);
        // the user time is no criterion: measured, a thread that never ran carried one clock tick (156250 × 100 ns)
        assert!(ein_faden(5, 5, 156_250, 1).angehalten);
        assert!(!ein_faden(1, 0, 0, 0).angehalten);
        assert!(!ein_faden(0, 0, 0, 0).angehalten);
        assert!(!ein_faden(2, 0, 0, 0).angehalten);
        assert!(!ein_faden(5, 6, 0, 1).angehalten);
    }

    #[test]
    fn vor_dem_ersten_lauf_nach_der_regel() {
        assert!(ein_faden(0, 0, 0, 0).vor_dem_ersten_lauf);
        assert!(ein_faden(1, 0, 0, 0).vor_dem_ersten_lauf);
        // measured before the suspension (01.12.2026): `Ready` after 1 switch (reason 31), `Running` with 0
        assert!(ein_faden(1, 31, 0, 1).vor_dem_ersten_lauf);
        assert!(ein_faden(2, 0, 0, 0).vor_dem_ersten_lauf);
        assert!(ein_faden(2, 0, 156_250, 4).vor_dem_ersten_lauf);
        assert!(ein_faden(1, 0, 0, 16).vor_dem_ersten_lauf);
        // more switches than `WECHSEL_MAX`, standby, or waiting: not before the suspension
        assert!(!ein_faden(1, 0, 0, 17).vor_dem_ersten_lauf);
        assert!(!ein_faden(0, 0, 0, 17).vor_dem_ersten_lauf);
        assert!(!ein_faden(3, 0, 0, 0).vor_dem_ersten_lauf);
        assert!(!ein_faden(5, 5, 0, 0).vor_dem_ersten_lauf);
        assert!(!ein_faden(5, 0, 0, 0).vor_dem_ersten_lauf);
    }

    #[test]
    fn die_prozessliste() {
        let mut a = prozess_puffer(4242, 100, 133_000, &[(5, 5, 0)], 0);
        let laenge = u32::try_from(a.len()).expect("klein");
        setze32(&mut a, prozess::NAECHSTER, laenge);
        a.extend(prozess_puffer(100, 50, 132_000, &[(2, 0, 7), (5, 5, 0)], 0));
        let l = prozesse(&a).expect("Liste");
        assert_eq!(
            l,
            [
                Eintrag {
                    pid: 4242,
                    eltern: 100,
                    start: 133_000,
                    faden_start: 133_000,
                    wechsel: 1,
                    angehalten: true,
                    vor_dem_ersten_lauf: false,
                },
                Eintrag {
                    pid: 100,
                    eltern: 50,
                    start: 132_000,
                    faden_start: 0,
                    wechsel: 0,
                    angehalten: false,
                    vor_dem_ersten_lauf: false,
                },
            ]
        );
    }

    #[test]
    fn angehalten_nur_mit_einem_faden_der_nie_lief() {
        let ein = |f: &[(u32, u32, u64)]| {
            prozesse(&prozess_puffer(1, 2, 3, f, 0)).expect("Liste")[0].angehalten
        };
        assert!(ein(&[(5, 5, 0)]));
        // running, or waiting for another reason; user time does not count
        assert!(!ein(&[(2, 5, 0)]));
        assert!(!ein(&[(5, 6, 0)]));
        assert!(ein(&[(5, 5, 1)]));
        // no thread, or two suspended threads
        assert!(!ein(&[]));
        assert!(!ein(&[(5, 5, 0), (5, 5, 0)]));
        let vor = |f: &[(u32, u32, u64)]| {
            prozesse(&prozess_puffer(1, 2, 3, f, 0)).expect("Liste")[0].vor_dem_ersten_lauf
        };
        assert!(vor(&[(0, 0, 0)]));
        assert!(!vor(&[(5, 5, 0)]));
        assert!(vor(&[(1, 0, 0)]));
        assert!(!vor(&[(0, 0, 0), (0, 0, 0)]));
        assert!(!vor(&[]));
    }

    #[test]
    fn eine_kaputte_prozessliste_gilt_nicht() {
        let a = prozess_puffer(1, 2, 3, &[(5, 5, 0)], 0);
        // cut in the thread, cut in the process part
        assert_eq!(prozesse(&a[..a.len() - 1]), None);
        assert_eq!(prozesse(&a[..prozess::GROESSE - 1]), None);
        // an offset that does not move on, or points outside
        let mut b = a.clone();
        setze32(&mut b, prozess::NAECHSTER, 8);
        assert_eq!(prozesse(&b), None);
        let mut b = a.clone();
        setze32(&mut b, prozess::NAECHSTER, 0x200);
        assert_eq!(prozesse(&b), None);
        // exactly the size of the process part moves on
        let mut b = prozess_puffer(1, 2, 3, &[], 0x100);
        b.extend(prozess_puffer(7, 2, 3, &[], 0));
        assert_eq!(prozesse(&b).map(|l| l.len()), Some(2));
        // a pid above 32 bits
        let mut b = a.clone();
        setze64(&mut b, prozess::PID, 1 << 32);
        assert_eq!(prozesse(&b), None);
        let mut b = a;
        setze64(&mut b, prozess::ELTERN, 1 << 32);
        assert_eq!(prozesse(&b), None);
    }

    #[test]
    fn der_port_einer_zeile() {
        // 50101 = 0xC3B5, network order in the low 16 bits
        assert_eq!(port(0x0000_B5C3), 50101);
        assert_eq!(port(0xFFFF_B5C3), 50101);
        assert_eq!(port(0x0000_0100), 1);
    }

    fn zeile4(adresse: [u8; 4], port: u16, pid: u32) -> Vec<u8> {
        let mut z = vec![0_u8; 24];
        setze32(&mut z, 0, 2);
        z[4..8].copy_from_slice(&adresse);
        z[8..10].copy_from_slice(&port.to_be_bytes());
        setze32(&mut z, 20, pid);
        z
    }

    fn zeile6(adresse: [u8; 16], port: u16, pid: u32) -> Vec<u8> {
        let mut z = vec![0_u8; 56];
        z[..16].copy_from_slice(&adresse);
        z[20..22].copy_from_slice(&port.to_be_bytes());
        setze32(&mut z, 52, pid);
        z
    }

    fn tabelle(zeilen: &[Vec<u8>]) -> Vec<u8> {
        let mut b = u32::try_from(zeilen.len())
            .expect("klein")
            .to_le_bytes()
            .to_vec();
        for z in zeilen {
            b.extend(z);
        }
        b
    }

    #[test]
    fn die_hoerer_auf_v4() {
        let b = tabelle(&[
            zeile4([127, 0, 0, 1], 50101, 60),
            zeile4([0, 0, 0, 0], 50101, 61),
            zeile4([192, 168, 1, 2], 50101, 62),
            zeile4([127, 0, 0, 2], 50101, 63),
            zeile4([127, 0, 0, 1], 50102, 64),
        ]);
        assert_eq!(hoerer_v4(&b, 50101), Some(vec![60, 61]));
        assert_eq!(hoerer_v4(&b, 50102), Some(vec![64]));
        assert_eq!(hoerer_v4(&b, 50103), Some(vec![]));
        assert_eq!(hoerer_v4(&b[..b.len() - 1], 50101), None);
        assert_eq!(hoerer_v4(&[], 50101), None);
    }

    fn verbindung4(zustand: u32, von: ([u8; 4], u16), nach: ([u8; 4], u16), pid: u32) -> Vec<u8> {
        let mut z = vec![0_u8; 24];
        setze32(&mut z, 0, zustand);
        z[4..8].copy_from_slice(&von.0);
        z[8..10].copy_from_slice(&von.1.to_be_bytes());
        z[12..16].copy_from_slice(&nach.0);
        z[16..18].copy_from_slice(&nach.1.to_be_bytes());
        setze32(&mut z, 20, pid);
        z
    }

    fn verbindung6(zustand: u32, von: ([u8; 16], u16), nach: ([u8; 16], u16), pid: u32) -> Vec<u8> {
        let mut z = vec![0_u8; 56];
        z[..16].copy_from_slice(&von.0);
        z[20..22].copy_from_slice(&von.1.to_be_bytes());
        z[24..40].copy_from_slice(&nach.0);
        z[44..46].copy_from_slice(&nach.1.to_be_bytes());
        setze32(&mut z, 48, zustand);
        setze32(&mut z, 52, pid);
        z
    }

    #[test]
    fn die_verbindungen_auf_v4() {
        let l = [127, 0, 0, 1];
        let b = tabelle(&[
            verbindung4(VERBUNDEN, (l, 50123), (l, 41001), 4242),
            // the other end of the same connection: the listener side of the caller
            verbindung4(VERBUNDEN, (l, 41001), (l, 50123), 500),
            // another state, another address, another port
            verbindung4(2, (l, 50123), (l, 41001), 60),
            verbindung4(VERBUNDEN, ([127, 0, 0, 2], 50123), (l, 41001), 61),
            verbindung4(VERBUNDEN, (l, 50123), ([10, 0, 0, 1], 41001), 62),
            verbindung4(VERBUNDEN, (l, 50124), (l, 41001), 63),
            verbindung4(VERBUNDEN, (l, 50123), (l, 41002), 64),
        ]);
        assert_eq!(verbindungen_v4(&b, 50123, 41001), Some(vec![4242]));
        assert_eq!(verbindungen_v4(&b, 41001, 50123), Some(vec![500]));
        assert_eq!(verbindungen_v4(&b, 50125, 41001), Some(vec![]));
        assert_eq!(verbindungen_v4(&b[..b.len() - 1], 50123, 41001), None);
        assert_eq!(verbindungen_v4(&[], 50123, 41001), None);
    }

    #[test]
    fn die_verbindungen_auf_v6() {
        let mut l = [0_u8; 16];
        l[15] = 1;
        let mut anders = l;
        anders[0] = 0xfe;
        let b = tabelle(&[
            verbindung6(VERBUNDEN, (l, 50123), (l, 41001), 4242),
            verbindung6(VERBUNDEN, (l, 41001), (l, 50123), 500),
            verbindung6(2, (l, 50123), (l, 41001), 60),
            verbindung6(VERBUNDEN, (anders, 50123), (l, 41001), 61),
            verbindung6(VERBUNDEN, (l, 50123), (anders, 41001), 62),
            verbindung6(VERBUNDEN, ([0; 16], 50123), (l, 41001), 63),
        ]);
        assert_eq!(verbindungen_v6(&b, 50123, 41001), Some(vec![4242]));
        assert_eq!(verbindungen_v6(&b, 41001, 50123), Some(vec![500]));
        assert_eq!(verbindungen_v6(&b[..b.len() - 1], 50123, 41001), None);
    }

    #[test]
    fn die_hoerer_auf_v6() {
        let mut eins = [0_u8; 16];
        eins[15] = 1;
        let mut anders = [0_u8; 16];
        anders[0] = 0xfe;
        anders[15] = 1;
        let b = tabelle(&[
            zeile6(eins, 50101, 60),
            zeile6([0; 16], 50101, 61),
            zeile6(anders, 50101, 62),
            zeile6(eins, 50102, 64),
        ]);
        assert_eq!(hoerer_v6(&b, 50101), Some(vec![60, 61]));
        assert_eq!(hoerer_v6(&b, 50102), Some(vec![64]));
        assert_eq!(hoerer_v6(&b[..b.len() - 1], 50101), None);
    }

    #[test]
    fn die_prozessliste_eines_jobs_nur_ganz() {
        let mut b = vec![0_u8; 8 + 3 * 8];
        setze32(&mut b, 0, 3);
        setze32(&mut b, 4, 3);
        for (i, p) in [4242_u64, 4300, 4301].iter().enumerate() {
            setze64(&mut b, 8 + i * 8, *p);
        }
        assert_eq!(job_pids(&b), Some(vec![4242, 4300, 4301]));
        // fewer listed than assigned: the list is cut
        setze32(&mut b, 4, 2);
        assert_eq!(job_pids(&b), None);
        setze32(&mut b, 0, 2);
        assert_eq!(job_pids(&b), Some(vec![4242, 4300]));
        // the buffer ends before the last id
        setze32(&mut b, 0, 4);
        setze32(&mut b, 4, 4);
        assert_eq!(job_pids(&b), None);
        assert_eq!(job_pids(&[0; 7]), None);
        let mut leer = vec![0_u8; 8];
        setze32(&mut leer, 0, 0);
        assert_eq!(job_pids(&leer), Some(vec![]));
    }

    #[test]
    fn die_aktiven_prozesse_eines_jobs() {
        let mut b = [0_u8; 48];
        setze32(&mut b, 36, 9);
        setze32(&mut b, 40, 2);
        setze32(&mut b, 44, 7);
        assert_eq!(aktive(&b), Some(2));
        assert_eq!(aktive(&b[..47]), None);
    }

    #[test]
    fn die_grenzen_des_jobs() {
        let b = grenzen(0x2000);
        assert_eq!(b.len(), 144);
        assert_eq!(&b[16..20], &[0, 0x20, 0, 0]);
        assert!(b[..16].iter().chain(&b[20..]).all(|x| *x == 0));
    }

    #[test]
    fn der_name_des_appcontainers() {
        assert_eq!(
            name_eingabe("S-1-5-21-1-2-3-1001", "ab"),
            b"S-1-5-21-1-2-3-1001\nab"
        );
        // SHA-256 of "S-1-5-21-1-2-3-1001" LF and 32 times "3f", computed outside the crate (Python hashlib)
        let mut h = [0_u8; 32];
        let hex = "dc0fb32f2f1425a4bcc33e40bc02083eecba29c4c1a1a9d52ef82b7998aa627f";
        for (i, b) in h.iter_mut().enumerate() {
            *b = u8::from_str_radix(&hex[2 * i..2 * i + 2], 16).expect("hex");
        }
        let n = appcontainer_name(&h);
        assert_eq!(n, "wb.dc0fb32f2f1425a4bcc33e40bc02083e");
        assert_eq!(n.len(), 35);
    }
}
