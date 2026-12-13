use super::*;

/// The list of the package as it stands on 10.12.2026 (`rust/paket/ubuntu-26.04-x64/node-mindest.txt`), comments shortened.
const LISTE_PAKET: &str = "# Mindestfassungen von Node je Linie\n# Quelle: https://nodejs.org/dist/index.json\n22 22.24.0\n24 24.24.0\n26 26.15.0\n";

const UNTER_22: &str = "werkbank: Warnung: Node 22.22.1 von pi liegt unter der Mindestfassung 22.24.0 der Linie 22; bitte Node aktualisieren";

fn paket() -> ListenLage {
    ListenLage::Da(liste_lesen(LISTE_PAKET.as_bytes()).expect("the list of the package"))
}

#[test]
fn a_version_has_three_numbers_without_leading_zero_of_at_most_four_digits() {
    assert_eq!(fassung_form("22.24.0"), Some((22, 24, 0)));
    assert_eq!(fassung_form("0.0.0"), Some((0, 0, 0)));
    assert_eq!(fassung_form("9999.1.1"), Some((9999, 1, 1)));
    for schlecht in [
        "",
        "22",
        "22.24",
        "22.24.0.1",
        "022.24.0",
        "22.04.0",
        "10000.1.1",
        "22.24.0-rc.1",
        "v22.24.0",
        "22.24.",
        "22..0",
        " 22.24.0",
        "22.24.0 ",
        "+1.2.3",
    ] {
        assert_eq!(fassung_form(schlecht), None, "{schlecht:?}");
    }
}

#[test]
fn the_list_of_the_package_reads_with_its_three_lines() {
    assert_eq!(
        liste_lesen(LISTE_PAKET.as_bytes()),
        Some(Liste::from([(22, (24, 0)), (24, (24, 0)), (26, (15, 0))]))
    );
    // a file without an entry is valid: every line is unknown
    assert_eq!(liste_lesen(b""), Some(Liste::new()));
    assert_eq!(liste_lesen(b"# nur Kommentar\n\n"), Some(Liste::new()));
    // the last line without LF counts as well
    assert_eq!(
        liste_lesen(b"22 22.24.0"),
        Some(Liste::from([(22, (24, 0))]))
    );
}

/// Every fault of a line makes the whole file invalid; there is no list read in part.
#[test]
fn every_broken_line_makes_the_whole_list_invalid() {
    for schlecht in [
        "22 22.24.0\r\n",
        "# Kommentar\r\n22 22.24.0\n",
        "22 22.24.0 # Kommentar\n",
        "22 24.24.0\n",
        "22 22.24.0\n22 22.25.0\n",
        "22  22.24.0\n",
        "22\t22.24.0\n",
        " 22 22.24.0\n",
        "22 22.24.0 \n",
        "022 22.24.0\n",
        "22 22.24\n",
        "22 22.24.0-rc.1\n",
        "zweiundzwanzig\n",
        "26 26.15.0\nx\n",
    ] {
        assert_eq!(liste_lesen(schlecht.as_bytes()), None, "{schlecht:?}");
    }
    assert_eq!(liste_lesen(b"22 22.24.0\n\xff\n"), None);
}

