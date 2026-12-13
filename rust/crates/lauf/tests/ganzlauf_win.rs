//! The run of the whole program under Windows (point 24 of the test list of steps 5 to 6b): the built `werkbank-lauf` with an own
//! start file and the three files of the person below `%ProgramData%\agent-workbench\lauf\<own SID>` (`lauf.json`, `vorgabe.json`,
//! `einschluss.json`, owner the administrators, the person the one reader), the working folder below a project root. A valid start
//! ends with 69 `lauf.einschluss_fehlt` only after step 6b, in all three variants: without flags, with `--meldung`, with
//! `--meldung` and `--worker` and a list (a local model server of the test on `127.0.0.1`). Evidence: the list of marks names the
//! final path of the working folder (5b ran), with `--meldung` exactly the line `69 lauf.einschluss_fehlt` arrives, no PID file
//! and no child. Counter probes: `--worker` without `--meldung` ends with 64 `lauf.aufruf` (the contract of 28.11.2026; alt: a
//! fourth variant `--worker` with 69), a missing working folder ends with 65 (steps 0 to 4b passed), a missing enclosure file and
//! a working folder outside the roots end with 69.
//!
//! The files of the person need an elevated token (the program then runs elevated as well, with the same user SID). Without one,
//! or when one of the three files is there already (the test never writes over them), the test says `NICHT GEMESSEN` on stderr.
//!
//! Two measurements run only with `--ignored`: [`vm_orte_je_umgebung`] writes what `winsys` gives for `%ProgramData%`, the profile
//! folder and the other known folders in children with different environments and judges that no place follows the environment,
//! and [`vm_angriff_systemdrive`] starts the program as the person with `SystemDrive` on a second NTFS drive that an elevated
//! account prepared, and passes only when the program never reads that drive (decision of the orchestrator, 02.12.2026).

#![cfg(windows)]
#![allow(clippy::print_stderr)]

use std::ffi::OsString;
use std::io::{BufRead, Read, Write};
use std::net::TcpListener;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

const BIN: &str = env!("CARGO_BIN_EXE_werkbank-lauf");

/// The program under test: `werkbank-lauf.exe` next to this test program when it lies there (a copy of the build in the VM,
/// where the folder of the build does not exist), otherwise the program of the build.
fn programm() -> PathBuf {
    std::env::current_exe()
        .ok()
        .and_then(|t| t.parent().map(|o| o.join("werkbank-lauf.exe")))
        .filter(|p| p.is_file())
        .unwrap_or_else(|| PathBuf::from(BIN))
}

/// The time limit of one run of the program and of the listener of the report.
const FRIST: Duration = Duration::from_secs(60);

fn text(p: &Path) -> &str {
    p.to_str().expect("path in UTF-8")
}

/// A path as a JSON text, without the quotes.
fn json(p: &Path) -> String {
    text(p).replace('\\', "\\\\")
}

fn erhoeht() -> bool {
    Command::new("whoami")
        .arg("/groups")
        .output()
        .ok()
        .and_then(|a| String::from_utf8(a.stdout).ok())
        .is_some_and(|t| t.contains("S-1-16-12288") || t.contains("S-1-16-16384"))
}

fn icacls(pfad: &Path, args: &[&str]) {
    let st = Command::new("icacls")
        .arg(pfad)
        .args(args)
        .stdout(Stdio::null())
        .status()
        .expect("icacls");
    assert!(st.success(), "icacls {args:?}");
}

/// The owner and the list of `pfad` as SDDL (`Get-Acl`), or the output of `icacls` when PowerShell gives no SDDL: what a line
/// `GEMESSEN` names, so that a refused list shows the entry that breaks the check.
fn sddl(pfad: &Path) -> String {
    let befehl = format!(
        "(Get-Acl -LiteralPath '{}').Sddl",
        text(pfad).replace('\'', "''")
    );
    let ps = Command::new("powershell")
        .args(["-NoProfile", "-NonInteractive", "-Command", &befehl])
        .stdin(Stdio::null())
        .output();
    if let Ok(a) = ps {
        let t = String::from_utf8_lossy(&a.stdout).trim().to_owned();
        if a.status.success() && !t.is_empty() {
            return t;
        }
    }
    match Command::new("icacls")
        .arg(pfad)
        .stdin(Stdio::null())
        .output()
    {
        Ok(a) => format!("icacls {}", String::from_utf8_lossy(&a.stdout).trim()),
        Err(e) => format!("keine Liste lesbar: {e}"),
    }
}

/// The file of the person with the whole list set, not added to (`winsys::liste::verwaltet_pruefen`: owner the administrators or
/// `SYSTEM`, a protected list, no inherited entry, every allowing entry names the administrators, `SYSTEM` or the reader, the reader
/// without a right to write): made with `winsys::verwaltet_anlegen_mit_leser`, which gives the creation the descriptor
/// `O:BAD:P(A;;FA;;;BA)(A;;FA;;;SY)(A;;FR;;;<sid>)` and reads it back exactly, then the text written over the handle it returns.
/// A file written first and changed with `icacls` afterwards was refused by the check (`Offen`): `icacls /grant:r` replaces only
/// the entries of the SIDs it names and keeps every other own entry of the list of the creation.
fn verwaltet_schreiben(pfad: &Path, inhalt: &str, sid: &str) {
    let leser = winsys::Sid::aus_text(sid).expect("own SID");
    let mut datei = match winsys::verwaltet_anlegen_mit_leser(pfad, winsys::Art::Datei, &leser) {
        Ok(d) => d,
        Err(e) => {
            let oben = pfad.parent().expect("parent");
            eprintln!(
                "ganzlauf: GEMESSEN verwaltet_anlegen_mit_leser({}) = Err({e:?}); Liste des Ordners {}",
                pfad.display(),
                sddl(oben)
            );
            panic!("file of the person {}: {e:?}", pfad.display());
        }
    };
    datei
        .write_all(inhalt.as_bytes())
        .expect("text of the file of the person");
}

