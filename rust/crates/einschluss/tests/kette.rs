//! The folders above the package of copilot are tmpfs of their own and so empty at every start (contract 1, "Kette über
//! dem Paket"; Linux, real `bwrap`, stand-in harness, feature `attrappe`): what the agent puts into the folder of the
//! platform in one run is gone in the next run with the same state folder. The counter-probe binds that folder from the
//! state folder instead, and then the folder made in the first run is there in the second.
#![cfg(all(target_os = "linux", feature = "attrappe"))]

mod gemeinsam;

use std::fs;

use einschluss::{Paket, Profil};
use gemeinsam::Welt;

#[test]
fn what_the_agent_puts_above_the_package_is_gone_at_the_next_start() {
    let welt = Welt::neu();
    let paket = welt.wurzel.join("cache/pkg/linux-x64/1.0.116");
    fs::create_dir_all(&paket).expect("package");
    let mut b = welt.beschreibung();
    "copilot".clone_into(&mut b.harness);
    ".copilot".clone_into(&mut b.zustand.name);
    b.paket = Some(Paket {
        quelle: paket,
        plattform: "linux-x64".to_owned(),
        fassung: "1.0.116".to_owned(),
    });
    let args = Profil::bauen(&b).expect("builds").argumente();
    let plattform = format!("{}/.cache/copilot/pkg/linux-x64", welt.heim_text());
    let fassung = format!("{plattform}/9.9.9");
    // run 1 makes a folder of a version of its own beside the package, run 2 lists the folder of the platform
    let zwei_laeufe = |args: &[String]| {
        assert_eq!(welt.probe(args, &["ordner", &fassung]), "ordner: OK");
        welt.probe(args, &["liste", &plattform])
    };
    // the profile: the second run sees only the mount point of the package
    assert_eq!(zwei_laeufe(&args), "liste: OK 1.0.116");
    // counter-probe: the folder of the platform bound from the state folder keeps that folder from run to run
    let teil = [
        "--size", "67108864", "--perms", "0700", "--tmpfs", &plattform,
    ]
    .map(str::to_owned);
    let s = args
        .windows(6)
        .position(|w| w == teil.as_slice())
        .expect("link of the platform");
    let quelle = welt.zustand.join("plattform");
    fs::create_dir_all(&quelle).expect("folder");
    let mut gegen = args.clone();
    gegen.splice(
        s..s + 6,
        [
            "--bind".to_owned(),
            quelle.to_string_lossy().into_owned(),
            plattform.clone(),
        ],
    );
    assert_eq!(zwei_laeufe(&gegen), "liste: OK 1.0.116,9.9.9");
}
