//! The decisions of the filter engine, pure: which objects arise for which `AppContainer` SID and which ports, in which order,
//! with which conditions, weights and lifetimes, and what a second call does (contract `windows-einschluss`, addendum
//! "Netzgrenze je AppContainer-SID (Schritt N1)").
//!
//! This module is built on every system and holds no `unsafe`; the calls of `fwpuclnt.dll` stand behind the trait [`Engine`]
//! and in `src/sys/wfp_windows.rs` alone (point 12 of the addendum, the pattern of [`crate::ereignis`] against `sys/windows.rs`).
//! A dummy of the trait plays every case of `tests/wfp.rs` on every system, so the decisions keep their mutants on the gate
//! that Linux runs.
//!
//! What the service holds in the engine: one provider and one sublayer, both lasting and with a fixed key, and per project the
//! pair of lasting blocks of the loopback; per run and port a dynamic permission. The keys of the filters are 16 random bytes
//! of the service (decision E-2), so the service finds its own filters over its sublayer and over the value of the condition
//! `FWPM_CONDITION_ALE_PACKAGE_ID`, not over a derived key.

use std::fmt::Write as _;
use std::time::Duration;

use winsys::Sid;

use crate::antwort::Code;

/// A `GUID`, in the order of its text form: the first three groups as numbers, the last eight bytes as they stand.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct Kennung {
    /// `Data1`.
    pub d1: u32,
    /// `Data2`.
    pub d2: u16,
    /// `Data3`.
    pub d3: u16,
    /// `Data4`, the last two groups of the text form.
    pub d4: [u8; 8],
}

impl Kennung {
    /// The key of 16 bytes in the order of the text form: the first four bytes are `Data1`, big endian, as
    /// `FwpmFilterAdd0` reads a `GUID` the service wrote itself.
    #[must_use]
    pub const fn aus_bytes(bytes: [u8; 16]) -> Self {
        Self {
            d1: u32::from_be_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]),
            d2: u16::from_be_bytes([bytes[4], bytes[5]]),
            d3: u16::from_be_bytes([bytes[6], bytes[7]]),
            d4: [
                bytes[8], bytes[9], bytes[10], bytes[11], bytes[12], bytes[13], bytes[14],
                bytes[15],
            ],
        }
    }

    /// The text form `xxxxxxxx-xxxx-xxxx-xxxx-xxxxxxxxxxxx`, in small letters, as `netsh wfp show state` writes a key.
    #[must_use]
    pub fn text(&self) -> String {
        let mut aus = format!("{:08x}-{:04x}-{:04x}-", self.d1, self.d2, self.d3);
        for (i, b) in self.d4.iter().enumerate() {
            if i == 2 {
                aus.push('-');
            }
            let _ = write!(aus, "{b:02x}");
        }
        aus
    }
}

/// The provider `wb-plattform`, the owner of the sublayer and of the blocks (decision E-1).
pub const PROVIDER: Kennung = Kennung {
    d1: 0xe3b7_e26e,
    d2: 0x8845,
    d3: 0x4759,
    d4: [0xb1, 0x2e, 0x37, 0x81, 0x8f, 0xcb, 0x62, 0x20],
};
/// The sublayer `wb-plattform-einschluss`, which carries the blocks and the permissions (decision E-1).
pub const SUBLAYER: Kennung = Kennung {
    d1: 0xbcfd_7911,
    d2: 0x9d24,
    d3: 0x48a5,
    d4: [0xb6, 0x0b, 0xdb, 0xd6, 0xd0, 0x98, 0xef, 0x71],
};
/// The sublayer of the listeners, kept in store: it arises only when OPEN 15 asks for the layer `RECV_ACCEPT` (decision E-1).
/// No object of this service carries it today; a filter with this key is foreign.
pub const SUBLAYER_HOERER: Kennung = Kennung {
    d1: 0xe98e_ae53,
    d2: 0xef17,
    d3: 0x4f11,
    d4: [0x8c, 0x2f, 0x1f, 0xb3, 0x3f, 0x0d, 0x0e, 0xd1],
};
/// `FWPM_LAYER_ALE_AUTH_CONNECT_V4`, as `src/sys/einrichten_windows.rs` holds it.
pub const SCHICHT_V4: Kennung = Kennung {
    d1: 0xc38d_57d1,
    d2: 0x05a7,
    d3: 0x4c33,
    d4: [0x90, 0x4f, 0x7f, 0xbc, 0xee, 0xe6, 0x0e, 0x82],
};
/// `FWPM_LAYER_ALE_AUTH_CONNECT_V6`.
pub const SCHICHT_V6: Kennung = Kennung {
    d1: 0x4a72_393b,
    d2: 0x319f,
    d3: 0x44bc,
    d4: [0x84, 0xc3, 0xba, 0x54, 0xdc, 0xb3, 0xb6, 0xb4],
};
/// `FWPM_CONDITION_ALE_PACKAGE_ID`, the `AppContainer` SID of the connecting process (decision E-15). The identifier stands on
/// no loaded page of the vendor documentation; it is measured in the Windows VM (18.11.2026) and stands with these digits in
/// `windows-sys` 0.61.2, the package in the graph of this workspace. The first test outside reads it back from the state of the
/// system (risk R-1).
pub const BEDINGUNG_PAKET: Kennung = Kennung {
    d1: 0x71bc_78fa,
    d2: 0xf17c,
    d3: 0x4997,
    d4: [0xa6, 0x02, 0x6a, 0xbb, 0x26, 0x1f, 0x35, 0x1c],
};
/// `FWPM_CONDITION_IP_REMOTE_ADDRESS`.
pub const BEDINGUNG_FERNADRESSE: Kennung = Kennung {
    d1: 0xb235_ae9a,
    d2: 0x1d64,
    d3: 0x49b8,
    d4: [0xa4, 0x4c, 0x5f, 0xf3, 0xd9, 0x09, 0x50, 0x45],
};
/// `FWPM_CONDITION_IP_REMOTE_PORT`.
pub const BEDINGUNG_FERNPORT: Kennung = Kennung {
    d1: 0xc35a_604d,
    d2: 0xd22b,
    d3: 0x4e1a,
    d4: [0x91, 0xb4, 0x68, 0xf6, 0x74, 0xee, 0x67, 0x4b],
};
/// `FWPM_CONDITION_IP_PROTOCOL`.
pub const BEDINGUNG_PROTOKOLL: Kennung = Kennung {
    d1: 0x3971_ef2b,
    d2: 0x623e,
    d3: 0x4f9a,
    d4: [0x8c, 0xb1, 0x6e, 0x79, 0xb8, 0x06, 0xb9, 0xa7],
};
/// `FWPM_CONDITION_FLAGS`, the flags of the connection, a field of both connect layers. The digits stand so in `windows-sys`
/// 0.61.2 (`FWPM_CONDITION_FLAGS`).
pub const BEDINGUNG_FLAGS: Kennung = Kennung {
    d1: 0x632c_e23b,
    d2: 0x5167,
    d3: 0x435c,
    d4: [0x86, 0xd7, 0xe9, 0x03, 0x68, 0x4a, 0xa8, 0x0c],
};
/// `FWP_CONDITION_FLAG_IS_LOOPBACK`: the connection is looped back inside the computer. The engine sets it for `127.0.0.0/8`
/// and `::1`, and also for a connection to an own address of the computer that is no loopback address (project decision,
/// 10.12.2026, after W16 run 8: a listener of the person on `10.0.2.15` answered the agent). Measured in W16 run 9: own IPv4
/// and IPv6 addresses, `fe80::`, a second network card, `127.1.2.3` and `::ffff:127.0.0.1` were refused with 10013.
pub const FLAG_LOOPBACK: u32 = 0x0000_0001;

