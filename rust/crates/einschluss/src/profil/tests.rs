//! Tests of the profile builder: the exact argument list, every refusal of the form, the deny lists and the overlaps,
//! and the check of the finished text (with a list that lacks one protection at a time).

use std::path::PathBuf;

use super::*;
use crate::beschreibung::{
    DATEN_JE_BESCHREIBUNG, KONFIG_MASKEN, OPENCODE_INHALT, OPENCODE_PROGRAMMORDNER,
    PI_EINSTELLUNGEN_ZIEL, PI_PROGRAMMORDNER, PI_SCHLUESSEL_ZIEL, System, Umgebung, Zustand,
};

#[cfg(target_os = "linux")]
#[path = "../../tests/gemeinsam/userns.rs"]
mod userns;

fn muster() -> Beschreibung {
    Beschreibung {
        harness: "claude".to_owned(),
        arbeitsordner: PathBuf::from("/srv/arbeit/p"),
        programmordner: vec![
            PathBuf::from("/home/u/.local/bin"),
            PathBuf::from("/home/u/.local/share/claude"),
        ],
        zustand: Zustand {
            host: PathBuf::from("/var/tmp/z/s-1"),
            name: ".claude".to_owned(),
            fortsetzen: false,
            gespraech: None,
        },
        heim: PathBuf::from("/home/u"),
        such_socket: PathBuf::from("/var/tmp/k/s-1/such.sock"),
        modell_socket: Some(PathBuf::from("/var/tmp/k/s-1/modell.sock")),
        anfordern_socket: None,
        gate_socket: None,
        mcp_socket: None,
        lokal_weiter: None,
        dateien: Vec::new(),
        daten: Vec::new(),
        cloud: None,
        paket: None,
        umgebung: Umgebung {
            home: "/home/u".to_owned(),
            path: "/home/u/.local/bin:/usr/bin".to_owned(),
            term: "xterm-256color".to_owned(),
            lang: "C.UTF-8".to_owned(),
            tmpdir: "/tmp".to_owned(),
        },
        geschuetzt: vec![
            PathBuf::from("/srv/vault"),
            PathBuf::from("/var/lib/wb/protokoll"),
            PathBuf::from("/var/lib/wb/start"),
        ],
        argv: vec![
            "/home/u/.local/bin/claude".to_owned(),
            "--model".to_owned(),
            "m".to_owned(),
        ],
        marke_vorlader: None,
        git: None,
        system: System::usr_merge(1000),
        zelle_verboten: Vec::new(),
    }
}

fn bauen(b: &Beschreibung) -> Result<Profil, Fehler> {
    Profil::bauen(b)
}

/// The whole list as words (no argument holds a space).
fn erwartet_kopf() -> Vec<String> {
    let text = "\
        --unshare-user --disable-userns --unshare-pid --unshare-net --unshare-ipc --unshare-uts \
        --unshare-cgroup --die-with-parent --cap-drop ALL --clearenv --hostname wb-einschluss --ro-bind /usr \
        /usr --symlink usr/bin /bin --symlink usr/bin /sbin --symlink usr/lib /lib --symlink usr/lib /lib64 \
        --ro-bind /etc/passwd /etc/passwd --ro-bind /etc/group /etc/group --ro-bind /etc/nsswitch.conf \
        /etc/nsswitch.conf --ro-bind /etc/ld.so.cache /etc/ld.so.cache --ro-bind /etc/localtime \
        /etc/localtime --proc /proc --dev /dev --size 268435456 --perms 0700 --tmpfs /tmp --size 16777216 \
        --perms 0700 --tmpfs /run --perms 0700 --dir /run/user --perms 0700 --dir /run/user/1000 --size \
        16777216 --perms 0700 --tmpfs /home/u --size 67108864 --perms 0700 --tmpfs /home/u/.local --size 67108864 \
        --perms 0700 --tmpfs /home/u/.local/share --ro-bind /home/u/.local/bin /home/u/.local/bin --ro-bind \
        /home/u/.local/share/claude /home/u/.local/share/claude --bind /var/tmp/z/s-1 /home/u/.claude --bind \
        /srv/arbeit/p /srv/arbeit/p --ro-bind /var/tmp/k/s-1/such.sock /run/brain/such.sock --ro-bind \
        /var/tmp/k/s-1/modell.sock /run/brain/modell.sock --remount-ro /dev --remount-ro /run --remount-ro / \
        --setenv HOME /home/u --setenv PATH \
        /home/u/.local/bin:/usr/bin --setenv TERM xterm-256color --setenv LANG C.UTF-8 --setenv TMPDIR /tmp \
        --chdir /srv/arbeit/p -- /home/u/.local/bin/claude --model m
        ";
    text.split_whitespace().map(str::to_owned).collect()
}

#[test]
fn the_argument_list_is_exactly_this() {
    let profil = bauen(&muster()).expect("the sample is valid");
    assert_eq!(profil.argumente(), erwartet_kopf());
    assert_eq!(profil.bwrap(), Path::new("/usr/bin/bwrap"));
}

/// The socket of the worker request stands read-only at its fixed guest path, right after the model socket; without it
/// the list has no such mount (the sample has none).
#[test]
fn the_socket_of_the_worker_request_stands_at_its_guest_path() {
    let mut b = muster();
    assert!(
        !bauen(&b)
            .expect("valid")
            .argumente()
            .iter()
            .any(|a| a == GAST_ANFORDERN_SOCKET)
    );
    b.anfordern_socket = Some(PathBuf::from("/var/tmp/k/s-1/anfordern.sock"));
    let args = bauen(&b).expect("valid").argumente();
    let i = args
        .iter()
        .position(|a| a == GAST_ANFORDERN_SOCKET)
        .expect("mounted");
    assert_eq!(
        args[i - 2..=i],
        [
            "--ro-bind",
            "/var/tmp/k/s-1/anfordern.sock",
            GAST_ANFORDERN_SOCKET
        ]
    );
    assert_eq!(args[i - 3], GAST_MODELL_SOCKET);
    assert_eq!(
        abgelehnt(|b| b.anfordern_socket = Some("a.sock".into())),
        Fehler::BeschreibungUngueltig("anfordern_socket")
    );
    assert_eq!(
        abgelehnt(|b| b.anfordern_socket = Some("/srv/arbeit/p/a.sock".into())),
        Fehler::Ueberlappt("socket lies inside a mounted folder")
    );
    assert_eq!(
        abgelehnt(|b| b.anfordern_socket = Some("/var/tmp/90-secrets/a.sock".into())),
        Fehler::Verboten("path with a secret segment")
    );
    for gleich in [
        |b: &mut Beschreibung| b.anfordern_socket = Some(b.such_socket.clone()),
        |b: &mut Beschreibung| b.anfordern_socket.clone_from(&b.modell_socket),
    ] {
        assert_eq!(
            abgelehnt(gleich),
            Fehler::Ueberlappt("both sockets are the same file")
        );
    }
}

/// Contract 1, "Meldekanal des Gate", point 2: the socket of the report channel of the gate stands read-only at its fixed
/// guest path only with the field, right after the socket of the worker request and before the read-only end
/// (`--remount-ro /run`); its source is checked like that of the worker request. Without the field the list is the one
/// without the channel.
#[test]
fn the_socket_of_the_gate_stands_at_its_guest_path_only_with_the_field() {
    let mut b = muster();
    assert_eq!(bauen(&b).expect("valid").argumente(), erwartet_kopf());
    b.gate_socket = Some(PathBuf::from("/var/tmp/d/s-1/gate.sock"));
    let args = bauen(&b).expect("valid").argumente();
    let bindung = ["--ro-bind", "/var/tmp/d/s-1/gate.sock", GAST_GATE_SOCKET];
    let i = args
        .iter()
        .position(|a| a == GAST_GATE_SOCKET)
        .expect("mounted");
    assert_eq!(args[i - 2..=i], bindung);
    assert_eq!(
        args[i - 3],
        GAST_MODELL_SOCKET,
        "without the worker request"
    );
    // the whole list is the one without the field plus exactly this bind, before the read-only end of /run
    let mut ohne = args.clone();
    ohne.drain(i - 2..=i);
    assert_eq!(ohne, erwartet_kopf());
    let ende = args
        .windows(2)
        .position(|w| w == ["--remount-ro", "/run"])
        .expect("read-only end");
    assert!(i < ende);
    b.anfordern_socket = Some(PathBuf::from("/var/tmp/k/s-1/anfordern.sock"));
    let args = bauen(&b).expect("valid").argumente();
    let i = args
        .iter()
        .position(|a| a == GAST_GATE_SOCKET)
        .expect("mounted");
    assert_eq!(args[i - 2..=i], bindung);
    assert_eq!(args[i - 3], GAST_ANFORDERN_SOCKET);
    // the same profile for every harness: the bind follows the field, not the harness
    for harness in ["pi", "opencode", "copilot"] {
        let mut h = muster();
        h.harness = harness.to_owned();
        h.gate_socket = Some(PathBuf::from("/var/tmp/d/s-1/gate.sock"));
        let ohne_feld = {
            let mut o = h.clone();
            o.gate_socket = None;
            Profil::bauen(&o).map(|p| p.argumente())
        };
        let mit = Profil::bauen(&h).map(|p| p.argumente());
        if let (Ok(ohne_feld), Ok(mit)) = (ohne_feld, mit) {
            let j = mit
                .iter()
                .position(|a| a == GAST_GATE_SOCKET)
                .expect("mounted");
            assert_eq!(mit[j - 2..=j], bindung, "{harness}");
            assert_eq!(mit.len(), ohne_feld.len() + 3, "{harness}");
        }
    }
    assert_eq!(
        abgelehnt(|b| b.gate_socket = Some("gate.sock".into())),
        Fehler::BeschreibungUngueltig("gate_socket")
    );
    assert_eq!(
        abgelehnt(|b| b.gate_socket = Some("/var/tmp/d/../gate.sock".into())),
        Fehler::BeschreibungUngueltig("gate_socket")
    );
    assert_eq!(
        abgelehnt(|b| b.gate_socket = Some("/srv/arbeit/p/gate.sock".into())),
        Fehler::Ueberlappt("socket lies inside a mounted folder")
    );
    assert_eq!(
        abgelehnt(|b| b.gate_socket = Some("/var/tmp/90-secrets/gate.sock".into())),
        Fehler::Verboten("path with a secret segment")
    );
    assert_eq!(
        abgelehnt(|b| b.gate_socket = Some("/home/u/.gnome2/keyrings/g.sock".into())),
        Fehler::Verboten("path in or over a login store of the account")
    );
    for gleich in [
        |b: &mut Beschreibung| b.gate_socket = Some(b.such_socket.clone()),
        |b: &mut Beschreibung| b.gate_socket.clone_from(&b.modell_socket),
        |b: &mut Beschreibung| {
            b.anfordern_socket = Some(PathBuf::from("/var/tmp/k/s-1/a.sock"));
            b.gate_socket.clone_from(&b.anfordern_socket);
        },
    ] {
        assert_eq!(
            abgelehnt(gleich),
            Fehler::Ueberlappt("both sockets are the same file")
        );
    }
}

#[test]
fn without_the_model_socket_the_list_has_no_model_mount() {
    let mut b = muster();
    b.modell_socket = None;
    let args = bauen(&b).expect("valid").argumente();
    assert!(args.iter().any(|a| a == GAST_SUCH_SOCKET));
    assert!(!args.iter().any(|a| a == GAST_MODELL_SOCKET));
}

#[test]
fn the_profile_never_names_the_root_or_a_protected_folder() {
    let args = bauen(&muster()).expect("valid").argumente();
    for (i, a) in args.iter().enumerate() {
        if a == "--ro-bind" || a == "--bind" {
            assert_ne!(args[i + 1], "/", "mount of the root");
            assert_ne!(args[i + 2], "/", "mount of the root");
        }
    }
    for schutz in muster().geschuetzt {
        let s = schutz.to_string_lossy();
        assert!(!args.iter().any(|a| a.contains(s.as_ref())), "{s}");
    }
    for verboten in VERBOTEN {
        assert!(!args.iter().any(|a| a == verboten), "{verboten}");
    }
}

#[test]
fn the_home_is_empty_before_any_mount_below_it() {
    let args = bauen(&muster()).expect("valid").argumente();
    let heim = args
        .windows(2)
        .position(|w| w[0] == "--tmpfs" && w[1] == "/home/u")
        .expect("home tmpfs");
    for (i, a) in args.iter().enumerate() {
        if (a == "--bind" || a == "--ro-bind") && args[i + 2].starts_with("/home/u/") {
            assert!(i > heim, "{a} {} before the home tmpfs", args[i + 2]);
        }
    }
}

#[test]
fn the_command_has_an_empty_environment_and_the_fixed_path() {
    let profil = bauen(&muster()).expect("valid");
    let befehl = profil.befehl();
    assert_eq!(befehl.get_program(), "/usr/bin/bwrap");
    assert_eq!(
        befehl.get_envs().count(),
        0,
        "env_clear leaves no variable set"
    );
    let args: Vec<String> = befehl
        .get_args()
        .map(|a| a.to_string_lossy().into_owned())
        .collect();
    assert_eq!(args, profil.argumente_gebunden());
    let anders = profil.clone().mit_bwrap(PathBuf::from("/opt/x/bwrap"));
    assert_eq!(anders.bwrap(), Path::new("/opt/x/bwrap"));
    assert_eq!(anders.befehl().get_program(), "/opt/x/bwrap");
    assert_eq!(profil.beschreibung(), &muster());
}

#[test]
fn argv_can_be_replaced_for_the_test_run() {
    let profil = bauen(&muster()).expect("valid");
    let probe = profil.argumente_mit(&["/usr/bin/true".to_owned()]);
    assert_eq!(&probe[probe.len() - 2..], ["--", "/usr/bin/true"]);
    assert_eq!(probe[..probe.len() - 2], profil.kopf[..]);
}

fn abgelehnt(aendern: impl FnOnce(&mut Beschreibung)) -> Fehler {
    let mut b = muster();
    aendern(&mut b);
    bauen(&b).expect_err("must be refused")
}

#[test]
fn a_malformed_description_is_refused_with_the_field() {
    let ungueltig = |name: &'static str| Fehler::BeschreibungUngueltig(name);
    assert_eq!(
        abgelehnt(|b| b.harness = "Claude".into()),
        ungueltig("harness")
    );
    assert_eq!(
        abgelehnt(|b| b.harness = String::new()),
        ungueltig("harness")
    );
    assert_eq!(
        abgelehnt(|b| b.harness = "a".repeat(65)),
        ungueltig("harness")
    );
    assert_eq!(abgelehnt(|b| b.harness = "-x".into()), ungueltig("harness"));
    assert_eq!(abgelehnt(|b| b.argv.clear()), ungueltig("argv"));
    assert_eq!(abgelehnt(|b| b.argv[0] = String::new()), ungueltig("argv"));
    assert_eq!(abgelehnt(|b| b.argv.push("a\0b".into())), ungueltig("argv"));
    assert_eq!(
        abgelehnt(|b| b.arbeitsordner = "relativ".into()),
        ungueltig("arbeitsordner")
    );
    assert_eq!(
        abgelehnt(|b| b.arbeitsordner = "/srv/../x".into()),
        ungueltig("arbeitsordner")
    );
    assert_eq!(
        abgelehnt(|b| b.zustand.host = "/a/".into()),
        ungueltig("zustand.host")
    );
    assert_eq!(abgelehnt(|b| b.heim = "/home//u".into()), ungueltig("heim"));
    assert_eq!(
        abgelehnt(|b| b.such_socket = "such.sock".into()),
        ungueltig("such_socket")
    );
    assert_eq!(
        abgelehnt(|b| b.modell_socket = Some("m".into())),
        ungueltig("modell_socket")
    );
    assert_eq!(
        abgelehnt(|b| b.programmordner.push("x".into())),
        ungueltig("programmordner")
    );
    assert_eq!(
        abgelehnt(|b| b.geschuetzt.push("/x/".into())),
        ungueltig("geschuetzt")
    );
    for name in ["", ".", "..", "a/b", "a\nb"] {
        assert_eq!(
            abgelehnt(|b| b.zustand.name = name.into()),
            ungueltig("zustand.name"),
            "{name:?}"
        );
    }
    assert_eq!(
        abgelehnt(|b| b.zustand.name = "a".repeat(256)),
        ungueltig("zustand.name")
    );
    assert_eq!(
        abgelehnt(|b| b.umgebung.home = "/home/v".into()),
        ungueltig("umgebung.home")
    );
    assert_eq!(
        abgelehnt(|b| b.umgebung.path = String::new()),
        ungueltig("umgebung")
    );
    assert_eq!(
        abgelehnt(|b| b.umgebung.term = String::new()),
        ungueltig("umgebung")
    );
    assert_eq!(
        abgelehnt(|b| b.umgebung.lang = "a\nb".into()),
        ungueltig("umgebung")
    );
    assert_eq!(
        abgelehnt(|b| b.umgebung.tmpdir = "tmp".into()),
        ungueltig("umgebung.tmpdir")
    );
    assert_eq!(
        abgelehnt(|b| b.system.symlinks.push(("a".into(), "rel".into()))),
        ungueltig("system")
    );
    assert_eq!(
        abgelehnt(|b| b.system.ro_binds.push(("a\0".into(), "/b".into()))),
        ungueltig("system")
    );
}

#[test]
fn a_valid_name_of_the_longest_allowed_shape_is_taken() {
    let mut b = muster();
    b.zustand.name = ".zustand".into();
    b.harness = format!("a{}", "b".repeat(63));
    assert!(bauen(&b).is_ok());
    b.harness = "a.b_c-1".into();
    assert!(bauen(&b).is_ok());
    b.zustand.name = "a".repeat(255);
    assert!(bauen(&b).is_ok());
}

#[test]
fn a_working_folder_that_is_a_system_path_or_the_home_is_refused() {
    let verboten = |was| Fehler::Verboten(was);
    for arbeit in [
        "/home/u",
        "/home",
        "/usr/share/x",
        "/etc/x",
        "/tmp",
        "/proc/x",
        "/opt/x",
    ] {
        let f = abgelehnt(|b| b.arbeitsordner = arbeit.into());
        assert_eq!(
            f,
            verboten("working folder is a system path, the home or above it"),
            "{arbeit}"
        );
    }
}

#[test]
fn a_home_in_a_system_path_is_refused() {
    for heim in ["/tmp", "/usr/x", "/run/user/1", "/etc", "/proc/9", "/opt/h"] {
        let f = abgelehnt(|b| {
            b.heim = heim.into();
            b.umgebung.home = heim.into();
            b.programmordner.clear();
        });
        assert_eq!(f, Fehler::Verboten("home is a system path"), "{heim}");
    }
}

#[test]
fn a_secret_segment_in_any_mount_is_refused() {
    let geheim = Fehler::Verboten("path with a secret segment");
    assert_eq!(
        abgelehnt(|b| b.arbeitsordner = "/srv/.ssh/p".into()),
        geheim
    );
    assert_eq!(
        abgelehnt(|b| b.programmordner.push("/srv/.config/bin".into())),
        geheim
    );
    assert_eq!(
        abgelehnt(|b| b.zustand.host = "/var/tmp/.aws/z".into()),
        geheim
    );
    assert_eq!(
        abgelehnt(|b| b.such_socket = "/var/tmp/.env/s.sock".into()),
        geheim
    );
    assert_eq!(
        abgelehnt(|b| b.modell_socket = Some("/var/tmp/90-secrets/m.sock".into())),
        geheim
    );
    // the state folder place inside: a name that is a secret segment
    assert_eq!(abgelehnt(|b| b.zustand.name = ".ssh".into()), geheim);
}

