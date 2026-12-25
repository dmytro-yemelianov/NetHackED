//! The stubs of card R1 of M7b: the card's port replaces each.

use super::entered_stub;
use crate::CharacterChoice;

impl CharacterChoice {
    // C: role.c randrole
    pub(crate) fn randrole(&mut self, _for_display: bool) -> i32 {
        entered_stub("randrole");
        0
    }
}
