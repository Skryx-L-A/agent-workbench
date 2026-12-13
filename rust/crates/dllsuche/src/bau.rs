//! The build-script half of the crate: libraries a program loads only after [`crate::haerten`].
//!
//! The loader resolves the static imports of a program before `main`, so the first step does not reach them. The linker flag
//! `/DEPENDENTLOADFLAG:0x800` covers the import table of the program itself, but not the imports of an imported library: the
//! system resolves those with the folder of the program first (a dummy `glu32.dll` in the program folder of the window stopped
//! its start with `0xC0000139`; `glu32.dll` is an import of `opengl32.dll`). A library that is loaded delayed is loaded on its
//! first call, after the first step, so it and its own imports come from `System32` only.
//!
//! A `build.rs` calls [`verzoegert`] with the program and its libraries. The choice between the targets reads only `TARGET`
//! and `CARGO_CFG_TARGET_ENV`, never the host. For `msvc` the function hands `/DELAYLOAD:<dll>` for every library and
//! `delayimp.lib` once to the linker of that program only. For `gnu` (GNU `ld` has no `/DELAYLOAD`) it builds a delayed import
//! library with `dlltool --output-delaylib` for every library with a list of exports in this module and links it as a static
//! library of the crate with `libdelayimp.a`, before the archives of the dependencies, for every target of the crate; any other library keeps a warning. Every
//! other target has no libraries to delay, and the function writes nothing. A library that cannot be
//! loaded later ends the program with an SEH exception of the delay helper (fail closed, no fixed exit code). A name with a
//! path separator, without `.dll`, twice in the list, or an empty list stop the build on every target.
//!
//! Only `std`, no `unsafe`: the module is the same on every host that builds a Windows program.

use std::io::Write as _;

/// The kind of target a build script builds for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Ziel {
    /// `x86_64-pc-windows-msvc` and the other Windows targets of the environment `msvc`.
    Msvc,
    /// The Windows targets of the environment `gnu` (`*-windows-gnu`, `*-windows-gnullvm`).
    Gnu,
    /// A Windows target of another environment.
    AnderesWindows,
    /// Every target that is not Windows.
    KeinWindows,
}

/// The target from `TARGET` and `CARGO_CFG_TARGET_ENV` of a build script. Windows is a triple with `-windows`; the environment
/// is `CARGO_CFG_TARGET_ENV`, without it the last part of the triple.
pub(crate) fn ziel_aus(target: &str, target_env: Option<&str>) -> Ziel {
    let mut teile = target.split('-');
    if !teile.any(|t| t == "windows") {
        return Ziel::KeinWindows;
    }
    let letzter = target.rsplit('-').next().unwrap_or_default();
    match target_env.unwrap_or(letzter) {
        "msvc" => Ziel::Msvc,
        "gnu" | "gnullvm" => Ziel::Gnu,
        _ => Ziel::AnderesWindows,
    }
}

/// Checks the program name and the libraries: a program name without blanks and without `=`, at least one library, every
/// library a plain file name `<name>.dll` without a path separator, each once.
fn pruefen(programm: &str, dlls: &[&str]) -> Result<(), String> {
    if programm.is_empty() || programm.contains(|c: char| c.is_whitespace() || c == '=') {
        return Err(format!("Programmname ungueltig: {programm:?}"));
    }
    if dlls.is_empty() {
        return Err(format!("{programm}: keine DLL"));
    }
    for (i, dll) in dlls.iter().enumerate() {
        let stamm = dll
            .len()
            .checked_sub(4)
            .filter(|&n| n > 0 && dll.is_char_boundary(n) && dll[n..].eq_ignore_ascii_case(".dll"));
        if stamm.is_none() || dll.contains(['/', '\\', ':']) || dll.contains(char::is_whitespace) {
            return Err(format!(
                "{programm}: DLL-Name ungueltig: {dll:?} (erwartet <name>.dll ohne Pfad)"
            ));
        }
        if dlls[..i].iter().any(|d| d.eq_ignore_ascii_case(dll)) {
            return Err(format!("{programm}: DLL doppelt: {dll}"));
        }
    }
    Ok(())
}

