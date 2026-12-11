//! Windows: the calls of the filter engine (`fwpuclnt.dll` in System32) for the network limit per `AppContainer` SID (contract
//! `windows-einschluss`, addendum "Netzgrenze je AppContainer-SID (Schritt N1)", point 12). Every decision stands in
//! [`crate::wfp`], which every system builds; this file holds only the calls, each with its `SAFETY`.
//!
//! Rules of the module, as in `sys/einrichten_windows.rs`: the handle of the engine goes into an owner at once
//! ([`Filterengine`]), every memory of the system is freed in the function that got it (`FwpmFreeMemory0`), and nothing of the
//! system outlives the call it came from. The values of the declarations are those of the Windows SDK (`fwpmu.h`,
//! `fwpmtypes.h`, `fwptypes.h`), checked against `windows-sys` 0.61.2, the package in the graph of this workspace.
//!
//! Two handles, not one (decision E-7): handle A without a flag carries the lasting provider, the lasting sublayer and the
//! lasting blocks; handle B with `FWPM_SESSION_FLAG_DYNAMIC` carries only the permissions of a run, which fall with the process
//! of the service. A delete in a dynamic session meets no object of another session
//! (`FWP_E_DYNAMIC_SESSION_IN_PROGRESS`), so the lasting objects are laid and deleted over handle A alone.

// The seam into `kern.rs` comes with the next step (N1c); until then no caller of the crate uses these calls.
#![allow(dead_code)]

use std::ffi::c_void;

use winsys::Sid;

use crate::wfp::{
    self, Aktion, Bedingung, Eigen, Engine, Familie, Filter, Gefunden, Kennung, Lebensdauer,
    Vergleich, Wert,
};

type Handle = *mut c_void;

// The filter engine. `raw-dylib`, as in `sys/einrichten_windows.rs`: no import library is needed. The signatures of
// `FwpmEngineOpen0`, `FwpmEngineClose0` and `FwpmFreeMemory0` are those of that file (one signature per module).
#[link(name = "fwpuclnt", kind = "raw-dylib")]
unsafe extern "system" {
    // `sitzung` is a `*const c_void`, not a `*const Sitzung0`: `sys/einrichten_windows.rs` declares this function with that
    // type, and two declarations of one name must match in the crate (`clashing_extern_declarations`). The call below hands
    // the address of its own `FWPM_SESSION0`.
    fn FwpmEngineOpen0(
        server: *const u16,
        authn: u32,
        identitaet: *const c_void,
        sitzung: *const c_void,
        engine: *mut Handle,
    ) -> u32;
    fn FwpmEngineClose0(engine: Handle) -> u32;
    fn FwpmFreeMemory0(speicher: *mut *mut c_void);
    fn FwpmTransactionBegin0(engine: Handle, flags: u32) -> u32;
    fn FwpmTransactionCommit0(engine: Handle) -> u32;
    fn FwpmTransactionAbort0(engine: Handle) -> u32;
    fn FwpmProviderAdd0(engine: Handle, provider: *const Provider0, sd: *const c_void) -> u32;
    fn FwpmProviderGetByKey0(
        engine: Handle,
        schluessel: *const Guid,
        provider: *mut *mut Provider0,
    ) -> u32;
    fn FwpmSubLayerAdd0(engine: Handle, sublayer: *const Sublayer0, sd: *const c_void) -> u32;
    fn FwpmSubLayerGetByKey0(
        engine: Handle,
        schluessel: *const Guid,
        sublayer: *mut *mut Sublayer0,
    ) -> u32;
    fn FwpmFilterAdd0(
        engine: Handle,
        filter: *const Filter0,
        sd: *const c_void,
        kennung: *mut u64,
    ) -> u32;
    fn FwpmFilterDeleteByKey0(engine: Handle, schluessel: *const Guid) -> u32;
    // `einrichten_windows.rs` declares the same two functions with its own Rust types for the template and the
    // filter entry. Both point to the same C structures (FWPM_FILTER_ENUM_TEMPLATE0, FWPM_FILTER0); only the
    // pointee types differ, the call ABI is the same. One shared declaration follows when both files are merged.
    #[allow(clashing_extern_declarations)]
    fn FwpmFilterCreateEnumHandle0(
        engine: Handle,
        vorlage: *const Vorlage0,
        aufzaehlung: *mut Handle,
    ) -> u32;
    #[allow(clashing_extern_declarations)]
    fn FwpmFilterEnum0(
        engine: Handle,
        aufzaehlung: Handle,
        hoechstens: u32,
        eintraege: *mut *mut *mut Filter0,
        anzahl: *mut u32,
    ) -> u32;
    fn FwpmFilterDestroyEnumHandle0(engine: Handle, aufzaehlung: Handle) -> u32;
    // only the measurement in the VM reads a layer: it checks the identifier of the condition `ALE_PACKAGE_ID` against the
    // fields the system itself names (decision E-15, risk R-1).
    fn FwpmLayerGetByKey0(
        engine: Handle,
        schluessel: *const Guid,
        schicht: *mut *mut Schicht0,
    ) -> u32;
}

// The randomness of the system for the key of a filter (decision E-2). `ProcessPrng` of `bcryptprimitives.dll` is the call
// Microsoft names for a process that wants random bytes; `raw-dylib` again needs no import library and no new package.
#[link(name = "bcryptprimitives", kind = "raw-dylib")]
unsafe extern "system" {
    fn ProcessPrng(puffer: *mut u8, bytes: usize) -> i32;
}

/// `GUID`.
#[repr(C)]
#[derive(Clone, Copy, PartialEq, Eq)]
struct Guid {
    d1: u32,
    d2: u16,
    d3: u16,
    d4: [u8; 8],
}

/// The key of [`crate::wfp`] in the form of the system.
const fn guid(kennung: Kennung) -> Guid {
    Guid {
        d1: kennung.d1,
        d2: kennung.d2,
        d3: kennung.d3,
        d4: kennung.d4,
    }
}

/// The key of the system as the pure module holds it.
const fn kennung(g: Guid) -> Kennung {
    Kennung {
        d1: g.d1,
        d2: g.d2,
        d3: g.d3,
        d4: g.d4,
    }
}

/// The own provider (a `static`, so that its address can be handed to the engine as the `providerKey` of an object).
static PROVIDER: Guid = guid(wfp::PROVIDER);
/// The own sublayer.
static SUBLAYER: Guid = guid(wfp::SUBLAYER);
/// `FWPM_LAYER_ALE_AUTH_CONNECT_V4`.
static SCHICHT_V4: Guid = guid(wfp::SCHICHT_V4);
/// `FWPM_LAYER_ALE_AUTH_CONNECT_V6`.
static SCHICHT_V6: Guid = guid(wfp::SCHICHT_V6);

