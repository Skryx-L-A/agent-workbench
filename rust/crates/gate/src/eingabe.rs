//! The reader of stdin (section 3): strict JSON, one object in the form of its format.

use serde_json::{Map, Value};

use crate::json;
use crate::kern::{Ereignis, Harness};

/// The largest input in bytes (8 MiB); one byte more is `gate.eingabe_gross`.
pub const GRENZE: usize = 8 << 20;

/// The format of the input and the output.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Format {
    /// `preToolUse` of copilot, `camelCase` or `snake_case` form (section 3.1).
    Copilot,
    /// The neutral line of the shells of pi and opencode (section 3.2).
    Wb,
}

/// Reads the event from `text`. `None` is `gate.eingabe` (the size is checked before, see [`GRENZE`]).
#[must_use]
pub fn lesen(format: Format, text: &[u8]) -> Option<Ereignis> {
    let wert = json::lesen(text).ok()?;
    let objekt = wert.as_object()?;
    match format {
        Format::Copilot => copilot(objekt),
        Format::Wb => wb(objekt),
    }
}

/// Section 3.1: exactly one of `toolName` and `tool_name`; the arguments from `toolArgs` or `tool_input` as an object or as
/// a text with a JSON object, `{}` when missing; other fields are not checked.
fn copilot(o: &Map<String, Value>) -> Option<Ereignis> {
    let (name, args) = match (o.get("toolName"), o.get("tool_name")) {
        (Some(n), None) => (n, o.get("toolArgs")),
        (None, Some(n)) => (n, o.get("tool_input")),
        _ => return None,
    };
    let argumente = match args {
        None => Map::new(),
        Some(Value::Object(a)) => a.clone(),
        Some(Value::String(t)) => match json::lesen(t.as_bytes()).ok()? {
            Value::Object(a) => a,
            _ => return None,
        },
        Some(_) => return None,
    };
    Ereignis::neu(
        Harness::Copilot,
        name.as_str()?,
        argumente,
        o.get("cwd")?.as_str()?,
    )
}

