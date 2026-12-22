//! The codes of "Lauf starten" (contract 1, "Ablauf vor dem exec"): exit code, code and fixed reason.

/// Why the program ends before the `exec`. Each variant is one row of the table of contract 1; the codes of the
/// crates `start` and `einstellungen` keep their own text.
#[derive(Debug, Clone)]
pub enum Fehler {
    /// Step 0: `SSL_CERT_FILE`, `SSL_CERT_DIR` or `OPENSSL_CONF` is set.
    TlsUmgebung,
    /// Step 1: not exactly one argument.
    Aufruf,
    /// Step 2: the start file cannot be opened or read.
    DateiUnlesbar,
    /// Step 2: the start file is a link, not regular, not own or not 0600.
    DateiModus,
    /// Step 3: the own configuration file does not exist.
    KonfigFehlt,
    /// Step 3: the own configuration file cannot be read, is not regular, has a foreign owner or a mode others may
    /// write, is too large or has an invalid form.
    KonfigKaputt,
    /// Step 3 under Windows: the place of the own files is not known (`%ProgramData%` or the own SID cannot be read from the
    /// system, or the raw value of `%ProgramData%` has another form), or an entry below the level `%ProgramData%\agent-workbench`
    /// lies on another volume than the folder of Windows (decision of the orchestrator, 02.12.2026).
    OrtFremd,
    /// Step 3: the settings file cannot be read.
    EinstUnlesbar,
    /// Step 3: the settings file breaks contract 2 (`einst.*`).
    Einst(einstellungen::Fehler),
    /// Step 4: the start file breaks contract 1 (`start.*`).
    #[cfg(feature = "voll")]
    Start(start::Fehler),
    /// Step 4, lock of `auto`: the model of the start carries `auto` as a part of its own (`modellwahl::fuehrt_auto`).
    ModellAuto,
    /// Step 4a: a local route without `ziel` or `modell`.
    ZielFehlt,
    /// Step 4b: the default of the firm for the route table does not exist (also a folder above it).
    VorgabeFehlt,
    /// Step 4b: the default of the firm is not owned by root, may be written by the group or others, is a link or not
    /// regular, lies in an unsafe folder, is too large or cannot be read.
    VorgabeUnsicher,
    /// Step 4b: the default of the firm breaks contract 2.
    VorgabeKaputt,
    /// Step 4b: the settings of the user add or widen a network target of a route against the default.
    VorgabeErweitert,
    /// Step 4b: the settings of the user hold a route the default does not know.
    VorgabeRouteFremd,
    /// Step 4b: a route of the user differs from the default in kind, class, target or a model the default fixes.
    VorgabeRouteAbweichend,
    /// Step 4b: the switch `eingeschraenktes_token` of a route of the user differs from the default.
    VorgabeSchalter,
    /// Step 4b: the settings of the user widen a value of the admins against the default of the firm (contract 2, "Vergleich
    /// in Schritt 4b"): the list without asking, the efforts of the start or a target of the telemetry.
    VorgabeAdminErweitert,
    /// Step 4b, only with `--worker`: the list of contract `modellwahl` is missing, invalid, `nicht_geprueft`, too old or
    /// from the future (lage 1).
    ModellwahlNichtGeprueft,
    /// Step 4b, only with `--worker`: the model is not in the list or not available there (lage 2 and 3).
    ModellNichtWaehlbar,
    /// Step 4b, only with `--worker`: the effort passed on is not among the efforts of the model (lage 4).
    EffortNichtWaehlbar,
    /// Step 5: the working folder is missing or no folder.
    OrdnerFehlt,
    /// Step 5a: the counting folder is missing, foreign, not 0700 or a link.
    MarkerOrdner,
    /// Step 5b: the file of folder marks is unreadable or broken (fail closed).
    OrdnerMarkeKaputt,
    /// Step 5b: a mark of the file has no key, a key of the wrong form or the key of another entry (fail closed).
    OrdnerMarkeKennung,
    /// Step 5b: a related mark has another customer.
    OrdnerAndererKunde,
    /// Step 5b: a related mark is higher than the class of the route.
    OrdnerHoeherMarkiert,
    /// Step 5c: a file of an earlier session lies next to the start file (`suche.pid` or `modellweg.pid`, or a link of
    /// that name).
    StartordnerBelegt,
    /// Step 5d: the conversation cannot be continued: the harness has no option to continue (5d.1), or the conversation
    /// of the predecessor has no key, so it is one of a session of version 1 (5d.3a).
    FortsetzungUnmoeglich,
    /// Step 5d.2: the conversation of the predecessor (`gespraeche/<fortsetzung_von>`) does not exist.
    FortsetzungFehlt,
    /// Step 5d.3: the conversation of the predecessor is no own folder 0700, or its `gespraech.json` is no own regular
    /// file 0600 of the closed form.
    FortsetzungKaputt,
    /// Step 5d.4: the conversation belongs to another harness or another working folder.
    FortsetzungFremd,
    /// Step 8: the session folder of the session name exists already (the session ran before).
    SitzungBelegt,
    /// Step 6 and 8: the enclosure is not available.
    EinschlussFehlt,
    /// Step 6d under Windows: the app container does not get its rights on a program folder or on a parent that only the
    /// chain of a program folder needs (`winsys::Fehler::NichtFreigegeben`); 6d checks those folders and never writes them.
    ProgrammordnerGesperrt,
    /// Step 6d under Windows: a parent of a project root outside the profiles lacks the entry `(RA,S)` of the capability and the
    /// person may not write it (`winsys::Fehler::ElternOhneEintrag`); nothing was changed. The second line names the step of the
    /// administrator ([`Fehler::teil_zeile`]). Entscheid des Orchestrators, 15.12.2026; before, the case was
    /// `lauf.einschluss_fehlt` with `os=5`.
    ElternOhneEintrag,
    /// Step 7: the search process cannot be started.
    SucheFehlt,
    /// Step 7: the search process did not report ready in time.
    SucheNichtBereit,
    /// Step 7a0: the target list of the cloud session cannot be written (folder `sitzungen` missing, foreign, not 0700,
    /// the file exists already, or a write fault).
    Zielliste,
    /// Step 7a: the model path cannot be started.
    ModellwegFehlt,
    /// Step 7a: the model path did not report ready in time.
    ModellwegNichtBereit,
    /// Step 7a: the model path ended with exit 75 before it was ready: its holder is missing or silent (contract 8,
    /// section 5.1).
    HalterFehlt,
    /// Step 7a, before the model path starts: the route is a company path that cannot be taken (contract 8, part E, section
    /// E4). A missing key file keeps the code `lauf.modellweg_fehlt`; a local CA that is not admitted is
    /// `lauf.ca_nicht_zugelassen`; a setting the firm refused (telemetry, an address as target) is `lauf.firmenweg_vorgabe`.
    /// The second line names the diagnosis `fw.*`.
    Firmenweg(crate::firmenweg::Diagnose),
    /// Step 6a: the package of the cloud harness has an unknown form or cannot be read (main package, platform package,
    /// a machine without a known architecture or without glibc).
    PaketForm,
    /// Step 6a: the cache folder of the harness or the package folder in it is unusable: a link in the path, a foreign
    /// owner, a mode other than 0700, a login store, or it cannot be made or locked. The word names which (no path).
    PaketCache(&'static str),
    /// Step 6a: the extraction in the small enclosure failed (exit code not 0, the time is up) or the folder is not
    /// complete afterwards. `rc` is the exit code of the extraction, the word the cause (no content of its output).
    PaketEntpacken {
        /// The exit code of the extraction, `None` without one.
        rc: Option<i32>,
        /// `rc`, `kein-platz`, `starter`, `unvollstaendig`, `frist`, `start` or `sperre-frist`.
        wort: &'static str,
    },
    /// Step 6g (only with the key `ausfuhrtor`): a variable of git that names another repository, work tree, index, object
    /// folder or configuration is set in the environment of the start (contract 1, section "Eigener Git-Ordner des
    /// Agenten"). Nothing is removed silently.
    GitUmgebung,
    /// Step 6g: the hook folder of the key `ausfuhrtor` is unusable.
    HookpfadFehlt,
    /// Step 6g, from the second start on: the anchor of the agent at the person is gone or names another commit than the record
    /// of the agent.
    GitAnkerFehlt,
    /// Step 6g, at the first start of an agent: a ref stands below `refs/agenten/<name>/` at the person already, so another agent
    /// has the same name in this repository and the fetch of the work of the two would write the same refs. Nothing is written.
    GitNameBelegt,
    /// From the second start on, before the harness: the repository of the agent lacks an object or cannot be read (`git fsck` in
    /// the enclosure).
    GitAgentKaputt,
    /// An inner repository or a gitlink in the repository of the agent, with the paths: from the second start on the end of the
    /// start, after the harness a warning (contract 1, section "Eigener Git-Ordner des Agenten", point 14).
    GitInneresRepo(Vec<String>),
    /// The work of the agent did not come to the person (the same section, point 12): after the harness a message, as the answer of
    /// `holen` the exit.
    GitBuendel {
        /// The step that failed.
        grund: BuendelGrund,
        /// The working folder of the agent, where the work still lies; for [`BuendelGrund::Pfad`] of `holen` the refused path.
        pfad: std::path::PathBuf,
    },
    /// Step 6g: a check at the repository of the person failed (contract 1, section "Eigener Git-Ordner des Agenten", point 6).
    /// The repository of the person is never changed silently.
    GitPerson {
        /// What differs.
        grund: PersonGrund,
        /// The folder for `--repo` of the set-up command.
        repo: std::path::PathBuf,
        /// The hook folder of the key `ausfuhrtor`.
        hookordner: std::path::PathBuf,
    },
    /// Under Windows, right after step 3 and before every process, profile, right and folder: the own configuration holds the key
    /// `ausfuhrtor`, and the git folder of the agent is not built under Windows yet (contract windows-einschluss, addendum
    /// "Eigener Git-Ordner des Agenten"). Nothing starts without the gate.
    AusfuhrtorWindows,
    /// Step 8: the `exec` failed.
    HarnessFehlt,
    /// Step 7: a harness program of the configuration has a package form whose root is not measured (Z-W1, fail
    /// closed). The word names the form (no path): `pnpm`, `shim`, `hochgezogen`, `paket`, `npm-pfad` or `unlesbar`.
    /// Step 6g: `git-ort`, a harness lies in a place the enclosure binds for git ([`crate::harness::harness_ausser_git`]).
    HarnessFormUngemessen(&'static str),
    /// Step 8: the log line with the excerpt of the argv of the harness cannot be written (fail closed, like the line of
    /// `werkbank-ordnermarke`): no hand-over without the line.
    Protokoll,
    /// With `--meldung`: the connection to the socket of the service fails, or descriptor 4 is not free at the start.
    MeldungFehlt,
    /// Any step: an unexpected fault.
    Intern,
    /// A fault of exit 69 with its cause for the line on stderr ([`Fehler::zeile`]): the step as a fixed key and the error
    /// number of the system, if one is known (decision of the orchestrator, 11.12.2026). Code, reason and exit code are those
    /// of the inner fault; two faults are equal when their inner faults are ([`Fehler::kern`]), the cause is an annex.
    /// Only [`Fehler::mit_ursache`] makes it, so the inner fault never carries a cause itself.
    MitUrsache(Box<Verursacht>),
    /// A fault of exit 69 with a finding for the line `lauf.git_befund` on stderr: what the helper of the check said (the error of
    /// the start of the helper, its exit code and the beginning of its standard error). Code, reason and exit code are those of
    /// the inner fault, and two faults are equal when their inner faults are ([`Fehler::kern`]); the finding is an annex for the
    /// human, like the cause. Only [`Fehler::mit_befund`] makes it.
    MitBefund(Box<Befunden>),
}

impl Fehler {
    /// The code of contract 1.
    #[must_use]
    pub fn code(&self) -> &'static str {
        match self {
            Fehler::TlsUmgebung => "lauf.tls_umgebung",
            Fehler::Aufruf => "lauf.aufruf",
            Fehler::DateiUnlesbar => "lauf.datei_unlesbar",
            Fehler::DateiModus => "lauf.datei_modus",
            Fehler::KonfigFehlt => "lauf.konfig_fehlt",
            Fehler::KonfigKaputt => "lauf.konfig_kaputt",
            Fehler::OrtFremd => "lauf.ort_fremd",
            Fehler::EinstUnlesbar => "lauf.einst_unlesbar",
            Fehler::Einst(e) => e.code(),
            #[cfg(feature = "voll")]
            Fehler::Start(e) => e.code(),
            Fehler::ZielFehlt => "lauf.ziel_fehlt",
            Fehler::VorgabeFehlt => "lauf.vorgabe_fehlt",
            Fehler::VorgabeUnsicher => "lauf.vorgabe_unsicher",
            Fehler::VorgabeKaputt => "lauf.vorgabe_kaputt",
            Fehler::VorgabeErweitert => "lauf.vorgabe_erweitert",
            Fehler::VorgabeRouteFremd => "lauf.vorgabe_route_fremd",
            Fehler::VorgabeRouteAbweichend => "lauf.vorgabe_route_abweichend",
            Fehler::VorgabeSchalter => "lauf.vorgabe_schalter",
            Fehler::VorgabeAdminErweitert => "lauf.vorgabe_admin_erweitert",
            Fehler::ModellwahlNichtGeprueft => "lauf.modellwahl_nicht_geprueft",
            Fehler::ModellNichtWaehlbar => "lauf.modell_nicht_waehlbar",
            Fehler::ModellAuto => "lauf.modell_auto",
            Fehler::EffortNichtWaehlbar => "lauf.effort_nicht_waehlbar",
            Fehler::OrdnerFehlt => "lauf.ordner_fehlt",
            Fehler::MarkerOrdner => "lauf.marker_ordner",
            Fehler::OrdnerMarkeKaputt => "lauf.ordner_marke_kaputt",
            Fehler::OrdnerMarkeKennung => "lauf.ordner_marke_kennung",
            Fehler::OrdnerAndererKunde => "lauf.ordner_anderer_kunde",
            Fehler::OrdnerHoeherMarkiert => "lauf.ordner_hoeher_markiert",
            Fehler::StartordnerBelegt => "lauf.startordner_belegt",
            Fehler::FortsetzungUnmoeglich => "lauf.fortsetzung_unmoeglich",
            Fehler::FortsetzungFehlt => "lauf.fortsetzung_fehlt",
            Fehler::FortsetzungKaputt => "lauf.fortsetzung_kaputt",
            Fehler::FortsetzungFremd => "lauf.fortsetzung_fremd",
            Fehler::SitzungBelegt => "lauf.sitzung_belegt",
            Fehler::EinschlussFehlt => "lauf.einschluss_fehlt",
            Fehler::ProgrammordnerGesperrt => "lauf.programmordner_gesperrt",
            Fehler::ElternOhneEintrag => "lauf.eltern_ohne_eintrag",
            Fehler::SucheFehlt => "lauf.suche_fehlt",
            Fehler::SucheNichtBereit => "lauf.suche_nicht_bereit",
            Fehler::Zielliste => "lauf.zielliste",
            Fehler::ModellwegFehlt => "lauf.modellweg_fehlt",
            Fehler::ModellwegNichtBereit => "lauf.modellweg_nicht_bereit",
            Fehler::HalterFehlt => "lauf.halter_fehlt",
            Fehler::Firmenweg(crate::firmenweg::Diagnose::SchluesselFehlt) => {
                "lauf.modellweg_fehlt"
            }
            Fehler::Firmenweg(
                crate::firmenweg::Diagnose::TelemetrieOffen
                | crate::firmenweg::Diagnose::ZielAdresse,
            ) => "lauf.firmenweg_vorgabe",
            Fehler::Firmenweg(_) => "lauf.ca_nicht_zugelassen",
            Fehler::PaketForm => "lauf.paket_form",
            Fehler::PaketCache(_) => "lauf.paket_cache",
            Fehler::PaketEntpacken { .. } => "lauf.paket_entpacken",
            Fehler::GitUmgebung => "lauf.git_umgebung",
            Fehler::HookpfadFehlt => "lauf.hookpfad_fehlt",
            Fehler::GitAnkerFehlt => "lauf.git_anker_fehlt",
            Fehler::GitNameBelegt => "lauf.git_name_belegt",
            Fehler::GitAgentKaputt => "lauf.git_agent_kaputt",
            Fehler::GitInneresRepo(_) => "lauf.git_inneres_repo",
            Fehler::GitBuendel { .. } => "lauf.git_buendel",
            Fehler::GitPerson { grund, .. } => grund.code(),
            Fehler::AusfuhrtorWindows => "lauf.ausfuhrtor_windows",
            Fehler::HarnessFehlt => "lauf.harness_fehlt",
            Fehler::HarnessFormUngemessen(_) => "lauf.harness_form_ungemessen",
            Fehler::Protokoll => "lauf.protokoll",
            Fehler::MeldungFehlt => "lauf.meldung_fehlt",
            Fehler::Intern => "lauf.intern",
            Fehler::MitUrsache(v) => v.fehler.code(),
            Fehler::MitBefund(v) => v.fehler.code(),
        }
    }

    /// The fixed reason of contract 1 (ASCII, no path, no content).
    #[must_use]
    pub fn grund(&self) -> &'static str {
        match self {
            Fehler::TlsUmgebung => "TLS-Umgebung gesetzt",
            Fehler::Aufruf => "genau ein Pfad erwartet",
            Fehler::DateiUnlesbar => "Startdatei nicht lesbar",
            Fehler::DateiModus => "Startdatei nicht eigen, nicht 0600 oder keine Datei",
            Fehler::KonfigFehlt => "Konfigurationsdatei fehlt",
            Fehler::KonfigKaputt => "Konfigurationsdatei nicht lesbar oder ungueltig",
            Fehler::OrtFremd => {
                "Ort der Konfiguration unbekannt oder nicht auf dem Laufwerk von Windows"
            }
            Fehler::EinstUnlesbar => "Einstellungsdatei nicht lesbar",
            Fehler::Einst(e) => e.grund(),
            #[cfg(feature = "voll")]
            Fehler::Start(e) => e.grund(),
            Fehler::ZielFehlt => "Route ohne Ziel",
            Fehler::VorgabeFehlt => "Vorgabe der Firma fehlt",
            Fehler::VorgabeUnsicher => {
                "Vorgabe der Firma nicht sicher abgelegt (Besitzer oder Rechte stimmen nicht)"
            }
            Fehler::VorgabeKaputt => "Vorgabe der Firma ungueltig",
            Fehler::VorgabeErweitert => "Netzziel nicht in der Vorgabe der Firma",
            Fehler::VorgabeRouteFremd => "Route nicht in der Vorgabe der Firma",
            Fehler::VorgabeRouteAbweichend => "Route weicht von der Vorgabe der Firma ab",
            Fehler::VorgabeSchalter => {
                "Schalter eingeschraenktes_token weicht von der Vorgabe der Firma ab"
            }
            Fehler::VorgabeAdminErweitert => "Wert der Admins weiter als die Vorgabe der Firma",
            Fehler::ModellwahlNichtGeprueft => "Modellliste nicht geprueft",
            Fehler::ModellNichtWaehlbar => "Modell nicht waehlbar",
            Fehler::ModellAuto => "Modell mit auto im Namen gesperrt",
            Fehler::EffortNichtWaehlbar => "Effort fuer dieses Modell nicht waehlbar",
            Fehler::OrdnerFehlt => "Arbeitsordner fehlt oder ist kein Ordner",
            Fehler::MarkerOrdner => "Zaehlordner fehlt, ist fremd, nicht 0700 oder ein Verweis",
            Fehler::OrdnerMarkeKaputt => "Ordnermarke unlesbar oder beschaedigt",
            Fehler::OrdnerMarkeKennung => "Ordnermarke mit ungueltiger oder doppelter Kennung",
            Fehler::OrdnerAndererKunde => "Ordner gehoert einem anderen Kunden",
            Fehler::OrdnerHoeherMarkiert => "Ordner hoeher markiert als die Route",
            Fehler::StartordnerBelegt => "Startordner enthaelt Dateien einer fruehen Sitzung",
            Fehler::FortsetzungUnmoeglich => "Gespraech nicht fortsetzbar",
            Fehler::FortsetzungFehlt => "Gespraech der Vorgaengersitzung fehlt",
            Fehler::FortsetzungKaputt => "Gespraech der Vorgaengersitzung unbrauchbar",
            Fehler::FortsetzungFremd => {
                "Gespraech gehoert zu anderem Harness, Ordner, Route oder Kunde"
            }
            Fehler::SitzungBelegt => "Sitzung wurde schon gestartet",
            Fehler::EinschlussFehlt => "Einschluss nicht verfuegbar",
            Fehler::ProgrammordnerGesperrt => {
                "Programmordner fuer den Einschluss nicht freigegeben"
            }
            Fehler::ElternOhneEintrag => "Elternordner einer Projektwurzel ohne Eintrag",
            Fehler::SucheFehlt => "Suche nicht startbar",
            Fehler::SucheNichtBereit => "Suche nicht bereit",
            Fehler::Zielliste => "Zielliste nicht schreibbar",
            Fehler::ModellwegFehlt => "Modellweg nicht startbar",
            Fehler::ModellwegNichtBereit => "Modellweg nicht bereit",
            Fehler::HalterFehlt => "Halter nicht erreichbar",
            Fehler::Firmenweg(crate::firmenweg::Diagnose::SchluesselFehlt) => {
                "Modellweg nicht startbar"
            }
            Fehler::Firmenweg(
                crate::firmenweg::Diagnose::TelemetrieOffen
                | crate::firmenweg::Diagnose::ZielAdresse,
            ) => "Vorgabe des Firmenwegs nicht zulaessig",
            Fehler::Firmenweg(_) => "Lokale CA nicht zugelassen",
            Fehler::PaketForm => "Paket des Harness unbekannt oder nicht lesbar",
            Fehler::PaketCache(_) => "Paketordner des Harness unbrauchbar",
            Fehler::PaketEntpacken { .. } => "Paket des Harness nicht entpackt",
            Fehler::GitUmgebung => "Git-Variable in der Umgebung gesetzt",
            Fehler::HookpfadFehlt => "Hookpfad der Sitzung nicht einrichtbar",
            Fehler::GitAnkerFehlt => "Anker des Agenten fehlt oder ist bewegt",
            Fehler::GitNameBelegt => "Name des Agenten im Repo der Person schon vergeben",
            Fehler::GitAgentKaputt => "Repo des Agenten unvollstaendig",
            Fehler::GitInneresRepo(_) => "Inneres Repo im Ordner des Agenten",
            Fehler::GitBuendel { .. } => "Arbeit des Agenten nicht geholt",
            Fehler::GitPerson { grund, .. } => grund.text(),
            Fehler::AusfuhrtorWindows => "Ausfuhrtor unter Windows noch nicht gebaut",
            Fehler::HarnessFehlt => "Harness nicht startbar",
            Fehler::HarnessFormUngemessen(_) => "Paketform des Harness nicht gemessen",
            Fehler::Protokoll => "Protokollzeile nicht schreibbar",
            Fehler::MeldungFehlt => "Meldung an den Dienst nicht moeglich",
            Fehler::Intern => "interner Fehler",
            Fehler::MitUrsache(v) => v.fehler.grund(),
            Fehler::MitBefund(v) => v.fehler.grund(),
        }
    }

