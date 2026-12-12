//! `prinv`'s line of an object (C `invent.c`), on the names of
//! [`crate::objnam`].

use nethacked_types::Locale;

use crate::objnam::{doname, ObjView};
use crate::Messages;

impl Messages {
    /// C `prinv(prefix, obj, quan)`: "b - a +0 dagger (weapon in right
    /// hand).", after `prefix` ("You ready:") when there is one. `o` has the
    /// quantity shown; `total` is the whole stack's when that is more: "a - a
    /// dagger (2 in total)."
    pub fn prinv(
        prefix: Option<&str>,
        letter: char,
        o: &ObjView,
        total: Option<u32>,
        locale: Locale,
    ) -> String {
        let total = match (total, locale) {
            (None, _) => String::new(),
            (Some(n), Locale::En) => format!(" ({n} in total)"),
            (Some(n), Locale::Uk) => format!(" (усього {n})"),
        };
        let line = format!("{letter} - {}{total}.", doname(o, locale));
        match prefix {
            Some(p) => format!("{p} {line}"),
            None => line,
        }
    }
}
