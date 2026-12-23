//! The one error type: a Lua value, plus its readable form.

use crate::value::Value;

/// An error raised while parsing or running. `value` is what `pcall` would
/// return; `message` is its text in C Lua's form `file:line: message`.
#[derive(Clone, Debug)]
pub struct Error {
    pub value: Value,
    pub message: String,
}

impl Error {
    /// An error whose value is the message string itself.
    pub fn msg(message: impl Into<String>) -> Error {
        let message = message.into();
        Error {
            value: Value::str(&message),
            message,
        }
    }
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.message)
    }
}

impl std::error::Error for Error {}
