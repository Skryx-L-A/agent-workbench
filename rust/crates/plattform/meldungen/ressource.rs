//! The message table of an event source as a Windows resource, written without a tool of the Windows SDK (Paket-Vertrag, OPEN 41).
//!
//! Two pure steps, shared by the build scripts of `plattform` and `halter` and by their tests:
//!
//! 1. [`tabelle`] writes the data of a resource `RT_MESSAGETABLE` (11): the structure `MESSAGE_RESOURCE_DATA` with one
//!    `MESSAGE_RESOURCE_BLOCK` per run of consecutive ids and one `MESSAGE_RESOURCE_ENTRY` per id, each text in UTF-16LE with the
//!    flag `MESSAGE_RESOURCE_UNICODE`, ended with NUL and padded to 4 bytes (the form `mc.exe` writes).
//! 2. [`objekt`] wraps these data into a COFF object with one section `.rsrc`: the resource directory (type 11, name 1, language
//!    neutral 0), one `IMAGE_RESOURCE_DATA_ENTRY` and the data. The field `OffsetToData` of the data entry is an RVA; one
//!    relocation `ADDR32NB` against the symbol of the section makes the linker fill it. This is the form `windres` and `cvtres`
//!    write; `lld-link` (target msvc) and GNU `ld` (target gnu) both take it as an input object and put the section into the
//!    `.rsrc` of the program.
//!
//! The object has no time stamp and no name of a path, so the bytes depend only on the table and the machine.

/// The resource type `RT_MESSAGETABLE`.
pub const RT_MESSAGETABLE: u32 = 11;
/// The name (an id) of the one message table of a program; `FormatMessage` takes the first table it finds.
pub const NAME: u32 = 1;
/// The language of the table: `LANG_NEUTRAL` with `SUBLANG_NEUTRAL`. `FormatMessage` with language 0, as the event viewer calls
/// it, looks for the neutral language first.
pub const SPRACHE: u32 = 0;
/// `MESSAGE_RESOURCE_UNICODE`: the text of an entry is UTF-16LE.
pub const UNICODE: u16 = 1;

/// `IMAGE_FILE_MACHINE_AMD64`.
pub const MASCHINE_X64: u16 = 0x8664;
/// `IMAGE_FILE_MACHINE_ARM64`.
pub const MASCHINE_ARM64: u16 = 0xAA64;
/// `IMAGE_FILE_MACHINE_I386`.
pub const MASCHINE_X86: u16 = 0x014C;

/// The flags of the section: `IMAGE_SCN_CNT_INITIALIZED_DATA`, `IMAGE_SCN_ALIGN_4BYTES` and `IMAGE_SCN_MEM_READ`.
pub const SEKTION_FLAGS: u32 = 0x4030_0040;
/// The offset of the field `OffsetToData` of the one data entry inside the section; the relocation points here.
pub const VERWEIS: u32 = 72;
/// The offset of the message table inside the section, behind the three directories and the data entry.
pub const DATEN: u32 = 88;

/// The machine and the type of the relocation `ADDR32NB` (an RVA of 32 bits) for the target architecture `arch`
/// (`CARGO_CFG_TARGET_ARCH`); `None` for an architecture without a Windows target.
#[must_use]
pub fn maschine(arch: &str) -> Option<(u16, u16)> {
    match arch {
        // IMAGE_REL_AMD64_ADDR32NB
        "x86_64" => Some((MASCHINE_X64, 3)),
        // IMAGE_REL_ARM64_ADDR32NB
        "aarch64" => Some((MASCHINE_ARM64, 2)),
        // IMAGE_REL_I386_DIR32NB
        "x86" => Some((MASCHINE_X86, 7)),
        _ => None,
    }
}

fn u16_le(aus: &mut Vec<u8>, wert: u16) {
    aus.extend_from_slice(&wert.to_le_bytes());
}

fn u32_le(aus: &mut Vec<u8>, wert: u32) {
    aus.extend_from_slice(&wert.to_le_bytes());
}

fn laenge(n: usize) -> u32 {
    u32::try_from(n).expect("a message table holds less than 4 GiB")
}

/// One entry: its text in UTF-16LE with NUL, padded with NUL to a multiple of 4 bytes, behind `Length` and `Flags`.
fn eintrag(text: &str) -> Result<Vec<u8>, &'static str> {
    let mut zeichen: Vec<u16> = text.encode_utf16().collect();
    zeichen.push(0);
    if zeichen.len() % 2 == 1 {
        zeichen.push(0);
    }
    let laenge = u16::try_from(4 + 2 * zeichen.len()).map_err(|_| "text zu lang")?;
    let mut aus = Vec::with_capacity(usize::from(laenge));
    u16_le(&mut aus, laenge);
    u16_le(&mut aus, UNICODE);
    for z in zeichen {
        u16_le(&mut aus, z);
    }
    Ok(aus)
}

