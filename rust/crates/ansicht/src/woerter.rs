//! The words the browser view and the app window share (`rust/spec/VERTRAEGE.md` OF1: one wording in both views). Where today's app
//! has a word, it holds (its tables `the previous implementation` and `the previous implementation`, key named at the
//! constant); else the word of the browser view.
//!
//! Only constants: no `use`, no function, no dependency. The app window reads them through its existing dependency on this
//! crate (`ansicht::woerter`). The modules [`seite`], [`gruppe`], [`aussehen`] and [`werte`] hold the words of the settings
//! in the shape of the list of the app window.

// ---- programs and models ----

/// The program a session runs with: label of the field in the window "Sitzungen" (today `gruppe.harness`, `wahl.harness`).
pub const PROGRAMM: &str = "Programm";
/// The settings page of programs and models (today `seite.harnesses.titel`).
pub const PROGRAMME_UND_MODELLE: &str = "Programme und Modelle";
/// The first choice of the field "Denkstufe": no level of its own, the program decides.
pub const VORGABE_DES_PROGRAMMS: &str = "Vorgabe des Programms";
/// The model of a session (today `gruppe.modell`).
pub const MODELL: &str = "Modell";
/// The one entry of the field `Modell` when nothing is waehlbar for the route (SE6.4, Nachtrag 29.11.2026).
pub const KEIN_MODELL: &str = "kein Modell";
/// The text of the error field when submitting without a waehlbar model; no start goes out (SE6.4, Nachtrag 29.11.2026).
pub const KEIN_MODELL_WAEHLBAR: &str = "Für diese Route ist gerade kein Modell wählbar";
/// The text of the error field when the system gives no randomness for the start identifier; no start goes out (SE6 point 6.4,
/// contract `seite`, Nachtrag 29.11.2026 "Die Start-Kennung ist Pflicht"). The browser view and the app window use it.
pub const KEIN_ZUFALL: &str = "Kein Zufall für die Start-Kennung";
/// The code of the error field beside [`KEIN_ZUFALL`].
pub const KEIN_ZUFALL_CODE: &str = "start_kennung.kein_zufall";
/// The heading of the error field when the service answered: a rejection (answer 422 of `/starten`, frame 0x07), and a picture
/// of the stream that cannot be read (B71). The announcement of a rejection is `Abgelehnt: <text>` (contract `seite`, SE3 point 3).
pub const ABGELEHNT: &str = "Abgelehnt";
/// The heading of the error field when the view itself refused a start and nothing went to the service, today submitting
/// without a waehlbar model; the announcement is `Nicht gestartet: <reason>` (B71, contract `seite`, Nachtrag 29.11.2026).
pub const NICHT_GESTARTET: &str = "Nicht gestartet";
/// The heading of the error field when nobody refused and no answer says whether a start arrived: no connection at the start
/// (`netz`), another status of `/starten` (`http_<n>`) and frame 0x08; the text is [`OB_DER_START_ANKAM`], the announcement
/// `Keine Antwort: <text>` (B71, contract `seite`, Nachtrag 29.11.2026 "Keine Antwort").
pub const KEINE_ANTWORT: &str = "Keine Antwort";
/// The text of the error field under [`KEINE_ANTWORT`]: the list of the sessions is where the person sees whether the start arrived.
pub const OB_DER_START_ANKAM: &str = "Ob der Start ankam, zeigt die Liste der Sitzungen.";
/// The thinking level of a new session in the window "Sitzungen" (today `gruppe.effort`).
pub const DENKSTUFE: &str = "Denkstufe";
/// The effort in the settings of the admins (limits); today's app has no word for them.
pub const EFFORT: &str = "Effort";
/// The thinking level `off` (pi) or `none` (copilot, opencode): the program does not think; never shown raw.
pub const DENKSTUFE_AUS: &str = AUS;

// ---- routes and zones (gap L14; A46, A129; `crate::routen`) ----

