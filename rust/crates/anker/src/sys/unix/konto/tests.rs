//! Tests of the account of the orchestrator under Linux: the form of an ACL, the rights from an ACL, the measurement of
//! real folders with real ACLs under a folder of the test, and the groups of the own account against `id -G`.

use std::os::unix::fs::{PermissionsExt, symlink};
use std::path::Path;

use rustix::fs::XattrFlags;
use rustix::io::Errno;

use super::super::tests::{Ordner, eigene_uid};
use super::super::{Orte, name_von_uid, uid_von_name};
use super::{
    ACL_VORGABE, ACL_ZUGRIFF, AclEintrag, GROUP, GROUP_OBJ, LAUFORDNER, MASK, OHNE_ACL, OTHER,
    USER, USER_OBJ, acl_aus, acl_lesen, dateisystem_ohne_acl, gruppen, gruppen_namen, messen,
    ort_messen, proc_verborgen, prozess_gids, prozesse_verborgen, rechte_aus_acl,
    status_fehler_harmlos, status_lesen, typ_ohne_acl,
};
use crate::orte;
use crate::pruefbefehl::{self, Kontolage, gruppen_admin};
use crate::rechte::{Konten, KontoArt, Rechte};

/// An ACL in the form of Linux.
fn acl_bytes(eintraege: &[(u16, u16, u32)]) -> Vec<u8> {
    let mut b = 2u32.to_le_bytes().to_vec();
    for (tag, rechte, id) in eintraege {
        b.extend(tag.to_le_bytes());
        b.extend(rechte.to_le_bytes());
        b.extend(id.to_le_bytes());
    }
    b
}

fn e(tag: u16, rechte: u16, id: u32) -> AclEintrag {
    AclEintrag { tag, rechte, id }
}

fn ich() -> String {
    name_von_uid(eigene_uid())
}

fn modus(p: &Path, m: u32) {
    std::fs::set_permissions(p, std::fs::Permissions::from_mode(m)).expect("mode");
}

/// Sets the ACL `name` of `pfad`; a file system without ACLs makes the test red with a message, never skipped.
fn acl_setzen(pfad: &Path, name: &str, eintraege: &[(u16, u16, u32)]) {
    rustix::fs::lsetxattr(pfad, name, &acl_bytes(eintraege), XattrFlags::empty()).unwrap_or_else(
        |f| {
            panic!(
                "the folder of the test needs POSIX ACLs ({name} on {}): {f}",
                pfad.display()
            )
        },
    );
}

fn nobody() -> u32 {
    uid_von_name("nobody").expect("the account nobody")
}

#[test]
fn the_form_of_an_acl() {
    let alle = [
        (USER_OBJ, 7, u32::MAX),
        (USER, 5, 1234),
        (GROUP_OBJ, 0, u32::MAX),
        (GROUP, 7, 99),
        (MASK, 5, u32::MAX),
        (OTHER, 1, u32::MAX),
    ];
    assert_eq!(
        acl_lesen(&acl_bytes(&alle)),
        Some(alle.iter().map(|(t, r, i)| e(*t, *r, *i)).collect())
    );
    assert_eq!(acl_lesen(&acl_bytes(&[])), Some(vec![]));
    let mut eins = acl_bytes(&alle[..1]);
    assert!(acl_lesen(&eins).is_some());
    // another version, a broken length, an unknown tag, bits above rwx
    eins[0] = 1;
    assert_eq!(acl_lesen(&eins), None);
    let gut = acl_bytes(&alle[..1]);
    assert_eq!(acl_lesen(&gut[..gut.len() - 1]), None);
    assert_eq!(acl_lesen(&[gut.as_slice(), &[0u8; 4][..]].concat()), None);
    assert_eq!(acl_lesen(&gut[..3]), None);
    assert_eq!(acl_lesen(&[]), None);
    for tag in [0, 3, 0x40, 0xffff] {
        assert_eq!(acl_lesen(&acl_bytes(&[(tag, 0, 0)])), None, "{tag}");
    }
    assert_eq!(acl_lesen(&acl_bytes(&[(OTHER, 8, 0)])), None);
    assert!(acl_lesen(&acl_bytes(&[(OTHER, 7, 0)])).is_some());
}

