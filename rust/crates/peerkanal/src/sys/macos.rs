//! macOS: the measurement of the second stage at the audit token of the peer (contract `peerkanal`, addendum of 04.12.2026,
//! points 1 to 6; decision of the orchestrator, 16.12.2026: exception E1 extended to macOS). This file is the only place of the
//! crate under Unix with `unsafe`.
//!
//! Rules of this file: every `unsafe` block has a SAFETY comment; every length and every return value is checked; every error
//! is `None`, and the caller refuses on it (fail closed). Every `extern` declaration names the header it follows, read in the
//! SDK `MacOSX27.2.sdk` of the Command Line Tools (SDK version 27.2, read with
//! `DEVELOPER_DIR=/Library/Developer/CommandLineTools xcrun --show-sdk-version`). Calls that `libc` 0.2.191 has come from there:
//! `getsockopt`, `proc_pidinfo`, `proc_bsdinfo`, `fstat`, `getsockname`.

use std::ffi::{c_char, c_int, c_long, c_uint, c_ulong, c_void};
use std::os::fd::{AsRawFd, BorrowedFd};

use crate::fehler::Signatur;

/// `audit_token_t` of `<mach/message.h>`: eight `unsigned int`. Its content is read only through `libbsm`.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[allow(
    dead_code,
    reason = "the kernel writes the field; only libbsm and the tests read it"
)]
pub(crate) struct AuditToken {
    val: [c_uint; 8],
}

/// `struct proc_uniqidentifierinfo` of flavor `PROC_PIDUNIQIDENTIFIERINFO` (17). Not in the SDK: the layout follows
/// `bsd/sys/proc_info_private.h` of xnu (contract `macos-einschluss`, version 2, OPEN F2-6). The size of the answer is checked
/// against the size of this struct (56 bytes); any other size is no measurement.
#[repr(C)]
#[derive(Default)]
#[allow(
    dead_code,
    reason = "the kernel writes every field; only p_idversion and p_uniqueid are read"
)]
#[allow(
    clippy::struct_field_names,
    reason = "the names of `struct proc_uniqidentifierinfo` in xnu, field by field"
)]
struct UniqIdentifierInfo {
    p_uuid: [u8; 16],
    p_uniqueid: u64,
    p_puniqueid: u64,
    p_idversion: i32,
    p_reserve2: u32,
    p_reserve3: u64,
    p_reserve4: u64,
}

/// `PROC_PIDUNIQIDENTIFIERINFO` (private flavor, xnu `bsd/sys/proc_info_private.h`).
const PROC_PIDUNIQIDENTIFIERINFO: c_int = 17;

// `<bsm/libbsm.h>` (SDK 27.2, `usr/include/bsm/libbsm.h`, lines 1548 and 1576), library `libbsm` (`usr/lib/libbsm.tbd`).
#[link(name = "bsm")]
unsafe extern "C" {
    /// `pid_t audit_token_to_pid(audit_token_t atoken);`
    fn audit_token_to_pid(atoken: AuditToken) -> c_int;
    /// `int audit_token_to_pidversion(audit_token_t atoken);`
    fn audit_token_to_pidversion(atoken: AuditToken) -> c_int;
    /// line 1492: `uid_t audit_token_to_euid(audit_token_t atoken);` (`uid_t` is `__uint32_t`)
    fn audit_token_to_euid(atoken: AuditToken) -> u32;
}

// `<libproc.h>` (SDK 27.2, `usr/include/libproc.h`, line 103), part of `libSystem` (`usr/lib/system/libsystem_kernel.tbd`).
// `libc` 0.2.191 does not declare it.
unsafe extern "C" {
    /// `int proc_pidpath_audittoken(audit_token_t *audittoken, void *buffer, uint32_t buffersize);`
    fn proc_pidpath_audittoken(
        audittoken: *mut AuditToken,
        buffer: *mut c_void,
        buffersize: u32,
    ) -> c_int;
}

// libsandbox, part of `libSystem` (`usr/lib/system/libsystem_sandbox.tbd` exports `_sandbox_check_by_audit_token`). Not in a
// header of the SDK; the form follows `sandbox_check` (`rust/crates/dienst/src/sys/macos.rs`) with the token in place of the pid:
// `int sandbox_check_by_audit_token(audit_token_t token, const char *operation, int type, ...);`. Measured in run 4 of the
// containment contract (U2, U6, U7) with an operation; the form without an operation and with type 0 is derived.
unsafe extern "C" {
    fn sandbox_check_by_audit_token(
        token: AuditToken,
        operation: *const c_char,
        filter: c_int,
        ...
    ) -> c_int;
}