/// The status `frei` of a route.
pub const ROUTE_FREI: &str = "frei";
/// The status `gesperrt` of a route; also the word of a route that is `frei` but not waehlbar.
pub const ROUTE_GESPERRT: &str = "gesperrt";
/// The status `evaluierung` of a route.
pub const ROUTE_EVALUIERUNG: &str = "in Evaluierung";
/// A status the view does not know; the route is blocked.
pub const ROUTE_UNBEKANNT: &str = "Status unbekannt";
/// The word before name and prefix of a zone: „Zone Z4 [PUBLIC]“.
pub const ZONE: &str = "Zone";
/// The text of the error field when submitting while no route is waehlbar; no start goes out.
pub const KEINE_ROUTE_WAEHLBAR: &str = "Keine Route wählbar";
/// The code of the error field beside [`KEINE_ROUTE_WAEHLBAR`]: the code of the service for a blocked route.
pub const KEINE_ROUTE_CODE: &str = "route_gesperrt";

// ---- window "Sitzungen" ----

/// The hint above the list.
pub const SITZUNGEN_HINWEIS: &str = "Jede bekannte Sitzung, auch die beendeten.";
/// The list without a session (today `satz.keineSitzungBekannt`).
pub const KEINE_SITZUNG_BEKANNT: &str = "Es ist keine Sitzung bekannt.";
/// The foot without a chosen session (today `satz.waehleSitzung`).
pub const SITZUNG_WAEHLEN: &str =
    "Eine Sitzung wählen – was mit ihrer Unterhaltung geschieht, steht dann hier.";
/// The placeholder of the field "Name" (today `platzhalter.name`).
pub const NAME_OPTIONAL: &str = "Name (optional)";
/// The placeholder of the field "Arbeitsordner".
pub const PFAD_PLATZHALTER: &str = "/pfad/zum/projekt";
/// The heading of the sessions without a working folder (today `satz.ohneOrdner`).
pub const OHNE_ORDNER: &str = "(ohne Ordner)";
/// The reason of a locked button: nothing chosen.
pub const GRUND_KEINE_GEWAEHLT: &str = "Keine Sitzung gewählt";
/// The reason of a locked button: the session has ended.
pub const GRUND_IST_BEENDET: &str = "Sitzung ist beendet";
/// The reason of a locked button: the session runs.
pub const GRUND_LAEUFT: &str = "Sitzung läuft";
/// The reason of a locked button: the session was continued already.
pub const GRUND_SCHON_FORTGESETZT: &str = "Sitzung ist schon fortgesetzt";
/// The reason of a locked „Fortsetzen“: the program of the session cannot continue a conversation (opencode, `lauf` 69
/// `lauf.fortsetzung_unmoeglich`).
pub const GRUND_NICHT_FORTSETZBAR: &str = "Mit diesem Programm nicht fortsetzbar";
/// The reason of a locked „Pausieren“ and „Abschalten“ for a session without a stored start (the session of `kind`; E10, E11,
/// `rust/spec/VERTRAEGE.md`, Nachtrag 08.12.2026 point 4).
pub const GRUND_NICHT_PAUSIERBAR: &str = "Sitzung lässt sich nicht pausieren";
/// The reason in place of the field "Denkstufe" when the route allows none.
pub const GRUND_KEINE_DENKSTUFE: &str = "Bei dieser Route nicht wählbar";

// ---- sessions ----

/// Ends the chosen session, in the window "Sitzungen" and in the context menu (today `knopf.beenden`).
pub const BEENDEN: &str = "Beenden";
/// Continues an ended session (today `knopf.fortsetzen`).
pub const FORTSETZEN: &str = "Fortsetzen";
/// State of a running session (today `zustand.laeuft`).
pub const ZUSTAND_LAEUFT: &str = "läuft";
/// State of a session waiting for its user (today `zustand.wartet`).
pub const ZUSTAND_WARTET: &str = "wartet";
/// State of a session that ended (today `zustand.beendet`).
pub const ZUSTAND_BEENDET: &str = "beendet";
/// State of a session that crashed (today in the message of a crash, „… abgestürzt“).
pub const ZUSTAND_ABGESTUERZT: &str = "abgestürzt";
/// State of a session being started (today `zustand.startet`).
pub const ZUSTAND_STARTET: &str = "startet…";
/// State of a session whose start failed (today `zustand.startFehler`).
pub const ZUSTAND_START_GESCHEITERT: &str = "Start gescheitert";
/// State of a paused session (E10, `rust/spec/VERTRAEGE.md`, Nachtrag 08.12.2026 point 4).
pub const ZUSTAND_PAUSIERT: &str = "pausiert";
/// State of a session switched off (E11): the same word as a switch that is off.
pub const ZUSTAND_AUS: &str = AUS;
/// Pauses a running session (B81, E10).
pub const PAUSIEREN: &str = "Pausieren";
/// Switches a running or paused session off (B82, E11).
pub const ABSCHALTEN: &str = "Abschalten";
/// After the number of waiting messages of a resting session: „pausiert · 2 im Eingang“ (DI-R7).
pub const IM_EINGANG: &str = "im Eingang";
/// The quiet third line of a row whose waking failed (DI-R5 points 6 and 7); the code stands in the tooltip.
pub const AUFWACHEN_GESCHEITERT: &str = "Aufwachen gescheitert";
/// The note when a click wakes a paused session: „Sitzung s-5 wacht auf“.
pub const WACHT_AUF: &str = "wacht auf";
/// The exit code after the state of an ended session: „beendet · Code 129“.
pub const CODE: &str = "Code";
/// The separator between the parts of one line.
pub const TRENNER: &str = " · ";