#[test]
fn rights_from_an_acl() {
    let n = name_von_uid(nobody());
    let ohne = |l: &[&str]| l.iter().map(|s| (*s).to_owned()).collect::<Vec<_>>();
    // the mask limits named entries and the own group, not the others
    let r = rechte_aus_acl(
        "o".into(),
        50,
        &[
            e(USER_OBJ, 7, 0),
            e(USER, 7, nobody()),
            e(GROUP_OBJ, 6, 0),
            e(GROUP, 1, 77),
            e(MASK, 1, 0),
            e(OTHER, 2, 0),
        ],
        true,
    );
    assert_eq!(
        r,
        Rechte {
            besitzer: "o".into(),
            schreibbar: ohne(&["o", "alle"]),
            lesbar: ohne(&["o", n.as_str(), "gruppe:77", "alle"]),
            verweis: false,
            vorfahren_ok: true,
        }
    );
    // without a mask the bits count as they are; the own group is named with the gid of the file
    let r = rechte_aus_acl(
        "o".into(),
        50,
        &[e(USER, 2, nobody()), e(GROUP_OBJ, 4, 0), e(OTHER, 0, 0)],
        false,
    );
    assert_eq!(r.schreibbar, ohne(&["o", n.as_str()]));
    assert_eq!(r.lesbar, ohne(&["o", n.as_str(), "gruppe:50"]));
    assert!(!r.vorfahren_ok && !r.verweis);
    // a mask of nothing leaves only the owner and the others
    let r = rechte_aus_acl(
        "o".into(),
        50,
        &[
            e(USER, 7, nobody()),
            e(GROUP, 7, 3),
            e(MASK, 0, 0),
            e(OTHER, 4, 0),
        ],
        true,
    );
    assert_eq!(r.schreibbar, ohne(&["o"]));
    assert_eq!(r.lesbar, ohne(&["o", "alle"]));
}

/// Duty 2, red before the ACL is read: a default ACL gives `nobody` the home of mode 0700, which the mode alone does
/// not show. Duty 3: an access ACL gives the orchestrator the inbox; its entries replace the bits of the group.
#[test]
fn real_folders_with_real_acls() {
    let t = Ordner::neu("konto-acl");
    let o = Orte::unter(&t.0, eigene_uid());
    let heim = t.0.join("heim");
    std::fs::create_dir(&heim).expect("folder");
    modus(&heim, 0o700);
    let nur_ich = Rechte {
        besitzer: ich(),
        schreibbar: vec![ich()],
        lesbar: vec![ich()],
        verweis: false,
        vorfahren_ok: true,
    };
    assert_eq!(ort_messen(&o, &heim), Some(nur_ich.clone()));
    let u = nobody();
    acl_setzen(
        &heim,
        ACL_VORGABE,
        &[
            (USER_OBJ, 7, u32::MAX),
            (USER, 5, u),
            (GROUP_OBJ, 0, u32::MAX),
            (MASK, 5, u32::MAX),
            (OTHER, 0, u32::MAX),
        ],
    );
    assert_eq!(
        std::fs::metadata(&heim).expect("mode").permissions().mode() & 0o777,
        0o700
    );
    let r = ort_messen(&o, &heim).expect("measured");
    assert!(r.lesbar.contains(&name_von_uid(u)), "{r:?}");
    assert!(!r.schreibbar.contains(&name_von_uid(u)), "{r:?}");
    assert!(!crate::rechte::dienst_eigen(&r, &ich()));

    let eingang = t.0.join("eingang");
    std::fs::create_dir(&eingang).expect("folder");
    modus(&eingang, 0o700);
    acl_setzen(
        &eingang,
        ACL_ZUGRIFF,
        &[
            (USER_OBJ, 7, u32::MAX),
            (USER, 3, u),
            (GROUP_OBJ, 0, u32::MAX),
            (MASK, 7, u32::MAX),
            (OTHER, 0, u32::MAX),
        ],
    );
    // the mode now shows the mask in the bits of the group; the ACL gives the group nothing
    assert_eq!(
        std::fs::metadata(&eingang)
            .expect("mode")
            .permissions()
            .mode()
            & 0o777,
        0o770
    );
    let r = ort_messen(&o, &eingang).expect("measured");
    assert_eq!(r.schreibbar, vec![ich(), name_von_uid(u)]);
    assert_eq!(r.lesbar, vec![ich(), name_von_uid(u)]);
    // a link is measured as a link, a missing place not at all
    symlink(&heim, t.0.join("verweis")).expect("link");
    assert!(
        ort_messen(&o, &t.0.join("verweis"))
            .expect("measured")
            .verweis
    );
    assert_eq!(ort_messen(&o, &t.0.join("fehlt")), None);
}