/// `CFTypeRef` and the other opaque references of `CoreFoundation` and Security.
type CfRef = *const c_void;
/// `CFIndex` of `<CoreFoundation/CFBase.h>` (line 565: `signed long` on 64-bit targets).
type CfIndex = c_long;
/// `CFTypeID` of `<CoreFoundation/CFBase.h>` (line 562: `unsigned long`).
type CfTypeId = c_ulong;
/// `OSStatus`: `int32_t`, 0 is success.
type OsStatus = i32;

/// An opaque C struct whose address alone is used (`CFDictionaryKeyCallBacks`, `CFDictionaryValueCallBacks`).
#[repr(C)]
struct Opak {
    _nie: [u8; 0],
}

// CoreFoundation (SDK 27.2, `System/Library/Frameworks/CoreFoundation.framework/Headers/`): only what the two calls of Security
// need to build their argument and to read their answer.
#[link(name = "CoreFoundation", kind = "framework")]
unsafe extern "C" {
    /// `CFDictionary.h`: `const CFDictionaryKeyCallBacks kCFTypeDictionaryKeyCallBacks;`
    static kCFTypeDictionaryKeyCallBacks: Opak;
    /// `CFDictionary.h`: `const CFDictionaryValueCallBacks kCFTypeDictionaryValueCallBacks;`
    static kCFTypeDictionaryValueCallBacks: Opak;
    /// `CFData.h` line 25: `CFDataRef CFDataCreate(CFAllocatorRef allocator, const UInt8 *bytes, CFIndex length);`
    fn CFDataCreate(allocator: CfRef, bytes: *const u8, length: CfIndex) -> CfRef;
    /// `CFString.h` line 186: `CFStringRef CFStringCreateWithBytes(CFAllocatorRef alloc, const UInt8 *bytes, CFIndex numBytes,
    /// CFStringEncoding encoding, Boolean isExternalRepresentation);`
    fn CFStringCreateWithBytes(
        alloc: CfRef,
        bytes: *const u8,
        num_bytes: CfIndex,
        encoding: u32,
        is_external_representation: u8,
    ) -> CfRef;
    /// `CFDictionary.h` line 284: `CFDictionaryRef CFDictionaryCreate(CFAllocatorRef allocator, const void **keys,
    /// const void **values, CFIndex numValues, const CFDictionaryKeyCallBacks *keyCallBacks,
    /// const CFDictionaryValueCallBacks *valueCallBacks);`
    fn CFDictionaryCreate(
        allocator: CfRef,
        keys: *const CfRef,
        values: *const CfRef,
        num_values: CfIndex,
        key_callbacks: *const Opak,
        value_callbacks: *const Opak,
    ) -> CfRef;
    /// `CFDictionary.h` line 514: `const void *CFDictionaryGetValue(CFDictionaryRef theDict, const void *key);`
    fn CFDictionaryGetValue(dict: CfRef, key: CfRef) -> CfRef;
    /// `CFBase.h` line 772: `CFTypeID CFGetTypeID(CFTypeRef cf);`
    fn CFGetTypeID(cf: CfRef) -> CfTypeId;
    /// `CFNumber.h` line 64: `CFTypeID CFNumberGetTypeID(void);`
    fn CFNumberGetTypeID() -> CfTypeId;
    /// `CFData.h` line 22: `CFTypeID CFDataGetTypeID(void);`
    fn CFDataGetTypeID() -> CfTypeId;
    /// `CFString.h` line 128: `CFTypeID CFStringGetTypeID(void);`
    fn CFStringGetTypeID() -> CfTypeId;
    /// `CFNumber.h` line 105: `Boolean CFNumberGetValue(CFNumberRef number, CFNumberType theType, void *valuePtr);`
    fn CFNumberGetValue(number: CfRef, the_type: CfIndex, value_ptr: *mut c_void) -> u8;
    /// `CFData.h` line 41: `CFIndex CFDataGetLength(CFDataRef theData);`
    fn CFDataGetLength(data: CfRef) -> CfIndex;
    /// `CFData.h` line 44: `const UInt8 *CFDataGetBytePtr(CFDataRef theData);`
    fn CFDataGetBytePtr(data: CfRef) -> *const u8;
    /// `CFString.h` line 294: `Boolean CFStringGetCString(CFStringRef theString, char *buffer, CFIndex bufferSize,
    /// CFStringEncoding encoding);`
    fn CFStringGetCString(
        string: CfRef,
        buffer: *mut c_char,
        buffer_size: CfIndex,
        encoding: u32,
    ) -> u8;
    /// `CFBase.h` line 781: `void CFRelease(CFTypeRef cf);`
    fn CFRelease(cf: CfRef);
}