/// The lines for `msvc`: `/DELAYLOAD:<dll>` for every library and `delayimp.lib` once, each for the program only.
pub(crate) fn verzoegert_msvc(programm: &str, dlls: &[&str]) -> Vec<String> {
    dlls.iter()
        .map(|dll| format!("/DELAYLOAD:{dll}"))
        .chain(std::iter::once("delayimp.lib".to_owned()))
        .map(|arg| format!("cargo:rustc-link-arg-bin={programm}={arg}"))
        .collect()
}

/// The exports of `secur32.dll`: the 106 names of the import library `libsecur32.a` of mingw-w64-crt 14.0.0, sorted. The
/// delayed import library of the `gnu` way is built from them; a name the program imports and this list lacks comes from the
/// normal import library instead, and part (b) of `tests/statische_importe.rs` is then red.
const SECUR32: [&str; 106] = [
    "AcceptSecurityContext",
    "AcquireCredentialsHandleA",
    "AcquireCredentialsHandleW",
    "AddCredentialsA",
    "AddCredentialsW",
    "AddSecurityPackageA",
    "AddSecurityPackageW",
    "ApplyControlToken",
    "ChangeAccountPasswordA",
    "ChangeAccountPasswordW",
    "CloseLsaPerformanceData",
    "CollectLsaPerformanceData",
    "CompleteAuthToken",
    "CredMarshalTargetInfo",
    "CredParseUserNameWithType",
    "CredUnmarshalTargetInfo",
    "DecryptMessage",
    "DeleteSecurityContext",
    "DeleteSecurityPackageA",
    "DeleteSecurityPackageW",
    "EncryptMessage",
    "EnumerateSecurityPackagesA",
    "EnumerateSecurityPackagesW",
    "ExportSecurityContext",
    "FreeContextBuffer",
    "FreeCredentialsHandle",
    "GetComputerObjectNameA",
    "GetComputerObjectNameW",
    "GetSecurityUserInfo",
    "GetUserNameExA",
    "GetUserNameExW",
    "ImpersonateSecurityContext",
    "ImportSecurityContextA",
    "ImportSecurityContextW",
    "InitSecurityInterfaceA",
    "InitSecurityInterfaceW",
    "InitializeSecurityContextA",
    "InitializeSecurityContextW",
    "LsaCallAuthenticationPackage",
    "LsaConnectUntrusted",
    "LsaDeregisterLogonProcess",
    "LsaEnumerateLogonSessions",
    "LsaFreeReturnBuffer",
    "LsaGetLogonSessionData",
    "LsaLogonUser",
    "LsaLookupAuthenticationPackage",
    "LsaRegisterLogonProcess",
    "LsaRegisterPolicyChangeNotification",
    "LsaUnregisterPolicyChangeNotification",
    "MakeSignature",
    "OpenLsaPerformanceData",
    "QueryContextAttributesA",
    "QueryContextAttributesW",
    "QueryCredentialsAttributesA",
    "QueryCredentialsAttributesW",
    "QuerySecurityContextToken",
    "QuerySecurityPackageInfoA",
    "QuerySecurityPackageInfoW",
    "RevertSecurityContext",
    "SaslAcceptSecurityContext",
    "SaslEnumerateProfilesA",
    "SaslEnumerateProfilesW",
    "SaslGetContextOption",
    "SaslGetProfilePackageA",
    "SaslGetProfilePackageW",
    "SaslIdentifyPackageA",
    "SaslIdentifyPackageW",
    "SaslInitializeSecurityContextA",
    "SaslInitializeSecurityContextW",
    "SaslSetContextOption",
    "SealMessage",
    "SecCacheSspiPackages",
    "SecDeleteUserModeContext",
    "SecInitUserModeContext",
    "SeciAllocateAndSetCallFlags",
    "SeciAllocateAndSetIPAddress",
    "SeciFreeCallContext",
    "SecpFreeMemory",
    "SecpSetIPAddress",
    "SecpTranslateName",
    "SecpTranslateNameEx",
    "SetContextAttributesA",
    "SetContextAttributesW",
    "SetCredentialsAttributesA",
    "SetCredentialsAttributesW",
    "SspiCompareAuthIdentities",
    "SspiCopyAuthIdentity",
    "SspiDecryptAuthIdentity",
    "SspiEncodeAuthIdentityAsStrings",
    "SspiEncodeStringsAsAuthIdentity",
    "SspiEncryptAuthIdentity",
    "SspiExcludePackage",
    "SspiFreeAuthIdentity",
    "SspiGetTargetHostName",
    "SspiIsAuthIdentityEncrypted",
    "SspiLocalFree",
    "SspiMarshalAuthIdentity",
    "SspiPrepareForCredRead",
    "SspiPrepareForCredWrite",
    "SspiUnmarshalAuthIdentity",
    "SspiValidateAuthIdentity",
    "SspiZeroAuthIdentity",
    "TranslateNameA",
    "TranslateNameW",
    "UnsealMessage",
    "VerifySignature",
];

