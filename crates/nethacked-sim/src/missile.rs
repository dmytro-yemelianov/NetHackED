//! Missiles, spit, knockback and hurtling (C mthrowu.c, uhitm.c). X1 wrote the seams; M1 fills them.
#![allow(clippy::ptr_arg)] // a stub keeps C's `events` vector for the card that fills it

mod flight;
pub(crate) mod hero;
mod knockback;
mod ohitmon;
pub(crate) mod shoot;
mod toss;

use crate::monmove::lined::Boulders;
use crate::world::SimulationWorld;
use nethacked_arena::{ActorId, MApType};
use nethacked_data::attack_tables::HALLUBLASTS;
use nethacked_data::{mondata, ItemKindId as K};

impl SimulationWorld {
    /// C `m_lined_up(mtarg, mtmp)`: `mon` stands in line with `mtarg` for a
    /// shot, a spit or a breath; with the hero, where it takes her to be
    /// (`mux`, `muy`). Leaves the line in `gt.tbx`, `gt.tby`.
    // C: mthrowu.c m_lined_up
    pub fn m_lined_up(&mut self, mtarg: ActorId, mon: ActorId) -> bool {
        let utarget = mtarg == self.player_id;
        let t = if utarget {
            self.mux(mon)
        } else {
            self.arena.actors[mtarg].coord
        };
        let ignore_boulders = utarget
            && (self.mdat(mon).is_some_and(mondata::throws_rocks)
                || self.m_carrying(mon, K::WAN_STRIKING).is_some());
        // hero concealment usually trumps monst awareness of being lined up
        if utarget && self.hero.upolyd() && self.rn2(25) != 0 {
            let posing = !matches!(self.u_ap_type(), MApType::Nothing | MApType::Monster);
            if self.plight.uundetected || posing {
                return false;
            }
        }
        let at = self.arena.actors[mon].coord;
        // C linedup's first lines: gt.tbx, gt.tby are set for after it
        self.attack.tbx = (t.x as i32 - at.x as i32) as i8;
        self.attack.tby = (t.y as i32 - at.y as i32) as i8;
        let boulders = match (utarget, ignore_boulders) {
            (false, _) => Boulders::Block,
            (true, true) => Boulders::Ignore,
            (true, false) => Boulders::Maybe,
        };
        self.linedup(t, at, boulders)
    }

    /// C `rnd_hallublast()`: a silly name for a breath weapon.
    // C: mthrowu.c rnd_hallublast
    pub fn rnd_hallublast(&mut self) -> &'static str {
        HALLUBLASTS[self.rn2(HALLUBLASTS.len() as u32) as usize] // ROLL_FROM
    }
}
