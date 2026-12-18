//! Part b: the file types of an upload (contract `braind`, section 6.4; `$defs.dateiarten` of `braind.schema.json`).

/// The allowed endings and the first bytes; an ending holds when one of its prefixes matches.
pub const DATEIARTEN: &[(&str, &[&[u8]])] = &[
    ("png", &[b"\x89PNG\r\n\x1a\n"]),
    ("jpg", &[b"\xff\xd8\xff"]),
    ("jpeg", &[b"\xff\xd8\xff"]),
    ("gif", &[b"GIF87a", b"GIF89a"]),
    ("webp", &[b"RIFF"]),
    ("pdf", &[b"%PDF-"]),
    ("mp3", &[b"ID3", b"\xff\xfb"]),
    ("m4a", &[b"\x00\x00"]),
    ("wav", &[b"RIFF"]),
    ("mp4", &[b"\x00\x00"]),
    ("mov", &[b"\x00\x00"]),
    ("docx", &[b"PK\x03\x04"]),
    ("xlsx", &[b"PK\x03\x04"]),
    ("pptx", &[b"PK\x03\x04"]),
];

/// The ending of the last segment of a path in lower case; `None` without a dot in it.
fn endung_von(pfad: &str) -> Option<String> {
    let name = pfad.rsplit('/').next().unwrap_or(pfad);
    name.rsplit_once('.')
        .map(|(_, endung)| endung.to_ascii_lowercase())
}

/// Whether the path has an allowed ending (compared in lower case).
#[must_use]
pub fn endung_bekannt(pfad: &str) -> bool {
    endung_von(pfad).is_some_and(|e| DATEIARTEN.iter().any(|(name, _)| *name == e))
}

/// Whether the path has an allowed ending (compared in lower case) and the body starts with one of its prefixes.
#[must_use]
pub fn dateiart_passt(pfad: &str, koerper: &[u8]) -> bool {
    let Some(endung) = endung_von(pfad) else {
        return false;
    };
    DATEIARTEN
        .iter()
        .filter(|(e, _)| *e == endung)
        .any(|(_, vorsilben)| vorsilben.iter().any(|v| koerper.starts_with(v)))
}

/// Whether a note path has the form of a companion note: `<file>.md` where `<file>` has an allowed ending. Only the upload
/// lays such a note, together with its file; a note of this form laid on its own would set the class of a file that
/// may exist already, and the gate would not see it as lowering (contract `braind` 6.4).
#[must_use]
pub fn ist_begleitnotiz(pfad: &str) -> bool {
    pfad.strip_suffix(".md").is_some_and(endung_bekannt)
}

/// The path of the companion note of a file: the path of the file and `.md`.
#[must_use]
pub fn begleitnotiz(pfad: &str) -> String {
    format!("{pfad}.md")
}

#[cfg(test)]
mod tests {
    use super::{begleitnotiz, dateiart_passt, endung_bekannt, ist_begleitnotiz};

    #[test]
    fn ending_and_first_bytes_must_match() {
        assert!(dateiart_passt("a/bild.png", b"\x89PNG\r\n\x1a\nrest"));
        assert!(dateiart_passt("a/BILD.PNG", b"\x89PNG\r\n\x1a\n"));
        assert!(!dateiart_passt("a/bild.png", b"\xff\xd8\xff"));
        assert!(!dateiart_passt("a/bild.svg", b"<svg"));
        assert!(!dateiart_passt("a/ohne-endung", b"%PDF-1.7"));
        assert!(dateiart_passt("a/plan.pdf", b"%PDF-1.7"));
    }

    #[test]
    fn every_listed_ending_is_known_and_svg_and_heic_are_not() {
        for e in [
            "png", "jpg", "jpeg", "gif", "webp", "pdf", "mp3", "m4a", "wav", "mp4", "mov", "docx",
            "xlsx", "pptx",
        ] {
            assert!(endung_bekannt(&format!("a/datei.{e}")), "{e}");
            assert!(
                endung_bekannt(&format!("a/DATEI.{}", e.to_uppercase())),
                "{e}"
            );
        }
        assert!(!endung_bekannt("a/bild.svg"));
        assert!(!endung_bekannt("a/bild.heic"));
        assert!(!endung_bekannt("a/ohne-endung"));
        assert!(!endung_bekannt("a.png/ohne-endung"));
        assert!(!endung_bekannt("a/plan.pdf.exe"));
    }

    #[test]
    fn every_ending_needs_its_own_first_bytes() {
        assert!(dateiart_passt("a/b.jpg", b"\xff\xd8\xffx"));
        assert!(dateiart_passt("a/b.jpeg", b"\xff\xd8\xffx"));
        assert!(dateiart_passt("a/b.gif", b"GIF87a"));
        assert!(dateiart_passt("a/b.gif", b"GIF89a"));
        assert!(!dateiart_passt("a/b.gif", b"GIF88a"));
        assert!(dateiart_passt("a/b.webp", b"RIFFxxxx"));
        assert!(dateiart_passt("a/b.mp3", b"ID3x"));
        assert!(dateiart_passt("a/b.mp3", b"\xff\xfbx"));
        assert!(dateiart_passt("a/b.m4a", b"\x00\x00x"));
        assert!(dateiart_passt("a/b.wav", b"RIFFx"));
        assert!(dateiart_passt("a/b.mp4", b"\x00\x00x"));
        assert!(dateiart_passt("a/b.mov", b"\x00\x00x"));
        assert!(dateiart_passt("a/b.docx", b"PK\x03\x04x"));
        assert!(dateiart_passt("a/b.xlsx", b"PK\x03\x04x"));
        assert!(dateiart_passt("a/b.pptx", b"PK\x03\x04x"));
        assert!(!dateiart_passt("a/b.docx", b"PK\x03"));
        assert!(!dateiart_passt("a/b.png", b""));
    }

    #[test]
    fn the_companion_note_has_the_path_of_the_file_and_md() {
        assert_eq!(begleitnotiz("a/bild.png"), "a/bild.png.md");
    }

    #[test]
    fn a_companion_note_is_md_after_an_allowed_ending() {
        for p in ["a/bild.png.md", "a/b.PDF.md", "x.docx.md"] {
            assert!(ist_begleitnotiz(p), "{p}");
        }
        for p in [
            "a/notiz.md",
            "a.pdf/notiz.md",
            "a/b.txt.md",
            "a/b.svg.md",
            "a/bild.png",
            "a/bild.png.MD",
        ] {
            assert!(!ist_begleitnotiz(p), "{p}");
        }
    }
}