// ---- choice of model at the start (field `modellwahl` of the list, rejection `modellwahl.kein_waehlbares_modell`) ----

/// The quiet hint at a session whose start the workbench adjusted (model or thinking level).
pub const MODELLWAHL_ANGEPASST: &str = "Von der Werkbank angepasst";
/// The quiet hint at a session whose model the workbench chose (`wahl: werkbank`), and its sentence in the reason.
pub const MODELLWAHL_WERKBANK: &str = "Modell von der Werkbank gewählt";
/// The first sentence of the reason, per hint of the contract `modellwahl` (section 5); never shown raw.
pub const MODELLWAHL_HINWEISE: [(&str, &str); 4] = [
    (
        "modellwahl.nicht_geprueft",
        "Die Werkbank konnte die Modelle noch nicht prüfen.",
    ),
    (
        "modellwahl.keine_waehlbar",
        "Gerade ist kein Modell wählbar.",
    ),
    (
        "modellwahl.modell_nicht_waehlbar",
        "Das gewählte Modell ist nicht wählbar.",
    ),
    (
        "modellwahl.effort_nicht_waehlbar",
        "Die gewählte Denkstufe ist bei diesem Modell nicht wählbar.",
    ),
];
/// The first sentence of the reason for a hint this view does not know.
pub const MODELLWAHL_ALLGEMEIN: &str = "Die Werkbank hat Modell oder Denkstufe angepasst.";
/// The sentence of the way, per way; a way this view does not know adds none.
pub const MODELLWAHL_WEGE: [(&str, &str); 2] = [
    (
        "ohne_effort",
        "Die Denkstufe ist die Vorgabe des Programms.",
    ),
    ("neutraler_effort", "Die Denkstufe ist aus."),
];
/// The heading of the reason in the window "Sitzungen", before the reason of the chosen session.
pub const MODELLWAHL_GRUND_TITEL: &str = "Start angepasst:";
/// The text of the rejection `modellwahl.kein_waehlbares_modell`, per hint of the field `grund`.
pub const KEIN_MODELL_TEXTE: [(&str, &str); 4] = [
    (
        "modellwahl.nicht_geprueft",
        "Kein Modell wählbar: Die Werkbank konnte die Modelle noch nicht prüfen. Bitte später noch einmal starten.",
    ),
    (
        "modellwahl.keine_waehlbar",
        "Kein Modell wählbar: Für dieses Programm ist gerade keines verfügbar.",
    ),
    (
        "modellwahl.modell_nicht_waehlbar",
        "Kein Modell wählbar: Das gewählte Modell ist nicht wählbar, und kein anderes passt.",
    ),
    (
        "modellwahl.effort_nicht_waehlbar",
        "Kein Modell wählbar: Kein Modell passt zur gewählten Denkstufe.",
    ),
];
/// The text of the rejection `modellwahl.kein_waehlbares_modell` with a reason this view does not know.
pub const KEIN_MODELL_ALLGEMEIN: &str = "Kein Modell wählbar. Die Sitzung wurde nicht gestartet.";

// ---- settings: frame ----

/// The heading of the user area.
pub const BEREICH_NUTZER: &str = "Für dich";
/// The area of the admins in the settings (OF9 point 1).
pub const VERWALTUNG: &str = "Verwaltung";
/// The badge of the admin area and of its pages.
pub const ADMIN: &str = "Admin";
/// The name of a close button.
pub const SCHLIESSEN: &str = "Schließen";
/// A page without values.
pub const KEINE_WERTE: &str = "Der Dienst hat für diese Seite keine Werte geschickt.";
/// A switch that is on (today `wort.an`).
pub const AN: &str = "an";
/// A switch that is off (today `wort.aus`).
pub const AUS: &str = "aus";

