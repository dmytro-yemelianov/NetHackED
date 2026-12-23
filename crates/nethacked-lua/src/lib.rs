//! A Lua 5.4 interpreter for the level files of NetHack (`dat/*.lua`).
//!
//! The crate reads no file, clock or environment: the host gives the source
//! text and the functions (`nh`, `des`, `selection`, ...) that reach the game.
//! Evaluation order follows the reference interpreter, because the files draw
//! random numbers inside calls and table constructors.
//!
//! Coroutines, `goto`, labels and the `<const>`/`<close>` attributes are
//! refused. There is no random source in the library.
//!
//! `pairs` and `next` visit the array part first (keys `1..n`), then the other
//! keys in the order they were inserted, on every platform.

#![forbid(unsafe_code)]

mod ast;
mod error;
mod gc;
mod heap;
mod host;
mod interp;
mod lexer;
mod numfmt;
mod parser;
mod state;
mod stdlib;
mod table;
mod value;

pub use error::Error;
pub use state::{HostFn, Lua};
pub use value::{FuncId, Str, TableId, UserId, Value};