/// The two warning lines have the wording of `postinst`; every other case gives no line.
#[test]
fn only_a_version_below_the_minimum_and_a_broken_list_give_a_line() {
    let l = paket();
    assert_eq!(zeile(&l, Some((22, 22, 1))).as_deref(), Some(UNTER_22));
    assert_eq!(
        zeile(&l, Some((22, 23, 9))).as_deref(),
        Some(
            "werkbank: Warnung: Node 22.23.9 von pi liegt unter der Mindestfassung 22.24.0 der Linie 22; bitte Node aktualisieren"
        )
    );
    // compared as numbers: 26.9.0 lies below 26.15.0, though "9" sorts after "15" as text
    assert_eq!(
        zeile(&l, Some((26, 9, 0))).as_deref(),
        Some(
            "werkbank: Warnung: Node 26.9.0 von pi liegt unter der Mindestfassung 26.15.0 der Linie 26; bitte Node aktualisieren"
        )
    );
    for gut in [
        (22, 24, 0),
        (22, 24, 1),
        (22, 25, 0),
        (24, 30, 0),
        (26, 15, 0),
    ] {
        assert_eq!(zeile(&l, Some(gut)), None, "{gut:?}");
    }
    // a line without an entry, and a version that was not found: no line
    assert_eq!(zeile(&l, Some((25, 0, 0))), None);
    assert_eq!(zeile(&l, Some((20, 1, 0))), None);
    assert_eq!(zeile(&l, None), None);
    // a broken list: the warning, whatever the version
    for f in [None, Some((22, 22, 1)), Some((26, 15, 0))] {
        assert_eq!(
            zeile(&ListenLage::Kaputt, f).as_deref(),
            Some(
                "werkbank: Warnung: Mindestfassungen von Node nicht lesbar, Node von pi nicht geprueft"
            ),
            "{f:?}"
        );
    }
    // a missing list: no line
    assert_eq!(zeile(&ListenLage::Fehlt, Some((22, 22, 1))), None);
}

const KOPF: &str = "#ifndef SRC_NODE_VERSION_H_\n#define NODE_MAJOR_VERSION 22\n#define NODE_MINOR_VERSION 22\n#define NODE_PATCH_VERSION 1\n\n#define NODE_VERSION_IS_LTS 1\n#define NODE_VERSION_IS_RELEASE 1\n";

#[test]
fn the_header_gives_the_version_only_as_a_release() {
    assert_eq!(kopf_fassung(KOPF.as_bytes()), Some((22, 22, 1)));
    let vorab = KOPF.replace("IS_RELEASE 1", "IS_RELEASE 0");
    assert_eq!(kopf_fassung(vorab.as_bytes()), None);
    let ohne = KOPF.replace("#define NODE_VERSION_IS_RELEASE 1\n", "");
    assert_eq!(kopf_fassung(ohne.as_bytes()), None);
    for (alt, neu) in [
        ("PATCH_VERSION 1", "PATCH_VERSION 01"),
        ("PATCH_VERSION 1", "PATCH_VERSION 1 "),
        ("PATCH_VERSION 1", "PATCH_VERSION x"),
        ("#define NODE_MINOR_VERSION 22\n", ""),
        ("MAJOR_VERSION 22\n", "MAJOR_VERSION 22\r\n"),
    ] {
        let k = KOPF.replace(alt, neu);
        assert_eq!(kopf_fassung(k.as_bytes()), None, "{neu:?}");
    }
    // only a line of exactly the form counts: an earlier line without digits, or with other signs, is passed over
    let davor = KOPF.replace(
        "#define NODE_MAJOR_VERSION 22\n",
        "#define NODE_MAJOR_VERSION \n#define NODE_MAJOR_VERSION x\n#define NODE_MAJOR_VERSION 22\n",
    );
    assert_eq!(kopf_fassung(davor.as_bytes()), Some((22, 22, 1)));
    // the first line of a name counts
    let zwei = KOPF.replace(
        "#define NODE_PATCH_VERSION 1\n",
        "#define NODE_PATCH_VERSION 1\n#define NODE_PATCH_VERSION 9\n",
    );
    assert_eq!(kopf_fassung(zwei.as_bytes()), Some((22, 22, 1)));
}

#[test]
fn the_version_folder_of_nvm_and_mise_gives_the_version() {
    assert_eq!(
        ordner_fassung("/home/p/.nvm/versions/node/v22.22.1/bin/node"),
        Some((22, 22, 1))
    );
    assert_eq!(
        ordner_fassung("/home/p/.local/share/mise/installs/node/26.9.0/bin/node"),
        Some((26, 9, 0))
    );
    for ohne in [
        "/home/p/.nvm/versions/node/v27.0.0-rc.1/bin/node",
        "/home/p/.nvm/versions/node/22.22.1/bin/node",
        "/home/p/.local/share/mise/installs/node/v26.9.0/bin/node",
        "/usr/bin/node",
        "/usr/local/bin/node",
        "/opt/node/v22.22.1/bin/node",
        "/home/p/.nvm/versions/node/v22.22.1/bin/nodejs",
    ] {
        assert_eq!(ordner_fassung(ohne), None, "{ohne}");
    }
}