#[test]
fn a_login_store_of_the_account_in_any_mount_is_refused() {
    let anmeldung = Fehler::Verboten("path in or over a login store of the account");
    assert_eq!(
        abgelehnt(|b| b.arbeitsordner = "/home/u/.mozilla/x".into()),
        anmeldung
    );
    assert_eq!(
        abgelehnt(|b| b.programmordner.push("/home/u/.local/share".into())),
        anmeldung
    );
    assert_eq!(
        abgelehnt(|b| b
            .programmordner
            .push("/home/u/.local/share/keyrings".into())),
        anmeldung
    );
    assert_eq!(
        abgelehnt(|b| b.zustand.host = "/home/u/.password-store".into()),
        anmeldung
    );
    assert_eq!(
        abgelehnt(|b| b.such_socket = "/home/u/.gnome2/keyrings/s.sock".into()),
        anmeldung
    );
    // the state folder of another harness covers its login file
    let f = abgelehnt(|b| {
        b.harness = "pi".into();
        b.zustand.name = ".claude".into();
    });
    assert_eq!(f, anmeldung);
    // the own state folder is fine
    let mut b = muster();
    b.harness = "pi".into();
    b.zustand.name = ".pi".into();
    assert!(bauen(&b).is_ok());
}

#[test]
fn a_mount_that_meets_a_protected_folder_is_refused() {
    let schutz = Fehler::Ueberlappt("mount overlaps a protected folder");
    assert_eq!(abgelehnt(|b| b.arbeitsordner = "/srv/vault".into()), schutz);
    assert_eq!(
        abgelehnt(|b| b.arbeitsordner = "/srv/vault/inner".into()),
        schutz
    );
    assert_eq!(
        abgelehnt(|b| b.arbeitsordner = "/var/lib/wb".into()),
        schutz
    );
    assert_eq!(
        abgelehnt(|b| b.arbeitsordner = "/var/lib/wb/start/x".into()),
        schutz
    );
    assert_eq!(
        abgelehnt(|b| b.programmordner.push("/var/lib/wb".into())),
        schutz
    );
    // the state folder may lie below a protected folder (the conversations below the state folder of the
    // installation), but it is never one and never holds one
    let mut b = muster();
    b.zustand.host = "/var/lib/wb/protokoll/z".into();
    assert!(bauen(&b).is_ok());
    assert_eq!(
        abgelehnt(|b| b.zustand.host = "/var/lib/wb/protokoll".into()),
        schutz
    );
    assert_eq!(abgelehnt(|b| b.zustand.host = "/var/lib/wb".into()), schutz);
    assert_eq!(abgelehnt(|b| b.zustand.host = "/srv".into()), schutz);
    // a sibling that only shares a text prefix is no overlap
    let mut b = muster();
    b.arbeitsordner = "/srv/vault2/p".into();
    assert!(bauen(&b).is_ok());
}

#[test]
fn the_state_folder_and_the_working_folder_stay_apart() {
    let zustand = Fehler::Ueberlappt("state folder overlaps another mount");
    assert_eq!(
        abgelehnt(|b| b.zustand.host = "/srv/arbeit/p/z".into()),
        zustand
    );
    assert_eq!(
        abgelehnt(|b| b.arbeitsordner = "/var/tmp/z/s-1/a".into()),
        zustand
    );
    assert_eq!(
        abgelehnt(|b| b.programmordner.push("/var/tmp/z".into())),
        zustand
    );
    let platz = Fehler::Ueberlappt("state folder place overlaps another mount");
    assert_eq!(
        abgelehnt(|b| b.arbeitsordner = "/home/u/.claude/p".into()),
        platz
    );
    assert_eq!(
        abgelehnt(|b| b.programmordner.push("/home/u/.claude".into())),
        platz
    );
    let mut b = muster();
    b.harness = "pi".into();
    b.zustand.name = ".pi".into();
    b.arbeitsordner = "/home/u/.pi/p".into();
    assert_eq!(bauen(&b).expect_err("refused"), platz);
}

#[test]
fn a_socket_inside_a_mounted_folder_is_refused() {
    let sockel = Fehler::Ueberlappt("socket lies inside a mounted folder");
    assert_eq!(
        abgelehnt(|b| b.such_socket = "/srv/arbeit/p/such.sock".into()),
        sockel
    );
    assert_eq!(
        abgelehnt(|b| b.modell_socket = Some("/home/u/.local/bin/m.sock".into())),
        sockel
    );
    assert_eq!(
        abgelehnt(|b| b.such_socket = "/var/tmp/z/s-1/such.sock".into()),
        sockel
    );
    assert_eq!(
        abgelehnt(|b| b.modell_socket = Some(b.such_socket.clone())),
        Fehler::Ueberlappt("both sockets are the same file")
    );
}

fn kopf(b: &Beschreibung) -> Vec<String> {
    kopf_bauen(b)
}

fn kopf_gut(k: &[String]) -> Result<(), Fehler> {
    kopf_pruefen(k, Path::new("/home/u"), "claude", 1000, &[])
}

#[test]
fn the_check_of_the_text_takes_the_built_list() {
    assert_eq!(kopf_gut(&kopf(&muster())), Ok(()));
}

#[test]
fn the_check_of_the_text_names_each_missing_protection() {
    let gut = kopf(&muster());
    let ohne = |s: &str| -> Vec<String> { gut.iter().filter(|a| *a != s).cloned().collect() };
    for pflicht in PFLICHT {
        assert_eq!(
            kopf_gut(&ohne(pflicht)),
            Err(Fehler::Verboten("profile lacks a required switch")),
            "{pflicht}"
        );
    }
    let mut ohne_alle = gut.clone();
    let i = ohne_alle.iter().position(|a| a == "ALL").expect("ALL");
    ohne_alle[i] = "NET_ADMIN".into();
    assert_eq!(
        kopf_gut(&ohne_alle),
        Err(Fehler::Verboten("profile lacks a required switch"))
    );
}

#[test]
fn the_check_of_the_text_refuses_each_forbidden_switch() {
    let gut = kopf(&muster());
    for verboten in VERBOTEN {
        let mut k = gut.clone();
        k.insert(3, verboten.to_owned());
        assert_eq!(
            kopf_gut(&k),
            Err(Fehler::Verboten("profile carries a forbidden switch")),
            "{verboten}"
        );
    }
}

#[test]
fn the_check_of_the_text_wants_the_private_run_and_home() {
    let gut = kopf(&muster());
    let streiche = |paar: [&str; 2]| -> Vec<String> {
        let mut k = gut.clone();
        let i = k
            .windows(2)
            .position(|w| w[0] == paar[0] && w[1] == paar[1])
            .expect("pair");
        k.drain(i..i + 2);
        k
    };
    assert_eq!(
        kopf_gut(&streiche(["--tmpfs", "/home/u"])),
        Err(Fehler::Verboten("home is not a private tmpfs"))
    );
    let privat = Err(Fehler::Verboten(
        "private /run with an empty /run/user/<uid> missing",
    ));
    assert_eq!(kopf_gut(&streiche(["--tmpfs", "/run"])), privat);
    assert_eq!(kopf_gut(&streiche(["--dir", "/run/user/1000"])), privat);
    // the empty folder of another user does not count
    assert_eq!(
        kopf_pruefen(&gut, Path::new("/home/u"), "claude", 1001, &[]),
        privat
    );
}

#[test]
fn the_check_of_the_text_wants_the_environment_cleared_first() {
    let mut k = kopf(&muster());
    let clear = k.iter().position(|a| a == "--clearenv").expect("clearenv");
    k.remove(clear);
    k.push("--clearenv".into());
    assert_eq!(
        kopf_gut(&k),
        Err(Fehler::Verboten("environment set before it is cleared"))
    );
}

fn mit_einbindung(option: &str, quelle: &str, ziel: &str, an: usize) -> Vec<String> {
    let mut k = kopf(&muster());
    for (i, t) in [option, quelle, ziel].iter().enumerate() {
        k.insert(an + i, (*t).to_owned());
    }
    k
}

#[test]
fn the_check_of_the_text_refuses_a_mount_that_breaks_the_boundary() {
    // the place right before the read-only end: after it no mount may stand at all
    let ende = kopf(&muster())
        .iter()
        .position(|a| a == "--remount-ro")
        .expect("read-only end");
    assert_eq!(
        kopf_gut(&mit_einbindung("--ro-bind", "/", "/", ende)),
        Err(Fehler::Verboten("mount of the root"))
    );
    assert_eq!(
        kopf_gut(&mit_einbindung("--ro-bind", "/", "/x", ende)),
        Err(Fehler::Verboten("mount of the root"))
    );
    assert_eq!(
        kopf_gut(&mit_einbindung("--bind", "/x", "/", ende)),
        Err(Fehler::Verboten("mount of the root"))
    );
    let bruch = Err(Fehler::Verboten("mount breaks the private run or home"));
    assert_eq!(
        kopf_gut(&mit_einbindung("--ro-bind", "/x", "/run/user", ende)),
        bruch
    );
    assert_eq!(
        kopf_gut(&mit_einbindung(
            "--ro-bind",
            "/x",
            "/run/user/1000/bus",
            ende
        )),
        bruch
    );
    assert_eq!(
        kopf_gut(&mit_einbindung("--ro-bind", "/x", "/home", ende)),
        bruch
    );
    assert_eq!(
        kopf_gut(&mit_einbindung("--ro-bind", "/x", "/home/u", ende)),
        bruch
    );
    // a place below the home before its tmpfs
    let davor = mit_einbindung("--ro-bind", "/x", "/home/u/y", 2);
    assert_eq!(
        kopf_gut(&davor),
        Err(Fehler::Verboten("mount in the home before its tmpfs"))
    );
    // a source or a place with a secret or a login store
    let geheim = Err(Fehler::Verboten("secret or login store in a mount"));
    assert_eq!(
        kopf_gut(&mit_einbindung("--ro-bind", "/srv/.ssh", "/x", ende)),
        geheim
    );
    assert_eq!(
        kopf_gut(&mit_einbindung("--ro-bind", "/x", "/srv/.aws", ende)),
        geheim
    );
    assert_eq!(
        kopf_gut(&mit_einbindung("--ro-bind", "/home/u/.mozilla", "/x", ende)),
        geheim
    );
    assert_eq!(
        kopf_gut(&mit_einbindung("--ro-bind", "/x", "/home/u/.gnupg", ende)),
        geheim
    );
}

#[test]
fn a_mount_in_the_home_after_other_tmpfs_but_before_the_home_tmpfs_is_refused() {
    let gut = kopf(&muster());
    let heim = gut
        .windows(2)
        .position(|w| w[0] == "--tmpfs" && w[1] == "/home/u")
        .expect("home tmpfs");
    // directly in front of the options of the home tmpfs (`--size N --perms M --tmpfs`), after `--tmpfs /run`
    let k = mit_einbindung("--ro-bind", "/x", "/home/u/y", heim - 4);
    assert_eq!(
        kopf_gut(&k),
        Err(Fehler::Verboten("mount in the home before its tmpfs"))
    );
    // the same mount after the home tmpfs is fine
    let nach = mit_einbindung("--ro-bind", "/x", "/home/u/y", heim + 2);
    assert_eq!(kopf_gut(&nach), Ok(()));
}

#[test]
fn a_link_is_no_mount_of_a_host_path() {
    // `--symlink usr/bin /bin` has a link text as its first argument, not a host path
    // the place right before the read-only end: after it no mount may stand at all
    let ende = kopf(&muster())
        .iter()
        .position(|a| a == "--remount-ro")
        .expect("read-only end");
    assert_eq!(
        kopf_gut(&mit_einbindung("--symlink", "usr/.ssh", "/bin2", ende)),
        Ok(())
    );
}

#[test]
fn the_form_of_a_name_is_the_form_of_contract_1() {
    for gut in ["a", "0", "a.b", "a_b", "a-b", "claude", "pi"] {
        assert!(kennung(gut), "{gut}");
    }
    for schlecht in ["", "A", "-a", ".a", "_a", "a b", "a/b", "ä"] {
        assert!(!kennung(schlecht), "{schlecht}");
    }
    assert!(kennung(&"a".repeat(64)));
    assert!(!kennung(&"a".repeat(65)));
}

// ---------------------------------------------------------------------------------------------------------------
// the cloud exit

use crate::beschreibung::{COPILOT_PLATZHALTER, Cloud, Verteilung};

fn cloud_muster(verteilung: Verteilung) -> Beschreibung {
    let mut b = muster();
    b.harness = "copilot".to_owned();
    b.modell_socket = None;
    ".copilot".clone_into(&mut b.zustand.name);
    b.cloud = Some(Cloud {
        weiterreicher: PathBuf::from("/var/tmp/k/s-1/relay.sock"),
        weiter_programm: PathBuf::from("/usr/lib/werkbank/einschluss-weiter"),
        bundle: PathBuf::from("/var/tmp/k/s-1/bundle.pem"),
        verteilung,
    });
    b
}

fn cloud_aendern(aendern: impl FnOnce(&mut Cloud)) -> Fehler {
    let mut b = cloud_muster(Verteilung::Ubuntu);
    aendern(b.cloud.as_mut().expect("cloud"));
    bauen(&b).expect_err("must be refused")
}

fn worte(text: &str) -> Vec<String> {
    text.split_whitespace().map(str::to_owned).collect()
}

#[test]
fn the_placeholder_is_gho_and_36_zeros() {
    assert_eq!(COPILOT_PLATZHALTER.len(), 40);
    assert!(COPILOT_PLATZHALTER.starts_with("gho_"));
    assert!(COPILOT_PLATZHALTER[4..].chars().all(|c| c == '0'));
    assert_eq!(COPILOT_PLATZHALTER[4..].len(), 36);
}

#[test]
fn the_cloud_list_binds_the_relay_the_forwarder_and_the_bundle_and_sets_four_variables() {
    let args = bauen(&cloud_muster(Verteilung::Ubuntu))
        .expect("valid")
        .argumente();
    let mut text = erwartet_kopf()
        .join(" ")
        .replacen("/home/u/.claude", "/home/u/.copilot", 1);
    let mut ersetze = |alt: &str, neu: &str| {
        assert!(text.contains(alt), "{alt}");
        text = text.replacen(alt, neu, 1);
    };
    // copilot runs as uid 0 and gid 0 of its own user namespace, right after the host name
    ersetze(
        "--hostname wb-einschluss --ro-bind /usr",
        "--hostname wb-einschluss --uid 0 --gid 0 --ro-bind /usr",
    );
    // the empty read-only folder of versions right after the state folder
    ersetze(
        "/home/u/.copilot --bind /srv/arbeit/p",
        "/home/u/.copilot --size 16777216 --perms 0555 --tmpfs /home/u/.copilot/pkg --remount-ro \
         /home/u/.copilot/pkg --bind /srv/arbeit/p",
    );
    // the relay at the place of the model socket, then the forwarder and the bundle
    ersetze(
        "--ro-bind /var/tmp/k/s-1/modell.sock /run/brain/modell.sock",
        "--ro-bind /var/tmp/k/s-1/relay.sock /run/brain/modell.sock --ro-bind \
         /usr/lib/werkbank/einschluss-weiter /run/brain/weiter --ro-bind /var/tmp/k/s-1/bundle.pem \
         /etc/ssl/certs/ca-certificates.crt",
    );
    // four more variables, then the program below the forwarder
    let drei = format!(
        "--setenv COPILOT_GITHUB_TOKEN {COPILOT_PLATZHALTER} --setenv HTTPS_PROXY \
         http://127.0.0.1:8402 --setenv COPILOT_AUTO_UPDATE false --setenv \
         COPILOT_MASCOT_BLINK 0 --chdir /srv/arbeit/p -- \
         /run/brain/weiter 8402 /run/brain/modell.sock -- /home/u/.local/bin/claude"
    );
    ersetze("--chdir /srv/arbeit/p -- /home/u/.local/bin/claude", &drei);
    let soll = worte(&text);
    assert_eq!(args, soll);
}

#[test]
fn arch_binds_the_session_bundle_at_both_places_of_the_system_bundle() {
    let args = bauen(&cloud_muster(Verteilung::Arch))
        .expect("valid")
        .argumente();
    for ort in ["/etc/ssl/certs/ca-certificates.crt", "/etc/ssl/cert.pem"] {
        let stelle = args
            .windows(3)
            .any(|w| w[0] == "--ro-bind" && w[1] == "/var/tmp/k/s-1/bundle.pem" && w[2] == ort);
        assert!(stelle, "{ort} not bound");
    }
    let ubuntu = bauen(&cloud_muster(Verteilung::Ubuntu))
        .expect("valid")
        .argumente();
    assert!(!ubuntu.iter().any(|a| a == "/etc/ssl/cert.pem"));
}

#[test]
fn the_cloud_program_runs_below_the_forwarder_and_a_plain_one_does_not() {
    let profil = bauen(&cloud_muster(Verteilung::Ubuntu)).expect("valid");
    let args = profil.argumente_mit(&["/usr/bin/true".to_owned()]);
    let naht = args.iter().position(|a| a == "--").expect("--");
    assert_eq!(
        args[naht + 1..],
        worte("/run/brain/weiter 8402 /run/brain/modell.sock -- /usr/bin/true")
    );
    let schlicht = bauen(&muster()).expect("valid");
    let args = schlicht.argumente_mit(&["/usr/bin/true".to_owned()]);
    let naht = args.iter().position(|a| a == "--").expect("--");
    assert_eq!(args[naht + 1..], ["/usr/bin/true".to_owned()]);
}

#[test]
fn the_environment_of_a_plain_profile_has_the_five_variables_only() {
    let args = bauen(&muster()).expect("valid").argumente();
    let namen: Vec<&str> = args
        .windows(3)
        .filter(|w| w[0] == "--setenv")
        .map(|w| w[1].as_str())
        .collect();
    assert_eq!(namen, ["HOME", "PATH", "TERM", "LANG", "TMPDIR"]);
}

/// The cloud exit of claude with its three files, as "Lauf starten" describes it.
fn claude_cloud_muster(verteilung: Verteilung) -> Beschreibung {
    let mut b = muster();
    b.modell_socket = None;
    b.cloud = cloud_muster(verteilung).cloud;
    b.dateien = [crate::CLAUDE_MCP_ZIEL, crate::CLAUDE_EINSTELLUNGEN_ZIEL]
        .into_iter()
        .enumerate()
        .map(|(i, ort)| crate::Datei {
            quelle: PathBuf::from(format!("/var/tmp/d/s-1/{i}.json")),
            ziel: gast_pfad(&b.heim, ort),
        })
        .collect();
    b.daten = vec![crate::Daten {
        quelle: PathBuf::from("/var/tmp/d/s-1/managed-settings.json"),
        ziel: PathBuf::from(crate::CLAUDE_VERWALTET_ZIEL),
    }];
    b
}

/// claude gets the same exit as copilot, its own fixed variables and never one of copilot; it keeps the user of the person
/// inside, and its settings and its MCP file are read-only.
#[test]
fn claude_gets_the_cloud_exit_with_its_own_variables_and_read_only_settings() {
    let b = claude_cloud_muster(Verteilung::Arch);
    let a = bauen(&b).expect("valid").argumente();
    let gesetzt: Vec<(&str, &str)> = a
        .windows(3)
        .filter(|w| w[0] == "--setenv")
        .skip(5)
        .map(|w| (w[1].as_str(), w[2].as_str()))
        .collect();
    assert_eq!(
        gesetzt,
        [
            ("HTTPS_PROXY", "http://127.0.0.1:8402"),
            ("ANTHROPIC_AUTH_TOKEN", "wb-ohne-schluessel"),
            ("DISABLE_AUTOUPDATER", "1"),
            ("CLAUDE_CODE_DISABLE_NONESSENTIAL_TRAFFIC", "1"),
        ]
    );
    for teil in [
        "--ro-bind /var/tmp/k/s-1/relay.sock /run/brain/modell.sock",
        "--ro-bind /var/tmp/k/s-1/bundle.pem /etc/ssl/certs/ca-certificates.crt",
        "--ro-bind /var/tmp/k/s-1/bundle.pem /etc/ssl/cert.pem",
        "--ro-bind /var/tmp/d/s-1/0.json /home/u/.claude/wb-mcp.json",
        "--ro-bind /var/tmp/d/s-1/1.json /home/u/.claude/settings.json",
        "--perms 0644 --ro-bind-data 6 /etc/claude-code/managed-settings.json",
        "-- /run/brain/weiter 8402 /run/brain/modell.sock -- /home/u/.local/bin/claude",
    ] {
        assert!(folge(&a, teil).is_some(), "{teil}");
    }
    let zustand = folge(&a, "--bind /var/tmp/z/s-1 /home/u/.claude").expect("state");
    let einstellungen = folge(
        &a,
        "--ro-bind /var/tmp/d/s-1/1.json /home/u/.claude/settings.json",
    )
    .expect("file");
    assert!(zustand < einstellungen, "the file covers the state folder");
    assert!(!a.iter().any(|x| x == "--uid" || x.starts_with("COPILOT_")));

    // the check of the text: no other value, no variable of the other cloud harness, no other harness
    let gut = kopf(&b);
    assert_eq!(umgebung_pruefen(&gut, "claude"), Ok(()));
    let fremd = Err(Fehler::Verboten("variable of another harness"));
    for h in ["copilot", "pi", "opencode"] {
        assert_eq!(umgebung_pruefen(&gut, h), fremd, "{h}");
    }
    let mit = |name: &str, wert: &str| {
        let mut k = gut.clone();
        let i = k.iter().position(|x| x == "--chdir").expect("--chdir");
        k.splice(i..i, ["--setenv", name, wert].map(str::to_owned));
        umgebung_pruefen(&k, "claude")
    };
    for (name, wert) in [
        ("ANTHROPIC_AUTH_TOKEN", "sk-MARKE"),
        ("DISABLE_AUTOUPDATER", "0"),
        ("CLAUDE_CODE_DISABLE_NONESSENTIAL_TRAFFIC", ""),
        ("HTTPS_PROXY", "http://example.org:8402"),
    ] {
        assert_eq!(
            mit(name, wert),
            Err(Fehler::Verboten("cloud variable with a value of its own")),
            "{name}={wert}"
        );
    }
    assert_eq!(mit("COPILOT_GITHUB_TOKEN", COPILOT_PLATZHALTER), fremd);
    for name in [
        "ANTHROPIC_API_KEY",
        "ANTHROPIC_BASE_URL",
        "CLAUDE_CONFIG_DIR",
    ] {
        assert_eq!(
            mit(name, "x"),
            Err(Fehler::Verboten("variable outside the allow list")),
            "{name}"
        );
    }
}