/// The data of the resource `RT_MESSAGETABLE` for `eintraege` (id and text). The ids must rise strictly, and no text may hold a
/// NUL; consecutive ids share one block.
///
/// # Errors
/// When the list is empty, an id does not rise, a text holds a NUL, or an entry is longer than 65535 bytes.
pub fn tabelle(eintraege: &[(u32, String)]) -> Result<Vec<u8>, &'static str> {
    if eintraege.is_empty() {
        return Err("keine Meldung");
    }
    let mut bloecke: Vec<(u32, u32, Vec<Vec<u8>>)> = Vec::new();
    let mut zuletzt: Option<u32> = None;
    for (id, text) in eintraege {
        if zuletzt.is_some_and(|z| *id <= z) {
            return Err("ids nicht steigend");
        }
        if text.contains('\0') {
            return Err("NUL im Text");
        }
        let e = eintrag(text)?;
        match bloecke.last_mut() {
            Some((_, hoch, liste)) if zuletzt.is_some_and(|z| z.checked_add(1) == Some(*id)) => {
                *hoch = *id;
                liste.push(e);
            }
            _ => bloecke.push((*id, *id, vec![e])),
        }
        zuletzt = Some(*id);
    }
    let mut aus = Vec::new();
    u32_le(&mut aus, laenge(bloecke.len()));
    let mut versatz = 4 + 12 * bloecke.len();
    for (tief, hoch, liste) in &bloecke {
        u32_le(&mut aus, *tief);
        u32_le(&mut aus, *hoch);
        u32_le(&mut aus, laenge(versatz));
        versatz += liste.iter().map(Vec::len).sum::<usize>();
    }
    for (_, _, liste) in bloecke {
        for e in liste {
            aus.extend_from_slice(&e);
        }
    }
    Ok(aus)
}

/// One `IMAGE_RESOURCE_DIRECTORY` with one id entry `id` that points to `ziel` (an offset in the section; the high bit marks
/// a subdirectory).
fn verzeichnis(aus: &mut Vec<u8>, id: u32, ziel: u32) {
    // Characteristics, TimeDateStamp, MajorVersion, MinorVersion
    u32_le(aus, 0);
    u32_le(aus, 0);
    u16_le(aus, 0);
    u16_le(aus, 0);
    // NumberOfNamedEntries, NumberOfIdEntries
    u16_le(aus, 0);
    u16_le(aus, 1);
    u32_le(aus, id);
    u32_le(aus, ziel);
}

/// The content of the section `.rsrc` for the message table `daten`: three directories (type, name, language), the data entry
/// and the data, padded to 4 bytes. The field at [`VERWEIS`] holds [`DATEN`]; the relocation adds the RVA of the section.
#[must_use]
pub fn sektion(daten: &[u8]) -> Vec<u8> {
    const UNTER: u32 = 0x8000_0000;
    let mut aus = Vec::with_capacity(DATEN as usize + daten.len() + 3);
    verzeichnis(&mut aus, RT_MESSAGETABLE, UNTER | 0x18);
    verzeichnis(&mut aus, NAME, UNTER | 0x30);
    verzeichnis(&mut aus, SPRACHE, VERWEIS);
    // IMAGE_RESOURCE_DATA_ENTRY: OffsetToData (relocated), Size, CodePage, Reserved
    u32_le(&mut aus, DATEN);
    u32_le(&mut aus, laenge(daten.len()));
    u32_le(&mut aus, 0);
    u32_le(&mut aus, 0);
    aus.extend_from_slice(daten);
    while aus.len() % 4 != 0 {
        aus.push(0);
    }
    aus
}

/// The COFF object for `maschine` (from [`maschine`]) with the section [`sektion`] of `daten`, its one relocation and the
/// symbol of the section with its auxiliary record.
#[must_use]
pub fn objekt((maschine, relokation): (u16, u16), daten: &[u8]) -> Vec<u8> {
    const KOPF: u32 = 20 + 40;
    let sektion = sektion(daten);
    let groesse = laenge(sektion.len());
    let relokationen = KOPF + groesse;
    let symbole = relokationen + 10;
    let mut aus = Vec::with_capacity(symbole as usize + 2 * 18 + 4);
    // IMAGE_FILE_HEADER: Machine, NumberOfSections, TimeDateStamp, PointerToSymbolTable, NumberOfSymbols,
    // SizeOfOptionalHeader, Characteristics
    u16_le(&mut aus, maschine);
    u16_le(&mut aus, 1);
    u32_le(&mut aus, 0);
    u32_le(&mut aus, symbole);
    u32_le(&mut aus, 2);
    u16_le(&mut aus, 0);
    u16_le(&mut aus, 0);
    // IMAGE_SECTION_HEADER
    aus.extend_from_slice(b".rsrc\0\0\0");
    u32_le(&mut aus, 0);
    u32_le(&mut aus, 0);
    u32_le(&mut aus, groesse);
    u32_le(&mut aus, KOPF);
    u32_le(&mut aus, relokationen);
    u32_le(&mut aus, 0);
    u16_le(&mut aus, 1);
    u16_le(&mut aus, 0);
    u32_le(&mut aus, SEKTION_FLAGS);
    aus.extend_from_slice(&sektion);
    // IMAGE_RELOCATION: VirtualAddress, SymbolTableIndex, Type
    u32_le(&mut aus, VERWEIS);
    u32_le(&mut aus, 0);
    u16_le(&mut aus, relokation);
    // IMAGE_SYMBOL `.rsrc`: Value 0, SectionNumber 1, Type 0, StorageClass IMAGE_SYM_CLASS_STATIC (3), one auxiliary record
    aus.extend_from_slice(b".rsrc\0\0\0");
    u32_le(&mut aus, 0);
    u16_le(&mut aus, 1);
    u16_le(&mut aus, 0);
    aus.extend_from_slice(&[3, 1]);
    // the auxiliary record of a section definition: Length, NumberOfRelocations, NumberOfLinenumbers, CheckSum, Number,
    // Selection, three bytes unused
    u32_le(&mut aus, groesse);
    u16_le(&mut aus, 1);
    u16_le(&mut aus, 0);
    u32_le(&mut aus, 0);
    u16_le(&mut aus, 0);
    aus.extend_from_slice(&[0, 0, 0, 0]);
    // the string table: only its own size
    u32_le(&mut aus, 4);
    aus
}