/// `kCFNumberSInt64Type` (`CFNumber.h` line 36).
const CF_NUMBER_SINT64: CfIndex = 4;
/// `kCFStringEncodingUTF8` (`CFString.h` line 113).
const CF_STRING_UTF8: u32 = 0x0800_0100;

// Security (SDK 27.2, `System/Library/Frameworks/Security.framework/Headers/SecCode.h`).
#[link(name = "Security", kind = "framework")]
unsafe extern "C" {
    /// line 127: `extern const CFStringRef kSecGuestAttributeAudit;`
    static kSecGuestAttributeAudit: CfRef;
    /// line 503: `extern const CFStringRef kSecCodeInfoIdentifier;`
    static kSecCodeInfoIdentifier: CfRef;
    /// line 511: `extern const CFStringRef kSecCodeInfoStatus;`
    static kSecCodeInfoStatus: CfRef;
    /// line 512: `extern const CFStringRef kSecCodeInfoTeamIdentifier;`
    static kSecCodeInfoTeamIdentifier: CfRef;
    /// line 516: `extern const CFStringRef kSecCodeInfoUnique;`
    static kSecCodeInfoUnique: CfRef;
    /// line 189: `OSStatus SecCodeCopyGuestWithAttributes(SecCodeRef host, CFDictionaryRef attributes, SecCSFlags flags,
    /// SecCodeRef *guest);` (`SecCSFlags` is `uint32_t`, `CSCommon.h` line 252)
    fn SecCodeCopyGuestWithAttributes(
        host: CfRef,
        attributes: CfRef,
        flags: u32,
        guest: *mut CfRef,
    ) -> OsStatus;
    /// line 528: `OSStatus SecCodeCopySigningInformation(SecStaticCodeRef code, SecCSFlags flags,
    /// CFDictionaryRef *information);`
    fn SecCodeCopySigningInformation(code: CfRef, flags: u32, information: *mut CfRef) -> OsStatus;
    /// line 237: `OSStatus SecCodeCheckValidity(SecCodeRef code, SecCSFlags flags, SecRequirementRef requirement);`
    /// (`requirement` may be null)
    fn SecCodeCheckValidity(code: CfRef, flags: u32, requirement: CfRef) -> OsStatus;
    /// `SecRequirement.h` line 87: `OSStatus SecRequirementCreateWithString(CFStringRef text, SecCSFlags flags,
    /// SecRequirementRef *requirement);`
    fn SecRequirementCreateWithString(text: CfRef, flags: u32, requirement: *mut CfRef)
    -> OsStatus;
}

/// `kSecCSSigningInformation` (`1 << 1`) and `kSecCSDynamicInformation` (`1 << 3`), `SecCode.h` lines 470 and 472.
const SEC_CS_SIGNING_UND_DYNAMIC: u32 = (1 << 1) | (1 << 3);
// `CS_VALID`, `CS_RUNTIME`, `CS_GET_TASK_ALLOW`, `CS_DEBUGGED`: the bits of the dynamic status (contract, addendum of
// 04.12.2026, point 5), one source with the role check (xnu `osfmk/kern/cs_blobs.h`, not in the SDK).
use crate::rolle::{CS_DEBUGGED, CS_GET_TASK_ALLOW, CS_RUNTIME, CS_VALID};