/// `FWPM_DISPLAY_DATA0`: two texts, each with a NUL, which live as long as the call.
#[repr(C)]
struct Anzeige {
    name: *const u16,
    beschreibung: *const u16,
}

/// `FWP_BYTE_BLOB`, always empty here: the service keeps no data of its own at an object.
#[repr(C)]
struct Blob {
    groesse: u32,
    daten: *const u8,
}

impl Blob {
    const fn leer() -> Self {
        Self {
            groesse: 0,
            daten: std::ptr::null(),
        }
    }
}

/// `FWPM_SESSION0`. Only the flags and the limit of the transaction are set; the rest stays zero, so the session belongs to the
/// calling process.
#[repr(C)]
struct Sitzung0 {
    schluessel: Guid,
    anzeige: Anzeige,
    flags: u32,
    frist_ms: u32,
    prozess: u32,
    sid: *const c_void,
    nutzer: *const u16,
    kernmodus: i32,
}

/// `FWPM_PROVIDER0`. `dienstname` stays NULL (decision E-8): with a service name the base filtering engine switches the
/// filters of the provider off as soon as its service is not set to auto start, and the block would fall while the loopback
/// exemption stands.
#[repr(C)]
struct Provider0 {
    schluessel: Guid,
    anzeige: Anzeige,
    flags: u32,
    daten: Blob,
    dienstname: *const u16,
}

/// `FWPM_SUBLAYER0`.
#[repr(C)]
struct Sublayer0 {
    schluessel: Guid,
    anzeige: Anzeige,
    flags: u32,
    provider: *const Guid,
    daten: Blob,
    gewicht: u16,
}

/// `FWP_VALUE0` and `FWP_CONDITION_VALUE0`: both are a data type and a union of eight bytes behind it. The union holds a
/// `UINT64`, so it is eight bytes wide and eight bytes aligned, and four bytes of padding stand between the type and it.
#[repr(C)]
struct Wert0 {
    typ: i32,
    fuell: u32,
    inhalt: Inhalt,
}

/// The union of [`Wert0`]. It is read back only from a condition of an enumerated filter, by the member its data type names.
#[repr(C)]
union Inhalt {
    zahl: u64,
    zeiger: *const c_void,
}

impl Wert0 {
    /// A value the union holds itself (`uint8`, `uint16` and `uint32` of `FWP_VALUE0` are values, `uint64` is a pointer).
    /// The number stands in the low bytes of the union, which is where the smaller member lies on a little-endian machine;
    /// every Windows target of this workspace is little-endian.
    const fn zahl(typ: i32, wert: u64) -> Self {
        Self {
            typ,
            fuell: 0,
            inhalt: Inhalt { zahl: wert },
        }
    }

    /// A value the union points to; the thing pointed at must live until the call returns.
    const fn zeiger(typ: i32, wert: *const c_void) -> Self {
        Self {
            typ,
            fuell: 0,
            inhalt: Inhalt { zeiger: wert },
        }
    }

    /// `FWP_EMPTY`.
    const fn leer() -> Self {
        Self::zahl(FWP_EMPTY, 0)
    }
}

/// `FWPM_FILTER_CONDITION0`.
#[repr(C)]
struct Bedingung0 {
    feld: Guid,
    vergleich: i32,
    wert: Wert0,
}

/// `FWPM_ACTION0`: the type and a union of one `GUID`, which stays zero for a block and a permit.
#[repr(C)]
struct Aktion0 {
    typ: u32,
    kennung: Guid,
}

/// The anonymous union of `FWPM_FILTER0` (`rawContext` or `providerContextKey`): 16 bytes, eight of them aligned. The service
/// uses no provider context, so it stays zero.
#[repr(C)]
struct Zusatz0 {
    a: u64,
    b: u64,
}

/// `FWPM_FILTER0`.
#[repr(C)]
struct Filter0 {
    schluessel: Guid,
    anzeige: Anzeige,
    flags: u32,
    provider: *const Guid,
    daten: Blob,
    schicht: Guid,
    sublayer: Guid,
    gewicht: Wert0,
    bedingungen: u32,
    bedingung: *const Bedingung0,
    aktion: Aktion0,
    zusatz: Zusatz0,
    reserviert: *const Guid,
    kennung: u64,
    gewicht_wirksam: Wert0,
}

/// `FWPM_FIELD0`: one field of a layer, with its data type.
#[repr(C)]
struct Feld0 {
    schluessel: *const Guid,
    art: i32,
    datentyp: i32,
}

/// `FWPM_LAYER0`.
#[repr(C)]
struct Schicht0 {
    schluessel: Guid,
    anzeige: Anzeige,
    flags: u32,
    felder: u32,
    feld: *const Feld0,
    sublayer_vorgabe: Guid,
    kennung: u16,
}

/// `FWPM_FILTER_ENUM_TEMPLATE0`: one layer, every action, no condition.
#[repr(C)]
struct Vorlage0 {
    provider: *const Guid,
    schicht: Guid,
    art: i32,
    flags: u32,
    kontext: *const c_void,
    bedingungen: u32,
    bedingung: *const Bedingung0,
    aktionen: u32,
    callout: *const Guid,
}

/// `FWP_V4_ADDR_AND_MASK`.
#[repr(C)]
struct V4Maske {
    adresse: u32,
    maske: u32,
}

/// `FWP_V6_ADDR_AND_MASK`.
#[repr(C)]
struct V6Maske {
    adresse: [u8; 16],
    praefix: u8,
}

/// `SID_MAX_SUB_AUTHORITIES`: a `SID` of revision 1 names at most 15 sub-authorities.
const SID_UNTER_MAX: u8 = 15;
/// The largest `SID` in bytes (8 + 4 * [`SID_UNTER_MAX`]).
const SID_PUFFER: usize = 8 + 4 * SID_UNTER_MAX as usize;

/// The binary form of a SID, in a buffer of four-byte alignment: the sub-authorities of a `SID` are `DWORD`s, so the engine
/// needs an aligned address, and the bytes of a `Vec<u8>` have no such alignment. 68 bytes are the largest SID
/// (`SID_MAX_SUB_AUTHORITIES`, 8 + 4 * 15).
#[repr(C, align(4))]
struct SidPuffer {
    bytes: [u8; SID_PUFFER],
}

impl SidPuffer {
    /// The SID in the buffer; `None` when its form does not fit (fail closed).
    fn neu(sid: &Sid) -> Option<Self> {
        let roh = sid.bytes();
        let mut bytes = [0_u8; SID_PUFFER];
        bytes.get_mut(..roh.len())?.copy_from_slice(roh);
        Some(Self { bytes })
    }
}

/// The own security descriptor of one object ([`wfp::beschreibung`]), in a buffer of eight-byte alignment: the offsets and
/// the access masks of a `SECURITY_DESCRIPTOR_RELATIVE` are `DWORD`s, and the bytes of a `Vec<u8>` have no such alignment.
#[repr(C, align(8))]
struct SdPuffer {
    bytes: [u8; wfp::BESCHREIBUNG_HOECHSTENS],
}

