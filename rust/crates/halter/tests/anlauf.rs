//! The start steps 2 to 4 as functions of the library, in every build (also without the feature `pruefbau`, which the
//! tests of the program in `start.rs` need): the rules of `halter.json` and of the files of groups and accounts, the
//! folder of the chain next to the store, the endpoint with its folder and the removal of a dead own socket, and the
//! removal of the own socket at the end. Throw-away folders lie below `CARGO_TARGET_TMPDIR`, sockets below a short
//! folder (`TMPDIR` if short, else `$HOME/.cache`).
#![cfg(target_os = "linux")]

use std::os::unix::fs::{MetadataExt, PermissionsExt};
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

use halter::code::Startfehler;
use halter::start::{self, KONTEN_MAX};
use serde_json::{Value, json};

static ZAEHLER: AtomicUsize = AtomicUsize::new(0);
/// The gid of the role group `wb-bruecke` in the file of the groups: no gid of this test process.
const FREMDE_GID: u32 = 3_999_999_999;
/// The primary group of the person in the file of the accounts: never a role group.
const HAUPTGRUPPE: u32 = 3_999_999_998;

fn uid() -> u32 {
    rustix::process::getuid().as_raw()
}

fn modus(p: &Path, m: u32) {
    std::fs::set_permissions(p, std::fs::Permissions::from_mode(m)).expect("mode");
}

/// A throw-away folder, removed at the end of the test.
struct Ordner(PathBuf);

impl Drop for Ordner {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn ordner() -> Ordner {
    let n = ZAEHLER.fetch_add(1, Ordering::Relaxed);
    let p =
        PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!("al-{}-{n}", std::process::id()));
    let _ = std::fs::remove_dir_all(&p);
    std::fs::create_dir_all(&p).expect("folder");
    modus(&p, 0o700);
    Ordner(p)
}

/// A short folder for a socket (a Unix socket path has at most 107 bytes).
fn kurzer_ordner() -> Ordner {
    let n = ZAEHLER.fetch_add(1, Ordering::Relaxed);
    let basis = std::env::var_os("TMPDIR")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute() && p.as_os_str().len() <= 48)
        .unwrap_or_else(|| PathBuf::from(std::env::var_os("HOME").expect("HOME")).join(".cache"));
    let p = basis.join(format!("al-{}-{n}", std::process::id()));
    let _ = std::fs::remove_dir_all(&p);
    std::fs::create_dir_all(&p).expect("short folder");
    modus(&p, 0o700);
    Ordner(p)
}

fn standard() -> Value {
    json!({"fassung": 1, "konten": {uid().to_string(): {"person": null}}, "rollen": {"bruecke": "wb-bruecke"},
        "ziele": {"copilot": {"host": "127.0.0.1", "port": 9, "tls": false, "praefix": "", "kopf": "authorization",
            "vorsatz": "Bearer ", "schluessel": "anmeldung.copilot", "pfade": ["GET /*"]}},
        "server": {}, "kids": {}})
}

/// `etc/halter.json` (folder 0755, file 0644), `group` and `passwd` of a set-up below `w`.
struct Konfig {
    datei: PathBuf,
    gruppen: PathBuf,
    passwd: PathBuf,
}

fn konfig_in(w: &Path, inhalt: &[u8]) -> Konfig {
    let etc = w.join("etc");
    std::fs::create_dir(&etc).expect("etc");
    modus(&etc, 0o755);
    let datei = etc.join("halter.json");
    std::fs::write(&datei, inhalt).expect("konfig");
    modus(&datei, 0o644);
    let gruppen = w.join("group");
    std::fs::write(&gruppen, format!("root:x:0:\nwb-bruecke:x:{FREMDE_GID}:\n")).expect("group");
    let passwd = w.join("passwd");
    std::fs::write(
        &passwd,
        format!(
            "root:x:0:0:root:/root:/bin/sh\nperson:x:{}:{HAUPTGRUPPE}::{}:/bin/sh\n",
            uid(),
            w.join("heim").display()
        ),
    )
    .expect("passwd");
    Konfig {
        datei,
        gruppen,
        passwd,
    }
}

