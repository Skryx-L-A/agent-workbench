//! The three files of the run folder of a person (contract `rust/spec/paket`, section "Laufordner einer Person", step 6; OPEN 40;
//! decisions of the orchestrator, 11.12.2026): after the folders, `wb laufordner anlegen <konto> --projektwurzel <pfad>` writes
//! `lauf.json`, `vorgabe.json` and `einschluss.json` into `%ProgramData%\agent-workbench\lauf\<SID>\`, from the templates that the MSI
//! installs below `<Installation>\vorlage\lauf\`, as `postinst` does under Linux.
//!
//! Everything here is pure: the form of the call, the judgement over the owner and the list of a template or of a folder of a
//! harness, the placeholders of a template and the bytes of the three files. What reads or changes the machine goes through
//! [`super::System`].
//!
//! - A file is made with `winsys::verwaltet_anlegen_mit_leser(…, Art::Datei, person)`: owner the administrators, the person only
//!   reads. A file that exists is checked and never written over.
//! - `ca_zulassung` is `offen` without the option `--ca-zulassung`; only that option sets another value (fail closed).
//! - `harness` and the folders of the harnesses come from `%ProgramData%\agent-workbench\admin\harness.json`, a file of the
//!   administrators ([`harness_datei`]); the templates of the package stay unchanged and equal to the manifest.
//! - `programmordner` names the five folders of the installation, taken from the own program path (canonical, never redirected), and
//!   the folders of the harnesses, each checked before any file is written ([`harness_urteil`]).

use super::Ende;
use serde_json::{Map, Value};
use winsys::Sid;

/// The most entries of `projektwurzeln` and of `programmordner` (stage 7 of contract windows-einschluss).
pub const LISTE_MAX: usize = 16;

/// The largest enclosure file (stage 1 of contract windows-einschluss).
pub const EINSCHLUSS_MAX: usize = 4096;

/// The largest `lauf.json` and `vorgabe.json` (`lauf::konfig_form::KONFIG_MAX`, `VORGABE_MAX`).
pub const DATEI_MAX: usize = 65_536;

/// The folders of the installation below it, in this order; the first is the folder of the installation itself (measured in the
/// VM on 11.12.2026: `C:\Program Files\agent-workbench`, `\bin`, `\lib`, `\lib\brain`, `\lib\gate`).
pub const PROGRAMMORDNER: [&str; 5] = ["", "bin", "lib", "lib\\brain", "lib\\gate"];

/// The folder of the templates below the installation.
pub const VORLAGE_ORDNER: &str = "vorlage\\lauf";

/// The file of the harnesses below the level `%ProgramData%\agent-workbench`, next to `firmenvorgabe.json`.
pub const HARNESS_DATEI: &str = "admin\\harness.json";

/// The harnesses that `lauf.json` knows (`lauf::konfig_form`).
pub const HARNESSE: [&str; 4] = ["claude", "copilot", "pi", "opencode"];

/// The three files of the run folder, in the order in which they are made.
pub const DATEIEN: [&str; 3] = ["lauf.json", "vorgabe.json", "einschluss.json"];

/// The folder of the data of the person below the profile (contract `start`, step 3, F1: `<LocalAppData>\agent-workbench`).
pub const DATEN_IM_PROFIL: &str = "AppData\\Local\\agent-workbench";

/// The answer of the firm on the local CA in `lauf.json` (contract 8, section 12).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ca {
    /// `offen`, the default without the option (fail closed).
    Offen,
    /// `zugelassen`, only with `--ca-zulassung zugelassen`.
    Zugelassen,
    /// `abgelehnt`.
    Abgelehnt,
}

impl Ca {
    /// The value in `lauf.json`.
    #[must_use]
    pub fn text(self) -> &'static str {
        match self {
            Ca::Offen => "offen",
            Ca::Zugelassen => "zugelassen",
            Ca::Abgelehnt => "abgelehnt",
        }
    }

    fn aus(text: &str) -> Option<Ca> {
        match text {
            "offen" => Some(Ca::Offen),
            "zugelassen" => Some(Ca::Zugelassen),
            "abgelehnt" => Some(Ca::Abgelehnt),
            _ => None,
        }
    }
}

/// The call `wb laufordner anlegen <konto> --projektwurzel <pfad> … [--ca-zulassung <wert>]`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Aufruf {
    /// The account or the SID in text form.
    pub konto: String,
    /// The project roots, 1 to [`LISTE_MAX`], in the order of the call.
    pub projektwurzeln: Vec<String>,
    /// The value of `ca_zulassung`.
    pub ca: Ca,
}