/// The short enclosure for the bundle is the description of the start with another argv and one more bind: claude keeps its exit,
/// its placeholder and its read-only settings there. Counter probe: without the folder for the bundle the head is the one of the start.
#[test]
fn the_short_enclosure_for_the_bundle_keeps_the_exit_and_the_settings_of_claude() {
    let ausgabe = "/srv/zustand/agenten/a/ausgabe";
    let mut start = claude_cloud_muster(Verteilung::Ubuntu);
    start.git = Some(crate::GitOrdner {
        objekte: Some(PathBuf::from("/srv/repo/.git/objects")),
        hookordner: PathBuf::from("/opt/werkbank/hooks"),
        ausgabe: None,
    });
    let mut kurz = start.clone();
    kurz.argv = ["/usr/bin/sh", "-c", "true"].map(str::to_owned).to_vec();
    assert_eq!(kopf(&kurz), kopf(&start));
    kurz.git.as_mut().expect("git").ausgabe = Some(PathBuf::from(ausgabe));
    bauen(&kurz).expect("the whole check passes");
    let mut k = kopf(&kurz);
    for teil in [
        "--setenv ANTHROPIC_AUTH_TOKEN wb-ohne-schluessel",
        "--ro-bind /var/tmp/k/s-1/relay.sock /run/brain/modell.sock",
        "--ro-bind /var/tmp/d/s-1/1.json /home/u/.claude/settings.json",
    ] {
        assert!(folge(&k, teil).is_some(), "{teil}");
    }
    let binden = folge(&k, &format!("--bind {ausgabe} {ausgabe}")).expect("the bind of the bundle");
    k.drain(binden..binden + 3);
    assert_eq!(k, kopf(&start));
}

/// The places of claude belong to claude only, and no other place of its state folder is bound.
#[test]
fn the_files_of_claude_have_fixed_places() {
    let mut b = claude_cloud_muster(Verteilung::Ubuntu);
    b.dateien[1].ziel = gast_pfad(&b.heim, ".claude/settings.local.json");
    assert_eq!(
        bauen(&b).expect_err("another place"),
        Fehler::BeschreibungUngueltig("dateien.ziel (not a fixed place of the harness)")
    );
    let mut b = claude_cloud_muster(Verteilung::Ubuntu);
    b.daten[0].ziel = PathBuf::from(crate::COPILOT_VERWALTET_ZIEL);
    assert_eq!(
        bauen(&b).expect_err("the place of copilot"),
        Fehler::BeschreibungUngueltig("daten.ziel (not a fixed place of the harness)")
    );
}

#[test]
fn a_cloud_exit_needs_a_cloud_harness_and_no_second_model_socket() {
    let ungueltig = |name: &'static str| Fehler::BeschreibungUngueltig(name);
    let mut b = cloud_muster(Verteilung::Ubuntu);
    b.harness = "pi".to_owned();
    assert_eq!(
        bauen(&b).expect_err("refused"),
        ungueltig("cloud (only for a cloud harness)")
    );
    let mut b = cloud_muster(Verteilung::Ubuntu);
    b.modell_socket = Some(PathBuf::from("/var/tmp/k/s-1/modell.sock"));
    assert_eq!(
        bauen(&b).expect_err("refused"),
        ungueltig("cloud and modell_socket together")
    );
    for aendern in [
        (|c: &mut Cloud| c.weiterreicher = PathBuf::from("relay.sock")) as fn(&mut Cloud),
        |c| c.weiter_programm = PathBuf::from("/usr/lib/../x"),
        |c| c.bundle = PathBuf::from("/x//y"),
    ] {
        assert_eq!(cloud_aendern(aendern), ungueltig("cloud"));
    }
}

#[test]
fn a_file_of_the_cloud_exit_in_a_folder_the_harness_can_write_is_refused() {
    let ueber = |was: &'static str| Fehler::Ueberlappt(was);
    let schreibbar = ueber("a file of the cloud exit lies in a folder the harness can write");
    assert_eq!(
        cloud_aendern(|c| c.bundle = PathBuf::from("/srv/arbeit/p/bundle.pem")),
        schreibbar
    );
    assert_eq!(
        cloud_aendern(|c| c.weiter_programm = PathBuf::from("/srv/arbeit/p/weiter")),
        schreibbar
    );
    assert_eq!(
        cloud_aendern(|c| c.bundle = PathBuf::from("/var/tmp/z/s-1/bundle.pem")),
        schreibbar
    );
    assert_eq!(
        cloud_aendern(|c| c.weiter_programm = PathBuf::from("/var/tmp/z/s-1/weiter")),
        schreibbar
    );
    // the same file twice is a fault of the caller
    assert_eq!(
        cloud_aendern(|c| c.bundle = c.weiter_programm.clone()),
        ueber("the program and the bundle of the cloud exit are the same file")
    );
}

#[test]
fn the_relay_socket_is_checked_like_the_other_sockets_and_the_files_like_the_other_sources() {
    assert_eq!(
        cloud_aendern(|c| c.weiterreicher = PathBuf::from("/var/tmp/k/s-1/such.sock")),
        Fehler::Ueberlappt("both sockets are the same file")
    );
    assert_eq!(
        cloud_aendern(|c| c.weiterreicher = PathBuf::from("/srv/arbeit/p/relay.sock")),
        Fehler::Ueberlappt("socket lies inside a mounted folder")
    );
    for aendern in [
        (|c: &mut Cloud| c.weiterreicher = PathBuf::from("/srv/.ssh/r.sock")) as fn(&mut Cloud),
        |c| c.bundle = PathBuf::from("/var/tmp/90-secrets/b.pem"),
        |c| c.weiter_programm = PathBuf::from("/home/u/.ssh/weiter"),
    ] {
        assert!(
            matches!(cloud_aendern(aendern), Fehler::Verboten(_)),
            "a secret or login store must be refused"
        );
    }
}

#[test]
fn the_check_of_the_environment_text_takes_only_the_allow_list_and_the_fixed_values() {
    let gut = kopf(&cloud_muster(Verteilung::Ubuntu));
    assert_eq!(umgebung_pruefen(&gut, "copilot"), Ok(()));
    assert_eq!(umgebung_pruefen(&kopf(&muster()), "claude"), Ok(()));
    let mit = |name: &str, wert: &str| {
        let mut k = gut.clone();
        let i = k.iter().position(|a| a == "--chdir").expect("--chdir");
        k.splice(
            i..i,
            worte("--setenv")
                .into_iter()
                .chain([name.to_owned(), wert.to_owned()]),
        );
        k
    };
    for name in [
        "DBUS_SESSION_BUS_ADDRESS",
        "XDG_RUNTIME_DIR",
        "SSL_CERT_FILE",
        "SSL_CERT_DIR",
        "NODE_EXTRA_CA_CERTS",
        "HTTP_PROXY",
        "NO_PROXY",
        "GIT_CONFIG",
        "GIT_CONFIG_KEY_3",
        "GIT_CONFIG_VALUE_3",
        "GIT_CONFIG_PARAMETERS",
        "GIT_CONFIG_NOSYSTEM",
        "GIT_CONFIG_GLOBAL",
        "GIT_CONFIG_SYSTEM",
        "GIT_DIR",
        "LD_PRELOAD",
        "COPILOT_HOME",
    ] {
        assert_eq!(
            umgebung_pruefen(&mit(name, "x"), "copilot"),
            Err(Fehler::Verboten("variable outside the allow list")),
            "{name}"
        );
    }
    let eigen = Fehler::Verboten("cloud variable with a value of its own");
    let eins_daneben = format!("{}1", &COPILOT_PLATZHALTER[..COPILOT_PLATZHALTER.len() - 1]);
    for (name, wert) in [
        ("COPILOT_GITHUB_TOKEN", "gho_MARKE"),
        ("COPILOT_GITHUB_TOKEN", eins_daneben.as_str()),
        ("HTTPS_PROXY", "http://127.0.0.1:8403"),
        ("HTTPS_PROXY", "http://example.org:8402"),
        ("COPILOT_AUTO_UPDATE", "true"),
        ("COPILOT_MASCOT_BLINK", "1"),
    ] {
        assert_eq!(
            umgebung_pruefen(&mit(name, wert), "copilot"),
            Err(eigen.clone()),
            "{name}={wert}"
        );
    }
    // a switch without its value
    let mut kurz = gut;
    kurz.truncate(kurz.iter().rposition(|a| a == "--setenv").expect("setenv") + 1);
    assert_eq!(
        umgebung_pruefen(&kurz, "copilot"),
        Err(Fehler::Verboten("variable without a value"))
    );
}

/// The eight variables of git pass only together, in their order and with their values; each deviation is refused, so
/// `GIT_ALLOW_PROTOCOL` has the one value `https:ssh`.
#[test]
fn the_variables_of_git_pass_only_in_their_one_form() {
    let basis = kopf(&muster());
    let fest = [
        ("GIT_CONFIG_COUNT", "3"),
        ("GIT_CONFIG_KEY_0", "core.hooksPath"),
        ("GIT_CONFIG_VALUE_0", "/opt/hooks"),
        ("GIT_CONFIG_KEY_1", "gc.auto"),
        ("GIT_CONFIG_VALUE_1", "0"),
        ("GIT_CONFIG_KEY_2", "maintenance.auto"),
        ("GIT_CONFIG_VALUE_2", "false"),
        ("GIT_ALLOW_PROTOCOL", "https:ssh"),
    ];
    let pruefen = |paare: &[(&str, &str)]| {
        let mut k = basis.clone();
        let i = k.iter().position(|a| a == "--chdir").expect("--chdir");
        let w: Vec<String> = paare
            .iter()
            .flat_map(|(n, w)| ["--setenv", n, w].map(str::to_owned))
            .collect();
        k.splice(i..i, w);
        umgebung_pruefen(&k, "claude")
    };
    let nein = Err(Fehler::Verboten("variables of git in another form"));
    assert_eq!(pruefen(&fest), Ok(()));
    for i in 0..fest.len() {
        // one variable missing, one twice, one with another value
        let mut ohne = fest.to_vec();
        ohne.remove(i);
        assert_eq!(pruefen(&ohne), nein, "without {}", fest[i].0);
        let mut doppelt = fest.to_vec();
        doppelt.push(fest[i]);
        assert_eq!(pruefen(&doppelt), nein, "{} twice", fest[i].0);
        for wert in [
            "",
            "1",
            "4",
            "hooks",
            "core.hookspath",
            "true",
            "https:ssh:file",
            "https",
            "ssh:https",
        ] {
            let mut anders = fest.to_vec();
            anders[i].1 = wert;
            assert_eq!(pruefen(&anders), nein, "{}={wert}", fest[i].0);
        }
        // two neighbours in the other order
        if i > 0 {
            let mut vertauscht = fest.to_vec();
            vertauscht.swap(i - 1, i);
            assert_eq!(pruefen(&vertauscht), nein, "{} earlier", fest[i].0);
        }
    }
    // the keys in another order, with their values
    let mut schluessel = fest;
    schluessel[3..7].rotate_left(2);
    schluessel[3].0 = "GIT_CONFIG_KEY_1";
    schluessel[4].0 = "GIT_CONFIG_VALUE_1";
    schluessel[5].0 = "GIT_CONFIG_KEY_2";
    schluessel[6].0 = "GIT_CONFIG_VALUE_2";
    assert_eq!(pruefen(&schluessel), nein);
    // one of them alone, and another variable of git beside the right form
    assert_eq!(pruefen(&[("GIT_CONFIG_COUNT", "x")]), nein);
    assert_eq!(pruefen(&[("GIT_ALLOW_PROTOCOL", "https:ssh")]), nein);
    for fremd in [
        "GIT_CONFIG_KEY_3",
        "GIT_CONFIG_PARAMETERS",
        "GIT_CONFIG_NOSYSTEM",
        "GIT_CONFIG_GLOBAL",
        "GIT_CONFIG_SYSTEM",
        "GIT_DIR",
    ] {
        let mut dazu = fest.to_vec();
        dazu.push((fremd, "1"));
        assert_eq!(pruefen(&dazu), nein, "{fremd}");
    }
}

#[test]
fn the_distribution_is_read_from_the_release_text() {
    let lesen = Verteilung::aus_os_release;
    assert_eq!(
        lesen("NAME=\"Ubuntu\"\nID=ubuntu\nID_LIKE=debian\n"),
        Some(Verteilung::Ubuntu)
    );
    assert_eq!(lesen("ID=debian\n"), Some(Verteilung::Ubuntu));
    assert_eq!(
        lesen("ID=\"linuxmint\"\nID_LIKE=\"ubuntu debian\"\n"),
        Some(Verteilung::Ubuntu)
    );
    assert_eq!(lesen("ID=arch\n"), Some(Verteilung::Arch));
    assert_eq!(lesen("ID=omarchy\nID_LIKE=arch\n"), Some(Verteilung::Arch));
    assert_eq!(lesen("ID='arch'\n"), Some(Verteilung::Arch));
    assert_eq!(lesen("ID=fedora\nID_LIKE=\"rhel centos\"\n"), None);
    assert_eq!(lesen("PRETTY_NAME=\"arch ubuntu\"\n"), None);
    assert_eq!(lesen(""), None);
    assert_eq!(
        Verteilung::Ubuntu.bundle_orte(),
        ["/etc/ssl/certs/ca-certificates.crt"]
    );
    assert_eq!(
        Verteilung::Arch.bundle_orte(),
        ["/etc/ssl/certs/ca-certificates.crt", "/etc/ssl/cert.pem"]
    );
}

/// The local route of the harness `pi`: the model socket with its forwarder on 11434 and the provider file.
fn pi_muster() -> Beschreibung {
    let mut b = muster();
    b.harness = HARNESS_PI.to_owned();
    ".pi".clone_into(&mut b.zustand.name);
    b.lokal_weiter = Some(PathBuf::from("/usr/lib/werkbank/einschluss-weiter"));
    b.dateien = vec![crate::Datei {
        quelle: PathBuf::from("/var/tmp/d/s-1/models.json"),
        ziel: gast_pfad(&b.heim, ".pi/agent/models.json"),
    }];
    b.argv = worte("/srv/bin/pi --provider wb-lokal --model m");
    b
}

fn folge(liste: &[String], teil: &str) -> Option<usize> {
    let w = worte(teil);
    liste.windows(w.len()).position(|f| f == w.as_slice())
}

#[test]
fn the_local_route_runs_the_harness_below_the_forwarder_on_11434() {
    let a = bauen(&pi_muster()).expect("builds").argumente();
    let trenner = a.iter().position(|x| x == "--").expect("--");
    assert_eq!(
        a[trenner + 1..].to_vec(),
        worte(
            "/run/brain/weiter 11434 /run/brain/modell.sock -- /srv/bin/pi --provider wb-lokal --model m"
        )
    );
    assert!(
        folge(
            &a,
            "--ro-bind /usr/lib/werkbank/einschluss-weiter /run/brain/weiter"
        )
        .is_some()
    );
    assert!(
        folge(
            &a,
            "--ro-bind /var/tmp/k/s-1/modell.sock /run/brain/modell.sock"
        )
        .is_some()
    );
    // the model socket alone (no forwarder) keeps the old list: nothing listens inside
    let mut ohne = pi_muster();
    ohne.lokal_weiter = None;
    let a = bauen(&ohne).expect("builds").argumente();
    let trenner = a.iter().position(|x| x == "--").expect("--");
    assert_eq!(a[trenner + 1], "/srv/bin/pi");
    assert!(!a.iter().any(|x| x == GAST_WEITER));
}

#[test]
fn a_session_starts_below_the_anchor_and_the_anchor_below_nothing() {
    for b in [muster(), pi_muster()] {
        let profil = bauen(&b).expect("builds");
        let ohne = profil.argumente();
        let mit = profil.argumente_gebunden();
        let trenner = ohne.iter().position(|x| x == "--").expect("--");
        // the switches are the same, the anchor is the first program, the rest follows unchanged (forwarder included)
        assert_eq!(mit[..=trenner], ohne[..=trenner]);
        assert_eq!(
            mit[trenner + 1..trenner + 5],
            ["/usr/bin/sh", "-c", ANKER_SKRIPT, ANKER_NAME]
        );
        assert_eq!(mit[trenner + 5..], ohne[trenner + 1..]);
        assert_eq!(mit.len(), ohne.len() + 4);
    }
}

#[test]
fn the_anchor_reads_the_lifeline_on_its_descriptor_and_closes_it() {
    let fd = LEINE_FD.to_string();
    assert!(ANKER_SKRIPT.contains(&format!(
        "[ -p /proc/self/fd/{fd} ] || exit {ANKER_ABBRUCH}"
    )));
    assert!(ANKER_SKRIPT.contains(&format!("dd if=/proc/self/fd/{fd} iflag=nonblock")));
    assert!(ANKER_SKRIPT.contains(&format!("\nexec {fd}<&-\n")));
    assert!(ANKER_SKRIPT.ends_with("\nexec /usr/bin/env -u SHLVL -- \"$@\""));
    // every way out before the `exec` of the program is the one code
    // the exit code of the read decides, never its text: only 1 (`EAGAIN`) goes on
    assert!(ANKER_SKRIPT.contains(&format!(
        "count=0 status=none >/dev/null 2>&1 || exit {ANKER_ABBRUCH}\n"
    )));
    assert!(ANKER_SKRIPT.contains(&format!("\n[ \"$?\" = 1 ] || exit {ANKER_ABBRUCH}\n")));
    assert!(!ANKER_SKRIPT.contains("LC_ALL"));
    // every way out before the `exec` of the program is the one code: two in the wait, one for the pipe, two for the
    // probe, one for the open, one for the read, one for a program path with `=`
    assert_eq!(ANKER_SKRIPT.matches("exit ").count(), 8);
    assert_eq!(
        ANKER_SKRIPT
            .matches(&format!("exit {ANKER_ABBRUCH}"))
            .count(),
        8
    );
}