fn lesen(k: &Konfig, eigner: u32) -> Result<(), Startfehler> {
    lesen_mit(k, &[], eigner)
}

fn lesen_mit(k: &Konfig, eltern: &[PathBuf], eigner: u32) -> Result<(), Startfehler> {
    start::konfig_lesen(&k.datei, eltern, eigner, uid(), &k.gruppen, &k.passwd).map(
        |(konfig, rollen)| {
            assert!(konfig.konten.contains_key(&uid().to_string()));
            assert_eq!(rollen.len(), 1);
            assert!(rollen.contains_key(&FREMDE_GID));
        },
    )
}

/// Finding H5: every parent of the folder of `halter.json` up to `/` is a folder of root or of the owner, without
/// `& 022`, and no link (as `regelebenen::vorgabe::h3`).
#[test]
fn schritt_2_regeln_der_vorfahren() {
    let w = ordner();
    let k = konfig_in(&w.0, standard().to_string().as_bytes());
    let eltern = vec![w.0.clone(), PathBuf::from("/")];
    assert_eq!(lesen_mit(&k, &eltern, uid()), Ok(()));
    // a parent writable for the group or others
    for m in [0o770, 0o707, 0o777] {
        modus(&w.0, m);
        assert_eq!(
            lesen_mit(&k, &eltern, uid()),
            Err(Startfehler::Konfig),
            "{m:o}"
        );
        // counter-check: without the list of parents the same tree passes
        assert_eq!(lesen_mit(&k, &[], uid()), Ok(()), "{m:o}");
    }
    modus(&w.0, 0o700);
    // a parent of another owner than root and the expected one
    assert_eq!(
        lesen_mit(&k, &eltern, uid().wrapping_add(1)),
        Err(Startfehler::Konfig)
    );
    // a parent that is a link to a good folder, and one that is missing
    let verweis = w.0.join("verweis");
    std::os::unix::fs::symlink(&w.0, &verweis).expect("link");
    assert_eq!(lesen_mit(&k, &[verweis], uid()), Err(Startfehler::Konfig));
    assert_eq!(
        lesen_mit(&k, &[w.0.join("fehlt")], uid()),
        Err(Startfehler::Konfig)
    );
    // a parent that is a file
    assert_eq!(
        lesen_mit(&k, std::slice::from_ref(&k.gruppen), uid()),
        Err(Startfehler::Konfig)
    );
}

#[test]
fn schritt_2_regeln_von_datei_und_ordner() {
    let w = ordner();
    let k = konfig_in(&w.0, standard().to_string().as_bytes());
    assert_eq!(lesen(&k, uid()), Ok(()));
    // another owner than the expected one
    assert_eq!(lesen(&k, uid().wrapping_add(1)), Err(Startfehler::Konfig));
    // the file writable for the group or others
    for m in [0o664, 0o646] {
        modus(&k.datei, m);
        assert_eq!(lesen(&k, uid()), Err(Startfehler::Konfig), "{m:o}");
    }
    modus(&k.datei, 0o644);
    // the folder writable for the group or others
    for m in [0o775, 0o757] {
        modus(k.datei.parent().expect("etc"), m);
        assert_eq!(lesen(&k, uid()), Err(Startfehler::Konfig), "{m:o}");
    }
    modus(k.datei.parent().expect("etc"), 0o755);
    assert_eq!(lesen(&k, uid()), Ok(()));
    // a link instead of the file
    let echt = w.0.join("echt.json");
    std::fs::rename(&k.datei, &echt).expect("rename");
    std::os::unix::fs::symlink(&echt, &k.datei).expect("link");
    assert_eq!(lesen(&k, uid()), Err(Startfehler::Konfig));
}

