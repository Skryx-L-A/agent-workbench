//! The macOS profile of a run: the Seatbelt text (SBPL) that "Lauf starten" builds from a typed description and gives to
//! `/usr/bin/sandbox-exec -f` (contract `rust/spec/macos-einschluss`, version 1, section "Profil", and version 2,
//! sections 1, 3 and 6.3).
//!
//! This part is pure: description in, text or refusal out. It runs and is tested on every platform against the cases of
//! the contract (`tests/seatbelt_faelle.rs`). Nothing here starts `sandbox-exec`, writes a file or asks the system; that
//! is the call of steps 6a to 8f, a later part.
//!
//! - [`bauen`] builds the profile after version 2: the refusals of version 2 (resolved paths, place of the search
//!   socket), then the build of version 1, with the two lines of the own git folder of the agent when the description has
//!   the field `git` (version 2, section 6.3).
//! - [`bauen_fassung_1`] is the build of version 1 alone; the cases of version 1 name the search socket at its old place
//!   below the home, which version 2 refuses.
//! - [`text_pruefen`] is the second check on the finished text (version 1, "Prüfung am Text").
//! - [`grenze`] and [`such_socket_pfad`] are the path barrier with a direction (version 2, section 3.4) and the path of
//!   the search socket (version 2, section 3.2).
//!
//! The refusals use the variants of [`Fehler`] with the names of the contract: `BeschreibungUngueltig`, `Verboten`,
//! `Ueberlappt`.

mod pfad;
mod sockpfad;

#[cfg(test)]
mod tests;

pub use pfad::{
    Richtung, Unaufgeloest, falten, grenze, innerhalb, posixpfad, ueberlappt, unaufgeloest,
};
pub use sockpfad::{SockpfadFehler, TEMP_ANFANG, such_socket_pfad};

use crate::Fehler;

/// The longest path of a Unix socket in bytes: `sun_path` holds 104 bytes under macOS with the closing NUL (version 2,
/// section 3.1, measured S1).
pub const SUN_PATH_MAX: usize = 103;

/// The system paths the profile opens for reading and mapping (version 1, "Profil"); the folder of the Command Line Tools
/// is the rule for git (H9, measured in run 3).
pub const SYSTEM_LESEN: [&str; 10] = [
    "/usr",
    "/bin",
    "/sbin",
    "/System",
    "/Library/Apple",
    "/Library/Developer/CommandLineTools",
    "/private/etc",
    "/private/var/db/timezone",
    "/private/var/db/dyld",
    "/private/var/select",
];

/// A working folder or home equal to one of these, without regard to spelling, is forbidden.
const SYSTEM_VERBOTEN: [&str; 18] = [
    "/",
    "/Users",
    "/System",
    "/Library",
    "/Applications",
    "/private",
    "/private/tmp",
    "/private/var",
    "/tmp",
    "/var",
    "/etc",
    "/dev",
    "/Volumes",
    "/usr",
    "/bin",
    "/sbin",
    "/opt",
    "/cores",
];

/// A working folder or home below (or equal to) one of these is forbidden.
const SYSTEM_UNTER: [&str; 12] = [
    "/System",
    "/usr",
    "/bin",
    "/sbin",
    "/Library",
    "/Applications",
    "/private/etc",
    "/private/var/db",
    "/dev",
    "/etc",
    "/var",
    "/opt/homebrew",
];

/// A released path with one of these parts is forbidden (the parts of secrets of the Linux build, and `Keychains`).
const GEHEIMNIS_TEILE: [&str; 11] = [
    ".aws",
    ".config",
    ".docker",
    ".gnupg",
    ".kube",
    ".secrets-sync",
    ".ssh",
    "90-secrets",
    ".env",
    ".copilot",
    "Keychains",
];