#[test]
fn the_configuration_file_is_bound_read_only_after_the_state_folder() {
    let a = bauen(&pi_muster()).expect("builds").argumente();
    let heim = muster().heim.to_string_lossy().into_owned();
    let zustand = folge(&a, &format!("--bind /var/tmp/z/s-1 {heim}/.pi")).expect("state");
    let datei = folge(
        &a,
        &format!("--ro-bind /var/tmp/d/s-1/models.json {heim}/.pi/agent/models.json"),
    )
    .expect("file");
    assert!(
        zustand < datei,
        "the file must cover the writable state folder"
    );
    let mut copilot = cloud_muster(Verteilung::Ubuntu);
    copilot.dateien = vec![crate::Datei {
        quelle: PathBuf::from("/var/tmp/d/s-1/wb-mcp.json"),
        ziel: gast_pfad(&copilot.heim, ".copilot/wb-mcp.json"),
    }];
    let a = bauen(&copilot)
        .expect("the copilot place passes the login lists")
        .argumente();
    assert!(
        folge(
            &a,
            &format!("--ro-bind /var/tmp/d/s-1/wb-mcp.json {heim}/.copilot/wb-mcp.json")
        )
        .is_some()
    );
}

/// pi has two fixed places: its provider file and its MCP file, both read-only over the writable state folder. No other
/// harness may use the place of the MCP file of pi.
#[test]
fn pi_binds_its_provider_file_and_its_mcp_file_read_only() {
    let mut b = pi_muster();
    b.dateien.push(crate::Datei {
        quelle: PathBuf::from("/var/tmp/d/s-1/mcp.json"),
        ziel: gast_pfad(&b.heim, ".pi/agent/mcp.json"),
    });
    let a = bauen(&b).expect("builds").argumente();
    let heim = b.heim.to_string_lossy().into_owned();
    let zustand = folge(&a, &format!("--bind /var/tmp/z/s-1 {heim}/.pi")).expect("state");
    for name in ["models.json", "mcp.json"] {
        let datei = folge(
            &a,
            &format!("--ro-bind /var/tmp/d/s-1/{name} {heim}/.pi/agent/{name}"),
        )
        .unwrap_or_else(|| panic!("{name}"));
        assert!(
            zustand < datei,
            "{name} must cover the writable state folder"
        );
        assert!(
            folge(
                &a,
                &format!("--bind /var/tmp/d/s-1/{name} {heim}/.pi/agent/{name}")
            )
            .is_none(),
            "{name} never writable"
        );
    }
    let ziel = Fehler::BeschreibungUngueltig("dateien.ziel (not a fixed place of the harness)");
    let mut copilot = cloud_muster(Verteilung::Ubuntu);
    copilot.dateien = vec![crate::Datei {
        quelle: PathBuf::from("/var/tmp/d/s-1/mcp.json"),
        ziel: gast_pfad(&copilot.heim, ".pi/agent/mcp.json"),
    }];
    assert_eq!(bauen(&copilot).expect_err("not a place of copilot"), ziel);
    let mut zweimal = b.clone();
    zweimal.dateien[0].ziel = gast_pfad(&zweimal.heim, ".pi/agent/mcp.json");
    assert_eq!(
        bauen(&zweimal).expect_err("the same place twice"),
        Fehler::BeschreibungUngueltig("dateien.ziel twice")
    );
}

/// The file of keys of pi is a fixed place: read-only over the writable state folder, never writable, once only, and no
/// other harness may use it.
#[test]
fn pi_binds_its_file_of_keys_read_only() {
    let schluessel = PI_SCHLUESSEL_ZIEL;
    assert_eq!(schluessel, ".pi/agent/auth.json");
    assert!(DATEI_ZIELE.contains(&(HARNESS_PI, schluessel)));
    let mut b = pi_muster();
    b.dateien.push(crate::Datei {
        quelle: PathBuf::from("/var/tmp/d/s-1/auth.json"),
        ziel: gast_pfad(&b.heim, schluessel),
    });
    let a = bauen(&b).expect("builds").argumente();
    let heim = b.heim.to_string_lossy().into_owned();
    let zustand = folge(&a, &format!("--bind /var/tmp/z/s-1 {heim}/.pi")).expect("state");
    let datei = folge(
        &a,
        &format!("--ro-bind /var/tmp/d/s-1/auth.json {heim}/.pi/agent/auth.json"),
    )
    .expect("keys");
    assert!(
        zustand < datei,
        "the keys must cover the writable state folder"
    );
    assert!(
        folge(
            &a,
            &format!("--bind /var/tmp/d/s-1/auth.json {heim}/.pi/agent/auth.json")
        )
        .is_none(),
        "the keys never writable"
    );
    let mut zweimal = b.clone();
    zweimal.dateien[0].ziel = gast_pfad(&zweimal.heim, schluessel);
    assert_eq!(
        bauen(&zweimal).expect_err("the same place twice"),
        Fehler::BeschreibungUngueltig("dateien.ziel twice")
    );
    let mut copilot = cloud_muster(Verteilung::Ubuntu);
    copilot.dateien = vec![crate::Datei {
        quelle: PathBuf::from("/var/tmp/d/s-1/auth.json"),
        ziel: gast_pfad(&copilot.heim, schluessel),
    }];
    assert_eq!(
        bauen(&copilot).expect_err("not a place of copilot"),
        Fehler::BeschreibungUngueltig("dateien.ziel (not a fixed place of the harness)")
    );
}

#[test]
fn a_configuration_file_at_another_place_or_twice_is_refused() {
    let ziel = Fehler::BeschreibungUngueltig("dateien.ziel (not a fixed place of the harness)");
    let mit = |aendern: fn(&mut Beschreibung)| {
        let mut b = pi_muster();
        aendern(&mut b);
        bauen(&b).expect_err("must be refused")
    };
    assert_eq!(
        mit(|b| b.dateien[0].ziel = gast_pfad(&b.heim, ".pi/agent/keybindings.json")),
        ziel
    );
    assert_eq!(
        mit(|b| b.dateien[0].ziel = gast_pfad(&b.heim, ".copilot/wb-mcp.json")),
        ziel
    );
    assert_eq!(
        mit(|b| b.dateien[0].ziel = gast_pfad(&b.heim.with_file_name("v"), ".pi/agent/models.json")),
        ziel
    );
    assert_eq!(mit(|b| b.harness = "claude".into()), ziel);
    assert_eq!(
        mit(|b| b.dateien.push(b.dateien[0].clone())),
        Fehler::BeschreibungUngueltig("dateien.ziel twice")
    );
    assert_eq!(
        mit(|b| b.dateien[0].quelle = "/var/tmp/d/../models.json".into()),
        Fehler::BeschreibungUngueltig("dateien.quelle")
    );
    let schreibbar = Fehler::Ueberlappt("a read-only file lies in a folder the harness can write");
    assert_eq!(
        mit(|b| b.dateien[0].quelle = "/srv/arbeit/p/models.json".into()),
        schreibbar
    );
    assert_eq!(
        mit(|b| b.dateien[0].quelle = "/var/tmp/z/s-1/models.json".into()),
        schreibbar
    );
    assert_eq!(
        mit(|b| b.lokal_weiter = Some("/srv/arbeit/p/weiter".into())),
        schreibbar
    );
    assert!(matches!(
        mit(|b| b.dateien[0].quelle = "/var/tmp/90-secrets/models.json".into()),
        Fehler::Verboten(_)
    ));
    assert!(matches!(
        mit(|b| b.lokal_weiter = Some(b.heim.join(".ssh/weiter"))),
        Fehler::Verboten(_)
    ));
    assert_eq!(
        mit(|b| b.modell_socket = None),
        Fehler::BeschreibungUngueltig("lokal_weiter without modell_socket")
    );
    assert_eq!(
        mit(|b| b.lokal_weiter = Some("weiter".into())),
        Fehler::BeschreibungUngueltig("lokal_weiter")
    );
}

#[test]
fn only_pi_gets_its_two_variables_with_fixed_values() {
    let a = bauen(&pi_muster()).expect("builds").argumente();
    assert!(folge(&a, "--setenv PI_OFFLINE 1").is_some());
    assert!(folge(&a, "--setenv PI_TELEMETRY 0").is_some());
    for b in [muster(), cloud_muster(Verteilung::Ubuntu)] {
        let a = bauen(&b).expect("builds").argumente();
        assert!(!a.iter().any(|x| x.starts_with("PI_")), "{}", b.harness);
    }
    let gut = kopf(&pi_muster());
    assert_eq!(umgebung_pruefen(&gut, "pi"), Ok(()));
    assert_eq!(
        umgebung_pruefen(&gut, "claude"),
        Err(Fehler::Verboten("variable of another harness"))
    );
    for (name, wert) in [
        ("PI_OFFLINE", "0"),
        ("PI_TELEMETRY", "1"),
        ("PI_OFFLINE", ""),
    ] {
        let mut k = gut.clone();
        let i = k.iter().position(|x| x == "--chdir").expect("--chdir");
        k.splice(
            i..i,
            [String::from("--setenv"), name.to_owned(), wert.to_owned()],
        );
        assert_eq!(
            umgebung_pruefen(&k, "pi"),
            Err(Fehler::Verboten("cloud variable with a value of its own")),
            "{name}={wert}"
        );
    }
}

/// The pre-run of pi with the channel of the mark (contract 1, addendum "Kanal der Marke").
fn pi_mit_marke() -> Beschreibung {
    let mut b = pi_muster();
    b.marke_vorlader = Some(PathBuf::from(
        "/usr/lib/werkbank/gate/pi/wb-gate-vorlader.cjs",
    ));
    b
}

#[test]
fn only_the_pre_run_of_pi_with_the_channel_gets_the_two_variables_of_the_mark() {
    let a = bauen(&pi_mit_marke()).expect("builds").argumente();
    assert!(folge(&a, "--setenv WB_GATE_KANAL 8").is_some(), "{a:?}");
    let i = a
        .windows(2)
        .position(|w| w[0] == "--setenv" && w[1] == "NODE_OPTIONS")
        .expect("NODE_OPTIONS");
    assert_eq!(
        a[i + 2],
        "--require /usr/lib/werkbank/gate/pi/wb-gate-vorlader.cjs"
    );
    // the channel lies right above the data files of one description: copilot has the most places (two), so its
    // files take 6 and 7, and a description of another harness takes fewer
    let je_harness = |h: &str| DATEN_ZIELE.iter().filter(|(x, _)| *x == h).count();
    let hoechstens = DATEN_ZIELE
        .iter()
        .map(|(h, _)| je_harness(h))
        .max()
        .unwrap_or(0);
    assert_eq!(DATEN_JE_BESCHREIBUNG, hoechstens);
    assert_eq!(DATEN_JE_BESCHREIBUNG, je_harness(HARNESS_COPILOT));
    assert_eq!(DATEN_JE_BESCHREIBUNG, 2);
    assert_eq!(je_harness(HARNESS_PI), 0, "pi has no data files");
    assert_eq!(
        MARKE_FD,
        DATEN_FD + i32::try_from(DATEN_JE_BESCHREIBUNG).expect("few places"),
        "above the data files"
    );
    let ohne = bauen(&pi_muster()).expect("builds").argumente();
    assert!(
        !ohne
            .iter()
            .any(|x| x == "WB_GATE_KANAL" || x == "NODE_OPTIONS")
    );
    assert!(bauen(&pi_mit_marke()).expect("builds").marke_kanal());
    assert!(!bauen(&pi_muster()).expect("builds").marke_kanal());
}

#[test]
fn the_preloader_of_the_mark_needs_pi_its_name_and_a_plain_path() {
    let mit = |harness: &str, pfad: &str| {
        let mut b = pi_mit_marke();
        b.harness = harness.to_owned();
        b.marke_vorlader = Some(PathBuf::from(pfad));
        bauen(&b).err()
    };
    let gut = "/usr/lib/werkbank/gate/pi/wb-gate-vorlader.cjs";
    assert_eq!(mit("pi", gut), None);
    for (harness, pfad) in [
        ("opencode", gut),
        ("pi", "/usr/lib/werkbank/gate/pi/fremd.cjs"),
        ("pi", "gate/pi/wb-gate-vorlader.cjs"),
        ("pi", "/usr/lib/werk bank/wb-gate-vorlader.cjs"),
        ("pi", "/usr/lib/werk\"bank/wb-gate-vorlader.cjs"),
        ("pi", "/usr/lib/werk\\bank/wb-gate-vorlader.cjs"),
        ("pi", "/usr/lib/../lib/wb-gate-vorlader.cjs"),
    ] {
        assert_eq!(
            mit(harness, pfad),
            Some(Fehler::BeschreibungUngueltig("marke_vorlader")),
            "{harness} {pfad}"
        );
    }
}

#[test]
fn the_variables_of_the_mark_pass_only_together_with_their_fixed_values() {
    let gut = kopf(&pi_mit_marke());
    assert_eq!(umgebung_pruefen(&gut, "pi"), Ok(()));
    assert_eq!(
        umgebung_pruefen(&gut, "opencode"),
        Err(Fehler::Verboten("variable of another harness"))
    );
    let ohne = |name: &str| {
        let mut k = gut.clone();
        let i = k
            .windows(2)
            .position(|w| w[0] == "--setenv" && w[1] == name)
            .expect(name);
        k.drain(i..i + 3);
        k
    };
    for name in ["WB_GATE_KANAL", "NODE_OPTIONS"] {
        assert_eq!(
            umgebung_pruefen(&ohne(name), "pi"),
            Err(Fehler::Verboten(
                "channel of the mark without its preloader"
            )),
            "{name} alone"
        );
    }
    let setzen = |name: &str, wert: &str| {
        let mut k = gut.clone();
        let i = k
            .windows(2)
            .position(|w| w[0] == "--setenv" && w[1] == name)
            .expect(name);
        k[i + 2] = wert.to_owned();
        k
    };
    for (name, wert) in [
        ("WB_GATE_KANAL", "9"),
        ("WB_GATE_KANAL", "08"),
        ("NODE_OPTIONS", "--require /tmp/fremd.cjs"),
        (
            "NODE_OPTIONS",
            "--require /usr/lib/werkbank/gate/pi/wb-gate-vorlader.cjs --require /tmp/wb-gate-vorlader.cjs",
        ),
        ("NODE_OPTIONS", "--inspect=0.0.0.0:9229"),
        (
            "NODE_OPTIONS",
            "/usr/lib/werkbank/gate/pi/wb-gate-vorlader.cjs",
        ),
    ] {
        assert_eq!(
            umgebung_pruefen(&setzen(name, wert), "pi"),
            Err(Fehler::Verboten(
                "variable of the mark with a value of its own"
            )),
            "{name}={wert}"
        );
    }
    let mut doppelt = gut.clone();
    let i = doppelt
        .iter()
        .position(|x| x == "--chdir")
        .expect("--chdir");
    doppelt.splice(i..i, ["--setenv", "WB_GATE_KANAL", "8"].map(String::from));
    assert_eq!(
        umgebung_pruefen(&doppelt, "pi"),
        Err(Fehler::Verboten(
            "channel of the mark without its preloader"
        )),
        "twice"
    );
    // without the channel the pre-run of pi is the profile of before: neither variable passes on its own
    let mut fremd = kopf(&pi_muster());
    let i = fremd.iter().position(|x| x == "--chdir").expect("--chdir");
    fremd.splice(
        i..i,
        ["--setenv", "NODE_OPTIONS", "--require /tmp/x.cjs"].map(String::from),
    );
    assert!(umgebung_pruefen(&fremd, "pi").is_err());
}

fn mit_ordnermarke() -> Beschreibung {
    let mut b = muster();
    b.system
        .ro_binds
        .push(("/dev/null".to_owned(), ORDNERMARKE_PFAD.to_owned()));
    b
}

#[test]
fn the_command_of_the_human_is_hidden_by_dev_null_right_after_the_bind_of_usr() {
    let ohne = kopf(&muster());
    assert!(
        !ohne.iter().any(|a| a == "/dev/null"),
        "without the file there is no bind"
    );
    let profil = bauen(&mit_ordnermarke()).expect("the pair is accepted");
    let k = &profil.kopf;
    let usr = k
        .windows(3)
        .position(|w| w == ["--ro-bind", "/usr", "/usr"])
        .expect("usr");
    let versteckt = k
        .windows(3)
        .position(|w| w == ["--ro-bind", "/dev/null", ORDNERMARKE_PFAD])
        .expect("the bind over the command");
    assert!(versteckt > usr, "after the bind of /usr");
    assert_eq!(
        k.iter().filter(|a| *a == "/dev/null").count(),
        1,
        "one bind of /dev/null"
    );
    assert_eq!(kopf_gut(k), Ok(()));
}

#[test]
fn every_other_bind_of_dev_null_is_refused_by_the_text_check() {
    let gut = kopf(&mit_ordnermarke());
    assert_eq!(kopf_gut(&gut), Ok(()));
    let neu = |option: &str, ziel: &str| -> Vec<String> {
        let mut k = gut.clone();
        let i = k
            .windows(3)
            .position(|w| w[1] == "/dev/null")
            .expect("the bind");
        k[i] = option.to_owned();
        k[i + 2] = ziel.to_owned();
        k
    };
    let verboten = Fehler::Verboten("bind of /dev/null other than over the command of the human");
    for (option, ziel) in [
        ("--bind", ORDNERMARKE_PFAD),
        ("--ro-bind", "/usr/bin/werkbank-lauf"),
        ("--ro-bind", "/etc/passwd"),
        ("--ro-bind", "/usr/bin/werkbank-ordnermarke2"),
        ("--ro-bind-try", ORDNERMARKE_PFAD),
    ] {
        assert_eq!(
            kopf_gut(&neu(option, ziel)),
            Err(verboten.clone()),
            "{option} {ziel}"
        );
    }
    // and through the description
    let mut b = muster();
    b.system
        .ro_binds
        .push(("/dev/null".to_owned(), "/usr/bin/anderes".to_owned()));
    assert_eq!(bauen(&b).expect_err("refused"), verboten);
}

#[cfg(target_os = "linux")]
#[test]
fn the_host_binds_dev_null_over_the_command_only_when_the_file_exists() {
    let paar = ("/dev/null".to_owned(), ORDNERMARKE_PFAD.to_owned());
    let da = std::env::temp_dir().join(format!("einschluss-om-{}", std::process::id()));
    std::fs::write(&da, b"x").expect("file");
    let mit = System::vom_host_mit(&da).expect("host");
    let ohne = System::vom_host_mit(&da.with_extension("fehlt")).expect("host");
    let _ = std::fs::remove_file(&da);
    assert_eq!(mit.ro_binds.iter().filter(|p| **p == paar).count(), 1);
    assert!(!ohne.ro_binds.contains(&paar));
    assert_eq!(mit.ro_binds[..mit.ro_binds.len() - 1], ohne.ro_binds[..]);
    assert_eq!(mit.ro_binds.last(), Some(&paar), "after the files of /etc");
}

/// The mechanism of the bind in a real `bwrap` (Linux, a host that lets `bwrap` make a user namespace; otherwise the
/// test is red with the diagnosis of the prerequisite, never skipped): a file of `/usr/bin` that is bound over by `/dev/null` is empty inside, and without the
/// bind it is not. The place `ORDNERMARKE_PFAD` itself exists only in the package, so the test takes `/usr/bin/true`.
#[cfg(target_os = "linux")]
#[test]
fn a_bind_of_dev_null_over_a_file_of_usr_makes_it_empty_inside_a_real_enclosure() {
    userns::userns_voraussetzung();
    let laeuft = |extra: &[&str], befehl: &str| -> Option<bool> {
        let mut c = Command::new(BWRAP_PFAD);
        c.args(["--unshare-user", "--ro-bind", "/", "/"])
            .args(extra)
            .args(["--", "/bin/sh", "-c", befehl])
            .env_clear();
        c.status().ok().map(|s| s.success())
    };
    assert_eq!(
        laeuft(&[], "test -s /usr/bin/true"),
        Some(true),
        "the file is not empty without the bind"
    );
    let versteckt = ["--ro-bind", "/dev/null", "/usr/bin/true"];
    assert_eq!(
        laeuft(&versteckt, "test -s /usr/bin/true"),
        Some(false),
        "the file is empty inside"
    );
    assert_eq!(
        laeuft(&[], "/usr/bin/true"),
        Some(true),
        "it runs without the bind"
    );
    assert_eq!(
        laeuft(&versteckt, "/usr/bin/true"),
        Some(false),
        "it cannot be started with the bind"
    );
}