/// `halter.json` is read up to its limit: a file of exactly `GROESSE_MAX` bytes counts whole (the closing brace is its
/// last byte), one byte more is too big.
#[test]
fn schritt_2_groesse_der_konfig() {
    let gut = standard().to_string();
    let max = halter::konfig::GROESSE_MAX;
    let w = ordner();
    let genau = format!("{}{gut}", " ".repeat(max - gut.len()));
    assert_eq!(genau.len(), max);
    let k = konfig_in(&w.0, genau.as_bytes());
    assert_eq!(lesen(&k, uid()), Ok(()));
    let w = ordner();
    let zu_gross = format!("{gut}{}", " ".repeat(max + 1 - gut.len()));
    let k = konfig_in(&w.0, zu_gross.as_bytes());
    assert_eq!(lesen(&k, uid()), Err(Startfehler::Konfig));
}

/// The files of groups and accounts: read whole up to `KONTEN_MAX` bytes, one byte more is refused.
#[test]
fn schritt_2_text_bis_konten_max() {
    let w = ordner();
    let p = w.0.join("group");
    let max = usize::try_from(KONTEN_MAX).expect("size");
    assert_eq!(KONTEN_MAX, 16_777_216);
    let mut t = vec![b'#'; max - 1];
    t.push(b'\n');
    std::fs::write(&p, &t).expect("write");
    let gelesen = start::text_lesen(&p).expect("exactly the limit");
    assert_eq!(gelesen.len(), max);
    assert!(gelesen.ends_with("#\n"));
    t.push(b'x');
    std::fs::write(&p, &t).expect("write");
    assert_eq!(start::text_lesen(&p), Err(Startfehler::Konfig));
    std::fs::write(&p, b"root:x:0:\n").expect("write");
    assert_eq!(start::text_lesen(&p).as_deref(), Ok("root:x:0:\n"));
    assert_eq!(
        start::text_lesen(&w.0.join("fehlt")),
        Err(Startfehler::Konfig)
    );
}

/// Step 3 with the folder of the chain next to `geheim`: made with 0700 if missing, kept if it is an own folder with
/// exactly 0700, else `halter.kette_rechte` (fail closed, decision of the orchestrator, 28.11.2026), and nothing is changed.
#[test]
fn schritt_3_ordner_der_kette() {
    let w = ordner();
    let heim = w.0.join("heim");
    std::fs::create_dir(&heim).expect("heim");
    modus(&heim, 0o700);
    let k = konfig_in(&w.0, b"{}");
    let halter_ordner = halter::ablage::EBENEN[..4]
        .iter()
        .fold(heim.clone(), |p, e| p.join(e));
    let kette = halter_ordner.join("protokoll");
    // missing: made
    let (_, k1) = start::ablage_pruefen(
        &k.passwd,
        &k.gruppen,
        &k.gruppen.with_file_name("nsswitch.conf"),
        uid(),
    )
    .expect("store");
    assert_eq!(k1, kette);
    let m = std::fs::symlink_metadata(&kette).expect("chain folder");
    assert!(m.is_dir());
    assert_eq!(m.mode() & 0o7777, 0o700);
    // there with 0700: kept
    let (_, k2) = start::ablage_pruefen(
        &k.passwd,
        &k.gruppen,
        &k.gruppen.with_file_name("nsswitch.conf"),
        uid(),
    )
    .expect("store");
    assert_eq!(k2, kette);
    let rechte = Err(Startfehler::KetteRechte);
    // there with 0750: refused, the folder stays as it is
    modus(&kette, 0o750);
    let k3 = start::ablage_pruefen(
        &k.passwd,
        &k.gruppen,
        &k.gruppen.with_file_name("nsswitch.conf"),
        uid(),
    )
    .map(|(_, k)| k);
    assert_eq!(k3, rechte);
    assert_eq!(
        std::fs::symlink_metadata(&kette).expect("stat").mode() & 0o7777,
        0o750
    );
    // a file with 0700: refused
    std::fs::remove_dir(&kette).expect("rmdir");
    std::fs::write(&kette, b"").expect("file");
    modus(&kette, 0o700);
    let k4 = start::ablage_pruefen(
        &k.passwd,
        &k.gruppen,
        &k.gruppen.with_file_name("nsswitch.conf"),
        uid(),
    )
    .map(|(_, k)| k);
    assert_eq!(k4, rechte);
    assert!(std::fs::symlink_metadata(&kette).expect("stat").is_file());
    // no entry of the uid in the file of the accounts
    assert_eq!(
        start::ablage_pruefen(
            &k.passwd,
            &k.gruppen,
            &k.gruppen.with_file_name("nsswitch.conf"),
            uid().wrapping_add(1)
        )
        .map(|_| ()),
        Err(Startfehler::AblageRechte)
    );
}