impl SdPuffer {
    /// The descriptor of `art` for the SID of the platform service; [`KEIN_CODE`] when it cannot be built or does not fit
    /// (fail closed: the object is then not laid, and never with the default descriptor).
    fn neu(art: Eigen) -> Result<Self, u32> {
        let roh = wfp::beschreibung(art, &wfp::dienst_sid()).ok_or(KEIN_CODE)?;
        let mut bytes = [0_u8; wfp::BESCHREIBUNG_HOECHSTENS];
        bytes
            .get_mut(..roh.len())
            .ok_or(KEIN_CODE)?
            .copy_from_slice(&roh);
        Ok(Self { bytes })
    }

    /// The address the engine takes as `PSECURITY_DESCRIPTOR`.
    fn zeiger(&self) -> *const c_void {
        (&raw const self.bytes).cast()
    }
}

/// The code of a call that answered `ERROR_SUCCESS` and gave no object, and of a value of this module that does not fit the
/// system (`ERROR_INVALID_DATA` is a code of the system; this one never collides with one, and the pure module answers
/// `dienst.intern` for every code anyway).
const KEIN_CODE: u32 = u32::MAX;
/// `RPC_C_AUTHN_WINNT`.
const AUTHN_WINNT: u32 = 10;
/// `FWPM_SESSION_FLAG_DYNAMIC`.
const SITZUNG_DYNAMISCH: u32 = 0x1;
/// `FWPM_PROVIDER_FLAG_PERSISTENT`, `FWPM_SUBLAYER_FLAG_PERSISTENT` and `FWPM_FILTER_FLAG_PERSISTENT` have the same value.
const DAUERHAFT: u32 = 0x1;
/// `FWP_ACTION_BLOCK` (`0x1 | FWP_ACTION_FLAG_TERMINATING`).
const AKTION_SPERREN: u32 = 0x1001;
/// `FWP_ACTION_PERMIT` (`0x2 | FWP_ACTION_FLAG_TERMINATING`).
const AKTION_ERLAUBEN: u32 = 0x1002;
/// `FWP_MATCH_EQUAL`.
const GLEICH: i32 = 0;
/// `FWP_MATCH_FLAGS_ALL_SET` (6 in `windows-sys` 0.61.2): every flag of the value is set in the field.
const FLAGGEN_ALLE: i32 = 6;
/// `FWP_EMPTY`.
const FWP_EMPTY: i32 = 0;
/// `FWP_UINT8`.
const FWP_UINT8: i32 = 1;
/// `FWP_UINT16`.
const FWP_UINT16: i32 = 2;
/// `FWP_UINT32`.
const FWP_UINT32: i32 = 3;
/// `FWP_UINT64`.
const FWP_UINT64: i32 = 4;
/// `FWP_BYTE_ARRAY16_TYPE`.
const FWP_BYTE_ARRAY16: i32 = 11;
/// `FWP_SID`.
const FWP_SID: i32 = 13;
/// `FWP_V4_ADDR_MASK`.
const FWP_V4_ADDR_MASK: i32 = 0x100;
/// `FWP_V6_ADDR_MASK`.
const FWP_V6_ADDR_MASK: i32 = 0x101;
/// `FWP_FILTER_ENUM_OVERLAPPING`: every filter whose conditions overlap the template, so with no condition every filter of the
/// layer.
const AUFZAEHLUNG_UEBERLAPPEND: i32 = 1;
/// Every action of the enumeration.
const JEDE_AKTION: u32 = 0xffff_ffff;
/// How many filters one call of the enumeration takes at most.
const JE_ZUG: u32 = 500;

/// A text with its NUL, for the display data of an object.
fn breit(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(std::iter::once(0)).collect()
}

/// A session of the filter engine, closed with `FwpmEngineClose0`. Dropping handle B ends the dynamic session, and with it
/// every permission of a run (W5, W6).
pub(crate) struct Filterengine {
    griff: Handle,
    lebensdauer: Lebensdauer,
}

impl Drop for Filterengine {
    fn drop(&mut self) {
        // SAFETY: the handle came from `FwpmEngineOpen0` and is closed once, here.
        unsafe { FwpmEngineClose0(self.griff) };
    }
}

impl Filterengine {
    /// Opens a handle of the engine: for [`Lebensdauer::Dauerhaft`] handle A without a flag, for
    /// [`Lebensdauer::Dynamisch`] handle B with `FWPM_SESSION_FLAG_DYNAMIC`. Both set the limit of the transaction to
    /// [`wfp::FRIST_MS`] (decision E-6).
    ///
    /// # Errors
    /// The code of `FwpmEngineOpen0`.
    pub(crate) fn oeffnen(lebensdauer: Lebensdauer) -> Result<Self, u32> {
        let name = breit(match lebensdauer {
            Lebensdauer::Dauerhaft => "wb-plattform (dauerhaft)",
            Lebensdauer::Dynamisch => "wb-plattform (dynamisch)",
        });
        let beschreibung = breit(wfp::BESCHREIBUNG);
        let sitzung = Sitzung0 {
            schluessel: Guid {
                d1: 0,
                d2: 0,
                d3: 0,
                d4: [0; 8],
            },
            anzeige: Anzeige {
                name: name.as_ptr(),
                beschreibung: beschreibung.as_ptr(),
            },
            flags: match lebensdauer {
                Lebensdauer::Dauerhaft => 0,
                Lebensdauer::Dynamisch => SITZUNG_DYNAMISCH,
            },
            frist_ms: wfp::FRIST_MS,
            prozess: 0,
            sid: std::ptr::null(),
            nutzer: std::ptr::null(),
            kernmodus: 0,
        };
        let mut griff: Handle = std::ptr::null_mut();
        // SAFETY: the local engine (null server), Windows authentication, no identity; `sitzung`, `name` and `beschreibung`
        // live until the end of this function, and the call reads them only while it runs. The handle goes into a
        // `Filterengine` at once.
        let rc = unsafe {
            FwpmEngineOpen0(
                std::ptr::null(),
                AUTHN_WINNT,
                std::ptr::null(),
                (&raw const sitzung).cast(),
                &raw mut griff,
            )
        };
        if rc != 0 || griff.is_null() {
            return Err(if rc == 0 { KEIN_CODE } else { rc });
        }
        Ok(Self { griff, lebensdauer })
    }

