//! Mode 2 `kopf-einsetzen` (contract 8, part C): its options (section 13.5), the fixed answers, the stages of a request
//! in the tunnel (section 13.2), the head towards the target and the heads of the answer (section 13.3). No I/O here;
//! the tunnel itself is `crate::tunnel` (Linux and Windows). Below: [`weg`], the way of a bound target (to the holder under
//! Linux, to the service part under Windows), and [`ausgang`], the pure parts of the exit under Windows (section 17a.10).

pub mod ausgang;
pub mod weg;

#[cfg(any(target_os = "linux", all(windows, target_env = "gnu")))]
use std::collections::BTreeMap;
#[cfg(any(target_os = "linux", all(windows, target_env = "gnu")))]
use std::io::Read;
use std::path::PathBuf;
use std::time::Duration;

use super::zielliste::{METHODEN, Ziel};
#[cfg(any(target_os = "linux", all(windows, target_env = "gnu")))]
use crate::aufruf::{PFAD_MAX, pfad_ok};
use crate::halter;
use crate::http::name_ok;

/// The options of this mode.
pub const OPTIONEN: [&str; 3] = ["--zielliste", "--ca-schluessel", "--ca-zertifikat"];
/// The value of `--ca-schluessel` for the key from the standard input (section 13.5): "Lauf starten" writes the key into the
/// standard input of the exit and closes it, so no key lies on the disk. Only under Windows ([`EINGABE_ERLAUBT`]).
pub const SCHLUESSEL_EINGABE: &str = "-";
/// Whether `--ca-schluessel` takes [`SCHLUESSEL_EINGABE`] on this system: under Windows only; under Linux the key stays a
/// session file (section 13.5).
pub const EINGABE_ERLAUBT: bool = cfg!(windows);
/// The most bytes of a key from the standard input (section 13.5); one more byte is `mw.ca_ungueltig`.
pub const SCHLUESSEL_EINGABE_MAX: usize = 16_384;
/// How long the exit waits for the end of its standard input (section 13.5); without the end in time it is
/// `mw.ca_ungueltig`, so a writer that keeps the pipe open never holds the start.
pub const SCHLUESSEL_FRIST: Duration = Duration::from_secs(5);
/// Largest `Content-Length` (and largest chunked body) of a request to an **unbound** target.
pub const KOERPER_MAX: u64 = 33_554_432;
/// The value of the field `kopf` of the line for a **bound** target (contract 8, section 13.4). The register of a
/// line of version 2 takes `halter` since 25.11.2026 (`rust/crates/formate/src/kette/pruefen.rs:425`); a line
/// outside the register is not appended at all, so this one constant is the only place that names the value.
pub const KOPF_GEBUNDEN: &str = "halter";
/// Largest body of a request to a **bound** target (H6): it goes as `koerper_b64` in one line of the holder, so
/// contract 8 lowers the limit instead of splitting the body (section 13.2, stage 7).
pub const KOERPER_MAX_GEBUNDEN: u64 = halter::KOERPER_MAX;
/// Headers of one connection (hop by hop).
const HOP: [&str; 6] = [
    "connection",
    "keep-alive",
    "proxy-connection",
    "te",
    "trailer",
    "upgrade",
];
/// Every name the holder forbids (holder contract, section 4: 31 names). This is the list of the **holder path**
/// (`modell.aufruf` and `modell.strom`, from step I): there the holder sets host, the framing and the header with the
/// token itself, so none of the names goes to it (contract 8, section 13.2, point 1). From step I a bound target takes
/// no other way, so the direct list of twenty names fell away with the direct way to a bound target.
pub const HALTER_VERBOTEN: [&str; 31] = [
    "authorization",
    "proxy-authorization",
    "x-api-key",
    "api-key",
    "cookie",
    "set-cookie",
    "host",
    "content-length",
    "transfer-encoding",
    "connection",
    "upgrade",
    "te",
    "trailer",
    "keep-alive",
    "proxy-connection",
    "forwarded",
    "x-forwarded-for",
    "x-forwarded-host",
    "accept-encoding",
    "sec-websocket-extensions",
    "x-http-method-override",
    "x-http-method",
    "x-method-override",
    "x-original-method",
    "x-original-url",
    "x-original-uri",
    "x-rewrite-url",
    "x-forwarded-uri",
    "x-forwarded-path",
    "x-forwarded-prefix",
    "x-envoy-original-path",
];
/// The checked options of this mode: three session files of "Lauf starten".
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Optionen {
    /// The target list.
    pub zielliste: PathBuf,
    /// The key of the throw-away CA.
    pub ca_schluessel: PathBuf,
    /// The certificate of the throw-away CA.
    pub ca_zertifikat: PathBuf,
}

impl Optionen {
    /// Takes the three options out of `werte`; `None` is `mw.aufruf`. Under Windows each path has the form of
    /// `winsys::windows_pfad` (`pfad_ok` of the system, section 17a.10, point 1).
    #[cfg(any(target_os = "linux", all(windows, target_env = "gnu")))]
    pub(crate) fn lies(werte: &mut BTreeMap<String, String>) -> Option<Self> {
        Self::lies_mit(werte, EINGABE_ERLAUBT)
    }

    /// [`Optionen::lies`] with `eingabe`: whether `--ca-schluessel` takes [`SCHLUESSEL_EINGABE`] (the key from the standard
    /// input). The other two options are always paths.
    #[cfg(any(target_os = "linux", all(windows, target_env = "gnu")))]
    pub(crate) fn lies_mit(werte: &mut BTreeMap<String, String>, eingabe: bool) -> Option<Self> {
        let [zielliste, schluessel, zertifikat] = OPTIONEN.map(|name| werte.remove(name));
        let (zielliste, schluessel, zertifikat) = (zielliste?, schluessel?, zertifikat?);
        let gut = pfad_ok(&zielliste, PFAD_MAX)
            && pfad_ok(&zertifikat, PFAD_MAX)
            && (pfad_ok(&schluessel, PFAD_MAX) || (eingabe && schluessel == SCHLUESSEL_EINGABE));
        gut.then(|| Self {
            zielliste: PathBuf::from(zielliste),
            ca_schluessel: PathBuf::from(schluessel),
            ca_zertifikat: PathBuf::from(zertifikat),
        })
    }
}