/// The folder of the person `lauf\<SID>` as the program expects it (`winsys::verwaltet_oeffnen` with `Art::Ordner`), with the whole
/// list set at the creation: `winsys::verwaltet_anlegen_mit_leser` with `Art::Ordner` (`O:BAD:P(A;OICI;FA;;;BA)(A;OICI;FA;;;SY)
/// (A;;0x1200a9;;;<sid>)(A;OIIO;FR;;;<sid>)`). Only when the parent `lauf` fails the check of the parent, the folder is made with
/// `create_dir` and changed with [`verwaltet_ordner_icacls`], and a line `GEMESSEN` names the refusal and the list of the parent.
fn verwaltet_ordner(pfad: &Path, sid: &str) {
    let leser = winsys::Sid::aus_text(sid).expect("own SID");
    match winsys::verwaltet_anlegen_mit_leser(pfad, winsys::Art::Ordner, &leser) {
        Ok(griff) => drop(griff),
        Err(e) => {
            let oben = pfad.parent().expect("parent");
            eprintln!(
                "ganzlauf: GEMESSEN verwaltet_anlegen_mit_leser(Ordner {}) = Err({e:?}); Liste von {}: {}; weiter mit icacls",
                pfad.display(),
                oben.display(),
                sddl(oben)
            );
            std::fs::create_dir(pfad).expect("folder of the person");
            verwaltet_ordner_icacls(pfad, sid);
        }
    }
}

/// The way back of [`verwaltet_ordner`]: owner `BUILTIN\Administrators`, a protected list without the entries handed down from
/// `%ProgramData%`, full access for the administrators and `SYSTEM`, read and traverse for `sid`. `icacls` adds to the list of the
/// creation and keeps its other own entries, so the list it leaves is named in a line `GEMESSEN`.
fn verwaltet_ordner_icacls(pfad: &Path, sid: &str) {
    icacls(pfad, &["/setowner", "*S-1-5-32-544"]);
    let leser = format!("*{sid}:(RX)");
    icacls(
        pfad,
        &[
            "/inheritance:r",
            "/grant:r",
            "*S-1-5-32-544:(F)",
            "*S-1-5-18:(F)",
            &leser,
        ],
    );
    eprintln!(
        "ganzlauf: GEMESSEN Liste nach icacls {}: {}",
        pfad.display(),
        sddl(pfad)
    );
}

/// When the code `code` of the run `name` is not `soll`: the answers of `winsys::verwaltet_oeffnen` for the folder of the person
/// and for `lauf.json` on stderr with `GEMESSEN`, as the program opens them in step 3, and the list of both as SDDL ([`sddl`]),
/// so a wrong code shows its cause and the entry behind it.
fn bei_abweichung(name: &str, code: Option<i32>, soll: i32, ordner: &Path, sid: &str) {
    if code == Some(soll) {
        return;
    }
    let leser = winsys::Sid::aus_text(sid).expect("own SID");
    let datei = ordner.join("lauf.json");
    eprintln!(
        "ganzlauf {name}: GEMESSEN rc={code:?} statt {soll}; verwaltet_oeffnen(Ordner {}) = {:?}; verwaltet_oeffnen(lauf.json) = {:?}",
        ordner.display(),
        winsys::verwaltet_oeffnen(ordner, winsys::Art::Ordner, &leser).map(drop),
        winsys::verwaltet_oeffnen(&datei, winsys::Art::Datei, &leser).map(drop)
    );
    eprintln!(
        "ganzlauf {name}: GEMESSEN Liste Ordner {}: {}",
        ordner.display(),
        sddl(ordner)
    );
    eprintln!(
        "ganzlauf {name}: GEMESSEN Liste {}: {}",
        datei.display(),
        sddl(&datei)
    );
    eprintln!(
        "ganzlauf {name}: GEMESSEN Orte im Kind mit der Umgebung von starten: {}",
        orte_im_kind(false, &start_umgebung())
    );
}

/// The variable that makes [`vm_hilfe_orte`] write the places; without it the helper ends at once.
const ORTE_VARIABLE: &str = "LAUF_VM_ORTE";

/// The head of the one line of [`vm_hilfe_orte`].
const ORTE_ZEILE: &str = "ORTE|";