    /// The filters of the own sublayer at one layer, with the value of their package condition.
    fn filter_der_schicht(&self, schicht: &Guid) -> Result<Vec<Gefunden>, u32> {
        let vorlage = Vorlage0 {
            provider: std::ptr::null(),
            schicht: *schicht,
            art: AUFZAEHLUNG_UEBERLAPPEND,
            flags: 0,
            kontext: std::ptr::null(),
            bedingungen: 0,
            bedingung: std::ptr::null(),
            aktionen: JEDE_AKTION,
            callout: std::ptr::null(),
        };
        let mut aufzaehlung: Handle = std::ptr::null_mut();
        // SAFETY: `vorlage` lives until the end of this function; the handle of the enumeration is destroyed below on every
        // way out of the loop.
        let rc = unsafe {
            FwpmFilterCreateEnumHandle0(self.griff, &raw const vorlage, &raw mut aufzaehlung)
        };
        if rc != 0 {
            return Err(rc);
        }
        let ende = self.aufzaehlen(aufzaehlung);
        // SAFETY: the handle came from `FwpmFilterCreateEnumHandle0` and is destroyed once, here.
        unsafe { FwpmFilterDestroyEnumHandle0(self.griff, aufzaehlung) };
        ende
    }

    /// The loop of one enumeration; its handle is destroyed by the caller.
    fn aufzaehlen(&self, aufzaehlung: Handle) -> Result<Vec<Gefunden>, u32> {
        let mut gefunden = Vec::new();
        loop {
            let mut eintraege: *mut *mut Filter0 = std::ptr::null_mut();
            let mut anzahl: u32 = 0;
            // SAFETY: both out parameters are own locals; the call fills them with its own memory, which is freed below.
            let rc = unsafe {
                FwpmFilterEnum0(
                    self.griff,
                    aufzaehlung,
                    JE_ZUG,
                    &raw mut eintraege,
                    &raw mut anzahl,
                )
            };
            if rc != 0 {
                if !eintraege.is_null() {
                    frei(eintraege.cast());
                }
                return Err(rc);
            }
            if anzahl == 0 || eintraege.is_null() {
                if !eintraege.is_null() {
                    frei(eintraege.cast());
                }
                return Ok(gefunden);
            }
            // SAFETY: the call wrote `anzahl` pointers to `eintraege`; the array and every filter in it live until
            // `FwpmFreeMemory0`.
            let zeiger = unsafe { std::slice::from_raw_parts(eintraege, anzahl as usize) };
            for &f in zeiger {
                if f.is_null() {
                    continue;
                }
                // SAFETY: a pointer of the array the engine filled; it points to one `FWPM_FILTER0` of this batch.
                if let Some(g) = unsafe { gefundener(f) } {
                    gefunden.push(g);
                }
            }
            frei(eintraege.cast());
            if anzahl < JE_ZUG {
                return Ok(gefunden);
            }
        }
    }
}

/// `FwpmFreeMemory0` for a pointer the engine gave.
fn frei(mut speicher: *mut c_void) {
    // SAFETY: `speicher` came from a call of the engine of this module and is freed once, here; the call sets it to NULL.
    unsafe { FwpmFreeMemory0(&raw mut speicher) };
}

/// One filter of the enumeration, if it lies in the own sublayer.
///
/// # Safety
/// `f` points to one `FWPM_FILTER0` the engine gave and that lives until the memory of its batch is freed.
unsafe fn gefundener(f: *mut Filter0) -> Option<Gefunden> {
    // SAFETY: the caller stands for the pointer and the lifetime of its batch.
    let filter = unsafe { &*f };
    if filter.sublayer != SUBLAYER {
        return None;
    }
    let aktion = match filter.aktion.typ {
        AKTION_SPERREN => Aktion::Sperren,
        AKTION_ERLAUBEN => Aktion::Erlauben,
        _ => return None,
    };
    let mut paket = None;
    // the conditions as the pure module reads them, for the form of a block; `None` once one of them is no condition of a
    // block form, so the filter has no form (fail closed: an own block of the SID without a form is stale and replaced)
    let mut gelesen = Some(Vec::new());
    if !filter.bedingung.is_null() && filter.bedingungen > 0 {
        // SAFETY: the engine wrote `bedingungen` conditions at `bedingung`; they live as long as the filter.
        let bedingungen =
            unsafe { std::slice::from_raw_parts(filter.bedingung, filter.bedingungen as usize) };
        for b in bedingungen {
            let feld = kennung(b.feld);
            if feld == wfp::BEDINGUNG_PAKET && b.wert.typ == FWP_SID {
                // SAFETY: the caller stands for the filter, and `b` is one of its conditions.
                let sid = unsafe { sid_der_bedingung(b) };
                if b.vergleich == GLEICH {
                    gelesen = gelesen.zip(sid.clone()).map(|(mut liste, s)| {
                        liste.push(Bedingung {
                            feld,
                            wert: Wert::Paket(s),
                        });
                        liste
                    });
                } else {
                    gelesen = None;
                }
                paket = sid;
            } else {
                // SAFETY: the caller stands for the filter, and `b` is one of its conditions.
                let wert = unsafe { form_wert(b) };
                gelesen = gelesen.zip(wert).map(|(mut liste, wert)| {
                    liste.push(Bedingung { feld, wert });
                    liste
                });
            }
        }
    }
    let schicht = kennung(filter.schicht);
    let form = gelesen.and_then(|liste| wfp::form_von(schicht, &liste));
    let provider = if filter.provider.is_null() {
        None
    } else {
        // SAFETY: the pointer is not null, and the engine holds the `GUID` of the provider as long as the filter lives.
        Some(kennung(unsafe { *filter.provider }))
    };
    Some(Gefunden {
        schluessel: kennung(filter.schluessel),
        sublayer: wfp::SUBLAYER,
        schicht,
        aktion,
        provider,
        lebensdauer: if filter.flags & DAUERHAFT == 0 {
            Lebensdauer::Dynamisch
        } else {
            Lebensdauer::Dauerhaft
        },
        paket,
        form,
    })
}

/// The SID of a package condition (type `FWP_SID`); `None` when the pointer is null or the bytes are no `SID`.
///
/// # Safety
/// `b` is a condition of a filter the engine gave, of the type `FWP_SID`, and its filter lives for the call.
unsafe fn sid_der_bedingung(b: &Bedingung0) -> Option<Sid> {
    // SAFETY: the type says `FWP_SID`, so the union holds the pointer to one `SID` of this condition.
    let zeiger: *const u8 = unsafe { b.wert.inhalt.zeiger }.cast();
    if zeiger.is_null() {
        return None;
    }
    // SAFETY: a `SID` of revision 1 begins with the revision and the count of its sub-authorities; those two
    // bytes lie in the object the engine gave.
    let kopf = unsafe { std::slice::from_raw_parts(zeiger, 2) };
    // The head is read before the length: a count above 15 is no `SID`, and reading `8 + 4 * count` bytes for it
    // would read past the object (fail closed, the condition then carries no package for this service).
    if kopf[0] != 1 || kopf[1] > SID_UNTER_MAX {
        return None;
    }
    let laenge = 8 + 4 * usize::from(kopf[1]);
    // SAFETY: the head names the length of this `SID`, at most `SID_PUFFER` bytes, and the whole `SID` lies in
    // the object of the engine.
    let bytes = unsafe { std::slice::from_raw_parts(zeiger, laenge) };
    Sid::aus_bytes(bytes)
}

