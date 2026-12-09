//! A finding: where a rule hit, never the value that hit (contract, section 6.3).

use crate::code::Code;

/// The rule of a finding (field `art`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Art {
    /// `AGENTS.md`, the files of the harnesses `.pi` and `.opencode`, the copilot instructions.
    Agents,
    /// `CLAUDE.md`, `CLAUDE.local.md`, a folder `.claude`.
    Claude,
    /// Role files.
    Rollen,
    /// Skill files.
    Skills,
    /// Result files of the workbench.
    Ergebnisse,
    /// Session notes.
    Sitzungen,
    /// Entry of the block list, kind name.
    Name,
    /// Entry of the block list, kind host.
    Host,
    /// Entry of the block list, kind customer.
    Kunde,
    /// Header line of a private key.
    PemKopf,
    /// Prefix of an access token.
    TokenPraefix,
    /// A path into a `.ssh` folder.
    SshOrdner,
    /// A key file name or a word that ends like one.
    Schluesseldatei,
    /// A question or remark to a person.
    Frage,
    /// Marking missing in a documentation file.
    Doku,
    /// Marking missing in a source file.
    Quelltext,
    /// A draft marking that no human has accepted.
    Entwurf,
    /// The author of a commit.
    Autor,
    /// The committer of a commit.
    Committer,
    /// A forbidden trailer.
    Trailer,
}

impl Art {
    /// The rule as text, as it stands in the output.
    #[must_use]
    pub fn text(self) -> &'static str {
        match self {
            Self::Agents => "agents",
            Self::Claude => "claude",
            Self::Rollen => "rollen",
            Self::Skills => "skills",
            Self::Ergebnisse => "ergebnisse",
            Self::Sitzungen => "sitzungen",
            Self::Name => "name",
            Self::Host => "host",
            Self::Kunde => "kunde",
            Self::PemKopf => "pem-kopf",
            Self::TokenPraefix => "token-praefix",
            Self::SshOrdner => "ssh-ordner",
            Self::Schluesseldatei => "schluesseldatei",
            Self::Frage => "frage",
            Self::Doku => "doku",
            Self::Quelltext => "quelltext",
            Self::Entwurf => "entwurf",
            Self::Autor => "autor",
            Self::Committer => "committer",
            Self::Trailer => "trailer",
        }
    }
}

/// One finding. At most one of `aenderung` and `commit` is set; neither for a hit of the block list in the branch or ref name of
/// the target.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Fund {
    /// The stage that found it, as its code.
    pub stufe: Code,
    /// Index into the changes of the input.
    pub aenderung: Option<usize>,
    /// Index into the commits of the input.
    pub commit: Option<usize>,
    /// The path of the change; `None` when the path itself hit the block list.
    pub datei: Option<String>,
    /// The line, from 1; `None` for a hit in the path, in a file that is no UTF-8 and for an agent file.
    pub zeile: Option<usize>,
    /// The rule.
    pub art: Art,
    /// The index of the entry (block list, forbidden trailers), from 1.
    pub eintrag: Option<usize>,
}

impl Fund {
    /// A finding in a change.
    #[must_use]
    pub fn in_aenderung(
        stufe: Code,
        index: usize,
        pfad: &str,
        zeile: Option<usize>,
        art: Art,
        eintrag: Option<usize>,
    ) -> Self {
        Self {
            stufe,
            aenderung: Some(index),
            commit: None,
            datei: Some(pfad.to_owned()),
            zeile,
            art,
            eintrag,
        }
    }

    /// A finding in a commit.
    #[must_use]
    pub fn in_commit(
        stufe: Code,
        index: usize,
        zeile: Option<usize>,
        art: Art,
        eintrag: Option<usize>,
    ) -> Self {
        Self {
            stufe,
            aenderung: None,
            commit: Some(index),
            datei: None,
            zeile,
            art,
            eintrag,
        }
    }

    /// A finding in the branch or ref name of the target: no change, no commit, no file, no line.
    #[must_use]
    pub fn im_ziel(stufe: Code, art: Art, eintrag: Option<usize>) -> Self {
        Self {
            stufe,
            aenderung: None,
            commit: None,
            datei: None,
            zeile: None,
            art,
            eintrag,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn die_texte_der_regeln() {
        let alle = [
            (Art::Agents, "agents"),
            (Art::Claude, "claude"),
            (Art::Rollen, "rollen"),
            (Art::Skills, "skills"),
            (Art::Ergebnisse, "ergebnisse"),
            (Art::Sitzungen, "sitzungen"),
            (Art::Name, "name"),
            (Art::Host, "host"),
            (Art::Kunde, "kunde"),
            (Art::PemKopf, "pem-kopf"),
            (Art::TokenPraefix, "token-praefix"),
            (Art::SshOrdner, "ssh-ordner"),
            (Art::Schluesseldatei, "schluesseldatei"),
            (Art::Frage, "frage"),
            (Art::Doku, "doku"),
            (Art::Quelltext, "quelltext"),
            (Art::Entwurf, "entwurf"),
            (Art::Autor, "autor"),
            (Art::Committer, "committer"),
            (Art::Trailer, "trailer"),
        ];
        for (art, text) in alle {
            assert_eq!(art.text(), text);
        }
    }

    #[test]
    fn die_beiden_formen_eines_funds() {
        let a = Fund::in_aenderung(
            Code::Sperrliste,
            2,
            "docs/a.md",
            Some(3),
            Art::Name,
            Some(1),
        );
        assert_eq!(a.aenderung, Some(2));
        assert_eq!(a.commit, None);
        assert_eq!(a.datei.as_deref(), Some("docs/a.md"));
        assert_eq!(
            (a.zeile, a.eintrag, a.art, a.stufe),
            (Some(3), Some(1), Art::Name, Code::Sperrliste)
        );
        let c = Fund::in_commit(Code::Trailer, 4, Some(5), Art::Trailer, Some(2));
        assert_eq!(c.aenderung, None);
        assert_eq!(c.commit, Some(4));
        assert_eq!(c.datei, None);
        assert_eq!(
            (c.zeile, c.eintrag, c.art, c.stufe),
            (Some(5), Some(2), Art::Trailer, Code::Trailer)
        );
    }
}