    /// The exit code (`sysexits.h`).
    #[must_use]
    pub fn exitcode(&self) -> u8 {
        match self {
            Fehler::Aufruf => 64,
            #[cfg(feature = "voll")]
            Fehler::Start(_) => 65,
            Fehler::OrdnerFehlt | Fehler::FortsetzungKaputt | Fehler::FortsetzungFremd => 65,
            Fehler::DateiUnlesbar | Fehler::DateiModus | Fehler::FortsetzungFehlt => 66,
            Fehler::EinschlussFehlt
            | Fehler::ProgrammordnerGesperrt
            | Fehler::ElternOhneEintrag
            | Fehler::SucheFehlt
            | Fehler::SucheNichtBereit
            | Fehler::ModellwegFehlt
            | Fehler::ModellwegNichtBereit
            | Fehler::HalterFehlt
            | Fehler::Firmenweg(crate::firmenweg::Diagnose::SchluesselFehlt)
            | Fehler::PaketEntpacken { .. }
            | Fehler::GitUmgebung
            | Fehler::HookpfadFehlt
            | Fehler::GitAnkerFehlt
            | Fehler::GitNameBelegt
            | Fehler::GitAgentKaputt
            | Fehler::GitInneresRepo(_)
            | Fehler::GitBuendel { .. }
            | Fehler::GitPerson { .. }
            | Fehler::AusfuhrtorWindows
            | Fehler::HarnessFehlt
            | Fehler::HarnessFormUngemessen(_)
            | Fehler::MeldungFehlt
            | Fehler::FortsetzungUnmoeglich
            | Fehler::ModellwahlNichtGeprueft
            | Fehler::ModellNichtWaehlbar
            | Fehler::ModellAuto
            | Fehler::EffortNichtWaehlbar => 69,
            Fehler::Intern => 70,
            Fehler::Firmenweg(_) => 78,
            Fehler::MitUrsache(v) => v.fehler.exitcode(),
            Fehler::MitBefund(v) => v.fehler.exitcode(),
            Fehler::MarkerOrdner
            | Fehler::Zielliste
            | Fehler::StartordnerBelegt
            | Fehler::PaketCache(_)
            | Fehler::Protokoll
            | Fehler::SitzungBelegt => 73,
            Fehler::OrdnerAndererKunde | Fehler::OrdnerHoeherMarkiert => 77,
            Fehler::TlsUmgebung
            | Fehler::KonfigFehlt
            | Fehler::KonfigKaputt
            | Fehler::OrtFremd
            | Fehler::EinstUnlesbar
            | Fehler::Einst(_)
            | Fehler::ZielFehlt
            | Fehler::VorgabeFehlt
            | Fehler::VorgabeUnsicher
            | Fehler::VorgabeKaputt
            | Fehler::VorgabeErweitert
            | Fehler::VorgabeRouteFremd
            | Fehler::VorgabeRouteAbweichend
            | Fehler::VorgabeSchalter
            | Fehler::VorgabeAdminErweitert
            | Fehler::OrdnerMarkeKaputt
            | Fehler::OrdnerMarkeKennung
            | Fehler::PaketForm => 78,
        }
    }

