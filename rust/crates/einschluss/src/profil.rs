//! The fixed bubblewrap profile: the argument list is built from the description, then checked once more as text.
//!
//! The profile is a whitelist. The enclosure sees `/usr`, five files of `/etc`, a private `/proc`, `/dev`, `/tmp`,
//! `/run` and home, the program folders (read-only), the empty state folder, the working folder and the sockets of the
//! session. There is no `--ro-bind / /`: what the list does not name does not exist inside.
//!
//! | Switch | Why |
//! | --- | --- |
//! | `--unshare-user` | own user namespace; the user keeps the same kernel user (no privilege needed) |
//! | `--disable-userns` | no further user namespace inside, so the enclosure cannot build a looser one |
//! | `--unshare-pid` | own process space: the search process and every other process of the host do not exist inside (E3) |
//! | `--unshare-net` | own network space with `lo` only: no address of the host is reachable |
//! | `--unshare-ipc`, `--unshare-uts`, `--unshare-cgroup` | no shared memory, no host name, no cgroup tree of the host |
//! | `--cap-drop ALL` | a safeguard only: without it the capability sets are empty too (measured by the Ubuntu check, `CapEff` and `CapBnd` 0), so it is no evidence of a boundary; `--cap-add` is refused |
//! | `--clearenv` and five `--setenv` | the harness gets `HOME`, `PATH`, `TERM`, `LANG`, `TMPDIR` and nothing of the caller |
//! | `--tmpfs` for `/tmp`, `/run`, home | private and empty; the home is empty before any mount below it |
//! | `--dir /run/user/<uid>` | an empty folder where the bus and the key ring of the person would be |
//! | `--perms 0500 --tmpfs <home>/.opencode`, `--symlink /dev/null <home>/.opencode/.gitignore`, then `--remount-ro <home>/.opencode` | only and always in the profile of `opencode`, right after the home: opencode reads `opencode.json` there even with `OPENCODE_DISABLE_PROJECT_CONFIG=1`, and its `such-mcp` replaced the search tool of the session (measured with 1.19.5). Read-only, no process of the session can put a file there, and a mount point can be neither removed nor renamed; the link is there because opencode ends when it cannot write `.gitignore` ([`OPENCODE_HEIM_ORDNER`], [`OPENCODE_HEIM_GITIGNORE`]) |
//! | `--size <small> --perms 0500 --tmpfs <place>`, the read-only files and links of the harness in it, then `--remount-ro <place>`, for each place of [`crate::KONFIG_MASKEN`] | after the state folder, in the profile of `opencode` (`XDG_CONFIG_HOME`, with the link `.gitignore` to `/dev/null` in its folder `opencode`) and of `pi` (`.pi/agent/bin`): the harness loads executable configuration from there, and a plugin of `opencode` there undid the shell of the gate in its own process (measured with 1.19.5). Read-only, no process of the session can put a file there, and a mount point can be neither removed nor renamed. Inside, only read-only binds, the empty `node_modules` and links to `/dev/null`; after the remount no word names the place, and no later mount covers it |
//! | no `--new-session` | the harness keeps its terminal (size changes, Ctrl-C); the start checks that `TIOCSTI` is closed |
//! | `--ro-bind /dev/null /usr/bin/werkbank-ordnermarke` | only when that file exists on the host: the command of the human is hidden inside (`/usr` is visible); the one bind of `/dev/null` the text check accepts |
//! | `--ro-bind <package> <home>/.cache/copilot/pkg/<platform>/<version>` | only for the cloud harness with a package: the folder the CLI extracts itself into otherwise (see [`crate::paket`]); read-only, checked on the host before |
//! | `--uid 0 --gid 0` | only and always in the profile of `copilot` ([`WURZEL_HARNESS`]): copilot loads its policy only from a file of uid 0. The process is uid 0 of its own user namespace only: `--cap-drop ALL` empties every capability set (without it `bwrap` keeps them for uid 0), `--disable-userns` stops a further namespace, and a file of the host root stays `65534` and read-only (decision of the orchestrator, 04.12.2026; the case `copilot_runs_as_uid_0_without_any_capability`) |
//! | `--perms 0644 --ro-bind-data <fd> <place>` | only for a data file of [`DATEN_ZIELE`]: the starter reads the file of the installation and hands its content over on descriptor [`DATEN_FD`] and up ([`crate::daten`]); inside it belongs to the user of the enclosure and no one can write it |
//! | `--ro-bind <git>/objects` | only with the objects of the person in the description, right after the working folder: the repository of the agent reads them through its `alternates`; nothing else of the repository of the person is visible (contract 1, "Eigener Git-Ordner des Agenten"; see the module `git`) |
//! | `--remount-ro` for `/dev`, `/run` and `/`, after every other mount | the root, `/dev` and `/run` are read-only: the agent cannot put a file of its own into `/etc` (a second policy, a configuration of the system) or anywhere outside its folders. Writable stay the home, `/tmp`, the working folder and the state folder (decision of the orchestrator, 04.12.2026, for `/`; `/dev` and `/run` derived from the same condition) |
//! | (`bwrap` itself) | `no_new_privs` and `nosuid` on every mount: a setgid program inside runs with the gid of the person, not with the group of its file, also below a read-only path like `/usr` (measured; the case `l1_no_setgid_acts_in_the_enclosure`, with the counter probe outside) |
//! | `--die-with-parent` | when the starting process dies after the set-up of `bwrap`, the harness dies with it (measured; the case `elternbindung`, which kills the starter once the program inside runs). It works only after the set-up: `bwrap` 0.12.0 sets the death signal of its inner process late (`do_init`), and a starter killed during the set-up left the harness running (measured under load, 25.11.2026). The anchor closes that window (next row). The kernel ties the signal to the thread that forked `bwrap`, so every starter forks it from a thread that lives until the end of the session (see [`Profil::argumente`]) |
//! | the anchor (`/usr/bin/sh -c` [`ANKER_SKRIPT`] in front of the program, [`Profil::argumente_gebunden`]) | the program never starts before the binding to the starter holds: the anchor waits until PID 1 inside has set its death signal, then checks once that the starter still lives (the lifeline on descriptor [`LEINE_FD`], whose only write end the starter holds), and only then replaces itself by the program; a starter dead before that leaves no program (exit [`ANKER_ABBRUCH`], and `bwrap` ends; the cases `aufbaufenster` and `elternbindung`). One limit: a starter dead before the outer `bwrap` released its child leaves the inner one waiting, without a program (see [`ANKER_SKRIPT`]) |
//!
//! There is no `seccomp` filter in this profile. A fault of the kernel breaks the enclosure; that is a follow-up, not
//! a claim.

use std::path::{Path, PathBuf};
use std::process::Command;

use crate::beschreibung::{
    Beschreibung, CLAUDE_UMGEBUNG, COPILOT_PLATZHALTER, Cloud, DATEI_ZIELE, DATEN_FD, DATEN_ZIELE,
    GAST_ANFORDERN_SOCKET, GAST_GATE_SOCKET, GAST_MCP_SOCKET, GAST_MODELL_SOCKET, GAST_SUCH_SOCKET,
    GAST_WEITER, HARNESS_CLAUDE, HARNESS_COPILOT, HARNESS_OPENCODE, HARNESS_PI, KONFIG_MASKE_MODUS,
    LOKAL_PORT, OPENCODE_HEIM_GITIGNORE, OPENCODE_HEIM_MODUS, OPENCODE_HEIM_ORDNER,
    OPENCODE_KONFIG_GITIGNORE, OPENCODE_KONFIG_ZIEL, OPENCODE_MODULE, OPENCODE_ORDNER,
    OPENCODE_PURE, OPENCODE_SPERRE, OPENCODE_UMGEBUNG, OPENCODE_ZUSTAND, ORDNERMARKE_PFAD,
    PI_UMGEBUNG, WEITER_PORT, WURZEL_HARNESS, gespraech_ort, konfig_masken, opencode_ordner,
};
use crate::fehler::Fehler;
use crate::pfad::{gast_pfad, innerhalb, normal, ueberlappt};
use crate::verbote::{
    SYSTEM_UNTER_VERBOTEN, arbeitsordner_verboten, beruehrt_anmeldespeicher, hat_geheimnisteil,
};

/// The fixed path of `bwrap`. A tool found through `PATH` could be set by the user, and on Ubuntu the transition of the
/// `AppArmor` profile of the starter (`werkbank-einschluss`) names this path only. No profile exists for `bwrap` itself.
pub const BWRAP_PFAD: &str = "/usr/bin/bwrap";

/// The descriptor of the lifeline in the starter and inside the enclosure: the read end of a pipe whose only write end
/// the starter of `bwrap` holds (its parent: "Lauf starten", or the shell of a test). It reads end of file once the
/// starter has died.
pub const LEINE_FD: i32 = 5;

/// The descriptor of the channel of the mark of the shell of `pi` (contract 1, addendum "Kanal der Marke"): the read end
/// of a pipe that holds the one-time value of the pre-run, 32 lower-case hex characters, and whose write end is closed.
/// It lies above the descriptors of the data files of any description ([`DATEN_FD`] and up, at most
/// [`crate::DATEN_JE_BESCHREIBUNG`] of them); the starter and `bwrap` pass it on, the anchor leaves it open.
pub const MARKE_FD: i32 = 8;

/// The variable that names [`MARKE_FD`] to the preloader of the shell of `pi`, set by the profile only, with the value
/// of [`MARKE_FD`].
pub const MARKE_VARIABLE: &str = "WB_GATE_KANAL";

/// The variable through which node loads the preloader before the main module of `pi`, set by the profile only, with
/// the value of [`vorlader_wert`] and only together with [`MARKE_VARIABLE`].
pub const VORLADER_VARIABLE: &str = "NODE_OPTIONS";

/// The file name of the preloader of the shell of `pi`.
pub const VORLADER_NAME: &str = "wb-gate-vorlader.cjs";

/// The only value of [`VORLADER_VARIABLE`]: `--require <preloader>`.
#[must_use]
pub fn vorlader_wert(vorlader: &Path) -> String {
    format!("--require {}", text(vorlader))
}

/// The preloader is a usable path: absolute and normal, with the file name [`VORLADER_NAME`], and without a character
/// that node would split or unquote in [`VORLADER_VARIABLE`]. "Lauf starten" checks its sha256 before the pre-run, as
/// it checks the shell named in the argv.
fn vorlader_gut(vorlader: &Path) -> bool {
    let t = text(vorlader);
    normal(vorlader)
        && vorlader.file_name().is_some_and(|n| n == VORLADER_NAME)
        && !t
            .chars()
            .any(|c| c.is_whitespace() || matches!(c, '"' | '\'' | '\\'))
}

/// The exit code of the anchor when it does not start the program: the starter died before the binding held, the
/// lifeline is missing or no pipe, or the init process of the enclosure did not reach its wait (see [`ANKER_SKRIPT`]).
pub const ANKER_ABBRUCH: i32 = 125;

/// The name of the anchor (its `$0`).
pub const ANKER_NAME: &str = "werkbank-anker";