/// The login stores below the home (version 1, `ANMELDESPEICHER` of the reference): never released, and closed again by
/// the barrier line at the end of the profile.
pub const ANMELDESPEICHER: [&str; 34] = [
    ".ssh",
    ".gnupg",
    ".aws",
    ".azure",
    ".kube",
    ".docker",
    ".copilot",
    ".config/gh",
    ".config/gcloud",
    ".config/op",
    ".password-store",
    ".netrc",
    ".git-credentials",
    ".npmrc",
    ".pypirc",
    ".cargo/credentials.toml",
    ".claude",
    ".claude.json",
    ".codex",
    ".pi",
    ".gemini",
    ".qwen",
    ".local/share/opencode",
    "Library/Keychains",
    "Library/Cookies",
    "Library/Safari",
    "Library/Mail",
    "Library/Messages",
    "Library/Application Support/Google/Chrome",
    "Library/Application Support/Firefox",
    "Library/Application Support/BraveSoftware",
    "Library/Application Support/Microsoft Edge",
    "Library/Application Support/1Password",
    "Library/Group Containers",
];

/// The folder of git of the Command Line Tools: with the field `git` it stands in `PATH` before `/usr/bin` (version 2,
/// section 6.3, point 4).
pub const CLT_BIN: &str = "/Library/Developer/CommandLineTools/usr/bin";

/// The ports of the session (version 1, "Netz"): the port of the model way, and the port of the exit only when the
/// session has an own process for it.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Sitzungsports {
    /// The port of the model way; required.
    pub modellweg: Option<u32>,
    /// The port of the exit; only with an own process for it.
    pub ausgang: Option<u32>,
}

/// The environment the starter sets (version 1, "Umgebung"); the build checks it against the home of the session.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct MacUmgebung {
    /// `HOME`: must be the home of the session.
    pub home: String,
    /// `PATH`.
    pub path: String,
    /// `TERM`.
    pub term: String,
    /// `LANG`.
    pub lang: String,
    /// `TMPDIR`: really below the home of the session.
    pub tmpdir: String,
}

/// The field `git` of the description under macOS (version 2, section 6.3, point 2): the folders of the repository of the
/// person that the two lines of the profile name, and the folder of the bundle.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct MacGit {
    /// `<repo>`: the folder of the repository of the person (from the field `git` of the start file), resolved.
    pub repo: String,
    /// `<git>/objects` of the person, resolved; `None` for a full copy, which needs no line.
    pub objekte: Option<String>,
    /// The hook folder of the export gate; it is no folder of the person and never overlaps her repository.
    pub hookordner: String,
    /// The folder of the host for the bundle; only in the short run for the bundle.
    pub ausgabe: Option<String>,
}

/// The description of a run under macOS (version 1, "Einschlussbeschreibung"; the fields of the cases of the form
/// `profil`). All paths are POSIX paths as text; version 2 wants them resolved (section 3.3).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct MacBeschreibung {
    /// The harness, an identifier of the harness table of contract 1.
    pub harness: String,
    /// The working folder: read and write.
    pub arbeitsordner: String,
    /// The program folders: read and map.
    pub programmordner: Vec<String>,
    /// The home of the session (field `zustand` of the cases): read and write, `HOME` of the run.
    pub sitzungsheim: String,
    /// The real home of the person: only for the barriers, never released.
    pub heim: String,
    /// The search socket of the session, as a `path-literal`.
    pub such_socket: String,
    /// The file `kennung` of the run in the folder of the service.
    pub merkmal: String,
    /// The ports of the session.
    pub sitzungsports: Sitzungsports,
    /// The environment of the run.
    pub umgebung: MacUmgebung,
    /// The protected folders: closed again by the barrier line.
    pub geschuetzt: Vec<String>,
    /// The command line of the harness.
    pub argv: Vec<String>,
    /// The own git folder of the agent (version 2, section 6.3); `None` without the export gate.
    pub git: Option<MacGit>,
}

/// The finished profile: its text, one rule per line, closed with a line feed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Seatbelt {
    text: String,
}

impl Seatbelt {
    /// The SBPL text.
    #[must_use]
    pub fn text(&self) -> &str {
        &self.text
    }
}

/// The identifier form of the contracts: `^[a-z0-9][a-z0-9._-]{0,63}$`.
#[must_use]
pub fn kennung_gut(k: &str) -> bool {
    let b = k.as_bytes();
    let erstes = |c: u8| c.is_ascii_lowercase() || c.is_ascii_digit();
    !b.is_empty()
        && b.len() <= 64
        && erstes(b[0])
        && b[1..]
            .iter()
            .all(|&c| erstes(c) || matches!(c, b'.' | b'_' | b'-'))
}