    /// The second line of step 6a, without the line end: `lauf.paket_teil: <exit code of the extraction or -> <word>`;
    /// for `lauf.harness_form_ungemessen` `lauf.harness_form: <word>`.
    /// Fixed words only, never a path and never a byte of the output of the extraction. A fault of step 6g at the
    /// repository of the person or of the agent (contract 1, section "Eigener Git-Ordner des Agenten") has the line of its reason
    /// first ([`PersonGrund::zeile`]), then, when a command or a sentence helps, `lauf.git_einrichtung: wb-export-tor
    /// einrichtung-umstellen --hookordner <hookordner> --repo <repo> --hookpfad-setzen`, so that the human can run it as it
    /// stands, or `lauf.git_hinweis: <sentence>`. These paths come from the own configuration and from the start file; a control
    /// character in them becomes `?`, and in the command each is one word of the shell ([`shell_wort`]).
    #[must_use]
    pub fn teil_zeile(&self) -> Option<String> {
        match self {
            Fehler::ElternOhneEintrag => Some(ELTERN_HINWEIS.to_owned()),
            Fehler::PaketCache(wort) => Some(format!("lauf.paket_teil: - {wort}")),
            Fehler::HarnessFormUngemessen(wort) => Some(format!("lauf.harness_form: {wort}")),
            Fehler::PaketEntpacken { rc, wort } => Some(format!(
                "lauf.paket_teil: {} {wort}",
                rc.map_or_else(|| "-".to_owned(), |n| n.to_string())
            )),
            Fehler::GitPerson {
                grund,
                repo,
                hookordner,
            } => {
                let hinweis = match grund.hinweis() {
                    Hinweis::Keiner => String::new(),
                    Hinweis::Umstellen => format!(
                        "\nlauf.git_einrichtung: wb-export-tor einrichtung-umstellen --hookordner {} --repo {} --hookpfad-setzen",
                        shell_wort(&pfad_zeile(hookordner)),
                        shell_wort(&pfad_zeile(repo))
                    ),
                    Hinweis::Satz(s) => format!("\nlauf.git_hinweis: {s}"),
                };
                Some(format!("{}{hinweis}", grund.zeile()))
            }
            Fehler::GitInneresRepo(funde) => Some(pfad_zeilen(funde.iter().map(String::as_str))),
            Fehler::GitBuendel { grund, pfad } => Some(format!(
                "lauf.git_buendel grund={}\n{}",
                grund.wort(),
                pfad_zeilen([&*pfad.to_string_lossy()])
            )),
            Fehler::Firmenweg(d) => Some(format!("lauf.firmenweg: {}", d.zeile())),
            Fehler::MitUrsache(v) => v.fehler.teil_zeile(),
            Fehler::MitBefund(v) => {
                let mut zeilen = v.fehler.teil_zeile().unwrap_or_default();
                if !zeilen.is_empty() {
                    zeilen.push('\n');
                }
                zeilen.push_str("lauf.git_befund: ");
                zeilen.push_str(&v.befund);
                Some(zeilen)
            }
            _ => None,
        }
    }

    /// The line on standard error: `<code>: <grund>` and LF; with a cause ([`Fehler::MitUrsache`]) the text of
    /// [`Ursache::text`] stands before the LF, such as `lauf.einschluss_fehlt: Einschluss nicht verfuegbar (schritt=6d.freigabe,
    /// os=5)`. For `lauf.paket_cache`, `lauf.paket_entpacken`, `lauf.harness_form_ungemessen` and `lauf.eltern_ohne_eintrag`
    /// the second line of [`Fehler::teil_zeile`] follows.
    #[must_use]
    pub fn zeile(&self) -> String {
        let mut z = format!("{}: {}", self.code(), self.grund());
        if let Some(u) = self.ursache() {
            z.push_str(&u.text());
        }
        z.push('\n');
        if let Some(t) = self.teil_zeile() {
            z.push_str(&t);
            z.push('\n');
        }
        z
    }

    /// This fault with the step `schritt` as its cause, without an error number of the system.
    #[must_use]
    pub fn im_schritt(self, schritt: Schritt) -> Fehler {
        self.mit_ursache(schritt, None)
    }

    /// This fault with the step `schritt` and the place `stelle` within the step as its cause, without an error number of the
    /// system. The place is a fixed word of `[a-z_]` and only a diagnosis: the code and the text of the line stay (contract
    /// windows-einschluss, addendum "Stelle in Schritt 7b"). A fault that carries a cause already keeps it.
    #[must_use]
    pub fn an_stelle(self, schritt: Schritt, stelle: &'static str) -> Fehler {
        self.an_stelle_mit_rc(schritt, stelle, None)
    }

    /// This fault at the place `stelle` of the step `schritt` as with [`Fehler::an_stelle`], and with `rc` the exit code of the
    /// helper that ended there before its ready line (contract windows-einschluss, addendum "Stelle in Schritt 7b"). The exit
    /// code is a number only, never a byte of the output of the helper; the code and the text of the line stay. A fault that
    /// carries a cause already keeps it.
    #[must_use]
    pub fn an_stelle_mit_rc(
        self,
        schritt: Schritt,
        stelle: &'static str,
        rc: Option<u32>,
    ) -> Fehler {
        match self {
            fehler if fehler.ursache().is_some() => fehler,
            fehler => Fehler::MitUrsache(Box::new(Verursacht {
                fehler,
                ursache: Ursache {
                    schritt,
                    os: None,
                    stelle: Some(stelle),
                    rc,
                },
            })),
        }
    }

    /// This fault with its cause: the step `schritt` and the error number `os` of the system. A fault that carries a cause
    /// already keeps it: the first cause is the nearest to the system.
    #[must_use]
    pub fn mit_ursache(self, schritt: Schritt, os: Option<u32>) -> Fehler {
        match self {
            fehler if fehler.ursache().is_some() => fehler,
            fehler => Fehler::MitUrsache(Box::new(Verursacht {
                fehler,
                ursache: Ursache {
                    schritt,
                    os,
                    stelle: None,
                    rc: None,
                },
            })),
        }
    }

    /// The fault without its cause.
    #[must_use]
    pub fn kern(&self) -> &Fehler {
        match self {
            Fehler::MitUrsache(v) => v.fehler.kern(),
            Fehler::MitBefund(v) => v.fehler.kern(),
            f => f,
        }
    }

    /// This fault with a finding for the line `lauf.git_befund`: the text of what the helper of the check said. The text is made
    /// safe for a line here: only the beginning of it (at most [`BEFUND_MAX`] characters), the lines of it on one line, every
    /// character that is no printable ASCII as `?`. A fault that carries a finding already keeps it.
    #[must_use]
    pub fn mit_befund(self, text: &str) -> Fehler {
        if self.befund().is_some() {
            return self;
        }
        let eine_zeile = text
            .lines()
            .map(str::trim)
            .filter(|z| !z.is_empty())
            .collect::<Vec<_>>()
            .join(" | ");
        let mut befund: String = eine_zeile
            .chars()
            .take(BEFUND_MAX)
            .map(|c| {
                if c.is_ascii_graphic() || c == ' ' {
                    c
                } else {
                    '?'
                }
            })
            .collect();
        if eine_zeile.chars().count() > BEFUND_MAX {
            befund.push_str("...");
        }
        Fehler::MitBefund(Box::new(Befunden {
            fehler: self,
            befund,
        }))
    }

