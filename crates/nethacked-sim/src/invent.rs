//! The hero's inventory (invent.c): the order of the list and the letters
//! (M4, card X2 and the wave 2 cards that fill the submodules).

mod adjust;
mod hold;
mod letters;
mod merge;
mod show;

use nethacked_arena::{sort_invent, ItemId};

use crate::world::SimulationWorld;

/// C `NOINVSYM`: the letter of an object with no place in the list.
const NOINVSYM: char = '#';

/// C's inventory letters by position: `a`-`z`, `A`-`Z`, then `#`.
fn letter_of_position(index: usize) -> char {
    match index {
        0..=25 => (b'a' + index as u8) as char,
        26..=51 => (b'A' + (index - 26) as u8) as char,
        _ => NOINVSYM,
    }
}

impl SimulationWorld {
    /// C `gi.invent`: the hero's objects in C's order, a stable sort by the
    /// letter's code with bit 040 flipped (`reorder_invent`, invent.c:739). An
    /// object with no letter keeps its arena order. An action's item index is
    /// an index into this list.
    // C: invent.c reorder_invent
    pub fn invent(&self) -> Vec<ItemId> {
        let mut ids = self.arena.items_carried_by(self.player_id);
        sort_invent(&self.arena.items, &mut ids);
        ids
    }

    /// C `obj->invlet`: the letter of `id`, or, while the object has none, the
    /// letter of its position in [`Self::invent`] (`#` when it is not carried
    /// or past the 52 letters).
    pub fn inv_letter(&self, id: ItemId) -> char {
        match self.arena.items.get(id).map(|item| item.obj.invlet) {
            Some(letter) if letter != '\0' => letter,
            _ => self
                .invent()
                .iter()
                .position(|carried| *carried == id)
                .map_or(NOINVSYM, letter_of_position),
        }
    }
}