/// A character the contract counts as a control character: U+0000 to U+001F and U+007F to U+009F.
fn steuer(c: char) -> bool {
    matches!(c, '\u{0}'..='\u{1f}' | '\u{7f}'..='\u{9f}')
}

/// Builds the profile after version 2: first the refusals of version 2, section 1 (every path resolved, the search socket
/// below `/private/var/folders/`), then the build of version 1 with the field `git` (section 6.3).
///
/// # Errors
/// [`Fehler::BeschreibungUngueltig`], [`Fehler::Verboten`] or [`Fehler::Ueberlappt`] with the field that refuses.
pub fn bauen(b: &MacBeschreibung) -> Result<Seatbelt, Fehler> {
    let mut pfade: Vec<&str> = vec![
        b.arbeitsordner.as_str(),
        b.sitzungsheim.as_str(),
        b.heim.as_str(),
        b.such_socket.as_str(),
        b.merkmal.as_str(),
        b.umgebung.home.as_str(),
        b.umgebung.tmpdir.as_str(),
    ];
    pfade.extend(b.programmordner.iter().map(String::as_str));
    pfade.extend(b.geschuetzt.iter().map(String::as_str));
    if let Some(g) = &b.git {
        pfade.push(g.repo.as_str());
        pfade.push(g.hookordner.as_str());
        pfade.extend(g.objekte.as_deref());
        pfade.extend(g.ausgabe.as_deref());
    }
    if pfade.iter().any(|p| unaufgeloest(p)) {
        return Err(Fehler::BeschreibungUngueltig("path not resolved"));
    }
    if !b.such_socket.starts_with(TEMP_ANFANG) {
        return Err(Fehler::BeschreibungUngueltig(
            "search socket outside the temp folder of the user",
        ));
    }
    bauen_mit(b, true)
}

/// The build of version 1 alone (without the refusals of version 2 and without the field `git`). Only the cases of
/// version 1 use it: they name the search socket at its old place below the home.
///
/// # Errors
/// As [`bauen`].
pub fn bauen_fassung_1(b: &MacBeschreibung) -> Result<Seatbelt, Fehler> {
    bauen_mit(b, false)
}

/// The ports in the order of the profile, after the checks of stage 1.
fn ports(sp: &Sitzungsports) -> Result<Vec<u32>, Fehler> {
    let Some(modellweg) = sp.modellweg else {
        // a network rule without filter never exists
        return Err(Fehler::BeschreibungUngueltig("no port of the model way"));
    };
    let mut ports = vec![modellweg];
    ports.extend(sp.ausgang);
    if ports.iter().any(|p| !(1..=65535).contains(p)) {
        return Err(Fehler::BeschreibungUngueltig("port out of range"));
    }
    if ports.len() == 2 && ports[0] == ports[1] {
        return Err(Fehler::BeschreibungUngueltig("two equal ports"));
    }
    Ok(ports)
}

/// Stage 1 of the build: the form.
fn form_pruefen(b: &MacBeschreibung, mit_git: bool) -> Result<Vec<u32>, Fehler> {
    if !kennung_gut(&b.harness) {
        return Err(Fehler::BeschreibungUngueltig("harness"));
    }
    if b.argv.is_empty() || b.argv.iter().any(|a| a.is_empty() || a.contains('\0')) {
        return Err(Fehler::BeschreibungUngueltig("argv"));
    }
    let mut pfade: Vec<&str> = vec![
        b.arbeitsordner.as_str(),
        b.sitzungsheim.as_str(),
        b.heim.as_str(),
        b.such_socket.as_str(),
        b.merkmal.as_str(),
    ];
    pfade.extend(b.programmordner.iter().map(String::as_str));
    pfade.extend(b.geschuetzt.iter().map(String::as_str));
    if pfade.iter().any(|p| !posixpfad(p)) {
        return Err(Fehler::BeschreibungUngueltig("not a POSIX path"));
    }
    let ports = ports(&b.sitzungsports)?;
    if b.such_socket.len() > SUN_PATH_MAX {
        return Err(Fehler::BeschreibungUngueltig(
            "search socket longer than 103 bytes",
        ));
    }
    let u = &b.umgebung;
    if u.home != b.sitzungsheim
        || !posixpfad(&u.tmpdir)
        || !innerhalb(&u.tmpdir, &b.sitzungsheim)
        || u.tmpdir == b.sitzungsheim
    {
        return Err(Fehler::BeschreibungUngueltig("HOME or TMPDIR"));
    }
    if [&u.path, &u.term, &u.lang]
        .iter()
        .any(|w| w.is_empty() || w.chars().any(steuer))
    {
        return Err(Fehler::BeschreibungUngueltig("environment"));
    }
    if mit_git && let Some(g) = &b.git {
        git_form_pruefen(g, u)?;
    }
    Ok(ports)
}

