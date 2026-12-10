//! The C command table and direction keys, generated from
//! `data/nethack-5.0/{commands,directions}.toml`.

use nethacked_types::Direction;

/// One row of C `extcmdlist[]`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ExtCommand {
    /// The default key as a byte (C `C('x')` is `x & 0x1f`, `M('x')` is
    /// `x | 0x80`); `None` when C binds none.
    pub key: Option<u8>,
    /// The extended-command name (`#pray`).
    pub name: &'static str,
    /// C's description; empty for internal commands.
    pub description: &'static str,
}

include!("generated/commands.rs");
