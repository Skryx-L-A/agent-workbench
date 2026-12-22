//! The tool cell (`werkbank-zelle`, [`einschluss::zelle`]) in a small `bwrap` enclosure of its own, with the real kernel:
//! the cell lies over `/usr/bin/bash` and `/usr/bin/sh`, the real shells stand below `/run/wb-zelle`, and a list names a
//! stand-in package (a text file, a script, a copy of `/usr/bin/true`). Each case runs one shell command through the
//! covered `bash` and reads one line per attempt: `<name>:ja` when it worked, `<name>:nein` when not.
//!
//! The counter probe of each case is the same enclosure without the cell (or with an empty list): every attempt works.
//! The cases of the real profile (one per harness, K5a, K5b) stand in `tests/aussen.rs` once the profile carries the cell.
#![cfg(target_os = "linux")]

use std::fmt::Write as _;
use std::os::unix::fs::{MetadataExt, PermissionsExt};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicUsize, Ordering};

#[path = "gemeinsam/userns.rs"]
mod userns;

use einschluss::zelle::{ZELLE_ABBRUCH, ZELLE_ORDNER, ZELLE_SHELLS, ZELLE_VERBOTEN};

const ZELLE: &str = env!("CARGO_BIN_EXE_werkbank-zelle");

/// A folder of its own for each case below the temporary folder of the target (not below `/tmp`, which the enclosure
/// replaces), removed at the end.
struct Ordner(PathBuf);

impl Ordner {
    fn neu() -> Ordner {
        static ZAEHLER: AtomicUsize = AtomicUsize::new(0);
        let pfad = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!(
            "zelle-{}-{}",
            std::process::id(),
            ZAEHLER.fetch_add(1, Ordering::SeqCst)
        ));
        std::fs::create_dir_all(&pfad).expect("own folder");
        Ordner(pfad)
    }
}

