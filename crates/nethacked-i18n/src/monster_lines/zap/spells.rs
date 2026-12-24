//! The lines of the hero's spells (C spell.c, timeout.c, zap.c).

use nethacked_types::Locale;

use super::pick;
use crate::Messages;

impl Messages {
    /// `nh_timeout`: the spell of protection loses a point; `left`: some is left.
    pub fn haze_dissipates(left: bool, locale: Locale) -> &'static str {
        match left {
            true => pick(
                locale,
                "The golden haze around you becomes less dense.",
                "Золотистий серпанок довкола вас рідшає.",
            ),
            false => pick(
                locale,
                "The golden haze around you disappears.",
                "Золотистий серпанок довкола вас зникає.",
            ),
        }
    }
}