// ---- settings: origin of a value and reason of a lock (`regelebenen` 15.5) ----

/// A value set by the company.
pub const HERKUNFT_FIRMA: &str = "Firma";
/// A value set by a group; the name of the group follows: „Gruppe Entwicklung“.
pub const HERKUNFT_GRUPPE: &str = "Gruppe";
/// A value set by the user, in the browser also the look of this device.
pub const HERKUNFT_DU: &str = "du";
/// The reason `nur_admin`.
pub const GRUND_NUR_ADMIN: &str = "Vorgabe der Firma";
/// The reason `nur_strenger`.
pub const GRUND_NUR_STRENGER: &str = "Nur strenger als die Vorgabe";
/// The reason `fest`.
pub const GRUND_FEST: &str = "Im Pilot fest aus";
/// A lock without a reason, before the origin: „Vorgabe: Firma“.
pub const GRUND_VORGABE: &str = "Vorgabe:";

// ---- settings: pages (flat names kept for the first users of this table) ----

/// The page of the look (today `seite.aussehen.titel`).
pub const AUSSEHEN: &str = "Aussehen";
/// The page of the defaults for new sessions (today `seite.sitzung.titel`).
pub const SITZUNG: &str = "Sitzung";
/// The page of the permissions (today `seite.erlaubnisse.titel`).
pub const ERLAUBNISSE: &str = "Erlaubnisse";
/// The page of oversight (today `seite.aufsicht.titel`).
pub const AUFSICHT: &str = "Aufsicht und Meldungen";

// ---- settings: look ----

/// The choice of the theme (today `feld.thema.name`).
pub const THEMA: &str = "Hell oder dunkel";
/// Theme: value and text; like the system, light, dark (today `wort.thema.*`).
pub const THEMEN: [(&str, &str); 3] = [
    ("system", "Wie das System"),
    ("hell", "Hell"),
    ("dunkel", "Dunkel"),
];
/// The colour set of the dark theme (not in today's app).
pub const FARBSATZ: &str = "Farben im dunklen Thema";
/// Colour set: value and text.
pub const FARBSAETZE: [(&str, &str); 2] = [("grau", "Grau"), ("blauschwarz", "Blauschwarz")];
/// The colours of the terminal.
pub const TERMINAL: &str = "Terminal";
/// Terminal: value and text.
pub const TERMINALS: [(&str, &str); 3] = [
    ("dunkel", "Dunkel"),
    ("hell", "Hell"),
    ("thema", "Wie das Thema"),
];
/// The font size of the terminal (today `feld.terminalFontSize.name`).
pub const SCHRIFTGROESSE: &str = "Schriftgröße im Terminal";
/// The unit of the font size, after the number: „13 Punkt“ (today `wort.einheit.punkt`); 1 point is 1 CSS pixel.
pub const EINHEIT_PUNKT: &str = "Punkt";

// ---- settings: the protection layers in effect (read only, page "Aufsicht und Meldungen") ----
//
// Only what was measured, each with its date; never „an“ or „läuft“, no light, no tick (decision of 27.11.2026).

/// The heading of the section.
pub const SCHUTZ: &str = "Wirksamer Stand der Schutzschichten";
/// Its line under the heading.
pub const SCHUTZ_KURZ: &str = "Nur zum Lesen: was gemessen ist, je mit Datum.";
/// The confinement of the workers.
pub const SCHUTZ_EINSCHLUSS: &str = "Einschluss";
/// The trial run of the confinement at the installation, before its date: „Probelauf bei der Installation grün, 27.11.2026“.
pub const SCHUTZ_PROBELAUF: &str = "Probelauf bei der Installation grün,";
/// The holder of the approvals.
pub const SCHUTZ_HALTER: &str = "Halter";
/// The holder set up at the installation, before its date.
pub const SCHUTZ_EINGERICHTET: &str = "eingerichtet bei der Installation,";
/// A layer without a measurement.
pub const SCHUTZ_NICHT_BEKANNT: &str = "nicht bekannt";
/// The last start of a session.
pub const SCHUTZ_LETZTER_START: &str = "Letzter Start";
/// The last start went through.
pub const SCHUTZ_GESTARTET: &str = "gestartet";
/// No start since the service started.
pub const SCHUTZ_KEIN_START: &str = "noch kein Start seit dem Start des Dienstes";
/// The network destinations that are released, as a number per origin, never a host.
pub const SCHUTZ_NETZZIELE: &str = "Freigegebene Netzziele";