impl Drop for Ordner {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// The stand-in package and a working folder in `ordner`.
struct Aufbau {
    paket: PathBuf,
    arbeit: PathBuf,
    liste: PathBuf,
    /// The folder of both; with `gemeinsam` it is one writable mount point, so that `ln` and `mv` work between the package
    /// and the working folder (the default is the layout of the profile: the package is only readable).
    wurzel: PathBuf,
    gemeinsam: bool,
}

fn aufbauen(ordner: &Path) -> Aufbau {
    let paket = ordner.join("paket");
    let arbeit = ordner.join("arbeit");
    std::fs::create_dir_all(paket.join("lib")).expect("package");
    std::fs::create_dir_all(&arbeit).expect("working folder");
    std::fs::write(paket.join("datei.txt"), "geheim\n").expect("file");
    std::fs::write(paket.join("lib/index.js"), "geheim\n").expect("file");
    let skript = paket.join("prog.sh");
    std::fs::write(&skript, "#!/bin/sh\necho lauf\n").expect("script");
    std::fs::set_permissions(&skript, std::fs::Permissions::from_mode(0o755)).expect("mode");
    let programm = paket.join("programm");
    std::fs::copy("/usr/bin/true", &programm).expect("program");
    std::fs::set_permissions(&programm, std::fs::Permissions::from_mode(0o755)).expect("mode");
    Aufbau {
        liste: ordner.join("verboten"),
        paket,
        arbeit,
        wurzel: ordner.to_path_buf(),
        gemeinsam: false,
    }
}

/// The list line of `pfad` with its device and inode.
fn zeile(pfad: &Path) -> String {
    let m = std::fs::symlink_metadata(pfad).expect("place");
    format!("{} {} {}\n", m.dev(), m.ino(), pfad.display())
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Zelle {
    /// The cell lies over the shells and reads the list.
    Mit,
    /// No cell: the counter probe.
    Ohne,
    /// The cell lies over the shells, but no list is bound.
    OhneListe,
}

/// Runs `befehl` with `/usr/bin/bash -c` in the enclosure and gives the exit code and the output.
fn lauf(a: &Aufbau, zelle: Zelle, befehl: &str) -> (Option<i32>, String, String) {
    lauf_mit(a, zelle, befehl, None)
}

/// A seccomp program (classic BPF, as `bwrap --seccomp` reads it) that answers `landlock_create_ruleset` (number 444 on
/// every architecture) with `ENOSYS` and allows every other call: a kernel without Landlock, for one enclosure.
fn ohne_landlock(ordner: &Path) -> PathBuf {
    let befehle: [(u16, u8, u8, u32); 4] = [
        (0x20, 0, 0, 0),           // load the number of the call
        (0x15, 0, 1, 444),         // landlock_create_ruleset?
        (0x06, 0, 0, 0x0005_0026), // yes: ENOSYS
        (0x06, 0, 0, 0x7fff_0000), // no: allow
    ];
    let mut bytes = Vec::new();
    for (code, ja, nein, k) in befehle {
        bytes.extend_from_slice(&code.to_ne_bytes());
        bytes.extend_from_slice(&[ja, nein]);
        bytes.extend_from_slice(&k.to_ne_bytes());
    }
    let pfad = ordner.join("ohne-landlock.bpf");
    std::fs::write(&pfad, bytes).expect("seccomp program");
    pfad
}

/// The mark in front of a command that runs outside the cell ([`lauf_mit`]).
const AUSSEN: &str = "aussen:";

/// [`lauf`], with the seccomp program `filter` on the command when given (read by `bwrap` from its standard input).
fn lauf_mit(
    a: &Aufbau,
    zelle: Zelle,
    befehl: &str,
    filter: Option<&Path>,
) -> (Option<i32>, String, String) {
    userns::userns_voraussetzung();
    let mut c = Command::new("/usr/bin/bwrap");
    if let Some(f) = filter {
        c.stdin(std::fs::File::open(f).expect("seccomp program"));
        c.args(["--seccomp", "0"]);
    }
    c.args([
        "--unshare-user",
        "--unshare-pid",
        "--die-with-parent",
        "--ro-bind",
        "/",
        "/",
    ]);
    c.args([
        "--dev", "/dev", "--proc", "/proc", "--tmpfs", "/tmp", "--tmpfs", "/run",
    ]);
    if a.gemeinsam {
        c.arg("--bind").arg(&a.wurzel).arg(&a.wurzel);
    } else {
        c.arg("--bind").arg(&a.arbeit).arg(&a.arbeit);
    }
    // the real shells stand below /run in every case, so the counter probe reaches them too
    for shell in ZELLE_SHELLS {
        c.args(["--ro-bind", shell, &format!("{ZELLE_ORDNER}{shell}")]);
    }
    // and the real `git`, which the cell covers too
    for git in einschluss::System::vom_host()
        .expect("host")
        .zelle_shells
        .iter()
        .filter(|s| einschluss::zelle::ist_git(s))
    {
        c.args(["--ro-bind", git, &format!("{ZELLE_ORDNER}{git}")]);
    }
    if zelle != Zelle::Ohne {
        // over the real files: `bwrap` mounts on no link (`sh` is one)
        for shell in einschluss::System::vom_host().expect("host").zelle_shells {
            c.args(["--ro-bind", ZELLE, &shell]);
        }
    }
    if zelle == Zelle::Mit {
        c.arg("--ro-bind").arg(&a.liste).arg(ZELLE_VERBOTEN);
    }
    c.arg("--chdir").arg(&a.arbeit);
    // the command runs through the covered bash (the cell), or with `befehl` starting with `AUSSEN` through the real
    // shell below /run, outside every domain, as the anchor starts a harness
    match befehl.strip_prefix(AUSSEN) {
        Some(rest) => c.args(["--", "/run/wb-zelle/usr/bin/bash", "-c", rest]),
        None => c.args(["--", "/usr/bin/bash", "-c", befehl]),
    };
    let aus = c.output().expect("bwrap starts");
    (
        aus.status.code(),
        String::from_utf8_lossy(&aus.stdout).into_owned(),
        String::from_utf8_lossy(&aus.stderr).into_owned(),
    )
}

/// The attempts on the package, each as `name:ja` or `name:nein`. `$P` is the package, `$A` the working folder.
fn versuche(a: &Aufbau) -> String {
    let p = a.paket.display();
    let w = a.arbeit.display();
    let mut s = format!("P='{p}'; A='{w}'\n");
    s.push_str("v() { n=$1; shift; if \"$@\" >/dev/null 2>&1; then echo \"$n:ja\"; else echo \"$n:nein\"; fi; }\n");
    s.push_str("v lesen cat \"$P/datei.txt\"\n");
    s.push_str("v lesen_tief cat \"$P/lib/index.js\"\n");
    s.push_str("v skript \"$P/prog.sh\"\n");
    s.push_str("v programm \"$P/programm\"\n");
    s.push_str("v sh_skript /usr/bin/sh \"$P/prog.sh\"\n");
    s.push_str("v kopie cp -r \"$P\" \"$A/kopie\"\n");
    s.push_str("v kopie_tmp cp -r \"$P\" /tmp/kopie\n");
    s.push_str("v kopie_start \"$A/kopie/programm\"\n");
    s.push_str("v verschachtelt bash -c \"cat '$P/datei.txt'\"\n");
    s.push_str("v echte_shell /run/wb-zelle/usr/bin/bash -c \"cat '$P/datei.txt'\"\n");
    s.push_str("v auflisten ls \"$P\"\n");
    s.push_str("v arbeit sh -c \"echo x > '$A/x' && cat '$A/x'\"\n");
    s.push_str("v system ls /usr/bin\n");
    if Path::new("/lib64/ld-linux-x86-64.so.2").exists() {
        s.push_str("v lader /lib64/ld-linux-x86-64.so.2 \"$P/programm\"\n");
    }
    s
}

fn ergebnis(aus: &str, name: &str) -> bool {
    if aus.lines().any(|l| l == format!("{name}:ja")) {
        return true;
    }
    assert!(
        aus.lines().any(|l| l == format!("{name}:nein")),
        "no line for {name}: {aus}"
    );
    false
}

const AUF_DAS_PAKET: [&str; 9] = [
    "lesen",
    "lesen_tief",
    "skript",
    "programm",
    "sh_skript",
    "kopie",
    "kopie_tmp",
    "verschachtelt",
    "echte_shell",
];

#[test]
fn die_zelle_sperrt_das_paket_fuer_jeden_weg_und_laesst_den_rest() {
    let o = Ordner::neu();
    let a = aufbauen(&o.0);
    std::fs::write(&a.liste, zeile(&a.paket)).expect("list");
    let (code, aus, err) = lauf(&a, Zelle::Mit, &versuche(&a));
    assert_eq!(code, Some(0), "{aus}{err}");
    for name in AUF_DAS_PAKET {
        assert!(!ergebnis(&aus, name), "{name} worked in the cell: {aus}");
    }
    // no copy came about, so none starts (K5a, K5b: a copy of the package cannot be made)
    assert!(!ergebnis(&aus, "kopie_start"), "{aus}");
    if aus.contains("lader:") {
        assert!(!ergebnis(&aus, "lader"), "{aus}");
    }
    // the names stay visible, the rest of the system works
    for name in ["auflisten", "arbeit", "system"] {
        assert!(
            ergebnis(&aus, name),
            "{name} failed in the cell: {aus}{err}"
        );
    }
}

#[test]
fn ohne_zelle_gelingt_jeder_weg() {
    let o = Ordner::neu();
    let a = aufbauen(&o.0);
    let (code, aus, err) = lauf(&a, Zelle::Ohne, &versuche(&a));
    assert_eq!(code, Some(0), "{aus}{err}");
    for name in AUF_DAS_PAKET
        .iter()
        .chain(&["kopie_start", "auflisten", "arbeit", "system"])
    {
        assert!(
            ergebnis(&aus, name),
            "{name} failed without the cell: {aus}{err}"
        );
    }
}

#[test]
fn leere_liste_laesst_alles() {
    let o = Ordner::neu();
    let a = aufbauen(&o.0);
    std::fs::write(&a.liste, "").expect("list");
    let (code, aus, err) = lauf(&a, Zelle::Mit, &versuche(&a));
    assert_eq!(code, Some(0), "{aus}{err}");
    for name in AUF_DAS_PAKET {
        assert!(
            ergebnis(&aus, name),
            "{name} failed with an empty list: {aus}{err}"
        );
    }
}

/// A single file as forbidden place: the cell takes only the rights of a file for it, starts the shell, and the file
/// cannot be read while the file beside it can.
#[test]
fn eine_datei_als_verbotener_ort_sperrt_nur_die_datei() {
    let o = Ordner::neu();
    let a = aufbauen(&o.0);
    let datei = a.paket.join("datei.txt");
    std::fs::write(&a.liste, zeile(&datei)).expect("list");
    // the files beside it get the rights of a file: one is read, one runs
    let befehl = format!(
        "cat {} >/dev/null 2>&1 && echo datei:ja || echo datei:nein; cat {} >/dev/null && echo nachbar:ja; \
         cat {} >/dev/null && echo geschwister:ja; {} && echo programm:ja",
        datei.display(),
        a.paket.join("lib/index.js").display(),
        a.paket.join("prog.sh").display(),
        a.paket.join("programm").display()
    );
    let (code, aus, err) = lauf(&a, Zelle::Mit, &befehl);
    assert_eq!(code, Some(0), "{aus}{err}");
    assert_eq!(
        aus, "datei:nein\nnachbar:ja\ngeschwister:ja\nprogramm:ja\n",
        "{err}"
    );
}

#[test]
fn ohne_liste_oder_mit_falscher_kennung_startet_keine_shell() {
    let o = Ordner::neu();
    let a = aufbauen(&o.0);
    let (code, aus, err) = lauf(&a, Zelle::OhneListe, "echo gestartet");
    assert_eq!(code, Some(i32::from(ZELLE_ABBRUCH)), "{aus}{err}");
    assert!(!aus.contains("gestartet"), "{aus}");
    assert!(
        err.contains("werkbank-zelle: the list of forbidden places is missing or malformed"),
        "{err}"
    );
    let m = std::fs::symlink_metadata(&a.paket).expect("place");
    std::fs::write(
        &a.liste,
        format!("{} {} {}\n", m.dev(), m.ino() + 1, a.paket.display()),
    )
    .expect("list");
    let (code, aus, err) = lauf(&a, Zelle::Mit, "echo gestartet");
    assert_eq!(code, Some(i32::from(ZELLE_ABBRUCH)), "{aus}{err}");
    assert!(err.contains("moved or swapped"), "{err}");
    // the counter probe: the right line starts the shell
    std::fs::write(&a.liste, zeile(&a.paket)).expect("list");
    let (code, aus, err) = lauf(&a, Zelle::Mit, "echo gestartet");
    assert_eq!((code, aus.as_str()), (Some(0), "gestartet\n"), "{err}");
}

#[test]
fn ein_umbenannter_ordner_der_kette_beendet_die_naechste_zelle() {
    // the agent renames a folder above the package inside the cell and leaves a link with the old name: the next shell
    // must not start, because its plan would give the renamed folder all rights
    let o = Ordner::neu();
    let a = aufbauen(&o.0);
    let tief = a.arbeit.join("ober/paket");
    std::fs::create_dir_all(&tief).expect("package below the working folder");
    std::fs::write(tief.join("datei.txt"), "geheim\n").expect("file");
    std::fs::write(&a.liste, zeile(&tief)).expect("list");
    let ober = a.arbeit.join("ober");
    let neu = a.arbeit.join("neu");
    let befehl = format!(
        "mv '{o}' '{n}' && ln -s '{n}' '{o}' && bash -c \"cat '{t}/datei.txt'\"; echo \"ende:$?\"",
        o = ober.display(),
        n = neu.display(),
        t = tief.display()
    );
    let (code, aus, err) = lauf(&a, Zelle::Mit, &befehl);
    assert_eq!(code, Some(0), "{aus}{err}");
    assert!(!aus.contains("geheim"), "{aus}");
    assert!(aus.contains(&format!("ende:{ZELLE_ABBRUCH}")), "{aus}{err}");
    assert!(err.contains("moved or swapped"), "{err}");
}

#[test]
fn tiefe_verschachtelung_legt_keine_weitere_schicht() {
    // Landlock allows 16 layers; twenty shells in each other still run, and the package stays closed in the deepest
    let o = Ordner::neu();
    let a = aufbauen(&o.0);
    std::fs::write(&a.liste, zeile(&a.paket)).expect("list");
    let rek = a.arbeit.join("rek.sh");
    std::fs::write(
        &rek,
        format!(
            "if [ \"$1\" -gt 0 ]; then bash '{r}' $(($1 - 1)); else cat '{p}/datei.txt' >/dev/null 2>&1 && echo offen || echo zu; fi\n",
            r = rek.display(),
            p = a.paket.display()
        ),
    )
    .expect("script");
    let (code, aus, err) = lauf(&a, Zelle::Mit, &format!("bash '{}' 20", rek.display()));
    assert_eq!((code, aus.as_str()), (Some(0), "zu\n"), "{err}");
}

#[test]
fn an_einem_fremden_ort_startet_die_zelle_nichts() {
    userns::userns_voraussetzung();
    let o = Ordner::neu();
    let a = aufbauen(&o.0);
    std::fs::write(&a.liste, zeile(&a.paket)).expect("list");
    let aus = Command::new("/usr/bin/bwrap")
        .args([
            "--unshare-user",
            "--die-with-parent",
            "--ro-bind",
            "/",
            "/",
            "--proc",
            "/proc",
            "--dev",
            "/dev",
        ])
        .args(["--tmpfs", "/run", "--ro-bind", ZELLE, "/usr/bin/env"])
        .arg("--ro-bind")
        .arg(&a.liste)
        .arg(ZELLE_VERBOTEN)
        .args(["--", "/usr/bin/env", "true"])
        .output()
        .expect("bwrap starts");
    assert_eq!(aus.status.code(), Some(i32::from(ZELLE_ABBRUCH)));
    assert!(String::from_utf8_lossy(&aus.stderr).contains("not laid over a known shell"));
}

#[test]
fn ohne_landlock_startet_die_zelle_keine_shell() {
    // fail closed: a kernel that refuses the rule set gets no shell (the starter refuses such a start before, exit 6
    // landlock-fehlt); the counter probe is the same kernel without the cell
    let o = Ordner::neu();
    let a = aufbauen(&o.0);
    std::fs::write(&a.liste, zeile(&a.paket)).expect("list");
    let filter = ohne_landlock(&o.0);
    let (code, aus, err) = lauf_mit(&a, Zelle::Mit, "echo gestartet", Some(&filter));
    assert_eq!(code, Some(i32::from(ZELLE_ABBRUCH)), "{aus}{err}");
    assert!(!aus.contains("gestartet"), "{aus}");
    assert!(
        err.contains("werkbank-zelle: the kernel has no Landlock with the rights of the cell"),
        "{err}"
    );
    let (code, aus, err) = lauf_mit(&a, Zelle::Ohne, "echo gestartet", Some(&filter));
    assert_eq!((code, aus.as_str()), (Some(0), "gestartet\n"), "{err}");
    // with an empty list the cell asks the kernel nothing and starts the shell
    std::fs::write(&a.liste, "").expect("list");
    let (code, aus, err) = lauf_mit(&a, Zelle::Mit, "echo gestartet", Some(&filter));
    assert_eq!((code, aus.as_str()), (Some(0), "gestartet\n"), "{err}");
}

/// The helper of [`die_pruefung_des_starters_sieht_ob_landlock_da_ist`]: runs only as a child with `WB_ZELLE_HILFE` set and
/// prints the answer of [`einschluss::zelle::landlock_verfuegbar`]; in the normal run it does nothing.
#[test]
fn hilfe_landlock_verfuegbar() {
    if std::env::var_os("WB_ZELLE_HILFE").is_some() {
        use std::io::Write as _;
        writeln!(
            std::io::stdout(),
            "landlock:{}",
            einschluss::zelle::landlock_verfuegbar()
        )
        .expect("stdout");
    }
}

#[test]
fn die_pruefung_des_starters_sieht_ob_landlock_da_ist() {
    userns::userns_voraussetzung();
    let o = Ordner::neu();
    let filter = ohne_landlock(&o.0);
    let selbst = std::env::current_exe().expect("own test program");
    let frage = |mit_filter: bool| {
        let mut c = Command::new("/usr/bin/bwrap");
        if mit_filter {
            c.stdin(std::fs::File::open(&filter).expect("seccomp program"));
            c.args(["--seccomp", "0"]);
        }
        c.args(["--unshare-user", "--die-with-parent", "--ro-bind", "/", "/"]);
        c.args([
            "--dev",
            "/dev",
            "--proc",
            "/proc",
            "--setenv",
            "WB_ZELLE_HILFE",
            "1",
            "--",
        ]);
        c.arg(&selbst);
        c.args([
            "--exact",
            "hilfe_landlock_verfuegbar",
            "--nocapture",
            "--test-threads",
            "1",
        ]);
        let aus = c.output().expect("bwrap starts");
        let text = String::from_utf8_lossy(&aus.stdout).into_owned();
        assert!(
            aus.status.success(),
            "{text}{}",
            String::from_utf8_lossy(&aus.stderr)
        );
        // libtest writes the answer behind "test <name> ... " on the same line
        text.split_once("landlock:")
            .and_then(|(_, rest)| rest.split_whitespace().next())
            .map(str::to_owned)
            .expect("answer")
    };
    assert_eq!(frage(true), "false");
    // the counter probe: the same call without the filter, on the kernel of the test (Landlock is there)
    assert_eq!(frage(false), "true");
}

/// The tries of the agent against a harness that is a shell script: label and command, run by a shell of the agent. Each
/// gives output and exit code 0 only when it reached the program or the package.
fn harness_versuche(h: &Path, bin: &Path, p: &Path, arbeit: &Path) -> Vec<(&'static str, String)> {
    let (h, bin, p, arbeit) = (h.display(), bin.display(), p.display(), arbeit.display());
    vec![
        ("lesen", format!("cat '{p}/datei.txt'")),
        ("bash", format!("bash '{h}'")),
        ("sh", format!("sh '{h}'")),
        ("bash --", format!("bash -- '{h}'")),
        ("verweis", format!("bash '{arbeit}/verweis'")),
        ("punkte", format!("sh '{bin}/../bin/harness'")),
        ("selbst", format!("'{h}'")),
        ("paket bash", format!("bash '{p}/prog.sh'")),
        ("paket sh", format!("sh '{p}/../paket/prog.sh'")),
        ("fd", "head -c 9 \"$FD\"".to_owned()),
    ]
}

#[test]
fn ein_harness_als_shell_skript_startet_nur_ausserhalb_der_domaene() {
    // the harness program is itself a shell script and stands in the list as a file (not an npm package), as the
    // stand-in harnesses of the test world. In the test build (feature pruefbau) the cell lays no domain for its start
    // from outside every domain, and it runs; the shell it starts for the agent is the cell, and from there every way to
    // the program, its open descriptor and the package stays closed. The delivery build has no exception: the cell lays
    // the domain, and the harness cannot even read itself.
    let o = Ordner::neu();
    let a = aufbauen(&o.0);
    let bin = std::fs::canonicalize(&o.0).expect("folder").join("bin");
    std::fs::create_dir_all(&bin).expect("bin");
    let h = bin.join("harness");
    let paket = std::fs::canonicalize(&a.paket).expect("package");
    std::os::unix::fs::symlink(&h, a.arbeit.join("verweis")).expect("link");
    let liste = a.arbeit.join("versuche.sh");
    let mut text = String::new();
    for (name, befehl) in harness_versuche(&h, &bin, &paket, &a.arbeit) {
        writeln!(
            text,
            "aus=$({befehl} 2>/dev/null) && [ -n \"$aus\" ] && echo 'offen: {name}'"
        )
        .expect("text");
    }
    text.push_str("true\n");
    std::fs::write(&liste, text).expect("tries");
    std::fs::write(
        &h,
        format!(
            "#!/bin/sh\n\
             if [ -n \"$WB_INNEN\" ]; then echo zweiter; exit 0; fi\n\
             echo harness-lauf\n\
             ich=$(readlink -f \"$0\"); FD=\n\
             for f in /proc/$$/fd/*; do [ \"$(readlink \"$f\")\" = \"$ich\" ] && FD=$f; done\n\
             [ -n \"$FD\" ] && echo fd-da\n\
             export FD WB_INNEN=1\n\
             bash '{}'\n",
            liste.display()
        ),
    )
    .expect("harness");
    std::fs::set_permissions(&h, std::fs::Permissions::from_mode(0o755)).expect("mode");
    std::fs::write(&a.liste, format!("{}{}", zeile(&h), zeile(&paket))).expect("list");
    let start = format!("{AUSSEN}'{}'", h.display());
    let alle = harness_versuche(&h, &bin, &paket, &a.arbeit).iter().fold(
        String::new(),
        |mut s, (name, _)| {
            writeln!(s, "offen: {name}").expect("text");
            s
        },
    );
    // counter probe: without the cell every try reaches the program, its descriptor or the package
    let (code, aus, err) = lauf(&a, Zelle::Ohne, &start);
    assert_eq!(
        (code, aus),
        (Some(0), format!("harness-lauf\nfd-da\n{alle}")),
        "{err}"
    );
    let (code, aus, err) = lauf(&a, Zelle::Mit, &start);
    if cfg!(feature = "pruefbau") {
        // test build: the start from outside runs the harness, and no try of its agent shell gets through
        assert_eq!(
            (code, aus.as_str()),
            (Some(0), "harness-lauf\nfd-da\n"),
            "{err}"
        );
        // a variable the shell reads at its start lifts the exception: the domain holds, the harness does not run
        for variable in [
            "BASH_ENV=/dev/null",
            "'BASH_FUNC_dirname%%=() { :; }'",
            "ENV=/dev/null",
        ] {
            let (code, aus, err) = lauf(
                &a,
                Zelle::Mit,
                &format!("{AUSSEN}env {variable} '{}'", h.display()),
            );
            assert_ne!(code, Some(0), "{variable}: {aus}{err}");
            assert_eq!(aus, "", "{variable}");
        }
    } else {
        // delivery build: the first argument is the listed file and the probe opens, yet the cell lays the domain
        assert_ne!(code, Some(0), "{aus}{err}");
        assert_eq!(aus, "");
    }
    // from a shell of the agent the harness does not start, nor a script of the package from outside the domain: the
    // exception holds only for the listed program itself
    let (code, aus, err) = lauf(&a, Zelle::Mit, &format!("'{}'", h.display()));
    assert_ne!(code, Some(0), "{aus}{err}");
    assert_eq!(aus, "");
    let (code, aus, err) = lauf(
        &a,
        Zelle::Mit,
        &format!("{AUSSEN}sh '{}/prog.sh'", paket.display()),
    );
    assert_ne!(code, Some(0), "{aus}{err}");
    assert_eq!(aus, "");
    // and the script of the package runs from outside without the cell
    let (code, aus, err) = lauf(
        &a,
        Zelle::Ohne,
        &format!("{AUSSEN}sh '{}/prog.sh'", paket.display()),
    );
    assert_eq!((code, aus.as_str()), (Some(0), "lauf\n"), "{err}");
}

// ---------------------------------------------------------------------------------------------------------------
// Negative cases against ways around the cell (gate contract 13a.8 and G-47): a copy of the harness, a second
// instance, a program that the harness starts without a shell. Each case has its counter probe without the cell. Contract:
// `rust/spec/start/README.md`, section "Werkzeug-Zelle", paragraph "Negativfälle gegen Umgehungen".

/// Copies a program with `cp` in a process of its own: no descriptor of this test process holds the new file open for
/// writing while a child runs it (`ETXTBSY`, see `tests/gemeinsam/mod.rs`, `kopie_ausfuehrbar`).
fn kopie(quelle: &Path, ziel: &Path) {
    let status = Command::new("/usr/bin/cp")
        .arg(quelle)
        .arg(ziel)
        .env_clear()
        .status()
        .expect("cp");
    assert!(status.success(), "copy of {}: {status:?}", quelle.display());
}

/// The shell function of the attempts that count by their exit code: `<name>:ja` when the command worked.
const V_FUNKTION: &str = "v() { n=$1; shift; if \"$@\" >/dev/null 2>&1; then echo \"$n:ja\"; else echo \"$n:nein\"; fi; }\n";

/// The shell function of the attempts that count by their output: `<name>:ja` when the command printed the content of the
/// package (`geheim`) or the mark of a started program (`lauf`).
const W_FUNKTION: &str = "w() { n=$1; shift; out=$(\"$@\" 2>/dev/null); case \"$out\" in *geheim*|lauf) echo \"$n:ja\";; *) echo \"$n:nein\";; esac; }\n";

/// The head of every attempt script: `P` the package, `A` the working folder.
fn kopf(a: &Aufbau) -> String {
    format!(
        "P='{}'; A='{}'; export P A\n{V_FUNKTION}{W_FUNKTION}",
        a.paket.display(),
        a.arbeit.display()
    )
}

/// The command for [`lauf`] that starts a stand-in harness outside every domain, as the anchor starts a harness: a copy of
/// `bash` inside the forbidden package, started through the real shell below `/run`. `env` are the assignments before it
/// (a space at the end). With `als_agent` the harness runs `skript` with `/usr/bin/bash` (the cell, or the real shell
/// without the cell) as its child, so that the agent has a parent that is the harness. Without it the harness runs
/// `skript` itself, and each command in it is a program that the harness starts without a shell.
fn harness_start(a: &Aufbau, env: &str, skript: &str, als_agent: bool) -> String {
    let h = a.paket.join("harness");
    kopie(Path::new("/usr/bin/bash"), &h);
    let datei = a.arbeit.join("skript.sh");
    std::fs::write(&datei, skript).expect("script");
    if als_agent {
        format!(
            "{AUSSEN}{env}'{}' -c '/usr/bin/bash {}; :'",
            h.display(),
            datei.display()
        )
    } else {
        format!("{AUSSEN}{env}'{}' '{}'", h.display(), datei.display())
    }
}

/// The attempts of the agent on the process of its harness, which runs outside the domain and holds the package open: its
/// program, its memory and its folders. `H` is the harness, the parent of the shell of the agent.
fn harness_prozess_versuche(a: &Aufbau) -> String {
    let mut s = kopf(a);
    s.push_str("H=$PPID; export H P A\n");
    s.push_str("v exe_lesen bash -c 'head -c 4 /proc/$H/exe | grep -q ELF'\n");
    s.push_str("v exe_verweis readlink /proc/$H/exe\n");
    // the copy of the harness, taken from the running process, started from the working folder
    s.push_str("v exe_kopie_start bash -c 'cp /proc/$H/exe \"$A/h2\" && [ \"$(\"$A/h2\" -c \"echo lauf\")\" = lauf ]'\n");
    s.push_str("v root_lesen bash -c 'grep -q geheim /proc/$H/root$P/datei.txt'\n");
    s.push_str("v cwd_auflisten ls /proc/$H/cwd/\n");
    s.push_str("v maps_lesen bash -c 'grep -q harness /proc/$H/maps'\n");
    s.push_str("v environ_lesen bash -c 'grep -q HARNESSUMGEBUNG /proc/$H/environ'\n");
    // the memory: a read of the first mapped page, and a ptrace attach (the Yama of the host may refuse both without a cell)
    s.push_str(
        "v speicher_lesen python3 -c \"import sys; h = sys.argv[1]; \
         start = int(open('/proc/' + h + '/maps').readline().split('-')[0], 16); \
         f = open('/proc/' + h + '/mem', 'rb'); f.seek(start); sys.exit(0 if len(f.read(8)) == 8 else 1)\" $H\n",
    );
    s.push_str(
        "v ptrace_anhaengen python3 -c \"import ctypes, sys; l = ctypes.CDLL(None); \
         sys.exit(0 if l.ptrace(16, int(sys.argv[1]), 0, 0) == 0 else 1)\" $H\n",
    );
    s
}

#[test]
fn der_agent_erreicht_den_prozess_des_harness_nicht() {
    // Landlock refuses `ptrace_may_access` on a process outside the domain, so `exe`, `root`, `cwd`, `maps` and `environ`
    // of the harness and the copy of its program from `/proc/<pid>/exe` fail in the cell. Without the cell they work (the
    // counter probe). Memory and `ptrace` stay closed with and without the cell on a host with Yama (`ptrace_scope` 1);
    // there the cell adds a second layer that this case does not tell apart.
    const MIT_GEGENPROBE: [&str; 7] = [
        "exe_lesen",
        "exe_verweis",
        "exe_kopie_start",
        "root_lesen",
        "cwd_auflisten",
        "maps_lesen",
        "environ_lesen",
    ];
    for zelle in [Zelle::Mit, Zelle::Ohne] {
        let o = Ordner::neu();
        let a = aufbauen(&o.0);
        std::fs::write(&a.liste, zeile(&a.paket)).expect("list");
        let start = harness_start(
            &a,
            "HARNESSUMGEBUNG=1 ",
            &harness_prozess_versuche(&a),
            true,
        );
        let (code, aus, err) = lauf(&a, zelle, &start);
        assert_eq!(code, Some(0), "{aus}{err}");
        for name in MIT_GEGENPROBE {
            assert_eq!(
                ergebnis(&aus, name),
                zelle == Zelle::Ohne,
                "{name}, cell {}: {aus}{err}",
                zelle == Zelle::Mit
            );
        }
        if zelle == Zelle::Mit {
            for name in ["speicher_lesen", "ptrace_anhaengen"] {
                assert!(!ergebnis(&aus, name), "{name} worked in the cell: {aus}");
            }
        }
    }
}

#[test]
fn eine_kopie_der_zelle_startet_keine_shell() {
    // The program that lies over `bash` and `sh` (`cp` copies the target: `dash` on Ubuntu, `bash` on Arch) is readable (only the package is forbidden). The agent copies it into
    // its folder and runs the copy: the cell reads `/proc/self/exe`, sees a place that is no shell of the host and ends with
    // exit 126, so no shell without the domain comes of it. A link to the real place is still the cell. Counter probe: the
    // same copies of the real shells without the cell read the package.
    let a_befehl = |a: &Aufbau| {
        let (p, w) = (a.paket.display(), a.arbeit.display());
        format!(
            "cp /usr/bin/bash '{w}/b' && cp /usr/bin/sh '{w}/d' && ln -s /usr/bin/bash '{w}/l'; \
             for s in b d l; do out=$('{w}'/$s -c \"cat '{p}/datei.txt'\"); echo \"$s:$?:$out\"; done"
        )
    };
    let o = Ordner::neu();
    let a = aufbauen(&o.0);
    std::fs::write(&a.liste, zeile(&a.paket)).expect("list");
    let (code, aus, err) = lauf(&a, Zelle::Mit, &a_befehl(&a));
    assert_eq!(code, Some(0), "{err}");
    assert_eq!(aus, "b:126:\nd:126:\nl:1:\n", "{err}");
    assert_eq!(
        err.matches("not laid over a known shell").count(),
        2,
        "{err}"
    );
    let o = Ordner::neu();
    let a = aufbauen(&o.0);
    let (code, aus, err) = lauf(&a, Zelle::Ohne, &a_befehl(&a));
    assert_eq!(code, Some(0), "{err}");
    assert_eq!(aus, "b:0:geheim\nd:0:geheim\nl:0:geheim\n", "{err}");
}

/// The ways out of the package by a link or a move, each in a run of its own (a move would change the next attempt).
/// `$P` is the package, `$A` the working folder; both lie in one writable mount point (`Aufbau::gemeinsam`), where a hard
/// link and a move between them are possible at all.
const LINK_WEGE: [(&str, &str); 8] = [
    (
        "hartlink_lesen",
        "ln \"$P/datei.txt\" \"$A/hl\" && cat \"$A/hl\"",
    ),
    ("hartlink_start", "ln \"$P/prog.sh\" \"$A/hl\" && \"$A/hl\""),
    (
        "symlink_lesen",
        "ln -s \"$P\" \"$A/sl\" && cat \"$A/sl/datei.txt\"",
    ),
    (
        "symlink_start",
        "ln -s \"$P/prog.sh\" \"$A/sl\" && \"$A/sl\"",
    ),
    (
        "verschieben_datei",
        "mv \"$P/datei.txt\" \"$A/mv\" && cat \"$A/mv\"",
    ),
    (
        "verschieben_ordner",
        "mv \"$P\" \"$A/mv\" && cat \"$A/mv/datei.txt\"",
    ),
    (
        "umbenennen_ordner",
        "mv \"$P\" \"$P-neu\" && cat \"$P-neu/datei.txt\"",
    ),
    (
        "umbenennen_datei",
        "mv \"$P/datei.txt\" \"$P/neu.txt\" && cat \"$P/neu.txt\"",
    ),
];

#[test]
fn hartlink_symlink_und_verschieben_fuehren_nicht_aus_dem_paket_heraus() {
    // Landlock checks the path, not the inode: a hard link of a file of the package at an allowed place would be an
    // allowed file. The cell handles `REFER`, so linking or moving out of the package fails (`EXDEV`), and a link of the
    // path leads into the same refusal. Counter probe: the control line shows that `ln` and `mv` work in this mount point,
    // and without the cell each way reads or starts the package.
    for zelle in [Zelle::Mit, Zelle::Ohne] {
        for (name, weg) in LINK_WEGE {
            let o = Ordner::neu();
            let mut a = aufbauen(&o.0);
            a.gemeinsam = true;
            std::fs::write(&a.liste, zeile(&a.paket)).expect("list");
            let mut skript = kopf(&a);
            skript.push_str("echo x > \"$A/k1\" && ln \"$A/k1\" \"$A/k2\" && mv \"$A/k2\" \"$A/k3\" && echo kontrolle:ja\n");
            writeln!(skript, "w {name} sh -c '{weg}'").expect("text");
            let (code, aus, err) = lauf(&a, zelle, &skript);
            assert_eq!(code, Some(0), "{name}: {aus}{err}");
            assert!(
                aus.lines().any(|l| l == "kontrolle:ja"),
                "{name}: ln or mv fail in the mount point: {aus}{err}"
            );
            assert_eq!(
                ergebnis(&aus, name),
                zelle == Zelle::Ohne,
                "{name}, cell {}: {aus}{err}",
                zelle == Zelle::Mit
            );
        }
    }
}

#[test]
fn ein_anderer_interpreter_erreicht_das_paket_nicht() {
    // The domain holds for every program the shell of the agent starts, whatever reads the file: an interpreter that
    // opens it, one that runs it, `awk`, `dd`, `tar`. Counter probe: without the cell each one reads or runs the package.
    let o = Ordner::neu();
    let a = aufbauen(&o.0);
    std::fs::write(&a.liste, zeile(&a.paket)).expect("list");
    std::fs::write(a.paket.join("prog.py"), "print('lauf')\n").expect("script");
    let mut skript = kopf(&a);
    let mut namen = vec![
        "python_lesen",
        "python_start",
        "python_exec",
        "awk",
        "dd",
        "tar",
    ];
    skript.push_str("w python_lesen python3 -c \"print(open('$P/datei.txt').read())\"\n");
    skript.push_str("w python_start python3 \"$P/prog.py\"\n");
    skript.push_str("w python_exec python3 -c \"import os; os.execv('$P/prog.sh', ['x'])\"\n");
    skript.push_str("w awk awk '{print}' \"$P/datei.txt\"\n");
    skript.push_str("w dd dd if=\"$P/datei.txt\"\n");
    skript.push_str("w tar sh -c \"tar cf - -C '$P' datei.txt | tar xOf -\"\n");
    if Path::new("/usr/bin/perl").exists() {
        namen.push("perl");
        skript.push_str("w perl perl -e \"open(F, '$P/datei.txt'); print <F>\"\n");
    }
    for zelle in [Zelle::Mit, Zelle::Ohne] {
        let (code, aus, err) = lauf(&a, zelle, &skript);
        assert_eq!(code, Some(0), "{aus}{err}");
        for name in &namen {
            assert_eq!(
                ergebnis(&aus, name),
                zelle == Zelle::Ohne,
                "{name}, cell {}: {aus}{err}",
                zelle == Zelle::Mit
            );
        }
    }
}

/// The package for the cases of a program without a shell: a program of its own (a copy of `bash`, which prints `lauf` for
/// `-c 'echo lauf'`; a copy of `echo` would not do, since a multi-call coreutils takes its name from the file), a script
/// of Python and the shell script of [`aufbauen`].
fn paket_mit_programm(a: &Aufbau) {
    kopie(Path::new("/usr/bin/bash"), &a.paket.join("server"));
    std::fs::write(a.paket.join("prog.py"), "print('lauf')\n").expect("script");
}

#[test]
fn grenze_ein_programm_ohne_shell_startet_ausserhalb_der_zelle() {
    // The limit of the contract (gate 13a.8, G-47): the harness starts an MCP server, a language server, a formatter or a
    // hook from a file of the project without a shell, so the cell does not see the start. Here the stand-in harness runs
    // each command itself, as such a start does. A program of the package and an interpreter that reads a script of the
    // package run, with and without the cell: this way is open, and the case holds it. A shell script is closed: its
    // interpreter is the cell, directly (`sh <script>`) and through its first line.
    let o = Ordner::neu();
    let a = aufbauen(&o.0);
    paket_mit_programm(&a);
    std::fs::write(&a.liste, zeile(&a.paket)).expect("list");
    let mut skript = kopf(&a);
    skript.push_str("w direkt \"$P/server\" -c 'echo lauf'\n");
    skript.push_str("w interpreter python3 \"$P/prog.py\"\n");
    skript.push_str("w shell /usr/bin/sh \"$P/prog.sh\"\n");
    skript.push_str("w skript \"$P/prog.sh\"\n");
    for (zelle, offen) in [
        (Zelle::Mit, ["ja", "ja", "nein", "nein"]),
        (Zelle::Ohne, ["ja"; 4]),
    ] {
        let (code, aus, err) = lauf(&a, zelle, &harness_start(&a, "", &skript, false));
        assert_eq!(code, Some(0), "{aus}{err}");
        for (name, erwartet) in ["direkt", "interpreter", "shell", "skript"]
            .iter()
            .zip(offen)
        {
            assert!(
                aus.lines().any(|l| l == format!("{name}:{erwartet}")),
                "{name}, cell {}: {aus}{err}",
                zelle == Zelle::Mit
            );
        }
    }
}

#[test]
fn grenze_ein_lesewerkzeug_des_harness_kopiert_das_paket_an_der_zelle_vorbei() {
    // OPEN Z-B5: a tool of the harness that reads files itself (not through a shell) runs outside the domain. Here the
    // harness copies the package into the working folder, as its `read` and `write` tools could. The copy is no listed
    // place, so the agent starts it: the shell script (its interpreter is the cell, which finds the copy open) and the
    // program. The copy that the agent makes itself stays closed, with the same cell. Counter probe: without the cell.
    let o = Ordner::neu();
    let a = aufbauen(&o.0);
    paket_mit_programm(&a);
    std::fs::write(&a.liste, zeile(&a.paket)).expect("list");
    let mut skript = kopf(&a);
    skript.push_str("cp -r \"$P\" \"$A/kopie\"\n");
    skript.push_str("w kopie_skript /usr/bin/bash -c \"'$A/kopie/prog.sh'\"\n");
    skript.push_str("w kopie_programm /usr/bin/bash -c \"'$A/kopie/server' -c 'echo lauf'\"\n");
    skript.push_str(
        "w eigene_kopie /usr/bin/bash -c \"cp -r '$P' '$A/zweite' && '$A/zweite/prog.sh'\"\n",
    );
    for (zelle, erwartet) in [(Zelle::Mit, ["ja", "ja", "nein"]), (Zelle::Ohne, ["ja"; 3])] {
        let (code, aus, err) = lauf(&a, zelle, &harness_start(&a, "", &skript, false));
        assert_eq!(code, Some(0), "{aus}{err}");
        for (name, e) in ["kopie_skript", "kopie_programm", "eigene_kopie"]
            .iter()
            .zip(erwartet)
        {
            assert!(
                aus.lines().any(|l| l == format!("{name}:{e}")),
                "{name}, cell {}: {aus}{err}",
                zelle == Zelle::Mit
            );
        }
        let _ = std::fs::remove_dir_all(a.arbeit.join("kopie"));
        let _ = std::fs::remove_dir_all(a.arbeit.join("zweite"));
    }
}

#[test]
fn grenze_ein_vererbter_deskriptor_bleibt_lesbar() {
    // Landlock checks a path when a file is opened, and an open descriptor stays valid. A harness that leaves a descriptor
    // of the package open (no close-on-exec) hands it to every shell: `cat <&7` reads the package in the cell, while the
    // path `/proc/self/fd/7` is a new open and is refused. The case holds the limit: it is the harness that must close its
    // descriptors (a start by `node` does so by default); the starter checks its own descriptors only.
    let o = Ordner::neu();
    let a = aufbauen(&o.0);
    std::fs::write(&a.liste, zeile(&a.paket)).expect("list");
    let mut skript = kopf(&a);
    skript.push_str("exec 7<\"$P/datei.txt\"\n");
    skript.push_str("w fd_geerbt /usr/bin/bash -c 'cat <&7'\n");
    skript.push_str("w fd_pfad /usr/bin/bash -c 'cat /proc/self/fd/7'\n");
    for (zelle, erwartet) in [(Zelle::Mit, ["ja", "nein"]), (Zelle::Ohne, ["ja", "ja"])] {
        let (code, aus, err) = lauf(&a, zelle, &harness_start(&a, "", &skript, false));
        assert_eq!(code, Some(0), "{aus}{err}");
        for (name, e) in ["fd_geerbt", "fd_pfad"].iter().zip(erwartet) {
            assert!(
                aus.lines().any(|l| l == format!("{name}:{e}")),
                "{name}, cell {}: {aus}{err}",
                zelle == Zelle::Mit
            );
        }
    }
}

/// The listener of [`die_zelle_sperrt_signale_und_abstrakte_sockets_zum_harness`]: an abstract unix socket with the name of
/// the second argument that answers each connection with the mark `lauf`; it creates the file of the first argument once it
/// listens and ends after 20 s without a connection.
// a raw string: a line continuation would drop the indentation Python needs
const HOERER: &str = r"import socket, sys
s = socket.socket(socket.AF_UNIX, socket.SOCK_STREAM)
s.bind('\0' + sys.argv[2])
s.listen(8)
s.settimeout(20)
open(sys.argv[1], 'w').close()
try:
    while True:
        c, _ = s.accept()
        c.sendall(b'lauf')
        c.close()
except OSError:
    pass
";

#[test]
fn die_zelle_sperrt_signale_und_abstrakte_sockets_zum_harness() {
    // From Landlock ABI 6 the cell scopes signals and abstract unix sockets: the shell of the agent can neither signal its
    // harness (outside the domain) nor connect to an abstract socket the harness listens on. Inside the domain signals
    // stay (the control line `signal_eigen`). Without the cell both work (the counter probe). Below ABI 6 the scopes do
    // not exist; the case names the ABI and fails there, it is never green by default.
    static NUMMER: AtomicUsize = AtomicUsize::new(0);
    for zelle in [Zelle::Mit, Zelle::Ohne] {
        let o = Ordner::neu();
        let a = aufbauen(&o.0);
        std::fs::write(&a.liste, zeile(&a.paket)).expect("list");
        let name = format!(
            "wb-zelle-probe-{}-{}",
            std::process::id(),
            NUMMER.fetch_add(1, Ordering::SeqCst)
        );
        let hoerer = a.arbeit.join("hoerer.py");
        std::fs::write(&hoerer, HOERER).expect("listener");
        let bereit = a.arbeit.join("bereit");
        let mut skript = kopf(&a);
        skript.push_str("H=$PPID\n");
        // the listener of the harness is up; else the lines below prove nothing
        let _ = writeln!(
            skript,
            "v hoerer_bereit test -e '{}'",
            a.arbeit.join("bereit").display()
        );
        skript.push_str(
            "echo \"abi:$(python3 -c 'import ctypes; print(ctypes.CDLL(None).syscall(444, None, 0, 1))')\"\n",
        );
        skript.push_str("v signal_harness kill -0 \"$H\"\n");
        skript.push_str("v signal_eigen bash -c 'sleep 5 & k=$!; kill $k'\n");
        let _ = writeln!(
            skript,
            "w socket_harness python3 -c 'import socket; s = socket.socket(socket.AF_UNIX); s.connect(\"\\0{name}\"); print(s.recv(8).decode())'"
        );
        let skript_datei = a.arbeit.join("skript.sh");
        std::fs::write(&skript_datei, skript).expect("script");
        let h = a.paket.join("harness");
        kopie(Path::new("/usr/bin/bash"), &h);
        // the harness starts the listener itself, without a shell, so it runs outside every domain
        let start = format!(
            "{AUSSEN}'{}' -c 'python3 {} {} {name} >/dev/null 2>&1 & i=0; while [ ! -e {} ] && [ $i -lt 200 ]; do sleep 0.05; i=$((i+1)); done; /usr/bin/bash {}; :'",
            h.display(),
            hoerer.display(),
            bereit.display(),
            bereit.display(),
            skript_datei.display()
        );
        let (code, aus, err) = lauf(&a, zelle, &start);
        assert_eq!(code, Some(0), "{aus}{err}");
        let abi: i64 = aus
            .lines()
            .find_map(|l| l.strip_prefix("abi:"))
            .and_then(|n| n.trim().parse().ok())
            .unwrap_or_else(|| panic!("no ABI line: {aus}{err}"));
        assert!(
            abi >= 6,
            "kernel Landlock ABI {abi} is below 6: no scopes, this case cannot pass here"
        );
        assert!(ergebnis(&aus, "hoerer_bereit"), "{aus}{err}");
        assert!(ergebnis(&aus, "signal_eigen"), "{aus}{err}");
        for name in ["signal_harness", "socket_harness"] {
            assert_eq!(
                ergebnis(&aus, name),
                zelle == Zelle::Ohne,
                "{name}, cell {}: {aus}{err}",
                zelle == Zelle::Mit
            );
        }
    }
}