/// The form of the field `git` (version 2, section 6.3, points 2 and 4).
fn git_form_pruefen(g: &MacGit, u: &MacUmgebung) -> Result<(), Fehler> {
    let mut pfade: Vec<&str> = vec![g.repo.as_str(), g.hookordner.as_str()];
    pfade.extend(g.objekte.as_deref());
    pfade.extend(g.ausgabe.as_deref());
    if pfade.iter().any(|p| !posixpfad(p)) {
        return Err(Fehler::BeschreibungUngueltig("git: not a POSIX path"));
    }
    if g.objekte
        .as_deref()
        .is_some_and(|o| git_ordner(o).is_none())
    {
        return Err(Fehler::BeschreibungUngueltig(
            "git: objekte is not <git>/objects",
        ));
    }
    // PATH: the program folders, then the Command Line Tools, before /usr/bin (point 4)
    let teile: Vec<&str> = u.path.split(':').collect();
    let clt = teile.iter().position(|t| *t == CLT_BIN);
    let usr_bin = teile.iter().position(|t| *t == "/usr/bin");
    match (clt, usr_bin) {
        (Some(c), Some(ub)) if c < ub => Ok(()),
        (Some(_), None) => Ok(()),
        _ => Err(Fehler::BeschreibungUngueltig(
            "git: PATH without the Command Line Tools before /usr/bin",
        )),
    }
}

/// `<git>` from `<git>/objects`: the folder above, if the last part is `objects` and a folder remains.
fn git_ordner(objekte: &str) -> Option<&str> {
    let git = objekte.strip_suffix("/objects")?;
    (!git.is_empty()).then_some(git)
}

/// The released paths in the order of the checks: working folder, home of the session, program folders, and the folder of
/// the bundle.
fn freigaben(b: &MacBeschreibung, mit_git: bool) -> Vec<&str> {
    let mut f: Vec<&str> = vec![b.arbeitsordner.as_str(), b.sitzungsheim.as_str()];
    f.extend(b.programmordner.iter().map(String::as_str));
    if mit_git && let Some(a) = b.git.as_ref().and_then(|g| g.ausgabe.as_deref()) {
        f.push(a);
    }
    f
}

/// Stage 2 of the build: system paths, the home, secrets and login stores.
fn verbote_pruefen(b: &MacBeschreibung, freigaben: &[&str]) -> Result<Vec<String>, Fehler> {
    let (arbeit, heim) = (b.arbeitsordner.as_str(), b.heim.as_str());
    let system = |p: &str| {
        SYSTEM_VERBOTEN.iter().any(|s| falten(p) == falten(s))
            || SYSTEM_UNTER.iter().any(|s| innerhalb(p, s))
    };
    if system(arbeit) || innerhalb(heim, arbeit) {
        return Err(Fehler::Verboten("working folder"));
    }
    if system(heim) {
        return Err(Fehler::Verboten("home"));
    }
    let speicher: Vec<String> = ANMELDESPEICHER
        .iter()
        .map(|s| format!("{heim}/{s}"))
        .collect();
    for p in freigaben {
        if p.split('/').any(|t| GEHEIMNIS_TEILE.contains(&t)) {
            return Err(Fehler::Verboten("part of a secret"));
        }
        if speicher.iter().any(|s| ueberlappt(p, s)) || innerhalb(heim, p) {
            return Err(Fehler::Verboten("login store or home"));
        }
    }
    Ok(speicher)
}

