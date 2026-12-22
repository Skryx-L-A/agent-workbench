//! `werkbank-gateway setzen` and `halter.json` (holder contract, note on the key of the gateway): the target of the gateway comes
//! from the `ziel` of the route `lokal`, the file is rewritten atomically with the rest unchanged, and the holders restart with
//! `try-restart`. The world is a folder below the temporary folder; `loginctl` and `systemctl` are scripts in it that write a log
//! (below another `wurzel` the command never runs the real programs).
#![cfg(all(unix, feature = "voll"))]

use std::ffi::OsString;
use std::fs;
use std::os::unix::fs::{MetadataExt, PermissionsExt, symlink};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::Duration;

use lauf::gateway::{
    Ausgang, Code, GatewayZiel, Halter, Neustart, Orte, befehl, gateway_ziel, halter_neu,
    setzen_mit_halter,
};

static ZAEHLER: AtomicU32 = AtomicU32::new(0);

const NUTZER: &str = "beispiel";
const ALT: &str = "http://127.0.0.1:11434/v1";
const NEU: &str = "https://gw.example:8443/api/v1";
const ANDERS: &str = "https://gw2.example:9443/v1";

/// A `halter.json` as `postinst` writes it: one target of a cloud, no target of the gateway.
const HALTER_ALT: &str = r#"{"fassung":1,"kids":{},"konten":{"1000":{"person":null}},"rollen":{"bruecke":"wb-bruecke"},"server":{},"ziele":{"api.example":{"host":"api.example","kopf":"authorization","pfade":["GET /models"],"port":443,"praefix":"","schluessel":"anmeldung.copilot","tls":true,"vorsatz":"Bearer "}}}"#;

/// The same with the target of `NEU`.
const HALTER_NEU: &str = r#"{"fassung":1,"kids":{},"konten":{"1000":{"person":null}},"rollen":{"bruecke":"wb-bruecke"},"server":{},"ziele":{"api.example":{"host":"api.example","kopf":"authorization","pfade":["GET /models"],"port":443,"praefix":"","schluessel":"anmeldung.copilot","tls":true,"vorsatz":"Bearer "},"gw.example":{"host":"gw.example","kopf":"authorization","pfade":["GET /v1/models","POST /v1/chat/completions"],"port":8443,"praefix":"/api","schluessel":"anmeldung.gateway","tls":true,"vorsatz":"Bearer "}}}"#;

fn eigen() -> u32 {
    rustix::process::geteuid().as_raw()
}

fn profil() -> Vec<u8> {
    let p = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../spec/einstellungen/erststart.json"
    );
    fs::read(p).expect("erststart.json")
}

fn schreiben(p: &Path, inhalt: &[u8], modus: u32) {
    fs::write(p, inhalt).expect("write");
    fs::set_permissions(p, fs::Permissions::from_mode(modus)).expect("mode");
}

fn mit_ziel(text: &[u8], ziel: &str) -> Vec<u8> {
    let t = String::from_utf8(text.to_vec()).expect("utf8");
    assert_eq!(t.matches(ALT).count(), 1);
    t.replacen(ALT, ziel, 1).into_bytes()
}

/// The world: `etc/lauf.json`, `etc/vorgabe.json`, `etc/halter.json` (not yet), `etc/passwd`, `daten/<nutzer>/einstellungen.json`,
/// `vorlage.json` and the two scripts in `usr/bin`.
struct Welt {
    basis: PathBuf,
    orte: Orte,
}