    /// The finding of [`Fehler::mit_befund`], if the fault carries one.
    #[must_use]
    pub fn befund(&self) -> Option<&str> {
        match self {
            Fehler::MitBefund(v) => Some(&v.befund),
            Fehler::MitUrsache(v) => v.fehler.befund(),
            _ => None,
        }
    }

    /// The cause, if the fault carries one.
    #[must_use]
    pub fn ursache(&self) -> Option<Ursache> {
        match self {
            Fehler::MitUrsache(v) => Some(v.ursache),
            Fehler::MitBefund(v) => v.fehler.ursache(),
            _ => None,
        }
    }
}

/// Equality of the inner faults ([`Fehler::kern`]); the cause is an annex for the line on stderr and does not count.
impl PartialEq for Fehler {
    fn eq(&self, other: &Self) -> bool {
        match (self.kern(), other.kern()) {
            (Fehler::Einst(a), Fehler::Einst(b)) => a == b,
            #[cfg(feature = "voll")]
            (Fehler::Start(a), Fehler::Start(b)) => a == b,
            (Fehler::PaketCache(a), Fehler::PaketCache(b))
            | (Fehler::HarnessFormUngemessen(a), Fehler::HarnessFormUngemessen(b)) => a == b,
            (Fehler::GitInneresRepo(a), Fehler::GitInneresRepo(b)) => a == b,
            (Fehler::Firmenweg(a), Fehler::Firmenweg(b)) => a == b,
            (
                Fehler::GitBuendel { grund: a, pfad: x },
                Fehler::GitBuendel { grund: b, pfad: y },
            ) => a == b && x == y,
            (
                Fehler::PaketEntpacken { rc: a, wort: x },
                Fehler::PaketEntpacken { rc: b, wort: y },
            ) => a == b && x == y,
            (
                Fehler::GitPerson {
                    grund: a,
                    repo: repo_a,
                    hookordner: ordner_a,
                },
                Fehler::GitPerson {
                    grund: b,
                    repo: repo_b,
                    hookordner: ordner_b,
                },
            ) => a == b && repo_a == repo_b && ordner_a == ordner_b,
            (a, b) => std::mem::discriminant(a) == std::mem::discriminant(b),
        }
    }
}

impl Eq for Fehler {}

/// Why the work of the agent did not come to the person (contract 1, section "Eigener Git-Ordner des Agenten", point 12).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BuendelGrund {
    /// The short enclosure for the bundle failed or ran out of time.
    Einschluss,
    /// A fetch ran out of time.
    Frist,
    /// The path is not the one of the bundle of an agent, or the folder for it is not the own one.
    Pfad,
    /// The bundle is no plain file.
    Art,
    /// The bundle has more than one name.
    Verweise,
    /// The bundle is larger than the limit.
    Groesse,
    /// The quarantine cannot be made or refuses the bundle.
    Quarantaene,
    /// The repository of the person refuses the branches.
    Holen,
}

impl BuendelGrund {
    /// The word of the reason in the line `lauf.git_buendel grund=<word>`.
    #[must_use]
    pub fn wort(self) -> &'static str {
        match self {
            Self::Einschluss => "einschluss",
            Self::Frist => "frist",
            Self::Pfad => "pfad",
            Self::Art => "art",
            Self::Verweise => "verweise",
            Self::Groesse => "groesse",
            Self::Quarantaene => "quarantaene",
            Self::Holen => "holen",
        }
    }
}

/// The lines `lauf.git_pfad` of the finds, without the last line end: the agent chose the names, so every control character is `?`.
fn pfad_zeilen<'a>(funde: impl IntoIterator<Item = &'a str>) -> String {
    funde
        .into_iter()
        .map(|f| format!("lauf.git_pfad: {}", text_zeile(f)))
        .collect::<Vec<_>>()
        .join("\n")
}

/// Why a check at the repository of the person ended the start in step 6g. Each reason has its own word in a line of fixed
/// form ([`PersonGrund::zeile`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PersonGrund {
    /// A `config` or a `config.worktree` is no plain file of the account (a link, a folder, missing), or git cannot read it.
    ConfigDatei,
    /// Group or others may write the `config` or the git folder.
    ConfigRechte,
    /// `core.sharedRepository` gives a group its rights.
    Geteilt,
    /// `include.*` or `includeIf.*` in the `config` or a `config.worktree`.
    Include,
    /// `core.hooksPath` is missing in the `config`.
    HookpfadFehlt,
    /// An entry of `core.hooksPath` in the `config` does not name the hook folder as an absolute path.
    HookpfadFalsch,
    /// `core.hooksPath` stands in a `config.worktree`.
    HookpfadWorktree,
    /// `werkbank.agentenrefs` is missing.
    ZustimmungFehlt,
    /// `werkbank.agentenrefs` has another value than `erlaubt` and `ohne-anker`.
    ZustimmungFremd,
    /// `objects` is no folder.
    Objekte,
    /// The repository borrows objects from another one.
    Alternates,
    /// git cannot list the tree the agent starts from.
    Grundzweig,
    /// The working folder lies in a repository, but the start file has no field `git`.
    Angaben,
    /// The working folder lies in a work tree, or it and the git folder of the person lie in each other.
    Ort,
    /// The record of the agent belongs to another repository, name or branch, or it cannot be read or written.
    Eintrag,
    /// Another start holds the lock of the agent.
    Belegt,
    /// No record of the agent, but the anchor exists or the working folder is not empty.
    Teilweise,
    /// The anchor cannot be read or made.
    Anker,
    /// The clone failed or borrows other objects than those of the person.
    Klon,
    /// The branch of the person moved between the anchor and the clone.
    Bewegt,
    /// Windows: the git of the system is no regular file at its place, it is a reparse point, or something stands below it, where
    /// `core.hooksPath` of the host points.
    GitProgramm,
    /// Windows: the empty configuration of the product for `GIT_CONFIG_GLOBAL` is missing, a reparse point, no regular file or not
    /// empty.
    LeereKonfig,
    /// The tree has a gitlink.
    Gitlink,
    /// The tree has a `.gitmodules`.
    Gitmodules,
    /// git cannot read the configuration with the settings of the line end.
    ZeilenendeUnlesbar,
    /// `core.autocrlf` has a value git does not know.
    Autocrlf,
    /// `core.eol` has a value git does not know.
    Eol,
    /// `core.safecrlf` has a value git does not know.
    Safecrlf,
    /// `einrichtung-pruefen` of the export gate fails without one of the codes below.
    Einrichtung,
    /// The gate: `et.hook_fehlt`.
    TorHookFehlt,
    /// The gate: `et.hookordner_schreibbar`.
    TorSchreibbar,
    /// The gate: `et.hook_ohne_endung`.
    TorEndung,
    /// The gate: `et.hookpfad_falsch`, for a reason the checks before do not know.
    TorHookpfad,
}

/// What follows the line of a reason.
enum Hinweis {
    Keiner,
    /// The command of the set-up.
    Umstellen,
    /// A fixed sentence.
    Satz(&'static str),
}

impl PersonGrund {
    fn code(self) -> &'static str {
        match self {
            Self::ConfigDatei
            | Self::ConfigRechte
            | Self::Geteilt
            | Self::Objekte
            | Self::Alternates
            | Self::Grundzweig
            | Self::Angaben
            | Self::Ort
            | Self::Eintrag
            | Self::Belegt
            | Self::Teilweise
            | Self::Anker
            | Self::Klon
            | Self::Bewegt
            | Self::GitProgramm
            | Self::LeereKonfig => "lauf.git_aufbau",
            Self::Include
            | Self::Einrichtung
            | Self::TorHookFehlt
            | Self::TorSchreibbar
            | Self::TorEndung
            | Self::TorHookpfad => "lauf.hookpfad_fehlt",
            Self::HookpfadFehlt | Self::HookpfadFalsch | Self::HookpfadWorktree => {
                "lauf.mensch_hookpfad_fehlt"
            }
            Self::ZustimmungFehlt | Self::ZustimmungFremd => "lauf.git_zustimmung_fehlt",
            Self::Gitlink | Self::Gitmodules => "lauf.git_untermodul",
            Self::ZeilenendeUnlesbar | Self::Autocrlf | Self::Eol | Self::Safecrlf => {
                "lauf.git_zeilenende"
            }
        }
    }

    /// The reason of the first line, the same for every reason of one code.
    fn text(self) -> &'static str {
        match self.code() {
            "lauf.git_aufbau" => "Repo des Agenten nicht einrichtbar",
            "lauf.hookpfad_fehlt" => "Hookpfad der Sitzung nicht einrichtbar",
            "lauf.mensch_hookpfad_fehlt" => "Repo der Person ohne Hookpfad",
            "lauf.git_zustimmung_fehlt" => "Zustimmung zu refs/agenten fehlt",
            "lauf.git_untermodul" => "Repo mit Untermodulen",
            _ => "Einstellung zum Zeilenende unbekannt",
        }
    }

    /// The line of the reason in its fixed form `lauf.git_<x> grund=<y>`, without the line end.
    #[must_use]
    pub fn zeile(self) -> String {
        let (wort, grund) = match self {
            Self::ConfigDatei => ("git_aufbau", "config_datei"),
            Self::ConfigRechte => ("git_aufbau", "config_rechte"),
            Self::Geteilt => ("git_aufbau", "geteilt"),
            Self::Objekte => ("git_aufbau", "objekte"),
            Self::Alternates => ("git_aufbau", "alternates"),
            Self::Grundzweig => ("git_aufbau", "grundzweig"),
            Self::Angaben => ("git_aufbau", "angaben"),
            Self::Ort => ("git_aufbau", "ort"),
            Self::Eintrag => ("git_aufbau", "eintrag"),
            Self::Belegt => ("git_aufbau", "belegt"),
            Self::Teilweise => ("git_aufbau", "teilweise"),
            Self::Anker => ("git_aufbau", "anker"),
            Self::Klon => ("git_aufbau", "klon"),
            Self::Bewegt => ("git_aufbau", "bewegt"),
            Self::GitProgramm => ("git_aufbau", "git_programm"),
            Self::LeereKonfig => ("git_aufbau", "leere_konfig"),
            Self::Include => ("git_hookpfad", "include"),
            Self::HookpfadFehlt => ("git_hookpfad", "fehlt"),
            Self::HookpfadFalsch => ("git_hookpfad", "falsch"),
            Self::HookpfadWorktree => ("git_hookpfad", "config_worktree"),
            Self::Einrichtung => ("git_hookpfad", "einrichtung_pruefen"),
            Self::TorHookFehlt => ("git_hookpfad", "tor_hook_fehlt"),
            Self::TorSchreibbar => ("git_hookpfad", "tor_hookordner_schreibbar"),
            Self::TorEndung => ("git_hookpfad", "tor_hook_ohne_endung"),
            Self::TorHookpfad => ("git_hookpfad", "tor_hookpfad_falsch"),
            Self::ZustimmungFehlt => ("git_zustimmung", "fehlt"),
            Self::ZustimmungFremd => ("git_zustimmung", "fremd"),
            Self::Gitlink => ("git_untermodul", "gitlink"),
            Self::Gitmodules => ("git_untermodul", "gitmodules"),
            Self::ZeilenendeUnlesbar => ("git_zeilenende", "unlesbar"),
            Self::Autocrlf => ("git_zeilenende", "autocrlf"),
            Self::Eol => ("git_zeilenende", "eol"),
            Self::Safecrlf => ("git_zeilenende", "safecrlf"),
        };
        format!("lauf.{wort} grund={grund}")
    }

    fn hinweis(self) -> Hinweis {
        match self {
            // the command takes the rights away and sets both keys; it never replaces a value of the person
            Self::ConfigRechte
            | Self::HookpfadFehlt
            | Self::HookpfadFalsch
            | Self::ZustimmungFehlt
            | Self::ZustimmungFremd
            | Self::Einrichtung
            | Self::TorHookpfad => Hinweis::Umstellen,
            Self::Geteilt => Hinweis::Satz("core.sharedRepository gibt einer Gruppe Schreibrechte"),
            Self::Include => {
                Hinweis::Satz("include und includeIf aus der config des Repos entfernen")
            }
            Self::HookpfadWorktree => Hinweis::Satz("core.hooksPath aus config.worktree entfernen"),
            Self::Alternates => {
                Hinweis::Satz("Repos mit eigenen objects/info/alternates sind nicht moeglich")
            }
            Self::Gitlink | Self::Gitmodules => {
                Hinweis::Satz("Repos mit Untermodulen sind nicht moeglich")
            }
            // the hook folder belongs to the installation, not to the person
            Self::TorHookFehlt
            | Self::TorSchreibbar
            | Self::TorEndung
            | Self::ConfigDatei
            | Self::Objekte
            | Self::Grundzweig
            | Self::Angaben
            | Self::Ort
            | Self::Eintrag
            | Self::Belegt
            | Self::Teilweise
            | Self::Anker
            | Self::Klon
            | Self::Bewegt
            | Self::GitProgramm
            | Self::LeereKonfig
            | Self::ZeilenendeUnlesbar
            | Self::Autocrlf
            | Self::Eol
            | Self::Safecrlf => Hinweis::Keiner,
        }
    }
}