#[test]
fn only_the_conversation_is_bound_into_the_empty_state_folder() {
    let mut b = pi_muster();
    b.zustand.gespraech = Some(PathBuf::from("/var/lib/wb/gespraeche/s-1/zustand"));
    let a = bauen(&b).expect("builds").argumente();
    let heim = b.heim.to_string_lossy().into_owned();
    let zustand = folge(&a, &format!("--bind /var/tmp/z/s-1 {heim}/.pi")).expect("state");
    let gespraech = folge(
        &a,
        &format!("--bind /var/lib/wb/gespraeche/s-1/zustand {heim}/.pi/agent/sessions"),
    )
    .expect("conversation");
    let datei = folge(
        &a,
        &format!("--ro-bind /var/tmp/d/s-1/models.json {heim}/.pi/agent/models.json"),
    )
    .expect("file");
    assert!(zustand < gespraech && gespraech < datei, "{a:?}");
    // exactly one bind of the conversation, and none without the field
    assert_eq!(
        a.iter()
            .filter(|x| x.as_str() == "/var/lib/wb/gespraeche/s-1/zustand")
            .count(),
        1
    );
    let ohne = bauen(&pi_muster()).expect("builds").argumente();
    assert!(!ohne.iter().any(|x| x.ends_with("/.pi/agent/sessions")));
    // the place of each harness
    for (h, name, ort) in [
        ("claude", ".claude", "projects"),
        ("copilot", ".copilot", "session-state"),
    ] {
        let mut c = muster();
        c.harness = h.to_owned();
        c.zustand.name = name.to_owned();
        c.zustand.gespraech = Some(PathBuf::from("/var/lib/wb/gespraeche/s-1/zustand"));
        if h == "copilot" {
            c.modell_socket = None;
        }
        let a = bauen(&c).expect("builds").argumente();
        assert!(
            folge(
                &a,
                &format!("--bind /var/lib/wb/gespraeche/s-1/zustand {heim}/{name}/{ort}")
            )
            .is_some(),
            "{h}"
        );
    }
}

#[test]
fn the_conversation_folder_is_checked_like_the_state_folder() {
    let ungueltig = |name: &'static str| Fehler::BeschreibungUngueltig(name);
    let mit = |aendern: &dyn Fn(&mut Beschreibung)| {
        let mut b = pi_muster();
        b.zustand.gespraech = Some(PathBuf::from("/var/lib/wb/gespraeche/s-1/zustand"));
        aendern(&mut b);
        bauen(&b).map(|_| ())
    };
    assert_eq!(mit(&|_| {}), Ok(()));
    assert_eq!(
        mit(&|b| b.zustand.gespraech = Some("/var/lib/wb/../x".into())),
        Err(ungueltig("zustand.gespraech"))
    );
    assert_eq!(
        mit(&|b| b.zustand.gespraech = Some("relativ".into())),
        Err(ungueltig("zustand.gespraech"))
    );
    // continuing needs the conversation; a harness without a place has none
    assert_eq!(
        mit(&|b| {
            b.zustand.gespraech = None;
            b.zustand.fortsetzen = true;
        }),
        Err(ungueltig("zustand.art fortsetzen without gespraech"))
    );
    assert_eq!(mit(&|b| b.zustand.fortsetzen = true), Ok(()));
    let mut fremd = muster();
    fremd.harness = "attrappe".into();
    fremd.zustand.name = ".zustand".into();
    fremd.zustand.gespraech = Some("/var/lib/wb/gespraeche/s-1/zustand".into());
    assert_eq!(
        bauen(&fremd).map(|_| ()),
        Err(ungueltig("zustand.gespraech (the harness has no place)"))
    );
    // never a protected folder or one that holds it, never in or over the other folders
    let schutz = Err(Fehler::Ueberlappt("mount overlaps a protected folder"));
    assert_eq!(
        mit(&|b| b.zustand.gespraech = Some("/var/lib/wb/protokoll".into())),
        schutz
    );
    assert_eq!(
        mit(&|b| b.zustand.gespraech = Some("/var/lib".into())),
        schutz
    );
    let zustand = Err(Fehler::Ueberlappt("state folder overlaps another mount"));
    assert_eq!(
        mit(&|b| b.zustand.gespraech = Some("/srv/arbeit/p/g".into())),
        zustand
    );
    assert_eq!(
        mit(&|b| {
            b.programmordner.push("/srv/werkzeug".into());
            b.zustand.gespraech = Some("/srv/werkzeug/g".into());
        }),
        zustand
    );
    let beide = Err(Fehler::Ueberlappt(
        "conversation folder overlaps the state folder",
    ));
    assert_eq!(
        mit(&|b| b.zustand.gespraech = Some("/var/tmp/z/s-1".into())),
        beide
    );
    assert_eq!(
        mit(&|b| b.zustand.gespraech = Some("/var/tmp/z/s-1/g".into())),
        beide
    );
    assert_eq!(
        mit(&|b| b.zustand.gespraech = Some("/var/tmp/z".into())),
        beide
    );
    // a read-only file never lies in it, and no secret segment
    assert_eq!(
        mit(&|b| b.zustand.gespraech = Some("/var/tmp/d".into())),
        Err(Fehler::Ueberlappt(
            "a read-only file lies in a folder the harness can write"
        ))
    );
    assert_eq!(
        mit(&|b| b.zustand.gespraech = Some("/var/tmp/.aws/g".into())),
        Err(Fehler::Verboten("path with a secret segment"))
    );
    assert_eq!(
        mit(&|b| b.zustand.gespraech = Some("/var/tmp/k/s-1".into())),
        Err(Fehler::Ueberlappt("socket lies inside a mounted folder"))
    );
}

fn opencode_muster() -> Beschreibung {
    let mut b = pi_muster();
    b.harness = HARNESS_OPENCODE.to_owned();
    OPENCODE_ZUSTAND.clone_into(&mut b.zustand.name);
    b.dateien = vec![crate::Datei {
        quelle: PathBuf::from("/var/tmp/d/s-1/opencode.json"),
        ziel: gast_pfad(&b.heim, ".opencode-sitzung/config/opencode/opencode.json"),
    }];
    b.zustand.gespraech = Some(PathBuf::from("/var/lib/wb/gespraeche/s-1/zustand"));
    b.argv = worte("/srv/bin/opencode --model wb-lokal/m");
    b
}

#[test]
fn opencode_gets_its_fixed_variables_its_folders_its_file_and_its_conversation() {
    let b = opencode_muster();
    let heim = b.heim.to_string_lossy().into_owned();
    let a = bauen(&b).expect("builds").argumente();
    // the switches the measurement with opencode 1.19.5 needs (contract 1): without the first a file in the working folder
    // redirects the endpoint, without the second a plugin in the home runs, without the last the snapshot passes on
    for pflicht in [
        "--setenv OPENCODE_DISABLE_PROJECT_CONFIG 1",
        "--setenv OPENCODE_PURE 1",
        "--setenv OPENCODE_DISABLE_CLAUDE_CODE 1",
        "--setenv OPENCODE_DISABLE_EXTERNAL_SKILLS 1",
        "--setenv OPENCODE_DISABLE_AUTOUPDATE 1",
        "--setenv OPENCODE_DISABLE_MODELS_FETCH 1",
        "--setenv OPENCODE_DISABLE_LSP_DOWNLOAD 1",
        "--setenv OPENCODE_DB gespraech/opencode.db",
    ] {
        assert!(folge(&a, pflicht).is_some(), "{pflicht}");
    }
    assert_eq!(OPENCODE_UMGEBUNG.len(), 8);
    for (name, wert) in OPENCODE_UMGEBUNG {
        assert!(
            folge(&a, &format!("--setenv {name} {wert}")).is_some(),
            "{name}"
        );
    }
    for (name, ordner) in OPENCODE_ORDNER {
        assert!(
            folge(
                &a,
                &format!("--setenv {name} {heim}/.opencode-sitzung/{ordner}")
            )
            .is_some(),
            "{name}"
        );
    }
    let zustand = folge(
        &a,
        &format!("--bind /var/tmp/z/s-1 {heim}/.opencode-sitzung"),
    )
    .expect("state folder");
    let gespraech = folge(
        &a,
        &format!(
            "--bind /var/lib/wb/gespraeche/s-1/zustand {heim}/.opencode-sitzung/data/opencode/gespraech"
        ),
    )
    .expect("only the folder of the database passes on");
    let datei = folge(
        &a,
        &format!(
            "--ro-bind /var/tmp/d/s-1/opencode.json {heim}/.opencode-sitzung/config/opencode/opencode.json"
        ),
    )
    .expect("the file of the installation, read-only");
    assert!(zustand < gespraech && gespraech < datei, "{a:?}");
    // the snapshot of opencode (git with its own configuration) never comes from the folder of the conversation
    // (the word in the value of `OPENCODE_CONFIG_CONTENT` only switches it off)
    assert!(
        !a.iter()
            .any(|x| x.starts_with('/') && x.contains("snapshot"))
    );
    // no other harness gets a variable of opencode, and opencode gets none of pi
    for b in [muster(), pi_muster(), cloud_muster(Verteilung::Ubuntu)] {
        let a = bauen(&b).expect("builds").argumente();
        assert!(
            !a.iter()
                .any(|x| x.starts_with("OPENCODE_") || x.starts_with("XDG_")),
            "{}",
            b.harness
        );
    }
    assert!(!a.iter().any(|x| x.starts_with("PI_")));
}

#[test]
fn the_environment_of_opencode_is_refused_with_any_other_value_or_for_another_harness() {
    let gut = kopf(&opencode_muster());
    assert_eq!(umgebung_pruefen(&gut, "opencode"), Ok(()));
    for fremd in ["pi", "claude", "copilot"] {
        assert_eq!(
            umgebung_pruefen(&gut, fremd),
            Err(Fehler::Verboten("variable of another harness")),
            "{fremd}"
        );
    }
    let heim = opencode_muster().heim.to_string_lossy().into_owned();
    let einsetzen = |name: &str, wert: &str| {
        let mut k = gut.clone();
        let i = k.iter().position(|x| x == "--chdir").expect("--chdir");
        k.splice(
            i..i,
            [String::from("--setenv"), name.to_owned(), wert.to_owned()],
        );
        k
    };
    for (name, wert) in [
        ("OPENCODE_DISABLE_PROJECT_CONFIG", "0"),
        ("OPENCODE_PURE", ""),
        ("OPENCODE_DB", "/srv/fremd/opencode.db"),
        ("OPENCODE_DISABLE_CLAUDE_CODE", "false"),
    ] {
        assert_eq!(
            umgebung_pruefen(&einsetzen(name, wert), "opencode"),
            Err(Fehler::Verboten("cloud variable with a value of its own")),
            "{name}={wert}"
        );
    }
    for (name, wert) in [
        ("XDG_CONFIG_HOME", format!("{heim}/.config")),
        ("XDG_DATA_HOME", format!("{heim}/.opencode-sitzung/daten")),
        ("XDG_STATE_HOME", "/srv/fremd".to_owned()),
        ("XDG_CACHE_HOME", String::new()),
    ] {
        assert_eq!(
            umgebung_pruefen(&einsetzen(name, &wert), "opencode"),
            Err(Fehler::Verboten(
                "folder of opencode outside its state folder"
            )),
            "{name}={wert}"
        );
    }
    // a variable outside the list stays refused for opencode too
    assert_eq!(
        umgebung_pruefen(&einsetzen("OPENCODE_CONFIG", "/srv/x.json"), "opencode"),
        Err(Fehler::Verboten("variable outside the allow list"))
    );
}

#[test]
fn opencode_has_one_state_folder_and_one_place_for_its_file() {
    let ungueltig = Fehler::BeschreibungUngueltig;
    let mut b = opencode_muster();
    ".opencode".clone_into(&mut b.zustand.name);
    assert_eq!(
        bauen(&b).err(),
        Some(ungueltig("zustand.name (opencode has a fixed one)"))
    );
    let mut b = opencode_muster();
    b.dateien[0].ziel = gast_pfad(&b.heim, ".config/opencode/opencode.json");
    assert_eq!(
        bauen(&b).err(),
        Some(ungueltig("dateien.ziel (not a fixed place of the harness)"))
    );
    // the place of the file of opencode is no place of pi
    let mut p = pi_muster();
    p.dateien[0].ziel = gast_pfad(&p.heim, ".opencode-sitzung/config/opencode/opencode.json");
    assert_eq!(
        bauen(&p).err(),
        Some(ungueltig("dateien.ziel (not a fixed place of the harness)"))
    );
}

#[test]
fn the_folders_of_opencode_follow_the_home_wherever_it_stands_in_the_list() {
    // another variable before `HOME`: the check still takes the home from `HOME` and nothing else
    let mut k = kopf(&opencode_muster());
    let i = k.iter().position(|x| x == "--setenv").expect("--setenv");
    k.splice(
        i..i,
        [
            String::from("--setenv"),
            "LANG".to_owned(),
            "C.UTF-8".to_owned(),
        ],
    );
    assert_eq!(umgebung_pruefen(&k, "opencode"), Ok(()));
}

// --- uid 0 for copilot, the data files and the read-only end (decision of the orchestrator, 04.12.2026) ---

const POLICY: &str = "/etc/github-copilot/policy.d/wb-gate.json";
const OC_KONFIG: &str = "/etc/opencode/opencode.json";

fn mit_policy() -> Beschreibung {
    let mut b = cloud_muster(Verteilung::Ubuntu);
    b.daten = vec![crate::Daten {
        quelle: PathBuf::from("/usr/lib/werkbank/gate/copilot.json"),
        ziel: PathBuf::from(POLICY),
    }];
    b
}

fn mit_huelle() -> Beschreibung {
    let mut b = opencode_muster();
    b.daten = vec![crate::Daten {
        quelle: PathBuf::from("/usr/lib/werkbank/gate/opencode.json"),
        ziel: PathBuf::from(OC_KONFIG),
    }];
    b.dateien.push(crate::Datei {
        quelle: PathBuf::from("/var/tmp/d/s-1/package-lock.json"),
        ziel: gast_pfad(&b.heim, OPENCODE_SPERRE),
    });
    b
}

#[test]
fn opencode_with_the_shell_gets_its_lock_file_and_an_empty_node_modules_and_without_neither() {
    let b = mit_huelle();
    let heim = b.heim.to_string_lossy().into_owned();
    let a = bauen(&b).expect("builds").argumente();
    let sperre = format!(
        "--ro-bind /var/tmp/d/s-1/package-lock.json {heim}/.opencode-sitzung/config/opencode/package-lock.json"
    );
    let module =
        format!("--perms 0700 --dir {heim}/.opencode-sitzung/config/opencode/node_modules");
    assert!(folge(&a, &sperre).is_some(), "{a:?}");
    assert!(folge(&a, &module).is_some(), "{a:?}");
    // after the files, before the read-only end
    assert!(folge(&a, &sperre) < folge(&a, &module));
    assert!(folge(&a, &module) < folge(&a, "--remount-ro /dev"));
    let a = bauen(&opencode_muster()).expect("builds").argumente();
    assert!(
        !a.iter()
            .any(|x| x.ends_with("/node_modules") || x.ends_with("/package-lock.json"))
    );
}

#[test]
fn the_lock_file_of_opencode_stands_only_and_always_with_the_shell() {
    let ungueltig = || {
        Fehler::BeschreibungUngueltig(
            "dateien: the lock file of opencode only and always with the shell",
        )
    };
    // the shell without the lock file
    let mut b = mit_huelle();
    b.dateien.pop();
    assert_eq!(bauen(&b).map(|_| ()), Err(ungueltig()));
    // the lock file without the shell
    let mut b = mit_huelle();
    b.daten.clear();
    assert_eq!(bauen(&b).map(|_| ()), Err(ungueltig()));
    // the lock file is no place of another harness
    let mut b = pi_muster();
    b.dateien.push(crate::Datei {
        quelle: PathBuf::from("/var/tmp/d/s-1/package-lock.json"),
        ziel: gast_pfad(&b.heim, OPENCODE_SPERRE),
    });
    assert_eq!(
        bauen(&b).map(|_| ()),
        Err(Fehler::BeschreibungUngueltig(
            "dateien.ziel (not a fixed place of the harness)"
        ))
    );
}

#[test]
fn the_check_of_the_text_wants_node_modules_with_mode_0700_exactly_with_the_shell() {
    let b = mit_huelle();
    let heim = b.heim.to_string_lossy().into_owned();
    let k = kopf(&b);
    let pruef = |k: &[String]| pruefen_als(k, "opencode");
    assert_eq!(pruef(&k), Ok(()));
    let module =
        format!("--perms 0700 --dir {heim}/.opencode-sitzung/config/opencode/node_modules");
    let fehlt = Err(Fehler::Verboten(
        "node_modules of opencode only and always with the shell",
    ));
    let fremd = Err(Fehler::Verboten(
        "folder below the home other than node_modules of opencode",
    ));
    // without the folder
    assert_eq!(pruef(&kopf_ersetzt(&k, &module, "")), fehlt);
    // another mode
    assert_eq!(
        pruef(&kopf_ersetzt(&k, &module, &module.replace("0700", "0755"))),
        fremd
    );
    // another folder below the home
    assert_eq!(
        pruef(&kopf_ersetzt(
            &k,
            &module,
            &module.replace("node_modules", "andere")
        )),
        fremd
    );
    // without the shell: the folder is refused
    let ohne = kopf(&opencode_muster());
    assert_eq!(pruef(&ohne), Ok(()));
    let mit = kopf_ersetzt(
        &ohne,
        "--remount-ro /dev",
        &format!("{module} --remount-ro /dev"),
    );
    assert_eq!(pruef(&mit), fehlt);
}

#[test]
fn node_modules_needs_perms_0700_right_before_it_also_at_the_start_of_the_text() {
    let heim = Path::new("/home/u");
    let module = text(&gast_pfad(heim, OPENCODE_MODULE));
    let huelle = format!("--ro-bind-data 6 {OPENCODE_KONFIG_ZIEL}");
    let pruef = |t: &str| module_pruefen(&worte(t), heim);
    let fremd = Err(Fehler::Verboten(
        "folder below the home other than node_modules of opencode",
    ));
    // the mode right before the folder, after the shell and as the first words of the text
    assert_eq!(
        pruef(&format!("{huelle} --perms 0700 --dir {module}")),
        Ok(())
    );
    assert_eq!(
        pruef(&format!("--perms 0700 --dir {module} {huelle}")),
        Ok(())
    );
    // the folder as the first words, without any mode before it
    assert_eq!(pruef(&format!("--dir {module} {huelle}")), fremd);
    assert_eq!(pruef(&format!("x --dir {module} {huelle}")), fremd);
    // `0700` before the folder, but not as the value of `--perms`
    assert_eq!(
        pruef(&format!("{huelle} --chmod 0700 --dir {module}")),
        fremd
    );
}

fn alle_muster() -> [Beschreibung; 6] {
    [
        muster(),
        pi_muster(),
        opencode_muster(),
        cloud_muster(Verteilung::Arch),
        mit_policy(),
        mit_huelle(),
    ]
}

/// `kopf` with the words of `alt` (one run) replaced by those of `neu`.
fn kopf_ersetzt(k: &[String], alt: &str, neu: &str) -> Vec<String> {
    let alt = worte(alt);
    let i = k
        .windows(alt.len())
        .position(|w| w == alt.as_slice())
        .unwrap_or_else(|| panic!("{alt:?} not in {k:?}"));
    let mut neu_k = k.to_vec();
    neu_k.splice(i..i + alt.len(), worte(neu));
    neu_k
}

fn pruefen_als(k: &[String], harness: &str) -> Result<(), Fehler> {
    kopf_pruefen(k, Path::new("/home/u"), harness, 1000, &[])
}

#[test]
fn copilot_runs_as_uid_0_without_any_capability_and_no_other_harness_does() {
    for b in [cloud_muster(Verteilung::Ubuntu), mit_policy()] {
        let a = bauen(&b).expect("builds").argumente();
        let uid = folge(&a, "--uid 0 --gid 0").expect("uid 0 and gid 0");
        // the capability sets stay empty and no further namespace can be made: both are required for every profile
        assert!(folge(&a, "--cap-drop ALL").is_some_and(|c| c < uid));
        assert!(folge(&a, "--disable-userns").is_some());
    }
    for b in [muster(), pi_muster(), opencode_muster(), mit_huelle()] {
        let a = bauen(&b).expect("builds").argumente();
        assert!(
            !a.iter().any(|x| x == "--uid" || x == "--gid"),
            "{}",
            b.harness
        );
    }
    assert_eq!(WURZEL_HARNESS, ["copilot"]);
}

