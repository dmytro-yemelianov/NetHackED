//! The inventory letters (C `invent.c`): `assigninvlet`, `inv_cnt` and the
//! letter an object shows.

use nethacked_arena::ItemId;
use nethacked_types::ItemClass;

use crate::world::SimulationWorld;

/// C `NOINVSYM`: the letter of an object when all 52 are in use.
pub(crate) const NOINVSYM: char = '#';
/// C `GOLD_SYM`.
pub(crate) const GOLD_SYM: char = '$';
/// C `invlet_basic`: the letters a-z and A-Z.
pub(crate) const INVLET_BASIC: usize = 52;

/// C's inventory letters by index: `a`-`z`, `A`-`Z`, then `#`.
fn letter(index: usize) -> char {
    match index {
        0..=25 => (b'a' + index as u8) as char,
        26..=51 => (b'A' + (index - 26) as u8) as char,
        _ => NOINVSYM,
    }
}

/// The index of a basic letter, the inverse of [`letter`].
fn index(letter: char) -> Option<usize> {
    match letter {
        'a'..='z' => Some(letter as usize - 'a' as usize),
        'A'..='Z' => Some(letter as usize - 'A' as usize + 26),
        _ => None,
    }
}

impl SimulationWorld {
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
                .map_or(NOINVSYM, letter),
        }
    }

    /// Gives `otmp` its letter: its old one while no other carried object has
    /// it, else the next free one after the last letter given, else `#`. Gold
    /// is `$`.
    // C: invent.c assigninvlet
    pub fn assigninvlet(&mut self, otmp: ItemId) {
        // there should be at most one of these in inventory...
        if self.arena.items[otmp].class == ItemClass::Coin {
            self.arena.items[otmp].obj.invlet = GOLD_SYM;
            return;
        }
        let mut inuse = [false; INVLET_BASIC];
        for obj in self.invent().into_iter().filter(|obj| *obj != otmp) {
            let i = self.inv_letter(obj);
            if let Some(i) = index(i) {
                inuse[i] = true;
            }
            if i == self.arena.items[otmp].obj.invlet {
                self.arena.items[otmp].obj.invlet = '\0';
            }
        }
        if index(self.arena.items[otmp].obj.invlet).is_some() {
            return;
        }
        // from the one after the last letter given, around to that one
        let last = usize::from(self.lastinvnr) % INVLET_BASIC;
        let next = (1..=INVLET_BASIC).map(|step| (last + step) % INVLET_BASIC);
        let i = next.clone().find(|&i| !inuse[i]).unwrap_or(last);
        self.arena.items[otmp].obj.invlet = if inuse[i] { NOINVSYM } else { letter(i) };
        self.lastinvnr = i as u8;
    }

    /// C `inv_cnt(incl_gold)`: how many objects the hero carries.
    // C: hack.c inv_cnt
    pub(crate) fn inv_cnt(&self, incl_gold: bool) -> usize {
        let gold = |id: &ItemId| self.arena.items[*id].class == ItemClass::Coin;
        let pack = self.invent();
        pack.iter().filter(|id| incl_gold || !gold(id)).count()
    }
}