fn socket_pfad(lz: &Path) -> PathBuf {
    lz.join("wb-halter/halter.sock")
}

/// Step 4: the folder is made with 0700 and the socket with 0600; it listens. A folder with another mode, a file, a
/// living socket at the path give 74 and stay; a dead own socket is removed and replaced.
#[test]
fn schritt_4_endpunkt() {
    let lz = kurzer_ordner();
    let (hoerer, pfad, id, _fd) = start::endpunkt(&lz.0, uid()).expect("endpoint");
    assert_eq!(pfad, socket_pfad(&lz.0));
    let m = std::fs::symlink_metadata(&pfad).expect("socket");
    assert_eq!(m.mode() & 0o7777, 0o600);
    assert_eq!((m.dev(), m.ino()), id.geraet_inode);
    assert_eq!(
        std::fs::symlink_metadata(lz.0.join("wb-halter"))
            .expect("folder")
            .mode()
            & 0o7777,
        0o700
    );
    let _c = UnixStream::connect(&pfad).expect("listens");
    assert!(hoerer.accept().is_ok());
    // a living socket at the path: 74, the same inode
    assert_eq!(
        start::endpunkt(&lz.0, uid()).map(|_| ()),
        Err(Startfehler::PipeBelegt)
    );
    assert_eq!(
        std::fs::symlink_metadata(&pfad).expect("stat").ino(),
        id.geraet_inode.1
    );
    drop(hoerer);
    // now dead (nobody listens): removed and made anew
    let (h2, _, _, _fd2) = start::endpunkt(&lz.0, uid()).expect("dead socket removed");
    let _c2 = UnixStream::connect(&pfad).expect("the new socket listens");
    assert!(h2.accept().is_ok());
    drop(h2);
    // a file at the path: 74, the file stays
    let lz = kurzer_ordner();
    std::fs::create_dir(lz.0.join("wb-halter")).expect("dir");
    modus(&lz.0.join("wb-halter"), 0o700);
    std::fs::write(socket_pfad(&lz.0), b"vorher").expect("file");
    modus(&socket_pfad(&lz.0), 0o600);
    assert_eq!(
        start::endpunkt(&lz.0, uid()).map(|_| ()),
        Err(Startfehler::PipeBelegt)
    );
    assert_eq!(std::fs::read(socket_pfad(&lz.0)).expect("read"), b"vorher");
    // the folder with another mode: 74, unchanged
    let lz = kurzer_ordner();
    std::fs::create_dir(lz.0.join("wb-halter")).expect("dir");
    modus(&lz.0.join("wb-halter"), 0o750);
    assert_eq!(
        start::endpunkt(&lz.0, uid()).map(|_| ()),
        Err(Startfehler::PipeBelegt)
    );
    assert!(!socket_pfad(&lz.0).exists());
    // a runtime folder that does not exist
    assert_eq!(
        start::endpunkt(&lz.0.join("fehlt"), uid()).map(|_| ()),
        Err(Startfehler::PipeBelegt)
    );
}

