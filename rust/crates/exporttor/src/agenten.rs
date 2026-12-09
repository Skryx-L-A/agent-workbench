//! Agent files (A80, contract section 9.3): the fixed list of files and folders that belong to an agent, not to the product.
//! Names and folders are compared without ASCII case. The first matching row decides the `art`.

use crate::code::Code;
use crate::eingabe::{Datei, DateiArt};
use crate::fund::{Art, Fund};
use crate::text::ohne_format;

const WURZELN: [&str; 3] = [".claude", ".agents", ".werkbank"];

/// Folders of other harnesses and of the workbench: a path with one of them as a folder is an agent file of the kind `agents`.
const HARNESS_ORDNER: [&str; 9] = [
    ".pi",
    ".opencode",
    ".codex",
    ".gemini",
    ".cursor",
    ".windsurf",
    ".clinerules",
    ".pi-workers",
    ".agent-instructions",
];

/// File names of other harnesses (kind `agents`); `.aider` with anything after it counts as well.
const HARNESS_NAMEN: [&str; 6] = [
    "agents.md",
    "agent.md",
    "gemini.md",
    ".cursorrules",
    ".windsurfrules",
    ".clinerules",
];

/// A segment of a path as the comparison sees it: without characters of no width, without white space at both ends and without
/// dots at the end (a file system may drop both), in ASCII lower case.
fn segment(roh: &str) -> String {
    ohne_format(roh)
        .trim()
        .trim_end_matches('.')
        .trim()
        .to_ascii_lowercase()
}

/// The kind of agent file a path is, or `None` for every other path.
#[must_use]
pub fn art_von(pfad: &str) -> Option<Art> {
    let segmente: Vec<String> = pfad.split('/').map(segment).collect();
    let segmente: Vec<&str> = segmente.iter().map(String::as_str).collect();
    let (name, ordner) = segmente.split_last()?;
    let name = *name;
    // A folder `kind` directly below a folder of `eltern`: two folders that follow each other.
    let unter = |eltern: &[&str], kinder: &[&str]| {
        ordner
            .windows(2)
            .any(|w| eltern.contains(&w[0]) && kinder.contains(&w[1]))
    };
    let in_github = |unterordner: &str, endung: &str| {
        ordner.len() >= 2
            && ordner[ordner.len() - 2..] == [".github", unterordner]
            && name.ends_with(endung)
    };
    if unter(&WURZELN, &["roles", "rollen"]) {
        Some(Art::Rollen)
    } else if name == "skill.md" || unter(&WURZELN, &["skills"]) {
        Some(Art::Skills)
    } else if unter(&[".werkbank"], &["ergebnisse", "results"]) {
        Some(Art::Ergebnisse)
    } else if unter(&[".werkbank"], &["sitzungen", "sessions"]) || name == "session-state.md" {
        Some(Art::Sitzungen)
    } else if HARNESS_NAMEN.contains(&name)
        || name.starts_with(".aider")
        || (name == "copilot-instructions.md" && ordner.last() == Some(&".github"))
        || in_github("instructions", ".instructions.md")
        || in_github("prompts", ".prompt.md")
        || ordner
            .iter()
            .any(|s| HARNESS_ORDNER.contains(s) || s.starts_with(".aider"))
    {
        Some(Art::Agents)
    } else if name == "claude.md" || name == "claude.local.md" || ordner.contains(&".claude") {
        Some(Art::Claude)
    } else {
        None
    }
}