/// The heading of the deadlines per MCP server (message `Fristen`), read only.
pub const FRISTEN_JE_SERVER: &str = "Fristen je MCP-Server";
/// The column of the server.
pub const SERVER: &str = "Server";
/// A deadline from the file of the company.
pub const HERKUNFT_FIRMENDATEI: &str = "Firma";
/// A deadline from the catalog: the default.
pub const HERKUNFT_KATALOG: &str = "Vorgabe";
/// The unit of a deadline in the table, after the number: „60 s“.
pub const EINHEIT_SEKUNDEN: &str = "s";

/// The reasons of `lauf` in plain text (contract `start`, table of the reasons), with today's word „Programm“ for the harness; a
/// reason outside the table shows as it comes.
pub const LAUF_GRUENDE: &[(&str, &str)] = &[
    ("lauf.tls_umgebung", "TLS-Umgebung gesetzt"),
    ("lauf.aufruf", "genau ein Pfad erwartet"),
    ("lauf.datei_unlesbar", "Startdatei nicht lesbar"),
    (
        "lauf.datei_modus",
        "Startdatei nicht eigen, nicht 0600 oder keine Datei",
    ),
    ("lauf.konfig_fehlt", "Konfigurationsdatei fehlt"),
    (
        "lauf.konfig_kaputt",
        "Konfigurationsdatei nicht lesbar oder ungültig",
    ),
    (
        "lauf.ort_fremd",
        "Ort der Vorgaben nicht auf dem Systemlaufwerk",
    ),
    ("lauf.einst_unlesbar", "Einstellungsdatei nicht lesbar"),
    ("lauf.ziel_fehlt", "Route ohne Ziel"),
    ("lauf.vorgabe_fehlt", "Vorgabe der Firma fehlt"),
    (
        "lauf.vorgabe_unsicher",
        "Vorgabe der Firma nicht sicher abgelegt (Besitzer oder Rechte stimmen nicht)",
    ),
    ("lauf.vorgabe_kaputt", "Vorgabe der Firma ungültig"),
    (
        "lauf.vorgabe_erweitert",
        "Netzziel nicht in der Vorgabe der Firma",
    ),
    (
        "lauf.vorgabe_route_fremd",
        "Route nicht in der Vorgabe der Firma",
    ),
    (
        "lauf.vorgabe_route_abweichend",
        "Route weicht von der Vorgabe der Firma ab",
    ),
    (
        "lauf.vorgabe_schalter",
        "Schalter eingeschraenktes_token weicht von der Vorgabe der Firma ab",
    ),
    (
        "lauf.vorgabe_admin_erweitert",
        "Wert der Admins weiter als die Vorgabe der Firma",
    ),
    (
        "lauf.modellwahl_nicht_geprueft",
        "Modellliste nicht geprüft",
    ),
    ("lauf.modell_nicht_waehlbar", "Modell nicht wählbar"),
    ("lauf.modell_auto", "Modell mit auto im Namen gesperrt"),
    (
        "lauf.effort_nicht_waehlbar",
        "Effort für dieses Modell nicht wählbar",
    ),
    (
        "lauf.ordner_fehlt",
        "Arbeitsordner fehlt oder ist kein Ordner",
    ),
    (
        "lauf.marker_ordner",
        "Zählordner fehlt, ist fremd, nicht 0700 oder ein Verweis",
    ),
    (
        "lauf.ordner_marke_kaputt",
        "Ordnermarke unlesbar oder beschädigt",
    ),
    (
        "lauf.ordner_marke_kennung",
        "Ordnermarke mit ungültiger oder doppelter Kennung",
    ),
    (
        "lauf.ordner_anderer_kunde",
        "Ordner gehört einem anderen Kunden",
    ),
    (
        "lauf.ordner_hoeher_markiert",
        "Ordner höher markiert als die Route",
    ),
    (
        "lauf.startordner_belegt",
        "Startordner enthält Dateien einer frühen Sitzung",
    ),
    ("lauf.sitzung_belegt", "Sitzung wurde schon gestartet"),
    ("lauf.fortsetzung_unmoeglich", "Gespräch nicht fortsetzbar"),
    (
        "lauf.fortsetzung_fehlt",
        "Gespräch der Vorgängersitzung fehlt",
    ),
    (
        "lauf.fortsetzung_kaputt",
        "Gespräch der Vorgängersitzung unbrauchbar",
    ),
    (
        "lauf.fortsetzung_fremd",
        "Gespräch gehört zu anderem Programm oder Ordner",
    ),
    ("lauf.einschluss_fehlt", "Einschluss nicht verfügbar"),
    (
        "lauf.programmordner_gesperrt",
        "Programmordner für den Einschluss nicht freigegeben",
    ),
    (
        "lauf.eltern_ohne_eintrag",
        "Elternordner eines Projekts ohne Freigabe; Admin: wb laufordner anlegen erneut",
    ),
    ("lauf.suche_fehlt", "Suche nicht startbar"),
    ("lauf.suche_nicht_bereit", "Suche nicht bereit"),
    ("lauf.zielliste", "Zielliste nicht schreibbar"),
    ("lauf.modellweg_fehlt", "Modellweg nicht startbar"),
    ("lauf.ca_nicht_zugelassen", "Lokale CA nicht zugelassen"),
    (
        "lauf.firmenweg_vorgabe",
        "Vorgabe des Firmenwegs nicht zulässig",
    ),
    ("lauf.modellweg_nicht_bereit", "Modellweg nicht bereit"),
    ("lauf.halter_fehlt", "Halter nicht erreichbar"),
    (
        "lauf.paket_form",
        "Paket des Programms unbekannt oder nicht lesbar",
    ),
    ("lauf.paket_cache", "Paketordner des Programms unbrauchbar"),
    ("lauf.paket_entpacken", "Paket des Programms nicht entpackt"),
    (
        "lauf.ausfuhrtor_windows",
        "Ausfuhrtor unter Windows noch nicht gebaut",
    ),
    ("lauf.harness_fehlt", "Programm nicht startbar"),
    (
        "lauf.harness_form_ungemessen",
        "Paketform des Programms nicht gemessen",
    ),
    ("lauf.git_umgebung", "Git-Variable in der Umgebung gesetzt"),
    (
        "lauf.hookpfad_fehlt",
        "Hookpfad der Sitzung nicht einrichtbar",
    ),
    ("lauf.git_aufbau", "Repo des Agenten nicht einrichtbar"),
    (
        "lauf.git_zustimmung_fehlt",
        "Zustimmung zu refs/agenten fehlt",
    ),
    ("lauf.git_untermodul", "Repo mit Untermodulen"),
    (
        "lauf.git_zeilenende",
        "Einstellung zum Zeilenende unbekannt",
    ),
    (
        "lauf.git_anker_fehlt",
        "Anker des Agenten fehlt oder ist bewegt",
    ),
    (
        "lauf.git_name_belegt",
        "Name des Agenten im Repo der Person schon vergeben",
    ),
    ("lauf.git_agent_kaputt", "Repo des Agenten unvollständig"),
    (
        "lauf.git_inneres_repo",
        "Inneres Repo im Ordner des Agenten",
    ),
    ("lauf.git_buendel", "Arbeit des Agenten nicht geholt"),
    (
        "lauf.mensch_hookpfad_fehlt",
        "Repo der Person ohne Hookpfad",
    ),
    ("lauf.protokoll", "Protokollzeile nicht schreibbar"),
    ("lauf.meldung_fehlt", "Meldung an den Dienst nicht möglich"),
    ("lauf.intern", "interner Fehler"),
];