/// The value of a condition that can stand beside the package condition in a block form: the flags with
/// `FWP_MATCH_FLAGS_ALL_SET` ([`wfp::Form::Flagge`]), or the remote address as an address with a mask (V4) or a prefix (V6)
/// with `FWP_MATCH_EQUAL` ([`wfp::Form::Adresse`]). `None` for every other field, type or match.
///
/// # Safety
/// `b` is a condition of a filter the engine gave, and its filter lives for the call.
unsafe fn form_wert(b: &Bedingung0) -> Option<Wert> {
    let feld = kennung(b.feld);
    match (b.wert.typ, b.vergleich) {
        (FWP_UINT32, FLAGGEN_ALLE) if feld == wfp::BEDINGUNG_FLAGS => {
            // SAFETY: the type says `FWP_UINT32`, a value of the union itself; it stands in the low bytes of the eight
            // (little-endian, as every Windows target of this workspace), and reading all eight reads only the union.
            let zahl = unsafe { b.wert.inhalt.zahl }.to_le_bytes();
            Some(Wert::Flaggen(u32::from_le_bytes([
                zahl[0], zahl[1], zahl[2], zahl[3],
            ])))
        }
        (FWP_V4_ADDR_MASK, GLEICH) if feld == wfp::BEDINGUNG_FERNADRESSE => {
            // SAFETY: the type says `FWP_V4_ADDR_MASK`, so the union holds a pointer to one `FWP_V4_ADDR_AND_MASK` of the
            // engine, which lives as long as the filter; a null pointer is checked first.
            let m = unsafe { b.wert.inhalt.zeiger.cast::<V4Maske>().as_ref() }?;
            Some(Wert::V4Netz {
                adresse: m.adresse,
                maske: m.maske,
            })
        }
        (FWP_V6_ADDR_MASK, GLEICH) if feld == wfp::BEDINGUNG_FERNADRESSE => {
            // SAFETY: the type says `FWP_V6_ADDR_MASK`, so the union holds a pointer to one `FWP_V6_ADDR_AND_MASK` of the
            // engine, which lives as long as the filter; a null pointer is checked first.
            let m = unsafe { b.wert.inhalt.zeiger.cast::<V6Maske>().as_ref() }?;
            Some(Wert::V6Netz {
                adresse: m.adresse,
                praefix: m.praefix,
            })
        }
        _ => None,
    }
}

/// The memory of the values a condition points to. It is built before the conditions and not changed afterwards, so every
/// pointer into it stays valid until the call of the engine returns.
enum Speicher {
    /// The value lies in the union itself.
    Keiner,
    /// A `SID`, aligned.
    Sid(SidPuffer),
    /// An address with a mask, V4.
    V4(V4Maske),
    /// An address with a prefix, V6.
    V6(V6Maske),
    /// 16 bytes of an address.
    Bytes([u8; 16]),
}

/// The memory one value needs; `None` when a SID does not fit its buffer.
fn speicher(wert: &Wert) -> Option<Speicher> {
    Some(match wert {
        Wert::Paket(sid) => Speicher::Sid(SidPuffer::neu(sid)?),
        Wert::V4Netz { adresse, maske } => Speicher::V4(V4Maske {
            adresse: *adresse,
            maske: *maske,
        }),
        Wert::V6Netz { adresse, praefix } => Speicher::V6(V6Maske {
            adresse: *adresse,
            praefix: *praefix,
        }),
        Wert::V6Adresse(bytes) => Speicher::Bytes(*bytes),
        Wert::V4Adresse(_) | Wert::Port(_) | Wert::Protokoll(_) | Wert::Flaggen(_) => {
            Speicher::Keiner
        }
    })
}

/// The value of one condition; it points into `platz`, which the caller keeps alive.
fn wert0(wert: &Wert, platz: &Speicher) -> Wert0 {
    match (wert, platz) {
        (Wert::Paket(_), Speicher::Sid(p)) => Wert0::zeiger(FWP_SID, (&raw const p.bytes).cast()),
        (Wert::V4Netz { .. }, Speicher::V4(m)) => {
            Wert0::zeiger(FWP_V4_ADDR_MASK, (&raw const *m).cast())
        }
        (Wert::V6Netz { .. }, Speicher::V6(m)) => {
            Wert0::zeiger(FWP_V6_ADDR_MASK, (&raw const *m).cast())
        }
        (Wert::V6Adresse(_), Speicher::Bytes(b)) => {
            Wert0::zeiger(FWP_BYTE_ARRAY16, (&raw const *b).cast())
        }
        (Wert::V4Adresse(a), _) => Wert0::zahl(FWP_UINT32, u64::from(*a)),
        (Wert::Port(p), _) => Wert0::zahl(FWP_UINT16, u64::from(*p)),
        (Wert::Protokoll(p), _) => Wert0::zahl(FWP_UINT8, u64::from(*p)),
        (Wert::Flaggen(f), _) => Wert0::zahl(FWP_UINT32, u64::from(*f)),
        // a value and a memory that do not fit each other never arise: `speicher` makes the memory of this very value. An
        // empty value matches no condition of the engine, so the add refuses it (fail closed).
        _ => Wert0::leer(),
    }
}

impl Engine for Filterengine {
    fn transaktion_beginnen(&mut self) -> Result<(), u32> {
        // SAFETY: the own handle of the engine; a read-write transaction takes no flag.
        null_ist_gut(unsafe { FwpmTransactionBegin0(self.griff, 0) })
    }

    fn transaktion_abbrechen(&mut self) {
        // SAFETY: the own handle of the engine. A failed abort needs no answer: the run is an error already, and the
        // transaction also ends with the session.
        unsafe { FwpmTransactionAbort0(self.griff) };
    }

    fn transaktion_abschliessen(&mut self) -> Result<(), u32> {
        // SAFETY: the own handle of the engine.
        null_ist_gut(unsafe { FwpmTransactionCommit0(self.griff) })
    }

    fn provider_da(&mut self) -> Result<bool, u32> {
        let mut provider: *mut Provider0 = std::ptr::null_mut();
        // SAFETY: `PROVIDER` is a `static` of this module; the out parameter is an own local, and the memory the call gives
        // is freed at once below.
        let rc =
            unsafe { FwpmProviderGetByKey0(self.griff, &raw const PROVIDER, &raw mut provider) };
        if !provider.is_null() {
            frei(provider.cast());
        }
        match rc {
            0 => Ok(true),
            code if wfp::fehlt_schon(code) => Ok(false),
            code => Err(code),
        }
    }

