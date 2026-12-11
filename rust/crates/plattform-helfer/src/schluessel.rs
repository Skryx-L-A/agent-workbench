//! The fixed keys of the filter objects of the enclosure: the one place both the platform service and the admin helper read
//! them from (decision of the orchestrator, 04.12.2026, E-14; contract `rust/spec/windows-einschluss/README.md`, section
//! "Admin-Helfer").
//!
//! The helper needs them for stage 6: it counts the lasting blocks of a SID in the sublayer of the platform service
//! ([`SUBLAYER`]) at the two connect layers ([`SCHICHT_V4`], [`SCHICHT_V6`]) over the condition [`ALE_PACKAGE_ID`]. Provider
//! and sublayer have a fixed key, so that a later start names the same objects; the key of a single filter is random and
//! never stands here.
//!
//! Two kinds of key stand side by side: the four of the workbench, drawn once with `uuidgen` on 04.12.2026, and the three of
//! Windows, which come from the SDK (`fwpmu.h`) and from a measurement. Each of them is checked against its written form
//! below, so a wrong byte order cannot pass unseen.

/// A `GUID` as Windows lays it out: the first three fields in the byte order of the machine, the last eight bytes as they
/// are written. The type is `#[repr(C)]`, so its address can be handed to the filter engine.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Guid {
    /// `Data1`.
    pub d1: u32,
    /// `Data2`.
    pub d2: u16,
    /// `Data3`.
    pub d3: u16,
    /// `Data4`.
    pub d4: [u8; 8],
}

impl Guid {
    /// The usual written form, lower case, with its four hyphens: `xxxxxxxx-xxxx-xxxx-xxxx-xxxxxxxxxxxx`.
    #[must_use]
    pub fn text(&self) -> String {
        use std::fmt::Write as _;
        let mut aus = format!(
            "{:08x}-{:04x}-{:04x}-{:02x}{:02x}-",
            self.d1, self.d2, self.d3, self.d4[0], self.d4[1]
        );
        for b in &self.d4[2..] {
            // writing into a `String` never fails
            let _ = write!(aus, "{b:02x}");
        }
        aus
    }
}

/// The provider `wb-plattform`: the owner of the sublayer and of every lasting block.
pub const PROVIDER: Guid = Guid {
    d1: 0xe3b7_e26e,
    d2: 0x8845,
    d3: 0x4759,
    d4: [0xb1, 0x2e, 0x37, 0x81, 0x8f, 0xcb, 0x62, 0x20],
};

/// The sublayer `wb-plattform-einschluss`: it carries the blocks and the permissions at both connect layers. The helper
/// counts the blocks of a SID in this sublayer and nowhere else.
pub const SUBLAYER: Guid = Guid {
    d1: 0xbcfd_7911,
    d2: 0x9d24,
    d3: 0x48a5,
    d4: [0xb6, 0x0b, 0xdb, 0xd6, 0xd0, 0x98, 0xef, 0x71],
};

/// The sublayer held in reserve for the layer `RECV_ACCEPT`; no object uses it yet.
pub const SUBLAYER_HOERER: Guid = Guid {
    d1: 0xe98e_ae53,
    d2: 0xef17,
    d3: 0x4f11,
    d4: [0x8c, 0x2f, 0x1f, 0xb3, 0x3f, 0x0d, 0x0e, 0xd1],
};

/// `FWPM_LAYER_ALE_AUTH_CONNECT_V4` (Windows SDK, `fwpmu.h`).
pub const SCHICHT_V4: Guid = Guid {
    d1: 0xc38d_57d1,
    d2: 0x05a7,
    d3: 0x4c33,
    d4: [0x90, 0x4f, 0x7f, 0xbc, 0xee, 0xe6, 0x0e, 0x82],
};

/// `FWPM_LAYER_ALE_AUTH_CONNECT_V6` (Windows SDK, `fwpmu.h`).
pub const SCHICHT_V6: Guid = Guid {
    d1: 0x4a72_393b,
    d2: 0x319f,
    d3: 0x44bc,
    d4: [0x84, 0xc3, 0xba, 0x54, 0xdc, 0xb3, 0xb6, 0xb4],
};

/// `FWPM_CONDITION_ALE_PACKAGE_ID`, the condition that names the `AppContainer` SID of a filter. Measured in the Windows VM
/// on 18.11.2026; no page of the documentation writes this key out (decision of the orchestrator, 04.12.2026, E-15), so the
/// VM block reads it back from the system before anything else is measured.
pub const ALE_PACKAGE_ID: Guid = Guid {
    d1: 0x71bc_78fa,
    d2: 0xf17c,
    d3: 0x4997,
    d4: [0xa6, 0x02, 0x6a, 0xbb, 0x26, 0x1f, 0x35, 0x1c],
};