const STATUS: &str = "Package: nodejs-doc\nStatus: install ok installed\nVersion: 20.1.0\n\nPackage: nodejs\nStatus: install ok installed\nPriority: optional\nVersion: 1:22.22.1+dfsg-1ubuntu2\nDescription: evented I/O\n more text\n\nPackage: zlib1g\nStatus: install ok installed\nVersion: 1:1.3\n";

#[test]
fn the_status_of_dpkg_gives_the_version_of_the_installed_package_nodejs() {
    assert_eq!(dpkg_fassung(STATUS.as_bytes()), Some((22, 22, 1)));
    let ohne_epoche = STATUS.replace("1:22.22.1+dfsg", "22.22.1~dfsg");
    assert_eq!(dpkg_fassung(ohne_epoche.as_bytes()), Some((22, 22, 1)));
    let genau = STATUS.replace("1:22.22.1+dfsg-1ubuntu2", "24.24.0");
    assert_eq!(dpkg_fassung(genau.as_bytes()), Some((24, 24, 0)));
    // only an installed package counts, and only `nodejs`
    let entfernt = STATUS.replace(
        "Package: nodejs\nStatus: install ok installed",
        "Package: nodejs\nStatus: deinstall ok config-files",
    );
    assert_eq!(dpkg_fassung(entfernt.as_bytes()), None);
    let ohne = STATUS.replace("Package: nodejs\n", "Package: nodejs-dev\n");
    assert_eq!(dpkg_fassung(ohne.as_bytes()), None);
    let kaputt = STATUS.replace("1:22.22.1+dfsg", "1:22.22+dfsg");
    assert_eq!(dpkg_fassung(kaputt.as_bytes()), None);
    assert_eq!(dpkg_fassung(b""), None);
}

#[cfg(unix)]
mod dateien {
    use std::os::unix::fs::{MetadataExt, PermissionsExt};
    use std::path::{Path, PathBuf};

    use super::super::*;
    use crate::testhilfe::Ordner;

    /// Makes the folder `p` with mode 0755 for it and every folder above it below the temporary folder of the test
    /// (`lauf-nm-*`), never above it: the check of the owners reads exactly these folders.
    fn ordner(p: &Path) {
        std::fs::create_dir_all(p).expect("folder");
        for a in p.ancestors() {
            let welt = a
                .file_name()
                .and_then(|n| n.to_str())
                .is_some_and(|n| n.starts_with("lauf-nm-"));
            std::fs::set_permissions(a, std::fs::Permissions::from_mode(0o755)).expect("mode");
            if welt {
                return;
            }
        }
        panic!("folder outside the world of the test: {}", p.display());
    }

    fn datei(p: &Path, text: &[u8], modus: u32) {
        ordner(p.parent().expect("parent"));
        std::fs::write(p, text).expect("file");
        std::fs::set_permissions(p, std::fs::Permissions::from_mode(modus)).expect("mode");
    }

    /// A test world: the list of the package, the status file without `nodejs`, places below the folder, the owner the own
    /// user (a test cannot make files of root) and the check of the owners ending at the folder.
    struct Welt {
        o: Ordner,
        orte: Orte,
    }

    impl Welt {
        fn neu(name: &str) -> Welt {
            let o = Ordner::neu(name);
            std::fs::set_permissions(&o.0, std::fs::Permissions::from_mode(0o755)).expect("mode");
            let eigner = std::fs::metadata(&o.0).expect("folder").uid();
            let orte = Orte {
                liste: o.0.join("share/node-mindest.txt"),
                status: o.0.join("dpkg/status"),
                apt_node: o.0.join("usr/bin/node"),
                wurzel: o.0.clone(),
                eigner,
                status_max: STATUS_MAX,
            };
            datei(&orte.liste, super::LISTE_PAKET.as_bytes(), 0o644);
            datei(
                &orte.status,
                b"Package: zlib1g\nStatus: install ok installed\nVersion: 1:1.3\n",
                0o644,
            );
            Welt { o, orte }
        }

