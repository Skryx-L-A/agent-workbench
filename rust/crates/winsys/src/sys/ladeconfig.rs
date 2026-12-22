//! The load configuration of a program for `x86_64-pc-windows-gnu` (contract 8 of modellweg, section 17a.10, point 9): the structure
//! `IMAGE_LOAD_CONFIG_DIRECTORY64` of the Windows SDK with `DependentLoadFlags` = `LOAD_LIBRARY_SEARCH_SYSTEM32` (0x800), so
//! the loader takes every DLL that the program imports only from System32. The gate crt asks this of every program.
//!
//! The link editor of msvc writes this directory itself. GNU ld takes it from the symbol `_load_config_used` into entry 10 of
//! the data directories (measured with a program in C, GNU ld 2.47, 05.12.2026); without that symbol the gnu build has none.
//! So the symbol stands here only under `cfg(all(windows, target_env = "gnu", feature = "ladeconfig"))`. The structure and its
//! value are built on every system, and the test below checks size, alignment and the offset of the field against the values of
//! the SDK.
//!
//! Today `modellweg.exe` is the one program built for gnu, and only `modellweg` turns the feature `ladeconfig` on (decision of the
//! orchestrator, 18.12.2026). Without the feature no program gets the symbol: in a debug build of a test program for gnu,
//! `--gc-sections` dropped the section of the symbol while GNU ld still wrote it into entry 10 (RVA 0 - `ImageBase`, size 0), and the
//! loader refused the program with error 193. alt: "Every gnu program that links this crate gets the same load configuration; that
//! is wanted, because the gate crt asks it of every program."
//!
//! The one `unsafe` of this module is the attribute that gives the symbol its name (`export_name`): two symbols of that name
//! would collide at the link. Every other field is 0: no security cookie, no table of the guard.

/// `LOAD_LIBRARY_SEARCH_SYSTEM32` of `LoadLibraryExW`, as `DependentLoadFlags`.
pub const NUR_SYSTEM32: u16 = 0x800;

/// The size of the structure in the SDK (`sizeof(IMAGE_LOAD_CONFIG_DIRECTORY64)`, 0x140 bytes); the field `Size` carries it.
pub const GROESSE: u32 = 0x140;

/// `IMAGE_LOAD_CONFIG_CODE_INTEGRITY` of the SDK (12 bytes).
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CodeIntegrity {
    /// `Flags`.
    pub flags: u16,
    /// `Catalog`.
    pub catalog: u16,
    /// `CatalogOffset`.
    pub catalog_offset: u32,
    /// `Reserved`.
    pub reserved: u32,
}

/// `IMAGE_LOAD_CONFIG_DIRECTORY64` of the SDK, field by field in its order (the names in snake case).
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[allow(
    missing_docs,
    reason = "each field is the field of the same name in the Windows SDK"
)]
pub struct Ladeconfig {
    pub size: u32,
    pub time_date_stamp: u32,
    pub major_version: u16,
    pub minor_version: u16,
    pub global_flags_clear: u32,
    pub global_flags_set: u32,
    pub critical_section_default_timeout: u32,
    pub de_commit_free_block_threshold: u64,
    pub de_commit_total_free_threshold: u64,
    pub lock_prefix_table: u64,
    pub maximum_allocation_size: u64,
    pub virtual_memory_threshold: u64,
    pub process_affinity_mask: u64,
    pub process_heap_flags: u32,
    pub csd_version: u16,
    pub dependent_load_flags: u16,
    pub edit_list: u64,
    pub security_cookie: u64,
    pub se_handler_table: u64,
    pub se_handler_count: u64,
    pub guard_cf_check_function_pointer: u64,
    pub guard_cf_dispatch_function_pointer: u64,
    pub guard_cf_function_table: u64,
    pub guard_cf_function_count: u64,
    pub guard_flags: u32,
    pub code_integrity: CodeIntegrity,
    pub guard_address_taken_iat_entry_table: u64,
    pub guard_address_taken_iat_entry_count: u64,
    pub guard_long_jump_target_table: u64,
    pub guard_long_jump_target_count: u64,
    pub dynamic_value_reloc_table: u64,
    pub chpe_metadata_pointer: u64,
    pub guard_rf_failure_routine: u64,
    pub guard_rf_failure_routine_function_pointer: u64,
    pub dynamic_value_reloc_table_offset: u32,
    pub dynamic_value_reloc_table_section: u16,
    pub reserved2: u16,
    pub guard_rf_verify_stack_pointer_function_pointer: u64,
    pub hot_patch_table_offset: u32,
    pub reserved3: u32,
    pub enclave_configuration_pointer: u64,
    pub volatile_metadata_pointer: u64,
    pub guard_eh_continuation_table: u64,
    pub guard_eh_continuation_count: u64,
    pub guard_xfg_check_function_pointer: u64,
    pub guard_xfg_dispatch_function_pointer: u64,
    pub guard_xfg_table_dispatch_function_pointer: u64,
    pub cast_guard_os_determined_failure_mode: u64,
    pub guard_memcpy_function_pointer: u64,
}

// The size of the structure is the size of the SDK, checked when the crate is built.
const _: () = assert!(size_of::<Ladeconfig>() == GROESSE as usize);