/// The name of the provider in the engine.
pub const PROVIDER_NAME: &str = "wb-plattform";
/// The name of the sublayer in the engine.
pub const SUBLAYER_NAME: &str = "wb-plattform-einschluss";
/// What the display data of every own object says.
pub const BESCHREIBUNG: &str = "Netzgrenze je AppContainer-SID (Vertrag windows-einschluss)";
/// The weight of the sublayer (decision E-3, the only measured value).
pub const SUBLAYER_GEWICHT: u16 = 0x8000;
/// The weight of a block (decision E-3): inside the own sublayer the permission of the session port wins, and for every other
/// port the block holds.
pub const GEWICHT_SPERRE: u64 = 10;
/// The weight of a permission (decision E-3).
pub const GEWICHT_ERLAUBNIS: u64 = 1000;
/// `txnWaitTimeoutInMSec` of both sessions (decision E-6): the read limit of the control pipe is 3 s per line, and the default
/// of the engine would be 15 s.
pub const FRIST_MS: u32 = 2000;
/// The one wait before the one repetition of a busy lock (decision E-6).
pub const WIEDERHOLUNG: Duration = Duration::from_millis(200);
/// The protocol of every permission (`IPPROTO_TCP`): the contract needs only TCP.
pub const PROTOKOLL_TCP: u8 = 6;
/// The most session ports of one run, so at most eight permissions.
pub const PORTS_HOECHSTENS: usize = 4;
/// `127.0.0.0`, the net of the block V4 in the address form ([`Form::Adresse`]).
pub const LOOPBACK_V4_NETZ: u32 = 0x7f00_0000;
/// The mask of `127.0.0.0/8`.
pub const LOOPBACK_V4_MASKE: u32 = 0xff00_0000;
/// `127.0.0.1`, the address of a permission V4.
pub const LOOPBACK_V4: u32 = 0x7f00_0001;
/// `::1`, the net of the block V6 in the address form and the address of a permission V6.
pub const LOOPBACK_V6: [u8; 16] = [0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1];
/// The prefix of `::1/128`.
pub const LOOPBACK_V6_PRAEFIX: u8 = 128;

/// The form of a lasting block: which condition beside the package condition carries the loopback.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Form {
    /// `FWPM_CONDITION_FLAGS` with `FWP_MATCH_FLAGS_ALL_SET` on [`FLAG_LOOPBACK`]: every looped back connection, also one to
    /// an own address of the computer that is no loopback address (project decision, 10.12.2026).
    Flagge,
    /// `FWPM_CONDITION_IP_REMOTE_ADDRESS` on `127.0.0.0/8` (V4) or `::1/128` (V6): the form up to 10.12.2026. It left open a
    /// listener on an own address of the computer (W16 run 8, cases L and LAN). Today only the fallback names it.
    Adresse,
}

/// The forms of the block the service lays per SID and layer, each exactly once. Every own block of a SID in another form is
/// stale: `sperre_anlegen` lays the missing ones first and then deletes the stale ones, in the same transaction (upgrade).
///
/// The fallback of the decision of 10.12.2026 (run 9 shows an address of `127.0.0.0/8` or `::1` passing without the flag
/// condition) is this list with [`Form::Adresse`] added: then both forms stand per layer, side by side. The admin helper then
/// has to count per form as well.
pub const SPERRFORMEN: &[Form] = &[Form::Flagge];

// ---- the security descriptor of every own object ----------------------------------------------------------------------------

/// The name of the platform service; its SID (`NT SERVICE\wb-plattform`, [`dienst_sid`]) gets the rights on the own objects.
pub const DIENST: &str = "wb-plattform";
/// `FWPM_ACTRL_ADD_LINK`: an object may name this one (a sublayer its provider, a filter its provider and its sublayer).
pub const RECHT_VERWEISEN: u32 = 0x0000_0002;
/// `FWPM_ACTRL_READ`: the object can be read by its key and is listed by an enumeration.
pub const RECHT_LESEN: u32 = 0x0000_0080;
/// `DELETE`, the standard right: the object can be deleted.
pub const RECHT_LOESCHEN: u32 = 0x0001_0000;
/// `FWPM_GENERIC_ALL` (`STANDARD_RIGHTS_REQUIRED` and the eleven rights of the engine): the mask the administrators hold on
/// the container of the providers, measured in W16 run 5 (`maske=0xf07ff`).
pub const RECHT_ALLES: u32 = 0x000f_07ff;
/// `SYSTEM`.
pub const SID_SYSTEM: &str = "S-1-5-18";
/// The administrators (`BUILTIN\Administrators`).
pub const SID_ADMINISTRATOREN: &str = "S-1-5-32-544";

/// The kinds of own object the service lays, each with its own security descriptor instead of the default one (project decision,
/// 10.12.2026, way 1: W16 run 5 showed that a provider laid with the default descriptor gives the service no right
/// on it, `FwpmProviderGetByKey0` answered `0x5` and the sublayer that names the provider failed with `0x5`).
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Eigen {
    /// The own provider.
    Provider,
    /// The own sublayer.
    Sublayer,
    /// A lasting block (handle A).
    Sperre,
    /// A dynamic permission (handle B).
    Erlaubnis,
}

impl Eigen {
    /// The four kinds.
    pub const ALLE: [Eigen; 4] = [
        Eigen::Provider,
        Eigen::Sublayer,
        Eigen::Sperre,
        Eigen::Erlaubnis,
    ];

    /// The kind of a filter: a block or a permission.
    #[must_use]
    pub const fn des_filters(filter: &Filter) -> Self {
        match filter.aktion {
            Aktion::Sperren => Eigen::Sperre,
            Aktion::Erlauben => Eigen::Erlaubnis,
        }
    }

    /// The rights of the platform service on the object, each named by the step that needs it, and nothing beyond:
    /// - provider: read (`provider_da`, `FwpmProviderGetByKey0` at every `projekt_neu`), link (`sublayer_anlegen` and
    ///   `filter_anlegen` name the provider). No delete: the provider stays at the last project, the installer takes it.
    /// - sublayer: read (`sublayer_da`, `FwpmSubLayerGetByKey0`), link (`filter_anlegen` names the sublayer). No delete, as
    ///   with the provider.
    /// - block: read (`filter_im_sublayer` lists only the filters the caller may read; the read back of `sperre_anlegen`
    ///   and `sperre_loeschen` counts the pair), delete (`sperre_loeschen`, `FwpmFilterDeleteByKey0`).
    /// - permission: delete (`erlaubnis_loeschen`). No read: no step of the service counts a permission.
    #[must_use]
    pub const fn recht(self) -> u32 {
        match self {
            Eigen::Provider | Eigen::Sublayer => RECHT_LESEN | RECHT_VERWEISEN,
            Eigen::Sperre => RECHT_LESEN | RECHT_LOESCHEN,
            Eigen::Erlaubnis => RECHT_LOESCHEN,
        }
    }
}

/// The SID of the platform service, computed from its name (`winsys::dienst_sid`, the rule of `RtlCreateServiceSid`): the
/// value W16 run 5 measured as the token of the service.
#[must_use]
pub fn dienst_sid() -> Sid {
    winsys::dienst_sid(DIENST)
}

/// The three entries of the list of an own object, in their order: `SYSTEM` and the administrators with every right, as the
/// administrators hold them on the container of the providers, and the platform service with [`Eigen::recht`]. Every entry
/// allows, none is inherited and none is handed down; the list is protected ([`SD_STEUERUNG`]), so the engine adds nothing
/// the container hands down. `None` when a fixed SID does not read (never with these texts; the caller then lays nothing,
/// fail closed).
#[must_use]
pub fn eintraege(art: Eigen, dienst: &Sid) -> Option<[(Sid, u32); 3]> {
    Some([
        (Sid::aus_text(SID_SYSTEM).ok()?, RECHT_ALLES),
        (Sid::aus_text(SID_ADMINISTRATOREN).ok()?, RECHT_ALLES),
        (dienst.clone(), art.recht()),
    ])
}

/// The descriptor in SDDL, only the list (no owner, no group: the engine sets the owner of the caller, as with the default
/// one), protected: `D:P(A;;0xf07ff;;;SY)(A;;0xf07ff;;;BA)(A;;<recht>;;;<SID of the service>)`.
#[must_use]
pub fn sddl(art: Eigen, dienst: &Sid) -> Option<String> {
    let mut aus = String::from("D:P");
    for (sid, maske) in eintraege(art, dienst)? {
        let text = sid.text();
        let wer = match text.as_str() {
            SID_SYSTEM => "SY",
            SID_ADMINISTRATOREN => "BA",
            andere => andere,
        };
        let _ = write!(aus, "(A;;{maske:#x};;;{wer})");
    }
    Some(aus)
}