/// Whether two paths count as equal for the refusal of a doubled project root: equal after lower case (Unicode). This counts more
/// pairs as equal than the system does, so it only refuses more; stage 7 of the enclosure file checks again with its own rule.
fn gleich(a: &str, b: &str) -> bool {
    a.to_lowercase() == b.to_lowercase()
}

/// Reads the arguments after `laufordner anlegen`. The first one is the account; then only the options, each with its value.
///
/// # Errors
/// [`Ende::Aufruf`] for no account, an unknown option, an option without its value, a second `--ca-zulassung` or a value of it
/// that is not `zugelassen`, `offen` or `abgelehnt`; [`Ende::ProjektwurzelFehlt`] without `--projektwurzel`;
/// [`Ende::ProjektwurzelForm`] for a root without the form of `winsys::windows_pfad`, a doubled root, or more than [`LISTE_MAX`].
pub fn aufruf(argumente: &[&str]) -> Result<Aufruf, Ende> {
    let Some((konto, rest)) = argumente.split_first() else {
        return Err(Ende::Aufruf);
    };
    let mut projektwurzeln: Vec<String> = Vec::new();
    let mut ca = None;
    let mut i = 0;
    while i < rest.len() {
        let wert = rest.get(i + 1).ok_or(Ende::Aufruf)?;
        match rest[i] {
            "--projektwurzel" => {
                if !winsys::windows_pfad(wert)
                    || projektwurzeln.iter().any(|w| gleich(w, wert))
                    || projektwurzeln.len() == LISTE_MAX
                {
                    return Err(Ende::ProjektwurzelForm);
                }
                projektwurzeln.push((*wert).to_owned());
            }
            "--ca-zulassung" if ca.is_none() => ca = Some(Ca::aus(wert).ok_or(Ende::Aufruf)?),
            _ => return Err(Ende::Aufruf),
        }
        i += 2;
    }
    if projektwurzeln.is_empty() {
        return Err(Ende::ProjektwurzelFehlt);
    }
    Ok(Aufruf {
        konto: (*konto).to_owned(),
        projektwurzeln,
        ca: ca.unwrap_or(Ca::Offen),
    })
}

// ---- The list of a template or of a folder of a harness ---------------------------------------------------------------------

/// One entry of an access list as `winsys::deskriptor` reads it at an open handle.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ace {
    /// An allowing entry (`ACCESS_ALLOWED_ACE`).
    pub erlaubt: bool,
    /// `AceFlags`.
    pub flags: u8,
    /// The access mask.
    pub maske: u32,
    /// The SID of the entry.
    pub sid: Sid,
}

/// The owner and the list of an entry, read at its open handle.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Liste {
    /// The owner.
    pub besitzer: Sid,
    /// The entries of the list, denying ones included.
    pub eintraege: Vec<Ace>,
}

/// `INHERIT_ONLY_ACE`: the entry counts only for the entries below, not for this one.
const NUR_VERERBT: u8 = 0x08;

/// Every right that changes an entry or the entries below it: `FILE_WRITE_DATA`, `FILE_APPEND_DATA`, `FILE_WRITE_EA`,
/// `FILE_DELETE_CHILD`, `FILE_WRITE_ATTRIBUTES`, `DELETE`, `WRITE_DAC`, `WRITE_OWNER`, `ACCESS_SYSTEM_SECURITY`, `MAXIMUM_ALLOWED`,
/// `GENERIC_ALL` and `GENERIC_WRITE`.
pub const SCHREIBEN: u32 = 0x2
    | 0x4
    | 0x10
    | 0x40
    | 0x100
    | 0x1_0000
    | 0x4_0000
    | 0x8_0000
    | 0x0100_0000
    | 0x0200_0000
    | 0x1000_0000
    | 0x4000_0000;

/// Read and execute of a folder (`0x1200a9`).
pub const LESEN_AUSFUEHREN: u32 = 0x0012_00a9;

/// `GENERIC_READ` and `GENERIC_EXECUTE` together, the generic form of [`LESEN_AUSFUEHREN`].
const GENERISCH_LESEN_AUSFUEHREN: u32 = 0x8000_0000 | 0x2000_0000;

/// `GENERIC_ALL`.
const GENERISCH_ALLES: u32 = 0x1000_0000;

/// `NT SERVICE\TrustedInstaller`.
pub const TRUSTED_INSTALLER: &str =
    "S-1-5-80-956008885-3418522649-1831038044-1853292631-2271478464";

/// `CREATOR OWNER`: an entry of it counts only as a template for the entries made below by their owner.
const ERSTELLER: &str = "S-1-3-0";

