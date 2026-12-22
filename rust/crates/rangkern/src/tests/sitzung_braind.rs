//! The call of the service mode (addendum "Anfrage des Dienstes" to contract 4, section 2): every usage error of `--dienst`
//! and `--kunde` is exit 64, a customer that is not in the settings is exit 78, and a taken socket path stays exit 74.

use std::fs;
use std::path::{Path, PathBuf};

use super::TempDir;
use crate::cli::EXIT_USAGE_SITZUNG;
use crate::sitzung::konfig::Konfig;
use crate::sitzung::mac::Plattform;
use crate::sitzung::{EXIT_CONFIG, EXIT_SOCKET, run};

/// The vault of `dir`, the five required options and `--dienst braind`, then `extra`.
fn args(dir: &TempDir, extra: &[&str]) -> Vec<String> {
    let mut args = vec![dir.path().to_string_lossy().to_string()];
    for teil in [
        "--socket",
        "/tmp/s.sock",
        "--route",
        "lokal",
        "--sitzung",
        "s-1",
        "--einstellungen",
        "/e.json",
        "--protokoll",
        "/p",
        "--dienst",
        "braind",
    ] {
        args.push(teil.to_string());
    }
    args.extend(extra.iter().map(ToString::to_string));
    args
}

/// The same without `--dienst braind`.
fn ohne_dienst(dir: &TempDir, extra: &[&str]) -> Vec<String> {
    let mut a = args(dir, extra);
    let at = a
        .iter()
        .position(|x| x == "--dienst")
        .expect("option is there");
    a.drain(at..at + 2);
    a
}

fn lesen(args: &[String]) -> Option<Konfig> {
    Konfig::lesen_fuer(Plattform::Linux, args)
}

#[test]
fn dienst_braind_with_and_without_a_customer_is_valid() {
    let dir = TempDir::new();
    let konfig = lesen(&args(&dir, &[])).expect("valid");
    assert!(konfig.dienst);
    assert_eq!(konfig.kunde, None);
    assert_eq!(konfig.rechte, 0o600);
    let konfig = lesen(&args(&dir, &["--kunde", "k-a"])).expect("valid");
    assert_eq!(konfig.kunde.as_deref(), Some("k-a"));
    let konfig = lesen(&args(&dir, &["--kunde=k-a.1_x"])).expect("valid");
    assert_eq!(konfig.kunde.as_deref(), Some("k-a.1_x"));
    // `--socket-rechte 0600` is allowed with `--dienst`.
    let konfig = lesen(&args(&dir, &["--socket-rechte", "0600"])).expect("valid");
    assert_eq!(konfig.rechte, 0o600);
    // Without `--dienst` nothing changes.
    let konfig = lesen(&ohne_dienst(&dir, &[])).expect("valid");
    assert!(!konfig.dienst);
    assert_eq!(konfig.kunde, None);
    // `--kunde` without `--dienst` is the customer of the session (contract 4, "Kunde der Sitzung", addendum of 18.12.2026),
    // also under macOS.
    let konfig = lesen(&ohne_dienst(&dir, &["--kunde", "k-a"])).expect("valid");
    assert!(!konfig.dienst);
    assert_eq!(konfig.kunde.as_deref(), Some("k-a"));
    let konfig = Konfig::lesen_fuer(Plattform::MacOs, &ohne_dienst(&dir, &["--kunde", "k-a"]))
        .expect("valid");
    assert_eq!(konfig.kunde.as_deref(), Some("k-a"));
}

#[test]
fn every_usage_error_of_dienst_and_kunde_is_exit_64() {
    let dir = TempDir::new();
    let mut fehl: Vec<(&str, Vec<String>)> = Vec::new();
    for wert in ["agent", "Braind", "braind ", "", "brain"] {
        let mut a = ohne_dienst(&dir, &[]);
        a.extend(["--dienst".to_owned(), wert.to_owned()]);
        fehl.push(("another value of --dienst", a));
    }
    fehl.push(("--dienst twice", args(&dir, &["--dienst=braind"])));
    fehl.push((
        "--dienst with the probe run",
        args(
            &dir,
            &[
                "--probelauf",
                "--marker",
                "MI-1",
                "--marker-zaehlung",
                "/z.json",
            ],
        ),
    ));
    fehl.push(("--dienst with --probelauf", args(&dir, &["--probelauf"])));
    fehl.push(("--dienst with --marker", args(&dir, &["--marker", "MI-1"])));
    fehl.push((
        "--dienst with --marker-zaehlung",
        args(&dir, &["--marker-zaehlung", "/z.json"]),
    ));
    fehl.push((
        "--socket-rechte 0666",
        args(&dir, &["--socket-rechte", "0666"]),
    ));
    let lang = "k".repeat(65);
    for form in ["K-A", "-ka", ".ka", "k a", "", "k\u{e4}", lang.as_str()] {
        fehl.push((
            "--kunde not of the key form",
            args(&dir, &["--kunde", form]),
        ));
        fehl.push((
            "--kunde not of the key form, without --dienst",
            ohne_dienst(&dir, &["--kunde", form]),
        ));
    }
    fehl.push((
        "--kunde twice",
        args(&dir, &["--kunde", "k-a", "--kunde=k-a"]),
    ));
    for (was, a) in &fehl {
        assert!(lesen(a).is_none(), "{was}: {a:?}");
        let (mut out, mut err) = (Vec::new(), Vec::new());
        assert_eq!(run(a, &mut out, &mut err), EXIT_USAGE_SITZUNG, "{was}");
        assert!(out.is_empty(), "{was}");
    }
    assert_eq!(EXIT_USAGE_SITZUNG, 64);
    // The probe run alone stays valid.
    let probe = ohne_dienst(
        &dir,
        &[
            "--probelauf",
            "--marker",
            "MI-1",
            "--marker-zaehlung",
            "/z.json",
        ],
    );
    assert!(lesen(&probe).is_some());
}

