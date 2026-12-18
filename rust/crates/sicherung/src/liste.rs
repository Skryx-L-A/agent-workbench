//! The positive list per system (contract, section 7) and the rights of each row.

/// The kind of an entry of the manifest (contract, section 5).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Art {
    /// An ordinary file.
    Datei,
    /// A file with the rights of a secret.
    Geheim,
    /// An SQLite database (found by its first 16 bytes).
    Datenbank,
    /// A file of a chain of contract 5.
    Protokoll,
    /// A folder.
    Ordner,
}

impl Art {
    /// The name in the manifest.
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Art::Datei => "datei",
            Art::Geheim => "geheim",
            Art::Datenbank => "datenbank",
            Art::Protokoll => "protokoll",
            Art::Ordner => "ordner",
        }
    }

    /// The kind of a name, or `None`.
    #[must_use]
    pub fn aus_name(name: &str) -> Option<Art> {
        [
            Art::Datei,
            Art::Geheim,
            Art::Datenbank,
            Art::Protokoll,
            Art::Ordner,
        ]
        .into_iter()
        .find(|a| a.name() == name)
    }
}

/// The first 16 bytes of every SQLite database.
pub const SQLITE_KOPF: &[u8; 16] = b"SQLite format 3\0";

/// An owner or a group under Linux.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Eigner {
    /// An account or group of this name.
    Name(&'static str),
    /// The person of the row.
    Person,
}

/// The class of rights under Windows (`winsys`, contract, section 7.3).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Klasse {
    /// `verwaltet` with the readers `BUILTIN\Users`.
    VerwaltetBenutzer,
    /// `verwaltet` with the service as reader.
    VerwaltetDienst(&'static str),
    /// `verwaltet` with the person as reader.
    VerwaltetPerson,
    /// `eigen` of a service (restore folder of section 20).
    Eigen(&'static str),
    /// The chain folder of a person (`protokoll_sddl`).
    Protokoll,
    /// A file in the profile of the person (restore folder per person).
    Person,
}

/// The rights of a row.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Regel {
    /// Linux: owner, group, mode of files and of folders.
    Unix {
        /// Owner.
        eigner: Eigner,
        /// Group.
        gruppe: Eigner,
        /// Mode of a file.
        datei: u32,
        /// Mode of a folder.
        ordner: u32,
    },
    /// Windows: a class of `winsys`.
    Windows(Klasse),
}

/// One part of the scope of a row: a file, or a folder with everything below it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Teil {
    /// The path relative to the folder of the row, `/` between the parts.
    pub pfad: &'static str,
    /// True for a folder with everything below it.
    pub ganz: bool,
    /// The kind of its files.
    pub art: Art,
    /// Other rights than those of the row, or `None`.
    pub regel: Option<Regel>,
}

/// One row of the positive list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Wurzel {
    /// The key, such as `person.daten`.
    pub name: &'static str,
    /// True for a row per person.
    pub person: bool,
    /// The scope.
    pub teile: Vec<Teil>,
    /// The rights.
    pub regel: Regel,
}

impl Wurzel {
    /// The part that holds `pfad`, or `None`.
    #[must_use]
    pub fn teil(&self, pfad: &str) -> Option<&Teil> {
        self.teile.iter().find(|t| {
            if t.ganz {
                t.pfad.is_empty()
                    || pfad == t.pfad
                    || pfad
                        .strip_prefix(t.pfad)
                        .is_some_and(|r| r.starts_with('/'))
            } else {
                pfad == t.pfad
            }
        })
    }

    /// The rights of `pfad` (the part's own or the row's).
    #[must_use]
    pub fn regel_fuer(&self, pfad: &str) -> Regel {
        self.teil(pfad).and_then(|t| t.regel).unwrap_or(self.regel)
    }

    /// The kind a file at `pfad` with the first bytes `anfang` must have, or `None` outside the scope.
    #[must_use]
    pub fn art_fuer(&self, pfad: &str, anfang: &[u8]) -> Option<Art> {
        let t = self.teil(pfad)?;
        if t.art == Art::Datei && anfang.starts_with(SQLITE_KOPF) {
            return Some(Art::Datenbank);
        }
        Some(t.art)
    }
}

const fn datei(pfad: &'static str, art: Art) -> Teil {
    Teil {
        pfad,
        ganz: false,
        art,
        regel: None,
    }
}

const fn ganz(pfad: &'static str, art: Art) -> Teil {
    Teil {
        pfad,
        ganz: true,
        art,
        regel: None,
    }
}

const fn unix(eigner: Eigner, gruppe: Eigner, datei: u32, ordner: u32) -> Regel {
    Regel::Unix {
        eigner,
        gruppe,
        datei,
        ordner,
    }
}

const ROOT_0644: Regel = unix(Eigner::Name("root"), Eigner::Name("root"), 0o644, 0o755);
const PERSON_0600: Regel = unix(Eigner::Person, Eigner::Person, 0o600, 0o700);

