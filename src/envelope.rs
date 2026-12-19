//! Shared JSON output envelope used by both the CLI and language bindings.

use serde::Serialize;

use crate::errors::WurdaError;

/// Canonical JSON envelope schema version (`format`).
pub const ENVELOPE_FORMAT: u8 = 1;

/// Canonical JSON output envelope emitted for every CLI and bindings operation.
#[derive(Debug, Serialize)]
pub struct JsonEnvelope<'a, T: Serialize> {
    /// Envelope schema format version (always [`ENVELOPE_FORMAT`]).
    pub format: u8,
    /// `wurda` crate semantic version string.
    pub wurda: &'static str,
    /// Command or operation identifier.
    pub command: &'a str,
    /// Whether the operation succeeded.
    pub ok: bool,
    /// Success payload when `ok` is `true`, otherwise `None` (`null`).
    pub result: Option<T>,
    /// Typed error payload when `ok` is `false`, otherwise `None` (`null`).
    pub error: Option<&'a WurdaError>,
}

impl<'a, T: Serialize> JsonEnvelope<'a, T> {
    /// Constructs a successful envelope for `command` and `result`.
    pub const fn ok(command: &'a str, result: T) -> Self {
        Self {
            format: ENVELOPE_FORMAT,
            wurda: crate::version(),
            command,
            ok: true,
            result: Some(result),
            error: None,
        }
    }
}

impl<'a> JsonEnvelope<'a, ()> {
    /// Constructs an error envelope for `command` and `error`.
    pub const fn error(command: &'a str, error: &'a WurdaError) -> Self {
        Self {
            format: ENVELOPE_FORMAT,
            wurda: crate::version(),
            command,
            ok: false,
            result: None,
            error: Some(error),
        }
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::{ENVELOPE_FORMAT, JsonEnvelope};
    use crate::errors::{ErrorCode, ErrorDetails, WurdaError};

    #[test]
    fn serializes_ok_and_error_envelopes_canonically() {
        let ok_val = serde_json::to_value(JsonEnvelope::ok("scripts", Vec::<u8>::new()))
            .expect("serialize ok envelope");
        assert_eq!(
            ok_val,
            json!({
                "format": ENVELOPE_FORMAT,
                "wurda": crate::version(),
                "command": "scripts",
                "ok": true,
                "result": [],
                "error": null,
            })
        );

        let err = WurdaError {
            code: ErrorCode::NotFound,
            message: "missing".to_owned(),
            details: Box::new(ErrorDetails::default()),
        };
        let err_val =
            serde_json::to_value(JsonEnvelope::error("entry", &err)).expect("serialize error env");
        assert_eq!(err_val["format"], ENVELOPE_FORMAT);
        assert_eq!(err_val["wurda"], crate::version());
        assert_eq!(err_val["command"], "entry");
        assert_eq!(err_val["ok"], false);
        assert!(err_val["result"].is_null());
        assert_eq!(err_val["error"]["code"], "not_found");
    }
}