/// `SE_DACL_PRESENT | SE_DACL_PROTECTED | SE_SELF_RELATIVE`. Protected (project decision, 10.12.2026): without it every own
/// object took the nine entries the container hands down (W16 run 6), among them `DELETE` and `WRITE` for the network
/// configuration operators, who are no administrators and could then delete the loopback block of a project.
pub const SD_STEUERUNG: u16 = 0x9004;
/// `SE_DACL_PROTECTED` of the control word.
pub const SD_GESCHUETZT: u16 = 0x1000;
/// The size of `SECURITY_DESCRIPTOR_RELATIVE`.
const SD_KOPF: usize = 20;
/// The size of the head of an `ACL`, and of an allowing `ACE` before its SID.
const ACL_KOPF: usize = 8;
/// `ACL_REVISION`.
const ACL_REVISION: u8 = 2;
/// The largest descriptor [`beschreibung`] builds: the head, the list and three entries, `SYSTEM` (12 bytes of SID), the
/// administrators (16) and the service with the largest SID (68, 15 sub-authorities): 148 bytes.
pub const BESCHREIBUNG_HOECHSTENS: usize = SD_KOPF + ACL_KOPF + 3 * ACL_KOPF + 12 + 16 + 68;

/// The descriptor of [`sddl`] in its self-relative binary form, as `FwpmProviderAdd0`, `FwpmSubLayerAdd0` and
/// `FwpmFilterAdd0` take it: `SECURITY_DESCRIPTOR_RELATIVE` (revision 1, control [`SD_STEUERUNG`], no
/// owner, group or SACL, the list at offset 20), then the `ACL` (revision 2) with the three `ACCESS_ALLOWED_ACE` of
/// [`eintraege`] without flags. `None` when [`eintraege`] gives none (fail closed).
#[must_use]
pub fn beschreibung(art: Eigen, dienst: &Sid) -> Option<Vec<u8>> {
    let liste = eintraege(art, dienst)?;
    let mut aces = Vec::with_capacity(BESCHREIBUNG_HOECHSTENS);
    for (sid, maske) in &liste {
        let roh = sid.bytes();
        aces.push(0); // ACCESS_ALLOWED_ACE_TYPE
        aces.push(0); // no flags: not inherited, not handed down
        aces.extend_from_slice(&u16::try_from(ACL_KOPF + roh.len()).ok()?.to_le_bytes());
        aces.extend_from_slice(&maske.to_le_bytes());
        aces.extend_from_slice(roh);
    }
    let mut sd = Vec::with_capacity(BESCHREIBUNG_HOECHSTENS);
    sd.push(1); // SECURITY_DESCRIPTOR_REVISION
    sd.push(0);
    sd.extend_from_slice(&SD_STEUERUNG.to_le_bytes());
    sd.extend_from_slice(&[0; 12]); // no owner, no group, no SACL
    sd.extend_from_slice(&u32::try_from(SD_KOPF).ok()?.to_le_bytes()); // the DACL
    sd.push(ACL_REVISION);
    sd.push(0);
    sd.extend_from_slice(&u16::try_from(ACL_KOPF + aces.len()).ok()?.to_le_bytes());
    sd.extend_from_slice(&u16::try_from(liste.len()).ok()?.to_le_bytes());
    sd.extend_from_slice(&[0; 2]);
    sd.extend_from_slice(&aces);
    Some(sd)
}

/// The family of addresses of one filter; it names its layer.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Familie {
    /// `FWPM_LAYER_ALE_AUTH_CONNECT_V4`.
    V4,
    /// `FWPM_LAYER_ALE_AUTH_CONNECT_V6`.
    V6,
}

impl Familie {
    /// Both families, in the order in which every pair arises: V4 before V6.
    pub const BEIDE: [Familie; 2] = [Familie::V4, Familie::V6];

    /// The layer of the family.
    #[must_use]
    pub const fn schicht(self) -> Kennung {
        match self {
            Familie::V4 => SCHICHT_V4,
            Familie::V6 => SCHICHT_V6,
        }
    }
}

/// The value of one condition, in the form its data type needs.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Wert {
    /// `FWP_SID`: the `AppContainer` SID of the project.
    Paket(Sid),
    /// `FWP_V4_ADDR_MASK`.
    V4Netz {
        /// The address, in the order of the host.
        adresse: u32,
        /// The mask, in the order of the host.
        maske: u32,
    },
    /// `FWP_V6_ADDR_MASK`.
    V6Netz {
        /// The address, 16 bytes as they stand.
        adresse: [u8; 16],
        /// The length of the prefix.
        praefix: u8,
    },
    /// `FWP_UINT32`.
    V4Adresse(u32),
    /// `FWP_BYTE_ARRAY16_TYPE`.
    V6Adresse([u8; 16]),
    /// `FWP_UINT16`.
    Port(u16),
    /// `FWP_UINT8`.
    Protokoll(u8),
    /// `FWP_UINT32` of a field of flags; its match is `FWP_MATCH_FLAGS_ALL_SET` ([`Vergleich::FlaggenAlle`]).
    Flaggen(u32),
}

/// The match of a condition (`FWP_MATCH_TYPE`).
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Vergleich {
    /// `FWP_MATCH_EQUAL`.
    Gleich,
    /// `FWP_MATCH_FLAGS_ALL_SET`: every flag of the value is set in the field.
    FlaggenAlle,
}

impl Wert {
    /// The match the value stands with: [`Vergleich::FlaggenAlle`] for flags, else [`Vergleich::Gleich`].
    #[must_use]
    pub const fn vergleich(&self) -> Vergleich {
        match self {
            Wert::Flaggen(_) => Vergleich::FlaggenAlle,
            _ => Vergleich::Gleich,
        }
    }
}

/// One condition of a filter; its match follows from its value ([`Wert::vergleich`]).
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Bedingung {
    /// The field of the layer.
    pub feld: Kennung,
    /// Its value.
    pub wert: Wert,
}

/// The form of a block with the conditions `bedingungen` at `schicht`: exactly two conditions, the package condition (of any
/// SID; the caller compares the SID) and either the flag [`FLAG_LOOPBACK`] with all set ([`Form::Flagge`]) or the loopback
/// range of the layer ([`Form::Adresse`]). Every other list is no form: a further condition would narrow the block, and the
/// service then counts the filter as stale and replaces it (fail closed).
#[must_use]
pub fn form_von(schicht: Kennung, bedingungen: &[Bedingung]) -> Option<Form> {
    let [a, b] = bedingungen else {
        return None;
    };
    let paket = |c: &Bedingung| c.feld == BEDINGUNG_PAKET && matches!(c.wert, Wert::Paket(_));
    let andere = if paket(a) {
        b
    } else if paket(b) {
        a
    } else {
        return None;
    };
    match (&andere.wert, andere.feld) {
        (Wert::Flaggen(FLAG_LOOPBACK), BEDINGUNG_FLAGS) => Some(Form::Flagge),
        (
            Wert::V4Netz {
                adresse: LOOPBACK_V4_NETZ,
                maske: LOOPBACK_V4_MASKE,
            },
            BEDINGUNG_FERNADRESSE,
        ) if schicht == SCHICHT_V4 => Some(Form::Adresse),
        (
            Wert::V6Netz {
                adresse: LOOPBACK_V6,
                praefix: LOOPBACK_V6_PRAEFIX,
            },
            BEDINGUNG_FERNADRESSE,
        ) if schicht == SCHICHT_V6 => Some(Form::Adresse),
        _ => None,
    }
}

/// What a filter does. A block is a hard block of itself and can be permitted in no other sublayer; the service never sets
/// `FWPM_FILTER_FLAG_CLEAR_ACTION_RIGHT` (decision E-4).
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Aktion {
    /// `FWP_ACTION_BLOCK`.
    Sperren,
    /// `FWP_ACTION_PERMIT`.
    Erlauben,
}

/// How long an object lives (decision E-7).
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Lebensdauer {
    /// `FWPM_FILTER_FLAG_PERSISTENT`, over handle A: the object lives until it is deleted and comes back when the base
    /// filtering engine starts.
    Dauerhaft,
    /// Over handle B, the session with `FWPM_SESSION_FLAG_DYNAMIC`: the object falls with the process of the service.
    Dynamisch,
}

/// One filter, as the service wants it.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Filter {
    /// The name in the display data of the engine.
    pub name: &'static str,
    /// The family, and with it the layer.
    pub familie: Familie,
    /// Block or permit.
    pub aktion: Aktion,
    /// The key of the provider the filter belongs to: always [`PROVIDER`]. The admin helper counts a block of this service
    /// only when it carries this provider key; without it the helper refuses every `SETZE`, and no project arises (decision of
    /// the orchestrator, 04.12.2026, addendum 2).
    pub provider: Kennung,
    /// The weight as `FWP_UINT64`.
    pub gewicht: u64,
    /// Lasting or dynamic.
    pub lebensdauer: Lebensdauer,
    /// The conditions, in their order.
    pub bedingungen: Vec<Bedingung>,
}

