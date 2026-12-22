// Erzeugt die sichtbaren Faelle von Vertrag 5 (README.md in diesem Ordner) nach faelle/.
// Bytes aus der JCS-Referenz (RFC 8785) und node:crypto; Vektoren aus deren Vektorordner.
// Ein kleiner eigener Pruefer rechnet jeden Prueffall nach; weicht er von der Absicht ab, bricht das Skript ab.
// Aufruf: node rust/spec/protokollzeile/bau-faelle.mjs (leicht, ohne Abhaengigkeit). Gleicher Stand ergibt gleiche Bytes.

import { createHash } from 'node:crypto';
import { mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';
import { jcs, RFC_BEISPIELE } from '../../../spec/protokoll/jcs.mjs';

const HIER = dirname(fileURLToPath(import.meta.url));
const VEK = join(HIER, '../../../spec/protokoll/vektoren');
const AUS = join(HIER, 'faelle');

const NULL64 = '0'.repeat(64);
const SCHLUESSEL = /^[a-z0-9][a-z0-9._-]{0,63}$/;
const ZEIT = /^[0-9]{4}-(0[1-9]|1[0-2])-(0[1-9]|[12][0-9]|3[01])T([01][0-9]|2[0-3]):[0-5][0-9]:[0-5][0-9]\.[0-9]{3}Z$/;
const HEX = /^[0-9a-f]{64}$/;
const QUELLEN = ['gateway', 'stelle', 'brain', 'halter', 'ordnermarke', 'anker', 'ausrollen'];
const MAX_MS = Date.UTC(9999, 11, 31, 23, 59, 59, 999);
const ZEILE_MAX = 4194304;
const GESCHLOSSEN = ['aktionsname', 'anzahl', 'ergebnis', 'fassung', 'grund', 'klasse', 'kunde', 'route', 'sitzung', 'vorher', 'zeit'];

const sha = (b) => createHash('sha256').update(typeof b === 'string' ? Buffer.from(b, 'utf8') : b).digest('hex');
class Fehler extends Error {}
const fehler = (code) => new Fehler(code);

// --- Bibliothek (Abschnitt 2) ---

function zeitText(ms) {
  if (!Number.isInteger(ms) || ms < 0 || ms > MAX_MS) throw fehler('zeit_ungueltig');
  return new Date(ms).toISOString();
}

function abschnitt(quelle, ms) {
  if (!QUELLEN.includes(quelle)) throw fehler('feld_ungueltig:quelle');
  return `${quelle}-${zeitText(ms).slice(0, 7)}.jsonl`;
}

function zeileGesperrt(e, vorher) {
  const pflicht = (feld) => { if (typeof e[feld] !== 'string' || !SCHLUESSEL.test(e[feld])) throw fehler(`feld_ungueltig:${feld}`); };
  const kann = (feld) => { if (e[feld] !== null && (typeof e[feld] !== 'string' || !SCHLUESSEL.test(e[feld]))) throw fehler(`feld_ungueltig:${feld}`); };
  pflicht('route'); kann('klasse'); kann('kunde'); pflicht('sitzung'); pflicht('grund');
  if (!Number.isInteger(e.anzahl) || e.anzahl < 1 || e.anzahl > 4294967295) throw fehler('feld_ungueltig:anzahl');
  if (typeof vorher !== 'string' || !HEX.test(vorher)) throw fehler('feld_ungueltig:vorher');
  const zeit = zeitText(e.zeit_ms);
  return jcs({
    aktionsname: 'ausgabe.gesperrt', anzahl: e.anzahl, ergebnis: 'gesperrt', fassung: 2, grund: e.grund,
    klasse: e.klasse, kunde: e.kunde, route: e.route, sitzung: e.sitzung, vorher, zeit,
  });
}

// anhaengen auf einen Dateiinhalt (Text oder null fuer "fehlt"); gibt { hash, inhalt } oder wirft.
function anhaengen(inhalt, e) {
  const probe = zeileGesperrt(e, NULL64); // Felder zuerst pruefen, wie in Abschnitt 2
  void probe;
  const alt = inhalt ?? '';
  if (alt.length > 0 && !alt.endsWith('\n')) throw fehler('letzte_zeile_unvollstaendig');
  const teile = alt.split('\n');
  const letzte = alt.length === 0 ? null : teile[teile.length - 2];
  const vorher = letzte === null ? NULL64 : sha(letzte);
  const zeile = zeileGesperrt(e, vorher);
  return { hash: sha(zeile), inhalt: `${alt}${zeile}\n` };
}

// --- Pruefer (Abschnitt 3), unabhaengig vom Rust-Bau ---

function familie(name) {
  if (/^gateway-([0-9]{4}-(?:0[1-9]|1[0-2]))\.jsonl$/.test(name)) return '1g';
  if (/^audit\.jsonl$/.test(name) || /^audit\.([0-9]{4}-(?:0[1-9]|1[0-2]))(?:\.([0-9]+))?\.jsonl$/.test(name)) return '1s';
  return null;
}

const EINSAM = /[\ud800-\udbff](?![\udc00-\udfff])|(?<![\ud800-\udbff])[\udc00-\udfff]/;
function einsamesSurrogat(w) {
  if (typeof w === 'string') return EINSAM.test(w);
  if (Array.isArray(w)) return w.some(einsamesSurrogat);
  if (w !== null && typeof w === 'object') return Object.entries(w).some(([k, v]) => EINSAM.test(k) || einsamesSurrogat(v));
  return false;
}

function geschlossen(w) {
  const keys = Object.keys(w).sort();
  if (keys.length !== GESCHLOSSEN.length || keys.some((k, i) => k !== GESCHLOSSEN[i])) return false;
  const schl = (v) => typeof v === 'string' && SCHLUESSEL.test(v);
  return w.aktionsname === 'ausgabe.gesperrt' && w.ergebnis === 'gesperrt' && w.fassung === 2
    && Number.isInteger(w.anzahl) && w.anzahl >= 1 && w.anzahl <= 4294967295
    && schl(w.grund) && schl(w.route) && schl(w.sitzung)
    && (w.klasse === null || schl(w.klasse)) && (w.kunde === null || schl(w.kunde))
    && typeof w.vorher === 'string' && HEX.test(w.vorher) && typeof w.zeit === 'string' && ZEIT.test(w.zeit);
}

const has = (o, k) => Object.prototype.hasOwnProperty.call(o, k);

// Die Zeile kanal.abgewiesen (Abschnitt 6).
const GRUENDE_PK = ['pk.hallo_fehlt', 'pk.hallo_falsch', 'pk.messung_gescheitert', 'pk.prozess_nicht_offen', 'pk.job_unbekannt', 'pk.prozess_beendet', 'pk.startzeit_weicht_ab', 'pk.pidversion_weicht_ab', 'pk.eingeschraenkt', 'pk.sid_nicht_erlaubt', 'pk.appcontainer_falsch', 'pk.uid_nicht_erlaubt', 'pk.gid_falsch'];
const GRUENDE_SUCH = ['such.dienst_stumm', 'such.lauf_unbekannt', 'such.sitzung_fremd', 'such.kennung_fremd', 'such.kennung_unmessbar'];
const grundAbgOk = (kanal, grund) => GRUENDE_PK.includes(grund) || (kanal === 'such' && GRUENDE_SUCH.includes(grund));
const ABG_FELDER = ['aktionsname', 'ergebnis', 'fassung', 'grund', 'kanal', 'route', 'sitzung', 'vorher', 'zeit'];
function geschlossenAbg(w) {
  const keys = Object.keys(w).sort();
  if (keys.length !== ABG_FELDER.length || keys.some((k, i) => k !== ABG_FELDER[i])) return false;
  const schl = (v) => typeof v === 'string' && SCHLUESSEL.test(v);
  return w.aktionsname === 'kanal.abgewiesen' && w.ergebnis === 'abgewiesen' && w.fassung === 2
    && grundAbgOk(w.kanal, w.grund) && schl(w.kanal) && (w.route === null || schl(w.route)) && (w.sitzung === null || schl(w.sitzung))
    && typeof w.vorher === 'string' && HEX.test(w.vorher) && typeof w.zeit === 'string' && ZEIT.test(w.zeit);
}
// Die Zeile probelauf.zaehlung (Abschnitt 6): acht Felder, keine Marker.
const PROGRAMME = ['suche', 'modellweg'];
const PROBE_FELDER = ['aktionsname', 'anzahl', 'ergebnis', 'fassung', 'programm', 'sitzung', 'vorher', 'zeit'];
function geschlossenProbe(w) {
  const keys = Object.keys(w).sort();
  if (keys.length !== PROBE_FELDER.length || keys.some((k, i) => k !== PROBE_FELDER[i])) return false;
  return w.aktionsname === 'probelauf.zaehlung' && w.ergebnis === 'an' && w.fassung === 2
    && Number.isInteger(w.anzahl) && w.anzahl >= 1 && w.anzahl <= 16
    && PROGRAMME.includes(w.programm) && typeof w.sitzung === 'string' && SCHLUESSEL.test(w.sitzung)
    && typeof w.vorher === 'string' && HEX.test(w.vorher) && typeof w.zeit === 'string' && ZEIT.test(w.zeit);
}
function zeileProbelauf(e, vorher) {
  const reihe = [['programm', PROGRAMME.includes(e.programm)], ['sitzung', typeof e.sitzung === 'string' && SCHLUESSEL.test(e.sitzung)], ['anzahl', Number.isInteger(e.anzahl) && e.anzahl >= 1 && e.anzahl <= 16], ['vorher', typeof vorher === 'string' && HEX.test(vorher)]];
  const falsch = reihe.find(([, ok]) => !ok);
  if (falsch) throw fehler(`feld_ungueltig:${falsch[0]}`);
  return jcs({ aktionsname: 'probelauf.zaehlung', anzahl: e.anzahl, ergebnis: 'an', fassung: 2, programm: e.programm, sitzung: e.sitzung, vorher, zeit: zeitText(e.zeit_ms) });
}
// Die Zeile suche.rueckfall (Abschnitt 6.5): acht Felder, grund aus drei Werten, route und sitzung Schluessel (kein null).
const RUECK_GRUENDE = ['keine_verbindung', 'frist', 'antwort_ungueltig'];
const RUECK_FELDER = ['aktionsname', 'ergebnis', 'fassung', 'grund', 'route', 'sitzung', 'vorher', 'zeit'];
function geschlossenRueck(w) {
  const keys = Object.keys(w).sort();
  if (keys.length !== RUECK_FELDER.length || keys.some((k, i) => k !== RUECK_FELDER[i])) return false;
  const schl = (v) => typeof v === 'string' && SCHLUESSEL.test(v);
  return w.aktionsname === 'suche.rueckfall' && w.ergebnis === 'lexikalisch' && w.fassung === 2
    && RUECK_GRUENDE.includes(w.grund) && schl(w.route) && schl(w.sitzung)
    && typeof w.vorher === 'string' && HEX.test(w.vorher) && typeof w.zeit === 'string' && ZEIT.test(w.zeit);
}
function zeileRueckfall(e, vorher) {
  const schl = (v) => typeof v === 'string' && SCHLUESSEL.test(v);
  const reihe = [['grund', RUECK_GRUENDE.includes(e.grund)], ['route', schl(e.route)], ['sitzung', schl(e.sitzung)], ['vorher', typeof vorher === 'string' && HEX.test(vorher)]];
  const falsch = reihe.find(([, ok]) => !ok);
  if (falsch) throw fehler(`feld_ungueltig:${falsch[0]}`);
  return jcs({ aktionsname: 'suche.rueckfall', ergebnis: 'lexikalisch', fassung: 2, grund: e.grund, route: e.route, sitzung: e.sitzung, vorher, zeit: zeitText(e.zeit_ms) });
}
// Die Zeile modellweg.aufruf (Abschnitt 6.7): Vertrag 8 legt sie fest, hier steht nur, was der Pruefer verlangt.
const MW_1 = ['aktionsname', 'betriebsart', 'ergebnis', 'fassung', 'grund', 'host', 'modell', 'pfad', 'route', 'sitzung', 'status', 'token_aus', 'token_ein', 'vorher', 'zeit'];
const MW_2 = ['aktionsname', 'betriebsart', 'ergebnis', 'fassung', 'grund', 'host', 'kopf', 'methode', 'pfad', 'pfadregel', 'route', 'sitzung', 'status', 'vorher', 'zeit', 'ziel'];
const MW_ERGEBNIS = ['weitergereicht', 'abgelehnt', 'ziel_fehler', 'leck_gesperrt'];
// Kostenfelder in openai-lokal (Vertrag 8, Abschnitt 8a; Nachtrag A85): alle fuenf oder keines, nur mit pfad und host; Kopplung hier geprueft.
const MW_KOSTEN = ['einheit', 'kosten', 'projekt', 'startlast', 'waehrung'];
const MW_KOSTEN_MAX = 8589934590000000;
function kostenMw(w) {
  const weiter = w.ergebnis === 'weitergereicht';
  const erfolg = Number.isInteger(w.status) && w.status >= 200 && w.status <= 299;
  const startlast = w.startlast === false || (w.startlast === true && weiter && erfolg);
  const projekt = w.projekt === null || (typeof w.projekt === 'string' && SCHLUESSEL.test(w.projekt));
  const leer = w.kosten === null && w.waehrung === null && w.einheit === null;
  const gesetzt = weiter && Number.isInteger(w.token_ein) && Number.isInteger(w.token_aus) && Number.isInteger(w.kosten) && w.kosten >= 0 && w.kosten <= MW_KOSTEN_MAX
    && typeof w.waehrung === 'string' && /^[A-Z]{3}$/.test(w.waehrung) && Number.isInteger(w.einheit) && w.einheit >= 0 && w.einheit <= 9;
  return startlast && projekt && (leer || gesetzt);
}
const MW_METHODEN = ['GET', 'HEAD', 'POST', 'PUT', 'PATCH', 'DELETE', 'OPTIONS'];
const MW_PFAD = /^(\*|\/|(\/(\*|[A-Za-z0-9._~-]+))+)$/;
const MW_HOST = /^(?=.{1,253}$)[a-z0-9](?:[a-z0-9-]{0,61}[a-z0-9])?(?:\.[a-z0-9](?:[a-z0-9-]{0,61}[a-z0-9])?)+$/;
const MW_REGEL = /^(\/\*|(\/[A-Za-z0-9._~-]+)+(\/\*)?)$/;
function geschlossenMw(w) {
  if (!['openai-lokal', 'kopf-einsetzen'].includes(w.betriebsart)) return false;
  const neu = has(w, 'pfad') || has(w, 'host');
  const kosten = w.betriebsart === 'openai-lokal' && neu && has(w, 'kosten');
  const soll = [...(w.betriebsart === 'openai-lokal' ? MW_1 : MW_2).filter((f) => neu || !['pfad', 'host'].includes(f)), ...(kosten ? MW_KOSTEN : [])].sort();
  const keys = Object.keys(w).sort();
  if (keys.length !== soll.length || keys.some((k, i) => k !== soll[i])) return false;
  const schl = (v) => typeof v === 'string' && SCHLUESSEL.test(v);
  const text = (v, re) => typeof v === 'string' && re.test(v);
  const u32 = (v) => v === null || (Number.isInteger(v) && v >= 0 && v <= 4294967295);
  const eigen = w.betriebsart === 'openai-lokal'
    ? typeof w.modell === 'string' && w.modell.length >= 1 && w.modell.length <= 128 && u32(w.token_ein) && u32(w.token_aus) && (!neu || w.host === null)
      && (!kosten || kostenMw(w))
    : (w.ziel === null || schl(w.ziel)) && (w.methode === null || MW_METHODEN.includes(w.methode))
      && (w.pfadregel === null || text(w.pfadregel, MW_REGEL)) && [null, 'ersetzt', 'keiner', 'abgewiesen', 'halter'].includes(w.kopf);
  const status = w.status === null ? w.betriebsart === 'kopf-einsetzen' : Number.isInteger(w.status) && w.status >= 100 && w.status <= 599;
  return w.aktionsname === 'modellweg.aufruf' && w.fassung === 2 && MW_ERGEBNIS.includes(w.ergebnis) && eigen && status
    && (w.grund === null || schl(w.grund)) && schl(w.route) && schl(w.sitzung)
    && (!neu || ((w.pfad === null || (text(w.pfad, MW_PFAD) && w.pfad.length <= 512)) && (w.host === null || text(w.host, MW_HOST))))
    && text(w.vorher, HEX) && text(w.zeit, ZEIT);
}
// Die Zeilen person.geloescht und person.auskunft (Vertrag 9, Abschnitt 8): sieben Felder je Zeile.
const PS = /^ps_[0-9a-f]{32}$/;
const handelndOk = (w, nullOk) => (w.handelnd === null ? nullOk : typeof w.handelnd === 'string' && PS.test(w.handelnd));
function geschlossenGeloescht(w) {
  const keys = Object.keys(w).sort();
  if (keys.join() !== ['aktionsname', 'ergebnis', 'fassung', 'handelnd', 'loeschmarke', 'vorher', 'zeit'].join()) return false;
  const marke = (w.ergebnis === 'geloescht' && typeof w.loeschmarke === 'string' && HEX.test(w.loeschmarke)) || (w.ergebnis === 'unbekannt' && w.loeschmarke === null);
  return w.aktionsname === 'person.geloescht' && marke && w.fassung === 2 && handelndOk(w, true)
    && typeof w.vorher === 'string' && HEX.test(w.vorher) && typeof w.zeit === 'string' && ZEIT.test(w.zeit);
}
function geschlossenAuskunft(w) {
  const keys = Object.keys(w).sort();
  if (keys.join() !== ['aktionsname', 'ergebnis', 'fassung', 'handelnd', 'vorher', 'zeilen', 'zeit'].join()) return false;
  const zahl = Number.isInteger(w.zeilen) && w.zeilen >= 0 && w.zeilen <= 4294967295;
  const zeilenOk = (w.ergebnis === 'geliefert' && zahl) || (w.ergebnis === 'unbekannt' && w.zeilen === 0);
  return w.aktionsname === 'person.auskunft' && zeilenOk && w.fassung === 2 && handelndOk(w, false)
    && typeof w.vorher === 'string' && HEX.test(w.vorher) && typeof w.zeit === 'string' && ZEIT.test(w.zeit);
}
// Die vier Zeilenarten der Entscheidungsstelle (Abschnitt 6.8): Vertrag 6 legt sie fest, hier steht nur,
// was der Pruefer verlangt.
const ST_SCHREIB = ['aktionsname', 'anfrage', 'digest', 'entscheidend', 'ergebnis', 'fassung', 'person', 'server', 'sitzung', 'vorher', 'werkzeug', 'zeit', 'zeit_anfrage', 'zeit_entscheidung'];
const ST_SITZUNG = ['aktionsname', 'ergebnis', 'fassung', 'grund', 'harness', 'kunde', 'route', 'sitzung', 'vorher', 'zeit'];
const ST_VORGANG = ['aktionsname', 'anfrage', 'aufrufer', 'ergebnis', 'fassung', 'grund', 'vorgang', 'vorher', 'zeit'];
const ST_ERGEBNIS = ['eingeloest', 'abgelehnt', 'abgelaufen', 'ohne_freigabe'];
// Die Arten von Vertrag 6, Abschnitt 3, und seit dem 16.12.2026 die drei Arten der Fassung 2 (Abschnitt 6.8).
const ST_AUFRUFER_1 = ['kern', 'hub', 'mensch', 'agent', 'takt', 'unbekannt'];
// Nachtrag 18.12.2026: die Art konsole und die vier Vorgaenge der Einsicht (Vertrag 6, Fassung 2, Abschnitte 4.6 und 15).
const ST_AUFRUFER_2 = [...ST_AUFRUFER_1, 'brain', 'brain_mensch', 'hersteller'];
const ST_AUFRUFER = [...ST_AUFRUFER_2, 'konsole'];
const ST_VORGAENGE_1 = ['mcp.anfragen', 'mcp.entscheiden', 'mcp.einloesen', 'mcp.offene', 'mcp.stand', 'ablauf.pruefen', 'person.pseudonym', 'worker.anfordern', 'entwurf.abnehmen'];
const ST_VORGAENGE = [...ST_VORGAENGE_1, 'einsicht.anfragen', 'antrag.bestaetigen', 'antrag.ergebnis', 'antrag.offene'];
// Nachtrag 21.12.2026: die Pflicht und die drei Vorgaenge des Herstellerzugangs (Vertrag 6, Fassung 2, Abschnitte 4.1 und 4.5),
// in anfrage auch die Zugangskennung hz-.
const ST_VORGAENGE_2 = [...ST_VORGAENGE, 'pflicht.aendern', 'hersteller.gewaehren', 'hersteller.beenden', 'hersteller.zugriff'];
const ST_ZUGANG = /^hz-[0-9]{1,15}-[1-9][0-9]{0,9}$/;
const ST_SITZUNGSARTEN = ['sitzung.gestartet', 'sitzung.abgelehnt'];
const ST_ANFRAGE = /^mf-[0-9]{1,15}-[1-9][0-9]{0,9}$/;
// Nachtrag 18.12.2026: in vorgang.abgelehnt auch die Antragskennung der Einsicht.
const ST_ANTRAG = /^an-[0-9]{1,15}-[1-9][0-9]{0,9}$/;
const ST_WERKZEUG = /^[A-Za-z0-9][A-Za-z0-9._-]{0,127}$/;
// Mutanten des Modells (nur zur Gegenprobe, Umgebungsvariable STELLE_MUTANT): S1 nimmt ein zusaetzliches Feld an,
// S2 prueft die Kopplung von entscheidend und zeit_entscheidung nicht, S3 laesst jede Art der Fassung 2 durch
// (kein Register), S4 kennt in aufrufer nur die sechs Arten von Fassung 1. Nachtrag 17.12.2026: S5 laesst ohne_freigabe mit
// Entscheidendem bei jedem Server zu, S6 auch fuer eine andere Person, S7 zu einer anderen Zeit, S8 sitzung null bei jedem Server.
// Nachtrag 18.12.2026: S9 kennt konsole nicht, S10 kennt die Vorgaenge der Einsicht nicht, S11 nimmt in anfrage nur mf-.
// Nachtrag 21.12.2026: S12 kennt die Vorgaenge von Pflicht und Herstellerzugang nicht, S13 nimmt in anfrage kein hz-, S14 laesst
// beim abgelaufenen Zugang eine Person zu, S15 laesst in pflicht.aenderung als zweite Person die erste zu.
// Nachtrag 21.12.2026 (Abschnitt 6.19): S16 laesst in sitzung.gefaltet alt gleich neu zu, S17 nimmt in eingang auch 1000, S18 kennt den
// Grund unbekannt nicht, S19 nimmt in platz auch Werte ueber 4294967295.
// Ohne die Variable bleibt die Ausgabe gleich.
const ST_MUTANT = process.env.STELLE_MUTANT ?? '';
const felderGenau = (w, soll) => {
  if (ST_MUTANT === 'S1') return soll.every((f) => has(w, f));
  const keys = Object.keys(w).sort();
  const s = [...soll].sort();
  return keys.length === s.length && keys.every((k, i) => k === s[i]);
};
function geschlossenSchreib(w) {
  if (!felderGenau(w, ST_SCHREIB)) return false;
  const ps = (v) => typeof v === 'string' && PS.test(v);
  const zeit = (v) => typeof v === 'string' && ZEIT.test(v);
  if (!(w.entscheidend === null || ps(w.entscheidend))) return false;
  if (!(w.zeit_entscheidung === null || zeit(w.zeit_entscheidung))) return false;
  const ent = w.entscheidend !== null;
  if (ST_MUTANT !== 'S2' && ent !== (w.zeit_entscheidung !== null)) return false;
  // Nachtrag 17.12.2026: Die Zeile trennt brain und brain_mensch nicht (kein Feld fuer die Art). Engste Bindung: ohne_freigabe
  // nennt einen Entscheidenden nur beim Server brain, nur die Person selbst und nur zur Zeit der Anfrage; sitzung null nur beim Server brain.
  const brain = ST_MUTANT === 'S5' || w.server === 'brain';
  const selbst = brain && ent && (ST_MUTANT === 'S6' || w.entscheidend === w.person) && (ST_MUTANT === 'S7' || w.zeit_entscheidung === w.zeit_anfrage);
  // eingeloest und abgelehnt nennen den Entscheidenden, ohne_freigabe keinen oder die Person selbst (wie oben), abgelaufen beides.
  const kopplung = ['eingeloest', 'abgelehnt'].includes(w.ergebnis) ? ent : (w.ergebnis === 'ohne_freigabe' ? (!ent || selbst) : w.ergebnis === 'abgelaufen');
  const sitzungOk = w.sitzung === null ? (ST_MUTANT === 'S8' || w.server === 'brain') : typeof w.sitzung === 'string' && SCHLUESSEL.test(w.sitzung);
  return w.aktionsname === 'mcp.schreibaufruf' && w.fassung === 2 && ST_ERGEBNIS.includes(w.ergebnis) && kopplung
    && typeof w.anfrage === 'string' && ST_ANFRAGE.test(w.anfrage)
    && typeof w.digest === 'string' && HEX.test(w.digest) && ps(w.person)
    && typeof w.server === 'string' && SCHLUESSEL.test(w.server)
    && sitzungOk
    && typeof w.werkzeug === 'string' && ST_WERKZEUG.test(w.werkzeug)
    && zeit(w.zeit_anfrage) && typeof w.vorher === 'string' && HEX.test(w.vorher) && zeit(w.zeit);
}
function geschlossenSitzung(w) {
  if (!felderGenau(w, ST_SITZUNG) || !ST_SITZUNGSARTEN.includes(w.aktionsname)) return false;
  const gestartet = w.aktionsname === 'sitzung.gestartet';
  const grund = w.grund === null ? gestartet : (!gestartet && typeof w.grund === 'string' && SCHLUESSEL.test(w.grund));
  return w.ergebnis === (gestartet ? 'gestartet' : 'abgelehnt') && grund && w.fassung === 2
    && ['harness', 'kunde', 'route', 'sitzung'].every((k) => schlNull(w[k]))
    && typeof w.vorher === 'string' && HEX.test(w.vorher) && typeof w.zeit === 'string' && ZEIT.test(w.zeit);
}
function geschlossenVorgang(w) {
  if (!felderGenau(w, ST_VORGANG)) return false;
  return w.aktionsname === 'vorgang.abgelehnt' && w.ergebnis === 'abgelehnt' && w.fassung === 2
    && (w.anfrage === null || (typeof w.anfrage === 'string' && (ST_ANFRAGE.test(w.anfrage) || (ST_MUTANT !== 'S11' && ST_ANTRAG.test(w.anfrage))
      || (ST_MUTANT !== 'S13' && ST_ZUGANG.test(w.anfrage)))))
    && (ST_MUTANT === 'S4' ? ST_AUFRUFER_1 : (ST_MUTANT === 'S9' ? ST_AUFRUFER_2 : ST_AUFRUFER)).includes(w.aufrufer) && typeof w.grund === 'string' && SCHLUESSEL.test(w.grund)
    && (ST_MUTANT === 'S10' ? ST_VORGAENGE_1 : (ST_MUTANT === 'S12' ? ST_VORGAENGE : ST_VORGAENGE_2)).includes(w.vorgang)
    && typeof w.vorher === 'string' && HEX.test(w.vorher) && typeof w.zeit === 'string' && ZEIT.test(w.zeit);
}
// Die Zeile lauf.harness (Abschnitt 6.9): elf Felder, argv nur als Auszug (Name des Harness, Optionsnamen, die Werte von
// --model und der Effort-Option des Harness), modell null nur bei copilot, effort eine Stufe oder null.
const LH_FELDER = ['aktionsname', 'argv', 'effort', 'ergebnis', 'fassung', 'harness', 'modell', 'route', 'sitzung', 'vorher', 'zeit'];
const LH_EFFORT_OPTION = { claude: '--effort', copilot: '--reasoning-effort', pi: '--thinking', opencode: null };
const LH_MODELL = /^[A-Za-z0-9._:\/@+-]{1,128}$/;
const LH_EFFORT = /^[a-z]{1,16}$/;
const LH_OPTION = /^--[A-Za-z0-9][A-Za-z0-9-]*$/;
function argvAuszugOk(argv, harness) {
  const teile = argv.split(' ');
  if (teile[0] !== harness) return false;
  for (let i = 1; i < teile.length; i += 1) {
    const t = teile[i];
    if (!LH_OPTION.test(t)) return false;
    const form = t === '--model' ? LH_MODELL : (t === LH_EFFORT_OPTION[harness] ? LH_EFFORT : null);
    if (form !== null) {
      i += 1;
      if (i >= teile.length || !form.test(teile[i])) return false;
    }
  }
  return true;
}
function geschlossenHarness(w) {
  if (!felderGenau(w, LH_FELDER) || !has(LH_EFFORT_OPTION, w.harness)) return false;
  const modellOk = w.modell === null ? w.harness === 'copilot' : (typeof w.modell === 'string' && LH_MODELL.test(w.modell));
  return w.aktionsname === 'lauf.harness' && w.ergebnis === 'vor_uebergabe' && w.fassung === 2
    && typeof w.argv === 'string' && argvAuszugOk(w.argv, w.harness)
    && (w.effort === null || (typeof w.effort === 'string' && LH_EFFORT.test(w.effort))) && modellOk
    && typeof w.route === 'string' && SCHLUESSEL.test(w.route) && typeof w.sitzung === 'string' && SCHLUESSEL.test(w.sitzung)
    && typeof w.vorher === 'string' && HEX.test(w.vorher) && typeof w.zeit === 'string' && ZEIT.test(w.zeit);
}
// Die Zeilen regel.geaendert und regel.abgelehnt (Abschnitt 6.6): vierzehn Felder, alte und neue Datei nur als Pruefsumme.
const RG_FELDER = ['aktionsname', 'alt', 'antrag', 'code', 'ebene', 'ergebnis', 'fassung', 'handelnd', 'neu', 'pflicht', 'vorher', 'zeit', 'ziel', 'zweiter'];
const RG_ARTEN = ['regel.geaendert', 'regel.abgelehnt'];
const RG_ANTRAG = /^an-[0-9]{1,15}-[1-9][0-9]{0,9}$/;
function geschlossenRegel(w) {
  if (!felderGenau(w, RG_FELDER) || !RG_ARTEN.includes(w.aktionsname)) return false;
  const ge = w.aktionsname === 'regel.geaendert';
  const txt = (v, re) => typeof v === 'string' && re.test(v);
  // Kopplungen: code null genau bei geaendert; neu und ebene null nur bei abgelehnt; antrag und zweiter zusammen,
  // zweiter nie handelnd; ziel folgt ebene, bei firma null, bei abgelehnt darf es fehlen.
  const codeOk = w.code === null ? ge : (!ge && txt(w.code, SCHLUESSEL));
  const neuOk = w.neu === null ? !ge : txt(w.neu, HEX);
  const zweiterOk = (w.antrag === null && w.zweiter === null)
    || (txt(w.antrag, RG_ANTRAG) && txt(w.zweiter, PS) && w.zweiter !== w.handelnd);
  const zielOk = (re) => txt(w.ziel, re) || (!ge && w.ziel === null);
  // handelnd ein Pseudonym; der feste Ersatz unbekannt nur bei abgelehnt und ohne Antrag (Abschnitt 6.6, A135)
  const handelndRegel = txt(w.handelnd, PS) || (!ge && w.handelnd === 'unbekannt' && w.antrag === null);
  const ebeneOk = w.ebene === null ? (!ge && w.ziel === null)
    : (w.ebene === 'firma' ? w.ziel === null
      : (w.ebene === 'gruppe' ? zielOk(SCHLUESSEL) : (w.ebene === 'nutzer' ? zielOk(PS) : false)));
  return w.ergebnis === (ge ? 'geaendert' : 'abgelehnt') && w.fassung === 2
    && (w.alt === null || txt(w.alt, HEX)) && neuOk && codeOk && handelndRegel && zweiterOk && ebeneOk
    && (w.pflicht === null || txt(w.pflicht, SCHLUESSEL)) && txt(w.vorher, HEX) && txt(w.zeit, ZEIT);
}
// Die Zeile entwurf.abgenommen (Abschnitt 6.12): sieben Felder, handelnd ein Pseudonym, inhalt ein sha256.
const EA_FELDER = ['aktionsname', 'ergebnis', 'fassung', 'handelnd', 'inhalt', 'vorher', 'zeit'];
function geschlossenEntwurf(w) {
  if (!felderGenau(w, EA_FELDER)) return false;
  return w.aktionsname === 'entwurf.abgenommen' && w.ergebnis === 'abgenommen' && w.fassung === 2
    && typeof w.handelnd === 'string' && PS.test(w.handelnd) && typeof w.inhalt === 'string' && HEX.test(w.inhalt)
    && typeof w.vorher === 'string' && HEX.test(w.vorher) && typeof w.zeit === 'string' && ZEIT.test(w.zeit);
}
// Die Zeilen des Herstellerzugangs und der Pflicht (Abschnitt 6.18, Nachtrag 21.12.2026): Vertrag 6, Fassung 2, Abschnitte
// 4.1 und 4.5, legt sie fest; hier steht, was der Pruefer verlangt.
const HZ_ARTEN = ['hersteller.zugang', 'hersteller.zugriff', 'pflicht.aenderung'];
const HZ_FELDER = {
  'hersteller.zugang': ['aktionsname', 'bis', 'ergebnis', 'fall', 'fassung', 'person', 'vorher', 'zeit', 'zugang'],
  'hersteller.zugriff': ['aktionsname', 'ergebnis', 'fassung', 'vorher', 'zeit', 'zugang'],
  'pflicht.aenderung': ['aktionsname', 'antrag', 'ergebnis', 'fassung', 'person', 'pflicht', 'vorher', 'wert', 'zeit', 'zweiter'],
};
function geschlossenHz(w) {
  if (!HZ_ARTEN.includes(w.aktionsname) || !felderGenau(w, HZ_FELDER[w.aktionsname])) return false;
  const ps = (v) => typeof v === 'string' && PS.test(v);
  const zugang = typeof w.zugang === 'string' && ST_ZUGANG.test(w.zugang);
  const kopf = w.fassung === 2 && typeof w.vorher === 'string' && HEX.test(w.vorher) && typeof w.zeit === 'string' && ZEIT.test(w.zeit);
  if (w.aktionsname === 'hersteller.zugang') {
    const befristet = w.bis !== null;
    const bisOk = !befristet || (typeof w.bis === 'string' && ZEIT.test(w.bis));
    const ab = w.ergebnis === 'abgelaufen';
    // die Uhr beendet den Zugang ohne Person, sonst nennt die Zeile die Person; nur ein befristeter Zugang laeuft ab
    const personOk = w.person === null ? ab : ps(w.person) && (ST_MUTANT === 'S14' || !ab);
    return kopf && bisOk && ['gewaehrt', 'beendet', 'abgelaufen'].includes(w.ergebnis) && (!ab || befristet)
      && w.fall === (befristet ? 'befristet' : 'dauerhaft') && personOk && zugang;
  }
  if (w.aktionsname === 'hersteller.zugriff') return kopf && w.ergebnis === 'erlaubt' && zugang;
  const zweiterOk = w.zweiter === null || (ps(w.zweiter) && (ST_MUTANT === 'S15' || w.zweiter !== w.person));
  return kopf && typeof w.antrag === 'string' && ST_ANTRAG.test(w.antrag) && ['antrag', 'abgelaufen'].includes(w.ergebnis)
    && ps(w.person) && typeof w.pflicht === 'string' && SCHLUESSEL.test(w.pflicht) && typeof w.wert === 'boolean' && zweiterOk;
}
const stelleForm = (w) => (w.aktionsname === 'mcp.schreibaufruf' ? geschlossenSchreib(w)
  : (ST_SITZUNGSARTEN.includes(w.aktionsname) ? geschlossenSitzung(w)
    : (w.aktionsname === 'vorgang.abgelehnt' ? geschlossenVorgang(w)
      : (w.aktionsname === 'entwurf.abgenommen' ? geschlossenEntwurf(w) : true))));
const ST_ARTEN = ['mcp.schreibaufruf', 'sitzung.gestartet', 'sitzung.abgelehnt', 'vorgang.abgelehnt', 'entwurf.abgenommen'];
// Die drei Zeilen des Freigabe-Ankers (Abschnitt 6.11): kern.bestaetigt mit 13 Feldern, kern.ausgerollt mit 10,
// kern.abgelehnt mit 9. Mutanten des Modells (nur zur Gegenprobe, Umgebungsvariable ANKER_MUTANT): K1 nimmt ein
// zusaetzliches Feld an, K2 prueft die Kopplung von handelnd und person nicht, K3 nimmt bei kern.bestaetigt eine
// kennung null an. Ohne die Variable bleibt die Ausgabe gleich.
const ANKER_MUTANT = process.env.ANKER_MUTANT ?? '';
const AK_FELDER = {
  'kern.bestaetigt': ['aktion', 'aktionsname', 'begruendung_sha256', 'ergebnis', 'fassung', 'handelnd', 'kennung', 'kern_fassung', 'paket_sha256', 'person', 'quelle', 'vorher', 'zeit'],
  'kern.ausgerollt': ['aktion', 'aktionsname', 'alt_paket_sha256', 'ergebnis', 'fassung', 'kennung', 'kern_fassung', 'paket_sha256', 'vorher', 'zeit'],
  'kern.abgelehnt': ['aktionsname', 'code', 'ergebnis', 'fassung', 'kennung', 'stelle', 'vorgang', 'vorher', 'zeit'],
};
const AK_ARTEN = Object.keys(AK_FELDER);
const AK_KENNUNG = /^as-[0-9]{1,20}-[0-9]{1,20}$/;
const AK_CODE = /^anker\.[a-z_]{1,40}$/;
const AK_QUELLE = /^([0-9a-f]{40}|[0-9a-f]{64})$/;
const AK_VORGAENGE = ['kern.bestaetigen', 'kern.zurueck', 'kern.abbrechen', 'ausrollen'];
function geschlossenAnker(w) {
  const soll = AK_FELDER[w.aktionsname];
  if (soll === undefined) return false;
  const felder = ANKER_MUTANT === 'K1' ? soll.every((f) => has(w, f))
    : Object.keys(w).length === soll.length && soll.every((f) => has(w, f));
  const txt = (v, re) => typeof v === 'string' && re.test(v);
  const gemeinsam = w.fassung === 2 && txt(w.vorher, HEX) && txt(w.zeit, ZEIT);
  const aktion = w.aktion === 'ausrollen' || w.aktion === 'zurueck';
  const kf = Number.isSafeInteger(w.kern_fassung) && w.kern_fassung >= 1;
  let art;
  if (w.aktionsname === 'kern.bestaetigt') {
    const person = ANKER_MUTANT === 'K2'
      ? ['orchestrator', 'mensch'].includes(w.handelnd) && (w.person === null || txt(w.person, PS))
      : (w.handelnd === 'orchestrator' && w.person === null) || (w.handelnd === 'mensch' && txt(w.person, PS));
    const kennung = txt(w.kennung, AK_KENNUNG) || (ANKER_MUTANT === 'K3' && w.kennung === null);
    art = w.ergebnis === 'bestaetigt' && aktion && kf && person && kennung && txt(w.quelle, AK_QUELLE)
      && txt(w.begruendung_sha256, HEX) && txt(w.paket_sha256, HEX);
  } else if (w.aktionsname === 'kern.ausgerollt') {
    art = w.ergebnis === 'ausgerollt' && aktion && kf && txt(w.kennung, AK_KENNUNG)
      && txt(w.alt_paket_sha256, HEX) && txt(w.paket_sha256, HEX);
  } else {
    art = w.ergebnis === 'abgelehnt' && txt(w.code, AK_CODE) && (w.kennung === null || txt(w.kennung, AK_KENNUNG))
      && (w.stelle === 'dienst' || w.stelle === 'ausroller') && AK_VORGAENGE.includes(w.vorgang);
  }
  return felder && art && gemeinsam;
}
// Die Zeile braind.zugriff (Abschnitt 6.15): zehn Felder, handelnd ein Pseudonym oder null, weg aus der geschlossenen Liste,
// ergebnis geliefert genau bei status 200 bis 299, bei abgelehnt anzahl 0. Mutanten des Modells (nur zur Gegenprobe,
// Umgebungsvariable ZUGRIFF_MUTANT): Z1 nimmt ein zusaetzliches Feld an, Z2 prueft die Kopplung von status und ergebnis
// nicht, Z3 nimmt bei abgelehnt eine anzahl ueber 0 an, Z4 nimmt jeden Schluessel als weg an. Ohne die Variable bleibt die
// Ausgabe gleich.
const ZUGRIFF_MUTANT = process.env.ZUGRIFF_MUTANT ?? '';
const ZG_FELDER = ['aktionsname', 'anzahl', 'ergebnis', 'fassung', 'gesperrt', 'handelnd', 'status', 'vorher', 'weg', 'zeit'];
const ZG_WEGE = ['anmelden', 'abmelden', 'ereignis', 'ich', 'raeume', 'suche', 'notiz.lesen', 'datei.lesen', 'notiz.anlegen', 'notiz.aendern',
  'klasse.setzen', 'hochladen', 'freigabe.stand', 'freigabe.einloesen', 'chat.routen', 'chat', 'vorschlag.bestaetigen', 'vorschlag.verwerfen',
  'diagnose', 'unbekannt'];
const ZG_MAX = 4294967295;
function geschlossenZugriff(w) {
  const felder = ZUGRIFF_MUTANT === 'Z1' ? ZG_FELDER.every((f) => has(w, f)) : felderGenau(w, ZG_FELDER);
  if (!felder) return false;
  const zaehler = (v) => Number.isSafeInteger(v) && v >= 0 && v <= ZG_MAX;
  if (!Number.isSafeInteger(w.status) || w.status < 100 || w.status > 599) return false;
  const geliefert = w.status >= 200 && w.status <= 299;
  const ergebnisOk = ZUGRIFF_MUTANT === 'Z2' ? ['geliefert', 'abgelehnt'].includes(w.ergebnis)
    : w.ergebnis === (geliefert ? 'geliefert' : 'abgelehnt');
  const anzahlOk = zaehler(w.anzahl) && (w.ergebnis === 'geliefert' || w.anzahl === 0 || ZUGRIFF_MUTANT === 'Z3');
  const wegOk = typeof w.weg === 'string' && (ZUGRIFF_MUTANT === 'Z4' ? SCHLUESSEL.test(w.weg) : ZG_WEGE.includes(w.weg));
  return w.aktionsname === 'braind.zugriff' && w.fassung === 2 && ergebnisOk && anzahlOk && zaehler(w.gesperrt)
    && handelndOk(w, true) && wegOk && typeof w.vorher === 'string' && HEX.test(w.vorher) && typeof w.zeit === 'string' && ZEIT.test(w.zeit);
}
// Die Zeile uebergang (Abschnitt 6.17): dreizehn Felder, schritt apply oder rollback, ergebnis fertig bei apply und
// zurueckgerollt bei rollback (die Laufzustaende des Journals), lauf ab 1, drei Klassenhashes als Hash oder null,
// bericht_sha256 immer ein Hash, zwei Zaehler als ganze Zahl von 0 bis 4294967295. Die Quelle nennt Abschnitt 6.17 nicht.
const UB_FELDER = ['aktionsname', 'befunde', 'bericht_sha256', 'einheiten', 'ergebnis', 'fassung', 'klassen_sha256', 'lauf', 'regeln_sha256',
  'schritt', 'stand_sha256', 'vorher', 'zeit'];
const UB_SCHRITTE = { apply: 'fertig', rollback: 'zurueckgerollt' };
function geschlossenUebergang(w) {
  if (!felderGenau(w, UB_FELDER)) return false;
  const zaehler = (v) => Number.isSafeInteger(v) && v >= 0 && v <= ZG_MAX;
  const hashOderNull = (v) => v === null || (typeof v === 'string' && HEX.test(v));
  return w.aktionsname === 'uebergang' && w.fassung === 2 && has(UB_SCHRITTE, w.schritt) && w.ergebnis === UB_SCHRITTE[w.schritt]
    && Number.isSafeInteger(w.lauf) && w.lauf >= 1 && w.lauf <= ZG_MAX
    && hashOderNull(w.klassen_sha256) && hashOderNull(w.regeln_sha256) && hashOderNull(w.stand_sha256)
    && typeof w.bericht_sha256 === 'string' && HEX.test(w.bericht_sha256)
    && zaehler(w.einheiten) && zaehler(w.befunde)
    && typeof w.vorher === 'string' && HEX.test(w.vorher) && typeof w.zeit === 'string' && ZEIT.test(w.zeit);
}
// Die Zeile sitzung.gefaltet (Abschnitt 6.19): zehn Felder, ergebnis gefaltet, alt und neu zwei verschiedene Schluessel, grund aus vier Woertern,
// platz ganze Zahl von 0 bis 4294967295, eingang ganze Zahl von 0 bis 999. Die Quelle ist sitzung; die Faelle nehmen brain als Behaelter.
const FA_FELDER = ['aktionsname', 'alt', 'eingang', 'ergebnis', 'fassung', 'grund', 'neu', 'platz', 'vorher', 'zeit'];
const FA_GRUENDE = ['wecken', 'nachricht', 'fortsetzen', 'unbekannt'];
function geschlossenFaltung(w) {
  if (!felderGenau(w, FA_FELDER)) return false;
  const schluessel = (v) => typeof v === 'string' && SCHLUESSEL.test(v);
  const eingangMax = ST_MUTANT === 'S17' ? 1000 : 999;
  const platzMax = ST_MUTANT === 'S19' ? Number.MAX_SAFE_INTEGER : ZG_MAX;
  const gruende = ST_MUTANT === 'S18' ? FA_GRUENDE.filter((g) => g !== 'unbekannt') : FA_GRUENDE;
  return w.aktionsname === 'sitzung.gefaltet' && w.fassung === 2 && w.ergebnis === 'gefaltet'
    && schluessel(w.alt) && schluessel(w.neu) && (ST_MUTANT === 'S16' || w.alt !== w.neu)
    && typeof w.grund === 'string' && gruende.includes(w.grund)
    && Number.isSafeInteger(w.platz) && w.platz >= 0 && w.platz <= platzMax
    && Number.isSafeInteger(w.eingang) && w.eingang >= 0 && w.eingang <= eingangMax
    && typeof w.vorher === 'string' && HEX.test(w.vorher) && typeof w.zeit === 'string' && ZEIT.test(w.zeit);
}
// Register (Abschnitt 3): Eine Zeile der Fassung 2 mit einem Aktionsnamen, den Vertrag 5 nicht nennt, ist form_falsch.
// Gruppe "fremd": die Form steht in einem anderen Vertrag. Die Gruppe "angemeldet" ist seit dem Bau der Regelzeilen (6.6) leer.
// Nachtrag 21.12.2026: ohne hersteller.zugang, hersteller.zugriff und pflicht.aenderung; ihre Form steht in Abschnitt 6.18.
const REG_FREMD = ['protokoll.einsicht', 'vorgang.gedrosselt',
  'modell.aufruf', 'fall.freitext', 'mcp.schein_abgelehnt', 'halter.leck_gesperrt', 'halter.pfad_verboten', 'halter.anmeldung_uebergeben', 'wissen.geschrieben', 'wissen.schreiben.abgelehnt',
  'klasse.erlaubt', 'lauf.melden', 'sitzung.abgemeldet',
  // Vertrag sicherung, Abschnitte 10.3 und 20 (Entscheid des Orchestrators, 17.12.2026)
  'rueckspiel.uebernommen', 'rueckspiel.abgelehnt', 'sicherung.quarantaene'];
const REG_MIT_FORM = ['ausgabe.gesperrt', 'kanal.abgewiesen', 'probelauf.zaehlung', 'suche.rueckfall', 'ordnermarke.geloest', 'ordnermarke.gesenkt',
  'person.geloescht', 'person.auskunft', 'modellweg.aufruf', 'lauf.harness', ...ST_ARTEN, ...RG_ARTEN, ...AK_ARTEN, 'braind.zugriff', 'kette.gekuerzt', 'uebergang',
  ...HZ_ARTEN, 'sitzung.gefaltet'];
// Die Zeile kette.gekuerzt (Abschnitt 5.8): genau acht Felder, ergebnis geloescht, bis_monat JJJJ-MM, anzahl ab 1, frist_tage 1 bis 36500.
const GK_FELDER = ['aktionsname', 'anzahl', 'bis_monat', 'ergebnis', 'fassung', 'frist_tage', 'vorher', 'zeit'];
const ganz = (v, von, bis) => Number.isInteger(v) && v >= von && v <= bis;
function geschlossenGekuerzt(w) {
  const k = Object.keys(w).sort();
  return k.length === GK_FELDER.length && k.every((x, i) => x === GK_FELDER[i]) && w.ergebnis === 'geloescht'
    && typeof w.bis_monat === 'string' && /^\d{4}-(0[1-9]|1[0-2])$/.test(w.bis_monat)
    && ganz(w.anzahl, 1, 96360) && ganz(w.frist_tage, 1, 36500);
}
const imRegister = (art) => ST_MUTANT === 'S3' || REG_MIT_FORM.includes(art) || REG_FREMD.includes(art);
// Die Zeilen ordnermarke.geloest und ordnermarke.gesenkt (Abschnitt 6.4): zehn Felder je Zeile, marke ist eine zufaellige Kennung.
// Mutanten des Modells (nur zur Gegenprobe, Umgebungsvariable ORDNERMARKE_MUTANT): O1 nimmt ein zusaetzliches Feld an,
// O2 prueft die Form von marke nicht, O3 nimmt geloest mit klasse_neu an. Ohne die Variable bleibt die Ausgabe gleich.
const MUTANT = process.env.ORDNERMARKE_MUTANT ?? '';
const ORD_ARTEN = ['ordnermarke.geloest', 'ordnermarke.gesenkt'];
const ORD_FELDER = ['aktionsname', 'ergebnis', 'fassung', 'klasse_alt', 'klasse_neu', 'kunde_alt', 'kunde_neu', 'marke', 'vorher', 'zeit'];
const MARKE = /^[0-9a-f]{32}$/;
const schlNull = (v) => v === null || (typeof v === 'string' && SCHLUESSEL.test(v));
// Der erste falsche Wert in der Reihenfolge des Schreibers: erst die Form je Feld, dann die Kopplung; null, wenn alles passt.
function ordFehler(w) {
  if (!ORD_ARTEN.includes(w.aktionsname)) return 'aktionsname';
  if (typeof w.marke !== 'string' || (MUTANT !== 'O2' && !MARKE.test(w.marke))) return 'marke';
  for (const f of ['klasse_alt', 'klasse_neu', 'kunde_alt', 'kunde_neu']) if (!schlNull(w[f])) return f;
  if (w.aktionsname === 'ordnermarke.geloest') {
    if (w.klasse_alt === null && w.kunde_alt === null) return 'klasse_alt';
    if (w.klasse_neu !== null && MUTANT !== 'O3') return 'klasse_neu';
    if (w.kunde_neu !== null) return 'kunde_neu';
  } else {
    if (w.klasse_neu === null || w.klasse_neu === w.klasse_alt) return 'klasse_neu';
    if (w.kunde_neu !== w.kunde_alt) return 'kunde_neu';
  }
  return null;
}
function geschlossenOrd(w) {
  const keys = Object.keys(w).sort();
  const formOk = MUTANT === 'O1' ? ORD_FELDER.every((k) => keys.includes(k)) : keys.length === ORD_FELDER.length && keys.every((k, i) => k === ORD_FELDER[i]);
  return formOk && w.ergebnis === 'ausgefuehrt' && w.fassung === 2 && ordFehler(w) === null
    && typeof w.vorher === 'string' && HEX.test(w.vorher) && typeof w.zeit === 'string' && ZEIT.test(w.zeit);
}
function zeileOrdnermarke(e, vorher) {
  const f = ordFehler(e);
  if (f !== null) throw fehler(`feld_ungueltig:${f}`);
  if (typeof vorher !== 'string' || !HEX.test(vorher)) throw fehler('feld_ungueltig:vorher');
  return jcs({ aktionsname: e.aktionsname, ergebnis: 'ausgefuehrt', fassung: 2, klasse_alt: e.klasse_alt, klasse_neu: e.klasse_neu, kunde_alt: e.kunde_alt, kunde_neu: e.kunde_neu, marke: e.marke, vorher, zeit: zeitText(e.zeit_ms) });
}
function zeileAbgewiesen(e, vorher) {
  const schl = (v) => typeof v === 'string' && SCHLUESSEL.test(v);
  const reihe = [['grund', grundAbgOk(e.kanal, e.grund)], ['kanal', schl(e.kanal)], ['route', e.route === null || schl(e.route)], ['sitzung', e.sitzung === null || schl(e.sitzung)], ['vorher', typeof vorher === 'string' && HEX.test(vorher)]];
  const falsch = reihe.find(([, ok]) => !ok);
  if (falsch) throw fehler(`feld_ungueltig:${falsch[0]}`);
  return jcs({ aktionsname: 'kanal.abgewiesen', ergebnis: 'abgewiesen', fassung: 2, grund: e.grund, kanal: e.kanal, route: e.route, sitzung: e.sitzung, vorher, zeit: zeitText(e.zeit_ms) });
}

function bytesVon(d) {
  return d.inhalt_b64 !== undefined ? Buffer.from(d.inhalt_b64, 'base64') : Buffer.from(d.inhalt, 'utf8');
}

function sekunden(zeit) {
  if (typeof zeit !== 'string' || !ZEIT.test(zeit)) return null;
  const ms = Date.parse(zeit);
  if (!Number.isFinite(ms) || ms < 0 || new Date(ms).toISOString() !== zeit) return null;
  return ms / 1000;
}

// nach(datei, werte, index): wird nach jeder Datei gerufen; gibt null oder { datei, zeile, grund } zurueck (Abschnitt 5.4).
// werte ist null fuer eine Datei ohne Zeile, sonst { erste_vorher, von, bis, letzte }.
function pruefe(dateien, { vorher = NULL64, letzte = null, nach = null, sicht = null, schluss = null } = {}) {
  let prev = vorher;
  let n = 0;
  let letzteDatei = dateien.length ? dateien[dateien.length - 1].name : null;
  let letzteNr = null;
  const rot = (datei, zeile, grund) => ({ bruch: { datei, grund, zeile }, letzte: null, ok: false, zeilen: n });
  for (const [index, d] of dateien.entries()) {
    if (d.fehlt) return rot(d.name, null, 'datei_nicht_lesbar');
    const buf = bytesVon(d);
    const werte = { erste_vorher: prev, von: null, bis: null, letzte: null };
    let inDatei = 0;
    if (buf.length === 0) {
      const b = nach?.(d, null, index);
      if (b) return rot(b.datei, b.zeile, b.grund);
      continue;
    }
    const stuecke = [];
    let start = 0;
    for (let i = 0; i < buf.length; i += 1) if (buf[i] === 0x0a) { stuecke.push(buf.subarray(start, i)); start = i + 1; }
    const unvollstaendig = start < buf.length;
    if (unvollstaendig) stuecke.push(buf.subarray(start));
    for (let i = 0; i < stuecke.length; i += 1) {
      const nr = i + 1;
      const roh = stuecke[i];
      if (unvollstaendig && i === stuecke.length - 1) return rot(d.name, nr, 'letzte_zeile_unvollstaendig');
      if (roh.length === 0 || roh.length > ZEILE_MAX) return rot(d.name, nr, 'zeile_unlesbar');
      let text;
      let w;
      try { text = new TextDecoder('utf-8', { fatal: true, ignoreBOM: true }).decode(roh); w = JSON.parse(text); } catch { return rot(d.name, nr, 'zeile_unlesbar'); }
      if (w === null || typeof w !== 'object' || Array.isArray(w) || einsamesSurrogat(w)) return rot(d.name, nr, 'zeile_unlesbar');
      let fas;
      if (has(w, 'fassung')) {
        if (w.fassung !== 2) return rot(d.name, nr, 'form_falsch');
        fas = '2';
      } else {
        fas = familie(d.name);
        if (fas === null) return rot(d.name, nr, 'fassung_fehlt');
      }
      if (has(w, 'kettenbruch')) return rot(d.name, nr, typeof w.kettenbruch === 'string' ? `angekuendigt:${w.kettenbruch}` : 'form_falsch');
      if (!has(w, 'vorher')) return rot(d.name, nr, 'vorher_fehlt');
      if (w.vorher !== prev) return rot(d.name, nr, 'kette_gebrochen');
      if (fas === '2') {
        if (jcs(w) !== text) return rot(d.name, nr, 'nicht_kanonisch');
        if (typeof w.zeit !== 'string' || !ZEIT.test(w.zeit) || typeof w.aktionsname !== 'string' || typeof w.ergebnis !== 'string') return rot(d.name, nr, 'form_falsch');
      }
      if (w.aktionsname === 'ausgabe.gesperrt' && (fas !== '2' || !geschlossen(w))) return rot(d.name, nr, 'form_falsch');
      if (w.aktionsname === 'kanal.abgewiesen' && (fas !== '2' || !geschlossenAbg(w))) return rot(d.name, nr, 'form_falsch');
      if (w.aktionsname === 'probelauf.zaehlung' && (fas !== '2' || !geschlossenProbe(w))) return rot(d.name, nr, 'form_falsch');
      if (w.aktionsname === 'suche.rueckfall' && (fas !== '2' || !geschlossenRueck(w))) return rot(d.name, nr, 'form_falsch');
      if (ORD_ARTEN.includes(w.aktionsname) && (fas !== '2' || !geschlossenOrd(w))) return rot(d.name, nr, 'form_falsch');
      if (w.aktionsname === 'person.geloescht' && (fas !== '2' || !geschlossenGeloescht(w))) return rot(d.name, nr, 'form_falsch');
      if (w.aktionsname === 'person.auskunft' && (fas !== '2' || !geschlossenAuskunft(w))) return rot(d.name, nr, 'form_falsch');
      if (w.aktionsname === 'modellweg.aufruf' && (fas !== '2' || !geschlossenMw(w))) return rot(d.name, nr, 'form_falsch');
      if (ST_ARTEN.includes(w.aktionsname) && (fas !== '2' || !stelleForm(w))) return rot(d.name, nr, 'form_falsch');
      if (w.aktionsname === 'lauf.harness' && (fas !== '2' || !geschlossenHarness(w))) return rot(d.name, nr, 'form_falsch');
      if (RG_ARTEN.includes(w.aktionsname) && (fas !== '2' || !geschlossenRegel(w))) return rot(d.name, nr, 'form_falsch');
      if (AK_ARTEN.includes(w.aktionsname) && (fas !== '2' || !geschlossenAnker(w))) return rot(d.name, nr, 'form_falsch');
      if (w.aktionsname === 'braind.zugriff' && (fas !== '2' || !geschlossenZugriff(w))) return rot(d.name, nr, 'form_falsch');
      if (w.aktionsname === 'kette.gekuerzt' && (fas !== '2' || !geschlossenGekuerzt(w))) return rot(d.name, nr, 'form_falsch');
      if (w.aktionsname === 'uebergang' && (fas !== '2' || !geschlossenUebergang(w))) return rot(d.name, nr, 'form_falsch');
      if (w.aktionsname === 'sitzung.gefaltet' && (fas !== '2' || !geschlossenFaltung(w))) return rot(d.name, nr, 'form_falsch');
      if (HZ_ARTEN.includes(w.aktionsname) && (fas !== '2' || !geschlossenHz(w))) return rot(d.name, nr, 'form_falsch');
      if (fas === '2' && !imRegister(w.aktionsname)) return rot(d.name, nr, 'form_falsch');
      sicht?.(w);
      prev = sha(roh);
      n += 1;
      inDatei += 1;
      if (inDatei === 1) werte.von = sekunden(w.zeit);
      werte.bis = sekunden(w.zeit);
      werte.letzte = prev;
      letzteDatei = d.name;
      letzteNr = nr;
    }
    const b = nach?.(d, werte, index);
    if (b) return rot(b.datei, b.zeile, b.grund);
  }
  const s = schluss?.();
  if (s) return rot(s.datei, s.zeile, s.grund);
  if (letzte !== null && (n === 0 || prev !== letzte)) return rot(letzteDatei, letzteNr, 'letzte_falsch');
  return { bruch: null, letzte: n > 0 ? prev : null, ok: true, zeilen: n };
}

// Aufruf wie der Befehl: gibt { exit, stdout }.
function befehl(argv, dateien) {
  const fehlerAufruf = { exit: 64, stdout: '' };
  if (argv[0] !== 'pruefe') return fehlerAufruf;
  const opt = { vorher: NULL64, letzte: null };
  const pfade = [];
  for (let i = 1; i < argv.length; i += 1) {
    const a = argv[i];
    if (a === '--vorher' || a === '--letzte') {
      const v = argv[i + 1];
      if (v === undefined || !HEX.test(v)) return fehlerAufruf;
      opt[a.slice(2)] = v;
      i += 1;
    } else if (a.startsWith('--')) {
      return fehlerAufruf;
    } else {
      pfade.push(a);
    }
  }
  if (pfade.length === 0) return fehlerAufruf;
  const gewaehlt = pfade.map((p) => {
    const d = dateien.find((x) => `@${x.name}` === p);
    if (!d) throw new Error(`Aufruf nennt ${p}, das keine Datei des Falls ist`);
    return d;
  });
  const erg = pruefe(gewaehlt, opt);
  return { exit: erg.ok ? 0 : 1, stdout: `${jcs(erg)}\n` };
}

// --- Monate, Anker und Wechsel (Abschnitt 5), unabhaengig vom Rust-Bau ---
// Ein Ordner ist hier ein Objekt { dateiname: inhalt als Text }. Die Modelle arbeiten auf einer Kopie im Speicher.

const monatMuster = (quelle) => new RegExp(`^${quelle}-([0-9]{4}-(?:0[1-9]|1[0-2]))\\.jsonl$`);
const zeilenVon = (text) => (text.length === 0 ? [] : text.slice(0, -1).split('\n'));
const ankerName = (quelle) => `${quelle}.anker.jsonl`;

function versuch(text) {
  try {
    const w = JSON.parse(text);
    return w !== null && typeof w === 'object' && !Array.isArray(w) ? w : null;
  } catch { return null; }
}

// Werte des Ankers aus einer Monatsdatei (Text, endet auf LF, nicht leer); null fuer unlesbar.
function ankerWerte(name, quelle, inhalt) {
  const z = zeilenVon(inhalt);
  const lesbar = (t) => (Buffer.byteLength(t) <= ZEILE_MAX ? versuch(t) : null);
  const erste = lesbar(z[0]);
  const letzteW = lesbar(z[z.length - 1]);
  return {
    abschnitt: name,
    bis: letzteW ? sekunden(letzteW.zeit) : null,
    fassung: 2,
    letzte: sha(z[z.length - 1]),
    monat: name.match(monatMuster(quelle))[1],
    von: erste ? sekunden(erste.zeit) : null,
    vorher_erste: erste && typeof erste.vorher === 'string' ? erste.vorher : null,
  };
}

function leseAnker(text) {
  if (text.length > 0 && !text.endsWith('\n')) throw fehler('letzte_zeile_unvollstaendig');
  return zeilenVon(text).map((l) => {
    const w = versuch(l);
    if (w === null || typeof w.abschnitt !== 'string') throw fehler('anker_falsch');
    return w;
  });
}

// Prueft die fertigen Zeilen eines Aufrufs so, wie es der Pruefer tut (Schritte von Abschnitt 3, als stuende jede in einer Datei brain-<Monat>.jsonl).
function pruefeFertig(zeilen, erwartet) {
  let prev = erwartet;
  for (const text of zeilen) {
    const r = pruefe([{ name: BRAIN, inhalt: `${text}\n` }], { vorher: prev });
    if (!r.ok) throw fehler(`zeile_ungueltig:${r.bruch.grund}`);
    prev = sha(text);
  }
}

// Der Schreiber auf einem Ordner im Speicher. baue(vorher) gibt die fertigen Zeilen; erwartet ist null oder ein sha256.
function schreibeMonat(ordner, quelle, ms, baue, erwartet) {
  const name = abschnitt(quelle, ms);
  const anker = ankerName(quelle);
  if (!(anker in ordner)) ordner[anker] = ''; // die Ankerdatei dient der Sperre und entsteht leer
  const eintraege = leseAnker(ordner[anker]);
  const muster = monatMuster(quelle);
  const dateien = Object.keys(ordner).filter((k) => muster.test(k)).sort();
  if (dateien.some((d) => d > name) || eintraege.some((a) => a.abschnitt === name)) throw fehler('zeit_rueckwaerts');
  const vorg = dateien.filter((d) => d < name && ordner[d].length > 0).pop() ?? null;
  const letzteVon = (d) => {
    if (!ordner[d].endsWith('\n')) throw fehler('letzte_zeile_unvollstaendig');
    const z = zeilenVon(ordner[d]);
    return z[z.length - 1];
  };
  const vorhanden = name in ordner;
  let vorher;
  let ankerNeu = null;
  if (vorhanden && ordner[name].length > 0) {
    if (vorg !== null && !eintraege.some((a) => a.abschnitt === vorg)) throw fehler('abschnitt_vorhanden');
    vorher = sha(letzteVon(name));
  } else if (vorg === null) {
    vorher = NULL64;
  } else {
    const hash = sha(letzteVon(vorg));
    const alt = eintraege.filter((a) => a.abschnitt === vorg);
    if (alt.length > 1 || (alt.length === 1 && alt[0].letzte !== hash)) throw fehler('anker_falsch');
    if (alt.length === 0) ankerNeu = jcs(ankerWerte(vorg, quelle, ordner[vorg]));
    vorher = hash;
  }
  if (erwartet !== null && erwartet !== vorher) throw fehler('vorher_abweichend');
  const zeilen = baue(vorher);
  if (ankerNeu !== null) ordner[anker] += `${ankerNeu}\n`;
  ordner[name] = (ordner[name] ?? '') + zeilen.map((z) => `${z}\n`).join('');
  return sha(zeilen[zeilen.length - 1]);
}

function gesperrtIn(ordner, quelle, e) {
  zeileGesperrt({ ...e, zeit_ms: T0 }, NULL64); // Felder vor Quelle vor Zeit
  abschnitt(quelle, e.zeit_ms);
  return schreibeMonat(ordner, quelle, e.zeit_ms, (vorher) => [zeileGesperrt(e, vorher)], null);
}

function zeileAllgemein(objekt, ms, vorher) {
  const o = { ...objekt, fassung: 2, vorher, zeit: zeitText(ms) };
  const z = jcs(o);
  if (o.aktionsname === 'ausgabe.gesperrt' && !geschlossen(o)) throw fehler('feld_ungueltig:zeile');
  if (o.aktionsname === 'kanal.abgewiesen' && !geschlossenAbg(o)) throw fehler('feld_ungueltig:zeile');
  if (o.aktionsname === 'probelauf.zaehlung' && !geschlossenProbe(o)) throw fehler('feld_ungueltig:zeile');
  if (o.aktionsname === 'suche.rueckfall' && !geschlossenRueck(o)) throw fehler('feld_ungueltig:zeile');
  if (ORD_ARTEN.includes(o.aktionsname) && !geschlossenOrd(o)) throw fehler('feld_ungueltig:zeile');
  if (o.aktionsname === 'person.geloescht' && !geschlossenGeloescht(o)) throw fehler('feld_ungueltig:zeile');
  if (o.aktionsname === 'person.auskunft' && !geschlossenAuskunft(o)) throw fehler('feld_ungueltig:zeile');
  if (ST_ARTEN.includes(o.aktionsname) && !stelleForm(o)) throw fehler('feld_ungueltig:zeile');
  if (o.aktionsname === 'lauf.harness' && !geschlossenHarness(o)) throw fehler('feld_ungueltig:zeile');
  if (RG_ARTEN.includes(o.aktionsname) && !geschlossenRegel(o)) throw fehler('feld_ungueltig:zeile');
  if (AK_ARTEN.includes(o.aktionsname) && !geschlossenAnker(o)) throw fehler('feld_ungueltig:zeile');
  if (o.aktionsname === 'braind.zugriff' && !geschlossenZugriff(o)) throw fehler('feld_ungueltig:zeile');
  if (o.aktionsname === 'uebergang' && !geschlossenUebergang(o)) throw fehler('feld_ungueltig:zeile');
  if (o.aktionsname === 'sitzung.gefaltet' && !geschlossenFaltung(o)) throw fehler('feld_ungueltig:zeile');
  if (!imRegister(o.aktionsname)) throw fehler('feld_ungueltig:zeile');
  if (Buffer.byteLength(z) > ZEILE_MAX) throw fehler('feld_ungueltig:zeile');
  return z;
}

function abgewiesenIn(ordner, quelle, e) {
  zeileAbgewiesen({ ...e, zeit_ms: T0 }, NULL64); // Felder vor Quelle vor Zeit
  const objekt = { aktionsname: 'kanal.abgewiesen', ergebnis: 'abgewiesen', grund: e.grund, kanal: e.kanal, route: e.route, sitzung: e.sitzung };
  return zeileIn(ordner, quelle, e.zeit_ms, objekt);
}

function probelaufIn(ordner, quelle, e) {
  zeileProbelauf({ ...e, zeit_ms: T0 }, NULL64); // Felder vor Quelle vor Zeit
  const objekt = { aktionsname: 'probelauf.zaehlung', ergebnis: 'an', programm: e.programm, sitzung: e.sitzung, anzahl: e.anzahl };
  return zeileIn(ordner, quelle, e.zeit_ms, objekt);
}

function rueckfallIn(ordner, quelle, e) {
  zeileRueckfall({ ...e, zeit_ms: T0 }, NULL64); // Felder vor Quelle vor Zeit
  const objekt = { aktionsname: 'suche.rueckfall', ergebnis: 'lexikalisch', grund: e.grund, route: e.route, sitzung: e.sitzung };
  return zeileIn(ordner, quelle, e.zeit_ms, objekt);
}

function ordnermarkeIn(ordner, quelle, e) {
  zeileOrdnermarke({ ...e, zeit_ms: T0 }, NULL64); // Felder vor Quelle vor Zeit
  const objekt = { aktionsname: e.aktionsname, ergebnis: 'ausgefuehrt', klasse_alt: e.klasse_alt, klasse_neu: e.klasse_neu, kunde_alt: e.kunde_alt, kunde_neu: e.kunde_neu, marke: e.marke };
  return zeileIn(ordner, quelle, e.zeit_ms, objekt);
}

function zeileIn(ordner, quelle, ms, objekt) {
  if (objekt === null || typeof objekt !== 'object' || Array.isArray(objekt)) throw fehler('feld_ungueltig:zeile');
  if (typeof objekt.aktionsname !== 'string') throw fehler('feld_ungueltig:aktionsname');
  if (typeof objekt.ergebnis !== 'string') throw fehler('feld_ungueltig:ergebnis');
  for (const f of ['fassung', 'vorher', 'zeit']) if (has(objekt, f)) throw fehler(`feld_ungueltig:${f}`);
  abschnitt(quelle, ms);
  zeileAllgemein(objekt, ms, NULL64);
  return schreibeMonat(ordner, quelle, ms, (vorher) => [zeileAllgemein(objekt, ms, vorher)], null);
}

function zeilenIn(ordner, quelle, erwartet, zeilen) {
  if (!Array.isArray(zeilen) || zeilen.length === 0) throw fehler('feld_ungueltig:zeilen');
  if (typeof erwartet !== 'string' || !HEX.test(erwartet)) throw fehler('feld_ungueltig:vorher');
  abschnitt(quelle, 0);
  pruefeFertig(zeilen, erwartet);
  const monate = zeilen.map((z) => {
    const ms = Date.parse(JSON.parse(z).zeit);
    return { ms, name: abschnitt(quelle, ms) };
  });
  if (monate.some((m) => m.name !== monate[0].name)) throw fehler('feld_ungueltig:zeit');
  return schreibeMonat(ordner, quelle, monate[0].ms, () => zeilen, erwartet);
}

// Die Pruefung eines Ordners (Abschnitt 5.4). dateien: Liste { name, inhalt | inhalt_b64 | fehlt }; ordnerName fuer den Fall, dass der Ordner fehlt.
function pruefeQuelle(dateien, ordnerName, quelle, { vorher = NULL64, letzte = null } = {}) {
  if (dateien === null) return { bruch: { datei: ordnerName, grund: 'datei_nicht_lesbar', zeile: null }, letzte: null, ok: false, zeilen: 0 };
  const rot = (datei, zeile, grund) => ({ bruch: { datei, grund, zeile }, letzte: null, ok: false, zeilen: 0 });
  const muster = monatMuster(quelle);
  const vorhanden = dateien.filter((d) => !d.fehlt);
  const monate = vorhanden.filter((d) => muster.test(d.name)).sort((a, b) => (a.name < b.name ? -1 : a.name > b.name ? 1 : 0));
  const aname = ankerName(quelle);
  const anker = new Map();
  const gekuerzt = new Map();
  const adatei = vorhanden.find((d) => d.name === aname);
  if (adatei) {
    const buf = bytesVon(adatei);
    const stuecke = [];
    let start = 0;
    for (let i = 0; i < buf.length; i += 1) if (buf[i] === 0x0a) { stuecke.push(buf.subarray(start, i)); start = i + 1; }
    const unvollstaendig = start < buf.length;
    if (unvollstaendig) stuecke.push(buf.subarray(start));
    for (let i = 0; i < stuecke.length; i += 1) {
      const nr = i + 1;
      const roh = stuecke[i];
      if (unvollstaendig && i === stuecke.length - 1) return rot(aname, nr, 'letzte_zeile_unvollstaendig');
      if (roh.length === 0 || roh.length > ZEILE_MAX) return rot(aname, nr, 'zeile_unlesbar');
      let text;
      let w;
      try { text = new TextDecoder('utf-8', { fatal: true, ignoreBOM: true }).decode(roh); w = JSON.parse(text); } catch { return rot(aname, nr, 'zeile_unlesbar'); }
      if (w === null || typeof w !== 'object' || Array.isArray(w) || einsamesSurrogat(w)) return rot(aname, nr, 'zeile_unlesbar');
      if (typeof w.abschnitt !== 'string' || !muster.test(w.abschnitt)) return rot(aname, nr, 'anker_falsch');
      if (anker.has(w.abschnitt) || gekuerzt.has(w.abschnitt)) return rot(aname, nr, 'anker_doppelt');
      if (monate.some((m) => m.name === w.abschnitt)) anker.set(w.abschnitt, { nr, w, text });
      // Abschnitt 5.8: ein Monat vor der ersten vorhandenen Datei ging durch eine Pflege, wenn eine Zeile kette.gekuerzt das sagt
      else if (monate.length > 0 && w.abschnitt < monate[0].name) gekuerzt.set(w.abschnitt, { nr, w, text });
      else return rot(aname, nr, 'anker_ohne_datei');
    }
  }
  const nach = (d, werte, index) => {
    const a = anker.get(d.name);
    const schlecht = { datei: aname, zeile: a?.nr ?? null, grund: 'anker_falsch' };
    if (werte === null) return a ? schlecht : null;
    if (!a) return index < monate.length - 1 ? { datei: d.name, zeile: null, grund: 'anker_fehlt' } : null;
    const w = a.w;
    if (has(w, 'fassung') && (w.fassung !== 2 || jcs(w) !== a.text)) return schlecht;
    const soll = { abschnitt: d.name, bis: werte.bis, letzte: werte.letzte, monat: d.name.match(muster)[1], von: werte.von, vorher_erste: werte.erste_vorher };
    const rest = Object.keys(w).filter((k) => k !== 'fassung').sort();
    const sollKeys = Object.keys(soll).sort();
    if (rest.length !== sollKeys.length || rest.some((k, i) => k !== sollKeys[i])) return schlecht;
    return sollKeys.every((k) => w[k] === soll[k]) ? null : schlecht;
  };
  const weg = [...gekuerzt.keys()].sort();
  const letzterWeg = weg.length ? gekuerzt.get(weg[weg.length - 1]) : null;
  let start = vorher;
  if (letzterWeg) {
    if (typeof letzterWeg.w.letzte !== 'string' || !HEX.test(letzterWeg.w.letzte)) return rot(aname, letzterWeg.nr, 'anker_falsch');
    start = letzterWeg.w.letzte;
  }
  let gedeckt = null;
  const sicht = (w) => { if (w.aktionsname === 'kette.gekuerzt' && typeof w.bis_monat === 'string' && (gedeckt === null || w.bis_monat > gedeckt)) gedeckt = w.bis_monat; };
  const schluss = () => {
    if (!letzterWeg) return null;
    const m = weg[weg.length - 1].match(muster)[1];
    return gedeckt !== null && gedeckt >= m ? null : { datei: aname, zeile: letzterWeg.nr, grund: 'anker_ohne_datei' };
  };
  return pruefe(monate, { vorher: start, letzte, nach, sicht, schluss });
}

// Aufruf wie der Befehl `kette pruefe-quelle [--vorher H] [--letzte H] <ordner> <quelle>`; @@ ist der Ordner.
function befehlQuelle(argv, dateien, ordnerName) {
  const fehlerAufruf = { exit: 64, stdout: '' };
  if (argv[0] !== 'pruefe-quelle') return fehlerAufruf;
  const opt = { vorher: NULL64, letzte: null };
  const gesehen = new Set();
  const pos = [];
  for (let i = 1; i < argv.length; i += 1) {
    const a = argv[i];
    if (a === '--vorher' || a === '--letzte') {
      const v = argv[i + 1];
      if (v === undefined || !HEX.test(v) || gesehen.has(a)) return fehlerAufruf;
      gesehen.add(a);
      opt[a.slice(2)] = v;
      i += 1;
    } else if (a.startsWith('--')) {
      return fehlerAufruf;
    } else {
      pos.push(a);
    }
  }
  if (pos.length !== 2 || !QUELLEN.includes(pos[1])) return fehlerAufruf;
  const erg = pruefeQuelle(pos[0] === '@@' ? dateien : null, pos[0] === '@@' ? ordnerName : pos[0].replace(/^@/, ''), pos[1], opt);
  return { exit: erg.ok ? 0 : 1, stdout: `${jcs(erg)}\n` };
}

// --- Daten ---

const lies = (n) => JSON.parse(readFileSync(join(VEK, n), 'utf8'));
const jcsVek = lies('jcs-vektoren.json');
const fassungVek = lies('fassung-vektoren.json');
const stelleVek = lies('stelle-vektoren.json');
const ketteVek = readFileSync(join(VEK, 'kette-vektoren.jsonl'), 'utf8').split('\n').filter(Boolean).map((l) => JSON.parse(l));

const T0 = Date.UTC(2026, 10, 20, 13, 0, 0, 0);
const E1 = { zeit_ms: T0, route: 'cloud-beispiel', sitzung: 's-0001', grund: 'kundendaten-an-cloud', klasse: 'kundendaten', kunde: 'k-beispiel', anzahl: 1 };
const E2 = { zeit_ms: T0 + 1500, route: 'cloud-beispiel', sitzung: 's-0001', grund: 'klasse-ueber-route', klasse: 'vertraulich', kunde: null, anzahl: 3 };
const E3 = { zeit_ms: T0 + 61001, route: 'cloud-beispiel', sitzung: 's-0002', grund: 'einheit-ohne-klasse', klasse: null, kunde: null, anzahl: 2 };
const L1 = zeileGesperrt(E1, NULL64);
const L2 = zeileGesperrt(E2, sha(L1));
const L3 = zeileGesperrt(E3, sha(L2));
const BRAIN = 'brain-2026-11.jsonl';
const datei = (name, zeilen, ende = '\n') => ({ name, inhalt: zeilen.length ? zeilen.join('\n') + ende : '' });

// --- kanonisch ---

const kanonischFaelle = [
  ...jcsVek.faelle.map((f) => ({ fall: f.fall, quelle: 'jcs-vektoren.json', eingabe_text: f.eingabe_text, erwartet: f.rfc8785 })),
  ...fassungVek.faelle.map((f) => ({ fall: f.fall, quelle: 'fassung-vektoren.json', eingabe_text: f.eingabe_text, erwartet: f.fassung2 })),
  { fall: 'Sortierung nach UTF-16-Codeeinheiten (RFC 8785, 3.2.3)', quelle: 'jcs.mjs RFC_BEISPIELE', eingabe_text: RFC_BEISPIELE.sortierung.eingabe },
  { fall: 'Zahlen aus RFC 8785, Anhang B', quelle: 'jcs.mjs RFC_BEISPIELE', eingabe_text: '[-0,1e21,5e-324,0.000001,1e-7,9007199254740992]' },
  { fall: 'Zahlen: 5.0 wird 5, 1E2 wird 100, 1e20 bleibt ausgeschrieben, 0.1 bleibt', quelle: 'Ergaenzung', eingabe_text: '{"a":5.0,"b":1E2,"c":1e20,"d":0.1,"e":-1.5e-10,"f":123456789012345678901}' },
  { fall: 'Leerraum und Verschachtelung', quelle: 'Ergaenzung', eingabe_text: '{ "z" : [ 1 , { "b" : null , "a" : true } ] , "a" : "x" }' },
].map((f) => {
  const wert = jcs(JSON.parse(f.eingabe_text));
  if (f.erwartet !== undefined && f.erwartet !== wert) throw new Error(`kanonisch weicht ab: ${f.fall}`);
  return { ...f, erwartet: wert };
});

// --- zeile, zeit_text, abschnitt ---

const mit = (basis, aend) => ({ ...basis, ...aend });
const zeileFaelle = [];
const zeileFall = (fall, e, vorher) => {
  try {
    const z = zeileGesperrt(e, vorher);
    zeileFaelle.push({ fall, eingabe: e, vorher, erwartet: { zeile: z, sha256: sha(z) } });
  } catch (x) {
    if (!(x instanceof Fehler)) throw x;
    zeileFaelle.push({ fall, eingabe: e, vorher, erwartet: { fehler: x.message } });
  }
};
zeileFall('erste Zeile einer Kette, mit Kunde', E1, NULL64);
zeileFall('zweite Zeile, ohne Kunde', E2, sha(L1));
zeileFall('Klasse und Kunde null (einheit-ohne-klasse)', E3, sha(L2));
zeileFall('anzahl am oberen Rand', mit(E1, { anzahl: 4294967295 }), NULL64);
zeileFall('Schluessel mit 64 Zeichen und Punkt, Strich, Unterstrich', mit(E1, { route: `a.b-c_${'d'.repeat(58)}` }), NULL64);
zeileFall('Route mit Grossbuchstaben', mit(E1, { route: 'Cloud' }), NULL64);
zeileFall('Klasse leer', mit(E1, { klasse: '' }), NULL64);
zeileFall('Kunde mit Leerzeichen', mit(E1, { kunde: 'k beispiel' }), NULL64);
zeileFall('Sitzung mit 65 Zeichen', mit(E1, { sitzung: 's'.repeat(65) }), NULL64);
zeileFall('Grund als Satz', mit(E1, { grund: 'Kundendaten an Cloud' }), NULL64);
zeileFall('Schluessel beginnt mit Strich', mit(E1, { route: '-cloud' }), NULL64);
zeileFall('anzahl 0', mit(E1, { anzahl: 0 }), NULL64);
zeileFall('vorher keine 64 hex', E1, 'abc');
zeileFall('vorher mit Grossbuchstaben', E1, 'A'.repeat(64));
zeileFall('Zeit vor 1970', mit(E1, { zeit_ms: -1 }), NULL64);
zeileFall('Zeit nach 9999', mit(E1, { zeit_ms: MAX_MS + 1 }), NULL64);
zeileFall('zwei Fehler: der erste in der Reihenfolge zaehlt (route vor anzahl)', mit(E1, { route: 'X', anzahl: 0 }), NULL64);
zeileFall('zwei Fehler: Felder vor Zeit', mit(E1, { grund: '', zeit_ms: -1 }), NULL64);

const zeitFaelle = [0, MAX_MS, Date.UTC(2028, 1, 29, 12, 34, 56, 7), T0].map((ms) => ({ ms, erwartet: { text: zeitText(ms) } }));
zeitFaelle.push({ ms: -1, erwartet: { fehler: 'zeit_ungueltig' } }, { ms: MAX_MS + 1, erwartet: { fehler: 'zeit_ungueltig' } });

const abschnittFaelle = [
  ['brain', Date.UTC(2026, 10, 30, 23, 59, 59, 999)],
  ['brain', Date.UTC(2026, 11, 1, 0, 0, 0, 0)],
  ['stelle', Date.UTC(2027, 0, 15)],
  ['gateway', T0],
  ['halter', 0],
  ['audit', T0],
  ['Brain', T0],
  ['brain', -1],
].map(([quelle, ms]) => {
  try { return { quelle, ms, erwartet: { name: abschnitt(quelle, ms) } }; } catch (x) { return { quelle, ms, erwartet: { fehler: x.message } }; }
});

// --- anhaengen ---

const anhaengenFaelle = [];
const anhFall = (fall, anfang, aufrufe) => {
  let inhalt = anfang;
  const schritte = aufrufe.map((e) => {
    try {
      const r = anhaengen(inhalt, e);
      inhalt = r.inhalt;
      return { eingabe: e, erwartet: { sha256: r.hash } };
    } catch (x) {
      if (!(x instanceof Fehler)) throw x;
      return { eingabe: e, erwartet: { fehler: x.message } };
    }
  });
  anhaengenFaelle.push({ fall, datei: BRAIN, anfang, aufrufe: schritte, ende: inhalt, rechte_neu_unix: anfang === null ? '0600' : null });
};
anhFall('neue Datei: erste Zeile mit 64 Nullen, Rechte 0600', null, [E1]);
anhFall('leere Datei wie neue', '', [E1]);
anhFall('drei Aufrufe nacheinander ergeben L1, L2, L3', null, [E1, E2, E3]);
anhFall('fortsetzen nach vorhandener Zeile', `${L1}\n`, [E2]);
anhFall('letzte Zeile ohne LF: nichts geschrieben', L1, [E2]);
anhFall('falsches Feld: nichts geschrieben, der naechste Aufruf gelingt', `${L1}\n`, [mit(E2, { route: 'X' }), E2]);
anhFall('unlesbare letzte Zeile: der Schreiber hasht nur Rohbytes', 'kaputt\n', [E1]);
const zweiSchreiber = {
  fall: 'zwei_schreiber',
  beschreibung: 'Zwei Schreiber mit je eigenem Datei-Handle (zwei Prozesse oder zwei Threads mit eigenem open) haengen gleichzeitig je 50 Zeilen an dieselbe neue Datei. Schreiber a nutzt sitzung s-a, Schreiber b sitzung s-b; Aufruf i (1 bis 50) hat anzahl i und zeit_ms basis + i. Die Reihenfolge der Zeilen ist offen.',
  datei: BRAIN,
  basis: { ...E1, zeit_ms: T0 },
  je_schreiber: 50,
  erwartet: { pruefe: { exit: 0, zeilen: 100 }, je_sitzung_anzahl: Array.from({ length: 50 }, (_, i) => i + 1) },
};

// --- pruefe ---

const pruefeFaelle = [];
const pFall = (fall, dateien, aufruf, absicht, ziel = pruefeFaelle) => {
  const erg = befehl(aufruf, dateien);
  if (erg.exit !== absicht.exit) throw new Error(`pruefe ${fall}: Exit ${erg.exit}, Absicht ${absicht.exit}: ${erg.stdout}`);
  if (absicht.exit !== 64) {
    const ist = JSON.parse(erg.stdout);
    for (const [k, v] of Object.entries(absicht)) {
      if (k === 'exit') continue;
      if (JSON.stringify(ist[k]) !== JSON.stringify(v)) throw new Error(`pruefe ${fall}: ${k} ist ${JSON.stringify(ist[k])}, Absicht ${JSON.stringify(v)}`);
    }
  }
  ziel.push({ fall, dateien, aufruf, erwartet: erg });
};
const ok = (zeilen) => ({ exit: 0, ok: true, zeilen, bruch: null });
const br = (datei, zeile, grund, zeilen) => ({ exit: 1, ok: false, zeilen, bruch: { datei, grund, zeile }, letzte: null });

pFall('drei gesperrt-Zeilen: gruen', [datei(BRAIN, [L1, L2, L3])], ['pruefe', `@${BRAIN}`], { ...ok(3), letzte: sha(L3) });
pFall('Klasse in Zeile 2 von Hand geaendert: rot in Zeile 3', [datei(BRAIN, [L1, L2.replace('"klasse":"vertraulich"', '"klasse":"intern"'), L3])], ['pruefe', `@${BRAIN}`], br(BRAIN, 3, 'kette_gebrochen', 2));
pFall('Leerzeichen in Zeile 2 eingefuegt: nicht kanonisch', [datei(BRAIN, [L1, L2.replace('"anzahl":3', '"anzahl": 3'), L3])], ['pruefe', `@${BRAIN}`], br(BRAIN, 2, 'nicht_kanonisch', 1));
pFall('Zeile 2 geloescht: rot in der neuen Zeile 2', [datei(BRAIN, [L1, L3])], ['pruefe', `@${BRAIN}`], br(BRAIN, 2, 'kette_gebrochen', 1));
const L2titel = jcs({ ...JSON.parse(L2), titel: 'geheim' });
pFall('zusaetzliches Feld titel, sonst richtig verkettet: Form falsch', [datei(BRAIN, [L1, L2titel])], ['pruefe', `@${BRAIN}`], br(BRAIN, 2, 'form_falsch', 1));
const L3geaendert = L3.replace('"anzahl":2', '"anzahl":9');
pFall('letzte Zeile geaendert, ohne --letzte: bleibt unentdeckt (gruen)', [datei(BRAIN, [L1, L2, L3geaendert])], ['pruefe', `@${BRAIN}`], { ...ok(3), letzte: sha(L3geaendert) });
pFall('letzte Zeile geaendert, mit --letzte: rot', [datei(BRAIN, [L1, L2, L3geaendert])], ['pruefe', '--letzte', sha(L3), `@${BRAIN}`], br(BRAIN, 3, 'letzte_falsch', 3));
pFall('--letzte stimmt: gruen', [datei(BRAIN, [L1, L2, L3])], ['pruefe', '--letzte', sha(L3), `@${BRAIN}`], { ...ok(3), letzte: sha(L3) });
pFall('letzte Zeile ohne LF', [datei(BRAIN, [L1, L2], '')], ['pruefe', `@${BRAIN}`], br(BRAIN, 2, 'letzte_zeile_unvollstaendig', 1));
const ohneFassung = jcs({ aktionsname: 'test.zeile', ergebnis: 'ok', vorher: NULL64, zeit: zeitText(T0) });
pFall('Zeile ohne fassung in brain-Datei', [datei(BRAIN, [ohneFassung])], ['pruefe', `@${BRAIN}`], br(BRAIN, 1, 'fassung_fehlt', 0));
pFall('dieselbe Zeile in einer gateway-Datei gilt als 1g: gruen', [datei('gateway-2026-11.jsonl', [ohneFassung])], ['pruefe', '@gateway-2026-11.jsonl'], { ...ok(1), letzte: sha(ohneFassung) });
const fassung3 = jcs({ ...JSON.parse(L1), fassung: 3 });
pFall('fassung 3', [datei(BRAIN, [fassung3])], ['pruefe', `@${BRAIN}`], br(BRAIN, 1, 'form_falsch', 0));
pFall('fassung 2.0: besteht den Fassungsschritt, ist aber nicht kanonisch', [datei(BRAIN, [L1.replace('"fassung":2', '"fassung":2.0')])], ['pruefe', `@${BRAIN}`], br(BRAIN, 1, 'nicht_kanonisch', 0));
const zeitOhneMs = jcs({ ...JSON.parse(L1), zeit: '2026-11-20T13:00:00Z' });
pFall('Zeit ohne Millisekunden', [datei(BRAIN, [zeitOhneMs])], ['pruefe', `@${BRAIN}`], br(BRAIN, 1, 'form_falsch', 0));
const routeGross = jcs({ ...JSON.parse(L1), route: 'Cloud' });
pFall('Route mit Grossbuchstaben in der Zeile', [datei(BRAIN, [routeGross])], ['pruefe', `@${BRAIN}`], br(BRAIN, 1, 'form_falsch', 0));
const anzahlNull = jcs({ ...JSON.parse(L1), anzahl: 0 });
pFall('anzahl 0 in der Zeile', [datei(BRAIN, [anzahlNull])], ['pruefe', `@${BRAIN}`], br(BRAIN, 1, 'form_falsch', 0));
pFall('doppelter Schluessel klasse', [datei(BRAIN, [L1.replace('"klasse":"kundendaten"', '"klasse":"intern","klasse":"kundendaten"')])], ['pruefe', `@${BRAIN}`], br(BRAIN, 1, 'nicht_kanonisch', 0));
const roh1 = Buffer.from(`${L1}\n`, 'utf8');
const kaputt = Buffer.concat([roh1.subarray(0, 20), Buffer.from([0xff]), roh1.subarray(21)]);
pFall('kein UTF-8', [{ name: BRAIN, inhalt_b64: kaputt.toString('base64') }], ['pruefe', `@${BRAIN}`], br(BRAIN, 1, 'zeile_unlesbar', 0));
pFall('BOM vor der ersten Zeile', [{ name: BRAIN, inhalt_b64: Buffer.concat([Buffer.from([0xef, 0xbb, 0xbf]), roh1]).toString('base64') }], ['pruefe', `@${BRAIN}`], br(BRAIN, 1, 'zeile_unlesbar', 0));
pFall('leere Zeile in der Mitte', [{ name: BRAIN, inhalt: `${L1}\n\n${L2}\n` }], ['pruefe', `@${BRAIN}`], br(BRAIN, 2, 'zeile_unlesbar', 1));
pFall('Zeile ist ein Feld, kein Objekt', [{ name: BRAIN, inhalt: '[1,2]\n' }], ['pruefe', `@${BRAIN}`], br(BRAIN, 1, 'zeile_unlesbar', 0));

// Die Zeile modellweg.aufruf (Abschnitt 6.7): Vertrag 8 baut sie, hier steht nur die Form, die der Pruefer verlangt.
const GATE = 'gateway-2026-11.jsonl';
const MW_BASIS_1 = { aktionsname: 'modellweg.aufruf', betriebsart: 'openai-lokal', ergebnis: 'abgelehnt', fassung: 2, grund: 'mw.pfad_unbekannt', host: null,
  modell: 'lokal-beispiel/modell-a', pfad: '/v1/models', route: 'lokal-beispiel', sitzung: 's-2', status: 404, token_aus: null, token_ein: null, vorher: NULL64, zeit: zeitText(T0) };
const MWZ1 = jcs(MW_BASIS_1);
const MWZ2 = jcs({ aktionsname: 'modellweg.aufruf', betriebsart: 'kopf-einsetzen', ergebnis: 'weitergereicht', fassung: 2, grund: null, host: 'api.beispiel.invalid',
  kopf: 'ersetzt', methode: 'GET', pfad: '/models/session', pfadregel: '/models/*', route: 'cloud-beispiel', sitzung: 's-1', status: 200, vorher: sha(MWZ1), zeit: zeitText(T0 + 1000), ziel: 'ziel-1' });
pFall('zwei modellweg-Zeilen beider Betriebsarten: gruen', [datei(GATE, [MWZ1, MWZ2])], ['pruefe', `@${GATE}`], { ...ok(2), letzte: sha(MWZ2) });
const MW_ALT = { ...MW_BASIS_1 };
delete MW_ALT.pfad; delete MW_ALT.host;
const MWALT = jcs(MW_ALT);
pFall('aeltere Zeile ohne pfad und host: gruen', [datei(GATE, [MWALT])], ['pruefe', `@${GATE}`], { ...ok(1), letzte: sha(MWALT) });
const MW_HALB = { ...MW_BASIS_1 };
delete MW_HALB.host;
pFall('nur pfad, host fehlt: Form falsch', [datei(GATE, [jcs(MW_HALB)])], ['pruefe', `@${GATE}`], br(GATE, 1, 'form_falsch', 0));
pFall('pfad mit Abfrage: Form falsch', [datei(GATE, [jcs({ ...MW_BASIS_1, pfad: '/v1/models?a=b' })])], ['pruefe', `@${GATE}`], br(GATE, 1, 'form_falsch', 0));
pFall('zusaetzliches Feld in der modellweg-Zeile: Form falsch', [datei(GATE, [jcs({ ...MW_BASIS_1, titel: 'geheim' })])], ['pruefe', `@${GATE}`], br(GATE, 1, 'form_falsch', 0));
// Nachtrag A85 (Vertrag 8, Abschnitt 8a): die fuenf Kostenfelder in openai-lokal.
const MW_KOSTEN_1 = { ...MW_BASIS_1, ergebnis: 'weitergereicht', grund: null, pfad: null, status: 200, token_ein: 1200, token_aus: 300, projekt: 'p-1', startlast: true,
  kosten: 8100000, waehrung: 'EUR', einheit: 9 };
const MWK = jcs(MW_KOSTEN_1);
pFall('modellweg-Zeile mit den fuenf Kostenfeldern: gruen', [datei(GATE, [MWK])], ['pruefe', `@${GATE}`], { ...ok(1), letzte: sha(MWK) });
const MWK0 = jcs({ ...MW_BASIS_1, projekt: null, startlast: false, kosten: null, waehrung: null, einheit: null });
pFall('modellweg-Zeile ohne Betrag: gruen', [datei(GATE, [MWK0])], ['pruefe', `@${GATE}`], { ...ok(1), letzte: sha(MWK0) });
{
  const ohne = { ...MW_KOSTEN_1 };
  delete ohne.projekt;
  for (const [name, w] of [['vier der fuenf Kostenfelder', ohne], ['Kosten ohne Tokens', { ...MW_KOSTEN_1, token_ein: null, token_aus: null }],
    ['Kosten ueber der Grenze', { ...MW_KOSTEN_1, kosten: 8589934590000001 }], ['Waehrung klein', { ...MW_KOSTEN_1, waehrung: 'eur' }],
    ['startlast bei 401', { ...MW_KOSTEN_1, status: 401, kosten: null, waehrung: null, einheit: null }]]) {
    pFall(`${name}: Form falsch`, [datei(GATE, [jcs(w)])], ['pruefe', `@${GATE}`], br(GATE, 1, 'form_falsch', 0));
  }
}
const MW_BASIS_2 = { aktionsname: 'modellweg.aufruf', betriebsart: 'kopf-einsetzen', ergebnis: 'abgelehnt', fassung: 2, grund: 'mw.ziel_nicht_erlaubt', host: null,
  kopf: null, methode: null, pfad: null, pfadregel: null, route: 'cloud-beispiel', sitzung: 's-1', status: 403, vorher: NULL64, zeit: zeitText(T0), ziel: null };
pFall('host mit Port: Form falsch', [datei(GATE, [jcs({ ...MW_BASIS_2, host: 'api.beispiel.invalid:443' })])], ['pruefe', `@${GATE}`], br(GATE, 1, 'form_falsch', 0));
// kopf: halter (Nachtrag 25.11.2026) steht im Register; ein Wert ausserhalb des Registers bleibt abgewiesen.
const MW_HALTER = jcs({ ...JSON.parse(MWZ2), kopf: 'halter', vorher: NULL64 });
pFall('kopf halter auf dem Halterweg: gruen', [datei(GATE, [MW_HALTER])], ['pruefe', `@${GATE}`], { ...ok(1), letzte: sha(MW_HALTER) });
pFall('Kostenfelder in kopf-einsetzen: Form falsch', [datei(GATE, [jcs({ ...JSON.parse(MWZ2), vorher: NULL64, projekt: null, startlast: false, kosten: null, waehrung: null, einheit: null })])],
  ['pruefe', `@${GATE}`], br(GATE, 1, 'form_falsch', 0));
pFall('kopf ausserhalb des Registers: Form falsch', [datei(GATE, [jcs({ ...JSON.parse(MWZ2), kopf: 'halters', vorher: NULL64 })])], ['pruefe', `@${GATE}`], br(GATE, 1, 'form_falsch', 0));
// Register (Abschnitt 3): fail closed fuer die Fassung 2, kein Register fuer die Fassungen 1g und 1s.
{
  const frei = (art, zusatz = {}) => jcs({ aktionsname: art, ergebnis: 'ok', fassung: 2, vorher: NULL64, zeit: zeitText(T0), ...zusatz });
  const unbekannt = frei('mcp.schreibaufrufe', { vorschau: 'Inhalt der Notiz' });
  pFall('Fassung 2 mit einer Art ausserhalb des Registers: Form falsch', [datei(BRAIN, [unbekannt])], ['pruefe', `@${BRAIN}`], br(BRAIN, 1, 'form_falsch', 0));
  pFall('Fassung 2 mit einem Tippfehler in einer bekannten Art: Form falsch', [datei(BRAIN, [frei('ausgabe.gesperrte')])], ['pruefe', `@${BRAIN}`], br(BRAIN, 1, 'form_falsch', 0));
  const ohneF = (() => { const w = JSON.parse(unbekannt); delete w.fassung; return jcs(w); })();
  pFall('dieselbe Zeile ohne fassung in einer gateway-Datei (1g): nur Kettenglied, gruen', [datei(GATE, [ohneF])], ['pruefe', `@${GATE}`], { ...ok(1), letzte: sha(ohneF) });
  pFall('dieselbe Zeile ohne fassung in einer brain-Datei: fassung fehlt', [datei(BRAIN, [ohneF])], ['pruefe', `@${BRAIN}`], br(BRAIN, 1, 'fassung_fehlt', 0));
  // Je eine Zeile der Regelarten in der freien Form von vor dem Bau (Abschnitt 6.6): jetzt Form falsch.
  for (const art of RG_ARTEN) {
    const z = frei(art, { feld: 'wert' });
    pFall(`Regelart ${art} mit freier Form: Form falsch`, [datei(BRAIN, [z])], ['pruefe', `@${BRAIN}`], br(BRAIN, 1, 'form_falsch', 0));
  }
  // Je eine Zeile der Arten, deren Form ein anderer Vertrag festlegt.
  for (const art of ['modell.aufruf', 'wissen.geschrieben', 'protokoll.einsicht']) {
    const z = frei(art);
    pFall(`fremde Art ${art} aus dem Register: gruen`, [datei(BRAIN, [z])], ['pruefe', `@${BRAIN}`], { ...ok(1), letzte: sha(z) });
  }
  // Die drei Arten des Vertrags sicherung (Abschnitte 10.3 und 20).
  for (const art of ['rueckspiel.uebernommen', 'rueckspiel.abgelehnt', 'sicherung.quarantaene']) {
    const z = frei(art);
    pFall(`fremde Art ${art} aus dem Register (Vertrag sicherung): gruen`, [datei(BRAIN, [z])], ['pruefe', `@${BRAIN}`], { ...ok(1), letzte: sha(z) });
  }
  // Abschnitt 6.9: die Zeile lauf.harness in der Form ihres Schreibers, in der Kette gateway, mit geschlossener Form.
  const harnessZeile = frei('lauf.harness', {
    argv: 'copilot --model claude-sonnet-5.5 --reasoning-effort none --disable-builtin-mcps --additional-mcp-config --session-id',
    effort: 'none', ergebnis: 'vor_uebergabe', harness: 'copilot', modell: 'claude-sonnet-5.5', route: 'cloud-beispiel', sitzung: 's-2',
  });
  pFall('Zeile lauf.harness in der Kette gateway: gruen', [datei(GATE, [harnessZeile])], ['pruefe', `@${GATE}`], { ...ok(1), letzte: sha(harnessZeile) });
  pFall('lauf.harness mit freier Form: Form falsch', [datei(GATE, [frei('lauf.harness', { feld: 'wert' })])], ['pruefe', `@${GATE}`], br(GATE, 1, 'form_falsch', 0));
  const harnessW = JSON.parse(harnessZeile);
  const harnessMit = (zusatz) => jcs({ ...harnessW, ...zusatz });
  const ohneModell = harnessMit({ argv: 'copilot --disable-builtin-mcps --additional-mcp-config --session-id', effort: null, modell: null });
  pFall('lauf.harness copilot ohne Modell: gruen', [datei(GATE, [ohneModell])], ['pruefe', `@${GATE}`], { ...ok(1), letzte: sha(ohneModell) });
  pFall('lauf.harness mit Arbeitsordner als Zusatzfeld: Form falsch', [datei(GATE, [harnessMit({ ordner: '/home/beispiel/projekt' })])], ['pruefe', `@${GATE}`], br(GATE, 1, 'form_falsch', 0));
  pFall('lauf.harness mit Kennung der Sitzung im argv: Form falsch', [datei(GATE, [harnessMit({ argv: `${harnessW.argv} 3f0c9a1e` })])], ['pruefe', `@${GATE}`], br(GATE, 1, 'form_falsch', 0));
  pFall('lauf.harness claude ohne Modell: Form falsch', [datei(GATE, [harnessMit({ argv: 'claude --session-id', effort: null, harness: 'claude', modell: null })])], ['pruefe', `@${GATE}`], br(GATE, 1, 'form_falsch', 0));
  pFall('lauf.harness mit unbekanntem Harness: Form falsch', [datei(GATE, [harnessMit({ argv: 'codex --model claude-sonnet-5.5', harness: 'codex' })])], ['pruefe', `@${GATE}`], br(GATE, 1, 'form_falsch', 0));
  pFall('lauf.harness mit ergebnis ok: Form falsch', [datei(GATE, [harnessMit({ ergebnis: 'ok' })])], ['pruefe', `@${GATE}`], br(GATE, 1, 'form_falsch', 0));
  pFall('Tippfehler lauf.harnes: Form falsch', [datei(GATE, [frei('lauf.harnes')])], ['pruefe', `@${GATE}`], br(GATE, 1, 'form_falsch', 0));
}
pFall('leere Datei: gruen mit null Zeilen', [datei(BRAIN, [])], ['pruefe', `@${BRAIN}`], { ...ok(0), letzte: null });
pFall('Datei fehlt', [{ name: BRAIN, fehlt: true }], ['pruefe', `@${BRAIN}`], br(BRAIN, null, 'datei_nicht_lesbar', 0));
pFall('zwei Dateien hintereinander als eine Kette', [datei('brain-2026-10.jsonl', [L1]), datei(BRAIN, [L2, L3])], ['pruefe', '@brain-2026-10.jsonl', `@${BRAIN}`], { ...ok(3), letzte: sha(L3) });
pFall('Datei beginnt mitten in der Kette, ohne --vorher', [datei(BRAIN, [L2, L3])], ['pruefe', `@${BRAIN}`], br(BRAIN, 1, 'kette_gebrochen', 0));
pFall('Datei beginnt mitten in der Kette, mit --vorher', [datei(BRAIN, [L2, L3])], ['pruefe', '--vorher', sha(L1), `@${BRAIN}`], { ...ok(2), letzte: sha(L3) });

const k1 = ketteVek.filter((v) => v.art === 'glied' && v.kette === 'k1');
const G10 = 'gateway-2026-10.jsonl';
pFall('kette-vektoren k1, Zeilen 1 bis 4 (Fassung 1g): gruen', [datei(G10, k1.slice(0, 4).map((v) => v.zeile))], ['pruefe', `@${G10}`], { ...ok(4), letzte: k1[3].hash });
pFall('kette-vektoren k1, alle fuenf: rot am angekuendigten Bruch', [datei(G10, k1.map((v) => v.zeile))], ['pruefe', `@${G10}`], br(G10, 5, 'angekuendigt:letzte_zeile_unvollstaendig', 4));
const k2 = ketteVek.find((v) => v.art === 'glied' && v.kette === 'k2');
pFall('kette-vektoren k2: Bruch ohne vorher', [datei(G10, [k2.zeile])], ['pruefe', `@${G10}`], br(G10, 1, 'angekuendigt:letzte_zeile_unlesbar', 0));
const gm = fassungVek.gemischte_kette.zeilen;
pFall('gemischte Kette 1g -> 2 aus fassung-vektoren.json: gruen', [datei('gateway-2026-11.jsonl', gm.map((z) => z.zeile))], ['pruefe', '@gateway-2026-11.jsonl'], { ...ok(gm.length), letzte: sha(gm[gm.length - 1].zeile) });
const sm = stelleVek.gemischte_kette.zeilen;
const smAlt = sm.filter((z) => z.datei === 'audit.jsonl');
const smNeu = sm.filter((z) => z.datei === 'stelle-2026-12.jsonl');
const smStart = JSON.parse(smAlt[0].zeile).vorher;
pFall('gemischte Kette 1s -> 2 aus stelle-vektoren.json ueber zwei Dateien: gruen', [datei('audit.jsonl', smAlt.map((z) => z.zeile)), datei('stelle-2026-12.jsonl', smNeu.map((z) => z.zeile))], ['pruefe', '--vorher', smStart, '@audit.jsonl', '@stelle-2026-12.jsonl'], { ...ok(sm.length), letzte: sm[sm.length - 1].hash });
pFall('Zeile 1s in einer stelle-Datei: fassung fehlt', [datei('stelle-2026-12.jsonl', smAlt.map((z) => z.zeile))], ['pruefe', '--vorher', smStart, '@stelle-2026-12.jsonl'], br('stelle-2026-12.jsonl', 1, 'fassung_fehlt', 0));

const eine = [datei(BRAIN, [L1])];
pFall('Aufruf ohne Unterbefehl', eine, [], { exit: 64 });
pFall('unbekannter Unterbefehl', eine, ['zeige', `@${BRAIN}`], { exit: 64 });
pFall('keine Datei', eine, ['pruefe'], { exit: 64 });
pFall('unbekannter Schalter', eine, ['pruefe', '--alles', `@${BRAIN}`], { exit: 64 });
pFall('--vorher zu kurz', eine, ['pruefe', '--vorher', 'abc', `@${BRAIN}`], { exit: 64 });
pFall('--vorher in Grossbuchstaben', eine, ['pruefe', '--vorher', 'A'.repeat(64), `@${BRAIN}`], { exit: 64 });
pFall('--letzte ohne Wert', eine, ['pruefe', '--letzte'], { exit: 64 });

// --- Fälle: Monate und Anker (Abschnitt 5) ---

const NOV = Date.UTC(2026, 10, 15, 12, 0, 0, 0);
const DEZ = Date.UTC(2026, 11, 1, 0, 0, 0, 0);
const JAN = Date.UTC(2027, 0, 2, 8, 30, 0, 0);
const ev = (ms, n, extra = {}) => ({ ...E1, zeit_ms: ms, anzahl: n, ...extra });
// Zeilen einer Kette ab vorher; gibt { zeilen, letzte }.
function kettenStueck(ereignisse, vorher = NULL64) {
  const zeilen = [];
  let v = vorher;
  for (const e of ereignisse) { const z = zeileGesperrt(e, v); zeilen.push(z); v = sha(z); }
  return { zeilen, letzte: v };
}
const text = (zeilen) => zeilen.map((z) => `${z}\n`).join('');
const monat = (q, ms) => abschnitt(q, ms);
const kopie = (o) => ({ ...o });

const novZ = kettenStueck([ev(NOV, 1), ev(NOV + 1000, 2)]);
const NOVD = monat('brain', NOV);
const DEZD = monat('brain', DEZ);
const OKTD = monat('brain', Date.UTC(2026, 9, 20));
const A = 'brain.anker.jsonl';

const monateFaelle = [];
// aufrufe: { art: 'gesperrt'|'zeile'|'zeilen', quelle, ... }; die Spalte "absicht" ist ein Feld je Aufruf (Code oder 'ok').
function mFall(fall, anfang, aufrufe, quellenGeprueft = ['brain']) {
  const ordner = kopie(anfang);
  const schritte = aufrufe.map(({ absicht, ...a }) => {
    let erg;
    try {
      let hash;
      if (a.art === 'gesperrt') hash = gesperrtIn(ordner, a.quelle, a.eingabe);
      else if (a.art === 'zeile') hash = zeileIn(ordner, a.quelle, a.zeit_ms, a.objekt);
      else if (a.art === 'abgewiesen') hash = abgewiesenIn(ordner, a.quelle, a.eingabe);
      else if (a.art === 'probelauf') hash = probelaufIn(ordner, a.quelle, a.eingabe);
      else if (a.art === 'rueckfall') hash = rueckfallIn(ordner, a.quelle, a.eingabe);
      else if (a.art === 'ordnermarke') hash = ordnermarkeIn(ordner, a.quelle, a.eingabe);
      else hash = zeilenIn(ordner, a.quelle, a.erwartet_vorher, a.zeilen);
      erg = { sha256: hash };
    } catch (x) {
      if (!(x instanceof Fehler)) throw x;
      erg = { fehler: x.message };
    }
    const ist = erg.fehler ?? 'ok';
    if (ist !== absicht) throw new Error(`monate ${fall}: ${ist}, Absicht ${absicht}`);
    return { ...a, erwartet: erg };
  });
  const pruefungen = {};
  for (const q of quellenGeprueft) {
    const dateien = Object.entries(ordner).map(([name, inhalt]) => ({ name, inhalt }));
    pruefungen[q] = befehlQuelle(['pruefe-quelle', '@@', q], dateien, 'ordner');
  }
  monateFaelle.push({ fall, anfang, aufrufe: schritte, ende: ordner, pruefe_quelle: pruefungen });
  return ordner;
}
const g = (ev1, absicht = 'ok', quelle = 'brain') => ({ art: 'gesperrt', quelle, eingabe: ev1, absicht });

// 1. Wechsel November/Dezember: der Anker des Novembers entsteht genau einmal, die erste Dezemberzeile traegt den sha256 der letzten Novemberzeile.
{
  const ende = mFall('Wechsel November nach Dezember mit Anker', { [NOVD]: text(novZ.zeilen) }, [g(ev(DEZ, 3)), g(ev(DEZ + 5, 4))]);
  const soll = jcs({ abschnitt: NOVD, bis: (NOV + 1000) / 1000, fassung: 2, letzte: novZ.letzte, monat: '2026-11', von: NOV / 1000, vorher_erste: NULL64 });
  if (ende[A] !== `${soll}\n`) throw new Error('Anker des Novembers weicht von der Absicht ab');
  const dez = zeilenVon(ende[DEZD]);
  if (dez.length !== 2 || JSON.parse(dez[0]).vorher !== novZ.letzte) throw new Error('erste Dezemberzeile traegt nicht die letzte Novemberzeile');
}
// 2. Zwei Wechsel hintereinander, auch ueber das Jahr; leere Ordner-Anfaenge.
{
  const ende = mFall('zwei Wechsel Oktober, November, Dezember', { [OKTD]: text(kettenStueck([ev(Date.UTC(2026, 9, 20), 1)]).zeilen) }, [g(ev(NOV, 2)), g(ev(NOV + 1, 3)), g(ev(DEZ + 1, 4))]);
  if (zeilenVon(ende[A]).length !== 2) throw new Error('zwei Wechsel brauchen zwei Anker');
}
mFall('Wechsel ueber den Jahreswechsel', { [DEZD]: text(kettenStueck([ev(DEZ + 99, 1)]).zeilen) }, [g(ev(JAN, 2))]);
mFall('leere Novemberdatei zwischen Oktober und Dezember: der Vorgaenger ist der Oktober', { [OKTD]: text(kettenStueck([ev(Date.UTC(2026, 9, 20), 1)]).zeilen), [NOVD]: '' }, [g(ev(DEZ + 7, 2))]);
mFall('stiller Monat: Oktober, dann Dezember (kein November)', { [OKTD]: text(kettenStueck([ev(Date.UTC(2026, 9, 20), 1)]).zeilen) }, [g(ev(DEZ + 7, 2))]);
mFall('leerer Ordner: erste Zeile mit 64 Nullen, die Ankerdatei entsteht leer', {}, [g(ev(NOV, 1))]);
// 3. Die Datei des neuen Monats gibt es schon, der Vormonat ist nicht geschlossen: Fehler, nichts geschrieben.
{
  const dezFremd = kettenStueck([ev(DEZ + 1, 9)], novZ.letzte);
  mFall('neue Monatsdatei existiert schon, Vormonat ohne Anker', { [NOVD]: text(novZ.zeilen), [DEZD]: text(dezFremd.zeilen), [A]: '' }, [g(ev(DEZ + 5, 3), 'abschnitt_vorhanden')]);
  const ank = jcs(ankerWerte(NOVD, 'brain', text(novZ.zeilen)));
  mFall('laufender Dezember mit Anker des Novembers: fortgesetzt (Neustart)', { [NOVD]: text(novZ.zeilen), [DEZD]: text(dezFremd.zeilen), [A]: `${ank}\n` }, [g(ev(DEZ + 5, 3))]);
  mFall('Anker geschrieben, Dezember noch nicht angelegt: kein zweiter Anker', { [NOVD]: text(novZ.zeilen), [A]: `${ank}\n` }, [g(ev(DEZ, 3))]);
  mFall('leere Dezemberdatei nach dem Anker: die Kette laeuft vom November weiter', { [NOVD]: text(novZ.zeilen), [DEZD]: '', [A]: `${ank}\n` }, [g(ev(DEZ, 3))]);
  mFall('Anker des Novembers stimmt nicht mit der Datei: Fehler, nichts geschrieben', { [NOVD]: text(novZ.zeilen), [A]: `${ank.replace(novZ.letzte, '1'.repeat(64))}\n` }, [g(ev(DEZ, 3), 'anker_falsch')]);
  mFall('zwei Anker fuer denselben Monat', { [NOVD]: text(novZ.zeilen), [A]: `${ank}\n${ank}\n` }, [g(ev(DEZ, 3), 'anker_falsch')]);
  mFall('Ankerdatei mit unlesbarer Zeile', { [NOVD]: text(novZ.zeilen), [A]: 'kaputt\n' }, [g(ev(NOV + 5, 3), 'anker_falsch')]);
  mFall('Ankerdatei ohne LF am Ende', { [NOVD]: text(novZ.zeilen), [A]: ank }, [g(ev(NOV + 5, 3), 'letzte_zeile_unvollstaendig')]);
  // 4. Zeit rueckwaerts ueber eine Monatsgrenze.
  const dezZ = kettenStueck([ev(DEZ, 3)], novZ.letzte);
  const ende = mFall('Zeit rueckwaerts: November nach dem Wechsel (Anker da, Dezember da)', { [NOVD]: text(novZ.zeilen), [DEZD]: text(dezZ.zeilen), [A]: `${ank}\n` }, [g(ev(NOV + 500, 4), 'zeit_rueckwaerts'), g(ev(DEZ + 9, 5))]);
  if (zeilenVon(ende[DEZD]).length !== 2) throw new Error('nach dem Fehler muss der Dezember weiterlaufen');
  mFall('Zeit rueckwaerts: Oktober, den es nicht gibt, nach dem Wechsel', { [NOVD]: text(novZ.zeilen), [DEZD]: text(dezZ.zeilen), [A]: `${ank}\n` }, [g(ev(Date.UTC(2026, 9, 31), 4), 'zeit_rueckwaerts')]);
  mFall('Zeit rueckwaerts: Monat mit Anker, aber ohne Folgedatei', { [NOVD]: text(novZ.zeilen), [A]: `${ank}\n` }, [g(ev(NOV + 3, 4), 'zeit_rueckwaerts')]);
  mFall('Zeit innerhalb des Monats rueckwaerts ist erlaubt', { [NOVD]: text(novZ.zeilen) }, [g(ev(NOV - 1000, 3))]);
}
// 5. Unvollstaendige letzte Zeile des Vormonats: nichts geschrieben.
mFall('Wechsel: letzte Zeile des Novembers ohne LF', { [NOVD]: text(novZ.zeilen).slice(0, -1) }, [g(ev(DEZ, 3), 'letzte_zeile_unvollstaendig')]);
mFall('Fortsetzen: letzte Zeile des Novembers ohne LF', { [NOVD]: text(novZ.zeilen).slice(0, -1) }, [g(ev(NOV + 5, 3), 'letzte_zeile_unvollstaendig')]);
// 6. Quellen und Felder: Reihenfolge Felder, Quelle, Zeit.
mFall('zwei Quellen im selben Ordner, je eine Kette', {}, [g(ev(NOV, 1)), g(ev(NOV, 1), 'ok', 'stelle'), g(ev(DEZ, 2)), g(ev(DEZ, 2), 'ok', 'stelle')], ['brain', 'stelle', 'halter']);
mFall('falsche Quelle', {}, [g(ev(NOV, 1), 'feld_ungueltig:quelle', 'audit')]);
mFall('Feld vor Quelle: route falsch, Quelle falsch', {}, [g(ev(NOV, 1, { route: 'X' }), 'feld_ungueltig:route', 'audit')]);
mFall('Quelle vor Zeit: Quelle falsch, Zeit falsch', {}, [g(ev(-1, 1), 'feld_ungueltig:quelle', 'audit')]);
mFall('Zeit ausserhalb', {}, [g(ev(MAX_MS + 1, 1), 'zeit_ungueltig')]);
// 7. Allgemeines Anhaengen: ein Objekt, fassung und vorher setzt der Schreiber.
{
  // Die allgemeine Zeile traegt eine Art des Registers (Abschnitt 3). Die Schluessel stehen hier absichtlich
  // unsortiert; kanonisch sortiert sie. Die Art suche.rueckfall hat eine geschlossene Form (Abschnitt 6.5); das Objekt passt dazu.
  const o = { grund: 'keine_verbindung', aktionsname: 'suche.rueckfall', sitzung: 's-1', ergebnis: 'lexikalisch', route: 'cloud-beispiel' };
  const z = (extra, absicht = 'ok', ms = NOV) => ({ art: 'zeile', quelle: 'brain', zeit_ms: ms, objekt: extra, absicht });
  const ende = mFall('allgemeine Zeile: Wechsel mit Anker, Schluessel sortiert, fassung 2', { [NOVD]: text(novZ.zeilen) }, [z(o), z({ ...o, grund: 'frist' }, 'ok', DEZ)]);
  if (!zeilenVon(ende[NOVD])[2].startsWith('{"aktionsname":"suche.rueckfall","ergebnis":"lexikalisch","fassung":2,"grund":"keine_verbindung","route":"cloud-beispiel","sitzung":"s-1","vorher":')) throw new Error('allgemeine Zeile weicht ab');
  // Register, fail closed: dieselbe freie Form mit einem Namen ausserhalb des Registers schreibt der Schreiber nicht.
  mFall('allgemeine Zeile: Art ausserhalb des Registers', {}, [z({ aktionsname: 'test.zeile', ergebnis: 'ok', menge: 3, rest: { b: 1, a: [1.0, 'x'] } }, 'feld_ungueltig:zeile'), z({ aktionsname: 'mcp.schreibaufrufe', ergebnis: 'ok', vorschau: 'Inhalt' }, 'feld_ungueltig:zeile')]);
  mFall('allgemeine Zeile: Objekt ist keine Map', {}, [z([1], 'feld_ungueltig:zeile'), z(null, 'feld_ungueltig:zeile'), z('x', 'feld_ungueltig:zeile')]);
  mFall('allgemeine Zeile: aktionsname und ergebnis sind Text', {}, [z({ ergebnis: 'ok' }, 'feld_ungueltig:aktionsname'), z({ aktionsname: 1, ergebnis: 'ok' }, 'feld_ungueltig:aktionsname'), z({ aktionsname: 'a.b' }, 'feld_ungueltig:ergebnis'), z({ aktionsname: 'a.b', ergebnis: null }, 'feld_ungueltig:ergebnis')]);
  mFall('allgemeine Zeile: fassung, vorher und zeit setzt der Schreiber', {}, [z({ ...o, fassung: 2 }, 'feld_ungueltig:fassung'), z({ ...o, vorher: NULL64 }, 'feld_ungueltig:vorher'), z({ ...o, zeit: '2026-11-15T12:00:00.000Z' }, 'feld_ungueltig:zeit'), z({ ...o, vorher: 1, fassung: 3 }, 'feld_ungueltig:fassung')]);
  mFall('allgemeine Zeile: falsche Quelle und Zeit', {}, [{ ...z(o, 'feld_ungueltig:quelle'), quelle: 'audit' }, z(o, 'zeit_ungueltig', -1), { ...z(o, 'feld_ungueltig:quelle', -1), quelle: 'audit' }]);
  mFall('allgemeine Zeile: ausgabe.gesperrt nur in der geschlossenen Form', {}, [z({ aktionsname: 'ausgabe.gesperrt', ergebnis: 'gesperrt', titel: 'x' }, 'feld_ungueltig:zeile'), z((() => { const w = JSON.parse(L1); delete w.fassung; delete w.vorher; delete w.zeit; return w; })(), 'ok')]);
  // Die Grenze von 4194304 Bytes je Zeile prueft der Bau mit einem Test; eine Zeile dieser Laenge steht nicht in den Fallen (zu gross).
}
// 8. Mehrere fertig verkettete Zeilen in einem Aufruf mit erwartetem sha256 der letzten Zeile.
{
  const zl = (erwartet, zeilen, absicht = 'ok', quelle = 'brain') => ({ art: 'zeilen', quelle, erwartet_vorher: erwartet, zeilen, absicht });
  const stueck = kettenStueck([ev(NOV + 10, 3), ev(NOV + 20, 4), ev(NOV + 30, 5)], novZ.letzte);
  const ende = mFall('mehrere Zeilen in einem Aufruf an eine Kette', { [NOVD]: text(novZ.zeilen) }, [zl(novZ.letzte, stueck.zeilen)]);
  if (ende[NOVD] !== text([...novZ.zeilen, ...stueck.zeilen])) throw new Error('mehrere Zeilen: Inhalt weicht ab');
  mFall('mehrere Zeilen: erwarteter sha256 weicht ab, nichts geschrieben', { [NOVD]: text(novZ.zeilen) }, [zl(sha('anderes'), kettenStueck([ev(NOV + 10, 3)], sha('anderes')).zeilen, 'vorher_abweichend'), zl(novZ.letzte, stueck.zeilen)]);
  mFall('mehrere Zeilen in eine neue Kette (64 Nullen)', {}, [zl(NULL64, kettenStueck([ev(NOV, 1), ev(NOV + 1, 2)]).zeilen)]);
  mFall('mehrere Zeilen: 64 Nullen erwartet, Datei hat Zeilen', { [NOVD]: text(novZ.zeilen) }, [zl(NULL64, kettenStueck([ev(NOV + 10, 3)]).zeilen, 'vorher_abweichend')]);
  const dez = kettenStueck([ev(DEZ, 3), ev(DEZ + 5, 4)], novZ.letzte);
  const e2 = mFall('mehrere Zeilen im neuen Monat: Wechsel mit Anker, erwartet ist die letzte Zeile des Vormonats', { [NOVD]: text(novZ.zeilen) }, [zl(novZ.letzte, dez.zeilen)]);
  if (zeilenVon(e2[A]).length !== 1) throw new Error('Wechsel mit mehreren Zeilen: ein Anker');
  mFall('mehrere Zeilen im neuen Monat: erwartet weicht ab, kein Anker', { [NOVD]: text(novZ.zeilen) }, [zl(sha('x'), kettenStueck([ev(DEZ, 3)], sha('x')).zeilen, 'vorher_abweichend')]);
  const gemischt = kettenStueck([ev(NOV + 40, 3), ev(DEZ, 4)], novZ.letzte);
  mFall('mehrere Zeilen ueber zwei Monate: Fehler, nichts geschrieben', { [NOVD]: text(novZ.zeilen) }, [zl(novZ.letzte, gemischt.zeilen, 'feld_ungueltig:zeit')]);
  const kaputt = kettenStueck([ev(NOV + 10, 3), ev(NOV + 20, 4)], novZ.letzte).zeilen;
  mFall('mehrere Zeilen: Pruefung jeder Zeile wie im Pruefer', { [NOVD]: text(novZ.zeilen) }, [
    zl(novZ.letzte, [], 'feld_ungueltig:zeilen'),
    zl('abc', kaputt, 'feld_ungueltig:vorher'),
    zl(novZ.letzte, kaputt.map((x) => x.replace('"anzahl":3', '"anzahl": 3')), 'zeile_ungueltig:nicht_kanonisch'),
    zl(novZ.letzte, [kaputt[1], kaputt[0]], 'zeile_ungueltig:kette_gebrochen'),
    zl(novZ.letzte, [kaputt[0], kaputt[0]], 'zeile_ungueltig:kette_gebrochen'),
    zl(novZ.letzte, [jcs({ ...JSON.parse(kaputt[0]), fassung: 3 })], 'zeile_ungueltig:form_falsch'),
    zl(novZ.letzte, [(() => { const o = JSON.parse(kaputt[0]); delete o.fassung; return jcs(o); })()], 'zeile_ungueltig:fassung_fehlt'),
    zl(novZ.letzte, [jcs({ ...JSON.parse(kaputt[0]), titel: 'x', aktionsname: 'ausgabe.gesperrt' })], 'zeile_ungueltig:form_falsch'),
    zl(novZ.letzte, ['kaputt'], 'zeile_ungueltig:zeile_unlesbar'),
    zl(novZ.letzte, kaputt, 'feld_ungueltig:quelle', 'audit'),
    zl(novZ.letzte, kaputt),
  ]);
}
const zweiSchreiberGrenze = {
  fall: 'zwei_schreiber_monatsgrenze',
  beschreibung: 'Der Ordner enthaelt brain-2026-11.jsonl mit den zwei Zeilen von L1N, L2N. Zwei Schreiber mit je eigenem Handle (zwei Prozesse oder zwei Threads mit eigenem open) beginnen gleichzeitig und haengen je 50 Zeilen an, alle mit Zeit im Dezember (Schreiber a sitzung s-a, b sitzung s-b; Aufruf i von 1 bis 50 hat anzahl i und zeit_ms basis + i). Der erste, der die Sperre bekommt, wechselt den Monat; der zweite findet den Wechsel fertig vor. Das Ganze laeuft in 10 Runden mit je neuem Ordner.',
  anfang: { [NOVD]: text(novZ.zeilen) },
  basis: { ...E1, zeit_ms: DEZ },
  je_schreiber: 50,
  runden: 10,
  erwartet: { anker_zeilen: 1, anker: jcs(ankerWerte(NOVD, 'brain', text(novZ.zeilen))), pruefe_quelle: { exit: 0, zeilen: 102 }, je_sitzung_anzahl: Array.from({ length: 50 }, (_, i) => i + 1) },
};

// --- Prueffaelle ueber einen Ordner (Abschnitt 5.4) ---

const quelleFaelle = [];
const abweichungen = [];
const qDatei = (name, zeilen, ende = '\n') => datei(name, zeilen, ende);
function qFall(fall, dateien, aufruf, absicht) {
  const erg = befehlQuelle(aufruf, dateien.filter((d) => !d.fehlt || true), 'ordner');
  if (erg.exit !== absicht.exit) abweichungen.push(`pruefe-quelle ${fall}: Exit ${erg.exit}, Absicht ${absicht.exit}: ${erg.stdout}`);
  else if (absicht.exit !== 64) {
    const ist = JSON.parse(erg.stdout);
    for (const [k, v] of Object.entries(absicht)) {
      if (k === 'exit') continue;
      if (JSON.stringify(ist[k]) !== JSON.stringify(v)) abweichungen.push(`pruefe-quelle ${fall}: ${k} ist ${JSON.stringify(ist[k])}, Absicht ${JSON.stringify(v)}`);
    }
  }
  quelleFaelle.push({ fall, dateien, aufruf, erwartet: erg });
}
{
  const oktZ = kettenStueck([ev(Date.UTC(2026, 9, 20), 1), ev(Date.UTC(2026, 9, 21), 2)]);
  const novZ2 = kettenStueck([ev(NOV, 3), ev(NOV + 1000, 4)], oktZ.letzte);
  const dezZ2 = kettenStueck([ev(DEZ, 5), ev(DEZ + 1000, 6)], novZ2.letzte);
  const aOkt = jcs(ankerWerte(OKTD, 'brain', text(oktZ.zeilen)));
  const aNov = jcs(ankerWerte(NOVD, 'brain', text(novZ2.zeilen)));
  const q = ['pruefe-quelle', '@@', 'brain'];
  const alle = () => [datei(OKTD, oktZ.zeilen), datei(NOVD, novZ2.zeilen), datei(DEZD, dezZ2.zeilen), datei(A, [aOkt, aNov])];
  const gruen = { exit: 0, ok: true, zeilen: 6, bruch: null, letzte: dezZ2.letzte };
  qFall('drei Monate mit zwei Ankern: gruen', alle(), q, gruen);
  qFall('Reihenfolge der Dateien im Ordner ist gleich', alle().reverse(), q, gruen);
  qFall('nur der laufende Monat, keine Ankerdatei: gruen', [datei(DEZD, kettenStueck([ev(DEZ, 5)]).zeilen)], q, { exit: 0, ok: true, zeilen: 1 });
  qFall('laufender Monat mit eigenem Anker (Wechsel unterbrochen): gruen', [datei(NOVD, novZ2.zeilen.slice(0, 0).concat(kettenStueck([ev(NOV, 3)]).zeilen)), datei(A, [jcs(ankerWerte(NOVD, 'brain', text(kettenStueck([ev(NOV, 3)]).zeilen)))])], q, { exit: 0, ok: true, zeilen: 1 });
  qFall('leerer Ordner: gruen mit null Zeilen', [], q, { exit: 0, ok: true, zeilen: 0, letzte: null });
  qFall('der Ordner fehlt', [], ['pruefe-quelle', '@weg', 'brain'], { exit: 1, ok: false, zeilen: 0, bruch: { datei: 'weg', grund: 'datei_nicht_lesbar', zeile: null } });
  qFall('stiller Monat (Oktober, Dezember): gruen', [datei(OKTD, oktZ.zeilen), datei(DEZD, kettenStueck([ev(DEZ, 5)], oktZ.letzte).zeilen), datei(A, [aOkt])], q, { exit: 0, ok: true, zeilen: 3 });
  qFall('Anker geaendert: letzte', [datei(OKTD, oktZ.zeilen), datei(NOVD, novZ2.zeilen), datei(DEZD, dezZ2.zeilen), datei(A, [aOkt.replace(oktZ.letzte, '2'.repeat(64)), aNov])], q, br(A, 1, 'anker_falsch', 2));
  for (const f of ['bis', 'von', 'vorher_erste', 'monat', 'abschnitt']) {
    const w = JSON.parse(aNov);
    w[f] = f === 'bis' || f === 'von' ? w[f] + 1 : f === 'monat' ? '2026-10' : f === 'abschnitt' ? DEZD : '3'.repeat(64);
    qFall(`Anker des Novembers: Feld ${f} geaendert`, [datei(OKTD, oktZ.zeilen), datei(NOVD, novZ2.zeilen), datei(DEZD, dezZ2.zeilen), datei(A, [aOkt, jcs(w)])], q, f === 'abschnitt' ? br(NOVD, null, 'anker_fehlt', 4) : br(A, 2, 'anker_falsch', 4));
  }
  const nullBis = JSON.parse(aNov); nullBis.von = null;
  qFall('Anker des Novembers: von null statt Zahl', [datei(OKTD, oktZ.zeilen), datei(NOVD, novZ2.zeilen), datei(DEZD, dezZ2.zeilen), datei(A, [aOkt, jcs(nullBis)])], q, br(A, 2, 'anker_falsch', 4));
  const zusatz = { ...JSON.parse(aNov), titel: 'x' };
  qFall('Anker mit zusaetzlichem Feld', [datei(OKTD, oktZ.zeilen), datei(NOVD, novZ2.zeilen), datei(DEZD, dezZ2.zeilen), datei(A, [aOkt, jcs(zusatz)])], q, br(A, 2, 'anker_falsch', 4));
  const ohneFeld = JSON.parse(aNov); delete ohneFeld.von;
  qFall('Anker ohne Feld von', [datei(OKTD, oktZ.zeilen), datei(NOVD, novZ2.zeilen), datei(DEZD, dezZ2.zeilen), datei(A, [aOkt, jcs(ohneFeld)])], q, br(A, 2, 'anker_falsch', 4));
  qFall('Anker mit fassung 3', [datei(OKTD, oktZ.zeilen), datei(NOVD, novZ2.zeilen), datei(DEZD, dezZ2.zeilen), datei(A, [aOkt, jcs({ ...JSON.parse(aNov), fassung: 3 })])], q, br(A, 2, 'anker_falsch', 4));
  qFall('Anker mit fassung 2 und Leerzeichen: nicht kanonisch', [datei(OKTD, oktZ.zeilen), datei(NOVD, novZ2.zeilen), datei(DEZD, dezZ2.zeilen), datei(A, [aOkt, aNov.replace('"monat"', ' "monat"')])], q, br(A, 2, 'anker_falsch', 4));
  const alt = JSON.parse(aNov); delete alt.fassung;
  qFall('Anker ohne fassung (Form 1g, Leerzeichen erlaubt): gilt', [datei(OKTD, oktZ.zeilen), datei(NOVD, novZ2.zeilen), datei(DEZD, dezZ2.zeilen), datei(A, [aOkt, JSON.stringify(alt, null, 0).replace(',"', ', "')])], q, gruen);
  qFall('Monat November geloescht, Anker bleibt', [datei(OKTD, oktZ.zeilen), datei(DEZD, dezZ2.zeilen), datei(A, [aOkt, aNov])], q, br(A, 2, 'anker_ohne_datei', 0));
  // seit Abschnitt 5.8 (17.12.2026): die Kette beginnt mit letzte des Ankers; ohne Zeile kette.gekuerzt ist das am Ende der Bruch
  // alt: br(A, 1, 'anker_ohne_datei', 0)
  qFall('Monat Oktober (zuerst) geloescht, Anker bleibt', [datei(NOVD, novZ2.zeilen), datei(DEZD, dezZ2.zeilen), datei(A, [aOkt, aNov])], q, br(A, 1, 'anker_ohne_datei', 4));
  {
    // Pflege nach Frist (Abschnitt 5.8): Oktober ging, im Dezember steht die Zeile kette.gekuerzt
    const gk = (bis) => zeileAllgemein({ aktionsname: 'kette.gekuerzt', anzahl: 1, bis_monat: bis, ergebnis: 'geloescht', frist_tage: 30 }, DEZ + 2000, dezZ2.letzte);
    const mitZeile = (bis) => [datei(NOVD, novZ2.zeilen), datei(DEZD, [...dezZ2.zeilen, gk(bis)]), datei(A, [aOkt, aNov])];
    qFall('Pflege: Oktober nach Frist geloescht, Zeile kette.gekuerzt im Dezember: gruen', mitZeile('2026-10'), q, { exit: 0, ok: true, zeilen: 5, bruch: null, letzte: sha(gk('2026-10')) });
    qFall('Pflege: die Zeile kette.gekuerzt reicht nur bis September', mitZeile('2026-09'), q, br(A, 1, 'anker_ohne_datei', 5));
    const ohneLetzte = JSON.parse(aOkt); ohneLetzte.letzte = null;
    qFall('Pflege: der Anker des geloeschten Monats ohne letzte', [datei(NOVD, novZ2.zeilen), datei(DEZD, [...dezZ2.zeilen, gk('2026-10')]), datei(A, [jcs(ohneLetzte), aNov])], q, br(A, 1, 'anker_falsch', 0));
    const fremd = gk('2026-10').replace('"frist_tage":30', '"frist_tage":0');
    qFall('Pflege: Zeile kette.gekuerzt ausserhalb ihrer Form', [datei(NOVD, novZ2.zeilen), datei(DEZD, [...dezZ2.zeilen, fremd]), datei(A, [aOkt, aNov])], q, br(DEZD, 3, 'form_falsch', 4));
  }
  qFall('Anker ohne Datei: geloeschter Monat und kein Anker (die Kette zeigt es)', [datei(OKTD, oktZ.zeilen), datei(DEZD, dezZ2.zeilen), datei(A, [aOkt])], q, br(DEZD, 1, 'kette_gebrochen', 2));
  qFall('Monat November geloescht samt Anker: die Kette zeigt es', [datei(OKTD, oktZ.zeilen), datei(DEZD, dezZ2.zeilen), datei(A, [aOkt])], q, br(DEZD, 1, 'kette_gebrochen', 2));
  qFall('geschlossener Monat ohne Anker', [datei(OKTD, oktZ.zeilen), datei(NOVD, novZ2.zeilen), datei(DEZD, dezZ2.zeilen), datei(A, [aOkt])], q, br(NOVD, null, 'anker_fehlt', 4));
  qFall('geschlossener Monat, die Ankerdatei fehlt ganz', [datei(OKTD, oktZ.zeilen), datei(NOVD, novZ2.zeilen)], q, br(OKTD, null, 'anker_fehlt', 2));
  qFall('zwei Anker fuer einen Monat', [datei(OKTD, oktZ.zeilen), datei(NOVD, novZ2.zeilen), datei(A, [aOkt, aOkt])], q, br(A, 2, 'anker_doppelt', 0));
  qFall('Anker nennt eine Datei einer anderen Quelle', [datei(OKTD, oktZ.zeilen), datei(A, [aOkt.replace('brain-', 'stelle-')])], q, br(A, 1, 'anker_falsch', 0));
  qFall('Anker nennt keinen Monatsnamen', [datei(OKTD, oktZ.zeilen), datei(A, [aOkt.replace(OKTD, 'brain-2026-13.jsonl')])], q, br(A, 1, 'anker_falsch', 0));
  qFall('Anker ohne Text abschnitt', [datei(OKTD, oktZ.zeilen), datei(A, [jcs({ ...JSON.parse(aOkt), abschnitt: 5 })])], q, br(A, 1, 'anker_falsch', 0));
  qFall('Anker auf eine leere Monatsdatei', [datei(OKTD, []), datei(NOVD, kettenStueck([ev(NOV, 3)]).zeilen), datei(A, [aOkt])], q, br(A, 1, 'anker_falsch', 0));
  qFall('leere Monatsdatei ohne Anker zwischen zwei Monaten: gruen', [datei(OKTD, oktZ.zeilen), datei(NOVD, []), datei(DEZD, kettenStueck([ev(DEZ, 3)], oktZ.letzte).zeilen), datei(A, [aOkt])], q, { exit: 0, ok: true, zeilen: 3 });
  // Aenderungen in einem geschlossenen Monat.
  const oktAend = (zeilen, i) => zeilen.map((z, k) => (k === i ? z.replace('"anzahl":2', '"anzahl":7').replace('"anzahl":1', '"anzahl":8') : z));
  qFall('geschlossener Monat: Zeile 1 geaendert, einfach: die Kette bricht in Zeile 2', [datei(OKTD, oktAend(oktZ.zeilen, 0)), datei(NOVD, novZ2.zeilen), datei(DEZD, dezZ2.zeilen), datei(A, [aOkt, aNov])], q, br(OKTD, 2, 'kette_gebrochen', 1));
  qFall('geschlossener Monat: letzte Zeile geaendert, einfach: rot ueber den Anker', [datei(OKTD, oktAend(oktZ.zeilen, 1)), datei(NOVD, novZ2.zeilen), datei(DEZD, dezZ2.zeilen), datei(A, [aOkt, aNov])], q, br(A, 1, 'anker_falsch', 2));
  // Neu verkettet: der Angreifer rechnet alle `vorher` danach neu aus; nur der Anker verraet es.
  const neuVerkettet = (aend, ab) => {
    const evs = [[ev(Date.UTC(2026, 9, 20), 1), ev(Date.UTC(2026, 9, 21), 2)], [ev(NOV, 3), ev(NOV + 1000, 4)], [ev(DEZ, 5), ev(DEZ + 1000, 6)]];
    aend(evs);
    let v = NULL64;
    return evs.map((m) => { const k = kettenStueck(m, v); v = k.letzte; return k.zeilen; });
  };
  const nv1 = neuVerkettet((e) => { e[0][0] = ev(Date.UTC(2026, 9, 20), 99); });
  qFall('geschlossener Monat: Zeile 1 geaendert und alles danach neu verkettet: rot ueber den Anker', [datei(OKTD, nv1[0]), datei(NOVD, nv1[1]), datei(DEZD, nv1[2]), datei(A, [aOkt, aNov])], q, br(A, 1, 'anker_falsch', 2));
  const nv2 = neuVerkettet((e) => { e[0][1] = ev(Date.UTC(2026, 9, 21), 99); });
  qFall('geschlossener Monat: letzte Zeile geaendert und alles danach neu verkettet: rot ueber den Anker', [datei(OKTD, nv2[0]), datei(NOVD, nv2[1]), datei(DEZD, nv2[2]), datei(A, [aOkt, aNov])], q, br(A, 1, 'anker_falsch', 2));
  const nv3 = neuVerkettet((e) => { e[1][1] = ev(NOV + 1000, 99); });
  qFall('zweiter geschlossener Monat neu verkettet: der erste Anker stimmt, der zweite nicht', [datei(OKTD, nv3[0]), datei(NOVD, nv3[1]), datei(DEZD, nv3[2]), datei(A, [aOkt, aNov])], q, br(A, 2, 'anker_falsch', 4));
  const nv4 = neuVerkettet((e) => { e[2][1] = ev(DEZ + 1000, 99); });
  qFall('laufender Monat neu verkettet ohne Anker: bleibt unentdeckt (gruen)', [datei(OKTD, nv4[0]), datei(NOVD, nv4[1]), datei(DEZD, nv4[2]), datei(A, [aOkt, aNov])], q, { exit: 0, ok: true, zeilen: 6 });
  qFall('laufender Monat letzte Zeile geaendert, mit --letzte: rot', [datei(OKTD, oktZ.zeilen), datei(NOVD, novZ2.zeilen), datei(DEZD, [dezZ2.zeilen[0], dezZ2.zeilen[1].replace('"anzahl":6', '"anzahl":9')]), datei(A, [aOkt, aNov])], ['pruefe-quelle', '--letzte', dezZ2.letzte, '@@', 'brain'], br(DEZD, 2, 'letzte_falsch', 6));
  qFall('--letzte stimmt', alle(), ['pruefe-quelle', '--letzte', dezZ2.letzte, '@@', 'brain'], gruen);
  qFall('--vorher fuer einen Ordner, der mitten in der Kette beginnt', [datei(NOVD, novZ2.zeilen), datei(DEZD, dezZ2.zeilen), datei(A, [aNov])], ['pruefe-quelle', '--vorher', oktZ.letzte, '@@', 'brain'], { exit: 0, ok: true, zeilen: 4, letzte: dezZ2.letzte });
  qFall('ohne --vorher beginnt dieser Ordner mit einem Bruch', [datei(NOVD, novZ2.zeilen), datei(DEZD, dezZ2.zeilen), datei(A, [aNov])], q, br(NOVD, 1, 'kette_gebrochen', 0));
  qFall('Zeile im Monat geaendert, Pruefer meldet die Kette zuerst', [datei(NOVD, [novZ2.zeilen[0].replace('"anzahl":3', '"anzahl":9'), novZ2.zeilen[1]]), datei(DEZD, dezZ2.zeilen)], ['pruefe-quelle', '--vorher', oktZ.letzte, '@@', 'brain'], br(NOVD, 2, 'kette_gebrochen', 1));
  qFall('Monatsdatei beginnt mit einem Bruch im zweiten Monat', [datei(OKTD, oktZ.zeilen), datei(NOVD, kettenStueck([ev(NOV, 3)], NULL64).zeilen), datei(A, [aOkt])], q, br(NOVD, 1, 'kette_gebrochen', 2));
  // Ankerdatei selbst.
  qFall('Ankerdatei: unlesbare Zeile', [datei(OKTD, oktZ.zeilen), datei(A, ['kaputt'])], q, br(A, 1, 'zeile_unlesbar', 0));
  qFall('Ankerdatei: leere Zeile', [datei(OKTD, oktZ.zeilen), { name: A, inhalt: `${aOkt}\n\n` }], q, br(A, 2, 'zeile_unlesbar', 0));
  qFall('Ankerdatei: Zeile ist ein Feld, kein Objekt', [datei(OKTD, oktZ.zeilen), { name: A, inhalt: '[1]\n' }], q, br(A, 1, 'zeile_unlesbar', 0));
  qFall('Ankerdatei: letzte Zeile ohne LF', [datei(OKTD, oktZ.zeilen), datei(A, [aOkt], '')], q, br(A, 1, 'letzte_zeile_unvollstaendig', 0));
  qFall('Ankerdatei leer: wie keine Anker', [datei(OKTD, oktZ.zeilen), datei(A, [])], q, { exit: 0, ok: true, zeilen: 2 });
  // Namen im Ordner.
  qFall('Dateien anderer Quellen und fremde Namen zaehlen nicht', [datei(NOVD, novZ2.zeilen.slice(0, 0).concat(kettenStueck([ev(NOV, 3)]).zeilen)), datei('stelle-2026-11.jsonl', ['kaputt']), datei('brain-2026-11.jsonl.bak', ['kaputt']), datei('brain-2026-13.jsonl', ['kaputt']), datei('brain.jsonl', ['kaputt']), datei('stelle.anker.jsonl', ['kaputt'])], q, { exit: 0, ok: true, zeilen: 1 });
  qFall('Quelle stelle im selben Ordner', [datei(NOVD, ['kaputt']), datei('stelle-2026-11.jsonl', kettenStueck([ev(NOV, 3)]).zeilen)], ['pruefe-quelle', '@@', 'stelle'], { exit: 0, ok: true, zeilen: 1 });
  qFall('Monatsdatei fehlt in der Liste (fehlt: true) zaehlt nicht', [{ name: NOVD, fehlt: true }], q, { exit: 0, ok: true, zeilen: 0 });
  // Altes Gateway (Fassung 1g) und die Kette k1: ein Anker in Form 1g (kein fassung), Oktober und November.
  {
    const gateway1 = k1.slice(0, 2).map((v) => v.zeile);
    const gateway2 = k1.slice(2, 4).map((v) => v.zeile);
    const ankerAlt = ketteVek.find((v) => v.art === 'anker').anker;
    qFall('Gateway: Oktober (1g) mit altem Anker, November (1g) laufend', [datei(G10, gateway1), datei('gateway-2026-11.jsonl', gateway2), datei('gateway.anker.jsonl', [ankerAlt])], ['pruefe-quelle', '@@', 'gateway'], { exit: 0, ok: true, zeilen: 4, letzte: k1[3].hash });
    qFall('Gateway: der alte Anker passt nicht zur Datei', [datei(G10, gateway1), datei('gateway-2026-11.jsonl', gateway2), datei('gateway.anker.jsonl', [ankerAlt.replace('1793491198.5', '1793491198.6')])], ['pruefe-quelle', '@@', 'gateway'], br('gateway.anker.jsonl', 1, 'anker_falsch', 2));
  }
  // Aufrufe.
  const ein = [datei(NOVD, kettenStueck([ev(NOV, 3)]).zeilen)];
  qFall('Aufruf ohne Quelle', ein, ['pruefe-quelle', '@@'], { exit: 64 });
  qFall('Aufruf ohne Ordner und Quelle', ein, ['pruefe-quelle'], { exit: 64 });
  qFall('Aufruf mit drei Angaben', ein, ['pruefe-quelle', '@@', 'brain', 'stelle'], { exit: 64 });
  qFall('Aufruf mit unbekannter Quelle audit', ein, ['pruefe-quelle', '@@', 'audit'], { exit: 64 });
  qFall('Aufruf mit Quelle in Grossbuchstaben', ein, ['pruefe-quelle', '@@', 'Brain'], { exit: 64 });
  qFall('Aufruf mit unbekanntem Schalter', ein, ['pruefe-quelle', '--alles', '@@', 'brain'], { exit: 64 });
  qFall('Aufruf mit --vorher zu kurz', ein, ['pruefe-quelle', '--vorher', 'abc', '@@', 'brain'], { exit: 64 });
  qFall('Aufruf mit --vorher doppelt', ein, ['pruefe-quelle', '--vorher', NULL64, '--vorher', NULL64, '@@', 'brain'], { exit: 64 });
  qFall('Aufruf mit --letzte ohne Wert', ein, ['pruefe-quelle', '@@', 'brain', '--letzte'], { exit: 64 });
}

// --- Fälle: kanal.abgewiesen (Abschnitt 6) ---

const abgZeile = [];
const abgPruefe = [];
const abgAnhaengen = [];
const A1 = { zeit_ms: T0, grund: 'pk.sid_nicht_erlaubt', kanal: 'such', route: 'cloud-beispiel', sitzung: 's-1' };
const abgFall = (fall, e, vorher, absichtFehler = null) => {
  let erg;
  try {
    const z = zeileAbgewiesen(e, vorher);
    erg = { zeile: z, sha256: sha(z) };
  } catch (x) {
    if (!(x instanceof Fehler)) throw x;
    erg = { fehler: x.message };
  }
  if ((erg.fehler ?? null) !== absichtFehler) throw new Error(`abgewiesen ${fall}: ${erg.fehler ?? 'ok'}, Absicht ${absichtFehler ?? 'ok'}`);
  abgZeile.push({ fall, eingabe: e, vorher, erwartet: erg });
};
for (const grund of GRUENDE_PK) abgFall(`Grund ${grund}`, { ...A1, grund }, NULL64);
for (const grund of GRUENDE_SUCH) abgFall(`Grund ${grund} bei Kanal such`, { ...A1, grund, kanal: 'such' }, NULL64);
abgFall('pk.sid_nicht_erlaubt bei Kanal stelle', { ...A1, grund: 'pk.sid_nicht_erlaubt', kanal: 'stelle' }, NULL64);
abgFall('pk.hallo_fehlt bei Kanal weiterreicher', { ...A1, grund: 'pk.hallo_fehlt', kanal: 'weiterreicher' }, NULL64);
abgFall('such.sitzung_fremd bei Kanal stelle: abgelehnt', { ...A1, grund: 'such.sitzung_fremd', kanal: 'stelle' }, NULL64, 'feld_ungueltig:grund');
abgFall('such.dienst_stumm bei Kanal weiterreicher: abgelehnt', { ...A1, grund: 'such.dienst_stumm', kanal: 'weiterreicher' }, NULL64, 'feld_ungueltig:grund');
abgFall('such.kennung_fremd bei Kanal stelle: abgelehnt', { ...A1, grund: 'such.kennung_fremd', kanal: 'stelle' }, NULL64, 'feld_ungueltig:grund');
abgFall('such.hallo_fehlt bei Kanal such (nicht in der Liste): abgelehnt', { ...A1, grund: 'such.hallo_fehlt', kanal: 'such' }, NULL64, 'feld_ungueltig:grund');
abgFall('stelle.dienst_stumm bei Kanal stelle (stelle hat keine eigenen Gruende): abgelehnt', { ...A1, grund: 'stelle.dienst_stumm', kanal: 'stelle' }, NULL64, 'feld_ungueltig:grund');
abgFall('Grund mit Kanal als Vorsilbe bei einem Kanal ohne Gruende (x.y): abgelehnt', { ...A1, grund: 'x.y', kanal: 'x' }, NULL64, 'feld_ungueltig:grund');
abgFall('Grund such.* und Kanal ungueltig: der Grund zuerst', { ...A1, grund: 'such.sitzung_fremd', kanal: 'X' }, NULL64, 'feld_ungueltig:grund');
abgFall('Route und Sitzung null', { ...A1, route: null, sitzung: null }, NULL64);
abgFall('nur die Route null, Kanal weiterreicher', { ...A1, route: null, kanal: 'weiterreicher' }, sha('x'));
abgFall('nur die Sitzung null, Kanal stelle', { ...A1, sitzung: null, kanal: 'stelle' }, sha('x'));
abgFall('Schluessel mit 64 Zeichen', { ...A1, kanal: `a.b-c_${'d'.repeat(58)}`, sitzung: 's'.repeat(64) }, NULL64);
abgFall('Grund nicht aus der Liste', { ...A1, grund: 'pk.fremd' }, NULL64, 'feld_ungueltig:grund');
abgFall('Grund der frueheren Liste peer.sid_fremd', { ...A1, grund: 'peer.sid_fremd' }, NULL64, 'feld_ungueltig:grund');
abgFall('Grund leer', { ...A1, grund: '' }, NULL64, 'feld_ungueltig:grund');
abgFall('Grund mit Grossbuchstaben', { ...A1, grund: 'PK.sid_nicht_erlaubt' }, NULL64, 'feld_ungueltig:grund');
abgFall('Grund der anderen Zeilenart', { ...A1, grund: 'kundendaten-an-cloud' }, NULL64, 'feld_ungueltig:grund');
abgFall('Grund null', { ...A1, grund: null }, NULL64, 'feld_ungueltig:grund');
abgFall('Kanal mit Grossbuchstaben', { ...A1, kanal: 'Such' }, NULL64, 'feld_ungueltig:kanal');
abgFall('Kanal leer', { ...A1, kanal: '' }, NULL64, 'feld_ungueltig:kanal');
abgFall('Kanal null', { ...A1, kanal: null }, NULL64, 'feld_ungueltig:kanal');
abgFall('Route mit Grossbuchstaben', { ...A1, route: 'Cloud' }, NULL64, 'feld_ungueltig:route');
abgFall('Route leer', { ...A1, route: '' }, NULL64, 'feld_ungueltig:route');
abgFall('Sitzung mit Leerzeichen', { ...A1, sitzung: 's 1' }, NULL64, 'feld_ungueltig:sitzung');
abgFall('Sitzung mit 65 Zeichen', { ...A1, sitzung: 's'.repeat(65) }, NULL64, 'feld_ungueltig:sitzung');
abgFall('vorher keine 64 hex', A1, 'abc', 'feld_ungueltig:vorher');
abgFall('Zeit vor 1970', { ...A1, zeit_ms: -1 }, NULL64, 'zeit_ungueltig');
abgFall('zwei Fehler: Grund vor Kanal', { ...A1, grund: 'x', kanal: 'X' }, NULL64, 'feld_ungueltig:grund');
abgFall('zwei Fehler: Kanal vor Route', { ...A1, kanal: 'X', route: 'X' }, NULL64, 'feld_ungueltig:kanal');
abgFall('zwei Fehler: Route vor Sitzung', { ...A1, route: 'X', sitzung: 'X' }, NULL64, 'feld_ungueltig:route');
abgFall('zwei Fehler: Sitzung vor vorher', { ...A1, sitzung: 'X' }, 'abc', 'feld_ungueltig:sitzung');
abgFall('zwei Fehler: Felder vor Zeit', { ...A1, kanal: 'X', zeit_ms: -1 }, NULL64, 'feld_ungueltig:kanal');

{
  const e1 = { ...A1 };
  const e2 = { ...A1, zeit_ms: T0 + 1000, grund: 'pk.hallo_falsch', route: null, sitzung: null };
  const e3 = { ...A1, zeit_ms: T0 + 2000, grund: 'pk.gid_falsch', kanal: 'stelle' };
  const a1 = zeileAbgewiesen(e1, NULL64);
  const a2 = zeileAbgewiesen(e2, sha(a1));
  const a3 = zeileAbgewiesen(e3, sha(a2));
  const g2 = zeileGesperrt(E1, sha(a1));
  const a3g = zeileAbgewiesen(e3, sha(g2));
  const ok = (zeilen, letzte) => ({ exit: 0, ok: true, zeilen, bruch: null, letzte });
  const aFall = (fall, dateien, aufruf, absicht) => pFall(fall, dateien, aufruf, absicht, abgPruefe);
  const P = ['pruefe', `@${BRAIN}`];
  aFall('drei abgewiesen-Zeilen: gruen', [datei(BRAIN, [a1, a2, a3])], P, ok(3, sha(a3)));
  aFall('abgewiesen und gesperrt gemischt in einer Kette: gruen', [datei(BRAIN, [a1, g2, a3g])], P, ok(3, sha(a3g)));
  aFall('Grund in Zeile 2 von Hand geaendert: rot in Zeile 3', [datei(BRAIN, [a1, a2.replace('pk.hallo_falsch', 'pk.job_unbekannt'), a3])], P, br(BRAIN, 3, 'kette_gebrochen', 2));
  aFall('Leerzeichen eingefuegt: nicht kanonisch', [datei(BRAIN, [a1, a2.replace('"kanal":"such"', '"kanal": "such"')])], P, br(BRAIN, 2, 'nicht_kanonisch', 1));
  const mitW = (z, f) => { const o = JSON.parse(z); f(o); return jcs(o); };
  aFall('zusaetzliches Feld sid, sonst richtig: form_falsch', [datei(BRAIN, [a1, mitW(a2, (o) => { o.sid = 'S-1-5'; })])], P, br(BRAIN, 2, 'form_falsch', 1));
  aFall('zusaetzliches Feld konto: form_falsch', [datei(BRAIN, [mitW(a1, (o) => { o.konto = 'x'; })])], P, br(BRAIN, 1, 'form_falsch', 0));
  for (const f of ['grund', 'kanal', 'route', 'sitzung']) aFall(`Feld ${f} fehlt: form_falsch`, [datei(BRAIN, [mitW(a1, (o) => { delete o[f]; })])], P, br(BRAIN, 1, 'form_falsch', 0));
  aFall('Grund nicht aus der Liste: form_falsch', [datei(BRAIN, [mitW(a1, (o) => { o.grund = 'pk.fremd'; })])], P, br(BRAIN, 1, 'form_falsch', 0));
  aFall('Grund kein Text: form_falsch', [datei(BRAIN, [mitW(a1, (o) => { o.grund = 5; })])], P, br(BRAIN, 1, 'form_falsch', 0));
  const sz = (grund, kanal) => zeileAbgewiesen({ ...A1, grund: 'pk.hallo_fehlt', kanal }, NULL64).replace('pk.hallo_fehlt', grund);
  aFall('such.sitzung_fremd bei Kanal such: gruen', [datei(BRAIN, [sz('such.sitzung_fremd', 'such')])], P, ok(1, sha(sz('such.sitzung_fremd', 'such'))));
  aFall('pk.sid_nicht_erlaubt bei Kanal stelle: gruen', [datei(BRAIN, [sz('pk.sid_nicht_erlaubt', 'stelle')])], P, ok(1, sha(sz('pk.sid_nicht_erlaubt', 'stelle'))));
  aFall('such.sitzung_fremd bei Kanal stelle: form_falsch', [datei(BRAIN, [sz('such.sitzung_fremd', 'stelle')])], P, br(BRAIN, 1, 'form_falsch', 0));
  aFall('such.hallo_fehlt bei Kanal such: form_falsch', [datei(BRAIN, [sz('such.hallo_fehlt', 'such')])], P, br(BRAIN, 1, 'form_falsch', 0));
  aFall('Grund der frueheren Liste peer.sid_fremd: form_falsch', [datei(BRAIN, [sz('peer.sid_fremd', 'such')])], P, br(BRAIN, 1, 'form_falsch', 0));
  aFall('Kanal mit Grossbuchstaben: form_falsch', [datei(BRAIN, [mitW(a1, (o) => { o.kanal = 'Such'; })])], P, br(BRAIN, 1, 'form_falsch', 0));
  aFall('Route kein Text und nicht null: form_falsch', [datei(BRAIN, [mitW(a1, (o) => { o.route = 5; })])], P, br(BRAIN, 1, 'form_falsch', 0));
  aFall('Sitzung mit Leerzeichen: form_falsch', [datei(BRAIN, [mitW(a1, (o) => { o.sitzung = 's 1'; })])], P, br(BRAIN, 1, 'form_falsch', 0));
  aFall('Ergebnis gesperrt statt abgewiesen: form_falsch', [datei(BRAIN, [mitW(a1, (o) => { o.ergebnis = 'gesperrt'; })])], P, br(BRAIN, 1, 'form_falsch', 0));
  aFall('Zeit ohne Millisekunden: form_falsch', [datei(BRAIN, [mitW(a1, (o) => { o.zeit = '2026-11-20T13:00:00Z'; })])], P, br(BRAIN, 1, 'form_falsch', 0));
  aFall('fassung 3: form_falsch', [datei(BRAIN, [mitW(a1, (o) => { o.fassung = 3; })])], P, br(BRAIN, 1, 'form_falsch', 0));
  aFall('ohne fassung in brain-Datei: fassung fehlt', [datei(BRAIN, [mitW(a1, (o) => { delete o.fassung; })])], P, br(BRAIN, 1, 'fassung_fehlt', 0));
  aFall('ohne fassung in gateway-Datei (1g): form_falsch, die Zeile ist nur in Fassung 2 gueltig', [datei('gateway-2026-11.jsonl', [mitW(a1, (o) => { delete o.fassung; })])], ['pruefe', '@gateway-2026-11.jsonl'], br('gateway-2026-11.jsonl', 1, 'form_falsch', 0));
  aFall('--letzte mit abgewiesen-Zeilen: rot bei geaenderter letzter Zeile', [datei(BRAIN, [a1, a2, a3.replace('"kanal":"stelle"', '"kanal":"such"')])], ['pruefe', '--letzte', sha(a3), `@${BRAIN}`], br(BRAIN, 3, 'letzte_falsch', 3));

  // Anhaengen.
  const ag = (eingabe, absicht = 'ok', quelle = 'brain') => ({ art: 'abgewiesen', quelle, eingabe, absicht });
  const nachAbg = (n = 1) => { for (let i = 0; i < n; i += 1) abgAnhaengen.push(monateFaelle.pop()); };
  mFall('abgewiesen: neue Datei, erste Zeile mit 64 Nullen', {}, [ag(e1)]);
  nachAbg();
  {
    const ende = mFall('abgewiesen und gesperrt hintereinander, dann der Wechsel in den Dezember mit Anker', { [NOVD]: text(novZ.zeilen) }, [ag({ ...e1, zeit_ms: NOV + 5000 }), g(ev(NOV + 6000, 4)), ag({ ...e3, zeit_ms: DEZ }), ag({ ...e2, zeit_ms: DEZ + 1 })]);
    nachAbg();
    if (zeilenVon(ende[A]).length !== 1 || zeilenVon(ende[DEZD]).length !== 2) throw new Error('abgewiesen: Wechsel');
  }
  mFall('abgewiesen: Grund und Kanal gehoeren zusammen', {}, [ag({ ...e1, grund: 'such.sitzung_fremd', kanal: 'such' }), ag({ ...e1, grund: 'pk.sid_nicht_erlaubt', kanal: 'stelle' }), ag({ ...e1, grund: 'such.sitzung_fremd', kanal: 'stelle' }, 'feld_ungueltig:grund'), ag({ ...e1, grund: 'pk.fremd' }, 'feld_ungueltig:grund')]);
  nachAbg();
  mFall('abgewiesen: Felder in der Reihenfolge Grund, Kanal, Route, Sitzung', {}, [
    ag({ ...e1, grund: 'x', kanal: 'X' }, 'feld_ungueltig:grund'),
    ag({ ...e1, kanal: 'X', route: 'X' }, 'feld_ungueltig:kanal'),
    ag({ ...e1, route: 'X', sitzung: 'X' }, 'feld_ungueltig:route'),
    ag({ ...e1, sitzung: 'X' }, 'feld_ungueltig:sitzung'),
  ]);
  nachAbg();
  mFall('abgewiesen: Felder vor Quelle vor Zeit', {}, [ag({ ...e1, grund: 'x' }, 'feld_ungueltig:grund', 'audit'), ag(e1, 'feld_ungueltig:quelle', 'audit'), ag({ ...e1, zeit_ms: -1 }, 'feld_ungueltig:quelle', 'audit'), ag({ ...e1, zeit_ms: -1 }, 'zeit_ungueltig')]);
  nachAbg();
  mFall('abgewiesen: Zeit rueckwaerts nach dem Wechsel', { [NOVD]: text(novZ.zeilen) }, [ag({ ...e1, zeit_ms: DEZ }), ag({ ...e1, zeit_ms: NOV + 9 }, 'zeit_rueckwaerts')]);
  nachAbg();
  mFall('abgewiesen: Kanal null ist kein Schluessel', {}, [ag({ ...e1, kanal: null }, 'feld_ungueltig:kanal')]);
  nachAbg();
  // Das allgemeine Anhaengen lehnt eine abgewiesen-Zeile ausserhalb der Form ab.
  const zlA = (objekt, absicht) => ({ art: 'zeile', quelle: 'brain', zeit_ms: NOV, objekt, absicht });
  const basis = { aktionsname: 'kanal.abgewiesen', ergebnis: 'abgewiesen', grund: 'pk.sid_nicht_erlaubt', kanal: 'such', route: null, sitzung: null };
  mFall('allgemeines Anhaengen: kanal.abgewiesen nur in der geschlossenen Form', {}, [zlA({ ...basis, sid: 'x' }, 'feld_ungueltig:zeile'), zlA({ ...basis, grund: 'pk.fremd' }, 'feld_ungueltig:zeile'), zlA({ ...basis, ergebnis: 'gesperrt' }, 'feld_ungueltig:zeile'), zlA((() => { const o = { ...basis }; delete o.route; return o; })(), 'feld_ungueltig:zeile'), zlA(basis, 'ok')]);
  nachAbg();
  const zeilenKette = kettenStueck([ev(NOV + 10, 3)], novZ.letzte).zeilen;
  const abgKette = zeileAbgewiesen({ ...e1, zeit_ms: NOV + 20 }, sha(zeilenKette[0]));
  const abgFalsch = jcs({ ...JSON.parse(abgKette), sid: 'x' });
  mFall('mehrere Zeilen mit einer abgewiesen-Zeile: gepruefte Form', { [NOVD]: text(novZ.zeilen) }, [
    { art: 'zeilen', quelle: 'brain', erwartet_vorher: novZ.letzte, zeilen: [zeilenKette[0], abgFalsch], absicht: 'zeile_ungueltig:form_falsch' },
    { art: 'zeilen', quelle: 'brain', erwartet_vorher: novZ.letzte, zeilen: [zeilenKette[0], abgKette], absicht: 'ok' },
  ]);
  nachAbg();
}

// --- Fälle: probelauf.zaehlung (Abschnitt 6) ---

const probeZeile = [];
const probePruefe = [];
const probeAnhaengen = [];
const P1 = { zeit_ms: T0, programm: 'suche', sitzung: 's-1', anzahl: 3 };
const probeFall = (fall, e, vorher, absichtFehler = null) => {
  let erg;
  try {
    const z = zeileProbelauf(e, vorher);
    erg = { zeile: z, sha256: sha(z) };
  } catch (x) {
    if (!(x instanceof Fehler)) throw x;
    erg = { fehler: x.message };
  }
  if ((erg.fehler ?? null) !== absichtFehler) throw new Error(`probelauf ${fall}: ${erg.fehler ?? 'ok'}, Absicht ${absichtFehler ?? 'ok'}`);
  probeZeile.push({ fall, eingabe: e, vorher, erwartet: erg });
};
probeFall('Programm suche, anzahl 3', P1, NULL64);
probeFall('Programm modellweg, anzahl 1 (untere Grenze)', { ...P1, programm: 'modellweg', anzahl: 1 }, sha('x'));
probeFall('anzahl 16 (obere Grenze)', { ...P1, anzahl: 16 }, sha('x'));
probeFall('Sitzung mit 64 Zeichen', { ...P1, sitzung: `a.b-c_${'d'.repeat(58)}` }, NULL64);
probeFall('Programm nicht aus der Liste', { ...P1, programm: 'stelle' }, NULL64, 'feld_ungueltig:programm');
probeFall('Programm mit Grossbuchstaben', { ...P1, programm: 'Suche' }, NULL64, 'feld_ungueltig:programm');
probeFall('Programm leer', { ...P1, programm: '' }, NULL64, 'feld_ungueltig:programm');
probeFall('Programm null', { ...P1, programm: null }, NULL64, 'feld_ungueltig:programm');
probeFall('Sitzung mit Grossbuchstaben', { ...P1, sitzung: 'S-1' }, NULL64, 'feld_ungueltig:sitzung');
probeFall('Sitzung leer', { ...P1, sitzung: '' }, NULL64, 'feld_ungueltig:sitzung');
probeFall('Sitzung null (hier kein null erlaubt)', { ...P1, sitzung: null }, NULL64, 'feld_ungueltig:sitzung');
probeFall('Sitzung mit 65 Zeichen', { ...P1, sitzung: 's'.repeat(65) }, NULL64, 'feld_ungueltig:sitzung');
probeFall('anzahl 0', { ...P1, anzahl: 0 }, NULL64, 'feld_ungueltig:anzahl');
probeFall('anzahl 17', { ...P1, anzahl: 17 }, NULL64, 'feld_ungueltig:anzahl');
probeFall('vorher keine 64 hex', P1, 'abc', 'feld_ungueltig:vorher');
probeFall('Zeit vor 1970', { ...P1, zeit_ms: -1 }, NULL64, 'zeit_ungueltig');
probeFall('zwei Fehler: Programm vor Sitzung', { ...P1, programm: 'x', sitzung: 'X' }, NULL64, 'feld_ungueltig:programm');
probeFall('zwei Fehler: Sitzung vor anzahl', { ...P1, sitzung: 'X', anzahl: 0 }, NULL64, 'feld_ungueltig:sitzung');
probeFall('zwei Fehler: anzahl vor vorher', { ...P1, anzahl: 0 }, 'abc', 'feld_ungueltig:anzahl');
probeFall('zwei Fehler: Felder vor Zeit', { ...P1, anzahl: 0, zeit_ms: -1 }, NULL64, 'feld_ungueltig:anzahl');

{
  const p1 = { ...P1 };
  const p2 = { ...P1, zeit_ms: T0 + 1000, programm: 'modellweg', anzahl: 16 };
  const p3 = { ...P1, zeit_ms: T0 + 2000, sitzung: 's-2', anzahl: 1 };
  const z1 = zeileProbelauf(p1, NULL64);
  const z2 = zeileProbelauf(p2, sha(z1));
  const z3 = zeileProbelauf(p3, sha(z2));
  const ok = (zeilen, letzte) => ({ exit: 0, ok: true, zeilen, bruch: null, letzte });
  const pF = (fall, dateien, aufruf, absicht) => pFall(fall, dateien, aufruf, absicht, probePruefe);
  const P = ['pruefe', `@${BRAIN}`];
  const mitW = (z, f) => { const o = JSON.parse(z); f(o); return jcs(o); };
  pF('drei probelauf-Zeilen: gruen', [datei(BRAIN, [z1, z2, z3])], P, ok(3, sha(z3)));
  const g2 = zeileGesperrt(E1, sha(z1));
  const a3 = zeileAbgewiesen(A1, sha(g2));
  const z4 = zeileProbelauf(p3, sha(a3));
  pF('probelauf, gesperrt und abgewiesen gemischt in einer Kette: gruen', [datei(BRAIN, [z1, g2, a3, z4])], P, ok(4, sha(z4)));
  pF('anzahl in Zeile 2 von Hand geaendert: rot in Zeile 3', [datei(BRAIN, [z1, z2.replace('"anzahl":16', '"anzahl":15'), z3])], P, br(BRAIN, 3, 'kette_gebrochen', 2));
  pF('Leerzeichen eingefuegt: nicht kanonisch', [datei(BRAIN, [z1, z2.replace('"anzahl":16', '"anzahl": 16')])], P, br(BRAIN, 2, 'nicht_kanonisch', 1));
  pF('zusaetzliches Feld marker: form_falsch', [datei(BRAIN, [z1, mitW(z2, (o) => { o.marker = 'm-1'; })])], P, br(BRAIN, 2, 'form_falsch', 1));
  pF('zusaetzliches Feld marker_anzahl: form_falsch', [datei(BRAIN, [mitW(z1, (o) => { o.marker_anzahl = 2; })])], P, br(BRAIN, 1, 'form_falsch', 0));
  for (const f of ['anzahl', 'programm', 'sitzung', 'ergebnis']) pF(`Feld ${f} fehlt: form_falsch`, [datei(BRAIN, [mitW(z1, (o) => { delete o[f]; })])], P, br(BRAIN, 1, 'form_falsch', 0));
  pF('anzahl 0: form_falsch', [datei(BRAIN, [mitW(z1, (o) => { o.anzahl = 0; })])], P, br(BRAIN, 1, 'form_falsch', 0));
  pF('anzahl 17: form_falsch', [datei(BRAIN, [mitW(z1, (o) => { o.anzahl = 17; })])], P, br(BRAIN, 1, 'form_falsch', 0));
  pF('anzahl 2.5: form_falsch', [datei(BRAIN, [mitW(z1, (o) => { o.anzahl = 2.5; })])], P, br(BRAIN, 1, 'form_falsch', 0));
  pF('anzahl als Text: form_falsch', [datei(BRAIN, [mitW(z1, (o) => { o.anzahl = '3'; })])], P, br(BRAIN, 1, 'form_falsch', 0));
  pF('Programm nicht aus der Liste: form_falsch', [datei(BRAIN, [mitW(z1, (o) => { o.programm = 'stelle'; })])], P, br(BRAIN, 1, 'form_falsch', 0));
  pF('Programm kein Text: form_falsch', [datei(BRAIN, [mitW(z1, (o) => { o.programm = 5; })])], P, br(BRAIN, 1, 'form_falsch', 0));
  pF('Sitzung null: form_falsch', [datei(BRAIN, [mitW(z1, (o) => { o.sitzung = null; })])], P, br(BRAIN, 1, 'form_falsch', 0));
  pF('Sitzung mit Leerzeichen: form_falsch', [datei(BRAIN, [mitW(z1, (o) => { o.sitzung = 's 1'; })])], P, br(BRAIN, 1, 'form_falsch', 0));
  pF('Ergebnis ok statt an: form_falsch', [datei(BRAIN, [mitW(z1, (o) => { o.ergebnis = 'ok'; })])], P, br(BRAIN, 1, 'form_falsch', 0));
  pF('Zeit ohne Millisekunden: form_falsch', [datei(BRAIN, [mitW(z1, (o) => { o.zeit = '2026-11-20T13:00:00Z'; })])], P, br(BRAIN, 1, 'form_falsch', 0));
  pF('fassung 3: form_falsch', [datei(BRAIN, [mitW(z1, (o) => { o.fassung = 3; })])], P, br(BRAIN, 1, 'form_falsch', 0));
  pF('ohne fassung in brain-Datei: fassung fehlt', [datei(BRAIN, [mitW(z1, (o) => { delete o.fassung; })])], P, br(BRAIN, 1, 'fassung_fehlt', 0));
  pF('ohne fassung in gateway-Datei (1g): form_falsch', [datei('gateway-2026-11.jsonl', [mitW(z1, (o) => { delete o.fassung; })])], ['pruefe', '@gateway-2026-11.jsonl'], br('gateway-2026-11.jsonl', 1, 'form_falsch', 0));

  const pr = (eingabe, absicht = 'ok', quelle = 'brain') => ({ art: 'probelauf', quelle, eingabe, absicht });
  const nachProbe = () => probeAnhaengen.push(monateFaelle.pop());
  mFall('probelauf: neue Datei, erste Zeile mit 64 Nullen', {}, [pr(p1)]);
  nachProbe();
  {
    const ende = mFall('probelauf und gesperrt hintereinander, dann der Wechsel in den Dezember mit Anker', { [NOVD]: text(novZ.zeilen) }, [pr({ ...p1, zeit_ms: NOV + 5000 }), g(ev(NOV + 6000, 4)), pr({ ...p2, zeit_ms: DEZ }), pr({ ...p3, zeit_ms: DEZ + 1 })]);
    nachProbe();
    if (zeilenVon(ende[A]).length !== 1 || zeilenVon(ende[DEZD]).length !== 2) throw new Error('probelauf: Wechsel');
  }
  mFall('probelauf: Felder in der Reihenfolge Programm, Sitzung, anzahl', {}, [
    pr({ ...p1, programm: 'x', sitzung: 'X' }, 'feld_ungueltig:programm'),
    pr({ ...p1, sitzung: 'X', anzahl: 0 }, 'feld_ungueltig:sitzung'),
    pr({ ...p1, anzahl: 17 }, 'feld_ungueltig:anzahl'),
  ]);
  nachProbe();
  mFall('probelauf: Felder vor Quelle vor Zeit', {}, [pr({ ...p1, anzahl: 0 }, 'feld_ungueltig:anzahl', 'audit'), pr(p1, 'feld_ungueltig:quelle', 'audit'), pr({ ...p1, zeit_ms: -1 }, 'feld_ungueltig:quelle', 'audit'), pr({ ...p1, zeit_ms: -1 }, 'zeit_ungueltig')]);
  nachProbe();
  mFall('probelauf: Zeit rueckwaerts nach dem Wechsel', { [NOVD]: text(novZ.zeilen) }, [pr({ ...p1, zeit_ms: DEZ }), pr({ ...p1, zeit_ms: NOV + 9 }, 'zeit_rueckwaerts')]);
  nachProbe();
  const zlP = (objekt, absicht) => ({ art: 'zeile', quelle: 'brain', zeit_ms: NOV, objekt, absicht });
  const basis = { aktionsname: 'probelauf.zaehlung', ergebnis: 'an', programm: 'suche', sitzung: 's-1', anzahl: 3 };
  mFall('allgemeines Anhaengen: probelauf.zaehlung nur in der geschlossenen Form', {}, [zlP({ ...basis, marker: 'm' }, 'feld_ungueltig:zeile'), zlP({ ...basis, anzahl: 17 }, 'feld_ungueltig:zeile'), zlP({ ...basis, programm: 'x' }, 'feld_ungueltig:zeile'), zlP({ ...basis, ergebnis: 'ok' }, 'feld_ungueltig:zeile'), zlP((() => { const o = { ...basis }; delete o.sitzung; return o; })(), 'feld_ungueltig:zeile'), zlP(basis, 'ok')]);
  nachProbe();
  const zk = kettenStueck([ev(NOV + 10, 3)], novZ.letzte).zeilen;
  const pk = zeileProbelauf({ ...p1, zeit_ms: NOV + 20 }, sha(zk[0]));
  mFall('mehrere Zeilen mit einer probelauf-Zeile: gepruefte Form', { [NOVD]: text(novZ.zeilen) }, [
    { art: 'zeilen', quelle: 'brain', erwartet_vorher: novZ.letzte, zeilen: [zk[0], jcs({ ...JSON.parse(pk), marker: 'm' })], absicht: 'zeile_ungueltig:form_falsch' },
    { art: 'zeilen', quelle: 'brain', erwartet_vorher: novZ.letzte, zeilen: [zk[0], pk], absicht: 'ok' },
  ]);
  nachProbe();
}

// --- Fälle: suche.rueckfall (Abschnitt 6.5) ---

const rueckZeile = [];
const rueckPruefe = [];
const rueckAnhaengen = [];
const R1 = { zeit_ms: T0, grund: 'keine_verbindung', route: 'cloud-beispiel', sitzung: 's-1' };
const rueckFall = (fall, e, vorher, absichtFehler = null) => {
  let erg;
  try {
    const z = zeileRueckfall(e, vorher);
    erg = { zeile: z, sha256: sha(z) };
  } catch (x) {
    if (!(x instanceof Fehler)) throw x;
    erg = { fehler: x.message };
  }
  if ((erg.fehler ?? null) !== absichtFehler) throw new Error(`rueckfall ${fall}: ${erg.fehler ?? 'ok'}, Absicht ${absichtFehler ?? 'ok'}`);
  rueckZeile.push({ fall, eingabe: e, vorher, erwartet: erg });
};
rueckFall('Grund keine_verbindung', R1, NULL64);
rueckFall('Grund frist', { ...R1, grund: 'frist' }, sha('x'));
rueckFall('Grund antwort_ungueltig', { ...R1, grund: 'antwort_ungueltig' }, sha('x'));
rueckFall('Route und Sitzung mit 64 Zeichen', { ...R1, route: `a.b-c_${'d'.repeat(58)}`, sitzung: `a.b-c_${'d'.repeat(58)}` }, NULL64);
rueckFall('Grund nicht aus der Liste', { ...R1, grund: 'timeout' }, NULL64, 'feld_ungueltig:grund');
rueckFall('Grund mit Grossbuchstaben', { ...R1, grund: 'Frist' }, NULL64, 'feld_ungueltig:grund');
rueckFall('Grund ein Grund einer anderen Zeilenart', { ...R1, grund: 'pk.hallo_fehlt' }, NULL64, 'feld_ungueltig:grund');
rueckFall('Grund leer', { ...R1, grund: '' }, NULL64, 'feld_ungueltig:grund');
rueckFall('Grund null', { ...R1, grund: null }, NULL64, 'feld_ungueltig:grund');
rueckFall('Route null (hier kein null erlaubt)', { ...R1, route: null }, NULL64, 'feld_ungueltig:route');
rueckFall('Route mit Grossbuchstaben', { ...R1, route: 'Cloud' }, NULL64, 'feld_ungueltig:route');
rueckFall('Route leer', { ...R1, route: '' }, NULL64, 'feld_ungueltig:route');
rueckFall('Route mit 65 Zeichen', { ...R1, route: 'r'.repeat(65) }, NULL64, 'feld_ungueltig:route');
rueckFall('Sitzung null (hier kein null erlaubt)', { ...R1, sitzung: null }, NULL64, 'feld_ungueltig:sitzung');
rueckFall('Sitzung mit Grossbuchstaben', { ...R1, sitzung: 'S-1' }, NULL64, 'feld_ungueltig:sitzung');
rueckFall('Sitzung leer', { ...R1, sitzung: '' }, NULL64, 'feld_ungueltig:sitzung');
rueckFall('Sitzung mit 65 Zeichen', { ...R1, sitzung: 's'.repeat(65) }, NULL64, 'feld_ungueltig:sitzung');
rueckFall('vorher keine 64 hex', R1, 'abc', 'feld_ungueltig:vorher');
rueckFall('Zeit vor 1970', { ...R1, zeit_ms: -1 }, NULL64, 'zeit_ungueltig');
rueckFall('zwei Fehler: Grund vor Route', { ...R1, grund: 'x', route: 'X' }, NULL64, 'feld_ungueltig:grund');
rueckFall('zwei Fehler: Route vor Sitzung', { ...R1, route: 'X', sitzung: 'X' }, NULL64, 'feld_ungueltig:route');
rueckFall('zwei Fehler: Sitzung vor vorher', { ...R1, sitzung: 'X' }, 'abc', 'feld_ungueltig:sitzung');
rueckFall('zwei Fehler: Felder vor Zeit', { ...R1, sitzung: 'X', zeit_ms: -1 }, NULL64, 'feld_ungueltig:sitzung');

{
  const r1 = { ...R1 };
  const r2 = { ...R1, zeit_ms: T0 + 1000, grund: 'frist', sitzung: 's-2' };
  const r3 = { ...R1, zeit_ms: T0 + 2000, grund: 'antwort_ungueltig' };
  const z1 = zeileRueckfall(r1, NULL64);
  const z2 = zeileRueckfall(r2, sha(z1));
  const z3 = zeileRueckfall(r3, sha(z2));
  const ok = (zeilen, letzte) => ({ exit: 0, ok: true, zeilen, bruch: null, letzte });
  const rF = (fall, dateien, aufruf, absicht) => pFall(fall, dateien, aufruf, absicht, rueckPruefe);
  const P = ['pruefe', `@${BRAIN}`];
  const mitW = (z, f) => { const o = JSON.parse(z); f(o); return jcs(o); };
  rF('drei Rueckfall-Zeilen mit den drei Gruenden: gruen', [datei(BRAIN, [z1, z2, z3])], P, ok(3, sha(z3)));
  const g2 = zeileGesperrt(E1, sha(z1));
  const r3g = zeileRueckfall(r3, sha(g2));
  const g4 = zeileGesperrt(E2, sha(r3g));
  rF('Rueckfall- und Sperrzeilen gemischt in einer Kette: gruen', [datei(BRAIN, [z1, g2, r3g, g4])], P, ok(4, sha(g4)));
  const a3 = zeileAbgewiesen(A1, sha(g2));
  const r4a = zeileRueckfall(r3, sha(a3));
  rF('Rueckfall, gesperrt und abgewiesen gemischt in einer Kette: gruen', [datei(BRAIN, [z1, g2, a3, r4a])], P, ok(4, sha(r4a)));
  rF('Grund in Zeile 2 von Hand geaendert: rot in Zeile 3', [datei(BRAIN, [z1, z2.replace('"grund":"frist"', '"grund":"keine_verbindung"'), z3])], P, br(BRAIN, 3, 'kette_gebrochen', 2));
  rF('Leerzeichen eingefuegt: nicht kanonisch', [datei(BRAIN, [z1, z2.replace('"grund":"frist"', '"grund": "frist"')])], P, br(BRAIN, 2, 'nicht_kanonisch', 1));
  for (const f of ['anfrage', 'adresse', 'meldung']) rF(`zusaetzliches Feld ${f}: form_falsch`, [datei(BRAIN, [z1, mitW(z2, (o) => { o[f] = 'x'; })])], P, br(BRAIN, 2, 'form_falsch', 1));
  rF('zusaetzliches Feld mit null: form_falsch', [datei(BRAIN, [mitW(z1, (o) => { o.notiz = null; })])], P, br(BRAIN, 1, 'form_falsch', 0));
  for (const f of ['aktionsname', 'ergebnis', 'grund', 'route', 'sitzung', 'zeit']) rF(`Feld ${f} fehlt: form_falsch`, [datei(BRAIN, [mitW(z1, (o) => { delete o[f]; })])], P, br(BRAIN, 1, 'form_falsch', 0));
  rF('Feld fassung fehlt in brain-Datei: fassung fehlt', [datei(BRAIN, [mitW(z1, (o) => { delete o.fassung; })])], P, br(BRAIN, 1, 'fassung_fehlt', 0));
  rF('Feld vorher fehlt: vorher fehlt', [datei(BRAIN, [mitW(z1, (o) => { delete o.vorher; })])], P, br(BRAIN, 1, 'vorher_fehlt', 0));
  rF('Grund nicht aus der Liste: form_falsch', [datei(BRAIN, [mitW(z1, (o) => { o.grund = 'timeout'; })])], P, br(BRAIN, 1, 'form_falsch', 0));
  rF('Grund mit Grossbuchstaben: form_falsch', [datei(BRAIN, [mitW(z1, (o) => { o.grund = 'Frist'; })])], P, br(BRAIN, 1, 'form_falsch', 0));
  rF('Grund kein Text: form_falsch', [datei(BRAIN, [mitW(z1, (o) => { o.grund = 5; })])], P, br(BRAIN, 1, 'form_falsch', 0));
  rF('Grund null: form_falsch', [datei(BRAIN, [mitW(z1, (o) => { o.grund = null; })])], P, br(BRAIN, 1, 'form_falsch', 0));
  rF('Route null: form_falsch', [datei(BRAIN, [mitW(z1, (o) => { o.route = null; })])], P, br(BRAIN, 1, 'form_falsch', 0));
  rF('Sitzung null: form_falsch', [datei(BRAIN, [mitW(z1, (o) => { o.sitzung = null; })])], P, br(BRAIN, 1, 'form_falsch', 0));
  rF('Route und Sitzung null: form_falsch', [datei(BRAIN, [mitW(z1, (o) => { o.route = null; o.sitzung = null; })])], P, br(BRAIN, 1, 'form_falsch', 0));
  rF('Route mit Grossbuchstaben: form_falsch', [datei(BRAIN, [mitW(z1, (o) => { o.route = 'Cloud'; })])], P, br(BRAIN, 1, 'form_falsch', 0));
  rF('Sitzung mit Leerzeichen: form_falsch', [datei(BRAIN, [mitW(z1, (o) => { o.sitzung = 's 1'; })])], P, br(BRAIN, 1, 'form_falsch', 0));
  rF('Ergebnis unbekannt (ok): form_falsch', [datei(BRAIN, [mitW(z1, (o) => { o.ergebnis = 'ok'; })])], P, br(BRAIN, 1, 'form_falsch', 0));
  rF('Ergebnis vektor statt lexikalisch: form_falsch', [datei(BRAIN, [mitW(z1, (o) => { o.ergebnis = 'vektor'; })])], P, br(BRAIN, 1, 'form_falsch', 0));
  rF('freie Form der Zeit vor dem Bau (ergebnis ok, Feld feld): form_falsch', [datei(BRAIN, [jcs({ aktionsname: 'suche.rueckfall', ergebnis: 'ok', fassung: 2, feld: 'wert', vorher: NULL64, zeit: zeitText(T0) })])], P, br(BRAIN, 1, 'form_falsch', 0));
  rF('Zeit ohne Millisekunden: form_falsch', [datei(BRAIN, [mitW(z1, (o) => { o.zeit = '2026-11-20T13:00:00Z'; })])], P, br(BRAIN, 1, 'form_falsch', 0));
  rF('fassung 3: form_falsch', [datei(BRAIN, [mitW(z1, (o) => { o.fassung = 3; })])], P, br(BRAIN, 1, 'form_falsch', 0));
  rF('ohne fassung in gateway-Datei (1g): form_falsch', [datei('gateway-2026-11.jsonl', [mitW(z1, (o) => { delete o.fassung; })])], ['pruefe', '@gateway-2026-11.jsonl'], br('gateway-2026-11.jsonl', 1, 'form_falsch', 0));

  const rk = (eingabe, absicht = 'ok', quelle = 'brain') => ({ art: 'rueckfall', quelle, eingabe, absicht });
  const nachRueck = () => rueckAnhaengen.push(monateFaelle.pop());
  mFall('rueckfall: neue Datei, erste Zeile mit 64 Nullen', {}, [rk(r1)]);
  nachRueck();
  {
    const ende = mFall('rueckfall und gesperrt hintereinander, dann der Wechsel in den Dezember mit Anker', { [NOVD]: text(novZ.zeilen) }, [rk({ ...r1, zeit_ms: NOV + 5000 }), g(ev(NOV + 6000, 4)), rk({ ...r2, zeit_ms: DEZ }), rk({ ...r3, zeit_ms: DEZ + 1 })]);
    nachRueck();
    if (zeilenVon(ende[A]).length !== 1 || zeilenVon(ende[DEZD]).length !== 2) throw new Error('rueckfall: Wechsel');
  }
  mFall('rueckfall: jeder der drei Gruende', {}, [rk(r1), rk({ ...r1, zeit_ms: T0 + 1, grund: 'frist' }), rk({ ...r1, zeit_ms: T0 + 2, grund: 'antwort_ungueltig' }), rk({ ...r1, zeit_ms: T0 + 3, grund: 'timeout' }, 'feld_ungueltig:grund')]);
  nachRueck();
  mFall('rueckfall: Felder in der Reihenfolge Grund, Route, Sitzung', {}, [
    rk({ ...r1, grund: 'x', route: 'X' }, 'feld_ungueltig:grund'),
    rk({ ...r1, route: 'X', sitzung: 'X' }, 'feld_ungueltig:route'),
    rk({ ...r1, sitzung: null }, 'feld_ungueltig:sitzung'),
    rk({ ...r1, route: null }, 'feld_ungueltig:route'),
  ]);
  nachRueck();
  mFall('rueckfall: Felder vor Quelle vor Zeit', {}, [rk({ ...r1, grund: 'x' }, 'feld_ungueltig:grund', 'audit'), rk(r1, 'feld_ungueltig:quelle', 'audit'), rk({ ...r1, zeit_ms: -1 }, 'feld_ungueltig:quelle', 'audit'), rk({ ...r1, zeit_ms: -1 }, 'zeit_ungueltig')]);
  nachRueck();
  mFall('rueckfall: Zeit rueckwaerts nach dem Wechsel', { [NOVD]: text(novZ.zeilen) }, [rk({ ...r1, zeit_ms: DEZ }), rk({ ...r1, zeit_ms: NOV + 9 }, 'zeit_rueckwaerts')]);
  nachRueck();
  const zlR = (objekt, absicht) => ({ art: 'zeile', quelle: 'brain', zeit_ms: NOV, objekt, absicht });
  const basis = { aktionsname: 'suche.rueckfall', ergebnis: 'lexikalisch', grund: 'frist', route: 'cloud-beispiel', sitzung: 's-1' };
  const ohne = (f) => { const o = { ...basis }; delete o[f]; return o; };
  mFall('allgemeines Anhaengen: suche.rueckfall nur in der geschlossenen Form', {}, [
    zlR({ ...basis, anfrage: 'x' }, 'feld_ungueltig:zeile'), zlR({ ...basis, adresse: 'x' }, 'feld_ungueltig:zeile'), zlR({ ...basis, meldung: 'x' }, 'feld_ungueltig:zeile'),
    zlR({ ...basis, grund: 'timeout' }, 'feld_ungueltig:zeile'), zlR({ ...basis, ergebnis: 'ok' }, 'feld_ungueltig:zeile'),
    zlR({ ...basis, route: null }, 'feld_ungueltig:zeile'), zlR({ ...basis, sitzung: null }, 'feld_ungueltig:zeile'),
    zlR(ohne('grund'), 'feld_ungueltig:zeile'), zlR(ohne('route'), 'feld_ungueltig:zeile'), zlR(ohne('sitzung'), 'feld_ungueltig:zeile'),
    zlR(basis, 'ok'),
  ]);
  nachRueck();
  const zr = kettenStueck([ev(NOV + 10, 3)], novZ.letzte).zeilen;
  const rkz = zeileRueckfall({ ...r1, zeit_ms: NOV + 20 }, sha(zr[0]));
  mFall('mehrere Zeilen mit einer Rueckfall-Zeile: gepruefte Form', { [NOVD]: text(novZ.zeilen) }, [
    { art: 'zeilen', quelle: 'brain', erwartet_vorher: novZ.letzte, zeilen: [zr[0], jcs({ ...JSON.parse(rkz), anfrage: 'x' })], absicht: 'zeile_ungueltig:form_falsch' },
    { art: 'zeilen', quelle: 'brain', erwartet_vorher: novZ.letzte, zeilen: [zr[0], rkz], absicht: 'ok' },
  ]);
  nachRueck();
}

// --- Fälle: ordnermarke.geloest und ordnermarke.gesenkt (Abschnitt 6.4) ---

const ordZeile = [];
const ordPruefe = [];
const ordAnhaengen = [];
{
  const MK = 'a1b2c3d4e5f60718293a4b5c6d7e8f90';
  const GE = { zeit_ms: T0, aktionsname: 'ordnermarke.geloest', marke: MK, klasse_alt: 'kundendaten', klasse_neu: null, kunde_alt: 'k-beispiel', kunde_neu: null };
  const SE = { zeit_ms: T0, aktionsname: 'ordnermarke.gesenkt', marke: MK, klasse_alt: 'kundendaten', klasse_neu: 'intern', kunde_alt: 'k-beispiel', kunde_neu: 'k-beispiel' };
  const ordFall = (fall, e, vorher, absichtFehler = null) => {
    let erg;
    try {
      const z = zeileOrdnermarke(e, vorher);
      erg = { zeile: z, sha256: sha(z) };
    } catch (x) {
      if (!(x instanceof Fehler)) throw x;
      erg = { fehler: x.message };
    }
    if ((erg.fehler ?? null) !== absichtFehler) throw new Error(`ordnermarke ${fall}: ${erg.fehler ?? 'ok'}, Absicht ${absichtFehler ?? 'ok'}`);
    ordZeile.push({ fall, eingabe: e, vorher, erwartet: erg });
  };
  ordFall('geloest: Kunde und Klasse der alten Marke', GE, NULL64);
  ordFall('geloest: nur die Klasse bekannt (kunde_alt null)', { ...GE, kunde_alt: null }, sha('x'));
  ordFall('geloest: nur der Kunde bekannt (klasse_alt null)', { ...GE, klasse_alt: null }, NULL64);
  ordFall('gesenkt: kundendaten nach intern, Kunde bleibt', SE, NULL64);
  ordFall('gesenkt: Marke ohne Kunde (kunde_alt und kunde_neu null)', { ...SE, kunde_alt: null, kunde_neu: null }, NULL64);
  ordFall('gesenkt: klasse_alt null, klasse_neu gesetzt', { ...SE, klasse_alt: null }, NULL64);
  ordFall('marke aus 32 Nullen (Grenze der Form)', { ...GE, marke: '0'.repeat(32) }, NULL64);
  ordFall('Kennung mit 64 Zeichen in klasse_alt (obere Grenze)', { ...GE, klasse_alt: `a.b-c_${'d'.repeat(58)}` }, NULL64);
  ordFall('Aktionsname unbekannt', { ...GE, aktionsname: 'ordnermarke.entfernt' }, NULL64, 'feld_ungueltig:aktionsname');
  ordFall('Aktionsname ausgabe.gesperrt', { ...GE, aktionsname: 'ausgabe.gesperrt' }, NULL64, 'feld_ungueltig:aktionsname');
  ordFall('Aktionsname null', { ...GE, aktionsname: null }, NULL64, 'feld_ungueltig:aktionsname');
  ordFall('marke mit Grossbuchstaben', { ...GE, marke: MK.toUpperCase() }, NULL64, 'feld_ungueltig:marke');
  ordFall('marke mit 31 Zeichen', { ...GE, marke: MK.slice(1) }, NULL64, 'feld_ungueltig:marke');
  ordFall('marke mit 33 Zeichen', { ...GE, marke: `${MK}0` }, NULL64, 'feld_ungueltig:marke');
  ordFall('marke leer', { ...GE, marke: '' }, NULL64, 'feld_ungueltig:marke');
  ordFall('marke null', { ...GE, marke: null }, NULL64, 'feld_ungueltig:marke');
  ordFall('marke als Pfad', { ...GE, marke: '/srv/beispiel/projekt' }, NULL64, 'feld_ungueltig:marke');
  ordFall('marke als sha256 (64 hex, etwa ueber einen Pfad)', { ...GE, marke: sha('/srv/beispiel/projekt') }, NULL64, 'feld_ungueltig:marke');
  ordFall('marke mit g (kein hex)', { ...GE, marke: `g${MK.slice(1)}` }, NULL64, 'feld_ungueltig:marke');
  ordFall('klasse_alt mit Grossbuchstaben', { ...GE, klasse_alt: 'Kundendaten' }, NULL64, 'feld_ungueltig:klasse_alt');
  ordFall('klasse_alt mit Pfad', { ...GE, klasse_alt: '/srv/beispiel' }, NULL64, 'feld_ungueltig:klasse_alt');
  ordFall('klasse_alt leer', { ...GE, klasse_alt: '' }, NULL64, 'feld_ungueltig:klasse_alt');
  ordFall('klasse_neu mit Grossbuchstaben (gesenkt)', { ...SE, klasse_neu: 'Intern' }, NULL64, 'feld_ungueltig:klasse_neu');
  ordFall('kunde_alt mit 65 Zeichen', { ...GE, kunde_alt: 'k'.repeat(65) }, NULL64, 'feld_ungueltig:kunde_alt');
  ordFall('kunde_neu mit Leerzeichen (gesenkt)', { ...SE, kunde_neu: 'k beispiel' }, NULL64, 'feld_ungueltig:kunde_neu');
  ordFall('geloest: kunde_alt und klasse_alt beide null', { ...GE, kunde_alt: null, klasse_alt: null }, NULL64, 'feld_ungueltig:klasse_alt');
  ordFall('geloest mit klasse_neu', { ...GE, klasse_neu: 'intern' }, NULL64, 'feld_ungueltig:klasse_neu');
  ordFall('geloest mit kunde_neu', { ...GE, kunde_neu: 'k-beispiel' }, NULL64, 'feld_ungueltig:kunde_neu');
  ordFall('gesenkt: klasse_neu null', { ...SE, klasse_neu: null }, NULL64, 'feld_ungueltig:klasse_neu');
  ordFall('gesenkt: klasse_neu gleich klasse_alt', { ...SE, klasse_neu: 'kundendaten' }, NULL64, 'feld_ungueltig:klasse_neu');
  ordFall('gesenkt: klasse_alt und klasse_neu beide null', { ...SE, klasse_alt: null, klasse_neu: null }, NULL64, 'feld_ungueltig:klasse_neu');
  ordFall('gesenkt mit anderem kunde_neu', { ...SE, kunde_neu: 'k-anderer' }, NULL64, 'feld_ungueltig:kunde_neu');
  ordFall('gesenkt: kunde_neu null bei kunde_alt gesetzt', { ...SE, kunde_neu: null }, NULL64, 'feld_ungueltig:kunde_neu');
  ordFall('gesenkt: kunde_alt null, kunde_neu gesetzt', { ...SE, kunde_alt: null }, NULL64, 'feld_ungueltig:kunde_neu');
  ordFall('vorher keine 64 hex', GE, 'abc', 'feld_ungueltig:vorher');
  ordFall('Zeit vor 1970', { ...GE, zeit_ms: -1 }, NULL64, 'zeit_ungueltig');
  ordFall('zwei Fehler: Aktionsname vor marke', { ...GE, aktionsname: 'x', marke: 'X' }, NULL64, 'feld_ungueltig:aktionsname');
  ordFall('zwei Fehler: marke vor klasse_alt', { ...GE, marke: 'X', klasse_alt: 'X' }, NULL64, 'feld_ungueltig:marke');
  ordFall('zwei Fehler: Form vor Kopplung (klasse_alt Form, klasse_neu Kopplung)', { ...GE, klasse_alt: 'X', klasse_neu: 'intern' }, NULL64, 'feld_ungueltig:klasse_alt');
  ordFall('zwei Fehler: Kopplung klasse_neu vor kunde_neu', { ...GE, klasse_neu: 'intern', kunde_neu: 'k-x' }, NULL64, 'feld_ungueltig:klasse_neu');
  ordFall('zwei Fehler: Felder vor vorher', { ...GE, marke: 'X' }, 'abc', 'feld_ungueltig:marke');
  ordFall('zwei Fehler: vorher vor Zeit', GE, 'abc', 'feld_ungueltig:vorher');
  ordFall('zwei Fehler: Felder vor Zeit', { ...GE, marke: 'X', zeit_ms: -1 }, NULL64, 'feld_ungueltig:marke');

  const o1 = { ...GE };
  const o2 = { ...SE, zeit_ms: T0 + 1000, marke: 'f'.repeat(32) };
  const o3 = { ...GE, zeit_ms: T0 + 2000, kunde_alt: null, marke: '0123456789abcdef0123456789abcdef' };
  const z1 = zeileOrdnermarke(o1, NULL64);
  const z2 = zeileOrdnermarke(o2, sha(z1));
  const z3 = zeileOrdnermarke(o3, sha(z2));
  const z2n = zeileOrdnermarke(o2, NULL64); // gesenkt als erste Zeile einer Datei
  const ok = (zeilen, letzte) => ({ exit: 0, ok: true, zeilen, bruch: null, letzte });
  const oF = (fall, dateien, aufruf, absicht) => pFall(fall, dateien, aufruf, absicht, ordPruefe);
  const P = ['pruefe', `@${BRAIN}`];
  const mitW = (z, f) => { const o = JSON.parse(z); f(o); return jcs(o); };
  const rot1 = (fall, f, grund = 'form_falsch', z = z1, d = BRAIN) => oF(fall, [datei(d, [mitW(z, f)])], ['pruefe', `@${d}`], br(d, 1, grund, 0));
  oF('drei Zeilen geloest, gesenkt, geloest: gruen', [datei(BRAIN, [z1, z2, z3])], P, ok(3, sha(z3)));
  const g2 = zeileGesperrt(E1, sha(z1));
  const z4 = zeileOrdnermarke(o2, sha(g2));
  oF('ordnermarke und gesperrt gemischt in einer Kette: gruen', [datei(BRAIN, [z1, g2, z4])], P, ok(3, sha(z4)));
  oF('Datei ordnermarke-2026-11.jsonl: gruen', [datei('ordnermarke-2026-11.jsonl', [z1, z2])], ['pruefe', '@ordnermarke-2026-11.jsonl'], ok(2, sha(z2)));
  oF('klasse_neu in Zeile 2 von Hand geaendert: rot in Zeile 3', [datei(BRAIN, [z1, z2.replace('"klasse_neu":"intern"', '"klasse_neu":"oeffentlich"'), z3])], P, br(BRAIN, 3, 'kette_gebrochen', 2));
  oF('Leerzeichen eingefuegt: nicht kanonisch', [datei(BRAIN, [z1, z2.replace('"klasse_neu":"intern"', '"klasse_neu": "intern"')])], P, br(BRAIN, 2, 'nicht_kanonisch', 1));
  oF('letzte Zeile geaendert: ohne --letzte unentdeckt, mit --letzte rot', [datei(BRAIN, [z1, z2.replace('"klasse_neu":"intern"', '"klasse_neu":"oeffentlich"')])], ['pruefe', '--letzte', sha(z2), `@${BRAIN}`], br(BRAIN, 2, 'letzte_falsch', 2));
  rot1('zusaetzliches Feld ordner: form_falsch', (o) => { o.ordner = '/srv/beispiel/projekt'; });
  rot1('zusaetzliches Feld ordner_hash: form_falsch', (o) => { o.ordner_hash = sha('/srv/beispiel/projekt'); });
  rot1('zusaetzliches Feld titel: form_falsch', (o) => { o.titel = 't'; });
  rot1('zusaetzliches Feld ordner in Zeile 2: rot in Zeile 2', (o) => { o.ordner = '/srv/beispiel/projekt'; }, 'form_falsch', z1);
  for (const f of ['klasse_alt', 'klasse_neu', 'kunde_alt', 'kunde_neu', 'marke', 'ergebnis']) rot1(`Feld ${f} fehlt: form_falsch`, (o) => { delete o[f]; });
  rot1('marke mit Grossbuchstaben: form_falsch', (o) => { o.marke = MK.toUpperCase(); });
  rot1('marke mit 31 Zeichen: form_falsch', (o) => { o.marke = MK.slice(1); });
  rot1('marke mit 33 Zeichen: form_falsch', (o) => { o.marke = `${MK}0`; });
  rot1('marke als sha256 (64 hex): form_falsch', (o) => { o.marke = sha('/srv/beispiel/projekt'); });
  rot1('marke als Pfad: form_falsch', (o) => { o.marke = '/srv/beispiel/projekt'; });
  rot1('marke null: form_falsch', (o) => { o.marke = null; });
  rot1('marke als Zahl: form_falsch', (o) => { o.marke = 5; });
  rot1('klasse_alt mit Grossbuchstaben: form_falsch', (o) => { o.klasse_alt = 'Kundendaten'; });
  rot1('kunde_alt als Zahl: form_falsch', (o) => { o.kunde_alt = 5; });
  rot1('geloest mit klasse_neu: form_falsch', (o) => { o.klasse_neu = 'intern'; });
  rot1('geloest mit kunde_neu: form_falsch', (o) => { o.kunde_neu = 'k-beispiel'; });
  rot1('geloest mit kunde_alt und klasse_alt null: form_falsch', (o) => { o.kunde_alt = null; o.klasse_alt = null; });
  rot1('gesenkt mit klasse_neu gleich klasse_alt: form_falsch', (o) => { o.klasse_neu = o.klasse_alt; }, 'form_falsch', z2n);
  rot1('gesenkt mit klasse_neu null: form_falsch', (o) => { o.klasse_neu = null; }, 'form_falsch', z2n);
  rot1('gesenkt mit anderem kunde_neu: form_falsch', (o) => { o.kunde_neu = 'k-anderer'; }, 'form_falsch', z2n);
  rot1('gesenkt mit kunde_neu null: form_falsch', (o) => { o.kunde_neu = null; }, 'form_falsch', z2n);
  rot1('Ergebnis geloest statt ausgefuehrt: form_falsch', (o) => { o.ergebnis = 'geloest'; });
  rot1('Ergebnis unbekannt: form_falsch', (o) => { o.ergebnis = 'unbekannt'; });
  rot1('Ergebnis null: form_falsch', (o) => { o.ergebnis = null; });
  rot1('Zeit ohne Millisekunden: form_falsch', (o) => { o.zeit = '2026-11-20T13:00:00Z'; });
  rot1('fassung 3: form_falsch', (o) => { o.fassung = 3; });
  rot1('ohne fassung in brain-Datei: fassung fehlt', (o) => { delete o.fassung; }, 'fassung_fehlt');
  rot1('ohne fassung in gateway-Datei (1g): form_falsch', (o) => { delete o.fassung; }, 'form_falsch', z1, 'gateway-2026-11.jsonl');

  const om = (eingabe, absicht = 'ok', quelle = 'ordnermarke') => ({ art: 'ordnermarke', quelle, eingabe, absicht });
  const nachOrd = () => ordAnhaengen.push(monateFaelle.pop());
  const OMQ = ['ordnermarke'];
  const NOVO = monat('ordnermarke', NOV);
  const DEZO = monat('ordnermarke', DEZ);
  const AO = 'ordnermarke.anker.jsonl';
  mFall('ordnermarke: neue Datei, erste Zeile mit 64 Nullen', {}, [om({ ...o1, zeit_ms: NOV })], OMQ);
  nachOrd();
  {
    const n1 = zeileOrdnermarke({ ...o1, zeit_ms: NOV }, NULL64);
    const ende = mFall('ordnermarke: geloest und gesenkt, dann der Wechsel in den Dezember mit Anker', { [NOVO]: `${n1}\n` }, [om({ ...o2, zeit_ms: NOV + 5000 }), om({ ...o3, zeit_ms: DEZ }), om({ ...o2, zeit_ms: DEZ + 1 })], OMQ);
    nachOrd();
    if (zeilenVon(ende[AO]).length !== 1 || zeilenVon(ende[DEZO]).length !== 2) throw new Error('ordnermarke: Wechsel');
  }
  mFall('ordnermarke: Felder in der Reihenfolge Aktionsname, marke, Formen, Kopplung', {}, [
    om({ ...o1, aktionsname: 'x', marke: 'X' }, 'feld_ungueltig:aktionsname'),
    om({ ...o1, marke: 'X', klasse_alt: 'X' }, 'feld_ungueltig:marke'),
    om({ ...o1, klasse_alt: 'X', klasse_neu: 'intern' }, 'feld_ungueltig:klasse_alt'),
    om({ ...o1, klasse_neu: 'intern', kunde_neu: 'k-x' }, 'feld_ungueltig:klasse_neu'),
    om({ ...o2, kunde_neu: 'k-x' }, 'feld_ungueltig:kunde_neu'),
  ], OMQ);
  nachOrd();
  mFall('ordnermarke: Felder vor Quelle vor Zeit', {}, [om({ ...o1, marke: 'X' }, 'feld_ungueltig:marke', 'audit'), om(o1, 'feld_ungueltig:quelle', 'audit'), om({ ...o1, zeit_ms: -1 }, 'feld_ungueltig:quelle', 'audit'), om({ ...o1, zeit_ms: -1 }, 'zeit_ungueltig')], OMQ);
  nachOrd();
  mFall('ordnermarke: Zeit rueckwaerts nach dem Wechsel', { [NOVO]: `${zeileOrdnermarke({ ...o1, zeit_ms: NOV }, NULL64)}\n` }, [om({ ...o2, zeit_ms: DEZ }), om({ ...o2, zeit_ms: NOV + 9 }, 'zeit_rueckwaerts')], OMQ);
  nachOrd();
  const zlO = (objekt, absicht) => ({ art: 'zeile', quelle: 'ordnermarke', zeit_ms: NOV, objekt, absicht });
  const bG = { aktionsname: 'ordnermarke.geloest', ergebnis: 'ausgefuehrt', marke: MK, klasse_alt: 'kundendaten', klasse_neu: null, kunde_alt: 'k-beispiel', kunde_neu: null };
  const bS = { aktionsname: 'ordnermarke.gesenkt', ergebnis: 'ausgefuehrt', marke: MK, klasse_alt: 'kundendaten', klasse_neu: 'intern', kunde_alt: 'k-beispiel', kunde_neu: 'k-beispiel' };
  mFall('allgemeines Anhaengen: ordnermarke.* nur in der geschlossenen Form', {}, [
    zlO({ ...bG, ordner: '/srv/beispiel/projekt' }, 'feld_ungueltig:zeile'),
    zlO({ ...bG, ordner_hash: sha('/srv/beispiel/projekt') }, 'feld_ungueltig:zeile'),
    zlO({ ...bG, marke: MK.toUpperCase() }, 'feld_ungueltig:zeile'),
    zlO({ ...bG, marke: MK.slice(1) }, 'feld_ungueltig:zeile'),
    zlO({ ...bG, klasse_neu: 'intern' }, 'feld_ungueltig:zeile'),
    zlO({ ...bS, klasse_neu: 'kundendaten' }, 'feld_ungueltig:zeile'),
    zlO({ ...bS, kunde_neu: 'k-anderer' }, 'feld_ungueltig:zeile'),
    zlO({ ...bG, ergebnis: 'unbekannt' }, 'feld_ungueltig:zeile'),
    zlO((() => { const o = { ...bG }; delete o.kunde_neu; return o; })(), 'feld_ungueltig:zeile'),
    zlO(bG, 'ok'),
    zlO(bS, 'ok'),
  ], OMQ);
  nachOrd();
  const n1 = zeileOrdnermarke({ ...o1, zeit_ms: NOV }, NULL64);
  const pk = zeileOrdnermarke({ ...o2, zeit_ms: NOV + 20 }, sha(n1));
  mFall('mehrere Zeilen mit einer ordnermarke-Zeile: gepruefte Form', { [NOVO]: `${n1}\n` }, [
    { art: 'zeilen', quelle: 'ordnermarke', erwartet_vorher: sha(n1), zeilen: [jcs({ ...JSON.parse(pk), ordner: '/srv/beispiel/projekt' })], absicht: 'zeile_ungueltig:form_falsch' },
    { art: 'zeilen', quelle: 'ordnermarke', erwartet_vorher: sha(n1), zeilen: [pk], absicht: 'ok' },
  ], OMQ);
  nachOrd();
}

// --- Fälle: person.geloescht und person.auskunft (Vertrag 9, Abschnitt 8) ---

const persPruefe = [];
const persAnhaengen = [];
{
  const PSA = `ps_${'a'.repeat(32)}`;
  const PSB = `ps_${'b'.repeat(32)}`;
  const gl = (ergebnis, handelnd, marke, ms = T0) => ({ aktionsname: 'person.geloescht', ergebnis, handelnd, loeschmarke: marke });
  const au = (ergebnis, handelnd, zeilen) => ({ aktionsname: 'person.auskunft', ergebnis, handelnd, zeilen });
  const bau = (objekt, vorher = NULL64, ms = T0) => zeileAllgemein(objekt, ms, vorher);
  const aFall = (fall, dateien, absicht) => pFall(fall, dateien, ['pruefe', `@${BRAIN}`], absicht, persPruefe);
  const gruen = (zeilen) => ({ exit: 0, ok: true, zeilen: zeilen.length, bruch: null, letzte: sha(zeilen[zeilen.length - 1]) });
  const rot = (zeile, grund) => br(BRAIN, zeile, grund, zeile - 1);
  const einzeln = (fall, objekt, grund) => {
    const z = jcs({ ...objekt, fassung: 2, vorher: NULL64, zeit: zeitText(T0) });
    aFall(fall, [datei(BRAIN, [z])], grund === null ? gruen([z]) : rot(1, grund));
  };
  // gueltig
  einzeln('geloescht, geloescht, Pseudonym handelnd', gl('geloescht', PSA, 'c'.repeat(64)), null);
  einzeln('geloescht, Selbstloeschung: handelnd null', gl('geloescht', null, 'c'.repeat(64)), null);
  einzeln('geloescht, unbekannt, Marke null', gl('unbekannt', PSA, null), null);
  einzeln('geloescht, unbekannt, Selbstloeschung null', gl('unbekannt', null, null), null);
  einzeln('auskunft, geliefert, 3 Zeilen', au('geliefert', PSA, 3), null);
  einzeln('auskunft, geliefert, 0 Zeilen', au('geliefert', PSA, 0), null);
  einzeln('auskunft, geliefert, obere Grenze 4294967295', au('geliefert', PSA, 4294967295), null);
  einzeln('auskunft, unbekannt, 0 Zeilen', au('unbekannt', PSB, 0), null);
  const l1 = bau(gl('geloescht', PSA, 'c'.repeat(64)));
  const l2 = bau(au('geliefert', PSB, 2), sha(l1), T0 + 1000);
  const l3 = bau(gl('unbekannt', null, null), sha(l2), T0 + 2000);
  aFall('drei Zeilen der Personenarten in einer Kette: gruen', [datei(BRAIN, [l1, l2, l3])], gruen([l1, l2, l3]));
  // ungueltig: geloescht
  einzeln('geloescht: ergebnis nicht aus der Liste', gl('geliefert', PSA, 'c'.repeat(64)), 'form_falsch');
  einzeln('geloescht: Marke fehlt bei geloescht (null)', gl('geloescht', PSA, null), 'form_falsch');
  einzeln('geloescht: Marke gesetzt bei unbekannt', gl('unbekannt', PSA, 'c'.repeat(64)), 'form_falsch');
  einzeln('geloescht: Marke mit Grossbuchstaben', gl('geloescht', PSA, 'C'.repeat(64)), 'form_falsch');
  einzeln('geloescht: Marke zu kurz', gl('geloescht', PSA, 'c'.repeat(63)), 'form_falsch');
  einzeln('geloescht: Marke keine Text', gl('geloescht', PSA, 5), 'form_falsch');
  einzeln('geloescht: handelnd kein Pseudonym (Kennung)', gl('geloescht', 'anna', 'c'.repeat(64)), 'form_falsch');
  einzeln('geloescht: handelnd ps_ mit 31 Ziffern', gl('geloescht', `ps_${'a'.repeat(31)}`, 'c'.repeat(64)), 'form_falsch');
  einzeln('geloescht: handelnd ps_ mit 33 Ziffern', gl('geloescht', `ps_${'a'.repeat(33)}`, 'c'.repeat(64)), 'form_falsch');
  einzeln('geloescht: handelnd ps_ mit Grossbuchstaben', gl('geloescht', `ps_${'A'.repeat(32)}`, 'c'.repeat(64)), 'form_falsch');
  einzeln('geloescht: handelnd ft_ statt ps_', gl('geloescht', `ft_${'a'.repeat(32)}`, 'c'.repeat(64)), 'form_falsch');
  einzeln('geloescht: handelnd keine Text', gl('geloescht', 5, 'c'.repeat(64)), 'form_falsch');
  einzeln('geloescht: zusaetzliches Feld kennung', { ...gl('geloescht', PSA, 'c'.repeat(64)), kennung: 'anna' }, 'form_falsch');
  einzeln('geloescht: zusaetzliches Feld pseudonym', { ...gl('geloescht', PSA, 'c'.repeat(64)), pseudonym: PSB }, 'form_falsch');
  for (const f of ['ergebnis', 'handelnd', 'loeschmarke']) {
    const o = gl('geloescht', PSA, 'c'.repeat(64)); delete o[f];
    einzeln(`geloescht: Feld ${f} fehlt`, o, 'form_falsch');
  }
  // ungueltig: auskunft
  einzeln('auskunft: ergebnis nicht aus der Liste', au('geloescht', PSA, 1), 'form_falsch');
  einzeln('auskunft: handelnd null (nicht erlaubt)', au('geliefert', null, 1), 'form_falsch');
  einzeln('auskunft: handelnd kein Pseudonym', au('geliefert', 'anna', 1), 'form_falsch');
  einzeln('auskunft: unbekannt mit 1 Zeile', au('unbekannt', PSA, 1), 'form_falsch');
  einzeln('auskunft: zeilen 4294967296', au('geliefert', PSA, 4294967296), 'form_falsch');
  einzeln('auskunft: zeilen -1', au('geliefert', PSA, -1), 'form_falsch');
  einzeln('auskunft: zeilen 1.5', au('geliefert', PSA, 1.5), 'form_falsch');
  einzeln('auskunft: zeilen als Text', au('geliefert', PSA, '3'), 'form_falsch');
  einzeln('auskunft: zeilen null', au('geliefert', PSA, null), 'form_falsch');
  einzeln('auskunft: zusaetzliches Feld kennung', { ...au('geliefert', PSA, 1), kennung: 'anna' }, 'form_falsch');
  einzeln('auskunft: zusaetzliches Feld loeschmarke', { ...au('geliefert', PSA, 1), loeschmarke: null }, 'form_falsch');
  for (const f of ['ergebnis', 'handelnd', 'zeilen']) {
    const o = au('geliefert', PSA, 1); delete o[f];
    einzeln(`auskunft: Feld ${f} fehlt`, o, 'form_falsch');
  }
  // Fassung
  const gz = jcs({ ...gl('geloescht', PSA, 'c'.repeat(64)), fassung: 2, vorher: NULL64, zeit: zeitText(T0) });
  const ohneF = (() => { const o = JSON.parse(gz); delete o.fassung; return jcs(o); })();
  aFall('geloescht ohne fassung in brain-Datei: fassung fehlt', [datei(BRAIN, [ohneF])], rot(1, 'fassung_fehlt'));
  pFall('geloescht ohne fassung in gateway-Datei (1g): form_falsch', [datei('gateway-2026-11.jsonl', [ohneF])], ['pruefe', '@gateway-2026-11.jsonl'], br('gateway-2026-11.jsonl', 1, 'form_falsch', 0), persPruefe);
  aFall('geloescht mit fassung 3: form_falsch', [datei(BRAIN, [jcs({ ...JSON.parse(gz), fassung: 3 })])], rot(1, 'form_falsch'));
  // allgemeines Anhaengen
  const zl = (objekt, absicht) => ({ art: 'zeile', quelle: 'brain', zeit_ms: NOV, objekt, absicht });
  mFall('allgemeines Anhaengen: person.geloescht nur in der geschlossenen Form', {}, [zl({ ...gl('geloescht', PSA, 'c'.repeat(64)), ergebnis: 'geloescht', kennung: 'anna', ...{} }, 'feld_ungueltig:zeile'), zl(gl('geloescht', 'anna', 'c'.repeat(64)), 'feld_ungueltig:zeile'), zl({ ...gl('unbekannt', PSA, null) }, 'ok')]);
  persAnhaengen.push(monateFaelle.pop());
  mFall('allgemeines Anhaengen: person.auskunft nur in der geschlossenen Form', {}, [zl(au('unbekannt', PSA, 2), 'feld_ungueltig:zeile'), zl(au('geliefert', null, 2), 'feld_ungueltig:zeile'), zl(au('geliefert', PSA, 2), 'ok')]);
  persAnhaengen.push(monateFaelle.pop());
}

// --- Fälle: die vier Zeilenarten der Entscheidungsstelle (Abschnitt 6.8, Vertrag 6 Abschnitte 7.1 bis 7.3) ---

const stellePruefe = [];
const stelleAnhaengen = [];
{
  const SD = 'stelle-2026-11.jsonl';
  const PSP = `ps_${'1'.repeat(32)}`;
  const PSE = `ps_${'a'.repeat(32)}`;
  const DIG = 'd'.repeat(64);
  const sch = (ueber = {}) => ({ aktionsname: 'mcp.schreibaufruf', anfrage: 'mf-1795179540000-1', digest: DIG, entscheidend: PSE, ergebnis: 'eingeloest', person: PSP, server: 'tickets', sitzung: 's-1', werkzeug: 'update', zeit_anfrage: zeitText(T0 - 7000), zeit_entscheidung: zeitText(T0 - 3000), ...ueber });
  const sg = (ueber = {}) => ({ aktionsname: 'sitzung.gestartet', ergebnis: 'gestartet', grund: null, harness: 'claude', kunde: 'k-beispiel', route: 'cloud-beispiel', sitzung: 's-1', ...ueber });
  const sa = (ueber = {}) => ({ aktionsname: 'sitzung.abgelehnt', ergebnis: 'abgelehnt', grund: 'start.route_unbekannt', harness: 'claude', kunde: 'k-beispiel', route: 'cloud-fremd', sitzung: 's-1', ...ueber });
  const va = (ueber = {}) => ({ aktionsname: 'vorgang.abgelehnt', anfrage: 'mf-1795179540000-1', aufrufer: 'hub', ergebnis: 'abgelehnt', grund: 'stelle.bereits_eingeloest', vorgang: 'mcp.einloesen', ...ueber });
  const ohne = (objekt, feld) => { const o = { ...objekt }; delete o[feld]; return o; };
  const sFall = (fall, dateien, absicht) => pFall(fall, dateien, ['pruefe', `@${SD}`], absicht, stellePruefe);
  const gruen = (zeilen) => ({ exit: 0, ok: true, zeilen: zeilen.length, bruch: null, letzte: sha(zeilen[zeilen.length - 1]) });
  const rot = (zeile, grund) => br(SD, zeile, grund, zeile - 1);
  const einzeln = (fall, objekt, grund) => {
    const z = jcs({ ...objekt, fassung: 2, vorher: NULL64, zeit: zeitText(T0) });
    sFall(fall, [datei(SD, [z])], grund === null ? gruen([z]) : rot(1, grund));
  };
  // mcp.schreibaufruf: gueltig, Zusatzfeld, fehlendes Feld
  einzeln('schreibaufruf eingeloest mit Entscheidendem: gueltig', sch(), null);
  einzeln('schreibaufruf mit Zusatzfeld vorschau: Form falsch', { ...sch(), vorschau: 'Inhalt der Notiz' }, 'form_falsch');
  einzeln('schreibaufruf ohne Feld digest: Form falsch', ohne(sch(), 'digest'), 'form_falsch');
  // weitere Formen und Kopplungen von mcp.schreibaufruf
  einzeln('schreibaufruf mit Zusatzfeld argumente: Form falsch', { ...sch(), argumente: { titel: 'Notiz' } }, 'form_falsch');
  einzeln('schreibaufruf mit Zusatzfeld pfad: Form falsch', { ...sch(), pfad: '/srv/beispiel/notizen' }, 'form_falsch');
  einzeln('schreibaufruf ohne Feld person: Form falsch', ohne(sch(), 'person'), 'form_falsch');
  einzeln('schreibaufruf ohne Feld zeit_entscheidung: Form falsch', ohne(sch(), 'zeit_entscheidung'), 'form_falsch');
  einzeln('schreibaufruf mit person als Name: Form falsch', sch({ person: 'anna' }), 'form_falsch');
  einzeln('schreibaufruf mit entscheidend als Name: Form falsch', sch({ entscheidend: 'anna' }), 'form_falsch');
  einzeln('schreibaufruf abgelehnt mit Entscheidendem: gueltig', sch({ ergebnis: 'abgelehnt' }), null);
  einzeln('schreibaufruf abgelehnt ohne Entscheidenden: Form falsch', sch({ ergebnis: 'abgelehnt', entscheidend: null, zeit_entscheidung: null }), 'form_falsch');
  einzeln('schreibaufruf ohne_freigabe ohne Entscheidenden: gueltig', sch({ ergebnis: 'ohne_freigabe', entscheidend: null, zeit_entscheidung: null }), null);
  einzeln('schreibaufruf ohne_freigabe mit fremdem Entscheidendem bei einem anderen Server: Form falsch', sch({ ergebnis: 'ohne_freigabe' }), 'form_falsch');
  einzeln('schreibaufruf ohne_freigabe mit Entscheidendem beim Server brain: gueltig nur fuer die Person selbst zur Zeit der Anfrage', sch({ ergebnis: 'ohne_freigabe', server: 'brain', entscheidend: PSP, zeit_entscheidung: zeitText(T0 - 7000) }), null);
  einzeln('schreibaufruf abgelaufen nach Erteilung: gueltig', sch({ ergebnis: 'abgelaufen' }), null);
  einzeln('schreibaufruf abgelaufen ohne Entscheidung: gueltig', sch({ ergebnis: 'abgelaufen', entscheidend: null, zeit_entscheidung: null }), null);
  einzeln('schreibaufruf mit Entscheidendem ohne Zeit der Entscheidung: Form falsch', sch({ zeit_entscheidung: null }), 'form_falsch');
  einzeln('schreibaufruf mit Zeit der Entscheidung ohne Entscheidenden: Form falsch', sch({ entscheidend: null }), 'form_falsch');
  einzeln('schreibaufruf mit ergebnis ausserhalb der Liste: Form falsch', sch({ ergebnis: 'erteilt' }), 'form_falsch');
  einzeln('schreibaufruf mit Anfragekennung ohne Praefix: Form falsch', sch({ anfrage: '1795179540000-1' }), 'form_falsch');
  // Nachtrag 17.12.2026: ohne_freigabe mit Entscheidendem nur beim Server brain, nur die Person selbst, nur zur Zeit der Anfrage;
  // sitzung null nur beim Server brain, dann fuer jedes Ergebnis
  const bm = (ueber = {}) => sch({ ergebnis: 'ohne_freigabe', entscheidend: PSP, server: 'brain', sitzung: null, werkzeug: 'brain_senken', zeit_entscheidung: zeitText(T0 - 7000), ...ueber });
  einzeln('schreibaufruf ohne_freigabe beim Server brain mit der Person selbst ohne Sitzung: gueltig', bm(), null);
  einzeln('schreibaufruf ohne_freigabe beim Server brain mit der Person selbst und Sitzung: gueltig', bm({ sitzung: 's-1' }), null);
  einzeln('schreibaufruf ohne_freigabe mit Entscheidendem bei einem anderen Server: Form falsch', bm({ server: 'tickets', sitzung: 's-1' }), 'form_falsch');
  einzeln('schreibaufruf ohne_freigabe beim Server brain mit einer anderen Person: Form falsch', bm({ entscheidend: PSE }), 'form_falsch');
  einzeln('schreibaufruf ohne_freigabe beim Server brain zu einer anderen Zeit: Form falsch', bm({ zeit_entscheidung: zeitText(T0 - 3000) }), 'form_falsch');
  einzeln('schreibaufruf ohne_freigabe beim Server brain ohne Zeit der Entscheidung: Form falsch', bm({ zeit_entscheidung: null }), 'form_falsch');
  einzeln('schreibaufruf ohne_freigabe beim Server brain ohne Entscheidenden ohne Sitzung: gueltig', bm({ entscheidend: null, zeit_entscheidung: null }), null);
  einzeln('schreibaufruf eingeloest beim Server brain ohne Sitzung: gueltig', bm({ ergebnis: 'eingeloest', entscheidend: PSE, zeit_entscheidung: zeitText(T0 - 3000) }), null);
  einzeln('schreibaufruf mit sitzung null bei einem anderen Server: Form falsch', sch({ sitzung: null }), 'form_falsch');
  einzeln('schreibaufruf mit sitzung als Nicht-Schluessel: Form falsch', sch({ sitzung: 'S 1' }), 'form_falsch');
  einzeln('schreibaufruf mit Anfragekennung null: Form falsch', sch({ anfrage: null }), 'form_falsch');
  einzeln('schreibaufruf mit digest in Grossbuchstaben: Form falsch', sch({ digest: 'D'.repeat(64) }), 'form_falsch');
  einzeln('schreibaufruf mit werkzeug als Pfad: Form falsch', sch({ werkzeug: '/srv/beispiel/werkzeug' }), 'form_falsch');
  einzeln('schreibaufruf mit werkzeug in Grossbuchstaben: gueltig', sch({ werkzeug: 'Update' }), null);
  einzeln('schreibaufruf mit zeit_anfrage ohne Millisekunden: Form falsch', sch({ zeit_anfrage: '2026-11-20T13:00:01Z' }), 'form_falsch');
  // sitzung.gestartet: gueltig, Zusatzfeld, fehlendes Feld
  einzeln('sitzung.gestartet mit allen vier Werten: gueltig', sg(), null);
  einzeln('sitzung.gestartet mit Zusatzfeld vorschau: Form falsch', { ...sg(), vorschau: 'erste Antwort' }, 'form_falsch');
  einzeln('sitzung.gestartet ohne Feld route: Form falsch', ohne(sg(), 'route'), 'form_falsch');
  einzeln('sitzung.gestartet mit Grund: Form falsch', sg({ grund: 'start.route_unbekannt' }), 'form_falsch');
  einzeln('sitzung.gestartet mit allen vier Werten null: gueltig', sg({ harness: null, kunde: null, route: null, sitzung: null }), null);
  einzeln('sitzung.gestartet mit Kunde als Anzeigename: Form falsch', sg({ kunde: 'Beispiel GmbH' }), 'form_falsch');
  // sitzung.abgelehnt: gueltig, Zusatzfeld, fehlendes Feld
  einzeln('sitzung.abgelehnt mit Code der Ablehnung: gueltig', sa(), null);
  einzeln('sitzung.abgelehnt mit Zusatzfeld argumente: Form falsch', { ...sa(), argumente: { route: 'cloud-fremd' } }, 'form_falsch');
  einzeln('sitzung.abgelehnt ohne Feld grund: Form falsch', ohne(sa(), 'grund'), 'form_falsch');
  einzeln('sitzung.abgelehnt mit Grund null: Form falsch', sa({ grund: null }), 'form_falsch');
  einzeln('sitzung.abgelehnt mit stelle-Code und vier Werten null: gueltig', sa({ grund: 'stelle.sitzung_vergeben', harness: null, kunde: null, route: null, sitzung: null }), null);
  einzeln('sitzung.abgelehnt mit ergebnis gestartet: Form falsch', sa({ ergebnis: 'gestartet' }), 'form_falsch');
  einzeln('sitzung.abgelehnt mit Zusatzfeld aufrufer: Form falsch', { ...sa(), aufrufer: 'agent' }, 'form_falsch');
  // vorgang.abgelehnt: gueltig, Zusatzfeld, fehlendes Feld
  einzeln('vorgang.abgelehnt mit Anfragekennung: gueltig', va(), null);
  einzeln('vorgang.abgelehnt mit Zusatzfeld argumente: Form falsch', { ...va(), argumente: { id: 7 } }, 'form_falsch');
  einzeln('vorgang.abgelehnt ohne Feld aufrufer: Form falsch', ohne(va(), 'aufrufer'), 'form_falsch');
  einzeln('vorgang.abgelehnt mit Zusatzfeld vorschau: Form falsch', { ...va(), vorschau: 'Inhalt' }, 'form_falsch');
  einzeln('vorgang.abgelehnt mit Anfragekennung null: gueltig', va({ anfrage: null }), null);
  einzeln('vorgang.abgelehnt mit unbekanntem Aufrufer: gueltig', va({ aufrufer: 'unbekannt' }), null);
  einzeln('vorgang.abgelehnt mit Aufrufer als Name: Form falsch', va({ aufrufer: 'anna' }), 'form_falsch');
  einzeln('vorgang.abgelehnt mit Vorgang sitzung.starten: Form falsch', va({ vorgang: 'sitzung.starten' }), 'form_falsch');
  einzeln('vorgang.abgelehnt mit Vorgang ablauf.pruefen: gueltig', va({ vorgang: 'ablauf.pruefen', anfrage: null }), null);
  einzeln('vorgang.abgelehnt mit Vorgang person.pseudonym: gueltig', va({ vorgang: 'person.pseudonym', aufrufer: 'kern', anfrage: null, grund: 'stelle.person_fehler' }), null);
  einzeln('vorgang.abgelehnt mit Vorgang worker.anfordern: gueltig', va({ vorgang: 'worker.anfordern', aufrufer: 'kern', anfrage: null, grund: 'stelle.worker_hoechstzahl' }), null);
  einzeln('vorgang.abgelehnt mit Vorgang worker.starten: Form falsch', va({ vorgang: 'worker.starten', aufrufer: 'kern', anfrage: null }), 'form_falsch');
  einzeln('vorgang.abgelehnt mit Grund null: Form falsch', va({ grund: null }), 'form_falsch');
  // entwurf.abgenommen (Abschnitt 6.12): gueltig, Zusatzfeld, fehlendes Feld, Formen der Werte, Nachbarform
  const INH = 'e'.repeat(64);
  const ea = (ueber = {}) => ({ aktionsname: 'entwurf.abgenommen', ergebnis: 'abgenommen', handelnd: PSE, inhalt: INH, ...ueber });
  einzeln('entwurf.abgenommen: gueltig', ea(), null);
  einzeln('entwurf.abgenommen mit achtem Feld sitzung: Form falsch', { ...ea(), sitzung: 's-1' }, 'form_falsch');
  einzeln('entwurf.abgenommen mit Zusatzfeld pfad: Form falsch', { ...ea(), pfad: '/srv/beispiel/ergebnis.md' }, 'form_falsch');
  einzeln('entwurf.abgenommen ohne Feld inhalt: Form falsch', ohne(ea(), 'inhalt'), 'form_falsch');
  einzeln('entwurf.abgenommen ohne Feld handelnd: Form falsch', ohne(ea(), 'handelnd'), 'form_falsch');
  einzeln('entwurf.abgenommen mit handelnd null: Form falsch', ea({ handelnd: null }), 'form_falsch');
  einzeln('entwurf.abgenommen mit handelnd als Name: Form falsch', ea({ handelnd: 'anna' }), 'form_falsch');
  einzeln('entwurf.abgenommen mit inhalt in Grossbuchstaben: Form falsch', ea({ inhalt: 'E'.repeat(64) }), 'form_falsch');
  einzeln('entwurf.abgenommen mit inhalt aus 63 Ziffern: Form falsch', ea({ inhalt: 'e'.repeat(63) }), 'form_falsch');
  einzeln('entwurf.abgenommen mit ergebnis abgelehnt: Form falsch', ea({ ergebnis: 'abgelehnt' }), 'form_falsch');
  einzeln('entwurf.abgenommen mit ergebnis als Zahl: Form falsch', ea({ ergebnis: 1 }), 'form_falsch');
  einzeln('Nachbarform entwurf.abgenommene ausserhalb des Registers: Form falsch', ea({ aktionsname: 'entwurf.abgenommene' }), 'form_falsch');
  einzeln('vorgang.abgelehnt mit Vorgang entwurf.abnehmen: gueltig', va({ vorgang: 'entwurf.abnehmen', aufrufer: 'agent', anfrage: null, grund: 'stelle.aufrufer_nicht_erlaubt' }), null);
  einzeln('vorgang.abgelehnt mit Vorgang entwurf.abnahme: Form falsch', va({ vorgang: 'entwurf.abnahme', aufrufer: 'agent', anfrage: null, grund: 'stelle.aufrufer_nicht_erlaubt' }), 'form_falsch');
  // eine Kette aus allen vier Arten
  const z1 = zeileAllgemein(sg(), T0, NULL64);
  const z2 = zeileAllgemein(va(), T0 + 1000, sha(z1));
  const z3 = zeileAllgemein(sch(), T0 + 2000, sha(z2));
  const z4 = zeileAllgemein(sa(), T0 + 3000, sha(z3));
  sFall('Kette aus allen vier Zeilenarten der Stelle: gruen', [datei(SD, [z1, z2, z3, z4])], gruen([z1, z2, z3, z4]));
  // Fassung
  const ohneF = (() => { const o = JSON.parse(zeileAllgemein(sg(), T0, NULL64)); delete o.fassung; return jcs(o); })();
  sFall('sitzung.gestartet ohne fassung in einer stelle-Datei: fassung fehlt', [datei(SD, [ohneF])], rot(1, 'fassung_fehlt'));
  pFall('sitzung.gestartet ohne fassung in einer gateway-Datei (1g): Form falsch', [datei('gateway-2026-11.jsonl', [ohneF])], ['pruefe', '@gateway-2026-11.jsonl'], br('gateway-2026-11.jsonl', 1, 'form_falsch', 0), stellePruefe);
  const schZ = jcs({ ...sch(), fassung: 2, vorher: NULL64, zeit: zeitText(T0) });
  sFall('schreibaufruf mit fassung 3: Form falsch', [datei(SD, [jcs({ ...JSON.parse(schZ), fassung: 3 })])], rot(1, 'form_falsch'));
  // allgemeines Anhaengen: dieselbe Form, Quelle stelle
  const zl = (objekt, absicht) => ({ art: 'zeile', quelle: 'stelle', zeit_ms: NOV, objekt, absicht });
  mFall('allgemeines Anhaengen: mcp.schreibaufruf nur in der geschlossenen Form', {}, [zl({ ...sch(), vorschau: 'Inhalt der Notiz' }, 'feld_ungueltig:zeile'), zl(ohne(sch(), 'digest'), 'feld_ungueltig:zeile'), zl(sch(), 'ok')], ['stelle']);
  stelleAnhaengen.push(monateFaelle.pop());
  mFall('allgemeines Anhaengen: die drei Zeilenarten der Sitzung und des Vorgangs', {}, [zl({ ...va(), argumente: { id: 7 } }, 'feld_ungueltig:zeile'), zl(sg({ grund: 'start.route_unbekannt' }), 'feld_ungueltig:zeile'), zl(sg(), 'ok'), zl(sa(), 'ok'), zl(va(), 'ok')], ['stelle']);
  stelleAnhaengen.push(monateFaelle.pop());
  mFall('allgemeines Anhaengen: entwurf.abgenommen nur in der geschlossenen Form', {}, [zl({ ...ea(), sitzung: 's-1' }, 'feld_ungueltig:zeile'), zl(ohne(ea(), 'handelnd'), 'feld_ungueltig:zeile'), zl(ea({ aktionsname: 'entwurf.abgenommene' }), 'feld_ungueltig:zeile'), zl(ea(), 'ok'), zl(va({ vorgang: 'entwurf.abnehmen', anfrage: null }), 'ok')], ['stelle']);
  stelleAnhaengen.push(monateFaelle.pop());
}

// --- Fälle: regel.geaendert und regel.abgelehnt (Abschnitt 6.6) ---

const regelZeile = [];
const regelPruefe = [];
const regelAnhaengen = [];
{
  const RD = monat('stelle', T0);
  const PSH = `ps_${'0'.repeat(29)}b01`;
  const PSZ = `ps_${'0'.repeat(29)}e01`;
  const PSN = `ps_${'0'.repeat(29)}c01`;
  const ge = (ueber = {}) => ({ aktionsname: 'regel.geaendert', alt: sha('regel-alt'), antrag: null, code: null, ebene: 'firma', ergebnis: 'geaendert', handelnd: PSH, neu: sha('regel-neu'), pflicht: 'mcp.notizen.freigabe', ziel: null, zweiter: null, ...ueber });
  const ab = (ueber = {}) => ({ aktionsname: 'regel.abgelehnt', alt: sha('regel-alt'), antrag: null, code: 'ebenen.lockerung', ebene: 'gruppe', ergebnis: 'abgelehnt', handelnd: PSH, neu: sha('regel-eingereicht'), pflicht: null, ziel: 'g-beispiel', zweiter: null, ...ueber });
  const ohne = (objekt, feld) => { const o = { ...objekt }; delete o[feld]; return o; };
  const roh = (objekt, ms = T0, vorher = NULL64) => jcs({ ...objekt, fassung: 2, vorher, zeit: zeitText(ms) });
  const P = ['pruefe', `@${RD}`];
  const rF = (fall, dateien, absicht, aufruf = P) => pFall(fall, dateien, aufruf, absicht, regelPruefe);
  // Eine Zeile: das allgemeine Anhaengen in einen leeren Ordner der Quelle stelle; dieselbe Zeile am Schreiber vorbei
  // in der Kette: gruen genau dann, wenn der Schreiber sie annimmt, sonst form_falsch.
  const zF = (fall, objekt, gut) => {
    const ordner = {};
    let erg;
    try {
      const hash = zeileIn(ordner, 'stelle', T0, objekt);
      erg = { zeile: zeilenVon(ordner[RD])[0], sha256: hash };
    } catch (x) {
      if (!(x instanceof Fehler)) throw x;
      erg = { fehler: x.message };
    }
    if ((erg.fehler ?? 'ok') !== (gut ? 'ok' : 'feld_ungueltig:zeile')) throw new Error(`regel ${fall}: ${erg.fehler ?? 'ok'}`);
    regelZeile.push({ fall, objekt, zeit_ms: T0, erwartet: erg });
    const z = roh(objekt);
    rF(`${fall} (pruefe)`, [datei(RD, [z])], gut ? { ...ok(1), letzte: sha(z) } : br(RD, 1, 'form_falsch', 0));
  };
  // gueltig
  zF('geaendert: die Stelle aendert eine Pflicht der Firma', ge(), true);
  zF('geaendert: eine ganze Datei der Firma, ohne alte Datei', ge({ alt: null, pflicht: null }), true);
  zF('geaendert: Datei einer Gruppe', ge({ ebene: 'gruppe', pflicht: null, ziel: 'g-beispiel' }), true);
  zF('geaendert: Datei eines Nutzers, Ziel als Pseudonym', ge({ ebene: 'nutzer', pflicht: null, ziel: PSN }), true);
  zF('geaendert: mit Antrag und zweiter Person', ge({ antrag: 'an-1795179540000-1', zweiter: PSZ }), true);
  zF('abgelehnt: Lockerung einer Gruppe', ab(), true);
  zF('abgelehnt: die Datei nennt keine Ebene', ab({ ebene: null, ziel: null }), true);
  zF('abgelehnt: die Datei ist kein JSON-Objekt, neu null', ab({ code: 'ebenen.json_ungueltig', ebene: null, neu: null, ziel: null }), true);
  zF('abgelehnt: Gruppe ohne gueltiges Ziel', ab({ ziel: null }), true);
  zF('abgelehnt: Nutzer ohne gueltiges Ziel', ab({ ebene: 'nutzer', ziel: null }), true);
  zF('abgelehnt: Ebene firma', ab({ ebene: 'firma', ziel: null, code: 'ebenen.befugnis' }), true);
  zF('abgelehnt: Versuch ohne Pseudonym, handelnd unbekannt (A135)', ab({ ebene: 'firma', ziel: null, code: 'ebenen.nicht_befugt', handelnd: 'unbekannt' }), true);
  zF('geaendert mit handelnd unbekannt', ge({ handelnd: 'unbekannt' }), false);
  zF('abgelehnt mit handelnd unbekannt und Antrag', ab({ handelnd: 'unbekannt', antrag: 'an-1795179540000-1', zweiter: PSZ }), false);
  // Form
  zF('Zusatzfeld wert (A104)', ge({ wert: true }), false);
  zF('Zusatzfeld pfad', ab({ pfad: '/srv/beispiel/regeln/gruppe.json' }), false);
  for (const f of ['alt', 'antrag', 'code', 'ebene', 'handelnd', 'neu', 'pflicht', 'ziel', 'zweiter']) zF(`Feld ${f} fehlt`, ohne(ge(), f), false);
  zF('alt in Grossbuchstaben', ge({ alt: 'A'.repeat(64) }), false);
  zF('neu mit 63 Zeichen', ge({ neu: 'b'.repeat(63) }), false);
  zF('handelnd als Kontoname', ge({ handelnd: 'anna' }), false);
  zF('handelnd null', ge({ handelnd: null }), false);
  zF('pflicht als Pfad', ge({ pflicht: '/srv/beispiel/pflicht' }), false);
  zF('code mit Leerzeichen', ab({ code: 'ebenen lockerung' }), false);
  zF('Ebene unbekannt', ge({ ebene: 'person' }), false);
  zF('Ziel einer Gruppe als Anzeigename', ab({ ziel: 'Gruppe Entwicklung' }), false);
  zF('Ziel eines Nutzers als Kontoname (A12)', ge({ ebene: 'nutzer', pflicht: null, ziel: 'anna' }), false);
  zF('Antrag mit Praefix mf', ge({ antrag: 'mf-1795179540000-1', zweiter: PSZ }), false);
  zF('Antrag mit Zaehler 0', ge({ antrag: 'an-1795179540000-0', zweiter: PSZ }), false);
  // Kopplung
  zF('ergebnis ok', ge({ ergebnis: 'ok' }), false);
  zF('geaendert mit ergebnis abgelehnt', ge({ ergebnis: 'abgelehnt' }), false);
  zF('abgelehnt mit ergebnis geaendert', ab({ ergebnis: 'geaendert' }), false);
  zF('geaendert mit code', ge({ code: 'ebenen.lockerung' }), false);
  zF('abgelehnt ohne code', ab({ code: null }), false);
  zF('geaendert mit neu null', ge({ neu: null }), false);
  zF('geaendert ohne Ebene', ge({ ebene: null }), false);
  zF('abgelehnt ohne Ebene mit Ziel', ab({ ebene: null }), false);
  zF('firma mit Ziel', ge({ ziel: 'g-beispiel' }), false);
  zF('geaendert: Gruppe ohne Ziel', ge({ ebene: 'gruppe', pflicht: null }), false);
  zF('geaendert: Nutzer ohne Ziel', ge({ ebene: 'nutzer', pflicht: null }), false);
  zF('Antrag ohne zweite Person', ge({ antrag: 'an-1795179540000-1' }), false);
  zF('zweite Person ohne Antrag', ge({ zweiter: PSZ }), false);
  zF('zweite Person ist die handelnde', ge({ antrag: 'an-1795179540000-1', zweiter: PSH }), false);
  // Ketten
  {
    const z1 = roh(ge());
    const z2 = roh(ab(), T0 + 1000, sha(z1));
    const z3 = roh(ge({ alt: sha('regel-neu'), neu: sha('regel-neu-2') }), T0 + 2000, sha(z2));
    rF('Kette aus geaendert, abgelehnt, geaendert: gruen', [datei(RD, [z1, z2, z3])], { ...ok(3), letzte: sha(z3) });
    rF('neu in Zeile 2 von Hand geaendert: rot in Zeile 3', [datei(RD, [z1, z2.replace(sha('regel-eingereicht'), sha('regel-x')), z3])], br(RD, 3, 'kette_gebrochen', 2));
    const z2b = roh(ab({ code: null }), T0 + 1000, sha(z1));
    rF('Zeile 2 ohne code der Ablehnung: rot in Zeile 2', [datei(RD, [z1, z2b])], br(RD, 2, 'form_falsch', 1));
    const ohneF = (() => { const o = JSON.parse(z1); delete o.fassung; return jcs(o); })();
    rF('ohne fassung in einer stelle-Datei: fassung fehlt', [datei(RD, [ohneF])], br(RD, 1, 'fassung_fehlt', 0));
    rF('ohne fassung in einer gateway-Datei (1g): Form falsch', [datei('gateway-2026-11.jsonl', [ohneF])], br('gateway-2026-11.jsonl', 1, 'form_falsch', 0), ['pruefe', '@gateway-2026-11.jsonl']);
    rF('fassung 3: Form falsch', [datei(RD, [jcs({ ...JSON.parse(z1), fassung: 3 })])], br(RD, 1, 'form_falsch', 0));
    // pruefe-quelle ueber den Ordner
    const qF = (fall, dateien, absicht) => {
      const erg = befehlQuelle(['pruefe-quelle', '@@', 'stelle'], dateien, 'ordner');
      const ist = JSON.parse(erg.stdout);
      if (erg.exit !== absicht.exit || JSON.stringify(ist.bruch) !== JSON.stringify(absicht.bruch)) throw new Error(`regel ${fall}: ${erg.stdout}`);
      regelPruefe.push({ fall, dateien, aufruf: ['pruefe-quelle', '@@', 'stelle'], erwartet: erg });
    };
    qF('pruefe-quelle: drei Regelzeilen, gruen', [datei(RD, [z1, z2, z3])], { exit: 0, bruch: null });
    qF('pruefe-quelle: Zeile 2 ohne code der Ablehnung, Form falsch', [datei(RD, [z1, z2b])], { exit: 1, bruch: { datei: RD, grund: 'form_falsch', zeile: 2 } });
  }
  // allgemeines Anhaengen: dieselbe Form, Quelle stelle
  const zl = (objekt, absicht) => ({ art: 'zeile', quelle: 'stelle', zeit_ms: NOV, objekt, absicht });
  mFall('allgemeines Anhaengen: regel.geaendert und regel.abgelehnt nur in der geschlossenen Form', {}, [
    zl(ge({ wert: true }), 'feld_ungueltig:zeile'), zl(ab({ code: null }), 'feld_ungueltig:zeile'), zl(ge({ neu: null }), 'feld_ungueltig:zeile'),
    zl(ge({ ebene: 'nutzer', pflicht: null, ziel: 'anna' }), 'feld_ungueltig:zeile'), zl(ge(), 'ok'), zl(ab(), 'ok'),
  ], ['stelle']);
  regelAnhaengen.push(monateFaelle.pop());
  {
    const k1 = roh(ge(), NOV, NULL64);
    const k2 = roh(ab({ ziel: 'Gruppe Entwicklung' }), NOV + 10, sha(k1));
    const k2gut = roh(ab(), NOV + 10, sha(k1));
    mFall('mehrere Zeilen mit einer Regelzeile: gepruefte Form', {}, [
      { art: 'zeilen', quelle: 'stelle', erwartet_vorher: NULL64, zeilen: [k1, k2], absicht: 'zeile_ungueltig:form_falsch' },
      { art: 'zeilen', quelle: 'stelle', erwartet_vorher: NULL64, zeilen: [k1, k2gut], absicht: 'ok' },
    ], ['stelle']);
    regelAnhaengen.push(monateFaelle.pop());
  }
}

// --- Fälle: die drei Zeilen des Freigabe-Ankers (Abschnitt 6.11) ---

const ankerZeile = [];
const ankerPruefe = [];
const ankerAnhaengen = [];
{
  const H = (t) => sha(`anker ${t}`);
  const PSM = `ps_${'0'.repeat(29)}a11`;
  const QU = 'c'.repeat(40);
  const be = (ueber = {}) => ({ aktion: 'ausrollen', aktionsname: 'kern.bestaetigt', begruendung_sha256: H('begruendung'), ergebnis: 'bestaetigt', handelnd: 'orchestrator', kennung: 'as-1799999000000-1', kern_fassung: 42, paket_sha256: H('paket 42'), person: null, quelle: QU, ...ueber });
  const au = (ueber = {}) => ({ aktion: 'zurueck', aktionsname: 'kern.ausgerollt', alt_paket_sha256: H('paket 42'), ergebnis: 'ausgerollt', kennung: 'as-1799999000000-2', kern_fassung: 40, paket_sha256: H('paket 40'), ...ueber });
  const ab = (ueber = {}) => ({ aktionsname: 'kern.abgelehnt', code: 'anker.rueckschritt', ergebnis: 'abgelehnt', kennung: null, stelle: 'dienst', vorgang: 'kern.bestaetigen', ...ueber });
  const ohne = (objekt, feld) => { const o = { ...objekt }; delete o[feld]; return o; };
  const roh = (objekt, ms = T0, vorher = NULL64) => jcs({ ...objekt, fassung: 2, vorher, zeit: zeitText(ms) });
  const aF = (fall, dateien, absicht, name) => pFall(fall, dateien, ['pruefe', `@${name}`], absicht, ankerPruefe);
  // Eine Zeile: das allgemeine Anhaengen in einen leeren Ordner der Quelle; dieselbe Zeile am Schreiber vorbei in der
  // Kette: gruen genau dann, wenn der Schreiber sie annimmt, sonst form_falsch.
  const zF = (fall, objekt, gut, quelle = 'anker') => {
    const AD = monat(quelle, T0);
    const ordner = {};
    let erg;
    try {
      const hash = zeileIn(ordner, quelle, T0, objekt);
      erg = { zeile: zeilenVon(ordner[AD])[0], sha256: hash };
    } catch (x) {
      if (!(x instanceof Fehler)) throw x;
      erg = { fehler: x.message };
    }
    if ((erg.fehler ?? 'ok') !== (gut ? 'ok' : 'feld_ungueltig:zeile')) throw new Error(`anker ${fall}: ${erg.fehler ?? 'ok'}`);
    ankerZeile.push({ fall, quelle, objekt, zeit_ms: T0, erwartet: erg });
    const z = roh(objekt);
    aF(`${fall} (pruefe)`, [datei(AD, [z])], gut ? { ...ok(1), letzte: sha(z) } : br(AD, 1, 'form_falsch', 0), AD);
  };
  // gueltig
  zF('bestaetigt: der Orchestrator bestaetigt', be(), true);
  zF('bestaetigt: ein Mensch bestaetigt, person als Pseudonym', be({ handelnd: 'mensch', person: PSM }), true);
  zF('bestaetigt: der Rueckweg', be({ aktion: 'zurueck', kern_fassung: 40, paket_sha256: H('paket 40') }), true);
  zF('bestaetigt: quelle als Commit aus 64 hex', be({ quelle: 'c'.repeat(64) }), true);
  zF('bestaetigt: kern_fassung 1, kennung mit je 20 Ziffern', be({ kern_fassung: 1, kennung: `as-${'9'.repeat(20)}-${'9'.repeat(20)}` }), true);
  zF('bestaetigt in der Quelle ausrollen: der Pruefer koppelt die Art nicht an die Quelle', be(), true, 'ausrollen');
  zF('ausgerollt: der Rueckweg', au(), true, 'ausrollen');
  zF('ausgerollt: ein Ausrollen', au({ aktion: 'ausrollen', alt_paket_sha256: H('paket 41'), kern_fassung: 42, paket_sha256: H('paket 42') }), true, 'ausrollen');
  zF('abgelehnt: der Dienst ohne kennung', ab(), true);
  zF('abgelehnt: der Dienst bricht ab, mit kennung', ab({ code: 'anker.schein_unbekannt', kennung: 'as-1799999000000-1', vorgang: 'kern.abbrechen' }), true);
  zF('abgelehnt: der Dienst lehnt den Rueckweg ab', ab({ code: 'anker.nachweis_fehlt', vorgang: 'kern.zurueck' }), true);
  zF('abgelehnt: der Ausroller lehnt einen Lauf ab', ab({ code: 'anker.schein_form', stelle: 'ausroller', vorgang: 'ausrollen' }), true, 'ausrollen');
  zF('abgelehnt: code mit 40 Zeichen nach dem Punkt', ab({ code: `anker.${'a'.repeat(40)}` }), true);
  // Form: Zusatzfeld und jedes fehlende Feld je Art
  zF('bestaetigt mit Zusatzfeld begruendung (A104)', { ...be(), begruendung: 'Fehler behoben' }, false);
  zF('ausgerollt mit Zusatzfeld pfad', { ...au(), pfad: '/srv/beispiel/kern.deb' }, false, 'ausrollen');
  zF('abgelehnt mit Zusatzfeld konto', { ...ab(), konto: 'beispielname' }, false);
  for (const f of ['aktion', 'begruendung_sha256', 'handelnd', 'kennung', 'kern_fassung', 'paket_sha256', 'person', 'quelle']) zF(`bestaetigt ohne Feld ${f}`, ohne(be(), f), false);
  for (const f of ['aktion', 'alt_paket_sha256', 'kennung', 'kern_fassung', 'paket_sha256']) zF(`ausgerollt ohne Feld ${f}`, ohne(au(), f), false, 'ausrollen');
  for (const f of ['code', 'kennung', 'stelle', 'vorgang']) zF(`abgelehnt ohne Feld ${f}`, ohne(ab(), f), false);
  // Werte
  zF('bestaetigt mit ergebnis ausgerollt', be({ ergebnis: 'ausgerollt' }), false);
  zF('ausgerollt mit ergebnis bestaetigt', au({ ergebnis: 'bestaetigt' }), false, 'ausrollen');
  zF('abgelehnt mit ergebnis bestaetigt', ab({ ergebnis: 'bestaetigt' }), false);
  zF('bestaetigt mit aktion loeschen', be({ aktion: 'loeschen' }), false);
  zF('ausgerollt mit aktion null', au({ aktion: null }), false, 'ausrollen');
  zF('bestaetigt mit kern_fassung 0', be({ kern_fassung: 0 }), false);
  zF('bestaetigt mit kern_fassung -1', be({ kern_fassung: -1 }), false);
  zF('bestaetigt mit kern_fassung als Text', be({ kern_fassung: '42' }), false);
  zF('ausgerollt mit kern_fassung 1.5', au({ kern_fassung: 1.5 }), false, 'ausrollen');
  zF('bestaetigt mit paket_sha256 in Grossbuchstaben', be({ paket_sha256: 'A'.repeat(64) }), false);
  zF('bestaetigt mit begruendung_sha256 aus 63 Zeichen', be({ begruendung_sha256: 'b'.repeat(63) }), false);
  zF('bestaetigt mit begruendung_sha256 null', be({ begruendung_sha256: null }), false);
  zF('ausgerollt mit alt_paket_sha256 null', au({ alt_paket_sha256: null }), false, 'ausrollen');
  zF('bestaetigt mit quelle aus 39 hex', be({ quelle: 'c'.repeat(39) }), false);
  zF('bestaetigt mit quelle aus 50 hex', be({ quelle: 'c'.repeat(50) }), false);
  zF('bestaetigt mit quelle in Grossbuchstaben', be({ quelle: 'C'.repeat(40) }), false);
  zF('bestaetigt mit kennung null', be({ kennung: null }), false);
  zF('ausgerollt mit kennung null', au({ kennung: null }), false, 'ausrollen');
  zF('bestaetigt mit kennung ohne Praefix', be({ kennung: '1799999000000-1' }), false);
  zF('bestaetigt mit kennung aus 21 Ziffern', be({ kennung: `as-${'1'.repeat(21)}-1` }), false);
  zF('abgelehnt mit kennung als Zahl', ab({ kennung: 1 }), false);
  zF('abgelehnt mit kennung ohne zweite Zahl', ab({ kennung: 'as-1799999000000-' }), false);
  // Kopplung von handelnd und person
  zF('bestaetigt: Orchestrator mit Pseudonym', be({ person: PSM }), false);
  zF('bestaetigt: Mensch ohne Pseudonym', be({ handelnd: 'mensch' }), false);
  zF('bestaetigt: Mensch mit Kontoname', be({ handelnd: 'mensch', person: 'beispielname' }), false);
  zF('bestaetigt: Mensch mit Pseudonym in Grossbuchstaben', be({ handelnd: 'mensch', person: PSM.toUpperCase() }), false);
  zF('bestaetigt: handelnd agent', be({ handelnd: 'agent' }), false);
  // code, stelle, vorgang
  zF('abgelehnt mit code einer anderen Stelle', ab({ code: 'stelle.aufrufer_nicht_erlaubt' }), false);
  zF('abgelehnt mit code in Grossbuchstaben', ab({ code: 'anker.Rueckschritt' }), false);
  zF('abgelehnt mit code aus 41 Zeichen nach dem Punkt', ab({ code: `anker.${'a'.repeat(41)}` }), false);
  zF('abgelehnt mit code null', ab({ code: null }), false);
  zF('abgelehnt mit stelle kern', ab({ stelle: 'kern' }), false);
  zF('abgelehnt mit vorgang kern.stand', ab({ vorgang: 'kern.stand' }), false);
  zF('Nachbarform kern.bestaetigte ausserhalb des Registers', be({ aktionsname: 'kern.bestaetigte' }), false);
  // Fassung und Kette
  const AD = monat('anker', T0);
  const ohneF = (() => { const o = JSON.parse(roh(be())); delete o.fassung; return jcs(o); })();
  aF('bestaetigt ohne fassung: fassung fehlt', [datei(AD, [ohneF])], br(AD, 1, 'fassung_fehlt', 0), AD);
  aF('bestaetigt mit fassung 3: Form falsch', [datei(AD, [jcs({ ...JSON.parse(roh(be())), fassung: 3 })])], br(AD, 1, 'form_falsch', 0), AD);
  const k1 = roh(ab(), T0);
  const k2 = roh(be(), T0 + 1000, sha(k1));
  const k3 = roh(au(), T0 + 2000, sha(k2));
  aF('Kette aus allen drei Arten: gruen', [datei(AD, [k1, k2, k3])], { ...ok(3), letzte: sha(k3) }, AD);
  aF('Kette mit geaendertem paket_sha256 in Zeile 2: rot in Zeile 3', [datei(AD, [k1, k2.replace(H('paket 42'), H('paket 43')), k3])], br(AD, 3, 'kette_gebrochen', 2), AD);
  // Anhaengen in beide Quellen, mit Monatswechsel und Anker
  const zl = (quelle, zeit_ms, objekt, absicht) => ({ art: 'zeile', quelle, zeit_ms, objekt, absicht });
  const DEZ8 = Date.UTC(2026, 11, 8, 10, 0, 0, 0);
  mFall('Anhaengen: der Dienst schreibt in die Quelle anker, ueber einen Monatswechsel', {}, [zl('anker', T0, be(), 'ok'), zl('anker', T0 + 1000, { ...be(), begruendung: 'Text' }, 'feld_ungueltig:zeile'), zl('anker', DEZ8, ab(), 'ok')], ['anker']);
  ankerAnhaengen.push(monateFaelle.pop());
  mFall('Anhaengen: der Ausroller schreibt in die Quelle ausrollen', {}, [zl('ausrollen', T0, au(), 'ok'), zl('ausrollen', T0 + 1000, au({ kennung: null }), 'feld_ungueltig:zeile'), zl('ausrollen', T0 + 2000, ab({ stelle: 'ausroller', vorgang: 'ausrollen' }), 'ok')], ['ausrollen']);
  ankerAnhaengen.push(monateFaelle.pop());
  mFall('Anhaengen: eine unbekannte Quelle bleibt feld_ungueltig:quelle', {}, [zl('ankerdienst', T0, be(), 'feld_ungueltig:quelle')], ['anker']);
  ankerAnhaengen.push(monateFaelle.pop());
}

// --- Fälle: letzte Zeile einer Art (Abschnitt 5.7) ---

const letzteFaelle = [];
function letzteZeile(dateien, ordnerName, quelle, filter, vorher) {
  if (!QUELLEN.includes(quelle)) return { fehler: 'feld_ungueltig:quelle' };
  if (!HEX.test(vorher)) return { fehler: 'feld_ungueltig:vorher' };
  const r = pruefeQuelle(dateien, ordnerName, quelle, { vorher });
  if (!r.ok) return { fehler: `kette_bruch:${r.bruch.grund}`, datei: r.bruch.datei, zeile: r.bruch.zeile };
  const muster = monatMuster(quelle);
  const monate = (dateien ?? []).filter((d) => !d.fehlt && muster.test(d.name)).sort((a, b) => (a.name < b.name ? -1 : 1));
  let gefunden = null;
  for (const d of monate) {
    for (const roh of zeilenVon(bytesVon(d).toString('utf8'))) {
      const w = JSON.parse(roh);
      if (Object.entries(filter).every(([k, v]) => has(w, k) && JSON.stringify(w[k]) === JSON.stringify(v))) gefunden = { zeile: w, sha256: sha(roh) };
    }
  }
  return gefunden ?? { keine: true };
}
{
  const regel = (ebene, n) => ({ aktionsname: 'regel.geaendert', alt: null, antrag: null, code: null, ebene, ergebnis: 'geaendert',
    handelnd: `ps_${'0'.repeat(29)}b01`, neu: sha(`regel${n}`), pflicht: null, ziel: ebene === 'nutzer' ? `ps_${'0'.repeat(29)}c01` : null, zweiter: null });
  const gesp = (n, ms) => ({ ...E1, zeit_ms: ms, anzahl: n });
  const OKT = Date.UTC(2026, 9, 20);
  // Zeilen einer Kette aus Objekten (allgemein) und Gesperrt-Ereignissen: [ms, objekt | { gesperrt: e }]
  const kette = (eintraege, vorher = NULL64) => {
    const zeilen = [];
    let v = vorher;
    for (const [ms, o] of eintraege) {
      const z = o.gesperrt ? zeileGesperrt(o.gesperrt, v) : zeileAllgemein(o, ms, v);
      zeilen.push(z);
      v = sha(z);
    }
    return { zeilen, letzte: v };
  };
  const okt = [[OKT, regel('firma', 1)], [OKT + 1000, regel('nutzer', 2)], [OKT + 2000, { gesperrt: gesp(7, OKT + 2000) }]];
  const nov = [[NOV, regel('firma', 3)], [NOV + 1000, { gesperrt: gesp(8, NOV + 1000) }], [NOV + 2000, regel('nutzer', 4)]];
  const dez = [[DEZ, { gesperrt: gesp(9, DEZ) }], [DEZ + 1000, { gesperrt: { ...gesp(10, DEZ + 1000), kunde: null } }]];
  const kOkt = kette(okt);
  const kNov = kette(nov, kOkt.letzte);
  const kDez = kette(dez, kNov.letzte);
  const aOkt = jcs(ankerWerte(OKTD, 'brain', text(kOkt.zeilen)));
  const aNov = jcs(ankerWerte(NOVD, 'brain', text(kNov.zeilen)));
  const alle = () => [datei(OKTD, kOkt.zeilen), datei(NOVD, kNov.zeilen), datei(DEZD, kDez.zeilen), datei(A, [aOkt, aNov])];
  const lFall = (fall, dateien, filter, absicht, opt = {}) => {
    const quelle = opt.quelle ?? 'brain';
    const vorher = opt.vorher ?? NULL64;
    const ordner = opt.ordner ?? '@@';
    const erg = letzteZeile(ordner === '@@' ? dateien : null, ordner.replace(/^@/, ''), quelle, filter, vorher);
    const ist = erg.keine ? 'keine' : erg.fehler ?? 'zeile';
    if (ist !== absicht) throw new Error(`letzte-zeile ${fall}: ${ist}, Absicht ${absicht}`);
    letzteFaelle.push({ fall, dateien, ordner, quelle, vorher, filter, erwartet: erg });
  };
  const sucheRegel = { aktionsname: 'regel.geaendert', ebene: 'firma' };
  lFall('letzte regel.geaendert der Ebene firma: im November, ueber den Dezember zurueck', alle(), sucheRegel, 'zeile');
  const e1 = letzteZeile(alle(), 'o', 'brain', sucheRegel, NULL64);
  if (JSON.stringify(e1.zeile.neu) !== JSON.stringify(sha('regel3'))) throw new Error('falsche Regelzeile');
  lFall('letzte regel.geaendert der Ebene nutzer: die letzte Zeile des Novembers', alle(), { aktionsname: 'regel.geaendert', ebene: 'nutzer' }, 'zeile');
  lFall('Treffer nur im Oktober, ueber zwei Monate zurueck', alle(), { aktionsname: 'regel.geaendert', ebene: 'firma', neu: sha('regel1') }, 'zeile');
  lFall('kein Treffer: Ebene abteilung', alle(), { aktionsname: 'regel.geaendert', ebene: 'abteilung' }, 'keine');
  lFall('kein Treffer: das Feld kommt in keiner Zeile vor', alle(), { gibt_es_nicht: 'x' }, 'keine');
  lFall('Filter mit Zahl: die letzte gesperrt-Zeile mit anzahl 8', alle(), { aktionsname: 'ausgabe.gesperrt', anzahl: 8 }, 'zeile');
  lFall('Filter mit null: die letzte Zeile mit kunde null', alle(), { kunde: null }, 'zeile');
  lFall('Filter mit zwei Bedingungen, eine weicht ab: faellt auf die fruehere Zeile zurueck', alle(), { aktionsname: 'ausgabe.gesperrt', kunde: 'k-beispiel' }, 'zeile');
  lFall('leerer Filter: die letzte Zeile der Kette', alle(), {}, 'zeile');
  lFall('leerer Ordner: keine', [], sucheRegel, 'keine');
  lFall('nur die Ankerdatei, keine Monatsdatei: der Anker nennt eine fehlende Datei', [datei(A, [aOkt])], sucheRegel, 'kette_bruch:anker_ohne_datei');
  // Bruch: nichts wird geliefert, auch wenn eine Zeile passt.
  lFall('Kette gebrochen im Oktober (Zeile 2 geaendert): Fehler', [datei(OKTD, [kOkt.zeilen[0], kOkt.zeilen[1].replace(sha('regel2'), sha('regelX')), kOkt.zeilen[2]]), datei(NOVD, kNov.zeilen), datei(DEZD, kDez.zeilen), datei(A, [aOkt, aNov])], sucheRegel, 'kette_bruch:kette_gebrochen');
  lFall('Anker passt nicht (Oktober neu verkettet): Fehler', (() => {
    const o2 = kette([[OKT, regel('firma', 99)], okt[1], okt[2]]);
    const n2 = kette(nov, o2.letzte);
    const d2 = kette(dez, n2.letzte);
    return [datei(OKTD, o2.zeilen), datei(NOVD, n2.zeilen), datei(DEZD, d2.zeilen), datei(A, [aOkt, aNov])];
  })(), sucheRegel, 'kette_bruch:anker_falsch');
  lFall('Bruch nach dem Treffer (letzte Zeile des Dezembers kaputt): Fehler, nicht der Treffer', [datei(OKTD, kOkt.zeilen), datei(NOVD, kNov.zeilen), datei(DEZD, [kDez.zeilen[0], 'kaputt']), datei(A, [aOkt, aNov])], sucheRegel, 'kette_bruch:zeile_unlesbar');
  lFall('geschlossener Monat ohne Anker: Fehler', [datei(OKTD, kOkt.zeilen), datei(NOVD, kNov.zeilen), datei(DEZD, kDez.zeilen), datei(A, [aOkt])], sucheRegel, 'kette_bruch:anker_fehlt');
  lFall('letzte Zeile ohne LF: Fehler', [datei(NOVD, kNov.zeilen, '')], sucheRegel, 'kette_bruch:letzte_zeile_unvollstaendig', { vorher: kOkt.letzte });
  lFall('Ordner fehlt: Fehler mit dem Namen des Ordners', [], sucheRegel, 'kette_bruch:datei_nicht_lesbar', { ordner: '@weg' });
  // vorher
  lFall('Ordner beginnt mitten in der Kette: mit --vorher gueltig', [datei(NOVD, kNov.zeilen), datei(DEZD, kDez.zeilen), datei(A, [aNov])], sucheRegel, 'zeile', { vorher: kOkt.letzte });
  lFall('Ordner beginnt mitten in der Kette: ohne vorher ein Bruch', [datei(NOVD, kNov.zeilen), datei(DEZD, kDez.zeilen), datei(A, [aNov])], sucheRegel, 'kette_bruch:kette_gebrochen');
  lFall('Quelle falsch', alle(), sucheRegel, 'feld_ungueltig:quelle', { quelle: 'audit' });
  lFall('vorher falsch', alle(), sucheRegel, 'feld_ungueltig:vorher', { vorher: 'abc' });
  lFall('Quelle vor vorher', alle(), sucheRegel, 'feld_ungueltig:quelle', { quelle: 'audit', vorher: 'abc' });
  lFall('andere Quelle im selben Ordner: stelle hat keine Zeile', alle(), sucheRegel, 'keine', { quelle: 'stelle' });
  // altes Gateway (Fassung 1g)
  {
    const gateway = k1.slice(0, 4).map((v) => v.zeile);
    lFall('Gateway (Fassung 1g): die letzte Zeile sitzung.abgemeldet', [datei('gateway-2026-10.jsonl', gateway.slice(0, 2)), datei('gateway-2026-11.jsonl', gateway.slice(2)), datei('gateway.anker.jsonl', [ketteVek.find((v) => v.art === 'anker').anker])], { aktionsname: 'sitzung.abgemeldet' }, 'zeile', { quelle: 'gateway' });
  }
}

if (abweichungen.length) throw new Error(abweichungen.join('\n'));

// --- Fälle: braind.zugriff (Abschnitt 6.15, Nachtrag 16.12.2026), in pruefe.json und monate.json angehaengt ---
{
  const PSZ = `ps_${'0123456789abcdef'.repeat(2)}`;
  const zg = (ueber = {}) => ({ aktionsname: 'braind.zugriff', anzahl: 3, ergebnis: 'geliefert', gesperrt: 1, handelnd: PSZ, status: 200, weg: 'suche', ...ueber });
  const ab = (status, ueber = {}) => zg({ anzahl: 0, ergebnis: 'abgelehnt', gesperrt: 0, status, ...ueber });
  const ohne = (objekt, feld) => { const o = { ...objekt }; delete o[feld]; return o; };
  const einzeln = (fall, objekt, grund) => {
    const z = jcs({ ...objekt, fassung: 2, vorher: NULL64, zeit: zeitText(T0) });
    pFall(fall, [datei(BRAIN, [z])], ['pruefe', `@${BRAIN}`], grund === null ? { ...ok(1), letzte: sha(z) } : br(BRAIN, 1, grund, 0));
  };
  // gueltig
  einzeln('braind.zugriff: gueltig', zg(), null);
  einzeln('braind.zugriff ohne Sitzung (handelnd null) auf unbekanntem Weg: gueltig', ab(404, { handelnd: null, weg: 'unbekannt' }), null);
  einzeln('braind.zugriff abgelehnt 404 mit gesperrten Einheiten: gueltig', ab(404, { gesperrt: 2, weg: 'notiz.lesen' }), null);
  einzeln('braind.zugriff geliefert 201 beim Hochladen: gueltig', zg({ anzahl: 1, gesperrt: 0, status: 201, weg: 'hochladen' }), null);
  einzeln('braind.zugriff geliefert 299 ohne Einheiten: gueltig', zg({ anzahl: 0, gesperrt: 0, status: 299, weg: 'ich' }), null);
  einzeln('braind.zugriff abgelehnt mit Status 599: gueltig', ab(599, { weg: 'chat' }), null);
  einzeln('braind.zugriff abgelehnt mit Status 100: gueltig', ab(100), null);
  einzeln('braind.zugriff mit beiden Zaehlern an der Grenze 4294967295: gueltig', zg({ anzahl: ZG_MAX, gesperrt: ZG_MAX }), null);
  // Zusatzfelder und fehlende Felder
  for (const extra of ['raum', 'pfad', 'titel', 'kunde', 'kennung', 'anfrage']) {
    einzeln(`braind.zugriff mit Zusatzfeld ${extra}: Form falsch`, { ...zg(), [extra]: 'beispiel' }, 'form_falsch');
  }
  for (const feld of ['anzahl', 'ergebnis', 'gesperrt', 'handelnd', 'status', 'weg']) {
    einzeln(`braind.zugriff ohne Feld ${feld}: Form falsch`, ohne(zg(), feld), 'form_falsch');
  }
  // Kopplung von status und ergebnis, anzahl bei abgelehnt
  einzeln('braind.zugriff geliefert mit Status 404: Form falsch', zg({ status: 404 }), 'form_falsch');
  einzeln('braind.zugriff geliefert mit Status 300: Form falsch', zg({ status: 300 }), 'form_falsch');
  einzeln('braind.zugriff geliefert mit Status 199: Form falsch', zg({ status: 199 }), 'form_falsch');
  einzeln('braind.zugriff abgelehnt mit Status 200: Form falsch', ab(200), 'form_falsch');
  einzeln('braind.zugriff abgelehnt mit ausgegebenen Einheiten: Form falsch', ab(404, { anzahl: 1 }), 'form_falsch');
  // Werte
  einzeln('braind.zugriff mit Status 99: Form falsch', ab(99), 'form_falsch');
  einzeln('braind.zugriff mit Status 600: Form falsch', ab(600), 'form_falsch');
  einzeln('braind.zugriff mit Status als Text: Form falsch', zg({ status: '200' }), 'form_falsch');
  einzeln('braind.zugriff mit anzahl ueber der Grenze: Form falsch', zg({ anzahl: ZG_MAX + 1 }), 'form_falsch');
  einzeln('braind.zugriff mit gesperrt negativ: Form falsch', zg({ gesperrt: -1 }), 'form_falsch');
  einzeln('braind.zugriff mit gesperrt gebrochen: Form falsch', zg({ gesperrt: 1.5 }), 'form_falsch');
  einzeln('braind.zugriff mit ergebnis ok: Form falsch', zg({ ergebnis: 'ok' }), 'form_falsch');
  einzeln('braind.zugriff mit handelnd als Name: Form falsch', zg({ handelnd: 'anna' }), 'form_falsch');
  einzeln('braind.zugriff mit handelnd in Grossbuchstaben: Form falsch', zg({ handelnd: PSZ.toUpperCase() }), 'form_falsch');
  einzeln('braind.zugriff mit weg als Pfad: Form falsch', zg({ weg: '/notiz/raum-a/x.md' }), 'form_falsch');
  einzeln('braind.zugriff mit weg ausserhalb der Liste (gesund): Form falsch', zg({ weg: 'gesund' }), 'form_falsch');
  einzeln('braind.zugriff mit weg als Raum in Schluesselform: Form falsch', zg({ weg: 'raum-beispiel' }), 'form_falsch');
  einzeln('Nachbarform braind.zugriffe ausserhalb des Registers: Form falsch', zg({ aktionsname: 'braind.zugriffe' }), 'form_falsch');
  // Fassung und Kette
  const zz = jcs({ ...zg(), fassung: 2, vorher: NULL64, zeit: zeitText(T0) });
  const ohneF = (() => { const o = JSON.parse(zz); delete o.fassung; return jcs(o); })();
  pFall('braind.zugriff ohne fassung in einer brain-Datei: fassung fehlt', [datei(BRAIN, [ohneF])], ['pruefe', `@${BRAIN}`], br(BRAIN, 1, 'fassung_fehlt', 0));
  pFall('braind.zugriff ohne fassung in einer gateway-Datei (1g): Form falsch', [datei(GATE, [ohneF])], ['pruefe', `@${GATE}`], br(GATE, 1, 'form_falsch', 0));
  pFall('braind.zugriff mit fassung 3: Form falsch', [datei(BRAIN, [jcs({ ...JSON.parse(zz), fassung: 3 })])], ['pruefe', `@${BRAIN}`], br(BRAIN, 1, 'form_falsch', 0));
  const k1 = zeileGesperrt(E1, NULL64);
  const k2 = zeileAllgemein(zg(), T0 + 1000, sha(k1));
  const k3 = zeileAllgemein(ab(404, { weg: 'notiz.lesen' }), T0 + 2000, sha(k2));
  pFall('Kette aus ausgabe.gesperrt und zwei Zeilen braind.zugriff: gruen', [datei(BRAIN, [k1, k2, k3])], ['pruefe', `@${BRAIN}`], { ...ok(3), letzte: sha(k3) });
  pFall('braind.zugriff in Zeile 2 von Hand auf anzahl 0 gesetzt: rot in Zeile 3', [datei(BRAIN, [k1, k2.replace('"anzahl":3', '"anzahl":0'), k3])], ['pruefe', `@${BRAIN}`], br(BRAIN, 3, 'kette_gebrochen', 2));
  // allgemeines Anhaengen in die Quelle brain
  const zl = (objekt, absicht) => ({ art: 'zeile', quelle: 'brain', zeit_ms: NOV, objekt, absicht });
  mFall('allgemeines Anhaengen: braind.zugriff nur in der geschlossenen Form', {}, [
    zl({ ...zg(), raum: 'raum-beispiel' }, 'feld_ungueltig:zeile'),
    zl(ohne(zg(), 'handelnd'), 'feld_ungueltig:zeile'),
    zl(zg({ status: 404 }), 'feld_ungueltig:zeile'),
    zl(ab(404, { anzahl: 2 }), 'feld_ungueltig:zeile'),
    zl(zg({ weg: 'gesund' }), 'feld_ungueltig:zeile'),
    zl(zg(), 'ok'),
    zl(ab(401, { handelnd: null }), 'ok'),
  ]);
}

// --- Fälle: uebergang (Abschnitt 6.17), in pruefe.json angehaengt. Die Quelle ist offen; die Faelle nehmen brain nur als Behaelter. ---
{
  const ub = (ueber = {}) => ({ aktionsname: 'uebergang', befunde: 0, bericht_sha256: sha('bericht-a'), einheiten: 3, ergebnis: 'fertig', klassen_sha256: sha('klassen-a'),
    lauf: 1, regeln_sha256: sha('regeln-a'), schritt: 'apply', stand_sha256: sha('stand-a'), ...ueber });
  const ohne = (objekt, feld) => { const o = { ...objekt }; delete o[feld]; return o; };
  const einzeln = (fall, objekt, grund) => {
    const z = jcs({ ...objekt, fassung: 2, vorher: NULL64, zeit: zeitText(T0) });
    pFall(fall, [datei(BRAIN, [z])], ['pruefe', `@${BRAIN}`], grund === null ? { ...ok(1), letzte: sha(z) } : br(BRAIN, 1, grund, 0));
  };
  einzeln('uebergang apply mit drei Hashes: gueltig', ub(), null);
  einzeln('uebergang rollback ohne Klassenhashes: gueltig', ub({ schritt: 'rollback', ergebnis: 'zurueckgerollt', klassen_sha256: null, regeln_sha256: null, stand_sha256: null }), null);
  einzeln('uebergang rollback mit ergebnis fertig: Form falsch', ub({ schritt: 'rollback', ergebnis: 'fertig' }), 'form_falsch');
  einzeln('uebergang apply mit ergebnis zurueckgerollt: Form falsch', ub({ ergebnis: 'zurueckgerollt' }), 'form_falsch');
  einzeln('uebergang mit ergebnis ok: Form falsch', ub({ ergebnis: 'ok' }), 'form_falsch');
  einzeln('uebergang mit beiden Zaehlern an der Grenze und lauf 4294967295: gueltig', ub({ einheiten: ZG_MAX, befunde: ZG_MAX, lauf: ZG_MAX }), null);
  einzeln('uebergang mit Befunden und Klassenhash null bei apply: gueltig', ub({ befunde: 2, klassen_sha256: null }), null);
  for (const feld of ['aktionsname', 'befunde', 'bericht_sha256', 'einheiten', 'ergebnis', 'klassen_sha256', 'lauf', 'regeln_sha256', 'schritt', 'stand_sha256']) {
    einzeln(`uebergang ohne Feld ${feld}: Form falsch`, ohne(ub(), feld), 'form_falsch');
  }
  for (const extra of ['pfad', 'titel', 'ordner', 'notiz']) {
    einzeln(`uebergang mit Zusatzfeld ${extra}: Form falsch`, { ...ub(), [extra]: 'beispiel' }, 'form_falsch');
  }
  einzeln('uebergang mit schritt anwenden: Form falsch', ub({ schritt: 'anwenden' }), 'form_falsch');
  einzeln('uebergang mit schritt null: Form falsch', ub({ schritt: null }), 'form_falsch');
  einzeln('uebergang mit lauf 0: Form falsch', ub({ lauf: 0 }), 'form_falsch');
  einzeln('uebergang mit lauf 4294967296: Form falsch', ub({ lauf: ZG_MAX + 1 }), 'form_falsch');
  einzeln('uebergang mit lauf gebrochen: Form falsch', ub({ lauf: 1.5 }), 'form_falsch');
  einzeln('uebergang mit lauf als Text: Form falsch', ub({ lauf: '1' }), 'form_falsch');
  einzeln('uebergang mit einheiten negativ: Form falsch', ub({ einheiten: -1 }), 'form_falsch');
  einzeln('uebergang mit einheiten als Text: Form falsch', ub({ einheiten: '3' }), 'form_falsch');
  einzeln('uebergang mit befunde gebrochen: Form falsch', ub({ befunde: 1.5 }), 'form_falsch');
  einzeln('uebergang mit bericht_sha256 null: Form falsch', ub({ bericht_sha256: null }), 'form_falsch');
  einzeln('uebergang mit bericht_sha256 in Grossbuchstaben: Form falsch', ub({ bericht_sha256: sha('bericht-a').toUpperCase() }), 'form_falsch');
  einzeln('uebergang mit klassen_sha256 kurz: Form falsch', ub({ klassen_sha256: 'abc' }), 'form_falsch');
  einzeln('Nachbarform uebergang.apply ausserhalb des Registers: Form falsch', ub({ aktionsname: 'uebergang.apply' }), 'form_falsch');
  pFall('uebergang mit fassung 3: Form falsch', [datei(BRAIN, [jcs({ ...ub(), fassung: 3, vorher: NULL64, zeit: zeitText(T0) })])],
    ['pruefe', `@${BRAIN}`], br(BRAIN, 1, 'form_falsch', 0));
  const k1 = zeileAllgemein(ub(), T0, NULL64);
  const k2 = zeileAllgemein(ub({ einheiten: 4, ergebnis: 'zurueckgerollt', schritt: 'rollback' }), T0 + 1000, sha(k1));
  const k3 = zeileAllgemein(ub({ einheiten: 5 }), T0 + 2000, sha(k2));
  pFall('uebergang apply, rollback und apply in einer Kette: gruen', [datei(BRAIN, [k1, k2, k3])], ['pruefe', `@${BRAIN}`], { ...ok(3), letzte: sha(k3) });
  pFall('uebergang in Zeile 2 von Hand auf einheiten 5 gesetzt: rot in Zeile 3', [datei(BRAIN, [k1, k2.replace('"einheiten":4', '"einheiten":5'), k3])],
    ['pruefe', `@${BRAIN}`], br(BRAIN, 3, 'kette_gebrochen', 2));
}

// --- Fälle: vorgang.abgelehnt mit den Arten der Fassung 2 (Abschnitt 6.8, Nachtrag 16.12.2026), in pruefe.json angehaengt ---
{
  const SD = 'stelle-2026-11.jsonl';
  const va = (ueber = {}) => ({ aktionsname: 'vorgang.abgelehnt', anfrage: null, aufrufer: 'brain_mensch', ergebnis: 'abgelehnt', grund: 'stelle.pseudonym_grenze', vorgang: 'person.pseudonym', ...ueber });
  const zeilen = (objekte) => {
    let vorher = NULL64;
    return objekte.map((o, i) => {
      const z = jcs({ ...o, fassung: 2, vorher, zeit: zeitText(T0 + i) });
      vorher = sha(z);
      return z;
    });
  };
  const einzeln = (fall, objekt, grund) => {
    const [z] = zeilen([objekt]);
    pFall(fall, [datei(SD, [z])], ['pruefe', `@${SD}`], grund === null ? { ...ok(1), letzte: sha(z) } : br(SD, 1, grund, 0));
  };
  // gueltig: jede Art der Fassung 2
  einzeln('vorgang.abgelehnt von brain_mensch an der Grenze der Pseudonyme: gueltig', va(), null);
  einzeln('vorgang.abgelehnt von brain_mensch mit ungueltiger Eingabe: gueltig', va({ grund: 'stelle.eingabe_ungueltig' }), null);
  einzeln('vorgang.abgelehnt von brain bei person.pseudonym: gueltig', va({ aufrufer: 'brain', grund: 'stelle.aufrufer_nicht_erlaubt' }), null);
  einzeln('vorgang.abgelehnt von hersteller bei person.pseudonym: gueltig', va({ aufrufer: 'hersteller', grund: 'stelle.aufrufer_nicht_erlaubt' }), null);
  einzeln('vorgang.abgelehnt von brain_mensch mit Anfragekennung: gueltig', va({ anfrage: 'mf-1795179540000-1', vorgang: 'mcp.stand', grund: 'stelle.aufrufer_nicht_erlaubt' }), null);
  // Nachbarnamen der Arten bleiben falsch
  for (const art of ['brain-mensch', 'Brain_mensch', 'brainmensch', 'braind', 'hersteller.zugang', 'bm-anna']) {
    einzeln(`vorgang.abgelehnt mit Aufrufer ${art}: Form falsch`, va({ aufrufer: art }), 'form_falsch');
  }
  einzeln('vorgang.abgelehnt von brain_mensch mit Zusatzfeld kennung: Form falsch', { ...va(), kennung: 'anna' }, 'form_falsch');
  // Kette aus Zeilen dreier Arten, dann dieselbe Kette mit geaendertem Aufrufer in Zeile 2
  const k = zeilen([va({ aufrufer: 'kern', grund: 'stelle.eingabe_ungueltig' }), va(), va({ aufrufer: 'hersteller', grund: 'stelle.aufrufer_nicht_erlaubt' })]);
  pFall('Kette aus Ablehnungen von kern, brain_mensch und hersteller: gruen', [datei(SD, k)], ['pruefe', `@${SD}`], { ...ok(3), letzte: sha(k[2]) });
  pFall('Aufrufer in Zeile 2 von Hand von brain_mensch auf kern gesetzt: rot in Zeile 3', [datei(SD, [k[0], k[1].replace('"aufrufer":"brain_mensch"', '"aufrufer":"kern"'), k[2]])], ['pruefe', `@${SD}`], br(SD, 3, 'kette_gebrochen', 2));
}

// --- Fälle: vorgang.abgelehnt der Einsicht (Abschnitt 6.8, Nachtrag 18.12.2026), in pruefe.json angehaengt ---
{
  const SD = 'stelle-2026-11.jsonl';
  const va = (ueber = {}) => ({ aktionsname: 'vorgang.abgelehnt', anfrage: null, aufrufer: 'konsole', ergebnis: 'abgelehnt', grund: 'stelle.rolle_fehlt', vorgang: 'einsicht.anfragen', ...ueber });
  const zeilen = (objekte) => {
    let vorher = NULL64;
    return objekte.map((o, i) => {
      const z = jcs({ ...o, fassung: 2, vorher, zeit: zeitText(T0 + i) });
      vorher = sha(z);
      return z;
    });
  };
  const einzeln = (fall, objekt, grund) => {
    const [z] = zeilen([objekt]);
    pFall(fall, [datei(SD, [z])], ['pruefe', `@${SD}`], grund === null ? { ...ok(1), letzte: sha(z) } : br(SD, 1, grund, 0));
  };
  const AN = 'an-1795179540000-1';
  // gueltig: die Art konsole, jeder Vorgang der Einsicht, die Antragskennung
  einzeln('vorgang.abgelehnt von konsole bei einsicht.anfragen: gueltig', va(), null);
  einzeln('vorgang.abgelehnt von konsole bei antrag.ergebnis mit Antragskennung: gueltig', va({ anfrage: AN, vorgang: 'antrag.ergebnis', grund: 'stelle.antrag_nicht_bestaetigt' }), null);
  einzeln('vorgang.abgelehnt von brain_mensch bei antrag.bestaetigen mit Antragskennung: gueltig', va({ anfrage: AN, aufrufer: 'brain_mensch', vorgang: 'antrag.bestaetigen', grund: 'stelle.nicht_antragsteller' }), null);
  einzeln('vorgang.abgelehnt von brain_mensch bei antrag.offene: gueltig', va({ aufrufer: 'brain_mensch', vorgang: 'antrag.offene', grund: 'stelle.rolle_fehlt' }), null);
  einzeln('vorgang.abgelehnt von konsole bei mcp.stand mit Anfragekennung: gueltig', va({ anfrage: 'mf-1795179540000-1', vorgang: 'mcp.stand', grund: 'stelle.aufrufer_nicht_erlaubt' }), null);
  // Nachbarformen bleiben falsch
  for (const art of ['Konsole', 'konsole.', 'stelle-konsole']) {
    einzeln(`vorgang.abgelehnt mit Aufrufer ${art}: Form falsch`, va({ aufrufer: art }), 'form_falsch');
  }
  for (const vorgang of ['einsicht.export', 'antrag.anfragen', 'protokoll.einsicht']) {
    einzeln(`vorgang.abgelehnt mit Vorgang ${vorgang}: Form falsch`, va({ vorgang }), 'form_falsch');
  }
  for (const anfrage of ['an-1795179540000-0', 'an-x-1', 'an-1795179540000', 'aq-1795179540000-1']) {
    einzeln(`vorgang.abgelehnt mit anfrage ${anfrage}: Form falsch`, va({ anfrage, vorgang: 'antrag.ergebnis' }), 'form_falsch');
  }
  // Kette aus Ablehnungen der Einsicht, dann dieselbe Kette mit geaendertem Vorgang in Zeile 2
  const k = zeilen([va(), va({ anfrage: AN, vorgang: 'antrag.ergebnis', grund: 'stelle.antrag_nicht_bestaetigt' }), va({ aufrufer: 'brain_mensch', vorgang: 'antrag.offene' })]);
  pFall('Kette aus Ablehnungen der Einsicht von konsole und brain_mensch: gruen', [datei(SD, k)], ['pruefe', `@${SD}`], { ...ok(3), letzte: sha(k[2]) });
  pFall('Vorgang in Zeile 2 von Hand von antrag.ergebnis auf antrag.offene gesetzt: rot in Zeile 3', [datei(SD, [k[0], k[1].replace('"vorgang":"antrag.ergebnis"', '"vorgang":"antrag.offene"'), k[2]])], ['pruefe', `@${SD}`], br(SD, 3, 'kette_gebrochen', 2));
}

// --- Fälle: Herstellerzugang und Pflicht (Abschnitte 6.8 und 6.18, Nachtrag 21.12.2026), in pruefe.json angehaengt ---
{
  const SD = 'stelle-2026-11.jsonl';
  const zeilen = (objekte) => {
    let vorher = NULL64;
    return objekte.map((o, i) => {
      const z = jcs({ ...o, fassung: 2, vorher, zeit: zeitText(T0 + i) });
      vorher = sha(z);
      return z;
    });
  };
  const einzeln = (fall, objekt, grund) => {
    const [z] = zeilen([objekt]);
    pFall(fall, [datei(SD, [z])], ['pruefe', `@${SD}`], grund === null ? { ...ok(1), letzte: sha(z) } : br(SD, 1, grund, 0));
  };
  const HZ = 'hz-1795179540000-1';
  const AN = 'an-1795179540000-1';
  const PA = 'ps_00000000000000000000000000000b01';
  const PB = 'ps_00000000000000000000000000000b02';
  const ohne = (o, k) => { const c = { ...o }; delete c[k]; return c; };
  const va = (ueber = {}) => ({ aktionsname: 'vorgang.abgelehnt', anfrage: null, aufrufer: 'mensch', ergebnis: 'abgelehnt', grund: 'stelle.hersteller_aus', vorgang: 'hersteller.gewaehren', ...ueber });
  const zg = (ueber = {}) => ({ aktionsname: 'hersteller.zugang', bis: '2026-11-20T14:00:00.000Z', ergebnis: 'gewaehrt', fall: 'befristet', person: PA, zugang: HZ, ...ueber });
  const zr = (ueber = {}) => ({ aktionsname: 'hersteller.zugriff', ergebnis: 'erlaubt', zugang: HZ, ...ueber });
  const pa = (ueber = {}) => ({ aktionsname: 'pflicht.aenderung', antrag: AN, ergebnis: 'antrag', person: PA, pflicht: 'vier_augen', wert: false, zweiter: null, ...ueber });
  // vorgang.abgelehnt: die vier Vorgaenge und die Zugangskennung
  einzeln('vorgang.abgelehnt von mensch bei hersteller.gewaehren: gueltig', va(), null);
  einzeln('vorgang.abgelehnt von mensch bei pflicht.aendern: gueltig', va({ vorgang: 'pflicht.aendern', grund: 'stelle.pflicht_unbekannt' }), null);
  einzeln('vorgang.abgelehnt von mensch bei hersteller.beenden mit Zugangskennung: gueltig', va({ anfrage: HZ, vorgang: 'hersteller.beenden', grund: 'stelle.zugang_beendet' }), null);
  einzeln('vorgang.abgelehnt von hersteller bei hersteller.zugriff mit Zugangskennung: gueltig', va({ anfrage: HZ, aufrufer: 'hersteller', vorgang: 'hersteller.zugriff', grund: 'stelle.zugang_abgelaufen' }), null);
  for (const anfrage of ['hz-1795179540000-0', 'hz-x-1', 'hz-1795179540000', 'hy-1795179540000-1']) {
    einzeln(`vorgang.abgelehnt mit anfrage ${anfrage}: Form falsch`, va({ anfrage, aufrufer: 'hersteller', vorgang: 'hersteller.zugriff' }), 'form_falsch');
  }
  for (const vorgang of ['hersteller.zugang', 'pflicht.aenderung', 'hersteller.entziehen']) {
    einzeln(`vorgang.abgelehnt mit Vorgang ${vorgang}: Form falsch`, va({ vorgang }), 'form_falsch');
  }
  // je Art: gueltig, mit Zusatzfeld, mit fehlendem Feld, in der freien Form von vor dem Bau
  for (const [art, o, feld] of [['hersteller.zugang', zg(), 'bis'], ['hersteller.zugriff', zr(), 'zugang'], ['pflicht.aenderung', pa(), 'zweiter']]) {
    einzeln(`${art}: gueltig`, o, null);
    einzeln(`${art} mit Zusatzfeld vorschau: Form falsch`, { ...o, vorschau: 'x' }, 'form_falsch');
    einzeln(`${art} ohne ${feld}: Form falsch`, ohne(o, feld), 'form_falsch');
    einzeln(`${art} in freier Form: Form falsch`, { aktionsname: art, ergebnis: 'ok' }, 'form_falsch');
  }
  // Kopplungen
  einzeln('hersteller.zugang beendet: gueltig', zg({ ergebnis: 'beendet' }), null);
  einzeln('hersteller.zugang dauerhaft: gueltig', zg({ bis: null, fall: 'dauerhaft' }), null);
  einzeln('hersteller.zugang abgelaufen ohne Person: gueltig', zg({ ergebnis: 'abgelaufen', person: null }), null);
  einzeln('hersteller.zugang abgelaufen mit Person: Form falsch', zg({ ergebnis: 'abgelaufen' }), 'form_falsch');
  einzeln('hersteller.zugang gewaehrt ohne Person: Form falsch', zg({ person: null }), 'form_falsch');
  einzeln('hersteller.zugang dauerhaft und abgelaufen: Form falsch', zg({ bis: null, fall: 'dauerhaft', ergebnis: 'abgelaufen', person: null }), 'form_falsch');
  einzeln('hersteller.zugang befristet ohne Ende: Form falsch', zg({ bis: null }), 'form_falsch');
  einzeln('hersteller.zugriff abgelehnt: Form falsch', zr({ ergebnis: 'abgelehnt' }), 'form_falsch');
  einzeln('pflicht.aenderung abgelaufen: gueltig', pa({ ergebnis: 'abgelaufen' }), null);
  einzeln('pflicht.aenderung mit zweiter Person: gueltig', pa({ zweiter: PB }), null);
  einzeln('pflicht.aenderung mit der ersten Person als zweiter: Form falsch', pa({ zweiter: PA }), 'form_falsch');
  einzeln('pflicht.aenderung ohne Antrag: Form falsch', pa({ antrag: null }), 'form_falsch');
  einzeln('pflicht.aenderung mit Wert als Text: Form falsch', pa({ wert: 'false' }), 'form_falsch');
  // Kette aus allen vier Arten, dann dieselbe Kette mit geaendertem Zugang in Zeile 2
  const k = zeilen([zg(), zr(), pa(), va({ anfrage: HZ, aufrufer: 'hersteller', vorgang: 'hersteller.zugriff', grund: 'stelle.zugang_beendet' })]);
  pFall('Kette aus Herstellerzugang, Zugriff, Pflichtantrag und Ablehnung: gruen', [datei(SD, k)], ['pruefe', `@${SD}`], { ...ok(4), letzte: sha(k[3]) });
  pFall('Zugang in Zeile 2 von Hand geaendert: rot in Zeile 3', [datei(SD, [k[0], k[1].replace(HZ, 'hz-1795179540000-2'), k[2], k[3]])], ['pruefe', `@${SD}`], br(SD, 3, 'kette_gebrochen', 2));
}

// --- Fälle: sitzung.gefaltet (Abschnitt 6.19, Nachtrag 21.12.2026), in pruefe.json angehaengt. Die Quelle ist sitzung; die Faelle nehmen brain nur als Behaelter. ---
{
  const fa = (ueber = {}) => ({ aktionsname: 'sitzung.gefaltet', alt: 's-1', eingang: 2, ergebnis: 'gefaltet', grund: 'wecken', neu: 's-3', platz: 0, ...ueber });
  const ohne = (objekt, feld) => { const o = { ...objekt }; delete o[feld]; return o; };
  const einzeln = (fall, objekt, grund) => {
    const z = jcs({ ...objekt, fassung: 2, vorher: NULL64, zeit: zeitText(T0) });
    pFall(fall, [datei(BRAIN, [z])], ['pruefe', `@${BRAIN}`], grund === null ? { ...ok(1), letzte: sha(z) } : br(BRAIN, 1, grund, 0));
  };
  for (const grund of ['wecken', 'nachricht', 'fortsetzen', 'unbekannt']) {
    einzeln(`sitzung.gefaltet mit Grund ${grund}: gueltig`, fa({ grund }), null);
  }
  einzeln('sitzung.gefaltet mit platz 4294967295 und eingang 999: gueltig', fa({ platz: ZG_MAX, eingang: 999 }), null);
  einzeln('sitzung.gefaltet mit platz 0 und eingang 0: gueltig', fa({ platz: 0, eingang: 0 }), null);
  for (const feld of ['alt', 'eingang', 'ergebnis', 'grund', 'neu', 'platz', 'aktionsname']) {
    einzeln(`sitzung.gefaltet ohne Feld ${feld}: Form falsch`, ohne(fa(), feld), 'form_falsch');
  }
  pFall('sitzung.gefaltet ohne fassung: Form falsch', [datei(BRAIN, [jcs({ ...fa(), vorher: NULL64, zeit: zeitText(T0) })])], ['pruefe', `@${BRAIN}`], br(BRAIN, 1, 'fassung_fehlt', 0));
  for (const extra of ['nachricht', 'text', 'pfad', 'name', 'vorschau']) {
    einzeln(`sitzung.gefaltet mit Zusatzfeld ${extra}: Form falsch`, { ...fa(), [extra]: 'beispiel' }, 'form_falsch');
  }
  einzeln('sitzung.gefaltet mit alt gleich neu: Form falsch', fa({ neu: 's-1' }), 'form_falsch');
  for (const [name, wert] of [['mit Grossbuchstaben', 'S-1'], ['leer', ''], ['als Pfad', '/srv/beispiel'], ['als Zahl', 1], ['null', null]]) {
    einzeln(`sitzung.gefaltet mit alt ${name}: Form falsch`, fa({ alt: wert }), 'form_falsch');
    einzeln(`sitzung.gefaltet mit neu ${name}: Form falsch`, fa({ neu: wert }), 'form_falsch');
  }
  for (const [name, wert] of [['direkt', 'direkt'], ['null', null], ['mit Grossbuchstaben', 'Wecken'], ['leer', '']]) {
    einzeln(`sitzung.gefaltet mit grund ${name}: Form falsch`, fa({ grund: wert }), 'form_falsch');
  }
  for (const [name, wert] of [['negativ', -1], ['gebrochen', 1.5], ['als Text', '1'], ['4294967296', ZG_MAX + 1]]) {
    einzeln(`sitzung.gefaltet mit platz ${name}: Form falsch`, fa({ platz: wert }), 'form_falsch');
  }
  for (const [name, wert] of [['1000', 1000], ['negativ', -1], ['gebrochen', 1.5], ['als Text', '2']]) {
    einzeln(`sitzung.gefaltet mit eingang ${name}: Form falsch`, fa({ eingang: wert }), 'form_falsch');
  }
  einzeln('sitzung.gefaltet mit ergebnis ok: Form falsch', fa({ ergebnis: 'ok' }), 'form_falsch');
  einzeln('sitzung.gefaltet mit ergebnis und Leerzeichen: Form falsch', fa({ ergebnis: 'gefaltet ' }), 'form_falsch');
  einzeln('Nachbarform sitzung.falten ausserhalb des Registers: Form falsch', fa({ aktionsname: 'sitzung.falten' }), 'form_falsch');
  einzeln('Nachbarform sitzung.gefaltet.x ausserhalb des Registers: Form falsch', fa({ aktionsname: 'sitzung.gefaltet.x' }), 'form_falsch');
  for (const fassung of [1, 3]) {
    pFall(`sitzung.gefaltet mit fassung ${fassung}: Form falsch`, [datei(BRAIN, [jcs({ ...fa(), fassung, vorher: NULL64, zeit: zeitText(T0) })])],
      ['pruefe', `@${BRAIN}`], br(BRAIN, 1, 'form_falsch', 0));
  }
  const k1 = zeileAllgemein(fa(), T0, NULL64);
  const k2 = zeileAllgemein(fa({ alt: 's-4', neu: 's-5', grund: 'nachricht', platz: 1, eingang: 1 }), T0 + 1000, sha(k1));
  const k3 = zeileAllgemein(fa({ alt: 's-3', neu: 's-6', grund: 'fortsetzen', platz: 0, eingang: 0 }), T0 + 2000, sha(k2));
  pFall('sitzung.gefaltet: drei Faltungen in einer Kette: gruen', [datei(BRAIN, [k1, k2, k3])], ['pruefe', `@${BRAIN}`], { ...ok(3), letzte: sha(k3) });
  pFall('sitzung.gefaltet in Zeile 2 von Hand auf neu s-9 gesetzt: rot in Zeile 3', [datei(BRAIN, [k1, k2.replace('"neu":"s-5"', '"neu":"s-9"'), k3])],
    ['pruefe', `@${BRAIN}`], br(BRAIN, 3, 'kette_gebrochen', 2));
}

// --- schreiben ---

// Selbstprobe: was anhaengen schreibt, prueft gruen.
const drei = anhaengenFaelle.find((f) => f.fall.startsWith('drei Aufrufe'));
if (drei.ende !== `${L1}\n${L2}\n${L3}\n`) throw new Error('anhaengen ergibt nicht L1, L2, L3');
if (!pruefe([{ name: BRAIN, inhalt: drei.ende }]).ok) throw new Error('Selbstprobe: geschriebene Kette prueft nicht gruen');

const KOPF = 'Vertrag 5 (rust/spec/protokollzeile/README.md). Erzeugt von bau-faelle.mjs; nicht von Hand aendern.';
mkdirSync(AUS, { recursive: true });
const schreibe = (name, inhalt) => writeFileSync(join(AUS, name), `${JSON.stringify({ quelle: KOPF, ...inhalt }, null, 2)}\n`);
schreibe('kanonisch.json', { faelle: kanonischFaelle });
schreibe('zeile.json', { zeile: zeileFaelle, zeit_text: zeitFaelle, abschnitt: abschnittFaelle });
schreibe('anhaengen.json', { faelle: anhaengenFaelle, zwei_schreiber: zweiSchreiber });
schreibe('pruefe.json', { faelle: pruefeFaelle });
schreibe('monate.json', { faelle: monateFaelle, zwei_schreiber_monatsgrenze: zweiSchreiberGrenze });
schreibe('pruefe-quelle.json', { faelle: quelleFaelle });
schreibe('abgewiesen.json', { zeile: abgZeile, pruefe: abgPruefe, anhaengen: abgAnhaengen });
schreibe('probelauf.json', { zeile: probeZeile, pruefe: probePruefe, anhaengen: probeAnhaengen });
schreibe('rueckfall.json', { zeile: rueckZeile, pruefe: rueckPruefe, anhaengen: rueckAnhaengen });
schreibe('ordnermarke.json', { zeile: ordZeile, pruefe: ordPruefe, anhaengen: ordAnhaengen });
schreibe('personenzeilen.json', { pruefe: persPruefe, anhaengen: persAnhaengen });
// Nachtrag 17.12.2026: jeder Fallname der Zeilen der Stelle ist eindeutig, damit kein Name einen anderen Fall verdeckt.
{
  const namen = stellePruefe.map((f) => f.fall);
  const doppelt = namen.filter((n, i) => namen.indexOf(n) !== i);
  if (doppelt.length > 0) throw new Error(`stellezeilen: doppelter Fallname: ${doppelt.join(', ')}`);
}
schreibe('stellezeilen.json', { pruefe: stellePruefe, anhaengen: stelleAnhaengen });
schreibe('regel.json', { zeile: regelZeile, pruefe: regelPruefe, anhaengen: regelAnhaengen });
schreibe('letzte-zeile.json', { faelle: letzteFaelle });
schreibe('ankerzeilen.json', { zeile: ankerZeile, pruefe: ankerPruefe, anhaengen: ankerAnhaengen });
process.stdout.write(`kanonisch ${kanonischFaelle.length}, zeile ${zeileFaelle.length}, zeit_text ${zeitFaelle.length}, abschnitt ${abschnittFaelle.length}, anhaengen ${anhaengenFaelle.length}+1, pruefe ${pruefeFaelle.length}, monate ${monateFaelle.length}+1, pruefe-quelle ${quelleFaelle.length}, abgewiesen zeile ${abgZeile.length} pruefe ${abgPruefe.length} anhaengen ${abgAnhaengen.length}, probelauf zeile ${probeZeile.length} pruefe ${probePruefe.length} anhaengen ${probeAnhaengen.length}, rueckfall zeile ${rueckZeile.length} pruefe ${rueckPruefe.length} anhaengen ${rueckAnhaengen.length}, ordnermarke zeile ${ordZeile.length} pruefe ${ordPruefe.length} anhaengen ${ordAnhaengen.length}, personenzeilen pruefe ${persPruefe.length} anhaengen ${persAnhaengen.length}, stellezeilen pruefe ${stellePruefe.length} anhaengen ${stelleAnhaengen.length}, regel zeile ${regelZeile.length} pruefe ${regelPruefe.length} anhaengen ${regelAnhaengen.length}, letzte-zeile ${letzteFaelle.length}, ankerzeilen zeile ${ankerZeile.length} pruefe ${ankerPruefe.length} anhaengen ${ankerAnhaengen.length}\n`);
