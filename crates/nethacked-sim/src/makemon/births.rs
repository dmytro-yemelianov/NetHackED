//! How many of a species were made (C `mvitals[].born`, `G_EXTINCT`;
//! makemon.c `propagate`, `mbirth_limit`, `unmakemon`).

use nethacked_arena::ActorId;
use nethacked_data::ruleset::MonsterDef;
use nethacked_data::{mondata, MonsterSpeciesId as M};

use crate::events::GameEvent;
use crate::mkobj::species::Mndx;
use crate::mon_types::MmFlags;
use crate::world::SimulationWorld;

/// C `MAXMONNO` (global.h:415): more of a species are not made at random.
pub(crate) const MAXMONNO: u8 = 120;

/// C `mbirth_limit(mndx)`: after this many births a species is extinct.
// C: makemon.c mbirth_limit
pub fn mbirth_limit(species: M) -> u8 {
    match species {
        M::NAZGUL => 9,
        M::ERINYS => 3,
        _ => MAXMONNO,
    }
}

fn has(def: &MonsterDef, flag: &str) -> bool {
    def.gen_flags.iter().any(|f| f == flag)
}

impl SimulationWorld {
    /// C `propagate(mndx, tally, ghostly)`: one more of `mndx` is born. A
    /// unique one is extinct from its first birth on, any other that is made
    /// at random from its limit on: the random choices pass it over. False
    /// when it was gone or over its limit already. A pack's own species,
    /// which C does not know, is not counted.
    // C: makemon.c propagate
    pub fn propagate(&mut self, mndx: Mndx, tally: bool, ghostly: bool) -> bool {
        let gone = self.is_gone(mndx);
        let def = &self.ruleset.monsters[mndx];
        let Some(species) = def.id else {
            return !gone;
        };
        let (unique, nogen) = (mondata::unique_corpstat(def), has(def, "nogen"));
        let lim = mbirth_limit(species);
        let born = self.births.entry(species).or_insert(0);
        let result = *born < lim && !gone;
        // if it's unique, don't ever make it again
        if unique && species != M::HIGH_CLERIC {
            self.extinct.insert(species);
        }
        if *born < 255 && tally && (!ghostly || result) {
            *born += 1;
        }
        if *born >= lim && !nogen {
            self.extinct.insert(species);
        }
        result
    }

    /// C `unmakemon(mon, mmflags)`: the caller does not want the monster
    /// `makemon` gave it: it was never born, and what it carries never made.
    // C: makemon.c unmakemon
    pub fn unmakemon(&mut self, mon: ActorId, mmflags: MmFlags, events: &mut Vec<GameEvent>) {
        let def = self.ruleset.monster_for_actor(&self.arena.actors[mon]);
        let unique = def.is_some_and(mondata::unique_corpstat);
        if let Some(species) = def.and_then(|d| d.id) {
            let countbirth = !mmflags.contains(MmFlags::NOCOUNTBIRTH);
            if let Some(born @ 1..=254) = self.births.get_mut(&species).filter(|_| countbirth) {
                *born -= 1;
            }
            if unique {
                self.extinct.remove(&species);
            }
        }
        self.arena.actors[mon].hp = 0;
        self.discard_minvent(mon, true);
        self.mongone(mon, events);
    }

    /// C `discard_minvent(mon, uncreate_artifacts)`: all it carries is gone;
    /// with `uncreate`, an artifact among it may be made again.
    // C: mkobj.c discard_minvent
    pub(crate) fn discard_minvent(&mut self, mon: ActorId, uncreate: bool) {
        let mut worn = 0;
        for obj in self.arena.items_carried_by(mon) {
            worn |= self.arena.items[obj].obj.owornmask;
            let artifact = self.arena.items[obj].artifact_id.clone();
            // the arena records an artifact it frees as made: unmake it after
            self.dealloc_obj(obj);
            if let Some(id) = artifact.filter(|_| uncreate) {
                self.arena.artifact_history.remove(&id);
            }
        }
        // C extract_from_minvent clears each object's slots, not I_SPECIAL
        let m = &mut self.arena.actors[mon].mon;
        (m.mw, m.misc_worn_check) = (None, m.misc_worn_check & !worn);
    }
}