impl Filter {
    /// The layer of the filter.
    #[must_use]
    pub const fn schicht(&self) -> Kennung {
        self.familie.schicht()
    }
}

/// The lasting block of `sid` for one family: the package condition and the loopback flag ([`Form::Flagge`]), action block,
/// weight 10 (point 3 of the addendum; decision of the orchestrator of 10.12.2026 for the condition).
#[must_use]
pub fn sperre(sid: &Sid, familie: Familie) -> Filter {
    sperre_in_form(sid, familie, Form::Flagge)
}

/// The lasting block of `sid` for one family in the form `form`; [`sperre`] is the flag form. The address form stands for
/// the fallback and for the cases of the upgrade.
#[must_use]
pub fn sperre_in_form(sid: &Sid, familie: Familie, form: Form) -> Filter {
    let (name, feld, wert) = match (form, familie) {
        (Form::Flagge, Familie::V4) => (
            "wb-plattform: Sperre Loopback V4",
            BEDINGUNG_FLAGS,
            Wert::Flaggen(FLAG_LOOPBACK),
        ),
        (Form::Flagge, Familie::V6) => (
            "wb-plattform: Sperre Loopback V6",
            BEDINGUNG_FLAGS,
            Wert::Flaggen(FLAG_LOOPBACK),
        ),
        (Form::Adresse, Familie::V4) => (
            "wb-plattform: Sperre Loopback-Adresse V4",
            BEDINGUNG_FERNADRESSE,
            Wert::V4Netz {
                adresse: LOOPBACK_V4_NETZ,
                maske: LOOPBACK_V4_MASKE,
            },
        ),
        (Form::Adresse, Familie::V6) => (
            "wb-plattform: Sperre Loopback-Adresse V6",
            BEDINGUNG_FERNADRESSE,
            Wert::V6Netz {
                adresse: LOOPBACK_V6,
                praefix: LOOPBACK_V6_PRAEFIX,
            },
        ),
    };
    Filter {
        name,
        familie,
        aktion: Aktion::Sperren,
        provider: PROVIDER,
        gewicht: GEWICHT_SPERRE,
        lebensdauer: Lebensdauer::Dauerhaft,
        bedingungen: vec![
            Bedingung {
                feld: BEDINGUNG_PAKET,
                wert: Wert::Paket(sid.clone()),
            },
            Bedingung { feld, wert },
        ],
    }
}

/// The block pair of `sid`, V4 before V6. Both arise together or neither (decision E-5).
#[must_use]
pub fn sperrpaar(sid: &Sid) -> [Filter; 2] {
    [sperre(sid, Familie::V4), sperre(sid, Familie::V6)]
}

/// The dynamic permission of `sid` for one family and one session port: the package condition, the loopback address, the port
/// and TCP, action permit, weight 1000 (point 4 of the addendum).
#[must_use]
pub fn erlaubnis(sid: &Sid, familie: Familie, port: u16) -> Filter {
    let (name, adresse) = match familie {
        Familie::V4 => (
            "wb-plattform: Erlaubnis Sitzungsport V4",
            Wert::V4Adresse(LOOPBACK_V4),
        ),
        Familie::V6 => (
            "wb-plattform: Erlaubnis Sitzungsport V6",
            Wert::V6Adresse(LOOPBACK_V6),
        ),
    };
    Filter {
        name,
        familie,
        aktion: Aktion::Erlauben,
        provider: PROVIDER,
        gewicht: GEWICHT_ERLAUBNIS,
        lebensdauer: Lebensdauer::Dynamisch,
        bedingungen: vec![
            Bedingung {
                feld: BEDINGUNG_PAKET,
                wert: Wert::Paket(sid.clone()),
            },
            Bedingung {
                feld: BEDINGUNG_FERNADRESSE,
                wert: adresse,
            },
            Bedingung {
                feld: BEDINGUNG_FERNPORT,
                wert: Wert::Port(port),
            },
            Bedingung {
                feld: BEDINGUNG_PROTOKOLL,
                wert: Wert::Protokoll(PROTOKOLL_TCP),
            },
        ],
    }
}

/// The permissions of one run: per port the pair V4 and V6, in the order of the ports. `None` when the list is empty, holds
/// more than [`PORTS_HOECHSTENS`] ports or a port twice; stage 8 of a request refuses such a list already, and this check is
/// the second one (fail closed).
#[must_use]
pub fn erlaubnisse(sid: &Sid, ports: &[u16]) -> Option<Vec<Filter>> {
    if ports.is_empty() || ports.len() > PORTS_HOECHSTENS {
        return None;
    }
    let mut filter = Vec::with_capacity(ports.len() * Familie::BEIDE.len());
    for (i, port) in ports.iter().enumerate() {
        if ports[..i].contains(port) {
            return None;
        }
        for familie in Familie::BEIDE {
            filter.push(erlaubnis(sid, familie, *port));
        }
    }
    Some(filter)
}

/// One filter of the engine, as the enumeration of the own sublayer gives it.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Gefunden {
    /// Its key.
    pub schluessel: Kennung,
    /// The sublayer it lies in.
    pub sublayer: Kennung,
    /// Its layer.
    pub schicht: Kennung,
    /// Block or permit.
    pub aktion: Aktion,
    /// The key of its provider, if it carries one.
    pub provider: Option<Kennung>,
    /// Lasting (flag `FWPM_FILTER_FLAG_PERSISTENT`) or dynamic.
    pub lebensdauer: Lebensdauer,
    /// The value of its condition `FWPM_CONDITION_ALE_PACKAGE_ID`, if it carries one.
    pub paket: Option<Sid>,
    /// The form of its conditions ([`form_von`]); `None` when they are no form of a block.
    pub form: Option<Form>,
}

/// Which of the own objects the engine holds already.
// Four facts of the same kind, each a yes or no of one object; a type of its own would say no more than the four names.
#[allow(clippy::struct_excessive_bools)]
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Bestand {
    /// The provider stands.
    pub provider: bool,
    /// The sublayer stands.
    pub sublayer: bool,
    /// The block V4 of the SID stands, in the form the plan is made for.
    pub sperre_v4: bool,
    /// The block V6 of the SID stands, in the form the plan is made for.
    pub sperre_v6: bool,
}

impl Bestand {
    /// Whether the pair of the SID stands whole. Only then does `projekt_neu` call the helper with `SETZE` (point 3 of the
    /// addendum: never a permission without a block).
    #[must_use]
    pub const fn paar_steht(&self) -> bool {
        self.sperre_v4 && self.sperre_v6
    }
}

/// Whether a filter of the list is a block of this service for `sid`, in any form: the own sublayer, the action block, the
/// own provider, the lasting flag and the package condition with this SID. A filter of the own sublayer that fits no project
/// of this service is foreign; the service never changes it and never deletes it (point 1 of the addendum). Whether the block
/// still holds is its form ([`gueltige_sperre`]); a block of another form is stale and is replaced.
fn eigene_sperre(g: &Gefunden, sid: &Sid) -> bool {
    g.sublayer == SUBLAYER
        && g.aktion == Aktion::Sperren
        && g.provider == Some(PROVIDER)
        && g.lebensdauer == Lebensdauer::Dauerhaft
        && g.paket.as_ref() == Some(sid)
}

/// Whether a filter of the list is a block of `sid` in the form `form`. These are the marks the admin helper reads in its
/// stage 6 (addendum 2 of 04.12.2026, with the flag form since 10.12.2026), so the service counts what the helper counts.
fn gueltige_sperre(g: &Gefunden, sid: &Sid, form: Form) -> bool {
    eigene_sperre(g, sid) && g.form == Some(form)
}

/// How many blocks of `sid` in the form `form` lie at the layer V4 and how many at V6.
#[must_use]
pub fn sperren_in_form(liste: &[Gefunden], sid: &Sid, form: Form) -> (usize, usize) {
    let zahl = |schicht: Kennung| {
        liste
            .iter()
            .filter(|g| gueltige_sperre(g, sid, form) && g.schicht == schicht)
            .count()
    };
    (zahl(SCHICHT_V4), zahl(SCHICHT_V6))
}

