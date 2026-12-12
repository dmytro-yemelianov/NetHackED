//! The texts of a monster the hero does not spot (C `do_name.c` `x_monnam`,
//! `dothrow.c` `tmiss`).

use nethacked_types::Locale;

use crate::grammar::{cap_the, otense};
use crate::objnam::{is_plural, mshot_xname, ObjView, Whose};
use crate::{capitalize_first, Messages};

/// C `x_monnam`'s "it" (do_name.c:880): a monster the hero does not spot.
/// Ukrainian says "щось", which keeps its form as a subject and as an object.
pub fn unseen_monster(locale: Locale) -> &'static str {
    match locale {
        Locale::En => "it",
        Locale::Uk => "щось",
    }
}

impl Messages {
    /// C `tmiss` (dothrow.c:1961) at a monster the hero does not see: "The
    /// arrow misses."
    pub fn missile_misses_unseen(
        o: &ObjView,
        whose: Whose,
        shot: Option<u32>,
        locale: Locale,
    ) -> String {
        let o = &o.singular();
        let missile = mshot_xname(o, shot, locale);
        match locale {
            Locale::En => {
                let miss = otense(is_plural(o, whose), "miss");
                format!("{} {miss}.", cap_the(&missile))
            }
            Locale::Uk => format!("{} не влучає.", capitalize_first(&missile)),
        }
    }
}
