//! The self-restriction of the hub (contract `mcp-hub`, section 9, addendum of 19.12.2026), measured in a child process:
//! after `einschraenken(stand)` the hub reads and writes in `stand`, reads below `/etc` and `/proc`, and reads nothing else
//! of the home, above all not a key file of the decision point beside it. A domain is for life, so the test that restricts
//! runs in its own process (this test binary again, with one test and a marker in the environment).
#![cfg(target_os = "linux")]

use std::io::ErrorKind;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::Command;

const MARKE: &str = "WB_TEST_HUB_EINSCHRAENKUNG";

fn ordner(name: &str) -> PathBuf {
    let o = std::env::temp_dir().join(format!("hub-einschraenkung-{}-{name}", std::process::id()));
    std::fs::create_dir_all(&o).expect("folder");
    std::fs::set_permissions(&o, std::fs::Permissions::from_mode(0o700)).expect("mode");
    o
}

/// The child: runs only with the marker, which holds `<stand>:<geheim>`.
#[test]
fn kind_eingeschraenkt() {
    let Ok(wert) = std::env::var(MARKE) else {
        return;
    };
    let (stand, geheim) = wert.split_once(':').expect("two paths");
    let (stand, geheim) = (Path::new(stand), Path::new(geheim));
    assert_eq!(mcp_hub::einschraenkung::einschraenken(stand), Ok(()));
    // inside `stand`: read, write through a temporary file and rename, remove
    assert_eq!(std::fs::read(stand.join("pin.json")).expect("pin"), b"{}");
    mcp_hub::hub::schreiben(&stand.join("neu.json"), b"[]").expect("write in stand");
    assert_eq!(std::fs::read(stand.join("neu.json")).expect("new"), b"[]");
    std::fs::remove_file(stand.join("neu.json")).expect("remove in stand");
    // the system configuration and the own process
    assert!(std::fs::read("/proc/self/status").is_ok());
    assert!(std::fs::read_dir("/etc").is_ok());
    // outside: neither the key beside `stand` nor its folder, nor a new file there, nor the folder of temporary files
    for e in [
        std::fs::read(geheim).map(|_| ()),
        std::fs::read_dir(geheim.parent().expect("parent")).map(|_| ()),
        std::fs::write(geheim.with_extension("neu"), b"x"),
        std::fs::read_dir(std::env::temp_dir()).map(|_| ()),
    ] {
        assert_eq!(e.map_err(|f| f.kind()), Err(ErrorKind::PermissionDenied));
    }
}

#[test]
fn der_hub_liest_nach_der_einschraenkung_nur_stand_und_system() {
    if std::env::var_os(MARKE).is_some() {
        return;
    }
    let stand = ordner("stand");
    std::fs::write(stand.join("pin.json"), b"{}").expect("pin");
    let stelle = ordner("stelle");
    let geheim = stelle.join("schein.schluessel");
    std::fs::write(&geheim, [7u8; 32]).expect("key");
    std::fs::set_permissions(&geheim, std::fs::Permissions::from_mode(0o600)).expect("mode");
    let aus = Command::new(std::env::current_exe().expect("test binary"))
        .args([
            "--exact",
            "kind_eingeschraenkt",
            "--nocapture",
            "--test-threads=1",
        ])
        .env(MARKE, format!("{}:{}", stand.display(), geheim.display()))
        .output()
        .expect("child");
    let text =
        String::from_utf8_lossy(&aus.stdout).into_owned() + &String::from_utf8_lossy(&aus.stderr);
    assert!(aus.status.success(), "{text}");
    assert!(text.contains("1 passed"), "{text}");
    std::fs::remove_dir_all(&stand).expect("clean");
    std::fs::remove_dir_all(&stelle).expect("clean");
}