        /// An executable `node` in `ordner` below the world; gives the folder.
        fn node(&self, ordner: &str) -> PathBuf {
            let d = self.o.0.join(ordner);
            datei(&d.join("node"), b"#!/bin/sh\nexit 99\n", 0o755);
            d
        }

        fn hinweis(&self, harness: &str, path: &str) -> Option<String> {
            hinweis(harness, path, &self.orte)
        }
    }

    fn text(p: &Path) -> &str {
        p.to_str().expect("path in UTF-8")
    }

    /// OPEN 58 of contract `paket`: the Node of pi below the minimum version of its line gives the warning of `postinst`.
    /// Counter-check: without the step (no line from `hinweis`) this case is red.
    #[test]
    fn pi_with_a_node_below_the_minimum_gets_the_warning_line() {
        let w = Welt::neu("nm-unter");
        let bin = w.node(".nvm/versions/node/v22.22.1/bin");
        let path = format!("/nicht/da:{}:/usr/bin:/bin", text(&bin));
        assert_eq!(w.hinweis("pi", &path).as_deref(), Some(super::UNTER_22));
        // only pi: copilot and opencode run on other runtimes (contract `paket`, PG-2)
        for h in ["copilot", "opencode", "claude", ""] {
            assert_eq!(w.hinweis(h, &path), None, "{h}");
        }
    }

    #[test]
    fn a_node_at_or_above_the_minimum_or_of_an_unknown_line_gives_no_line() {
        for (stelle, soll) in [
            (".nvm/versions/node/v22.24.0/bin", None),
            (".nvm/versions/node/v24.30.1/bin", None),
            (".nvm/versions/node/v25.1.0/bin", None),
            (
                "mise/installs/node/26.9.0/bin",
                Some(
                    "werkbank: Warnung: Node 26.9.0 von pi liegt unter der Mindestfassung 26.15.0 der Linie 26; bitte Node aktualisieren",
                ),
            ),
            ("opt/node/bin", None),
        ] {
            let w = Welt::neu("nm-gut");
            let bin = w.node(stelle);
            assert_eq!(w.hinweis("pi", text(&bin)).as_deref(), soll, "{stelle}");
        }
    }

    /// The first executable `node` along the path counts, as `env node` finds it; a relative entry and a file without the
    /// execute bit are skipped; without a Node there is no line and the list is not read.
    #[test]
    fn the_first_executable_node_along_the_path_counts() {
        let w = Welt::neu("nm-path");
        let neu = w.node(".nvm/versions/node/v22.24.0/bin");
        let alt = w.node(".nvm/versions/node/v22.22.1/bin");
        let nicht = w.o.0.join("nicht-ausfuehrbar");
        datei(&nicht.join("node"), b"x", 0o644);
        let path = format!("{}:{}:{}", text(&nicht), text(&alt), text(&neu));
        assert_eq!(w.hinweis("pi", &path).as_deref(), Some(super::UNTER_22));
        let path = format!("{}:{}", text(&neu), text(&alt));
        assert_eq!(w.hinweis("pi", &path), None);
        std::fs::remove_file(&w.orte.liste).expect("list");
        datei(&w.orte.liste, b"kaputt\n", 0o644);
        assert_eq!(w.hinweis("pi", text(&nicht)), None);
        assert_eq!(w.hinweis("pi", ""), None);
        assert_eq!(w.hinweis("pi", "relativ/bin"), None);
    }

    /// The real path of the Node counts: a link `node` into a version folder gives the version of the folder.
    #[test]
    fn a_link_to_the_node_counts_with_its_real_path() {
        let w = Welt::neu("nm-verweis");
        let echt = w.node(".nvm/versions/node/v22.22.1/bin");
        let lokal = w.o.0.join("lokal/bin");
        ordner(&lokal);
        std::os::unix::fs::symlink(echt.join("node"), lokal.join("node")).expect("link");
        assert_eq!(
            w.hinweis("pi", text(&lokal)).as_deref(),
            Some(super::UNTER_22)
        );
    }