struct NurRoot;

impl Konten for NurRoot {
    fn art(&self, name: &str) -> KontoArt {
        if name == "root" {
            KontoArt::Root
        } else {
            KontoArt::Andere
        }
    }
}

/// The own account at the places of the test: home and run folder from the user database below the folder of the test.
#[test]
fn the_own_account_at_the_places_of_the_test() {
    let t = Ordner::neu("konto");
    let o = Orte::unter(&t.0, eigene_uid());
    let konto = nix::unistd::User::from_uid(nix::unistd::Uid::from_raw(eigene_uid()))
        .expect("user database")
        .expect("own account");
    let heim = o.pfad(konto.dir.to_str().expect("home in UTF-8"));
    let lauf = o.pfad(&format!("{LAUFORDNER}/{}", eigene_uid()));
    let eingang = o.pfad(orte::eingang(o.system()));
    for p in [&heim, &lauf, &eingang] {
        std::fs::create_dir_all(p).expect("folders");
        for a in p.ancestors().skip(1) {
            if a == t.0 {
                break;
            }
            modus(a, 0o755);
        }
        modus(p, 0o700);
    }
    let k = messen(&o, &ich(), &ich());
    assert_eq!(
        (k.name.as_str(), k.anker.as_str()),
        (ich().as_str(), ich().as_str())
    );
    assert_eq!(k.gruppen, gruppen(&konto.name, konto.gid, &[]));
    // no /proc below the folder of the test: the processes are not measured, a note and no finding
    assert!(!k.prozesse_gemessen);
    let sauber = |k: &pruefbefehl::Konto| {
        let mut k = k.clone();
        k.gruppen = Some(vec![ich()]);
        pruefbefehl::pruefen(
            &[std::ffi::OsString::from("pruefen")],
            &einrichtung(Kontolage::Gemessen(Box::new(k))),
            &NurRoot,
        )
        .codes
    };
    assert_eq!(sauber(&k), []);
    modus(&heim, 0o750);
    assert_eq!(
        sauber(&messen(&o, &ich(), &ich())),
        [crate::codes::Code::KontoLesbar]
    );
    modus(&heim, 0o701);
    assert_eq!(
        sauber(&messen(&o, &ich(), &ich())),
        [crate::codes::Code::KontoLesbar]
    );
    modus(&heim, 0o700);
    modus(&lauf, 0o702);
    assert_eq!(
        sauber(&messen(&o, &ich(), &ich())),
        [crate::codes::Code::KontoSchreibbar]
    );
    modus(&lauf, 0o700);
    modus(&eingang, 0o720);
    assert_eq!(
        sauber(&messen(&o, &ich(), &ich())),
        [crate::codes::Code::KontoSchreibbar]
    );
    modus(&eingang, 0o744);
    assert_eq!(sauber(&messen(&o, &ich(), &ich())), []);
    // an ancestor of the home writable for the group
    let oben = heim.parent().expect("parent");
    modus(oben, 0o775);
    assert_eq!(
        sauber(&messen(&o, &ich(), &ich())),
        [crate::codes::Code::KontoLesbar]
    );
    modus(oben, 0o755);
    // a missing run folder counts as writable for every account
    std::fs::remove_dir(&lauf).expect("remove");
    assert_eq!(
        sauber(&messen(&o, &ich(), &ich())),
        [crate::codes::Code::KontoSchreibbar]
    );
    // an account without an entry: no groups, no places
    let k = messen(&o, "kein-konto-dieses-namens", &ich());
    assert_eq!(k.gruppen, None);
    let f = super::super::programme::fehlt();
    assert_eq!((&k.heim, &k.laufordner), (&f, &f));
    assert_ne!(k.eingang, f);
}