/// `FWPM_CONDITION_FLAGS`, the condition on the flags of a connection. The lasting block of a project carries it with
/// `FWP_MATCH_FLAGS_ALL_SET` on `FWP_CONDITION_FLAG_IS_LOOPBACK` (contract `windows-einschluss`, addendum N1, point 3, since
/// 10.12.2026), and stage 6 of the helper counts only a block that does.
///
/// Taken from the SDK (`windows-sys` 0.61.2, `FWPM_CONDITION_FLAGS`), not measured. A wrong value counts no block at all, so
/// `SETZE` answers `ohne_sperre` (fail closed) and the VM block sees it.
pub const FLAGS: Guid = Guid {
    d1: 0x632c_e23b,
    d2: 0x5167,
    d3: 0x435c,
    d4: [0x86, 0xd7, 0xe9, 0x03, 0x68, 0x4a, 0xa8, 0x0c],
};

/// `FWPM_CONDITION_IP_REMOTE_ADDRESS`, the condition that names the remote address of a filter. The lasting block of a
/// project carried it up to 10.12.2026 with the loopback range of its layer (`127.0.0.0/8` at V4, `::1/128` at V6); stage 6
/// counts that form no more ([`FLAGS`]). Only the cases name it, as the counter-check of the old form.
///
/// Taken from the SDK (`fwpmu.h`), not measured; like [`ALE_PACKAGE_ID`] no page of the documentation writes this key out.
pub const IP_REMOTE_ADDRESS: Guid = Guid {
    d1: 0xb235_ae9a,
    d2: 0x1d64,
    d3: 0x49b8,
    d4: [0xa4, 0x4c, 0x5f, 0xf3, 0xd9, 0x09, 0x50, 0x45],
};

#[cfg(test)]
mod tests {
    use super::*;

    /// Every key has the form it is written with in the decision, and no two of them are the same.
    #[test]
    fn jeder_schluessel_hat_seine_schreibung() {
        let alle = [
            (PROVIDER, "e3b7e26e-8845-4759-b12e-37818fcb6220"),
            (SUBLAYER, "bcfd7911-9d24-48a5-b60b-dbd6d098ef71"),
            (SUBLAYER_HOERER, "e98eae53-ef17-4f11-8c2f-1fb33f0d0ed1"),
            (SCHICHT_V4, "c38d57d1-05a7-4c33-904f-7fbceee60e82"),
            (SCHICHT_V6, "4a72393b-319f-44bc-84c3-ba54dcb3b6b4"),
            (ALE_PACKAGE_ID, "71bc78fa-f17c-4997-a602-6abb261f351c"),
            (IP_REMOTE_ADDRESS, "b235ae9a-1d64-49b8-a44c-5ff3d9095045"),
            (FLAGS, "632ce23b-5167-435c-86d7-e903684aa80c"),
        ];
        for (g, text) in alle {
            assert_eq!(g.text(), text);
        }
        let mut texte: Vec<String> = alle.iter().map(|(g, _)| g.text()).collect();
        texte.sort();
        texte.dedup();
        assert_eq!(texte.len(), alle.len(), "zwei Schlüssel sind gleich");
    }

    /// The written form keeps every nibble: the lowest and the highest key.
    #[test]
    fn die_schreibung_haelt_jede_stelle() {
        let null = Guid {
            d1: 0,
            d2: 0,
            d3: 0,
            d4: [0; 8],
        };
        assert_eq!(null.text(), "00000000-0000-0000-0000-000000000000");
        let voll = Guid {
            d1: u32::MAX,
            d2: u16::MAX,
            d3: u16::MAX,
            d4: [0xff; 8],
        };
        assert_eq!(voll.text(), "ffffffff-ffff-ffff-ffff-ffffffffffff");
        let zaehlend = Guid {
            d1: 0x0123_4567,
            d2: 0x89ab,
            d3: 0xcdef,
            d4: [0x01, 0x23, 0x45, 0x67, 0x89, 0xab, 0xcd, 0xef],
        };
        assert_eq!(zaehlend.text(), "01234567-89ab-cdef-0123-456789abcdef");
    }

    /// The layout is the one of Windows: 16 bytes, aligned like its first field.
    #[test]
    fn der_aufbau_von_windows() {
        assert_eq!(size_of::<Guid>(), 16);
        assert_eq!(align_of::<Guid>(), align_of::<u32>());
    }
}