/// Reads `quelle` up to its end, at most `max` bytes, within `frist` (the key of the CA from the standard input, section 13.5).
/// `None` when the source is empty, gives more than `max` bytes or an error, or does not end within `frist`; the bytes read are
/// then overwritten with zeros. The reading runs in a thread of its own: without the end in time the call returns and leaves
/// that thread blocked on the source, which nothing else reads (the exit ends on the refusal). An end before a complete key
/// (the writer ended early) gives the bytes up to there; the check of the CA refuses them.
#[cfg(any(target_os = "linux", all(windows, target_env = "gnu")))]
#[must_use]
pub fn lies_bis_ende<R: Read + Send + 'static>(
    quelle: R,
    max: usize,
    frist: Duration,
) -> Option<Vec<u8>> {
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let mut puffer = Vec::new();
        let grenze = u64::try_from(max).map_or(u64::MAX, |m| m.saturating_add(1));
        let gelesen = quelle.take(grenze).read_to_end(&mut puffer);
        let ergebnis = if gelesen.is_ok() && !puffer.is_empty() && puffer.len() <= max {
            Some(puffer)
        } else {
            puffer.fill(0);
            None
        };
        // a reader that came too late finds no receiver: its bytes go to zeros here
        if let Err(std::sync::mpsc::SendError(Some(mut spaet))) = tx.send(ergebnis) {
            spaet.fill(0);
        }
    });
    rx.recv_timeout(frist).ok().flatten()
}

/// Status and fixed text of an own answer of this mode.
#[must_use]
pub fn ablehnung(code: &str) -> Option<(u16, &'static str)> {
    Some(match code {
        "mw.protokoll_fehlt" => (503, "Protokoll nicht schreibbar"),
        "mw.anfrage_unlesbar" => (400, "Anfrage nicht lesbar"),
        "mw.ausgelastet" => (429, "zu viele gleichzeitige Anfragen"),
        "mw.nur_connect" => (405, "nur CONNECT"),
        "mw.ziel_nicht_erlaubt" => (403, "Ziel nicht erlaubt"),
        "mw.host_falsch" => (400, "Host passt nicht zum Tunnel"),
        "mw.pfad_nicht_erlaubt" => (403, "Pfad nicht erlaubt"),
        "mw.methode_falsch" => (405, "Methode nicht erlaubt"),
        "mw.upgrade_abgelehnt" => (403, "Upgrade nicht erlaubt"),
        "mw.anmeldung_an_ungebundenes_ziel" => (403, "Anmeldung an diesem Ziel nicht erlaubt"),
        "mw.koerper_zu_gross" => (413, "Koerper zu gross"),
        "mw.halter_kein_schluessel" => (503, "kein Schluessel beim Halter"),
        "mw.halter_fehler" => (502, "Halter lehnte ab"),
        "mw.halter_frist" => (504, "Halter antwortete nicht"),
        "mw.ziel_nicht_erreichbar" => (502, "Ziel nicht erreichbar"),
        "mw.ziel_frist" => (504, "Ziel antwortet nicht"),
        "mw.leck_gesperrt" => (502, "Antwort des Ziels gesperrt"),
        "mw.antwort_komprimiert" => (502, "Antwort komprimiert"),
        "mw.zaehlung_fehler" => (503, "Zaehlung nicht schreibbar"),
        // the exit under Windows (sections 17a.5 and 17a.10): the certificate at CONNECT, the peer of the connection (only in
        // the line, never as an answer) and the way over the service part
        "mw.schein_falsch" => (403, "Schein falsch"),
        "mw.peer_fremde_sitzung" => (403, "Peer aus fremder Sitzung"),
        "mw.peer_frist" => (403, "Plattformdienst antwortet nicht"),
        "mw.peer_fehler" => (403, "Peer nicht pruefbar"),
        "mw.dienstteil_fehler" => (502, "Dienstteil lehnte ab"),
        "mw.teile_weichen_ab" => (502, "Teile weichen ab"),
        "mw.protokoll_fremd" => (503, "Protokollordner fremd"),
        _ => return None,
    })
}

/// The whole own answer: status, `content-type`, `content-length` and the body in RFC 8785.
#[must_use]
pub fn antwort(code: &str) -> Vec<u8> {
    let (status, text) = ablehnung(code).unwrap_or((500, "interner Fehler"));
    let koerper = format!("{{\"error\":{{\"code\":\"{code}\",\"message\":\"{text}\"}}}}");
    format!(
        "HTTP/1.1 {status} \r\ncontent-type: application/json\r\ncontent-length: {}\r\n\r\n{koerper}",
        koerper.len()
    )
    .into_bytes()
}

/// The fields of the line that a request has reached so far.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Meldung {
    /// The limited path of the request (section 8), as soon as the head is read.
    pub pfad: Option<String>,
    /// The method, if it is one of the seven known ones.
    pub methode: Option<&'static str>,
    /// The path of the rule that fitted.
    pub pfadregel: Option<String>,
    /// [`KOPF_GEBUNDEN`], `keiner` or `abgewiesen`.
    pub kopf: Option<&'static str>,
}

/// The head of a request in the tunnel: the request line and the fields with their names as sent.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InnenKopf {
    /// The request line as sent.
    pub zeile: String,
    /// The method.
    pub methode: String,
    /// The request target (`/…`).
    pub ziel: String,
    /// The fields: name as sent, value without the white space around it.
    pub felder: Vec<(String, String)>,
}

impl InnenKopf {
    fn werte<'a>(&'a self, name: &'a str) -> impl Iterator<Item = &'a str> + 'a {
        self.felder
            .iter()
            .filter(move |(n, _)| n.eq_ignore_ascii_case(name))
            .map(|(_, w)| w.as_str())
    }
}

/// A head `METHOD SP /target SP HTTP/1.1` with fields `name: value`; `None` is `mw.anfrage_unlesbar`.
#[must_use]
pub fn zerlege(kopf: &[u8]) -> Option<InnenKopf> {
    let text = std::str::from_utf8(kopf).ok()?;
    let mut zeilen = text.split("\r\n");
    let zeile = zeilen.next()?;
    let (methode, rest) = zeile.split_once(' ')?;
    let (ziel, version) = rest.split_once(' ')?;
    let gut = (1..=16).contains(&methode.len())
        && methode.bytes().all(|c| c.is_ascii_uppercase())
        && ziel.starts_with('/')
        && ziel.bytes().all(|c| (0x21..=0x7e).contains(&c))
        && version == "HTTP/1.1";
    if !gut {
        return None;
    }
    let mut felder = Vec::new();
    for z in zeilen {
        let (name, wert) = z.split_once(':')?;
        let wert = wert.trim_matches([' ', '\t']);
        if !(name_ok(name.as_bytes()) && wert.bytes().all(|c| (0x20..=0x7e).contains(&c))) {
            return None;
        }
        felder.push((name.to_owned(), wert.to_owned()));
    }
    Some(InnenKopf {
        zeile: zeile.to_owned(),
        methode: methode.to_owned(),
        ziel: ziel.to_owned(),
        felder,
    })
}