#[test]
fn the_profile_of_copilot_without_uid_0_or_gid_0_is_refused() {
    let gut = kopf(&cloud_muster(Verteilung::Ubuntu));
    assert_eq!(wurzel_pruefen(&gut, "copilot"), Ok(()));
    let fehlt = Err(Fehler::Verboten("profile of copilot lacks uid 0 or gid 0"));
    for (alt, neu) in [
        ("--uid 0 --gid 0", "--gid 0"),
        ("--uid 0 --gid 0", "--uid 0"),
        ("--uid 0 --gid 0", ""),
    ] {
        assert_eq!(
            wurzel_pruefen(&kopf_ersetzt(&gut, alt, neu), "copilot"),
            fehlt,
            "{neu}"
        );
    }
    // the other harnesses need neither
    for b in [muster(), pi_muster(), opencode_muster()] {
        assert_eq!(
            wurzel_pruefen(&kopf(&b), &b.harness),
            Ok(()),
            "{}",
            b.harness
        );
    }
}

#[test]
fn uid_and_gid_stand_only_with_0_and_only_for_copilot() {
    let falsch = Err(Fehler::Verboten(
        "user or group switch outside the profile of copilot",
    ));
    let copilot = kopf(&cloud_muster(Verteilung::Ubuntu));
    assert_eq!(benutzer_pruefen(&copilot, "copilot"), Ok(()));
    for (alt, neu) in [
        ("--uid 0", "--uid 1000"),
        ("--gid 0", "--gid 100"),
        ("--uid 0", "--uid 00"),
    ] {
        let k = kopf_ersetzt(&copilot, alt, neu);
        assert_eq!(benutzer_pruefen(&k, "copilot"), falsch, "{neu}");
        assert_eq!(pruefen_als(&k, "copilot"), falsch, "{neu}");
    }
    for harness in ["claude", "pi", "opencode"] {
        assert_eq!(benutzer_pruefen(&copilot, harness), falsch, "{harness}");
    }
    let mut ohne_wert = copilot.clone();
    let i = ohne_wert
        .iter()
        .position(|x| x == "--chdir")
        .expect("--chdir");
    ohne_wert.truncate(i);
    ohne_wert.push("--uid".to_owned());
    assert_eq!(benutzer_pruefen(&ohne_wert, "copilot"), falsch);
}

#[test]
fn every_profile_ends_its_mounts_with_dev_run_and_the_root_read_only() {
    assert_eq!(NUR_LESEND, ["/dev", "/run", "/"]);
    for b in alle_muster() {
        let a = bauen(&b).expect("builds").argumente();
        let ende =
            folge(&a, "--remount-ro /dev --remount-ro /run --remount-ro /").expect("read-only end");
        // nothing that mounts or makes stands after it; the environment and the working folder follow
        assert!(
            !a[ende..].iter().any(|x| BAUEND.contains(&x.as_str())),
            "{}",
            b.harness
        );
        assert!(
            folge(&a, "--setenv HOME").is_some_and(|h| h > ende),
            "{}",
            b.harness
        );
        // opencode has one more: its empty folder of settings below the home, long before the end; copilot as well: its
        // empty folder of versions; opencode and pi one more each for their read-only folder of configuration
        let eigene = usize::from(b.harness == HARNESS_OPENCODE || b.harness == HARNESS_COPILOT)
            + konfig_masken(&b.harness).count();
        assert_eq!(
            a.iter().filter(|x| *x == "--remount-ro").count(),
            3 + eigene,
            "{}",
            b.harness
        );
    }
}

// --- the folder of settings of opencode below the home (decision of the orchestrator, 08.12.2026) ---

/// The part of the folder of settings of opencode in a profile with the home `/home/u` (after its `--size`).
const OC_HEIM: &str = "--perms 0500 --tmpfs /home/u/.opencode --symlink /dev/null /home/u/.opencode/.gitignore \
                       --remount-ro /home/u/.opencode";

#[test]
fn opencode_gets_a_read_only_dot_opencode_with_only_its_link_right_after_the_home() {
    for b in [opencode_muster(), mit_huelle()] {
        let a = bauen(&b).expect("builds").argumente();
        let heim = b.heim.to_string_lossy().into_owned();
        assert_eq!(heim, "/home/u");
        let teil = format!("--size 16777216 --perms 0700 --tmpfs {heim} --size 16777216 {OC_HEIM}");
        let stelle = folge(&a, &teil).expect("right after the tmpfs of the home");
        // before every other mount below the home, and only these three words name the folder
        let zustand = folge(
            &a,
            &format!("--bind /var/tmp/z/s-1 {heim}/.opencode-sitzung"),
        )
        .expect("state folder");
        assert!(stelle < zustand, "{a:?}");
        let ordner = format!("{heim}/.opencode");
        assert_eq!(
            a.iter()
                .filter(|x| Path::new(x.as_str()).starts_with(&ordner))
                .count(),
            3,
            "{a:?}"
        );
        assert_eq!(
            kopf_pruefen(&kopf(&b), &b.heim, "opencode", 1000, &[]),
            Ok(())
        );
    }
    // no other harness gets it
    for b in [
        muster(),
        pi_muster(),
        cloud_muster(Verteilung::Ubuntu),
        mit_policy(),
    ] {
        let a = bauen(&b).expect("builds").argumente();
        assert!(
            !a.iter()
                .any(|x| Path::new(x.as_str()).starts_with("/home/u/.opencode")),
            "{}",
            b.harness
        );
    }
}

#[test]
fn the_check_of_the_text_wants_the_read_only_dot_opencode_of_opencode() {
    let k = kopf(&opencode_muster());
    let pruef = |k: &[String]| pruefen_als(k, "opencode");
    assert_eq!(pruef(&k), Ok(()));
    let fehlt = Err(Fehler::Verboten(
        "profile of opencode lacks its empty read-only .opencode",
    ));
    let genannt = Err(Fehler::Verboten(
        "a word of the profile names the .opencode of opencode",
    ));
    // the part without one of its pieces, with another mode or another link, or in another order: a word that names
    // the folder outside the whole part, or no part at all
    for neu in [
        "",
        "--perms 0500 --tmpfs /home/u/.opencode --symlink /dev/null /home/u/.opencode/.gitignore",
        "--perms 0500 --tmpfs /home/u/.opencode --remount-ro /home/u/.opencode",
        "--symlink /dev/null /home/u/.opencode/.gitignore --remount-ro /home/u/.opencode",
        "--perms 0700 --tmpfs /home/u/.opencode --symlink /dev/null /home/u/.opencode/.gitignore \
         --remount-ro /home/u/.opencode",
        "--perms 0500 --tmpfs /home/u/.opencode --symlink /srv/x /home/u/.opencode/.gitignore \
         --remount-ro /home/u/.opencode",
        "--perms 0500 --tmpfs /home/u/.opencode --remount-ro /home/u/.opencode --symlink /dev/null \
         /home/u/.opencode/.gitignore",
    ] {
        let k2 = kopf_ersetzt(&k, OC_HEIM, neu);
        let r = pruef(&k2);
        assert!(r == fehlt || r == genannt, "{neu}: {r:?}");
        assert_ne!(r, Ok(()), "{neu}");
    }
    // twice
    assert_eq!(
        pruef(&kopf_ersetzt(&k, OC_HEIM, &format!("{OC_HEIM} {OC_HEIM}"))),
        fehlt
    );
    // before the tmpfs of the home, which would hide it
    let heim = "--size 16777216 --perms 0700 --tmpfs /home/u";
    let k2 = kopf_ersetzt(&k, &format!("{heim} --size 16777216 {OC_HEIM}"), "");
    let k2 = kopf_ersetzt(
        &k2,
        "--perms 0700 --dir /run/user/1000",
        &format!("--perms 0700 --dir /run/user/1000 --size 16777216 {OC_HEIM} {heim}"),
    );
    assert_eq!(pruef(&k2), fehlt);
    // any other word at or below the folder: a bind of the working folder there, a file, a link, a folder, a variable
    for zusatz in [
        "--bind /home/u/.opencode /home/u/.opencode",
        "--bind /srv/a /home/u/.opencode/x",
        "--ro-bind /srv/opencode.json /home/u/.opencode/opencode.json",
        "--symlink /srv/x /home/u/.opencode/opencode.json",
        "--tmpfs /home/u/.opencode",
        "--remount-ro /home/u/.opencode",
        "--setenv OPENCODE_CONFIG_DIR /home/u/.opencode",
    ] {
        let k2 = kopf_ersetzt(&k, OC_HEIM, &format!("{OC_HEIM} {zusatz}"));
        assert_eq!(pruef(&k2), genannt, "{zusatz}");
    }
    // a name that only begins like it is another folder
    let k2 = kopf_ersetzt(
        &k,
        OC_HEIM,
        &format!("{OC_HEIM} --tmpfs /home/u/.opencode2"),
    );
    assert_eq!(pruef(&k2), Ok(()));
    // for another harness the remount of that place is no part of the read-only end
    let p = kopf(&pi_muster());
    let p2 = kopf_ersetzt(
        &p,
        "--remount-ro /dev",
        &format!("--size 16777216 {OC_HEIM} --remount-ro /dev"),
    );
    assert_eq!(
        pruefen_als(&p2, "pi"),
        Err(Fehler::Verboten(
            "profile lacks the read-only root at its end"
        ))
    );
}

#[test]
fn the_check_of_the_text_wants_the_read_only_end_once_in_its_order() {
    let gut = kopf(&muster());
    let ende = "--remount-ro /dev --remount-ro /run --remount-ro /";
    let fehlt = Err(Fehler::Verboten(
        "profile lacks the read-only root at its end",
    ));
    for neu in [
        "--remount-ro /dev --remount-ro /run",
        "--remount-ro /run --remount-ro /",
        "--remount-ro /dev --remount-ro /",
        "--remount-ro / --remount-ro /dev --remount-ro /run",
        "--remount-ro /dev --remount-ro /run --remount-ro / --remount-ro /",
        "--remount-ro /dev --remount-ro /run --remount-ro /usr",
        "",
    ] {
        assert_eq!(kopf_gut(&kopf_ersetzt(&gut, ende, neu)), fehlt, "{neu}");
    }
    let nach = Err(Fehler::Verboten("a mount after the read-only root"));
    for zusatz in [
        "--tmpfs /srv/x",
        "--dir /etc/x",
        "--bind /srv/a /srv/a",
        "--ro-bind /srv/a /srv/a",
        "--symlink usr/bin /x",
        "--proc /p",
        "--dev /d",
        "--mqueue /m",
        "--chmod 0777 /tmp",
        "--overlay-src /a",
        "--tmp-overlay /b",
    ] {
        let k = kopf_ersetzt(&gut, ende, &format!("{ende} {zusatz}"));
        assert_eq!(kopf_gut(&k), nach, "{zusatz}");
        // the same switch before the read-only end is no fault of this check
        let k = kopf_ersetzt(&gut, ende, &format!("{zusatz} {ende}"));
        assert_ne!(kopf_gut(&k), nach, "{zusatz}");
    }
    // a data file after the end is refused as well (in the profile of copilot, where it may stand)
    let c = kopf(&mit_policy());
    let k = kopf_ersetzt(
        &c,
        &format!("--perms 0644 --ro-bind-data 6 {POLICY} {ende}"),
        &format!("{ende} --perms 0644 --ro-bind-data 6 {POLICY}"),
    );
    assert_eq!(pruefen_als(&k, "copilot"), nach);
}

#[test]
fn the_switches_of_another_descriptor_are_forbidden() {
    let gut = kopf(&muster());
    for verboten in [
        "--bind-data",
        "--file",
        "--args",
        "--bind-fd",
        "--ro-bind-fd",
    ] {
        assert!(VERBOTEN.contains(&verboten), "{verboten}");
        let k = kopf_ersetzt(&gut, "--chdir", &format!("{verboten} 7 /x --chdir"));
        assert_eq!(
            kopf_gut(&k),
            Err(Fehler::Verboten("profile carries a forbidden switch")),
            "{verboten}"
        );
    }
}

#[test]
fn a_data_file_is_bound_with_mode_0644_from_its_descriptor_before_the_read_only_end() {
    let a = bauen(&mit_policy()).expect("builds").argumente();
    let daten = folge(&a, &format!("--perms 0644 --ro-bind-data 6 {POLICY}")).expect("the policy");
    let ende = folge(&a, "--remount-ro /dev").expect("end");
    let bundle = folge(&a, "--ro-bind /var/tmp/k/s-1/bundle.pem").expect("bundle");
    assert!(bundle < daten && daten < ende, "{a:?}");
    // the source never stands in the list: only its content passes, on the descriptor
    assert!(!a.iter().any(|x| x.contains("/usr/lib/werkbank/gate")));
    let a = bauen(&mit_huelle()).expect("builds").argumente();
    assert!(folge(&a, &format!("--perms 0644 --ro-bind-data 6 {OC_KONFIG}")).is_some());
    // a second file takes the next descriptor
    assert_eq!(DATEN_ZIELE.len(), 4);
    assert_eq!(DATEN_FD, 6);
    let k = vec![
        "--perms".to_owned(),
        "0644".to_owned(),
        "--ro-bind-data".to_owned(),
        "6".to_owned(),
        POLICY.to_owned(),
        "--perms".to_owned(),
        "0644".to_owned(),
        "--ro-bind-data".to_owned(),
        "7".to_owned(),
        POLICY.to_owned(),
    ];
    assert_eq!(daten_text_pruefen(&k, "copilot"), Ok(()));
    assert_eq!(
        daten_text_pruefen(&k[5..], "copilot"),
        Err(Fehler::Verboten("data file on another descriptor"))
    );
    assert_eq!(
        daten_text_pruefen(&k, "zwei"),
        Err(Fehler::Verboten("data file at another place"))
    );
}

/// The list of the tool cell reads its own descriptor ([`crate::profil_zelle::ZELLE_FD`], above the channel of the mark)
/// wherever it stands, and it takes no number of the data files: two data files of copilot keep 6 and 7 around it.
#[test]
fn the_list_of_the_cell_reads_its_own_descriptor_beside_the_data_files() {
    let zelle = crate::profil_zelle::ZELLE_FD.to_string();
    let teil = |fd: &str, ziel: &str| -> Vec<String> {
        ["--perms", "0644", "--ro-bind-data", fd, ziel]
            .iter()
            .map(|t| (*t).to_owned())
            .collect()
    };
    let liste = crate::zelle::ZELLE_VERBOTEN;
    let k = [teil("6", POLICY), teil(&zelle, liste), teil("7", POLICY)].concat();
    assert_eq!(daten_text_pruefen(&k, "copilot"), Ok(()));
    assert_eq!(daten_text_pruefen(&teil(&zelle, liste), "claude"), Ok(()));
    for falsch in ["6", "8"] {
        assert_eq!(
            daten_text_pruefen(
                &[teil("6", POLICY), teil(falsch, liste)].concat(),
                "copilot"
            ),
            Err(Fehler::Verboten("data file on another descriptor")),
            "{falsch}"
        );
    }
    // a data file of the harness does not take the descriptor of the list
    assert_eq!(
        daten_text_pruefen(&teil(&zelle, POLICY), "copilot"),
        Err(Fehler::Verboten("data file on another descriptor"))
    );
}

#[test]
fn the_check_of_the_text_refuses_a_data_file_without_its_mode_descriptor_or_place() {
    let gut = kopf(&mit_policy());
    let alt = format!("--perms 0644 --ro-bind-data 6 {POLICY}");
    assert_eq!(pruefen_als(&gut, "copilot"), Ok(()));
    for (neu, grund) in [
        (
            format!("--ro-bind-data 6 {POLICY}"),
            "data file without mode 0644",
        ),
        (
            format!("--perms 0666 --ro-bind-data 6 {POLICY}"),
            "data file without mode 0644",
        ),
        (
            format!("--size 0644 --ro-bind-data 6 {POLICY}"),
            "data file without mode 0644",
        ),
        (
            format!("--perms 0644 --ro-bind-data 7 {POLICY}"),
            "data file on another descriptor",
        ),
        (
            format!("--perms 0644 --ro-bind-data 5 {POLICY}"),
            "data file on another descriptor",
        ),
        (
            "--perms 0644 --ro-bind-data 6 /etc/github-copilot/policy.d/zweit.json".to_owned(),
            "data file at another place",
        ),
        (
            format!("--perms 0644 --ro-bind-data 6 {OC_KONFIG}"),
            "data file at another place",
        ),
    ] {
        assert_eq!(
            pruefen_als(&kopf_ersetzt(&gut, &alt, &neu), "copilot"),
            Err(Fehler::Verboten(grund)),
            "{neu}"
        );
    }
    // the place of copilot is no place of opencode, and the reverse
    assert_eq!(
        daten_text_pruefen(
            &worte(&format!("--perms 0644 --ro-bind-data 6 {POLICY}")),
            "opencode"
        ),
        Err(Fehler::Verboten("data file at another place"))
    );
    assert_eq!(
        daten_text_pruefen(
            &worte(&format!("--perms 0644 --ro-bind-data 6 {OC_KONFIG}")),
            "opencode"
        ),
        Ok(())
    );
    // a switch at the very start or at the very end of the list
    assert_eq!(
        daten_text_pruefen(&worte("--ro-bind-data 6"), "copilot"),
        Err(Fehler::Verboten("data file without a place"))
    );
    assert_eq!(
        daten_text_pruefen(
            &worte(&format!("0644 --ro-bind-data 6 {POLICY}")),
            "copilot"
        ),
        Err(Fehler::Verboten("data file without mode 0644"))
    );
}

#[test]
fn a_data_file_has_a_fixed_place_of_its_harness_and_a_source_outside_the_writable_folders() {
    let ungueltig = Fehler::BeschreibungUngueltig;
    let mut b = mit_policy();
    b.daten[0].ziel = PathBuf::from(OC_KONFIG);
    assert_eq!(
        bauen(&b).err(),
        Some(ungueltig("daten.ziel (not a fixed place of the harness)"))
    );
    let mut b = mit_policy();
    b.daten.push(b.daten[0].clone());
    assert_eq!(bauen(&b).err(), Some(ungueltig("daten.ziel twice")));
    let mut b = mit_policy();
    b.daten[0].quelle = PathBuf::from("/usr/lib/werkbank/../gate/copilot.json");
    assert_eq!(bauen(&b).err(), Some(ungueltig("daten.quelle")));
    for harness_muster in [muster(), pi_muster()] {
        let mut b = harness_muster;
        b.daten = mit_policy().daten;
        assert_eq!(
            bauen(&b).err(),
            Some(ungueltig("daten.ziel (not a fixed place of the harness)")),
            "{}",
            b.harness
        );
    }
    // the source lies in no folder the harness can write, and carries no secret segment
    for quelle in ["/srv/arbeit/p/policy.json", "/var/tmp/z/s-1/policy.json"] {
        let mut b = mit_policy();
        b.daten[0].quelle = PathBuf::from(quelle);
        assert_eq!(
            bauen(&b).err(),
            Some(Fehler::Ueberlappt(
                "a read-only file lies in a folder the harness can write"
            )),
            "{quelle}"
        );
    }
    let mut b = mit_policy();
    b.daten[0].quelle = PathBuf::from("/srv/geheim/.ssh/policy.json");
    assert!(matches!(bauen(&b), Err(Fehler::Verboten(_))));
}