/// A path for a line on standard error: its text, every control character (and every byte that is no UTF-8) as `?`, so that
/// one path stays one line.
fn pfad_zeile(p: &std::path::Path) -> String {
    text_zeile(&p.to_string_lossy())
}

/// A text as one word of a POSIX shell: unchanged when it is not empty and has only ASCII letters, digits and `/._-+,:=@%_`,
/// else in single quotes with every `'` as `'\''`.
fn shell_wort(t: &str) -> String {
    if !t.is_empty()
        && t.chars()
            .all(|c| c.is_ascii_alphanumeric() || "/._-+,:=@%_".contains(c))
    {
        t.to_owned()
    } else {
        format!("'{}'", t.replace('\'', r"'\''"))
    }
}

/// A text for a line on standard error: every control character and U+FFFD as `?`.
fn text_zeile(t: &str) -> String {
    t.chars()
        .map(|c| {
            if c.is_control() || c == '\u{fffd}' {
                '?'
            } else {
                c
            }
        })
        .collect()
}

/// The step of the start at which a fault of exit 69 arose (decision of the orchestrator, 11.12.2026): a fixed key from the
/// code, never a path, a name, a key or the content of a file. The number before the dot is the step of contract 1 and of
/// contract windows-einschluss, the word after it the part of the step.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Schritt {
    /// Step 1 (`--meldung`): the socket path has no form of `winsys`.
    MeldungForm,
    /// Step 1: the parent folder of the socket is not owned by the own user.
    MeldungElternordnerFremd,
    /// Step 1: the access list of the parent folder is open (not protected, or names another).
    MeldungElternordnerOffen,
    /// Step 1: the parent folder is redirected.
    MeldungElternordnerUmgelenkt,
    /// Step 1: the parent folder is missing.
    MeldungElternordnerFehlt,
    /// Step 1: the parent is no folder on a disk.
    MeldungElternordnerArt,
    /// Step 1: an error number of the system at the socket, the connection or the open of the parent folder.
    MeldungOs,
    /// Step 1: any other refusal of `winsys`.
    MeldungSonst,
    /// Step 5 (F8): the working folder is a redirection.
    Ordner,
    /// Step 6a: the enclosure file.
    Einschlussdatei,
    /// Step 6b: the working folder against the project roots, or its folder key.
    Arbeitsordner,
    /// Step 6b: the lock of the data folders.
    Datenordner,
    /// Step 6c: the folder key out of form, no account of the platform service, or the exchange over its control pipe failed
    /// (no pipe, as when the service does not run; busy past the limit; a foreign owner; closed without an answer).
    Steuer,
    /// Step 6d: the platform service refused `projekt_neu` or answered out of form.
    Projekt,
    /// Step 6d: the profile of the container and its SID.
    Profil,
    /// Step 6d: the grants on the working folder and the check of the program folders.
    Freigabe,
    /// Step 6d: the grant on window station and desktop.
    Fenster,
    /// Step 7a: the search process.
    Suche,
    /// Step 7b: the ticket of the run.
    Schein,
    /// Step 7b: the model path of a local route.
    Modellweg,
    /// Step 7b: the exit of a cloud route, also a route of another kind.
    Ausgang,
    /// Step 8: the program, the argv, the search tool or the environment of the harness.
    Harness,
    /// Step 8: the places of the system for the container.
    Plaetze,
    /// Step 8: the home of `opencode` holds an entry.
    Opencode,
    /// Step 8: the folder of the programs of the cache of `opencode` in the folder of the container is neither missing nor an
    /// empty folder.
    OpencodeCache,
    /// Step 8: the program of `opencode` is not the program of the fixed version (its sha256 differs from the fixed sum of the
    /// platform in the code), or it is no regular file of the right owner, or it cannot be read (decision of the orchestrator,
    /// 13.12.2026).
    OpencodeFassung,
    /// Step 8: the copy of the CA for the harness.
    CaKopie,
}

impl Schritt {
    /// The fixed key of the step: ASCII of `[a-z0-9._]`.
    #[must_use]
    pub const fn kennung(self) -> &'static str {
        match self {
            Schritt::MeldungForm => "1.meldung.form",
            Schritt::MeldungElternordnerFremd => "1.meldung.elternordner_fremd",
            Schritt::MeldungElternordnerOffen => "1.meldung.elternordner_offen",
            Schritt::MeldungElternordnerUmgelenkt => "1.meldung.elternordner_umgelenkt",
            Schritt::MeldungElternordnerFehlt => "1.meldung.elternordner_fehlt",
            Schritt::MeldungElternordnerArt => "1.meldung.elternordner_art",
            Schritt::MeldungOs => "1.meldung.os",
            Schritt::MeldungSonst => "1.meldung.sonst",
            Schritt::Ordner => "5.ordner",
            Schritt::Einschlussdatei => "6a.einschlussdatei",
            Schritt::Arbeitsordner => "6b.arbeitsordner",
            Schritt::Datenordner => "6b.datenordner",
            Schritt::Steuer => "6c.steuer",
            Schritt::Projekt => "6d.projekt",
            Schritt::Profil => "6d.profil",
            Schritt::Freigabe => "6d.freigabe",
            Schritt::Fenster => "6d.fenster",
            Schritt::Suche => "7a.suche",
            Schritt::Schein => "7b.schein",
            Schritt::Modellweg => "7b.modellweg",
            Schritt::Ausgang => "7b.ausgang",
            Schritt::Harness => "8.harness",
            Schritt::Plaetze => "8.plaetze",
            Schritt::Opencode => "8.opencode",
            Schritt::OpencodeCache => "8.opencode_cache",
            Schritt::OpencodeFassung => "8.opencode_fassung",
            Schritt::CaKopie => "8.ca_kopie",
        }
    }
}

/// The most characters of the text of a finding ([`Fehler::mit_befund`]).
pub const BEFUND_MAX: usize = 240;

/// A fault without a finding and its finding; the fields are private to this module, so only [`Fehler::mit_befund`] makes one.
#[derive(Debug, Clone)]
pub struct Befunden {
    fehler: Fehler,
    befund: String,
}

/// A fault without a cause and its cause; the fields are private to this module, so only [`Fehler::mit_ursache`] makes one.
#[derive(Debug, Clone)]
pub struct Verursacht {
    fehler: Fehler,
    ursache: Ursache,
}

/// The cause of a fault: the step and the error number of the system (Win32 or Winsock), if one is known.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Ursache {
    /// The step.
    pub schritt: Schritt,
    /// The error number of the system.
    pub os: Option<u32>,
    /// The place within the step, a fixed word of `[a-z_]` ([`Fehler::an_stelle`]).
    pub stelle: Option<&'static str>,
    /// The exit code of the helper that ended at the place before its ready line ([`Fehler::an_stelle_mit_rc`]), as the
    /// unsigned number of Windows. It goes only with a place.
    pub rc: Option<u32>,
}

impl Ursache {
    /// The annex of the line: ` (schritt=<kennung>)`, ` (schritt=<kennung>, os=<nummer>)`,
    /// ` (schritt=<kennung>, stelle=<wort>)` or ` (schritt=<kennung>, stelle=<wort>, rc=<exitcode>)`. The key `rc` is the one
    /// of the exit code of a helper in this file ([`Fehler::PaketEntpacken`]); `code` would be the `lauf.*` code of the line.
    #[must_use]
    pub fn text(self) -> String {
        match (self.os, self.stelle, self.rc) {
            (Some(n), _, _) => format!(" (schritt={}, os={n})", self.schritt.kennung()),
            (None, Some(s), Some(rc)) => {
                format!(" (schritt={}, stelle={s}, rc={rc})", self.schritt.kennung())
            }
            (None, Some(s), None) => format!(" (schritt={}, stelle={s})", self.schritt.kennung()),
            (None, None, _) => format!(" (schritt={})", self.schritt.kennung()),
        }
    }
}

/// The second line of `lauf.eltern_ohne_eintrag` ([`Fehler::ElternOhneEintrag`]): the administrator runs the step that writes
/// the entry of the capability on the parents of the project roots again. Fixed text, no path.
pub const ELTERN_HINWEIS: &str = "lauf.eltern_hinweis: Admin: wb laufordner anlegen erneut";

#[cfg(test)]
mod tests_eltern;

#[cfg(all(test, feature = "voll"))]
mod tests {
    use super::{Fehler, PersonGrund};