/// `ALL APPLICATION PACKAGES` and `ALL RESTRICTED APPLICATION PACKAGES`.
pub const APPCONTAINER: [&str; 2] = ["S-1-15-2-1", "S-1-15-2-2"];

fn ist(sid: &Sid, text: &str) -> bool {
    sid.text() == text
}

/// Whether `sid` is one of the accounts that keep the installation: the administrators, `SYSTEM` or `TrustedInstaller`.
#[must_use]
pub fn verwaltung(sid: &Sid) -> bool {
    *sid == Sid::administratoren() || *sid == Sid::system() || ist(sid, TRUSTED_INSTALLER)
}

/// The judgement over a template and over a folder of a harness (decisions of the orchestrator, 11.12.2026, conditions 1 and 2
/// and point b): the owner is the administrators, `SYSTEM` or `TrustedInstaller`, and no allowing entry of another SID gives a right
/// of [`SCHREIBEN`], also not one that is only handed down. So neither the person nor the users nor anyone else can change the entry
/// or put a file below it. The one exception is an entry of `CREATOR OWNER` that is only handed down (as in `Program Files`): it gives
/// rights only to the owner of an entry made below, and only the accounts above can make one. A denying entry may name anyone.
#[must_use]
pub fn verwaltung_urteil(liste: &Liste) -> bool {
    verwaltung(&liste.besitzer)
        && liste.eintraege.iter().all(|e| {
            !e.erlaubt
                || verwaltung(&e.sid)
                || (ist(&e.sid, ERSTELLER) && e.flags & NUR_VERERBT != 0)
                || e.maske & SCHREIBEN == 0
        })
}

/// The judgement over a folder of a harness (decision of the orchestrator, 11.12.2026, point b): [`verwaltung_urteil`], and an
/// allowing entry of `ALL APPLICATION PACKAGES` or `ALL RESTRICTED APPLICATION PACKAGES` that counts for the folder itself gives read
/// and execute ([`LESEN_AUSFUEHREN`], or `GENERIC_READ` with `GENERIC_EXECUTE`, or `GENERIC_ALL`), so the harness can run in the
/// `AppContainer`.
#[must_use]
pub fn harness_urteil(liste: &Liste) -> bool {
    verwaltung_urteil(liste)
        && liste.eintraege.iter().any(|e| {
            e.erlaubt
                && e.flags & NUR_VERERBT == 0
                && APPCONTAINER.iter().any(|t| ist(&e.sid, t))
                && (e.maske & LESEN_AUSFUEHREN == LESEN_AUSFUEHREN
                    || e.maske & GENERISCH_LESEN_AUSFUEHREN == GENERISCH_LESEN_AUSFUEHREN
                    || e.maske & GENERISCH_ALLES != 0)
        })
}

// ---- The values and the three files -----------------------------------------------------------------------------------------

/// The values of the machine and the person that the placeholders of a template take.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Werte {
    /// The folder of the installation, canonical (`@installation@`).
    pub installation: String,
    /// `<profile of the person>\AppData\Local\agent-workbench` (`@daten@`).
    pub daten: String,
    /// `%ProgramData%\agent-workbench\protokoll\<SID>` (`@protokoll@`).
    pub protokoll: String,
    /// The folder of Windows of the system (`@windows@`).
    pub windows: String,
}

/// The folders of the installation `installation` in the order of [`PROGRAMMORDNER`].
#[must_use]
pub fn programmordner(installation: &str) -> Vec<String> {
    PROGRAMMORDNER
        .iter()
        .map(|u| {
            if u.is_empty() {
                installation.to_owned()
            } else {
                format!("{installation}\\{u}")
            }
        })
        .collect()
}

/// The path of a template below the installation.
#[must_use]
pub fn vorlage_pfad(installation: &str, name: &str) -> String {
    format!("{installation}\\{VORLAGE_ORDNER}\\{name}")
}

/// The folder of the data of the person below its profile `profil`. `None` when it has not the form of `winsys::windows_pfad`.
#[must_use]
pub fn daten(profil: &str) -> Option<String> {
    let basis = profil.strip_suffix('\\').unwrap_or(profil);
    let p = format!("{basis}\\{DATEN_IM_PROFIL}");
    winsys::windows_pfad(&p).then_some(p)
}