fn einrichtung(konto: Kontolage) -> pruefbefehl::Einrichtung {
    let root = Rechte {
        besitzer: "root".into(),
        schreibbar: vec!["root".into()],
        lesbar: vec!["root".into()],
        verweis: false,
        vorfahren_ok: true,
    };
    pruefbefehl::Einrichtung {
        hook_programm: root.clone(),
        regeldatei: root.clone(),
        hook_eintrag: root.clone(),
        harness_programm: root,
        hook_befehl: "/usr/lib/werkbank/werkbank-gate".into(),
        system: orte::System::Linux,
        installationsordner: String::new(),
        konto,
    }
}

/// The name of the group `gid` as `getent group` gives it: the text before the first `:`, which may hold a space (a
/// group of a directory service such as `domain users`); `gid:<n>` if the group database has no entry.
fn name_der_gruppe(gid: u32) -> String {
    let aus = std::process::Command::new("/usr/bin/getent")
        .arg("group")
        .arg(gid.to_string())
        .env_clear()
        .output()
        .expect("getent");
    if !aus.status.success() {
        return format!("gid:{gid}");
    }
    let zeile = String::from_utf8(aus.stdout).expect("UTF-8");
    let (name, _) = zeile.split_once(':').expect("an entry of getent group");
    name.to_owned()
}

/// Duty 1 against the real account of the run: the groups match `id -G` by gid, each gid named by `getent group`, and
/// the rule says admin exactly when one of them is on the closed list. No fixed value: the account of the run decides.
/// The gids are compared because `id -Gn` separates names with a space and a name of a directory service may hold one.
#[test]
fn the_groups_of_the_own_account_as_id_shows_them() {
    let konto = nix::unistd::User::from_uid(nix::unistd::Uid::from_raw(eigene_uid()))
        .expect("user database")
        .expect("own account");
    let aus = std::process::Command::new("/usr/bin/id")
        .arg("-G")
        .arg(&konto.name)
        .env_clear()
        .output()
        .expect("id");
    assert!(aus.status.success());
    let mut id: Vec<String> = String::from_utf8(aus.stdout)
        .expect("UTF-8")
        .split_whitespace()
        .map(|g| name_der_gruppe(g.parse().expect("a numeric gid")))
        .collect();
    let mut g = gruppen(&konto.name, konto.gid, &[]).expect("groups");
    let admin = id
        .iter()
        .any(|n| n.starts_with("gid:") || pruefbefehl::ADMIN_GRUPPEN.contains(&n.as_str()));
    assert_eq!(gruppen_admin(Some(g.as_slice())), admin, "{g:?}");
    id.sort();
    id.dedup();
    g.sort();
    g.dedup();
    assert_eq!(g, id);
    assert_eq!(gruppen("kein\0konto", konto.gid, &[]), None);
}