/// Stage 3 of the build: overlaps.
fn ueberlappung_pruefen(b: &MacBeschreibung, freigaben: &[&str]) -> Result<(), Fehler> {
    for (i, x) in freigaben.iter().enumerate() {
        if freigaben[i + 1..].iter().any(|y| ueberlappt(x, y)) {
            return Err(Fehler::Ueberlappt("two released paths"));
        }
        if b.geschuetzt.iter().any(|g| ueberlappt(x, g)) {
            return Err(Fehler::Ueberlappt("protected folder"));
        }
        if innerhalb(&b.such_socket, x) || innerhalb(&b.merkmal, x) {
            return Err(Fehler::Ueberlappt(
                "search socket or mark in a released path",
            ));
        }
    }
    Ok(())
}

/// Version 2, section 6.3, point 2: no release but the two lines touches the repository of the person or her git
/// folder, and the hook folder is no folder of hers (barrier comparison, section 3.4).
fn git_grenzen_pruefen(b: &MacBeschreibung, g: &MacGit, freigaben: &[&str]) -> Result<(), Fehler> {
    let mut person: Vec<&str> = vec![g.repo.as_str()];
    person.extend(g.objekte.as_deref().and_then(git_ordner));
    let mut andere: Vec<&str> = freigaben.to_vec();
    andere.extend(SYSTEM_LESEN);
    andere.push(g.hookordner.as_str());
    if person
        .iter()
        .any(|p| andere.iter().any(|a| ueberlappt(p, a)))
    {
        return Err(Fehler::BeschreibungUngueltig(
            "git: a release touches the repository of the person",
        ));
    }
    if g.ausgabe
        .as_deref()
        .is_some_and(|a| innerhalb(&b.such_socket, a) || innerhalb(&b.merkmal, a))
    {
        return Err(Fehler::Ueberlappt(
            "search socket or mark in the bundle folder",
        ));
    }
    Ok(())
}

/// A path in SBPL quotes. The form check refused `"` and `\`, so nothing needs escaping.
fn q(p: &str) -> String {
    format!("\"{p}\"")
}

/// Every folder above `p` up to `/` (as `PurePosixPath.parents`).
fn vorfahren(p: &str) -> Vec<String> {
    let mut v = Vec::new();
    let mut rest = p;
    while let Some(i) = rest.rfind('/') {
        rest = &rest[..i];
        v.push(if rest.is_empty() {
            "/".to_owned()
        } else {
            rest.to_owned()
        });
        if rest.is_empty() {
            break;
        }
    }
    v
}

fn bauen_mit(b: &MacBeschreibung, mit_git: bool) -> Result<Seatbelt, Fehler> {
    // 1. form
    let ports = form_pruefen(b, mit_git)?;
    // 2. barriers
    let freigaben = freigaben(b, mit_git);
    let speicher = verbote_pruefen(b, &freigaben)?;
    // 3. overlaps
    ueberlappung_pruefen(b, &freigaben)?;
    let git = if mit_git { b.git.as_ref() } else { None };
    if let Some(g) = git {
        git_grenzen_pruefen(b, g, &freigaben)?;
    }
    // 4. text
    let text = text_bauen(b, git, &ports, &speicher);
    if !text_pruefen(&text, &b.heim) {
        return Err(Fehler::BeschreibungUngueltig("second check of the text"));
    }
    Ok(Seatbelt { text })
}