    /// Addendum of 18.12.2026 (contract 8, part E, stages 2a and 2b): a setting the firm refused ends the start with
    /// `lauf.firmenweg_vorgabe` and exit 78; the counter-check keeps the CA on its own code.
    #[test]
    fn a_refused_setting_of_a_company_path_has_its_own_first_line() {
        use crate::firmenweg::Diagnose;
        let t = Fehler::Firmenweg(Diagnose::TelemetrieOffen);
        assert_eq!(
            t.zeile(),
            "lauf.firmenweg_vorgabe: Vorgabe des Firmenwegs nicht zulaessig\nlauf.firmenweg: fw.telemetrie_offen: Telemetrie-Ziel in der Route, Admin streicht es\n"
        );
        assert_eq!(t.exitcode(), 78);
        let a = Fehler::Firmenweg(Diagnose::ZielAdresse);
        assert_eq!((a.code(), a.exitcode()), ("lauf.firmenweg_vorgabe", 78));
        let c = Fehler::Firmenweg(Diagnose::CaOffen);
        assert_eq!(c.code(), "lauf.ca_nicht_zugelassen");
    }

    #[test]
    #[allow(clippy::too_many_lines)]
    fn every_line_is_short_ascii_with_the_code_and_the_reason() {
        let alle = [
            Fehler::TlsUmgebung,
            Fehler::Aufruf,
            Fehler::DateiUnlesbar,
            Fehler::DateiModus,
            Fehler::KonfigFehlt,
            Fehler::KonfigKaputt,
            Fehler::OrtFremd,
            Fehler::EinstUnlesbar,
            Fehler::Einst(einstellungen::Fehler::ZuGross),
            Fehler::Start(start::Fehler::ZuGross),
            Fehler::ZielFehlt,
            Fehler::OrdnerFehlt,
            Fehler::MarkerOrdner,
            Fehler::OrdnerMarkeKaputt,
            Fehler::OrdnerMarkeKennung,
            Fehler::OrdnerAndererKunde,
            Fehler::OrdnerHoeherMarkiert,
            Fehler::StartordnerBelegt,
            Fehler::SitzungBelegt,
            Fehler::EinschlussFehlt,
            Fehler::ProgrammordnerGesperrt,
            Fehler::SucheFehlt,
            Fehler::SucheNichtBereit,
            Fehler::Zielliste,
            Fehler::ModellwegFehlt,
            Fehler::ModellwegNichtBereit,
            Fehler::HalterFehlt,
            Fehler::HarnessFehlt,
            Fehler::MeldungFehlt,
            Fehler::Intern,
            Fehler::FortsetzungUnmoeglich,
            Fehler::FortsetzungFehlt,
            Fehler::FortsetzungKaputt,
            Fehler::FortsetzungFremd,
            Fehler::Protokoll,
        ];
        let soll: [(u8, &str); 35] = [
            (78, "lauf.tls_umgebung: TLS-Umgebung gesetzt\n"),
            (64, "lauf.aufruf: genau ein Pfad erwartet\n"),
            (66, "lauf.datei_unlesbar: Startdatei nicht lesbar\n"),
            (
                66,
                "lauf.datei_modus: Startdatei nicht eigen, nicht 0600 oder keine Datei\n",
            ),
            (78, "lauf.konfig_fehlt: Konfigurationsdatei fehlt\n"),
            (
                78,
                "lauf.konfig_kaputt: Konfigurationsdatei nicht lesbar oder ungueltig\n",
            ),
            (
                78,
                "lauf.ort_fremd: Ort der Konfiguration unbekannt oder nicht auf dem Laufwerk von Windows\n",
            ),
            (78, "lauf.einst_unlesbar: Einstellungsdatei nicht lesbar\n"),
            (78, "einst.zu_gross: Einstellungsdatei zu gross\n"),
            (65, "start.zu_gross: Start zu gross\n"),
            (78, "lauf.ziel_fehlt: Route ohne Ziel\n"),
            (
                65,
                "lauf.ordner_fehlt: Arbeitsordner fehlt oder ist kein Ordner\n",
            ),
            (
                73,
                "lauf.marker_ordner: Zaehlordner fehlt, ist fremd, nicht 0700 oder ein Verweis\n",
            ),
            (
                78,
                "lauf.ordner_marke_kaputt: Ordnermarke unlesbar oder beschaedigt\n",
            ),
            (
                78,
                "lauf.ordner_marke_kennung: Ordnermarke mit ungueltiger oder doppelter Kennung\n",
            ),
            (
                77,
                "lauf.ordner_anderer_kunde: Ordner gehoert einem anderen Kunden\n",
            ),
            (
                77,
                "lauf.ordner_hoeher_markiert: Ordner hoeher markiert als die Route\n",
            ),
            (
                73,
                "lauf.startordner_belegt: Startordner enthaelt Dateien einer fruehen Sitzung\n",
            ),
            (73, "lauf.sitzung_belegt: Sitzung wurde schon gestartet\n"),
            (69, "lauf.einschluss_fehlt: Einschluss nicht verfuegbar\n"),
            (
                69,
                "lauf.programmordner_gesperrt: Programmordner fuer den Einschluss nicht freigegeben\n",
            ),
            (69, "lauf.suche_fehlt: Suche nicht startbar\n"),
            (69, "lauf.suche_nicht_bereit: Suche nicht bereit\n"),
            (73, "lauf.zielliste: Zielliste nicht schreibbar\n"),
            (69, "lauf.modellweg_fehlt: Modellweg nicht startbar\n"),
            (69, "lauf.modellweg_nicht_bereit: Modellweg nicht bereit\n"),
            (69, "lauf.halter_fehlt: Halter nicht erreichbar\n"),
            (69, "lauf.harness_fehlt: Harness nicht startbar\n"),
            (
                69,
                "lauf.meldung_fehlt: Meldung an den Dienst nicht moeglich\n",
            ),
            (70, "lauf.intern: interner Fehler\n"),
            (
                69,
                "lauf.fortsetzung_unmoeglich: Gespraech nicht fortsetzbar\n",
            ),
            (
                66,
                "lauf.fortsetzung_fehlt: Gespraech der Vorgaengersitzung fehlt\n",
            ),
            (
                65,
                "lauf.fortsetzung_kaputt: Gespraech der Vorgaengersitzung unbrauchbar\n",
            ),
            (
                65,
                "lauf.fortsetzung_fremd: Gespraech gehoert zu anderem Harness, Ordner, Route oder Kunde\n",
            ),
            (73, "lauf.protokoll: Protokollzeile nicht schreibbar\n"),
        ];
        for (f, (exit, zeile)) in alle.iter().zip(soll) {
            assert_eq!((f.exitcode(), f.zeile().as_str()), (exit, zeile));
            assert!(f.zeile().is_ascii() && f.zeile().len() <= 200);
            assert_eq!(f.teil_zeile(), None);
        }
    }

    #[test]
    #[allow(clippy::too_many_lines)]
    fn the_codes_of_the_git_folder_end_the_start_with_69_and_name_the_set_up() {
        use std::path::PathBuf;
        assert_eq!(
            (Fehler::GitUmgebung.exitcode(), Fehler::GitUmgebung.zeile()),
            (
                69,
                "lauf.git_umgebung: Git-Variable in der Umgebung gesetzt\n".to_owned()
            )
        );
        assert_eq!(
            (
                Fehler::HookpfadFehlt.exitcode(),
                Fehler::HookpfadFehlt.zeile()
            ),
            (
                69,
                "lauf.hookpfad_fehlt: Hookpfad der Sitzung nicht einrichtbar\n".to_owned()
            )
        );
        assert_eq!(
            (
                Fehler::AusfuhrtorWindows.exitcode(),
                Fehler::AusfuhrtorWindows.zeile()
            ),
            (
                69,
                "lauf.ausfuhrtor_windows: Ausfuhrtor unter Windows noch nicht gebaut\n".to_owned()
            )
        );
        assert_eq!(
            (
                Fehler::GitAnkerFehlt.exitcode(),
                Fehler::GitAnkerFehlt.zeile()
            ),
            (
                69,
                "lauf.git_anker_fehlt: Anker des Agenten fehlt oder ist bewegt\n".to_owned()
            )
        );
        assert_eq!(
            (
                Fehler::GitNameBelegt.exitcode(),
                Fehler::GitNameBelegt.zeile()
            ),
            (
                69,
                "lauf.git_name_belegt: Name des Agenten im Repo der Person schon vergeben\n"
                    .to_owned()
            )
        );
        assert_eq!(Fehler::GitNameBelegt.teil_zeile(), None);
        let person = |grund, repo: &str, h: &str| Fehler::GitPerson {
            grund,
            repo: PathBuf::from(repo),
            hookordner: PathBuf::from(h),
        };
        let mensch = person(
            PersonGrund::HookpfadFehlt,
            "/srv/mensch\nzwei",
            "/opt/werkbank/hooks",
        );
        assert_eq!(
            (mensch.exitcode(), mensch.zeile()),
            (
                69,
                "lauf.mensch_hookpfad_fehlt: Repo der Person ohne Hookpfad\nlauf.git_hookpfad grund=fehlt\n\
                 lauf.git_einrichtung: wb-export-tor einrichtung-umstellen --hookordner /opt/werkbank/hooks --repo \
                 '/srv/mensch?zwei' --hookpfad-setzen\n"
                    .to_owned()
            )
        );
        // a space and a quote in the paths: each path stays one word of the shell, the line runs as it stands
        let leer = person(
            PersonGrund::ZustimmungFremd,
            "/srv/Mein Repo/it's",
            "/opt/wb hooks",
        );
        assert_eq!(
            leer.teil_zeile(),
            Some(
                "lauf.git_zustimmung grund=fremd\nlauf.git_einrichtung: wb-export-tor einrichtung-umstellen \
                 --hookordner '/opt/wb hooks' --repo '/srv/Mein Repo/it'\\''s' --hookpfad-setzen"
                    .to_owned()
            )
        );
        assert_ne!(
            mensch,
            person(
                PersonGrund::HookpfadFalsch,
                "/srv/mensch\nzwei",
                "/opt/werkbank/hooks"
            )
        );
        assert_ne!(
            mensch,
            person(PersonGrund::HookpfadFehlt, "/srv/x", "/opt/werkbank/hooks")
        );
        assert_ne!(
            mensch,
            person(PersonGrund::HookpfadFehlt, "/srv/mensch\nzwei", "/x")
        );
        assert_eq!(
            mensch,
            person(
                PersonGrund::HookpfadFehlt,
                "/srv/mensch\nzwei",
                "/opt/werkbank/hooks"
            )
        );
        // a plain path stays as it is, also with `_` (the temporary folders of macOS)
        assert_eq!(
            person(PersonGrund::HookpfadFehlt, "/srv/r", "/var/folders/a_b/T/hooks-1").teil_zeile(),
            Some(
                "lauf.git_hookpfad grund=fehlt\nlauf.git_einrichtung: wb-export-tor einrichtung-umstellen --hookordner \
                 /var/folders/a_b/T/hooks-1 --repo /srv/r --hookpfad-setzen"
                    .to_owned()
            )
        );
    }

