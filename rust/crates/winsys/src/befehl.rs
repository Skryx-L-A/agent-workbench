//! The pure parts of a start with its own `CreateProcessW` ([`crate::im_job_starten_mit_kanal`]): the command line, the environment
//! block and the list of the handles the child inherits. `std::process::Command` has no list of handles (addendum "Kanal der
//! Marke", `rust/spec/start/marke-kanal.md`, section 5 point 1), so this start builds the three itself.

use crate::Fehler;

/// The command line of `argv` by the rules of the C runtime of Windows (`CommandLineToArgvW`), with a closing NUL: the program
/// always in quotes; every further argument that is empty or holds a space, a tab, a line feed, a vertical tab or a quote in
/// quotes, backslashes in front of a quote doubled.
///
/// # Errors
/// [`Fehler::Form`] for an empty `argv`, an empty program, a program with a quote (it cannot be written there) and a NUL anywhere.
pub(crate) fn befehlszeile(argv: &[String]) -> Result<Vec<u16>, Fehler> {
    let (programm, rest) = argv.split_first().ok_or(Fehler::Form)?;
    if programm.is_empty() || programm.contains('"') || argv.iter().any(|a| a.contains('\0')) {
        return Err(Fehler::Form);
    }
    let mut zeile = format!("\"{programm}\"");
    for arg in rest {
        zeile.push(' ');
        if !arg.is_empty() && !arg.contains([' ', '\t', '\n', '\u{b}', '"']) {
            zeile.push_str(arg);
            continue;
        }
        zeile.push('"');
        let mut schraeg = 0;
        for c in arg.chars() {
            if c == '\\' {
                schraeg += 1;
                continue;
            }
            let anzahl = if c == '"' { 2 * schraeg + 1 } else { schraeg };
            zeile.extend(std::iter::repeat_n('\\', anzahl));
            zeile.push(c);
            schraeg = 0;
        }
        zeile.extend(std::iter::repeat_n('\\', 2 * schraeg));
        zeile.push('"');
    }
    Ok(zeile.encode_utf16().chain(std::iter::once(0)).collect())
}

/// The environment block of `umgebung` for `CREATE_UNICODE_ENVIRONMENT`: each `name=value` with its NUL, sorted by the name
/// without regard to case, as the system wants it, and one more NUL at the end. Nothing of the own environment comes in.
///
/// # Errors
/// [`Fehler::Form`] for an empty list, an empty name, a name with `=`, a NUL anywhere and a name that stands twice (without regard to
/// case): which of the two the child would read is not fixed.
pub(crate) fn umgebungsblock(umgebung: &[(String, String)]) -> Result<Vec<u16>, Fehler> {
    let mut sortiert: Vec<(String, &str, &str)> = umgebung
        .iter()
        .map(|(n, w)| (n.to_uppercase(), n.as_str(), w.as_str()))
        .collect();
    sortiert.sort();
    let form = |(_, n, w): &(String, &str, &str)| {
        !n.is_empty() && !n.contains(['=', '\0']) && !w.contains('\0')
    };
    if sortiert.is_empty()
        || !sortiert.iter().all(form)
        || sortiert.windows(2).any(|p| p[0].0 == p[1].0)
    {
        return Err(Fehler::Form);
    }
    let mut block: Vec<u16> = Vec::new();
    for (_, n, w) in sortiert {
        block.extend(format!("{n}={w}\0").encode_utf16());
    }
    block.push(0);
    Ok(block)
}

/// The handles of `PROC_THREAD_ATTRIBUTE_HANDLE_LIST`: the read end `kanal` of the channel and the standard handles that are there,
/// nothing else (section 5 point 1 of the addendum). `CreateProcessW` refuses a list that names a handle twice, so each stands once.
pub(crate) fn griffliste(kanal: usize, standard: [Option<usize>; 3]) -> Vec<usize> {
    let mut v = vec![kanal];
    for g in standard.into_iter().flatten() {
        if !v.contains(&g) {
            v.push(g);
        }
    }
    v
}