/// How the body of a request ends.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Rahmen {
    /// No body.
    Ohne,
    /// `Content-Length`.
    Laenge(u64),
    /// `Transfer-Encoding: chunked` (the framing goes out unchanged).
    Stueckweise,
}

/// A request that passed the stages up to 7; the length check and the key follow with the body.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Geprueft {
    /// The fields of the line so far.
    pub meldung: Meldung,
    /// The request asks for an upgrade that is handed through.
    pub umstellen: bool,
    /// The framing of the body.
    pub rahmen: Rahmen,
}

/// Stages 1 to 7 of section 13.2 for a request to `ziel` (the head is already read). The error carries the code and the
/// fields of the line reached so far.
///
/// # Errors
/// The code of the first failing stage with its fields.
pub fn pruefe(
    ziel: &Ziel,
    k: &InnenKopf,
    pfad_voll: bool,
) -> Result<Geprueft, (&'static str, Meldung)> {
    // The path of the line is known with the head, before any stage, and stays limited (section 8).
    let mut meldung = Meldung {
        pfad: Some(crate::pfad::pfad_feld(&k.ziel, pfad_voll)),
        ..Meldung::default()
    };
    let rahmen = rahmen(k)
        .filter(|_| anfrageziel_ok(ziel, k))
        .ok_or_else(|| ("mw.anfrage_unlesbar", meldung.clone()))?;
    let mut host = k.werte("host");
    let host_gut = match (host.next(), host.next()) {
        (Some(h), None) => h == ziel.host || h == format!("{}:{}", ziel.host, ziel.port),
        _ => false,
    };
    if !host_gut {
        return Err(("mw.host_falsch", meldung));
    }
    meldung.methode = METHODEN.iter().copied().find(|m| *m == k.methode);
    let pfad = k.ziel.split('?').next().unwrap_or_default();
    let form_gut = pfad_sicher(pfad) && (!ziel.gebunden() || halter_pfad_ok(pfad));
    let passend: Vec<_> = if form_gut {
        ziel.regeln.iter().filter(|r| r.passt(pfad)).collect()
    } else {
        Vec::new()
    };
    let Some(erste) = passend.first() else {
        return Err(("mw.pfad_nicht_erlaubt", meldung));
    };
    let Some(regel) = passend.iter().find(|r| r.erlaubt(&k.methode)) else {
        meldung.pfadregel = Some(erste.pfad.clone());
        return Err(("mw.methode_falsch", meldung));
    };
    meldung.pfadregel = Some(regel.pfad.clone());
    let upgrade = k.werte("upgrade").next().is_some()
        || k.werte("connection").any(|v| {
            v.split(',')
                .any(|t| t.trim().eq_ignore_ascii_case("upgrade"))
        });
    if upgrade && !ziel.upgrade_durchreichen {
        return Err(("mw.upgrade_abgelehnt", meldung));
    }
    let anmeldung = k.werte("authorization").next().is_some();
    if !ziel.gebunden() && anmeldung {
        meldung.kopf = Some("abgewiesen");
        return Err(("mw.anmeldung_an_ungebundenes_ziel", meldung));
    }
    if matches!(rahmen, Rahmen::Laenge(n) if n > koerper_grenze(ziel)) {
        return Err(("mw.koerper_zu_gross", meldung));
    }
    Ok(Geprueft {
        meldung,
        umstellen: upgrade,
        rahmen,
    })
}

/// The largest body of a request to `ziel` (stage 7): 23 MiB at a bound target, 32 MiB at an unbound one.
#[must_use]
pub fn koerper_grenze(ziel: &Ziel) -> u64 {
    if ziel.gebunden() {
        KOERPER_MAX_GEBUNDEN
    } else {
        KOERPER_MAX
    }
}

/// Stage 1 for the request target: never a `#`, and at a **bound** target a query that keeps the form of the field
/// `abfrage` of the holder (at most 1024 characters of its set; contract 8, section 5.1, H4). The model path checks it
/// itself, so a request outside the form never becomes a 502 at the holder.
#[must_use]
pub fn anfrageziel_ok(ziel: &Ziel, k: &InnenKopf) -> bool {
    if k.ziel.contains('#') {
        return false;
    }
    match (ziel.gebunden(), k.ziel.split_once('?')) {
        (true, Some((_, abfrage))) => halter::abfrage_ok(abfrage),
        _ => true,
    }
}

/// Stage 3 at a bound target: the form `^/[A-Za-z0-9._~/-]{0,511}$` of the field `pfad` of the holder. A path with
/// another character, also a percent-encoded one, or above 512 characters is `mw.pfad_nicht_erlaubt` (403), fail
/// closed: the holder refused it with `halter.wert_form` anyway.
#[must_use]
pub fn halter_pfad_ok(pfad: &str) -> bool {
    pfad.len() <= 512
        && pfad.starts_with('/')
        && pfad
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || b"._~/-".contains(&c))
}

/// Stage 1 for the framing: `Transfer-Encoding` only as exactly `chunked` and not together with `Content-Length`;
/// `Content-Length` at most once and decimal.
fn rahmen(k: &InnenKopf) -> Option<Rahmen> {
    let te: Vec<&str> = k.werte("transfer-encoding").collect();
    let cl: Vec<&str> = k.werte("content-length").collect();
    match (te.as_slice(), cl.as_slice()) {
        ([], []) => Some(Rahmen::Ohne),
        ([t], []) if t.eq_ignore_ascii_case("chunked") => Some(Rahmen::Stueckweise),
        ([], [n]) => dezimal(n).map(Rahmen::Laenge),
        _ => None,
    }
}

fn dezimal(text: &str) -> Option<u64> {
    let b = text.as_bytes();
    let gut = text == "0"
        || ((1..=16).contains(&b.len()) && b[0] != b'0' && b.iter().all(u8::is_ascii_digit));
    if gut { text.parse().ok() } else { None }
}

/// A path without `//`, `\`, a segment `.` or `..`, and without `%2e`, `%2f`, `%5c` in any case.
#[must_use]
pub fn pfad_sicher(pfad: &str) -> bool {
    let klein = pfad.to_ascii_lowercase();
    pfad.starts_with('/')
        && !pfad.contains("//")
        && !pfad.contains('\\')
        && !["%2e", "%2f", "%5c"].iter().any(|k| klein.contains(k))
        && !pfad.split('/').any(|s| s == "." || s == "..")
}