/// The audit token of the other end of a connected Unix socket (`getsockopt` with `SOL_LOCAL` and `LOCAL_PEERTOKEN`,
/// `<sys/un.h>` lines 85 and 93). `None` when the call fails or gives another length (measured U4: the client ended).
pub(crate) fn token(fd: BorrowedFd<'_>) -> Option<AuditToken> {
    let mut t = AuditToken::default();
    let groesse = libc::socklen_t::try_from(size_of::<AuditToken>()).ok()?;
    let mut laenge = groesse;
    // SAFETY: `t` and `laenge` live for the call and are written only up to `laenge` bytes, which is the size of `t`; the
    // descriptor is borrowed and stays open during the call.
    let r = unsafe {
        libc::getsockopt(
            fd.as_raw_fd(),
            libc::SOL_LOCAL,
            libc::LOCAL_PEERTOKEN,
            (&raw mut t).cast(),
            &raw mut laenge,
        )
    };
    (r == 0 && laenge == groesse).then_some(t)
}

/// pid and pidversion of the token, read through `libbsm`.
pub(crate) fn pid_und_version(t: AuditToken) -> Option<(u32, u32)> {
    // SAFETY: both functions read only the token passed by value and write no memory.
    let (pid, version) = unsafe { (audit_token_to_pid(t), audit_token_to_pidversion(t)) };
    Some((u32::try_from(pid).ok()?, u32::try_from(version).ok()?))
}

/// The effective uid of the process of the token, read through `libbsm`.
pub(crate) fn euid(t: AuditToken) -> u32 {
    // SAFETY: the function reads only the token passed by value and writes no memory.
    unsafe { audit_token_to_euid(t) }
}

/// Whether the descriptor number `fd` of the own process is a socket of the family `AF_UNIX` (the start check of a role
/// program; decision of the orchestrator, 16.12.2026, M1 point 2). `fstat` gives the kind (`S_IFSOCK`), `getsockname` the
/// family. `Some(false)` for another kind, another family or a closed number (`EBADF`); `None` when a measurement fails, and
/// the caller refuses on it. The number is only passed as an integer: no `BorrowedFd`, no ownership, a closed number is no
/// undefined behaviour.
pub(crate) fn unix_socket(fd: c_int) -> Option<bool> {
    // SAFETY: `stat` holds only integers; all bits zero is a valid value.
    let mut st: libc::stat = unsafe { std::mem::zeroed() };
    // SAFETY: `fstat` writes at most one `stat` into `st`, which lives for the call; a number that is not open gives `EBADF`.
    let r = unsafe { libc::fstat(fd, &raw mut st) };
    if r != 0 {
        let fehler = std::io::Error::last_os_error().raw_os_error();
        return (fehler == Some(libc::EBADF)).then_some(false);
    }
    if st.st_mode & libc::S_IFMT != libc::S_IFSOCK {
        return Some(false);
    }
    // SAFETY: `sockaddr_storage` holds only integers; all bits zero is a valid value.
    let mut adresse: libc::sockaddr_storage = unsafe { std::mem::zeroed() };
    let groesse = libc::socklen_t::try_from(size_of::<libc::sockaddr_storage>()).ok()?;
    let mut laenge = groesse;
    // SAFETY: `getsockname` writes at most `laenge` bytes into `adresse`; `laenge` is the size of `adresse`, both live for
    // the call.
    let r = unsafe { libc::getsockname(fd, (&raw mut adresse).cast(), &raw mut laenge) };
    // the family sits in the second byte (`sa_len`, `sa_family`); a shorter answer is no measurement
    if r != 0 || laenge < 2 || laenge > groesse {
        return None;
    }
    Some(c_int::from(adresse.ss_family) == libc::AF_UNIX)
}

/// pid and pidversion of the token at the connection now (`LOCAL_PEERTOKEN` again): the process that sent or received last
/// (measured by the orchestrator on macOS 27.2.1: token and `LOCAL_PEERPID` follow the last sender; an `exec` keeps the pid
/// and changes the pidversion). `None` when there is no token.
pub(crate) fn token_jetzt(fd: BorrowedFd<'_>) -> Option<(u32, u32)> {
    pid_und_version(token(fd)?)
}

/// What `proc_pidinfo` says about the pid now.
pub(crate) enum Pidversion {
    /// No process has the pid (`ESRCH`).
    KeinProzess,
    /// The pidversion (`p_idversion`) and the unique id (`p_uniqueid`, never given twice while the system runs) of the
    /// process of the pid.
    Ist(u32, u64),
    /// Any other error or an answer of another size.
    Unbekannt,
}