    #[test]
    fn a_missing_list_gives_no_line_and_a_broken_one_the_warning() {
        let w = Welt::neu("nm-liste");
        let bin = w.node(".nvm/versions/node/v22.24.0/bin");
        std::fs::remove_file(&w.orte.liste).expect("list");
        assert_eq!(w.hinweis("pi", text(&bin)), None);
        for kaputt in [&b"22 22.24.0\r\n"[..], b"22 24.24.0\n", b"\x00"] {
            datei(&w.orte.liste, kaputt, 0o644);
            assert_eq!(
                w.hinweis("pi", text(&bin)).as_deref(),
                Some(NICHT_LESBAR),
                "{kaputt:?}"
            );
            std::fs::remove_file(&w.orte.liste).expect("list");
        }
        // exactly at the limit the list is read
        let alt = w.node(".nvm/versions/node/v22.22.1/bin");
        let mut genau = super::LISTE_PAKET.as_bytes().to_vec();
        genau.resize(usize::try_from(DATEI_MAX).expect("limit"), b'\n');
        datei(&w.orte.liste, &genau, 0o644);
        assert_eq!(
            w.hinweis("pi", text(&alt)).as_deref(),
            Some(super::UNTER_22)
        );
        std::fs::remove_file(&w.orte.liste).expect("list");
        // too large, a folder, and a FIFO (opened without blocking): broken, and the start does not hang
        let mut gross = super::LISTE_PAKET.as_bytes().to_vec();
        gross.resize(usize::try_from(DATEI_MAX).expect("limit") + 1, b'\n');
        datei(&w.orte.liste, &gross, 0o644);
        assert_eq!(w.hinweis("pi", text(&bin)).as_deref(), Some(NICHT_LESBAR));
        std::fs::remove_file(&w.orte.liste).expect("list");
        std::fs::create_dir(&w.orte.liste).expect("folder");
        assert_eq!(w.hinweis("pi", text(&bin)).as_deref(), Some(NICHT_LESBAR));
        std::fs::remove_dir(&w.orte.liste).expect("folder");
        let rc = std::process::Command::new("mkfifo")
            .arg(&w.orte.liste)
            .status()
            .expect("mkfifo");
        assert!(rc.success());
        assert_eq!(w.hinweis("pi", text(&bin)).as_deref(), Some(NICHT_LESBAR));
    }

    /// Source 1 comes before the folder: the header of the prefix gives the version when it and every folder above it are
    /// safe and it is no link; otherwise the folder counts.
    #[test]
    fn the_header_of_the_prefix_comes_before_the_folder_when_it_is_safe() {
        let kopf_22 = super::KOPF.as_bytes();
        let ordner_neu = ".nvm/versions/node/v22.24.0";
        // the safe header wins over the folder
        let w = Welt::neu("nm-kopf");
        let bin = w.node(&format!("{ordner_neu}/bin"));
        let kopf = w.o.0.join(ordner_neu).join("include/node/node_version.h");
        datei(&kopf, kopf_22, 0o644);
        assert_eq!(
            w.hinweis("pi", text(&bin)).as_deref(),
            Some(super::UNTER_22)
        );
        // a header that the group may write: the folder counts (22.24.0, no line)
        std::fs::set_permissions(&kopf, std::fs::Permissions::from_mode(0o664)).expect("mode");
        assert_eq!(w.hinweis("pi", text(&bin)), None);
        std::fs::set_permissions(&kopf, std::fs::Permissions::from_mode(0o644)).expect("mode");
        // a folder above it that others may write
        let include = w.o.0.join(ordner_neu).join("include");
        std::fs::set_permissions(&include, std::fs::Permissions::from_mode(0o757)).expect("mode");
        assert_eq!(w.hinweis("pi", text(&bin)), None);
        std::fs::set_permissions(&include, std::fs::Permissions::from_mode(0o755)).expect("mode");
        assert_eq!(
            w.hinweis("pi", text(&bin)).as_deref(),
            Some(super::UNTER_22)
        );
        // another owner than the one of the places (in the program root)
        let fremd = Orte {
            eigner: w.orte.eigner + 1,
            ..w.orte.clone()
        };
        assert_eq!(hinweis("pi", text(&bin), &fremd), None);
        // a header over a link: the folder counts
        std::fs::remove_file(&kopf).expect("header");
        let woanders = w.o.0.join("woanders/node_version.h");
        datei(&woanders, kopf_22, 0o644);
        std::os::unix::fs::symlink(&woanders, &kopf).expect("link");
        assert_eq!(w.hinweis("pi", text(&bin)), None);
        // a header too large, and a pre-release: the folder counts
        std::fs::remove_file(&kopf).expect("link");
        let mut gross = kopf_22.to_vec();
        gross.resize(usize::try_from(DATEI_MAX).expect("limit") + 1, b'\n');
        datei(&kopf, &gross, 0o644);
        assert_eq!(w.hinweis("pi", text(&bin)), None);
        datei(
            &kopf,
            super::KOPF
                .replace("IS_RELEASE 1", "IS_RELEASE 0")
                .as_bytes(),
            0o644,
        );
        assert_eq!(w.hinweis("pi", text(&bin)), None);
    }