/// The end removes only the own socket: another device and inode leave it, and so does the own pair without the own tag.
#[test]
fn socket_entfernen_nur_den_eigenen() {
    let lz = kurzer_ordner();
    let (h, pfad, id, fd) = start::endpunkt(&lz.0, uid()).expect("endpoint");
    let tag = lz.0.join("wb-halter").join(start::KENNUNG_DATEI);
    assert_eq!(
        std::fs::read_to_string(&tag).expect("tag"),
        id.kennung,
        "the start writes the tag"
    );
    assert_eq!(
        std::fs::symlink_metadata(&tag).expect("tag").mode() & 0o7777,
        0o600
    );
    assert_eq!(id.kennung.len(), 32);
    let anders = start::Socketkennung {
        geraet_inode: (id.geraet_inode.0, id.geraet_inode.1.wrapping_add(1)),
        kennung: id.kennung.clone(),
    };
    assert_eq!(
        start::socket_entfernen(&fd, &anders),
        start::Entfernen::AndererSocket
    );
    assert!(pfad.exists(), "another inode: kept");
    assert_eq!(
        start::socket_entfernen(&fd, &id),
        start::Entfernen::Entfernt
    );
    assert!(!pfad.exists(), "the own socket is removed");
    assert!(!tag.exists(), "its tag goes with it");
    assert_eq!(
        start::socket_entfernen(&fd, &id),
        start::Entfernen::Fehlt,
        "nothing at the path"
    );
    assert_eq!(
        beiseite(&lz.0),
        Vec::<String>::new(),
        "no entry moved aside stays"
    );
    drop(h);
    // a socket bound again at the path after the end is not the own one any more, even where the file system gives it the
    // freed inode again (ext4): the tag is gone
    let _neu = UnixListener::bind(&pfad).expect("bind");
    assert_ne!(
        start::socket_entfernen(&fd, &id),
        start::Entfernen::Entfernt
    );
    assert!(pfad.exists());
}

/// Inode reuse as on ext4 (Entscheid des Orchestrators, 17.12.2026): the socket of holder A is removed by someone else,
/// holder B binds the path, and the file system gives B the inode of A. The end of A sees its own device and inode but
/// the tag of B and leaves the socket. Counter-check: device and inode alone would have matched, so without the tag the
/// end of A would have removed the socket of B.
#[test]
fn socket_entfernen_bei_wiederverwendeter_inode() {
    let lz = kurzer_ordner();
    let (ha, pfad, a, fd_a) = start::endpunkt(&lz.0, uid()).expect("endpoint A");
    drop(ha);
    std::fs::remove_file(&pfad).expect("someone else removes the socket of A");
    let (hb, _, b, _fd_b) = start::endpunkt(&lz.0, uid()).expect("endpoint B");
    assert_ne!(a.kennung, b.kennung, "each start draws a new tag");
    // the reuse of the inode, as ext4 gives it: A holds the pair that B has now
    let a_wie_ext4 = start::Socketkennung {
        geraet_inode: b.geraet_inode,
        kennung: a.kennung.clone(),
    };
    let m = std::fs::symlink_metadata(&pfad).expect("socket of B");
    assert_eq!(
        (m.dev(), m.ino()),
        a_wie_ext4.geraet_inode,
        "counter-check: device and inode alone match"
    );
    assert_eq!(
        start::socket_entfernen(&fd_a, &a_wie_ext4),
        start::Entfernen::AndereKennung
    );
    let _c = UnixStream::connect(&pfad).expect("the socket of B stays and listens");
    assert!(hb.accept().is_ok());
    // a missing tag leaves it as well
    std::fs::remove_file(lz.0.join("wb-halter").join(start::KENNUNG_DATEI)).expect("tag");
    assert_eq!(
        start::socket_entfernen(&fd_a, &b),
        start::Entfernen::AndereKennung
    );
    assert!(pfad.exists());
}

/// The names in the folder `wb-halter` below `lz` that start with `start::BEISEITE`.
fn beiseite(lz: &Path) -> Vec<String> {
    std::fs::read_dir(lz.join("wb-halter"))
        .expect("folder")
        .map(|e| e.expect("entry").file_name().to_string_lossy().into_owned())
        .filter(|n| n.starts_with(start::BEISEITE))
        .collect()
}