/// One row: key, name and a description of at most one line.
pub type Zeile = (&'static str, &'static str, &'static str);

/// The pages: title and short description (one line, OF9 point 6).
pub mod seite {
    /// Today `seite.aussehen.titel`.
    pub const AUSSEHEN: &str = super::AUSSEHEN;
    /// The browser view; today's `seite.aussehen.wofuer` names the language, which this page has not.
    pub const AUSSEHEN_KURZ: &str = "Farben und Schrift auf diesem Gerät.";
    /// Today `seite.sitzung.titel`.
    pub const SITZUNG: &str = super::SITZUNG;
    /// Today `seite.sitzung.wofuer`.
    pub const SITZUNG_KURZ: &str = "Womit eine neue Sitzung anfängt";
    /// Today `seite.harnesses.titel`.
    pub const PROGRAMME: &str = super::PROGRAMME_UND_MODELLE;
    /// User page; today's `seite.harnesses.wofuer` names the sign-in, which this page has not.
    pub const PROGRAMME_KURZ: &str = "Deine Auswahl aus der Freigabe.";
    /// Admin page.
    pub const PROGRAMME_ADMIN_KURZ: &str = "Freigabe und Effort je Stufe.";
    /// Today `seite.erlaubnisse.titel`.
    pub const ERLAUBNISSE: &str = super::ERLAUBNISSE;
    /// Today `seite.erlaubnisse.wofuer`.
    pub const ERLAUBNISSE_KURZ: &str = "Was die Agenten dürfen";
    /// Today `seite.aufsicht.titel`.
    pub const AUFSICHT: &str = super::AUFSICHT;
    /// Today's `seite.aufsicht.wofuer` names standstill and notes, which this page has not.
    pub const AUFSICHT_KURZ: &str = "Wer mitliest und eingreift.";
    /// The page of routes and data classes.
    pub const ROUTEN: &str = "Routen und Datenklassen";
    /// Its short description.
    pub const ROUTEN_KURZ: &str = "Wohin welche Daten gehen.";
    /// The user page of the rules in effect.
    pub const REGELN: &str = "Regeln";
    /// Its short description.
    pub const REGELN_KURZ: &str = "Was gerade für dich gilt.";
}

/// The groups of the pages.
pub mod gruppe {
    /// Today `gruppe.aussehen.thema`.
    pub const FARBEN: &str = "Hell und dunkel";
    /// The browser view; today's `gruppe.aussehen.terminal` names the roles, which this group has not.
    pub const SCHRIFT: &str = "Schrift";
    /// Today `gruppe.sitzung.start`.
    pub const NEUE_SITZUNGEN: &str = "Womit eine neue Sitzung anfängt";
    /// Release of programs and models.
    pub const FREIGABE: &str = "Freigabe";
    /// Limits of the effort.
    pub const EFFORT: &str = super::EFFORT;
    /// The options of Copilot.
    pub const COPILOT: &str = "Copilot";
    /// The network.
    pub const NETZ: &str = "Netz";
    /// The access of the maker.
    pub const HERSTELLER: &str = "Hersteller";
    /// The data classes.
    pub const DATENKLASSEN: &str = "Datenklassen";
    /// Today `gruppe.erlaubnisse.guards`.
    pub const SICHERUNGEN: &str = "Sicherungen vor jedem Befehl";
    /// Neither view had a word: the two deadlines of a release (contract 2, block `mcp`).
    pub const FRISTEN: &str = "Fristen einer Freigabe";
}

/// The rows of the look (choices of this device in the browser).
pub mod aussehen {
    /// Name today `feld.thema.name`.
    pub const THEMA: super::Zeile = (
        "aussehen.thema",
        super::THEMA,
        "Hell, dunkel oder wie das System.",
    );
    /// Today's app has no colour set.
    pub const FARBSATZ: super::Zeile = (
        "aussehen.farbsatz",
        super::FARBSATZ,
        "Grau oder Blauschwarz.",
    );
    /// Today's app has no choice of the terminal.
    pub const TERMINAL: super::Zeile = (
        "aussehen.terminal",
        super::TERMINAL,
        "Dunkel, hell oder wie das Thema.",
    );
    /// Name today `feld.terminalFontSize.name`.
    pub const SCHRIFTGROESSE: super::Zeile = (
        "terminal.schriftgroesse",
        super::SCHRIFTGROESSE,
        "Größe in Punkten, gilt sofort in jedem Terminal.",
    );
}

/// The rows of the values of the service (`regelebenen` 15.1), in the order of the pages.
pub mod werte {
    /// Name today `feld.orchestratorHarness.name`.
    pub const HARNESS: super::Zeile = (
        "sitzung.harness",
        "Programm im Hauptfenster",
        "Womit eine neue Sitzung startet.",
    );
    /// Name today `feld.orchestratorModel.name`.
    pub const MODELL: super::Zeile = (
        "sitzung.modell",
        "Modell der Sitzung",
        "Vorgabe für das Modell.",
    );
    /// Name today `feld.orchestratorEffort.name`.
    pub const EFFORT: super::Zeile = (
        "sitzung.effort",
        "Wie tief die Sitzung denkt",
        "Wie gründlich das Modell denkt.",
    );
    /// With today's word "Programme" for the harnesses.
    pub const HARNESSES: super::Zeile = (
        "harnesses",
        "Programme je Datenklasse",
        "Was Nutzer je Klasse wählen dürfen.",
    );
    /// The models per data class.
    pub const MODELLE: super::Zeile = (
        "modelle",
        "Modelle je Datenklasse",
        "Was Nutzer je Klasse wählen dürfen.",
    );
    /// With today's word "Programm" for the harness.
    pub const EFFORT_GRENZEN: super::Zeile = (
        "effort.grenzen",
        "Grenzen des Efforts",
        "Höchster Effort je Programm und Klasse.",
    );
    /// An option of Copilot.
    pub const OHNE_RUECKFRAGE: super::Zeile = (
        "optionen.copilot_ohne_rueckfrage",
        "Ohne Rückfrage",
        "Werkzeuge der Firmenliste ohne Frage.",
    );
    /// An option of Copilot.
    pub const TELEMETRIE: super::Zeile = (
        "optionen.copilot_telemetrie",
        "Telemetrie",
        "Das Telemetrie-Ziel der Copilot CLI.",
    );
    /// An option of Copilot.
    pub const TOKEN: super::Zeile = (
        "optionen.copilot_eingeschraenktes_token",
        "Eingeschränktes Token",
        "Statt der Geräte-Anmeldung.",
    );
    /// The local CA.
    pub const LOKALE_CA: super::Zeile = (
        "optionen.lokale_ca",
        "Lokale CA zulassen",
        "Cloud-Sitzungen über die lokale CA.",
    );
    /// The access of the maker.
    pub const HERSTELLERZUGANG: super::Zeile = (
        "optionen.herstellerzugang",
        "Herstellerzugang",
        "Zugang des Herstellers.",
    );
    /// Lowering a class.
    pub const HERABSTUFEN: super::Zeile = (
        "optionen.herabstufen",
        "Herabstufen",
        "Die Automatik darf eine Klasse senken.",
    );
    /// Who reads which class.
    pub const LESEKLASSEN: super::Zeile = (
        "leseklassen",
        "Leseklassen",
        "Wer welche Klasse lesen darf.",
    );
    /// Neither view had a word; contract 2, block `mcp` (`frist_ms`).
    pub const FREIGABEFRIST: super::Zeile = (
        "aufsicht.freigabefrist_ms",
        "Frist der Entscheidung",
        "Längste Frist für die Entscheidung eines Menschen.",
    );
    /// Neither view had a word; contract 2, block `mcp` (`einloesefrist_ms`).
    pub const EINLOESEFRIST: super::Zeile = (
        "aufsicht.einloesefrist_ms",
        "Frist zum Einlösen",
        "Frist zum Einlösen nach der Erteilung.",
    );
    /// The fixed choices of the deadline of a decision in milliseconds; the effective value joins them when it is none.
    pub const FREIGABEFRIST_WAHLEN: [u64; 4] = [30_000, 60_000, 300_000, 900_000];
    /// The fixed choices of the deadline to redeem in milliseconds.
    pub const EINLOESEFRIST_WAHLEN: [u64; 4] = [60_000, 300_000, 3_600_000, 86_400_000];
}

// ---- Budgets on the page "Aufsicht und Meldungen" (`admin.aufsicht`; contract `kosten-auswertung`, section 15.6), own block ----

/// The heading of the block of the budget warnings.
pub const BUDGETS: &str = "Budgets";
/// The short line under the heading: a warning only, no run stops.
pub const BUDGETS_KURZ: &str =
    "Budgets über ihrer Grenze in diesem und im letzten Monat. Kein Lauf wird angehalten.";
/// No budget over its limit.
pub const BUDGETS_KEINE: &str = "Kein Budget über seiner Grenze";
/// Before the project of a project budget.
pub const BUDGET_PROJEKT: &str = "Projekt";
/// Before the customer of a customer budget.
pub const BUDGET_KUNDE: &str = "Kunde";
/// Between the sum and the limit: „11.00 EUR von 10.00 EUR“.
pub const BUDGET_VON: &str = "von";
/// The note when a budget goes over its limit.
pub const BUDGET_UEBERSCHRITTEN: &str = "Budget überschritten";
/// Before the time of the cost line that went over.
pub const BUDGET_SEIT: &str = "seit";
/// The name of the row of a disturbance of the watch, before its code.
pub const BUDGET_STOERUNG: &str = "Störung der Kostenwache";