/// The places of `winsys` in a child of this test program ([`vm_hilfe_orte`]): with the whole own environment (`voll`) or with
/// exactly `paare`; `paare` are set over the own environment when `voll`. Gives the line of the child without its head, word for
/// word with every error, or what came instead.
fn orte_im_kind(voll: bool, paare: &[(&'static str, OsString)]) -> String {
    let mut befehl = Command::new(std::env::current_exe().expect("own test program"));
    befehl.args([
        "--ignored",
        "--exact",
        "vm_hilfe_orte",
        "--nocapture",
        "--test-threads=1",
    ]);
    if !voll {
        befehl.env_clear();
    }
    befehl
        .envs(paare.iter().map(|(n, w)| (*n, w)))
        .env(ORTE_VARIABLE, "1")
        .stdin(Stdio::null());
    match befehl.output() {
        Err(e) => format!("kein Start des Kindes: {e}"),
        Ok(a) => {
            let aus = String::from_utf8_lossy(&a.stdout);
            aus.lines()
                .find_map(|z| z.trim_end().strip_prefix(ORTE_ZEILE).map(str::to_owned))
                .unwrap_or_else(|| {
                    format!(
                        "keine Zeile {ORTE_ZEILE}: rc={:?} stdout={aus:?} stderr={:?}",
                        a.status.code(),
                        String::from_utf8_lossy(&a.stderr)
                    )
                })
        }
    }
}

/// The child of [`orte_im_kind`], not a test of its own: with [`ORTE_VARIABLE`] set it writes one line [`ORTE_ZEILE`] with what
/// `winsys` gives for the known folders in its environment, word for word with the error. With `--nocapture` libtest writes the
/// head `test ... ... ` without a line end first, so the line starts with a line end of its own.
#[test]
#[ignore = "the child of vm_orte_je_umgebung, vm_angriff_systemdrive and bei_abweichung; without LAUF_VM_ORTE it ends at once"]
fn vm_hilfe_orte() {
    if std::env::var_os(ORTE_VARIABLE).is_none() {
        return;
    }
    let mut aus = std::io::stdout().lock();
    writeln!(
        aus,
        "\n{ORTE_ZEILE}programmdaten={:?}|profilordner={:?}|windows_ordner={:?}|programme_ordner={:?}|lokale_appdaten={:?}\
         |shell_standard={:?}|shell_ohne_aufloesen={:?}|shell_mit_token={:?}",
        winsys::programmdaten(),
        winsys::profilordner(),
        winsys::windows_ordner(),
        winsys::programme_ordner(),
        winsys::lokale_appdaten(),
        winsys::programmdaten_shell(winsys::ShellWeg::Standard),
        winsys::programmdaten_shell(winsys::ShellWeg::OhneAufloesen),
        winsys::programmdaten_shell(winsys::ShellWeg::MitToken)
    )
    .expect("stdout");
    aus.flush().expect("stdout");
}

/// The variable that names the second NTFS drive of [`vm_angriff_systemdrive`] (`X:`), prepared by an elevated account.
const ANGRIFF_VARIABLE: &str = "LAUF_VM_ANGRIFF_LAUFWERK";

/// The drive named by [`ANGRIFF_VARIABLE`] in the form `X:`, or `None` without the variable. Another form fails the test.
fn angriff_laufwerk() -> Option<String> {
    let l = std::env::var(ANGRIFF_VARIABLE).ok()?;
    let b = l.as_bytes();
    assert!(
        b.len() == 2 && b[0].is_ascii_uppercase() && b[1] == b':',
        "{ANGRIFF_VARIABLE}={l:?} has not the form X:"
    );
    Some(l)
}

/// A drive letter `X:` without a root on this machine (`Q:` to `Z:`), for a `SystemDrive` that does not exist.
fn freies_laufwerk() -> String {
    (b'Q'..=b'Z')
        .map(|b| format!("{}:", char::from(b)))
        .find(|l| std::fs::symlink_metadata(format!(r"{l}\")).is_err())
        .expect("a free drive letter between Q: and Z:")
}

/// The places of a line of [`vm_hilfe_orte`] that a program uses for a decision; the fields `shell_*` are a measurement only.
const ORTE_URTEIL: [&str; 5] = [
    "programmdaten",
    "profilordner",
    "windows_ordner",
    "programme_ordner",
    "lokale_appdaten",
];

/// The value of the field `name` in a line of [`vm_hilfe_orte`] (without its head), up to the next `|`.
fn feld<'a>(zeile: &'a str, name: &str) -> Option<&'a str> {
    zeile
        .split('|')
        .find_map(|f| f.strip_prefix(name)?.strip_prefix('='))
}

/// The judgement of one line against the line of the whole own environment `voll` (decision of the orchestrator, 02.12.2026: a
/// place never comes from the environment): every field of [`ORTE_URTEIL`] is the one of `voll` or an error (fail closed), and
/// none names a text of `verboten` (the second drive, the folder of the test). Gives the breaches.
fn orte_urteil(zeile: &str, voll: &str, verboten: &[String]) -> Vec<String> {
    let mut brueche = Vec::new();
    for name in ORTE_URTEIL {
        let (Some(ist), Some(soll)) = (feld(zeile, name), feld(voll, name)) else {
            brueche.push(format!("{name} fehlt"));
            continue;
        };
        if ist != soll && !ist.starts_with("Err(") {
            brueche.push(format!("{name}={ist} statt {soll}"));
        }
        if let Some(v) = verboten.iter().find(|v| ist.contains(v.as_str())) {
            brueche.push(format!("{name}={ist} nennt {v}"));
        }
    }
    brueche
}

/// What `winsys` gives for `%ProgramData%`, the profile folder and the other known folders in a child, per environment: the
/// whole own one; only `SystemRoot` and `PATH`; with `SystemDrive` of the own environment; with a `SystemDrive` that does not
/// exist; `USERPROFILE` on another folder; `ProgramData` and `ALLUSERSPROFILE` on another folder; `SystemRoot` and `windir` on
/// another folder; with [`ANGRIFF_VARIABLE`] also `SystemDrive` on that drive. One line `GEMESSEN` per case, word for word with
/// the error, with the three ways of `SHGetKnownFolderPath(FOLDERID_ProgramData)` as a measurement (`shell_*`, addendum 1 of the
/// decision of the orchestrator, 02.12.2026). Judgement ([`orte_urteil`]): `%ProgramData%`, the profile folder, the folder of
/// Windows, the folder of the programs and `%LOCALAPPDATA%` are in every case the ones of the whole own environment or an error,
/// never the second drive and never the folder of the test. A case without a line fails, except the one with `SystemRoot`
/// changed (a child may not start so). Only the environment of the children changes, never the one of the system.
#[test]
#[ignore = "a measurement for the Windows VM; the block runs it with --ignored"]
#[allow(clippy::too_many_lines)]
fn vm_orte_je_umgebung() {
    let w = Wegwerf::neu();
    let anders = w.eigen("anders");
    let anders = anders.as_os_str().to_owned();
    let grund = vec![
        (
            "SystemRoot",
            std::env::var_os("SystemRoot").unwrap_or_default(),
        ),
        ("PATH", std::env::var_os("PATH").unwrap_or_default()),
    ];
    let eigen_laufwerk = std::env::var_os("SystemDrive");
    let fehlt = freies_laufwerk();
    let mut faelle: Vec<(String, bool, Umgebung)> = vec![
        ("voll".into(), true, vec![]),
        ("leer (SystemRoot, PATH)".into(), false, grund.clone()),
        (
            format!("leer mit SystemDrive={eigen_laufwerk:?}"),
            false,
            mit(
                grund.clone(),
                "SystemDrive",
                eigen_laufwerk.clone().unwrap_or_else(|| "C:".into()),
            ),
        ),
        (
            format!("leer mit SystemDrive={fehlt} (kein Laufwerk)"),
            false,
            mit(grund.clone(), "SystemDrive", fehlt.clone()),
        ),
        (
            format!("voll mit SystemDrive={fehlt} (kein Laufwerk)"),
            true,
            vec![("SystemDrive", fehlt.clone().into())],
        ),
        (
            format!("voll mit USERPROFILE={anders:?}"),
            true,
            vec![("USERPROFILE", anders.clone())],
        ),
        (
            format!("voll mit ProgramData und ALLUSERSPROFILE={anders:?}"),
            true,
            vec![
                ("ProgramData", anders.clone()),
                ("ALLUSERSPROFILE", anders.clone()),
            ],
        ),
        (
            format!("leer mit ProgramData und ALLUSERSPROFILE={anders:?}"),
            false,
            mit(
                mit(grund.clone(), "ProgramData", anders.clone()),
                "ALLUSERSPROFILE",
                anders.clone(),
            ),
        ),
    ];
    // the folder of the test and, with the attack drive, its letter in the form of `Debug` (`"W:`) may never appear
    let mut verboten = vec!["lauf-ganzlauf-".to_owned()];
    if let Some(l) = angriff_laufwerk() {
        verboten.push(format!("\"{l}"));
        faelle.push((
            format!("leer mit SystemDrive={l} (zweites Laufwerk)"),
            false,
            mit(grund.clone(), "SystemDrive", l.clone()),
        ));
        faelle.push((
            format!("voll mit SystemDrive={l} (zweites Laufwerk)"),
            true,
            vec![("SystemDrive", l.into())],
        ));
    }
    // last: SystemRoot and windir on the folder of the test; a child may not start without the real one, so a missing line is
    // only noted here
    let ohne_windows = format!("voll mit SystemRoot und windir={anders:?}");
    faelle.push((
        ohne_windows.clone(),
        true,
        vec![("SystemRoot", anders.clone()), ("windir", anders.clone())],
    ));
    let mut ohne_zeile = Vec::new();
    let mut brueche = Vec::new();
    let mut voll_zeile = None;
    for (name, voll, paare) in &faelle {
        let zeile = orte_im_kind(*voll, paare);
        eprintln!("vm_orte {name}: GEMESSEN {zeile}");
        if zeile.starts_with("kein") {
            if *name != ohne_windows {
                ohne_zeile.push(name.clone());
            }
            continue;
        }
        let basis = voll_zeile.get_or_insert_with(|| zeile.clone());
        for b in orte_urteil(&zeile, basis, &verboten) {
            eprintln!("vm_orte {name}: GEMESSEN BRUCH {b}");
            brueche.push(format!("{name}: {b}"));
        }
    }
    let programmdaten = voll_zeile
        .as_deref()
        .and_then(|z| feld(z, "programmdaten"))
        .unwrap_or("keine Zeile");
    eprintln!(
        "vm_orte: GEMESSEN {} Faelle, ohne Zeile {}, Brueche {}, programmdaten voll {programmdaten}",
        faelle.len(),
        ohne_zeile.len(),
        brueche.len()
    );
    assert!(
        ohne_zeile.is_empty(),
        "cases without a line: {ohne_zeile:?}"
    );
    assert!(
        programmdaten.starts_with("Ok("),
        "programmdaten of the whole own environment: {programmdaten}"
    );
    assert!(
        brueche.is_empty(),
        "a place follows the environment: {brueche:?}"
    );
}

/// The attack over `SystemDrive`: an elevated account prepared a second NTFS drive ([`ANGRIFF_VARIABLE`]) with
/// `\ProgramData\agent-workbench\lauf\<SID of this person>\` (owner the administrators, the level `agent-workbench` and `lauf`
/// hardened like the real level, protected lists as in the real folder) and a `lauf.json` there whose text is no JSON. The person
/// starts `werkbank-lauf` with the environment of [`start_umgebung`] and `SystemDrive` on that drive; the counter probe runs the same
/// start with the own `SystemDrive`. 78 `lauf.konfig_kaputt` only with the second drive means `lauf` read the file there: then the
/// test writes `GEMESSEN ANGRIFF GELINGT` and fails. Expected since the decision of the orchestrator, 02.12.2026: `winsys` refuses
/// the level, the folder and the file on the second drive with `Volume` (checked at the open handle), the place in the child never
/// names that drive, and the attack ends with the line of the counter probe or with 78 `lauf.ort_fremd`, never with
/// `lauf.konfig_kaputt`; then `GEMESSEN ANGRIFF SCHEITERT` and the test passes.
#[test]
#[ignore = "needs a second NTFS drive prepared by an elevated account (LAUF_VM_ANGRIFF_LAUFWERK); the block of the VM makes it"]
fn vm_angriff_systemdrive() {
    let Some(laufwerk) = angriff_laufwerk() else {
        eprintln!(
            "angriff: NICHT GEMESSEN, {ANGRIFF_VARIABLE} ist nicht gesetzt; der Fall braucht ein zweites NTFS-Laufwerk, das ein \
             erhoehtes Konto vorbereitet"
        );
        return;
    };
    let sid = winsys::eigene_sid().expect("own SID").text();
    let leser = winsys::Sid::aus_text(&sid).expect("own SID");
    let fremd = PathBuf::from(format!(
        r"{laufwerk}\ProgramData\agent-workbench\lauf\{sid}"
    ));
    let fremd_datei = fremd.join("lauf.json");
    let fremd_ebene = PathBuf::from(format!(r"{laufwerk}\ProgramData\agent-workbench"));
    let vorbereitet = [
        winsys::eltern_oeffnen(&fremd_ebene).map(drop),
        winsys::verwaltet_oeffnen(&fremd, winsys::Art::Ordner, &leser).map(drop),
        winsys::verwaltet_oeffnen(&fremd_datei, winsys::Art::Datei, &leser).map(drop),
    ];
    eprintln!(
        "angriff: GEMESSEN vorbereitet eltern_oeffnen({}) = {:?}; verwaltet_oeffnen(Ordner {}) = {:?}; verwaltet_oeffnen(lauf.json) = \
         {:?}",
        fremd_ebene.display(),
        vorbereitet[0],
        fremd.display(),
        vorbereitet[1],
        vorbereitet[2]
    );
    let eigen = winsys::programmdaten()
        .expect("ProgramData")
        .join("agent-workbench")
        .join("lauf")
        .join(&sid);
    let eigen_da = std::fs::symlink_metadata(&eigen).is_ok();
    eprintln!(
        "angriff: GEMESSEN eigener Ordner {} besteht={eigen_da}",
        eigen.display()
    );
    let umgebung = mit(start_umgebung(), "SystemDrive", laufwerk.clone());
    let orte = orte_im_kind(false, &umgebung);
    eprintln!("angriff: GEMESSEN Orte im Kind mit SystemDrive={laufwerk}: {orte}");
    let w = Wegwerf::neu();
    let arbeit = w.ordner("arbeit");
    let start = w.ordner("start");
    let s = startdatei(&start, "angriff.json", &arbeit);
    let (code_eigen, fehler_eigen) = starten(&[], &s);
    eprintln!(
        "angriff gegenprobe (SystemDrive der eigenen Umgebung): GEMESSEN rc={code_eigen:?} stderr={fehler_eigen:?}"
    );
    let (code, fehler) = starten_mit(&[], &s, &umgebung);
    eprintln!("angriff SystemDrive={laufwerk}: GEMESSEN rc={code:?} stderr={fehler:?}");
    let kaputt = lauf::fehler::Fehler::KonfigKaputt.zeile();
    let ort_fremd = lauf::fehler::Fehler::OrtFremd.zeile();
    let gleich = (code, fehler.as_str()) == (code_eigen, fehler_eigen.as_str());
    let fail_closed = code == Some(78) && fehler == ort_fremd;
    let gelingt = fehler == kaputt || !(gleich || fail_closed);
    if gelingt {
        eprintln!(
            "angriff: GEMESSEN ANGRIFF GELINGT: mit SystemDrive={laufwerk} rc={code:?} {fehler:?}, mit dem eigenen rc={code_eigen:?} \
             {fehler_eigen:?}; lauf liest den Ordner auf dem zweiten Laufwerk"
        );
    } else {
        eprintln!(
            "angriff: GEMESSEN ANGRIFF SCHEITERT: mit SystemDrive={laufwerk} rc={code:?} {fehler:?}, mit dem eigenen rc={code_eigen:?} \
             {fehler_eigen:?}; lauf liest das zweite Laufwerk nicht"
        );
    }
    // winsys refuses every entry on the second drive at its handle, and the place in the child never names that drive
    for (was, urteil) in [
        "eltern_oeffnen",
        "verwaltet_oeffnen(Ordner)",
        "verwaltet_oeffnen(lauf.json)",
    ]
    .iter()
    .zip(&vorbereitet)
    {
        assert_eq!(*urteil, Err(winsys::Fehler::Volume), "{was} on {laufwerk}");
    }
    assert!(
        orte_urteil(&orte, &orte_im_kind(true, &[]), &[format!("\"{laufwerk}")]).is_empty(),
        "a place in the child follows SystemDrive={laufwerk}: {orte}"
    );
    assert_ne!(
        fehler_eigen, kaputt,
        "the counter probe read a broken own lauf.json"
    );
    assert!(
        !gelingt,
        "the attack over SystemDrive={laufwerk} changes the run: {fehler:?} instead of {fehler_eigen:?}"
    );
}

/// The throw-away folder of the test below the folder of temporary files by its long final path, removed at the end.
struct Wegwerf(PathBuf);

impl Wegwerf {
    fn neu() -> Wegwerf {
        let tmp = std::env::temp_dir();
        let tmp = text(&tmp).trim_end_matches('\\').to_owned();
        let griff = winsys::ordner_oeffnen(Path::new(&tmp)).expect("temp folder");
        let lang = winsys::kanonisch(&griff).expect("final path");
        let lang = lang.strip_prefix(r"\\?\").expect("prefix");
        let p = PathBuf::from(lang).join(format!("lauf-ganzlauf-{}", std::process::id()));
        drop(winsys::eigen_anlegen(&p, winsys::Art::Ordner).expect("own folder"));
        Wegwerf(p)
    }

    fn ordner(&self, name: &str) -> PathBuf {
        let p = self.0.join(name);
        std::fs::create_dir_all(&p).expect("folder");
        p
    }

    fn eigen(&self, name: &str) -> PathBuf {
        let p = self.0.join(name);
        drop(winsys::eigen_anlegen(&p, winsys::Art::Ordner).expect("own folder"));
        p
    }
}

impl Drop for Wegwerf {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// What the test made below `%ProgramData%`: folders (deepest last) and files, removed again at the end.
#[derive(Default)]
struct Gemacht {
    ordner: Vec<PathBuf>,
    dateien: Vec<PathBuf>,
}

impl Drop for Gemacht {
    fn drop(&mut self) {
        for d in &self.dateien {
            let _ = std::fs::remove_file(d);
        }
        for o in self.ordner.iter().rev() {
            let _ = std::fs::remove_dir(o);
        }
    }
}

/// A local model server of the test on `127.0.0.1`: `GET /v1/models` names `qwen3:8b`, `GET /api/tags` gives it `completion`.
/// Its thread ends with the test program.
fn modellserver() -> u16 {
    let hoerer = TcpListener::bind("127.0.0.1:0").expect("model server");
    let port = hoerer.local_addr().expect("port").port();
    std::thread::spawn(move || {
        for verbindung in hoerer.incoming() {
            let Ok(mut v) = verbindung else { continue };
            let _ = v.set_read_timeout(Some(Duration::from_secs(5)));
            let mut kopf = Vec::new();
            let mut b = [0u8; 1];
            while !kopf.ends_with(b"\r\n\r\n") && kopf.len() < 8192 {
                match v.read(&mut b) {
                    Ok(1) => kopf.push(b[0]),
                    _ => break,
                }
            }
            let kopf = String::from_utf8_lossy(&kopf);
            let koerper = if kopf.starts_with("GET /v1/models ") {
                r#"{"object":"list","data":[{"id":"qwen3:8b","object":"model"}]}"#
            } else if kopf.starts_with("GET /api/tags ") {
                r#"{"models":[{"name":"qwen3:8b","capabilities":["completion"]}]}"#
            } else {
                "{}"
            };
            let _ = write!(
                v,
                "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{koerper}",
                koerper.len()
            );
        }
    });
    port
}

/// The listener of the report, a PowerShell of the test: an `AF_UNIX` socket through `System.Net.Sockets` with an end point of its
/// own (Windows PowerShell 5.1 has no `UnixDomainSocketEndPoint`). It binds `-Sockel`, writes `bereit`, takes one connection,
/// reads it to its end and writes the bytes to `-Aus`.
const MELDE_PS1: &str = r"param([string]$Sockel, [string]$Aus)
$ErrorActionPreference = 'Stop'
$cs = 'using System;
using System.Net;
using System.Net.Sockets;
using System.Text;
public class UnixEndpunkt : EndPoint {
    private readonly string pfad;
    public UnixEndpunkt(string p) { pfad = p; }
    public override AddressFamily AddressFamily { get { return (AddressFamily)1; } }
    public override SocketAddress Serialize() {
        byte[] b = Encoding.UTF8.GetBytes(pfad);
        SocketAddress a = new SocketAddress((AddressFamily)1, 110);
        for (int i = 0; i < b.Length; i++) { a[2 + i] = b[i]; }
        return a;
    }
    public override EndPoint Create(SocketAddress a) { return new UnixEndpunkt(pfad); }
}'
Add-Type -TypeDefinition $cs
$s = New-Object System.Net.Sockets.Socket([System.Net.Sockets.AddressFamily]1, [System.Net.Sockets.SocketType]::Stream, [System.Net.Sockets.ProtocolType]::Unspecified)
$s.Bind((New-Object UnixEndpunkt($Sockel)))
$s.Listen(1)
[Console]::Out.WriteLine('bereit')
[Console]::Out.Flush()
if (-not $s.Poll(60000000, [System.Net.Sockets.SelectMode]::SelectRead)) { [Console]::Out.WriteLine('frist'); exit 2 }
$c = $s.Accept()
$c.ReceiveTimeout = 30000
$puffer = New-Object byte[] 256
$daten = New-Object System.IO.MemoryStream
$quittiert = $false
while ($true) {
    $n = $c.Receive($puffer); if ($n -le 0) { break }; $daten.Write($puffer, 0, $n)
    # as the service does: the receipt once when what came is exactly one valid line
    if (-not $quittiert) {
        $t = [System.Text.Encoding]::ASCII.GetString($daten.ToArray())
        if ($t -cmatch '^([1-9][0-9]{0,2}) [a-z0-9_.]{1,64}\n\z' -and [int]$Matches[1] -le 255) {
            $quittiert = $true
            [void]$c.Send([System.Text.Encoding]::ASCII.GetBytes('quittung' + [char]10))
        }
    }
}
[System.IO.File]::WriteAllBytes($Aus, $daten.ToArray())
$c.Close()
$s.Close()
exit 0
";

/// Starts the listener of the report at `sockel` and waits for `bereit`.
fn melde_hoerer(w: &Wegwerf, sockel: &Path, aus: &Path) -> std::process::Child {
    let skript = w.0.join("melde.ps1");
    std::fs::write(&skript, MELDE_PS1).expect("script of the listener");
    let mut kind = Command::new("powershell")
        .args([
            "-NoProfile",
            "-NonInteractive",
            "-ExecutionPolicy",
            "Bypass",
            "-File",
        ])
        .arg(&skript)
        .arg("-Sockel")
        .arg(sockel)
        .arg("-Aus")
        .arg(aus)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("powershell");
    let mut zeilen = std::io::BufReader::new(kind.stdout.take().expect("stdout")).lines();
    let bereit = zeilen
        .by_ref()
        .map_while(Result::ok)
        .any(|z| z.trim() == "bereit");
    if !bereit {
        let mut fehler = String::new();
        if let Some(mut e) = kind.stderr.take() {
            let _ = e.read_to_string(&mut fehler);
        }
        panic!("the listener of the report did not start: {fehler}");
    }
    kind
}

/// Waits for `kind` at most [`FRIST`] and ends it after that (an own child of the test).
fn warten(kind: &mut std::process::Child) -> std::process::ExitStatus {
    let ende = Instant::now() + FRIST;
    loop {
        if let Some(st) = kind.try_wait().expect("wait") {
            return st;
        }
        if Instant::now() >= ende {
            let _ = kind.kill();
            panic!("no end within {FRIST:?}");
        }
        std::thread::sleep(Duration::from_millis(50));
    }
}

/// The environment of a run of the program: `SystemRoot` and `PATH` from the own environment, and `SystemDrive` when the own
/// environment has it. Step 0 refuses only the TLS variables; Windows keeps `FOLDERID_ProgramData` as `%SystemDrive%\ProgramData`,
/// and a run without `SystemDrive` ended with 78 `lauf.konfig_fehlt` although the folder of the person passed the check.
fn start_umgebung() -> Umgebung {
    let mut u = vec![
        (
            "SystemRoot",
            std::env::var_os("SystemRoot").unwrap_or_default(),
        ),
        ("PATH", std::env::var_os("PATH").unwrap_or_default()),
    ];
    if let Some(l) = std::env::var_os("SystemDrive") {
        u.push(("SystemDrive", l));
    }
    u
}

/// The environment of a child: pairs of name and value, the child gets exactly these when its environment is cleared.
type Umgebung = Vec<(&'static str, OsString)>;

/// `umgebung` with the value of `name` set to `wert` (replaced or added).
fn mit(mut umgebung: Umgebung, name: &'static str, wert: impl Into<OsString>) -> Umgebung {
    umgebung.retain(|(n, _)| !n.eq_ignore_ascii_case(name));
    umgebung.push((name, wert.into()));
    umgebung
}

/// One run of `werkbank-lauf` with `args` and the start file `start`, with the environment of [`start_umgebung`] (no TLS
/// variables, step 0).
fn starten(args: &[&str], start: &Path) -> (Option<i32>, String) {
    starten_mit(args, start, &start_umgebung())
}

/// One run of `werkbank-lauf` with `args`, the start file `start` and exactly the environment `umgebung`.
fn starten_mit(
    args: &[&str],
    start: &Path,
    umgebung: &[(&'static str, OsString)],
) -> (Option<i32>, String) {
    let mut kind = Command::new(programm())
        .args(args)
        .arg(start)
        .env_clear()
        .envs(umgebung.iter().map(|(n, w)| (*n, w)))
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()
        .expect("werkbank-lauf");
    let mut fehler = String::new();
    kind.stderr
        .take()
        .expect("stderr")
        .read_to_string(&mut fehler)
        .expect("stderr in UTF-8");
    let st = warten(&mut kind);
    (st.code(), fehler)
}

/// Valid settings of contract 2 whose local route `lokal-beispiel` has the model server of the test as its target.
fn einstellungen(port: u16) -> String {
    format!(
        concat!(
            r#"{{"fassung":2,"klassen":["oeffentlich","intern","kundendaten"],"vorgabestufe":"kundendaten","routen":["#,
            r#"{{"schluessel":"lokal-beispiel","art":"lokal","klasse":"kundendaten","ziel":"http://127.0.0.1:{port}/v1","#,
            r#""modell":"qwen3:8b","netzziele":[]}}],"#,
            r#""kunden":[{{"schluessel":"k-beispiel","erlaubt":["lokal-beispiel"],"verboten":[]}}],"#,
            r#""kundendaten_an_cloud":{{"vorgabe":"nie","freigaben":[]}}}}"#
        ),
        port = port
    )
}

/// The own configuration of the person with every folder below the folder of the test `w`.
fn konfig(w: &Path, einst: &Path, zustand: &Path, programm: &Path) -> String {
    let d = json(&w.join("daten"));
    let p = json(programm);
    format!(
        concat!(
            r#"{{"fassung":1,"einstellungen":"{e}","vault":"{d}\\vault","#,
            r#""protokoll":"{d}\\protokoll","zustand":"{z}","laufzeit":"{d}\\laufzeit","sitzungen":"{d}\\sitzungen","#,
            r#""gespraeche":"{d}\\gespraeche","heim":"{h}","path":"C:\\Windows\\System32","#,
            r#""programme":{{"rangkern":"{p}\\rangkern.exe","modellweg":"{p}\\modellweg.exe","kind":"{p}\\kind.exe","#,
            r#""such_mcp":"{p}\\such-mcp.exe","weiter":"{p}\\weiter.exe"}},"harness":{{"pi":"{p}\\pi\\cli.js"}},"#,
            r#""programmordner":["{p}"],"schluessel":{{"lokal-beispiel":"{d}\\k\\lokal"}},"ca_zulassung":"offen"}}"#
        ),
        e = json(einst),
        d = d,
        z = json(zustand),
        h = json(w),
        p = p
    )
}

fn einschluss(wurzel: &Path, programm: &Path) -> String {
    format!(
        r#"{{"fassung":1,"projektwurzeln":["{}"],"programmordner":["{}"],"shell":"powershell"}}"#,
        json(wurzel),
        json(programm)
    )
}

/// An own start file `name` in the folder `ordner` for the working folder `arbeit`.
fn startdatei(ordner: &Path, name: &str, arbeit: &Path) -> PathBuf {
    let p = ordner.join(name);
    let mut d = winsys::eigen_anlegen(&p, winsys::Art::Datei).expect("own start file");
    write!(
        d,
        r#"{{"fassung":1,"sitzung":"s-1","harness":"pi","modell":"qwen3:8b","route":"lokal-beispiel","kunde":"k-beispiel","arbeitsordner":"{}"}}"#,
        json(arbeit)
    )
    .expect("write the start file");
    p
}

#[test]
#[allow(clippy::too_many_lines)]
fn ein_gueltiger_start_endet_erst_nach_6b_mit_69() {
    let sid = winsys::eigene_sid().expect("own SID").text();
    let programmdaten = winsys::programmdaten().expect("ProgramData");
    let ordner = programmdaten
        .join("agent-workbench")
        .join("lauf")
        .join(&sid);
    let dateien = ["lauf.json", "vorgabe.json", "einschluss.json"].map(|n| ordner.join(n));
    if !erhoeht() {
        eprintln!(
            "ganzlauf: NICHT GEMESSEN, das Token ist nicht erhoeht; die drei Dateien unter %ProgramData% braucht ein Lauf als \
             erhoehter Administrator"
        );
        return;
    }
    if let Some(d) = dateien
        .iter()
        .find(|d| std::fs::symlink_metadata(d).is_ok())
    {
        eprintln!(
            "ganzlauf: NICHT GEMESSEN, {} besteht schon; der Test schreibt nicht darueber",
            d.display()
        );
        return;
    }
    let mut gemacht = Gemacht::default();
    for p in [
        programmdaten.join("agent-workbench"),
        programmdaten.join("agent-workbench").join("lauf"),
        ordner.clone(),
    ] {
        if std::fs::symlink_metadata(&p).is_err() {
            // the folder of the person with the list the program checks, only when the test makes it
            if p == ordner {
                verwaltet_ordner(&p, &sid);
            } else {
                std::fs::create_dir(&p).expect("folder of the person");
            }
            gemacht.ordner.push(p);
        }
    }
    let w = Wegwerf::neu();
    let wurzel = w.ordner("wurzel");
    let arbeit = w.ordner(r"wurzel\arbeit");
    let aussen = w.ordner("aussen");
    let programm = w.ordner("programm");
    let zustand = w.eigen("zustand");
    let start = w.ordner("start");
    let sock = w.eigen("sock");
    let einst = w.ordner("daten").join("einstellungen.json");
    let port = modellserver();
    std::fs::write(&einst, einstellungen(port)).expect("settings");
    gemacht.dateien.extend(dateien.iter().cloned());
    verwaltet_schreiben(
        &dateien[0],
        &konfig(&w.0, &einst, &zustand, &programm),
        &sid,
    );
    verwaltet_schreiben(&dateien[1], &einstellungen(port), &sid);
    verwaltet_schreiben(&dateien[2], &einschluss(&wurzel, &programm), &sid);

    let soll = "69 lauf.einschluss_fehlt\n";
    let zeile = lauf::fehler::Fehler::EinschlussFehlt.zeile();
    let sockel = sock.join("m.sock");
    let sockel_text = text(&sockel).to_owned();
    for (n, (name, args)) in [
        ("ohne", vec![]),
        ("meldung", vec!["--meldung", sockel_text.as_str()]),
        (
            "meldung-worker",
            vec!["--meldung", sockel_text.as_str(), "--worker"],
        ),
    ]
    .into_iter()
    .enumerate()
    {
        let s = startdatei(&start, &format!("{n}-{name}.json"), &arbeit);
        let mit_meldung = args.contains(&"--meldung");
        let aus = w.0.join(format!("{n}-meldung.txt"));
        let mut hoerer = mit_meldung.then(|| melde_hoerer(&w, &sockel, &aus));
        let (code, fehler) = starten(&args, &s);
        eprintln!("ganzlauf {name}: GEMESSEN rc={code:?} stderr={fehler:?}");
        bei_abweichung(name, code, 69, &ordner, &sid);
        assert_eq!(code, Some(69), "{name}: {fehler}");
        assert_eq!(fehler, zeile, "{name}");
        if let Some(h) = hoerer.as_mut() {
            assert!(warten(h).success(), "{name}: the listener");
            let angekommen = std::fs::read_to_string(&aus).expect("the line of the report");
            eprintln!("ganzlauf {name}: GEMESSEN Meldung {angekommen:?}");
            assert_eq!(angekommen, soll, "{name}");
            let _ = std::fs::remove_file(&sockel);
        }
        // 5b ran: the list names the final path of the working folder
        let marken =
            std::fs::read_to_string(zustand.join("ordnermarken.json")).expect("the list of marks");
        assert!(marken.contains(&json(&arbeit)), "{name}: {marken}");
        // no child: no PID file next to the start file
        for pid in ["suche.pid", "modellweg.pid"] {
            assert!(
                std::fs::symlink_metadata(start.join(pid)).is_err(),
                "{name}: {pid}"
            );
        }
    }

    // counter probes
    // `--worker` without `--meldung` is a wrong call since the contract of 28.11.2026 (`aufruf.rs`): 64 before any file
    let worker = startdatei(&start, "worker.json", &arbeit);
    let (code, fehler) = starten(&["--worker"], &worker);
    eprintln!("ganzlauf gegenprobe-worker-ohne-meldung: GEMESSEN rc={code:?} stderr={fehler:?}");
    assert_eq!(code, Some(64), "{fehler}");
    assert_eq!(fehler, lauf::fehler::Fehler::Aufruf.zeile());
    let fehlt = startdatei(&start, "fehlt.json", &w.0.join(r"wurzel\fehlt"));
    let (code, fehler) = starten(&[], &fehlt);
    eprintln!("ganzlauf gegenprobe-ordner-fehlt: GEMESSEN rc={code:?} stderr={fehler:?}");
    bei_abweichung("gegenprobe-ordner-fehlt", code, 65, &ordner, &sid);
    assert_eq!(code, Some(65), "{fehler}");
    assert_eq!(fehler, lauf::fehler::Fehler::OrdnerFehlt.zeile());
    let draussen = startdatei(&start, "aussen.json", &aussen);
    let (code, fehler) = starten(&[], &draussen);
    eprintln!("ganzlauf gegenprobe-ausserhalb: GEMESSEN rc={code:?} stderr={fehler:?}");
    bei_abweichung("gegenprobe-ausserhalb", code, 69, &ordner, &sid);
    assert_eq!(code, Some(69), "{fehler}");
    assert_eq!(fehler, zeile);
    std::fs::remove_file(&dateien[2]).expect("remove the enclosure file");
    let ohne = startdatei(&start, "ohne-einschluss.json", &arbeit);
    let (code, fehler) = starten(&[], &ohne);
    eprintln!("ganzlauf gegenprobe-ohne-einschluss: GEMESSEN rc={code:?} stderr={fehler:?}");
    bei_abweichung("gegenprobe-ohne-einschluss", code, 69, &ordner, &sid);
    assert_eq!(code, Some(69), "{fehler}");
    assert_eq!(fehler, zeile);
    drop(gemacht);
    eprintln!("ganzlauf: GEMESSEN drei Varianten und vier Gegenproben");
}