/// Whether the blocks V4 and V6 of `sid` stand, each in every form of [`SPERRFORMEN`], counted over the list of the own
/// sublayer. A block of a stale form counts not.
#[must_use]
pub fn sperren_der_sid(liste: &[Gefunden], sid: &Sid) -> (bool, bool) {
    SPERRFORMEN.iter().fold((true, true), |(v4, v6), form| {
        let (a, b) = sperren_in_form(liste, sid, *form);
        (v4 && a > 0, v6 && b > 0)
    })
}

/// How many blocks of `sid` in a form of [`SPERRFORMEN`] lie at the layer V4 and how many at V6, counted over the list of the
/// own sublayer. The admin helper counts in its stage 6 the same way and demands exactly one block per layer; two blocks of one
/// layer let it refuse every `SETZE` (decision of the orchestrator, 04.12.2026, addendum 2), so the service reads the number
/// back and does not commit a state the helper would reject. A block of a stale form counts not, as at the helper.
#[must_use]
pub fn sperren_zaehlen(liste: &[Gefunden], sid: &Sid) -> (usize, usize) {
    SPERRFORMEN.iter().fold((0, 0), |(v4, v6), form| {
        let (a, b) = sperren_in_form(liste, sid, *form);
        (v4 + a, v6 + b)
    })
}

/// The keys of the blocks of `sid` in any form, in the order of the list: what `sperre_loeschen` deletes.
#[must_use]
pub fn eigene_sperren(liste: &[Gefunden], sid: &Sid) -> Vec<Kennung> {
    liste
        .iter()
        .filter(|g| eigene_sperre(g, sid))
        .map(|g| g.schluessel)
        .collect()
}

/// The keys of the stale blocks of `sid`, in the order of the list: own blocks whose form is no form of [`SPERRFORMEN`], among
/// them the address form up to 10.12.2026 (upgrade) and a block whose conditions are no form at all.
#[must_use]
pub fn veraltete_sperren(liste: &[Gefunden], sid: &Sid) -> Vec<Kennung> {
    liste
        .iter()
        .filter(|g| eigene_sperre(g, sid) && !g.form.is_some_and(|f| SPERRFORMEN.contains(&f)))
        .map(|g| g.schluessel)
        .collect()
}

/// What a read of the engine says about the workbench: whether the provider and the sublayer stand and which filters the own
/// sublayer holds. The read changes nothing ([`lesen_mit`]).
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Gelesen {
    /// The own provider stands.
    pub provider: bool,
    /// The own sublayer stands.
    pub sublayer: bool,
    /// Every filter of the own sublayer; empty when provider or sublayer is missing (nothing to list).
    pub filter: Vec<Gefunden>,
}

impl Gelesen {
    /// Whether the filter group of the workbench stands: the provider and the sublayer.
    #[must_use]
    pub const fn gruppe(&self) -> bool {
        self.provider && self.sublayer
    }
}

/// Reads the state of the engine for `wb pruefen` with the three read calls of [`Engine`] and no other: the provider, the sublayer
/// and, when both stand, the filters of the sublayer. No transaction, no add, no delete; the engine is never changed.
///
/// # Errors
/// The first code of a read call. A right that is missing (an administrator reads the engine) comes as a code, never as
/// "missing", so the caller can only take the read as a refusal to answer.
pub fn lesen_mit<E: Engine + ?Sized>(engine: &mut E) -> Result<Gelesen, u32> {
    let provider = engine.provider_da()?;
    let sublayer = engine.sublayer_da()?;
    let filter = if provider && sublayer {
        engine.filter_im_sublayer()?
    } else {
        Vec::new()
    };
    Ok(Gelesen {
        provider,
        sublayer,
        filter,
    })
}

/// The `AppContainer` SIDs that carry a block of this service in any form, in the order of the list, each once. This is the only
/// list of containers that the engine itself gives: a container whose blocks were deleted all is not in it.
#[must_use]
pub fn sperr_container(liste: &[Gefunden]) -> Vec<Sid> {
    let mut aus: Vec<Sid> = Vec::new();
    for g in liste {
        if let Some(sid) = &g.paket
            && eigene_sperre(g, sid)
            && !aus.contains(sid)
        {
            aus.push(sid.clone());
        }
    }
    aus
}

/// One object the service lays.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Objekt {
    /// The provider.
    Provider,
    /// The sublayer.
    Sublayer,
    /// One filter.
    Filter(Filter),
}

/// What `projekt_neu` lays for `sid`, in this order: provider, sublayer, block V4, block V6; only what `bestand` does not hold
/// already. An empty plan means that everything stands, and the service then answers with success without laying anything
/// (decision E-12). Stands only one of the two blocks, the plan holds the missing one, so that after a green run the pair
/// stands whole.
#[must_use]
pub fn plan_sperre(bestand: &Bestand, sid: &Sid) -> Vec<Objekt> {
    plan_sperre_in_form(bestand, sid, Form::Flagge)
}

/// [`plan_sperre`] for the blocks of the form `form`.
#[must_use]
pub fn plan_sperre_in_form(bestand: &Bestand, sid: &Sid, form: Form) -> Vec<Objekt> {
    let mut plan = Vec::with_capacity(4);
    if !bestand.provider {
        plan.push(Objekt::Provider);
    }
    if !bestand.sublayer {
        plan.push(Objekt::Sublayer);
    }
    if !bestand.sperre_v4 {
        plan.push(Objekt::Filter(sperre_in_form(sid, Familie::V4, form)));
    }
    if !bestand.sperre_v6 {
        plan.push(Objekt::Filter(sperre_in_form(sid, Familie::V6, form)));
    }
    plan
}

/// `FWP_E_FILTER_NOT_FOUND`.
pub const FWP_E_FILTER_NOT_FOUND: u32 = 0x8032_0003;
/// `FWP_E_PROVIDER_NOT_FOUND`.
pub const FWP_E_PROVIDER_NOT_FOUND: u32 = 0x8032_0005;
/// `FWP_E_SUBLAYER_NOT_FOUND`.
pub const FWP_E_SUBLAYER_NOT_FOUND: u32 = 0x8032_0007;
/// `FWP_E_NOT_FOUND`.
pub const FWP_E_NOT_FOUND: u32 = 0x8032_0008;
/// `FWP_E_ALREADY_EXISTS`.
pub const FWP_E_ALREADY_EXISTS: u32 = 0x8032_0009;
/// `FWP_E_DYNAMIC_SESSION_IN_PROGRESS`: a delete in a dynamic session meets an object of another session. It is the reason for
/// the two handles (decision E-7).
pub const FWP_E_DYNAMIC_SESSION_IN_PROGRESS: u32 = 0x8032_000B;
/// `FWP_E_TIMEOUT`: the lock of the engine stayed busy for the whole limit.
pub const FWP_E_TIMEOUT: u32 = 0x8032_0012;

/// Whether the code says that the object stands already: laying it is then no error of `projekt_neu`, because the result is the
/// one the plan wanted (decision E-12).
#[must_use]
pub const fn besteht_schon(code: u32) -> bool {
    code == FWP_E_ALREADY_EXISTS
}

/// Whether the code says that the object is gone already: deleting it is then a success, and `projekt_loeschen` stays
/// repeatable (point 6 of the addendum).
#[must_use]
pub const fn fehlt_schon(code: u32) -> bool {
    matches!(
        code,
        FWP_E_NOT_FOUND
            | FWP_E_FILTER_NOT_FOUND
            | FWP_E_SUBLAYER_NOT_FOUND
            | FWP_E_PROVIDER_NOT_FOUND
    )
}

/// Whether the service tries once more after [`WIEDERHOLUNG`]: only a busy lock of the engine (decision E-6, risk R-3).
#[must_use]
pub const fn wiederholen(code: u32) -> bool {
    code == FWP_E_TIMEOUT
}

/// The step of a run at the engine; it stands in the line of the protocol of a refusal.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Schritt {
    /// Opening a handle of the engine.
    Engine,
    /// `FwpmTransactionBegin0`.
    Beginn,
    /// Reading or laying the provider.
    Provider,
    /// Reading or laying the sublayer.
    Sublayer,
    /// Laying the block V4.
    SperreV4,
    /// Laying the block V6.
    SperreV6,
    /// Laying a permission.
    Erlaubnis,
    /// Enumerating the own sublayer.
    Aufzaehlen,
    /// The read back after the writes: it does not show what the run wanted.
    Rueckgelesen,
    /// Deleting a filter.
    Loeschen,
    /// `FwpmTransactionCommit0`.
    Abschluss,
}