#[test]
fn opencode_keeps_pure_without_the_shell_and_drops_it_only_with_the_shell() {
    let ohne = bauen(&opencode_muster()).expect("builds").argumente();
    assert!(folge(&ohne, "--setenv OPENCODE_PURE 1").is_some());
    assert!(!ohne.iter().any(|x| x == "--ro-bind-data"));
    let mit = bauen(&mit_huelle()).expect("builds").argumente();
    assert!(!mit.iter().any(|x| x == "OPENCODE_PURE"), "{mit:?}");
    // the other fixed variables stay, the switch of the working folder above all
    for (name, wert) in OPENCODE_UMGEBUNG {
        assert!(
            folge(&mit, &format!("--setenv {name} {wert}")).is_some(),
            "{name}"
        );
    }
    assert!(folge(&mit, "--setenv OPENCODE_DISABLE_PROJECT_CONFIG 1").is_some());
    // the text check: PURE in the run with the shell is refused
    let mut k = kopf(&mit_huelle());
    let i = k.iter().position(|x| x == "--chdir").expect("--chdir");
    k.splice(i..i, worte("--setenv OPENCODE_PURE 1"));
    assert_eq!(
        umgebung_pruefen(&k, "opencode"),
        Err(Fehler::Verboten(
            "OPENCODE_PURE in the run with the shell of the gate"
        ))
    );
    // only a data file at the place of the configuration is the shell: another data place or a plain bind of the place
    // keeps the run without the shell, and PURE stays allowed there
    for zusatz in [
        "--ro-bind-data 7 /etc/github-copilot/policy.d/wb-gate.json",
        "--ro-bind /usr/lib/werkbank/gate/opencode.json /etc/opencode/opencode.json",
    ] {
        let mut k = kopf(&opencode_muster());
        let i = k.iter().position(|x| x == "--chdir").expect("--chdir");
        k.splice(i..i, worte(zusatz));
        assert_eq!(umgebung_pruefen(&k, "opencode"), Ok(()), "{zusatz}");
    }
    assert_eq!(OPENCODE_PURE, ("OPENCODE_PURE", "1"));
    assert_eq!(OPENCODE_KONFIG_ZIEL, OC_KONFIG);
}

#[test]
fn every_fixed_variable_of_opencode_is_required() {
    let fehlt = Err(Fehler::Verboten("a fixed variable of opencode is missing"));
    for (b, mit_pure) in [(opencode_muster(), true), (mit_huelle(), false)] {
        let gut = kopf(&b);
        assert_eq!(umgebung_pruefen(&gut, "opencode"), Ok(()));
        let mut namen: Vec<&str> = OPENCODE_UMGEBUNG
            .iter()
            .chain(OPENCODE_ORDNER.iter())
            .map(|(n, _)| *n)
            .collect();
        if mit_pure {
            namen.push("OPENCODE_PURE");
        }
        assert_eq!(namen.len(), if mit_pure { 13 } else { 12 });
        for name in namen {
            let i = gut
                .windows(2)
                .position(|w| w[0] == "--setenv" && w[1] == name)
                .expect("set");
            let mut k = gut.clone();
            k.drain(i..i + 3);
            assert_eq!(umgebung_pruefen(&k, "opencode"), fehlt, "{name}");
        }
    }
    // the other harnesses need none of them
    for b in [muster(), pi_muster(), cloud_muster(Verteilung::Ubuntu)] {
        assert_eq!(
            umgebung_pruefen(&kopf(&b), &b.harness),
            Ok(()),
            "{}",
            b.harness
        );
    }
}

// --- the read-only folders of configuration (KONFIG_MASKEN): XDG_CONFIG_HOME of opencode, the programs of pi ---

const OC_MASKE: &str = "/home/u/.opencode-sitzung/config";
const PI_MASKE: &str = "/home/u/.pi/agent/bin";
const OC_BIN: &str = "/home/u/.opencode-sitzung/cache/opencode/bin";

/// pi with its three fixed files, as "Lauf starten" writes them.
fn pi_mit_einstellungen() -> Beschreibung {
    let mut b = pi_muster();
    for name in ["mcp.json", "settings.json", "auth.json"] {
        b.dateien.push(crate::Datei {
            quelle: PathBuf::from(format!("/var/tmp/d/s-1/{name}")),
            ziel: gast_pfad(&b.heim, &format!(".pi/agent/{name}")),
        });
    }
    b
}

#[test]
fn the_places_of_the_read_only_folders_of_configuration_are_these() {
    assert_eq!(
        KONFIG_MASKEN,
        [
            (HARNESS_OPENCODE, ".opencode-sitzung/config"),
            (HARNESS_OPENCODE, ".opencode-sitzung/cache/opencode/bin"),
            (HARNESS_PI, ".pi/agent/bin")
        ]
    );
    assert_eq!(KONFIG_MASKE_MODUS, "0500");
    assert_eq!(
        konfig_masken("opencode").collect::<Vec<_>>(),
        [".opencode-sitzung/config", OPENCODE_PROGRAMMORDNER]
    );
    // the folder of programs of opencode lies below XDG_CACHE_HOME, outside its folder of configuration
    assert_eq!(
        text(&opencode_ordner(Path::new("/home/u"), "cache")),
        "/home/u/.opencode-sitzung/cache"
    );
    assert!(OPENCODE_PROGRAMMORDNER.starts_with(".opencode-sitzung/cache/"));
    assert_eq!(konfig_masken("pi").collect::<Vec<_>>(), [".pi/agent/bin"]);
    for h in ["claude", "copilot", "x"] {
        assert_eq!(konfig_masken(h).count(), 0, "{h}");
    }
    // XDG_CONFIG_HOME of opencode is the place, and its files lie in it
    assert_eq!(
        text(&opencode_ordner(Path::new("/home/u"), "config")),
        OC_MASKE
    );
    for rel in [
        OPENCODE_SPERRE,
        OPENCODE_MODULE,
        OPENCODE_KONFIG_GITIGNORE,
        ".opencode-sitzung/config/opencode/opencode.json",
    ] {
        assert!(
            rel.starts_with(".opencode-sitzung/config/opencode/"),
            "{rel}"
        );
    }
    // the settings file of pi is a fixed file of pi, outside its folder of programs
    assert!(DATEI_ZIELE.contains(&(HARNESS_PI, PI_EINSTELLUNGEN_ZIEL)));
    assert_eq!(PI_EINSTELLUNGEN_ZIEL, ".pi/agent/settings.json");
    assert!(!PI_EINSTELLUNGEN_ZIEL.starts_with(PI_PROGRAMMORDNER));
    // so is its file of keys
    assert!(DATEI_ZIELE.contains(&(HARNESS_PI, PI_SCHLUESSEL_ZIEL)));
    assert_eq!(PI_SCHLUESSEL_ZIEL, ".pi/agent/auth.json");
    assert!(!PI_SCHLUESSEL_ZIEL.starts_with(PI_PROGRAMMORDNER));
}

#[test]
fn opencode_gets_its_folder_of_configuration_read_only_with_its_four_entries_before_the_remount() {
    for (b, mit) in [(opencode_muster(), false), (mit_huelle(), true)] {
        let a = bauen(&b).expect("builds").argumente();
        let zustand = folge(&a, "--bind /var/tmp/z/s-1 /home/u/.opencode-sitzung").expect("state");
        let tmpfs = folge(
            &a,
            &format!("--size 16777216 --perms 0500 --tmpfs {OC_MASKE}"),
        )
        .expect("the tmpfs of the folder");
        let remount = folge(&a, &format!("--remount-ro {OC_MASKE}")).expect("its remount");
        let ende = folge(&a, "--remount-ro /dev").expect("end");
        assert!(
            zustand < tmpfs && tmpfs < remount && remount < ende,
            "{a:?}"
        );
        // the entries stand between the tmpfs and its remount: the configuration file, the link, and with the shell the
        // lock file and the empty node_modules
        let mut eintraege = vec![
            format!("--ro-bind /var/tmp/d/s-1/opencode.json {OC_MASKE}/opencode/opencode.json"),
            format!("--symlink /dev/null {OC_MASKE}/opencode/.gitignore"),
        ];
        if mit {
            eintraege.push(format!(
                "--ro-bind /var/tmp/d/s-1/package-lock.json {OC_MASKE}/opencode/package-lock.json"
            ));
            eintraege.push(format!(
                "--perms 0700 --dir {OC_MASKE}/opencode/node_modules"
            ));
        }
        for e in &eintraege {
            let s = folge(&a, e).unwrap_or_else(|| panic!("{e}: {a:?}"));
            assert!(tmpfs < s && s < remount, "{e}");
        }
        // XDG_CONFIG_HOME names it, as before
        assert!(folge(&a, &format!("--setenv XDG_CONFIG_HOME {OC_MASKE}")).is_some());
        assert_eq!(
            kopf_pruefen(&kopf(&b), &b.heim, "opencode", 1000, &kettenorte(&b)),
            Ok(())
        );
    }
}

#[test]
fn opencode_gets_an_empty_read_only_folder_of_programs_after_its_state_folder() {
    for b in [opencode_muster(), mit_huelle()] {
        let a = bauen(&b).expect("builds").argumente();
        let zustand = folge(&a, "--bind /var/tmp/z/s-1 /home/u/.opencode-sitzung").expect("state");
        let tmpfs = folge(&a, &format!("--perms 0500 --tmpfs {OC_BIN}")).expect("the tmpfs of bin");
        let remount = folge(&a, &format!("--remount-ro {OC_BIN}")).expect("its remount");
        let ende = folge(&a, "--remount-ro /dev").expect("end");
        assert!(
            zustand < tmpfs && tmpfs < remount && remount < ende,
            "{a:?}"
        );
        // empty: only the two words of the tmpfs and the remount name it
        assert_eq!(
            a.iter()
                .filter(|x| Path::new(x.as_str()).starts_with(OC_BIN))
                .count(),
            2,
            "{a:?}"
        );
        assert_eq!(
            kopf_pruefen(&kopf(&b), &b.heim, "opencode", 1000, &kettenorte(&b)),
            Ok(())
        );
    }
}

#[test]
fn pi_gets_an_empty_read_only_folder_of_programs_after_its_state_folder() {
    let b = pi_mit_einstellungen();
    let a = bauen(&b).expect("builds").argumente();
    let zustand = folge(&a, "--bind /var/tmp/z/s-1 /home/u/.pi").expect("state");
    let teil = format!("--size 16777216 --perms 0500 --tmpfs {PI_MASKE}");
    let tmpfs = folge(&a, &teil).expect("the tmpfs of bin");
    let remount = folge(&a, &format!("--remount-ro {PI_MASKE}")).expect("its remount");
    let ende = folge(&a, "--remount-ro /dev").expect("end");
    assert!(
        zustand < tmpfs && tmpfs < remount && remount < ende,
        "{a:?}"
    );
    // empty: only the two words of the tmpfs and the remount name it
    assert_eq!(
        a.iter()
            .filter(|x| Path::new(x.as_str()).starts_with(PI_MASKE))
            .count(),
        2,
        "{a:?}"
    );
    // the settings file is bound read-only over the writable state folder
    let datei = folge(
        &a,
        "--ro-bind /var/tmp/d/s-1/settings.json /home/u/.pi/agent/settings.json",
    )
    .expect("settings");
    assert!(zustand < datei);
    let schluessel = folge(
        &a,
        "--ro-bind /var/tmp/d/s-1/auth.json /home/u/.pi/agent/auth.json",
    )
    .expect("keys");
    assert!(zustand < schluessel);
    assert_eq!(
        kopf_pruefen(&kopf(&b), &b.heim, "pi", 1000, &kettenorte(&b)),
        Ok(())
    );
    // no other harness has a folder of configuration of another one
    for b in [muster(), cloud_muster(Verteilung::Ubuntu), mit_policy()] {
        let a = bauen(&b).expect("builds").argumente();
        assert!(
            !a.iter()
                .any(|x| x.contains("/.pi/agent/bin") || x.contains("/.opencode-sitzung/c")),
            "{}",
            b.harness
        );
    }
}

#[test]
fn the_check_of_the_text_wants_each_read_only_folder_of_configuration() {
    let fehlt = Err(Fehler::Verboten(
        "profile lacks a read-only folder of configuration",
    ));
    let genannt = Err(Fehler::Verboten(
        "a word names a read-only folder of configuration outside its part",
    ));
    let bedeckt = Err(Fehler::Verboten(
        "a mount covers a read-only folder of configuration",
    ));
    for (b, harness, ort) in [
        (mit_huelle(), "opencode", OC_MASKE),
        (mit_huelle(), "opencode", OC_BIN),
        (pi_mit_einstellungen(), "pi", PI_MASKE),
    ] {
        let k = kopf(&b);
        let pruef = |k: &[String]| pruefen_als(k, harness);
        assert_eq!(pruef(&k), Ok(()), "{harness}");
        let tmpfs = format!("--perms 0500 --tmpfs {ort}");
        let remount = format!("--remount-ro {ort}");
        // without the tmpfs, with another mode, without the remount, twice
        assert_eq!(pruef(&kopf_ersetzt(&k, &tmpfs, "")), fehlt, "{harness}");
        assert_eq!(
            pruef(&kopf_ersetzt(&k, &tmpfs, &tmpfs.replace("0500", "0700"))),
            fehlt,
            "{harness}"
        );
        assert_eq!(pruef(&kopf_ersetzt(&k, &remount, "")), fehlt, "{harness}");
        assert_eq!(
            pruef(&kopf_ersetzt(&k, &remount, &format!("{remount} {remount}"))),
            fehlt,
            "{harness}"
        );
        // the remount before the tmpfs
        let k2 = kopf_ersetzt(&k, &remount, "");
        let k2 = kopf_ersetzt(&k2, &tmpfs, &format!("{remount} {tmpfs}"));
        assert_eq!(pruef(&k2), fehlt, "{harness}");
        // a writable bind, a foreign file, a link elsewhere or a tmpfs in it, before its remount
        for zusatz in [
            format!("--bind /srv/a {ort}/plugins"),
            format!("--ro-bind /srv/a {ort}/plugins/p.js"),
            format!("--symlink /tmp/x {ort}/plugins"),
            format!("--tmpfs {ort}/plugins"),
        ] {
            let k2 = kopf_ersetzt(&k, &remount, &format!("{zusatz} {remount}"));
            assert_eq!(pruef(&k2), genannt, "{harness}: {zusatz}");
        }
        // any word in it after its remount, even read-only
        for zusatz in [
            format!("--ro-bind /srv/a {ort}/x"),
            format!("--bind /srv/a {ort}/x"),
        ] {
            let k2 = kopf_ersetzt(&k, &remount, &format!("{remount} {zusatz}"));
            assert_eq!(pruef(&k2), genannt, "{harness}: {zusatz}");
        }
        // a later mount over a folder above it hides it
        let oben = Path::new(ort)
            .parent()
            .expect("parent")
            .to_string_lossy()
            .into_owned();
        let k2 = kopf_ersetzt(
            &k,
            "--remount-ro /dev",
            &format!("--bind /srv/a {oben} --remount-ro /dev"),
        );
        assert_eq!(pruef(&k2), bedeckt, "{harness}");
        // a name that only begins like it is another folder
        let k2 = kopf_ersetzt(
            &k,
            "--remount-ro /dev",
            &format!("--tmpfs {ort}2 --remount-ro /dev"),
        );
        assert_eq!(pruef(&k2), Ok(()), "{harness}");
    }
    // opencode without the link .gitignore in its folder
    let k = kopf(&opencode_muster());
    let link = format!("--symlink /dev/null {OC_MASKE}/opencode/.gitignore");
    assert_eq!(pruefen_als(&kopf_ersetzt(&k, &link, ""), "opencode"), fehlt);
    // another harness: a remount of that place is no part of the read-only end
    let p = kopf(&muster());
    let p2 = kopf_ersetzt(
        &p,
        "--remount-ro /dev",
        &format!("--perms 0500 --tmpfs {PI_MASKE} --remount-ro {PI_MASKE} --remount-ro /dev"),
    );
    assert_eq!(
        kopf_gut(&p2),
        Err(Fehler::Verboten(
            "profile lacks the read-only root at its end"
        ))
    );
}

/// opencode starts no language server and no formatter: `OPENCODE_CONFIG_CONTENT` with exactly [`OPENCODE_INHALT`] stands in
/// every profile of opencode, with and without the shell of the gate. The text check refuses another value and a missing
/// one; no other harness gets the variable.
#[test]
fn opencode_starts_no_language_server_and_no_formatter() {
    assert_eq!(
        OPENCODE_INHALT,
        "{\"lsp\":false,\"formatter\":false,\"snapshot\":false,\"snapshots\":false}"
    );
    for b in [opencode_muster(), mit_huelle()] {
        let a = bauen(&b).expect("builds").argumente();
        assert!(
            folge(
                &a,
                &format!("--setenv OPENCODE_CONFIG_CONTENT {OPENCODE_INHALT}")
            )
            .is_some(),
            "{a:?}"
        );
        let gut = kopf(&b);
        assert_eq!(umgebung_pruefen(&gut, "opencode"), Ok(()));
        let i = gut
            .windows(2)
            .position(|w| w[0] == "--setenv" && w[1] == "OPENCODE_CONFIG_CONTENT")
            .expect("set");
        // counter probe: a value that switches the language servers on is refused
        let mut k = gut.clone();
        k[i + 2] = "{\"lsp\":true}".to_owned();
        assert_eq!(
            umgebung_pruefen(&k, "opencode"),
            Err(Fehler::Verboten("cloud variable with a value of its own"))
        );
        let mut k = gut.clone();
        k.drain(i..i + 3);
        assert_eq!(
            umgebung_pruefen(&k, "opencode"),
            Err(Fehler::Verboten("a fixed variable of opencode is missing"))
        );
    }
    for b in [pi_muster(), muster()] {
        let a = bauen(&b).expect("builds").argumente();
        assert!(
            !a.iter().any(|x| x == "OPENCODE_CONFIG_CONTENT"),
            "{}",
            b.harness
        );
    }
}

// --- the managed settings of copilot, its second data file (contract 1, "Konfigurationsorte von copilot") ---

const VERWALTET: &str = "/etc/github-copilot/managed-settings.json";

fn mit_verwaltung() -> Beschreibung {
    let mut b = mit_policy();
    b.daten.push(crate::Daten {
        quelle: PathBuf::from("/var/tmp/k/s-1/konfig/copilot-managed-settings.json"),
        ziel: PathBuf::from(VERWALTET),
    });
    b
}

#[test]
fn copilot_binds_its_managed_settings_after_the_policy_on_the_next_descriptor() {
    assert_eq!(crate::COPILOT_VERWALTET_ZIEL, VERWALTET);
    let b = mit_verwaltung();
    let a = bauen(&b).expect("builds").argumente();
    let policy = folge(&a, &format!("--perms 0644 --ro-bind-data 6 {POLICY}")).expect("the policy");
    let verwaltet = folge(&a, &format!("--perms 0644 --ro-bind-data 7 {VERWALTET}"))
        .expect("the managed settings");
    let ende = folge(&a, "--remount-ro /dev").expect("end");
    assert!(policy < verwaltet && verwaltet < ende, "{a:?}");
    // only the content passes, on its descriptor; the source never stands in the list
    assert!(
        !a.iter()
            .any(|x| x.contains("copilot-managed-settings.json")),
        "{a:?}"
    );
    assert_eq!(pruefen_als(&kopf(&b), "copilot"), Ok(()));
}

#[test]
fn the_managed_settings_are_a_place_of_copilot_only_and_once() {
    let ziel = Fehler::BeschreibungUngueltig("daten.ziel (not a fixed place of the harness)");
    for mut b in [muster(), pi_muster(), opencode_muster()] {
        b.daten = vec![crate::Daten {
            quelle: PathBuf::from("/var/tmp/k/s-1/konfig/copilot-managed-settings.json"),
            ziel: PathBuf::from(VERWALTET),
        }];
        assert_eq!(
            bauen(&b).expect_err("not a place of this harness"),
            ziel,
            "{}",
            b.harness
        );
    }
    let mut zweimal = mit_verwaltung();
    zweimal.daten.push(zweimal.daten[1].clone());
    assert_eq!(
        bauen(&zweimal).expect_err("the same place twice"),
        Fehler::BeschreibungUngueltig("daten.ziel twice")
    );
    // the check of the text knows the place for copilot and for no other harness
    let k: Vec<String> = worte(&format!("--perms 0644 --ro-bind-data 6 {VERWALTET}"));
    assert_eq!(daten_text_pruefen(&k, "copilot"), Ok(()));
    for h in ["opencode", "pi", "claude"] {
        assert_eq!(
            daten_text_pruefen(&k, h),
            Err(Fehler::Verboten("data file at another place")),
            "{h}"
        );
    }
}