/// The exchange between the check and the removal (Entscheid des Orchestrators, 18.12.2026), without a time window: the
/// seam of `socket_entfernen_mit` runs after the check of the own socket and before its removal, and there another program
/// binds a new socket at `halter.sock`. The end removes only the entry it moved aside and checked; the new socket stays and
/// listens. Removing by the name `halter.sock` after the check, as before, would have removed the new socket.
#[test]
fn socket_entfernen_laesst_einen_austausch_nach_der_pruefung() {
    let lz = kurzer_ordner();
    let (h, pfad, id, fd) = start::endpunkt(&lz.0, uid()).expect("endpoint");
    let mut fremd = None;
    let mut name = String::new();
    let r = start::socket_entfernen_mit(&fd, &id, |_, n| {
        assert!(!pfad.exists(), "the own socket lies aside");
        name = n.to_owned();
        fremd = Some(UnixListener::bind(&pfad).expect("the foreign socket binds the free name"));
    });
    assert_eq!(r, start::Entfernen::Entfernt);
    assert!(name.starts_with(start::BEISEITE) && name.len() == start::BEISEITE.len() + 32);
    let fremd = fremd.expect("the seam ran once");
    let _c = UnixStream::connect(&pfad).expect("the foreign socket stays and listens");
    assert!(fremd.accept().is_ok());
    assert_eq!(
        beiseite(&lz.0),
        Vec::<String>::new(),
        "the own socket is removed under the random name"
    );
    assert!(!lz.0.join("wb-halter").join(start::KENNUNG_DATEI).exists());
    drop(h);
}

/// The start removes a dead own socket the same way (Entscheid des Orchestrators, 18.12.2026): moved aside, checked there,
/// removed there. Another program that binds `halter.sock` between the check and the removal keeps its socket, and the start
/// gives 74 instead of removing it. Without the exchange the dead socket goes and the start binds anew.
#[test]
fn endpunkt_laesst_einen_austausch_nach_der_pruefung() {
    let lz = kurzer_ordner();
    let (h, pfad, alt, _fd) = start::endpunkt(&lz.0, uid()).expect("endpoint");
    drop(h);
    let mut fremd = None;
    let mut gerufen = false;
    let r = start::endpunkt_mit(&lz.0, uid(), |_, n| {
        gerufen = true;
        assert!(n.starts_with(start::BEISEITE));
        assert!(!pfad.exists(), "the dead socket lies aside");
        fremd = Some(UnixListener::bind(&pfad).expect("the foreign socket binds the free name"));
    });
    assert!(gerufen, "the seam runs after the check of the dead socket");
    assert_eq!(r.map(|_| ()), Err(Startfehler::PipeBelegt));
    let fremd = fremd.expect("the seam ran once");
    let _c = UnixStream::connect(&pfad).expect("the foreign socket stays and listens");
    assert!(fremd.accept().is_ok());
    assert_eq!(beiseite(&lz.0), Vec::<String>::new());
    drop(fremd);
    // now the path holds a dead socket again: removed aside, the start binds anew; the seam sees the moved entry
    let mut gesehen = None;
    let (h2, _, neu, _fd2) = start::endpunkt_mit(&lz.0, uid(), |_, n| {
        gesehen = Some(
            std::fs::symlink_metadata(lz.0.join("wb-halter").join(n))
                .expect("aside")
                .ino(),
        );
    })
    .expect("dead socket removed aside");
    assert!(gesehen.is_some());
    assert_ne!(neu.kennung, alt.kennung);
    let _c2 = UnixStream::connect(&pfad).expect("the new socket listens");
    assert!(h2.accept().is_ok());
    assert_eq!(beiseite(&lz.0), Vec::<String>::new());
    // nothing at the path: the seam is not called
    let lz = kurzer_ordner();
    let (_h3, _, _, _fd3) =
        start::endpunkt_mit(&lz.0, uid(), |_, _| panic!("no seam without an entry"))
            .expect("endpoint");
}

/// The line of the guard after the end: the foreign tag and an entry left under the random name each give their line, every
/// other result none.
#[test]
fn ende_zeile_je_ergebnis() {
    use start::Entfernen;
    assert_eq!(
        start::ende_zeile(&Entfernen::AndereKennung).as_deref(),
        Some(start::FREMD_ZEILE)
    );
    assert_eq!(
        start::ende_zeile(&Entfernen::Verlegt("halter.sock.weg.ab".to_owned())),
        Some(format!("{} halter.sock.weg.ab", start::VERLEGT_ZEILE))
    );
    for e in [
        Entfernen::Entfernt,
        Entfernen::Fehlt,
        Entfernen::AndererSocket,
        Entfernen::Belassen,
    ] {
        assert_eq!(start::ende_zeile(&e), None, "{e:?}");
    }
}