impl Schritt {
    /// The step as it stands in a line of the protocol.
    #[must_use]
    pub const fn text(self) -> &'static str {
        match self {
            Schritt::Engine => "engine",
            Schritt::Beginn => "txn_beginn",
            Schritt::Provider => "provider",
            Schritt::Sublayer => "sublayer",
            Schritt::SperreV4 => "sperre_v4",
            Schritt::SperreV6 => "sperre_v6",
            Schritt::Erlaubnis => "erlaubnis",
            Schritt::Aufzaehlen => "aufzaehlen",
            Schritt::Rueckgelesen => "rueckgelesen",
            Schritt::Loeschen => "loeschen",
            Schritt::Abschluss => "txn_abschluss",
        }
    }
}

/// A failed run at the engine: the step and the code of the system. A code the service does not know by name gets no own
/// answer; every error of the engine is stage 18 (`dienst.intern`, fail closed).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Fehler {
    /// Where it failed.
    pub schritt: Schritt,
    /// The code of the system, 0 when the call itself was green and the read back was not.
    pub code: u32,
}

impl Fehler {
    /// The answer of the control pipe.
    #[must_use]
    pub const fn antwort(self) -> Code {
        Code::Intern
    }
}

/// The calls of the filter engine one run needs. Under Windows `src/sys/wfp_windows.rs` holds them; a dummy of the tests
/// plays them on every system. Every method gives the code of the system, so that this module decides alone which code is an
/// error and which is the wanted state.
pub trait Engine {
    /// Begins a read-write transaction.
    ///
    /// # Errors
    /// The code of `FwpmTransactionBegin0`, among them [`FWP_E_TIMEOUT`] for a busy lock.
    fn transaktion_beginnen(&mut self) -> Result<(), u32>;
    /// Aborts the transaction; nothing of it stands afterwards. A failed abort is no answer of its own: the run is already an
    /// error, and the transaction also ends with the session.
    fn transaktion_abbrechen(&mut self);
    /// Closes the transaction.
    ///
    /// # Errors
    /// The code of `FwpmTransactionCommit0`.
    fn transaktion_abschliessen(&mut self) -> Result<(), u32>;
    /// Whether the own provider stands.
    ///
    /// # Errors
    /// The code of `FwpmProviderGetByKey0`, except the one of a missing provider.
    fn provider_da(&mut self) -> Result<bool, u32>;
    /// Whether the own sublayer stands.
    ///
    /// # Errors
    /// The code of `FwpmSubLayerGetByKey0`, except the one of a missing sublayer.
    fn sublayer_da(&mut self) -> Result<bool, u32>;
    /// Every filter of the own sublayer, with the value of its package condition.
    ///
    /// # Errors
    /// The code of the enumeration.
    fn filter_im_sublayer(&mut self) -> Result<Vec<Gefunden>, u32>;
    /// Lays the own provider, lasting and without a service name (decision E-8).
    ///
    /// # Errors
    /// The code of `FwpmProviderAdd0`.
    fn provider_anlegen(&mut self) -> Result<(), u32>;
    /// Lays the own sublayer, lasting and with the own provider.
    ///
    /// # Errors
    /// The code of `FwpmSubLayerAdd0`.
    fn sublayer_anlegen(&mut self) -> Result<(), u32>;
    /// Lays `filter` under the key `schluessel`.
    ///
    /// # Errors
    /// The code of `FwpmFilterAdd0`.
    fn filter_anlegen(&mut self, filter: &Filter, schluessel: Kennung) -> Result<(), u32>;
    /// Deletes the filter `schluessel`.
    ///
    /// # Errors
    /// The code of `FwpmFilterDeleteByKey0`, among them the one of a filter that is gone already.
    fn filter_loeschen(&mut self, schluessel: Kennung) -> Result<(), u32>;
    /// 16 random bytes as the key of a new filter (decision E-2); `None` when the system gives no randomness.
    fn schluessel(&mut self) -> Option<Kennung>;
    /// Whether this is handle A, the session without a flag: it carries the lasting objects. Handle B, the dynamic session,
    /// carries the permissions of a run and answers `FWP_E_DYNAMIC_SESSION_IN_PROGRESS` for a delete of a lasting object
    /// (decision E-7). The runs below take the handle they need and refuse the other one before they touch the engine.
    fn dauerhaft(&self) -> bool;
}

/// What one run laid. Everything `false` and empty means that every object stood already.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct Angelegt {
    /// The run laid the provider.
    pub provider: bool,
    /// The run laid the sublayer.
    pub sublayer: bool,
    /// The keys of the filters the run laid, in their order.
    pub filter: Vec<Kennung>,
    /// The keys of the stale blocks the run deleted after laying the new ones ([`veraltete_sperren`], upgrade), in their order.
    pub ersetzt: Vec<Kennung>,
}

/// The step of one object of the plan.
fn schritt_des_objekts(objekt: &Objekt) -> Schritt {
    match objekt {
        Objekt::Provider => Schritt::Provider,
        Objekt::Sublayer => Schritt::Sublayer,
        Objekt::Filter(f) => schritt_des_filters(f),
    }
}

/// The step of one filter.
fn schritt_des_filters(filter: &Filter) -> Schritt {
    match (filter.aktion, filter.familie) {
        (Aktion::Sperren, Familie::V4) => Schritt::SperreV4,
        (Aktion::Sperren, Familie::V6) => Schritt::SperreV6,
        (Aktion::Erlauben, _) => Schritt::Erlaubnis,
    }
}

/// Lays the lasting block of `sid` over handle A: one read-write transaction, in it the reading of the own objects, the plan
/// of [`plan_sperre`], the read back of the pair and the commit (point 3 of the addendum). A dynamic handle is refused with
/// the step [`Schritt::Engine`], before anything is touched.
///
/// The run is idempotent: a second call for the same SID, and a project from the time before a restart of the service, lay
/// nothing and give [`Angelegt::default`]. Fails a step, the run aborts the transaction and gives the step and the code; then
/// nothing of it stands, and no half pair remains.
///
/// The upgrade (project decision, 10.12.2026): stands a block of the SID in a stale form ([`veraltete_sperren`],
/// the address form up to 10.12.2026), the run lays the blocks of [`SPERRFORMEN`] first and then deletes the stale ones, in
/// the same transaction; the read back demands exactly one block per form and layer and no stale one. `projekt_neu` and the
/// check at the start of the service both lay the block over this run before `SETZE`, so the helper, which counts only the
/// flag form, never meets a SID of this service with only the old form.
///
/// # Errors
/// [`Fehler`] with the step of the failure; its answer is always `dienst.intern`.
pub fn sperre_anlegen<E: Engine + ?Sized>(engine: &mut E, sid: &Sid) -> Result<Angelegt, Fehler> {
    if !engine.dauerhaft() {
        return Err(Fehler {
            schritt: Schritt::Engine,
            code: 0,
        });
    }
    engine.transaktion_beginnen().map_err(|code| Fehler {
        schritt: Schritt::Beginn,
        code,
    })?;
    match sperre_in_transaktion(engine, sid) {
        Ok(angelegt) => Ok(angelegt),
        Err(fehler) => {
            engine.transaktion_abbrechen();
            Err(fehler)
        }
    }
}