/// Section 3.2: exactly the five keys, `fassung` 1, `harness` pi or opencode.
fn wb(o: &Map<String, Value>) -> Option<Ereignis> {
    if o.len() != 5 || o.get("fassung")?.as_u64()? != 1 {
        return None;
    }
    let harness = match o.get("harness")?.as_str()? {
        "pi" => Harness::Pi,
        "opencode" => Harness::Opencode,
        _ => return None,
    };
    let argumente = o.get("eingabe")?.as_object()?.clone();
    Ereignis::neu(
        harness,
        o.get("werkzeug")?.as_str()?,
        argumente,
        o.get("cwd")?.as_str()?,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn args(a: &Value) -> Map<String, Value> {
        a.as_object().expect("object").clone()
    }

    #[test]
    fn copilot_beide_formen() {
        let soll = Ereignis::neu(
            Harness::Copilot,
            "create",
            args(&json!({"path": "a"})),
            "/p",
        );
        assert!(soll.is_some());
        for text in [
            r#"{"cwd":"/p","toolName":"create","toolArgs":{"path":"a"}}"#,
            r#"{"cwd":"/p","toolName":"create","toolArgs":"{\"path\":\"a\"}"}"#,
            r#"{"cwd":"/p","tool_name":"create","tool_input":{"path":"a"}}"#,
            r#"{"cwd":"/p","tool_name":"create","tool_input":" {\"path\":\"a\"} "}"#,
            r#"{"cwd":"/p","toolName":"create","toolArgs":{"path":"a"},"tool_input":{"path":"b"},"x":[1]}"#,
            r#"{"cwd":"/p","tool_name":"create","tool_input":{"path":"a"},"toolArgs":{"path":"b"}}"#,
        ] {
            assert_eq!(lesen(Format::Copilot, text.as_bytes()), soll, "{text}");
        }
        let leer = Ereignis::neu(Harness::Copilot, "view", Map::new(), "/p");
        assert_eq!(
            lesen(Format::Copilot, br#"{"cwd":"/p","toolName":"view"}"#),
            leer
        );
        assert_eq!(
            lesen(Format::Copilot, br#"{"cwd":"/p","tool_name":"view"}"#),
            leer
        );
    }

    #[test]
    fn copilot_ungueltig() {
        for text in [
            r#"{"cwd":"/p"}"#,
            r#"{"cwd":"/p","toolName":"a","tool_name":"a"}"#,
            r#"{"cwd":"/p","toolName":1}"#,
            r#"{"cwd":"/p","tool_name":null}"#,
            r#"{"toolName":"a"}"#,
            r#"{"cwd":1,"toolName":"a"}"#,
            r#"{"cwd":"p","toolName":"a"}"#,
            r#"{"cwd":"/p","toolName":"a","toolArgs":null}"#,
            r#"{"cwd":"/p","toolName":"a","toolArgs":[]}"#,
            r#"{"cwd":"/p","toolName":"a","toolArgs":1}"#,
            r#"{"cwd":"/p","toolName":"a","toolArgs":"[]"}"#,
            r#"{"cwd":"/p","toolName":"a","toolArgs":"{"}"#,
            r#"{"cwd":"/p","toolName":"a","toolArgs":"{\"a\":1,\"a\":2}"}"#,
            r#"{"cwd":"/p","toolName":"a","toolArgs":"{} x"}"#,
            r#"{"cwd":"/p","tool_name":"a","tool_input":"1"}"#,
            r#"{"cwd":"/p","tool_name":"a","tool_input":true}"#,
            "[]",
            r#"{"cwd":"/p","toolName":"a"} x"#,
        ] {
            assert_eq!(lesen(Format::Copilot, text.as_bytes()), None, "{text}");
        }
    }

    #[test]
    fn wb_geschlossen() {
        let gut = r#"{"fassung":1,"harness":"opencode","werkzeug":"read","eingabe":{"filePath":"a"},"cwd":"C:\\p"}"#;
        assert_eq!(
            lesen(Format::Wb, gut.as_bytes()),
            Ereignis::neu(
                Harness::Opencode,
                "read",
                args(&json!({"filePath": "a"})),
                "C:\\p"
            )
        );
        let pi = r#"{"cwd":"/p","eingabe":{},"werkzeug":"read","harness":"pi","fassung":1}"#;
        assert_eq!(
            lesen(Format::Wb, pi.as_bytes()),
            Ereignis::neu(Harness::Pi, "read", Map::new(), "/p")
        );
        for text in [
            r#"{"fassung":1,"harness":"pi","werkzeug":"read","eingabe":{}}"#,
            r#"{"fassung":1,"harness":"pi","werkzeug":"read","cwd":"/p"}"#,
            r#"{"fassung":1,"harness":"pi","eingabe":{},"cwd":"/p"}"#,
            r#"{"fassung":1,"werkzeug":"read","eingabe":{},"cwd":"/p"}"#,
            r#"{"harness":"pi","werkzeug":"read","eingabe":{},"cwd":"/p"}"#,
            r#"{"fassung":1,"harness":"pi","werkzeug":"read","eingabe":{},"cwd":"/p","x":1}"#,
            r#"{"fassung":1,"harness":"pi","werkzeug":"read","eingabe":{},"cwd":"/p","fassung":1}"#,
            r#"{"fassung":2,"harness":"pi","werkzeug":"read","eingabe":{},"cwd":"/p"}"#,
            r#"{"fassung":"1","harness":"pi","werkzeug":"read","eingabe":{},"cwd":"/p"}"#,
            r#"{"fassung":1.0,"harness":"pi","werkzeug":"read","eingabe":{},"cwd":"/p"}"#,
            r#"{"fassung":1,"harness":"copilot","werkzeug":"read","eingabe":{},"cwd":"/p"}"#,
            r#"{"fassung":1,"harness":"Pi","werkzeug":"read","eingabe":{},"cwd":"/p"}"#,
            r#"{"fassung":1,"harness":1,"werkzeug":"read","eingabe":{},"cwd":"/p"}"#,
            r#"{"fassung":1,"harness":"pi","werkzeug":1,"eingabe":{},"cwd":"/p"}"#,
            r#"{"fassung":1,"harness":"pi","werkzeug":"read","eingabe":"{}","cwd":"/p"}"#,
            r#"{"fassung":1,"harness":"pi","werkzeug":"read","eingabe":{},"cwd":"p"}"#,
            r#"{"fassung":1,"harness":"pi","werkzeug":"read","eingabe":{},"cwd":null}"#,
        ] {
            assert_eq!(lesen(Format::Wb, text.as_bytes()), None, "{text}");
        }
    }
}