/// The head to an **unbound** target (section 13.2): the request line, the fields of the harness in their order and
/// spelling — `cookie`, `x-api-key` and `accept-encoding` expressly among them — without `authorization` (stage 6
/// refused it before) and without the headers of one connection, then `connection: close`. An unbound target never
/// gets a key, and it never hands an upgrade through (section 12), so `upgrade` and `connection` always fall here.
/// A **bound** target takes no byte of this way: it goes to the holder ([`an_halter`]).
#[must_use]
pub fn an_ziel(k: &InnenKopf) -> Vec<u8> {
    let weg = |name: &str| {
        let name = name.to_ascii_lowercase();
        name == "authorization" || HOP.contains(&name.as_str())
    };
    let mut v = format!("{}\r\n", k.zeile).into_bytes();
    for (name, wert) in k.felder.iter().filter(|(n, _)| !weg(n)) {
        v.extend_from_slice(format!("{name}: {wert}\r\n").as_bytes());
    }
    v.extend_from_slice(b"connection: close\r\n");
    v.extend_from_slice(b"\r\n");
    v
}

/// Path, query and headers of a request to a **bound** target, for `modell.aufruf` and `modell.strom` (section 5.1).
/// The model path splits the request target at the first `?`; a `?` never stands in the field `pfad`. Of the headers
/// it drops **every** one of the 31 names the holder forbids and writes the rest small: the holder sets `host`, the
/// framing, `accept-encoding: identity`, `upgrade`, `connection` and the header with the token itself.
/// `connection: close` does not go to the holder either; the way out is his.
/// The order of the headers is **not** kept and a doubled name keeps only its last value: the field `kopf` of the
/// holder is an object and the line is canonical (contract 8, section 5.1, and its question F2).
/// `None` if the headers do not keep the form the holder takes (`mw.anfrage_unlesbar`, 400).
#[must_use]
pub fn an_halter(k: &InnenKopf) -> Option<(String, Option<String>, Vec<halter::Kopf>)> {
    let (pfad, abfrage) = match k.ziel.split_once('?') {
        Some((p, a)) => (p.to_owned(), Some(a.to_owned())),
        None => (k.ziel.clone(), None),
    };
    let kopf: Vec<halter::Kopf> = k
        .felder
        .iter()
        .map(|(n, w)| (n.to_ascii_lowercase(), w.clone()))
        .filter(|(n, _)| !HALTER_VERBOTEN.contains(&n.as_str()))
        .collect();
    halter::kopf_ok(&kopf).then_some((pfad, abfrage, kopf))
}

/// Whether a request to a **bound** target is one of the git smart HTTP protocol (contract `git-adapter`, section 2a):
/// the list of references (`…/info/refs` with `service=git-upload-pack` or `service=git-receive-pack`) or a call of
/// `…/git-upload-pack` or `…/git-receive-pack`. Such a request goes to the holder as `git.aufruf`; the holder refuses it
/// when the host is no target of its block `git`, so a model target never gets a token over this way.
#[must_use]
pub fn ist_git(pfad: &str, abfrage: Option<&str>) -> bool {
    if pfad.ends_with("/git-upload-pack") || pfad.ends_with("/git-receive-pack") {
        return true;
    }
    pfad.ends_with("/info/refs")
        && matches!(
            abfrage,
            Some("service=git-upload-pack" | "service=git-receive-pack")
        )
}

/// The value of `authorization` of the session for `git.aufruf`: the placeholder of the holder, never a token. `None`
/// without the header; of a doubled header the first value goes (the holder checks its form).
#[must_use]
pub fn anmeldung(k: &InnenKopf) -> Option<String> {
    k.werte("authorization").next().map(str::to_owned)
}

/// Whether a header of the answer goes to the harness: not the headers of one connection (a switch 101 keeps
/// `upgrade` and `connection`), not the framing, not `set-cookie`, not `proxy-authenticate`.
#[must_use]
pub fn antwortkopf_bleibt(name: &str, umgestellt: bool) -> bool {
    let name = name.to_ascii_lowercase();
    let hop = HOP.contains(&name.as_str())
        && !(umgestellt && (name == "upgrade" || name == "connection"));
    !hop && ![
        "transfer-encoding",
        "content-length",
        "set-cookie",
        "proxy-authenticate",
    ]
    .contains(&name.as_str())
}

#[cfg(test)]
mod tests {
    use super::{
        HALTER_VERBOTEN, HOP, KOERPER_MAX, KOERPER_MAX_GEBUNDEN, Rahmen, ablehnung, an_halter,
        an_ziel, antwort, antwortkopf_bleibt, dezimal, halter_pfad_ok, koerper_grenze, pfad_sicher,
        pruefe, rahmen, zerlege,
    };
    use crate::betriebsart::zielliste::{Regel, Ziel};

    fn ziel(gebunden: bool, upgrade: bool) -> Ziel {
        Ziel {
            name: "z".to_owned(),
            host: "a.b".to_owned(),
            port: 443,
            halter_ziel: gebunden.then(|| "a.b".to_owned()),
            regeln: vec![Regel {
                methode: "*".to_owned(),
                pfad: "/*".to_owned(),
            }],
            upgrade_durchreichen: upgrade,
        }
    }

    /// The headers of a request to the holder as one text, so a test reads them like a head.
    fn halterkopf(k: &super::InnenKopf) -> String {
        let (pfad, abfrage, kopf) = an_halter(k).expect("head");
        let felder: Vec<String> = kopf.iter().map(|(n, w)| format!("{n}: {w}")).collect();
        format!(
            "{pfad}|{}|{}",
            abfrage.unwrap_or_else(|| "-".to_owned()),
            felder.join(" ")
        )
    }

    fn kopf(felder: &str) -> super::InnenKopf {
        zerlege(format!("GET /a HTTP/1.1\r\nHost: a.b{felder}").as_bytes()).expect("head")
    }