    /// Source 3 counts only for the Node of the package: the version of `nodejs` in the status file of dpkg.
    #[test]
    fn the_status_of_dpkg_counts_only_for_the_node_of_the_package() {
        let w = Welt::neu("nm-dpkg");
        datei(&w.orte.status, super::STATUS.as_bytes(), 0o644);
        let apt = w.node("usr/bin");
        assert_eq!(
            w.hinweis("pi", text(&apt)).as_deref(),
            Some(super::UNTER_22)
        );
        let andere = w.node("usr/local/bin");
        assert_eq!(w.hinweis("pi", text(&andere)), None);
        // no package nodejs, or no status file: no version, no line
        datei(
            &w.orte.status,
            b"Package: zlib1g\nStatus: install ok installed\nVersion: 1:1.3\n",
            0o644,
        );
        assert_eq!(w.hinweis("pi", text(&apt)), None);
        std::fs::remove_file(&w.orte.status).expect("status");
        assert_eq!(w.hinweis("pi", text(&apt)), None);
    }

    /// The limit of the status file ([`Orte::status_max`], in the program [`STATUS_MAX`]): a file of exactly
    /// the limit is read and gives the version; one byte more gives no version and so no line, as without the file.
    /// Counter-check: with another limit than the one of the places (one byte more or less) this case is red.
    #[test]
    fn the_status_file_is_read_up_to_its_limit_and_not_beyond() {
        let mut w = Welt::neu("nm-dpkg-grenze");
        let apt = w.node("usr/bin");
        let mut status = super::STATUS.as_bytes().to_vec();
        let grenze = status.len() + 100;
        status.resize(grenze, b'\n');
        datei(&w.orte.status, &status, 0o644);
        w.orte.status_max = u64::try_from(grenze).expect("limit");
        assert_eq!(
            w.hinweis("pi", text(&apt)).as_deref(),
            Some(super::UNTER_22)
        );
        status.push(b'\n');
        datei(&w.orte.status, &status, 0o644);
        assert_eq!(w.hinweis("pi", text(&apt)), None);
        // the same file under a limit one byte larger is read again
        w.orte.status_max += 1;
        assert_eq!(
            w.hinweis("pi", text(&apt)).as_deref(),
            Some(super::UNTER_22)
        );
    }

    /// The places of the program: the fixed file of the package, the status file of dpkg, `/usr/bin/node`, `/` and root.
    #[test]
    fn the_program_reads_the_fixed_places() {
        let o = Orte::dieses_baus();
        if cfg!(feature = "pruefbau") {
            assert_eq!(
                o.liste.file_name().and_then(|n| n.to_str()),
                Some("node-mindest.txt")
            );
        } else {
            assert_eq!(o.liste, Path::new("/usr/share/werkbank/node-mindest.txt"));
        }
        assert_eq!(o.status, Path::new("/var/lib/dpkg/status"));
        assert_eq!(o.apt_node, Path::new("/usr/bin/node"));
        assert_eq!(o.wurzel, Path::new("/"));
        assert_eq!(o.eigner, 0);
        // 64 MiB
        assert_eq!(o.status_max, 1 << 26);
    }
}
