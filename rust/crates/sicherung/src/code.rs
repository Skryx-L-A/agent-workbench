//! The codes of the contract (`rust/spec/sicherung/README.md`, section 13; `codes.json`).

/// One code of the name space `sich.`: its exit code and its fixed line.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Code {
    /// `sich.ok`
    Ok,
    /// `sich.aufruf`
    Aufruf,
    /// `sich.ziel_fehlt`
    ZielFehlt,
    /// `sich.ziel_verboten`
    ZielVerboten,
    /// `sich.pruefziel_verboten`
    PruefzielVerboten,
    /// `sich.nicht_erhoeht`
    NichtErhoeht,
    /// `sich.einstellung`
    Einstellung,
    /// `sich.ort_unbekannt`
    OrtUnbekannt,
    /// `sich.schluessel_fehlt`
    SchluesselFehlt,
    /// `sich.schluessel_form`
    SchluesselForm,
    /// `sich.schluessel_besteht`
    SchluesselBesteht,
    /// `sich.ausgabe_verboten`
    AusgabeVerboten,
    /// `sich.ausgabe_besteht`
    AusgabeBesteht,
    /// `sich.ziel_unbeschreibbar`
    ZielUnbeschreibbar,
    /// `sich.nicht_lesbar`
    NichtLesbar,
    /// `sich.pruefziel_nicht_leer`
    PruefzielNichtLeer,
    /// `sich.zu_gross`
    ZuGross,
    /// `sich.unstimmig`
    Unstimmig,
    /// `sich.betrieb_laeuft`
    BetriebLaeuft,
    /// `sich.unterbrochen`
    Unterbrochen,
    /// `sich.form` (stage 1)
    Form,
    /// `sich.pruefsumme` (stage 2)
    Pruefsumme,
    /// `sich.entschluesselung` (stage 3)
    Entschluesselung,
    /// `sich.manifest` (stage 4)
    Manifest,
    /// `sich.datenbank` (stage 5)
    Datenbank,
    /// `sich.kette` (stage 6)
    Kette,
    /// `sich.rechte` (stage 7)
    Rechte,
    /// `sich.abgleich` (stage 8)
    Abgleich,
    /// `sich.intern`
    Intern,
}

impl Code {
    /// Every code, in the order of `codes.json`.
    pub const ALLE: [Code; 29] = [
        Code::Ok,
        Code::Aufruf,
        Code::ZielFehlt,
        Code::ZielVerboten,
        Code::PruefzielVerboten,
        Code::NichtErhoeht,
        Code::Einstellung,
        Code::OrtUnbekannt,
        Code::SchluesselFehlt,
        Code::SchluesselForm,
        Code::SchluesselBesteht,
        Code::AusgabeVerboten,
        Code::AusgabeBesteht,
        Code::ZielUnbeschreibbar,
        Code::NichtLesbar,
        Code::PruefzielNichtLeer,
        Code::ZuGross,
        Code::Unstimmig,
        Code::BetriebLaeuft,
        Code::Unterbrochen,
        Code::Form,
        Code::Pruefsumme,
        Code::Entschluesselung,
        Code::Manifest,
        Code::Datenbank,
        Code::Kette,
        Code::Rechte,
        Code::Abgleich,
        Code::Intern,
    ];