/// `p_idversion` and `p_uniqueid` of the process of the pid now (`proc_pidinfo` with `PROC_PIDUNIQIDENTIFIERINFO`; derived
/// from xnu: readable for a process of another uid, unlike `PROC_PIDTBSDINFO`).
pub(crate) fn pidversion(pid: u32) -> Pidversion {
    let Ok(pid) = c_int::try_from(pid) else {
        return Pidversion::Unbekannt;
    };
    let mut info = UniqIdentifierInfo::default();
    let Ok(groesse) = c_int::try_from(size_of::<UniqIdentifierInfo>()) else {
        return Pidversion::Unbekannt;
    };
    // SAFETY: the buffer is `info` with exactly `groesse` bytes; the kernel writes at most `groesse` bytes into it.
    let r = unsafe {
        libc::proc_pidinfo(
            pid,
            PROC_PIDUNIQIDENTIFIERINFO,
            0,
            (&raw mut info).cast(),
            groesse,
        )
    };
    if r == groesse {
        return u32::try_from(info.p_idversion).map_or(Pidversion::Unbekannt, |v| {
            Pidversion::Ist(v, info.p_uniqueid)
        });
    }
    if r == 0 && std::io::Error::last_os_error().raw_os_error() == Some(libc::ESRCH) {
        return Pidversion::KeinProzess;
    }
    Pidversion::Unbekannt
}

/// The start time of the process of the pid in microseconds since 1970 (`proc_pidinfo` with `PROC_PIDTBSDINFO`,
/// `<sys/proc_info.h>` line 723).
pub(crate) fn startzeit(pid: u32) -> Option<u64> {
    let pid = c_int::try_from(pid).ok()?;
    // SAFETY: `proc_bsdinfo` is plain data of integers and arrays; all bits zero is a valid value.
    let mut info: libc::proc_bsdinfo = unsafe { std::mem::zeroed() };
    let groesse = c_int::try_from(size_of::<libc::proc_bsdinfo>()).ok()?;
    // SAFETY: the buffer is `info` with exactly `groesse` bytes; the kernel writes at most `groesse` bytes into it.
    let r = unsafe {
        libc::proc_pidinfo(
            pid,
            libc::PROC_PIDTBSDINFO,
            0,
            (&raw mut info).cast(),
            groesse,
        )
    };
    if r != groesse || info.pbi_start_tvusec >= 1_000_000 {
        return None;
    }
    info.pbi_start_tvsec
        .checked_mul(1_000_000)?
        .checked_add(info.pbi_start_tvusec)
}

/// The program path at the token (`proc_pidpath_audittoken`); it fails when the pidversion no longer fits.
pub(crate) fn programm(t: AuditToken) -> Option<String> {
    let mut t = t;
    let mut puffer = vec![0u8; 4096];
    let groesse = u32::try_from(puffer.len()).ok()?;
    // SAFETY: `t` and `puffer` live for the call; the kernel writes at most `groesse` bytes, the length of `puffer`.
    let r = unsafe { proc_pidpath_audittoken(&raw mut t, puffer.as_mut_ptr().cast(), groesse) };
    let n = usize::try_from(r)
        .ok()
        .filter(|n| (1..=puffer.len()).contains(n))?;
    puffer.truncate(n);
    // the answer may carry its NUL
    if puffer.last() == Some(&0) {
        puffer.pop();
    }
    String::from_utf8(puffer)
        .ok()
        .filter(|p| p.starts_with('/'))
}

/// The sandbox flag at the token: `Some(true)` under Seatbelt, `Some(false)` without, `None` without an answer.
pub(crate) fn sandbox(t: AuditToken) -> Option<bool> {
    // SAFETY: the call reads the token by value, a null pointer for "no operation" and the filter type 0
    // (`SANDBOX_FILTER_NONE`), which reads no further argument; it writes no memory of this process.
    let r = unsafe { sandbox_check_by_audit_token(t, std::ptr::null(), 0) };
    match r {
        0 => Some(false),
        1 => Some(true),
        _ => None,
    }
}

/// Owns one reference of `CoreFoundation` and releases it at the end.
struct Cf(CfRef);

impl Cf {
    fn neu(r: CfRef) -> Option<Self> {
        (!r.is_null()).then_some(Self(r))
    }
}

impl Drop for Cf {
    fn drop(&mut self) {
        // SAFETY: `self.0` is a reference this value owns (made by a Create or Copy call, never null) and is released once.
        unsafe { CFRelease(self.0) };
    }
}