/// The load configuration of the program: `Size` and `DependentLoadFlags`, every other field 0.
pub const LADECONFIG: Ladeconfig = Ladeconfig {
    size: GROESSE,
    time_date_stamp: 0,
    major_version: 0,
    minor_version: 0,
    global_flags_clear: 0,
    global_flags_set: 0,
    critical_section_default_timeout: 0,
    de_commit_free_block_threshold: 0,
    de_commit_total_free_threshold: 0,
    lock_prefix_table: 0,
    maximum_allocation_size: 0,
    virtual_memory_threshold: 0,
    process_affinity_mask: 0,
    process_heap_flags: 0,
    csd_version: 0,
    dependent_load_flags: NUR_SYSTEM32,
    edit_list: 0,
    security_cookie: 0,
    se_handler_table: 0,
    se_handler_count: 0,
    guard_cf_check_function_pointer: 0,
    guard_cf_dispatch_function_pointer: 0,
    guard_cf_function_table: 0,
    guard_cf_function_count: 0,
    guard_flags: 0,
    code_integrity: CodeIntegrity {
        flags: 0,
        catalog: 0,
        catalog_offset: 0,
        reserved: 0,
    },
    guard_address_taken_iat_entry_table: 0,
    guard_address_taken_iat_entry_count: 0,
    guard_long_jump_target_table: 0,
    guard_long_jump_target_count: 0,
    dynamic_value_reloc_table: 0,
    chpe_metadata_pointer: 0,
    guard_rf_failure_routine: 0,
    guard_rf_failure_routine_function_pointer: 0,
    dynamic_value_reloc_table_offset: 0,
    dynamic_value_reloc_table_section: 0,
    reserved2: 0,
    guard_rf_verify_stack_pointer_function_pointer: 0,
    hot_patch_table_offset: 0,
    reserved3: 0,
    enclave_configuration_pointer: 0,
    volatile_metadata_pointer: 0,
    guard_eh_continuation_table: 0,
    guard_eh_continuation_count: 0,
    guard_xfg_check_function_pointer: 0,
    guard_xfg_dispatch_function_pointer: 0,
    guard_xfg_table_dispatch_function_pointer: 0,
    cast_guard_os_determined_failure_mode: 0,
    guard_memcpy_function_pointer: 0,
};

/// The symbol that GNU ld takes into entry 10 of the data directories. `#[used]` keeps it in the program, although no code
/// reads it; the loader reads it.
// SAFETY: `export_name` gives the symbol the fixed name `_load_config_used`. Under `x86_64-pc-windows-gnu` no other object of
// the program defines that name: the runtime of mingw-w64 has no load configuration (measured: the gnu build without this
// symbol has LoadConfigTableRVA 0). A second definition would end the link with an error, not at run time. The value is
// constant, read only and has the layout of the SDK (`repr(C)`, size checked above and in the test).
#[cfg(all(windows, target_env = "gnu", feature = "ladeconfig"))]
#[used]
#[unsafe(export_name = "_load_config_used")]
pub static LADECONFIG_SYMBOL: Ladeconfig = LADECONFIG;

#[cfg(test)]
mod tests {
    use super::*;
    use std::mem::{align_of, offset_of};

    /// Size, alignment and the offsets of the fields that the loader and the gate crt read, against the SDK: `Size` at 0,
    /// `DependentLoadFlags` at 78 (0x4E), the structure 0x140 bytes with alignment 8 (`IMAGE_LOAD_CONFIG_DIRECTORY64`).
    #[test]
    fn the_structure_has_the_layout_of_the_sdk() {
        assert_eq!(size_of::<Ladeconfig>(), 0x140);
        assert_eq!(align_of::<Ladeconfig>(), 8);
        assert_eq!(offset_of!(Ladeconfig, size), 0);
        assert_eq!(offset_of!(Ladeconfig, dependent_load_flags), 78);
        assert_eq!(offset_of!(Ladeconfig, security_cookie), 0x58);
        assert_eq!(offset_of!(Ladeconfig, guard_flags), 0x90);
        assert_eq!(offset_of!(Ladeconfig, code_integrity), 0x94);
        assert_eq!(size_of::<CodeIntegrity>(), 12);
        assert_eq!(offset_of!(Ladeconfig, guard_memcpy_function_pointer), 0x138);
    }

    /// The value: `Size` 0x140 (320), `DependentLoadFlags` 0x800 (2048), and every other field 0, read from the debug form of
    /// the value (every field by name, also those of `CodeIntegrity`).
    #[test]
    fn the_value_sets_only_the_size_and_the_flag() {
        let text = format!("{LADECONFIG:?}");
        let felder: Vec<(&str, &str)> = text
            .split(", ")
            .filter_map(|teil| teil.rsplit_once(": "))
            .map(|(name, wert)| {
                let name = name.rsplit(' ').next().unwrap_or(name);
                (name, wert.trim_end_matches([' ', '}']))
            })
            .collect();
        assert_eq!(felder.len(), 52, "{text}");
        let gesetzt: Vec<_> = felder.iter().filter(|(_, wert)| *wert != "0").collect();
        assert_eq!(
            gesetzt,
            [&("size", "320"), &("dependent_load_flags", "2048")],
            "{text}"
        );
    }
}