    fn sublayer_da(&mut self) -> Result<bool, u32> {
        let mut sublayer: *mut Sublayer0 = std::ptr::null_mut();
        // SAFETY: `SUBLAYER` is a `static` of this module; the out parameter is an own local, and the memory the call gives
        // is freed at once below.
        let rc =
            unsafe { FwpmSubLayerGetByKey0(self.griff, &raw const SUBLAYER, &raw mut sublayer) };
        if !sublayer.is_null() {
            frei(sublayer.cast());
        }
        match rc {
            0 => Ok(true),
            code if wfp::fehlt_schon(code) => Ok(false),
            code => Err(code),
        }
    }

    fn filter_im_sublayer(&mut self) -> Result<Vec<Gefunden>, u32> {
        let mut gefunden = self.filter_der_schicht(&SCHICHT_V4)?;
        gefunden.extend(self.filter_der_schicht(&SCHICHT_V6)?);
        Ok(gefunden)
    }

    fn provider_anlegen(&mut self) -> Result<(), u32> {
        let name = breit(wfp::PROVIDER_NAME);
        let beschreibung = breit(wfp::BESCHREIBUNG);
        let provider = Provider0 {
            schluessel: PROVIDER,
            anzeige: Anzeige {
                name: name.as_ptr(),
                beschreibung: beschreibung.as_ptr(),
            },
            flags: DAUERHAFT,
            daten: Blob::leer(),
            dienstname: std::ptr::null(),
        };
        // the own descriptor, not the default one (null): with the default one the service could neither read the provider
        // nor name it from its sublayer (W16 run 5, `0x5`).
        let sd = SdPuffer::neu(Eigen::Provider)?;
        // SAFETY: `provider`, `name`, `beschreibung` and `sd` live until the end of this function; the call reads them only
        // while it runs and keeps a copy of its own. `sd` holds one self-relative descriptor of `wfp::beschreibung`.
        null_ist_gut(unsafe { FwpmProviderAdd0(self.griff, &raw const provider, sd.zeiger()) })
    }

    fn sublayer_anlegen(&mut self) -> Result<(), u32> {
        let name = breit(wfp::SUBLAYER_NAME);
        let beschreibung = breit(wfp::BESCHREIBUNG);
        let sublayer = Sublayer0 {
            schluessel: SUBLAYER,
            anzeige: Anzeige {
                name: name.as_ptr(),
                beschreibung: beschreibung.as_ptr(),
            },
            flags: DAUERHAFT,
            provider: &raw const PROVIDER,
            daten: Blob::leer(),
            gewicht: wfp::SUBLAYER_GEWICHT,
        };
        let sd = SdPuffer::neu(Eigen::Sublayer)?;
        // SAFETY: `sublayer`, `name`, `beschreibung` and `sd` live until the end of this function, and `PROVIDER` is a
        // `static` of this module; the call reads them only while it runs. `sd` holds one self-relative descriptor of
        // `wfp::beschreibung`.
        null_ist_gut(unsafe { FwpmSubLayerAdd0(self.griff, &raw const sublayer, sd.zeiger()) })
    }

    fn filter_anlegen(&mut self, filter: &Filter, schluessel: Kennung) -> Result<(), u32> {
        let name = breit(filter.name);
        let beschreibung = breit(wfp::BESCHREIBUNG);
        let gewicht = filter.gewicht;
        let provider = guid(filter.provider);
        let sd = SdPuffer::neu(Eigen::des_filters(filter))?;
        // first the memory of every value, then the conditions that point into it: the vector is not changed afterwards, so
        // no pointer of a condition moves.
        let mut platz = Vec::with_capacity(filter.bedingungen.len());
        for b in &filter.bedingungen {
            platz.push(speicher(&b.wert).ok_or(KEIN_CODE)?);
        }
        let mut bedingungen = Vec::with_capacity(filter.bedingungen.len());
        for (b, p) in filter.bedingungen.iter().zip(platz.iter()) {
            bedingungen.push(Bedingung0 {
                feld: guid(b.feld),
                vergleich: match b.wert.vergleich() {
                    Vergleich::Gleich => GLEICH,
                    Vergleich::FlaggenAlle => FLAGGEN_ALLE,
                },
                wert: wert0(&b.wert, p),
            });
        }
        let roh = Filter0 {
            schluessel: guid(schluessel),
            anzeige: Anzeige {
                name: name.as_ptr(),
                beschreibung: beschreibung.as_ptr(),
            },
            flags: match filter.lebensdauer {
                Lebensdauer::Dauerhaft => DAUERHAFT,
                Lebensdauer::Dynamisch => 0,
            },
            provider: &raw const provider,
            daten: Blob::leer(),
            schicht: guid(filter.schicht()),
            sublayer: SUBLAYER,
            // `FWP_UINT64` of a weight is a pointer to the number (as the measured prototype of 18.11.2026 set it).
            gewicht: Wert0::zeiger(FWP_UINT64, (&raw const gewicht).cast()),
            bedingungen: u32::try_from(bedingungen.len()).map_err(|_| KEIN_CODE)?,
            bedingung: bedingungen.as_ptr(),
            aktion: Aktion0 {
                typ: match filter.aktion {
                    Aktion::Sperren => AKTION_SPERREN,
                    Aktion::Erlauben => AKTION_ERLAUBEN,
                },
                kennung: Guid {
                    d1: 0,
                    d2: 0,
                    d3: 0,
                    d4: [0; 8],
                },
            },
            zusatz: Zusatz0 { a: 0, b: 0 },
            reserviert: std::ptr::null(),
            kennung: 0,
            gewicht_wirksam: Wert0::leer(),
        };
        // SAFETY: `roh` and everything it points at — `name`, `beschreibung`, `gewicht`, `bedingungen` and the values in
        // `platz` — live until the end of this function, and the call reads them only while it runs; `provider` and `sd` are
        // such locals too. `sd` holds one self-relative descriptor of `wfp::beschreibung`. No identifier out (null).
        let rc = unsafe {
            FwpmFilterAdd0(
                self.griff,
                &raw const roh,
                sd.zeiger(),
                std::ptr::null_mut(),
            )
        };
        drop(bedingungen);
        drop(platz);
        null_ist_gut(rc)
    }

    fn filter_loeschen(&mut self, schluessel: Kennung) -> Result<(), u32> {
        let key = guid(schluessel);
        // SAFETY: `key` lives until the end of this function. A lasting filter is deleted over handle A alone; over handle B
        // the call answers `FWP_E_DYNAMIC_SESSION_IN_PROGRESS`, which the pure module counts as an error (decision E-7).
        null_ist_gut(unsafe { FwpmFilterDeleteByKey0(self.griff, &raw const key) })
    }

    fn dauerhaft(&self) -> bool {
        matches!(self.lebensdauer, Lebensdauer::Dauerhaft)
    }

