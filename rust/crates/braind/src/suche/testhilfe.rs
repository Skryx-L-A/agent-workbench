//! Stand-ins for the tests of part c: settings, a session, fake rights and a fake search process. All data are invented.

use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};

use datentor::person::Personen;
use datentor::{Art, Kunde, Route, Vorgabe};

use super::{Rohantwort, Rohtreffer, Suchprozess};
use crate::typen::Feldwert;
use crate::{
    Betrieb, Einheit, Fehlercode, Hinweis, Konfig, Lage, Notiz, PersonSicht, Rechte, Rolle,
    Sitzungsdaten, Urteil, Weise,
};

/// The classes of the test settings, the lowest first.
pub(crate) const KLASSEN: [&str; 4] = ["oeffentlich", "intern", "vertraulich", "kundendaten"];

fn text(s: &str) -> String {
    s.to_owned()
}

/// The routes of the test settings.
pub(crate) fn routen() -> Vec<Route> {
    let route = |s: &str, art: Art, k: Option<&str>| Route {
        schluessel: text(s),
        art,
        klasse: k.map(text),
    };
    vec![
        route("lokal-l", Art::Lokal, Some("kundendaten")),
        route("cloud-o", Art::Cloud, Some("oeffentlich")),
        route("cloud-k", Art::Cloud, Some("kundendaten")),
        route("lokal-n", Art::Lokal, None),
    ]
}

/// The customers of the test settings.
pub(crate) fn kunden() -> Vec<Kunde> {
    vec![
        Kunde {
            schluessel: text("k-eins"),
            erlaubt: vec![text("lokal-l"), text("cloud-k")],
            verboten: Vec::new(),
        },
        Kunde {
            schluessel: text("k-zwei"),
            erlaubt: Vec::new(),
            verboten: vec![text("lokal-l")],
        },
    ]
}

/// Settings with the four classes (`intern` is the default class) and the given routes and customers.
pub(crate) fn vorgabe(routen: Vec<Route>, kunden: Vec<Kunde>) -> Vorgabe {
    let klassen: Vec<String> = KLASSEN.iter().map(|k| text(k)).collect();
    Vorgabe::neu(klassen, Some(text("intern")), routen, kunden, Vec::new())
        .expect("test settings are valid")
}

/// Settings with four classes (`intern` is the default class), the routes `lokal-l` (highest class), `cloud-o` (lowest
/// class, cloud), `cloud-k` (highest class, cloud) and `lokal-n` (no class), and two customers. `registry` is the registry
/// of the chat as pairs of route and model.
pub(crate) fn lage(registry: &[(&str, &str)]) -> Lage {
    let vorgabe = vorgabe(routen(), kunden());
    let personen = Personen::neu(&vorgabe, Vec::new()).expect("no read classes are valid");
    Lage {
        konfig: Konfig {
            betrieb: Betrieb::Werkbank,
            ursprung: text("https://brain.example"),
            forgejo_basis: text("http://127.0.0.1:3000"),
            client_id: text("client"),
            client_geheimnis_datei: "/nonexistent/client".into(),
            ereignis_geheimnis_datei: "/nonexistent/ereignis".into(),
            stelle_kanal: "/nonexistent/stelle".into(),
            stelle_uid: 0,
            stelle_schluessel_h1_bm: None,
            chat_routen: registry.iter().map(|(r, m)| (text(r), text(m))).collect(),
            rangkern: "/nonexistent/rangkern".into(),
            stufen_ordner: "/nonexistent/stufen".into(),
            forgejo_oeffentlich: text("https://forgejo.example"),
            einstellungen: "/nonexistent/einstellungen".into(),
            protokoll_ordner: "/nonexistent/protokoll".into(),
            socket_ordner: "/nonexistent/sockets".into(),
            modellweg: "/nonexistent/modellweg".into(),
            modellziele: Vec::new(),
            hinweis: Hinweis::Zahl,
            geschuetzt: Vec::new(),
        },
        vorgabe,
        personen,
        gruppen: Vec::new(),
        admins: Vec::new(),
        sortierung: None,
        schreiben: schreibtor::Schreiben::default(),
        orte: Vec::new(),
    }
}

/// A session of an invented person.
pub(crate) fn sitzung() -> Sitzungsdaten {
    Sitzungsdaten {
        person: PersonSicht {
            kennung: text("p-eins"),
            pseudonym: text("ps_00000000000000000000000000000a01"),
            gruppen: Vec::new(),
            admin: false,
        },
        token: crate::typen::Geheim::neu(text("token-eins")),
        auffrischen: crate::typen::Geheim::neu(text("auffrischen-eins")),
    }
}

/// The reason the fake rights give for every blocked unit.
pub(crate) const GRUND: &str = "kundendaten-an-cloud";

/// The verdict of the fake rights for one unit.
pub(crate) type Regel = Box<dyn Fn(&Einheit, &Weise) -> Result<Urteil, Fehlercode> + Send + Sync>;

/// Fake rights: a fixed reading class, fixed rooms and a function for the verdict. It counts the calls of `pruefe`.
pub(crate) struct AttrappeRechte {
    pub(crate) leseklasse: Option<String>,
    pub(crate) raeume: Vec<(String, Rolle)>,
    pub(crate) regel: Regel,
    pub(crate) notizen: Vec<Notiz>,
    pub(crate) grund: Option<String>,
    pub(crate) pruefungen: AtomicUsize,
}

