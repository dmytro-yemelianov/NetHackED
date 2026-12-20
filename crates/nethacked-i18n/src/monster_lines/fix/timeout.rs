//! The lines of C timeout.c `nh_timeout`'s cases that card S10 put in C's
//! order (F162): the end of a stun.

use nethacked_types::Locale;

use crate::Messages;

impl Messages {
    /// C `make_stunned(0L, TRUE)` (potion.c:116): "You feel a bit steadier
    /// now.", or hallucinating "You feel less wobbly now."
    pub fn steadier_now(hallu: bool, locale: Locale) -> &'static str {
        match (locale, hallu) {
            (Locale::En, false) => "You feel a bit steadier now.",
            (Locale::En, true) => "You feel less wobbly now.",
            (Locale::Uk, false) => "Ви почуваєтеся трохи стійкіше.",
            (Locale::Uk, true) => "Вас уже не так хитає.",
        }
    }
}
