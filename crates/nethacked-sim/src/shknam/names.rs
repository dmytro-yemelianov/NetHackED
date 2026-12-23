//! The names of shopkeepers (shknam.c `nameshk`, `shtypes[].shknms`).

use nethacked_arena::{ActorId, ActorSex};
use nethacked_data::shop_tables as t;
use nethacked_dungeon::room::rtype::*;

use crate::world::SimulationWorld;

/// A list of shopkeepers' names (C `shkliquors[]` and the like).
pub(super) type Names = &'static [&'static str];

/// C `PL_NSIZ - 1` (global.h): the longest name.
const NAME_MAX: usize = 31;

/// C `shtypes[shop].shknms`.
// C: shknam.c shtypes
pub(super) fn shknms(shop: usize) -> Names {
    match SHOPBASE + shop as i8 {
        ARMORSHOP => t::SHKARMORS,
        SCROLLSHOP | BOOKSHOP => t::SHKBOOKS,
        POTIONSHOP => t::SHKLIQUORS,
        WEAPONSHOP => t::SHKWEAPONS,
        FOODSHOP => t::SHKFOODS,
        RINGSHOP => t::SHKRINGS,
        WANDSHOP => t::SHKWANDS,
        TOOLSHOP => t::SHKTOOLS,
        FODDERSHOP => t::SHKHEALTHFOODS,
        CANDLESHOP => t::SHKLIGHT,
        _ => t::SHKGENERAL,
    }
}

impl SimulationWorld {
    /// C `nameshk(shk, nlp)`: the name of a new shopkeeper out of `nlp`, no other's on the
    /// level, and the sex that goes with it.
    // C: shknam.c nameshk
    pub(super) fn nameshk(&mut self, shk: ActorId, nlp: Names) {
        let uz = self.u_uz();
        let town = match self.made_dungeon() {
            Some(_) => self.Is_special(uz).is_some_and(|lev| lev.flags.town),
            None => self.level.flags.has_town,
        };
        let town = town && self.In_mines(uz);
        let (shname, female) = if nlp == t::SHKLIGHT && town {
            // special-case minetown lighting shk
            ("+Izchak", false)
        } else {
            // C's ubirthday, which the engine has not: its own number of a game is the seed
            let nseed = (self.seed / 257) as i32 & i32::MAX;
            let mut wanted =
                self.arena.actors[shk].mon.m_id as i32 + self.ledger_no(uz) + (nseed % 13)
                    - (nseed % 5);
            if wanted < 0 {
                wanted += 13 + 5;
            }
            let female = wanted & 1 != 0;
            self.pick_shkname(shk, nlp, wanted as usize % nlp.len(), female)
        };
        let m = &mut self.arena.actors[shk];
        m.sex = Some(if female {
            ActorSex::Female
        } else {
            ActorSex::Male
        });
        if let Some(eshk) = m.mon.eshk.as_mut() {
            eshk.shknam = shname.chars().take(NAME_MAX).collect();
        }
    }

    /// `nameshk`'s loop: the name wanted, or while another keeper has it one by chance.
    // C: shknam.c nameshk
    fn pick_shkname(
        &mut self,
        shk: ActorId,
        mut nlp: Names,
        mut wanted: usize,
        mut female: bool,
    ) -> (&'static str, bool) {
        let mut shname = "";
        for _ in 0..50 {
            let avail = nlp.len();
            if nlp == t::SHKTOOLS {
                shname = nlp[self.rn2(avail as u32) as usize];
                female = false; // reversed below for '_' prefix
            } else if wanted < avail {
                shname = nlp[wanted];
            } else {
                let i = self.rn2(avail as u32) as usize;
                if i != 0 {
                    shname = nlp[i - 1];
                } else if nlp != t::SHKGENERAL {
                    nlp = t::SHKGENERAL; // try general names
                    continue;
                } else {
                    shname = if female { "-Lucrezia" } else { "+Dirk" };
                }
            }
            match shname.as_bytes().first() {
                Some(b'_' | b'-') => female = true,
                Some(b'|' | b'+') => female = false,
                _ => {}
            }
            if !self.shkname_in_use(shk, shname) {
                break; // new name
            }
            wanted = avail; // try a random name
        }
        (shname, female)
    }

    /// Another living shopkeeper of the level is called `shname`.
    // C: shknam.c nameshk
    fn shkname_in_use(&self, shk: ActorId, shname: &str) -> bool {
        self.fmon().into_iter().any(|mtmp| {
            let m = &self.arena.actors[mtmp].mon;
            mtmp != shk
                && !self.deadmonster(mtmp)
                && m.isshk
                && m.eshk.as_ref().is_some_and(|e| e.shknam == shname)
        })
    }
}