#[test]
fn dienst_under_windows_is_exit_64_and_valid_under_macos() {
    let dir = TempDir::new();
    let mut windows = args(&dir, &["--paket-sid", "S-1-15-2-1-2-3-4-5-6-7"]);
    windows[2] = r"\\.\pipe\wb-such-0123456789abcdef0123456789abcdef".to_owned();
    assert!(Konfig::lesen_fuer(Plattform::Windows, &windows).is_none());
    // The same start without `--dienst` is valid under Windows: only the service mode is refused.
    let at = windows
        .iter()
        .position(|x| x == "--dienst")
        .expect("option");
    windows.drain(at..at + 2);
    assert!(Konfig::lesen_fuer(Plattform::Windows, &windows).is_some());
    let mac =
        Konfig::lesen_fuer(Plattform::MacOs, &args(&dir, &["--kunde", "k-a"])).expect("valid");
    assert!(mac.dienst);
}

/// A start of the service mode below `/tmp`: vault, log folder and settings with the customer `k-a`, the socket `s.sock`.
fn start(name: &str) -> PathBuf {
    let ordner = PathBuf::from(format!("/tmp/rkd-{}-{name}", std::process::id()));
    let _ = fs::remove_dir_all(&ordner);
    fs::create_dir_all(ordner.join("vault")).expect("vault");
    fs::create_dir_all(ordner.join("protokoll")).expect("log folder");
    fs::write(
        ordner.join("einst.json"),
        r#"{"fassung":1,"klassen":["oeffentlich","intern","kundendaten"],"vorgabestufe":"kundendaten","routen":[{"schluessel":"lokal","art":"lokal","klasse":"kundendaten"}],"kunden":[{"schluessel":"k-a","erlaubt":["lokal"],"verboten":[]}],"kundendaten_an_cloud":{"vorgabe":"nie","freigaben":[]}}"#,
    )
    .expect("settings");
    ordner
}

fn start_args(ordner: &Path, kunde: Option<&str>) -> Vec<String> {
    let p = |name: &str| ordner.join(name).to_string_lossy().into_owned();
    let mut args: Vec<String> = [
        &p("vault"),
        "--socket",
        &p("s.sock"),
        "--route",
        "lokal",
        "--sitzung",
        "s-1",
        "--einstellungen",
        &p("einst.json"),
        "--protokoll",
        &p("protokoll"),
        "--dienst",
        "braind",
    ]
    .iter()
    .map(|s| (*s).to_owned())
    .collect();
    if let Some(kunde) = kunde {
        args.extend(["--kunde".to_owned(), kunde.to_owned()]);
    }
    args
}

#[test]
fn a_customer_that_is_not_in_the_settings_is_exit_78_before_the_socket() {
    let ordner = start("kunde-78");
    for kunde in ["k-b", "k-a.x"] {
        let (mut out, mut err) = (Vec::new(), Vec::new());
        assert_eq!(
            run(&start_args(&ordner, Some(kunde)), &mut out, &mut err),
            EXIT_CONFIG,
            "{kunde}"
        );
        assert_eq!(EXIT_CONFIG, 78);
        assert!(out.is_empty());
        let text = String::from_utf8(err).expect("text");
        assert!(
            text.contains("the customer is not in the settings"),
            "{text}"
        );
        assert!(
            !text.contains(kunde),
            "no customer key on the error output: {text}"
        );
        assert!(!ordner.join("s.sock").exists(), "no socket");
    }
    assert_eq!(
        fs::read_dir(ordner.join("protokoll"))
            .expect("log folder")
            .count(),
        0,
        "no log line"
    );
    let _ = fs::remove_dir_all(&ordner);
}

#[test]
fn a_taken_socket_path_in_the_service_mode_is_exit_74_and_stays() {
    let ordner = start("socket-74");
    let sock = ordner.join("s.sock");
    fs::write(&sock, "x").expect("file");
    let (mut out, mut err) = (Vec::new(), Vec::new());
    assert_eq!(
        run(&start_args(&ordner, Some("k-a")), &mut out, &mut err),
        EXIT_SOCKET
    );
    assert_eq!(EXIT_SOCKET, 74);
    assert!(out.is_empty());
    assert_eq!(fs::read_to_string(&sock).expect("untouched"), "x");
    let _ = fs::remove_dir_all(&ordner);
}