impl AttrappeRechte {
    /// Rights that allow every unit in the rooms `r-eins` (admin) and `r-zwei` (read) for a person of the given class.
    pub(crate) fn frei(leseklasse: Option<&str>) -> Self {
        Self {
            leseklasse: leseklasse.map(text),
            raeume: vec![
                (text("r-eins"), Rolle::Admin),
                (text("r-zwei"), Rolle::Lesen),
            ],
            regel: Box::new(|_, _| Ok(Urteil::Frei)),
            notizen: Vec::new(),
            grund: Some(text(GRUND)),
            pruefungen: AtomicUsize::new(0),
        }
    }

    /// The same rights with another verdict function.
    pub(crate) fn mit_regel(mut self, regel: Regel) -> Self {
        self.regel = regel;
        self
    }

    /// The number of calls of `pruefe` so far.
    pub(crate) fn gepruefte(&self) -> usize {
        self.pruefungen.load(Ordering::SeqCst)
    }
}

impl Rechte for AttrappeRechte {
    fn anmelden(
        &self,
        _lage: &Lage,
        _code: &str,
        _verifier: &str,
    ) -> Result<Sitzungsdaten, Fehlercode> {
        Err(Fehlercode::Intern)
    }

    fn leseklasse(&self, _lage: &Lage, _person: &PersonSicht) -> Option<String> {
        self.leseklasse.clone()
    }

    fn raeume(&self, _sitzung: &Sitzungsdaten) -> Result<Vec<(String, Rolle)>, Fehlercode> {
        Ok(self.raeume.clone())
    }

    fn rolle(&self, _sitzung: &Sitzungsdaten, raum: &str) -> Result<Option<Rolle>, Fehlercode> {
        Ok(self.raeume.iter().find(|r| r.0 == raum).map(|r| r.1))
    }

    fn pruefe(
        &self,
        _lage: &Lage,
        _sitzung: &Sitzungsdaten,
        einheit: &Einheit,
        weise: &Weise,
    ) -> Result<Urteil, Fehlercode> {
        self.pruefungen.fetch_add(1, Ordering::SeqCst);
        (self.regel)(einheit, weise)
    }

    fn sperrgrund(
        &self,
        _lage: &Lage,
        _sitzung: &Sitzungsdaten,
        einheit: &Einheit,
        weise: &Weise,
    ) -> Result<Option<String>, Fehlercode> {
        Ok(match (self.regel)(einheit, weise)? {
            Urteil::Gesperrt => self.grund.clone(),
            Urteil::Frei | Urteil::Unsichtbar => None,
        })
    }

    fn datei(
        &self,
        _lage: &Lage,
        _sitzung: &Sitzungsdaten,
        _raum: &str,
        _pfad: &str,
    ) -> Result<Vec<u8>, Fehlercode> {
        Err(Fehlercode::NichtGefunden)
    }

    fn notiz(&self, _sitzung: &Sitzungsdaten, raum: &str, pfad: &str) -> Result<Notiz, Fehlercode> {
        self.notizen
            .iter()
            .find(|n| n.einheit.raum == raum && n.einheit.pfad == pfad)
            .cloned()
            .ok_or(Fehlercode::NichtGefunden)
    }

    fn raum_vergessen(&self, _raum: &str) {}
}

/// A hit with a class and a customer as written (`None` means the field is missing).
pub(crate) fn roh(raum: &str, pfad: &str, klasse: Option<&str>, kunde: Option<&str>) -> Rohtreffer {
    let feld = |w: Option<&str>| w.map_or(Feldwert::Fehlt, |t| Feldwert::Text(text(t)));
    Rohtreffer {
        raum: text(raum),
        pfad: text(pfad),
        titel: format!("Titel {pfad}"),
        auszug: format!("Auszug {pfad}"),
        klasse: feld(klasse),
        kunde: feld(kunde),
        status: text("aktiv"),
        abgeloest_durch: Vec::new(),
    }
}

/// A fake search process with a fixed answer; it records every call.
pub(crate) struct AttrappeProzess {
    pub(crate) stufe: String,
    pub(crate) antwort: Result<Rohantwort, Fehlercode>,
    pub(crate) aufrufe: Mutex<Vec<(String, u32, Vec<String>)>>,
    pub(crate) beendet: AtomicUsize,
}

impl AttrappeProzess {
    /// A process of `stufe` that answers with `treffer`.
    pub(crate) fn mit(stufe: &str, treffer: Vec<Rohtreffer>) -> Self {
        Self {
            stufe: text(stufe),
            antwort: Ok(Rohantwort {
                treffer,
                rueckfall: false,
            }),
            aufrufe: Mutex::new(Vec::new()),
            beendet: AtomicUsize::new(0),
        }
    }
}

impl Suchprozess for AttrappeProzess {
    fn stufe(&self) -> &str {
        &self.stufe
    }

    fn suchen(&self, q: &str, k: u32, raeume: &[String]) -> Result<Rohantwort, Fehlercode> {
        if let Ok(mut a) = self.aufrufe.lock() {
            a.push((text(q), k, raeume.to_vec()));
        }
        self.antwort.clone()
    }

    fn rueckfaelle(&self) -> u64 {
        u64::from(self.antwort.as_ref().is_ok_and(|a| a.rueckfall))
    }

    fn beenden(&self) {
        self.beendet.fetch_add(1, Ordering::SeqCst);
    }
}

/// A shared handle of a fake process is a process too, so a test keeps its handle after it gave the process away.
impl Suchprozess for std::sync::Arc<AttrappeProzess> {
    fn stufe(&self) -> &str {
        (**self).stufe()
    }

    fn suchen(&self, q: &str, k: u32, raeume: &[String]) -> Result<Rohantwort, Fehlercode> {
        (**self).suchen(q, k, raeume)
    }

    fn rueckfaelle(&self) -> u64 {
        (**self).rueckfaelle()
    }

    fn beenden(&self) {
        (**self).beenden();
    }
}