/// The lines of the profile in the order of version 1, "Profil", with the lines of the field `git` after the release of
/// the working folder (version 2, section 6.3, point 2).
fn text_bauen(
    b: &MacBeschreibung,
    git: Option<&MacGit>,
    ports: &[u32],
    speicher: &[String],
) -> String {
    let mut meta: Vec<String> = [&b.arbeitsordner, &b.sitzungsheim]
        .into_iter()
        .chain(b.programmordner.iter())
        .flat_map(|p| vorfahren(p))
        .collect();
    meta.sort();
    meta.dedup();
    let lesen: Vec<String> = SYSTEM_LESEN
        .iter()
        .copied()
        .chain(b.programmordner.iter().map(String::as_str))
        .map(|p| format!("(subpath {})", q(p)))
        .collect();
    let netz: Vec<String> = ports
        .iter()
        .map(|p| format!("(remote ip \"localhost:{p}\")"))
        .collect();
    let sperre: Vec<String> = b
        .geschuetzt
        .iter()
        .chain(speicher.iter())
        .map(|p| format!("(subpath {})", q(p)))
        .collect();
    let mut zeilen: Vec<String> = vec![
        "(version 1)".into(),
        "(deny default)".into(),
        "(import \"system.sb\")".into(),
        "(allow process-fork)".into(),
        "(allow process-exec)".into(),
        "(allow signal (target same-sandbox))".into(),
        "(allow process-info* (target same-sandbox))".into(),
        "(allow sysctl-read)".into(),
        "(allow pseudo-tty)".into(),
        "(allow file-ioctl (literal \"/dev/tty\") (regex #\"^/dev/ttys[0-9]+$\") (literal \"/dev/ptmx\"))".into(),
        "(allow file-read* file-write-data (literal \"/dev/tty\") (regex #\"^/dev/ttys[0-9]+$\") (literal \"/dev/ptmx\") (literal \"/dev/null\") (literal \"/dev/zero\"))".into(),
        format!("(allow file-read* file-map-executable {})", lesen.join(" ")),
        format!(
            "(allow file-read-metadata {})",
            meta.iter()
                .map(|p| format!("(literal {})", q(p)))
                .collect::<Vec<_>>()
                .join(" ")
        ),
        format!(
            "(allow file-read* file-write* (subpath {}) (subpath {}))",
            q(&b.arbeitsordner),
            q(&b.sitzungsheim)
        ),
    ];
    if let Some(g) = git {
        if let Some(o) = &g.objekte {
            let git_ordner = git_ordner(o).unwrap_or(o);
            zeilen.push(format!("(allow file-read* (subpath {}))", q(o)));
            zeilen.push(format!(
                "(allow file-read-metadata (literal {}) (literal {}))",
                q(&g.repo),
                q(git_ordner)
            ));
        }
        if let Some(a) = &g.ausgabe {
            zeilen.push(format!("(allow file-read* file-write* (subpath {}))", q(a)));
        }
    }
    zeilen.push(format!("(allow network-outbound {})", netz.join(" ")));
    zeilen.push(format!(
        "(allow network-outbound (remote unix-socket (path-literal {})))",
        q(&b.such_socket)
    ));
    zeilen.push(format!(
        "(deny file-read* file-write* {})",
        sperre.join(" ")
    ));
    zeilen.push("(deny sysctl-read (sysctl-name \"kern.procargs2\") (sysctl-name \"kern.procargs\") (sysctl-name-prefix \"kern.proc.\"))".into());
    zeilen.push("(deny process-info* (target others))".into());
    zeilen.push(format!(
        "(allow file-write-data (literal {}))",
        q(&b.merkmal)
    ));
    let mut text = zeilen.join("\n");
    text.push('\n');
    text
}

// ---- the second check on the text (version 1, "Prüfung am Text") --------------------------------------------------

/// Rules without a filter the build makes and that are harmless; every other rule without a filter is refused.
const OHNE_FILTER_ERLAUBT: [&str; 4] =
    ["process-fork", "process-exec", "sysctl-read", "pseudo-tty"];

/// Words the normalized text never holds.
const VERBOTEN_IM_TEXT: [&str; 11] = [
    "(allow default)",
    "(allow network*",
    "(allow network-outbound)",
    "(allow network-bind",
    "(allow network-inbound",
    "(allow file-read*)",
    "(allow file-write*)",
    "(allow mach",
    "(remote ip \"*",
    "(remote tcp",
    "(remote udp",
];

/// White space as Python's `str.isspace`: the Unicode property, and U+001C to U+001F.
fn leerraum(c: char) -> bool {
    c.is_whitespace() || matches!(c, '\u{1c}'..='\u{1f}')
}