/// Replaces a placeholder at the start of `text`: `@installation@`, `@daten@`, `@protokoll@` or `@windows@`, followed by the end or
/// by `\`. A text that does not start with `@` stays as it is (an `@` inside a path, such as `node_modules\@scope`, is allowed).
fn ersetzen(text: &str, w: &Werte) -> Option<String> {
    if !text.starts_with('@') {
        return Some(text.to_owned());
    }
    let platz = [
        ("@installation@", &w.installation),
        ("@daten@", &w.daten),
        ("@protokoll@", &w.protokoll),
        ("@windows@", &w.windows),
    ];
    platz.iter().find_map(|(name, wert)| {
        let rest = text.strip_prefix(name)?;
        (rest.is_empty() || rest.starts_with('\\')).then(|| format!("{wert}{rest}"))
    })
}

/// Replaces the placeholders in every text of `wert`, keys excluded. `None` for a text that starts with `@` and has no known
/// placeholder.
fn alle_ersetzen(wert: &mut Value, w: &Werte) -> Option<()> {
    match wert {
        Value::String(t) => {
            *t = ersetzen(t, w)?;
            Some(())
        }
        Value::Array(l) => l.iter_mut().try_for_each(|x| alle_ersetzen(x, w)),
        Value::Object(m) => m.values_mut().try_for_each(|x| alle_ersetzen(x, w)),
        _ => Some(()),
    }
}

/// Whether `pfad` is the folder `installation` or lies below it (lower case, so it only refuses more).
fn in_installation(pfad: &str, installation: &str) -> bool {
    let p = pfad.to_lowercase();
    let i = installation.to_lowercase();
    p == i || p.starts_with(&format!("{i}\\"))
}

/// The template of `lauf.json`, read and checked: an object with `fassung` 1 and `ca_zulassung` `offen` (the template never allows
/// the CA itself), without `harness` and `programmordner` (both come from `harness.json` and the installation). The placeholders
/// are replaced.
#[derive(Debug, Clone, PartialEq)]
pub struct LaufVorlage {
    /// The object with the placeholders replaced.
    felder: Map<String, Value>,
}

/// Reads the template of `lauf.json` (at most [`DATEI_MAX`] bytes, no key twice).
///
/// # Errors
/// [`Ende::VorlageForm`] for every fault of the form.
pub fn lauf_vorlage(bytes: &[u8], w: &Werte) -> Result<LaufVorlage, Ende> {
    if bytes.len() > DATEI_MAX {
        return Err(Ende::VorlageForm);
    }
    let Ok(Value::Object(mut felder)) = crate::ohne_doppel::lesen(bytes) else {
        return Err(Ende::VorlageForm);
    };
    if felder.get("fassung") != Some(&Value::from(1))
        || felder.get("ca_zulassung") != Some(&Value::from(Ca::Offen.text()))
        || felder.contains_key("harness")
        || felder.contains_key("programmordner")
    {
        return Err(Ende::VorlageForm);
    }
    for wert in felder.values_mut() {
        alle_ersetzen(wert, w).ok_or(Ende::VorlageForm)?;
    }
    Ok(LaufVorlage { felder })
}

/// The file of the harnesses of the administrators, `%ProgramData%\agent-workbench\admin\harness.json` (decision of the
/// orchestrator, 11.12.2026): `{"fassung":1,"harness":{"<name>":"<programm>",…},"programmordner":["<ordner>",…]}`.
#[derive(Debug, Clone, PartialEq)]
pub struct Harness {
    /// The program of each harness, by its name ([`HARNESSE`]).
    pub harness: Map<String, Value>,
    /// The folders of the harnesses, in their order.
    pub ordner: Vec<String>,
}