/// The libraries the `gnu` way can delay, with their exports. A library outside this table keeps the warning.
const GNU_NAMEN: [(&str, &[&str]); 1] = [("secur32.dll", &SECUR32)];

/// The exports of `dll` for the `gnu` way, without regard to case, or `None`.
fn gnu_namen(dll: &str) -> Option<&'static [&'static str]> {
    GNU_NAMEN
        .iter()
        .find(|(d, _)| d.eq_ignore_ascii_case(dll))
        .map(|(_, n)| *n)
}

/// The stem of the delayed import library of `dll`: `secur32.dll` gives `secur32_verzoegert` (`libsecur32_verzoegert.a`).
fn gnu_stamm(dll: &str) -> String {
    let klein = dll.to_ascii_lowercase();
    format!(
        "{}_verzoegert",
        klein.strip_suffix(".dll").unwrap_or(&klein)
    )
}

/// The module definition file of `dll` for `dlltool`.
fn gnu_def(dll: &str, namen: &[&str]) -> String {
    let mut text = format!("LIBRARY {}\nEXPORTS\n", dll.to_ascii_lowercase());
    for n in namen {
        text.push_str(n);
        text.push('\n');
    }
    text
}

/// The arguments of `dlltool` for `dll`, relative to `OUT_DIR`: `dlltool` takes the name of the output into a symbol of the
/// program (`__DLL_HANDLE_<name>`), so an absolute path would put the folder of the build into the program.
fn gnu_dlltool_argumente(dll: &str) -> Vec<String> {
    let stamm = gnu_stamm(dll);
    vec![
        "-d".to_owned(),
        format!("{stamm}.def"),
        "-D".to_owned(),
        dll.to_ascii_lowercase(),
        "-y".to_owned(),
        format!("lib{stamm}.a"),
    ]
}