/// The value of a key of a dictionary of Security, when it has the expected type. The value is borrowed from the dictionary.
fn wert(dict: &Cf, key: CfRef, typ: CfTypeId) -> Option<CfRef> {
    // SAFETY: `dict` is a live dictionary and `key` a constant string of Security; the answer is borrowed (Get rule).
    let v = unsafe { CFDictionaryGetValue(dict.0, key) };
    // SAFETY: `v` is a live object of the dictionary.
    (!v.is_null() && unsafe { CFGetTypeID(v) } == typ).then_some(v)
}

/// The bytes as lowercase hex, two digits each.
fn hex(bytes: &[u8]) -> String {
    const ZIFFERN: &[u8; 16] = b"0123456789abcdef";
    let mut s = String::with_capacity(bytes.len() * 2);
    for b in bytes {
        s.push(char::from(ZIFFERN[usize::from(b >> 4)]));
        s.push(char::from(ZIFFERN[usize::from(b & 0xf)]));
    }
    s
}

/// The text of a string of `CoreFoundation` as UTF-8, `None` when it does not fit into 1024 bytes.
fn text(v: CfRef) -> Option<String> {
    let mut puffer = vec![0u8; 1024];
    let groesse = CfIndex::try_from(puffer.len()).ok()?;
    // SAFETY: `v` is a live string; the call writes at most `groesse` bytes, the length of `puffer`, with the NUL.
    let ok = unsafe { CFStringGetCString(v, puffer.as_mut_ptr().cast(), groesse, CF_STRING_UTF8) };
    if ok == 0 {
        return None;
    }
    let n = puffer.iter().position(|b| *b == 0)?;
    puffer.truncate(n);
    String::from_utf8(puffer).ok()
}

/// `SecCodeCheckValidity` of the running code, with the requirement or without one: `true` only for status 0.
fn gueltig(gast: &Cf, anforderung: Option<&Cf>) -> bool {
    let anforderung = anforderung.map_or(std::ptr::null(), |a| a.0);
    // SAFETY: `gast` is a live code object, the flags are 0, and the requirement is null or a live requirement object;
    // the call writes no memory of this process. Both objects are local to this thread.
    unsafe { SecCodeCheckValidity(gast.0, 0, anforderung) == 0 }
}

/// The requirement `cdhash H"<cdhash>"` (`SecRequirementCreateWithString`). The cdhash is 40 small hex characters made by
/// [`hex`], so the text holds nothing else.
fn anforderung_cdhash(cdhash: &str) -> Option<Cf> {
    if cdhash.len() != 40 || !cdhash.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    let text = format!("cdhash H\"{cdhash}\"");
    let laenge = CfIndex::try_from(text.len()).ok()?;
    // SAFETY: the bytes of `text` are read for `laenge` bytes, its length; CFString copies them (not external).
    let s = Cf::neu(unsafe {
        CFStringCreateWithBytes(std::ptr::null(), text.as_ptr(), laenge, CF_STRING_UTF8, 0)
    })?;
    let mut r: CfRef = std::ptr::null();
    // SAFETY: a live string, flags 0, and `r` lives for the call; on success one reference is handed over, which `Cf`
    // releases.
    let status = unsafe { SecRequirementCreateWithString(s.0, 0, &raw mut r) };
    if status != 0 {
        return None;
    }
    Cf::neu(r)
}

/// The code signature of the process of the token, checked against the running code (decision of the orchestrator,
/// 16.12.2026, M2 of the review):
/// 1. `SecCodeCopyGuestWithAttributes` with `kSecGuestAttributeAudit` finds the running code of the token.
/// 2. `SecCodeCheckValidity` without a requirement, before the signing information is read: the static code on disk
///    matches the running code (`SecCode.h`: only after a successful check is the information valid).
/// 3. `SecCodeCopySigningInformation` with signing and dynamic information: identifier, team id, dynamic status and the
///    cdhash of the static code (`kSecCodeInfoUnique`).
/// 4. `SecCodeCheckValidity` with the requirement `cdhash H"<cdhash>"`: the running code has exactly the cdhash just read,
///    even when the file was replaced between 2 and 3.
///
/// `None` when a step fails, a check refuses, or a value is missing or of another type; only the team id may be missing
/// (`team_id` `None`, ad-hoc signature). The team id is read, not checked against a certificate chain: it must never decide.
pub(crate) fn signatur(t: AuditToken) -> Option<Signatur> {
    let gast = gast(t)?;
    if !gueltig(&gast, None) {
        return None;
    }
    let mut info: CfRef = std::ptr::null();
    // SAFETY: a live code object, fixed flags, and `info` lives for the call; on success one reference is handed over.
    let s =
        unsafe { SecCodeCopySigningInformation(gast.0, SEC_CS_SIGNING_UND_DYNAMIC, &raw mut info) };
    if s != 0 {
        return None;
    }
    signatur_lesen(&gast, &Cf::neu(info)?)
}