/// A home from the user database that ends in `/` or `/.` (section 9.4: every place without following a link, every
/// ancestor after R-ROOT). The kernel follows a link at the end of such a path even with `lstat`, so the home is a link
/// to a folder whose parent every account writes; it must never count as clean.
#[test]
fn a_home_with_a_slash_at_the_end_is_still_a_link() {
    let t = Ordner::neu("konto-schlussstrich");
    let o = Orte::unter(&t.0, eigene_uid());
    let offen = t.0.join("offen");
    std::fs::create_dir(&offen).expect("folder");
    let ziel = offen.join("heim");
    std::fs::create_dir(&ziel).expect("folder");
    modus(&ziel, 0o700);
    modus(&offen, 0o777);
    symlink(&ziel, t.0.join("heim")).expect("link");
    // without a slash the link is measured as a link
    let r = ort_messen(&o, &o.pfad("/heim")).expect("measured");
    assert!(r.verweis, "{r:?}");
    for fest in ["/heim/", "/heim/."] {
        let pfad = o.pfad(fest);
        let r = ort_messen(&o, &pfad).unwrap_or_else(super::super::programme::fehlt);
        assert!(
            !crate::rechte::dienst_eigen(&r, &ich()),
            "{}: {r:?}",
            pfad.display()
        );
    }
}

/// Section 9.4: what a read of an ACL means. `ENODATA` is no ACL; `EOPNOTSUPP` is no ACL only on a file system of
/// [`OHNE_ACL`], whose answer is asked only then; every other error is not measurable, as is a broken form.
#[test]
fn what_a_read_of_an_acl_means() {
    let gut = acl_bytes(&[(USER_OBJ, 7, u32::MAX), (OTHER, 0, u32::MAX)]);
    let nie = || -> bool { panic!("the file system is asked only for EOPNOTSUPP") };
    assert_eq!(
        acl_aus(Ok(gut.len()), &gut, nie),
        Some(vec![e(USER_OBJ, 7, u32::MAX), e(OTHER, 0, u32::MAX)])
    );
    assert_eq!(acl_aus(Ok(gut.len() - 1), &gut, nie), None);
    assert_eq!(acl_aus(Ok(gut.len() + 1), &gut, nie), None);
    assert_eq!(acl_aus(Err(Errno::NODATA), &gut, nie), Some(vec![]));
    assert_eq!(acl_aus(Err(Errno::NOTSUP), &gut, || true), Some(vec![]));
    assert_eq!(acl_aus(Err(Errno::NOTSUP), &gut, || false), None);
    for f in [Errno::RANGE, Errno::ACCESS, Errno::TOOBIG, Errno::NOENT] {
        assert_eq!(acl_aus(Err(f), &gut, nie), None, "{f:?}");
    }
}

/// The types of file system without an ACL of another form: ext2 to ext4, xfs, btrfs, tmpfs, by the low 32 bits; NFS,
/// CIFS, SMB2, FUSE and overlayfs are not among them.
#[test]
fn file_systems_whose_mode_decides() {
    assert_eq!(OHNE_ACL, [0xEF53, 0x5846_5342, 0x9123_683E, 0x0102_1994]);
    for t in OHNE_ACL {
        assert!(typ_ohne_acl(i128::from(t)), "{t:x}");
    }
    // btrfs as a negative 32-bit word, ext4 with bits above the low 32
    let btrfs = i32::from_ne_bytes(0x9123_683E_u32.to_ne_bytes());
    assert!(typ_ohne_acl(i128::from(btrfs)));
    assert!(typ_ohne_acl(0x1_0000_EF53));
    // NFS, CIFS, SMB2, FUSE, overlayfs, nothing
    for t in [
        0x6969_i128,
        0xFF53_4D42,
        0xFE53_4D42,
        0x6573_5546,
        0x794C_7630,
        0,
    ] {
        assert!(!typ_ohne_acl(t), "{t:x}");
    }
}

/// Duty 1 by gid: a second name of the gid of an admin group adds the name of the admin group; a gid without a name is
/// `gid:<n>`; a gid that is no admin group keeps its own name only.
#[test]
fn names_of_groups_by_gid() {
    let name_von = |g: u32| match g {
        1000 => Some("orch".to_owned()),
        27 => Some("team".to_owned()),
        10 => Some("wheel".to_owned()),
        _ => None,
    };
    let admin: [(&str, u32); 2] = [("sudo", 27), ("wheel", 10)];
    assert_eq!(
        gruppen_namen(&[1000, 27, 10, 5], name_von, &admin),
        ["orch", "team", "sudo", "wheel", "gid:5"]
    );
    assert_eq!(gruppen_namen(&[1000], name_von, &admin), ["orch"]);
    assert_eq!(gruppen_namen(&[27], name_von, &[]), ["team"]);
    assert!(gruppen_admin(Some(
        gruppen_namen(&[1000, 27], name_von, &admin).as_slice()
    )));
    assert!(!gruppen_admin(Some(
        gruppen_namen(&[1000, 27], name_von, &[]).as_slice()
    )));
}