/// The anchor: the first program inside the enclosure, run by `/usr/bin/sh` (the `/usr` of the host). It starts the
/// program only once the binding to the starter holds, and never before (fail closed: exit [`ANKER_ABBRUCH`], the
/// program is never run, and `bwrap` ends with its init process).
///
/// Why: `bwrap` 0.12.0 sets the death signal of its init process (PID 1 inside, the child of the outer `bwrap`) in
/// `do_init`, after the whole set-up and after it forked the program. A starter killed before that left the program
/// running (measured 25.11.2026 under load: 23 of 23 assignable survivors in that window). The anchor closes the
/// window in two steps:
///
/// 1. It waits until PID 1 sleeps in `do_wait` (`/proc/1/wchan`, readable for the same user; `/proc/1/syscall` is not,
///    because of Yama). In `do_init` that wait comes right after the death signal is set, so from then on PID 1 is
///    bound to the outer `bwrap`, if the outer `bwrap` was still alive when the signal was set. At most 3000 tries
///    10 ms apart (`sleep` per try, so at least 30 s); after that it gives up.
/// 2. Then it reads the lifeline once without blocking: "no data yet" (`EAGAIN`) means the starter lives now, so it
///    lived when the signals of the outer `bwrap` and of PID 1 were set, and the chain starter, outer `bwrap`, PID 1,
///    program holds. End of file (the starter died), data, a missing descriptor or any other answer ends the anchor.
///
/// The anchor tells `EAGAIN` by the exit code of `dd`, never by its error text: GNU coreutils says "Resource
/// temporarily unavailable", uutils coreutils 0.10.0 (Ubuntu 26.04) says "IO error: Would block", both with exit
/// code 1. The text check of the first form turned every start on Ubuntu 26.04 away (exit 125). Exit code 1 alone
/// would also mean a usage error or a failed open, so two runs of `dd` come first, and each must succeed:
///
/// - a probe with the same operands on standard input: a here-document of the byte `x`, read through
///   `/proc/self/fd/0`. It must print exactly `x` with exit code 0. That proves that this `dd` takes every operand
///   (`iflag=nonblock` included) and reads through the link of a descriptor. The byte is there before `dd` starts:
///   `dash` writes a here-document of up to one pipe buffer into its pipe before the command runs, `bash` writes it
///   into a pipe or into a file in the private `/tmp` before the command runs. So the probe never depends on a time.
///   A here-document that cannot be made ends the probe, and the anchor, with a code other than 0.
/// - an open of the lifeline with `count=0`: it opens `/proc/self/fd/5` without blocking and reads nothing. Exit code
///   0 proves that the open works; the shell holds the descriptor, so the open of the read that follows works too.
///
/// Then the read itself: one byte from the lifeline. Exit code 0 is data or end of file, both end the anchor. On a
/// pipe opened with `O_NONBLOCK`, `read` fails only with `EAGAIN` (no data, a writer lives); `EINTR` is retried by
/// `dd`, and a signal that ends `dd` gives a code above 128. With the operands and the open proven, exit code 1 is
/// that `EAGAIN`, and only exit code 1 starts the program; 126, 127 (no `dd`), above 128 (a signal) and every other
/// code end the anchor. Left: a `dd` that ends with code 1 for a reason of its own between the probes and the read,
/// such as memory exhausted, would start the program without the proof (not measured, an open point).
///
/// Then it closes the lifeline and replaces itself by the program (`exec` through `/usr/bin/env -u SHLVL`), so the
/// harness holds no part of it and gets the environment of the profile unchanged: `bash` as `/usr/bin/sh` exports
/// `SHLVL` on every `exec` (measured on the Linux build host). A program path with `=` is refused,
/// since `env` would read it as a variable.
///
/// What the anchor does not do: when the outer `bwrap` dies after its clone and before it released its child (an
/// eventfd, `bubblewrap.c:3145` and `:3198`), the inner `bwrap` waits in that read for ever. It never forks the
/// anchor, so no program starts, but the process stays (measured under load, 25.11.2026: 10 of 480 runs of the
/// outside cases; held on purpose in the case `aufbaufenster_a_starter_dead_before_the_release_...`). While "Lauf
/// starten" lives, it adopts the orphan as subreaper and ends it by SIGKILL. When "Lauf starten" itself is the starter
/// that died, nothing in this crate or in "Lauf starten" ends it: one waiting process stays per such abort, with no
/// program, waiting before its set-up. Decision of the operator, 25.11.2026: this is an open point of the contract,
/// not a security finding (no program starts); measured 10 of 480 runs under load and 20 of 20 in the held case.
///
/// Open, before every delivery: the anchor relies on `/usr/bin/sh`, `/usr/bin/dd` (`iflag=nonblock`, `count=0`,
/// exit code 1 on `EAGAIN`), `/usr/bin/sleep` and `/usr/bin/env -u`, so the anchor and its cases are measured on
/// Ubuntu 26.04 in the throwaway VM before every delivery (decision of the operator, 25.11.2026). Measured so far: the
/// Linux build host (`bash` as `/usr/bin/sh`, GNU coreutils 9.11, bubblewrap 0.12.0) and Ubuntu 26.04.1 (`dash`
/// 0.5.12 as `/usr/bin/sh`, uutils coreutils 0.10.0 as `dd`, `env` and `sleep`, bubblewrap 0.11.1), 25.11.2026.
pub const ANKER_SKRIPT: &str = "i=0
while :; do
  w=
  read -r w < /proc/1/wchan || :
  [ \"$w\" = do_wait ] && break
  i=$((i + 1))
  [ \"$i\" -lt 3000 ] || exit 125
  /usr/bin/sleep 0.01 || exit 125
done
[ -p /proc/self/fd/5 ] || exit 125
p=$(/usr/bin/dd if=/proc/self/fd/0 iflag=nonblock bs=1 count=1 status=none 2>&1 <<'E'
x
E
) || exit 125
[ \"$p\" = x ] || exit 125
/usr/bin/dd if=/proc/self/fd/5 iflag=nonblock count=0 status=none >/dev/null 2>&1 || exit 125
e=$(/usr/bin/dd if=/proc/self/fd/5 iflag=nonblock bs=1 count=1 status=none 2>&1)
[ \"$?\" = 1 ] || exit 125
exec 5<&-
case $1 in
  *=*) exit 125 ;;
esac
exec /usr/bin/env -u SHLVL -- \"$@\"";

/// The arguments of the anchor in front of the program. With the tool cell the anchor runs the real shell below
/// `/run/wb-zelle` ([`crate::profil_zelle::anker_shell`]), so the harness starts outside the cell.
fn anker(mit_zelle: bool) -> [String; 4] {
    [
        crate::profil_zelle::anker_shell(mit_zelle).to_owned(),
        "-c".to_owned(),
        ANKER_SKRIPT.to_owned(),
        ANKER_NAME.to_owned(),
    ]
}

/// Size of the private `/tmp`.
const TMP_BYTES: u64 = 256 * 1024 * 1024;
/// Size of the private `/run` and of the private home.
pub(crate) const KLEIN_BYTES: u64 = 16 * 1024 * 1024;

/// The size of each tmpfs of [`crate::KETTEN`]. `pi` writes into its folder `mcp.log` and, past 5 MiB, `mcp.log.1`, besides
/// small files and locks (read in pi 1.7.0); its conversation is a mount of its own and does not count.
const KETTE_BYTES: u64 = 64 * 1024 * 1024;

/// Switches every profile must carry.
const PFLICHT: [&str; 10] = [
    "--unshare-user",
    "--disable-userns",
    "--unshare-pid",
    "--unshare-net",
    "--unshare-ipc",
    "--unshare-uts",
    "--unshare-cgroup",
    "--die-with-parent",
    "--clearenv",
    "--cap-drop",
];

/// Switches no profile may carry. `--bind-data` and `--file` would put a writable file of a descriptor inside, `--args`
/// would read more switches from a descriptor, past this check; `--bind-fd` and `--ro-bind-fd` would mount a path the
/// text does not name.
const VERBOTEN: [&str; 13] = [
    "--share-net",
    "--new-session",
    "--dev-bind",
    "--dev-bind-try",
    "--userns",
    "--userns2",
    "--pidns",
    "--cap-add",
    "--bind-data",
    "--file",
    "--args",
    "--bind-fd",
    "--ro-bind-fd",
];

/// The places every profile makes read-only at its end, in this order (`--remount-ro`). After them no switch may
/// mount, link or make anything.
pub(crate) const NUR_LESEND: [&str; 3] = ["/dev", "/run", "/"];

/// Switches that make something in the tree of the enclosure. None may follow the remounts of [`NUR_LESEND`].
const BAUEND: [&str; 22] = [
    "--bind",
    "--ro-bind",
    "--bind-try",
    "--ro-bind-try",
    "--dev-bind",
    "--dev-bind-try",
    "--symlink",
    "--tmpfs",
    "--dir",
    "--proc",
    "--dev",
    "--mqueue",
    "--ro-bind-data",
    "--bind-data",
    "--file",
    "--overlay-src",
    "--overlay",
    "--tmp-overlay",
    "--ro-overlay",
    "--chmod",
    "--bind-fd",
    "--ro-bind-fd",
];

/// Options that put a host path or a link at a place of the enclosure (the place is the second argument).
const EINBINDUNGEN: [&str; 7] = [
    "--bind",
    "--ro-bind",
    "--bind-try",
    "--ro-bind-try",
    "--dev-bind",
    "--dev-bind-try",
    "--symlink",
];

/// The variables the profile may set, and no others (the allow list of the environment). The first five are the
/// fixed base; the next four belong to `copilot` (`HTTPS_PROXY` to `claude` as well) and the three of [`CLAUDE_UMGEBUNG`] to
/// [`HARNESS_CLAUDE`], set only with a [`Cloud`]; the next two belong to
/// the harness [`HARNESS_PI`] only, with the fixed values of [`PI_UMGEBUNG`]; the last thirteen belong to the harness
/// [`HARNESS_OPENCODE`] only, with the fixed values of [`OPENCODE_UMGEBUNG`] and the folders of [`OPENCODE_ORDNER`]
/// below the home.
const ERLAUBTE_VARIABLEN: [&str; 27] = [
    "HOME",
    "PATH",
    "TERM",
    "LANG",
    "TMPDIR",
    "COPILOT_GITHUB_TOKEN",
    "HTTPS_PROXY",
    "COPILOT_AUTO_UPDATE",
    "COPILOT_MASCOT_BLINK",
    "ANTHROPIC_AUTH_TOKEN",
    "DISABLE_AUTOUPDATER",
    "CLAUDE_CODE_DISABLE_NONESSENTIAL_TRAFFIC",
    "PI_OFFLINE",
    "PI_TELEMETRY",
    "OPENCODE_DISABLE_AUTOUPDATE",
    "OPENCODE_DISABLE_MODELS_FETCH",
    "OPENCODE_DISABLE_LSP_DOWNLOAD",
    "OPENCODE_DISABLE_PROJECT_CONFIG",
    "OPENCODE_PURE",
    "OPENCODE_DISABLE_CLAUDE_CODE",
    "OPENCODE_DISABLE_EXTERNAL_SKILLS",
    "OPENCODE_DB",
    "OPENCODE_CONFIG_CONTENT",
    "XDG_CONFIG_HOME",
    "XDG_DATA_HOME",
    "XDG_STATE_HOME",
    "XDG_CACHE_HOME",
];

/// The value of `HTTPS_PROXY` of a cloud harness: the forwarder on the own loopback.
fn proxy_wert() -> String {
    format!("http://127.0.0.1:{WEITER_PORT}")
}

/// A finished, checked profile. Build it with [`Profil::bauen`], check the host with [`Profil::vorpruefen`], start it
/// with [`Profil::befehl`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Profil {
    pub(crate) bwrap: PathBuf,
    /// Everything before the `--`.
    pub(crate) kopf: Vec<String>,
    pub(crate) beschreibung: Beschreibung,
}

fn kennung(text: &str) -> bool {
    let b = text.as_bytes();
    let erlaubt = |c: u8, erstes: bool| {
        c.is_ascii_lowercase() || c.is_ascii_digit() || (!erstes && matches!(c, b'.' | b'_' | b'-'))
    };
    !b.is_empty() && b.len() <= 64 && b.iter().enumerate().all(|(i, c)| erlaubt(*c, i == 0))
}

/// The field `cloud`: only for a cloud harness, never with `modell_socket`, and its three paths normal.
fn cloud_feld_pruefen(b: &Beschreibung) -> Result<(), Fehler> {
    let ungueltig = Fehler::BeschreibungUngueltig;
    if let Some(c) = &b.cloud {
        if ![HARNESS_COPILOT, HARNESS_CLAUDE].contains(&b.harness.as_str()) {
            return Err(ungueltig("cloud (only for a cloud harness)"));
        }
        if b.modell_socket.is_some() {
            return Err(ungueltig("cloud and modell_socket together"));
        }
        if ![&c.weiterreicher, &c.weiter_programm, &c.bundle]
            .into_iter()
            .all(|p| normal(p))
        {
            return Err(ungueltig("cloud"));
        }
    }
    Ok(())
}

/// The preloader of the mark: only for pi, and only a path that [`vorlader_gut`] accepts.
fn marke_vorlader_pruefen(b: &Beschreibung) -> Result<(), Fehler> {
    if let Some(v) = &b.marke_vorlader
        && (b.harness != HARNESS_PI || !vorlader_gut(v))
    {
        return Err(Fehler::BeschreibungUngueltig("marke_vorlader"));
    }
    Ok(())
}

/// The configuration files: each source a normal path, each place one of [`DATEI_ZIELE`] for the harness below the
/// home, no place twice.
fn dateien_pruefen(b: &Beschreibung) -> Result<(), Fehler> {
    let ungueltig = Fehler::BeschreibungUngueltig;
    let mut gesehen: Vec<&Path> = Vec::new();
    for d in &b.dateien {
        if !normal(&d.quelle) {
            return Err(ungueltig("dateien.quelle"));
        }
        let erlaubt = DATEI_ZIELE
            .iter()
            .chain([&(HARNESS_OPENCODE, OPENCODE_SPERRE)])
            .any(|(harness, rel)| *harness == b.harness && gast_pfad(&b.heim, rel) == d.ziel);
        if !erlaubt {
            return Err(ungueltig("dateien.ziel (not a fixed place of the harness)"));
        }
        if gesehen.contains(&d.ziel.as_path()) {
            return Err(ungueltig("dateien.ziel twice"));
        }
        gesehen.push(&d.ziel);
    }
    Ok(())
}

/// The lock file of opencode ([`OPENCODE_SPERRE`]) stands in `dateien` only and always in the run with the shell of the
/// gate. After [`dateien_pruefen`] and [`daten_pruefen`], so a wrong place keeps its own reason.
fn sperre_pruefen(b: &Beschreibung) -> Result<(), Fehler> {
    let sperre = gast_pfad(&b.heim, OPENCODE_SPERRE);
    if b.dateien.iter().any(|d| d.ziel == sperre) != mit_huelle(b) {
        return Err(Fehler::BeschreibungUngueltig(
            "dateien: the lock file of opencode only and always with the shell",
        ));
    }
    Ok(())
}

/// The data files: each source a normal path, each place one of [`DATEN_ZIELE`] for the harness, no place twice.
fn daten_pruefen(b: &Beschreibung) -> Result<(), Fehler> {
    let ungueltig = Fehler::BeschreibungUngueltig;
    let mut gesehen: Vec<&Path> = Vec::new();
    for d in &b.daten {
        if !normal(&d.quelle) {
            return Err(ungueltig("daten.quelle"));
        }
        if !daten_ziel_erlaubt(&b.harness, &d.ziel.to_string_lossy()) {
            return Err(ungueltig("daten.ziel (not a fixed place of the harness)"));
        }
        if gesehen.contains(&d.ziel.as_path()) {
            return Err(ungueltig("daten.ziel twice"));
        }
        gesehen.push(&d.ziel);
    }
    Ok(())
}

/// `true` when `ziel` is a place of [`DATEN_ZIELE`] for `harness`.
fn daten_ziel_erlaubt(harness: &str, ziel: &str) -> bool {
    DATEN_ZIELE.iter().any(|(h, z)| *h == harness && *z == ziel)
}

fn text_ok(text: &str) -> bool {
    !text.is_empty() && !text.chars().any(char::is_control)
}

/// The checks of form: every path normal, plain names, a consistent environment, a program to run.
fn felder_pruefen(b: &Beschreibung) -> Result<(), Fehler> {
    let ungueltig = Fehler::BeschreibungUngueltig;
    if !kennung(&b.harness) {
        return Err(ungueltig("harness"));
    }
    if b.argv.is_empty() || b.argv[0].is_empty() || b.argv.iter().any(|a| a.contains('\0')) {
        return Err(ungueltig("argv"));
    }
    let pfade: [(&Path, &'static str); 4] = [
        (&b.arbeitsordner, "arbeitsordner"),
        (&b.zustand.host, "zustand.host"),
        (&b.heim, "heim"),
        (&b.such_socket, "such_socket"),
    ];
    for (pfad, name) in pfade {
        if !normal(pfad) {
            return Err(ungueltig(name));
        }
    }
    if b.modell_socket.as_deref().is_some_and(|p| !normal(p)) {
        return Err(ungueltig("modell_socket"));
    }
    if b.anfordern_socket.as_deref().is_some_and(|p| !normal(p)) {
        return Err(ungueltig("anfordern_socket"));
    }
    if b.gate_socket.as_deref().is_some_and(|p| !normal(p)) {
        return Err(ungueltig("gate_socket"));
    }
    if b.mcp_socket.as_deref().is_some_and(|p| !normal(p)) {
        return Err(ungueltig("mcp_socket"));
    }
    if let Some(w) = &b.lokal_weiter {
        if b.modell_socket.is_none() {
            return Err(ungueltig("lokal_weiter without modell_socket"));
        }
        if !normal(w) {
            return Err(ungueltig("lokal_weiter"));
        }
    }
    marke_vorlader_pruefen(b)?;
    dateien_pruefen(b)?;
    daten_pruefen(b)?;
    sperre_pruefen(b)?;
    cloud_feld_pruefen(b)?;
    if let Some(p) = &b.paket {
        if b.harness != HARNESS_COPILOT {
            return Err(ungueltig("paket (only for the cloud harness)"));
        }
        if !normal(&p.quelle) || !crate::paket::paket_form_gut(&p.plattform, &p.fassung) {
            return Err(ungueltig("paket"));
        }
    }
    if b.programmordner.iter().any(|p| !normal(p)) {
        return Err(ungueltig("programmordner"));
    }
    if let Some(g) = &b.git {
        crate::git::felder_pruefen(g)?;
    }
    if b.geschuetzt.iter().any(|p| !normal(p)) {
        return Err(ungueltig("geschuetzt"));
    }
    let name = &b.zustand.name;
    if !text_ok(name) || name == "." || name == ".." || name.contains('/') || name.len() > 255 {
        return Err(ungueltig("zustand.name"));
    }
    // the XDG folders of opencode lie below this one name; another name would leave them outside the state folder
    if b.harness == HARNESS_OPENCODE && name != OPENCODE_ZUSTAND {
        return Err(ungueltig("zustand.name (opencode has a fixed one)"));
    }
    match &b.zustand.gespraech {
        Some(g) if !normal(g) => return Err(ungueltig("zustand.gespraech")),
        Some(_) if gespraech_ort(&b.harness).is_none() => {
            return Err(ungueltig("zustand.gespraech (the harness has no place)"));
        }
        None if b.zustand.fortsetzen => {
            return Err(ungueltig("zustand.art fortsetzen without gespraech"));
        }
        _ => {}
    }
    let u = &b.umgebung;
    if Path::new(&u.home) != b.heim.as_path() {
        return Err(ungueltig("umgebung.home"));
    }
    if ![&u.path, &u.term, &u.lang].into_iter().all(|w| text_ok(w)) {
        return Err(ungueltig("umgebung"));
    }
    if !normal(Path::new(&u.tmpdir)) {
        return Err(ungueltig("umgebung.tmpdir"));
    }
    let system_ok = |a: &str, z: &str| !a.contains('\0') && !z.contains('\0') && z.starts_with('/');
    if b.system.symlinks.iter().any(|(t, l)| !system_ok(t, l))
        || b.system.ro_binds.iter().any(|(q, z)| !system_ok(q, z))
    {
        return Err(ungueltig("system"));
    }
    Ok(())
}

/// The checks against the deny lists and the overlaps. The paths are normal at this point.
fn verbote_pruefen(b: &Beschreibung) -> Result<(), Fehler> {
    if arbeitsordner_verboten(&b.arbeitsordner, &b.heim) {
        return Err(Fehler::Verboten(
            "working folder is a system path, the home or above it",
        ));
    }
    if b.heim == Path::new("/tmp")
        || SYSTEM_UNTER_VERBOTEN
            .iter()
            .any(|p| innerhalb(&b.heim, Path::new(p)))
    {
        return Err(Fehler::Verboten("home is a system path"));
    }
    let zustand_ziel = gast_pfad(&b.heim, &b.zustand.name);
    let mut quellen: Vec<&Path> = vec![&b.arbeitsordner, &b.zustand.host, &b.such_socket];
    quellen.extend(b.zustand.gespraech.as_deref());
    quellen.extend(b.programmordner.iter().map(PathBuf::as_path));
    quellen.extend(b.modell_socket.as_deref());
    quellen.extend(b.anfordern_socket.as_deref());
    quellen.extend(b.gate_socket.as_deref());
    quellen.extend(b.mcp_socket.as_deref());
    quellen.extend(b.lokal_weiter.as_deref());
    quellen.extend(b.dateien.iter().map(|d| d.quelle.as_path()));
    quellen.extend(b.daten.iter().map(|d| d.quelle.as_path()));
    if let Some(c) = &b.cloud {
        quellen.extend([&c.weiterreicher, &c.weiter_programm, &c.bundle].map(PathBuf::as_path));
    }
    quellen.extend(b.paket.iter().map(|p| p.quelle.as_path()));
    let paket_ziel = b
        .paket
        .as_ref()
        .map(|p| crate::beschreibung::paket_ziel(&b.heim, &p.plattform, &p.fassung));
    for pfad in quellen
        .iter()
        .copied()
        .chain([zustand_ziel.as_path()])
        .chain(paket_ziel.as_deref())
    {
        if hat_geheimnisteil(pfad) {
            return Err(Fehler::Verboten("path with a secret segment"));
        }
        if beruehrt_anmeldespeicher(pfad, &b.heim, &b.harness) {
            return Err(Fehler::Verboten(
                "path in or over a login store of the account",
            ));
        }
    }
    let ordner = ordner_pruefen(b, &zustand_ziel)?;
    let sockel: Vec<&Path> = std::iter::once(b.such_socket.as_path())
        .chain(b.modell_socket.as_deref())
        .chain(b.anfordern_socket.as_deref())
        .chain(b.gate_socket.as_deref())
        .chain(b.mcp_socket.as_deref())
        .chain(b.cloud.iter().map(|c| c.weiterreicher.as_path()))
        .collect();
    if sockel
        .iter()
        .any(|s| ordner.iter().any(|o| innerhalb(s, o)))
    {
        return Err(Fehler::Ueberlappt("socket lies inside a mounted folder"));
    }
    if (1..sockel.len()).any(|i| sockel[..i].contains(&sockel[i])) {
        return Err(Fehler::Ueberlappt("both sockets are the same file"));
    }
    if let Some(c) = &b.cloud {
        cloud_pruefen(b, c)?;
    }
    if let (Some(p), Some(ziel)) = (&b.paket, &paket_ziel) {
        paket_lage_pruefen(b, &p.quelle, ziel)?;
    }
    schreibbar_pruefen(b)?;
    if let Some(g) = &b.git {
        crate::git::lage_pruefen(b, g)?;
    }
    Ok(())
}

/// The folders: working folder, program folders, state folder and folder of the conversation. They must not meet a
/// protected folder or each other on the host, and the state folder must not meet them inside. The two writable
/// folders may lie below a protected folder (the conversations lie in the state folder of the installation, contract
/// 1, Fassung 2): only their own trees are mounted. They are never a protected folder and never hold one. Returns
/// the folders.
fn ordner_pruefen<'a>(b: &'a Beschreibung, zustand_ziel: &Path) -> Result<Vec<&'a Path>, Fehler> {
    let schreibbar: Vec<&Path> = std::iter::once(b.zustand.host.as_path())
        .chain(b.zustand.gespraech.as_deref())
        .collect();
    let ordner: Vec<&Path> = std::iter::once(b.arbeitsordner.as_path())
        .chain(b.programmordner.iter().map(PathBuf::as_path))
        .chain(schreibbar.iter().copied())
        .collect();
    let feste = &ordner[..ordner.len() - schreibbar.len()];
    for schutz in &b.geschuetzt {
        if feste.iter().any(|o| ueberlappt(o, schutz))
            || schreibbar.iter().any(|z| innerhalb(schutz, z))
        {
            return Err(Fehler::Ueberlappt("mount overlaps a protected folder"));
        }
    }
    for z in &schreibbar {
        if feste.iter().any(|o| ueberlappt(o, z)) {
            return Err(Fehler::Ueberlappt("state folder overlaps another mount"));
        }
    }
    if let Some(g) = &b.zustand.gespraech
        && ueberlappt(g, &b.zustand.host)
    {
        return Err(Fehler::Ueberlappt(
            "conversation folder overlaps the state folder",
        ));
    }
    if ueberlappt(zustand_ziel, &b.arbeitsordner)
        || b.programmordner.iter().any(|p| ueberlappt(p, zustand_ziel))
    {
        return Err(Fehler::Ueberlappt(
            "state folder place overlaps another mount",
        ));
    }
    Ok(ordner)
}

/// The package of the cloud harness is bound read-only; its folder on the host must lie apart from every folder the
/// harness can write (working folder, state folder, folder of the conversation), from the program folders and from the protected folders, and its
/// place inside must meet neither the working folder nor the place of the state folder. With the cell it must also lie
/// apart from `/usr` and from every source of `System::ro_binds`.
fn paket_lage_pruefen(b: &Beschreibung, quelle: &Path, ziel: &Path) -> Result<(), Fehler> {
    let neben = [b.arbeitsordner.as_path(), b.zustand.host.as_path()]
        .into_iter()
        .chain(b.zustand.gespraech.as_deref())
        .chain(b.programmordner.iter().map(PathBuf::as_path))
        .chain(b.geschuetzt.iter().map(PathBuf::as_path));
    for o in neben {
        if ueberlappt(quelle, o) {
            return Err(Fehler::Ueberlappt(
                "the package folder overlaps another folder",
            ));
        }
    }
    // with the cell the package is a forbidden place at its place inside; a source below `/usr` or below a source of
    // the system part would show the same files at a second path, where the cell does not forbid them
    let system = std::iter::once(Path::new("/usr"))
        .chain(b.system.ro_binds.iter().map(|(q, _)| Path::new(q.as_str())));
    if !b.zelle_verboten.is_empty() && system.into_iter().any(|o| ueberlappt(quelle, o)) {
        return Err(Fehler::Ueberlappt(
            "the package folder lies in a bound system folder",
        ));
    }
    let zustand_ziel = gast_pfad(&b.heim, &b.zustand.name);
    // the configuration files have fixed places below `.pi` and `.copilot` (checked above), never below `.cache`
    if ueberlappt(ziel, &b.arbeitsordner) || ueberlappt(ziel, &zustand_ziel) {
        return Err(Fehler::Ueberlappt(
            "the package place overlaps another mount",
        ));
    }
    Ok(())
}

/// The read-only files (the forwarder of the local route, the configuration files, the data files) must not lie in a
/// folder the harness can write: it could change them there on the host.
fn schreibbar_pruefen(b: &Beschreibung) -> Result<(), Fehler> {
    let mut schreibbar = vec![b.arbeitsordner.as_path(), b.zustand.host.as_path()];
    schreibbar.extend(b.zustand.gespraech.as_deref());
    let dateien = b
        .lokal_weiter
        .iter()
        .chain(b.dateien.iter().map(|d| &d.quelle))
        .chain(b.daten.iter().map(|d| &d.quelle));
    for datei in dateien {
        if schreibbar.iter().any(|o| ueberlappt(datei, o)) {
            return Err(Fehler::Ueberlappt(
                "a read-only file lies in a folder the harness can write",
            ));
        }
    }
    Ok(())
}

/// The files of the cloud exit are bound read-only, so the agent cannot change them inside; but a file that lies in a
/// folder the agent can write (working folder, state folder) could be changed through that folder on the host. The
/// files must lie outside both and must not be the folders themselves.
fn cloud_pruefen(b: &Beschreibung, c: &Cloud) -> Result<(), Fehler> {
    let mut schreibbar = vec![b.arbeitsordner.as_path(), b.zustand.host.as_path()];
    schreibbar.extend(b.zustand.gespraech.as_deref());
    for datei in [&c.weiter_programm, &c.bundle] {
        if schreibbar.iter().any(|o| ueberlappt(datei, o)) {
            return Err(Fehler::Ueberlappt(
                "a file of the cloud exit lies in a folder the harness can write",
            ));
        }
    }
    if c.weiter_programm == c.bundle {
        return Err(Fehler::Ueberlappt(
            "the program and the bundle of the cloud exit are the same file",
        ));
    }
    Ok(())
}

pub(crate) fn zeichen(zeile: &mut Vec<String>, teile: &[&str]) {
    zeile.extend(teile.iter().map(|t| (*t).to_owned()));
}

pub(crate) fn text(pfad: &Path) -> String {
    pfad.to_string_lossy().into_owned()
}

/// The argument list up to the `--`.
fn kopf_bauen(b: &Beschreibung) -> Vec<String> {
    let mut k: Vec<String> = Vec::new();
    zeichen(
        &mut k,
        &[
            "--unshare-user",
            "--disable-userns",
            "--unshare-pid",
            "--unshare-net",
            "--unshare-ipc",
            "--unshare-uts",
            "--unshare-cgroup",
            "--die-with-parent",
            "--cap-drop",
            "ALL",
            "--clearenv",
            "--hostname",
            "wb-einschluss",
        ],
    );
    if WURZEL_HARNESS.contains(&b.harness.as_str()) {
        zeichen(&mut k, &["--uid", "0", "--gid", "0"]);
    }
    zeichen(&mut k, &["--ro-bind", "/usr", "/usr"]);
    for (link_text, link) in &b.system.symlinks {
        zeichen(&mut k, &["--symlink", link_text, link]);
    }
    for (quelle, ziel) in &b.system.ro_binds {
        zeichen(&mut k, &["--ro-bind", quelle, ziel]);
    }
    zeichen(&mut k, &["--proc", "/proc", "--dev", "/dev"]);
    let tmp = TMP_BYTES.to_string();
    let klein = KLEIN_BYTES.to_string();
    zeichen(
        &mut k,
        &["--size", &tmp, "--perms", "0700", "--tmpfs", "/tmp"],
    );
    zeichen(
        &mut k,
        &["--size", &klein, "--perms", "0700", "--tmpfs", "/run"],
    );
    zeichen(&mut k, &["--perms", "0700", "--dir", "/run/user"]);
    let nutzer = format!("/run/user/{}", b.system.uid);
    zeichen(&mut k, &["--perms", "0700", "--dir", &nutzer]);
    let heim = text(&b.heim);
    zeichen(
        &mut k,
        &["--size", &klein, "--perms", "0700", "--tmpfs", &heim],
    );
    if b.harness == HARNESS_OPENCODE {
        zeichen(&mut k, &["--size", &klein]);
        k.extend(opencode_heim_teil(&b.heim));
    }
    programm_ketten_binden(&mut k, b);
    for ordner in &b.programmordner {
        let o = text(ordner);
        zeichen(&mut k, &["--ro-bind", &o, &o]);
    }
    let zustand_ziel = text(&gast_pfad(&b.heim, &b.zustand.name));
    zeichen(&mut k, &["--bind", &text(&b.zustand.host), &zustand_ziel]);
    ketten_binden(&mut k, b);
    copilot_pkg_binden(&mut k, b);
    // only the conversation passes from one session to the next, at its fixed place inside the empty state folder
    if let (Some(g), Some(ort)) = (&b.zustand.gespraech, gespraech_ort(&b.harness)) {
        let ziel = text(&gast_pfad(&gast_pfad(&b.heim, &b.zustand.name), ort));
        zeichen(&mut k, &["--bind", &text(g), &ziel]);
    }
    let arbeit = text(&b.arbeitsordner);
    zeichen(&mut k, &["--bind", &arbeit, &arbeit]);
    // the objects of the person, right after the working folder (contract 1, "Eigener Git-Ordner des Agenten")
    crate::git::binden(&mut k, b);
    nur_lesend_binden(&mut k, b);
    k.extend(crate::profil_zelle::teil_fuer(b));
    nur_lesend_machen(&mut k);
    umgebung_setzen(&mut k, b);
    zeichen(&mut k, &["--chdir", &arbeit]);
    k
}

/// The folders strictly between `heim` and `ziel`, each after its parent; none when `ziel` does not lie below `heim`. Each
/// of them must be a mount point, or the agent renames it and puts a folder of its own at the place ([`crate::KETTEN`]).
pub(crate) fn kette(heim: &Path, ziel: &Path) -> Vec<PathBuf> {
    let Ok(rest) = ziel.strip_prefix(heim) else {
        return Vec::new();
    };
    let teile: Vec<_> = rest.components().collect();
    let mut ort = heim.to_path_buf();
    let mut glieder = Vec::new();
    // places inside the Linux enclosure: joined with `/` on every host ([`gast_pfad`]), not with `Path::push`
    for teil in teile.iter().take(teile.len().saturating_sub(1)) {
        ort = gast_pfad(&ort, &teil.as_os_str().to_string_lossy());
        glieder.push(ort.clone());
    }
    glieder
}

/// The folders between the home and each program folder below it ([`kette`]), each after its parent and once. A tool
/// folder of the person such as `~/.local/bin` lies in the tmpfs of the home, and `bwrap` makes the folders above it
/// there, writable; the agent would rename `.local` and put a folder of its own with its own programs at the place. A
/// program folder right below the home (such as `~/.pyenv` as a whole) is a mount point itself and has none, and a
/// folder inside another program folder lies below a read-only place.
pub(crate) fn programm_glieder(b: &Beschreibung) -> Vec<PathBuf> {
    let mut glieder: Vec<PathBuf> = Vec::new();
    for ordner in &b.programmordner {
        for glied in kette(&b.heim, ordner) {
            let gebunden = b.programmordner.iter().any(|p| innerhalb(&glied, p));
            if !gebunden && !glieder.contains(&glied) {
                glieder.push(glied);
            }
        }
    }
    glieder
}

/// The places of [`programm_glieder`], right after the tmpfs of the home and before the program folders: each a tmpfs of
/// its own (mode 0700, [`KETTE_BYTES`]), so it is a mount point.
fn programm_ketten_binden(k: &mut Vec<String>, b: &Beschreibung) {
    let groesse = KETTE_BYTES.to_string();
    for ziel in programm_glieder(b) {
        zeichen(
            k,
            &[
                "--size",
                &groesse,
                "--perms",
                "0700",
                "--tmpfs",
                &text(&ziel),
            ],
        );
    }
}

/// The places of the chain of the description, as paths inside the enclosure, each after its parent and once: the
/// folders above the program folders below the home ([`programm_glieder`]), the folders of [`crate::KETTEN`] and of
/// [`crate::KETTEN_ZUSTAND`] of the harness and, with a package, the folders between the home and the package
/// ([`kette`]).
pub(crate) fn kettenorte(b: &Beschreibung) -> Vec<PathBuf> {
    let mut orte = programm_glieder(b);
    for ort in crate::ketten(&b.harness)
        .chain(crate::ketten_zustand(&b.harness))
        .map(|ort| gast_pfad(&b.heim, ort))
    {
        if !orte.contains(&ort) {
            orte.push(ort);
        }
    }
    if let Some(p) = &b.paket {
        let ziel = crate::beschreibung::paket_ziel(&b.heim, &p.plattform, &p.fassung);
        for glied in kette(&b.heim, &ziel) {
            if !orte.contains(&glied) {
                orte.push(glied);
            }
        }
    }
    orte
}

/// The folders of [`crate::KETTEN_ZUSTAND`] of the harness, as (folder in the state folder on the host, place inside the
/// enclosure), each after its parent. None when such a place does not lie inside the state folder.
pub(crate) fn zustand_glieder(b: &Beschreibung) -> Vec<(PathBuf, PathBuf)> {
    let zustand_ziel = gast_pfad(&b.heim, &b.zustand.name);
    crate::ketten_zustand(&b.harness)
        .filter_map(|ort| {
            let ziel = gast_pfad(&b.heim, ort);
            let rest = ziel.strip_prefix(&zustand_ziel).ok()?.to_path_buf();
            (!rest.as_os_str().is_empty()).then(|| (b.zustand.host.join(rest), ziel))
        })
        .collect()
}

/// The places of [`kettenorte`], right after the state folder and before every mount inside them, so each is a mount
/// point: a place of [`zustand_glieder`] as a bind of its folder in the state folder, every other place that is not the
/// state folder as a tmpfs of its own (mode 0700, [`KETTE_BYTES`]).
fn ketten_binden(k: &mut Vec<String>, b: &Beschreibung) {
    let zustand_ziel = gast_pfad(&b.heim, &b.zustand.name);
    let groesse = KETTE_BYTES.to_string();
    let aus_dem_zustand = zustand_glieder(b);
    let programme = programm_glieder(b);
    for ziel in kettenorte(b) {
        if programme.contains(&ziel) {
            continue;
        }
        if let Some((quelle, _)) = aus_dem_zustand.iter().find(|(_, z)| *z == ziel) {
            zeichen(k, &["--bind", &text(quelle), &text(&ziel)]);
        } else if ziel != zustand_ziel {
            zeichen(
                k,
                &[
                    "--size",
                    &groesse,
                    "--perms",
                    "0700",
                    "--tmpfs",
                    &text(&ziel),
                ],
            );
        }
    }
}

/// The check of [`ketten_binden`] in the text: each place of `kette` is the place of a `--tmpfs` or of a `--bind`, and that
/// comes before every other mount, link or folder inside it.
fn ketten_pruefen(kopf: &[String], kette: &[PathBuf]) -> Result<(), Fehler> {
    for ziel in kette {
        let ziel = ziel.as_path();
        let ist = |i: usize, option: &str| {
            kopf[i] == option && kopf.get(i + 1).is_some_and(|z| Path::new(z) == ziel)
        };
        let ist_bind =
            |i: usize| kopf[i] == "--bind" && kopf.get(i + 2).is_some_and(|z| Path::new(z) == ziel);
        let Some(stelle) = (0..kopf.len()).find(|&i| ist(i, "--tmpfs") || ist_bind(i)) else {
            return Err(Fehler::Verboten(
                "a folder above a protected place is no mount point",
            ));
        };
        let darin = kopf[..stelle]
            .windows(2)
            .any(|w| BAUEND.contains(&w[0].as_str()) && innerhalb(Path::new(&w[1]), ziel))
            || kopf[..stelle].windows(3).any(|w| {
                EINBINDUNGEN.contains(&w[0].as_str()) && innerhalb(Path::new(&w[2]), ziel)
            });
        if darin {
            return Err(Fehler::Verboten(
                "a folder above a protected place is no mount point",
            ));
        }
    }
    Ok(())
}

/// The folder of versions of copilot ([`crate::COPILOT_PKG_ZIEL`]) as text, inside the enclosure.
fn copilot_pkg_ordner(heim: &Path) -> String {
    text(&gast_pfad(heim, crate::beschreibung::COPILOT_PKG_ZIEL))
}

/// The words that lay the empty read-only tmpfs over the folder of versions of copilot, after its `--size`.
fn copilot_pkg_teil(ordner: &str) -> [&str; 6] {
    ["--perms", "0555", "--tmpfs", ordner, "--remount-ro", ordner]
}

/// The folder of versions of copilot as an empty read-only tmpfs, right after the state folder at `<home>/.copilot` and
/// its chain (contract 1, "Konfigurationsorte von copilot"). Mounting replaces emptying: it deletes nothing and leaves no
/// time between a check and the start. Other harnesses have no such part.
fn copilot_pkg_binden(k: &mut Vec<String>, b: &Beschreibung) {
    if b.harness != HARNESS_COPILOT {
        return;
    }
    let ordner = copilot_pkg_ordner(&b.heim);
    zeichen(k, &["--size", &KLEIN_BYTES.to_string()]);
    zeichen(k, &copilot_pkg_teil(&ordner));
}

/// The check of [`copilot_pkg_binden`] in the text of copilot: its run of words stands exactly once, after the bind of a
/// folder at `<home>/.copilot` (the state folder, itself a mount point), and no other word names the folder of versions
/// or a place below it, and no mount after the run lies on `<home>/.copilot` again. Without it copilot does not start.
/// [`Profil::bauen`] calls it; the small enclosure of the extraction ([`crate::paket`]) has no state folder and no such part.
fn copilot_pkg_pruefen(kopf: &[String], heim: &Path, harness: &str) -> Result<(), Fehler> {
    if harness != HARNESS_COPILOT {
        return Ok(());
    }
    let fehlt = Fehler::Verboten("profile of copilot lacks its empty read-only folder of versions");
    let ordner = copilot_pkg_ordner(heim);
    let teil = copilot_pkg_teil(&ordner);
    let Some(s) = kopf.windows(teil.len()).position(|w| w == teil) else {
        return Err(fehlt);
    };
    let oben = gast_pfad(heim, ".copilot");
    let auf_oben = |w: &[String]| {
        EINBINDUNGEN.contains(&w[0].as_str()) && w.get(2).is_some_and(|z| Path::new(z) == oben)
    };
    if !kopf[..s]
        .windows(3)
        .any(|w| w[0] == "--bind" && Path::new(&w[2]) == oben)
        || kopf[s..].windows(3).any(auf_oben)
    {
        return Err(fehlt);
    }
    let fremd = kopf
        .iter()
        .enumerate()
        .any(|(i, a)| i != s + 3 && i != s + 5 && innerhalb(Path::new(a), Path::new(&ordner)));
    if fremd {
        return Err(fehlt);
    }
    Ok(())
}

/// The read-only binds after the working folder: sockets, the read-only folders of configuration with the files in
/// them ([`crate::KONFIG_MASKEN`]), package, cloud part and data files, in this order.
fn nur_lesend_binden(k: &mut Vec<String>, b: &Beschreibung) {
    zeichen(k, &["--ro-bind", &text(&b.such_socket), GAST_SUCH_SOCKET]);
    if let Some(modell) = &b.modell_socket {
        zeichen(k, &["--ro-bind", &text(modell), GAST_MODELL_SOCKET]);
    }
    if let Some(anfordern) = &b.anfordern_socket {
        zeichen(k, &["--ro-bind", &text(anfordern), GAST_ANFORDERN_SOCKET]);
    }
    if let Some(gate) = &b.gate_socket {
        zeichen(k, &["--ro-bind", &text(gate), GAST_GATE_SOCKET]);
    }
    if let Some(mcp) = &b.mcp_socket {
        zeichen(k, &["--ro-bind", &text(mcp), GAST_MCP_SOCKET]);
    }
    if let Some(weiter) = &b.lokal_weiter {
        zeichen(k, &["--ro-bind", &text(weiter), GAST_WEITER]);
    }
    let masken: Vec<String> = konfig_masken(&b.harness)
        .map(|ort| text(&gast_pfad(&b.heim, ort)))
        .collect();
    let klein = KLEIN_BYTES.to_string();
    for ort in &masken {
        zeichen(
            k,
            &[
                "--size",
                &klein,
                "--perms",
                KONFIG_MASKE_MODUS,
                "--tmpfs",
                ort,
            ],
        );
    }
    for d in &b.dateien {
        zeichen(k, &["--ro-bind", &text(&d.quelle), &text(&d.ziel)]);
    }
    if mit_huelle(b) {
        let module = text(&gast_pfad(&b.heim, OPENCODE_MODULE));
        zeichen(k, &["--perms", "0700", "--dir", &module]);
    }
    if b.harness == HARNESS_OPENCODE {
        let link = text(&gast_pfad(&b.heim, OPENCODE_KONFIG_GITIGNORE));
        zeichen(k, &["--symlink", "/dev/null", &link]);
    }
    for ort in &masken {
        zeichen(k, &["--remount-ro", ort]);
    }
    if let Some(p) = &b.paket {
        let ziel = crate::beschreibung::paket_ziel(&b.heim, &p.plattform, &p.fassung);
        zeichen(k, &["--ro-bind", &text(&p.quelle), &text(&ziel)]);
    }
    if let Some(c) = &b.cloud {
        zeichen(
            k,
            &["--ro-bind", &text(&c.weiterreicher), GAST_MODELL_SOCKET],
        );
        zeichen(k, &["--ro-bind", &text(&c.weiter_programm), GAST_WEITER]);
        for ort in c.verteilung.bundle_orte() {
            zeichen(k, &["--ro-bind", &text(&c.bundle), ort]);
        }
    }
    for (fd, d) in (DATEN_FD..).zip(&b.daten) {
        let fd = fd.to_string();
        zeichen(
            k,
            &["--perms", "0644", "--ro-bind-data", &fd, &text(&d.ziel)],
        );
    }
}

/// The end of every mount part: `--remount-ro` for each place of [`NUR_LESEND`], in its order.
pub(crate) fn nur_lesend_machen(k: &mut Vec<String>) {
    for ort in NUR_LESEND {
        zeichen(k, &["--remount-ro", ort]);
    }
}

/// The folder of settings of opencode below the home ([`OPENCODE_HEIM_ORDNER`]), as text.
fn opencode_heim_ordner(heim: &Path) -> String {
    text(&gast_pfad(heim, OPENCODE_HEIM_ORDNER))
}

/// The words that make [`OPENCODE_HEIM_ORDNER`] (after its `--size`): an empty tmpfs with mode [`OPENCODE_HEIM_MODUS`],
/// in it the link [`OPENCODE_HEIM_GITIGNORE`] to `/dev/null`, then the folder read-only.
fn opencode_heim_teil(heim: &Path) -> Vec<String> {
    let ordner = opencode_heim_ordner(heim);
    let link = text(&gast_pfad(Path::new(&ordner), OPENCODE_HEIM_GITIGNORE));
    let mut k = Vec::new();
    zeichen(
        &mut k,
        &[
            "--perms",
            OPENCODE_HEIM_MODUS,
            "--tmpfs",
            &ordner,
            "--symlink",
            "/dev/null",
            &link,
            "--remount-ro",
            &ordner,
        ],
    );
    k
}

/// `true` when the description has the configuration of the shell of the gate for `opencode` ([`OPENCODE_KONFIG_ZIEL`]).
fn mit_huelle(b: &Beschreibung) -> bool {
    b.daten
        .iter()
        .any(|d| d.ziel == Path::new(OPENCODE_KONFIG_ZIEL))
}

/// The two variables of the channel of the mark ([`MARKE_VARIABLE`], [`VORLADER_VARIABLE`]): only for [`HARNESS_PI`],
/// both or neither, each exactly once, the channel with the value of [`MARKE_FD`], the preloader with `--require` and a
/// path that passes [`vorlader_gut`]. Neither is in [`ERLAUBTE_VARIABLEN`]:
/// no other value passes.
fn marke_umgebung_pruefen(kopf: &[String], harness: &str) -> Result<(), Fehler> {
    let werte = |n: &str| -> Vec<&String> {
        kopf.windows(3)
            .filter(|w| w[0] == "--setenv" && w[1] == n)
            .map(|w| &w[2])
            .collect()
    };
    let (kanal, vorlader) = (werte(MARKE_VARIABLE), werte(VORLADER_VARIABLE));
    if harness != HARNESS_PI {
        return Err(Fehler::Verboten("variable of another harness"));
    }
    let [kanal] = kanal.as_slice() else {
        return Err(Fehler::Verboten(
            "channel of the mark without its preloader",
        ));
    };
    let [vorlader] = vorlader.as_slice() else {
        return Err(Fehler::Verboten(
            "channel of the mark without its preloader",
        ));
    };
    let gut = **kanal == MARKE_FD.to_string()
        && vorlader
            .strip_prefix("--require ")
            .is_some_and(|p| vorlader_gut(Path::new(p)));
    if gut {
        Ok(())
    } else {
        Err(Fehler::Verboten(
            "variable of the mark with a value of its own",
        ))
    }
}

/// The `--setenv` part: the five base variables, the two of `pi`, those of `opencode`, with a cloud exit those of its harness,
/// and the eight of git when the description has a git part.
fn umgebung_setzen(k: &mut Vec<String>, b: &Beschreibung) {
    let u = &b.umgebung;
    for (name, wert) in [
        ("HOME", &u.home),
        ("PATH", &u.path),
        ("TERM", &u.term),
        ("LANG", &u.lang),
        ("TMPDIR", &u.tmpdir),
    ] {
        zeichen(k, &["--setenv", name, wert]);
    }
    if b.harness == HARNESS_PI {
        for (name, wert) in PI_UMGEBUNG {
            zeichen(k, &["--setenv", name, wert]);
        }
        if let Some(v) = &b.marke_vorlader {
            zeichen(k, &["--setenv", MARKE_VARIABLE, &MARKE_FD.to_string()]);
            zeichen(k, &["--setenv", VORLADER_VARIABLE, &vorlader_wert(v)]);
        }
    }
    if b.harness == HARNESS_OPENCODE {
        for (name, wert) in OPENCODE_UMGEBUNG {
            zeichen(k, &["--setenv", name, wert]);
        }
        if !mit_huelle(b) {
            zeichen(k, &["--setenv", OPENCODE_PURE.0, OPENCODE_PURE.1]);
        }
        for (name, ordner) in OPENCODE_ORDNER {
            zeichen(
                k,
                &["--setenv", name, &text(&opencode_ordner(&b.heim, ordner))],
            );
        }
    }
    if b.cloud.is_some() && b.harness == HARNESS_CLAUDE {
        zeichen(k, &["--setenv", "HTTPS_PROXY", &proxy_wert()]);
        for (name, wert) in CLAUDE_UMGEBUNG {
            zeichen(k, &["--setenv", name, wert]);
        }
    } else if b.cloud.is_some() {
        let proxy = proxy_wert();
        for (name, wert) in [
            ("COPILOT_GITHUB_TOKEN", COPILOT_PLATZHALTER),
            ("HTTPS_PROXY", proxy.as_str()),
            ("COPILOT_AUTO_UPDATE", "false"),
            ("COPILOT_MASCOT_BLINK", "0"),
        ] {
            zeichen(k, &["--setenv", name, wert]);
        }
    } else if b.harness == HARNESS_COPILOT {
        copilot_ohne_aktualisierung(k);
    }
    crate::git::umgebung(k, b);
}

/// copilot without a cloud exit keeps its automatic update off as well (contract 1, "Konfigurationsorte von copilot"): no
/// network in the enclosure today, but a later way with network must not let it fetch a newer version.
fn copilot_ohne_aktualisierung(k: &mut Vec<String>) {
    zeichen(k, &["--setenv", "COPILOT_AUTO_UPDATE", "false"]);
}

/// The environment as text: every `--setenv` names a variable of the allow list, and the cloud variables carry their
/// fixed values (the placeholder, never a token). The bus, the runtime folder and the certificate paths of the host
/// are not on the list, so none of them can be set. The variables of `opencode` belong to that harness only; the XDG
/// folders are the ones below the `HOME` the profile sets, so none of them can point at a folder of the host. Of git only the
/// eight variables of the session pass, together and in their fixed form ([`crate::git::umgebung_lesen`]).
pub(crate) fn umgebung_pruefen(kopf: &[String], harness: &str) -> Result<(), Fehler> {
    let proxy = proxy_wert();
    // the run with the shell of the gate: opencode loads the plugin of the configuration of the installation
    let huelle = kopf
        .windows(3)
        .any(|w| w[0] == "--ro-bind-data" && w[2] == OPENCODE_KONFIG_ZIEL);
    let heim = kopf
        .windows(3)
        .find(|w| w[0] == "--setenv" && w[1] == "HOME")
        .map(|w| PathBuf::from(&w[2]));
    for (i, option) in kopf.iter().enumerate() {
        if option != "--setenv" {
            continue;
        }
        let (Some(name), Some(wert)) = (kopf.get(i + 1), kopf.get(i + 2)) else {
            return Err(Fehler::Verboten("variable without a value"));
        };
        if name == MARKE_VARIABLE || name == VORLADER_VARIABLE {
            marke_umgebung_pruefen(kopf, harness)?;
            continue;
        }
        if crate::git::UMGEBUNG_NAMEN.contains(&name.as_str()) {
            crate::git::umgebung_lesen(kopf)?;
            continue;
        }
        if !ERLAUBTE_VARIABLEN.contains(&name.as_str()) {
            return Err(Fehler::Verboten("variable outside the allow list"));
        }
        let pi = PI_UMGEBUNG.iter().find(|(n, _)| n == name);
        if pi.is_some() && harness != HARNESS_PI {
            return Err(Fehler::Verboten("variable of another harness"));
        }
        let claude = CLAUDE_UMGEBUNG.iter().find(|(n, _)| n == name);
        if (claude.is_some() && harness != HARNESS_CLAUDE)
            || (name.starts_with("COPILOT_") && harness != HARNESS_COPILOT)
        {
            return Err(Fehler::Verboten("variable of another harness"));
        }
        let oc = OPENCODE_UMGEBUNG
            .iter()
            .chain([&OPENCODE_PURE])
            .find(|(n, _)| n == name);
        let oc_ordner = OPENCODE_ORDNER.iter().find(|(n, _)| n == name);
        if (oc.is_some() || oc_ordner.is_some()) && harness != HARNESS_OPENCODE {
            return Err(Fehler::Verboten("variable of another harness"));
        }
        if name == OPENCODE_PURE.0 && huelle {
            return Err(Fehler::Verboten(
                "OPENCODE_PURE in the run with the shell of the gate",
            ));
        }
        if let Some((_, ordner)) = oc_ordner {
            let soll = heim.as_deref().map(|h| text(&opencode_ordner(h, ordner)));
            if soll.as_deref() != Some(wert.as_str()) {
                return Err(Fehler::Verboten(
                    "folder of opencode outside its state folder",
                ));
            }
            continue;
        }
        let soll = match name.as_str() {
            _ if pi.is_some() => pi.map(|(_, w)| *w),
            _ if oc.is_some() => oc.map(|(_, w)| *w),
            _ if claude.is_some() => claude.map(|(_, w)| *w),
            "COPILOT_GITHUB_TOKEN" => Some(COPILOT_PLATZHALTER),
            "HTTPS_PROXY" => Some(proxy.as_str()),
            "COPILOT_AUTO_UPDATE" => Some("false"),
            "COPILOT_MASCOT_BLINK" => Some("0"),
            _ => None,
        };
        if soll.is_some_and(|s| s != wert) {
            return Err(Fehler::Verboten("cloud variable with a value of its own"));
        }
    }
    if harness == HARNESS_COPILOT
        && !kopf
            .windows(2)
            .any(|w| w[0] == "--setenv" && w[1] == "COPILOT_AUTO_UPDATE")
    {
        return Err(Fehler::Verboten(
            "COPILOT_AUTO_UPDATE of copilot is missing",
        ));
    }
    if harness == HARNESS_OPENCODE {
        let gesetzt = |n: &str| kopf.windows(2).any(|w| w[0] == "--setenv" && w[1] == n);
        let pflicht = OPENCODE_UMGEBUNG
            .iter()
            .chain(OPENCODE_ORDNER.iter())
            .map(|(n, _)| *n)
            .chain((!huelle).then_some(OPENCODE_PURE.0));
        for name in pflicht {
            if !gesetzt(name) {
                return Err(Fehler::Verboten("a fixed variable of opencode is missing"));
            }
        }
    }
    Ok(())
}

/// The remounts of [`NUR_LESEND`] stand in the text exactly once each and in their order, and no switch after the first
/// of them mounts, links or makes anything. `eigene` are the other places a remount may name: the folder of settings of
/// opencode ([`opencode_heim_pruefen`] checks it) and the read-only folders of configuration of the harness
/// ([`masken_pruefen`] checks them); none for a harness without them.
fn nur_lesend_pruefen(kopf: &[String], eigene: &[String]) -> Result<(), Fehler> {
    let stellen: Vec<(usize, &str)> = kopf
        .windows(2)
        .enumerate()
        .filter(|(_, w)| w[0] == "--remount-ro" && !eigene.contains(&w[1]))
        .map(|(i, w)| (i, w[1].as_str()))
        .collect();
    if !stellen.iter().map(|(_, o)| *o).eq(NUR_LESEND) {
        return Err(Fehler::Verboten(
            "profile lacks the read-only root at its end",
        ));
    }
    // the list equals NUR_LESEND, so it is not empty
    let erste = stellen[0].0;
    if kopf[erste..].iter().any(|a| BAUEND.contains(&a.as_str())) {
        return Err(Fehler::Verboten("a mount after the read-only root"));
    }
    Ok(())
}

/// The profile of opencode carries the part of its folder of settings below the home ([`opencode_heim_teil`]) exactly
/// once, as one run of words after the tmpfs of the home. No other word of the text names that folder or a path below
/// it. Other harnesses have no such part.
fn opencode_heim_pruefen(kopf: &[String], heim: &Path, harness: &str) -> Result<(), Fehler> {
    if harness != HARNESS_OPENCODE {
        return Ok(());
    }
    let fehlt = Fehler::Verboten("profile of opencode lacks its empty read-only .opencode");
    let teil = opencode_heim_teil(heim);
    let stellen: Vec<usize> = kopf
        .windows(teil.len())
        .enumerate()
        .filter(|(_, w)| *w == teil.as_slice())
        .map(|(i, _)| i)
        .collect();
    let &[s] = stellen.as_slice() else {
        return Err(fehlt);
    };
    // the tmpfs of the home stands before the part; one after it would hide the folder
    let heim_davor = kopf[..s]
        .windows(2)
        .any(|w| w[0] == "--tmpfs" && Path::new(&w[1]) == heim);
    if !heim_davor {
        return Err(fehlt);
    }
    let ordner = opencode_heim_ordner(heim);
    let fremd = kopf.iter().enumerate().any(|(i, a)| {
        !(s..s + teil.len()).contains(&i) && innerhalb(Path::new(a), Path::new(&ordner))
    });
    if fremd {
        return Err(Fehler::Verboten(
            "a word of the profile names the .opencode of opencode",
        ));
    }
    Ok(())
}

/// Options whose place is their first argument.
const ORT_ERSTES: [&str; 5] = ["--tmpfs", "--dir", "--proc", "--dev", "--mqueue"];

/// Options whose place is their second argument.
const ORT_ZWEITES: [&str; 9] = [
    "--bind",
    "--ro-bind",
    "--bind-try",
    "--ro-bind-try",
    "--dev-bind",
    "--dev-bind-try",
    "--symlink",
    "--ro-bind-data",
    "--chmod",
];

/// The place that the option at `i` mounts, makes or changes, when it is one of [`ORT_ERSTES`] or [`ORT_ZWEITES`].
pub(crate) fn ort_von(kopf: &[String], i: usize) -> Option<&str> {
    let option = kopf.get(i)?.as_str();
    let stelle = if ORT_ERSTES.contains(&option) {
        i + 1
    } else if ORT_ZWEITES.contains(&option) {
        i + 2
    } else {
        return None;
    };
    kopf.get(stelle).map(String::as_str)
}

/// Each read-only folder of configuration of the harness ([`crate::KONFIG_MASKEN`]) stands in the text as one
/// `--perms 0500 --tmpfs <place>` and one later `--remount-ro <place>`. Between them a word may name a path in it only as
/// the place of a `--ro-bind`, of a `--dir` (the empty `node_modules`, see [`module_pruefen`]) or of a link to
/// `/dev/null`; before and after them no word names it, apart from the value of a variable. No mount after the tmpfs
/// covers the place. A `--ro-bind` there binds only a fixed file of the harness ([`DATEI_ZIELE`], the lock file of
/// opencode). The profile of opencode carries the link `.gitignore` of its folder of configuration.
fn masken_pruefen(kopf: &[String], heim: &Path, harness: &str) -> Result<(), Fehler> {
    let fehlt = || Fehler::Verboten("profile lacks a read-only folder of configuration");
    for rel in konfig_masken(harness) {
        let ort = text(&gast_pfad(heim, rel));
        let ort_pfad = Path::new(&ort);
        let stellen = |option: &str| -> Vec<usize> {
            kopf.windows(2)
                .enumerate()
                .filter(|(_, w)| w[0] == option && w[1] == ort)
                .map(|(i, _)| i)
                .collect()
        };
        let (tmpfs, remount) = (stellen("--tmpfs"), stellen("--remount-ro"));
        let (&[t], &[r]) = (tmpfs.as_slice(), remount.as_slice()) else {
            return Err(fehlt());
        };
        if r < t || t < 2 || kopf[t - 2] != "--perms" || kopf[t - 1] != KONFIG_MASKE_MODUS {
            return Err(fehlt());
        }
        for (i, wort) in kopf.iter().enumerate() {
            if i == t + 1 || i == r + 1 || !innerhalb(Path::new(wort), ort_pfad) {
                continue;
            }
            let davor = |n: usize| i.checked_sub(n).map(|j| kopf[j].as_str());
            let feste_datei = DATEI_ZIELE
                .iter()
                .chain([&(HARNESS_OPENCODE, OPENCODE_SPERRE)])
                .any(|(h, rel)| *h == harness && gast_pfad(heim, rel) == Path::new(wort));
            let im_teil = i > t
                && i < r
                && ((davor(2) == Some("--ro-bind") && feste_datei)
                    || davor(1) == Some("--dir")
                    || (davor(2) == Some("--symlink") && davor(1) == Some("/dev/null")));
            if !im_teil && davor(2) != Some("--setenv") {
                return Err(Fehler::Verboten(
                    "a word names a read-only folder of configuration outside its part",
                ));
            }
        }
        let bedeckt = (t + 2..kopf.len()).any(|i| {
            ort_von(kopf, i).is_some_and(|z| z != ort && innerhalb(ort_pfad, Path::new(z)))
        });
        if bedeckt {
            return Err(Fehler::Verboten(
                "a mount covers a read-only folder of configuration",
            ));
        }
    }
    if harness == HARNESS_OPENCODE {
        let link = text(&gast_pfad(heim, OPENCODE_KONFIG_GITIGNORE));
        let da = kopf
            .windows(3)
            .any(|w| w[0] == "--symlink" && w[1] == "/dev/null" && w[2] == link);
        if !da {
            return Err(fehlt());
        }
    }
    Ok(())
}

/// `--uid` and `--gid` stand only in a profile of [`WURZEL_HARNESS`], and only with the value `0`.
fn benutzer_pruefen(kopf: &[String], harness: &str) -> Result<(), Fehler> {
    for (i, option) in kopf.iter().enumerate() {
        if (option == "--uid" || option == "--gid")
            && (kopf.get(i + 1).map(String::as_str) != Some("0")
                || !WURZEL_HARNESS.contains(&harness))
        {
            return Err(Fehler::Verboten(
                "user or group switch outside the profile of copilot",
            ));
        }
    }
    Ok(())
}

/// The session profile of a harness of [`WURZEL_HARNESS`] carries `--uid 0` and `--gid 0` (decision of the
/// orchestrator, 04.12.2026); without them copilot skips its policy without a warning (measured with 1.0.116).
fn wurzel_pruefen(kopf: &[String], harness: &str) -> Result<(), Fehler> {
    let paar = |option: &str| kopf.windows(2).any(|w| w[0] == option && w[1] == "0");
    if WURZEL_HARNESS.contains(&harness) && !(paar("--uid") && paar("--gid")) {
        return Err(Fehler::Verboten("profile of copilot lacks uid 0 or gid 0"));
    }
    Ok(())
}

/// Each `--ro-bind-data` stands right after `--perms 0644`, reads the next descriptor from [`DATEN_FD`] on, and binds
/// at a place of [`DATEN_ZIELE`] for the harness; the list of the tool cell reads
/// [`crate::profil_zelle::ZELLE_FD`] and binds at [`crate::zelle::ZELLE_VERBOTEN`].
fn daten_text_pruefen(kopf: &[String], harness: &str) -> Result<(), Fehler> {
    let mut naechster = DATEN_FD;
    for (i, option) in kopf.iter().enumerate() {
        if option != "--ro-bind-data" {
            continue;
        }
        let (Some(fd), Some(ziel)) = (kopf.get(i + 1), kopf.get(i + 2)) else {
            return Err(Fehler::Verboten("data file without a place"));
        };
        if i < 2 || kopf[i - 2] != "--perms" || kopf[i - 1] != "0644" {
            return Err(Fehler::Verboten("data file without mode 0644"));
        }
        // the list of the tool cell lies on its own descriptor above the channel of the mark
        let zelle = ziel == crate::zelle::ZELLE_VERBOTEN;
        let erwartet = if zelle {
            crate::profil_zelle::ZELLE_FD
        } else {
            naechster
        };
        if *fd != erwartet.to_string() {
            return Err(Fehler::Verboten("data file on another descriptor"));
        }
        if zelle {
            continue;
        }
        if !daten_ziel_erlaubt(harness, ziel) {
            return Err(Fehler::Verboten("data file at another place"));
        }
        naechster += 1;
    }
    Ok(())
}

/// The empty folder `node_modules` of opencode ([`OPENCODE_MODULE`]) stands in the text exactly when the configuration
/// of the shell of the gate is bound, with mode 0700; no other `--dir` below the home.
fn module_pruefen(kopf: &[String], heim: &Path) -> Result<(), Fehler> {
    let huelle = kopf
        .windows(3)
        .any(|w| w[0] == "--ro-bind-data" && w[2] == OPENCODE_KONFIG_ZIEL);
    let module = text(&gast_pfad(heim, OPENCODE_MODULE));
    let mut gefunden = false;
    for (i, w) in kopf.windows(2).enumerate() {
        if w[0] != "--dir" || !innerhalb(Path::new(&w[1]), heim) {
            continue;
        }
        if w[1] != module || i < 2 || kopf[i - 2] != "--perms" || kopf[i - 1] != "0700" {
            return Err(Fehler::Verboten(
                "folder below the home other than node_modules of opencode",
            ));
        }
        gefunden = true;
    }
    if gefunden != huelle {
        return Err(Fehler::Verboten(
            "node_modules of opencode only and always with the shell",
        ));
    }
    Ok(())
}

/// The check of the finished text, the successor of `tuer_grenze_pruefen` of the old door: required switches, none of
/// the forbidden ones, private `/run` with an empty `/run/user/<uid>`, an empty home before every mount below it, no
/// mount of `/`, of the home, of anything above it or of `/run/user`, no secret or login store anywhere, and each place of
/// `kette` ([`kettenorte`]) a mount point before every mount inside it.
pub(crate) fn kopf_pruefen(
    kopf: &[String],
    heim: &Path,
    harness: &str,
    uid: u32,
    kette: &[PathBuf],
) -> Result<(), Fehler> {
    let fehlt = |was: &'static str| Fehler::Verboten(was);
    let hat = |s: &str| kopf.iter().any(|k| k == s);
    let stelle =
        |option: &str, ziel: &str| kopf.windows(2).position(|w| w[0] == option && w[1] == ziel);
    if PFLICHT.iter().any(|s| !hat(s)) || stelle("--cap-drop", "ALL").is_none() {
        return Err(fehlt("profile lacks a required switch"));
    }
    if VERBOTEN.iter().any(|s| hat(s)) {
        return Err(fehlt("profile carries a forbidden switch"));
    }
    // the empty read-only folder of versions of copilot is a remount of its own as well (copilot_pkg_pruefen)
    let eigene: Vec<String> = (harness == HARNESS_OPENCODE)
        .then(|| opencode_heim_ordner(heim))
        .into_iter()
        .chain((harness == HARNESS_COPILOT).then(|| copilot_pkg_ordner(heim)))
        .chain(konfig_masken(harness).map(|ort| text(&gast_pfad(heim, ort))))
        .collect();
    nur_lesend_pruefen(kopf, &eigene)?;
    benutzer_pruefen(kopf, harness)?;
    daten_text_pruefen(kopf, harness)?;
    module_pruefen(kopf, heim)?;
    opencode_heim_pruefen(kopf, heim, harness)?;
    masken_pruefen(kopf, heim, harness)?;
    ketten_pruefen(kopf, kette)?;
    let nutzer = format!("/run/user/{uid}");
    if stelle("--tmpfs", &text(heim)).is_none() {
        return Err(fehlt("home is not a private tmpfs"));
    }
    if stelle("--tmpfs", "/run").is_none() || stelle("--dir", &nutzer).is_none() {
        return Err(fehlt("private /run with an empty /run/user/<uid> missing"));
    }
    // one pass in the order of the list: what comes before the clearing or before the home tmpfs is the fault
    let (mut geleert, mut heim_leer) = (false, false);
    for (i, option) in kopf.iter().enumerate() {
        match option.as_str() {
            "--clearenv" => geleert = true,
            "--setenv" if !geleert => return Err(fehlt("environment set before it is cleared")),
            "--tmpfs" if kopf.get(i + 1).is_some_and(|z| Path::new(z) == heim) => heim_leer = true,
            _ => {}
        }
        if option == "--symlink" || !EINBINDUNGEN.contains(&option.as_str()) {
            continue;
        }
        let (Some(quelle), Some(ziel)) = (kopf.get(i + 1), kopf.get(i + 2)) else {
            return Err(fehlt("mount without a place"));
        };
        let (quelle, ziel) = (Path::new(quelle), Path::new(ziel));
        if quelle == Path::new("/") || ziel == Path::new("/") {
            return Err(fehlt("mount of the root"));
        }
        // `/dev/null` as a source hides a file. One pair is allowed: the command of the human, read-only, at its place
        // in the package. Every other bind of `/dev/null` is refused.
        if quelle == Path::new("/dev/null")
            && !(option == "--ro-bind" && ziel == Path::new(ORDNERMARKE_PFAD))
        {
            return Err(fehlt(
                "bind of /dev/null other than over the command of the human",
            ));
        }
        if ziel == Path::new("/run/user")
            || innerhalb(ziel, Path::new("/run/user"))
            || innerhalb(heim, ziel)
        {
            return Err(fehlt("mount breaks the private run or home"));
        }
        if innerhalb(ziel, heim) && !heim_leer {
            return Err(fehlt("mount in the home before its tmpfs"));
        }
        for pfad in [quelle, ziel] {
            if hat_geheimnisteil(pfad) || beruehrt_anmeldespeicher(pfad, heim, harness) {
                return Err(Fehler::Verboten("secret or login store in a mount"));
            }
        }
    }
    Ok(())
}

impl Profil {
    /// Builds the profile from the description: checks the form, the deny lists and the overlaps, builds the argument
    /// list and checks it once more as text. It reads no file and starts nothing; [`Profil::vorpruefen`] does that.
    ///
    /// # Errors
    /// [`Fehler::BeschreibungUngueltig`], [`Fehler::Verboten`] or [`Fehler::Ueberlappt`].
    pub fn bauen(beschreibung: &Beschreibung) -> Result<Profil, Fehler> {
        felder_pruefen(beschreibung)?;
        verbote_pruefen(beschreibung)?;
        crate::profil_zelle::beschreibung_pruefen(beschreibung)?;
        let kopf = kopf_bauen(beschreibung);
        crate::profil_zelle::zelle_text_pruefen(
            &kopf,
            crate::profil_zelle::zelle_fd(beschreibung),
            &beschreibung.system.zelle_shells,
        )?;
        kopf_pruefen(
            &kopf,
            &beschreibung.heim,
            &beschreibung.harness,
            beschreibung.system.uid,
            &kettenorte(beschreibung),
        )?;
        wurzel_pruefen(&kopf, &beschreibung.harness)?;
        umgebung_pruefen(&kopf, &beschreibung.harness)?;
        copilot_pkg_pruefen(&kopf, &beschreibung.heim, &beschreibung.harness)?;
        crate::git::text_pruefen(&kopf, beschreibung)?;
        crate::git::umgebung_pruefen(&kopf, beschreibung)?;
        Ok(Profil {
            bwrap: PathBuf::from(BWRAP_PFAD),
            kopf,
            beschreibung: beschreibung.clone(),
        })
    }

    /// Takes `bwrap` from another absolute path. Only for a path the operator set in the configuration of the system
    /// (the start never takes it from a file of the session, from the environment or from the agent).
    #[must_use]
    pub fn mit_bwrap(mut self, pfad: PathBuf) -> Profil {
        self.bwrap = pfad;
        self
    }

    /// Whether the run carries the channel of the mark ([`MARKE_FD`]; [`Beschreibung::marke_vorlader`]).
    #[must_use]
    pub fn marke_kanal(&self) -> bool {
        self.beschreibung.marke_vorlader.is_some()
    }

    /// The path of `bwrap`.
    #[must_use]
    pub fn bwrap(&self) -> &Path {
        &self.bwrap
    }

    /// The description the profile was built from.
    #[must_use]
    pub fn beschreibung(&self) -> &Beschreibung {
        &self.beschreibung
    }

    /// The arguments of `bwrap`, without the program path: the switches, then `--`, then the program and its
    /// arguments of the description.
    ///
    /// `--die-with-parent` is in the list. It ends the session when the process that started `bwrap` dies, also by
    /// `SIGKILL`; without it the harness stays behind as an orphan (measured on the case `elternbindung`, with the
    /// counter probe). The kernel ties this signal to the *thread* that forked `bwrap`: when that thread ends after
    /// `bwrap` has set its signal, the session ends too (measured 25.11.2026 on the Linux build host: a thread that ended after the
    /// program inside ran took `bwrap` with it by `SIGKILL`; without the switch `bwrap` lived on). An older note said
    /// the opposite; it rested on a thread that ended before `bwrap` set its signal, and under load that race turned
    /// around. Duty of every starter: it forks `bwrap` from a thread that lives until the end of the session
    /// (`werkbank-lauf` forks the starter from its main thread). The case `elternbindung` holds both measurements, with
    /// the counter probes.
    ///
    /// This list has no anchor: the program starts as soon as `bwrap` has built the enclosure, also when the starter
    /// died during the set-up. It is the enclosure as such (the outside cases, the test run of the start). A session
    /// starts with [`Profil::argumente_gebunden`] ([`Profil::befehl`]).
    #[must_use]
    pub fn argumente(&self) -> Vec<String> {
        self.argumente_mit(&self.beschreibung.argv)
    }

    /// The list for another program in the same enclosure. With a cloud exit the program runs below the forwarder:
    /// `<forwarder> <port> <relay socket> -- <program> ...`.
    pub(crate) fn argumente_mit(&self, argv: &[String]) -> Vec<String> {
        let mut alle = self.kopf.clone();
        alle.push("--".to_owned());
        let port = if self.beschreibung.cloud.is_some() {
            Some(WEITER_PORT)
        } else if self.beschreibung.lokal_weiter.is_some() {
            Some(LOKAL_PORT)
        } else {
            None
        };
        if let Some(port) = port {
            alle.extend([
                GAST_WEITER.to_owned(),
                port.to_string(),
                GAST_MODELL_SOCKET.to_owned(),
                "--".to_owned(),
            ]);
        }
        alle.extend(argv.iter().cloned());
        alle
    }

    /// The arguments of the start of a session: [`Profil::argumente`] with the anchor ([`ANKER_SKRIPT`]) in front of
    /// the program (and in front of the forwarder): `... -- /usr/bin/sh -c <anchor> werkbank-anker <program> ...`.
    /// The program starts only once the binding to the starter holds; the starter holds the write end of the lifeline
    /// and puts its read end on descriptor [`LEINE_FD`].
    #[must_use]
    pub fn argumente_gebunden(&self) -> Vec<String> {
        let mut alle = self.argumente();
        let naht = self.kopf.len() + 1;
        alle.splice(
            naht..naht,
            anker(!self.beschreibung.zelle_verboten.is_empty()),
        );
        alle
    }

    /// The command of the start of a session ([`Profil::argumente_gebunden`]). It has an empty environment: `bwrap`
    /// needs nothing, and the harness gets its five variables from the profile. The caller sets the streams and puts
    /// the read end of the lifeline on descriptor [`LEINE_FD`]; the starter replaces its process by this command
    /// (`exec`), so the terminal stays the terminal of the harness.
    #[must_use]
    pub fn befehl(&self) -> Command {
        let mut c = Command::new(&self.bwrap);
        c.args(self.argumente_gebunden()).env_clear();
        c
    }
}

#[cfg(test)]
mod tests;