/// The positive list under Linux (contract, section 7.1).
#[must_use]
pub fn linux() -> Vec<Wurzel> {
    vec![
        Wurzel {
            name: "system.firmenvorgabe",
            person: false,
            teile: vec![datei("firmenvorgabe.json", Art::Datei)],
            regel: unix(
                Eigner::Name("werkbank-vorgabe"),
                Eigner::Name("werkbank-vorgabe"),
                0o644,
                0o755,
            ),
        },
        Wurzel {
            name: "system.routen",
            person: false,
            teile: vec![datei("vorgabe.json", Art::Datei)],
            regel: ROOT_0644,
        },
        Wurzel {
            name: "system.halter_konfig",
            person: false,
            teile: vec![datei("halter.json", Art::Datei)],
            regel: ROOT_0644,
        },
        Wurzel {
            name: "system.halter_geheim",
            person: false,
            teile: vec![ganz("", Art::Geheim)],
            regel: unix(
                Eigner::Name("wb-halter"),
                Eigner::Name("wb-halter"),
                0o600,
                0o700,
            ),
        },
        Wurzel {
            name: "system.anker_stamm",
            person: false,
            teile: vec![datei("stamm.json", Art::Datei)],
            regel: ROOT_0644,
        },
        Wurzel {
            name: "system.anker_protokoll",
            person: false,
            teile: vec![ganz("", Art::Protokoll)],
            regel: unix(Eigner::Name("root"), Eigner::Name("root"), 0o600, 0o700),
        },
        Wurzel {
            name: "person.daten",
            person: true,
            teile: vec![
                datei("einstellungen.json", Art::Datei),
                datei("ordnermarken.json", Art::Datei),
                datei("dienst/bestand.json", Art::Datei),
                ganz("protokoll", Art::Protokoll),
                ganz("gespraeche", Art::Datei),
            ],
            regel: PERSON_0600,
        },
        Wurzel {
            name: "person.halter",
            person: true,
            teile: vec![
                ganz("geheim", Art::Geheim),
                ganz("protokoll", Art::Protokoll),
            ],
            regel: PERSON_0600,
        },
    ]
}

/// The row of the decision point (Windows; under Linux only in the cases, section 15).
#[must_use]
pub fn stelle(regel: Regel, datei_regel: Option<Regel>) -> Wurzel {
    Wurzel {
        name: "system.stelle",
        person: false,
        teile: vec![
            Teil {
                pfad: "stelle.json",
                ganz: false,
                art: Art::Datei,
                regel: datei_regel,
            },
            ganz("protokoll", Art::Protokoll),
            datei("personenbezug/schluessel.json", Art::Geheim),
            datei("personenbezug/zuordnung.json", Art::Geheim),
        ],
        regel,
    }
}

/// The positive list under Windows (contract, section 7.2).
#[must_use]
pub fn windows() -> Vec<Wurzel> {
    let w = Regel::Windows;
    vec![
        Wurzel {
            name: "system.firmenvorgabe",
            person: false,
            teile: vec![
                datei("firmenvorgabe.json", Art::Datei),
                datei("harness.json", Art::Datei),
            ],
            regel: w(Klasse::VerwaltetBenutzer),
        },
        Wurzel {
            name: "system.halter_konfig",
            person: false,
            teile: vec![datei("halter.json", Art::Datei)],
            regel: w(Klasse::VerwaltetDienst("wb-halter")),
        },
        Wurzel {
            name: "system.halter",
            person: false,
            teile: vec![
                ganz("geheim", Art::Geheim),
                ganz("protokoll", Art::Protokoll),
            ],
            regel: w(Klasse::Eigen("halter")),
        },
        stelle(
            w(Klasse::Eigen("stelle")),
            Some(w(Klasse::VerwaltetDienst("wb-stelle"))),
        ),
        Wurzel {
            name: "system.lauf",
            person: true,
            teile: vec![
                datei("lauf.json", Art::Datei),
                datei("einschluss.json", Art::Datei),
                datei("vorgabe.json", Art::Datei),
                datei("kern.json", Art::Datei),
            ],
            regel: w(Klasse::VerwaltetPerson),
        },
        Wurzel {
            name: "person.protokoll",
            person: true,
            teile: vec![ganz("", Art::Protokoll)],
            regel: w(Klasse::Protokoll),
        },
        Wurzel {
            name: "person.profil",
            person: true,
            teile: vec![
                datei("einstellungen.json", Art::Datei),
                datei("fenster.json", Art::Datei),
                ganz("gespraeche", Art::Datei),
            ],
            regel: w(Klasse::Person),
        },
    ]
}

/// True when `pfad` names a file of personal data (`personenbezug/zuordnung.json` or `schluessel.json` of the decision point).
#[must_use]
pub fn ist_personenbezug(wurzel: &str, pfad: &str) -> bool {
    wurzel == "system.stelle"
        && matches!(
            pfad,
            "personenbezug/zuordnung.json" | "personenbezug/schluessel.json"
        )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn teil_und_art() {
        let l = linux();
        let d = l.iter().find(|w| w.name == "person.daten").expect("Zeile");
        assert_eq!(
            d.art_fuer("protokoll/vorgabe-2026-12.jsonl", b""),
            Some(Art::Protokoll)
        );
        assert_eq!(d.art_fuer("gespraeche/s/x.json", b""), Some(Art::Datei));
        assert_eq!(
            d.art_fuer("gespraeche/s/x.db", SQLITE_KOPF),
            Some(Art::Datenbank)
        );
        assert_eq!(d.art_fuer("gespraecheX/a", b""), None);
        assert_eq!(d.art_fuer("sitzungen/a.json", b""), None);
        assert_eq!(d.art_fuer("modellweg.schluessel", b""), None);
        let h = l
            .iter()
            .find(|w| w.name == "system.halter_geheim")
            .expect("Zeile");
        assert_eq!(h.art_fuer("a/b", b""), Some(Art::Geheim));
    }

    #[test]
    fn namen_der_arten() {
        for a in [
            Art::Datei,
            Art::Geheim,
            Art::Datenbank,
            Art::Protokoll,
            Art::Ordner,
        ] {
            assert_eq!(Art::aus_name(a.name()), Some(a));
        }
        assert_eq!(Art::aus_name("x"), None);
    }
}