impl Welt {
    fn neu() -> Welt {
        let n = ZAEHLER.fetch_add(1, Ordering::SeqCst);
        let t = fs::canonicalize(std::env::temp_dir()).expect("temp");
        let basis = t.join(format!("wb-gateway-halter-{}-{n}", std::process::id()));
        let _ = fs::remove_dir_all(&basis);
        for (o, m) in [
            ("", 0o700),
            ("etc", 0o755),
            ("daten", 0o755),
            ("usr", 0o755),
            ("usr/bin", 0o755),
        ] {
            let p = basis.join(o);
            fs::create_dir_all(&p).expect("folder");
            fs::set_permissions(&p, fs::Permissions::from_mode(m)).expect("mode");
        }
        let nutzer = basis.join("daten").join(NUTZER);
        fs::create_dir(&nutzer).expect("user folder");
        fs::set_permissions(&nutzer, fs::Permissions::from_mode(0o700)).expect("mode");
        let uid = eigen();
        let d = "/daten";
        let konfig = format!(
            r#"{{"fassung":1,"einstellungen":"{d}/{NUTZER}/einstellungen.json","vault":"{d}/{NUTZER}/vorfuehr-vault","protokoll":"{d}/{NUTZER}/protokoll","zustand":"{d}/{NUTZER}","laufzeit":"{d}/l/{uid}","sitzungen":"{d}/s/{uid}","gespraeche":"{d}/{NUTZER}/gespraeche","heim":"/heim/beispiel","path":"/usr/bin:/bin","programme":{{"rangkern":"/usr/lib/werkbank/rangkern","modellweg":"/usr/lib/werkbank/werkbank-modellweg","kind":"/usr/lib/werkbank/werkbank-lauf-kind","such_mcp":"/usr/lib/werkbank/such-mcp","weiter":"/usr/lib/werkbank/einschluss-weiter"}},"harness":{{}},"programmordner":[],"schluessel":{{"lokal":"{d}/{NUTZER}/modellweg.schluessel"}},"ca_zulassung":"offen"}}"#
        );
        schreiben(&basis.join("etc/lauf.json"), konfig.as_bytes(), 0o644);
        schreiben(&basis.join("etc/vorgabe.json"), &profil(), 0o644);
        schreiben(
            &basis.join("daten").join(NUTZER).join("einstellungen.json"),
            &profil(),
            0o600,
        );
        schreiben(&basis.join("vorlage.json"), &profil(), 0o644);
        schreiben(
            &basis.join("etc/passwd"),
            b"root:x:0:0::/root:/bin/sh\nbeispiel:x:1000:1000::/home/beispiel:/bin/sh\nfremd:x:1999:1999::/home/fremd:/bin/sh\n",
            0o644,
        );
        Welt {
            orte: Orte {
                wurzel: basis.clone(),
                konfig: PathBuf::from("/etc/lauf.json"),
                vorgabe: PathBuf::from("/etc/vorgabe.json"),
                daten: PathBuf::from("/daten"),
                vorlage: PathBuf::from("/vorlage.json"),
                zweiter: Some(eigen()),
                neu_eigner: (eigen(), rustix::process::getegid().as_raw()),
                sperre: PathBuf::from("/etc/gateway.lock"),
                frist: Duration::from_secs(5),
            },
            basis,
        }
    }

    fn halter(&self) -> PathBuf {
        self.basis.join("etc/halter.json")
    }

    fn log(&self) -> PathBuf {
        self.basis.join("aufrufe.log")
    }

    /// `halter.json` as `postinst` writes it, mode 0644.
    fn halter_anlegen(&self, text: &str) {
        schreiben(&self.halter(), text.as_bytes(), 0o644);
    }

    /// The two scripts. `loginctl` lists five lines (root, a good name, a person whose user manager does not run, a name with an
    /// upper case letter, a name that `passwd` does not know); `systemctl` logs every call, `is-active` answers 0 for every
    /// unit but the user manager of uid 1999 (`user@<uid>.service`), and `try-restart` fails while the file `fehlschlag` exists.
    fn skripte(&self) {
        let log = self.log();
        let fehl = self.basis.join("fehlschlag");
        let login = format!(
            "#!/bin/sh\necho \"loginctl $*\" >> '{}'\nprintf '0 root\\n1000 beispiel\\n1999 fremd\\n1001 Gross\\n1002 unbekannt\\n'\n",
            log.display()
        );
        let system = format!(
            "#!/bin/sh\necho \"systemctl $*\" >> '{log}'\ncase \"$*\" in\n  *user@1999*) exit 1 ;;\n  *try-restart*) [ -e '{fehl}' ] && exit 1 ;;\nesac\nexit 0\n",
            log = log.display(),
            fehl = fehl.display()
        );
        schreiben(
            &self.basis.join("usr/bin/loginctl"),
            login.as_bytes(),
            0o755,
        );
        schreiben(
            &self.basis.join("usr/bin/systemctl"),
            system.as_bytes(),
            0o755,
        );
    }

    fn aufrufe(&self) -> Vec<String> {
        fs::read_to_string(self.log())
            .unwrap_or_default()
            .lines()
            .map(str::to_owned)
            .collect()
    }

    fn vorgabe_text(&self) -> String {
        fs::read_to_string(self.basis.join("etc/vorgabe.json")).expect("vorgabe")
    }
}

impl Drop for Welt {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.basis);
    }
}