/// Stage 11: every new or changed agent file of a push is a finding without a line. A deleted file is none.
pub(crate) fn funde(dateien: &[(usize, &Datei)]) -> Vec<Fund> {
    dateien
        .iter()
        .filter(|(_, d)| d.art != DateiArt::Geloescht)
        .filter_map(|(i, d)| {
            art_von(&d.pfad)
                .map(|art| Fund::in_aenderung(Code::Agentendatei, *i, &d.pfad, None, art, None))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn die_sechs_arten() {
        let faelle = [
            ("AGENTS.md", Art::Agents),
            ("docs/agents.md", Art::Agents),
            ("sub/Agents.MD", Art::Agents),
            (".github/copilot-instructions.md", Art::Agents),
            ("x/.GitHub/Copilot-Instructions.md", Art::Agents),
            (".pi/settings.json", Art::Agents),
            (".opencode/plugin/a.js", Art::Agents),
            ("x/.pi/a", Art::Agents),
            ("CLAUDE.md", Art::Claude),
            ("a/claude.local.md", Art::Claude),
            (".Claude/notiz.md", Art::Claude),
            ("x/.claude/a/b.txt", Art::Claude),
            (".claude/roles/pruefer.md", Art::Rollen),
            (".agents/rollen/a.md", Art::Rollen),
            ("x/.werkbank/Roles/b/c.md", Art::Rollen),
            ("SKILL.md", Art::Skills),
            ("a/skill.MD", Art::Skills),
            (".agents/skills/bau/SKILL.md", Art::Skills),
            (".claude/skills/x.md", Art::Skills),
            (".werkbank/skills/x.md", Art::Skills),
            (".werkbank/ergebnisse/lauf-1.md", Art::Ergebnisse),
            (".werkbank/Results/a/b", Art::Ergebnisse),
            (".werkbank/sitzungen/2026-12-01.md", Art::Sitzungen),
            (".werkbank/sessions/x", Art::Sitzungen),
            ("SESSION-STATE.md", Art::Sitzungen),
            ("docs/session-state.md", Art::Sitzungen),
        ];
        for (pfad, art) in faelle {
            assert_eq!(art_von(pfad), Some(art), "{pfad}");
        }
    }

    #[test]
    fn die_erste_zeile_der_tabelle_gewinnt() {
        assert_eq!(art_von(".claude/roles/AGENTS.md"), Some(Art::Rollen));
        assert_eq!(art_von(".claude/skills/CLAUDE.md"), Some(Art::Skills));
        assert_eq!(art_von(".claude/SKILL.md"), Some(Art::Skills));
        assert_eq!(
            art_von(".werkbank/ergebnisse/SESSION-STATE.md"),
            Some(Art::Ergebnisse)
        );
        assert_eq!(
            art_von(".werkbank/sitzungen/AGENTS.md"),
            Some(Art::Sitzungen)
        );
        assert_eq!(art_von(".pi/CLAUDE.md"), Some(Art::Agents));
        assert_eq!(art_von(".claude/AGENTS.md"), Some(Art::Agents));
        assert_eq!(art_von(".claude/a.md"), Some(Art::Claude));
    }

    #[test]
    fn aehnliche_namen_sind_keine() {
        for pfad in [
            "AGENTS.md.txt",
            "MY-AGENTS.md",
            "src/skills.rs",
            "roles/web/tasks/main.yml",
            "docs/claude-hinweis.md",
            "CLAUDE.mdx",
            "CLAUDE.local.md.bak",
            "skills/a.md",
            "claude/a.md",
            "roles/x.md",
            ".claude",
            ".pi",
            ".werkbank/ergebnisse",
            ".agents/roles",
            "a/.claude",
            ".werkbank/skill",
            "x/roles/.claude",
            ".github/other.md",
            "copilot-instructions.md",
            "x/.github/y/copilot-instructions.md",
            "src/lib.rs",
            ".werkbank/x/ergebnisse/a.md",
            "ergebnisse/a.md",
            "xx.claude/a.md",
            "x.pi/a",
            "session-state.md.bak",
        ] {
            assert_eq!(art_von(pfad), None, "{pfad}");
        }
    }

    #[test]
    fn stufe_11_ohne_geloeschte() {
        let bau = |pfad: &str, art| Datei {
            pfad: pfad.to_owned(),
            art,
            inhalt: None,
        };
        let neu = bau("src/lib.rs", DateiArt::Neu);
        let agents = bau("AGENTS.md", DateiArt::Geaendert);
        let weg = bau("CLAUDE.md", DateiArt::Geloescht);
        let rolle = bau(".claude/roles/x.md", DateiArt::Neu);
        let gefunden = funde(&[(0, &neu), (3, &agents), (4, &weg), (7, &rolle)]);
        assert_eq!(gefunden.len(), 2);
        assert_eq!(
            (
                gefunden[0].aenderung,
                gefunden[0].art,
                gefunden[0].stufe,
                gefunden[0].zeile,
                gefunden[0].eintrag
            ),
            (Some(3), Art::Agents, Code::Agentendatei, None, None)
        );
        assert_eq!(gefunden[0].datei.as_deref(), Some("AGENTS.md"));
        assert_eq!(
            (gefunden[1].aenderung, gefunden[1].art),
            (Some(7), Art::Rollen)
        );
        assert_eq!(funde(&[]).len(), 0);
    }

    #[test]
    fn dateien_anderer_harnesses() {
        for pfad in [
            "GEMINI.md",
            "docs/Agent.md",
            ".cursorrules",
            ".cursor/rules/a.mdc",
            ".github/instructions/rust.instructions.md",
            ".github/prompts/neu.prompt.md",
            ".codex/config.toml",
            ".gemini/settings.json",
            ".windsurfrules",
            ".windsurf/rules/a.md",
            ".clinerules",
            ".clinerules/a.md",
            ".aider.conf.yml",
            ".aiderignore",
            "x/.aider.tags.cache.v3/a",
            ".pi-workers/results/lauf/ERGEBNIS.md",
            ".agent-instructions/skills.md",
            ".opencode/a",
            ".pi/a",
        ] {
            assert_eq!(art_von(pfad), Some(Art::Agents), "{pfad}");
        }
        for pfad in [
            ".github/instructions/a.md",
            ".github/prompts/a.md",
            "docs/instructions/a.instructions.md",
            "src/gemini.rs",
            "cursor/a.md",
            "aider.md",
            "codex/a",
        ] {
            assert_eq!(art_von(pfad), None, "{pfad}");
        }
    }

    #[test]
    fn leerraum_punkt_und_zeichen_ohne_breite() {
        for pfad in [
            "AGENTS.md ",
            "AGENTS.md.",
            " AGENTS.md",
            "AGENTS\u{200b}.md",
            "CLAUDE\u{feff}.md",
            ".claude\u{2060}/a.md",
            // Every format character (D2): marks of direction, isolates, the soft hyphen.
            "AGENTS\u{200e}.md",
            "CLAUDE\u{202e}.md",
            ".claude\u{2066}/a.md",
            "AGEN\u{ad}TS.md",
            ".claude /a.md",
            "x/.pi./a",
        ] {
            assert!(art_von(pfad).is_some(), "{pfad:?}");
        }
    }
}
