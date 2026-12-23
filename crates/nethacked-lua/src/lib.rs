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
//! Calls nest less deeply than in the reference, so that no file overflows a
//! host's stack of 1 MiB: somewhere between 100 and 150 levels for a function
//! with a small body, fewer for a taller one, then `stack overflow`. A tail
//! call takes a level too, unlike the reference.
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