    #[test]
    fn every_own_answer_has_its_status_and_text() {
        let tabelle = [
            ("mw.protokoll_fehlt", 503, "Protokoll nicht schreibbar"),
            ("mw.anfrage_unlesbar", 400, "Anfrage nicht lesbar"),
            ("mw.ausgelastet", 429, "zu viele gleichzeitige Anfragen"),
            ("mw.nur_connect", 405, "nur CONNECT"),
            ("mw.ziel_nicht_erlaubt", 403, "Ziel nicht erlaubt"),
            ("mw.host_falsch", 400, "Host passt nicht zum Tunnel"),
            ("mw.pfad_nicht_erlaubt", 403, "Pfad nicht erlaubt"),
            ("mw.methode_falsch", 405, "Methode nicht erlaubt"),
            ("mw.upgrade_abgelehnt", 403, "Upgrade nicht erlaubt"),
            (
                "mw.anmeldung_an_ungebundenes_ziel",
                403,
                "Anmeldung an diesem Ziel nicht erlaubt",
            ),
            ("mw.koerper_zu_gross", 413, "Koerper zu gross"),
            (
                "mw.halter_kein_schluessel",
                503,
                "kein Schluessel beim Halter",
            ),
            ("mw.halter_fehler", 502, "Halter lehnte ab"),
            ("mw.halter_frist", 504, "Halter antwortete nicht"),
            ("mw.ziel_nicht_erreichbar", 502, "Ziel nicht erreichbar"),
            ("mw.ziel_frist", 504, "Ziel antwortet nicht"),
            ("mw.leck_gesperrt", 502, "Antwort des Ziels gesperrt"),
            ("mw.antwort_komprimiert", 502, "Antwort komprimiert"),
            ("mw.zaehlung_fehler", 503, "Zaehlung nicht schreibbar"),
        ];
        for (code, status, text) in tabelle {
            assert_eq!(ablehnung(code), Some((status, text)), "{code}");
        }
        assert_eq!(ablehnung("mw.sni_falsch"), None);
        // The key file of a bound target fell away with the direct way; its code is no answer of the tunnel any more.
        assert_eq!(ablehnung("mw.schluessel_fehlt"), None);
        assert!(
            String::from_utf8(antwort("mw.x"))
                .expect("ascii")
                .starts_with("HTTP/1.1 500 ")
        );
    }

    /// From step I a bound target takes only the holder path, and there every one of the 31 names falls.
    #[test]
    fn the_list_of_forbidden_names_holds_all_thirty_one() {
        assert_eq!(HALTER_VERBOTEN.len(), 31);
        for name in [
            "authorization",
            "host",
            "content-length",
            "transfer-encoding",
        ] {
            assert!(HALTER_VERBOTEN.contains(&name), "{name}");
        }
        for name in HOP {
            assert!(HALTER_VERBOTEN.contains(&name), "{name}");
        }
        let doppelt = HALTER_VERBOTEN
            .iter()
            .enumerate()
            .any(|(i, n)| HALTER_VERBOTEN[..i].contains(n));
        assert!(!doppelt);
    }

    #[test]
    fn the_host_may_carry_the_port() {
        let z = ziel(true, true);
        assert!(pruefe(&z, &kopf(""), false).is_ok());
        let mit_port = zerlege(b"GET /a HTTP/1.1\r\nHost: a.b:443").expect("head");
        assert!(pruefe(&z, &mit_port, false).is_ok());
        let falsch = zerlege(b"GET /a HTTP/1.1\r\nHost: a.b:80").expect("head");
        assert_eq!(
            pruefe(&z, &falsch, false).map_err(|(c, _)| c),
            Err("mw.host_falsch")
        );
        let doppelt = zerlege(b"GET /a HTTP/1.1\r\nHost: a.b\r\nHost: a.b").expect("head");
        assert_eq!(
            pruefe(&z, &doppelt, false).map_err(|(c, _)| c),
            Err("mw.host_falsch")
        );
    }

    #[test]
    fn an_upgrade_is_seen_in_either_header() {
        let z = ziel(true, false);
        for felder in [
            "\r\nUpgrade: websocket",
            "\r\nConnection: keep-alive, Upgrade",
        ] {
            assert_eq!(
                pruefe(&z, &kopf(felder), false).map_err(|(c, _)| c),
                Err("mw.upgrade_abgelehnt"),
                "{felder}"
            );
        }
        assert!(pruefe(&z, &kopf("\r\nConnection: keep-alive"), false).is_ok());
        assert!(
            pruefe(&ziel(true, true), &kopf("\r\nUpgrade: websocket"), false)
                .is_ok_and(|g| g.umstellen)
        );
    }

    #[test]
    fn only_chunked_or_one_length() {
        assert_eq!(rahmen(&kopf("")), Some(Rahmen::Ohne));
        assert_eq!(
            rahmen(&kopf("\r\nTransfer-Encoding: Chunked")),
            Some(Rahmen::Stueckweise)
        );
        assert_eq!(rahmen(&kopf("\r\nTransfer-Encoding: gzip")), None);
        assert_eq!(
            rahmen(&kopf("\r\nContent-Length: 4")),
            Some(Rahmen::Laenge(4))
        );
        assert_eq!(
            rahmen(&kopf("\r\nContent-Length: 4\r\nContent-Length: 4")),
            None
        );
        assert_eq!(rahmen(&kopf("\r\nContent-Length: x")), None);
    }

    #[test]
    fn the_head_to_an_unbound_target_drops_hop_headers_and_keeps_the_rest() {
        let k = kopf(
            "\r\nConnection: keep-alive\r\nKeep-Alive: 5\r\nAccept-Encoding: gzip\r\nX-A: 1\r\nCookie: a=b\r\nX-Api-Key: p",
        );
        let frei = String::from_utf8(an_ziel(&k)).expect("ascii");
        assert_eq!(
            frei,
            "GET /a HTTP/1.1\r\nHost: a.b\r\nAccept-Encoding: gzip\r\nX-A: 1\r\nCookie: a=b\r\nX-Api-Key: p\r\nconnection: close\r\n\r\n"
        );
        // Stage 6 refused `Authorization` at an unbound target before; the head drops it all the same.
        let mit = kopf("\r\nAuthorization: Bearer p\r\nX-A: 1");
        let ohne = String::from_utf8(an_ziel(&mit)).expect("ascii");
        assert!(!ohne.contains("Authorization"), "{ohne}");
    }

    /// The certificate of the run (contract 8, section 17a.3) in the heads of the harness: on the way to the holder of a bound
    /// target both `authorization` and `x-api-key` fall. An unbound target drops `authorization` and keeps `x-api-key`
    /// (section 13.2); this mode is built under Linux only, where no certificate exists, so no certificate reaches it.
    #[test]
    fn the_certificate_in_the_heads_of_the_harness() {
        let schein = "wbs_scheinscheinscheinscheinscheinscheinscheins";
        let k = kopf(&format!(
            "\r\nAuthorization: Bearer {schein}\r\nX-Api-Key: {schein}\r\nX-A: 1"
        ));
        assert_eq!(halterkopf(&k), "/a|-|x-a: 1");
        let frei = String::from_utf8(an_ziel(&k)).expect("ascii");
        assert!(!frei.contains(&format!("Bearer {schein}")), "{frei}");
        assert!(frei.contains(&format!("X-Api-Key: {schein}")), "{frei}");
    }