/// The part of [`sperre_anlegen`] inside the transaction; every error of it aborts the transaction.
fn sperre_in_transaktion<E: Engine + ?Sized>(
    engine: &mut E,
    sid: &Sid,
) -> Result<Angelegt, Fehler> {
    let fehler = |schritt: Schritt| move |code| Fehler { schritt, code };
    let provider = engine.provider_da().map_err(fehler(Schritt::Provider))?;
    let sublayer = engine.sublayer_da().map_err(fehler(Schritt::Sublayer))?;
    let liste = engine
        .filter_im_sublayer()
        .map_err(fehler(Schritt::Aufzaehlen))?;
    let mut angelegt = Angelegt::default();
    for form in SPERRFORMEN {
        let (v4, v6) = sperren_in_form(&liste, sid, *form);
        let bestand = Bestand {
            provider: provider || angelegt.provider,
            sublayer: sublayer || angelegt.sublayer,
            sperre_v4: v4 > 0,
            sperre_v6: v6 > 0,
        };
        for objekt in plan_sperre_in_form(&bestand, sid, *form) {
            let schritt = schritt_des_objekts(&objekt);
            match objekt {
                Objekt::Provider => {
                    nachsehen(engine.provider_anlegen(), schritt)?;
                    angelegt.provider = true;
                }
                Objekt::Sublayer => {
                    nachsehen(engine.sublayer_anlegen(), schritt)?;
                    angelegt.sublayer = true;
                }
                Objekt::Filter(filter) => {
                    let schluessel = engine.schluessel().ok_or(Fehler { schritt, code: 0 })?;
                    engine
                        .filter_anlegen(&filter, schluessel)
                        .map_err(fehler(schritt))?;
                    angelegt.filter.push(schluessel);
                }
            }
        }
    }
    // the upgrade: a stale block (the address form up to 10.12.2026) goes only after the new ones are laid, in the same
    // transaction, so no moment of the engine holds neither
    for schluessel in veraltete_sperren(&liste, sid) {
        match engine.filter_loeschen(schluessel) {
            Ok(()) => {}
            Err(code) if fehlt_schon(code) => {}
            Err(code) => {
                return Err(Fehler {
                    schritt: Schritt::Loeschen,
                    code,
                });
            }
        }
        angelegt.ersetzt.push(schluessel);
    }
    let nachher = engine
        .filter_im_sublayer()
        .map_err(fehler(Schritt::Aufzaehlen))?;
    let je_form_eine = SPERRFORMEN
        .iter()
        .all(|form| sperren_in_form(&nachher, sid, *form) == (1, 1));
    if !je_form_eine || !veraltete_sperren(&nachher, sid).is_empty() {
        return Err(Fehler {
            schritt: Schritt::Rueckgelesen,
            code: 0,
        });
    }
    engine
        .transaktion_abschliessen()
        .map_err(fehler(Schritt::Abschluss))?;
    Ok(angelegt)
}

/// An object that stands already is no error (decision E-12); every other code is one.
fn nachsehen(ende: Result<(), u32>, schritt: Schritt) -> Result<(), Fehler> {
    match ende {
        Ok(()) => Ok(()),
        Err(code) if besteht_schon(code) => Ok(()),
        Err(code) => Err(Fehler { schritt, code }),
    }
}

/// [`sperre_anlegen`] with the one repetition of a busy lock: fails the start of the transaction with [`FWP_E_TIMEOUT`], the
/// run waits [`WIEDERHOLUNG`] through `schlafen` and tries once more; a second timeout is the answer `dienst.intern`
/// (decision E-6). Every other error is given back at once.
///
/// # Errors
/// [`Fehler`] of the second attempt, or of the first one when its code is no busy lock.
pub fn sperre_anlegen_mit_wiederholung<E: Engine + ?Sized>(
    engine: &mut E,
    sid: &Sid,
    schlafen: &mut dyn FnMut(Duration),
) -> Result<Angelegt, Fehler> {
    match sperre_anlegen(engine, sid) {
        Err(fehler) if fehler.schritt == Schritt::Beginn && wiederholen(fehler.code) => {
            schlafen(WIEDERHOLUNG);
            sperre_anlegen(engine, sid)
        }
        ende => ende,
    }
}

/// Deletes the lasting blocks of `sid` over handle A, each over its key, in one transaction, and gives their number. A block that is gone
/// already counts as a success, so the run stays repeatable. The sublayer and the provider stay, also at the last project
/// (point 6 of the addendum); they belong to the removal by the installer.
///
/// # Errors
/// [`Fehler`] with the step of the failure; the transaction is then aborted, and both blocks stand as before.
pub fn sperre_loeschen<E: Engine + ?Sized>(engine: &mut E, sid: &Sid) -> Result<usize, Fehler> {
    if !engine.dauerhaft() {
        return Err(Fehler {
            schritt: Schritt::Engine,
            code: 0,
        });
    }
    engine.transaktion_beginnen().map_err(|code| Fehler {
        schritt: Schritt::Beginn,
        code,
    })?;
    match loeschen_in_transaktion(engine, sid) {
        Ok(anzahl) => Ok(anzahl),
        Err(fehler) => {
            engine.transaktion_abbrechen();
            Err(fehler)
        }
    }
}

/// The part of [`sperre_loeschen`] inside the transaction.
fn loeschen_in_transaktion<E: Engine + ?Sized>(engine: &mut E, sid: &Sid) -> Result<usize, Fehler> {
    let fehler = |schritt: Schritt| move |code| Fehler { schritt, code };
    let liste = engine
        .filter_im_sublayer()
        .map_err(fehler(Schritt::Aufzaehlen))?;
    let eigene = eigene_sperren(&liste, sid);
    for schluessel in &eigene {
        match engine.filter_loeschen(*schluessel) {
            Ok(()) => {}
            Err(code) if fehlt_schon(code) => {}
            Err(code) => {
                return Err(Fehler {
                    schritt: Schritt::Loeschen,
                    code,
                });
            }
        }
    }
    let nachher = engine
        .filter_im_sublayer()
        .map_err(fehler(Schritt::Aufzaehlen))?;
    // no block of the SID in any form may stay, a stale one neither
    if !eigene_sperren(&nachher, sid).is_empty() {
        return Err(Fehler {
            schritt: Schritt::Rueckgelesen,
            code: 0,
        });
    }
    engine
        .transaktion_abschliessen()
        .map_err(fehler(Schritt::Abschluss))?;
    Ok(eigene.len())
}

/// Lays the permissions of one run over handle B, the dynamic session: in one transaction per port the pair V4 and V6, and
/// gives their keys in that order (point 4 of the addendum). Handle A is refused with the step [`Schritt::Engine`]. Fails a step, the run lays nothing and the run of the agent does
/// not arise.
///
/// # Errors
/// [`Fehler`] with the step [`Schritt::Erlaubnis`] when the list of the ports breaks its bounds, else the step of the failure.
pub fn erlaubnis_anlegen<E: Engine + ?Sized>(
    engine: &mut E,
    sid: &Sid,
    ports: &[u16],
) -> Result<Vec<Kennung>, Fehler> {
    if engine.dauerhaft() {
        return Err(Fehler {
            schritt: Schritt::Engine,
            code: 0,
        });
    }
    let filter = erlaubnisse(sid, ports).ok_or(Fehler {
        schritt: Schritt::Erlaubnis,
        code: 0,
    })?;
    engine.transaktion_beginnen().map_err(|code| Fehler {
        schritt: Schritt::Beginn,
        code,
    })?;
    match erlaubnis_in_transaktion(engine, &filter) {
        Ok(schluessel) => Ok(schluessel),
        Err(fehler) => {
            engine.transaktion_abbrechen();
            Err(fehler)
        }
    }
}

/// The part of [`erlaubnis_anlegen`] inside the transaction.
fn erlaubnis_in_transaktion<E: Engine + ?Sized>(
    engine: &mut E,
    filter: &[Filter],
) -> Result<Vec<Kennung>, Fehler> {
    let mut schluessel = Vec::with_capacity(filter.len());
    for f in filter {
        let schritt = schritt_des_filters(f);
        let key = engine.schluessel().ok_or(Fehler { schritt, code: 0 })?;
        engine
            .filter_anlegen(f, key)
            .map_err(|code| Fehler { schritt, code })?;
        schluessel.push(key);
    }
    engine.transaktion_abschliessen().map_err(|code| Fehler {
        schritt: Schritt::Abschluss,
        code,
    })?;
    Ok(schluessel)
}

/// Deletes the permissions `schluessel`, each over its key, in one transaction (point 5 of the addendum). A permission that is
/// gone already counts as a success. The blocks stay, and the permissions of another run of the same SID stay untouched.
///
/// # Errors
/// [`Fehler`] with the step of the failure; the transaction is then aborted.
pub fn erlaubnis_loeschen<E: Engine + ?Sized>(
    engine: &mut E,
    schluessel: &[Kennung],
) -> Result<(), Fehler> {
    if engine.dauerhaft() {
        return Err(Fehler {
            schritt: Schritt::Engine,
            code: 0,
        });
    }
    engine.transaktion_beginnen().map_err(|code| Fehler {
        schritt: Schritt::Beginn,
        code,
    })?;
    for key in schluessel {
        let ende = match engine.filter_loeschen(*key) {
            Ok(()) => Ok(()),
            Err(code) if fehlt_schon(code) => Ok(()),
            Err(code) => Err(Fehler {
                schritt: Schritt::Loeschen,
                code,
            }),
        };
        if let Err(fehler) = ende {
            engine.transaktion_abbrechen();
            return Err(fehler);
        }
    }
    if let Err(code) = engine.transaktion_abschliessen() {
        engine.transaktion_abbrechen();
        return Err(Fehler {
            schritt: Schritt::Abschluss,
            code,
        });
    }
    Ok(())
}