/// Reads the file of the harnesses (at most [`DATEI_MAX`] bytes, no key twice): exactly the keys `fassung` (1), `harness` (an object
/// of 1 to 4 harnesses of [`HARNESSE`], each a path of the form of `winsys::windows_pfad`) and `programmordner` (1 or more folders of
/// that form, none twice, none in the installation, with the five folders of the installation at most [`LISTE_MAX`]). Each program
/// lies below one of the folders, so it is inside the enclosure.
///
/// # Errors
/// [`Ende::HarnessForm`] for every fault of the form.
pub fn harness_datei(bytes: &[u8], installation: &str) -> Result<Harness, Ende> {
    if bytes.len() > DATEI_MAX {
        return Err(Ende::HarnessForm);
    }
    let Ok(Value::Object(mut felder)) = crate::ohne_doppel::lesen(bytes) else {
        return Err(Ende::HarnessForm);
    };
    if felder.len() != 3 || felder.remove("fassung") != Some(Value::from(1)) {
        return Err(Ende::HarnessForm);
    }
    let (Some(Value::Object(harness)), Some(Value::Array(liste))) =
        (felder.remove("harness"), felder.remove("programmordner"))
    else {
        return Err(Ende::HarnessForm);
    };
    let ordner = liste
        .iter()
        .map(|x| match x {
            Value::String(t) if winsys::windows_pfad(t) && !in_installation(t, installation) => {
                Some(t.clone())
            }
            _ => None,
        })
        .collect::<Option<Vec<_>>>()
        .ok_or(Ende::HarnessForm)?;
    let programm_gut = |name: &String, wert: &Value| {
        let Value::String(p) = wert else { return false };
        HARNESSE.contains(&name.as_str())
            && winsys::windows_pfad(p)
            && ordner.iter().any(|o| {
                p.to_lowercase()
                    .starts_with(&format!("{}\\", o.to_lowercase()))
            })
    };
    if harness.is_empty()
        || ordner.is_empty()
        || PROGRAMMORDNER.len() + ordner.len() > LISTE_MAX
        || ordner
            .iter()
            .enumerate()
            .any(|(i, a)| ordner[..i].iter().any(|b| gleich(a, b)))
        || !harness.iter().all(|(n, w)| programm_gut(n, w))
    {
        return Err(Ende::HarnessForm);
    }
    Ok(Harness { harness, ordner })
}

/// The bytes of `lauf.json`: the template with `ca_zulassung` set to `ca`, `harness` from the file of the harnesses and
/// `programmordner` set to `ordner` (the folders of the installation, then the checked folders of the harnesses in their canonical
/// form).
///
/// # Errors
/// [`Ende::VorlageForm`] when the result is longer than [`DATEI_MAX`].
pub fn lauf_json(
    vorlage: &LaufVorlage,
    ca: Ca,
    harness: &Harness,
    ordner: &[String],
) -> Result<Vec<u8>, Ende> {
    let mut felder = vorlage.felder.clone();
    felder.insert("ca_zulassung".to_owned(), Value::from(ca.text()));
    felder.insert("harness".to_owned(), Value::Object(harness.harness.clone()));
    felder.insert(
        "programmordner".to_owned(),
        Value::Array(ordner.iter().map(|o| Value::from(o.as_str())).collect()),
    );
    let mut bytes =
        serde_json::to_vec_pretty(&Value::Object(felder)).map_err(|_| Ende::VorlageForm)?;
    bytes.push(b'\n');
    if bytes.len() > DATEI_MAX {
        return Err(Ende::VorlageForm);
    }
    Ok(bytes)
}

/// The bytes of `vorgabe.json`: the template unchanged (the first-start profile of contract 2, as `postinst` copies it under Linux).
/// The template must be a JSON object without a key twice, at most [`DATEI_MAX`] bytes; `lauf` checks its form at the start.
///
/// # Errors
/// [`Ende::VorlageForm`].
pub fn vorgabe_json(bytes: &[u8]) -> Result<Vec<u8>, Ende> {
    if bytes.len() > DATEI_MAX || !matches!(crate::ohne_doppel::lesen(bytes), Ok(Value::Object(_)))
    {
        return Err(Ende::VorlageForm);
    }
    Ok(bytes.to_vec())
}

/// The bytes of `einschluss.json` (contract windows-einschluss, "Einschlussdatei"): `fassung` 1, the project roots of the call,
/// the program folders `ordner` (the same list as in `lauf.json`), `shell` `powershell`.
///
/// # Errors
/// [`Ende::ProjektwurzelForm`] when the file would be longer than [`EINSCHLUSS_MAX`] (the project roots are the part that grows).
pub fn einschluss_json(projektwurzeln: &[String], ordner: &[String]) -> Result<Vec<u8>, Ende> {
    let mut felder = Map::new();
    felder.insert("fassung".to_owned(), Value::from(1));
    felder.insert(
        "projektwurzeln".to_owned(),
        Value::Array(
            projektwurzeln
                .iter()
                .map(|o| Value::from(o.as_str()))
                .collect(),
        ),
    );
    felder.insert(
        "programmordner".to_owned(),
        Value::Array(ordner.iter().map(|o| Value::from(o.as_str())).collect()),
    );
    felder.insert("shell".to_owned(), Value::from("powershell"));
    let mut bytes =
        serde_json::to_vec(&Value::Object(felder)).map_err(|_| Ende::ProjektwurzelForm)?;
    bytes.push(b'\n');
    if bytes.len() > EINSCHLUSS_MAX {
        return Err(Ende::ProjektwurzelForm);
    }
    Ok(bytes)
}

#[cfg(test)]
mod tests;
