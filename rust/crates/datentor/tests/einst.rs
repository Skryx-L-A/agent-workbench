//! The view of the gate on the settings file of contract 2 (`datentor::einst`). All data are invented.

use datentor::einst::vorgabe_aus;
use datentor::{Einheit, Grund, darf};
use einstellungen::lesen as lesen_einstellungen;

const EINST: &str = r#"{"fassung":2,"klassen":["oeffentlich","intern","kundendaten"],"vorgabestufe":"kundendaten",
"routen":[{"schluessel":"cloud-beispiel","art":"cloud","klasse":"kundendaten","netzziele":[]},
{"schluessel":"lokal-beispiel","art":"lokal","klasse":"kundendaten","ziel":"http://127.0.0.1:11434/v1","modell":"qwen3:8b","netzziele":[]}],
"kunden":[{"schluessel":"k-beispiel","erlaubt":["lokal-beispiel","cloud-beispiel"],"verboten":[]}],
"kundendaten_an_cloud":{"vorgabe":"nie","freigaben":[]}}"#;

// A cloud route and a local route both become routes of the gate, each with its kind. The customer does not raise the class
// (decision of the operator, 18.12.2026); a unit of a customer on a cloud route needs the release of the pair, and the settings
// give none (`kundendaten_an_cloud` `nie`), so D11 blocks the cloud route; the local route is free. Before: the customer raised
// the unit to the highest class and D16 blocked the cloud route.
#[test]
fn cloud_und_lokal_werden_routen_des_tors() {
    let einst = lesen_einstellungen(EINST.as_bytes()).expect("settings");
    let v = vorgabe_aus(&einst).expect("gate");
    let oef = Einheit {
        klasse: Some("oeffentlich"),
    };
    let lokal = darf(&v, &oef, Some("lokal-beispiel"), Some("k-beispiel"));
    let cloud = darf(&v, &oef, Some("cloud-beispiel"), Some("k-beispiel"));
    assert_eq!(cloud.grund, Grund::KundendatenAnCloud, "{cloud:?}");
    assert_eq!(lokal.grund, Grund::Frei, "{lokal:?}");
}