    fn schluessel(&mut self) -> Option<Kennung> {
        let mut bytes = [0_u8; 16];
        // SAFETY: `bytes` is an own local of 16 bytes, and its length is passed. `ProcessPrng` writes only these bytes.
        let ok = unsafe { ProcessPrng(bytes.as_mut_ptr(), bytes.len()) };
        if ok == 0 {
            return None;
        }
        Some(Kennung::aus_bytes(bytes))
    }
}

/// A call of the engine that answers `ERROR_SUCCESS`.
fn null_ist_gut(rc: u32) -> Result<(), u32> {
    if rc == 0 { Ok(()) } else { Err(rc) }
}

/// The families of one run, so that the file names the type of the pure module (the seam comes with N1c).
const _FAMILIEN: [Familie; 2] = Familie::BEIDE;

/// The fields of one layer, with the data type of each: the measurement of the VM block N-1 reads the identifier of the
/// condition `ALE_PACKAGE_ID` back from the system before anything else is measured (decision E-15, risk R-1). Every entry is
/// one line `<key> <datatype>`; the second value says whether the field of the package carries `FWP_SID` (13).
fn felder_der_schicht(engine: &Filterengine, schicht: &Guid) -> Result<Vec<(Kennung, i32)>, u32> {
    let mut roh: *mut Schicht0 = std::ptr::null_mut();
    // SAFETY: `schicht` lives for the call; the out parameter is an own local, and the memory the call gives is freed below.
    let rc = unsafe { FwpmLayerGetByKey0(engine.griff, &raw const *schicht, &raw mut roh) };
    if rc != 0 || roh.is_null() {
        if !roh.is_null() {
            frei(roh.cast());
        }
        return Err(if rc == 0 { KEIN_CODE } else { rc });
    }
    let mut felder = Vec::new();
    // SAFETY: the call wrote one `FWPM_LAYER0` at `roh`; it lives until `FwpmFreeMemory0` below.
    let lage = unsafe { &*roh };
    if !lage.feld.is_null() {
        // SAFETY: the layer names `felder` fields at `feld`; they live as long as the layer.
        let liste = unsafe { std::slice::from_raw_parts(lage.feld, lage.felder as usize) };
        for f in liste {
            if f.schluessel.is_null() {
                continue;
            }
            // SAFETY: a field of the layer names its key; the key lives as long as the layer.
            let k = unsafe { *f.schluessel };
            felder.push((kennung(k), f.datentyp));
        }
    }
    frei(roh.cast());
    Ok(felder)
}

/// The measurements of the VM block N-1, part `wfp-grundgeruest`. Every one of them needs the base filtering engine and
/// therefore an administrator or `SYSTEM`; they are ignored and run by name (`--ignored --exact`). Each of them leaves the
/// engine as it found it: what it lays, it deletes again.
#[cfg(test)]
#[allow(clippy::print_stderr)]
mod tests {
    use super::*;

    /// The SID of the measurement. No `AppContainer` of this name exists; the engine checks none, and a filter with this
    /// condition therefore matches no connection of the system.
    const PROBE_SID: &str = "S-1-15-2-4242-4242-4242-4242-4242-4242-4242";

    fn probe_sid() -> Sid {
        Sid::aus_text(PROBE_SID).expect("form of the SID")
    }

    /// Part (a) of the block, first of all: the identifier of the condition `ALE_PACKAGE_ID` read back from the system. Both
    /// layers must name it, each with the data type `FWP_SID` (13). Deviates it, one constant of `wfp.rs` changes (risk R-1).
    #[test]
    #[ignore = "VM test, administrator: the filter engine needs an administrator or SYSTEM"]
    fn bedingung_der_schicht_aus_dem_system_gelesen() {
        let engine = Filterengine::oeffnen(Lebensdauer::Dauerhaft).expect("handle A");
        for (name, schicht) in [("v4", &SCHICHT_V4), ("v6", &SCHICHT_V6)] {
            let felder = felder_der_schicht(&engine, schicht).expect("fields of the layer");
            let paket: Vec<i32> = felder
                .iter()
                .filter(|(k, _)| *k == wfp::BEDINGUNG_PAKET)
                .map(|(_, t)| *t)
                .collect();
            eprintln!(
                "GEMESSEN wfp bedingung {name} felder={} paket={} typ={:?} kennung={}",
                felder.len(),
                paket.len(),
                paket,
                wfp::BEDINGUNG_PAKET.text()
            );
            for feld in [
                wfp::BEDINGUNG_FLAGS,
                wfp::BEDINGUNG_FERNADRESSE,
                wfp::BEDINGUNG_FERNPORT,
                wfp::BEDINGUNG_PROTOKOLL,
            ] {
                let da = felder.iter().any(|(k, _)| *k == feld);
                eprintln!("GEMESSEN wfp feld {name} {} da={da}", feld.text());
                assert!(da, "{name} {}", feld.text());
            }
            assert_eq!(paket, vec![FWP_SID], "{name}");
        }
    }

    /// Part (b): the provider, the sublayer and the block pair arise, are read back and are deleted again; the sublayer and the
    /// provider stay (point 6 of the addendum).
    #[test]
    #[ignore = "VM test, administrator: the filter engine needs an administrator or SYSTEM"]
    fn grundgeruest_anlegen_lesen_loeschen() {
        let sid = probe_sid();
        let mut engine = Filterengine::oeffnen(Lebensdauer::Dauerhaft).expect("handle A");
        assert!(engine.dauerhaft());
        let angelegt = wfp::sperre_anlegen(&mut engine, &sid).expect("the pair arises");
        eprintln!(
            "GEMESSEN wfp anlegen provider={} sublayer={} filter={}",
            angelegt.provider,
            angelegt.sublayer,
            angelegt.filter.len()
        );
        let liste = engine.filter_im_sublayer().expect("read back");
        let paar = wfp::sperren_der_sid(&liste, &sid);
        eprintln!(
            "GEMESSEN wfp zurueckgelesen eigene={} paar={paar:?} provider={} sublayer={}",
            wfp::eigene_sperren(&liste, &sid).len(),
            engine.provider_da().expect("provider"),
            engine.sublayer_da().expect("sublayer")
        );
        assert_eq!(paar, (true, true));
        let weg = wfp::sperre_loeschen(&mut engine, &sid).expect("the pair goes");
        let nachher = engine.filter_im_sublayer().expect("read back");
        eprintln!(
            "GEMESSEN wfp geloescht anzahl={weg} paar={:?} provider={} sublayer={}",
            wfp::sperren_der_sid(&nachher, &sid),
            engine.provider_da().expect("provider"),
            engine.sublayer_da().expect("sublayer")
        );
        assert_eq!(weg, 2);
        assert_eq!(wfp::sperren_der_sid(&nachher, &sid), (false, false));
        assert!(engine.provider_da().expect("provider"));
        assert!(engine.sublayer_da().expect("sublayer"));
    }