    /// Every reason of a check at the repository of the person: 69, the code with its text, the line in the fixed form, and what
    /// follows it (`U`: the command of the set-up).
    #[test]
    #[allow(clippy::too_many_lines)]
    fn every_reason_at_the_repository_of_the_person_has_its_own_line() {
        use PersonGrund as P;
        let aufbau = "lauf.git_aufbau: Repo des Agenten nicht einrichtbar";
        let hook = "lauf.hookpfad_fehlt: Hookpfad der Sitzung nicht einrichtbar";
        let mensch = "lauf.mensch_hookpfad_fehlt: Repo der Person ohne Hookpfad";
        let zustimmung = "lauf.git_zustimmung_fehlt: Zustimmung zu refs/agenten fehlt";
        let untermodul = "lauf.git_untermodul: Repo mit Untermodulen";
        let ende = "lauf.git_zeilenende: Einstellung zum Zeilenende unbekannt";
        let kein_untermodul = "Repos mit Untermodulen sind nicht moeglich";
        for (grund, erste, zweite, dritte) in [
            (P::ConfigDatei, aufbau, "git_aufbau grund=config_datei", ""),
            (
                P::ConfigRechte,
                aufbau,
                "git_aufbau grund=config_rechte",
                "U",
            ),
            (
                P::Geteilt,
                aufbau,
                "git_aufbau grund=geteilt",
                "core.sharedRepository gibt einer Gruppe Schreibrechte",
            ),
            (P::Objekte, aufbau, "git_aufbau grund=objekte", ""),
            (
                P::Alternates,
                aufbau,
                "git_aufbau grund=alternates",
                "Repos mit eigenen objects/info/alternates sind nicht moeglich",
            ),
            (P::Grundzweig, aufbau, "git_aufbau grund=grundzweig", ""),
            (P::Angaben, aufbau, "git_aufbau grund=angaben", ""),
            (P::Ort, aufbau, "git_aufbau grund=ort", ""),
            (P::Eintrag, aufbau, "git_aufbau grund=eintrag", ""),
            (P::Belegt, aufbau, "git_aufbau grund=belegt", ""),
            (P::Teilweise, aufbau, "git_aufbau grund=teilweise", ""),
            (P::Anker, aufbau, "git_aufbau grund=anker", ""),
            (P::Klon, aufbau, "git_aufbau grund=klon", ""),
            (P::Bewegt, aufbau, "git_aufbau grund=bewegt", ""),
            (P::GitProgramm, aufbau, "git_aufbau grund=git_programm", ""),
            (P::LeereKonfig, aufbau, "git_aufbau grund=leere_konfig", ""),
            (
                P::Include,
                hook,
                "git_hookpfad grund=include",
                "include und includeIf aus der config des Repos entfernen",
            ),
            (
                P::Einrichtung,
                hook,
                "git_hookpfad grund=einrichtung_pruefen",
                "U",
            ),
            (
                P::TorHookFehlt,
                hook,
                "git_hookpfad grund=tor_hook_fehlt",
                "",
            ),
            (
                P::TorSchreibbar,
                hook,
                "git_hookpfad grund=tor_hookordner_schreibbar",
                "",
            ),
            (
                P::TorEndung,
                hook,
                "git_hookpfad grund=tor_hook_ohne_endung",
                "",
            ),
            (
                P::TorHookpfad,
                hook,
                "git_hookpfad grund=tor_hookpfad_falsch",
                "U",
            ),
            (P::HookpfadFehlt, mensch, "git_hookpfad grund=fehlt", "U"),
            (P::HookpfadFalsch, mensch, "git_hookpfad grund=falsch", "U"),
            (
                P::HookpfadWorktree,
                mensch,
                "git_hookpfad grund=config_worktree",
                "core.hooksPath aus config.worktree entfernen",
            ),
            (
                P::ZustimmungFehlt,
                zustimmung,
                "git_zustimmung grund=fehlt",
                "U",
            ),
            (
                P::ZustimmungFremd,
                zustimmung,
                "git_zustimmung grund=fremd",
                "U",
            ),
            (
                P::Gitlink,
                untermodul,
                "git_untermodul grund=gitlink",
                kein_untermodul,
            ),
            (
                P::Gitmodules,
                untermodul,
                "git_untermodul grund=gitmodules",
                kein_untermodul,
            ),
            (
                P::ZeilenendeUnlesbar,
                ende,
                "git_zeilenende grund=unlesbar",
                "",
            ),
            (P::Autocrlf, ende, "git_zeilenende grund=autocrlf", ""),
            (P::Eol, ende, "git_zeilenende grund=eol", ""),
            (P::Safecrlf, ende, "git_zeilenende grund=safecrlf", ""),
        ] {
            let f = Fehler::GitPerson {
                grund,
                repo: "/srv/repo".into(),
                hookordner: "/opt/hooks".into(),
            };
            let dritte = match dritte {
                "" => String::new(),
                "U" => [
                    "lauf.git_einrichtung: wb-export-tor einrichtung-umstellen --hookordner /opt/hooks ",
                    "--repo /srv/repo --hookpfad-setzen\n",
                ]
                .concat(),
                s => format!("lauf.git_hinweis: {s}\n"),
            };
            assert_eq!(
                (f.exitcode(), f.zeile()),
                (69, format!("{erste}\nlauf.{zweite}\n{dritte}")),
                "{grund:?}"
            );
        }
    }

    #[test]
    fn the_codes_of_the_default_of_the_firm_end_the_start_with_78() {
        let alle = [
            Fehler::VorgabeFehlt,
            Fehler::VorgabeUnsicher,
            Fehler::VorgabeKaputt,
            Fehler::VorgabeErweitert,
            Fehler::VorgabeRouteFremd,
            Fehler::VorgabeRouteAbweichend,
            Fehler::VorgabeSchalter,
            Fehler::VorgabeAdminErweitert,
        ];
        let soll: [&str; 8] = [
            "lauf.vorgabe_fehlt: Vorgabe der Firma fehlt\n",
            "lauf.vorgabe_unsicher: Vorgabe der Firma nicht sicher abgelegt (Besitzer oder Rechte stimmen nicht)\n",
            "lauf.vorgabe_kaputt: Vorgabe der Firma ungueltig\n",
            "lauf.vorgabe_erweitert: Netzziel nicht in der Vorgabe der Firma\n",
            "lauf.vorgabe_route_fremd: Route nicht in der Vorgabe der Firma\n",
            "lauf.vorgabe_route_abweichend: Route weicht von der Vorgabe der Firma ab\n",
            "lauf.vorgabe_schalter: Schalter eingeschraenktes_token weicht von der Vorgabe der Firma ab\n",
            "lauf.vorgabe_admin_erweitert: Wert der Admins weiter als die Vorgabe der Firma\n",
        ];
        for (f, zeile) in alle.iter().zip(soll) {
            assert_eq!((f.exitcode(), f.zeile().as_str()), (78, zeile));
            assert!(f.zeile().is_ascii() && f.zeile().len() <= 200);
            assert_eq!(f.teil_zeile(), None);
        }
    }

    #[test]
    fn the_codes_of_step_4b_of_a_worker_end_with_69_and_name_neither_model_nor_effort() {
        let soll: [(Fehler, &str); 3] = [
            (
                Fehler::ModellwahlNichtGeprueft,
                "lauf.modellwahl_nicht_geprueft: Modellliste nicht geprueft\n",
            ),
            (
                Fehler::ModellNichtWaehlbar,
                "lauf.modell_nicht_waehlbar: Modell nicht waehlbar\n",
            ),
            (
                Fehler::EffortNichtWaehlbar,
                "lauf.effort_nicht_waehlbar: Effort fuer dieses Modell nicht waehlbar\n",
            ),
        ];
        for (f, zeile) in soll {
            assert_eq!((f.exitcode(), f.zeile().as_str()), (69, zeile));
            assert!(f.zeile().is_ascii() && f.zeile().len() <= 200);
            assert_eq!(f.teil_zeile(), None);
        }
    }

    #[test]
    fn the_lock_of_auto_ends_with_69_and_names_no_model() {
        let f = Fehler::ModellAuto;
        assert_eq!(
            (f.exitcode(), f.zeile().as_str()),
            (
                69,
                "lauf.modell_auto: Modell mit auto im Namen gesperrt
"
            )
        );
        assert!(f.zeile().is_ascii() && f.zeile().len() <= 200);
        assert_eq!(f.teil_zeile(), None);
    }

    /// Two refusals of a harness are the same only with the same word.
    #[test]
    fn two_words_of_an_unmeasured_package_form_are_not_equal() {
        let f = Fehler::HarnessFormUngemessen;
        assert_eq!(f("pnpm"), f("pnpm"));
        assert_ne!(f("pnpm"), f("git-ort"));
        assert_ne!(f("pnpm"), Fehler::PaketCache("pnpm"));
    }

    /// Z-W1: the reason names the form, never the path of the program.
    #[test]
    fn an_unmeasured_package_form_ends_with_69_and_names_only_the_form() {
        for wort in [
            "pnpm",
            "shim",
            "hochgezogen",
            "paket",
            "npm-pfad",
            "unlesbar",
            "git-ort",
        ] {
            let f = Fehler::HarnessFormUngemessen(wort);
            assert_eq!(
                (f.exitcode(), f.zeile()),
                (
                    69,
                    format!(
                        "lauf.harness_form_ungemessen: Paketform des Harness nicht gemessen\nlauf.harness_form: {wort}\n"
                    )
                )
            );
            assert!(f.zeile().is_ascii() && f.zeile().len() <= 200);
        }
    }

    #[test]
    fn the_codes_of_step_6a_carry_a_fixed_second_line() {
        let soll: [(Fehler, u8, &str); 5] = [
            (
                Fehler::PaketForm,
                78,
                "lauf.paket_form: Paket des Harness unbekannt oder nicht lesbar\n",
            ),
            (
                Fehler::PaketCache("verweis"),
                73,
                "lauf.paket_cache: Paketordner des Harness unbrauchbar\nlauf.paket_teil: - verweis\n",
            ),
            (
                Fehler::PaketCache("fremd"),
                73,
                "lauf.paket_cache: Paketordner des Harness unbrauchbar\nlauf.paket_teil: - fremd\n",
            ),
            (
                Fehler::PaketEntpacken {
                    rc: Some(1),
                    wort: "kein-platz",
                },
                69,
                "lauf.paket_entpacken: Paket des Harness nicht entpackt\nlauf.paket_teil: 1 kein-platz\n",
            ),
            (
                Fehler::PaketEntpacken {
                    rc: None,
                    wort: "frist",
                },
                69,
                "lauf.paket_entpacken: Paket des Harness nicht entpackt\nlauf.paket_teil: - frist\n",
            ),
        ];
        for (f, exit, zeile) in soll {
            assert_eq!((f.exitcode(), f.zeile().as_str()), (exit, zeile));
            assert!(f.zeile().is_ascii());
        }
    }