/// A name with a space, as a directory service gives it (`domain users`), stays one name; a second word is never a group
/// of its own, and an admin name inside it does not make an admin.
#[test]
fn a_name_of_a_group_with_a_space_stays_one_name() {
    let name_von = |g: u32| match g {
        1000 => Some("orch".to_owned()),
        5001 => Some("domain users".to_owned()),
        5002 => Some("sudo users".to_owned()),
        _ => None,
    };
    let admin: [(&str, u32); 1] = [("sudo", 27)];
    let namen = gruppen_namen(&[1000, 5001, 5002], name_von, &admin);
    assert_eq!(namen, ["orch", "domain users", "sudo users"]);
    assert!(!gruppen_admin(Some(namen.as_slice())));
}

/// The lines of a status of a process: four uids and the groups, also none; without a line, without a uid or with
/// another value nothing.
#[test]
fn the_status_of_a_process() {
    let text = "Name:\tbash\nUid:\t1000\t1000\t1001\t1000\nGid:\t1000\t1000\t1000\t1000\nGroups:\t4 27 1000 \n";
    assert_eq!(
        status_lesen(text),
        Some((vec![1000, 1000, 1001, 1000], vec![4, 27, 1000]))
    );
    assert_eq!(
        status_lesen("Uid:\t5\t5\t5\t5\nGroups:\n"),
        Some((vec![5, 5, 5, 5], vec![]))
    );
    assert_eq!(status_lesen("Uid:\t5\t5\t5\t5\n"), None);
    assert_eq!(status_lesen("Groups:\t4\n"), None);
    assert_eq!(status_lesen("Uid:\nGroups:\t4\n"), None);
    assert_eq!(status_lesen("Uid:\t5\nGroups:\t4 x\n"), None);
    assert_eq!(status_lesen("Uid:\t-1\nGroups:\t4\n"), None);
}

/// The mount of `/proc` hides other processes with `hidepid` other than `0` and `off`; the last mount on `/proc`
/// counts, other mounts do not.
#[test]
fn a_proc_that_hides_processes() {
    let zeile = |ort: &str, typ: &str, optionen: &str| {
        format!(
            "25 1 0:23 / {ort} rw,nosuid,nodev,noexec,relatime shared:13 - {typ} {typ} {optionen}\n"
        )
    };
    let offen = zeile("/proc", "proc", "rw");
    assert_eq!(proc_verborgen(&offen), Some(false));
    for w in ["1", "2", "4", "invisible", "noaccess", "ptraceable"] {
        let text = zeile("/proc", "proc", &format!("rw,hidepid={w},gid=0"));
        assert_eq!(proc_verborgen(&text), Some(true), "{w}");
    }
    for w in ["0", "off"] {
        let text = zeile("/proc", "proc", &format!("rw,hidepid={w}"));
        assert_eq!(proc_verborgen(&text), Some(false), "{w}");
    }
    let verborgen = zeile("/proc", "proc", "rw,hidepid=2");
    assert_eq!(proc_verborgen(&(verborgen.clone() + &offen)), Some(false));
    assert_eq!(proc_verborgen(&(offen.clone() + &verborgen)), Some(true));
    assert_eq!(
        proc_verborgen(&zeile("/srv/proc", "proc", "rw,hidepid=2")),
        None
    );
    assert_eq!(
        proc_verborgen(&zeile("/proc", "tmpfs", "rw,hidepid=2")),
        None
    );
    assert_eq!(proc_verborgen(""), None);
}