/// The lines for `gnu` once the delayed import libraries of `bekannt` lie in `out_dir`: the folder for the linker, one
/// library per DLL and `libdelayimp.a` after them, and one warning for the libraries in `unbekannt`. The delayed import
/// library is a static library of the crate: rustc puts it into the archive of the crate, which stands on the line of the
/// linker before the archives of its dependencies, so its symbols `__imp_<name>` win over the imports that `windows-sys`
/// (0.61, `raw-dylib`) puts into its own archive. As a dynamic library (`-l`) it stood after those archives and changed
/// nothing (measured with `--print link-args` and the import table, 12.12.2026). The libraries count for every target of
/// the crate.
fn gnu_zeilen(programm: &str, bekannt: &[&str], unbekannt: &[&str], out_dir: &str) -> Vec<String> {
    let mut z = Vec::new();
    if !bekannt.is_empty() {
        z.push("cargo:rerun-if-env-changed=DLLTOOL".to_owned());
        z.push(format!("cargo:rustc-link-search=native={out_dir}"));
        z.extend(
            bekannt
                .iter()
                .map(|d| format!("cargo:rustc-link-lib=static={}", gnu_stamm(d))),
        );
        z.push("cargo:rustc-link-lib=dylib=delayimp".to_owned());
    }
    if !unbekannt.is_empty() {
        z.push(format!(
            "cargo:warning={programm}: nicht verzoegert geladen ({}), Ziel windows-gnu: GNU ld kennt kein /DELAYLOAD und \
             dllsuche::bau hat fuer diese DLLs keine Namensliste; die DLLs bleiben statische Importe und ihre Folgeimporte \
             kommen aus dem Programmordner, wenn dort eine liegt",
            unbekannt.join(", ")
        ));
    }
    z
}

/// Builds the delayed import library of `dll` in `out_dir` with `dlltool --output-delaylib` (`-y`): `DLLTOOL` when set,
/// else `<arch>-w64-mingw32-dlltool` of the mingw-w64 cross tools.
fn gnu_bauen(dll: &str, namen: &[&str], out_dir: &std::path::Path) -> Result<(), String> {
    let def = out_dir.join(format!("{}.def", gnu_stamm(dll)));
    std::fs::write(&def, gnu_def(dll, namen)).map_err(|e| format!("{}: {e}", def.display()))?;
    let werkzeug = std::env::var("DLLTOOL").unwrap_or_else(|_| {
        let arch = std::env::var("CARGO_CFG_TARGET_ARCH").unwrap_or_else(|_| "x86_64".to_owned());
        format!("{arch}-w64-mingw32-dlltool")
    });
    let status = std::process::Command::new(&werkzeug)
        .args(gnu_dlltool_argumente(dll))
        .current_dir(out_dir)
        .status()
        .map_err(|e| format!("{werkzeug}: {e}"))?;
    if status.success() {
        Ok(())
    } else {
        Err(format!("{werkzeug} fuer {dll}: {status}"))
    }
}

/// The lines for `gnu`: for every library with a list of exports (`GNU_NAMEN`) a delayed import library from
/// `dlltool --output-delaylib` in `OUT_DIR`, linked before the normal import library, and `libdelayimp.a` of mingw-w64; for
/// every other library the warning that it stays a static import.
///
/// # Panics
///
/// When `OUT_DIR` is missing or `dlltool` fails for a library with a list; the build then stops (fail closed).
pub(crate) fn verzoegert_gnu(programm: &str, dlls: &[&str]) -> Vec<String> {
    let (bekannt, unbekannt): (Vec<&str>, Vec<&str>) =
        dlls.iter().partition(|d| gnu_namen(d).is_some());
    if bekannt.is_empty() {
        return gnu_zeilen(programm, &[], &unbekannt, "");
    }
    let Some(out_dir) = std::env::var_os("OUT_DIR") else {
        panic!("dllsuche::bau::verzoegert: {programm}: OUT_DIR fehlt (nur aus build.rs)");
    };
    let out_dir = std::path::PathBuf::from(out_dir);
    for dll in &bekannt {
        let namen = gnu_namen(dll).unwrap_or_default();
        gnu_bauen(dll, namen, &out_dir)
            .unwrap_or_else(|f| panic!("dllsuche::bau::verzoegert: {programm}: {f}"));
    }
    gnu_zeilen(programm, &bekannt, &unbekannt, &out_dir.to_string_lossy())
}