/// A foreign entry goes back under `halter.sock`; if the name is taken again meanwhile, it is not replaced, and the
/// foreign entry stays under the random name (`Entfernen::Verlegt`). If the moved entry is gone meanwhile, nothing is put
/// back.
#[test]
fn socket_entfernen_legt_ein_fremdes_zurueck() {
    let lz = kurzer_ordner();
    let (h, pfad, id, fd) = start::endpunkt(&lz.0, uid()).expect("endpoint");
    let anders = start::Socketkennung {
        geraet_inode: (id.geraet_inode.0, id.geraet_inode.1.wrapping_add(1)),
        kennung: id.kennung.clone(),
    };
    // put back: the same socket at the path, nothing aside
    assert_eq!(
        start::socket_entfernen(&fd, &anders),
        start::Entfernen::AndererSocket
    );
    assert_eq!(
        std::fs::symlink_metadata(&pfad).expect("back").ino(),
        id.geraet_inode.1
    );
    assert_eq!(beiseite(&lz.0), Vec::<String>::new());
    // the name taken again: the new socket stays at the path, the other one under the random name
    let mut neu = None;
    let r = start::socket_entfernen_mit(&fd, &anders, |_, _| {
        neu = Some(UnixListener::bind(&pfad).expect("bind"));
    });
    let start::Entfernen::Verlegt(name) = r else {
        panic!("expected Verlegt, got {r:?}");
    };
    assert_eq!(beiseite(&lz.0), vec![name.clone()]);
    let liegt = lz.0.join("wb-halter").join(&name);
    assert_eq!(
        std::fs::symlink_metadata(&liegt).expect("aside").ino(),
        id.geraet_inode.1,
        "the entry that was moved aside"
    );
    let neu = neu.expect("the seam ran once");
    let _c = UnixStream::connect(&pfad).expect("the new socket is not replaced");
    assert!(neu.accept().is_ok());
    // the moved entry gone meanwhile: nothing to put back, the path stays free
    std::fs::remove_file(&pfad).expect("remove the new socket");
    std::fs::rename(&liegt, &pfad).expect("back to the path");
    let r = start::socket_entfernen_mit(&fd, &anders, |_, n| {
        std::fs::remove_file(lz.0.join("wb-halter").join(n)).expect("gone meanwhile");
    });
    assert_eq!(r, start::Entfernen::AndererSocket);
    assert!(!pfad.exists());
    assert_eq!(beiseite(&lz.0), Vec::<String>::new());
    drop(h);
}

/// On the file system of the test folder: binds and removes sockets at the path until the file system gives a freed inode
/// again (ext4 does so at once; tmpfs and btrfs count up and never do within the attempts). Where it does, the end of the
/// first holder must leave the socket of the second.
#[test]
fn socket_entfernen_bei_echter_wiederverwendung() {
    let lz = kurzer_ordner();
    for _ in 0..64 {
        let (ha, pfad, a, fd_a) = start::endpunkt(&lz.0, uid()).expect("endpoint A");
        drop(ha);
        std::fs::remove_file(&pfad).expect("remove A");
        let (_hb, _, b, _fd_b) = start::endpunkt(&lz.0, uid()).expect("endpoint B");
        if b.geraet_inode == a.geraet_inode {
            assert_eq!(
                start::socket_entfernen(&fd_a, &a),
                start::Entfernen::AndereKennung
            );
            assert!(pfad.exists(), "the socket of B stays");
            melden(&format!("inode reused: {:?}", a.geraet_inode));
            return;
        }
        std::fs::remove_file(&pfad).expect("remove B");
    }
    melden("no inode reused on this file system within 64 attempts");
}

/// One line of the test on the error output (the workspace refuses `eprintln!`).
fn melden(text: &str) {
    use std::io::Write as _;
    let _ = writeln!(std::io::stderr(), "{text}");
}