    /// Part (a), second half: the pair stands after this measurement, so that `netsh wfp show state` can read the identifier
    /// of the condition and the SID back from the state of the system (risk R-1). The next measurement takes it away again;
    /// the script of the block runs that one in every case.
    #[test]
    #[ignore = "VM test, administrator: it leaves the pair standing for netsh; grundgeruest_nur_loeschen takes it away"]
    fn grundgeruest_nur_anlegen() {
        let sid = probe_sid();
        let mut engine = Filterengine::oeffnen(Lebensdauer::Dauerhaft).expect("handle A");
        let angelegt = wfp::sperre_anlegen(&mut engine, &sid).expect("the pair arises");
        let liste = engine.filter_im_sublayer().expect("read back");
        eprintln!(
            "GEMESSEN wfp nur_anlegen filter={} paar={:?} sid={PROBE_SID}",
            angelegt.filter.len(),
            wfp::sperren_der_sid(&liste, &sid)
        );
        assert_eq!(wfp::sperren_der_sid(&liste, &sid), (true, true));
    }

    /// Part (a), third half: it takes the pair of the measurement away again, whether it stands or not (the delete of a
    /// missing block counts as a success).
    #[test]
    #[ignore = "VM test, administrator: the counterpart of grundgeruest_nur_anlegen"]
    fn grundgeruest_nur_loeschen() {
        let sid = probe_sid();
        let mut engine = Filterengine::oeffnen(Lebensdauer::Dauerhaft).expect("handle A");
        let weg = wfp::sperre_loeschen(&mut engine, &sid).expect("the pair goes");
        let liste = engine.filter_im_sublayer().expect("read back");
        eprintln!(
            "GEMESSEN wfp nur_loeschen anzahl={weg} paar={:?} sid={PROBE_SID}",
            wfp::sperren_der_sid(&liste, &sid)
        );
        assert_eq!(wfp::sperren_der_sid(&liste, &sid), (false, false));
    }

    /// Part (c): the second call lays nothing, and the pair stands once (decision E-12).
    #[test]
    #[ignore = "VM test, administrator: the filter engine needs an administrator or SYSTEM"]
    fn grundgeruest_ist_idempotent() {
        let sid = probe_sid();
        let mut engine = Filterengine::oeffnen(Lebensdauer::Dauerhaft).expect("handle A");
        let erst = wfp::sperre_anlegen(&mut engine, &sid).expect("the first call");
        let zweit = wfp::sperre_anlegen(&mut engine, &sid).expect("the second call");
        let liste = engine.filter_im_sublayer().expect("read back");
        let eigene = wfp::eigene_sperren(&liste, &sid).len();
        eprintln!(
            "GEMESSEN wfp idempotenz erst={} zweit={} eigene={eigene}",
            erst.filter.len(),
            zweit.filter.len()
        );
        let weg = wfp::sperre_loeschen(&mut engine, &sid).expect("the pair goes");
        eprintln!("GEMESSEN wfp idempotenz geloescht={weg}");
        assert_eq!(erst.filter.len(), 2);
        assert_eq!(zweit, wfp::Angelegt::default());
        assert_eq!(eigene, 2);
        assert_eq!(weg, 2);
    }

    /// Part (d): a busy lock of the engine. A second handle holds a write transaction, so the own start of a transaction waits
    /// the limit of [`wfp::FRIST_MS`] and then answers `FWP_E_TIMEOUT` (decision E-6, risk R-3). The measurement names the
    /// milliseconds it waited.
    #[test]
    #[ignore = "VM test, administrator: the filter engine needs an administrator or SYSTEM"]
    fn eine_belegte_transaktion_haelt_die_frist() {
        let (steht, nimm) = std::sync::mpsc::channel::<()>();
        let (fertig, warte) = std::sync::mpsc::channel::<()>();
        let halter = std::thread::spawn(move || {
            let mut zweite =
                Filterengine::oeffnen(Lebensdauer::Dauerhaft).expect("handle of the holder");
            zweite
                .transaktion_beginnen()
                .expect("the holder gets the lock");
            steht.send(()).expect("the sign of the holder");
            // the holder keeps the lock until the measurement is through
            warte.recv().expect("the sign of the measurement");
            zweite.transaktion_abbrechen();
        });
        nimm.recv().expect("the lock stands");
        let mut engine = Filterengine::oeffnen(Lebensdauer::Dauerhaft).expect("handle A");
        let t0 = std::time::Instant::now();
        let ende = engine.transaktion_beginnen();
        let ms = t0.elapsed().as_millis();
        fertig.send(()).expect("the sign to the holder");
        halter.join().expect("the holder ends");
        eprintln!(
            "GEMESSEN wfp transaktion belegt ms={ms} frist={} code={:#x}",
            wfp::FRIST_MS,
            ende.as_ref().err().copied().unwrap_or(0)
        );
        assert_eq!(ende, Err(wfp::FWP_E_TIMEOUT));
        assert!(ms >= u128::from(wfp::FRIST_MS), "{ms}");
        assert!(ms < u128::from(wfp::FRIST_MS) * 3, "{ms}");
    }

    /// The handle of the dynamic session carries the permissions of a run and takes no lasting object: it is handle B
    /// (decision E-7). The measurement lays the permissions of two ports, reads them back and deletes them again.
    #[test]
    #[ignore = "VM test, administrator: the filter engine needs an administrator or SYSTEM"]
    fn erlaubnis_ueber_den_dynamischen_griff() {
        let sid = probe_sid();
        let mut a = Filterengine::oeffnen(Lebensdauer::Dauerhaft).expect("handle A");
        wfp::sperre_anlegen(&mut a, &sid).expect("the pair of the project");
        let mut b = Filterengine::oeffnen(Lebensdauer::Dynamisch).expect("handle B");
        assert!(!b.dauerhaft());
        let schluessel = wfp::erlaubnis_anlegen(&mut b, &sid, &[41001, 41002]).expect("two ports");
        let liste = b.filter_im_sublayer().expect("read back");
        let erlaubt = liste
            .iter()
            .filter(|g| g.aktion == Aktion::Erlauben && g.paket.as_ref() == Some(&sid))
            .count();
        eprintln!(
            "GEMESSEN wfp erlaubnis angelegt={} gelesen={erlaubt}",
            schluessel.len()
        );
        wfp::erlaubnis_loeschen(&mut b, &schluessel).expect("the permissions go");
        let nachher = b.filter_im_sublayer().expect("read back");
        let rest = nachher
            .iter()
            .filter(|g| g.aktion == Aktion::Erlauben && g.paket.as_ref() == Some(&sid))
            .count();
        let weg = wfp::sperre_loeschen(&mut a, &sid).expect("the pair goes");
        eprintln!("GEMESSEN wfp erlaubnis rest={rest} sperre_weg={weg}");
        assert_eq!(schluessel.len(), 4);
        assert_eq!(erlaubt, 4);
        assert_eq!(rest, 0);
        assert_eq!(weg, 2);
    }
}