    #[test]
    fn the_request_to_the_holder_drops_every_forbidden_name_and_writes_the_rest_small() {
        let mut felder = String::new();
        for n in HALTER_VERBOTEN {
            felder.push_str("\r\n");
            felder.push_str(n);
            felder.push_str(": x");
        }
        let k = zerlege(
            format!("GET /a HTTP/1.1\r\nHost: a.b{felder}\r\nX-A: 1\r\nAccept: */*").as_bytes(),
        )
        .expect("head");
        assert_eq!(halterkopf(&k), "/a|-|x-a: 1 accept: */*");
        // The holder sets `upgrade` and `connection` itself, so an upgrade request keeps neither.
        let u = kopf(
            "\r\nConnection: Upgrade\r\nUpgrade: websocket\r\nSec-WebSocket-Key: k\r\nSec-WebSocket-Extensions: permessage-deflate",
        );
        assert_eq!(halterkopf(&u), "/a|-|sec-websocket-key: k");
    }

    #[test]
    fn path_and_query_go_apart_at_the_first_question_mark() {
        let mit = zerlege(b"GET /a/b?x=1&y=2 HTTP/1.1\r\nHost: a.b").expect("head");
        assert_eq!(halterkopf(&mit), "/a/b|x=1&y=2|");
        let zwei = zerlege(b"GET /a?x=1?y=2 HTTP/1.1\r\nHost: a.b").expect("head");
        assert_eq!(halterkopf(&zwei), "/a|x=1?y=2|");
        let leer = zerlege(b"GET /a? HTTP/1.1\r\nHost: a.b").expect("head");
        let (pfad, abfrage, _) = an_halter(&leer).expect("head");
        assert_eq!((pfad.as_str(), abfrage.as_deref()), ("/a", Some("")));
        // An empty query is stage 1 at a bound target: the form of the field takes 1 to 1024 characters.
        assert_eq!(
            pruefe(&ziel(true, false), &leer, false).map_err(|(c, _)| c),
            Err("mw.anfrage_unlesbar")
        );
        assert!(pruefe(&ziel(false, false), &leer, false).is_ok());
    }

    #[test]
    fn a_head_outside_the_form_of_the_holder_is_unreadable() {
        let mut viele = String::new();
        for i in 0..65 {
            viele.push_str("\r\nx-");
            viele.push_str(&i.to_string());
            viele.push_str(": v");
        }
        let k = zerlege(format!("GET /a HTTP/1.1\r\nHost: a.b{viele}").as_bytes()).expect("head");
        // `host` falls, so 65 fields of the harness leave exactly 65 for the holder.
        assert_eq!(an_halter(&k), None);
        let lang = "v".repeat(8193);
        let k = zerlege(format!("GET /a HTTP/1.1\r\nHost: a.b\r\nX-A: {lang}").as_bytes())
            .expect("head");
        assert_eq!(an_halter(&k), None);
        let grenze = "v".repeat(8192);
        let k = zerlege(format!("GET /a HTTP/1.1\r\nHost: a.b\r\nX-A: {grenze}").as_bytes())
            .expect("head");
        assert!(an_halter(&k).is_some());
    }

    #[test]
    fn only_the_smart_http_requests_of_git_go_as_git_call() {
        let p = "/gruppe/projekt.git";
        for (pfad, abfrage) in [
            (format!("{p}/info/refs"), Some("service=git-upload-pack")),
            (format!("{p}/info/refs"), Some("service=git-receive-pack")),
            (format!("{p}/git-upload-pack"), None),
            (format!("{p}/git-receive-pack"), None),
        ] {
            assert!(super::ist_git(&pfad, abfrage), "{pfad} {abfrage:?}");
        }
        for (pfad, abfrage) in [
            (format!("{p}/info/refs"), None),
            (format!("{p}/info/refs"), Some("service=git-upload-archive")),
            (
                format!("{p}/info/refs"),
                Some("service=git-upload-pack&x=1"),
            ),
            ("/api/v4/projects".to_owned(), None),
            ("/chat/completions".to_owned(), None),
            (format!("{p}/git-upload-pack/x"), None),
        ] {
            assert!(!super::ist_git(&pfad, abfrage), "{pfad} {abfrage:?}");
        }
    }

    #[test]
    fn the_placeholder_of_the_session_is_read_from_its_header() {
        let mit = kopf("\r\nAuthorization: Basic d2I6d2JnaXRfMDA=");
        assert_eq!(
            super::anmeldung(&mit).as_deref(),
            Some("Basic d2I6d2JnaXRfMDA=")
        );
        assert_eq!(super::anmeldung(&kopf("")), None);
        // the placeholder never goes into the headers for the holder
        let (_, _, felder) = an_halter(&mit).expect("head");
        assert!(felder.iter().all(|(n, _)| n != "authorization"));
    }

    #[test]
    fn a_bound_target_takes_only_the_path_form_of_the_holder() {
        assert!(halter_pfad_ok("/a/b.c~d-e_f"));
        assert!(halter_pfad_ok("/"));
        for p in ["/a%20b", "/a b", "/a+b", "/a:b", "/a,b", "/a@b"] {
            assert!(!halter_pfad_ok(p), "{p}");
        }
        assert!(halter_pfad_ok(&format!("/{}", "a".repeat(511))));
        assert!(!halter_pfad_ok(&format!("/{}", "a".repeat(512))));
        let lang = zerlege(format!("GET /{} HTTP/1.1\r\nHost: a.b", "a".repeat(512)).as_bytes())
            .expect("head");
        assert_eq!(
            pruefe(&ziel(true, false), &lang, false).map_err(|(c, _)| c),
            Err("mw.pfad_nicht_erlaubt")
        );
        // An unbound target keeps the wider form of the tunnel.
        assert!(pruefe(&ziel(false, false), &lang, false).is_ok());
        let prozent = zerlege(b"GET /a%41b HTTP/1.1\r\nHost: a.b").expect("head");
        assert_eq!(
            pruefe(&ziel(true, false), &prozent, false).map_err(|(c, _)| c),
            Err("mw.pfad_nicht_erlaubt")
        );
        assert!(pruefe(&ziel(false, false), &prozent, false).is_ok());
    }

    #[test]
    fn a_hash_in_the_request_target_is_unreadable_at_every_target() {
        let k = zerlege(b"GET /a#b HTTP/1.1\r\nHost: a.b").expect("head");
        for gebunden in [true, false] {
            assert_eq!(
                pruefe(&ziel(gebunden, false), &k, false).map_err(|(c, _)| c),
                Err("mw.anfrage_unlesbar"),
                "{gebunden}"
            );
        }
    }

