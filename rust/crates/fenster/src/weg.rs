//! The narrow interface between the window and the service (OF14 point 2, gap L11).
//!
//! The window speaks the messages and events of the stream of the bridge (contract `dienst`): frames
//! `[art][payload]` come in (5 raster, 6 message, 7 rejection, 8 error), events of the view go out as JSON objects. The
//! local path of the service for viewers on the same computer (a Unix socket, a named pipe under Windows, DI-L11) is
//! [`crate::lokal::Lokal`]; for the tests and the pictures [`crate::attrappe::Attrappe`] stands behind the same interface.

use serde_json::Value;

use crate::bedienwege::Luecken;

/// One frame of the stream: its kind and its payload.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Rahmen {
    /// Kind (contract `dienst`, section 5).
    pub art: u8,
    /// Payload.
    pub nutz: Vec<u8>,
}

/// The path to the service.
pub trait Weg {
    /// Sends one event of the view, in order (SE1 point 11).
    fn senden(&mut self, ereignis: &Value);
    /// Takes the frames that arrived since the last call.
    fn abholen(&mut self) -> Vec<Rahmen>;
    /// Whether the stream is open; `false` after its end.
    fn offen(&self) -> bool;
    /// The gaps of section 4 this path has closed: which operating paths the window may show (OF8).
    fn geschlossen(&self) -> Luecken;
    /// Whether this path is a mock-up: then every picture of the window carries the caption of OF8 point 3.
    fn ist_attrappe(&self) -> bool;
    /// Whether the payload of raster frames comes packed with Deflate (`deflate` of the start file of the service). The
    /// mock-up sends them unpacked.
    fn deflate(&self) -> bool {
        false
    }
    /// Only a mock-up: adds a paused and a switched off session to its list for the pictures of E10 and E11; a real path
    /// does nothing.
    fn ruhende_zeigen(&mut self) {}
}