#[cfg(test)]
mod tests {
    use super::*;

    fn zeile(argv: &[&str]) -> Result<String, Fehler> {
        let argv: Vec<String> = argv.iter().map(|a| (*a).to_owned()).collect();
        befehlszeile(&argv).map(|w| String::from_utf16(&w).expect("text"))
    }

    fn block(umgebung: &[(&str, &str)]) -> Result<String, Fehler> {
        let u: Vec<(String, String)> = umgebung
            .iter()
            .map(|(n, w)| ((*n).to_owned(), (*w).to_owned()))
            .collect();
        umgebungsblock(&u).map(|w| String::from_utf16(&w).expect("text"))
    }

    /// The line of the C runtime: the quotes, the doubled backslashes only in front of a quote, the empty argument, the NUL at the end.
    #[test]
    fn the_command_line_keeps_every_argument() {
        for (argv, soll) in [
            (&[r"C:\p\k.exe"][..], "\"C:\\p\\k.exe\"\0"),
            (
                &[r"C:\Program Files\k.exe", "--starter", "geerbt"],
                "\"C:\\Program Files\\k.exe\" --starter geerbt\0",
            ),
            (&["k", ""], "\"k\" \"\"\0"),
            (&["k", "a b"], "\"k\" \"a b\"\0"),
            (
                &["k", "a\tb", "a\nb", "a\u{b}b"],
                "\"k\" \"a\tb\" \"a\nb\" \"a\u{b}b\"\0",
            ),
            // without a space the backslashes stay as they are, with one the last ones are doubled
            (&["k", r"C:\a\"], "\"k\" C:\\a\\\0"),
            (&["k", r"C:\a b\"], "\"k\" \"C:\\a b\\\\\"\0"),
            (&["k", r"C:\a\b c"], "\"k\" \"C:\\a\\b c\"\0"),
            (&["k", r#"a"b"#], "\"k\" \"a\\\"b\"\0"),
            (&["k", r#"a\\"b"#], "\"k\" \"a\\\\\\\\\\\"b\"\0"),
        ] {
            assert_eq!(zeile(argv).as_deref(), Ok(soll), "{argv:?}");
        }
    }

    #[test]
    fn a_command_line_without_a_program_or_with_a_nul_is_refused() {
        for argv in [&[][..], &[""], &["a\"b"], &["a\0b"], &["k", "a\0b"]] {
            assert_eq!(zeile(argv), Err(Fehler::Form), "{argv:?}");
        }
    }

    /// Sorted without regard to case, each with its NUL, one more NUL at the end; an empty value and one with `=` stay.
    #[test]
    fn the_environment_block_is_sorted_and_ends_with_two_nul() {
        assert_eq!(
            block(&[
                ("b", "2"),
                ("SystemRoot", r"C:\Windows"),
                ("A", "x=y"),
                ("C", "")
            ])
            .as_deref(),
            Ok("A=x=y\0b=2\0C=\0SystemRoot=C:\\Windows\0\0")
        );
    }

    #[test]
    fn an_environment_block_out_of_form_is_refused() {
        for u in [
            &[][..],
            &[("", "x")],
            &[("A=B", "x")],
            &[("A\0", "x")],
            &[("A", "x\0")],
            &[("WB_GATE_KANAL", "4"), ("wb_gate_kanal", "8")],
        ] {
            assert_eq!(block(u), Err(Fehler::Form), "{u:?}");
        }
    }

    /// The channel and the standard handles that are there, each once, and nothing else.
    #[test]
    fn the_list_of_handles_names_the_channel_and_the_standard_handles_once() {
        assert_eq!(
            griffliste(96, [Some(84), Some(88), Some(92)]),
            [96, 84, 88, 92]
        );
        assert_eq!(griffliste(96, [None, None, None]), [96]);
        assert_eq!(griffliste(96, [Some(84), None, Some(84)]), [96, 84]);
        assert_eq!(griffliste(96, [Some(96), None, None]), [96]);
    }
}