/// The lines of the build script for the target `ziel`, or the error of a wrong call.
pub(crate) fn zeilen(ziel: Ziel, programm: &str, dlls: &[&str]) -> Result<Vec<String>, String> {
    pruefen(programm, dlls)?;
    Ok(match ziel {
        Ziel::Msvc => verzoegert_msvc(programm, dlls),
        Ziel::Gnu => verzoegert_gnu(programm, dlls),
        Ziel::AnderesWindows => vec![format!(
            "cargo:warning={programm}: nicht verzoegert geladen ({}): unbekannte Windows-Umgebung",
            dlls.join(", ")
        )],
        Ziel::KeinWindows => Vec::new(),
    })
}

/// From `build.rs` of the crate of `programm`: the libraries `dlls` (`<name>.dll`) are loaded on their first call, after
/// [`crate::haerten`], instead of before `main`. `main` of the program must start with that step (test
/// `tests/dll_suche_schutz.rs`).
///
/// # Panics
///
/// When `TARGET` is missing (no build script), and on a wrong call (see [`zeilen`]); the build then stops.
pub fn verzoegert(programm: &str, dlls: &[&str]) {
    let target = std::env::var("TARGET")
        .expect("dllsuche::bau::verzoegert: TARGET fehlt (nur aus build.rs)");
    let env = std::env::var("CARGO_CFG_TARGET_ENV").ok();
    let ziel = ziel_aus(&target, env.as_deref());
    let zeilen =
        zeilen(ziel, programm, dlls).unwrap_or_else(|f| panic!("dllsuche::bau::verzoegert: {f}"));
    let mut aus = std::io::stdout().lock();
    for z in zeilen {
        writeln!(aus, "{z}").expect("stdout of the build script");
    }
}