/// The folders above the files of `pi` are mount points ([`crate::KETTEN`]): with the state folder `.pi` only `.pi/agent` is
/// a tmpfs of its own, right after the state folder and before the conversation and the files in it; with another state
/// folder `.pi` is one as well. No other harness gets one.
#[test]
fn the_folders_above_the_files_of_pi_are_mount_points() {
    assert_eq!(
        crate::KETTEN,
        [(HARNESS_PI, ".pi"), (HARNESS_PI, ".pi/agent")]
    );
    let mut b = pi_muster();
    b.zustand.gespraech = Some(PathBuf::from("/var/lib/wb/gespraeche/s-1/zustand"));
    let a = bauen(&b).expect("builds").argumente();
    let heim = b.heim.to_string_lossy().into_owned();
    let zustand = folge(&a, &format!("--bind /var/tmp/z/s-1 {heim}/.pi")).expect("state");
    let agent = folge(
        &a,
        &format!("--size 67108864 --perms 0700 --tmpfs {heim}/.pi/agent"),
    )
    .expect("agent");
    let gespraech = folge(
        &a,
        &format!("--bind /var/lib/wb/gespraeche/s-1/zustand {heim}/.pi/agent/sessions"),
    )
    .expect("conversation");
    let datei = folge(
        &a,
        &format!("--ro-bind /var/tmp/d/s-1/models.json {heim}/.pi/agent/models.json"),
    )
    .expect("file");
    assert!(
        zustand < agent && agent < gespraech && gespraech < datei,
        "{a:?}"
    );
    assert_eq!(a.iter().filter(|x| x.ends_with("/.pi")).count(), 1, "{a:?}");
    ".zustand".clone_into(&mut b.zustand.name);
    let a = bauen(&b).expect("builds").argumente();
    let pi = folge(
        &a,
        &format!("--size 67108864 --perms 0700 --tmpfs {heim}/.pi"),
    )
    .expect(".pi");
    let agent = folge(
        &a,
        &format!("--size 67108864 --perms 0700 --tmpfs {heim}/.pi/agent"),
    )
    .expect("agent");
    let datei = folge(
        &a,
        &format!("--ro-bind /var/tmp/d/s-1/models.json {heim}/.pi/agent/models.json"),
    )
    .expect("file");
    assert!(pi < agent && agent < datei, "{a:?}");
    for h in [HARNESS_OPENCODE, HARNESS_COPILOT, "claude"] {
        assert_eq!(crate::ketten(h).count(), 0, "{h}");
    }
    assert_eq!(
        crate::ketten(HARNESS_PI).collect::<Vec<_>>(),
        [".pi", ".pi/agent"]
    );
}

/// The check of the text refuses a profile of `pi` without the tmpfs of `.pi/agent`, with it after a mount inside it, and
/// without the mount of `.pi`; the same text passes for another harness.
#[test]
fn the_check_of_the_text_wants_each_folder_above_the_files_of_pi_as_a_mount_point() {
    let b = pi_muster();
    let heim = b.heim.to_string_lossy().into_owned();
    let kopf = bauen(&b).expect("builds").kopf;
    let fehler = Err(Fehler::Verboten(
        "a folder above a protected place is no mount point",
    ));
    assert_eq!(ketten_pruefen(&kopf, &kettenorte(&b)), Ok(()));
    let teil = worte(&format!(
        "--size 67108864 --perms 0700 --tmpfs {heim}/.pi/agent"
    ));
    let s = kopf
        .windows(teil.len())
        .position(|w| w == teil.as_slice())
        .expect("chain");
    let mut ohne = kopf.clone();
    ohne.drain(s..s + teil.len());
    assert_eq!(ketten_pruefen(&ohne, &kettenorte(&b)), fehler);
    assert_eq!(
        kopf_pruefen(&ohne, &b.heim, HARNESS_PI, 1000, &kettenorte(&b)),
        fehler
    );
    assert_eq!(ketten_pruefen(&ohne, &[]), Ok(()));
    let mut spaet = ohne.clone();
    spaet.extend(teil.iter().cloned());
    assert_eq!(ketten_pruefen(&spaet, &kettenorte(&b)), fehler);
    let z = kopf
        .windows(3)
        .position(|w| w[0] == "--bind" && w[2] == format!("{heim}/.pi"))
        .expect("state");
    let mut ohne_zustand = kopf.clone();
    ohne_zustand.drain(z..z + 3);
    assert_eq!(ketten_pruefen(&ohne_zustand, &kettenorte(&b)), fehler);
}

/// The mechanism in a real `bwrap` (Linux, a host that lets `bwrap` make a user namespace; otherwise the test is red with
/// the diagnosis of the prerequisite, never skipped): below a writable state folder the agent renames `.pi/agent` with its read-only file of keys and puts its own
/// file at the place; with `.pi/agent` as a tmpfs the rename ends with `EBUSY` and the file of the installation stays.
#[cfg(target_os = "linux")]
#[test]
fn renaming_the_folder_above_a_read_only_file_fails_only_with_the_chain() {
    userns::userns_voraussetzung();
    let wurzel = std::env::temp_dir().join(format!("einschluss-kette-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&wurzel);
    std::fs::create_dir_all(&wurzel).expect("folder");
    let datei = wurzel.join("auth.json");
    std::fs::write(&datei, "INSTALLATION").expect("file");
    let laeuft = |fall: &str, kette: bool| -> Option<String> {
        let zustand = wurzel.join(fall);
        std::fs::create_dir(&zustand).ok()?;
        let mut c = Command::new(BWRAP_PFAD);
        c.args([
            "--unshare-user",
            "--unshare-net",
            "--ro-bind",
            "/",
            "/",
            "--tmpfs",
            "/tmp",
            // a /dev of its own: below the read-only root `/dev/null` is not writable, and the redirect would stop `mv`
            "--dev",
            "/dev",
        ])
        .args(["--bind", &text(&zustand), "/tmp/h/.pi"]);
        if kette {
            c.args(["--perms", "0700", "--tmpfs", "/tmp/h/.pi/agent"]);
        }
        c.args(["--ro-bind", &text(&datei), "/tmp/h/.pi/agent/auth.json", "--", "/bin/sh", "-c"])
            .arg("cd /tmp/h/.pi && mv agent alt 2>/dev/null && mkdir agent && echo AGENT > agent/auth.json; cat agent/auth.json")
            .env_clear();
        let aus = c.output().ok()?;
        aus.status
            .success()
            .then(|| String::from_utf8_lossy(&aus.stdout).trim().to_owned())
    };
    let ohne = laeuft("ohne", false);
    let mit = laeuft("mit", true);
    let _ = std::fs::remove_dir_all(&wurzel);
    assert_eq!(
        ohne.as_deref(),
        Some("AGENT"),
        "without the chain the file of the agent stands at the place"
    );
    assert_eq!(
        mit.as_deref(),
        Some("INSTALLATION"),
        "with the chain the file of the installation stays"
    );
}

/// copilot without a cloud exit keeps its automatic update off as well (contract 1, "Konfigurationsorte von copilot"); a
/// text of copilot without the switch is refused, the same text with it passes, and another harness needs none.
#[test]
fn copilot_without_a_cloud_exit_keeps_its_automatic_update_off() {
    let mut b = cloud_muster(Verteilung::Ubuntu);
    b.cloud = None;
    let k = kopf(&b);
    let i = folge(&k, "--setenv COPILOT_AUTO_UPDATE false").expect("switch");
    assert!(
        folge(&k, "--setenv COPILOT_GITHUB_TOKEN").is_none()
            && folge(&k, "--setenv HTTPS_PROXY").is_none()
    );
    assert_eq!(umgebung_pruefen(&k, "copilot"), Ok(()));
    assert!(bauen(&b).is_ok());
    let mut ohne = k.clone();
    ohne.drain(i..i + 3);
    assert_eq!(
        umgebung_pruefen(&ohne, "copilot"),
        Err(Fehler::Verboten(
            "COPILOT_AUTO_UPDATE of copilot is missing"
        ))
    );
    assert_eq!(umgebung_pruefen(&ohne, "pi"), Ok(()));
    // with a cloud exit the switch stands once, among the cloud variables
    let wolke = kopf(&cloud_muster(Verteilung::Ubuntu));
    assert_eq!(
        wolke
            .windows(2)
            .filter(|w| w[0] == "--setenv" && w[1] == "COPILOT_AUTO_UPDATE")
            .count(),
        1
    );
}

/// The folders above the folder of programs of opencode are mount points as binds of the same folders of the state folder
/// ([`crate::KETTEN_ZUSTAND`]): right after the state folder and before the mask of `bin`, and the check of the text
/// refuses the profile without one of them. No other harness has such a link.
#[test]
fn the_folders_above_the_programs_of_opencode_are_binds_of_the_state_folder() {
    assert_eq!(
        crate::KETTEN_ZUSTAND,
        [
            (HARNESS_OPENCODE, ".opencode-sitzung/cache"),
            (HARNESS_OPENCODE, ".opencode-sitzung/cache/opencode")
        ]
    );
    for h in [HARNESS_PI, HARNESS_COPILOT, "claude"] {
        assert_eq!(crate::ketten_zustand(h).count(), 0, "{h}");
        assert_eq!(
            zustand_glieder(&Beschreibung {
                harness: h.to_owned(),
                ..opencode_muster()
            }),
            Vec::<(PathBuf, PathBuf)>::new(),
            "{h}"
        );
    }
    let b = opencode_muster();
    let cache = "/home/u/.opencode-sitzung/cache";
    let oc = "/home/u/.opencode-sitzung/cache/opencode";
    assert_eq!(
        zustand_glieder(&b),
        [
            (PathBuf::from("/var/tmp/z/s-1/cache"), PathBuf::from(cache)),
            (
                PathBuf::from("/var/tmp/z/s-1/cache/opencode"),
                PathBuf::from(oc)
            )
        ]
    );
    let a = bauen(&b).expect("builds").argumente();
    let zustand = folge(&a, "--bind /var/tmp/z/s-1 /home/u/.opencode-sitzung").expect("state");
    let erstes = folge(&a, &format!("--bind /var/tmp/z/s-1/cache {cache}")).expect("cache");
    let zweites =
        folge(&a, &format!("--bind /var/tmp/z/s-1/cache/opencode {oc}")).expect("cache/opencode");
    let bin = folge(&a, &format!("--perms 0500 --tmpfs {OC_BIN}")).expect("mask of bin");
    assert!(
        zustand < erstes && erstes < zweites && zweites < bin,
        "{a:?}"
    );
    let kopf = bauen(&b).expect("builds").kopf;
    assert_eq!(ketten_pruefen(&kopf, &kettenorte(&b)), Ok(()));
    for ort in [cache, oc] {
        let s = kopf
            .windows(3)
            .position(|w| w[0] == "--bind" && w[2] == ort)
            .expect("link");
        let mut ohne = kopf.clone();
        ohne.drain(s..s + 3);
        assert_eq!(
            ketten_pruefen(&ohne, &kettenorte(&b)),
            Err(Fehler::Verboten(
                "a folder above a protected place is no mount point"
            )),
            "{ort}"
        );
    }
}

/// The folders above a program folder below the home are tmpfs of their own, right after the home and before the program
/// folders (option (b) of the chain): each once, none for a folder right below the home such as `~/.pyenv` as a whole,
/// none for a folder inside another program folder. The check of the text refuses the profile without one of them.
#[test]
fn the_folders_above_a_tool_folder_below_the_home_are_mount_points() {
    let mut b = pi_muster();
    for p in [
        "/home/u/.local/bin",
        "/home/u/.nvm/versions/node/v22/bin",
        "/home/u/.nvm/versions/node/v20/bin",
        "/home/u/.pyenv",
        "/home/u/.pyenv/shims",
    ] {
        b.programmordner.push(PathBuf::from(p));
    }
    let glieder: Vec<String> = programm_glieder(&b).iter().map(|p| text(p)).collect();
    assert_eq!(
        glieder,
        [
            "/home/u/.local",
            "/home/u/.local/share",
            "/home/u/.nvm",
            "/home/u/.nvm/versions",
            "/home/u/.nvm/versions/node",
            "/home/u/.nvm/versions/node/v22",
            "/home/u/.nvm/versions/node/v20",
        ]
    );
    let a = bauen(&b).expect("builds").argumente();
    let heim = folge(&a, "--perms 0700 --tmpfs /home/u").expect("home");
    let mut vorher = heim;
    for g in &glieder {
        let s = folge(&a, &format!("--size 67108864 --perms 0700 --tmpfs {g}")).expect("link");
        assert!(vorher < s, "{g}: {a:?}");
        vorher = s;
    }
    let erster = folge(&a, "--ro-bind /home/u/.local/bin /home/u/.local/bin").expect("tool folder");
    assert!(vorher < erster, "{a:?}");
    let kopf = bauen(&b).expect("builds").kopf;
    assert_eq!(ketten_pruefen(&kopf, &kettenorte(&b)), Ok(()));
    let teil = worte("--size 67108864 --perms 0700 --tmpfs /home/u/.local");
    let s = kopf
        .windows(teil.len())
        .position(|w| w == teil.as_slice())
        .expect("link");
    let mut ohne = kopf.clone();
    ohne.drain(s..s + teil.len());
    assert_eq!(
        kopf_pruefen(&ohne, &b.heim, HARNESS_PI, 1000, &kettenorte(&b)),
        Err(Fehler::Verboten(
            "a folder above a protected place is no mount point"
        ))
    );
    // without a program folder below the home there is no such link
    let mut ausserhalb = pi_muster();
    ausserhalb.programmordner = vec![PathBuf::from("/opt/werkzeug/bin")];
    assert_eq!(programm_glieder(&ausserhalb), Vec::<PathBuf>::new());
}

/// The folder of versions of copilot is an empty read-only tmpfs right after its state folder at `.copilot` (contract 1,
/// "Konfigurationsorte von copilot"). A text of copilot without it, with a mount on `.copilot` after it, with a mount
/// below it or with the state folder at another place is refused; the same text with it passes, and another harness has
/// none and needs none.
#[test]
fn the_folder_of_versions_of_copilot_is_an_empty_read_only_mount_point() {
    let heim = Path::new("/home/u");
    let b = cloud_muster(Verteilung::Ubuntu);
    let k = kopf(&b);
    let ordner = "/home/u/.copilot/pkg";
    let s = folge(
        &k,
        &format!("--perms 0555 --tmpfs {ordner} --remount-ro {ordner}"),
    )
    .expect("folder of versions");
    assert_eq!(k[s - 2], "--size");
    let zustand = k
        .windows(3)
        .position(|w| w[0] == "--bind" && w[2] == "/home/u/.copilot")
        .expect("state folder");
    assert!(zustand < s);
    assert!(bauen(&b).is_ok());
    assert_eq!(copilot_pkg_pruefen(&k, heim, "copilot"), Ok(()));
    let fehlt = Err(Fehler::Verboten(
        "profile of copilot lacks its empty read-only folder of versions",
    ));
    // without the run of words: refused (fail closed)
    let mut ohne = k.clone();
    ohne.drain(s - 2..s + 6);
    assert_eq!(copilot_pkg_pruefen(&ohne, heim, "copilot"), fehlt);
    // a mount on `.copilot` after the run hides it, a mount below it fills it
    let davor = |k: &[String], worte_neu: &str| {
        let mut k = k.to_vec();
        let i = k.iter().position(|a| a == "--chdir").expect("--chdir");
        k.splice(i..i, worte(worte_neu));
        k
    };
    for neu in [
        "--bind /var/tmp/x /home/u/.copilot",
        "--ro-bind /var/tmp/x /home/u/.copilot/pkg/linux-x64",
        "--symlink /var/tmp/x /home/u/.copilot/pkg/linux-x64",
        "--dir /home/u/.copilot/pkg/linux-x64",
    ] {
        assert_eq!(
            copilot_pkg_pruefen(&davor(&k, neu), heim, "copilot"),
            fehlt,
            "{neu}"
        );
    }
    // the state folder at another place: `.copilot` would be a plain folder the agent could rename
    let mut anders = cloud_muster(Verteilung::Ubuntu);
    ".zustand".clone_into(&mut anders.zustand.name);
    assert_eq!(copilot_pkg_pruefen(&kopf(&anders), heim, "copilot"), fehlt);
    assert_eq!(bauen(&anders).map(|_| ()), fehlt);
    // another harness: no such part and no need of it
    let claude = kopf(&muster());
    assert!(!claude.iter().any(|a| a.contains(".copilot")));
    assert_eq!(copilot_pkg_pruefen(&claude, heim, "claude"), Ok(()));
}

/// N2: with the cell the package is forbidden at its place inside; a source below `/usr` or below a source of the system
/// part would show it at a second path. Counter probes: the source of the measured place, and the same source without
/// the cell.
#[test]
fn mit_der_zelle_liegt_das_paket_ausserhalb_der_systemordner() {
    let mut b = muster();
    b.system
        .ro_binds
        .push(("/opt/sys".to_owned(), "/opt/sys".to_owned()));
    let ziel = crate::beschreibung::paket_ziel(&b.heim, "linux-x64", "1.0.116");
    let gut = PathBuf::from("/home/u/.cache/copilot/pkg/linux-x64/1.0.116");
    b.zelle_verboten = vec![ziel.clone()];
    assert_eq!(paket_lage_pruefen(&b, &gut, &ziel), Ok(()));
    let fehler = Err(Fehler::Ueberlappt(
        "the package folder lies in a bound system folder",
    ));
    for quelle in [
        "/usr/lib/copilot/pkg/linux-x64/1.0.116",
        "/opt/sys/pkg",
        "/opt",
    ] {
        let quelle = PathBuf::from(quelle);
        assert_eq!(paket_lage_pruefen(&b, &quelle, &ziel), fehler, "{quelle:?}");
    }
    // without the cell the package is readable at its place anyway
    b.zelle_verboten.clear();
    for quelle in ["/usr/lib/copilot/pkg/linux-x64/1.0.116", "/opt/sys/pkg"] {
        assert_eq!(
            paket_lage_pruefen(&b, Path::new(quelle), &ziel),
            Ok(()),
            "{quelle}"
        );
    }
}

/// Contract `dienst`, Nachtrag 18.12.2026 "MCP-Hub je Sitzung", point 6: the socket of the hub stands read-only at its fixed guest
/// path only with the field; nothing else of the folder of the hub is mounted. Its source is checked like the other sockets.
#[test]
fn the_socket_of_the_hub_stands_at_its_guest_path_only_with_the_field() {
    let mut b = muster();
    assert_eq!(bauen(&b).expect("valid").argumente(), erwartet_kopf());
    b.mcp_socket = Some(PathBuf::from("/run/user/1000/werkbank/hub/s-1/mcp.sock"));
    let args = bauen(&b).expect("valid").argumente();
    let i = args
        .iter()
        .position(|a| a == GAST_MCP_SOCKET)
        .expect("mounted");
    assert_eq!(
        args[i - 2..=i],
        [
            "--ro-bind",
            "/run/user/1000/werkbank/hub/s-1/mcp.sock",
            GAST_MCP_SOCKET
        ]
    );
    let mut ohne = args.clone();
    ohne.drain(i - 2..=i);
    assert_eq!(ohne, erwartet_kopf());
    // no other path of the folder of the hub, not `start.json` and not the folder itself
    assert!(
        !args
            .iter()
            .any(|a| a.contains("start.json") || a.ends_with("/hub/s-1") || a.ends_with("/hub"))
    );
    let ende = args
        .windows(2)
        .position(|w| w == ["--remount-ro", "/run"])
        .expect("read-only end");
    assert!(i < ende);
    assert_eq!(
        abgelehnt(|b| b.mcp_socket = Some("mcp.sock".into())),
        Fehler::BeschreibungUngueltig("mcp_socket")
    );
    assert_eq!(
        abgelehnt(|b| b.mcp_socket = Some("/srv/arbeit/p/mcp.sock".into())),
        Fehler::Ueberlappt("socket lies inside a mounted folder")
    );
    assert_eq!(
        abgelehnt(|b| b.mcp_socket = Some("/var/tmp/90-secrets/mcp.sock".into())),
        Fehler::Verboten("path with a secret segment")
    );
    assert_eq!(
        abgelehnt(|b| b.mcp_socket = Some(b.such_socket.clone())),
        Fehler::Ueberlappt("both sockets are the same file")
    );
}