/// The cases of the own security descriptor (project decision, 10.12.2026, way 1). They run on every system; the bytes are
/// compared with a form written by hand from `winnt.h`, not with the builder itself.
#[cfg(test)]
mod tests {
    use super::*;

    /// The SID of `NT SERVICE\wb-plattform` as W16 run 5 measured it in the token of the service (`token_user`).
    const GEMESSEN: &str = "S-1-5-80-3008460381-3285883375-3225195253-229837603-2978416923";

    /// The SID of the service in bytes, written out: revision 1, six sub-authorities, authority 5, then 80 and the five values,
    /// each little endian.
    const DIENST_BYTES: &str = "0106000000000005500000005d7651b3ef99dac3f5923cc0230bb30d1b0987b1";

    fn hex(bytes: &[u8]) -> String {
        bytes.iter().fold(String::new(), |mut aus, b| {
            let _ = write!(aus, "{b:02x}");
            aus
        })
    }

    /// The descriptor with the mask of the service as eight hex digits little endian, written out: the head (revision 1,
    /// control `0x9004`, no owner, group or SACL, the DACL at 20), the ACL (revision 2, 92 bytes, three entries), `SYSTEM` and
    /// the administrators with `0x000f07ff`, the service with its mask.
    fn erwartet(maske_le: &str) -> String {
        format!(
            "0100049000000000000000000000000014000000\
             02005c0003000000\
             00001400ff070f00010100000000000512000000\
             00001800ff070f0001020000000000052000000020020000\
             00002800{maske_le}{DIENST_BYTES}"
        )
    }

    #[test]
    fn die_sid_des_dienstes_ist_die_gemessene() {
        assert_eq!(dienst_sid().text(), GEMESSEN);
        assert_eq!(hex(dienst_sid().bytes()), DIENST_BYTES);
        assert_eq!(
            winsys::PLATTFORM_KONTO.strip_prefix(r"NT SERVICE\"),
            Some(DIENST)
        );
    }

    #[test]
    fn rechte_je_art() {
        assert_eq!(RECHT_VERWEISEN, 0x2);
        assert_eq!(RECHT_LESEN, 0x80);
        assert_eq!(RECHT_LOESCHEN, 0x1_0000);
        assert_eq!(RECHT_ALLES, 0xf_07ff);
        let rechte: Vec<(Eigen, u32)> = Eigen::ALLE.iter().map(|a| (*a, a.recht())).collect();
        assert_eq!(
            rechte,
            [
                (Eigen::Provider, 0x82),
                (Eigen::Sublayer, 0x82),
                (Eigen::Sperre, 0x1_0080),
                (Eigen::Erlaubnis, 0x1_0000),
            ]
        );
        // the service never gets more than it names, and never what changes the list or the owner
        for a in Eigen::ALLE {
            assert_eq!(
                a.recht() & !(RECHT_LESEN | RECHT_VERWEISEN | RECHT_LOESCHEN),
                0
            );
        }
    }

    #[test]
    fn die_art_eines_filters() {
        let s = Sid::aus_text("S-1-15-2-1-2-3-4-5-6-7").expect("form");
        for f in Familie::BEIDE {
            assert_eq!(Eigen::des_filters(&sperre(&s, f)), Eigen::Sperre);
            assert_eq!(
                Eigen::des_filters(&erlaubnis(&s, f, 41001)),
                Eigen::Erlaubnis
            );
        }
    }

    #[test]
    fn sddl_je_art() {
        let d = dienst_sid();
        let rest = format!(";;;{GEMESSEN})");
        assert_eq!(
            sddl(Eigen::Provider, &d).expect("sddl"),
            format!("D:P(A;;0xf07ff;;;SY)(A;;0xf07ff;;;BA)(A;;0x82{rest}")
        );
        assert_eq!(
            sddl(Eigen::Sublayer, &d).expect("sddl"),
            format!("D:P(A;;0xf07ff;;;SY)(A;;0xf07ff;;;BA)(A;;0x82{rest}")
        );
        assert_eq!(
            sddl(Eigen::Sperre, &d).expect("sddl"),
            format!("D:P(A;;0xf07ff;;;SY)(A;;0xf07ff;;;BA)(A;;0x10080{rest}")
        );
        assert_eq!(
            sddl(Eigen::Erlaubnis, &d).expect("sddl"),
            format!("D:P(A;;0xf07ff;;;SY)(A;;0xf07ff;;;BA)(A;;0x10000{rest}")
        );
    }

    #[test]
    fn beschreibung_byte_fuer_byte() {
        let d = dienst_sid();
        for (art, maske) in [
            (Eigen::Provider, "82000000"),
            (Eigen::Sublayer, "82000000"),
            (Eigen::Sperre, "80000100"),
            (Eigen::Erlaubnis, "00000100"),
        ] {
            let sd = beschreibung(art, &d).expect("descriptor");
            assert_eq!(hex(&sd), erwartet(maske), "{art:?}");
            assert_eq!(sd.len(), 112, "{art:?}");
            assert!(sd.len() <= BESCHREIBUNG_HOECHSTENS);
        }
    }

    /// Whether a descriptor of [`beschreibung`] is protected: `SE_DACL_PROTECTED` set in its control word.
    fn geschuetzt(sd: &[u8]) -> bool {
        u16::from_le_bytes([sd[2], sd[3]]) & 0x1000 != 0
    }

    /// The list is protected (`SE_DACL_PROTECTED` set, project decision of 10.12.2026), so no own object takes an entry of
    /// its container; and no entry of it is inherited or handed down, so no other provider of any vendor gets anything from
    /// this one (way 2 refused). The counter-check: the same bytes with the bit cleared count as unprotected.
    #[test]
    fn geschuetzt_und_ohne_vererbung() {
        assert_eq!(SD_GESCHUETZT, 0x1000);
        assert_eq!(SD_STEUERUNG, 0x8004 | SD_GESCHUETZT);
        for art in Eigen::ALLE {
            let sd = beschreibung(art, &dienst_sid()).expect("descriptor");
            assert_eq!(u16::from_le_bytes([sd[2], sd[3]]), 0x9004, "{art:?}");
            assert!(geschuetzt(&sd), "{art:?}");
            let mut offen = sd.clone();
            offen[3] &= !0x10;
            assert_eq!(u16::from_le_bytes([offen[2], offen[3]]), 0x8004, "{art:?}");
            assert!(!geschuetzt(&offen), "{art:?}");
            assert!(
                sddl(art, &dienst_sid()).expect("sddl").starts_with("D:P("),
                "{art:?}"
            );
            let mut stelle = SD_KOPF + ACL_KOPF;
            let mut anzahl = 0;
            while stelle < sd.len() {
                assert_eq!(sd[stelle], 0, "type at {stelle}");
                assert_eq!(sd[stelle + 1], 0, "flags at {stelle}");
                stelle += usize::from(u16::from_le_bytes([sd[stelle + 2], sd[stelle + 3]]));
                anzahl += 1;
            }
            assert_eq!(stelle, sd.len());
            assert_eq!(anzahl, 3);
        }
    }

    /// The largest SID (15 sub-authorities) fills the buffer of `sys/wfp_windows.rs` exactly; a smaller bound would refuse it
    /// (fail closed, but the service could not lay anything), a larger one is no bound.
    #[test]
    fn die_groesste_sid_passt() {
        let gross = Sid::aus_text("S-1-5-80-1-2-3-4-5-6-7-8-9-10-11-12-13-14").expect("form");
        assert_eq!(gross.bytes().len(), 68);
        let sd = beschreibung(Eigen::Sperre, &gross).expect("descriptor");
        // the bound is met exactly: the largest SID fills the buffer of `sys/wfp_windows.rs` (`SdPuffer`) to the last byte
        assert_eq!(sd.len(), BESCHREIBUNG_HOECHSTENS);
        assert_eq!(BESCHREIBUNG_HOECHSTENS, 148);
        assert_eq!(sd.len(), SD_KOPF + ACL_KOPF + 20 + 24 + 76);
        assert_eq!(
            u16::from_le_bytes([sd[SD_KOPF + 2], sd[SD_KOPF + 3]]),
            u16::try_from(sd.len() - SD_KOPF).expect("size")
        );
    }
}