    /// The cause follows the unchanged text of the line: every step with its fixed key, and 6d with the error number of the
    /// system (decision of the orchestrator, 11.12.2026). Every key is short ASCII of `[a-z0-9._]`.
    #[test]
    fn the_cause_follows_the_unchanged_line_with_its_step_and_number() {
        use super::Schritt;
        let alle = [
            (Schritt::MeldungForm, "1.meldung.form"),
            (
                Schritt::MeldungElternordnerFremd,
                "1.meldung.elternordner_fremd",
            ),
            (
                Schritt::MeldungElternordnerOffen,
                "1.meldung.elternordner_offen",
            ),
            (
                Schritt::MeldungElternordnerUmgelenkt,
                "1.meldung.elternordner_umgelenkt",
            ),
            (
                Schritt::MeldungElternordnerFehlt,
                "1.meldung.elternordner_fehlt",
            ),
            (
                Schritt::MeldungElternordnerArt,
                "1.meldung.elternordner_art",
            ),
            (Schritt::MeldungOs, "1.meldung.os"),
            (Schritt::MeldungSonst, "1.meldung.sonst"),
            (Schritt::Ordner, "5.ordner"),
            (Schritt::Einschlussdatei, "6a.einschlussdatei"),
            (Schritt::Arbeitsordner, "6b.arbeitsordner"),
            (Schritt::Datenordner, "6b.datenordner"),
            (Schritt::Steuer, "6c.steuer"),
            (Schritt::Projekt, "6d.projekt"),
            (Schritt::Profil, "6d.profil"),
            (Schritt::Freigabe, "6d.freigabe"),
            (Schritt::Fenster, "6d.fenster"),
            (Schritt::Suche, "7a.suche"),
            (Schritt::Schein, "7b.schein"),
            (Schritt::Modellweg, "7b.modellweg"),
            (Schritt::Ausgang, "7b.ausgang"),
            (Schritt::Harness, "8.harness"),
            (Schritt::Plaetze, "8.plaetze"),
            (Schritt::Opencode, "8.opencode"),
            (Schritt::OpencodeCache, "8.opencode_cache"),
            (Schritt::OpencodeFassung, "8.opencode_fassung"),
            (Schritt::CaKopie, "8.ca_kopie"),
        ];
        for (schritt, kennung) in alle {
            assert_eq!(schritt.kennung(), kennung);
            assert!(
                kennung.bytes().all(|b| b.is_ascii_lowercase()
                    || b.is_ascii_digit()
                    || b == b'.'
                    || b == b'_'),
                "{kennung}"
            );
            let f = Fehler::EinschlussFehlt.im_schritt(schritt);
            assert_eq!(
                (f.exitcode(), f.zeile()),
                (
                    69,
                    format!(
                        "lauf.einschluss_fehlt: Einschluss nicht verfuegbar (schritt={kennung})\n"
                    )
                )
            );
        }
    }

    /// The annex of the line: the place of step 7b after the key of the step, never with an error number, and a cause that
    /// stands already stays; 6d with the error number of the system; the longest line stays short ASCII; the second line of
    /// step 6a stays after the first.
    #[test]
    fn the_annex_keeps_its_place_number_and_second_line() {
        use super::Schritt;
        // the place of step 7b: after the key of the step, never with an error number; a cause that stands already stays
        let f = Fehler::EinschlussFehlt.an_stelle(Schritt::Ausgang, "bereit");
        assert_eq!(
            f.zeile(),
            "lauf.einschluss_fehlt: Einschluss nicht verfuegbar (schritt=7b.ausgang, stelle=bereit)\n"
        );
        assert_eq!(
            f.clone().an_stelle(Schritt::Ausgang, "ca").zeile(),
            f.zeile()
        );
        assert_eq!(f.clone().im_schritt(Schritt::Harness).zeile(), f.zeile());
        // the exit code of a helper that ended before its ready line follows the place; the code and the text stay
        let g = Fehler::EinschlussFehlt.an_stelle_mit_rc(Schritt::Ausgang, "bereit", Some(75));
        assert_eq!(
            g.zeile(),
            "lauf.einschluss_fehlt: Einschluss nicht verfuegbar (schritt=7b.ausgang, stelle=bereit, rc=75)\n"
        );
        assert_eq!((g.exitcode(), g.code()), (69, f.code()));
        assert_eq!(g, Fehler::EinschlussFehlt);
        assert_eq!(
            Fehler::EinschlussFehlt
                .an_stelle_mit_rc(Schritt::Ausgang, "bereit", None)
                .zeile(),
            f.zeile()
        );
        assert_eq!(
            f.clone()
                .an_stelle_mit_rc(Schritt::Ausgang, "bereit", Some(1))
                .zeile(),
            f.zeile()
        );
        let lang =
            Fehler::EinschlussFehlt.an_stelle_mit_rc(Schritt::Ausgang, "bereit", Some(u32::MAX));
        assert!(
            lang.zeile().is_ascii() && lang.zeile().len() <= 200,
            "{}",
            lang.zeile()
        );
        assert_eq!(
            Fehler::EinschlussFehlt
                .im_schritt(Schritt::Suche)
                .an_stelle(Schritt::Ausgang, "ca")
                .zeile(),
            "lauf.einschluss_fehlt: Einschluss nicht verfuegbar (schritt=7a.suche)\n"
        );
        let f = Fehler::EinschlussFehlt.mit_ursache(Schritt::Freigabe, Some(5));
        assert_eq!(
            f.zeile(),
            "lauf.einschluss_fehlt: Einschluss nicht verfuegbar (schritt=6d.freigabe, os=5)\n"
        );
        // the longest line stays short ASCII
        let f =
            Fehler::ProgrammordnerGesperrt.mit_ursache(Schritt::Einschlussdatei, Some(u32::MAX));
        assert!(
            f.zeile().is_ascii() && f.zeile().len() <= 200,
            "{}",
            f.zeile()
        );
        // the second line of step 6a stays after the first
        let f = Fehler::PaketEntpacken {
            rc: Some(1),
            wort: "kein-platz",
        }
        .im_schritt(Schritt::Harness);
        assert_eq!(
            f.zeile(),
            "lauf.paket_entpacken: Paket des Harness nicht entpackt (schritt=8.harness)\nlauf.paket_teil: 1 kein-platz\n"
        );
    }

    /// A fault with its cause has the code, reason and exit code of the fault, equals it, and keeps its first cause.
    #[test]
    fn a_fault_with_its_cause_is_the_fault_with_an_annex() {
        use super::{Schritt, Ursache};
        let f = Fehler::SucheFehlt.mit_ursache(Schritt::Suche, Some(2));
        assert_eq!(
            (f.code(), f.grund(), f.exitcode()),
            ("lauf.suche_fehlt", "Suche nicht startbar", 69)
        );
        assert_eq!(f, Fehler::SucheFehlt);
        assert_eq!(Fehler::SucheFehlt, f);
        assert_eq!(f.kern(), &Fehler::SucheFehlt);
        assert!(matches!(f.kern(), Fehler::SucheFehlt));
        assert_eq!(
            f.ursache(),
            Some(Ursache {
                schritt: Schritt::Suche,
                os: Some(2),
                stelle: None,
                rc: None
            })
        );
        assert_eq!(Fehler::SucheFehlt.ursache(), None);
        // the first cause stays: it is the nearest to the system
        let g = f.clone().im_schritt(Schritt::Harness);
        assert_eq!(g.ursache(), f.ursache());
        assert!(matches!(g.kern(), Fehler::SucheFehlt));
        // a cause never nests: a second cause on a fault with one changes neither the inner fault nor the line
        let h = g.clone().mit_ursache(Schritt::Fenster, Some(9));
        assert!(!matches!(h.kern(), Fehler::MitUrsache(_)));
        assert_eq!(h.zeile(), f.zeile());
        assert_eq!(
            h.zeile(),
            "lauf.suche_fehlt: Suche nicht startbar (schritt=7a.suche, os=2)\n"
        );
        // equality still tells the faults apart, also by their content
        let paare = [
            (
                Fehler::SucheFehlt.im_schritt(Schritt::Suche),
                Fehler::SucheNichtBereit,
            ),
            (
                Fehler::EinschlussFehlt.im_schritt(Schritt::Freigabe),
                Fehler::ProgrammordnerGesperrt,
            ),
            (Fehler::PaketCache("fremd"), Fehler::PaketCache("verweis")),
            (
                Fehler::PaketEntpacken {
                    rc: Some(1),
                    wort: "rc",
                },
                Fehler::PaketEntpacken {
                    rc: Some(2),
                    wort: "rc",
                },
            ),
            (
                Fehler::PaketEntpacken {
                    rc: None,
                    wort: "rc",
                },
                Fehler::PaketEntpacken {
                    rc: None,
                    wort: "frist",
                },
            ),
            (
                Fehler::Einst(einstellungen::Fehler::ZuGross),
                Fehler::Start(start::Fehler::ZuGross),
            ),
            (
                Fehler::Einst(einstellungen::Fehler::ZuGross),
                Fehler::Einst(einstellungen::Fehler::JsonUngueltig),
            ),
            (
                Fehler::Start(start::Fehler::ZuGross),
                Fehler::Start(start::Fehler::JsonUngueltig),
            ),
        ];
        for (a, b) in paare {
            assert_ne!(a, b);
            assert_ne!(b, a);
            assert_eq!(a, a.clone());
        }
        assert_eq!(
            Fehler::PaketEntpacken {
                rc: Some(1),
                wort: "rc"
            }
            .im_schritt(Schritt::Harness),
            Fehler::PaketEntpacken {
                rc: Some(1),
                wort: "rc"
            }
        );
        assert_eq!(Fehler::PaketCache("fremd"), Fehler::PaketCache("fremd"));
        assert_eq!(
            Fehler::Einst(einstellungen::Fehler::ZuGross),
            Fehler::Einst(einstellungen::Fehler::ZuGross)
        );
        assert_eq!(
            Fehler::Start(start::Fehler::ZuGross),
            Fehler::Start(start::Fehler::ZuGross)
        );
    }

    /// A fault with a finding is the fault with one more line; the finding is cut, on one line and printable ASCII, and it
    /// goes with a cause in either order.
    #[test]
    fn a_fault_with_a_finding_is_the_fault_with_one_more_line() {
        use super::{PersonGrund, Schritt};
        let person = || Fehler::GitPerson {
            grund: PersonGrund::Einrichtung,
            repo: "/r".into(),
            hookordner: "/h".into(),
        };
        let f = person().mit_befund(" rc=3: a\n\n b\t\u{e4} ");
        assert_eq!(f, person());
        assert_eq!(f.kern(), &person());
        assert_eq!((f.code(), f.exitcode()), ("lauf.hookpfad_fehlt", 69));
        assert_eq!(f.befund(), Some("rc=3: a | b??"));
        assert_eq!(
            f.zeile(),
            format!(
                "{}\nlauf.git_befund: rc=3: a | b??\n",
                person().zeile().trim_end()
            )
        );
        // the first finding stays; a cause before or after it adds its annex and no second line
        assert_eq!(f.clone().mit_befund("zwei").befund(), f.befund());
        let g = f.clone().im_schritt(Schritt::Harness);
        let h = person()
            .im_schritt(Schritt::Harness)
            .mit_befund("rc=3: a | b??");
        for x in [&g, &h] {
            assert_eq!(x.befund(), f.befund());
            assert_eq!(x.kern(), &person());
            assert!(x.zeile().contains("(schritt=8.harness)"), "{}", x.zeile());
            assert_eq!(x.zeile().matches("lauf.git_befund: ").count(), 1);
        }
        // a long text ends in dots after the most characters
        let lang = person().mit_befund(&"y".repeat(1000));
        assert_eq!(lang.befund().map(str::len), Some(super::BEFUND_MAX + 3));
        assert!(lang.befund().is_some_and(|b| b.ends_with("yyy...")));
    }
}