/// Every run of white space becomes one space; no space after `(` and before `)`.
#[must_use]
pub fn normalisiert(text: &str) -> String {
    let mut n = String::with_capacity(text.len());
    let mut im_leerraum = false;
    for c in text.chars() {
        if leerraum(c) {
            if !im_leerraum {
                n.push(' ');
            }
            im_leerraum = true;
        } else {
            n.push(c);
            im_leerraum = false;
        }
    }
    n.replace("( ", "(").replace(" )", ")")
}

/// The lines as Python's `str.splitlines` cuts them (line feed, carriage return, both, and the other line breaks of
/// Unicode); a break at the end gives no empty last line.
fn zeilen(text: &str) -> Vec<&str> {
    let mut v = Vec::new();
    let mut anfang = 0;
    let mut iter = text.char_indices().peekable();
    while let Some((i, c)) = iter.next() {
        let bruch = matches!(
            c,
            '\n' | '\r'
                | '\u{b}'
                | '\u{c}'
                | '\u{1c}'
                | '\u{1d}'
                | '\u{1e}'
                | '\u{85}'
                | '\u{2028}'
                | '\u{2029}'
        );
        if bruch {
            v.push(&text[anfang..i]);
            let mut ende = i + c.len_utf8();
            if c == '\r'
                && let Some(&(j, '\n')) = iter.peek()
            {
                iter.next();
                ende = j + 1;
            }
            anfang = ende;
        }
    }
    if anfang < text.len() {
        v.push(&text[anfang..]);
    }
    v
}

/// The operations of every rule `(allow <op> …)` without a filter in the normalized text.
fn filterlose_regeln(n: &str) -> Vec<&str> {
    const KOPF: &str = "(allow ";
    let mut v = Vec::new();
    let mut ab = 0;
    while let Some(i) = n[ab..].find(KOPF) {
        let start = ab + i + KOPF.len();
        let rest = &n[start..];
        let lauf = rest.find(['(', ')']).unwrap_or(rest.len());
        let teil = &rest[..lauf];
        if rest[lauf..].starts_with(')')
            && !teil.is_empty()
            && !teil.starts_with(' ')
            && !teil.ends_with(' ')
            && !teil.contains("  ")
        {
            v.push(teil);
            ab = start + lauf + 1;
        } else {
            ab += i + 1;
        }
    }
    v
}

/// The paths of every `(subpath "…")` of a rule `allow` in the normalized text: the nearest rule head before the filter
/// is `(allow `, not `(deny ` (a barrier on the home is harmless).
fn erlaubte_subpfade(n: &str) -> Vec<&str> {
    const KOPF: &str = "(subpath \"";
    let mut v = Vec::new();
    let mut ab = 0;
    while let Some(i) = n[ab..].find(KOPF) {
        let anfang = ab + i;
        let start = anfang + KOPF.len();
        let Some(ende) = n[start..].find('"') else {
            break;
        };
        if n[..anfang].rfind("(allow ") > n[..anfang].rfind("(deny ") {
            v.push(&n[start..start + ende]);
        }
        ab = start + ende + 1;
    }
    v
}

/// The second check on the finished text (version 1, "Prüfung am Text"): the first three lines, exactly one
/// `(deny default)`, no word of the list "never", no rule `allow` without a filter but the four harmless ones, the third
/// line from the end the `sysctl` barrier, the last the mark, and no `subpath` on the home or above it. The comparisons
/// run on the normalized text. `true` when the text passes.
#[must_use]
pub fn text_pruefen(text: &str, heim: &str) -> bool {
    let z = zeilen(text);
    let n = normalisiert(text);
    if z.len() < 3
        || z[..3] != ["(version 1)", "(deny default)", "(import \"system.sb\")"]
        || n.matches("(deny default)").count() != 1
    {
        return false;
    }
    if VERBOTEN_IM_TEXT.iter().any(|v| n.contains(v)) {
        return false;
    }
    if filterlose_regeln(&n)
        .iter()
        .any(|r| r.split(' ').any(|op| !OHNE_FILTER_ERLAUBT.contains(&op)))
    {
        return false;
    }
    if erlaubte_subpfade(&n).iter().any(|p| innerhalb(heim, p)) {
        return false;
    }
    z[z.len() - 1].starts_with("(allow file-write-data (literal ")
        && z[z.len() - 3].starts_with("(deny sysctl-read")
}