    #[test]
    fn the_body_of_a_bound_target_stops_at_twenty_three_mebibytes() {
        assert_eq!(koerper_grenze(&ziel(true, false)), KOERPER_MAX_GEBUNDEN);
        assert_eq!(koerper_grenze(&ziel(false, false)), KOERPER_MAX);
        assert_eq!(KOERPER_MAX_GEBUNDEN, 24_117_248);
        let laenge = |n: u64| {
            zerlege(format!("POST /a HTTP/1.1\r\nHost: a.b\r\nContent-Length: {n}").as_bytes())
                .expect("head")
        };
        assert!(pruefe(&ziel(true, false), &laenge(KOERPER_MAX_GEBUNDEN), false).is_ok());
        assert_eq!(
            pruefe(&ziel(true, false), &laenge(KOERPER_MAX_GEBUNDEN + 1), false)
                .map_err(|(c, _)| c),
            Err("mw.koerper_zu_gross")
        );
        assert!(
            pruefe(
                &ziel(false, false),
                &laenge(KOERPER_MAX_GEBUNDEN + 1),
                false
            )
            .is_ok()
        );
        assert_eq!(
            pruefe(&ziel(false, false), &laenge(KOERPER_MAX + 1), false).map_err(|(c, _)| c),
            Err("mw.koerper_zu_gross")
        );
    }

    #[test]
    fn unsafe_paths() {
        assert!(pfad_sicher("/a/b"));
        assert!(pfad_sicher("/a.b/..c"));
        for p in [
            "a",
            "//a",
            "/a//b",
            "/a\\b",
            "/a/./b",
            "/a/..",
            "/%2E",
            "/%2f",
            "/a%5Cb",
            "/a/%2e%2e/b",
        ] {
            assert!(!pfad_sicher(p), "{p}");
        }
    }

    #[test]
    fn heads_of_the_answer() {
        assert!(antwortkopf_bleibt("Content-Type", false));
        for n in [
            "Connection",
            "Upgrade",
            "Keep-Alive",
            "TE",
            "Trailer",
            "Proxy-Connection",
            "Transfer-Encoding",
            "Content-Length",
            "Set-Cookie",
            "Proxy-Authenticate",
        ] {
            assert!(!antwortkopf_bleibt(n, false), "{n}");
        }
        assert!(antwortkopf_bleibt("Upgrade", true));
        assert!(antwortkopf_bleibt("Connection", true));
        assert!(!antwortkopf_bleibt("Keep-Alive", true));
        assert!(!antwortkopf_bleibt("Content-Length", true));
    }

    #[test]
    fn the_own_answer_and_the_head() {
        let a = String::from_utf8(antwort("mw.nur_connect")).expect("ascii");
        assert_eq!(
            a,
            "HTTP/1.1 405 \r\ncontent-type: application/json\r\ncontent-length: 59\r\n\r\n{\"error\":{\"code\":\"mw.nur_connect\",\"message\":\"nur CONNECT\"}}"
        );
        assert!(zerlege(b"GET /a HTTP/1.1\r\nA: b").is_some());
        assert!(zerlege(b"GET a HTTP/1.1").is_none());
        assert!(zerlege(b"GET /a HTTP/1.0").is_none());
        assert!(zerlege(b"get /a HTTP/1.1").is_none());
        assert!(zerlege(b"GET /a HTTP/1.1\r\nA b").is_none());
        assert!(zerlege(b"GET /a HTTP/1.1\r\nA b: c").is_none());
        assert!(zerlege(b"GET /a HTTP/1.1\r\nA: \x01").is_none());
        assert!(zerlege(b"GET /a\x7f HTTP/1.1").is_none());
        assert!(zerlege(b"GET  HTTP/1.1").is_none());
        assert!(zerlege(b"ABCDEFGHIJKLMNOPQ /a HTTP/1.1").is_none());
        assert!(zerlege(b"ABCDEFGHIJKLMNOP /a HTTP/1.1").is_some());
        assert_eq!(dezimal("0"), Some(0));
        assert_eq!(dezimal("01"), None);
        assert_eq!(dezimal("9999999999999999"), Some(9_999_999_999_999_999));
        assert_eq!(dezimal("10000000000000000"), None);
    }
}

/// The key of the CA from the standard input (section 13.5): the option `-`, the reading up to the end with its limit and its
/// time, and the check of the CA on what was read. Under Linux with a pipe of the system in place of the standard input.
#[cfg(all(test, target_os = "linux"))]
mod eingabe_tests {
    use std::collections::BTreeMap;
    use std::io::Write;
    use std::path::Path;
    use std::time::{Duration, Instant};

    use openssl::asn1::Asn1Time;
    use openssl::bn::BigNum;
    use openssl::ec::{EcGroup, EcKey};
    use openssl::hash::MessageDigest;
    use openssl::nid::Nid;
    use openssl::pkey::PKey;
    use openssl::x509::extension::{BasicConstraints, SubjectKeyIdentifier};
    use openssl::x509::{X509, X509Extension, X509NameBuilder};

    use super::{
        Optionen, SCHLUESSEL_EINGABE, SCHLUESSEL_EINGABE_MAX, SCHLUESSEL_FRIST, lies_bis_ende,
    };
    use crate::anlauf::Startfehler;

    const HOST: &str = "telemetry.individual.githubcopilot.com";

    fn werte(schluessel: &str, zielliste: &str) -> BTreeMap<String, String> {
        [
            ("--zielliste", zielliste),
            ("--ca-schluessel", schluessel),
            ("--ca-zertifikat", "/run/user/1000/wb/s-1/ca.crt"),
        ]
        .into_iter()
        .map(|(n, w)| (n.to_owned(), w.to_owned()))
        .collect()
    }

    /// Reads what `schreiben` writes into a new pipe; the writer ends with `schreiben` unless it hands it back to be held.
    fn lesen(
        frist: Duration,
        schreiben: impl FnOnce(std::io::PipeWriter) -> Option<std::io::PipeWriter> + Send + 'static,
    ) -> (Option<Vec<u8>>, Duration) {
        let (leser, ende) = std::io::pipe().expect("pipe");
        let gehalten = std::thread::spawn(move || schreiben(ende));
        let beginn = Instant::now();
        let gelesen = lies_bis_ende(leser, SCHLUESSEL_EINGABE_MAX, frist);
        let dauer = beginn.elapsed();
        drop(gehalten.join().expect("writer"));
        (gelesen, dauer)
    }

    #[test]
    fn the_key_from_standard_input_is_an_option_under_windows_only() {
        assert_eq!(SCHLUESSEL_EINGABE, "-");
        let liste = "/run/user/1000/wb/s-1/zielliste.json";
        let o = Optionen::lies_mit(&mut werte("-", liste), true).expect("options");
        assert_eq!(o.ca_schluessel, Path::new("-"));
        assert_eq!(Optionen::lies_mit(&mut werte("-", liste), false), None);
        assert_eq!(Optionen::lies(&mut werte("-", liste)), None);
        // only the key may come from the standard input
        assert_eq!(
            Optionen::lies_mit(&mut werte("/run/user/1000/wb/s-1/ca.key", "-"), true),
            None
        );
        assert_eq!(Optionen::lies_mit(&mut werte("--", liste), true), None);
    }