/// The running code of the token (`SecCodeCopyGuestWithAttributes` with `kSecGuestAttributeAudit`), `None` when the system
/// finds none.
fn gast(t: AuditToken) -> Option<Cf> {
    let laenge = CfIndex::try_from(size_of::<AuditToken>()).ok()?;
    // SAFETY: the bytes of `t` are read for `laenge` bytes, its size; CFData copies them.
    let daten = Cf::neu(unsafe { CFDataCreate(std::ptr::null(), (&raw const t).cast(), laenge) })?;
    // SAFETY: the key is a constant of Security; reading an extern static of type pointer is a plain load.
    let schluessel = [unsafe { kSecGuestAttributeAudit }];
    let werte = [daten.0];
    // SAFETY: keys and values are two arrays of one live object each; the callbacks of CFType retain both, and their
    // addresses are statics of CoreFoundation.
    let attribute = Cf::neu(unsafe {
        CFDictionaryCreate(
            std::ptr::null(),
            schluessel.as_ptr(),
            werte.as_ptr(),
            1,
            &raw const kCFTypeDictionaryKeyCallBacks,
            &raw const kCFTypeDictionaryValueCallBacks,
        )
    })?;
    let mut gast: CfRef = std::ptr::null();
    // SAFETY: no host (null: the system finds the guest), a live dictionary, flags 0, and `gast` lives for the call; on
    // success the call hands over one reference, which `Cf` releases.
    let s =
        unsafe { SecCodeCopyGuestWithAttributes(std::ptr::null(), attribute.0, 0, &raw mut gast) };
    if s != 0 {
        return None;
    }
    Cf::neu(gast)
}