    /// The name, such as `sich.pruefsumme`.
    #[must_use]
    pub fn name(self) -> &'static str {
        self.teile().0
    }

    /// The exit code.
    #[must_use]
    pub fn rc(self) -> u8 {
        self.teile().1
    }

    /// The stage of the restore (1 to 8), or `None`.
    #[must_use]
    pub fn stufe(self) -> Option<u8> {
        match self {
            Code::Form => Some(1),
            Code::Pruefsumme => Some(2),
            Code::Entschluesselung => Some(3),
            Code::Manifest => Some(4),
            Code::Datenbank => Some(5),
            Code::Kette => Some(6),
            Code::Rechte => Some(7),
            Code::Abgleich => Some(8),
            _ => None,
        }
    }

    /// The fixed line `<name>: <text>` (ASCII).
    #[must_use]
    pub fn zeile(self) -> String {
        let (name, _, text) = self.teile();
        format!("{name}: {text}")
    }

    #[allow(
        clippy::too_many_lines,
        reason = "one row per code, the table of section 13"
    )]
    fn teile(self) -> (&'static str, u8, &'static str) {
        match self {
            Code::Ok => ("sich.ok", 0, "Fertig."),
            Code::Aufruf => ("sich.aufruf", 64, "Das Programm kennt diesen Aufruf nicht."),
            Code::ZielFehlt => (
                "sich.ziel_fehlt",
                64,
                "Kein Ziel: weder ein Argument noch sicherung.ziel in der Firmenvorgabe.",
            ),
            Code::ZielVerboten => (
                "sich.ziel_verboten",
                64,
                "Das Ziel liegt in einem Bereich, den die Sicherung nie beschreibt.",
            ),
            Code::PruefzielVerboten => (
                "sich.pruefziel_verboten",
                64,
                "Das Pruefziel liegt in einem Bereich, den die Wiederherstellung nie beschreibt.",
            ),
            Code::NichtErhoeht => (
                "sich.nicht_erhoeht",
                77,
                "Der Befehl verlangt die Rechte eines Administrators.",
            ),
            Code::Einstellung => (
                "sich.einstellung",
                78,
                "Die Einstellungen der Sicherung in der Firmenvorgabe sind ungueltig.",
            ),
            Code::OrtUnbekannt => (
                "sich.ort_unbekannt",
                78,
                "Eine eingerichtete Stelle hat keinen Ort in der Positivliste; nichts ist geschrieben.",
            ),
            Code::SchluesselFehlt => (
                "sich.schluessel_fehlt",
                66,
                "Es gibt keinen Schluessel der Sicherung.",
            ),
            Code::SchluesselForm => (
                "sich.schluessel_form",
                66,
                "Die Schluesseldatei hat nicht die Form des Vertrags oder unsichere Rechte.",
            ),
            Code::SchluesselBesteht => (
                "sich.schluessel_besteht",
                73,
                "Der Schluessel der Sicherung besteht schon; nichts ist ueberschrieben.",
            ),
            Code::AusgabeVerboten => (
                "sich.ausgabe_verboten",
                64,
                "Die Ausgabe des Schluessels liegt im Ziel der Sicherung oder in einem gesperrten Bereich.",
            ),
            Code::AusgabeBesteht => (
                "sich.ausgabe_besteht",
                73,
                "Die Ausgabedatei besteht schon; nichts ist ueberschrieben.",
            ),
            Code::ZielUnbeschreibbar => (
                "sich.ziel_unbeschreibbar",
                66,
                "Das Ziel fehlt, ist kein Ordner oder ist nicht beschreibbar.",
            ),
            Code::NichtLesbar => (
                "sich.nicht_lesbar",
                66,
                "Die Sicherungsdatei oder eine Quelle ist nicht lesbar.",
            ),
            Code::PruefzielNichtLeer => (
                "sich.pruefziel_nicht_leer",
                66,
                "Das Pruefziel ist nicht leer; nichts ist geschrieben.",
            ),
            Code::ZuGross => (
                "sich.zu_gross",
                73,
                "Der Umfang der Sicherung ist groesser als die Grenze dieser Fassung.",
            ),
            Code::Unstimmig => (
                "sich.unstimmig",
                75,
                "Eine Quelle aenderte sich beim Lesen dreimal; nichts ist geschrieben.",
            ),
            Code::BetriebLaeuft => (
                "sich.betrieb_laeuft",
                69,
                "Der Betrieb laeuft und darf nicht ersetzt werden; nichts ist geaendert.",
            ),
            Code::Unterbrochen => (
                "sich.unterbrochen",
                75,
                "Eine fruehere Wiederherstellung wurde unterbrochen; erst --zurueck aufrufen.",
            ),
            Code::Form => (
                "sich.form",
                65,
                "Stufe 1: Die Datei hat nicht die Form einer Sicherung dieser Fassung.",
            ),
            Code::Pruefsumme => (
                "sich.pruefsumme",
                65,
                "Stufe 2: Die Pruefsumme der Sicherung stimmt nicht.",
            ),
            Code::Entschluesselung => (
                "sich.entschluesselung",
                65,
                "Stufe 3: Die Sicherung laesst sich mit diesem Schluessel nicht entschluesseln.",
            ),
            Code::Manifest => (
                "sich.manifest",
                65,
                "Stufe 4: Das Manifest fehlt, ist ungueltig oder passt nicht zu den Dateien.",
            ),
            Code::Datenbank => (
                "sich.datenbank",
                65,
                "Stufe 5: Eine Datenbank der Sicherung ist nicht unversehrt.",
            ),
            Code::Kette => (
                "sich.kette",
                65,
                "Stufe 6: Eine Kette der Sicherung ist gebrochen oder passt nicht zum Betrieb.",
            ),
            Code::Rechte => (
                "sich.rechte",
                65,
                "Stufe 7: Die Rechte im Pruefziel sind nicht die des Betriebs.",
            ),
            Code::Abgleich => (
                "sich.abgleich",
                65,
                "Stufe 8: Der Abgleich mit den Loeschmarken ist gescheitert.",
            ),
            Code::Intern => ("sich.intern", 70, "Interner Fehler; nichts ist geaendert."),
        }
    }
}