/// The calls of [`verzoegert`] in the text of a `build.rs`, each as program and libraries, for the tests of this crate.
/// Comments after `//` do not count, nor does whitespace. A call must name the program and every library as a plain string
/// literal; a text that names `dllsuche` and `verzoegert` but has no readable call is an error, so a call the tests cannot read
/// never counts as no call.
///
/// # Errors
///
/// The first call that is not of the form `verzoegert("<programm>", &["<dll>", ...])`, or no readable call in a text that
/// names `dllsuche` and `verzoegert`.
pub fn aufrufe_lesen(build_rs: &str) -> Result<Vec<(String, Vec<String>)>, String> {
    let code: String = build_rs
        .lines()
        .map(|z| z.split_once("//").map_or(z, |(vorn, _)| vorn))
        .flat_map(str::chars)
        .filter(|c| !c.is_whitespace())
        .collect();
    let marke = "verzoegert(";
    let mut aufrufe = Vec::new();
    for (i, _) in code.match_indices(marke) {
        if code[..i]
            .chars()
            .next_back()
            .is_some_and(|c| c.is_alphanumeric() || c == '_')
        {
            continue;
        }
        let rest = &code[i + marke.len()..];
        let lesbar = || -> Option<(String, Vec<String>)> {
            let rest = rest.strip_prefix('"')?;
            let (programm, rest) = rest.split_once('"')?;
            let rest = rest.strip_prefix(",&[")?;
            let (liste, rest) = rest.split_once(']')?;
            if !(rest.starts_with(')') || rest.starts_with(",)")) {
                return None;
            }
            let dlls = liste
                .split(',')
                .filter(|d| !d.is_empty())
                .map(|d| {
                    d.strip_prefix('"')
                        .and_then(|d| d.strip_suffix('"'))
                        .filter(|d| !d.contains('"'))
                        .map(str::to_owned)
                })
                .collect::<Option<Vec<_>>>()?;
            Some((programm.to_owned(), dlls))
        };
        aufrufe.push(lesbar().ok_or_else(|| {
            format!(
                "Aufruf von verzoegert nicht lesbar (nur Literale): {}",
                rest.chars().take(60).collect::<String>()
            )
        })?);
    }
    if aufrufe.is_empty() && code.contains("dllsuche") && code.contains("verzoegert") {
        return Err("dllsuche und verzoegert genannt, aber kein lesbarer Aufruf".to_owned());
    }
    Ok(aufrufe)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn die_aufrufe_eines_build_rs_werden_gelesen() {
        let text = "// verzoegert(\"kommentar\", &[\"x.dll\"])\nfn main() {\n    dllsuche::bau::verzoegert(\n        \"werkbank-fenster\",\n        &[\n            \"opengl32.dll\",\n            \"dwmapi.dll\",\n        ],\n    );\n    bau::verzoegert(\"p\", &[\"a.dll\"]);\n}\n";
        assert_eq!(
            aufrufe_lesen(text),
            Ok(vec![
                (
                    "werkbank-fenster".to_owned(),
                    vec!["opengl32.dll".to_owned(), "dwmapi.dll".to_owned()]
                ),
                ("p".to_owned(), vec!["a.dll".to_owned()]),
            ])
        );
        assert_eq!(aufrufe_lesen("fn main() {}\n"), Ok(Vec::new()));
        // a call with anything but literals, or an alias, is an error, never no call
        for falsch in [
            "dllsuche::bau::verzoegert(NAME, &[\"a.dll\"]);",
            "dllsuche::bau::verzoegert(\"p\", &DLLS);",
            "dllsuche::bau::verzoegert(\"p\", &[A, \"b.dll\"]);",
            "dllsuche::bau::verzoegert(\"p\", &[\"a.dll\"], x);",
            "use dllsuche::bau::verzoegert as v;\nfn main() { v(\"p\", &[\"a.dll\"]); }",
        ] {
            assert!(aufrufe_lesen(falsch).is_err(), "{falsch}");
        }
        // another function whose name ends the same way does not count
        assert_eq!(
            aufrufe_lesen("fn main() { nicht_verzoegert(1); }"),
            Ok(Vec::new())
        );
    }

    const DLLS: [&str; 2] = ["opengl32.dll", "dwmapi.dll"];

    #[test]
    fn das_ziel_kommt_aus_target_und_target_env() {
        assert_eq!(ziel_aus("x86_64-pc-windows-msvc", Some("msvc")), Ziel::Msvc);
        assert_eq!(ziel_aus("x86_64-pc-windows-msvc", None), Ziel::Msvc);
        assert_eq!(
            ziel_aus("aarch64-pc-windows-msvc", Some("msvc")),
            Ziel::Msvc
        );
        assert_eq!(ziel_aus("x86_64-pc-windows-gnu", Some("gnu")), Ziel::Gnu);
        assert_eq!(ziel_aus("x86_64-pc-windows-gnu", None), Ziel::Gnu);
        assert_eq!(ziel_aus("x86_64-pc-windows-gnullvm", None), Ziel::Gnu);
        assert_eq!(
            ziel_aus("x86_64-pc-windows-gnullvm", Some("gnu")),
            Ziel::Gnu
        );
        assert_eq!(
            ziel_aus("x86_64-pc-windows-xyz", None),
            Ziel::AnderesWindows
        );
        // CARGO_CFG_TARGET_ENV wins over the last part of the triple
        assert_eq!(ziel_aus("x86_64-pc-windows-msvc", Some("gnu")), Ziel::Gnu);
        assert_eq!(ziel_aus("x86_64-pc-windows-gnu", Some("msvc")), Ziel::Msvc);
        assert_eq!(
            ziel_aus("x86_64-pc-windows-msvc", Some("")),
            Ziel::AnderesWindows
        );
        // not Windows, whatever the environment
        assert_eq!(
            ziel_aus("x86_64-unknown-linux-gnu", Some("gnu")),
            Ziel::KeinWindows
        );
        assert_eq!(
            ziel_aus("aarch64-apple-darwin", Some("")),
            Ziel::KeinWindows
        );
        assert_eq!(
            ziel_aus("x86_64-unknown-linux-msvc", Some("msvc")),
            Ziel::KeinWindows
        );
        assert_eq!(ziel_aus("windowsx-pc-linux-gnu", None), Ziel::KeinWindows);
        assert_eq!(ziel_aus("", None), Ziel::KeinWindows);
    }

    #[test]
    fn msvc_verzoegert_jede_dll_und_bindet_delayimp_einmal_nur_fuer_das_programm() {
        assert_eq!(
            zeilen(Ziel::Msvc, "werkbank-fenster", &DLLS),
            Ok(vec![
                "cargo:rustc-link-arg-bin=werkbank-fenster=/DELAYLOAD:opengl32.dll".to_owned(),
                "cargo:rustc-link-arg-bin=werkbank-fenster=/DELAYLOAD:dwmapi.dll".to_owned(),
                "cargo:rustc-link-arg-bin=werkbank-fenster=delayimp.lib".to_owned(),
            ])
        );
        assert_eq!(
            zeilen(Ziel::Msvc, "p", &["a.DLL"]),
            Ok(vec![
                "cargo:rustc-link-arg-bin=p=/DELAYLOAD:a.DLL".to_owned(),
                "cargo:rustc-link-arg-bin=p=delayimp.lib".to_owned(),
            ])
        );
    }

    #[test]
    fn gnu_baut_nichts_und_warnt_mit_grund() {
        let z = zeilen(Ziel::Gnu, "werkbank-fenster", &DLLS).expect("gnu");
        assert_eq!(z, verzoegert_gnu("werkbank-fenster", &DLLS));
        assert_eq!(z.len(), 1);
        assert!(
            z[0].starts_with("cargo:warning=werkbank-fenster: nicht verzoegert geladen (opengl32.dll, dwmapi.dll)"),
            "{z:?}"
        );
        assert!(z[0].contains("kein /DELAYLOAD"), "{z:?}");
        assert!(!z[0].contains('\n'), "a warning is one line: {z:?}");
        assert!(z.iter().all(|l| !l.contains("rustc-link")), "{z:?}");
        let andere = zeilen(Ziel::AnderesWindows, "p", &["a.dll"]).expect("anderes");
        assert_eq!(andere.len(), 1);
        assert!(
            andere[0].starts_with("cargo:warning=p: nicht verzoegert geladen (a.dll)"),
            "{andere:?}"
        );
    }

    /// The nine functions of `secur32.dll` that the programs import (import tables of the delivery build, 12.12.2026); each is
    /// a forwarder to `sspicli.dll`.
    const SECUR32_IMPORTE: [&str; 9] = [
        "AcceptSecurityContext",
        "AcquireCredentialsHandleA",
        "DecryptMessage",
        "DeleteSecurityContext",
        "EncryptMessage",
        "FreeContextBuffer",
        "FreeCredentialsHandle",
        "InitializeSecurityContextW",
        "QueryContextAttributesW",
    ];

    #[test]
    fn gnu_namensliste_von_secur32_ist_sortiert_eindeutig_und_deckt_die_importe() {
        assert!(SECUR32.windows(2).all(|w| w[0] < w[1]), "sorted, each once");
        assert!(
            SECUR32
                .iter()
                .all(|n| !n.is_empty() && n.chars().all(|c| c.is_ascii_alphanumeric()))
        );
        for f in SECUR32_IMPORTE {
            assert!(SECUR32.contains(&f), "{f}");
        }
        assert_eq!(gnu_namen("SECUR32.DLL"), Some(&SECUR32[..]));
        assert_eq!(gnu_namen("opengl32.dll"), None);
        assert_eq!(gnu_namen("secur32"), None);
    }

    #[test]
    fn gnu_def_und_dlltool_aufruf_sind_relativ_zum_out_dir() {
        let def = gnu_def("Secur32.dll", &["A", "B"]);
        assert_eq!(def, "LIBRARY secur32.dll\nEXPORTS\nA\nB\n");
        let args = gnu_dlltool_argumente("Secur32.dll");
        assert_eq!(
            args,
            [
                "-d",
                "secur32_verzoegert.def",
                "-D",
                "secur32.dll",
                "-y",
                "libsecur32_verzoegert.a"
            ]
        );
        assert!(
            args.iter().all(|a| !a.contains(['/', '\\'])),
            "no path: {args:?}"
        );
    }

    #[test]
    fn gnu_linkt_die_verzoegerte_bibliothek_vor_delayimp_und_warnt_fuer_den_rest() {
        assert_eq!(
            gnu_zeilen("modellweg", &["secur32.dll"], &[], "/aus"),
            [
                "cargo:rerun-if-env-changed=DLLTOOL",
                "cargo:rustc-link-search=native=/aus",
                "cargo:rustc-link-lib=static=secur32_verzoegert",
                "cargo:rustc-link-lib=dylib=delayimp",
            ]
        );
        let gemischt = gnu_zeilen("p", &["secur32.dll"], &["opengl32.dll"], "/aus");
        assert_eq!(gemischt.len(), 5);
        assert!(
            gemischt[4].starts_with("cargo:warning=p: nicht verzoegert geladen (opengl32.dll)")
        );
        assert!(
            !gemischt[4].contains("secur32"),
            "only the rest is named: {gemischt:?}"
        );
        // without a library of the table: the warning alone, no dlltool and no OUT_DIR
        assert_eq!(
            verzoegert_gnu("p", &["opengl32.dll"]),
            gnu_zeilen("p", &[], &["opengl32.dll"], "")
        );
    }

    #[test]
    fn gnu_ohne_out_dir_bricht_der_aufruf_ab() {
        // the test process is no build script of this crate: cargo sets OUT_DIR for build scripts only
        assert!(
            std::env::var_os("OUT_DIR").is_none(),
            "OUT_DIR is set in the test process"
        );
        let ende = std::panic::catch_unwind(|| verzoegert_gnu("p", &["secur32.dll"]));
        assert!(
            ende.is_err(),
            "the gnu way without OUT_DIR must stop the build"
        );
    }

    #[test]
    fn linux_und_macos_schreiben_nichts() {
        assert_eq!(
            zeilen(Ziel::KeinWindows, "werkbank-fenster", &DLLS),
            Ok(Vec::new())
        );
    }

    #[test]
    fn ein_falscher_aufruf_ist_auf_jedem_ziel_ein_fehler() {
        for ziel in [
            Ziel::Msvc,
            Ziel::Gnu,
            Ziel::AnderesWindows,
            Ziel::KeinWindows,
        ] {
            let fehler = |p: &str, d: &[&str]| {
                zeilen(ziel, p, d)
                    .err()
                    .unwrap_or_else(|| panic!("kein Fehler: {ziel:?} {p:?} {d:?}"))
            };
            assert_eq!(fehler("p", &[]), "p: keine DLL");
            for falsch in [
                "opengl32",
                ".dll",
                "dll",
                "",
                "opengl32.dl",
                "opengl32.exe",
                "C:\\Windows\\System32\\opengl32.dll",
                "sub/opengl32.dll",
                "sub\\opengl32.dll",
                "c:opengl32.dll",
                "open gl32.dll",
                "ä.dl",
            ] {
                assert!(
                    fehler("p", &["a.dll", falsch]).starts_with("p: DLL-Name ungueltig: "),
                    "{falsch:?}"
                );
            }
            assert_eq!(fehler("p", &["a.dll", "A.DLL"]), "p: DLL doppelt: A.DLL");
            for programm in ["", "werkbank fenster", "a=b"] {
                assert!(fehler(programm, &["a.dll"]).starts_with("Programmname ungueltig"));
            }
        }
    }

    #[test]
    fn ohne_target_bricht_der_aufruf_ab() {
        // the test process is no build script: cargo sets TARGET for build scripts only
        assert!(
            std::env::var_os("TARGET").is_none(),
            "TARGET is set in the test process"
        );
        let ende = std::panic::catch_unwind(|| verzoegert("p", &["a.dll"]));
        assert!(
            ende.is_err(),
            "verzoegert without TARGET must stop the build"
        );
    }
}