fn gw(host: &str, port: u16, praefix: &str) -> GatewayZiel {
    GatewayZiel {
        host: host.to_owned(),
        port,
        praefix: praefix.to_owned(),
    }
}

#[test]
fn the_target_comes_from_a_https_ziel_with_a_host_of_the_form_of_the_holder() {
    let p = profil();
    assert_eq!(
        gateway_ziel(&p),
        None,
        "the loopback route has no gateway target"
    );
    assert_eq!(
        gateway_ziel(&mit_ziel(&p, NEU)),
        Some(gw("gw.example", 8443, "/api"))
    );
    assert_eq!(
        gateway_ziel(&mit_ziel(&p, "https://gw.example:443/v1")),
        Some(gw("gw.example", 443, ""))
    );
    assert_eq!(
        gateway_ziel(&mit_ziel(&p, "https://10.0.0.5:8443/a/b/v1")),
        Some(gw("10.0.0.5", 8443, "/a/b"))
    );
    assert_eq!(gateway_ziel(b"not json"), None);
}

#[test]
fn the_new_text_holds_the_target_and_changes_nothing_else() {
    let z = gw("gw.example", 8443, "/api");
    let (neu, gesetzt) = halter_neu(HALTER_ALT.as_bytes(), Some(&z)).expect("text");
    assert!(gesetzt);
    assert_eq!(
        String::from_utf8(neu).expect("utf8"),
        format!("{HALTER_NEU}\n")
    );
    // The text of `postinst` is already canonical: without a target of the gateway the content stays, with the line feed added.
    let (gleich, gesetzt) = halter_neu(HALTER_ALT.as_bytes(), None).expect("text");
    assert!(!gesetzt);
    assert_eq!(gleich, format!("{HALTER_ALT}\n").into_bytes());
}