/// The values of the signing information of a code that passed the first check (rest of [`signatur`]).
fn signatur_lesen(gast: &Cf, info: &Cf) -> Option<Signatur> {
    // SAFETY: the type ids are plain calls without arguments.
    let (zahl_typ, daten_typ, text_typ) =
        unsafe { (CFNumberGetTypeID(), CFDataGetTypeID(), CFStringGetTypeID()) };
    // SAFETY: the keys are constants of Security; reading an extern static of type pointer is a plain load.
    let (k_status, k_unique, k_kennung, k_team) = unsafe {
        (
            kSecCodeInfoStatus,
            kSecCodeInfoUnique,
            kSecCodeInfoIdentifier,
            kSecCodeInfoTeamIdentifier,
        )
    };
    let status = {
        let n = wert(info, k_status, zahl_typ)?;
        let mut v: i64 = 0;
        // SAFETY: `n` is a live number; the call writes one `i64` into `v`.
        let ok = unsafe { CFNumberGetValue(n, CF_NUMBER_SINT64, (&raw mut v).cast()) };
        if ok == 0 {
            return None;
        }
        u32::try_from(v).ok()?
    };
    let cdhash = {
        let d = wert(info, k_unique, daten_typ)?;
        // SAFETY: `d` is a live data object.
        let n = usize::try_from(unsafe { CFDataGetLength(d) }).ok()?;
        if n != 20 {
            return None;
        }
        // SAFETY: `d` is a live data object; its byte pointer is valid for `n` bytes while the dictionary lives.
        let p = unsafe { CFDataGetBytePtr(d) };
        if p.is_null() {
            return None;
        }
        // SAFETY: `p` points to `n` bytes of `d`, which `info` keeps alive until the end of this block.
        let bytes = unsafe { std::slice::from_raw_parts(p, n) };
        hex(bytes)
    };
    if !gueltig(gast, Some(&anforderung_cdhash(&cdhash)?)) {
        return None;
    }
    let kennung = text(wert(info, k_kennung, text_typ)?)?;
    let team_id = match wert(info, k_team, text_typ) {
        None => None,
        Some(v) => Some(text(v)?),
    };
    Some(Signatur {
        kennung,
        team_id,
        gueltig: status & CS_VALID != 0,
        cdhash,
        runtime: status & CS_RUNTIME != 0,
        debugbar: status & (CS_GET_TASK_ALLOW | CS_DEBUGGED) != 0,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::fd::AsFd;
    use std::os::unix::net::UnixStream;

    /// One account (measured U1 of run 4 for the calls in C): the token of the own end of a socket pair names this process;
    /// its pidversion is the one of the process; start time, program path, signature and sandbox flag are readable.
    #[test]
    fn das_token_der_gegenseite_nennt_diesen_prozess() {
        let (a, _b) = UnixStream::pair().expect("pair");
        let t = token(a.as_fd()).expect("token");
        let (pid, version) = pid_und_version(t).expect("pid");
        assert_eq!(pid, std::process::id());
        assert_eq!(euid(t), rustix::process::geteuid().as_raw());
        assert_eq!(token_jetzt(a.as_fd()), Some((pid, version)));
        assert!(matches!(pidversion(pid), Pidversion::Ist(v, u) if v == version && u > 0));
        let start = startzeit(pid).expect("startzeit");
        assert!(start > 1_600_000_000_000_000, "{start}");
        let exe = std::env::current_exe()
            .expect("exe")
            .canonicalize()
            .expect("canon");
        let p = programm(t).expect("programm");
        assert_eq!(std::path::Path::new(&p).canonicalize().expect("canon"), exe);
        assert_eq!(sandbox(t), Some(false));
        let s = signatur(t).expect("signatur");
        assert_eq!(s.cdhash.len(), 40);
        assert!(
            s.cdhash
                .bytes()
                .all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase())
        );
        assert!(s.gueltig);
        // a test program is signed by the linker only: no hardened runtime
        assert!(!s.runtime);
    }

    /// A pid no process has: no pidversion and no start time; a token with another pidversion gives no program path.
    #[test]
    fn ohne_prozess_keine_werte() {
        assert!(matches!(
            pidversion(99_999_999),
            Pidversion::KeinProzess | Pidversion::Unbekannt
        ));
        assert!(!matches!(pidversion(u32::MAX), Pidversion::Ist(..)));
        assert_eq!(startzeit(99_999_999), None);
        let (a, _b) = UnixStream::pair().expect("pair");
        let mut t = token(a.as_fd()).expect("token");
        // the pidversion of this process plus one: the token names no living process (the index 7 is the pidversion,
        // which the test reads back through libbsm)
        let (_, version) = pid_und_version(t).expect("pid");
        t.val[7] = t.val[7].wrapping_add(1);
        assert_eq!(pid_und_version(t).map(|p| p.1), version.checked_add(1));
        assert_eq!(programm(t), None);
    }

    /// The requirement takes only a cdhash of 40 hex characters; the running code of this process passes the check with its
    /// own cdhash and fails it with another one.
    #[test]
    fn die_anforderung_bindet_den_cdhash() {
        assert!(anforderung_cdhash(&"a".repeat(39)).is_none());
        assert!(anforderung_cdhash("\" or anchor apple or \"0123456789abcdef0123").is_none());
        let (a, _b) = UnixStream::pair().expect("pair");
        let t = token(a.as_fd()).expect("token");
        let eigen = signatur(t).expect("signatur").cdhash;
        let fremd: String = eigen
            .chars()
            .map(|c| if c == '0' { '1' } else { '0' })
            .collect();
        let gast = gast(t).expect("guest");
        assert!(gueltig(&gast, None));
        assert!(gueltig(
            &gast,
            Some(&anforderung_cdhash(&eigen).expect("own"))
        ));
        assert!(!gueltig(
            &gast,
            Some(&anforderung_cdhash(&fremd).expect("other"))
        ));
    }

    /// A socket that is not connected has no token.
    #[test]
    fn ohne_verbindung_kein_token() {
        let o = std::env::temp_dir().join(format!("pkt{}", std::process::id()));
        let _ = std::fs::remove_file(&o);
        let h = std::os::unix::net::UnixListener::bind(&o).expect("bind");
        assert_eq!(token(h.as_fd()), None);
        drop(h);
        let _ = std::fs::remove_file(&o);
    }
}