/// The groups of the own processes, read from the real `/proc`: every group of this process is among them. The
/// processes of another account are measured exactly when `/proc` of this machine does not hide them. A folder that is
/// no `/proc` is not measured.
#[test]
fn the_groups_of_the_own_processes() {
    let ich = eigene_uid();
    let g = prozess_gids(Path::new("/proc"), ich, ich).expect("own processes");
    for x in rustix::process::getgroups().expect("groups") {
        assert!(g.contains(&x.as_raw()), "{x:?} {g:?}");
    }
    let mountinfo = std::fs::read_to_string("/proc/self/mountinfo").expect("mounts");
    let verborgen = proc_verborgen(&mountinfo).expect("a mount of /proc");
    assert_eq!(
        prozess_gids(Path::new("/proc"), nobody(), ich).is_some(),
        !verborgen || ich == 0,
        "hidepid: {verborgen}"
    );
    let t = Ordner::neu("konto-proc");
    assert_eq!(prozess_gids(&t.0, ich, ich), None);
    std::fs::create_dir_all(t.0.join("self")).expect("folder");
    std::fs::write(t.0.join("self/mountinfo"), "").expect("file");
    assert_eq!(prozess_gids(&t.0, ich, ich), None);
}

/// When `/proc` hides processes from the reader, and which errors of one status leave the measurement whole.
#[test]
fn hidden_processes_and_errors_of_a_status() {
    assert!(!prozesse_verborgen(false, 1000, 1001));
    assert!(prozesse_verborgen(true, 1000, 1001));
    assert!(!prozesse_verborgen(true, 0, 1001));
    assert!(!prozesse_verborgen(true, 1001, 1001));
    let fehler = |f: Errno| std::io::Error::from_raw_os_error(f.raw_os_error());
    for verborgen in [false, true] {
        assert!(status_fehler_harmlos(&fehler(Errno::NOENT), verborgen));
        assert!(status_fehler_harmlos(&fehler(Errno::SRCH), verborgen));
        assert!(!status_fehler_harmlos(&fehler(Errno::IO), verborgen));
        assert!(!status_fehler_harmlos(&fehler(Errno::TOOBIG), verborgen));
        assert_eq!(
            status_fehler_harmlos(&fehler(Errno::ACCESS), verborgen),
            verborgen
        );
    }
}

/// The file system of a place decides by the mode exactly when its measured type is one of [`OHNE_ACL`]; the type is
/// measured here, so a runner with another file system under the temp folder expects "not measurable" there. `/proc`
/// and a missing place never decide by the mode.
#[test]
fn the_file_system_of_a_place() {
    let t = Ordner::neu("konto-statfs");
    for p in [
        t.0.as_path(),
        Path::new("/dev/shm"),
        Path::new("/run"),
        Path::new("/"),
    ] {
        let erwartet = rustix::fs::statfs(p).is_ok_and(|s| typ_ohne_acl(i128::from(s.f_type)));
        assert_eq!(dateisystem_ohne_acl(p), erwartet, "{}", p.display());
    }
    assert!(!dateisystem_ohne_acl(Path::new("/proc")));
    assert!(!dateisystem_ohne_acl(&t.0.join("fehlt")));
}

/// The extra groups of the processes join the groups of the account once each; a gid of `root` makes it an admin.
#[test]
fn groups_of_processes_join_the_groups_of_the_account() {
    let konto = nix::unistd::User::from_uid(nix::unistd::Uid::from_raw(eigene_uid()))
        .expect("user database")
        .expect("own account");
    let ohne = gruppen(&konto.name, konto.gid, &[]).expect("groups");
    let gleich = gruppen(&konto.name, konto.gid, &[konto.gid.as_raw()]).expect("groups");
    assert_eq!(gleich, ohne);
    let mit_root = gruppen(&konto.name, konto.gid, &[0]).expect("groups");
    assert!(mit_root.contains(&"root".to_owned()), "{mit_root:?}");
    assert!(gruppen_admin(Some(mit_root.as_slice())));
}