#[test]
fn a_second_pass_changes_nothing_and_a_new_address_replaces_the_target() {
    let z = gw("gw.example", 8443, "/api");
    let (eins, _) = halter_neu(HALTER_ALT.as_bytes(), Some(&z)).expect("text");
    let (zwei, _) = halter_neu(&eins, Some(&z)).expect("text");
    assert_eq!(eins, zwei);
    let anders = gw("gw2.example", 9443, "");
    let (drei, gesetzt) = halter_neu(&eins, Some(&anders)).expect("text");
    assert!(gesetzt);
    let text = String::from_utf8(drei).expect("utf8");
    assert!(
        !text.contains("gw.example"),
        "the old target is gone: {text}"
    );
    assert!(text.contains(r#""gw2.example":{"host":"gw2.example","kopf":"authorization","pfade":["GET /v1/models","POST /v1/chat/completions"],"port":9443,"praefix":"","schluessel":"anmeldung.gateway","tls":true,"vorsatz":"Bearer "}"#));
    assert!(
        text.contains(r#""api.example""#),
        "the target of the cloud stays"
    );
    assert!(text.contains(r#""rollen":{"bruecke":"wb-bruecke"}"#));
}

#[test]
fn a_loopback_route_takes_the_target_out_again() {
    let z = gw("gw.example", 8443, "/api");
    let (eins, _) = halter_neu(HALTER_ALT.as_bytes(), Some(&z)).expect("text");
    let (zwei, gesetzt) = halter_neu(&eins, None).expect("text");
    assert!(!gesetzt);
    assert_eq!(zwei, format!("{HALTER_ALT}\n").into_bytes());
}

#[test]
fn a_name_of_another_key_keeps_its_target_and_the_gateway_target_is_left_out() {
    let fremd = HALTER_ALT.replace("api.example", "gw.example");
    let z = gw("gw.example", 8443, "/api");
    let (text, gesetzt) = halter_neu(fremd.as_bytes(), Some(&z)).expect("text");
    assert!(!gesetzt);
    assert_eq!(text, format!("{fremd}\n").into_bytes());
}

#[test]
fn a_file_without_targets_or_not_json_is_refused() {
    let z = gw("gw.example", 8443, "/api");
    for kaputt in [
        &b""[..],
        b"not json",
        b"[]",
        br#"{"fassung":1}"#,
        br#"{"ziele":[]}"#,
        br#"{"ziele":{},"ziele":{}}"#,
    ] {
        assert_eq!(
            halter_neu(kaputt, Some(&z)),
            Err(Code::Halter),
            "{kaputt:?}"
        );
    }
}

#[test]
fn setzen_writes_the_target_and_restarts_the_holder_of_each_person_with_a_manager() {
    let w = Welt::neu();
    w.skripte();
    w.halter_anlegen(HALTER_ALT);
    let inode = fs::metadata(w.halter()).expect("meta").ino();
    let (ausgang, halter) = setzen_mit_halter(&w.orte, None, None, NEU, None).expect("setzen");
    assert!(matches!(ausgang, Ausgang::Gesetzt { .. }));
    assert_eq!(
        halter,
        Halter::Geschrieben {
            ziel: true,
            neustart: Neustart {
                gut: 1,
                gescheitert: 0
            }
        }
    );
    assert_eq!(
        fs::read_to_string(w.halter()).expect("halter"),
        format!("{HALTER_NEU}\n")
    );
    let meta = fs::metadata(w.halter()).expect("meta");
    assert_eq!(meta.permissions().mode() & 0o7777, 0o644);
    assert_ne!(meta.ino(), inode, "the file comes by a rename of a new one");
    assert_eq!(
        w.aufrufe(),
        [
            "loginctl list-users --no-legend --no-pager".to_owned(),
            nutzermanager(1000),
            nutzermanager(1999),
            "systemctl --user --machine=beispiel@ try-restart wb-halter.service".to_owned(),
        ],
        "only the pair that passwd knows, one restart"
    );
    let rest: Vec<OsString> = fs::read_dir(w.basis.join("etc"))
        .expect("etc")
        .map(|e| e.expect("entry").file_name())
        .filter(|n| n.to_string_lossy().starts_with(".halter.json"))
        .collect();
    assert!(rest.is_empty(), "no temp file stays: {rest:?}");
}

#[test]
fn the_same_address_again_changes_no_file_and_restarts_nothing() {
    let w = Welt::neu();
    w.skripte();
    w.halter_anlegen(HALTER_ALT);
    setzen_mit_halter(&w.orte, None, None, NEU, None).expect("setzen");
    let vorher = w.aufrufe().len();
    let inode = fs::metadata(w.halter()).expect("meta").ino();
    let (ausgang, halter) = setzen_mit_halter(&w.orte, None, None, NEU, None).expect("setzen");
    assert_eq!(ausgang, Ausgang::Unveraendert);
    assert_eq!(halter, Halter::Unveraendert { ziel: true });
    assert_eq!(w.aufrufe().len(), vorher);
    assert_eq!(fs::metadata(w.halter()).expect("meta").ino(), inode);
}

#[test]
fn a_file_that_lags_behind_the_default_is_healed_by_the_next_call() {
    let w = Welt::neu();
    w.skripte();
    // The default carries the address already (as after a first run of `setzen` without `halter.json`), the holder file does not.
    setzen_mit_halter(&w.orte, None, None, NEU, None).expect("first");
    assert_eq!(fs::read(w.halter()).ok(), None, "no file, none made");
    w.halter_anlegen(HALTER_ALT);
    let (ausgang, halter) = setzen_mit_halter(&w.orte, None, None, NEU, None).expect("again");
    assert_eq!(ausgang, Ausgang::Unveraendert);
    assert!(matches!(halter, Halter::Geschrieben { ziel: true, .. }));
    assert_eq!(
        fs::read_to_string(w.halter()).expect("halter"),
        format!("{HALTER_NEU}\n")
    );
}

#[test]
fn a_new_address_moves_the_target_and_the_loopback_removes_it() {
    let w = Welt::neu();
    w.skripte();
    w.halter_anlegen(HALTER_ALT);
    setzen_mit_halter(&w.orte, None, None, NEU, None).expect("setzen");
    let (_, halter) = setzen_mit_halter(&w.orte, None, None, ANDERS, None).expect("setzen");
    assert!(matches!(halter, Halter::Geschrieben { ziel: true, .. }));
    let text = fs::read_to_string(w.halter()).expect("halter");
    assert!(text.contains("gw2.example") && !text.contains("\"gw.example\""));
    let (_, halter) = setzen_mit_halter(&w.orte, None, None, ALT, None).expect("setzen");
    assert!(matches!(halter, Halter::Geschrieben { ziel: false, .. }));
    assert_eq!(
        fs::read_to_string(w.halter()).expect("halter"),
        format!("{HALTER_ALT}\n")
    );
    assert!(w.vorgabe_text().contains(ALT));
}

#[test]
fn without_halter_json_nothing_is_made_and_nothing_restarts() {
    let w = Welt::neu();
    w.skripte();
    let (_, halter) = setzen_mit_halter(&w.orte, None, None, NEU, None).expect("setzen");
    assert_eq!(halter, Halter::Fehlt);
    assert!(!w.halter().exists());
    assert!(w.aufrufe().is_empty(), "no restart without the file");
    let (text, ergebnis) = befehl(
        &[OsString::from("setzen"), OsString::from(NEU)],
        &w.orte,
        0,
        None,
    );
    assert_eq!(ergebnis, Ok(()));
    assert!(!text.contains("halter.json"), "{text}");
}

#[test]
fn without_the_two_programs_the_file_is_written_and_no_restart_runs() {
    let w = Welt::neu();
    w.halter_anlegen(HALTER_ALT);
    let (_, halter) = setzen_mit_halter(&w.orte, None, None, NEU, None).expect("setzen");
    assert_eq!(
        halter,
        Halter::Geschrieben {
            ziel: true,
            neustart: Neustart::default()
        }
    );
    assert_eq!(
        fs::read_to_string(w.halter()).expect("halter"),
        format!("{HALTER_NEU}\n")
    );
}

#[test]
fn a_failed_restart_is_counted_and_does_not_fail_the_call() {
    let w = Welt::neu();
    w.skripte();
    w.halter_anlegen(HALTER_ALT);
    fs::write(w.basis.join("fehlschlag"), b"").expect("flag");
    let (_, halter) = setzen_mit_halter(&w.orte, None, None, NEU, None).expect("setzen");
    assert_eq!(
        halter,
        Halter::Geschrieben {
            ziel: true,
            neustart: Neustart {
                gut: 0,
                gescheitert: 1
            }
        }
    );
}

#[test]
fn a_halter_json_that_is_not_safe_ends_with_the_code_and_stays_as_it_is() {
    for fall in ["gruppe", "verweis", "kaputt", "ohne-ziele"] {
        let w = Welt::neu();
        w.skripte();
        match fall {
            "gruppe" => {
                w.halter_anlegen(HALTER_ALT);
                fs::set_permissions(w.halter(), fs::Permissions::from_mode(0o664)).expect("mode");
            }
            "verweis" => {
                schreiben(&w.basis.join("echt.json"), HALTER_ALT.as_bytes(), 0o644);
                symlink(w.basis.join("echt.json"), w.halter()).expect("link");
            }
            "kaputt" => w.halter_anlegen("not json"),
            _ => w.halter_anlegen(r#"{"fassung":1}"#),
        }
        let vorher = fs::read(w.halter()).expect("read");
        let fehler = setzen_mit_halter(&w.orte, None, None, NEU, None).err();
        assert_eq!(fehler, Some(Code::Halter), "{fall}");
        assert_eq!(fs::read(w.halter()).expect("read"), vorher, "{fall}");
        assert!(w.vorgabe_text().contains(NEU), "{fall}: the default is set");
        assert!(w.aufrufe().is_empty(), "{fall}: no restart");
        // The command ends with exit 73 and the fixed sentence, after the two files are set.
        let (_, ergebnis) = befehl(
            &[OsString::from("setzen"), OsString::from(ANDERS)],
            &w.orte,
            0,
            None,
        );
        assert_eq!(ergebnis, Err(Code::Halter), "{fall}");
        assert_eq!(Code::Halter.wert(), 73);
    }
}

#[test]
fn the_command_names_the_file_in_one_line() {
    let w = Welt::neu();
    w.skripte();
    w.halter_anlegen(HALTER_ALT);
    let (text, ergebnis) = befehl(
        &[OsString::from("setzen"), OsString::from(NEU)],
        &w.orte,
        0,
        None,
    );
    assert_eq!(ergebnis, Ok(()));
    assert!(
        text.ends_with(
            "werkbank-gateway: halter.json nachgezogen (Ziel gateway steht drin); Halter neu gestartet: 1, gescheitert: 0\n"
        ),
        "{text}"
    );
    let (text, _) = befehl(
        &[OsString::from("setzen"), OsString::from(NEU)],
        &w.orte,
        0,
        None,
    );
    assert!(
        text.ends_with("werkbank-gateway: halter.json unveraendert (Ziel gateway steht drin)\n"),
        "{text}"
    );
    assert!(
        !text.contains("anmeldung"),
        "no key name in the line: {text}"
    );
}

/// The call that asks whether the user manager of `uid` runs; the unit name is built here, so that no unit name with a number
/// stands as a literal in the tree (the export reads it as a mail address).
fn nutzermanager(uid: u32) -> String {
    format!("systemctl is-active --quiet user@{uid}.service")
}
