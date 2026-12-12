//! `prinv`'s line of an object (C `invent.c`), on the names of
//! [`crate::objnam`].

use nethacked_types::Locale;

use crate::objnam::{doname, ObjView};
use crate::Messages;

impl Messages {
    /// C `prinv(prefix, obj, 0)`: "b - a +0 dagger (weapon in right hand).",
    /// after `prefix` ("You ready:") when there is one.
    pub fn prinv(prefix: Option<&str>, letter: char, o: &ObjView, locale: Locale) -> String {
        let line = format!("{letter} - {}.", doname(o, locale));
        match prefix {
            Some(p) => format!("{p} {line}"),
            None => line,
        }
    }
}