    #[test]
    fn the_standard_input_gives_a_key_up_to_its_end_and_at_most_16_kib() {
        assert_eq!(SCHLUESSEL_EINGABE_MAX, 16_384);
        assert_eq!(SCHLUESSEL_FRIST, Duration::from_secs(5));
        let (gelesen, _) = lesen(SCHLUESSEL_FRIST, |mut w| {
            w.write_all(b"schluessel").expect("write");
            None
        });
        assert_eq!(gelesen.as_deref(), Some(&b"schluessel"[..]));
        // empty: the writer closes without a byte
        assert_eq!(lesen(SCHLUESSEL_FRIST, |_| None).0, None);
        // exactly the limit, and one byte over it
        let (gelesen, _) = lesen(SCHLUESSEL_FRIST, |mut w| {
            w.write_all(&vec![b'k'; SCHLUESSEL_EINGABE_MAX])
                .expect("write");
            None
        });
        assert_eq!(gelesen.map(|g| g.len()), Some(SCHLUESSEL_EINGABE_MAX));
        let (gelesen, _) = lesen(SCHLUESSEL_FRIST, |mut w| {
            let _ = w.write_all(&vec![b'k'; SCHLUESSEL_EINGABE_MAX + 1]);
            None
        });
        assert_eq!(gelesen, None);
    }

    /// A writer that keeps the pipe open (with bytes and without) does not hold the reading past its time.
    #[test]
    fn a_standard_input_without_its_end_is_refused_after_the_time() {
        let frist = Duration::from_millis(300);
        for bytes in [&b""[..], &b"ohne ende"[..]] {
            let (gelesen, dauer) = lesen(frist, move |mut w| {
                w.write_all(bytes).expect("write");
                std::thread::sleep(Duration::from_millis(900));
                Some(w)
            });
            assert_eq!(gelesen, None);
            assert!(
                dauer >= frist && dauer < Duration::from_millis(850),
                "{dauer:?}"
            );
        }
    }

    #[allow(
        deprecated,
        reason = "X509Extension::new_nid is the way the openssl crate writes name constraints"
    )]
    fn ca_pem(hosts: &[&str]) -> (Vec<u8>, Vec<u8>) {
        let gruppe = EcGroup::from_curve_name(Nid::X9_62_PRIME256V1).expect("curve");
        let k = PKey::from_ec_key(EcKey::generate(&gruppe).expect("key")).expect("pkey");
        let mut n = X509NameBuilder::new().expect("name");
        n.append_entry_by_text("CN", "mw-test-ca").expect("cn");
        let n = n.build();
        let mut b = X509::builder().expect("builder");
        b.set_version(2).expect("version");
        let seriennummer = BigNum::from_u32(1)
            .expect("bn")
            .to_asn1_integer()
            .expect("serial");
        b.set_serial_number(&seriennummer).expect("serial");
        b.set_subject_name(&n).expect("subject");
        b.set_issuer_name(&n).expect("issuer");
        b.set_pubkey(&k).expect("pubkey");
        let jetzt = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .expect("time")
            .as_secs();
        let beginn = i64::try_from(jetzt).expect("secs") - 60;
        b.set_not_before(&Asn1Time::from_unix(beginn).expect("time"))
            .expect("before");
        b.set_not_after(&Asn1Time::from_unix(beginn + 23 * 3600).expect("time"))
            .expect("after");
        let bc = BasicConstraints::new()
            .critical()
            .ca()
            .pathlen(0)
            .build()
            .expect("bc");
        b.append_extension(bc).expect("ext");
        // the start check wants a subjectKeyIdentifier of the CA: the leaf names its CA with it (contract modellweg)
        let ski = SubjectKeyIdentifier::new()
            .build(&b.x509v3_context(None, None))
            .expect("ski");
        b.append_extension(ski).expect("ext");
        let mut wert = String::from("critical");
        for h in hosts {
            wert.push_str(",permitted;DNS:");
            wert.push_str(h);
        }
        wert.push_str(",excluded;IP:0.0.0.0/0.0.0.0,excluded;IP:::/::");
        let ext = X509Extension::new_nid(
            None,
            Some(&b.x509v3_context(None, None)),
            Nid::NAME_CONSTRAINTS,
            &wert,
        )
        .expect("nc");
        b.append_extension(ext).expect("ext");
        b.sign(&k, MessageDigest::sha256()).expect("sign");
        (
            k.private_key_to_pem_pkcs8().expect("pem"),
            b.build().to_pem().expect("pem"),
        )
    }

    /// Step 2 with the key as it came through the pipe: the whole key passes; a key cut short because the writer ended early
    /// (the system closes the pipe of a writer that dies) is `mw.ca_ungueltig`.
    #[test]
    fn a_key_cut_short_by_an_ended_writer_is_refused_by_the_check_of_the_ca() {
        let liste = format!(
            r#"{{"fassung":1,"ca_zulassung":"zugelassen","ziele":[{{"name":"t","host":"{HOST}","port":443,"halter_ziel":null,"regeln":[{{"methode":"POST","pfad":"/telemetry"}}],"upgrade":"ablehnen"}}]}}"#
        );
        let (schluessel, zertifikat) = ca_pem(&[HOST]);
        let schritt_2 = |gelesen: Vec<u8>| {
            super::ausgang::liste_und_ca(
                |p: &Path| match p.to_str() {
                    Some("ziele") => Some(liste.clone().into_bytes()),
                    Some("-") => Some(gelesen.clone()),
                    Some("zertifikat") => Some(zertifikat.clone()),
                    _ => None,
                },
                Path::new("ziele"),
                Path::new("-"),
                Path::new("zertifikat"),
            )
            .map(|_| ())
        };
        let ganz = schluessel.clone();
        let (gelesen, _) = lesen(SCHLUESSEL_FRIST, move |mut w| {
            w.write_all(&ganz).expect("write");
            None
        });
        assert_eq!(schritt_2(gelesen.expect("whole key")), Ok(()));
        let halb = schluessel[..schluessel.len() / 2].to_vec();
        let (gelesen, _) = lesen(SCHLUESSEL_FRIST, move |mut w| {
            w.write_all(&halb).expect("write");
            None
        });
        assert_eq!(
            schritt_2(gelesen.expect("half a key")),
            Err(Startfehler::CaUngueltig)
        );
    }
}
